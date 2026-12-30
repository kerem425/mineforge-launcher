//! Paylaşılan veri modelleri.
//!
//! Kural: her struct `#[serde(rename_all = "camelCase")]` kullanır; böylece
//! `src/types/index.ts` ile alan adları birebir eşleşir.

pub mod account;
pub mod download;
pub mod install;
pub mod instance;
pub mod java;
pub mod launch;
pub mod loader;
pub mod modrinth;
pub mod mods;
pub mod mrpack;
pub mod notice;
pub mod settings;
pub mod version;
pub mod version_detail;

pub use account::{Account, AccountStore, AccountType, MsDeviceCode, MsPollStatus, TokenStorage};
pub use download::{DownloadProgress, DownloadResult, Sha1Check};
pub use install::{InstallProgress, InstallResult, InstallStage};
pub use instance::{CrashReport, Instance, InstanceStore, LoaderKind, INSTANCE_SUB_DIRS};
pub use java::{JavaInstallProgress, JavaInstallResult, JavaInstallStage, JavaInstallation};
pub use launch::{
    CrashAnalysis, CrashSeverity, LaunchExit, LaunchOutputLine, LaunchRequest, LaunchResult,
    LaunchStream, LAUNCH_EXIT_EVENT, LAUNCH_OUTPUT_EVENT,
};
pub use loader::{
    LoaderInstallProgress, LoaderInstallResult, LoaderStage, LoaderVersionSummary,
    LOADER_PROGRESS_EVENT,
};
pub use modrinth::{
    InstalledModFile, ModInstallProgress, ModInstallResult, ModUpdateInfo, ModUpdateReport,
    ModrinthDependency, ModrinthFile, ModrinthHashes, ModrinthLicense, ModrinthProject,
    ModrinthProjectDetail, ModrinthSearchResponse, ModrinthVersion, MODS_PROGRESS_EVENT,
};
pub use mods::InstalledMod;
pub use mrpack::{
    MrpackDependencies, MrpackExportResult, MrpackFile, MrpackHashes, MrpackImportResult,
    MrpackIndex, MrpackInfo, MrpackProgress, MRPACK_PROGRESS_EVENT,
};
pub use notice::Notice;
pub use settings::{LauncherSettings, SettingsPatch, WindowState};
pub use version::{
    LatestVersions, ManifestSource, VersionManifestResponse, VersionSummary, VersionType,
};
pub use version_detail::{
    AssetIndexRef, DownloadInfo, JavaVersionRef, Library, Rule, RuleAction, VersionDetail,
    VersionDownloads,
};
