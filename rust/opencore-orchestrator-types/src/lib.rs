//! Shared error and protocol types for opencore orchestration crates.

use std::io;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use opencore_download::DownloadError;
use opencore_extract::ExtractError;
use opencore_instance::InstanceError;
use opencore_launch::LaunchPlanError;
use opencore_loaders::LoaderError;
use opencore_mojang::ManifestError;
use opencore_mrpack::MrpackError;
use opencore_runtime::RuntimeError;

#[derive(Debug, Error)]
pub enum OrchestratorError {
    #[error("manifest error: {0}")]
    Manifest(#[from] ManifestError),
    #[error("loader error: {0}")]
    Loader(#[from] LoaderError),
    #[error("mrpack error: {0}")]
    Mrpack(#[from] MrpackError),
    #[error("download error: {0}")]
    Download(#[from] DownloadError),
    #[error("extract error: {0}")]
    Extract(#[from] ExtractError),
    #[error("instance error: {0}")]
    Instance(#[from] InstanceError),
    #[error("runtime error: {0}")]
    Runtime(#[from] RuntimeError),
    #[error("launch plan error: {0}")]
    LaunchPlan(#[from] LaunchPlanError),
    #[error("I/O error: {0}")]
    Io(#[from] io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("invalid request: {0}")]
    Invalid(String),
    #[error("unsupported: {0}")]
    Unsupported(String),
    #[error("processor failed: {0}")]
    Processor(String),
}

/// Launch-critical profile persisted next to `instance.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchProfileFile {
    pub main_class: String,
    pub jvm_args: Vec<String>,
    pub game_args: Vec<String>,
    pub assets_index_name: String,
    /// Paths relative to the instance directory (deterministic order).
    pub classpath: Vec<String>,
    /// Required Java major version (e.g. 17 for 1.20.1, 21 for 1.20.5+).
    #[serde(default)]
    pub java_major: Option<u32>,
}

pub fn default_manifest_url() -> String {
    "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json".to_string()
}

pub fn default_fabric_meta_url() -> String {
    "https://meta.fabricmc.net/v2/versions/loader/{mc_version}".to_string()
}

pub fn default_asset_base_url() -> String {
    "https://resources.download.minecraft.net".to_string()
}

pub fn default_forge_promotions_url() -> String {
    "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json".to_string()
}

pub fn default_neoforge_versions_url() -> String {
    "https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/neoforge".to_string()
}

pub fn default_runtime_manifest_urls() -> Vec<String> {
    Vec::new()
}
