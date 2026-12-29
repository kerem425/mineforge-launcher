//! `.mrpack` (Modrinth mod paketi) modelleri.
//!
//! Paket bir zip arşividir; kök dizinindeki `modrinth.index.json` dosyası
//! Minecraft sürümü, mod yükleyici, indirilecek dosyalar ve `overrides/`
//! klasörlerini tanımlar.

use serde::{Deserialize, Serialize};

use super::instance::LoaderKind;

/// `mrpack://progress` event adı.
pub const MRPACK_PROGRESS_EVENT: &str = "mrpack://progress";

/// Paket dosyası indirilebilir mi? (`env.client == "unsupported"` ise atlanır)
pub fn client_supported(file: &MrpackFile) -> bool {
    match file.env.as_ref().and_then(|env| env.client.as_deref()) {
        Some(value) => !value.eq_ignore_ascii_case("unsupported"),
        None => true,
    }
}

/* -------------------------------- Index ---------------------------------- */

/// `modrinth.index.json` dosyasının tam yapısı.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MrpackIndex {
    #[serde(default)]
    pub format_version: u32,
    #[serde(default)]
    pub game: String,
    #[serde(default, alias = "versionId")]
    pub version_id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub files: Vec<MrpackFile>,
    #[serde(default)]
    pub dependencies: MrpackDependencies,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MrpackFile {
    /// Profil köküne göre göreli yol: `mods/sodium.jar`.
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub hashes: MrpackHashes,
    /// `client` / `server`: `required` | `optional` | `unsupported`.
    #[serde(default)]
    pub env: Option<MrpackEnv>,
    #[serde(default)]
    pub downloads: Vec<String>,
    #[serde(default, alias = "fileSize")]
    pub file_size: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MrpackHashes {
    #[serde(default)]
    pub sha1: String,
    #[serde(default)]
    pub sha512: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MrpackEnv {
    #[serde(default)]
    pub client: Option<String>,
    #[serde(default)]
    pub server: Option<String>,
}

/// Paketin bağımlılıkları: Minecraft sürümü + mod yükleyici sürümü.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MrpackDependencies {
    #[serde(default)]
    pub minecraft: String,
    #[serde(default, rename = "fabric-loader")]
    pub fabric_loader: Option<String>,
    #[serde(default)]
    pub forge: Option<String>,
    #[serde(default)]
    pub neoforge: Option<String>,
    #[serde(default, rename = "quilt-loader")]
    pub quilt_loader: Option<String>,
}

impl MrpackDependencies {
    /// Bağımlılıklardan `LoaderKind` + sürüm metnini çıkarır.
    pub fn loader(&self) -> (LoaderKind, Option<String>) {
        if let Some(version) = self.fabric_loader.as_ref().filter(|v| !v.trim().is_empty()) {
            return (LoaderKind::Fabric, Some(version.trim().to_string()));
        }

        if let Some(version) = self.forge.as_ref().filter(|v| !v.trim().is_empty()) {
            return (LoaderKind::Forge, Some(version.trim().to_string()));
        }

        if let Some(version) = self.neoforge.as_ref().filter(|v| !v.trim().is_empty()) {
            return (LoaderKind::Neoforge, Some(version.trim().to_string()));
        }

        if let Some(version) = self.quilt_loader.as_ref().filter(|v| !v.trim().is_empty()) {
            return (LoaderKind::Quilt, Some(version.trim().to_string()));
        }

        (LoaderKind::Vanilla, None)
    }
}

/* --------------------------- Önizleme ve sonuçlar ------------------------ */

/// `installer_inspect_mrpack` yanıtı: içe aktarmadan önce paket özeti.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MrpackInfo {
    pub name: String,
    pub version_id: String,
    pub summary: String,
    pub mc_version: String,
    pub loader: LoaderKind,
    pub loader_version: Option<String>,
    /// İndirilecek dosya sayısı (sunucuya özel `unsupported` dosyalar hariç).
    pub file_count: u32,
    /// Atlanacak dosya sayısı (`env.client == "unsupported"`).
    pub skipped_count: u32,
    pub total_size: u64,
}

/// `mrpack://progress` event yükü.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MrpackProgress {
    pub task_id: String,
    pub pack_name: String,
    /// `preparing` | `downloading` | `overrides` | `finished`
    pub stage: String,
    pub file_name: String,
    pub completed_files: u64,
    pub total_files: u64,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub percent: f64,
    pub finished: bool,
    pub message: String,
    /// Arayüz çeviri anahtarı (`mrpack.stage.<aşama>`).
    pub message_key: String,
}

/// `installer_import_mrpack` sonucu.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MrpackImportResult {
    pub task_id: String,
    pub instance: super::instance::Instance,
    pub pack_name: String,
    pub files_installed: u64,
    pub files_skipped: u64,
    pub overrides_copied: u64,
    pub downloaded_files: u64,
    pub cached_files: u64,
    pub total_bytes: u64,
    /// İçe aktarma sırasında atlanan dosyalar vb. (i18n anahtarlı).
    pub warnings: Vec<super::notice::Notice>,
}

/// `installer_export_mrpack` sonucu: profil `.mrpack` olarak dışa aktarıldı.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MrpackExportResult {
    /// Yazılan `.mrpack` dosyasının tam yolu.
    pub path: String,
    /// `modrinth.index.json` içine yazılan (Modrinth'te tanınan) mod sayısı.
    pub files: u32,
    /// `overrides/` altına kopyalanan dosya sayısı (tanınmayan modlar dahil).
    pub overrides: u32,
    /// Modrinth'te bulunamayan (overrides'a taşınan) mod sayısı.
    pub unknown_mods: u32,
    /// Toplam yazılan bayt (yaklaşık, sıkıştırılmamış toplam).
    pub total_bytes: u64,
}
