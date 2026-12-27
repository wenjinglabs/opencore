use super::*;
use opencore_loaders::LoaderProfile;

fn coordinate(value: &str) -> bool {
    (1..=64).contains(&value.len())
        && value.starts_with(|c: char| c.is_ascii_digit())
        && !value.contains("..")
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(&b))
}

fn latest(json: &str) -> Option<String> {
    let rows: Vec<serde_json::Value> = serde_json::from_str(json).ok()?;
    rows.iter()
        .filter_map(|row| {
            let v = row["loader"]["version"].as_str()?;
            let parts: Vec<u32> = v
                .split('.')
                .map(str::parse)
                .collect::<Result<_, _>>()
                .ok()?;
            (parts.len() == 3 && coordinate(v)).then_some((parts, v))
        })
        .max()
        .map(|(_, v)| v.to_owned())
}

pub(super) async fn profile(
    client: &Downloader,
    game: &str,
    requested: Option<&str>,
    target: &PlatformTarget,
) -> Result<(String, LoaderProfile), OrchestratorError> {
    let invalid = || OrchestratorError::Invalid("Invalid or missing Quilt loader profile".into());
    if !coordinate(game) {
        return Err(invalid());
    }
    let base = format!("https://meta.quiltmc.org/v3/versions/loader/{game}");
    let version = match requested {
        Some(v) if coordinate(v) => v.to_owned(),
        Some(_) => return Err(invalid()),
        None => latest(&client.fetch_text(&base).await?).ok_or_else(invalid)?,
    };
    let raw = client
        .fetch_text(&format!("{base}/{version}/profile/json"))
        .await?;
    let profile = LoaderProfile::parse_fabric_profile_json(&raw, target)?;
    if profile.inherits_from != game
        || profile.id != format!("quilt-loader-{version}-{game}")
        || profile.main_class != "org.quiltmc.loader.impl.launch.knot.KnotClient"
        || !profile
            .libraries
            .iter()
            .any(|l| l.name == format!("org.quiltmc:quilt-loader:{version}"))
    {
        return Err(invalid());
    }
    Ok((version, profile))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn skips_prereleases_and_compares_numbers() {
        assert_eq!(latest(r#"[{"loader":{"version":"0.9.1"}},{"loader":{"version":"0.27.1"}},{"loader":{"version":"0.28.0-beta.1"}}]"#).as_deref(), Some("0.27.1"));
        assert!(!coordinate("1.2.3/../../bad"));
    }
    #[tokio::test]
    #[ignore = "contacts Quilt Meta"]
    async fn live_profile() {
        let client = Downloader::with_default_config().unwrap();
        let target = PlatformTarget::android_native();
        let (version, p) = profile(&client, "1.20.1", None, &target).await.unwrap();
        let files = p
            .resolve_libraries(&target, "https://maven.fabricmc.net/")
            .unwrap();
        assert!(files
            .iter()
            .any(|f| f.url.ends_with(&format!("quilt-loader-{version}.jar"))));
        assert!(files.iter().any(|f| f.path.ends_with("hashed-1.20.1.jar")));
        println!("{}", p.id);
    }
}
