//! opencore-engine — pure Rust core engine for opencore.
//!
//! This crate must stay free of Android dependencies so it can be tested on
//! any host with `cargo test` and reused by desktop frontends.

pub use opencore_download as download;
pub use opencore_extract as extract;
pub use opencore_instance as instance;
pub use opencore_launch as launch;
pub use opencore_loaders as loaders;
pub use opencore_mod_config as mod_config;
pub use opencore_mojang as mojang;
pub use opencore_mrpack as mrpack;
pub use opencore_orchestrator as orchestrator;
pub use opencore_runtime as runtime;

pub use opencore_download::{
    DownloadError, DownloadProgress, DownloadRequest, DownloadResult, Downloader, DownloaderConfig,
    SourceFailure, SourceFailureKind,
};
pub use opencore_extract::{
    apply_mrpack_overrides, extract_archive, extract_mrpack, extract_tar_xz, extract_zip,
    ExtractError, ExtractEvent, ExtractOptions, ExtractReport, ProgressFn,
};
pub use opencore_instance::{InstanceError, InstanceMetadata, InstanceScanner, InstanceSummary};
pub use opencore_launch::{
    apply_android_runtime_overlay, compile_launch_plan, is_desktop_lwjgl_jar, AccountInfo,
    AndroidRuntimeOverlay, LaunchInputs, LaunchPlan, LaunchPlanError, RendererMetadata,
};
pub use opencore_loaders::{
    fabric_profile_from_meta, parse_fabric_loader_versions, parse_forge_promotions,
    parse_neoforge_versions, pick_fabric_loader_version, pick_latest_neoforge_version,
    read_jar_main_class, resolve_forge_processors, FabricLoaderVersion, ForgeInstallPlan,
    ForgeInstallProfile, LoaderDistribution, LoaderError, LoaderProfile, Processor, ProcessorData,
    ResolvedProcessor,
};
pub use opencore_mojang::{
    is_supported_mc_version, Arch, AssetIndex, AssetObject, Library, ManifestError,
    MavenCoordinate, MojangInstallPlan, MojangVersionJson, MojangVersionManifest, OsName,
    PlannedFile, PlatformTarget, Rule, VersionManifestEntry,
};
pub use opencore_mrpack::{
    sha1_file_hex, sha512_file_hex, MrpackError, MrpackFile, MrpackIndex, MrpackLoader,
};
pub use opencore_orchestrator::{
    build_fabric_install_plan, build_forge_install_plan, build_mojang_install_plan,
    default_runtime_manifest_urls, ensure_runtime_pack, ensure_runtime_pack_from_sources,
    ensure_runtime_packs_from_sources, execute_install_plan, finalize_forge_processors,
    install_forge_from_installer_jar, install_mrpack, prepare_android_launch,
    prepare_forge_install_from_installer_jar, prepare_launch, resolve_and_install,
    resolve_and_install_mrpack_prepare, resolve_and_install_prepare,
    resolve_and_install_with_runner, run_forge_processors, CommandProcessorRunner, InstallReport,
    InstanceInstallPlan, LaunchPrepareRequest, LaunchProfileFile, OrchestratorError,
    PreparedInstall, ProcessorRunner, RemoteInstallRequest, RuntimePackEnsureResult,
};
pub use opencore_runtime::{
    BlobIssue, BlobState, CasStore, PackInstallReport, PackVerification, RuntimeError,
    RuntimePackCatalog, RuntimePackFile, RuntimePackId, RuntimePackSpec,
};

pub const ENGINE_NAME: &str = "opencore-engine";
pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Basic build information exposed through the FFI layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EngineInfo {
    pub name: &'static str,
    pub version: &'static str,
}

pub const fn engine_info() -> EngineInfo {
    EngineInfo {
        name: ENGINE_NAME,
        version: ENGINE_VERSION,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_info_reports_crate_identity() {
        let info = engine_info();
        assert_eq!(info.name, "opencore-engine");
        assert_eq!(info.version, env!("CARGO_PKG_VERSION"));
        assert!(!info.version.is_empty());
    }
}
