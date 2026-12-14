//! Hesap işlemleri: çevrimdışı (crack) giriş, çıkış, kayıtlı hesabı geri yükleme.
//!
//! Faz 4'te Microsoft OAuth (cihaz kodu akışı) buraya eklenecek. Token'lar
//! düz metin olarak değil, OS keyring'inde saklanacak.
//!
//! Kalıcılık: `account.json`, Tauri'nin `app_config_dir()` dizininde tutulur.

use std::path::PathBuf;

use tauri::{AppHandle, Manager};

use crate::error::{AppError, AppResult};
use crate::models::{Account, AccountType};

const ACCOUNT_FILE: &str = "account.json";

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

fn account_file(app: &AppHandle) -> AppResult<PathBuf> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|err| AppError::Config(format!("Ayar dizini bulunamadı: {err}")))?;

    Ok(dir.join(ACCOUNT_FILE))
}

/// Çevrimdışı (crack) giriş: kullanıcı adı + Mojang uyumlu offline UUID.
#[tauri::command]
pub async fn auth_login_offline(app: AppHandle, username: String) -> AppResult<Account> {
    let username = username.trim().to_string();
    validate_username(&username)?;

    let account = Account {
        id: uuid::Uuid::new_v4().to_string(),
        uuid: Account::offline_uuid(&username),
        username,
        account_type: AccountType::Offline,
        access_token: None,
        skin_url: None,
        created_at: chrono::Utc::now().to_rfc3339(),
    };

    let path = account_file(&app)?;

    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }

    let json = serde_json::to_vec_pretty(&account)?;
    tokio::fs::write(&path, json).await?;

    Ok(account)
}

/// Kayıtlı hesabı siler (çıkış).
#[tauri::command]
pub async fn auth_logout(app: AppHandle) -> AppResult<()> {
    let path = account_file(&app)?;

    if tokio::fs::try_exists(&path).await.unwrap_or(false) {
        tokio::fs::remove_file(&path).await?;
    }

    Ok(())
}

/// Uygulama açılışında kayıtlı hesabı döndürür (yoksa `None`).
#[tauri::command]
pub async fn auth_get_saved_account(app: AppHandle) -> AppResult<Option<Account>> {
    Ok(read_saved_account(&app).await)
}

/// Komut dışından da kullanılabilen hesap okuma (oyun başlatma akışı için).
pub async fn read_saved_account(app: &AppHandle) -> Option<Account> {
    let path = account_file(app).ok()?;

    if !tokio::fs::try_exists(&path).await.unwrap_or(false) {
        return None;
    }

    let bytes = tokio::fs::read(&path).await.ok()?;

    // Bozuk dosya uygulamayı kilitlemesin: sessizce yok say.
    serde_json::from_slice::<Account>(&bytes).ok()
}
