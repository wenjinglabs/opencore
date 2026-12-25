//! Android runtime overlay discovery across extracted runtime packs.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use opencore_launch::AndroidRuntimeOverlay;

/// Built-in Android renderer matrix: `(renderer_id, extracted_pack_dir)`.
/// Order is the automatic fallback priority when the requested renderer is unavailable.
const RENDERER_PACKS: [(&str, &str); 5] = [
    ("mobileglues", "renderer-mobileglues"),
    ("gl4es", "renderer-gl4es"),
    ("angle", "renderer-angle"),
    ("zink", "renderer-zink"),
    ("turnip", "renderer-turnip"),
];

fn jna_version_key(version: &str) -> Vec<u64> {
    version
        .split('.')
        .map(|part| {
            part.split(|ch: char| !ch.is_ascii_digit())
                .next()
                .and_then(|digits| digits.parse().ok())
                .unwrap_or(0)
        })
        .collect()
}

/// Picks the extracted JNA directory matching the instance's `jna-*.jar`
/// version. When the exact version is not in the manifest, use the nearest
/// available native version (e.g. JNA 5.12.1 uses the compatible 5.13 native 6.x).
fn select_jna_dir(jna_root: &Path, requested: Option<&str>) -> Option<PathBuf> {
    if !jna_root.is_dir() {
        return None;
    }
    let mut versions: Vec<(Vec<u64>, String, PathBuf)> = fs::read_dir(jna_root)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if !path.is_dir() || !renderer_pack_usable(&path) {
                return None;
            }
            let name = entry.file_name().to_str()?.to_string();
            Some((jna_version_key(&name), name, path))
        })
        .collect();
    versions.sort_by(|left, right| left.0.cmp(&right.0));
    if let Some(requested) = requested {
        if let Some((_, _, path)) = versions.iter().find(|(_, name, _)| name == requested) {
            return Some(path.clone());
        }
        let key = jna_version_key(requested);
        if let Some((_, _, path)) = versions.iter().find(|(version, _, _)| version >= &key) {
            return Some(path.clone());
        }
        if let Some((_, _, path)) = versions.last() {
            return Some(path.clone());
        }
    }
    if renderer_pack_usable(jna_root) {
        return Some(jna_root.to_path_buf());
    }
    versions.last().map(|(_, _, path)| path.clone())
}

fn renderer_pack_usable(dir: &Path) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let path = entry.path();
        path.is_file()
            && path
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("so"))
    })
}

pub fn discover_android_runtime_overlay(
    runtime_root: &Path,
    java_binary: &Path,
    requested_renderer: Option<&str>,
    allow_renderer_fallback: bool,
    jna_version: Option<&str>,
    prefer_lwjgl_34: bool,
) -> Option<AndroidRuntimeOverlay> {
    let extracted = runtime_root.join("extracted");
    if !extracted.is_dir() {
        return None;
    }

    let mut lwjgl_jars = Vec::new();
    let mut native_dirs = Vec::new();
    let mut seen_dirs = BTreeSet::new();
    let mut push_dir = |dir: PathBuf| {
        if dir.is_dir() {
            let s = dir.to_string_lossy().into_owned();
            if seen_dirs.insert(s.clone()) {
                native_dirs.push(s);
            }
        }
    };

    // Prefer the LWJGL line matching the instance's Minecraft version (26.1+
    // uses 3.4.x; 1.20.x-1.21.x uses 3.3.x), falling back to the other line.
    let lwjgl_order = if prefer_lwjgl_34 {
        ["lwjgl-3.4", "lwjgl-3.3"]
    } else {
        ["lwjgl-3.3", "lwjgl-3.4"]
    };
    for lwjgl_key in lwjgl_order {
        let dir = extracted.join(lwjgl_key);
        if !dir.is_dir() {
            continue;
        }
        if let Ok(entries) = fs::read_dir(&dir) {
            let mut jars: Vec<String> = entries
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| {
                    if !path.is_file()
                        || !path
                            .extension()
                            .and_then(|ext| ext.to_str())
                            .is_some_and(|ext| ext.eq_ignore_ascii_case("jar"))
                    {
                        return false;
                    }
                    // Exclude legacy LWJGL2 compatibility jar (`lwjgl-lwjglx.jar`) which
                    // causes JPMS split-package conflicts under Forge/NeoForge ModuleLayer.
                    let name = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or_default()
                        .to_ascii_lowercase();
                    !name.contains("lwjglx")
                })
                .map(|path| path.to_string_lossy().into_owned())
                .collect();
            jars.sort();
            lwjgl_jars = jars;
        }
        push_dir(dir.join("natives").join("arm64-v8a"));
        push_dir(dir.join("natives").join("x86_64"));
        push_dir(dir);
        break;
    }

    // Renderer matrix selection: requested renderer wins when its extracted pack is
    // usable; otherwise fall back through the built-in matrix when allowed.
    let requested = requested_renderer
        .map(|name| name.trim().to_ascii_lowercase())
        .filter(|name| !name.is_empty());
    let mut renderer_candidates: Vec<(String, PathBuf)> = Vec::new();
    if let Some(req) = requested.as_deref() {
        if let Some((name, pack_dir)) = RENDERER_PACKS.iter().find(|(name, _)| *name == req) {
            renderer_candidates.push(((*name).to_string(), extracted.join(pack_dir)));
        } else {
            // Custom renderer id: accept `<extracted>/<id>` and
            // `<extracted>/renderer-<id>`.
            renderer_candidates.push((req.to_string(), extracted.join(req)));
            renderer_candidates.push((req.to_string(), extracted.join(format!("renderer-{req}"))));
        }
    }
    if requested.is_none() || allow_renderer_fallback {
        for (name, pack_dir) in RENDERER_PACKS {
            let dir = extracted.join(pack_dir);
            if !renderer_candidates
                .iter()
                .any(|(_, existing)| existing == &dir)
            {
                renderer_candidates.push((name.to_string(), dir));
            }
        }
    }
    let mut resolved_renderer: Option<String> = None;
    for (name, dir) in renderer_candidates {
        if renderer_pack_usable(&dir) {
            push_dir(dir);
            resolved_renderer = Some(name);
            break;
        }
    }

    // Add companion native runtime packs.
    for pack_dir in ["openal", "sdl3", "libjsound"] {
        push_dir(extracted.join(pack_dir));
    }
    if let Some(dir) = select_jna_dir(&extracted.join("jna"), jna_version) {
        push_dir(dir);
    }

    // Add JRE native lib dirs if java_binary sits under extracted JRE.
    if let Some(bin_dir) = java_binary.parent() {
        let jre_home = if bin_dir.file_name().and_then(|n| n.to_str()) == Some("bin") {
            bin_dir.parent().unwrap_or(bin_dir)
        } else {
            bin_dir
        };
        push_dir(jre_home.join("lib"));
        push_dir(jre_home.join("lib/server"));
        push_dir(jre_home.join("lib/jli"));
    }

    if lwjgl_jars.is_empty() && native_dirs.is_empty() && resolved_renderer.is_none() {
        return None;
    }
    Some(AndroidRuntimeOverlay {
        lwjgl_jars,
        native_dirs,
        renderer: resolved_renderer,
        renderer_lib: None,
    })
}
