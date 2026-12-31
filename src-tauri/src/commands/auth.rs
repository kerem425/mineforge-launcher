//! Hesap işlemleri: çevrimdışı (crack) giriş, **Microsoft OAuth (cihaz kodu
//! akışı)**, çıkış ve kayıtlı hesabı geri yükleme.
//!
//! Microsoft akışı (sırayla):
//! 1. `devicecode` → kullanıcı kodu + doğrulama adresi
//! 2. `token` yoklaması → Microsoft erişim/yenileme token'ı
//! 3. Xbox Live (`user.auth.xboxlive.com`) → XBL token + `uhs`
//! 4. XSTS (`xsts.auth.xboxlive.com`) → XSTS token
//! 5. Minecraft Services (`login_with_xbox`) → Minecraft erişim token'ı
//! 6. Minecraft profili (`id` / `name`)
//!
//! Güvenlik: `access_token` / `refresh_token` **düz metin olarak
//! `account.json`'a yazılmaz**; OS keyring'de (Windows Credential Manager,
//! macOS Keychain, Secret Service) saklanır. Keyring kullanılamazsa kısıtlı
//! izinli bir geri dönüş dosyasına yazılır ve hesapta `tokenStorage: "file"`
//! olarak işaretlenir (kullanıcıya uyarı gösterilebilir).
//!
//! Kalıcılık: `account.json`, Tauri'nin `app_config_dir()` dizininde tutulur.

use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

use crate::error::{AppError, AppResult};
use crate::models::{Account, AccountStore, AccountType, MsDeviceCode, MsPollStatus, TokenStorage};
use crate::AppState;

/// Hesap listesi (çoklu hesap): `accounts.json`.
const ACCOUNTS_FILE: &str = "accounts.json";
/// Tek hesap döneminden kalan dosya — yalnızca göç (migration) için okunur.
const LEGACY_ACCOUNT_FILE: &str = "account.json";
/// Keyring kullanılamadığında token'ların yazıldığı geri dönüş dosyası öneki.
const TOKEN_FALLBACK_PREFIX: &str = "tokens.fallback";
/// Tek hesap döneminin geri dönüş dosyası — yalnızca göç için okunur.
const LEGACY_TOKEN_FALLBACK_FILE: &str = "tokens.fallback.json";

/// OS keyring servis adı (Windows Credential Manager girdisi).
const KEYRING_SERVICE: &str = "com.mineforge.launcher";
/// Tek hesap döneminin keyring girdisi — yalnızca göç için okunur/silinir.
const LEGACY_KEYRING_USER: &str = "microsoft-tokens";

/// Hesap başına keyring girdisi: `microsoft-tokens-<account.id>`.
fn keyring_user_for(account_id: &str) -> String {
    format!("{LEGACY_KEYRING_USER}-{account_id}")
}

/// Hesap başına geri dönüş dosyası: `tokens.fallback.<account.id>.json`.
fn fallback_file_name_for(account_id: &str) -> String {
    format!("{TOKEN_FALLBACK_PREFIX}.{account_id}.json")
}

/// Varsayılan Azure uygulama (client) kimliği.
///
/// Bu depo herkese açık olduğu için gerçek bir kimlik gömülü değildir. Kendi
/// Azure uygulamanızı (genel istemci + "cihaz kodu akışı" etkin) kaydedip bu
/// sabiti değiştirin **veya** `MINEFORGE_MS_CLIENT_ID` ortam değişkeniyle
/// çalışma zamanında geçersiz kılın.
const DEFAULT_MS_CLIENT_ID: &str = "00000000-0000-0000-0000-000000000000";

/// Microsoft uç noktaları (`consumers` = kişisel Microsoft hesapları).
const MS_DEVICE_CODE_URL: &str =
    "https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode";
const MS_TOKEN_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
const MS_SCOPE: &str = "XboxLive.signin offline_access";

const XBL_AUTH_URL: &str = "https://user.auth.xboxlive.com/user/authenticate";
const XSTS_AUTH_URL: &str = "https://xsts.auth.xboxlive.com/xsts/authorize";
const MC_LOGIN_URL: &str = "https://api.minecraftservices.com/authentication/login_with_xbox";
const MC_PROFILE_URL: &str = "https://api.minecraftservices.com/minecraft/profile";

/// OAuth/Xbox istekleri için zaman aşımı.
const OAUTH_TIMEOUT: Duration = Duration::from_secs(30);

/// Token'ın süresi dolmadan bu kadar önce yenileme denenir.
const REFRESH_SKEW: Duration = Duration::from_secs(5 * 60);

/// Token'ın yenilenmesi gerekiyor mu?
///
/// - `None` → süre bilinmiyor (yenileme denenmez).
/// - Geçersiz/ayrıştırılamayan tarih → güvenli tarafta kalıp yenile (`true`).
/// - Süre dolmuş ya da `REFRESH_SKEW` içinde dolacaksa → `true`.
pub(crate) fn token_needs_refresh(
    expires_at: Option<&str>,
    now: chrono::DateTime<chrono::Utc>,
) -> bool {
    let Some(value) = expires_at else {
        return false;
    };

    match chrono::DateTime::parse_from_rfc3339(value) {
        Ok(expiry) => {
            let expiry = expiry.with_timezone(&chrono::Utc);
            let skew = chrono::Duration::from_std(REFRESH_SKEW)
                .unwrap_or_else(|_| chrono::Duration::seconds(300));

            expiry <= now + skew
        }
        Err(_) => true,
    }
}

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

fn legacy_fallback_token_file(app: &AppHandle) -> AppResult<PathBuf> {
    Ok(config_dir(app)?.join(LEGACY_TOKEN_FALLBACK_FILE))
}

/// Hesaba özel geri dönüş dosyası (keyring kullanılamadığında).
fn fallback_token_file(app: &AppHandle, account_id: &str) -> AppResult<PathBuf> {
    Ok(config_dir(app)?.join(fallback_file_name_for(account_id)))
}

/// Azure istemci kimliğini çözer.
///
/// Öncelik sırası:
/// 1. `MINEFORGE_MS_CLIENT_ID` ortam değişkeni (geliştirici/test geçersiz kılması)
/// 2. `settings.json → microsoftClientId` (Ayarlar sayfasından girilir)
/// 3. Hiçbiri yoksa Türkçe, yönlendirici hata
pub(crate) fn resolve_client_id(
    env_value: Option<&str>,
    settings_value: Option<&str>,
) -> AppResult<String> {
    let candidates = [env_value, settings_value];

    for candidate in candidates.into_iter().flatten() {
        let value = candidate.trim();

        if !value.is_empty() && value != DEFAULT_MS_CLIENT_ID {
            return Ok(value.to_string());
        }
    }

    Err(AppError::Config(
        "Microsoft girişi için Azure uygulama kimliği (client_id) tanımlı değil. \
         Ayarlar → Microsoft hesabı bölümünden uygulama kimliğinizi girin \
         (veya `MINEFORGE_MS_CLIENT_ID` ortam değişkenini ayarlayın)."
            .to_string(),
    ))
}

/// Etkin istemci kimliği: ortam değişkeni → `settings.json`.
async fn microsoft_client_id(app: &AppHandle) -> AppResult<String> {
    let env_value = std::env::var("MINEFORGE_MS_CLIENT_ID").ok();

    let settings_value = crate::commands::settings::load_settings(app)
        .await
        .map(|settings| settings.microsoft_client_id)
        .unwrap_or_default();

    resolve_client_id(env_value.as_deref(), Some(settings_value.as_str()))
}

/* ------------------------------ Token deposu ----------------------------- */

/// Keyring'de (veya geri dönüş dosyasında) saklanan Microsoft token'ları.
///
/// `access_token` = **Minecraft** erişim token'ı (oyun başlatmada kullanılır).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StoredTokens {
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: Option<String>,
    #[serde(default)]
    pub expires_at: Option<String>,
}

/// Token'ları OS keyring'ine yazar (hesap başına girdi); başarısız olursa
/// hesaba özel geri dönüş dosyasına düşer.
pub(crate) async fn save_tokens(
    app: &AppHandle,
    account_id: &str,
    tokens: &StoredTokens,
) -> AppResult<TokenStorage> {
    let json = serde_json::to_string(tokens)?;
    let for_keyring = json.clone();
    let user = keyring_user_for(account_id);

    let keyring_result = tokio::task::spawn_blocking(move || -> Result<(), keyring::Error> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, &user)?;
        entry.set_password(&for_keyring)
    })
    .await;

    match keyring_result {
        Ok(Ok(())) => {
            // Bu hesabın eski geri dönüş dosyası varsa temizle.
            if let Ok(path) = fallback_token_file(app, account_id) {
                let _ = tokio::fs::remove_file(path).await;
            }

            Ok(TokenStorage::Keyring)
        }
        // Keyring yok/erişilemez: kısıtlı izinli dosyaya geri dön.
        _ => {
            // Uyarı: token'ların kendisi asla loglanmaz; yalnızca durum bildirilir.
            eprintln!(
                "[uyari] Keyring'e yazilamadi; token'lar kisitli izinli dosyaya kaydedildi (tokenStorage=file)."
            );
            write_fallback_tokens(app, account_id, &json).await?;
            Ok(TokenStorage::File)
        }
    }
}

/// Token'ları geri dönüş dosyasına yazar ve izinlerini **yalnızca mevcut
/// kullanıcıya** kısıtlar.
async fn write_fallback_tokens(app: &AppHandle, account_id: &str, json: &str) -> AppResult<()> {
    let path = fallback_token_file(app, account_id)?;

    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }

    tokio::fs::write(&path, json).await?;

    restrict_token_file_permissions(&path).await;

    Ok(())
}

/// Token dosyasının izinlerini yalnızca mevcut kullanıcıya kısıtlar.
///
/// * **Unix:** `0600` (sahibi okur/yazar).
/// * **Windows:** `icacls` ile kalıtım kaldırılır (`/inheritance:r`) ve
///   yalnızca mevcut kullanıcıya tam yetki verilir (`/grant:r "<kullanici>:(F)"`).
///   Windows'ta varsayılan (miras alınan) ACL diğer yerel kullanıcıları da
///   kapsadığı için bu adım atlanmamalıdır.
///
/// Kısıtlama uygulanamazsa dosya yine de yazılmış olur; yalnızca stderr'e uyarı
/// düşülür (token içeriği **loglanmaz**).
async fn restrict_token_file_permissions(path: &std::path::Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        if let Err(err) =
            tokio::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)).await
        {
            eprintln!("[uyari] Token dosyasi izinleri kisitlanamadi (0600): {err}");
        }
    }

    #[cfg(windows)]
    {
        use std::process::Stdio;

        let Some(user) = windows_user_principal() else {
            eprintln!("[uyari] Token dosyasi ACL'i uygulanamadi: kullanici adi bulunamadi.");
            return;
        };

        let outcome = tokio::process::Command::new("icacls")
            .arg(path)
            .arg("/inheritance:r")
            .arg("/grant:r")
            .arg(format!("{user}:(F)"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .output()
            .await;

        match outcome {
            Ok(output) if output.status.success() => {}
            Ok(output) => {
                let detail = String::from_utf8_lossy(&output.stderr);
                eprintln!(
                    "[uyari] Token dosyasi ACL'i uygulanamadi: {}",
                    detail.trim()
                );
            }
            Err(err) => eprintln!("[uyari] icacls calistirilamadi: {err}"),
        }
    }

    #[cfg(not(any(unix, windows)))]
    {
        let _ = path;
    }
}

/// Windows'ta mevcut kullanıcıyı `DOMAIN\kullanici` (etki alanı yoksa yalnızca
/// `kullanici`) biçiminde döndürür; `icacls` kuralında kullanılır.
#[cfg(windows)]
fn windows_user_principal() -> Option<String> {
    let user = std::env::var("USERNAME").ok()?;
    let user = user.trim();

    if user.is_empty() {
        return None;
    }

    let domain = std::env::var("USERDOMAIN").unwrap_or_default();
    let domain = domain.trim();

    Some(if domain.is_empty() {
        user.to_string()
    } else {
        format!("{domain}\\{user}")
    })
}

/// Saklanan token'ları okur: önce keyring (`microsoft-tokens-<id>`), sonra
/// hesaba özel geri dönüş dosyası.
pub(crate) async fn load_tokens(app: &AppHandle, account_id: &str) -> Option<StoredTokens> {
    let user = keyring_user_for(account_id);

    let from_keyring = tokio::task::spawn_blocking(move || -> Result<String, keyring::Error> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, &user)?;
        entry.get_password()
    })
    .await;

    if let Ok(Ok(json)) = from_keyring {
        if let Ok(tokens) = serde_json::from_str::<StoredTokens>(&json) {
            return Some(tokens);
        }
    }

    let path = fallback_token_file(app, account_id).ok()?;
    let bytes = tokio::fs::read(path).await.ok()?;

    serde_json::from_slice::<StoredTokens>(&bytes).ok()
}

/// Hesabın token'larını siler (çıkış / hesap kaldırma).
pub(crate) async fn delete_tokens(app: &AppHandle, account_id: &str) {
    let user = keyring_user_for(account_id);

    let _ = tokio::task::spawn_blocking(move || -> Result<(), keyring::Error> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, &user)?;
        entry.delete_credential()
    })
    .await;

    if let Ok(path) = fallback_token_file(app, account_id) {
        let _ = tokio::fs::remove_file(path).await;
    }
}

/* ------------------- Tek hesap dönemi göçü (migration) ------------------- */

/// Eski keyring girdisi (`microsoft-tokens`) — tek hesap döneminden kalma.
async fn load_legacy_tokens(app: &AppHandle) -> Option<StoredTokens> {
    let from_keyring = tokio::task::spawn_blocking(|| -> Result<String, keyring::Error> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, LEGACY_KEYRING_USER)?;
        entry.get_password()
    })
    .await;

    if let Ok(Ok(json)) = from_keyring {
        if let Ok(tokens) = serde_json::from_str::<StoredTokens>(&json) {
            return Some(tokens);
        }
    }

    let path = legacy_fallback_token_file(app).ok()?;
    let bytes = tokio::fs::read(path).await.ok()?;

    serde_json::from_slice::<StoredTokens>(&bytes).ok()
}

/// Eski tek hesap göçünü sil: keyring girdisi + geri dönüş dosyası.
async fn purge_legacy_tokens(app: &AppHandle) {
    let _ = tokio::task::spawn_blocking(|| -> Result<(), keyring::Error> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, LEGACY_KEYRING_USER)?;
        entry.delete_credential()
    })
    .await;

    if let Ok(path) = legacy_fallback_token_file(app) {
        let _ = tokio::fs::remove_file(path).await;
    }
}

/* ------------------------ Hesap listesi (çoklu hesap) -------------------- */

/// `accounts.json`'ı okur; eski tek hesap dosyası (`account.json`) varsa
/// otomatik olarak yeni biçime göç ettirir (token'lar da hesap başına taşınır).
pub(crate) async fn read_account_store(app: &AppHandle) -> AppResult<AccountStore> {
    let path = accounts_file(app)?;

    if tokio::fs::try_exists(&path).await.unwrap_or(false) {
        return Ok(match tokio::fs::read(&path).await {
            Ok(bytes) => serde_json::from_slice::<AccountStore>(&bytes).unwrap_or_default(),
            Err(_) => AccountStore::default(),
        });
    }

    // --- Göç: tek hesap dosyası varsa `accounts.json`'a taşı ---
    let legacy = legacy_account_file(app)?;

    if !tokio::fs::try_exists(&legacy).await.unwrap_or(false) {
        return Ok(AccountStore::default());
    }

    let Ok(bytes) = tokio::fs::read(&legacy).await else {
        return Ok(AccountStore::default());
    };

    let Ok(account) = serde_json::from_slice::<Account>(&bytes) else {
        return Ok(AccountStore::default());
    };

    // Eski keyring girdisindeki token'ları bu hesaba taşı.
    let mut migrated = account.clone();

    if account.account_type == AccountType::Microsoft {
        if let Some(tokens) = load_legacy_tokens(app).await {
            if let Ok(storage) = save_tokens(app, &account.id, &tokens).await {
                migrated.token_storage = Some(storage);
                migrated.expires_at = tokens.expires_at.or(account.expires_at);
                purge_legacy_tokens(app).await;
            }
        }
    }

    let store = AccountStore {
        active_id: Some(migrated.id.clone()),
        accounts: vec![migrated.redacted()],
    };

    save_account_store(app, &store).await?;
    let _ = tokio::fs::remove_file(&legacy).await;

    Ok(store)
}

/// Hesap listesini **token'sız** (redacted) atomik olarak yazar.
pub(crate) async fn save_account_store(app: &AppHandle, store: &AccountStore) -> AppResult<()> {
    let path = accounts_file(app)?;

    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }

    let sanitized = AccountStore {
        active_id: store.active_id.clone(),
        accounts: store
            .accounts
            .iter()
            .map(|account| account.redacted())
            .collect(),
    };

    let json = serde_json::to_vec_pretty(&sanitized)?;
    let part = path.with_extension("json.part");

    tokio::fs::write(&part, json).await?;

    if let Err(err) = tokio::fs::rename(&part, &path).await {
        let _ = tokio::fs::remove_file(&part).await;
        return Err(err.into());
    }

    Ok(())
}

/// Hesabı listeye ekler/günceller ve **etkin** yapar.
pub(crate) async fn upsert_active_account(app: &AppHandle, account: &Account) -> AppResult<()> {
    let mut store = read_account_store(app).await?;

    store.upsert(account.redacted());
    store.active_id = Some(account.id.clone());

    save_account_store(app, &store).await
}

/// Çevrimdışı (crack) giriş: kullanıcı adı + Mojang uyumlu offline UUID.
///
/// Aynı kullanıcı adıyla kayıtlı çevrimdışı hesap varsa yeniden kullanılır
/// (hesap listesi şişmez); Microsoft hesapları korunur.
#[tauri::command]
pub async fn auth_login_offline(app: AppHandle, username: String) -> AppResult<Account> {
    let username = username.trim().to_string();
    validate_username(&username)?;

    let mut store = read_account_store(&app).await?;

    let existing = store
        .accounts
        .iter()
        .find(|account| {
            account.account_type == AccountType::Offline
                && account.username.eq_ignore_ascii_case(&username)
        })
        .cloned();

    let account = match existing {
        Some(account) => account,
        None => Account {
            id: uuid::Uuid::new_v4().to_string(),
            uuid: Account::offline_uuid(&username),
            username,
            account_type: AccountType::Offline,
            access_token: None,
            skin_url: None,
            created_at: chrono::Utc::now().to_rfc3339(),
            expires_at: None,
            token_storage: None,
        },
    };

    store.upsert(account.redacted());
    store.active_id = Some(account.id.clone());
    save_account_store(&app, &store).await?;

    Ok(account)
}

/// Etkin hesabın oturumunu kapatır (hesabı ve token'larını kaldırır).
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
    delete_tokens(&app, &active.id).await;

    Ok(next.map(|account| account.redacted()))
}

/// Uygulama açılışında **etkin** hesabı döndürür (yoksa `None`).
///
/// Microsoft hesabında token süresi dolmuş/dolmak üzereyse **otomatik yenileme**
/// denenir (başarısız olursa mevcut hesapla devam edilir).
/// Token alanı **temizlenmiş** kopya döner; gerçek token yalnızca Rust
/// tarafında (oyun başlatma akışında) kullanılır.
#[tauri::command]
pub async fn auth_get_saved_account(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<Option<Account>> {
    Ok(read_valid_account(&app, &state.http)
        .await
        .map(|account| account.redacted()))
}

/// Kayıtlı hesapları döndürür (token'lar temizlenmiş kopyalar).
///
/// Frontend: `invoke("auth_list_accounts")`
#[tauri::command]
pub async fn auth_list_accounts(app: AppHandle) -> AppResult<Vec<Account>> {
    let store = read_account_store(&app).await?;

    Ok(store
        .accounts
        .into_iter()
        .map(|account| account.redacted())
        .collect())
}

/// Etkin hesabı değiştirir ve yeni etkin hesabı döndürür.
///
/// Token süresi dolmuşsa geçiş sırasında yenilenir; yenileme başarısız olsa da
/// (çevrimdışı vb.) hesap etkin olur.
///
/// Frontend: `invoke("auth_switch_account", { accountId })`
#[tauri::command]
pub async fn auth_switch_account(
    app: AppHandle,
    state: State<'_, AppState>,
    account_id: String,
) -> AppResult<Account> {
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

    let account = read_saved_account(&app)
        .await
        .ok_or_else(|| AppError::NotFound(format!("Hesap okunamadı: {account_id}")))?;

    let account = if account.account_type == AccountType::Microsoft
        && token_needs_refresh(account.expires_at.as_deref(), chrono::Utc::now())
    {
        refresh_microsoft_account(&app, &state.http)
            .await
            .unwrap_or(account)
    } else {
        account
    };

    Ok(account.redacted())
}

/// Bir hesabı listeden ve token deposundan kalıcı olarak kaldırır.
///
/// Kaldırılan hesap etkinse başka hesap etkin olur; dönen değer yeni etkin
/// hesaptır (hiç hesap kalmadıysa `None`).
///
/// Frontend: `invoke("auth_remove_account", { accountId })`
#[tauri::command]
pub async fn auth_remove_account(
    app: AppHandle,
    state: State<'_, AppState>,
    account_id: String,
) -> AppResult<Option<Account>> {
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
    delete_tokens(&app, &account_id).await;

    // Yeni etkin hesabın token'ı gerekiyorsa yenile (hata olsa da devam).
    if let Some(account) = next {
        if account.account_type == AccountType::Microsoft
            && token_needs_refresh(account.expires_at.as_deref(), chrono::Utc::now())
        {
            if let Ok(refreshed) = refresh_microsoft_account(&app, &state.http).await {
                return Ok(Some(refreshed.redacted()));
            }
        }

        return Ok(Some(account.redacted()));
    }

    Ok(None)
}

/// Kayıtlı hesabı döner; Microsoft hesabında token süresi dolmak üzereyse
/// (veya dolmuşsa) yenilemeyi dener.
///
/// Yenileme başarısız olursa (çevrimdışı vb.) **mevcut hesapla** devam edilir;
/// böylece ağ sorunu giriş yapmış kullanıcıyı kilitlemez.
pub async fn read_valid_account(app: &AppHandle, http: &reqwest::Client) -> Option<Account> {
    let account = read_saved_account(app).await?;

    if account.account_type != AccountType::Microsoft {
        return Some(account);
    }

    if !token_needs_refresh(account.expires_at.as_deref(), chrono::Utc::now()) {
        return Some(account);
    }

    match refresh_microsoft_account(app, http).await {
        Ok(refreshed) => Some(refreshed),
        Err(_) => Some(account),
    }
}

/// Komut dışından da kullanılabilen hesap okuma (oyun başlatma akışı için).
///
/// **Etkin** hesabı döndürür; Microsoft hesabında `access_token` hesap başına
/// keyring girdisinden (`microsoft-tokens-<id>`) yüklenir — böylece token
/// `accounts.json`'da hiçbir zaman düz metin durmaz.
pub async fn read_saved_account(app: &AppHandle) -> Option<Account> {
    let store = read_account_store(app).await.ok()?;

    let mut account = store.active()?.clone();

    if account.account_type == AccountType::Microsoft {
        if let Some(tokens) = load_tokens(app, &account.id).await {
            account.access_token = Some(tokens.access_token);
            if tokens.expires_at.is_some() {
                account.expires_at = tokens.expires_at;
            }
        }
    }

    Some(account)
}

/* -------------------- Microsoft cihaz kodu: API yanıt tipleri ------------ */

/// `POST /devicecode` yanıtı (Microsoft snake_case döner).
#[derive(Debug, Deserialize)]
struct DeviceCodeResponse {
    device_code: String,
    user_code: String,
    verification_uri: String,
    expires_in: u64,
    #[serde(default)]
    interval: Option<u64>,
    #[serde(default)]
    message: String,
}

/// `POST /token` yanıtı: başarı alanları **veya** hata alanları.
#[derive(Debug, Default, Deserialize)]
struct TokenResponse {
    #[serde(default)]
    access_token: Option<String>,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    error_description: Option<String>,
}

/// Xbox Live / XSTS ortak yanıtı (`Token` + `DisplayClaims.xui[].uhs`).
#[derive(Debug, Deserialize)]
struct XboxAuthResponse {
    #[serde(rename = "Token")]
    token: String,
    #[serde(rename = "DisplayClaims", default)]
    display_claims: XboxDisplayClaims,
}

#[derive(Debug, Default, Deserialize)]
struct XboxDisplayClaims {
    #[serde(default)]
    xui: Vec<XboxUserClaims>,
}

#[derive(Debug, Default, Deserialize)]
struct XboxUserClaims {
    #[serde(default)]
    uhs: String,
}

impl XboxAuthResponse {
    /// Kullanıcı hash'i (`uhs`) — XSTS/`login_with_xbox` için gerekir.
    fn uhs(&self) -> Option<&str> {
        self.display_claims
            .xui
            .first()
            .map(|claims| claims.uhs.as_str())
            .filter(|uhs| !uhs.is_empty())
    }
}

/// XSTS 401 gövdesi: `{ "XErr": 2148916233, "Message": "...", ... }`.
#[derive(Debug, Deserialize)]
struct XstsErrorBody {
    #[serde(rename = "XErr")]
    x_err: Option<u64>,
    #[serde(rename = "Message")]
    message: Option<String>,
}

/// `login_with_xbox` yanıtı: Minecraft erişim token'ı.
#[derive(Debug, Deserialize)]
struct MinecraftLoginResponse {
    access_token: String,
    #[serde(default)]
    expires_in: Option<u64>,
}

/// Minecraft profili (`/minecraft/profile`).
#[derive(Debug, Deserialize)]
struct MinecraftProfile {
    id: String,
    name: String,
    #[serde(default)]
    skins: Vec<MinecraftSkin>,
}

#[derive(Debug, Deserialize)]
struct MinecraftSkin {
    #[serde(default)]
    url: String,
}

impl MinecraftProfile {
    fn skin_url(&self) -> Option<String> {
        self.skins
            .iter()
            .map(|skin| skin.url.trim())
            .find(|url| !url.is_empty())
            .map(str::to_string)
    }
}

/// XSTS `XErr` kodunu Türkçe açıklamaya çevirir.
pub(crate) fn xsts_error_message(code: u64) -> String {
    match code {
        2148916233 => {
            "Bu Microsoft hesabına bağlı Xbox profili yok. Önce xbox.com üzerinden Xbox hesabı \
             oluşturun."
                .to_string()
        }
        2148916235 => "Xbox Live bulunduğunuz ülkede/bölgede kullanılamıyor.".to_string(),
        2148916236 | 2148916237 => {
            "Bu hesap için yetişkin onayı gerekiyor. Hesabı Microsoft aile ayarlarından doğrulayın."
                .to_string()
        }
        2148916238 => {
            "Çocuk hesabı Xbox Live'a eklenmemiş. Bir aile üyesi bu hesabı Microsoft ailesine \
             eklemelidir."
                .to_string()
        }
        other => format!("Xbox kimlik doğrulaması başarısız (XErr {other})."),
    }
}

/// XSTS hata gövdesinden Türkçe mesaj üretir.
pub(crate) fn xsts_error_from_body(body: &str) -> String {
    match serde_json::from_str::<XstsErrorBody>(body) {
        Ok(parsed) => match parsed.x_err {
            Some(code) => xsts_error_message(code),
            None => parsed
                .message
                .filter(|message| !message.trim().is_empty())
                .unwrap_or_else(|| "Xbox kimlik doğrulaması başarısız.".to_string()),
        },
        Err(_) => "Xbox kimlik doğrulaması başarısız. Lütfen tekrar deneyin.".to_string(),
    }
}

/// Cihaz kodu yoklama hatalarını anlamlı sonuca çevirir.
///
/// `Ok(Some(interval))` → henüz onaylanmadı (bu kadar saniye sonra tekrar yokla).
/// `Err(...)` → kullanıcıya gösterilecek Türkçe hata.
pub(crate) fn map_poll_error(error: &str, description: Option<&str>) -> AppResult<Option<u64>> {
    match error {
        "authorization_pending" => Ok(Some(5)),
        "slow_down" => Ok(Some(8)),
        "expired_token" => Err(AppError::Config(
            "Doğrulama kodunun süresi doldu. Lütfen girişi yeniden başlatın.".to_string(),
        )),
        "access_denied" | "declined" => Err(AppError::Config(
            "Microsoft girişi reddedildi. İptal ettiyseniz yeniden deneyebilirsiniz.".to_string(),
        )),
        "bad_verification_code" => Err(AppError::Config(
            "Doğrulama kodu geçersiz. Lütfen girişi yeniden başlatın.".to_string(),
        )),
        other => Err(AppError::Config(format!(
            "Microsoft girişi başarısız: {other}. {}",
            description.unwrap_or("").trim()
        ))),
    }
}

/* -------------------- Microsoft cihaz kodu: akış adımları ----------------- */

/// Microsoft OAuth hata yanıtını (`{"error": "…", "error_description": "…"}`)
/// kullanıcıya gösterilecek Türkçe mesaja çevirir.
///
/// Örnek: yanlış/eksik `client_id` → `invalid_client`
/// (AADSTS700016). Ham İngilizce metin yerine ne yapılacağını söyleriz.
pub(crate) fn oauth_error_message(
    status: reqwest::StatusCode,
    body: &str,
    context: &str,
) -> String {
    #[derive(Deserialize, Default)]
    struct OAuthError {
        #[serde(default)]
        error: String,
        #[serde(default)]
        error_description: String,
    }

    let parsed: OAuthError = serde_json::from_str(body).unwrap_or_default();
    let code = parsed.error.trim();

    let message = match code {
        "invalid_client" | "unauthorized_client" => {
            "Girdiğiniz Azure uygulama kimliği (client_id) geçersiz ya da cihaz kodu \
             akışına izin verilmemiş. Ayarlar → Microsoft hesabı bölümünden kimliği \
             kontrol edin (Azure'da \"genel istemci akışları\" etkin olmalı)."
                .to_string()
        }
        "invalid_scope" => {
            "İstenen izinler (scope) reddedildi. Azure uygulamasına `XboxLive.signin` \
             iznini ekleyin."
                .to_string()
        }
        "" => format!("{context} başarısız (HTTP {status})."),
        other => format!("{context} başarısız: {other} (HTTP {status})."),
    };

    // İngilizce ayrıntıyı (AADSTS kodu) kısa tutarak ekle — destek için faydalı.
    let detail = parsed.error_description.trim();
    if detail.is_empty() {
        message
    } else {
        let short: String = detail.chars().take(180).collect();
        format!("{message} [{short}]")
    }
}

/// Ağ hatasını Türkçe mesaja çevirir.
fn network_error(what: &str, err: reqwest::Error) -> AppError {
    AppError::Other(format!(
        "{what}: sunucuya ulaşılamadı ({err}). İnternet bağlantınızı kontrol edin."
    ))
}

/// Xbox Live kullanıcı kimlik doğrulaması → `(xbl_token, uhs)`.
async fn xbox_live_auth(
    http: &reqwest::Client,
    ms_access_token: &str,
) -> AppResult<(String, String)> {
    let payload = serde_json::json!({
        "Properties": {
            "AuthMethod": "RPS",
            "SiteName": "user.auth.xboxlive.com",
            "RpsTicket": format!("d={ms_access_token}"),
        },
        "RelyingParty": "http://auth.xboxlive.com",
        "TokenType": "JWT",
    });

    let response = http
        .post(XBL_AUTH_URL)
        .json(&payload)
        .timeout(OAUTH_TIMEOUT)
        .send()
        .await
        .map_err(|err| network_error("Xbox Live girişi", err))?;

    if !response.status().is_success() {
        return Err(AppError::Other(format!(
            "Xbox Live kimlik doğrulaması başarısız (HTTP {}).",
            response.status()
        )));
    }

    let body: XboxAuthResponse = response.json().await?;
    let uhs = body
        .uhs()
        .ok_or_else(|| {
            AppError::Other("Xbox Live yanıtında kullanıcı bilgisi (uhs) yok.".to_string())
        })?
        .to_string();

    Ok((body.token, uhs))
}

/// XSTS yetkilendirmesi → `(xsts_token, uhs)`.
///
/// 401 yanıtında gövdedeki `XErr` kodu Türkçe açıklamaya çevrilir.
async fn xsts_auth(http: &reqwest::Client, xbl_token: &str) -> AppResult<(String, String)> {
    let payload = serde_json::json!({
        "Properties": { "SandboxId": "RETAIL", "UserTokens": [xbl_token] },
        "RelyingParty": "rp://api.minecraftservices.com/",
        "TokenType": "JWT",
    });

    let response = http
        .post(XSTS_AUTH_URL)
        .json(&payload)
        .timeout(OAUTH_TIMEOUT)
        .send()
        .await
        .map_err(|err| network_error("XSTS yetkilendirmesi", err))?;

    let status = response.status();
    let text = response.text().await?;

    if !status.is_success() {
        return Err(AppError::Other(xsts_error_from_body(&text)));
    }

    let body: XboxAuthResponse = serde_json::from_str(&text)?;
    let uhs = body
        .uhs()
        .ok_or_else(|| AppError::Other("XSTS yanıtında kullanıcı bilgisi (uhs) yok.".to_string()))?
        .to_string();

    Ok((body.token, uhs))
}

/// Minecraft Services girişi (`login_with_xbox`) → Minecraft erişim token'ı.
async fn minecraft_login(
    http: &reqwest::Client,
    uhs: &str,
    xsts_token: &str,
) -> AppResult<MinecraftLoginResponse> {
    let payload = serde_json::json!({
        "identityToken": format!("XBL3.0 x={uhs};{xsts_token}"),
    });

    let response = http
        .post(MC_LOGIN_URL)
        .json(&payload)
        .timeout(OAUTH_TIMEOUT)
        .send()
        .await
        .map_err(|err| network_error("Minecraft girişi", err))?;

    if !response.status().is_success() {
        return Err(AppError::Other(format!(
            "Minecraft hesabına giriş yapılamadı (HTTP {}).",
            response.status()
        )));
    }

    Ok(response.json().await?)
}

/// Minecraft profili (`id` / `name` / cilt).
async fn minecraft_profile(
    http: &reqwest::Client,
    mc_access_token: &str,
) -> AppResult<MinecraftProfile> {
    let response = http
        .get(MC_PROFILE_URL)
        .bearer_auth(mc_access_token)
        .timeout(OAUTH_TIMEOUT)
        .send()
        .await
        .map_err(|err| network_error("Minecraft profili", err))?;

    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Err(AppError::Other(
            "Bu Microsoft hesabında Minecraft: Java Edition profili yok. Oyunun bu hesapta \
             satın alınmış olması gerekir."
                .to_string(),
        ));
    }

    if !response.status().is_success() {
        return Err(AppError::Other(format!(
            "Minecraft profili alınamadı (HTTP {}).",
            response.status()
        )));
    }

    Ok(response.json().await?)
}

/// Microsoft erişim token'ından Minecraft hesabına kadar tüm zinciri yürütür.
///
/// XBL → XSTS → Minecraft girişi → profil → hesap + token kaydı.
async fn complete_microsoft_login(
    app: &AppHandle,
    http: &reqwest::Client,
    ms_access_token: &str,
    refresh_token: Option<String>,
) -> AppResult<Account> {
    let (xbl_token, _xbl_uhs) = xbox_live_auth(http, ms_access_token).await?;
    let (xsts_token, uhs) = xsts_auth(http, &xbl_token).await?;
    let login = minecraft_login(http, &uhs, &xsts_token).await?;
    let profile = minecraft_profile(http, &login.access_token).await?;

    let expires_at = login.expires_in.map(|seconds| {
        (chrono::Utc::now() + chrono::Duration::seconds(seconds as i64)).to_rfc3339()
    });

    let uuid = Account::dashed_uuid(&profile.id);

    // Aynı Minecraft hesabı zaten listede varsa `id`/`created_at` korunur
    // (çoklu hesapta yeniden giriş yeni kayıt oluşturmaz, mevcut hesabı tazeler).
    let existing = read_account_store(app).await.ok().and_then(|store| {
        store.accounts.into_iter().find(|account| {
            account.account_type == AccountType::Microsoft
                && account.uuid.eq_ignore_ascii_case(&uuid)
        })
    });

    let mut account = Account {
        id: existing
            .as_ref()
            .map(|account| account.id.clone())
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string()),
        uuid,
        username: profile.name.clone(),
        account_type: AccountType::Microsoft,
        access_token: Some(login.access_token.clone()),
        skin_url: profile.skin_url(),
        created_at: existing
            .as_ref()
            .map(|account| account.created_at.clone())
            .unwrap_or_else(|| chrono::Utc::now().to_rfc3339()),
        expires_at: expires_at.clone(),
        token_storage: None,
    };

    let tokens = StoredTokens {
        access_token: login.access_token,
        refresh_token,
        expires_at,
    };

    // Token'lar hesap başına keyring girdisine (gerekirse geri dönüş dosyasına) gider.
    let storage = save_tokens(app, &account.id, &tokens).await?;
    account.token_storage = Some(storage);

    // Hesap listesine **token'sız** eklenir ve etkin yapılır.
    upsert_active_account(app, &account).await?;

    Ok(account)
}

/* ------------------------- Microsoft giriş komutları --------------------- */

/// Cihaz kodu akışını başlatır: kullanıcıya gösterilecek kodu döndürür.
///
/// Frontend: `invoke("auth_microsoft_start")`
#[tauri::command]
pub async fn auth_microsoft_start(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<MsDeviceCode> {
    let client_id = microsoft_client_id(&app).await?;

    let response = state
        .http
        .post(MS_DEVICE_CODE_URL)
        .form(&[("client_id", client_id.as_str()), ("scope", MS_SCOPE)])
        .timeout(OAUTH_TIMEOUT)
        .send()
        .await
        .map_err(|err| network_error("Microsoft girişi", err))?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();

        return Err(AppError::Other(oauth_error_message(
            status,
            &body,
            "Microsoft cihaz kodu isteği",
        )));
    }

    let body: DeviceCodeResponse = response.json().await?;

    Ok(MsDeviceCode {
        device_code: body.device_code,
        user_code: body.user_code,
        verification_uri: body.verification_uri,
        expires_in: body.expires_in,
        interval: body.interval.unwrap_or(5).max(1),
        message: body.message,
    })
}

/// Cihaz kodunu yoklar.
///
/// - `{ status: "pending", interval }` → kullanıcı henüz onaylamadı.
/// - `{ status: "complete", account }` → giriş tamam (token alanı temizlenmiş).
///
/// Onay tamamlandığında tüm zincir (XBL → XSTS → Minecraft → profil) işletilir,
/// token'lar keyring'e yazılır ve hesap `account.json`'a kaydedilir.
///
/// Frontend: `invoke("auth_microsoft_poll", { deviceCode })`
#[tauri::command]
pub async fn auth_microsoft_poll(
    app: AppHandle,
    state: State<'_, AppState>,
    device_code: String,
) -> AppResult<MsPollStatus> {
    let client_id = microsoft_client_id(&app).await?;

    let response = state
        .http
        .post(MS_TOKEN_URL)
        .form(&[
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ("client_id", client_id.as_str()),
            ("device_code", device_code.as_str()),
        ])
        .timeout(OAUTH_TIMEOUT)
        .send()
        .await
        .map_err(|err| network_error("Microsoft girişi", err))?;

    let payload: TokenResponse = response.json().await?;

    if let Some(error) = payload.error.as_deref() {
        let interval = map_poll_error(error, payload.error_description.as_deref())?.unwrap_or(5);
        return Ok(MsPollStatus::Pending { interval });
    }

    let ms_access_token = payload
        .access_token
        .as_deref()
        .ok_or_else(|| AppError::Other("Microsoft yanıtında erişim token'ı yok.".to_string()))?;

    let account = complete_microsoft_login(
        &app,
        &state.http,
        ms_access_token,
        payload.refresh_token.clone(),
    )
    .await?;

    Ok(MsPollStatus::Complete {
        account: account.redacted(),
    })
}

/// Kayıtlı Microsoft hesabının token'larını yenileme token'ı ile tazeler.
///
/// Frontend: `invoke("auth_microsoft_refresh")`
#[tauri::command]
pub async fn auth_microsoft_refresh(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<Account> {
    let refreshed = refresh_microsoft_account(&app, &state.http).await?;

    Ok(refreshed.redacted())
}

/// Yenileme akışının iç gövdesi: `refresh_token` → Microsoft token → XBL →
/// XSTS → Minecraft → profil. Dönen hesapta **`access_token` doludur**; komut
/// katmanı frontend'e göndermeden önce `redacted()` çağırır.
///
/// Token'lar keyring'e (gerekirse dosya geri dönüşüne) yazılır, `account.json`
/// güncellenir; `id` ve `created_at` korunur.
pub(crate) async fn refresh_microsoft_account(
    app: &AppHandle,
    http: &reqwest::Client,
) -> AppResult<Account> {
    let client_id = microsoft_client_id(app).await?;

    let saved = read_saved_account(app).await.ok_or_else(|| {
        AppError::NotFound("Kayıtlı hesap yok. Önce Microsoft ile giriş yapın.".to_string())
    })?;

    if saved.account_type != AccountType::Microsoft {
        return Err(AppError::Config(
            "Yalnızca Microsoft hesaplarının oturumu yenilenebilir.".to_string(),
        ));
    }

    let tokens = load_tokens(app, &saved.id).await.ok_or_else(|| {
        AppError::NotFound(
            "Saklanan Microsoft token'ları bulunamadı. Lütfen yeniden giriş yapın.".to_string(),
        )
    })?;

    let refresh_token = tokens.refresh_token.ok_or_else(|| {
        AppError::Config("Yenileme token'ı yok. Lütfen yeniden giriş yapın.".to_string())
    })?;

    let response = http
        .post(MS_TOKEN_URL)
        .form(&[
            ("grant_type", "refresh_token"),
            ("client_id", client_id.as_str()),
            ("refresh_token", refresh_token.as_str()),
            ("scope", MS_SCOPE),
        ])
        .timeout(OAUTH_TIMEOUT)
        .send()
        .await
        .map_err(|err| network_error("Microsoft oturum yenileme", err))?;

    let payload: TokenResponse = response.json().await?;

    if let Some(error) = payload.error.as_deref() {
        return Err(AppError::Config(format!(
            "Oturum yenilenemedi ({error}). Lütfen yeniden giriş yapın."
        )));
    }

    let ms_access_token = payload
        .access_token
        .as_deref()
        .ok_or_else(|| AppError::Other("Microsoft yanıtında erişim token'ı yok.".to_string()))?;

    // Yenileme token'ı döndüyse onu kullan, dönmediyse eskisini koru.
    let next_refresh = payload.refresh_token.clone().or(Some(refresh_token));

    let mut refreshed = complete_microsoft_login(app, http, ms_access_token, next_refresh).await?;

    // Kimlik ve oluşturulma tarihi korunur; hesap listesinde güncellenir.
    refreshed.id = saved.id;
    refreshed.created_at = saved.created_at;
    upsert_active_account(app, &refreshed).await?;

    Ok(refreshed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn istemci_kimligi_cozuluyor() {
        // 1) Ortam değişkeni önceliklidir.
        assert_eq!(
            resolve_client_id(Some("abc-123"), Some("settings-id")).unwrap(),
            "abc-123"
        );

        // 2) Ortam değişkeni yoksa Ayarlar'daki değer kullanılır.
        assert_eq!(
            resolve_client_id(None, Some("settings-id")).unwrap(),
            "settings-id"
        );
        assert_eq!(
            resolve_client_id(Some("   "), Some("settings-id")).unwrap(),
            "settings-id"
        );
        // Boşluklar kırpılır.
        assert_eq!(
            resolve_client_id(None, Some("  settings-id  ")).unwrap(),
            "settings-id"
        );

        // 3) Boş / yer tutucu değerler Türkçe yönlendirmeli hata verir.
        assert!(resolve_client_id(None, None).is_err());
        assert!(resolve_client_id(Some("   "), Some("  ")).is_err());
        assert!(resolve_client_id(Some(DEFAULT_MS_CLIENT_ID), None).is_err());
        // Yer tutucu ayar değeri de kabul edilmez.
        assert!(resolve_client_id(None, Some(DEFAULT_MS_CLIENT_ID)).is_err());

        let message = resolve_client_id(None, None).unwrap_err().to_string();
        assert!(message.contains("Ayarlar"));
        assert!(message.contains("MINEFORGE_MS_CLIENT_ID"));
    }

    #[test]
    fn oauth_hatasi_turkce_mesaja_cevrilir() {
        let status = reqwest::StatusCode::BAD_REQUEST;

        // Yanlış client_id → kullanıcı Ayarlar sayfasına yönlendirilir.
        let invalid = oauth_error_message(
            status,
            r#"{"error":"invalid_client","error_description":"AADSTS700016: Application with identifier was not found"}"#,
            "Microsoft cihaz kodu isteği",
        );
        assert!(invalid.contains("Azure uygulama kimliği"));
        assert!(invalid.contains("Ayarlar"));
        assert!(invalid.contains("AADSTS700016"));

        // Scope hatası ayrı mesaj.
        let scope = oauth_error_message(
            status,
            r#"{"error":"invalid_scope","error_description":""}"#,
            "Microsoft cihaz kodu isteği",
        );
        assert!(scope.contains("XboxLive.signin"));

        // Bilinmeyen hata kodu mesaja eklenir.
        let other = oauth_error_message(
            status,
            r#"{"error":"temporarily_unavailable"}"#,
            "Microsoft cihaz kodu isteği",
        );
        assert!(other.contains("temporarily_unavailable"));
        assert!(other.contains("400"));

        // Gövde JSON değilse HTTP durum koduyla genel mesaj döner.
        let plain = oauth_error_message(status, "not-json", "Microsoft cihaz kodu isteği");
        assert!(plain.contains("Microsoft cihaz kodu isteği"));
        assert!(plain.contains("400"));
    }

    #[test]
    fn cihaz_kodu_yaniti_ayristiriliyor() {
        let body = r#"{
            "device_code": "DEV123",
            "user_code": "AB12CD34",
            "verification_uri": "https://www.microsoft.com/link",
            "expires_in": 900,
            "interval": 5,
            "message": "To sign in, use a web browser..."
        }"#;

        let parsed: DeviceCodeResponse = serde_json::from_str(body).unwrap();
        assert_eq!(parsed.device_code, "DEV123");
        assert_eq!(parsed.user_code, "AB12CD34");
        assert_eq!(parsed.expires_in, 900);
        assert_eq!(parsed.interval, Some(5));
    }

    #[test]
    fn yoklama_hatalari_turkceye_cevriliyor() {
        assert_eq!(
            map_poll_error("authorization_pending", None).unwrap(),
            Some(5)
        );
        assert_eq!(map_poll_error("slow_down", None).unwrap(), Some(8));

        let expired = map_poll_error("expired_token", None)
            .unwrap_err()
            .to_string();
        assert!(expired.contains("süresi doldu"));

        let denied = map_poll_error("access_denied", None)
            .unwrap_err()
            .to_string();
        assert!(denied.contains("reddedildi"));

        let other = map_poll_error("invalid_client", Some("AADSTS7000218"))
            .unwrap_err()
            .to_string();
        assert!(other.contains("invalid_client"));
        assert!(other.contains("AADSTS7000218"));
    }

    #[test]
    fn token_yaniti_basarili_ve_hatali_okunuyor() {
        let ok: TokenResponse = serde_json::from_str(
            r#"{"access_token":"ms-tok","refresh_token":"ref","expires_in":3600}"#,
        )
        .unwrap();
        assert!(ok.error.is_none());
        assert_eq!(ok.access_token.as_deref(), Some("ms-tok"));
        assert_eq!(ok.refresh_token.as_deref(), Some("ref"));

        let pending: TokenResponse = serde_json::from_str(
            r#"{"error":"authorization_pending","error_description":"waiting"}"#,
        )
        .unwrap();
        assert_eq!(pending.error.as_deref(), Some("authorization_pending"));
        assert!(pending.access_token.is_none());
    }

    #[test]
    fn xbox_yaniti_uhs_bulunuyor() {
        let body = r#"{
            "IssueInstant":"2026-01-01T00:00:00Z",
            "Token":"xbl-token-abc",
            "DisplayClaims":{"xui":[{"uhs":"1234567890"}]}
        }"#;

        let parsed: XboxAuthResponse = serde_json::from_str(body).unwrap();
        assert_eq!(parsed.token, "xbl-token-abc");
        assert_eq!(parsed.uhs(), Some("1234567890"));

        let empty: XboxAuthResponse =
            serde_json::from_str(r#"{"Token":"t","DisplayClaims":{"xui":[]}}"#).unwrap();
        assert!(empty.uhs().is_none());
    }

    #[test]
    fn xsts_hatalari_turkce_mesaja_cevriliyor() {
        assert!(xsts_error_message(2148916233).contains("Xbox profili yok"));
        assert!(xsts_error_message(2148916238).contains("Çocuk hesabı"));

        assert!(
            xsts_error_from_body(r#"{"XErr":2148916233,"Message":"No Xbox account"}"#)
                .contains("Xbox profili yok")
        );
        assert!(xsts_error_from_body(r#"{"Message":"Custom failure"}"#).contains("Custom failure"));
        assert!(xsts_error_from_body("not json").contains("tekrar deneyin"));
        assert!(xsts_error_from_body(r#"{"XErr":999}"#).contains("XErr 999"));
    }

    #[test]
    fn minecraft_profili_ve_cilt_okunuyor() {
        let body = r#"{
            "id":"069a79f444e94726a5befca90e38aaf5",
            "name":"Notch",
            "skins":[{"id":"x","state":"ACTIVE","url":"http://textures.minecraft.net/texture/abc","variant":"CLASSIC"}]
        }"#;

        let profile: MinecraftProfile = serde_json::from_str(body).unwrap();
        assert_eq!(profile.name, "Notch");
        assert_eq!(
            Account::dashed_uuid(&profile.id),
            "069a79f4-44e9-4726-a5be-fca90e38aaf5"
        );
        assert_eq!(
            profile.skin_url().as_deref(),
            Some("http://textures.minecraft.net/texture/abc")
        );

        let no_skins: MinecraftProfile =
            serde_json::from_str(r#"{"id":"abc","name":"Steve"}"#).unwrap();
        assert!(no_skins.skin_url().is_none());
    }

    #[test]
    fn saklanan_token_jsonu_camelcase_uretilir() {
        let tokens = StoredTokens {
            access_token: "mc".to_string(),
            refresh_token: Some("r".to_string()),
            expires_at: None,
        };

        let value = serde_json::to_value(&tokens).unwrap();
        assert_eq!(value["accessToken"], "mc");
        assert_eq!(value["refreshToken"], "r");
        assert!(value.get("refresh_token").is_none());
    }

    #[test]
    fn yoklama_durumu_status_alaniyla_serilesiyor() {
        let pending = serde_json::to_value(MsPollStatus::Pending { interval: 5 }).unwrap();
        assert_eq!(pending["status"], "pending");
        assert_eq!(pending["interval"], 5);

        let account = Account {
            id: "id".to_string(),
            username: "Steve".to_string(),
            uuid: "uuid".to_string(),
            account_type: AccountType::Microsoft,
            access_token: Some("gizli".to_string()),
            skin_url: None,
            created_at: chrono::Utc::now().to_rfc3339(),
            expires_at: None,
            token_storage: Some(TokenStorage::Keyring),
        };

        let complete = serde_json::to_value(MsPollStatus::Complete {
            account: account.redacted(),
        })
        .unwrap();
        assert_eq!(complete["status"], "complete");
        assert_eq!(complete["account"]["username"], "Steve");
        // Token frontend'e sızmaz.
        assert!(complete["account"]["accessToken"].is_null());
        assert_eq!(complete["account"]["tokenStorage"], "keyring");
    }

    #[test]
    fn token_gecerlilik_kontrolu() {
        let now = chrono::Utc::now();

        // Süre bilinmiyorsa yenileme denenmez.
        assert!(!token_needs_refresh(None, now));

        // Süresi dolmuş → yenile.
        let past = (now - chrono::Duration::minutes(1)).to_rfc3339();
        assert!(token_needs_refresh(Some(&past), now));

        // 5 dakikalık güvenlik payı içinde → yenile.
        let soon = (now + chrono::Duration::minutes(3)).to_rfc3339();
        assert!(token_needs_refresh(Some(&soon), now));

        // Rahat süre var → dokunma.
        let later = (now + chrono::Duration::hours(1)).to_rfc3339();
        assert!(!token_needs_refresh(Some(&later), now));

        // Bozuk tarih → güvenli tarafta kal, yenilemeyi dene.
        assert!(token_needs_refresh(Some("bozuk-tarih"), now));
    }

    /// Fallback token dosyasının izinleri yalnızca mevcut kullanıcıya
    /// kısıtlanır: Unix'te `0600`, Windows'ta kalıtım kaldırılmış ACL.
    #[tokio::test]
    async fn token_dosyasi_izinleri_yalnizca_kullaniciya_kisitlanir() {
        let dir = std::env::temp_dir().join(format!("mineforge-auth-acl-{}", uuid::Uuid::new_v4()));
        tokio::fs::create_dir_all(&dir).await.expect("dizin");

        let path = dir.join("tokens.fallback.json");
        tokio::fs::write(&path, b"{\"token\":\"x\"}")
            .await
            .expect("yazma");

        restrict_token_file_permissions(&path).await;

        // Dosya ve içerik sahibi için hâlâ erişilebilir olmalı.
        assert_eq!(
            tokio::fs::read(&path).await.expect("okuma"),
            b"{\"token\":\"x\"}"
        );

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;

            let mode = std::fs::metadata(&path).expect("meta").permissions().mode() & 0o777;
            assert_eq!(mode, 0o600, "unix izinleri 0600 olmali");
        }

        #[cfg(windows)]
        {
            let user = std::env::var("USERNAME").expect("USERNAME");
            let listing = tokio::process::Command::new("icacls")
                .arg(&path)
                .output()
                .await
                .expect("icacls");
            let text = String::from_utf8_lossy(&listing.stdout).to_lowercase();

            assert!(listing.status.success(), "icacls basarisiz: {text}");
            assert!(
                text.contains(&user.to_lowercase()),
                "ACL mevcut kullaniciyi icermeli: {text}"
            );
            // `/inheritance:r` sonrası miras alınmış girdi `(I)` kalmamalı.
            assert!(
                !text.contains("(i)"),
                "miras alinan ACL girdileri kalmamali: {text}"
            );
        }

        let _ = tokio::fs::remove_dir_all(&dir).await;
    }
}
