//! Advisory only. A loader may apply overrides, aliases or its own version grammar.
use super::startup::{stamp, Stamp, Startup, StartupStats};
use super::Issue;
use opencore_instance::InstanceMetadata;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::fs::{self, File};
use std::io::{BufReader, Cursor, Read, Seek};
use std::path::Path;
use zip::ZipArchive;

#[derive(Serialize, Deserialize)]
struct Fabric {
    id: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    environment: String,
    #[serde(default)]
    provides: Vec<String>,
    #[serde(default)]
    depends: BTreeMap<String, Value>,
    #[serde(default)]
    breaks: BTreeMap<String, Value>,
    #[serde(default)]
    conflicts: BTreeMap<String, Value>,
    #[serde(default)]
    jars: Vec<Nested>,
}
#[derive(Serialize, Deserialize)]
struct Nested {
    file: String,
}

fn read_entry<R: Read + Seek>(jar: &mut ZipArchive<R>, name: &str, max: u64) -> Option<Vec<u8>> {
    let entry = jar.by_name(name).ok()?;
    if entry.size() > max {
        return None;
    }
    let mut bytes = Vec::new();
    entry.take(max + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= max).then_some(bytes)
}

fn metadata<R: Read + Seek>(jar: &mut ZipArchive<R>, remaining: &mut u64) -> Option<Fabric> {
    let data = read_entry(jar, "fabric.mod.json", (*remaining).min(256 * 1024))?;
    *remaining -= data.len() as u64;
    let m: Fabric =
        serde_json::from_slice(data.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&data)).ok()?;
    if m.id.is_empty() || m.id.len() > 128 {
        return None;
    }
    Some(m)
}

fn numbers(value: &str) -> Option<[u32; 4]> {
    let mut out = [0; 4];
    for (i, n) in value.split('+').next()?.split('.').enumerate() {
        *out.get_mut(i)? = n.parse().ok()?;
    }
    Some(out)
}

// Return unknown for expressions we cannot prove, including pre-release ordering.
fn term(version: &str, s: &str) -> Option<bool> {
    if s == "*" {
        return Some(true);
    }
    let actual = numbers(version)?;
    if let Some(prefix) = s.strip_suffix(".*").or_else(|| s.strip_suffix(".x")) {
        let n = prefix.split('.').count();
        let want = numbers(prefix)?;
        return Some(actual[..n] == want[..n]);
    }
    let value = s.trim_start_matches(['>', '<', '=', '~', '^']);
    let want = numbers(value)?;
    Some(match &s[..s.len() - value.len()] {
        "" | "=" => actual == want,
        ">=" => actual >= want,
        ">" => actual > want,
        "<=" => actual <= want,
        "<" => actual < want,
        "~" if value.contains('.') => actual >= want && actual[..2] == want[..2],
        "^" if want[0] > 0 => actual >= want && actual[0] == want[0],
        _ => return None,
    })
}

fn satisfies(version: &str, rule: &Value) -> Option<bool> {
    if let Some(items) = rule.as_array() {
        if items.is_empty() {
            return None;
        }
        let mut known = true;
        for item in items {
            match satisfies(version, item) {
                Some(true) => return Some(true),
                None => known = false,
                _ => {}
            }
        }
        return known.then_some(false);
    }
    let expression = rule.as_str()?.trim();
    if expression.is_empty() {
        return None;
    }
    let mut matches = true;
    for s in expression.split_whitespace() {
        matches &= term(version, s)?;
    }
    Some(matches)
}

fn jar(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("jar"))
        && !path
            .file_name()
            .is_some_and(|name| name.as_encoded_bytes().starts_with(b"."))
        && path.symlink_metadata().is_ok_and(|m| m.is_file())
}

#[derive(Serialize, Deserialize)]
pub(super) struct Entry {
    stamp: Stamp,
    fabric: bool,
    metadata_cost: u64,
    nested_cost: u64,
    info: Option<Fabric>,
    nested: Vec<Fabric>,
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
pub(super) struct Graph {
    minecraft: String,
    loader: Option<String>,
    loader_version: Option<String>,
    java: u32,
}

pub(super) fn inspect(
    game: &Path,
    instance: &InstanceMetadata,
    java: u32,
    issues: &mut Vec<Issue>,
    cache: Option<&mut Startup<'_>>,
) {
    let mods = game.join("mods");
    if !mods.symlink_metadata().is_ok_and(|m| m.is_dir()) {
        return;
    }
    let Ok(entries) = fs::read_dir(mods) else {
        return;
    };
    let mut entries = entries.take(4097).collect::<Vec<_>>();
    let mut complete = entries.len() <= 4096 && entries.iter().all(Result::is_ok);
    entries.truncate(4096);
    let mut paths: Vec<_> = entries
        .into_iter()
        .flatten()
        .map(|e| e.path())
        .filter(|p| jar(p))
        .collect();
    paths.sort();

    let graph = Graph {
        minecraft: instance.mc_version.clone(),
        loader: instance.loader.clone(),
        loader_version: instance.loader_version.clone(),
        java,
    };
    let fabric = graph.loader.as_deref() == Some("fabric");
    let enabled = cache.is_some();
    let mut discarded = (
        super::startup::Index::default(),
        super::startup::Index::default(),
        StartupStats::default(),
    );
    let (previous, next, stats) = match cache {
        Some(c) => c.mods(),
        None => (&mut discarded.0, &mut discarded.1, &mut discarded.2),
    };
    // Non-Fabric archives have different compatibility rules on a vanilla
    // instance. Only a clean graph establishes which loader checked them.
    if !fabric
        && previous
            .graph
            .as_ref()
            .is_none_or(|g| g.loader != graph.loader)
    {
        previous.mods.clear();
    }
    // Only cache complete, unambiguous results. Re-evaluate all dependency edges
    // after any addition, rename, removal, loader change or metadata replacement.
    let mut unchanged =
        complete && previous.graph.as_ref() == Some(&graph) && previous.mods.len() == paths.len();
    let initial = issues.len();
    // Store each parsed mod only once. Uncacheable metadata still belongs
    // to this scan (e.g. custom directory or a partial nested scan); keep
    // it by original path ordinal, including non-UTF8 filenames.
    let mut uncached = BTreeMap::new();
    let mut metadata_budget = 16_u64 << 20;
    let mut budget = 32_u64 << 20;
    for (ordinal, path) in paths.iter().enumerate() {
        let filename = path.file_name().unwrap();
        let name = filename.to_string_lossy().into_owned();
        let before = enabled
            .then(|| filename.to_str().and_then(|_| stamp(path)))
            .flatten();
        if let Some(hit) = previous.mods.remove(&name).filter(|e| {
            before.as_ref() == Some(&e.stamp)
                && e.fabric == fabric
                && e.metadata_cost <= metadata_budget
                && e.nested_cost <= budget
        }) {
            metadata_budget -= hit.metadata_cost;
            budget -= hit.nested_cost;
            stats.mods_reused += 1;
            next.mods.insert(name, hit);
            continue;
        }
        unchanged = false;
        stats.mods_opened += 1;
        let Some(mut archive) = File::open(path)
            .ok()
            .and_then(|f| ZipArchive::new(BufReader::new(f)).ok())
        else {
            issues.push(Issue::warning(
                "MOD_ARCHIVE_INVALID",
                &format!("Verify or replace {name}"),
            ));
            complete = false;
            continue;
        };
        let has_fabric = archive.index_for_name("fabric.mod.json").is_some();
        let forge = archive.index_for_name("META-INF/mods.toml").is_some()
            || archive
                .index_for_name("META-INF/neoforge.mods.toml")
                .is_some();
        let quilt = graph.loader.as_deref() == Some("quilt");
        let has_quilt = archive.index_for_name("quilt.mod.json").is_some();
        if ((fabric || quilt) && forge && !has_fabric && !(quilt && has_quilt))
            || (!fabric && !quilt && has_fabric && !forge)
            || (!quilt && has_quilt && !has_fabric && !forge)
            || (instance.loader.is_none() && forge)
        {
            issues.push(Issue::warning(
                "LOADER_MISMATCH",
                &format!("Check the mod loader for {name}"),
            ));
            continue;
        }
        let (start_metadata, start_nested) = (metadata_budget, budget);
        let info = if fabric && has_fabric {
            let Some(info) = metadata(&mut archive, &mut metadata_budget) else {
                complete = false;
                issues.push(Issue::warning(
                    "MOD_METADATA_INVALID",
                    &format!("Check fabric.mod.json in {name}"),
                ));
                continue;
            };
            (info.environment != "server").then_some(info)
        } else {
            None
        };
        let mut nested = Vec::new();
        let mut clean = true;
        if let Some(ref m) = info {
            // Read nested libraries without extracting any files. Charge the
            // same budgets for cache hits as for uncached metadata.
            for file in &m.jars {
                let Some(bytes) = read_entry(&mut archive, &file.file, budget.min(8 << 20)) else {
                    clean = false;
                    break;
                };
                budget -= bytes.len() as u64;
                if let Some(child) = ZipArchive::new(Cursor::new(bytes))
                    .ok()
                    .and_then(|mut j| metadata(&mut j, &mut metadata_budget))
                {
                    clean &= child.jars.is_empty();
                    if child.environment != "server" {
                        nested.push(child);
                    }
                } else {
                    clean = false;
                }
            }
        }
        complete &= clean;
        if let Some(identity) =
            before.filter(|identity| clean && stamp(path).as_ref() == Some(identity))
        {
            next.mods.insert(
                name,
                Entry {
                    stamp: identity,
                    fabric,
                    info,
                    nested,
                    metadata_cost: start_metadata - metadata_budget,
                    nested_cost: start_nested - budget,
                },
            );
        } else if info.is_some() || !nested.is_empty() {
            uncached.insert(ordinal, (name, info, nested));
        }
    }
    if unchanged {
        // The dependency graph is reusable. Do not clone Fabric metadata
        // or allocate resolver vectors that would immediately be discarded.
        stats.graph_reused = true;
    } else if fabric {
        // Resolve in the original sorted path order (not cache-hit order).
        // The views borrow from both cached and uncached metadata.
        let mut loaded = Vec::new();
        let mut all_nested = Vec::new();
        for (ordinal, path) in paths.iter().enumerate() {
            let (name, info, nested) = if let Some((name, info, nested)) = uncached.get(&ordinal) {
                (name.as_str(), info, nested)
            } else {
                let Some((name, entry)) = path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .and_then(|name| next.mods.get_key_value(name))
                else {
                    continue;
                };
                (name.as_str(), &entry.info, &entry.nested)
            };
            if let Some(info) = info {
                loaded.push((name, info));
            }
            all_nested.extend(nested.iter());
        }
        resolve(loaded, all_nested, instance, java, complete, issues);
    }
    if complete
        && issues.len() == initial
        && stats.mods_reused + stats.mods_opened == next.mods.len()
    {
        next.graph = Some(graph);
    }
}

fn resolve(
    loaded: Vec<(&str, &Fabric)>,
    nested: Vec<&Fabric>,
    instance: &InstanceMetadata,
    java: u32,
    complete: bool,
    issues: &mut Vec<Issue>,
) {
    let mut versions = HashMap::new();
    versions.insert("java".to_owned(), java.to_string());
    versions.insert("minecraft".to_owned(), instance.mc_version.clone());
    versions.insert(
        "fabricloader".to_owned(),
        instance.loader_version.clone().unwrap_or_default(),
    );
    let mut top = HashMap::new();
    for (name, m) in &loaded {
        if let Some(other) = top.insert(&m.id, name) {
            issues.push(Issue::warning(
                "DUPLICATE_MOD",
                &format!("{}: {other}, {name}", m.id),
            ));
        }
    }
    for m in loaded.iter().map(|(_, m)| *m).chain(nested) {
        versions
            .entry(m.id.clone())
            .and_modify(|v| {
                if *v != m.version {
                    v.clear()
                }
            })
            .or_insert_with(|| m.version.clone());
        for alias in &m.provides {
            versions.entry(alias.clone()).or_default();
        }
    }
    if !complete {
        issues.push(Issue::warning(
            "MOD_SCAN_PARTIAL",
            "Some mod metadata could not be resolved. Check the loader log.",
        ))
    }
    for (_, m) in &loaded {
        for (key, rule) in &m.depends {
            if issues.len() >= 128 {
                return;
            }
            let code = match versions.get(key) {
                None if complete => "MOD_DEPENDENCY_MISSING",
                Some(v) if satisfies(v, rule) == Some(false) => "MOD_VERSION_MISMATCH",
                _ => continue,
            };
            issues.push(Issue::warning(
                code,
                &format!("{} requires {key} {rule}", m.id),
            ));
        }
        for (key, rule) in m.breaks.iter().chain(&m.conflicts) {
            if issues.len() >= 128 {
                return;
            }
            if versions
                .get(key)
                .is_some_and(|v| satisfies(v, rule) == Some(true))
            {
                issues.push(Issue::warning(
                    "MOD_CONFLICT",
                    &format!("{} conflicts with {key} {rule}", m.id),
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn conservative_predicates() {
        assert_eq!(
            satisfies("1.21.8", &json!([">=1.22", "1.21.x"])),
            Some(true)
        );
        assert_eq!(satisfies("1.21.8", &json!(">=1.20 <1.21.8")), Some(false));
        assert_eq!(satisfies("1.21.8", &json!("~1.21.6")), Some(true));
        assert_eq!(satisfies("21", &json!(">=17")), Some(true));
        for unknown in [
            json!(">=1.21.8- <1.21.9-"),
            json!([">2", "<snapshot"]),
            json!("1.2.3.4.5.*"),
        ] {
            assert_eq!(satisfies("1.21.8", &unknown), None)
        }
    }
}
