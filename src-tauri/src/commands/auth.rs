//! Hesap işlemleri: **çevrimdışı (offline) giriş**, çıkış, çoklu hesap listesi
//! ve kayıtlı hesabı geri yükleme.
//!
//! Kalıcılık: `accounts.json`, Tauri'nin `app_config_dir()` dizininde tutulur.
//! Tek hesap döneminden kalan `account.json` ilk açılışta otomatik göç ettirilir.
//!
//! Not: Daha eski sürümlerde Microsoft (orijinal) hesap desteği vardı; bu akış
//! tamamen kaldırıldı. `accounts.json` içinde kalmış Microsoft kayıtları
//! okunurken sessizce atlanır (çevrimdışı hesaplar korunur).

use std::path::PathBuf;

use tauri::{AppHandle, Manager};

use crate::error::{AppError, AppResult};
use crate::models::{Account, AccountStore};

/// Hesap listesi (çoklu hesap): `accounts.json`.
const ACCOUNTS_FILE: &str = "accounts.json";
/// Tek hesap döneminden kalan dosya — yalnızca göç (migration) için okunur.
const LEGACY_ACCOUNT_FILE: &str = "account.json";

/* ------------------------------ Yardımcılar ------------------------------ */

fn validate_username(username: &str) -> AppResult<()> {
    if !(3..=16).contains(&username.len()) {
        return Err(AppError::InvalidUsername(
            "Kullanıcı adı 3-16 karakter arasında olmalıdır.".to_string(),
        ));
    }

    if !username
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err(AppError::InvalidUsername(
            "Kullanıcı adı yalnızca harf, rakam ve alt çizgi içerebilir.".to_string(),
        ));
    }

    Ok(())
}

fn config_dir(app: &AppHandle) -> AppResult<PathBuf> {
    app.path()
        .app_config_dir()
        .map_err(|err| AppError::Config(format!("Ayar dizini bulunamadı: {err}")))
}

fn accounts_file(app: &AppHandle) -> AppResult<PathBuf> {
    Ok(config_dir(app)?.join(ACCOUNTS_FILE))
}

fn legacy_account_file(app: &AppHandle) -> AppResult<PathBuf> {
    Ok(config_dir(app)?.join(LEGACY_ACCOUNT_FILE))
}

/* ------------------------ Hesap listesi (çoklu hesap) -------------------- */

/// Tek bir ham hesap kaydını okur.
///
/// Yalnızca çevrimdışı hesaplar desteklenir: kayıtta `accountType` alanı
/// `"offline"` dışında bir değer taşıyorsa (eski Microsoft hesapları) `None`
/// döner ve kayıt listeye alınmaz.
fn parse_account_row(value: &serde_json::Value) -> Option<Account> {
    let kind = value
        .get("accountType")
        .and_then(|value| value.as_str())
        .unwrap_or("offline");

    if !kind.eq_ignore_ascii_case("offline") {
        return None;
    }

    serde_json::from_value::<Account>(value.clone()).ok()
}

/// `accounts.json` içeriğini ayrıştırır (bozuk dosya → boş liste).
fn parse_account_store(bytes: &[u8]) -> AccountStore {
    let Ok(raw) = serde_json::from_slice::<serde_json::Value>(bytes) else {
        return AccountStore::default();
    };

    let active_id = raw
        .get("activeId")
        .and_then(|value| value.as_str())
        .map(str::to_string);

    let accounts = raw
        .get("accounts")
        .and_then(|value| value.as_array())
        .map(|rows| rows.iter().filter_map(parse_account_row).collect())
        .unwrap_or_default();

    AccountStore {
        active_id,
        accounts,
    }
}

/// `accounts.json`'ı okur; eski tek hesap dosyası (`account.json`) varsa
/// otomatik olarak yeni biçime göç ettirir.
pub(crate) async fn read_account_store(app: &AppHandle) -> AppResult<AccountStore> {
    let path = accounts_file(app)?;

    if tokio::fs::try_exists(&path).await.unwrap_or(false) {
        let bytes = tokio::fs::read(&path).await.unwrap_or_default();
        return Ok(parse_account_store(&bytes));
    }

    // --- Göç: tek hesap dosyası varsa `accounts.json`'a taşı ---
    let legacy = legacy_account_file(app)?;

    if !tokio::fs::try_exists(&legacy).await.unwrap_or(false) {
        return Ok(AccountStore::default());
    }

    let Ok(bytes) = tokio::fs::read(&legacy).await else {
        return Ok(AccountStore::default());
    };

    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return Ok(AccountStore::default());
    };

    let mut store = AccountStore::default();

    if let Some(account) = parse_account_row(&value) {
        store.active_id = Some(account.id.clone());
        store.accounts.push(account);
    }

    if !store.accounts.is_empty() {
        save_account_store(app, &store).await?;
    }

    let _ = tokio::fs::remove_file(&legacy).await;

    Ok(store)
}

/// Hesap listesini atomik olarak yazar (`accounts.json.part` → `accounts.json`).
pub(crate) async fn save_account_store(app: &AppHandle, store: &AccountStore) -> AppResult<()> {
    let path = accounts_file(app)?;

    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }

    let json = serde_json::to_vec_pretty(store)?;
    let part = path.with_extension("json.part");

    tokio::fs::write(&part, json).await?;

    if let Err(err) = tokio::fs::rename(&part, &path).await {
        let _ = tokio::fs::remove_file(&part).await;
        return Err(err.into());
    }

    Ok(())
}

/* --------------------------------- Komutlar ------------------------------ */

/// Çevrimdışı (crack) giriş: kullanıcı adı + Mojang uyumlu offline UUID.
///
/// Aynı kullanıcı adıyla kayıtlı çevrimdışı hesap varsa yeniden kullanılır
/// (hesap listesi şişmez).
#[tauri::command]
pub async fn auth_login_offline(app: AppHandle, username: String) -> AppResult<Account> {
    let username = username.trim().to_string();
    validate_username(&username)?;

    let mut store = read_account_store(&app).await?;

    let existing = store
        .accounts
        .iter()
        .find(|account| account.username.eq_ignore_ascii_case(&username))
        .cloned();

    let account = match existing {
        Some(account) => account,
        None => Account {
            id: uuid::Uuid::new_v4().to_string(),
            uuid: Account::offline_uuid(&username),
            username,
            skin_url: None,
            created_at: chrono::Utc::now().to_rfc3339(),
        },
    };

    store.upsert(account.clone());
    store.active_id = Some(account.id.clone());
    save_account_store(&app, &store).await?;

    Ok(account)
}

/// Etkin hesabın oturumunu kapatır (hesabı listeden kaldırır).
///
/// Başka hesap kaldıysa o hesap etkin olur ve döner; hiç kalmadıysa `None`.
#[tauri::command]
pub async fn auth_logout(app: AppHandle) -> AppResult<Option<Account>> {
    let mut store = read_account_store(&app).await?;

    let Some(active) = store.active().cloned() else {
        return Ok(None);
    };

    let next = store.remove(&active.id);

    save_account_store(&app, &store).await?;

    Ok(next)
}

/// Uygulama açılışında **etkin** hesabı döndürür (yoksa `None`).
#[tauri::command]
pub async fn auth_get_saved_account(app: AppHandle) -> AppResult<Option<Account>> {
    Ok(read_saved_account(&app).await)
}

/// Kayıtlı hesapları döndürür.
///
/// Frontend: `invoke("auth_list_accounts")`
#[tauri::command]
pub async fn auth_list_accounts(app: AppHandle) -> AppResult<Vec<Account>> {
    let store = read_account_store(&app).await?;

    Ok(store.accounts)
}

/// Etkin hesabı değiştirir ve yeni etkin hesabı döndürür.
///
/// Frontend: `invoke("auth_switch_account", { accountId })`
#[tauri::command]
pub async fn auth_switch_account(app: AppHandle, account_id: String) -> AppResult<Account> {
    let mut store = read_account_store(&app).await?;

    if !store
        .accounts
        .iter()
        .any(|account| account.id == account_id)
    {
        return Err(AppError::NotFound(format!(
            "Hesap bulunamadı: {account_id}"
        )));
    }

    store.active_id = Some(account_id.clone());
    save_account_store(&app, &store).await?;

    read_saved_account(&app)
        .await
        .ok_or_else(|| AppError::NotFound(format!("Hesap okunamadı: {account_id}")))
}

/// Bir hesabı listeden kalıcı olarak kaldırır.
///
/// Kaldırılan hesap etkinse başka hesap etkin olur; dönen değer yeni etkin
/// hesaptır (hiç hesap kalmadıysa `None`).
///
/// Frontend: `invoke("auth_remove_account", { accountId })`
#[tauri::command]
pub async fn auth_remove_account(app: AppHandle, account_id: String) -> AppResult<Option<Account>> {
    let mut store = read_account_store(&app).await?;

    if !store
        .accounts
        .iter()
        .any(|account| account.id == account_id)
    {
        return Err(AppError::NotFound(format!(
            "Hesap bulunamadı: {account_id}"
        )));
    }

    let next = store.remove(&account_id);

    save_account_store(&app, &store).await?;

    Ok(next)
}

/// Komut dışından da kullanılabilen hesap okuma (oyun başlatma akışı için).
///
/// **Etkin** hesabı döndürür.
pub async fn read_saved_account(app: &AppHandle) -> Option<Account> {
    let store = read_account_store(app).await.ok()?;

    store.active().cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kullanici_adi_dogrulanir() {
        assert!(validate_username("Steve").is_ok());
        assert!(validate_username("oyuncu_1").is_ok());

        // Çok kısa / çok uzun / geçersiz karakterler reddedilir.
        assert!(validate_username("ab").is_err());
        assert!(validate_username("0123456789abcdefg").is_err());
        assert!(validate_username("gecersiz-ad").is_err());
    }

    #[test]
    fn hesap_listesi_okunur_ve_eski_kayitlar_atlanir() {
        let raw = serde_json::json!({
            "activeId": "offline-1",
            "accounts": [
                {
                    "id": "offline-1",
                    "username": "Steve",
                    "uuid": "00000000-0000-0000-0000-000000000000",
                    "accountType": "offline",
                    "accessToken": null,
                    "createdAt": "2026-01-01T00:00:00Z"
                },
                {
                    "id": "legacy-1",
                    "username": "Premium",
                    "uuid": "11111111-1111-1111-1111-111111111111",
                    "accountType": "microsoft",
                    "tokenStorage": "keyring",
                    "createdAt": "2025-01-01T00:00:00Z"
                }
            ]
        });

        let store = parse_account_store(raw.to_string().as_bytes());

        // Yalnızca çevrimdışı hesap kalır.
        assert_eq!(store.accounts.len(), 1);
        assert_eq!(store.accounts[0].username, "Steve");
        assert_eq!(store.active_id.as_deref(), Some("offline-1"));

        // `accountType` alanı olmayan (en eski kayıtlar) hesap da kabul edilir.
        let loose = serde_json::json!({
            "accounts": [
                {
                    "id": "a1",
                    "username": "Alex",
                    "uuid": "22222222-2222-2222-2222-222222222222",
                    "createdAt": "2025-05-05T00:00:00Z"
                }
            ]
        });
        let parsed = parse_account_store(loose.to_string().as_bytes());
        assert_eq!(parsed.accounts.len(), 1);

        // Bozuk dosya uygulamayı kilitlemez.
        assert!(parse_account_store(b"bozuk-json").accounts.is_empty());
    }
}
