//! Only consume an adapter path offered by the host. Packs cannot opt themselves in.
const MOD: &str = "-Dopencore.openbridge.gameMod=";
const FABRIC: &str = "-Dfabric.addMods=";

pub(crate) fn activate(
    args: &mut Vec<String>,
    minecraft: &str,
    loader: Option<&str>,
    loader_version: Option<&str>,
    abi: Option<&str>,
    main_class: &str,
) {
    let Some(idx) = args.iter().position(|a| a.starts_with(MOD)) else {
        return;
    };
    let offered = args.remove(idx);
    let path = &offered[MOD.len()..];
    if minecraft != "1.21.8"
        || loader != Some("fabric")
        || loader_version != Some("0.16.14")
        || abi != Some("x86_64")
        || main_class != "net.fabricmc.loader.impl.launch.knot.KnotClient"
        || !path.starts_with('/')
        || path.contains([':', '\n', '\r'])
        || !path.ends_with("/openbridge-game-1.0.0.jar")
    {
        return;
    }
    // Append to the existing host API jar declaration. The Android classpath
    // separator is ':' even when this planner is unit-tested on Windows.
    if let Some(entry) = args.iter_mut().rev().find(|s| s.starts_with(FABRIC)) {
        let paths = &entry[FABRIC.len()..];
        if paths
            .split(':')
            .any(|p| p.ends_with("/openbridge-api-1.0.0.jar"))
            && !paths.split(':').any(|p| p == path)
        {
            entry.push(':');
            entry.push_str(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const KNOT: &str = "net.fabricmc.loader.impl.launch.knot.KnotClient";
    const PATH: &str = "/files/openbridge-game-1.0.0.jar";
    const API: &str = "-Dfabric.addMods=/extra.jar:/files/openbridge-api-1.0.0.jar";
    #[test]
    fn adapter_requires_explicit_offer_and_exact_runtime() {
        let mut args = vec![API.into(), format!("{MOD}{PATH}")];
        activate(
            &mut args,
            "1.21.8",
            Some("fabric"),
            Some("0.16.14"),
            Some("x86_64"),
            KNOT,
        );
        assert_eq!(args, [format!("{API}:{PATH}")]);
        args.push(format!("{MOD}{PATH}"));
        activate(
            &mut args,
            "1.21.8",
            Some("fabric"),
            Some("0.16.14"),
            Some("x86_64"),
            KNOT,
        );
        assert_eq!(args, [format!("{API}:{PATH}")]);
        let mut previous = vec![API.into(), format!("{MOD}{PATH}")];
        activate(
            &mut previous,
            "1.21.8",
            Some("fabric"),
            Some("0.16.13"),
            Some("x86_64"),
            KNOT,
        );
        assert_eq!(previous, [API]);
        for (mc, loader, abi, main) in [
            ("1.21.7", "fabric", "x86_64", KNOT),
            ("1.21.8", "forge", "x86_64", KNOT),
            ("1.21.8", "fabric", "unknown", KNOT),
            ("1.21.8", "fabric", "x86_64", "other"),
        ] {
            let mut other = vec![API.into(), format!("{MOD}{PATH}")];
            activate(
                &mut other,
                mc,
                Some(loader),
                Some("0.16.14"),
                Some(abi),
                main,
            );
            assert_eq!(other, [API]);
        }
    }

    #[test]
    fn no_injection_without_bridge_or_with_a_list_as_path() {
        for original in [API, "-Dfabric.addMods=/custom.jar"] {
            for offer in [
                "",
                "/bad.jar:/files/openbridge-game-1.0.0.jar",
                "relative.jar",
            ] {
                let mut args = vec![original.into(), format!("{MOD}{offer}")];
                activate(
                    &mut args,
                    "1.21.8",
                    Some("fabric"),
                    Some("0.16.14"),
                    Some("x86_64"),
                    KNOT,
                );
                assert_eq!(args, [original]);
            }
        }
        let mut args = vec![format!("{MOD}{PATH}")];
        activate(
            &mut args,
            "1.21.8",
            Some("fabric"),
            Some("0.16.14"),
            Some("x86_64"),
            KNOT,
        );
        assert!(args.is_empty());
    }
}
