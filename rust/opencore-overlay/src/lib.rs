//! Android runtime overlay discovery across extracted runtime packs.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use opencore_launch::{AndroidRuntimeOverlay, RendererMetadata};

/// Built-in Android renderer matrix: `(renderer_id, extracted_pack_dir)`.
/// Order is the automatic fallback priority when the requested renderer is unavailable.
const RENDERER_PACKS: [(&str, &str); 5] = [
    ("mobileglues", "renderer-mobileglues"),
    ("gl4es", "renderer-gl4es"),
    ("angle", "renderer-angle"),
    ("zink", "renderer-zink"),
    ("turnip", "renderer-turnip"),
];

/// Platform + preference context for runtime overlay discovery.
#[derive(Debug, Clone, Default)]
pub struct AndroidOverlayOptions {
    /// Prefer LWJGL 3.4.x over 3.3.x (Minecraft 26.1+).
    pub prefer_lwjgl_34: bool,
    /// Prefer the LWJGL 3.4.3 + lwjgl-sdl line (Minecraft 26.3+).
    pub prefer_lwjgl_343: bool,
    /// Device ABI (e.g. `arm64-v8a` / `x86_64`); falls back to the target arch.
    pub platform_abi: Option<String>,
    /// Android API level for renderer metadata validation.
    pub android_api: Option<u32>,
    /// Host-provided renderer metadata (e.g. `Renderer.Custom.metadata`).
    pub host_renderer_metadata: Option<RendererMetadata>,
}

fn default_platform_abi() -> Option<String> {
    match std::env::consts::ARCH {
        "aarch64" => Some("arm64-v8a".to_string()),
        "x86_64" => Some("x86_64".to_string()),
        other => Some(other.to_string()),
    }
}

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

fn read_renderer_metadata(dir: &Path) -> RendererMetadata {
    let path = dir.join("renderer-metadata.json");
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<RendererMetadata>(&text).ok())
        .unwrap_or_default()
}

fn infer_single_so_library(dir: &Path) -> Option<String> {
    let entries = fs::read_dir(dir).ok()?;
    let mut found = entries.flatten().filter_map(|entry| {
        let path = entry.path();
        if path.is_file()
            && path
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("so"))
        {
            path.file_name()
                .and_then(|name| name.to_str())
                .map(str::to_string)
        } else {
            None
        }
    });
    let first = found.next()?;
    if found.next().is_none() {
        Some(first)
    } else {
        None
    }
}

/// Backwards-compatible entry point. Prefer
/// [`discover_android_runtime_overlay_with_options`] on Android hosts so the
/// real device ABI, API level and renderer metadata are validated.
pub fn discover_android_runtime_overlay(
    runtime_root: &Path,
    java_binary: &Path,
    requested_renderer: Option<&str>,
    allow_renderer_fallback: bool,
    jna_version: Option<&str>,
    prefer_lwjgl_34: bool,
) -> Option<AndroidRuntimeOverlay> {
    discover_android_runtime_overlay_with_options(
        runtime_root,
        java_binary,
        requested_renderer,
        allow_renderer_fallback,
        jna_version,
        &AndroidOverlayOptions {
            prefer_lwjgl_34,
            ..AndroidOverlayOptions::default()
        },
    )
}

pub fn discover_android_runtime_overlay_with_options(
    runtime_root: &Path,
    java_binary: &Path,
    requested_renderer: Option<&str>,
    allow_renderer_fallback: bool,
    jna_version: Option<&str>,
    options: &AndroidOverlayOptions,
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

    // Prefer the LWJGL line matching the instance's Minecraft version:
    // 26.3+ uses 3.4.3 + lwjgl-sdl, 26.1-26.2 uses 3.4.x and earlier uses 3.3.x.
    let lwjgl_order: [(&str, &str); 3] = if options.prefer_lwjgl_343 {
        [
            ("lwjgl-3.4.3", "3.4.3"),
            ("lwjgl-3.4", "3.4.1"),
            ("lwjgl-3.3", "3.3.3"),
        ]
    } else if options.prefer_lwjgl_34 {
        [
            ("lwjgl-3.4", "3.4.1"),
            ("lwjgl-3.3", "3.3.3"),
            ("lwjgl-3.4.3", "3.4.3"),
        ]
    } else {
        [
            ("lwjgl-3.3", "3.3.3"),
            ("lwjgl-3.4", "3.4.1"),
            ("lwjgl-3.4.3", "3.4.3"),
        ]
    };
    let mut selected_lwjgl_version = if options.prefer_lwjgl_343 {
        "3.4.3"
    } else if options.prefer_lwjgl_34 {
        "3.4.1"
    } else {
        "3.3.3"
    };
    for (lwjgl_key, lwjgl_version) in lwjgl_order {
        let dir = extracted.join(lwjgl_key);
        if !dir.is_dir() {
            continue;
        }
        selected_lwjgl_version = lwjgl_version;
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
    // usable and its metadata is compatible; otherwise fall back through the
    // built-in matrix when allowed.
    let requested = requested_renderer
        .map(|name| name.trim().to_ascii_lowercase())
        .filter(|name| !name.is_empty());
    let mut renderer_candidates: Vec<(String, PathBuf)> = Vec::new();
    if let Some(req) = requested.as_deref() {
        if let Some((name, pack_dir)) = RENDERER_PACKS.iter().find(|(name, _)| *name == req) {
            renderer_candidates.push(((*name).to_string(), extracted.join(pack_dir)));
        } else {
            // Custom renderer id: accept `<extracted>/<id>`,
            // `<extracted>/renderer-<id>` and `<extracted>/renderer-custom-<id>`.
            renderer_candidates.push((req.to_string(), extracted.join(req)));
            renderer_candidates.push((req.to_string(), extracted.join(format!("renderer-{req}"))));
            renderer_candidates.push((
                req.to_string(),
                extracted.join(format!("renderer-custom-{req}")),
            ));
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
    let platform_abi = options.platform_abi.clone().or_else(default_platform_abi);
    let mut resolved_renderer: Option<String> = None;
    let mut resolved_lib: Option<String> = None;
    let mut resolved_env = std::collections::BTreeMap::new();
    for (name, dir) in renderer_candidates {
        if !renderer_pack_usable(&dir) {
            continue;
        }
        let mut metadata = read_renderer_metadata(&dir);
        if requested.as_deref() == Some(name.as_str()) {
            if let Some(host) = &options.host_renderer_metadata {
                metadata = metadata.merged_with(host);
            }
        }
        if metadata
            .incompatibility(
                platform_abi.as_deref(),
                options.android_api,
                Some(selected_lwjgl_version),
            )
            .is_some()
        {
            continue;
        }
        if metadata.library.is_none() && !RENDERER_PACKS.iter().any(|(builtin, _)| *builtin == name)
        {
            metadata.library = infer_single_so_library(&dir);
        }
        push_dir(dir);
        resolved_renderer = Some(name);
        resolved_lib = metadata.library;
        resolved_env = metadata.env;
        break;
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
        renderer_lib: resolved_lib,
        renderer_env: resolved_env,
    })
}
