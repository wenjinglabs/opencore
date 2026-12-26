//! x86_64 BALANCED launch policy. All memory amounts below are in MiB.
use std::{fs, path::Path};

use opencore_launch::LaunchInputs;
use serde::Deserialize;

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct DeviceMemory {
    total_mb: u32,
    available_mb: u32,
    threshold_mb: u32,
    low: bool,
    processors: u32,
}

#[derive(Default)]
struct Pack {
    jars: u32,
    bytes: u64,
}

impl Pack {
    // Read only top-level regular files. Never decompress JARs, follow symlinks
    // or walk trees in a host-supplied game directory on the launch path.
    fn scan(game: &Path) -> Option<Self> {
        if !fs::symlink_metadata(game).ok()?.is_dir() {
            return None;
        }
        let path = game.join("mods");
        match fs::symlink_metadata(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(Self::default()),
            Ok(meta) if meta.is_dir() => {}
            _ => return None,
        }
        let mut pack = Self::default();
        for entry in fs::read_dir(path).ok()?.take(4096) {
            let entry = entry.ok()?;
            let name = entry.file_name();
            if name.as_encoded_bytes().first() == Some(&b'.')
                || !Path::new(&name)
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("jar"))
            {
                continue;
            }
            let meta = entry.metadata().ok()?;
            if meta.is_file() {
                pack.jars += 1;
                pack.bytes = pack.bytes.saturating_add(meta.len());
            }
        }
        Some(pack)
    }

    // Count approximates class-loading overhead. Size also catches a few
    // content-heavy mods. These are ceilings, never allocations at startup.
    fn target(&self) -> u32 {
        match (self.jars, self.bytes >> 20) {
            (300.., _) | (_, 512..) => 4096,
            (150.., _) | (_, 192..) => 3072,
            (60.., _) | (_, 64..) => 2048,
            (1.., _) => 1536,
            _ => 1024,
        }
    }
}

impl DeviceMemory {
    fn valid(&self) -> bool {
        self.total_mb > 0 && self.available_mb <= self.total_mb && self.threshold_mb < self.total_mb
    }

    // Keep the existing 1 GiB fallback on constrained devices. Raising a ceiling
    // must leave room for Android, native libraries, graphics and launcher UI.
    fn budget(&self, pack: &Pack) -> u32 {
        let reserve = self.threshold_mb.saturating_add(512).max(768);
        let spare = self.available_mb.saturating_sub(reserve);
        if self.low || !self.valid() {
            return 1024;
        }
        let limit = (self.total_mb / 2).min(spare) / 256 * 256;
        pack.target().min(limit).max(1024)
    }

    pub(super) fn apply(&self, inputs: &mut LaunchInputs, game: &Path) {
        let args: Vec<_> = inputs
            .jvm_args
            .iter()
            .chain(&inputs.extra_jvm_args)
            .map(String::as_str)
            .collect();
        let (heap, flags) = self.plan(inputs.memory_mb, &args, game);
        inputs.memory_mb = heap;
        inputs.extra_jvm_args.extend(flags);
    }

    fn plan(&self, heap: Option<u32>, args: &[&str], game: &Path) -> (Option<u32>, Vec<String>) {
        let mut flags = Vec::new();
        let has = |prefix: &str| args.iter().any(|a| a.starts_with(prefix));
        if !args.contains(&"-XX:+UseG1GC")
            || args.iter().any(|a| {
                *a == "-XX:-UseG1GC"
                    || (a.starts_with("-XX:+Use") && a.ends_with("GC") && *a != "-XX:+UseG1GC")
            })
        {
            return (heap, flags);
        }
        let custom = [
            "-Xmx",
            "-Xms",
            "-Xmn",
            "-XX:MaxHeapSize=",
            "-XX:InitialHeapSize=",
            "-XX:MinHeapSize=",
            "-XX:NewSize=",
            "-XX:NewRatio=",
            "-XX:MaxNewSize=",
            "-XX:G1NewSizePercent=",
            "-XX:G1MaxNewSizePercent=",
            "-XX:MaxRAMPercentage=",
            "-XX:InitialRAMPercentage=",
            "-XX:+AlwaysPreTouch",
        ]
        .into_iter()
        .any(has);
        let opt_in = args
            .iter()
            .rev()
            .find_map(|a| a.strip_prefix("-Dopencore.optimizer.compactHeap="));
        // A host-specified cap is a hard boundary and needs an explicit opt-in.
        let auto = !custom && heap.is_none();
        let opted_in = !custom && matches!(heap, Some(768..=1024)) && opt_in == Some("true");
        let pack = if (auto || opted_in) && self.valid() {
            Pack::scan(game)
        } else {
            None
        };
        let cap = heap.or_else(|| pack.as_ref().map(|p| self.budget(p)));
        let compact = opted_in || (auto && cap == Some(1024) && opt_in.is_none_or(|v| v == "true"));
        let mut min_free = 15;
        if compact {
            let young = if let Some(pack) = pack {
                // Limit burst allocations and leave enough slack for G1 to finish
                // concurrent marking before another cycle starts. No fixed nursery,
                // forced collections, adaptive IHOP override or tiered JIT limit.
                let pressure =
                    self.low || self.available_mb < self.threshold_mb.saturating_add(512);
                min_free = if pressure { 20 } else { 22 };
                let initial = if pressure {
                    64
                } else if pack.target() >= 2048 {
                    128
                } else {
                    96
                };
                flags.push(format!("-XX:InitialHeapSize={initial}m"));
                if !has("-XX:G1HeapWastePercent=") {
                    flags.push("-XX:G1HeapWastePercent=3".into());
                }
                if (3..=6).contains(&self.processors)
                    && !has("-XX:ConcGCThreads=")
                    && !has("-XX:ParallelGCThreads=")
                    && !has("-XX:ActiveProcessorCount=")
                {
                    flags.push("-XX:ConcGCThreads=1".into());
                }
                48
            } else {
                96
            };
            flags.push(format!("-XX:MaxNewSize={young}m"));
            if !has("-XX:-UseStringDeduplication") && !has("-XX:+UseStringDeduplication") {
                flags.push("-XX:+UseStringDeduplication".into());
            }
        }
        if !has("-XX:MinHeapFreeRatio=") && !has("-XX:MaxHeapFreeRatio=") {
            flags.push(format!("-XX:MinHeapFreeRatio={min_free}"));
            flags.push("-XX:MaxHeapFreeRatio=35".into());
        }
        (cap, flags)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const G1: &str = "-XX:+UseG1GC";
    const COMPACT: &str = "-Dopencore.optimizer.compactHeap=true";

    fn small() -> DeviceMemory {
        DeviceMemory {
            total_mb: 1987,
            available_mb: 1100,
            threshold_mb: 128,
            processors: 6,
            low: false,
        }
    }

    #[test]
    fn reserve_and_pack_cost_bound_the_automatic_cap() {
        let mut device = DeviceMemory {
            total_mb: 8192,
            available_mb: 6400,
            threshold_mb: 256,
            ..small()
        };
        for (jars, mb, expected) in [
            (0, 0, 1024),
            (8, 8, 1536),
            (60, 12, 2048),
            (152, 14, 3072),
            (20, 220, 3072),
            (301, 200, 4096),
            (50, 513, 4096),
        ] {
            let pack = Pack {
                jars,
                bytes: mb << 20,
            };
            assert_eq!(device.budget(&pack), expected);
            assert_eq!(small().budget(&pack), 1024);
        }
        let large = Pack {
            jars: 400,
            ..Default::default()
        };
        device.available_mb = 2900;
        assert_eq!(device.budget(&large), 2048);
        device.threshold_mb = 700;
        assert_eq!(device.budget(&large), 1536);
        device.low = true;
        assert_eq!(device.budget(&large), 1024);
        device.low = false;
        device.available_mb = 1;
        assert_eq!(device.budget(&large), 1024);
    }

    #[test]
    fn compact_uses_elastic_young_gen_and_keeps_the_requested_limit() {
        let device = small();
        let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        for cap in [768, 896, 1024] {
            let (heap, flags) = device.plan(Some(cap), &[G1, COMPACT], &game);
            assert_eq!(heap, Some(cap));
            for expected in [
                "-XX:MaxNewSize=48m",
                "-XX:+UseStringDeduplication",
                "-XX:ConcGCThreads=1",
                "-XX:InitialHeapSize=96m",
                "-XX:G1HeapWastePercent=3",
            ] {
                assert!(flags.iter().any(|s| s == expected));
            }
            assert!(!flags
                .iter()
                .any(|a| a.starts_with("-X") && !a.starts_with("-XX:")));
        }
        let pressured = DeviceMemory {
            low: true,
            ..small()
        };
        let (heap, flags) = pressured.plan(None, &[G1], &game);
        assert_eq!(heap, Some(1024));
        assert!(flags.contains(&"-XX:InitialHeapSize=64m".into()));
        for heap in [Some(512), Some(1280)] {
            assert_eq!(
                device.plan(heap, &[G1, COMPACT], &game),
                device.plan(heap, &[G1], &game)
            );
        }
        assert_eq!(device.plan(Some(1024), &[G1], &game).1.len(), 2);
    }

    #[test]
    fn explicit_host_or_profile_options_win() {
        let device = small();
        let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let plan = |opts: &[&str]| device.plan(Some(1024), opts, &game).1;
        for arg in [
            "-Xmx2g",
            "-Xms1g",
            "-Xmn128m",
            "-XX:MaxHeapSize=2g",
            "-XX:NewRatio=2",
            "-XX:NewSize=32m",
            "-XX:MaxNewSize=96m",
            "-XX:G1NewSizePercent=10",
            "-XX:G1MaxNewSizePercent=30",
            "-Dopencore.optimizer.compactHeap=false",
        ] {
            assert_eq!(plan(&[G1, COMPACT, arg]), plan(&[G1]), "{arg}");
        }
        for arg in ["-XX:+UseSerialGC", "-XX:-UseG1GC", "-XX:+UseZGC"] {
            assert!(plan(&[G1, COMPACT, arg]).is_empty());
        }
        let args = plan(&[
            G1,
            COMPACT,
            "-XX:MaxHeapFreeRatio=10",
            "-XX:-UseStringDeduplication",
            "-XX:ParallelGCThreads=2",
            "-XX:G1HeapWastePercent=8",
        ]);
        assert_eq!(args, ["-XX:InitialHeapSize=96m", "-XX:MaxNewSize=48m"]);
        let (_, flags) = device.plan(None, &[G1, "-Xmx2g"], &game);
        assert_eq!(flags, plan(&[G1]));
    }

    #[test]
    fn unusable_directory_or_opt_out_does_not_trigger_new_tuning() {
        let device = small();
        let path_is_file = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        let (cap, flags) = device.plan(None, &[G1], &path_is_file);
        assert_eq!(cap, None);
        assert_eq!(flags.len(), 2);
        let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let (cap, flags) =
            device.plan(None, &[G1, "-Dopencore.optimizer.compactHeap=false"], &game);
        assert_eq!(cap, Some(1024));
        assert_eq!(flags.len(), 2);
    }

    #[test]
    fn missing_android_snapshot_preserves_previous_defaults() {
        let device = DeviceMemory::default();
        let (heap, flags) = device.plan(None, &[G1], Path::new("."));
        assert_eq!(heap, None);
        assert_eq!(
            flags,
            ["-XX:MinHeapFreeRatio=15", "-XX:MaxHeapFreeRatio=35"]
        );
        let (_, flags) = device.plan(Some(1024), &[G1, COMPACT], Path::new("."));
        assert!(flags.contains(&"-XX:MaxNewSize=96m".into()));
    }
}
