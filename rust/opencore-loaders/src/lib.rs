//! Fabric Meta, Forge 1.20.1+ and NeoForge profile/installer planning.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use thiserror::Error;
use zip::ZipArchive;

use opencore_mojang::{
    is_supported_mc_version, Library, ManifestError, MavenCoordinate, MojangVersionJson,
    PlannedFile, PlatformTarget,
};

#[derive(Debug, Error)]
pub enum LoaderError {
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("manifest error: {0}")]
    Manifest(#[from] ManifestError),
    #[error("unsupported Minecraft version: {0} (requires 1.20.1+)")]
    UnsupportedMinecraftVersion(String),
    #[error("unsupported loader: {0}")]
    UnsupportedLoader(String),
    #[error("invalid loader manifest: {0}")]
    Invalid(String),
}

#[derive(Debug, Clone)]
pub struct LoaderProfile {
    pub id: String,
    pub inherits_from: String,
    pub main_class: String,
    pub libraries: Vec<Library>,
    pub jvm_args: Vec<String>,
    pub game_args: Vec<String>,
}

impl LoaderProfile {
    pub fn parse_fabric_profile_json(
        json: &str,
        target: &PlatformTarget,
    ) -> Result<Self, LoaderError> {
        let version = MojangVersionJson::parse(json)?;
        let inherits_from = version
            .inherits_from
            .clone()
            .ok_or_else(|| LoaderError::Invalid("missing inheritsFrom".to_string()))?;
        Ok(Self {
            id: version.id.clone(),
            inherits_from,
            main_class: version.main_class.clone(),
            libraries: version.libraries.clone(),
            jvm_args: version.resolve_jvm_args(target),
            game_args: version.resolve_game_args(target),
        })
    }

    pub fn resolve_libraries(
        &self,
        target: &PlatformTarget,
        library_repository: &str,
    ) -> Result<Vec<PlannedFile>, LoaderError> {
        let mut seen = std::collections::HashSet::new();
        let mut out = Vec::new();
        for library in &self.libraries {
            for file in library.resolve(target, library_repository)? {
                if seen.insert(file.path.clone()) {
                    out.push(file);
                }
            }
        }
        Ok(out)
    }
}

// ---------------------------------------------------------------------------
// Fabric Meta
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
struct FabricLoaderInfoRaw {
    version: String,
    #[serde(default)]
    maven: Option<String>,
    #[serde(default)]
    stable: bool,
}

#[derive(Debug, Clone, Deserialize)]
struct FabricIntermediaryRaw {
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    maven: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum FabricMainClassRaw {
    Split { client: String },
    Single(String),
}

impl FabricMainClassRaw {
    fn into_client(self) -> String {
        match self {
            Self::Split { client } => client,
            Self::Single(main) => main,
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
struct FabricLibrariesRaw {
    #[serde(default)]
    common: Vec<Library>,
    #[serde(default)]
    client: Vec<Library>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct FabricLauncherMetaRaw {
    main_class: FabricMainClassRaw,
    #[serde(default)]
    libraries: FabricLibrariesRaw,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct FabricMetaEntryRaw {
    loader: FabricLoaderInfoRaw,
    #[serde(default)]
    intermediary: Option<FabricIntermediaryRaw>,
    #[serde(default)]
    launcher_meta: Option<FabricLauncherMetaRaw>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FabricLoaderVersion {
    pub version: String,
    pub stable: bool,
    pub intermediary_version: Option<String>,
}

/// Parses Fabric Meta `/v2/versions/loader/{game_version}` JSON.
pub fn parse_fabric_loader_versions(json: &str) -> Result<Vec<FabricLoaderVersion>, LoaderError> {
    let entries: Vec<FabricMetaEntryRaw> = serde_json::from_str(json)?;
    Ok(entries
        .into_iter()
        .map(|entry| FabricLoaderVersion {
            version: entry.loader.version,
            stable: entry.loader.stable,
            intermediary_version: entry
                .intermediary
                .and_then(|intermediary| intermediary.version),
        })
        .collect())
}

/// Picks the newest matching Fabric loader from meta JSON (`prefer_stable`
/// falls back to unstable when no stable build exists).
pub fn pick_fabric_loader_version(
    json: &str,
    prefer_stable: bool,
) -> Result<FabricLoaderVersion, LoaderError> {
    let versions = parse_fabric_loader_versions(json)?;
    if versions.is_empty() {
        return Err(LoaderError::Invalid(
            "Fabric meta returned no loader versions".to_string(),
        ));
    }
    if prefer_stable {
        if let Some(stable) = versions.iter().find(|version| version.stable) {
            return Ok(stable.clone());
        }
    }
    Ok(versions[0].clone())
}

/// Builds a Fabric loader profile from Fabric Meta loader JSON.
pub fn fabric_profile_from_meta(
    game_version: &str,
    loader_version: Option<&str>,
    meta_json: &str,
) -> Result<LoaderProfile, LoaderError> {
    if !is_supported_mc_version(game_version) {
        return Err(LoaderError::UnsupportedMinecraftVersion(
            game_version.to_string(),
        ));
    }
    let entries: Vec<FabricMetaEntryRaw> = serde_json::from_str(meta_json)?;
    let entry = match loader_version {
        Some(requested) => entries
            .into_iter()
            .find(|entry| entry.loader.version == requested)
            .ok_or_else(|| {
                LoaderError::Invalid(format!("Fabric loader {requested} not found in meta"))
            })?,
        None => entries.into_iter().next().ok_or_else(|| {
            LoaderError::Invalid("Fabric meta returned no loader versions".to_string())
        })?,
    };
    let loader_version = entry.loader.version.clone();
    let loader_maven = entry.loader.maven.clone();
    let intermediary_maven = entry
        .intermediary
        .as_ref()
        .and_then(|item| item.maven.clone());
    let launcher_meta = entry
        .launcher_meta
        .ok_or_else(|| LoaderError::Invalid("Fabric meta entry has no launcherMeta".to_string()))?;
    let mut libraries = launcher_meta.libraries.common;
    libraries.extend(launcher_meta.libraries.client);
    for coord in [loader_maven, intermediary_maven].into_iter().flatten() {
        if !libraries.iter().any(|lib| lib.name == coord) {
            libraries.push(Library {
                name: coord,
                downloads: None,
                rules: None,
                natives: None,
                url: Some("https://maven.fabricmc.net/".to_string()),
                sha1: None,
                size: None,
            });
        }
    }
    Ok(LoaderProfile {
        id: format!("fabric-loader-{loader_version}-{game_version}"),
        inherits_from: game_version.to_string(),
        main_class: launcher_meta.main_class.into_client(),
        libraries,
        jvm_args: Vec::new(),
        game_args: Vec::new(),
    })
}

// ---------------------------------------------------------------------------
// Forge / NeoForge
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoaderDistribution {
    MinecraftForge,
    NeoForge,
}

impl LoaderDistribution {
    pub fn maven_base(self) -> &'static str {
        match self {
            Self::MinecraftForge => "https://maven.minecraftforge.net/",
            Self::NeoForge => "https://maven.neoforged.net/releases/",
        }
    }

    pub fn installer_url(self, mc_version: &str, loader_version: &str) -> String {
        match self {
            Self::MinecraftForge => format!(
                "{}net/minecraftforge/forge/{mc_version}-{loader_version}/forge-{mc_version}-{loader_version}-installer.jar",
                self.maven_base()
            ),
            Self::NeoForge => format!(
                "{}net/neoforged/neoforge/{loader_version}/neoforge-{loader_version}-installer.jar",
                self.maven_base()
            ),
        }
    }
}

/// A resolved client/server Forge or NeoForge processor ready to execute with a JRE.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedProcessor {
    pub jar: PathBuf,
    pub main_class: String,
    pub classpath: Vec<PathBuf>,
    pub args: Vec<String>,
    /// Expected output file path -> lowercase hex SHA-1 digest.
    pub outputs: BTreeMap<PathBuf, String>,
}

/// Reads the `Main-Class` attribute from a jar's `META-INF/MANIFEST.MF`,
/// handling RFC-822 folded continuation lines.
pub fn read_jar_main_class(jar_path: &Path) -> Result<String, LoaderError> {
    let file = File::open(jar_path).map_err(|err| {
        LoaderError::Invalid(format!(
            "cannot open processor jar {}: {err}",
            jar_path.display()
        ))
    })?;
    let mut zip = ZipArchive::new(file).map_err(|err| {
        LoaderError::Invalid(format!("invalid jar archive {}: {err}", jar_path.display()))
    })?;
    let mut manifest = zip.by_name("META-INF/MANIFEST.MF").map_err(|err| {
        LoaderError::Invalid(format!(
            "missing META-INF/MANIFEST.MF in {}: {err}",
            jar_path.display()
        ))
    })?;
    let mut text = String::new();
    manifest.read_to_string(&mut text).map_err(|err| {
        LoaderError::Invalid(format!(
            "cannot read manifest in {}: {err}",
            jar_path.display()
        ))
    })?;
    parse_manifest_main_class(&text).ok_or_else(|| {
        LoaderError::Invalid(format!(
            "Main-Class missing in META-INF/MANIFEST.MF of {}",
            jar_path.display()
        ))
    })
}

fn parse_manifest_main_class(manifest: &str) -> Option<String> {
    let mut unfolded: Vec<String> = Vec::new();
    for raw_line in manifest.lines() {
        let line = raw_line.trim_end_matches('\r');
        if let Some(rest) = line.strip_prefix(' ') {
            if let Some(prev) = unfolded.last_mut() {
                prev.push_str(rest);
            }
        } else {
            unfolded.push(line.to_string());
        }
    }
    for line in unfolded {
        if let Some((key, value)) = line.split_once(':') {
            if key.eq_ignore_ascii_case("Main-Class") {
                let main = value.trim();
                if !main.is_empty() {
                    return Some(main.to_string());
                }
            }
        }
    }
    None
}

/// Resolves Forge/NeoForge `install_profile.json` processors for `side` (`"client"` or `"server"`).
///
/// Expands `{KEY}` data tokens and `[group:artifact:version(:classifier)(@ext)]`
/// Maven coordinates, and discovers each processor jar's `Main-Class`.
pub fn resolve_forge_processors(
    profile: &ForgeInstallProfile,
    libraries_dir: &Path,
    installer_extract_dir: &Path,
    installer_jar: &Path,
    minecraft_jar: &Path,
    side: &str,
) -> Result<Vec<ResolvedProcessor>, LoaderError> {
    profile.validate()?;
    let mut data_vars: BTreeMap<String, String> = BTreeMap::new();
    data_vars.insert("SIDE".to_string(), side.to_string());
    data_vars.insert(
        "MINECRAFT_JAR".to_string(),
        minecraft_jar.to_string_lossy().into_owned(),
    );
    data_vars.insert(
        "INSTALLER".to_string(),
        installer_jar.to_string_lossy().into_owned(),
    );
    data_vars.insert(
        "ROOT".to_string(),
        libraries_dir
            .parent()
            .unwrap_or(libraries_dir)
            .to_string_lossy()
            .into_owned(),
    );

    for (key, entry) in &profile.data {
        let raw = if side == "server" {
            &entry.server
        } else {
            &entry.client
        };
        if raw.is_empty() {
            continue;
        }
        let resolved =
            resolve_processor_token(raw, &data_vars, libraries_dir, installer_extract_dir)?;
        data_vars.insert(key.clone(), resolved);
    }

    let mut resolved_list = Vec::new();
    for processor in &profile.processors {
        if let Some(sides) = &processor.sides {
            if !sides.iter().any(|candidate| candidate == side) {
                continue;
            }
        }
        let jar_coord = MavenCoordinate::parse(&processor.jar)?;
        let jar_path = libraries_dir.join(jar_coord.path());
        let main_class = read_jar_main_class(&jar_path)?;

        let mut classpath = Vec::with_capacity(processor.classpath.len() + 1);
        classpath.push(jar_path.clone());
        for coord_str in &processor.classpath {
            let coord = MavenCoordinate::parse(coord_str)?;
            let cp_jar = libraries_dir.join(coord.path());
            if !classpath.contains(&cp_jar) {
                classpath.push(cp_jar);
            }
        }

        let mut args = Vec::with_capacity(processor.args.len());
        for arg in &processor.args {
            args.push(resolve_processor_token(
                arg,
                &data_vars,
                libraries_dir,
                installer_extract_dir,
            )?);
        }

        let mut outputs = BTreeMap::new();
        if let Some(raw_outputs) = &processor.outputs {
            for (raw_path, raw_sha) in raw_outputs {
                let path_str = resolve_processor_token(
                    raw_path,
                    &data_vars,
                    libraries_dir,
                    installer_extract_dir,
                )?;
                let sha_str = resolve_processor_token(
                    raw_sha,
                    &data_vars,
                    libraries_dir,
                    installer_extract_dir,
                )?;
                outputs.insert(PathBuf::from(path_str), sha_str.trim().to_ascii_lowercase());
            }
        }

        resolved_list.push(ResolvedProcessor {
            jar: jar_path,
            main_class,
            classpath,
            args,
            outputs,
        });
    }
    Ok(resolved_list)
}

fn resolve_processor_token(
    raw: &str,
    data_vars: &BTreeMap<String, String>,
    libraries_dir: &Path,
    installer_extract_dir: &Path,
) -> Result<String, LoaderError> {
    if raw.len() >= 2 && raw.starts_with('\'') && raw.ends_with('\'') {
        return Ok(raw[1..raw.len() - 1].to_string());
    }
    if raw.starts_with('[') && raw.ends_with(']') && raw.len() > 2 {
        let coord = MavenCoordinate::parse(&raw[1..raw.len() - 1])?;
        return Ok(libraries_dir
            .join(coord.path())
            .to_string_lossy()
            .into_owned());
    }
    if raw.starts_with('/') {
        let rel = raw.trim_start_matches('/');
        if rel.is_empty() || rel.contains("..") || rel.contains('\\') {
            return Err(LoaderError::Invalid(format!(
                "unsafe processor data path: {raw}"
            )));
        }
        return Ok(installer_extract_dir
            .join(rel)
            .to_string_lossy()
            .into_owned());
    }
    if raw.starts_with('{') && raw.ends_with('}') && raw.len() > 2 {
        let key = &raw[1..raw.len() - 1];
        return data_vars
            .get(key)
            .cloned()
            .ok_or_else(|| LoaderError::Invalid(format!("unresolved processor token: {raw}")));
    }
    // Expand inline `{KEY}` references inside composite argument strings.
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let Some(end) = after.find('}') else {
            out.push('{');
            rest = after;
            continue;
        };
        let key = &after[..end];
        let value = data_vars.get(key).ok_or_else(|| {
            LoaderError::Invalid(format!("unresolved processor token {{{key}}} in {raw}"))
        })?;
        out.push_str(value);
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ProcessorData {
    #[serde(default)]
    pub client: String,
    #[serde(default)]
    pub server: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Processor {
    #[serde(default)]
    pub sides: Option<Vec<String>>,
    pub jar: String,
    #[serde(default)]
    pub classpath: Vec<String>,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub outputs: Option<BTreeMap<String, String>>,
}

/// Modern Forge/NeoForge `install_profile.json` (installer spec version 1).
#[derive(Debug, Clone, Deserialize)]
pub struct ForgeInstallProfile {
    #[serde(default)]
    pub spec: u32,
    #[serde(default)]
    pub profile: Option<String>,
    pub version: String,
    pub minecraft: String,
    #[serde(default)]
    pub json: Option<String>,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub libraries: Vec<Library>,
    #[serde(default)]
    pub processors: Vec<Processor>,
    #[serde(default)]
    pub data: BTreeMap<String, ProcessorData>,
    #[serde(default)]
    pub mirrors: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForgeInstallPlan {
    pub minecraft_version: String,
    pub loader_version: String,
    pub version_json: Option<String>,
    pub path: Option<String>,
    pub files: Vec<PlannedFile>,
    pub processors: Vec<Processor>,
    pub data: BTreeMap<String, ProcessorData>,
    pub mirrors: Vec<String>,
}

impl ForgeInstallProfile {
    pub fn parse(json: &str) -> Result<Self, LoaderError> {
        Ok(serde_json::from_str(json)?)
    }

    pub fn validate(&self) -> Result<(), LoaderError> {
        if self.spec != 1 {
            return Err(LoaderError::UnsupportedLoader(format!(
                "unsupported Forge installer spec: {}",
                self.spec
            )));
        }
        if !is_supported_mc_version(&self.minecraft) {
            return Err(LoaderError::UnsupportedMinecraftVersion(
                self.minecraft.clone(),
            ));
        }
        if self.version.is_empty() {
            return Err(LoaderError::Invalid(
                "Forge installer version is empty".to_string(),
            ));
        }
        Ok(())
    }

    /// Builds the library/processor download plan for a modern Forge or NeoForge installer.
    pub fn plan(
        &self,
        distribution: LoaderDistribution,
        target: &PlatformTarget,
    ) -> Result<ForgeInstallPlan, LoaderError> {
        self.validate()?;
        let repository = distribution.maven_base();
        let mut seen = std::collections::HashSet::new();
        let mut files = Vec::new();
        let mut push = |file: PlannedFile| {
            let path = format!("libraries/{}", file.path);
            if seen.insert(path.clone()) {
                files.push(PlannedFile {
                    path,
                    url: file.url,
                    sha1: file.sha1,
                    size: file.size,
                });
            }
        };

        for library in &self.libraries {
            for file in library.resolve(target, repository)? {
                push(file);
            }
        }
        for processor in &self.processors {
            for coordinate in std::iter::once(&processor.jar).chain(processor.classpath.iter()) {
                let coord = MavenCoordinate::parse(coordinate)?;
                push(PlannedFile {
                    path: coord.path(),
                    url: coord.url(repository),
                    sha1: None,
                    size: None,
                });
            }
        }

        Ok(ForgeInstallPlan {
            minecraft_version: self.minecraft.clone(),
            loader_version: self.version.clone(),
            version_json: self.json.clone(),
            path: self.path.clone(),
            files,
            processors: self.processors.clone(),
            data: self.data.clone(),
            mirrors: self.mirrors.clone(),
        })
    }
}

/// Parses Forge `promotions_slim.json` and returns the recommended (or latest)
/// Forge version for `mc_version`.
pub fn parse_forge_promotions(json: &str, mc_version: &str) -> Result<Option<String>, LoaderError> {
    #[derive(Deserialize)]
    struct PromotionsRaw {
        #[serde(default)]
        promos: BTreeMap<String, String>,
    }
    let raw: PromotionsRaw = serde_json::from_str(json)?;
    Ok(raw
        .promos
        .get(&format!("{mc_version}-recommended"))
        .or_else(|| raw.promos.get(&format!("{mc_version}-latest")))
        .cloned())
}

/// Parses NeoForge version listing JSON (array of strings or `{ "version": ... }` objects).
pub fn parse_neoforge_versions(json: &str) -> Result<Vec<String>, LoaderError> {
    let value: serde_json::Value = serde_json::from_str(json)?;
    let array = if let Some(array) = value.as_array() {
        array
    } else if let Some(array) = value
        .get("versions")
        .and_then(|versions| versions.as_array())
    {
        array
    } else {
        return Err(LoaderError::Invalid(
            "NeoForge versions JSON must be an array".to_string(),
        ));
    };
    let mut out = Vec::with_capacity(array.len());
    for item in array {
        if let Some(version) = item.as_str() {
            out.push(version.to_string());
        } else if let Some(version) = item.get("version").and_then(|version| version.as_str()) {
            out.push(version.to_string());
        } else {
            return Err(LoaderError::Invalid(
                "invalid NeoForge version entry".to_string(),
            ));
        }
    }
    Ok(out)
}

fn neoforge_version_key(version: &str) -> Vec<u64> {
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

/// Returns the NeoForge version prefix for an MC version (e.g. `21.1.` for 1.21.1,
/// `21.0.` for 1.21, `47.1.` for 1.20.1 legacy).
fn neoforge_version_prefix(mc_version: &str) -> Option<String> {
    let mut components = mc_version.split('.');
    let major: u32 = components.next()?.parse().ok()?;
    let minor: u32 = components.next()?.parse().ok()?;
    let patch: u32 = components.next().unwrap_or("0").parse().ok()?;
    if components.next().is_some() {
        return None;
    }
    match major {
        1 if (minor, patch) == (20, 1) => Some("47.1.".to_string()),
        1 if minor >= 20 => Some(format!("{minor}.{patch}.")),
        // Since 26.1, the full game version precedes the NeoForge build number.
        26.. => Some(format!("{major}.{minor}.{patch}.")),
        _ => None,
    }
}

fn pick_highest_neoforge_version(versions: Vec<String>) -> Option<String> {
    let stable: Vec<String> = versions
        .iter()
        .filter(|version| !version.contains('-'))
        .cloned()
        .collect();
    let pool = if stable.is_empty() { versions } else { stable };
    pool.into_iter()
        .max_by(|left, right| neoforge_version_key(left).cmp(&neoforge_version_key(right)))
}

/// Picks the highest NeoForge version from the listing JSON (unfiltered,
/// preferring stable releases over pre-release suffixes).
pub fn pick_latest_neoforge_version(json: &str) -> Result<Option<String>, LoaderError> {
    let versions = parse_neoforge_versions(json)?;
    Ok(pick_highest_neoforge_version(versions))
}

/// Picks the highest NeoForge version compatible with `mc_version`.
pub fn pick_neoforge_version_for_mc(
    json: &str,
    mc_version: &str,
) -> Result<Option<String>, LoaderError> {
    let Some(prefix) = neoforge_version_prefix(mc_version) else {
        return Ok(None);
    };
    let versions = parse_neoforge_versions(json)?;
    Ok(pick_highest_neoforge_version(
        versions
            .into_iter()
            .filter(|version| version.starts_with(&prefix) && !version.contains('+'))
            .collect(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_version_loader_is_scoped_to_exact_patch() {
        let json =
            r#"["26.2.0.91","26.2.0.94","26.2.0.101-beta","26.2.1.3","26.3.0.1-alpha+snapshot-1"]"#;
        let pick = |mc| pick_neoforge_version_for_mc(json, mc).unwrap();
        assert_eq!(pick("26.2").as_deref(), Some("26.2.0.94"));
        assert_eq!(pick("26.2.1").as_deref(), Some("26.2.1.3"));
        assert_eq!(pick("26.3"), None);
        assert_eq!(pick("26.2-preview"), None);
        assert_eq!(pick("26.2.1.4"), None);
    }
    use opencore_mojang::PlatformTarget;

    const FABRIC_META: &str = r#"[
      {
        "loader": {"separator": ".", "build": 2, "maven": "net.fabricmc:fabric-loader:0.16.9", "version": "0.16.9", "stable": false},
        "intermediary": {"version": "1.20.1", "maven": "net.fabricmc:intermediary:1.20.1"},
        "launcherMeta": {
          "version": 1,
          "mainClass": {"client": "net.fabricmc.loader.impl.launch.knot.KnotClient", "server": "net.fabricmc.loader.impl.launch.knot.KnotServer"},
          "libraries": {
            "common": [
              {"name": "org.ow2.asm:asm:9.6", "url": "https://maven.fabricmc.net/", "sha1": "aaa", "size": 111},
              {"name": "net.fabricmc:intermediary:1.20.1", "url": "https://maven.fabricmc.net/"}
            ],
            "client": [
              {"name": "net.fabricmc:fabric-loader:0.16.9", "url": "https://maven.fabricmc.net/"}
            ]
          }
        }
      },
      {
        "loader": {"version": "0.16.10", "stable": true},
        "intermediary": {"version": "1.20.1"},
        "launcherMeta": {
          "version": 1,
          "mainClass": {"client": "net.fabricmc.loader.impl.launch.knot.KnotClient"},
          "libraries": {
            "common": [
              {"name": "org.ow2.asm:asm:9.7", "url": "https://maven.fabricmc.net/"},
              {"name": "net.fabricmc:intermediary:1.20.1", "url": "https://maven.fabricmc.net/"}
            ],
            "client": [
              {"name": "net.fabricmc:fabric-loader:0.16.10", "url": "https://maven.fabricmc.net/"}
            ]
          }
        }
      }
    ]"#;

    const FORGE_INSTALL_PROFILE: &str = r#"{
      "spec": 1,
      "profile": "Forge",
      "version": "47.3.0",
      "minecraft": "1.20.1",
      "json": "/version.json",
      "path": "net.minecraftforge:forge:1.20.1-47.3.0",
      "libraries": [
        {
          "name": "net.minecraftforge:fmlloader:1.20.1-47.3.0",
          "downloads": {
            "artifact": {
              "path": "net/minecraftforge/fmlloader/1.20.1-47.3.0/fmlloader-1.20.1-47.3.0.jar",
              "sha1": "1234",
              "size": 9876,
              "url": "https://maven.minecraftforge.net/net/minecraftforge/fmlloader/1.20.1-47.3.0/fmlloader-1.20.1-47.3.0.jar"
            }
          }
        }
      ],
      "processors": [
        {
          "sides": ["SERVER"],
          "jar": "net.minecraftforge:installertools:1.3.2",
          "classpath": ["net.minecraftforge:jarsplitter:1.1.4"],
          "args": ["--task", "BINPATCH"],
          "outputs": {"data/client.lzma": "data/client.lzma"}
        }
      ],
      "data": {
        "MOJMAPS": {"client": "[net.minecraft:client:1.20.1:srg]", "server": "[net.minecraft:server:1.20.1:srg]"}
      },
      "mirrors": ["https://maven.minecraftforge.net/"]
    }"#;

    #[test]
    fn parses_and_picks_fabric_loader_versions() {
        let versions = parse_fabric_loader_versions(FABRIC_META).unwrap();
        assert_eq!(versions.len(), 2);
        assert_eq!(versions[0].version, "0.16.9");
        assert!(!versions[0].stable);
        assert_eq!(versions[0].intermediary_version.as_deref(), Some("1.20.1"));
        let picked = pick_fabric_loader_version(FABRIC_META, true).unwrap();
        assert_eq!(picked.version, "0.16.10");
        assert!(picked.stable);
    }

    #[test]
    fn builds_fabric_profile_from_meta_and_resolves_libraries() {
        let profile = fabric_profile_from_meta("1.20.1", Some("0.16.10"), FABRIC_META).unwrap();
        assert_eq!(profile.id, "fabric-loader-0.16.10-1.20.1");
        assert_eq!(profile.inherits_from, "1.20.1");
        assert_eq!(
            profile.main_class,
            "net.fabricmc.loader.impl.launch.knot.KnotClient"
        );
        let target = PlatformTarget::android_arm64();
        let files = profile
            .resolve_libraries(&target, "https://libraries.minecraft.net/")
            .unwrap();
        assert_eq!(files.len(), 3);
        let names: Vec<&str> = files.iter().map(|file| file.path.as_str()).collect();
        assert!(names.contains(&"org/ow2/asm/asm/9.7/asm-9.7.jar"));
        assert!(names.contains(&"net/fabricmc/fabric-loader/0.16.10/fabric-loader-0.16.10.jar"));
        assert!(files
            .iter()
            .all(|file| file.url.starts_with("https://maven.fabricmc.net/")));
        assert!(fabric_profile_from_meta("1.19.4", None, FABRIC_META).is_err());
        assert!(fabric_profile_from_meta("1.20.1", Some("9.9.9"), FABRIC_META).is_err());
    }

    #[test]
    fn parses_fabric_profile_json() {
        let json = r#"{
          "id": "fabric-loader-0.16.10-1.20.1",
          "inheritsFrom": "1.20.1",
          "type": "release",
          "mainClass": "net.fabricmc.loader.impl.launch.knot.KnotClient",
          "arguments": {"game": [], "jvm": ["-DFabricMcEmu= net.minecraft.client.main.Main "]},
          "libraries": [
            {"name": "org.ow2.asm:asm:9.7", "url": "https://maven.fabricmc.net/"},
            {"name": "net.fabricmc:fabric-loader:0.16.10", "url": "https://maven.fabricmc.net/"}
          ]
        }"#;
        let target = PlatformTarget::android_arm64();
        let profile = LoaderProfile::parse_fabric_profile_json(json, &target).unwrap();
        assert_eq!(profile.inherits_from, "1.20.1");
        assert_eq!(profile.libraries.len(), 2);
        assert_eq!(
            profile.jvm_args,
            vec!["-DFabricMcEmu= net.minecraft.client.main.Main "]
        );
    }

    #[test]
    fn plans_forge_install_and_rejects_legacy_manifests() {
        let profile = ForgeInstallProfile::parse(FORGE_INSTALL_PROFILE).unwrap();
        profile.validate().unwrap();
        let target = PlatformTarget::android_arm64();
        let plan = profile
            .plan(LoaderDistribution::MinecraftForge, &target)
            .unwrap();
        assert_eq!(plan.minecraft_version, "1.20.1");
        assert_eq!(plan.loader_version, "47.3.0");
        assert_eq!(plan.version_json.as_deref(), Some("/version.json"));
        let paths: Vec<&str> = plan.files.iter().map(|file| file.path.as_str()).collect();
        assert!(paths.contains(
            &"libraries/net/minecraftforge/fmlloader/1.20.1-47.3.0/fmlloader-1.20.1-47.3.0.jar"
        ));
        assert!(paths.contains(
            &"libraries/net/minecraftforge/installertools/1.3.2/installertools-1.3.2.jar"
        ));
        assert!(
            paths.contains(&"libraries/net/minecraftforge/jarsplitter/1.1.4/jarsplitter-1.1.4.jar")
        );
        assert_eq!(plan.processors.len(), 1);
        assert_eq!(
            plan.data["MOJMAPS"].client,
            "[net.minecraft:client:1.20.1:srg]"
        );

        let legacy: ForgeInstallProfile =
            serde_json::from_str(r#"{"spec":0,"version":"36.2.34","minecraft":"1.16.5"}"#).unwrap();
        assert!(legacy
            .plan(LoaderDistribution::MinecraftForge, &target)
            .is_err());
        let old_mc: ForgeInstallProfile =
            serde_json::from_str(r#"{"spec":1,"version":"43.2.0","minecraft":"1.19.2"}"#).unwrap();
        assert!(matches!(
            old_mc.validate(),
            Err(LoaderError::UnsupportedMinecraftVersion(_))
        ));
    }

    #[test]
    fn neoforge_plan_and_version_selection() {
        let neoforge_profile = r#"{
          "spec": 1,
          "profile": "NeoForge",
          "version": "21.1.66",
          "minecraft": "1.21.1",
          "json": "/version.json",
          "libraries": [
            {"name": "net.neoforged:neoforge:21.1.66", "downloads": {"artifact": {"path": "net/neoforged/neoforge/21.1.66/neoforge-21.1.66.jar", "url": "https://maven.neoforged.net/releases/net/neoforged/neoforge/21.1.66/neoforge-21.1.66.jar", "sha1": "abcd", "size": 100}}}
          ],
          "processors": []
        }"#;
        let profile = ForgeInstallProfile::parse(neoforge_profile).unwrap();
        let target = PlatformTarget::android_arm64();
        let plan = profile.plan(LoaderDistribution::NeoForge, &target).unwrap();
        assert_eq!(plan.minecraft_version, "1.21.1");
        assert_eq!(plan.loader_version, "21.1.66");
        assert!(plan.files[0]
            .url
            .starts_with("https://maven.neoforged.net/releases/"));

        let versions =
            parse_neoforge_versions(r#"["21.1.65", {"version": "21.1.66"}, "20.4.237"]"#).unwrap();
        assert_eq!(versions.len(), 3);
        assert_eq!(
            pick_latest_neoforge_version(r#"["21.1.65", "21.1.66", "20.4.237"]"#)
                .unwrap()
                .as_deref(),
            Some("21.1.66")
        );
        let listing = r#"["21.1.260", "21.1.268", "21.11.48", "21.0.167", "20.4.237", "21.1.269-beta", "47.1.106"]"#;
        assert_eq!(
            pick_neoforge_version_for_mc(listing, "1.21.1")
                .unwrap()
                .as_deref(),
            Some("21.1.268")
        );
        assert_eq!(
            pick_neoforge_version_for_mc(listing, "1.21")
                .unwrap()
                .as_deref(),
            Some("21.0.167")
        );
        assert_eq!(
            pick_neoforge_version_for_mc(listing, "1.20.1")
                .unwrap()
                .as_deref(),
            Some("47.1.106")
        );
        assert_eq!(
            pick_neoforge_version_for_mc(listing, "1.20.4")
                .unwrap()
                .as_deref(),
            Some("20.4.237")
        );
        assert_eq!(
            pick_neoforge_version_for_mc(listing, "1.21.4").unwrap(),
            None
        );
        assert_eq!(
            pick_neoforge_version_for_mc(listing, "1.19.4").unwrap(),
            None
        );
    }

    #[test]
    fn parses_forge_promotions() {
        let promos = r#"{"promos":{"1.20.1-latest":"47.3.0","1.20.1-recommended":"47.2.0","1.21.1-recommended":"52.0.1"}}"#;
        assert_eq!(
            parse_forge_promotions(promos, "1.20.1").unwrap().as_deref(),
            Some("47.2.0")
        );
        assert_eq!(
            parse_forge_promotions(r#"{"promos":{"1.20.1-latest":"47.3.0"}}"#, "1.20.1")
                .unwrap()
                .as_deref(),
            Some("47.3.0")
        );
        assert!(parse_forge_promotions("{\"promos\":{}}", "1.20.1")
            .unwrap()
            .is_none());
    }

    #[test]
    fn fabric_meta_handles_legacy_string_main_class_and_includes_loader_intermediary_maven() {
        let meta = r#"[
          {
            "loader": {"version": "0.20.1", "maven": "net.fabricmc:fabric-loader:0.20.1", "stable": true},
            "intermediary": {"version": "1.20.1", "maven": "net.fabricmc:intermediary:1.20.1"},
            "launcherMeta": {
              "mainClass": {"client": "net.fabricmc.loader.impl.launch.knot.KnotClient"},
              "libraries": {"common": [{"name": "org.ow2.asm:asm:9.10.1", "url": "https://maven.fabricmc.net/"}], "client": []}
            }
          },
          {
            "loader": {"version": "0.3.0", "stable": false},
            "intermediary": {"version": "1.20.1"},
            "launcherMeta": {
              "mainClass": "net.minecraft.launchwrapper.Launch",
              "libraries": {"common": [], "client": []}
            }
          }
        ]"#;
        let picked = pick_fabric_loader_version(meta, true).unwrap();
        assert_eq!(picked.version, "0.20.1");
        let profile = fabric_profile_from_meta("1.20.1", Some(&picked.version), meta).unwrap();
        assert_eq!(
            profile.main_class,
            "net.fabricmc.loader.impl.launch.knot.KnotClient"
        );
        let names: Vec<&str> = profile.libraries.iter().map(|l| l.name.as_str()).collect();
        assert!(names.contains(&"org.ow2.asm:asm:9.10.1"));
        assert!(names.contains(&"net.fabricmc:fabric-loader:0.20.1"));
        assert!(names.contains(&"net.fabricmc:intermediary:1.20.1"));
    }
}
