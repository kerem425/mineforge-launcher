//! Paylaşılan veri modelleri.
//!
//! Kural: her struct `#[serde(rename_all = "camelCase")]` kullanır; böylece
//! `src/types/index.ts` ile alan adları birebir eşleşir.

pub mod account;
pub mod download;
pub mod instance;
pub mod java;
pub mod launch;
pub mod modrinth;
pub mod version;
pub mod version_detail;

pub use account::{Account, AccountType};
pub use download::{DownloadProgress, DownloadResult, Sha1Check};
pub use instance::{Instance, LoaderKind};
pub use java::JavaInstallation;
pub use launch::{LaunchRequest, LaunchResult};
pub use modrinth::{ModrinthProject, ModrinthSearchResponse};
pub use version::{
    LatestVersions, ManifestSource, VersionManifestResponse, VersionSummary, VersionType,
};
pub use version_detail::{
    AssetIndexRef, DownloadInfo, JavaVersionRef, Library, Rule, RuleAction, VersionDetail,
    VersionDownloads,
};
