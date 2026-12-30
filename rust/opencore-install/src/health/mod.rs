//! Read-only preflight, verified repair and bounded game-log diagnosis.
mod diagnose;
mod mods;
mod repair;
mod startup;
pub mod yarn;
pub use startup::StartupStats;

pub use diagnose::{diagnose, diagnose_last};
use opencore_download::Downloader;
use opencore_instance::InstanceMetadata;
use opencore_java::{default_java_major, discover_extracted_java};
use opencore_orchestrator_types::LaunchProfileFile;
use opencore_runtime_packs::ensure_runtime_pack_from_sources;
pub(crate) use repair::{exclude_pack_files, record, regular};
use serde::de::DeserializeOwned;
use std::fs::File;
use std::io::Read;
use std::path::Path;

/// Stable codes let a host translate diagnostics without parsing a stack trace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    pub level: &'static str,
    pub code: &'static str,
    pub detail: String,
}

impl Issue {
    fn new(level: &'static str, code: &'static str, detail: &str) -> Self {
        Self {
            level,
            code,
            detail: detail
                .chars()
                .filter(|c| !c.is_control())
                .take(320)
                .collect(),
        }
    }
    fn error(code: &'static str, detail: &str) -> Self {
        Self::new("ERROR", code, detail)
    }
    fn warning(code: &'static str, detail: &str) -> Self {
        Self::new("WARNING", code, detail)
    }
    fn fixed(code: &'static str, detail: &str) -> Self {
        Self::new("REPAIRED", code, detail)
    }
}

fn read_json_bytes(path: &Path, max: u64) -> Option<Vec<u8>> {
    let f = File::open(path).ok()?;
    let mut bytes = Vec::new();
    f.take(max + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > max {
        return None;
    }
    Some(bytes)
}

fn read_json<T: DeserializeOwned>(path: &Path, max: u64) -> Option<T> {
    let bytes = read_json_bytes(path, max)?;
    serde_json::from_slice(&bytes).ok()
}

fn runtime_major(root: &Path, required: u32) -> Option<u32> {
    // Match the legacy layout still accepted by launch preparation.
    let binary = discover_extracted_java(root, Some(required))
        .unwrap_or_else(|| root.join("jre-21/bin/java"));
    let home = binary.parent()?.parent()?;
    let actual = home
        .file_name()?
        .to_str()?
        .strip_prefix("jre-")?
        .parse()
        .ok()?;
    ["lib/server/libjvm.so", "lib/libjvm.so"]
        .iter()
        .any(|lib| {
            home.join(lib)
                .metadata()
                .is_ok_and(|m| m.is_file() && m.len() > 0)
        })
        .then_some(actual)
}

async fn check_java(
    root: &Path,
    required: u32,
    sources: &[String],
    repair: Option<&Downloader>,
    issues: &mut Vec<Issue>,
) -> u32 {
    let runtime = root.join("runtime");
    let before = runtime_major(&runtime, required);
    if let Some(actual) = before.filter(|v| *v >= required) {
        return actual;
    }
    let key = format!("jre-{required}");
    let manifest = runtime.join("packs.json");
    if let Some(client) = repair.filter(|_| !sources.is_empty() || manifest.is_file()) {
        if ensure_runtime_pack_from_sources(&runtime, &key, sources, Some(&manifest), client)
            .await
            .is_ok()
        {
            if let Some(actual) = runtime_major(&runtime, required).filter(|v| *v >= required) {
                issues.push(Issue::fixed("JAVA_REPAIRED", &key));
                return actual;
            }
        }
    }
    let code = if before.is_some() {
        "JAVA_TOO_OLD"
    } else {
        "JAVA_MISSING"
    };
    let reason = before.map_or_else(String::new, |v| format!("Found Java {v}. "));
    issues.push(Issue::error(
        code,
        &format!("{reason}Install {key} with libjvm.so."),
    ));
    required
}

/// With no downloader this function never creates files or performs network I/O.
/// A custom game directory changes the set of mods, not the installation root.
pub async fn inspect(
    root: &Path,
    id: &str,
    game: Option<&Path>,
    sources: &[String],
    client: Option<&Downloader>,
) -> Vec<Issue> {
    let mut stats = StartupStats::default();
    inspect_inner(root, id, game, sources, client, client.map(|_| &mut stats)).await
}

/// Prepare only local, reusable launch inputs. No downloads, repairs, account
/// access or execution of game code. A launch always checks current file state.
pub async fn prewarm(root: &Path, id: &str) -> StartupStats {
    let mut stats = StartupStats::default();
    inspect_inner(root, id, None, &[], None, Some(&mut stats)).await;
    stats
}

pub async fn inspect_launch(
    root: &Path,
    id: &str,
    game: Option<&Path>,
    sources: &[String],
    client: &Downloader,
    stats: &mut StartupStats,
) -> Vec<Issue> {
    *stats = StartupStats::default();
    inspect_inner(root, id, game, sources, Some(client), Some(stats)).await
}

async fn inspect_inner(
    root: &Path,
    id: &str,
    game: Option<&Path>,
    sources: &[String],
    client: Option<&Downloader>,
    stats: Option<&mut StartupStats>,
) -> Vec<Issue> {
    let fail = |code, msg| vec![Issue::error(code, msg)];
    if crate::validate_instance_id(id).is_err() || !repair::safe_path(id) {
        return fail("INVALID_INSTANCE", "Use a valid installed version ID.");
    }
    let dir = root.join("instances").join(id);
    if repair::regular(root, &format!("instances/{id}/instance.json")).is_err() {
        return fail(
            "INSTANCE_MISSING",
            "Instance is absent or installation is incomplete. Resume installation.",
        );
    }
    let Some(meta) = read_json::<InstanceMetadata>(&dir.join("instance.json"), 1 << 20)
        .filter(|m| m.id == id && !m.mc_version.is_empty())
    else {
        return fail(
            "INSTANCE_INVALID",
            "Check instance.json or reinstall the version.",
        );
    };
    let profile = dir.join("launch-profile.json");
    if repair::regular(&dir, "launch-profile.json").is_err() {
        return fail(
            "PROFILE_MISSING",
            "Reinstall the version to restore launch-profile.json.",
        );
    }
    let Some(profile) = read_json::<LaunchProfileFile>(&profile, 8 << 20).filter(|p| {
        !p.main_class.trim().is_empty() && !p.classpath.is_empty() && p.classpath.len() <= 8192
    }) else {
        return fail(
            "PROFILE_INVALID",
            "The launch profile needs a main class and a non-empty classpath.",
        );
    };
    if profile.classpath.iter().any(|p| !repair::safe_path(p))
        || game.is_some_and(|g| !g.is_absolute() || (g.exists() && !g.is_dir()))
    {
        return fail(
            "INVALID_PATH",
            "Check the relative classpath entries and absolute game directory.",
        );
    }
    let mut issues = Vec::new();
    let default_game = dir.join(".minecraft");
    let warming = client.is_none() && stats.is_some();
    let mut startup = stats
        .filter(|_| game.is_none_or(|g| g == default_game))
        .map(|s| startup::Startup::open(root, id, s));
    // The warmer never authorizes a repair or suppresses a receipt hash.
    let pool = match opencore_instance::asset_pool(root, &dir, &profile.assets_index_name) {
        Ok(pool) => pool,
        Err(_) => {
            return fail(
                "ASSET_INDEX_INVALID",
                "Shared asset index or directory unavailable",
            )
        }
    };
    let checked = if warming {
        Default::default()
    } else {
        repair::verify(root, id, &dir, pool.as_deref(), client, &mut issues).await
    };
    for path in &profile.classpath {
        if checked.contains(path) {
            if let Some(index) = startup.as_mut() {
                index.retain_jar_hint(path);
            }
            continue;
        }
        match repair::regular(&dir, path) {
            Err(_) => issues.push(Issue::error(
                "CLASSPATH_MISSING",
                &format!("Restore or reinstall {path}"),
            )),
            Ok(m)
                if m.len() == 0
                    || (path.ends_with(".jar")
                        && !startup.as_mut().map_or_else(
                            || startup::valid_zip(&dir.join(path)),
                            |s| s.check_jar(path, &dir.join(path)),
                        )) =>
            {
                issues.push(Issue::error(
                    "CLASSPATH_CORRUPT",
                    &format!("Verify or reinstall {path}"),
                ))
            }
            _ => {}
        }
        if issues.len() > 96 {
            break;
        }
    }
    if !profile.assets_index_name.is_empty() {
        let index = format!(
            ".minecraft/assets/indexes/{}.json",
            profile.assets_index_name
        );
        if !checked.contains(&index)
            && (repair::regular(&dir, &index).is_err()
                || !read_json_bytes(&dir.join(&index), 16 << 20).is_some_and(|bytes| {
                    opencore_mojang::AssetIndex::validate_bytes(&bytes).is_ok()
                }))
        {
            issues.push(Issue::error("ASSET_INDEX_INVALID", &index));
        }
    }
    let version = profile
        .java_major
        .or_else(|| default_java_major(&meta.mc_version))
        .unwrap_or(21);
    let actual = check_java(root, version, sources, client, &mut issues).await;
    mods::inspect(
        game.unwrap_or(&default_game),
        &meta,
        actual,
        &mut issues,
        startup.as_mut(),
    );
    if let Some(index) = startup {
        // Make the jar index available to an immediate tap before checking
        // the larger managed runtime blobs in the background.
        let report = index.finish(root, id);
        if warming {
            report.runtime_verified =
                opencore_runtime_packs::preverify_installed(&root.join("runtime"), version);
        }
    }
    issues.sort_by_key(|i| match i.level {
        "ERROR" => 0,
        "WARNING" => 1,
        _ => 2,
    });
    issues.truncate(128);
    issues
}
