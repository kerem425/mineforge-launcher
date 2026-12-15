//! Oyun başlatma (JVM süreç yönetimi).
//!
//! Faz 2'de `version.json` + `libraries` + `assets` çözümlenip tam komut satırı
//! Rust tarafında kurulacak; süreç çıktısı event olarak UI'a akıtılacak.
//! Bu iskelette komut satırı kurulumu ve `tokio::process` ile başlatma hazırdır.

use std::path::{Path, PathBuf};
use std::process::Stdio;

use tokio::process::Command;

use crate::error::{AppError, AppResult};
use crate::models::{LaunchRequest, LaunchResult};

fn classpath_separator() -> &'static str {
    if cfg!(windows) {
        ";"
    } else {
        ":"
    }
}

/// Access token gibi hassas değerleri log için maskeler.
fn mask_command(java: &Path, args: &[String]) -> String {
    let mut masked: Vec<String> = Vec::with_capacity(args.len());
    let mut hide_next = false;

    for arg in args {
        if hide_next {
            masked.push("***".to_string());
            hide_next = false;
            continue;
        }

        if arg == "--accessToken" || arg == "--clientToken" {
            masked.push(arg.clone());
            hide_next = true;
            continue;
        }

        masked.push(arg.clone());
    }

    format!("\"{}\" {}", java.display(), masked.join(" "))
}

/// Başlatma isteğinden JVM + oyun argümanlarını üretir ve süreci başlatır.
#[tauri::command]
pub async fn launcher_build_command(request: LaunchRequest) -> AppResult<LaunchResult> {
    spawn_request(&request).await
}

/// Süreci başlatır (komut ve iç akış aynı fonksiyonu kullanır).
pub async fn spawn_request(request: &LaunchRequest) -> AppResult<LaunchResult> {
    let java_path = PathBuf::from(&request.java_path);

    if !tokio::fs::try_exists(&java_path).await.unwrap_or(false) {
        return Err(AppError::NotFound(format!(
            "Java yürütülebilir dosyası bulunamadı: {}",
            request.java_path
        )));
    }

    if request.classpath.is_empty() {
        return Err(AppError::Config(
            "Sınıf yolu (classpath) boş olamaz.".to_string(),
        ));
    }

    let memory_mb = request.memory_mb.clamp(512, 32_768);
    let min_memory_mb = (memory_mb / 2).max(512);
    let game_dir = PathBuf::from(&request.game_dir);

    tokio::fs::create_dir_all(&game_dir).await?;

    let mut args: Vec<String> = Vec::new();

    // --- JVM argümanları ---
    args.push(format!("-Xmx{memory_mb}M"));
    args.push(format!("-Xms{min_memory_mb}M"));
    args.push("-XX:+UseG1GC".to_string());
    args.push("-Dfile.encoding=UTF-8".to_string());
    args.push("-Dminecraft.launcher.brand=MineForge".to_string());
    args.push(format!(
        "-Dminecraft.launcher.version={}",
        env!("CARGO_PKG_VERSION")
    ));

    if cfg!(windows) {
        // Windows'ta native kütüphaneler (LWJGL) için gerekli.
        args.push(format!(
            "-Djava.library.path={}",
            game_dir.join("natives").display()
        ));
    }

    if let Some(extra) = request.extra_jvm_args.as_ref() {
        args.extend(extra.iter().cloned());
    }

    // --- Sınıf yolu + ana sınıf ---
    args.push("-cp".to_string());
    args.push(request.classpath.join(classpath_separator()));
    args.push(request.main_class.clone());

    // --- Oyun argümanları ---
    args.push("--username".to_string());
    args.push(request.username.clone());
    args.push("--uuid".to_string());
    args.push(request.uuid.clone());
    args.push("--accessToken".to_string());
    args.push(request.access_token.clone());
    args.push("--userType".to_string());
    args.push(request.user_type.clone());
    args.push("--version".to_string());
    args.push(request.version_id.clone());
    args.push("--gameDir".to_string());
    args.push(request.game_dir.clone());

    if let Some(assets_dir) = request.assets_dir.as_ref() {
        args.push("--assetsDir".to_string());
        args.push(assets_dir.clone());
    }

    if let Some(asset_index) = request.asset_index.as_ref() {
        args.push("--assetIndex".to_string());
        args.push(asset_index.clone());
    }

    if let Some(extra) = request.extra_game_args.as_ref() {
        args.extend(extra.iter().cloned());
    }

    // --- Süreç başlatma ---
    let mut command = Command::new(&java_path);
    command
        .args(&args)
        .current_dir(&game_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    // Oyun konsolu ayrı pencere açmasın.
    #[cfg(windows)]
    {
        command.creation_flags(0x0800_0000);
    }

    let child = command
        .spawn()
        .map_err(|err| AppError::Process(format!("Oyun başlatılamadı: {err}")))?;

    let pid = child.id().unwrap_or(0);

    Ok(LaunchResult {
        pid,
        command: mask_command(&java_path, &args),
        started_at: chrono::Utc::now().to_rfc3339(),
    })
}

/* ------------------------ Profilden oyun başlatma ------------------------- */

/// Profil için uygun Java yürütülebilir dosyasını seçer.
///
/// Öncelik: profilde tanımlı yol → gereken ana sürüme en yakın (>=) kurulum →
/// sistemdeki en yüksek sürüm. Uygun Java **hiç yoksa** kullanıcıyı hatayla
/// bırakmak yerine Adoptium'dan otomatik JRE indirir (`java::install_runtime`)
/// ve onun yolunu döndürür.
async fn resolve_java(
    app: &tauri::AppHandle,
    http: &reqwest::Client,
    instance_java_path: Option<&str>,
    required_major: Option<u32>,
) -> AppResult<String> {
    if let Some(path) = instance_java_path {
        if tokio::fs::try_exists(path).await.unwrap_or(false) {
            return Ok(path.to_string());
        }
    }

    let installations = crate::commands::java::detect_installations(app).await;
    let required = required_major.unwrap_or(8);

    // Gereken sürümü karşılayanlar arasından en küçüğü (fazla yeni JVM istemiyoruz).
    if let Some(best) = installations
        .iter()
        .filter(|java| java.version_major >= required)
        .min_by_key(|java| (java.version_major, !java.is_managed))
    {
        return Ok(best.path.clone());
    }

    // Hiçbir kurulum gereken sürümü karşılamıyor → otomatik JRE kur.
    let installed = crate::commands::java::install_runtime(app, http, required).await?;

    Ok(installed.path)
}

/// Profili kurulu sürümüyle birlikte başlatır.
///
/// Akış: profil → sürüm detayı (önbellek) → `LaunchPlan` → Java seçimi →
/// `LaunchRequest` → süreç. Başarılıysa `lastPlayedAt` güncellenir.
///
/// Frontend: `invoke("launcher_launch_instance", { instanceId })`
#[tauri::command]
pub async fn launcher_launch_instance(
    app: tauri::AppHandle,
    state: tauri::State<'_, crate::AppState>,
    instance_id: String,
) -> AppResult<LaunchResult> {
    use crate::commands::installer::{install_root, instance_dir};
    use crate::commands::instances::{load_instances, touch_last_played};
    use crate::launch_plan::{
        build_launch_plan, LaunchIdentity, LaunchPaths, LaunchRequestParams, RuleContext,
    };

    let store = load_instances(&app).await?;

    let instance = store
        .instances
        .iter()
        .find(|instance| instance.id == instance_id)
        .cloned()
        .ok_or_else(|| AppError::NotFound(format!("Profil bulunamadı: {instance_id}")))?;

    let detail = crate::commands::versions::read_cached_detail(&app, &instance.mc_version)
        .await?
        .ok_or_else(|| {
            AppError::NotFound(format!(
                "Sürüm detayı önbellekte yok: {}. Önce sürümü kurun.",
                instance.mc_version
            ))
        })?;

    let root = install_root(&app)?;
    let libraries_dir = root.join("libraries");
    let assets_dir = root.join("assets");
    let version_dir = root.join("versions").join(&instance.mc_version);
    let client_jar = version_dir.join(format!("{}.jar", instance.mc_version));

    if !tokio::fs::try_exists(&client_jar).await.unwrap_or(false) {
        return Err(AppError::NotFound(format!(
            "Client jar bulunamadı: {}. Önce sürümü kurun.",
            client_jar.display()
        )));
    }

    let game_dir = instance_dir(&app, &instance.id)?;
    let natives_dir = game_dir.join("natives");

    let paths = LaunchPaths::new(&libraries_dir, &natives_dir, &assets_dir, &game_dir)
        .with_client_jar(&client_jar);

    let plan = build_launch_plan(
        &detail,
        &RuleContext::current(),
        &paths,
        &LaunchIdentity::default(),
    )?;

    let java_path = resolve_java(
        &app,
        &state.http,
        instance.java_path.as_deref(),
        plan.java_major_version,
    )
    .await?;

    let account = crate::commands::auth::read_saved_account(&app)
        .await
        .ok_or_else(|| {
            AppError::Config(
                "Giriş yapılmamış. Kütüphane sayfasından çevrimdışı giriş yapın.".to_string(),
            )
        })?;

    let identity = LaunchIdentity {
        username: account.username.clone(),
        uuid: account.uuid.replace('-', ""),
        access_token: account
            .access_token
            .clone()
            .unwrap_or_else(|| "0".to_string()),
        user_type: match account.account_type {
            crate::models::AccountType::Offline => "legacy".to_string(),
            crate::models::AccountType::Microsoft => "msa".to_string(),
        },
        client_id: String::new(),
        xuid: String::new(),
    };

    let request = plan.to_launch_request(&LaunchRequestParams {
        java_path,
        instance_dir: game_dir.to_string_lossy().to_string(),
        game_dir: game_dir.to_string_lossy().to_string(),
        memory_mb: instance.memory_mb,
        identity,
    });

    let result = spawn_request(&request).await?;

    let _ = touch_last_played(&app, &instance.id).await;

    Ok(result)
}
