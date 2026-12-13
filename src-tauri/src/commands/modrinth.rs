//! Modrinth API istemcisi (mod arama).
//!
//! Faz 3'te sürüm listeleme, bağımlılık çözümleme ve `.mrpack` kurulumu
//! eklenecek. Tüm HTTP istekleri Rust tarafında (`reqwest`, async) yapılır;
//! arayüz yalnızca sonucu gösterir.

use tauri::State;

use crate::error::{AppError, AppResult};
use crate::models::modrinth::RawSearchResponse;
use crate::models::ModrinthSearchResponse;
use crate::AppState;

const MODRINTH_SEARCH_URL: &str = "https://api.modrinth.com/v2/search";
const DEFAULT_LIMIT: u32 = 20;
const MAX_LIMIT: u32 = 100;

/// Modrinth üzerinde mod arar.
///
/// - `loaders`: ["fabric", "forge"] gibi yükleyici filtresi (opsiyonel).
/// - Sonuçlar ilgi sırasına göre (Modrinth relevance) döner.
#[tauri::command]
pub async fn modrinth_search_mods(
    state: State<'_, AppState>,
    query: String,
    limit: Option<u32>,
    offset: Option<u32>,
    loaders: Option<Vec<String>>,
) -> AppResult<ModrinthSearchResponse> {
    let limit = limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
    let offset = offset.unwrap_or(0);

    // facets = [["project_type:mod"], ["categories:fabric","categories:forge"]]
    let mut facets: Vec<String> = vec![r#"["project_type:mod"]"#.to_string()];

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
