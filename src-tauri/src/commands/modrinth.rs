//! Modrinth API istemcisi: arama, proje detayı, sürüm listesi ve **mod kurulumu**.
//!
//! Kurulum akışı:
//! 1. Hedef profilin Minecraft sürümü + yükleyicisine göre uyumlu sürüm seçilir.
//! 2. `required` bağımlılıklar **özyinelemeli** çözülür (ziyaret edilen projeler
//!    kümesi döngüsel bağımlılıklara karşı korur).
//! 3. Her modun `primary` (veya `.jar`) dosyası `mods/` klasörüne **SHA1
//!    doğrulamalı** indirilir; ilerleme `mods://progress` event'i ile yayınlanır.
//!
//! Tüm HTTP ve disk işlemleri async (`reqwest`, `tokio::fs`); UI bloke olmaz.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use serde::de::DeserializeOwned;
use tauri::{AppHandle, Emitter, State};

use crate::commands::downloader;
use crate::error::{AppError, AppResult};
use crate::models::modrinth::RawSearchResponse;
use crate::models::{
    InstalledModFile, ModInstallProgress, ModInstallResult, ModUpdateInfo, ModUpdateReport,
    ModrinthDependency, ModrinthFile, ModrinthProjectDetail, ModrinthSearchResponse,
    ModrinthVersion, Notice, MODS_PROGRESS_EVENT,
};
use crate::AppState;

const MODRINTH_API: &str = "https://api.modrinth.com/v2";
const MODRINTH_SEARCH_URL: &str = "https://api.modrinth.com/v2/search";
const DEFAULT_LIMIT: u32 = 20;
const MAX_LIMIT: u32 = 100;
/// Modrinth API istek zaman aşımı.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
/// İlerleme event'i aralığı.
const EMIT_INTERVAL: Duration = Duration::from_millis(120);

/// `POST /v2/version_files` isteğinde tek seferde gönderilecek SHA1 sayısı.
const VERSION_FILES_CHUNK: usize = 50;
/// Kurulu jar'ların SHA1'i hesaplanırken eşzamanlı dosya sayısı.
const HASH_CONCURRENCY: usize = 8;
/// Proje başına sürüm listesi sorgusunda eşzamanlı istek sayısı.
const UPDATE_LOOKUP_CONCURRENCY: usize = 8;

/// Arama facet'inde kullanılabilecek proje türleri.
const SEARCH_PROJECT_TYPES: &[&str] = &["mod", "modpack", "resourcepack", "shader", "datapack"];

/// `project_type` parametresini Modrinth facet'ine çevirir.
///
/// Boş/verilmemiş → `mod`. Bilinmeyen tür → Türkçe hata.
fn search_project_type_facet(project_type: Option<&str>) -> AppResult<String> {
    let value = project_type
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_ascii_lowercase)
        .unwrap_or_else(|| "mod".to_string());

    if !SEARCH_PROJECT_TYPES.contains(&value.as_str()) {
        return Err(AppError::Config(format!(
            "Geçersiz proje türü: {value} (desteklenen: {})",
            SEARCH_PROJECT_TYPES.join(", ")
        )));
    }

    Ok(format!(r#"["project_type:{value}"]"#))
}

/* ------------------------------- Yardımcılar ----------------------------- */

/// Proje kimliği/slug güvenli mi? (URL ve yol enjeksiyonuna karşı)
pub(crate) fn is_safe_project_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && !value.contains("..")
        && !value.contains('/')
        && !value.contains('\\')
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// Modrinth'ten gelen dosya adını güvenli tek dosya adına indirger.
pub(crate) fn safe_file_name(name: &str) -> AppResult<String> {
    let file_name = Path::new(name)
        .file_name()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_default();

    if file_name.is_empty() || file_name.contains("..") {
        return Err(AppError::Other(format!(
            "Modrinth geçersiz dosya adı döndürdü: {name}"
        )));
    }

    Ok(file_name)
}

/// İnsan okunur bayt biçimi (UI'daki `formatBytes` ile aynı mantık).
fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];

    if bytes == 0 {
        return "0 B".to_string();
    }

    let mut value = bytes as f64;
    let mut unit = 0usize;

    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }

    if unit == 0 {
        format!("{} {}", bytes, UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// Modrinth API'den JSON alır; 404'te Türkçe anlaşılır hata döner.
async fn get_json<T: DeserializeOwned>(
    http: &reqwest::Client,
    url: &str,
    not_found_message: &str,
) -> AppResult<T> {
    let response = http
        .get(url)
        .timeout(REQUEST_TIMEOUT)
        .send()
        .await
        .map_err(|err| {
            AppError::Other(format!(
                "Modrinth'e ulaşılamadı: {err}. İnternet bağlantınızı kontrol edin."
            ))
        })?;

    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Err(AppError::Other(not_found_message.to_string()));
    }

    if !response.status().is_success() {
        return Err(AppError::Other(format!(
            "Modrinth isteği başarısız (HTTP {}).",
            response.status()
        )));
    }

    Ok(response.json().await?)
}

async fn fetch_project(
    http: &reqwest::Client,
    project_id: &str,
) -> AppResult<ModrinthProjectDetail> {
    get_json(
        http,
        &format!("{MODRINTH_API}/project/{project_id}"),
        &format!("Modrinth projesi bulunamadı: {project_id}"),
    )
    .await
}

pub(crate) async fn fetch_versions(
    http: &reqwest::Client,
    project_id: &str,
) -> AppResult<Vec<ModrinthVersion>> {
    get_json(
        http,
        &format!("{MODRINTH_API}/project/{project_id}/version"),
        &format!("Modrinth projesi bulunamadı: {project_id}"),
    )
    .await
}

pub(crate) async fn fetch_version(
    http: &reqwest::Client,
    version_id: &str,
) -> AppResult<ModrinthVersion> {
    get_json(
        http,
        &format!("{MODRINTH_API}/version/{version_id}"),
        &format!("Modrinth sürümü bulunamadı: {version_id}"),
    )
    .await
}

/// Modrinth üzerinde mod arar.
///
/// - `loaders`: ["fabric", "forge"] gibi yükleyici filtresi (opsiyonel).
/// - `project_type`: `mod` (varsayılan) | `modpack` | `resourcepack` | `shader` | `datapack`.
/// - Sonuçlar ilgi sırasına göre (Modrinth relevance) döner.
///
/// Frontend: `invoke("modrinth_search_mods", { query, limit, offset, loaders, projectType })`
#[tauri::command]
pub async fn modrinth_search_mods(
    state: State<'_, AppState>,
    query: String,
    limit: Option<u32>,
    offset: Option<u32>,
    loaders: Option<Vec<String>>,
    project_type: Option<String>,
) -> AppResult<ModrinthSearchResponse> {
    let limit = limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
    let offset = offset.unwrap_or(0);

    // facets = [["project_type:mod"], ["categories:fabric","categories:forge"]]
    let mut facets: Vec<String> = vec![search_project_type_facet(project_type.as_deref())?];

    if let Some(loaders) = loaders.as_ref() {
        let normalized: Vec<String> = loaders
            .iter()
            .filter(|loader| !loader.trim().is_empty())
            .map(|loader| format!("\"categories:{}\"", loader.trim().to_lowercase()))
            .collect();

        if !normalized.is_empty() {
            facets.push(format!("[{}]", normalized.join(",")));
        }
    }

    let params: Vec<(&str, String)> = vec![
        ("query", query),
        ("limit", limit.to_string()),
        ("offset", offset.to_string()),
        ("facets", format!("[{}]", facets.join(","))),
    ];

    let response = state
        .http
        .get(MODRINTH_SEARCH_URL)
        .query(&params)
        .send()
        .await?;

    if !response.status().is_success() {
        return Err(AppError::Other(format!(
            "Modrinth isteği başarısız (HTTP {}). İnternet bağlantınızı kontrol edin.",
            response.status()
        )));
    }

    let raw: RawSearchResponse = response.json().await?;

    Ok(ModrinthSearchResponse {
        hits: raw.hits,
        offset: raw.offset,
        limit: raw.limit,
        total_hits: raw.total_hits,
    })
}

/* --------------------------- Proje detayı / sürümler ---------------------- */

/// Proje detayını döndürür (`GET /v2/project/{id}`).
///
/// Frontend: `invoke("modrinth_get_project", { projectId })`
#[tauri::command]
pub async fn modrinth_get_project(
    state: State<'_, AppState>,
    project_id: String,
) -> AppResult<ModrinthProjectDetail> {
    let project_id = project_id.trim();

    if !is_safe_project_id(project_id) {
        return Err(AppError::Other(format!(
            "Geçersiz Modrinth proje kimliği: {project_id}"
        )));
    }

    fetch_project(&state.http, project_id).await
}

/// Projenin sürümlerini (en yeniden eskiye) döndürür.
///
/// - `mc_version`: verilirse yalnızca bu Minecraft sürümünü destekleyen sürümler.
/// - `loader`: verilirse yalnızca bu yükleyiciyi (`fabric`, `forge`...) destekleyenler.
///
/// Frontend: `invoke("modrinth_list_versions", { projectId, mcVersion, loader })`
#[tauri::command]
pub async fn modrinth_list_versions(
    state: State<'_, AppState>,
    project_id: String,
    mc_version: Option<String>,
    loader: Option<String>,
) -> AppResult<Vec<ModrinthVersion>> {
    let project_id = project_id.trim();

    if !is_safe_project_id(project_id) {
        return Err(AppError::Other(format!(
            "Geçersiz Modrinth proje kimliği: {project_id}"
        )));
    }

    let mut versions = fetch_versions(&state.http, project_id).await?;
    let compat = Compatibility::new(mc_version.as_deref(), loader.as_deref());

    if compat.is_filtered() {
        versions.retain(|version| compat.matches(version));
    }

    sort_newest_first(&mut versions);

    Ok(versions)
}

/// Sürümleri yayın tarihine göre yeniden eskiye sıralar.
fn sort_newest_first(versions: &mut [ModrinthVersion]) {
    versions.sort_by(|a, b| b.date_published.cmp(&a.date_published));
}

/* --------------------------- Uyumluluk kuralları -------------------------- */

/// Hedef profil için uyumluluk filtresi.
#[derive(Debug, Clone, Default)]
pub(crate) struct Compatibility {
    pub mc_version: Option<String>,
    pub loader: Option<String>,
}

impl Compatibility {
    pub(crate) fn new(mc_version: Option<&str>, loader: Option<&str>) -> Self {
        let normalize = |value: Option<&str>| {
            value
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(|value| value.to_ascii_lowercase())
        };

        Self {
            mc_version: normalize(mc_version),
            loader: normalize(loader),
        }
    }

    /// Herhangi bir filtre aktif mi?
    pub(crate) fn is_filtered(&self) -> bool {
        self.mc_version.is_some() || self.loader.is_some()
    }

    /// Sürüm bu profille uyumlu mu? (filtre yoksa her zaman `true`)
    pub(crate) fn matches(&self, version: &ModrinthVersion) -> bool {
        let mc_ok = match self.mc_version.as_deref() {
            Some(mc) => version
                .game_versions
                .iter()
                .any(|value| value.eq_ignore_ascii_case(mc)),
            None => true,
        };

        let loader_ok = match self.loader.as_deref() {
            Some(loader) => version
                .loaders
                .iter()
                .any(|value| value.eq_ignore_ascii_case(loader)),
            None => true,
        };

        mc_ok && loader_ok
    }
}

/// Sürümün indirilecek dosyasını seçer: `primary: true` → ilk `.jar` → ilk dosya.
pub(crate) fn pick_primary_file(version: &ModrinthVersion) -> Option<&ModrinthFile> {
    version
        .files
        .iter()
        .find(|file| file.primary)
        .or_else(|| {
            version
                .files
                .iter()
                .find(|file| file.filename.to_ascii_lowercase().ends_with(".jar"))
        })
        .or_else(|| version.files.first())
}

/// Yalnızca `required` bağımlılıkları döndürür (sıra korunur).
pub(crate) fn required_dependencies(version: &ModrinthVersion) -> Vec<&ModrinthDependency> {
    version
        .dependencies
        .iter()
        .filter(|dependency| dependency.dependency_type.eq_ignore_ascii_case("required"))
        .collect()
}

/// Ziyaret edilen projeler kümesi — döngüsel/tekrarlı bağımlılık koruması.
#[derive(Debug, Default)]
pub(crate) struct VisitedProjects {
    seen: HashSet<String>,
}

impl VisitedProjects {
    /// Proje ilk kez görülüyorsa `true` döner ve kaydeder; tekrar ise `false`.
    pub(crate) fn mark(&mut self, project_id: &str) -> bool {
        self.seen.insert(project_id.to_ascii_lowercase())
    }

    /// Testlerde ziyaret edilen proje sayısını doğrulamak için.
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.seen.len()
    }
}

/* ------------------------ Bağımlılık çözümleme ---------------------------- */

/// Çözümleme sonucu kurulacak tek mod.
#[derive(Debug, Clone)]
pub(crate) struct PlannedMod {
    pub project_id: String,
    pub version: ModrinthVersion,
    pub is_dependency: bool,
}

/// Kök modu ve tüm `required` bağımlılıklarını **özyinelemeli** (BFS) çözer.
///
/// Dönen listede önce kök mod, sonra bağımlılıklar bulunur. `VisitedProjects`
/// sayesinde döngüsel bağımlılıklar (A→B→A) sonsuz döngüye yol açmaz; aynı
/// proje iki farklı modun bağımlılığıysa yalnızca bir kez eklenir.
pub(crate) async fn resolve_mod_plan(
    http: &reqwest::Client,
    project_id: &str,
    version_id: Option<&str>,
    compat: &Compatibility,
) -> AppResult<(Vec<PlannedMod>, Vec<Notice>)> {
    let mut warnings: Vec<Notice> = Vec::new();

    // 1) Kök sürüm: açıkça seçildiyse onu, değilse uyumlu en yeniyi kullan.
    let root_version = match version_id {
        Some(id) => fetch_version(http, id).await?,
        None => {
            let mut versions = fetch_versions(http, project_id).await?;
            versions.retain(|version| compat.matches(version));
            sort_newest_first(&mut versions);

            versions.into_iter().next().ok_or_else(|| {
                AppError::Other(format!(
                    "Bu profil için uyumlu mod sürümü bulunamadı: {project_id}"
                ))
            })?
        }
    };

    let mut visited = VisitedProjects::default();
    visited.mark(&root_version.project_id);

    let mut queue: VecDeque<PlannedMod> = VecDeque::new();
    queue.push_back(PlannedMod {
        project_id: root_version.project_id.clone(),
        version: root_version,
        is_dependency: false,
    });

    let mut plan: Vec<PlannedMod> = Vec::new();

    while let Some(current) = queue.pop_front() {
        for dependency in required_dependencies(&current.version) {
            let dep_project = match dependency.project_id.clone() {
                Some(id) => id,
                None => match dependency.version_id.as_deref() {
                    Some(id) => match fetch_version(http, id).await {
                        Ok(version) => version.project_id,
                        Err(_) => {
                            warnings.push(Notice::new(
                                "mods.warn.depInfoFailed",
                                &[id],
                                format!("Bağımlılık bilgisi alınamadı: {id}"),
                            ));
                            continue;
                        }
                    },
                    None => continue,
                },
            };

            if !is_safe_project_id(&dep_project) {
                continue;
            }

            // Döngüsel / tekrarlı bağımlılık koruması.
            if !visited.mark(&dep_project) {
                continue;
            }

            if let Some(version) =
                resolve_dependency_version(http, compat, dependency, &dep_project, &mut warnings)
                    .await
            {
                queue.push_back(PlannedMod {
                    project_id: dep_project,
                    version,
                    is_dependency: true,
                });
            }
        }

        plan.push(current);
    }

    Ok((plan, warnings))
}

/// Bir bağımlılık için uygun sürümü seçer.
///
/// Öncelik: sabitlenmiş `version_id` (profiIle uyumluysa) → projenin uyumlu en
/// yeni sürümü. Hiçbiri yoksa uyarı eklenir ve `None` döner (kurulum devam eder).
async fn resolve_dependency_version(
    http: &reqwest::Client,
    compat: &Compatibility,
    dependency: &ModrinthDependency,
    dep_project: &str,
    warnings: &mut Vec<Notice>,
) -> Option<ModrinthVersion> {
    let label = dependency
        .file_name
        .clone()
        .unwrap_or_else(|| dep_project.to_string());

    // 1) Sabitlenmiş sürüm varsa ve bu profille uyumluysa onu kullan.
    if let Some(version_id) = dependency.version_id.as_deref() {
        if let Ok(version) = fetch_version(http, version_id).await {
            if compat.matches(&version) {
                return Some(version);
            }

            warnings.push(Notice::new(
                "mods.warn.depVersionIncompatible",
                &[&label],
                format!(
                    "{label}: bağımlılığın sabitlenmiş sürümü bu profille uyumlu değil; \
                     uyumlu sürüm aranıyor."
                ),
            ));
        }
    }

    // 2) Projenin uyumlu en yeni sürümü.
    match fetch_versions(http, dep_project).await {
        Ok(mut versions) => {
            versions.retain(|version| compat.matches(version));
            sort_newest_first(&mut versions);

            match versions.into_iter().next() {
                Some(version) => Some(version),
                None => {
                    warnings.push(Notice::new(
                        "mods.warn.depNoCompatible",
                        &[&label],
                        format!("{label} için bu profille uyumlu sürüm bulunamadı."),
                    ));
                    None
                }
            }
        }
        Err(_) => {
            warnings.push(Notice::new(
                "mods.warn.depProjectNotFound",
                &[dep_project],
                format!("Bağımlılık projesi bulunamadı: {dep_project}"),
            ));
            None
        }
    }
}

/* ------------------------------- Mod kurulumu ---------------------------- */

/// `mods://progress` yayınlayıcı (throttle + sayaçlar).
struct ModProgress<'a> {
    app: &'a AppHandle,
    task_id: &'a str,
    instance_id: &'a str,
    project_id: &'a str,
    total_files: u64,
    total_bytes: u64,
    completed: u64,
    bytes: u64,
    last_emit: Instant,
}

impl ModProgress<'_> {
    /// `message_key` boş bırakılırsa arayüz `message` metnine düşer
    /// (hata gibi dinamik metinler için).
    fn emit(
        &mut self,
        file_name: &str,
        finished: bool,
        message: &str,
        message_key: &str,
        force: bool,
    ) {
        if !force && self.last_emit.elapsed() < EMIT_INTERVAL {
            return;
        }

        self.last_emit = Instant::now();

        let percent = if self.total_files > 0 {
            (self.completed as f64 / self.total_files as f64 * 100.0).clamp(0.0, 100.0)
        } else if finished {
            100.0
        } else {
            0.0
        };

        let _ = self.app.emit(
            MODS_PROGRESS_EVENT,
            ModInstallProgress {
                task_id: self.task_id.to_string(),
                instance_id: self.instance_id.to_string(),
                project_id: self.project_id.to_string(),
                file_name: file_name.to_string(),
                completed_files: self.completed,
                total_files: self.total_files,
                downloaded_bytes: self.bytes,
                total_bytes: self.total_bytes,
                percent,
                finished,
                message: message.to_string(),
                message_key: message_key.to_string(),
            },
        );
    }
}

/// İndirilecek tek mod dosyası (çözümlemeden üretilir).
struct PendingModFile {
    project_id: String,
    version: ModrinthVersion,
    is_dependency: bool,
    file_name: String,
    dest: PathBuf,
    url: String,
    sha1: String,
    size: u64,
}

/// Seçilen modu ve `required` bağımlılıklarını profilin `mods/` klasörüne kurar.
///
/// Hedef profilin Minecraft sürümü + yükleyicisi uyumluluk filtresi olarak
/// kullanılır. Dosyalar **SHA1 doğrulamalı** indirilir; zaten diskte olan ve
/// hash'i tutan dosyalar yeniden indirilmez.
///
/// Frontend: `invoke("modrinth_install_mod", { instanceId, projectId, versionId })`
#[tauri::command]
pub async fn modrinth_install_mod(
    app: AppHandle,
    state: State<'_, AppState>,
    instance_id: String,
    project_id: String,
    version_id: Option<String>,
) -> AppResult<ModInstallResult> {
    use crate::commands::installer::{instance_dir, is_safe_id};
    use crate::commands::instances::load_instances;

    let project_id = project_id.trim().to_string();

    if !is_safe_id(&instance_id) {
        return Err(AppError::Config(format!(
            "Geçersiz profil kimliği: {instance_id}"
        )));
    }

    if !is_safe_project_id(&project_id) {
        return Err(AppError::Other(format!(
            "Geçersiz Modrinth proje kimliği: {project_id}"
        )));
    }

    // Hedef profil: Minecraft sürümü + yükleyici uyumluluğu buradan gelir.
    let store = load_instances(&app).await?;
    let instance = store
        .instances
        .into_iter()
        .find(|instance| instance.id == instance_id)
        .ok_or_else(|| AppError::NotFound(format!("Profil bulunamadı: {instance_id}")))?;

    let compat = Compatibility::new(
        Some(instance.mc_version.as_str()),
        instance.loader.modrinth_loader(),
    );

    let mods_dir = instance_dir(&app, &instance_id)?.join("mods");
    tokio::fs::create_dir_all(&mods_dir).await?;

    let task_id = format!("mod-{instance_id}-{project_id}");
    let http = state.http.clone();

    // 1) Kök + bağımlılık planı (döngü korumalı).
    let (plan, mut warnings) =
        resolve_mod_plan(&http, &project_id, version_id.as_deref(), &compat).await?;

    // 2) İndirme listesi (dosyası olmayan modlar uyarıya düşer).
    let mut pending: Vec<PendingModFile> = Vec::new();

    for planned in plan {
        let Some(file) = pick_primary_file(&planned.version) else {
            warnings.push(Notice::new(
                "mods.warn.noDownloadableFile",
                &[&planned.version.name],
                format!("{}: indirilebilir dosya bulunamadı.", planned.version.name),
            ));
            continue;
        };

        // `file`, `planned.version`'a ödünç bağlı; taşımadan önce değerleri al.
        let file_name = safe_file_name(&file.filename)?;
        let dest = mods_dir.join(&file_name);
        let url = file.url.clone();
        let sha1 = file.hashes.sha1.clone();
        let size = file.size;

        pending.push(PendingModFile {
            project_id: planned.project_id,
            version: planned.version,
            is_dependency: planned.is_dependency,
            dest,
            file_name,
            url,
            sha1,
            size,
        });
    }

    if pending.is_empty() {
        return Err(AppError::Other(format!(
            "Kurulacak uygun dosya bulunamadı: {project_id}"
        )));
    }

    // 3) SHA1 doğrulamalı indirme + ilerleme.
    let total_files = pending.len() as u64;
    let total_bytes = pending.iter().map(|item| item.size).sum::<u64>();

    let mut progress = ModProgress {
        app: &app,
        task_id: &task_id,
        instance_id: &instance_id,
        project_id: &project_id,
        total_files,
        total_bytes,
        completed: 0,
        bytes: 0,
        last_emit: Instant::now() - EMIT_INTERVAL,
    };

    let planned_count = pending.len();
    progress.emit(
        "",
        false,
        &format!(
            "{planned_count} mod dosyası indiriliyor ({})...",
            format_bytes(total_bytes)
        ),
        "mods.progress.preparing",
        true,
    );

    let mut installed: Vec<InstalledModFile> = Vec::with_capacity(pending.len());
    let mut downloaded_files: u64 = 0;
    let mut cached_files: u64 = 0;

    for item in pending {
        let has_sha1 = !item.sha1.is_empty();

        // Zaten diskte ve SHA1 tutuyorsa ağa çıkılmaz.
        let cached = has_sha1 && downloader::file_sha1_matches(&item.dest, &item.sha1).await;
        let expected = has_sha1.then_some(item.sha1.as_str());

        match downloader::download_file_verified_quiet(&app, &http, &item.url, &item.dest, expected)
            .await
        {
            Ok(result) => {
                if cached {
                    cached_files += 1;
                } else {
                    downloaded_files += 1;
                }

                progress.completed += 1;
                progress.bytes += result.bytes;

                let (message, message_key) = if cached {
                    (
                        format!("Önbellekten kullanıldı: {}", item.file_name),
                        "mods.progress.cached",
                    )
                } else {
                    (
                        format!("İndirildi: {}", item.file_name),
                        "mods.progress.downloaded",
                    )
                };

                progress.emit(&item.file_name, false, &message, message_key, false);

                installed.push(InstalledModFile {
                    project_id: item.project_id,
                    version_id: item.version.id.clone(),
                    name: item.version.name.clone(),
                    file_name: item.file_name,
                    path: item.dest.to_string_lossy().to_string(),
                    sha1: result.sha1,
                    size: result.bytes,
                    is_dependency: item.is_dependency,
                    cached,
                });
            }
            Err(err) => {
                progress.emit(
                    &item.file_name,
                    true,
                    &format!("İndirme başarısız: {err}"),
                    "",
                    true,
                );
                return Err(err);
            }
        }
    }

    progress.emit(
        "",
        true,
        "Mod kurulumu tamamlandı",
        "mods.progress.finished",
        true,
    );

    // `progress` ödünçleri bitti → sahiplenilen alanlar sonuca taşınabilir.
    let downloaded_bytes = progress.bytes;

    Ok(ModInstallResult {
        task_id,
        instance_id,
        project_id,
        installed,
        warnings,
        downloaded_files,
        cached_files,
        total_bytes: downloaded_bytes,
    })
}

/* -------------------------- Güncelleme kontrolü --------------------------- */

/// `POST /v2/version_files` istek gövdesi (çoklu SHA1 → sürüm sorgusu).
#[derive(serde::Serialize)]
struct VersionFilesRequest<'a> {
    hashes: &'a [String],
    algorithm: &'a str,
}

/// Birden çok SHA1 özetini Modrinth'e sorar: `sha1 → sürüm`.
///
/// İstekler `VERSION_FILES_CHUNK` (50) parçalara bölünür. Modrinth'te
/// bulunmayan özetler yanıt haritasında yer almaz.
pub(crate) async fn fetch_version_files(
    http: &reqwest::Client,
    hashes: &[String],
) -> AppResult<HashMap<String, ModrinthVersion>> {
    let mut result: HashMap<String, ModrinthVersion> = HashMap::new();

    for chunk in hashes.chunks(VERSION_FILES_CHUNK) {
        let response = http
            .post(format!("{MODRINTH_API}/version_files"))
            .json(&VersionFilesRequest {
                hashes: chunk,
                algorithm: "sha1",
            })
            .timeout(REQUEST_TIMEOUT)
            .send()
            .await
            .map_err(|err| {
                AppError::Other(format!(
                    "Modrinth'e ulaşılamadı: {err}. İnternet bağlantınızı kontrol edin."
                ))
            })?;

        if !response.status().is_success() {
            return Err(AppError::Other(format!(
                "Modrinth sürüm sorgusu başarısız (HTTP {}).",
                response.status()
            )));
        }

        let map: HashMap<String, ModrinthVersion> = response.json().await?;
        result.extend(map);
    }

    Ok(result)
}

/// Sürüm listesini getirir; Modrinth **429** (hız sınırı) dönerse kısa bir
/// bekleyişten sonra bir kez daha dener.
///
/// 375+ modlu paketlerde (Homestead gibi) proje başına bir istek gerekir ve
/// Modrinth'in dakikalık 300 istek sınırına yaklaşılabilir.
async fn fetch_versions_with_retry(
    http: &reqwest::Client,
    project_id: &str,
) -> AppResult<Vec<ModrinthVersion>> {
    match fetch_versions(http, project_id).await {
        Ok(versions) => Ok(versions),
        Err(err) if err.to_string().contains("429") => {
            tokio::time::sleep(Duration::from_millis(1500)).await;
            fetch_versions(http, project_id).await
        }
        Err(err) => Err(err),
    }
}

/// Profil için uyumlu **en yeni** sürümü seçer (yayın tarihine göre).
pub(crate) fn latest_compatible_version<'a>(
    versions: &'a [ModrinthVersion],
    compat: &Compatibility,
) -> Option<&'a ModrinthVersion> {
    versions
        .iter()
        .filter(|version| !compat.is_filtered() || compat.matches(version))
        .max_by(|a, b| a.date_published.cmp(&b.date_published))
}

/// `mods/` altındaki mod dosyalarının SHA1 özetlerini hesaplar: `(ad, sha1)`.
///
/// `.jar.disabled` dosyalar da taranır (içerik aynıdır) — devre dışı bir mod
/// için de güncelleme yoklanabilir. Okunamayan dosyalar sessizce atlanır.
async fn collect_mod_hashes(mods_dir: &Path) -> Vec<(String, String)> {
    use crate::models::mods::is_mod_file;

    let mut entries = match tokio::fs::read_dir(mods_dir).await {
        Ok(entries) => entries,
        Err(_) => return Vec::new(),
    };

    let mut files: Vec<(String, PathBuf)> = Vec::new();

    while let Ok(Some(entry)) = entries.next_entry().await {
        let file_name = entry.file_name().to_string_lossy().to_string();

        if !is_mod_file(&file_name) {
            continue;
        }

        files.push((file_name, entry.path()));
    }

    let hashed =
        futures_util::stream::iter(files.into_iter().map(|(file_name, path)| async move {
            match downloader::hash_file_sha1(&path).await {
                Ok(sha1) => Some((file_name, sha1.to_ascii_lowercase())),
                Err(_) => None,
            }
        }))
        .buffer_unordered(HASH_CONCURRENCY)
        .collect::<Vec<Option<(String, String)>>>()
        .await;

    hashed.into_iter().flatten().collect()
}

/// Kurulu modlar için güncelleme kontrolü yapar.
///
/// Akış: `mods/` altındaki `.jar` / `.jar.disabled` dosyalarının SHA1'i →
/// `POST /v2/version_files` → proje başına uyumlu en yeni sürüm
/// (`GET /v2/project/{id}/version` + MC sürümü/yükleyici filtresi) → karşılaştırma.
///
/// Modrinth'te bulunmayan (özel/yerel) dosyalar **sessizce** atlanır ve
/// `unknown` sayacına eklenir.
///
/// Frontend: `invoke("mods_check_updates", { instanceId })`
#[tauri::command]
pub async fn mods_check_updates(
    app: AppHandle,
    state: State<'_, AppState>,
    instance_id: String,
) -> AppResult<ModUpdateReport> {
    use crate::commands::installer::{instance_dir, is_safe_id};
    use crate::commands::instances::load_instances;
    use crate::models::mods::{base_mod_name, display_mod_name};

    if !is_safe_id(&instance_id) {
        return Err(AppError::Config(format!(
            "Geçersiz profil kimliği: {instance_id}"
        )));
    }

    let store = load_instances(&app).await?;
    let instance = store
        .instances
        .into_iter()
        .find(|instance| instance.id == instance_id)
        .ok_or_else(|| AppError::NotFound(format!("Profil bulunamadı: {instance_id}")))?;

    let mods_dir = instance_dir(&app, &instance_id)?.join("mods");
    let hashed = collect_mod_hashes(&mods_dir).await;

    if hashed.is_empty() {
        return Ok(ModUpdateReport {
            checked: 0,
            unknown: 0,
            updates: Vec::new(),
            warnings: Vec::new(),
        });
    }

    let sha1s: Vec<String> = hashed.iter().map(|(_, sha1)| sha1.clone()).collect();
    let matched = fetch_version_files(&state.http, &sha1s).await?;

    let compat = Compatibility::new(
        Some(instance.mc_version.as_str()),
        instance.loader.modrinth_loader(),
    );

    // Aynı projeden kurulu tek dosya (proje başına birden fazla olabilir).
    struct Candidate {
        file_name: String,
        mod_name: String,
        current: ModrinthVersion,
    }

    let mut by_project: HashMap<String, Vec<Candidate>> = HashMap::new();
    let mut unknown: u32 = 0;

    for (file_name, sha1) in &hashed {
        match matched.get(sha1) {
            Some(version) => {
                by_project
                    .entry(version.project_id.clone())
                    .or_default()
                    .push(Candidate {
                        file_name: file_name.clone(),
                        mod_name: display_mod_name(base_mod_name(file_name)),
                        current: version.clone(),
                    });
            }
            // Modrinth'te yok (özel/yerel mod) → sessizce atla.
            None => unknown += 1,
        }
    }

    let checked = hashed.len() as u32 - unknown;

    // Her proje için uyumlu en yeni sürüm (eşzamanlı, sınırlı sayıda istek).
    let project_ids: Vec<String> = by_project.keys().cloned().collect();

    let latest_versions: Vec<(String, Result<Option<ModrinthVersion>, String>)> =
        futures_util::stream::iter(project_ids.into_iter().map(|project_id| {
            let http = state.http.clone();
            let compat = compat.clone();

            async move {
                let latest = match fetch_versions_with_retry(&http, &project_id).await {
                    Ok(versions) => Ok(latest_compatible_version(&versions, &compat).cloned()),
                    Err(err) => Err(err.to_string()),
                };

                (project_id, latest)
            }
        }))
        .buffer_unordered(UPDATE_LOOKUP_CONCURRENCY)
        .collect()
        .await;

    let latest_map: HashMap<String, Result<Option<ModrinthVersion>, String>> =
        latest_versions.into_iter().collect();

    let mut warnings: Vec<Notice> = Vec::new();
    let mut updates: Vec<ModUpdateInfo> = Vec::new();

    for (project_id, candidates) in by_project {
        let latest = match latest_map.get(&project_id) {
            Some(Ok(Some(latest))) => latest.clone(),
            Some(Ok(None)) => {
                warnings.push(Notice::new(
                    "mods.warn.updateNoCompatible",
                    &[&project_id],
                    format!(
                        "Uyumlu sürüm bulunamadı (proje: {project_id}); güncelleme önerilmedi."
                    ),
                ));
                continue;
            }
            Some(Err(err)) => {
                warnings.push(Notice::new(
                    "mods.warn.updateListFailed",
                    &[&project_id, &err],
                    format!("Sürüm listesi alınamadı ({project_id}): {err}"),
                ));
                continue;
            }
            None => continue,
        };

        let latest_file_name = pick_primary_file(&latest).map(|file| file.filename.clone());

        for candidate in candidates {
            // Kurulu sürüm zaten en yeni uyumlu sürüm → güncelleme yok.
            if latest.id == candidate.current.id {
                continue;
            }

            updates.push(ModUpdateInfo {
                file_name: candidate.file_name,
                mod_name: candidate.mod_name,
                project_id: project_id.clone(),
                project_title: None,
                current_version: Some(candidate.current.version_number),
                current_version_id: Some(candidate.current.id),
                latest_version: Some(latest.version_number.clone()),
                latest_version_id: Some(latest.id.clone()),
                latest_file_name: latest_file_name.clone(),
                has_update: true,
            });
        }
    }

    // Güncelleme önerilen projelerin başlıklarını getir (yalnız birkaç istek).
    if !updates.is_empty() {
        let unique_projects: HashSet<String> =
            updates.iter().map(|item| item.project_id.clone()).collect();

        let titles: HashMap<String, String> =
            futures_util::stream::iter(unique_projects.into_iter().map(|project_id| {
                let http = state.http.clone();

                async move {
                    let title = match fetch_project(&http, &project_id).await {
                        Ok(project) => project.title,
                        Err(_) => String::new(),
                    };

                    (project_id, title)
                }
            }))
            .buffer_unordered(UPDATE_LOOKUP_CONCURRENCY)
            .collect()
            .await;

        for update in &mut updates {
            if let Some(title) = titles.get(&update.project_id) {
                if !title.trim().is_empty() {
                    update.project_title = Some(title.clone());
                }
            }
        }
    }

    // İstikrarlı sıra: listede mod adına göre alfabetik.
    updates.sort_by(|a, b| a.mod_name.to_lowercase().cmp(&b.mod_name.to_lowercase()));

    Ok(ModUpdateReport {
        checked,
        unknown,
        updates,
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version_from_json(json: &str) -> ModrinthVersion {
        serde_json::from_str(json).expect("sürüm JSON'u ayrıştırılamadı")
    }

    /// Modrinth'in gerçek `/v2/project/{id}/version` kaydından kısaltılmış örnek.
    fn sample_version_json() -> &'static str {
        r#"{
            "id": "Q5eO2uNw",
            "project_id": "AANobbMI",
            "name": "Sodium 0.9.4 for Fabric 1.21.4",
            "version_number": "mc1.21.4-0.9.4-fabric",
            "version_type": "release",
            "date_published": "2025-01-10T10:00:00.000000Z",
            "downloads": 123456,
            "game_versions": ["1.21.4", "1.21.3"],
            "loaders": ["fabric", "quilt"],
            "files": [
                { "filename": "sodium-fabric-0.9.4.jar", "primary": true, "size": 2228088,
                  "url": "https://cdn.modrinth.com/data/AANobbMI/versions/Q5eO2uNw/sodium.jar",
                  "hashes": { "sha1": "db5d21e783f2cf8d8beaaca2e4e41acf39368463", "sha512": "e4de" } }
            ],
            "dependencies": [
                { "version_id": "abc123", "project_id": "P7dR8mSH", "file_name": "fabric-api",
                  "dependency_type": "required" },
                { "version_id": null, "project_id": "XYZ987", "file_name": null,
                  "dependency_type": "optional" }
            ]
        }"#
    }

    #[test]
    fn modrinth_jsonu_camelcase_alanlara_esleniyor() {
        let version = version_from_json(sample_version_json());

        assert_eq!(version.id, "Q5eO2uNw");
        assert_eq!(version.project_id, "AANobbMI");
        assert_eq!(version.version_type, "release");
        assert_eq!(version.game_versions, vec!["1.21.4", "1.21.3"]);
        assert_eq!(version.loaders, vec!["fabric", "quilt"]);
        assert_eq!(
            version.files[0].hashes.sha1,
            "db5d21e783f2cf8d8beaaca2e4e41acf39368463"
        );
        assert_eq!(version.dependencies[0].dependency_type, "required");
        assert_eq!(version.dependencies[1].version_id, None);

        // Frontend'e camelCase alanlarla serileşir.
        let json = serde_json::to_value(&version).expect("serileştirilemedi");
        assert!(json.get("versionType").is_some());
        assert!(json.get("gameVersions").is_some());
        assert!(json.get("projectId").is_some());
        assert!(json["dependencies"][0].get("dependencyType").is_some());
    }

    #[test]
    fn guvenli_proje_kimligi_ve_dosya_adi() {
        assert!(is_safe_project_id("AANobbMI"));
        assert!(is_safe_project_id("sodium"));
        assert!(is_safe_project_id("fabric-api"));

        assert!(!is_safe_project_id(""));
        assert!(!is_safe_project_id("../etc"));
        assert!(!is_safe_project_id("a/b"));
        assert!(!is_safe_project_id(&"x".repeat(65)));

        assert_eq!(
            safe_file_name("sodium-fabric-0.9.4.jar").unwrap(),
            "sodium-fabric-0.9.4.jar"
        );
        // Yol ayırıcıları ayıklanır (API'den gelen ad güvenilmezdir).
        assert_eq!(
            safe_file_name("../../evil/sodium.jar").unwrap(),
            "sodium.jar"
        );
        assert!(safe_file_name("..").is_err());
        assert!(safe_file_name("").is_err());
    }

    #[test]
    fn uyumluluk_filtresi_minecraft_surumu_ve_yukleyici() {
        let version = version_from_json(sample_version_json());

        // Filtre yoksa her zaman uyumlu.
        let unfiltered = Compatibility::default();
        assert!(!unfiltered.is_filtered());
        assert!(unfiltered.matches(&version));

        // Minecraft sürümü eşleşmesi.
        assert!(Compatibility::new(Some("1.21.4"), None).matches(&version));
        assert!(Compatibility::new(Some("1.21.3"), None).matches(&version));
        assert!(!Compatibility::new(Some("1.20.1"), None).matches(&version));

        // Yükleyici eşleşmesi (büyük/küçük harf duyarsız).
        assert!(Compatibility::new(None, Some("Fabric")).matches(&version));
        assert!(Compatibility::new(None, Some("quilt")).matches(&version));
        assert!(!Compatibility::new(None, Some("forge")).matches(&version));

        // Birlikte: yalnızca ikisi de uyan sürüm geçer.
        assert!(Compatibility::new(Some("1.21.4"), Some("fabric")).matches(&version));
        assert!(!Compatibility::new(Some("1.21.4"), Some("forge")).matches(&version));
    }

    #[test]
    fn birincil_dosya_secimi_oncelik_sirasi() {
        // 1) primary: true her zaman önce gelir.
        let version = version_from_json(sample_version_json());
        assert_eq!(
            pick_primary_file(&version).unwrap().filename,
            "sodium-fabric-0.9.4.jar"
        );

        // 2) primary yoksa ilk .jar seçilir.
        let fallback = version_from_json(
            r#"{ "id": "v1", "files": [
                { "filename": "sources.zip", "primary": false, "size": 1, "url": "u" },
                { "filename": "mod.jar", "primary": false, "size": 2, "url": "u" }
            ] }"#,
        );
        assert_eq!(pick_primary_file(&fallback).unwrap().filename, "mod.jar");

        // 3) Hiç dosya yoksa None.
        let empty = version_from_json(r#"{ "id": "v2", "files": [] }"#);
        assert!(pick_primary_file(&empty).is_none());
    }

    #[test]
    fn yalnizca_gerekli_bagimliliklar_seciliyor() {
        let version = version_from_json(sample_version_json());
        let required = required_dependencies(&version);

        assert_eq!(required.len(), 1);
        assert_eq!(required[0].project_id.as_deref(), Some("P7dR8mSH"));
        assert_eq!(required[0].dependency_type, "required");
    }

    #[test]
    fn dongusel_bagimlilik_ziyaret_kumesiyle_engelleniyor() {
        // A → B → A senaryosu: ikinci "A" mark() tarafından reddedilir.
        let mut visited = VisitedProjects::default();

        assert!(visited.mark("AANobbMI"), "ilk ziyaret kabul edilmeli");
        assert!(visited.mark("P7dR8mSH"), "ikinci proje kabul edilmeli");
        assert!(
            !visited.mark("AANobbMI"),
            "döngü: aynı proje tekrar eklenmemeli"
        );
        assert!(
            !visited.mark("aanobbmi"),
            "büyük/küçük harf farkı da tekrar sayılmalı"
        );
        assert_eq!(visited.len(), 2);
    }

    /// Canlı doğrulama: gerçek Modrinth proje + sürüm uçları ayrıştırılabiliyor mu?
    /// `cargo test --lib -- --ignored --nocapture`
    #[tokio::test]
    #[ignore = "ağ erişimi gerektirir"]
    async fn canli_modrinth_proje_ve_surumler() {
        let http = reqwest::Client::builder()
            .user_agent("MineForge-Test/0.1")
            .build()
            .expect("HTTP istemcisi oluşturulamadı");

        let project = fetch_project(&http, "AANobbMI")
            .await
            .expect("Sodium projesi alınamadı");
        assert_eq!(project.slug, "sodium");
        assert!(!project.title.is_empty());
        assert!(!project.loaders.is_empty(), "yükleyici listesi boş");

        let versions = fetch_versions(&http, "AANobbMI")
            .await
            .expect("Sodium sürümleri alınamadı");
        assert!(!versions.is_empty(), "sürüm listesi boş");

        let newest = versions
            .iter()
            .max_by(|a, b| a.date_published.cmp(&b.date_published))
            .expect("sürüm yok");
        let file = pick_primary_file(newest).expect("sürümde dosya yok");
        assert!(
            file.filename.to_ascii_lowercase().ends_with(".jar"),
            "ana dosya .jar olmalı: {}",
            file.filename
        );
        assert!(!file.hashes.sha1.is_empty(), "SHA1 yok");
        assert!(
            file.url.starts_with("https://"),
            "indirme adresi https değil"
        );
    }

    /// Canlı doğrulama: Iris'in `required` bağımlılığı (Sodium) çözülüyor mu?
    #[tokio::test]
    #[ignore = "ağ erişimi gerektirir"]
    async fn canli_bagimlilik_cozumleme_calisiyor() {
        let http = reqwest::Client::builder()
            .user_agent("MineForge-Test/0.1")
            .build()
            .expect("HTTP istemcisi oluşturulamadı");

        // Iris (YL57xq9U) → Sodium (AANobbMI) zorunlu bağımlılığı.
        let (plan, _warnings) =
            resolve_mod_plan(&http, "YL57xq9U", None, &Compatibility::default())
                .await
                .expect("bağımlılık planı çözülemedi");

        assert!(!plan.is_empty(), "plan boş");
        assert!(!plan[0].is_dependency, "ilk öğe kök mod olmalı");
        assert_eq!(plan[0].project_id, "YL57xq9U");

        assert!(
            plan.iter()
                .any(|planned| planned.is_dependency && planned.project_id == "AANobbMI"),
            "Sodium bağımlılığı planda yok: {:?}",
            plan.iter().map(|p| &p.project_id).collect::<Vec<_>>()
        );

        // Döngü koruması: aynı proje planda yalnızca bir kez.
        let mut ids: Vec<&str> = plan.iter().map(|p| p.project_id.as_str()).collect();
        let total = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), total, "planda tekrarlı proje var");
    }

    /* ------------------------- Güncelleme kontrolü ----------------------- */

    /// `/v2/version_files` yanıtı `sha1 → sürüm` haritasına ayrıştırılır.
    #[test]
    fn version_files_yaniti_hash_haritasina_cevrilir() {
        let json = format!(
            r#"{{
                "db5d21e783f2cf8d8beaaca2e4e41acf39368463": {}
            }}"#,
            sample_version_json()
        );

        let map: HashMap<String, ModrinthVersion> =
            serde_json::from_str(&json).expect("version_files yanıtı ayrıştırılamadı");

        let version = map
            .get("db5d21e783f2cf8d8beaaca2e4e41acf39368463")
            .expect("hash haritada yok");

        assert_eq!(version.project_id, "AANobbMI");
        assert_eq!(version.id, "Q5eO2uNw");
        assert_eq!(version.version_number, "mc1.21.4-0.9.4-fabric");

        // Modrinth'te bulunmayan (özel/yerel) dosya haritada yer almaz →
        // `unknown` sayacına eklenip sessizce atlanır.
        assert!(map
            .get("0000000000000000000000000000000000000000")
            .is_none());
    }

    /// Uyumlu sürümler arasından **en yeni** olan seçilir; uyumsuzlar elenir.
    #[test]
    fn uyumlu_en_yeni_surum_seciliyor() {
        let older = version_from_json(
            r#"{ "id": "OLD", "project_id": "AANobbMI", "version_number": "0.9.3",
                 "date_published": "2024-12-01T00:00:00Z",
                 "game_versions": ["1.21.4"], "loaders": ["fabric"] }"#,
        );
        let newer = version_from_json(
            r#"{ "id": "NEW", "project_id": "AANobbMI", "version_number": "0.9.5",
                 "date_published": "2025-02-01T00:00:00Z",
                 "game_versions": ["1.21.4"], "loaders": ["fabric"] }"#,
        );
        // Farklı MC sürümü → uyumsuz, seçilmemeli.
        let incompatible = version_from_json(
            r#"{ "id": "INCOMPAT", "project_id": "AANobbMI", "version_number": "0.9.9",
                 "date_published": "2025-03-01T00:00:00Z",
                 "game_versions": ["1.20.1"], "loaders": ["fabric"] }"#,
        );

        let versions = vec![older, newer.clone(), incompatible];

        let compat = Compatibility::new(Some("1.21.4"), Some("fabric"));
        let latest = latest_compatible_version(&versions, &compat).expect("aday yok");
        assert_eq!(latest.id, "NEW");

        // Filtre yoksa (vanilla profil) en yeni sürüm seçilir.
        let unfiltered =
            latest_compatible_version(&versions, &Compatibility::default()).expect("aday yok");
        assert_eq!(unfiltered.id, "INCOMPAT");

        // Kurulu sürüm zaten en yeni uyumlu sürümse aynı id döner →
        // `mods_check_updates` bu durumda güncelleme önermez.
        let only_current = vec![newer.clone()];
        let same = latest_compatible_version(&only_current, &compat).expect("aday yok");
        assert_eq!(same.id, newer.id);
    }
}
