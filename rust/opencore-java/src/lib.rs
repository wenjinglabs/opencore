//! Minecraft Java version requirements and extracted runtime JRE discovery.

use std::path::{Path, PathBuf};

pub fn default_java_major(mc_version: &str) -> Option<u32> {
    let release = mc_version.split(['-', '+']).next()?;
    let mut parts = release.split('.');
    let major: u32 = parts.next()?.parse().ok()?;
    if major > 1 {
        return Some(25);
    }
    let minor: u32 = parts.next()?.parse().ok()?;
    let patch: u32 = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    if minor >= 21 || (minor == 20 && patch >= 5) {
        Some(21)
    } else {
        Some(17)
    }
}

pub fn mc_version_at_least(version: &str, threshold: &str) -> bool {
    fn parts(value: &str) -> Vec<u32> {
        value
            .split(['-', '+'])
            .next()
            .unwrap_or(value)
            .split('.')
            .map(|part| {
                part.chars()
                    .take_while(char::is_ascii_digit)
                    .collect::<String>()
                    .parse()
                    .unwrap_or(0)
            })
            .collect()
    }
    let left = parts(version);
    let right = parts(threshold);
    for index in 0..left.len().max(right.len()) {
        let a = left.get(index).copied().unwrap_or(0);
        let b = right.get(index).copied().unwrap_or(0);
        if a != b {
            return a > b;
        }
    }
    true
}

pub fn discover_extracted_java(
    runtime_root: &Path,
    preferred_major: Option<u32>,
) -> Option<PathBuf> {
    let extracted = runtime_root.join("extracted");
    let order: Vec<&str> = match preferred_major {
        Some(17) => vec!["jre-17", "jre-21", "jre-25"],
        Some(21) => vec!["jre-21", "jre-25", "jre-17"],
        Some(25) => vec!["jre-25", "jre-21", "jre-17"],
        _ => vec!["jre-21", "jre-17", "jre-25"],
    };
    for key in order {
        let jre_home = extracted.join(key);
        let candidate = jre_home.join("bin").join("java");
        if candidate.is_file() {
            return Some(candidate);
        }
        let lib_jli = jre_home.join("lib").join("libjli.so");
        if lib_jli.is_file() {
            return Some(candidate);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::default_java_major;

    #[test]
    fn release_qualifiers_do_not_change_java_selection() {
        for (release, expected) in [
            ("1.20.4+build", 17),
            ("1.20.5-rc1", 21),
            ("1.20.10", 21),
            ("1.21-pre2", 21),
            ("26.1-snapshot-2", 25),
            ("26.3+test", 25),
        ] {
            assert_eq!(default_java_major(release), Some(expected), "{release}");
        }
        assert_eq!(default_java_major("unknown"), None);
    }
}
