//! Java çalışma zamanı tespiti.
//!
//! Taranan yerler: `JAVA_HOME`, `PATH`, yaygın JDK kurulum dizinleri ve
//! `.minecraft/runtime` (Mojang'ın kendi indirdiği JRE'ler).
//!
//! Her aday `java -XshowSettings:properties -version` ile asenkron olarak
//! sorgulanır (6 sn timeout) — ana thread asla bloke edilmez.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use tokio::process::Command;

use crate::error::AppResult;
use crate::models::JavaInstallation;

const PROBE_TIMEOUT: Duration = Duration::from_secs(6);
/// `.minecraft/runtime` altında en fazla kaç klasör derinliği taranır.
const RUNTIME_MAX_DEPTH: usize = 5;

fn java_executable_name() -> &'static str {
    if cfg!(windows) {
        "java.exe"
    } else {
        "java"
    }
}

fn javaw_executable_name() -> &'static str {
    if cfg!(windows) {
        "javaw.exe"
    } else {
        "java"
    }
}

/// Dizinde `bin/java(.exe)` var mı? Varsa yolunu ekler.
async fn push_if_jdk(root: &Path, out: &mut Vec<PathBuf>) {
    let candidate = root.join("bin").join(java_executable_name());
    if tokio::fs::try_exists(&candidate).await.unwrap_or(false) {
        out.push(candidate);
    }
}

/// Alt klasörleri (JDK kurulumları gibi) tek seviye tarar.
async fn push_children_jdks(root: &Path, out: &mut Vec<PathBuf>) {
    let Ok(mut entries) = tokio::fs::read_dir(root).await else {
        return;
    };

    while let Ok(Some(entry)) = entries.next_entry().await {
        let path = entry.path();
        if path.is_dir() {
            push_if_jdk(&path, out).await;
        }
    }
}

/// Mojang runtime dizini gibi iç içe yapıları sınırlı derinlikte tarar.
async fn walk_for_java(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth == 0 {
        return;
    }

    let Ok(mut entries) = tokio::fs::read_dir(dir).await else {
        return;
    };

    while let Ok(Some(entry)) = entries.next_entry().await {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }

        let candidate = path.join(java_executable_name());
        if tokio::fs::try_exists(&candidate).await.unwrap_or(false) {
            out.push(candidate);
        }

        Box::pin(walk_for_java(&path, depth - 1, out)).await;
    }
}

async fn collect_candidates() -> Vec<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();

    // 1) JAVA_HOME
    if let Ok(java_home) = std::env::var("JAVA_HOME") {
        if !java_home.trim().is_empty() {
            push_if_jdk(Path::new(&java_home), &mut candidates).await;
        }
    }

    // 2) PATH üzerindeki java
    if let Ok(path_var) = std::env::var("PATH") {
        for entry in std::env::split_paths(&path_var) {
            let candidate = entry.join(java_executable_name());
            if tokio::fs::try_exists(&candidate).await.unwrap_or(false) {
                candidates.push(candidate);
            }
        }
    }

    // 3) Yaygın kurulum kökleri
    let mut roots: Vec<PathBuf> = Vec::new();

    if cfg!(windows) {
        for base in [
            r"C:\Program Files\Java",
            r"C:\Program Files\Eclipse Adoptium",
            r"C:\Program Files\Microsoft",
            r"C:\Program Files\Zulu",
            r"C:\Program Files\BellSoft",
            r"C:\Program Files\Amazon Corretto",
            r"C:\Program Files\Semeru",
            r"C:\Program Files (x86)\Java",
        ] {
            roots.push(PathBuf::from(base));
        }

        if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
            roots.push(
                Path::new(&local_app_data)
                    .join("Programs")
                    .join("Eclipse Adoptium"),
            );
        }
    } else {
        roots.push(PathBuf::from("/usr/lib/jvm"));
        roots.push(PathBuf::from("/Library/Java/JavaVirtualMachines"));
    }

    for root in &roots {
        push_if_jdk(root, &mut candidates).await;
        push_children_jdks(root, &mut candidates).await;
    }

    // 4) Mojang'ın indirdiği JRE'ler: .minecraft/runtime
    if let Some(data_dir) = dirs::data_dir() {
        let runtime_dir = data_dir.join(".minecraft").join("runtime");
        walk_for_java(&runtime_dir, RUNTIME_MAX_DEPTH, &mut candidates).await;
    }

    candidates
}

fn parse_major(version: &str) -> u32 {
    if version.starts_with("1.") {
        // "1.8.0_402" → 8
        version
            .split('.')
            .nth(1)
            .and_then(|part| part.parse::<u32>().ok())
            .unwrap_or(0)
    } else {
        // "21.0.5" → 21
        version
            .split(['.', '-', '+'])
            .next()
            .and_then(|part| part.parse::<u32>().ok())
            .unwrap_or(0)
    }
}

fn extract_property<'a>(output: &'a str, key: &str) -> Option<&'a str> {
    output.lines().find_map(|line| {
        let line = line.trim();
        let rest = line.strip_prefix(key)?;
        let value = rest.trim_start().strip_prefix('=')?.trim();
        if value.is_empty() {
            None
        } else {
            Some(value)
        }
    })
}

/// `java -XshowSettings:properties -version` çıktısını ayrıştırır.
async fn probe_java(path: &Path) -> Option<JavaInstallation> {
    let probe = async {
        let mut command = Command::new(path);
        command
            .arg("-XshowSettings:properties")
            .arg("-version")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        // GUI uygulamasında konsol penceresi açılmasın.
        #[cfg(windows)]
        {
            command.creation_flags(0x0800_0000);
        }

        command.output().await.ok()
    };

    let output = tokio::time::timeout(PROBE_TIMEOUT, probe).await.ok()??;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let combined = format!("{stdout}\n{stderr}");

    let version_string = extract_property(&combined, "java.version")
        .or_else(|| {
            // "-version" çıktısı: openjdk version "21.0.5" 2024-10-15
            combined.lines().find_map(|line| {
                let line = line.trim();
                if !line.contains("version") {
                    return None;
                }
                let start = line.find('"')? + 1;
                let end = line[start..].find('"')? + start;
                Some(&line[start..end])
            })
        })?
        .to_string();

    let version_major = parse_major(&version_string);

    let vendor = extract_property(&combined, "java.vendor")
        .unwrap_or("Bilinmiyor")
        .to_string();

    let arch = extract_property(&combined, "os.arch").unwrap_or("");
    let is64_bit = arch.contains("64") || arch.contains("aarch64");

    // Oyun başlatmada konsol penceresi olmaması için javaw.exe tercih edilir.
    let launch_path = match path.parent() {
        Some(dir) => {
            let javaw = dir.join(javaw_executable_name());
            if tokio::fs::try_exists(&javaw).await.unwrap_or(false) {
                javaw
            } else {
                path.to_path_buf()
            }
        }
        None => path.to_path_buf(),
    };

    Some(JavaInstallation {
        path: launch_path.to_string_lossy().to_string(),
        version_major,
        version_string,
        vendor,
        is64_bit,
    })
}

/// Sistemdeki tüm Java kurulumlarını (sürüme göre azalan) döndürür.
#[tauri::command]
pub async fn java_detect_installations() -> AppResult<Vec<JavaInstallation>> {
    Ok(detect_installations().await)
}

/// Komut dışından da kullanılabilen tarama (oyun başlatma Java seçimi için).
pub async fn detect_installations() -> Vec<JavaInstallation> {
    let candidates = collect_candidates().await;

    let mut seen: HashSet<String> = HashSet::new();
    let mut installations: Vec<JavaInstallation> = Vec::new();

    for candidate in candidates {
        // Symlink/tekrarları ayıkla
        let canonical = tokio::fs::canonicalize(&candidate)
            .await
            .unwrap_or_else(|_| candidate.clone());

        let key = canonical.to_string_lossy().to_lowercase();
        if !seen.insert(key) {
            continue;
        }

        if let Some(java) = probe_java(&canonical).await {
            if java.version_major > 0 {
                installations.push(java);
            }
        }
    }

    installations.sort_by(|a, b| {
        b.version_major
            .cmp(&a.version_major)
            .then_with(|| a.path.cmp(&b.path))
    });
    installations.dedup_by(|a, b| a.version_major == b.version_major && a.path == b.path);

    installations
}
