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
