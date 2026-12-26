//! Advisory only. A loader may apply overrides, aliases or its own version grammar.
use super::Issue;
use opencore_instance::InstanceMetadata;
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::fs::{self, File};
use std::io::{Cursor, Read, Seek};
use std::path::Path;
use zip::ZipArchive;

#[derive(Deserialize)]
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
#[derive(Deserialize)]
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

pub(super) fn inspect(
    game: &Path,
    instance: &InstanceMetadata,
    java: u32,
    issues: &mut Vec<Issue>,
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
    let fabric = instance.loader.as_deref() == Some("fabric");
    let mut loaded = Vec::new();
    let mut nested = Vec::new();
    let mut metadata_budget = 16_u64 << 20;
    let mut budget = 32_u64 << 20;
    for path in paths {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let Some(mut archive) = File::open(&path).ok().and_then(|f| ZipArchive::new(f).ok()) else {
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
        if (fabric && forge && !has_fabric)
            || (!fabric && has_fabric && !forge)
            || (instance.loader.is_none() && forge)
        {
            issues.push(Issue::warning(
                "LOADER_MISMATCH",
                &format!("Check the mod loader for {name}"),
            ));
        }
        if !fabric || !has_fabric {
            continue;
        }
        let Some(info) = metadata(&mut archive, &mut metadata_budget) else {
            complete = false;
            issues.push(Issue::warning(
                "MOD_METADATA_INVALID",
                &format!("Check fabric.mod.json in {name}"),
            ));
            continue;
        };
        if info.environment == "server" {
            continue;
        }
        // Nested libraries can satisfy dependencies. Read their metadata in
        // memory, never extract mods into the instance or execute their code.
        for file in &info.jars {
            let Some(bytes) = read_entry(&mut archive, &file.file, budget.min(8 << 20)) else {
                complete = false;
                break;
            };
            budget -= bytes.len() as u64;
            if let Some(m) = ZipArchive::new(Cursor::new(bytes))
                .ok()
                .and_then(|mut j| metadata(&mut j, &mut metadata_budget))
            {
                if !m.jars.is_empty() {
                    complete = false
                }
                if m.environment != "server" {
                    nested.push(m)
                }
            } else {
                complete = false
            }
        }
        loaded.push((name, info));
    }
    if !fabric {
        return;
    }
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
    for m in loaded.iter().map(|(_, m)| m).chain(&nested) {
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
