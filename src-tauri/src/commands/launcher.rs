//! Oyun başlatma (JVM süreç yönetimi) ve canlı çıktı akışı.
//!
//! - `build_args`: JVM/oyun argümanlarını üretir (paylaşımlı).
//! - `spawn_request`: çıktı yakalamadan başlatır (komut doğrulaması).
//! - `spawn_streaming`: `stdout`/`stderr` satırlarını `launch://output` ile
//!   yayınlar, süreç bitince `launch://exit` + Türkçe çökme analizi gönderir.
//! - `analyze_exit`: çıkış kodu ve log kalıplarından Türkçe teşhis üretir.

use std::path::{Path, PathBuf};
use std::process::Stdio;

use tokio::process::Command;

use crate::error::{AppError, AppResult};
use crate::models::{
    CrashAnalysis, CrashSeverity, LaunchExit, LaunchOutputLine, LaunchRequest, LaunchResult,
    LaunchStream, LAUNCH_EXIT_EVENT, LAUNCH_OUTPUT_EVENT,
};

fn classpath_separator() -> &'static str {
    if cfg!(windows) {
        ";"
    } else {
        ":"
    }
}

/// Log/teşhis için komut satırında hassas değerler içeren bayraklar.
const SENSITIVE_FLAGS: [&str; 3] = ["--accessToken", "--clientToken", "--session"];

/// Access token gibi hassas değerleri log için maskeler.
///
/// Hem ayrık (`--accessToken <deger>`) hem birleşik (`--accessToken=<deger>`)
/// biçimler desteklenir; legacy `--session` (`token:...`) değeri de maskelenir.
fn mask_command(java: &Path, args: &[String]) -> String {
    let mut masked: Vec<String> = Vec::with_capacity(args.len());
    let mut hide_next = false;

    for arg in args {
        if hide_next {
            masked.push("***".to_string());
            hide_next = false;
            continue;
        }

        if SENSITIVE_FLAGS.contains(&arg.as_str()) {
            masked.push(arg.clone());
            hide_next = true;
            continue;
        }

        // `--accessToken=<deger>` biçimi: yalnızca değer maskelenir.
        if let Some(flag) = SENSITIVE_FLAGS
            .iter()
            .find(|flag| arg.starts_with(&format!("{flag}=")))
        {
            masked.push(format!("{flag}=***"));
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

/// JVM/oyun argümanlarını doğrular ve üretir: `(java_path, game_dir, args)`.
async fn build_args(request: &LaunchRequest) -> AppResult<(PathBuf, PathBuf, Vec<String>)> {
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
    // `-Xms`: profil `minMemoryMb` verdiyse o, yoksa yarısı.
    let min_memory_mb = request
        .min_memory_mb
        .map(|min| min.clamp(256, memory_mb))
        .unwrap_or((memory_mb / 2).max(512));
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

    if let Some(extra) = request.extra_jvm_args.as_ref() {
        args.extend(extra.iter().cloned());
    }

    // --- Natives klasörü: her platformda gerçek, var olan klasörü göster ---
    //
    // `-Djava.library.path` / `-Dorg.lwjgl.librarypath` birer **klasör** listesidir;
    // DLL/SO/DYLIB dosyaları `natives/` kökündedir (düz çıkarım, bkz.
    // `installer::extract_natives_to_dir`). `version.json`'dan gelen kopyalar
    // (`launch_plan` tarafından ayıklanır) çakışma yaratmaz; son söz buradadır.
    // Klasör yoksa bile oluşturulur (gerçekten var olan bir yol verilir).
    let natives_dir = game_dir.join("natives");
    tokio::fs::create_dir_all(&natives_dir).await?;

    args.push(format!("-Djava.library.path={}", natives_dir.display()));
    args.push(format!("-Dorg.lwjgl.librarypath={}", natives_dir.display()));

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

    Ok((java_path, game_dir, args))
}

/// Süreci başlatır, çıktı yakalanmaz (tek seferlik komut doğrulaması).
pub async fn spawn_request(request: &LaunchRequest) -> AppResult<LaunchResult> {
    let (java_path, game_dir, args) = build_args(request).await?;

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

/* ------------------------- Canlı çıktı ve çıkış -------------------------- */

/// Çökme analizinde kullanılacak son satır sayısı.
const ANALYSIS_TAIL_LINES: usize = 150;
/// Tek bir çıktı satırının en fazla karakter sayısı (dev satırlar kırpılır).
const MAX_LINE_CHARS: usize = 4_000;

/// Windows erişim ihlali (`0xC0000005`) — i32 karşılığı `-1073741819`.
const WINDOWS_ACCESS_VIOLATION: u32 = 0xC000_0005;
/// Windows yığın taşması (`0xC00000FD`).
const WINDOWS_STACK_OVERFLOW: u32 = 0xC000_00FD;

/// Unix'te sinyal numarasını döndürür (Windows'ta `None`).
#[cfg(unix)]
fn unix_signal(status: &std::process::ExitStatus) -> Option<i32> {
    use std::os::unix::process::ExitStatusExt;

    status.signal()
}

#[cfg(not(unix))]
fn unix_signal(_status: &std::process::ExitStatus) -> Option<i32> {
    None
}

/// Aşırı uzun satırları kırpar (bellek ve IPC yükü için).
fn truncate_line(line: &str) -> String {
    if line.chars().count() <= MAX_LINE_CHARS {
        return line.to_string();
    }

    let mut truncated: String = line.chars().take(MAX_LINE_CHARS).collect();
    truncated.push_str(" … (kırpıldı)");
    truncated
}

/// Süreci **çıktı akışıyla** başlatır.
///
/// `stdout` ve `stderr` satır satır okunur, `launch://output` event'i ile
/// yayınlanır. Süreç bitince son satırlar çökme analizinden geçirilir ve
/// `launch://exit` event'i gönderilir. Tüm okuma `tokio` görevleri içinde
/// çalışır; arayüz bloke olmaz.
pub async fn spawn_streaming(
    app: &tauri::AppHandle,
    instance_id: &str,
    request: &LaunchRequest,
) -> AppResult<LaunchResult> {
    use tauri::Emitter;

    let (java_path, game_dir, args) = build_args(request).await?;

    let mut command = Command::new(&java_path);
    command
        .args(&args)
        .current_dir(&game_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(windows)]
    {
        command.creation_flags(0x0800_0000);
    }

    let mut child = command
        .spawn()
        .map_err(|err| AppError::Process(format!("Oyun başlatılamadı: {err}")))?;

    let pid = child.id().unwrap_or(0);
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let started = std::time::Instant::now();

    let app_for_events = app.clone();
    let instance_for_events = instance_id.to_string();

    // Arka plan görevi: çıktıyı oku → event yayınla → çıkışı analiz et.
    tauri::async_runtime::spawn(async move {
        use tokio::io::{AsyncBufReadExt, BufReader};

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<(LaunchStream, String)>();

        let stdout_task = stdout.map(|stream| {
            let tx = tx.clone();

            tokio::spawn(async move {
                let mut lines = BufReader::new(stream).lines();

                while let Ok(Some(line)) = lines.next_line().await {
                    if tx.send((LaunchStream::Stdout, line)).is_err() {
                        break;
                    }
                }
            })
        });

        let stderr_task = stderr.map(|stream| {
            let tx = tx.clone();

            tokio::spawn(async move {
                let mut lines = BufReader::new(stream).lines();

                while let Ok(Some(line)) = lines.next_line().await {
                    if tx.send((LaunchStream::Stderr, line)).is_err() {
                        break;
                    }
                }
            })
        });

        // Kanalın kapanması için tüm göndericiler bırakılmalı.
        drop(tx);

        // Toplayıcı: event yayını + son satır tamponu (analiz için).
        let emitter = app_for_events.clone();
        let instance_for_lines = instance_for_events.clone();

        let collector = tokio::spawn(async move {
            let mut tail: std::collections::VecDeque<String> =
                std::collections::VecDeque::with_capacity(ANALYSIS_TAIL_LINES);

            while let Some((stream, line)) = rx.recv().await {
                let line = truncate_line(&line);

                tail.push_back(format!("[{}] {}", stream.as_str(), line));
                while tail.len() > ANALYSIS_TAIL_LINES {
                    tail.pop_front();
                }

                let _ = emitter.emit(
                    LAUNCH_OUTPUT_EVENT,
                    LaunchOutputLine {
                        instance_id: instance_for_lines.clone(),
                        stream,
                        line,
                        timestamp: chrono::Utc::now().to_rfc3339(),
                    },
                );
            }

            tail.into_iter().collect::<Vec<String>>()
        });

        // Süreç çıkışını bekle.
        let status = child.wait().await;
        let duration_ms = started.elapsed().as_millis() as u64;

        let (exit_code, signal) = match status.as_ref() {
            Ok(status) => (status.code(), unix_signal(status)),
            Err(_) => (None, None),
        };

        // Okuyucuların bitmesini bekle (boru kapanınca kendiliğinden biter).
        if let Some(handle) = stdout_task {
            let _ = handle.await;
        }

        if let Some(handle) = stderr_task {
            let _ = handle.await;
        }

        let tail = collector.await.unwrap_or_default();
        let crash_analysis = analyze_exit(exit_code, signal, &tail, duration_ms);

        let status_text = if signal.is_some() {
            "signalled"
        } else {
            "exited"
        };

        let _ = app_for_events.emit(
            LAUNCH_EXIT_EVENT,
            LaunchExit {
                instance_id: instance_for_events,
                exit_code,
                signal,
                status: status_text.to_string(),
                duration_ms,
                crash_analysis,
            },
        );
    });

    Ok(LaunchResult {
        pid,
        command: mask_command(&java_path, &args),
        started_at: chrono::Utc::now().to_rfc3339(),
    })
}

/* ------------------------------ Çökme analizi ----------------------------- */

/// Süreç çıkış kodunu ve son log satırlarını yorumlayıp Türkçe teşhis üretir.
///
/// Öncelik sırası:
/// 1. Log kalıpları (OOM, Java sürümü, eksik sınıf, mod çakışması, grafik)
/// 2. Sinyal / çıkış kodu (SIGKILL, Windows erişim ihlali, yığın taşması)
/// 3. Normal kapanış (`exit 0`)
/// 4. Genel hata
pub(crate) fn analyze_exit(
    exit_code: Option<i32>,
    signal: Option<i32>,
    tail: &[String],
    duration_ms: u64,
) -> CrashAnalysis {
    let joined = tail.join("\n");
    let lower = joined.to_lowercase();
    let code_u32 = exit_code.map(|code| code as u32);

    let quick_exit = duration_ms < 15_000;

    /* 1) Bellek yetersizliği (JVM) */
    if joined.contains("OutOfMemoryError") || lower.contains("java.lang.outofmemoryerror") {
        return CrashAnalysis {
            is_crash: true,
            severity: CrashSeverity::Error,
            code: "oom".to_string(),
            title: "Bellek yetersiz (OutOfMemoryError)".to_string(),
            detail: "Java sanal makinesi ayrılan belleği tüketti ve oyun çöktü.".to_string(),
            suggestions: vec![
                "Profil ayarlarından ayrılan RAM miktarını artırın (örn. 4096 → 6144 MB)."
                    .to_string(),
                "Çok sayıda mod kullanıyorsanız daha az bellek tüketen modları tercih edin."
                    .to_string(),
                "Render distance (görüş mesafesi) değerini düşürmeyi deneyin.".to_string(),
            ],
        };
    }

    /* 2) Süreç zorla sonlandırıldı / OOM killer (Linux) */
    if signal == Some(9) || exit_code == Some(137) {
        return CrashAnalysis {
            is_crash: true,
            severity: CrashSeverity::Error,
            code: "sigkill".to_string(),
            title: "Süreç zorla sonlandırıldı (SIGKILL / OOM)".to_string(),
            detail: "İşletim sistemi süreci aniden sonlandırdı; en yaygın nedeni sistem \
                     belleğinin tükenmesidir."
                .to_string(),
            suggestions: vec![
                "Sistemdeki diğer uygulamaları kapatıp tekrar deneyin.".to_string(),
                "Swap / sanal bellek alanını artırın veya profilin RAM ayarını düşürün."
                    .to_string(),
                "Kaynak tüketimi yüksek shader/modları geçici olarak devre dışı bırakın."
                    .to_string(),
            ],
        };
    }

    /* 3) Java sürümü uyumsuzluğu */
    if joined.contains("UnsupportedClassVersionError") {
        return CrashAnalysis {
            is_crash: true,
            severity: CrashSeverity::Error,
            code: "java_version".to_string(),
            title: "Java sürümü uyumsuz".to_string(),
            detail: "Sürüm bu Java sürümüyle derlenmiş ve mevcut çalışma zamanı daha eski. \
                     Oyun daha yeni bir Java istiyor."
                .to_string(),
            suggestions: vec![
                "Ayarlar → Otomatik JRE bölümünden sürümün istediği Java'yı indirin (örn. Java 21)."
                    .to_string(),
                "Profil ayarlarından özel Java yolunu güncelleyin.".to_string(),
            ],
        };
    }

    /* 4) Eksik sınıf / bozuk kurulum */
    if joined.contains("ClassNotFoundException") || joined.contains("NoClassDefFoundError") {
        return CrashAnalysis {
            is_crash: true,
            severity: CrashSeverity::Error,
            code: "class_not_found".to_string(),
            title: "Eksik kütüphane veya bozuk kurulum".to_string(),
            detail: "Oyunun ihtiyaç duyduğu bir sınıf/dosya bulunamadı; kurulum yarım kalmış veya \
                     bir kütüphane dosyası bozulmuş olabilir."
                .to_string(),
            suggestions: vec![
                "Sürümü tekrar kurun (Sürüm ekle → aynı sürüm → Bu sürümü kur).".to_string(),
                "Profildeki modları geçici olarak kaldırıp tekrar deneyin.".to_string(),
                "Logda geçen eksik sınıf adını kontrol edin; ilgili kütüphane uyumsuz olabilir."
                    .to_string(),
            ],
        };
    }

    /* 5) Bozuk mod / çakışma ipuçları */
    let mod_conflict_markers = [
        "mixintransformererror",
        "mixin apply failed",
        "mod resolution",
        "incompatible mods",
        "requires version",
        "duplicate mod",
        "mod loading error",
    ];

    let has_mod_conflict = mod_conflict_markers
        .iter()
        .any(|marker| lower.contains(marker))
        || joined.contains("NoSuchMethodError")
        || joined.contains("AbstractMethodError");

    if has_mod_conflict {
        return CrashAnalysis {
            is_crash: true,
            severity: CrashSeverity::Error,
            code: "mod_conflict".to_string(),
            title: "Mod çakışması / bozuk mod".to_string(),
            detail: "Yüklenen modlardan biri diğeriyle veya oyun sürümüyle uyumsuz görünüyor \
                     (Mixin/mod yükleme hatası)."
                .to_string(),
            suggestions: vec![
                "Profilin mods klasörünü açıp son eklenen modları kaldırarak tekrar deneyin."
                    .to_string(),
                "Modların oyun sürümüyle ve birbirleriyle uyumlu olduğundan emin olun.".to_string(),
                "Logdaki 'Mixin' veya 'requires' satırı hangi modu işaret ediyorsa onu \
                 güncelleyin/kaldırın."
                    .to_string(),
            ],
        };
    }

    /* 6) Grafik / sürücü sorunları */
    let graphics_markers = [
        "glfw error",
        "pixel format not accelerated",
        "failed to create window",
        "wgl:",
        "opengl",
        "unsupported gpu",
    ];

    let has_graphics_error = graphics_markers.iter().any(|marker| lower.contains(marker))
        && (lower.contains("error") || lower.contains("failed") || lower.contains("unsupported"));

    if has_graphics_error {
        return CrashAnalysis {
            is_crash: true,
            severity: CrashSeverity::Error,
            code: "opengl".to_string(),
            title: "Grafik sürücüsü / OpenGL hatası".to_string(),
            detail: "Oyun penceresi veya OpenGL bağlamı oluşturulamadı. Ekran kartı sürücüsü \
                     güncel değil ya da donanım desteklenmiyor olabilir."
                .to_string(),
            suggestions: vec![
                "Ekran kartı sürücünüzü güncelleyin (NVIDIA/AMD/Intel).".to_string(),
                "Minecraft'ı yönetici olarak çalıştırmayı deneyin.".to_string(),
                "Sürücüde özel grafik profili varsa Minecraft/Java için yüksek performans GPU \
                 seçin."
                    .to_string(),
            ],
        };
    }

    /* 7) Windows erişim ihlali (0xC0000005 / -1073741819) */
    if code_u32 == Some(WINDOWS_ACCESS_VIOLATION) {
        return CrashAnalysis {
            is_crash: true,
            severity: CrashSeverity::Error,
            code: "access_violation".to_string(),
            title: "Erişim ihlali (0xC0000005)".to_string(),
            detail: "Java süreci geçersiz bir bellek adresine erişti. Genellikle uyumsuz grafik \
                     sürücüsü, bozuk natives dosyası veya yanlış Java mimarisi (32/64-bit) \
                     nedenidir."
                .to_string(),
            suggestions: vec![
                "Sürümü tekrar kurun (natives dosyaları yeniden çıkarılsın).".to_string(),
                "Ekran kartı sürücüsünü güncelleyin.".to_string(),
                "Java'nın 64-bit sürümünü kullandığınızdan emin olun (Ayarlar → Java).".to_string(),
            ],
        };
    }

    /* 8) Windows yığın taşması (0xC00000FD) */
    if code_u32 == Some(WINDOWS_STACK_OVERFLOW) {
        return CrashAnalysis {
            is_crash: true,
            severity: CrashSeverity::Error,
            code: "stack_overflow".to_string(),
            title: "Yığın taşması (0xC00000FD)".to_string(),
            detail: "Süreç yığını tükendi; genellikle derin özyinelemeli bir mod veya bozuk bir \
                     kütüphane nedenidir."
                .to_string(),
            suggestions: vec![
                "Profildeki modları tek tek devre dışı bırakarak hangisinin neden olduğunu bulun."
                    .to_string(),
                "Sürümü tekrar kurun.".to_string(),
            ],
        };
    }

    /* 9) Normal kapanış */
    if exit_code == Some(0) && signal.is_none() {
        return CrashAnalysis::ok();
    }

    /* 10) Genel hata */
    let code_text = match (exit_code, signal) {
        (Some(code), _) => format!("çıkış kodu {code}"),
        (None, Some(sig)) => format!("sinyal {sig}"),
        _ => "bilinmeyen nedenle".to_string(),
    };

    let mut suggestions = vec![
        "Oyun konsolundaki son satırları inceleyin; genellikle gerçek nedeni gösterir.".to_string(),
        "Sürümü tekrar kurmayı deneyin.".to_string(),
    ];

    if quick_exit {
        suggestions.push(
            "Oyun 15 saniyeden kısa sürede kapandı; bu genellikle başlangıç hatasına işaret eder."
                .to_string(),
        );
    }

    CrashAnalysis {
        is_crash: true,
        severity: CrashSeverity::Error,
        code: "unknown".to_string(),
        title: "Oyun beklenmedik şekilde kapandı".to_string(),
        detail: format!("Süreç {code_text} ile sonlandı."),
        suggestions,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| item.to_string()).collect()
    }

    #[test]
    fn komut_satirinda_ayrik_token_degerleri_maskelenir() {
        let java = PathBuf::from("java");
        let args = lines(&[
            "--username",
            "Steve",
            "--accessToken",
            "gizli-token",
            "--clientToken",
            "gizli-client",
        ]);

        let masked = mask_command(&java, &args);

        assert!(!masked.contains("gizli-token"), "{masked}");
        assert!(!masked.contains("gizli-client"), "{masked}");
        assert!(masked.contains("--accessToken ***"), "{masked}");
        assert!(masked.contains("--username Steve"), "{masked}");
    }

    #[test]
    fn bitisik_access_token_formati_da_maskelenir() {
        let java = PathBuf::from("java");
        let args = lines(&[
            "--accessToken=abc123",
            "--clientToken=def456",
            "--session=token:xyz",
            "--versionName=1.21.4",
        ]);

        let masked = mask_command(&java, &args);

        assert!(masked.contains("--accessToken=***"), "{masked}");
        assert!(masked.contains("--clientToken=***"), "{masked}");
        assert!(masked.contains("--session=***"), "{masked}");
        // Hassas olmayan argümanlar korunur.
        assert!(masked.contains("--versionName=1.21.4"), "{masked}");
        assert!(!masked.contains("abc123"), "{masked}");
        assert!(!masked.contains("def456"), "{masked}");
        assert!(!masked.contains("xyz"), "{masked}");
    }

    #[test]
    fn oom_logu_tespit_ediliyor() {
        let tail = lines(&[
            "[stderr] Exception in thread \"main\" java.lang.OutOfMemoryError: Java heap space",
        ]);

        let analysis = analyze_exit(Some(1), None, &tail, 120_000);

        assert!(analysis.is_crash);
        assert_eq!(analysis.code, "oom");
        assert!(analysis.title.contains("Bellek"));
        assert!(analysis.suggestions.iter().any(|s| s.contains("RAM")));
    }

    #[test]
    fn sigkill_oom_katili_olarak_yorumlaniyor() {
        // Linux'ta 128 + 9 = 137 ya da doğrudan sinyal 9
        let by_code = analyze_exit(Some(137), None, &[], 60_000);
        assert!(by_code.is_crash);
        assert_eq!(by_code.code, "sigkill");
        assert!(by_code.title.contains("SIGKILL"));

        let by_signal = analyze_exit(None, Some(9), &[], 60_000);
        assert!(by_signal.is_crash);
        assert_eq!(by_signal.code, "sigkill");
        assert!(by_signal.title.contains("SIGKILL"));
    }

    #[test]
    fn java_surumu_uyumsuzlugu_tespit_ediliyor() {
        let tail = lines(&[
            "[stderr] java.lang.UnsupportedClassVersionError: net/minecraft/client/main/Main has been compiled by a more recent version of the Java Runtime",
        ]);

        let analysis = analyze_exit(Some(1), None, &tail, 3_000);

        assert!(analysis.is_crash);
        assert_eq!(analysis.code, "java_version");
        assert!(analysis.title.contains("Java sürümü"));
        assert!(analysis.suggestions.iter().any(|s| s.contains("Java 21")));
    }

    #[test]
    fn eksik_kutuphane_tespit_ediliyor() {
        let tail = lines(&["[stderr] java.lang.NoClassDefFoundError: org/lwjgl/glfw/GLFW"]);

        let analysis = analyze_exit(Some(1), None, &tail, 4_000);

        assert!(analysis.is_crash);
        assert_eq!(analysis.code, "class_not_found");
        assert!(analysis.title.contains("Eksik kütüphane"));
    }

    #[test]
    fn mod_cakismasi_tespit_ediliyor() {
        let tail = lines(&[
            "[stderr] org.spongepowered.asm.mixin.transformer.MixinTransformerError: An unexpected critical error was encountered",
            "[stderr] Mod resolution failed: sodium requires version 0.5.x",
        ]);

        let analysis = analyze_exit(Some(1), None, &tail, 25_000);

        assert!(analysis.is_crash);
        assert_eq!(analysis.code, "mod_conflict");
        assert!(analysis.title.contains("Mod çakışması"));
    }

    #[test]
    fn grafik_hatasi_tespit_ediliyor() {
        let tail = lines(&[
            "[stderr] GLFW error 65542: WGL: The driver does not appear to support OpenGL",
        ]);

        let analysis = analyze_exit(Some(1), None, &tail, 18_000);

        assert!(analysis.is_crash);
        assert_eq!(analysis.code, "opengl");
        assert!(analysis.title.contains("Grafik"));
    }

    #[test]
    fn erisim_ihlali_negatif_kodla_tespit_ediliyor() {
        // Windows'ta 0xC0000005 i32 olarak -1073741819 gelir.
        let analysis = analyze_exit(Some(-1073741819), None, &[], 45_000);

        assert!(analysis.is_crash);
        assert_eq!(analysis.code, "access_violation");
        assert!(analysis.title.contains("Erişim ihlali"));
        assert!(analysis.title.contains("0xC0000005"));
    }

    #[test]
    fn yigin_tasmasi_tespit_ediliyor() {
        let analysis = analyze_exit(Some(-1073741571), None, &[], 45_000);
        assert!(analysis.is_crash);
        assert_eq!(analysis.code, "stack_overflow");
        assert!(analysis.title.contains("Yığın taşması"));
    }

    #[test]
    fn normal_cikis_cokme_sayilmiyor() {
        let analysis = analyze_exit(Some(0), None, &lines(&["[stdout] Oyun kapatıldı"]), 300_000);

        assert!(!analysis.is_crash);
        assert_eq!(analysis.severity, CrashSeverity::Info);
        assert_eq!(analysis.code, "normal");
        assert!(analysis.suggestions.is_empty());
    }

    #[test]
    fn bilinmeyen_cikis_kodu_genel_teşhis_uretiyor() {
        let analysis = analyze_exit(Some(1), None, &[], 5_000);

        assert!(analysis.is_crash);
        assert_eq!(analysis.code, "unknown");
        assert!(analysis.title.contains("beklenmedik"));
        assert!(analysis.detail.contains("1"));
        // Kısa süreli çıkışta başlangıç hatası önerisi eklenir.
        assert!(analysis
            .suggestions
            .iter()
            .any(|s| s.contains("15 saniyeden kısa")));
    }

    #[test]
    fn uzun_satirlar_kirpiliyor() {
        let long = "a".repeat(MAX_LINE_CHARS + 100);
        let truncated = truncate_line(&long);

        assert!(truncated.ends_with("(kırpıldı)"));
        assert!(truncated.chars().count() < long.chars().count());
    }

    fn account(
        account_type: crate::models::AccountType,
        access_token: Option<&str>,
    ) -> crate::models::Account {
        crate::models::Account {
            id: "id".to_string(),
            username: "Steve".to_string(),
            uuid: "069a79f4-44e9-4726-a5be-fca90e38aaf5".to_string(),
            account_type,
            access_token: access_token.map(str::to_string),
            skin_url: None,
            created_at: chrono::Utc::now().to_rfc3339(),
            expires_at: None,
            token_storage: None,
        }
    }

    #[test]
    fn cevrimdisi_baslatma_kimligi_legacy_ve_sifir_token() {
        use crate::models::AccountType;

        let identity = launch_identity_for(&account(AccountType::Offline, None))
            .expect("çevrimdışı kimlik kurulamadı");

        assert_eq!(identity.user_type, "legacy");
        assert_eq!(identity.access_token, "0");
        assert_eq!(identity.username, "Steve");
        // UUID tiresiz verilir (Minecraft `--uuid` beklentisi).
        assert_eq!(identity.uuid, "069a79f444e94726a5befca90e38aaf5");
    }

    #[test]
    fn microsoft_baslatma_kimligi_msa_ve_gecerli_token() {
        use crate::models::AccountType;

        let identity = launch_identity_for(&account(AccountType::Microsoft, Some("mc-token-abc")))
            .expect("Microsoft kimliği kurulamadı");

        assert_eq!(identity.user_type, "msa");
        assert_eq!(identity.access_token, "mc-token-abc");
    }

    #[test]
    fn microsoft_tokeni_yoksa_turkce_hata_doner() {
        use crate::models::AccountType;

        // Token yok → hata (oyun `--accessToken 0` ile başlatılmaz).
        let missing = launch_identity_for(&account(AccountType::Microsoft, None));
        assert!(missing.is_err());
        assert!(missing.unwrap_err().to_string().contains("Oturumu yenile"));

        // Boş token da geçersiz sayılır.
        let empty = launch_identity_for(&account(AccountType::Microsoft, Some("   ")));
        assert!(empty.is_err());
    }

    /// `build_args`: `-Djava.library.path` ve `-Dorg.lwjgl.librarypath` tam olarak
    /// bir kez eklenir, gerçekten var olan `natives/` klasörünü gösterir ve
    /// `version.json`'dan gelen çelişkili kopyaları geçersiz kılar (son söz bizim).
    #[tokio::test]
    async fn natives_argumanlari_gercek_ve_bos_olmayan_klasoru_gosterir() {
        let root =
            std::env::temp_dir().join(format!("mineforge-launch-test-{}", uuid::Uuid::new_v4()));
        let game_dir = root.join("game");
        std::fs::create_dir_all(&game_dir).expect("oyun dizini");

        let java_name = if cfg!(windows) { "java.exe" } else { "java" };
        let java_path = root.join(java_name);
        std::fs::write(&java_path, b"stub").expect("sahte java");

        let request = LaunchRequest {
            instance_dir: game_dir.to_string_lossy().to_string(),
            java_path: java_path.to_string_lossy().to_string(),
            main_class: "net.minecraft.client.main.Main".to_string(),
            classpath: vec!["/mc/versions/26.4.1/26.4.1.jar".to_string()],
            game_dir: game_dir.to_string_lossy().to_string(),
            assets_dir: Some("/mc/assets".to_string()),
            asset_index: Some("19".to_string()),
            version_id: "26.4.1".to_string(),
            username: "Steve".to_string(),
            uuid: "0".to_string(),
            access_token: "0".to_string(),
            user_type: "legacy".to_string(),
            memory_mb: 2048,
            min_memory_mb: None,
            extra_jvm_args: Some(vec![
                // `launch_plan` normalde ayıklar; yine de gelirse son söz bizdedir.
                "-Djava.library.path=/yanlis/yol/java".to_string(),
                "-Dorg.lwjgl.librarypath=/yanlis/yol".to_string(),
                "-Dorg.lwjgl.system.SharedLibraryExtractPath=/mc/natives/lwjgl".to_string(),
                "-Dsun.stdout.encoding=UTF-8".to_string(),
            ]),
            extra_game_args: None,
        };

        let (_, resolved_game_dir, args) =
            build_args(&request).await.expect("argümanlar üretilemedi");

        let natives_dir = resolved_game_dir.join("natives");
        let expected_library_path = format!("-Djava.library.path={}", natives_dir.display());
        let expected_lwjgl_path = format!("-Dorg.lwjgl.librarypath={}", natives_dir.display());

        // Son atama (HotSpot'ta son -D kazanır) bizim değerimiz olmalı; böylece
        // `extra_jvm_args` içinde çelişkili bir kopya gelse bile gerçek klasör kazanır.
        let last_library_path = args
            .iter()
            .rev()
            .find(|arg| arg.starts_with("-Djava.library.path="))
            .expect("java.library.path yok");
        assert_eq!(last_library_path, &expected_library_path);

        let last_lwjgl_path = args
            .iter()
            .rev()
            .find(|arg| arg.starts_with("-Dorg.lwjgl.librarypath="))
            .expect("org.lwjgl.librarypath yok");
        assert_eq!(last_lwjgl_path, &expected_lwjgl_path);

        // Bizim eklediğimiz değerler her zaman en sonda ve yalnızca bir kez
        // (extra args'taki kopyalar onlardan önce gelir).
        let our_library_path_index = args
            .iter()
            .rposition(|arg| arg == &expected_library_path)
            .expect("java.library.path eklenmemiş");
        assert_eq!(
            args.iter()
                .filter(|arg| *arg == &expected_library_path)
                .count(),
            1,
            "java.library.path bir kez eklenmeli"
        );
        assert!(our_library_path_index > 0);

        // Klasör gerçekten var (yanlış/sanal yol değil).
        assert!(natives_dir.is_dir(), "natives klasörü oluşturulmalı");

        // Çalışma klasörü ve diğer JVM argümanları korunur.
        assert!(args
            .iter()
            .any(|arg| arg == "-Dorg.lwjgl.system.SharedLibraryExtractPath=/mc/natives/lwjgl"));
        assert!(args.iter().any(|arg| arg == "-Dsun.stdout.encoding=UTF-8"));

        let _ = std::fs::remove_dir_all(&root);
    }
}

/* ------------------------ Profilden oyun başlatma ------------------------- */

/// Hesap türüne göre başlatma kimliğini kurar.
///
/// - **Çevrimdışı:** `userType = "legacy"`, erişim token'ı `"0"`.
/// - **Microsoft:** `userType = "msa"` ve **geçerli** bir erişim token'ı şarttır
///   (çağıran taraf öncesinde `auth::read_valid_account` ile gerekirse yenileme
///   yapmış olmalıdır). Token yoksa boş/`0` token ile başlatmak yerine Türkçe
///   hata döner.
pub(crate) fn launch_identity_for(
    account: &crate::models::Account,
) -> AppResult<crate::launch_plan::LaunchIdentity> {
    use crate::launch_plan::LaunchIdentity;
    use crate::models::AccountType;

    let access_token = match account.account_type {
        AccountType::Microsoft => account
            .access_token
            .clone()
            .filter(|token| !token.trim().is_empty())
            .ok_or_else(|| {
                AppError::Config(
                    "Microsoft oturumunun erişim token'ı yok ya da süresi dolmuş. \
                     Oturum panelinden 'Oturumu yenile' veya yeniden giriş yapın."
                        .to_string(),
                )
            })?,
        AccountType::Offline => "0".to_string(),
    };

    Ok(LaunchIdentity {
        username: account.username.clone(),
        uuid: account.uuid.replace('-', ""),
        access_token,
        user_type: match account.account_type {
            AccountType::Offline => "legacy".to_string(),
            AccountType::Microsoft => "msa".to_string(),
        },
        client_id: String::new(),
        xuid: String::new(),
    })
}

/// Profil için uygun Java yürütülebilir dosyasını seçer.
///
/// Öncelik: profilde tanımlı yol → gereken ana sürüme en yakın (>=) kurulum →
/// sistemdeki en yüksek sürüm. Uygun Java **hiç yoksa** kullanıcıyı hatayla
/// bırakmak yerine Adoptium'dan otomatik JRE indirir (`java::install_runtime`)
/// ve onun yolunu döndürür.
///
/// `pub(crate)`: Forge/NeoForge resmî yükleyicileri `java -jar` ile
/// çalıştırıldığı için `commands::loader` da kullanır.
pub(crate) async fn resolve_java(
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

/// Yükleyici profilini hazırlar.
///
/// `versions/<id>/<id>.json` yoksa (ör. `.mrpack` ile oluşturulmuş ama
/// yükleyicisi henüz kurulmamış profil) `loader::install_loader_inner` ile
/// **otomatik kurar**; bu sırada `loader://progress` event'leriyle Türkçe
/// ilerleme yayınlanır.
async fn ensure_loader_profile(
    app: &tauri::AppHandle,
    state: &tauri::State<'_, crate::AppState>,
    instance: &crate::models::Instance,
) -> AppResult<(String, crate::models::VersionDetail)> {
    use crate::commands::installer::install_root;
    use crate::commands::loader;

    let loader_version = instance
        .loader_version
        .clone()
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| {
            AppError::Config(format!(
                "Bu profilde yükleyici sürümü tanımlı değil ({}). \
                 Kütüphane → Sürüm ekle bölümünden yükleyiciyi kurun.",
                instance.name
            ))
        })?;

    let root = install_root(app)?;

    // 1) Profil kimliği: kayıtlı → standart türetim → `versions/` taraması.
    let mut profile_id = instance.loader_version_id.clone();

    if let Some(id) = profile_id.clone() {
        let path = loader::loader_profile_path(&root, &id);

        if !tokio::fs::try_exists(&path).await.unwrap_or(false) {
            profile_id = None;
        }
    }

    if profile_id.is_none() {
        let candidate =
            loader::loader_profile_id(&instance.mc_version, instance.loader, &loader_version);
        let candidate_path = loader::loader_profile_path(&root, &candidate);

        if tokio::fs::try_exists(&candidate_path)
            .await
            .unwrap_or(false)
        {
            profile_id = Some(candidate);
        } else if let Some(found) = loader::scan_loader_profile(
            &root.join("versions"),
            &instance.mc_version,
            instance.loader,
        )
        .await
        {
            profile_id = Some(found);
        }
    }

    // 2) Profil dosyası yoksa otomatik kurulum (loader://progress yayınlanır).
    let profile_id = match profile_id {
        Some(id) => id,
        None => {
            let result = loader::install_loader_inner(
                app,
                state,
                &instance.mc_version,
                instance.loader,
                &loader_version,
                Some(&instance.id),
            )
            .await?;

            result.loader_version_id
        }
    };

    // 3) Profil içeriğini oku.
    let profile = loader::read_loader_profile(app, &profile_id)
        .await?
        .ok_or_else(|| {
            AppError::NotFound(format!(
                "Yükleyici profili okunamadı: {profile_id}. \
                 Kütüphane → Sürüm ekle bölümünden yükleyiciyi yeniden kurun."
            ))
        })?;

    Ok((profile_id, profile))
}

/// Başlatma öncesi `natives/` klasörünü doğrular ve gerekirse onarır.
///
/// `natives/` kökünde `lwjgl.dll` (veya herhangi bir native ikili) yoksa —
/// ör. eski sürüm kurulumundan kalan iç içe çıkarım (`natives/windows/x64/...`),
/// ya da silinmiş dosyalar — platforma uygun `natives-*` jar'larından
/// `installer::extract_natives_to_dir` ile **otomatik** çıkarılır. Sonuç
/// `launch://output` ile konsola Türkçe satır olarak yazılır.
async fn ensure_natives_ready(
    app: &tauri::AppHandle,
    instance_id: &str,
    plan: &crate::launch_plan::LaunchPlan,
    libraries: &[crate::models::version_detail::Library],
    libraries_dir: &Path,
    natives_dir: &Path,
) -> AppResult<()> {
    use crate::commands::installer;
    use crate::launch_plan::RuleContext;

    if installer::natives_ready(natives_dir).await {
        return Ok(());
    }

    let jars =
        installer::native_archive_list(plan, libraries, libraries_dir, &RuleContext::current());

    // Natives jar'ı olmayan çok eski/özel sürümlerde yapılacak bir şey yok.
    if jars.is_empty() {
        return Ok(());
    }

    let extracted = installer::extract_natives_to_dir(jars, natives_dir.to_path_buf()).await?;

    use tauri::Emitter;

    let _ = app.emit(
        LAUNCH_OUTPUT_EVENT,
        LaunchOutputLine {
            instance_id: instance_id.to_string(),
            stream: LaunchStream::Stdout,
            line: format!(
                "Natives dosyaları eksikti, platforma uygun jar'lardan otomatik çıkarıldı ({extracted} dosya)."
            ),
            timestamp: chrono::Utc::now().to_rfc3339(),
        },
    );

    Ok(())
}

/// Profili kurulu sürümüyle birlikte başlatır.
///
/// Akış: profil → sürüm detayı (önbellek) → yükleyici profili (gerekirse
/// otomatik kurulur) → `LaunchPlan` (`inheritsFrom` zinciri birleştirilir) →
/// Java seçimi → `LaunchRequest` → süreç. Başarılıysa `lastPlayedAt` güncellenir.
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
        build_launch_plan, build_launch_plan_with_inheritance, LaunchIdentity, LaunchPaths,
        LaunchRequestParams, RuleContext,
    };
    use crate::models::LoaderKind;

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

    let rule_ctx = RuleContext::current();

    // Natives çıkarma kuralları için kütüphane listesi (temel + yükleyici profili).
    let mut extract_libraries: Vec<crate::models::version_detail::Library> =
        detail.libraries.clone();

    let plan = if instance.loader == LoaderKind::Vanilla {
        build_launch_plan(&detail, &rule_ctx, &paths, &LaunchIdentity::default())?
    } else {
        // 1) Yükleyici profili hazır (yoksa `loader://progress` ile kurulur).
        let (profile_id, profile) = ensure_loader_profile(&app, &state, &instance).await?;

        extract_libraries.extend(profile.libraries.iter().cloned());

        // 2) `inheritsFrom` zinciri birleştirilerek plan üretilir.
        let build_plan = |profile: &crate::models::VersionDetail| {
            build_launch_plan_with_inheritance(
                &[profile.clone(), detail.clone()],
                &profile_id,
                &rule_ctx,
                &paths,
                &LaunchIdentity::default(),
            )
        };

        let mut plan = build_plan(&profile)?;

        // 3) Yükleyici kütüphaneleri diskte mi?
        let mut missing: Vec<String> = Vec::new();

        for library in plan.libraries.iter() {
            let file = libraries_dir.join(&library.relative_path);

            if !tokio::fs::try_exists(&file).await.unwrap_or(false) {
                missing.push(library.name.clone());
            }
        }

        if !missing.is_empty() {
            let loader_version = instance.loader_version.clone().unwrap_or_default();

            if matches!(instance.loader, LoaderKind::Fabric | LoaderKind::Quilt) {
                // Fabric/Quilt: profil zaten var → kütüphaneler yeniden indirilir.
                crate::commands::loader::install_loader_inner(
                    &app,
                    &state,
                    &instance.mc_version,
                    instance.loader,
                    &loader_version,
                    Some(&instance.id),
                )
                .await?;

                let repaired = crate::commands::loader::read_loader_profile(&app, &profile_id)
                    .await?
                    .ok_or_else(|| {
                        AppError::NotFound(format!("Yükleyici profili okunamadı: {profile_id}."))
                    })?;

                plan = build_plan(&repaired)?;
            } else {
                let shown: Vec<String> = missing.iter().take(3).cloned().collect();

                return Err(AppError::NotFound(format!(
                    "Yükleyici kütüphaneleri eksik ({} dosya: {}{}). \
                     Kütüphane → Sürüm ekle bölümünden {} yükleyicisini yeniden kurun.",
                    missing.len(),
                    shown.join(", "),
                    if missing.len() > shown.len() {
                        ", ..."
                    } else {
                        ""
                    },
                    crate::commands::loader::loader_label(instance.loader)
                )));
            }
        }

        plan
    };

    // 4) Natives: `natives/` kökünde `lwjgl.dll` (veya *.dll) yoksa
    //    platforma uygun `natives-*` jar'larından otomatik çıkar.
    ensure_natives_ready(
        &app,
        &instance.id,
        &plan,
        &extract_libraries,
        &libraries_dir,
        &natives_dir,
    )
    .await?;

    let java_path = resolve_java(
        &app,
        &state.http,
        instance.java_path.as_deref(),
        plan.java_major_version,
    )
    .await?;

    let account = crate::commands::auth::read_valid_account(&app, &state.http)
        .await
        .ok_or_else(|| {
            AppError::Config("Giriş yapılmamış. Kütüphane sayfasından giriş yapın.".to_string())
        })?;

    let identity = launch_identity_for(&account)?;

    let request = plan.to_launch_request(&LaunchRequestParams {
        java_path,
        instance_dir: game_dir.to_string_lossy().to_string(),
        game_dir: game_dir.to_string_lossy().to_string(),
        memory_mb: instance.memory_mb,
        min_memory_mb: instance.min_memory_mb,
        identity,
    });

    // Çıktı akışı: `launch://output` + `launch://exit` (arka planda).
    let result = spawn_streaming(&app, &instance.id, &request).await?;

    let _ = touch_last_played(&app, &instance.id).await;

    Ok(result)
}
