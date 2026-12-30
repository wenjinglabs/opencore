//! Mojang manifests, modern MC 1.20.1+ version JSON, asset index and library planning.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ManifestError {
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("unsupported Minecraft version: {0} (requires 1.20.1+)")]
    UnsupportedMinecraftVersion(String),
    #[error("invalid manifest: {0}")]
    Invalid(String),
}

/// Parsed Maven coordinate, e.g. `org.lwjgl:lwjgl:3.3.1:natives-linux`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MavenCoordinate {
    pub group: String,
    pub artifact: String,
    pub version: String,
    pub classifier: Option<String>,
    pub extension: String,
}

impl MavenCoordinate {
    pub fn parse(name: &str) -> Result<Self, ManifestError> {
        let (coords, extension) = match name.split_once('@') {
            Some((coords, extension)) if !extension.is_empty() => (coords, extension.to_string()),
            Some(_) => return Err(ManifestError::Invalid(format!("bad coordinate: {name}"))),
            None => (name, "jar".to_string()),
        };
        let parts: Vec<&str> = coords.split(':').collect();
        if !(3..=4).contains(&parts.len()) || parts.iter().any(|part| part.is_empty()) {
            return Err(ManifestError::Invalid(format!(
                "bad Maven coordinate: {name}"
            )));
        }
        Ok(Self {
            group: parts[0].to_string(),
            artifact: parts[1].to_string(),
            version: parts[2].to_string(),
            classifier: parts.get(3).map(|value| (*value).to_string()),
            extension,
        })
    }

    pub fn path(&self) -> String {
        let file = match &self.classifier {
            Some(classifier) => format!(
                "{}-{}-{}.{}",
                self.artifact, self.version, classifier, self.extension
            ),
            None => format!("{}-{}.{}", self.artifact, self.version, self.extension),
        };
        format!(
            "{}/{}/{}/{}",
            self.group.replace('.', "/"),
            self.artifact,
            self.version,
            file
        )
    }

    pub fn url(&self, repository: &str) -> String {
        format!("{}/{}", repository.trim_end_matches('/'), self.path())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsName {
    Linux,
    Android,
    Windows,
    MacOs,
}

impl OsName {
    fn matches_rule(self, rule_name: &str) -> bool {
        match (self, rule_name) {
            (Self::Linux, "linux") | (Self::Windows, "windows") | (Self::MacOs, "osx") => true,
            // Android runs on Linux; accept both Mojang's `linux` and explicit `android`.
            (Self::Android, "linux") | (Self::Android, "android") => true,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arch {
    X86,
    X86_64,
    Arm64,
    Other,
}

impl Arch {
    fn matches_rule(self, rule_arch: &str) -> bool {
        matches!(
            (self, rule_arch),
            (Self::X86, "x86")
                | (Self::X86, "i386")
                | (Self::X86_64, "x86_64")
                | (Self::X86_64, "amd64")
                | (Self::Arm64, "arm64")
                | (Self::Arm64, "aarch64")
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlatformTarget {
    pub os: OsName,
    pub arch: Arch,
    pub os_version: Option<String>,
    pub features: BTreeSet<String>,
}

impl PlatformTarget {
    pub fn android_arm64() -> Self {
        Self {
            os: OsName::Android,
            arch: Arch::Arm64,
            os_version: None,
            features: BTreeSet::new(),
        }
    }

    pub fn android_x86_64() -> Self {
        Self {
            os: OsName::Android,
            arch: Arch::X86_64,
            os_version: None,
            features: BTreeSet::new(),
        }
    }

    pub fn android_native() -> Self {
        if cfg!(target_arch = "x86_64") {
            Self::android_x86_64()
        } else {
            Self::android_arm64()
        }
    }

    pub fn linux_x86_64() -> Self {
        Self {
            os: OsName::Linux,
            arch: Arch::X86_64,
            os_version: None,
            features: BTreeSet::new(),
        }
    }

    pub fn with_feature(mut self, feature: &str) -> Self {
        self.features.insert(feature.to_string());
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum RuleAction {
    Allow,
    Disallow,
}

#[derive(Debug, Clone, Deserialize)]
struct OsRule {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    version: Option<String>,
    #[serde(default)]
    arch: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Rule {
    action: RuleAction,
    #[serde(default)]
    os: Option<OsRule>,
    #[serde(default)]
    features: Option<BTreeMap<String, bool>>,
}

/// Evaluates Mojang rule lists: an empty/missing list allows; otherwise rules
/// are applied in order with last matching rule winning (default disallow).
pub fn rules_allow(rules: Option<&[Rule]>, target: &PlatformTarget) -> bool {
    let Some(rules) = rules else {
        return true;
    };
    if rules.is_empty() {
        return true;
    }
    let mut allowed = false;
    for rule in rules {
        let mut matches = true;
        if let Some(os) = &rule.os {
            if let Some(name) = &os.name {
                if !target.os.matches_rule(name) {
                    matches = false;
                }
            }
            if let Some(arch) = &os.arch {
                if !target.arch.matches_rule(arch) {
                    matches = false;
                }
            }
        }
        if let Some(features) = &rule.features {
            for (feature, expected) in features {
                if target.features.contains(feature) != *expected {
                    matches = false;
                }
            }
        }
        if matches {
            allowed = matches!(rule.action, RuleAction::Allow);
        }
    }
    allowed
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlannedFile {
    pub path: String,
    pub url: String,
    pub sha1: Option<String>,
    pub size: Option<u64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct LibraryDownloads {
    #[serde(default)]
    artifact: Option<LibraryArtifact>,
    #[serde(default)]
    classifiers: Option<BTreeMap<String, LibraryArtifact>>,
}

#[derive(Debug, Clone, Deserialize)]
struct LibraryArtifact {
    #[serde(default)]
    path: Option<String>,
    #[serde(default)]
    sha1: Option<String>,
    #[serde(default)]
    size: Option<u64>,
    #[serde(default)]
    url: Option<String>,
}

/// A Mojang/Fabric/Forge library entry.
#[derive(Debug, Clone, Deserialize)]
pub struct Library {
    pub name: String,
    #[serde(default)]
    pub downloads: Option<serde_json::Value>,
    #[serde(default)]
    pub rules: Option<Vec<Rule>>,
    #[serde(default)]
    pub natives: Option<BTreeMap<String, String>>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
}

impl Library {
    fn downloads_parsed(&self) -> Result<Option<LibraryDownloads>, ManifestError> {
        match &self.downloads {
            Some(value) if !value.is_null() => Ok(Some(serde_json::from_value(value.clone())?)),
            _ => Ok(None),
        }
    }

    fn artifact_from(
        &self,
        artifact: &LibraryArtifact,
        default_repository: &str,
    ) -> Result<Option<PlannedFile>, ManifestError> {
        let path = match artifact.path.as_deref() {
            Some(path) if !path.is_empty() => path.to_string(),
            _ => match MavenCoordinate::parse(&self.name) {
                Ok(coord) => coord.path(),
                Err(_) => return Ok(None),
            },
        };
        let url = match artifact.url.as_deref() {
            // Forge leaves an explicit empty URL for client artifacts built
            // by processors. Keep the path on the classpath without fetching it.
            Some(url) => url.to_string(),
            _ => format!("{}/{}", default_repository.trim_end_matches('/'), path),
        };
        Ok(Some(PlannedFile {
            path,
            url,
            sha1: artifact.sha1.clone(),
            size: artifact.size,
        }))
    }

    /// Resolves concrete artifacts for `target`, applying rules and natives.
    pub fn resolve(
        &self,
        target: &PlatformTarget,
        default_repository: &str,
    ) -> Result<Vec<PlannedFile>, ManifestError> {
        if !rules_allow(self.rules.as_deref(), target) {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        let downloads = self.downloads_parsed()?;

        if let Some(downloads) = &downloads {
            if let Some(artifact) = &downloads.artifact {
                if let Some(file) = self.artifact_from(artifact, default_repository)? {
                    out.push(file);
                }
            } else if let Ok(coord) = MavenCoordinate::parse(&self.name) {
                // Classifier-only library (e.g. natives) has no main artifact.
                let _ = coord;
            }
        } else {
            let coord = MavenCoordinate::parse(&self.name)?;
            let repository = self.url.as_deref().unwrap_or(default_repository);
            out.push(PlannedFile {
                path: coord.path(),
                url: coord.url(repository),
                sha1: self.sha1.clone(),
                size: self.size,
            });
        }

        if let Some(natives) = &self.natives {
            let os_key = match target.os {
                OsName::Linux | OsName::Android => "linux",
                OsName::Windows => "windows",
                OsName::MacOs => "osx",
            };
            if let Some(template) = natives.get(os_key) {
                let arch_bits = if target.arch == Arch::X86 { "32" } else { "64" };
                let classifier = template.replace("${arch}", arch_bits);
                if let Some(downloads) = &downloads {
                    if let Some(classifiers) = &downloads.classifiers {
                        if let Some(artifact) = classifiers.get(&classifier) {
                            if let Some(file) = self.artifact_from(artifact, default_repository)? {
                                out.push(file);
                            }
                        }
                    }
                }
            }
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, Deserialize)]
struct VersionManifestLatest {
    pub release: String,
    #[serde(default)]
    pub snapshot: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct VersionManifestEntry {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
    #[serde(default)]
    pub time: Option<String>,
    #[serde(rename = "releaseTime", default)]
    pub release_time: Option<String>,
}

/// Mojang `version_manifest_v2.json`.
#[derive(Debug, Clone, Deserialize)]
pub struct MojangVersionManifest {
    latest: VersionManifestLatest,
    #[serde(default)]
    versions: Vec<VersionManifestEntry>,
}

impl MojangVersionManifest {
    pub fn parse(json: &str) -> Result<Self, ManifestError> {
        Ok(serde_json::from_str(json)?)
    }

    pub fn latest_release(&self) -> &str {
        &self.latest.release
    }

    pub fn latest_snapshot(&self) -> &str {
        &self.latest.snapshot
    }

    pub fn versions(&self) -> &[VersionManifestEntry] {
        &self.versions
    }

    pub fn find(&self, id: &str) -> Option<&VersionManifestEntry> {
        self.versions.iter().find(|entry| entry.id == id)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct AssetIndexRef {
    pub id: String,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
    #[serde(rename = "totalSize", default)]
    pub total_size: Option<u64>,
    pub url: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DownloadInfo {
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
    pub url: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct VersionDownloads {
    #[serde(default)]
    client: Option<DownloadInfo>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum RawArgument {
    Plain(String),
    Conditional {
        #[serde(default)]
        rules: Vec<Rule>,
        value: ArgumentValue,
    },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum ArgumentValue {
    One(String),
    Many(Vec<String>),
}

impl ArgumentValue {
    fn into_vec(self) -> Vec<String> {
        match self {
            Self::One(value) => vec![value],
            Self::Many(values) => values,
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
struct RawArguments {
    #[serde(default)]
    game: Vec<RawArgument>,
    #[serde(default)]
    jvm: Vec<RawArgument>,
}

#[derive(Debug, Clone, Deserialize)]
struct JavaVersion {
    #[serde(rename = "majorVersion", default)]
    major_version: Option<u32>,
    #[serde(default)]
    component: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MojangVersionJson {
    pub id: String,
    #[serde(rename = "type", default)]
    pub kind: Option<String>,
    #[serde(rename = "mainClass")]
    pub main_class: String,
    #[serde(default)]
    pub assets: Option<String>,
    #[serde(rename = "assetIndex", default)]
    pub asset_index: Option<AssetIndexRef>,
    #[serde(default)]
    downloads: Option<serde_json::Value>,
    #[serde(default)]
    pub libraries: Vec<Library>,
    #[serde(default)]
    arguments: Option<RawArguments>,
    #[serde(rename = "inheritsFrom", default)]
    pub inherits_from: Option<String>,
    #[serde(rename = "javaVersion", default)]
    java_version: Option<JavaVersion>,
}

impl MojangVersionJson {
    pub fn parse(json: &str) -> Result<Self, ManifestError> {
        Ok(serde_json::from_str(json)?)
    }

    pub fn validate_supported(&self) -> Result<(), ManifestError> {
        if is_supported_mc_version(&self.id) {
            Ok(())
        } else {
            Err(ManifestError::UnsupportedMinecraftVersion(self.id.clone()))
        }
    }

    pub fn client_download(&self) -> Result<Option<DownloadInfo>, ManifestError> {
        let Some(downloads) = &self.downloads else {
            return Ok(None);
        };
        if downloads.is_null() {
            return Ok(None);
        }
        let parsed: VersionDownloads = serde_json::from_value(downloads.clone())?;
        Ok(parsed.client)
    }

    pub fn java_major_version(&self) -> Option<u32> {
        self.java_version
            .as_ref()
            .and_then(|version| version.major_version)
    }

    pub fn java_component(&self) -> Option<&str> {
        self.java_version
            .as_ref()
            .and_then(|version| version.component.as_deref())
    }

    fn resolve_arguments(list: &[RawArgument], target: &PlatformTarget) -> Vec<String> {
        let mut out = Vec::new();
        for argument in list {
            match argument {
                RawArgument::Plain(value) => out.push(value.clone()),
                RawArgument::Conditional { rules, value } => {
                    if rules_allow(if rules.is_empty() { None } else { Some(rules) }, target) {
                        out.extend(value.clone().into_vec());
                    }
                }
            }
        }
        out
    }

    pub fn resolve_jvm_args(&self, target: &PlatformTarget) -> Vec<String> {
        self.arguments
            .as_ref()
            .map(|args| Self::resolve_arguments(&args.jvm, target))
            .unwrap_or_default()
    }

    pub fn resolve_game_args(&self, target: &PlatformTarget) -> Vec<String> {
        self.arguments
            .as_ref()
            .map(|args| Self::resolve_arguments(&args.game, target))
            .unwrap_or_default()
    }

    pub fn resolve_libraries(
        &self,
        target: &PlatformTarget,
        library_repository: &str,
    ) -> Result<Vec<PlannedFile>, ManifestError> {
        let mut seen = HashSet::new();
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

    /// Builds the file download plan for a modern (1.20.1+) client install.
    pub fn plan_install(
        &self,
        asset_index: Option<&AssetIndex>,
        target: &PlatformTarget,
        library_repository: &str,
        asset_base_url: &str,
    ) -> Result<MojangInstallPlan, ManifestError> {
        self.validate_supported()?;
        let mut files = Vec::new();

        if let Some(client) = self.client_download()? {
            files.push(PlannedFile {
                path: format!("versions/{}/{}.jar", self.id, self.id),
                url: client.url,
                sha1: client.sha1,
                size: client.size,
            });
        }
        for library in self.resolve_libraries(target, library_repository)? {
            files.push(PlannedFile {
                path: format!("libraries/{}", library.path),
                url: library.url,
                sha1: library.sha1,
                size: library.size,
            });
        }
        if let Some(index_ref) = &self.asset_index {
            files.push(PlannedFile {
                path: format!("assets/indexes/{}.json", index_ref.id),
                url: index_ref.url.clone(),
                sha1: index_ref.sha1.clone(),
                size: index_ref.size,
            });
        }
        if let Some(index) = asset_index {
            let base = asset_base_url.trim_end_matches('/');
            for (name, object) in &index.objects {
                if object.hash.len() < 2 {
                    return Err(ManifestError::Invalid(format!(
                        "invalid asset hash for {name}: {}",
                        object.hash
                    )));
                }
                let prefix = &object.hash[..2];
                files.push(PlannedFile {
                    path: format!("assets/objects/{prefix}/{}", object.hash),
                    url: format!("{base}/{prefix}/{}", object.hash),
                    sha1: Some(object.hash.clone()),
                    size: Some(object.size),
                });
            }
        }

        Ok(MojangInstallPlan {
            version_id: self.id.clone(),
            main_class: self.main_class.clone(),
            files,
            jvm_args: self.resolve_jvm_args(target),
            game_args: self.resolve_game_args(target),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MojangInstallPlan {
    pub version_id: String,
    pub main_class: String,
    pub files: Vec<PlannedFile>,
    pub jvm_args: Vec<String>,
    pub game_args: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AssetObject {
    pub hash: String,
    pub size: u64,
}

/// Mojang asset index JSON (`assets/indexes/<id>.json`).
#[derive(Debug, Clone, Default, Deserialize)]
pub struct AssetIndex {
    #[serde(default)]
    pub objects: BTreeMap<String, AssetObject>,
}

impl AssetIndex {
    pub fn parse(json: &str) -> Result<Self, ManifestError> {
        Ok(serde_json::from_str(json)?)
    }

    /// Validate the same JSON schema as `AssetIndex` without retaining its
    /// object map. Use when the caller only needs to know if parsing succeeds;
    /// install planning still needs the full index.
    pub fn validate_bytes(json: &[u8]) -> Result<(), ManifestError> {
        serde_json::from_slice::<AssetIndexValidation>(json)?;
        Ok(())
    }
}

// Match AssetIndex's derived struct decoder (including the default objects
// field, sequence form, ignored fields and duplicate-field errors), but keep
// only one map entry alive instead of allocating/sorting the entire BTreeMap.
#[derive(Deserialize)]
#[serde(rename = "AssetIndex")]
struct AssetIndexValidation {
    #[serde(default, rename = "objects")]
    _objects: DiscardAssetObjects,
}

#[derive(Default)]
struct DiscardAssetObjects;

impl<'de> Deserialize<'de> for DiscardAssetObjects {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        struct ObjectsVisitor;

        impl<'de> serde::de::Visitor<'de> for ObjectsVisitor {
            type Value = DiscardAssetObjects;

            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str("a map")
            }

            fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
            where
                A: serde::de::MapAccess<'de>,
            {
                // Every entry, including an overwritten duplicate key, must
                // deserialize successfully as in BTreeMap<String, AssetObject>.
                while map.next_entry::<String, AssetObject>()?.is_some() {}
                Ok(DiscardAssetObjects)
            }
        }

        deserializer.deserialize_map(ObjectsVisitor)
    }
}

/// True for release-style versions `>= 1.20.1` (e.g. "1.20.1", "1.21.4", "26.1").
pub fn is_supported_mc_version(id: &str) -> bool {
    let parts: Option<Vec<u64>> = id
        .split('.')
        .map(|part| {
            if part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()) {
                None
            } else {
                part.parse().ok()
            }
        })
        .collect();
    let Some(parts) = parts else {
        return false;
    };
    if parts.len() < 2 {
        return false;
    }
    let min = [1u64, 20, 1];
    let len = parts.len().max(min.len());
    for index in 0..len {
        let left = parts.get(index).copied().unwrap_or(0);
        let right = min.get(index).copied().unwrap_or(0);
        if left != right {
            return left > right;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forge_generated_classpath_entry_does_not_get_a_download_url() {
        let library: Library = serde_json::from_str(r#"{"name":"example:patched:1:client","downloads":{"artifact":{"path":"client.jar","url":"","size":123}}}"#).unwrap();
        let resolved = library
            .resolve(&PlatformTarget::android_native(), "https://example.org")
            .unwrap();
        assert_eq!(resolved[0].path, "client.jar");
        assert_eq!(resolved[0].url, "");
        let fallback: Library = serde_json::from_str(
            r#"{"name":"example:patched:1","downloads":{"artifact":{"path":"base.jar"}}}"#,
        )
        .unwrap();
        assert_eq!(
            fallback
                .resolve(&PlatformTarget::android_native(), "https://example.org")
                .unwrap()[0]
                .url,
            "https://example.org/base.jar"
        );
    }

    fn sample_version_json() -> &'static str {
        r#"{
          "id": "1.20.1",
          "type": "release",
          "mainClass": "net.minecraft.client.main.Main",
          "assets": "5",
          "assetIndex": {
            "id": "5",
            "sha1": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "size": 100,
            "totalSize": 200,
            "url": "https://piston-meta.mojang.com/v1/packages/asset-index.json"
          },
          "downloads": {
            "client": {
              "sha1": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
              "size": 123456,
              "url": "https://piston-data.mojang.com/v1/objects/client.jar"
            }
          },
          "libraries": [
            {
              "name": "org.ow2.asm:asm:9.3",
              "downloads": {
                "artifact": {
                  "path": "org/ow2/asm/asm/9.3/asm-9.3.jar",
                  "sha1": "cccccccccccccccccccccccccccccccccccccccc",
                  "size": 111,
                  "url": "https://libraries.minecraft.net/org/ow2/asm/asm/9.3/asm-9.3.jar"
                }
              }
            },
            {
              "name": "org.lwjgl:lwjgl:3.3.1:natives-windows",
              "downloads": {
                "artifact": {
                  "path": "org/lwjgl/lwjgl/3.3.1/lwjgl-3.3.1-natives-windows.jar",
                  "sha1": "dddddddddddddddddddddddddddddddddddddddd",
                  "size": 222,
                  "url": "https://libraries.minecraft.net/org/lwjgl/lwjgl/3.3.1/lwjgl-3.3.1-natives-windows.jar"
                }
              },
              "rules": [
                {"action": "allow", "os": {"name": "windows"}}
              ]
            },
            {
              "name": "org.lwjgl:lwjgl:3.3.1:natives-linux",
              "downloads": {
                "artifact": {
                  "path": "org/lwjgl/lwjgl/3.3.1/lwjgl-3.3.1-natives-linux.jar",
                  "sha1": "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee",
                  "size": 333,
                  "url": "https://libraries.minecraft.net/org/lwjgl/lwjgl/3.3.1/lwjgl-3.3.1-natives-linux.jar"
                }
              },
              "rules": [
                {"action": "allow", "os": {"name": "linux"}}
              ]
            },
            {
              "name": "com.example:excluded-by-osx:1.0",
              "downloads": {
                "artifact": {
                  "path": "com/example/excluded-by-osx/1.0/excluded-by-osx-1.0.jar",
                  "sha1": "ffffffffffffffffffffffffffffffffffffffff",
                  "size": 1,
                  "url": "https://libraries.minecraft.net/com/example/excluded-by-osx/1.0/excluded-by-osx-1.0.jar"
                }
              },
              "rules": [
                {"action": "allow"},
                {"action": "disallow", "os": {"name": "osx"}}
              ]
            },
            {
              "name": "com.example:x86-only:1.0",
              "downloads": {
                "artifact": {
                  "path": "com/example/x86-only/1.0/x86-only-1.0.jar",
                  "sha1": "1111111111111111111111111111111111111111",
                  "size": 1,
                  "url": "https://libraries.minecraft.net/com/example/x86-only/1.0/x86-only-1.0.jar"
                }
              },
              "rules": [
                {"action": "allow", "os": {"arch": "x86"}}
              ]
            }
          ],
          "arguments": {
            "jvm": [
              "-Djava.library.path=${natives_directory}",
              {"rules": [{"action": "allow", "os": {"name": "osx"}}], "value": ["-XstartOnFirstThread"]},
              {"rules": [{"action": "allow", "os": {"name": "windows"}}], "value": "-XX:HeapDumpPath=MojangTricksIntelDriversForPerformance_javaw.exe_minecraft.exe"}
            ],
            "game": [
              "--username", "${auth_player_name}",
              {"rules": [{"action": "allow", "features": {"has_custom_resolution": true}}], "value": ["--width", "${resolution_width}"]}
            ]
          },
          "javaVersion": {"component": "java-runtime-gamma", "majorVersion": 17}
        }"#
    }

    #[test]
    fn parses_maven_coordinates_and_paths() {
        let coord = MavenCoordinate::parse("net.fabricmc:fabric-loader:0.16.10").unwrap();
        assert_eq!(
            coord.path(),
            "net/fabricmc/fabric-loader/0.16.10/fabric-loader-0.16.10.jar"
        );
        assert_eq!(
            coord.url("https://maven.fabricmc.net/"),
            "https://maven.fabricmc.net/net/fabricmc/fabric-loader/0.16.10/fabric-loader-0.16.10.jar"
        );
        let natives = MavenCoordinate::parse("org.lwjgl:lwjgl:3.3.3:natives-linux@jar").unwrap();
        assert_eq!(
            natives.path(),
            "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-linux.jar"
        );
        assert!(MavenCoordinate::parse("bad:coordinate").is_err());
    }

    #[test]
    fn parses_manifest_and_locates_versions() {
        let manifest = MojangVersionManifest::parse(
            r#"{
              "latest": {"release": "1.20.1", "snapshot": "23w31a"},
              "versions": [
                {"id": "23w31a", "type": "snapshot", "url": "https://example/snap.json", "time": "2023-08-02T00:00:00Z", "releaseTime": "2023-08-02T00:00:00Z"},
                {"id": "1.20.1", "type": "release", "url": "https://example/1.20.1.json", "time": "2023-06-12T00:00:00Z", "releaseTime": "2023-06-12T00:00:00Z"}
              ]
            }"#,
        )
        .unwrap();
        assert_eq!(manifest.latest_release(), "1.20.1");
        assert_eq!(manifest.latest_snapshot(), "23w31a");
        assert_eq!(manifest.versions().len(), 2);
        assert_eq!(
            manifest.find("1.20.1").unwrap().url,
            "https://example/1.20.1.json"
        );
        assert!(manifest.find("1.19.4").is_none());
    }

    #[test]
    fn version_support_gate_accepts_modern_and_rejects_legacy() {
        assert!(is_supported_mc_version("1.20.1"));
        assert!(is_supported_mc_version("1.20.2"));
        assert!(is_supported_mc_version("1.21.4"));
        assert!(is_supported_mc_version("26.1"));
        assert!(!is_supported_mc_version("1.20"));
        assert!(!is_supported_mc_version("1.19.4"));
        assert!(!is_supported_mc_version("1.8.9"));
        assert!(!is_supported_mc_version("23w31a"));
        let mut version = MojangVersionJson::parse(sample_version_json()).unwrap();
        assert!(version.validate_supported().is_ok());
        version.id = "1.12.2".to_string();
        assert!(matches!(
            version.validate_supported(),
            Err(ManifestError::UnsupportedMinecraftVersion(_))
        ));
    }

    #[test]
    fn resolves_libraries_with_rules_for_android_arm64() {
        let version = MojangVersionJson::parse(sample_version_json()).unwrap();
        let target = PlatformTarget::android_arm64();
        let libs = version
            .resolve_libraries(&target, "https://libraries.minecraft.net/")
            .unwrap();
        let paths: Vec<&str> = libs.iter().map(|file| file.path.as_str()).collect();
        assert!(paths.contains(&"org/ow2/asm/asm/9.3/asm-9.3.jar"));
        assert!(paths.contains(&"org/lwjgl/lwjgl/3.3.1/lwjgl-3.3.1-natives-linux.jar"));
        assert!(paths.contains(&"com/example/excluded-by-osx/1.0/excluded-by-osx-1.0.jar"));
        assert!(!paths.iter().any(|path| path.contains("natives-windows")));
        assert!(!paths.iter().any(|path| path.contains("x86-only")));
        // Android arm64 sees linux natives, not osx-only jvm args.
        assert_eq!(version.java_major_version(), Some(17));
        assert_eq!(version.java_component(), Some("java-runtime-gamma"));
    }

    #[test]
    fn resolves_conditional_arguments_by_platform_and_features() {
        let version = MojangVersionJson::parse(sample_version_json()).unwrap();
        let target = PlatformTarget::android_arm64();
        let jvm = version.resolve_jvm_args(&target);
        assert_eq!(jvm, vec!["-Djava.library.path=${natives_directory}"]);
        let game = version.resolve_game_args(&target);
        assert_eq!(game, vec!["--username", "${auth_player_name}"]);

        let with_resolution = PlatformTarget::android_arm64().with_feature("has_custom_resolution");
        let game = version.resolve_game_args(&with_resolution);
        assert!(game.contains(&"--width".to_string()));
        assert!(game.contains(&"${resolution_width}".to_string()));

        let mac = PlatformTarget {
            os: OsName::MacOs,
            ..PlatformTarget::linux_x86_64()
        };
        assert_eq!(
            version.resolve_jvm_args(&mac),
            vec![
                "-Djava.library.path=${natives_directory}",
                "-XstartOnFirstThread"
            ]
        );
    }

    #[test]
    fn plans_install_with_client_libraries_assets_and_args() {
        let version = MojangVersionJson::parse(sample_version_json()).unwrap();
        let asset_index = AssetIndex::parse(
            r#"{"objects":{"icons/icon_16x16.png":{"hash":"ab00000000000000000000000000000000000000","size":42},"sounds/a.ogg":{"hash":"cd11111111111111111111111111111111111111","size":7}}}"#,
        )
        .unwrap();
        let target = PlatformTarget::android_arm64();
        let plan = version
            .plan_install(
                Some(&asset_index),
                &target,
                "https://libraries.minecraft.net/",
                "https://resources.download.minecraft.net/",
            )
            .unwrap();
        assert_eq!(plan.version_id, "1.20.1");
        assert_eq!(plan.main_class, "net.minecraft.client.main.Main");
        let paths: Vec<&str> = plan.files.iter().map(|file| file.path.as_str()).collect();
        assert!(paths.contains(&"versions/1.20.1/1.20.1.jar"));
        assert!(paths.contains(&"libraries/org/ow2/asm/asm/9.3/asm-9.3.jar"));
        assert!(paths.contains(&"assets/indexes/5.json"));
        assert!(paths.contains(&"assets/objects/ab/ab00000000000000000000000000000000000000"));
        assert!(paths.contains(&"assets/objects/cd/cd11111111111111111111111111111111111111"));
        let asset = plan
            .files
            .iter()
            .find(|file| file.path.contains("ab0000"))
            .unwrap();
        assert_eq!(
            asset.url,
            "https://resources.download.minecraft.net/ab/ab00000000000000000000000000000000000000"
        );
        assert_eq!(asset.size, Some(42));
        assert!(!plan.jvm_args.is_empty());
        assert!(plan
            .game_args
            .iter()
            .any(|arg| arg == "${auth_player_name}"));
    }

    #[test]
    fn resolves_classifier_natives_from_legacy_style_library_entry() {
        let library: Library = serde_json::from_str(
            r#"{
              "name": "org.lwjgl.lwjgl:lwjgl-platform:2.9.4",
              "natives": {"linux": "natives-linux", "windows": "natives-windows-${arch}"},
              "downloads": {
                "classifiers": {
                  "natives-linux": {"path": "org/lwjgl/lwjgl/lwjgl-platform/2.9.4/lwjgl-platform-2.9.4-natives-linux.jar", "sha1": "1234", "size": 5, "url": "https://libraries.minecraft.net/linux.jar"},
                  "natives-windows-64": {"path": "org/lwjgl/lwjgl/lwjgl-platform/2.9.4/lwjgl-platform-2.9.4-natives-windows-64.jar", "sha1": "5678", "size": 6, "url": "https://libraries.minecraft.net/win64.jar"}
                }
              }
            }"#,
        )
        .unwrap();
        let files = library
            .resolve(
                &PlatformTarget::android_arm64(),
                "https://libraries.minecraft.net/",
            )
            .unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(
            files[0].path,
            "org/lwjgl/lwjgl/lwjgl-platform/2.9.4/lwjgl-platform-2.9.4-natives-linux.jar"
        );
    }

    #[test]
    fn fabric_style_library_uses_maven_repo_without_downloads_block() {
        let library: Library = serde_json::from_str(
            r#"{"name":"net.fabricmc:fabric-loader:0.16.10","url":"https://maven.fabricmc.net/","sha1":"abc","size":10}"#,
        )
        .unwrap();
        let files = library
            .resolve(
                &PlatformTarget::android_arm64(),
                "https://libraries.minecraft.net/",
            )
            .unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(
            files[0].url,
            "https://maven.fabricmc.net/net/fabricmc/fabric-loader/0.16.10/fabric-loader-0.16.10.jar"
        );
        assert_eq!(files[0].sha1.as_deref(), Some("abc"));
    }
}
