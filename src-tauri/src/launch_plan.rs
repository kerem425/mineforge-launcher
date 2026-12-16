//! Sürüm detayından **başlatma planı** üretimi.
//!
//! Bu modül `version.json` verisini alır ve şunları üretir:
//! - platforma göre filtrelenmiş **kütüphane** listesi,
//! - **classpath** (mutlak yollar),
//! - değişkenleri (`${auth_player_name}`, `${natives_directory}` ...) çözülmüş
//!   **JVM** ve **oyun** argümanları.
//!
//! Üretilen plan `crate::models::LaunchRequest`'e dönüştürülebilir; böylece
//! `commands::launcher` ile birebir uyumludur (Faz 2'de doğrudan kullanılacak).

use std::collections::HashMap;
use std::path::PathBuf;

use serde::Serialize;

use crate::error::{AppError, AppResult};
use crate::models::version_detail::{
    ArgumentEntry, ArgumentValue, Library, Rule, RuleAction, VersionDetail,
};
use crate::models::LaunchRequest;

/// Classpath ayırıcısı (Windows `;`, diğerleri `:`).
pub fn classpath_separator() -> &'static str {
    if cfg!(windows) {
        ";"
    } else {
        ":"
    }
}

/* ------------------------------- Kural motoru ---------------------------- */

/// Kural değerlendirmesinde kullanılan ortam bilgisi.
#[derive(Debug, Clone, Default)]
pub struct RuleContext {
    /// `windows` | `linux` | `osx`
    pub os_name: String,
    /// `x86` | `x86_64` | `arm64`
    pub arch: String,
    /// İşletim sistemi sürümü (bilinmiyorsa `None`).
    pub os_version: Option<String>,
    /// Açık oyun özellikleri: `has_custom_resolution`, `is_demo_user` ...
    pub features: HashMap<String, bool>,
}

impl RuleContext {
    /// Çalışan platforma göre bağlam üretir.
    pub fn current() -> Self {
        let os_name = match std::env::consts::OS {
            "macos" => "osx",
            other => other,
        };

        let arch = match std::env::consts::ARCH {
            "x86" => "x86",
            "x86_64" => "x86_64",
            "aarch64" => "arm64",
            other => other,
        };

        Self {
            os_name: os_name.to_string(),
            arch: arch.to_string(),
            os_version: None,
            features: HashMap::new(),
        }
    }

    /// Test ve "başka platform için plan üret" senaryoları için.
    pub fn new(os_name: &str, arch: &str) -> Self {
        Self {
            os_name: os_name.to_string(),
            arch: arch.to_string(),
            os_version: None,
            features: HashMap::new(),
        }
    }

    /// Özellik ekleyerek bağlamı günceller (builder deseni).
    pub fn with_feature(mut self, key: &str, value: bool) -> Self {
        self.features.insert(key.to_string(), value);
        self
    }
}

/// Tek bir kuralın bu ortamla eşleşip eşleşmediğini söyler.
fn rule_matches(rule: &Rule, ctx: &RuleContext) -> bool {
    if let Some(os) = rule.os.as_ref() {
        if let Some(name) = os.name.as_deref() {
            if !name.eq_ignore_ascii_case(&ctx.os_name) {
                return false;
            }
        }

        if let Some(arch) = os.arch.as_deref() {
            // Mojang 32-bit için `x86`, 64-bit için `x86_64`/`arm64` kullanır.
            if !arch.eq_ignore_ascii_case(&ctx.arch) {
                return false;
            }
        }

        // `os.version` bir regex'tir. `.clinerules` gereği yeni crate eklemeden
        // tam regex desteği verilemediği için işletim sistemi sürümü bilinmiyorsa
        // bu kısıt yok sayılır (kural eşleşmiş sayılır).
        if let Some(required) = os.version.as_deref() {
            if let Some(actual) = ctx.os_version.as_deref() {
                if !actual.contains(required) {
                    return false;
                }
            }
        }
    }

    if let Some(features) = rule.features.as_ref() {
        for (key, expected) in features {
            let actual = ctx.features.get(key).copied().unwrap_or(false);
            if actual != *expected {
                return false;
            }
        }
    }

    true
}

/// Kural dizisini değerlendirir: kitaplık/argüman bu ortamda geçerli mi?
///
/// Mojang algoritması:
/// - Kural yoksa → **izinli**.
/// - Kural varsa varsayılan **yasak**; eşleşen son kuralın `action` değeri geçerli olur.
pub fn evaluate_rules(rules: &[Rule], ctx: &RuleContext) -> bool {
    if rules.is_empty() {
        return true;
    }

    let mut allowed = false;

    for rule in rules {
        if rule_matches(rule, ctx) {
            allowed = matches!(rule.action, RuleAction::Allow);
        }
    }

    allowed
}

/* ---------------------------- Değişken ikamesi --------------------------- */

/// `${değişken}` yer tutucularını `vars` içindeki değerlerle değiştirir.
///
/// Bilinmeyen değişkenler **olduğu gibi bırakılır** (teşhis için `warnings`
/// listesine eklenir); böylece sessiz bozulma yerine görünür bir uyarı olur.
fn substitute(input: &str, vars: &HashMap<String, String>, warnings: &mut Vec<String>) -> String {
    let mut output = String::with_capacity(input.len());
    let mut rest = input;

    while let Some(start) = rest.find("${") {
        let Some(close_offset) = rest[start..].find('}') else {
            break;
        };

        let end = start + close_offset;
        output.push_str(&rest[..start]);

        let key = &rest[start + 2..end];

        match vars.get(key) {
            Some(value) => output.push_str(value),
            None => {
                let placeholder = &rest[start..=end];
                output.push_str(placeholder);

                let note = format!("Çözülemeyen değişken: {placeholder}");
                if !warnings.contains(&note) {
                    warnings.push(note);
                }
            }
        }

        rest = &rest[end + 1..];
    }

    output.push_str(rest);
    output
}

/// Argüman girdilerini kurallara göre çözüp düz metin listesine çevirir.
fn resolve_argument_entries(
    entries: &[ArgumentEntry],
    ctx: &RuleContext,
    vars: &HashMap<String, String>,
    warnings: &mut Vec<String>,
) -> Vec<String> {
    let mut resolved: Vec<String> = Vec::new();

    for entry in entries {
        match entry {
            ArgumentEntry::Plain(value) => {
                let expanded = value
                    .split_whitespace()
                    .map(|part| substitute(part, vars, warnings))
                    .collect::<Vec<String>>();
                resolved.extend(expanded);
            }
            ArgumentEntry::Conditional(conditional) => {
                if !evaluate_rules(&conditional.rules, ctx) {
                    continue;
                }

                resolved.extend(expand_value(&conditional.value, vars, warnings));
            }
        }
    }

    resolved
}

/// Argüman değerini dizi olarak genişletir (boş değerler atılır).
fn expand_value(
    value: &ArgumentValue,
    vars: &HashMap<String, String>,
    warnings: &mut Vec<String>,
) -> Vec<String> {
    value
        .as_slice()
        .into_iter()
        .filter(|item| !item.is_empty())
        .map(|item| substitute(item, vars, warnings))
        .collect()
}

/* ---------------------------- Kütüphane çözümü --------------------------- */

/// Çözümlenmiş tek bir kütüphane dosyası.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedLibrary {
    /// Maven koordinatı.
    pub name: String,
    /// `libraries` dizinine göre göreli yol.
    pub relative_path: String,
    pub url: String,
    pub sha1: String,
    pub size: u64,
    /// `true` ise classpath'e eklenmez; `natives` dizinine çıkarılır.
    pub is_native: bool,
}

/// Başlatma planı üretiminde kullanılan dizinler.
#[derive(Debug, Clone)]
pub struct LaunchPaths {
    pub libraries_dir: PathBuf,
    pub natives_dir: PathBuf,
    pub assets_dir: PathBuf,
    pub game_dir: PathBuf,
    /// Client jar (`versions/<id>/<id>.jar`); yoksa classpath'e eklenmez.
    pub client_jar: Option<PathBuf>,
}

impl LaunchPaths {
    pub fn new(
        libraries_dir: impl Into<PathBuf>,
        natives_dir: impl Into<PathBuf>,
        assets_dir: impl Into<PathBuf>,
        game_dir: impl Into<PathBuf>,
    ) -> Self {
        Self {
            libraries_dir: libraries_dir.into(),
            natives_dir: natives_dir.into(),
            assets_dir: assets_dir.into(),
            game_dir: game_dir.into(),
            client_jar: None,
        }
    }

    pub fn with_client_jar(mut self, client_jar: impl Into<PathBuf>) -> Self {
        self.client_jar = Some(client_jar.into());
        self
    }
}

/// Hesap kimliği: değişken ikamesinde kullanılır.
///
/// Boş alanlar yer tutucunun **boş metinle** değişmesine yol açar; çevrimdışı
/// oturumlarda `client_id`/`xuid` boş kalır ve ilgili argümanlar plan dışında
/// tutulur (bkz. `strip_launcher_managed_args`).
#[derive(Debug, Clone, Default)]
pub struct LaunchIdentity {
    pub username: String,
    pub uuid: String,
    pub access_token: String,
    pub user_type: String,
    pub client_id: String,
    pub xuid: String,
}

/// Üretilen başlatma planı.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchPlan {
    pub version_id: String,
    pub main_class: String,
    /// Mutlak yollar (sıra Mojang ile aynı; client jar en sonda).
    pub classpath: Vec<String>,
    /// Değişkenleri çözülmüş JVM argümanları (`-cp` hariç).
    pub jvm_args: Vec<String>,
    /// Çözülmüş oyun argümanları (launcher'ın eklediği kimlik argümanları hariç).
    pub game_args: Vec<String>,
    pub libraries: Vec<ResolvedLibrary>,
    pub natives: Vec<ResolvedLibrary>,
    pub asset_index: Option<String>,
    pub assets_dir: String,
    pub java_major_version: Option<u32>,
    /// Çözülemeyen değişkenler / atlanan dosyalar.
    pub warnings: Vec<String>,
}

/// Maven adından göreli dosya yolu üretir: `g:a:v` → `g/a/v/a-v.jar`
fn maven_to_path(name: &str) -> String {
    let parts: Vec<&str> = name.split(':').collect();
    if parts.len() < 3 {
        return name.replace(':', "/");
    }

    let (group, artifact, version) = (parts[0], parts[1], parts[2]);
    let classifier = parts.get(3).copied();

    let file_name = match classifier {
        Some(classifier) => format!("{artifact}-{version}-{classifier}.jar"),
        None => format!("{artifact}-{version}.jar"),
    };

    format!(
        "{}/{}/{}/{}",
        group.replace('.', "/"),
        artifact,
        version,
        file_name
    )
}

/// Maven adında `natives-*` sınıflandırıcısı var mı? (1.19+ modern biçim)
fn is_native_classifier_name(name: &str) -> bool {
    name.split(':')
        .nth(3)
        .map(|classifier| classifier.contains("natives"))
        .unwrap_or(false)
}

/// Platforma göre `natives` sınıflandırıcısını üretir (örn. `natives-windows-64`).
fn native_classifier(library: &Library, ctx: &RuleContext) -> Option<String> {
    let template = library.natives.as_ref()?.get(&ctx.os_name)?;
    let bits = if ctx.arch.contains("64") { "64" } else { "32" };

    Some(template.replace("${arch}", bits))
}

/// Kütüphaneleri kurallara göre ayırır: classpath jarları ve natives.
fn resolve_libraries(
    detail: &VersionDetail,
    ctx: &RuleContext,
    warnings: &mut Vec<String>,
) -> (Vec<ResolvedLibrary>, Vec<ResolvedLibrary>) {
    let mut classpath_libraries: Vec<ResolvedLibrary> = Vec::new();
    let mut natives: Vec<ResolvedLibrary> = Vec::new();

    for library in &detail.libraries {
        if !evaluate_rules(&library.rules, ctx) {
            continue;
        }

        // 1.19+ biçimi: `natives` eşlemesi yok, sınıflandırıcı maven adında.
        let is_modern_native =
            library.natives.is_none() && is_native_classifier_name(&library.name);

        // Artefakt: normal kütüphane ise classpath'e, native ise natives listesine.
        if let Some(artifact) = library.downloads.artifact.as_ref() {
            let resolved = ResolvedLibrary {
                name: library.name.clone(),
                relative_path: artifact
                    .path
                    .clone()
                    .unwrap_or_else(|| maven_to_path(&library.name)),
                url: artifact.url.clone(),
                sha1: artifact.sha1.clone(),
                size: artifact.size,
                is_native: is_modern_native,
            };

            if resolved.is_native {
                natives.push(resolved);
            } else {
                classpath_libraries.push(resolved);
            }
        }

        // Eski biçim: `natives` eşlemesi ile platforma özel jar (`classifiers`).
        // Artefaktın kendisi yukarıda classpath'e eklendi; natives ayrıca çıkarılır.
        if library.natives.is_some() {
            let Some(classifier) = native_classifier(library, ctx) else {
                continue;
            };

            let info = library
                .downloads
                .classifiers
                .as_ref()
                .and_then(|classifiers| classifiers.get(&classifier));

            match info {
                Some(info) => natives.push(ResolvedLibrary {
                    name: library.name.clone(),
                    relative_path: info
                        .path
                        .clone()
                        .unwrap_or_else(|| maven_to_path(&library.name)),
                    url: info.url.clone(),
                    sha1: info.sha1.clone(),
                    size: info.size,
                    is_native: true,
                }),
                None => warnings.push(format!(
                    "Natives sınıflandırıcısı bulunamadı ({} → {}).",
                    library.name, classifier
                )),
            }
        }
    }

    (classpath_libraries, natives)
}

/* ------------------------------ Değişkenler ------------------------------ */

fn insert_var(vars: &mut HashMap<String, String>, key: &str, value: &str) {
    vars.insert(key.to_string(), value.to_string());
}

/// `version.json` argümanlarındaki yer tutucuların değerlerini üretir.
fn build_variables(
    detail: &VersionDetail,
    paths: &LaunchPaths,
    identity: &LaunchIdentity,
    classpath: &[String],
) -> HashMap<String, String> {
    let mut vars: HashMap<String, String> = HashMap::new();

    let asset_index = detail
        .asset_index
        .as_ref()
        .map(|index| index.id.clone())
        .or_else(|| detail.assets.clone())
        .unwrap_or_else(|| "legacy".to_string());

    let version_type = detail
        .version_type
        .as_ref()
        .map(|kind| kind.as_str().to_string())
        .unwrap_or_else(|| "release".to_string());

    insert_var(&mut vars, "auth_player_name", &identity.username);
    insert_var(&mut vars, "auth_uuid", &identity.uuid);
    insert_var(&mut vars, "auth_access_token", &identity.access_token);
    insert_var(
        &mut vars,
        "auth_session",
        &format!("token:{}", identity.access_token),
    );
    insert_var(&mut vars, "user_type", &identity.user_type);
    insert_var(&mut vars, "clientid", &identity.client_id);
    insert_var(&mut vars, "auth_xuid", &identity.xuid);

    insert_var(&mut vars, "version_name", &detail.id);
    insert_var(&mut vars, "version_type", &version_type);

    insert_var(
        &mut vars,
        "game_directory",
        &paths.game_dir.to_string_lossy(),
    );
    insert_var(
        &mut vars,
        "assets_root",
        &paths.assets_dir.to_string_lossy(),
    );
    insert_var(&mut vars, "assets_index_name", &asset_index);
    insert_var(
        &mut vars,
        "natives_directory",
        &paths.natives_dir.to_string_lossy(),
    );
    insert_var(
        &mut vars,
        "library_directory",
        &paths.libraries_dir.to_string_lossy(),
    );
    insert_var(&mut vars, "classpath_separator", classpath_separator());
    insert_var(
        &mut vars,
        "classpath",
        &classpath.join(classpath_separator()),
    );

    insert_var(&mut vars, "launcher_name", "MineForge");
    insert_var(&mut vars, "launcher_version", env!("CARGO_PKG_VERSION"));

    // Çözünürlük/sunucu değişkenleri yalnızca ilgili özellik açıksa gerekir;
    // varsayılan olarak boş bırakılır.
    insert_var(&mut vars, "resolution_width", "");
    insert_var(&mut vars, "resolution_height", "");

    vars
}

/// Launcher'ın kendisi tarafından eklenen oyun argümanları.
///
/// `commands::launcher` bunları hesap bilgilerinden üretir; `version.json`'dan
/// gelen kopyalar çift argüman oluşturmaması için plan dışında tutulur.
const LAUNCHER_MANAGED_GAME_ARGS: &[&str] = &[
    "--username",
    "--uuid",
    "--accessToken",
    "--userType",
    "--version",
    "--gameDir",
    "--assetsDir",
    "--assetIndex",
    "--clientId",
    "--xuid",
];

/// Launcher'ın yönettiği argümanları (ve değerlerini) listeden çıkarır.
fn strip_launcher_managed_args(args: Vec<String>) -> Vec<String> {
    let mut filtered: Vec<String> = Vec::with_capacity(args.len());
    let mut index = 0;

    while index < args.len() {
        let arg = &args[index];

        if LAUNCHER_MANAGED_GAME_ARGS.contains(&arg.as_str()) {
            index += 1;

            // Değer bir sonraki öğedir (yeni bir bayrak değilse).
            if index < args.len() && !args[index].starts_with("--") {
                index += 1;
            }

            continue;
        }

        filtered.push(arg.clone());
        index += 1;
    }

    filtered
}

/// `-cp` / `-classpath` çiftlerini listeden çıkarır.
///
/// Classpath planın ayrı alanıdır; launcher `-cp` bayrağını kendisi ekler.
fn strip_classpath_args(args: Vec<String>) -> Vec<String> {
    let mut filtered: Vec<String> = Vec::with_capacity(args.len());
    let mut index = 0;

    while index < args.len() {
        let arg = &args[index];

        if arg == "-cp" || arg == "-classpath" {
            index += 2;
            continue;
        }

        filtered.push(arg.clone());
        index += 1;
    }

    filtered
}

/* ---------------------------- Plan oluşturma ----------------------------- */

/// `version.json` verisinden başlatma planı üretir.
///
/// Adımlar: kütüphaneleri kurallara göre ayır → classpath kur → değişkenleri
/// hazırla → JVM/oyun argümanlarını çöz → launcher'ın yönettiği argümanları ayıkla.
pub fn build_launch_plan(
    detail: &VersionDetail,
    ctx: &RuleContext,
    paths: &LaunchPaths,
    identity: &LaunchIdentity,
) -> AppResult<LaunchPlan> {
    if detail.main_class.trim().is_empty() {
        return Err(AppError::Config(format!(
            "Sürüm detayında ana sınıf (mainClass) tanımlı değil: {}",
            detail.id
        )));
    }

    let mut warnings: Vec<String> = Vec::new();
    let (library_jars, natives) = resolve_libraries(detail, ctx, &mut warnings);

    let mut classpath: Vec<String> = library_jars
        .iter()
        .map(|library| {
            paths
                .libraries_dir
                .join(&library.relative_path)
                .to_string_lossy()
                .to_string()
        })
        .collect();

    match paths.client_jar.as_ref() {
        Some(client_jar) => classpath.push(client_jar.to_string_lossy().to_string()),
        None => warnings
            .push("Client jar verilmedi; classpath yalnızca kütüphaneleri içeriyor.".to_string()),
    }

    let vars = build_variables(detail, paths, identity, &classpath);

    let (jvm_args, game_args) = match detail.arguments.as_ref() {
        Some(arguments) => (
            resolve_argument_entries(&arguments.jvm, ctx, &vars, &mut warnings),
            resolve_argument_entries(&arguments.game, ctx, &vars, &mut warnings),
        ),
        None => {
            // 1.12 ve öncesi: JVM argümanlarını launcher sağlar.
            let legacy_jvm = vec![format!(
                "-Djava.library.path={}",
                paths.natives_dir.to_string_lossy()
            )];

            let legacy_game = match detail.minecraft_arguments.as_ref() {
                Some(template) => template
                    .split_whitespace()
                    .map(|part| substitute(part, &vars, &mut warnings))
                    .collect::<Vec<String>>(),
                None => {
                    warnings.push(
                        "Sürüm ne `arguments` ne de `minecraftArguments` içeriyor; oyun argümanları boş."
                            .to_string(),
                    );
                    Vec::new()
                }
            };

            (legacy_jvm, legacy_game)
        }
    };

    let asset_index = detail
        .asset_index
        .as_ref()
        .map(|index| index.id.clone())
        .or_else(|| detail.assets.clone());

    Ok(LaunchPlan {
        version_id: detail.id.clone(),
        main_class: detail.main_class.clone(),
        classpath,
        jvm_args: strip_classpath_args(jvm_args),
        game_args: strip_launcher_managed_args(game_args),
        libraries: library_jars,
        natives,
        asset_index,
        assets_dir: paths.assets_dir.to_string_lossy().to_string(),
        java_major_version: detail.required_java_major(),
        warnings,
    })
}

/// `LaunchPlan` → `LaunchRequest` dönüşümünde kullanılan parametreler.
#[derive(Debug, Clone)]
pub struct LaunchRequestParams {
    pub java_path: String,
    pub instance_dir: String,
    pub game_dir: String,
    pub memory_mb: u32,
    /// Başlangıç belleği (`-Xms`); `None` ise `memory_mb / 2`.
    pub min_memory_mb: Option<u32>,
    pub identity: LaunchIdentity,
}

impl LaunchPlan {
    /// `commands::launcher` ile birebir uyumlu `LaunchRequest` üretir.
    ///
    /// `jvm_args` / `game_args`, launcher'ın kendi eklediği argümanları içermez
    /// (`-cp`, `-Djava.library.path`, `--username` ...); bu yüzden `extra_*`
    /// alanlarına güvenle konur ve **çift argüman oluşmaz**.
    pub fn to_launch_request(&self, params: &LaunchRequestParams) -> LaunchRequest {
        LaunchRequest {
            instance_dir: params.instance_dir.clone(),
            java_path: params.java_path.clone(),
            main_class: self.main_class.clone(),
            classpath: self.classpath.clone(),
            game_dir: params.game_dir.clone(),
            assets_dir: Some(self.assets_dir.clone()),
            asset_index: self.asset_index.clone(),
            version_id: self.version_id.clone(),
            username: params.identity.username.clone(),
            uuid: params.identity.uuid.clone(),
            access_token: params.identity.access_token.clone(),
            user_type: params.identity.user_type.clone(),
            memory_mb: params.memory_mb,
            min_memory_mb: params.min_memory_mb,
            extra_jvm_args: (!self.jvm_args.is_empty()).then(|| self.jvm_args.clone()),
            extra_game_args: (!self.game_args.is_empty()).then(|| self.game_args.clone()),
        }
    }

    /// Classpath'i tek metne çevirir (log ve doğrulama için).
    pub fn classpath_string(&self) -> String {
        self.classpath.join(classpath_separator())
    }
}

#[cfg(test)]
mod rule_tests {
    use super::*;

    fn rules_from(json: &str) -> Vec<Rule> {
        serde_json::from_str(json).expect("kural ayrıştırılamadı")
    }

    #[test]
    fn kural_yoksa_izinli() {
        assert!(evaluate_rules(&[], &RuleContext::new("windows", "x86_64")));
        assert!(evaluate_rules(&[], &RuleContext::new("linux", "x86_64")));
        assert!(evaluate_rules(&[], &RuleContext::new("osx", "arm64")));
    }

    #[test]
    fn sadece_windows_icin_izin_kurali() {
        let rules = rules_from(r#"[{"action":"allow","os":{"name":"windows"}}]"#);

        assert!(evaluate_rules(
            &rules,
            &RuleContext::new("windows", "x86_64")
        ));
        assert!(!evaluate_rules(
            &rules,
            &RuleContext::new("linux", "x86_64")
        ));
        assert!(!evaluate_rules(&rules, &RuleContext::new("osx", "arm64")));
    }

    #[test]
    fn osx_yasaklama_kurali() {
        // Gerçek manifestlerdeki yaygın desen: önce allow, sonra osx için disallow.
        let rules = rules_from(r#"[{"action":"allow"},{"action":"disallow","os":{"name":"osx"}}]"#);

        assert!(evaluate_rules(
            &rules,
            &RuleContext::new("windows", "x86_64")
        ));
        assert!(evaluate_rules(&rules, &RuleContext::new("linux", "x86_64")));
        assert!(!evaluate_rules(&rules, &RuleContext::new("osx", "arm64")));
    }

    #[test]
    fn mimari_kurali_32_bit() {
        let rules = rules_from(r#"[{"action":"allow","os":{"arch":"x86"}}]"#);

        assert!(evaluate_rules(&rules, &RuleContext::new("windows", "x86")));
        assert!(!evaluate_rules(
            &rules,
            &RuleContext::new("windows", "x86_64")
        ));
        assert!(!evaluate_rules(&rules, &RuleContext::new("linux", "arm64")));
    }

    #[test]
    fn ozellik_kurali_varsayilan_olarak_kapali() {
        let rules = rules_from(r#"[{"action":"allow","features":{"has_custom_resolution":true}}]"#);

        assert!(!evaluate_rules(
            &rules,
            &RuleContext::new("windows", "x86_64")
        ));

        let with_feature =
            RuleContext::new("windows", "x86_64").with_feature("has_custom_resolution", true);
        assert!(evaluate_rules(&rules, &with_feature));
    }

    #[test]
    fn son_eslesen_kural_kazanir() {
        let rules = rules_from(
            r#"[{"action":"allow"},{"action":"disallow","os":{"name":"windows","arch":"x86_64"}}]"#,
        );

        assert!(!evaluate_rules(
            &rules,
            &RuleContext::new("windows", "x86_64")
        ));
        assert!(evaluate_rules(&rules, &RuleContext::new("windows", "x86")));
        assert!(evaluate_rules(&rules, &RuleContext::new("linux", "x86_64")));
    }

    #[test]
    fn degisken_ikamesi_ve_uyarilar() {
        let mut vars: HashMap<String, String> = HashMap::new();
        vars.insert("auth_player_name".to_string(), "Steve".to_string());
        vars.insert("natives_directory".to_string(), "/mc/natives".to_string());

        let mut warnings: Vec<String> = Vec::new();
        let result = substitute(
            "-Djava.library.path=${natives_directory} --username ${auth_player_name} ${bilinmeyen}",
            &vars,
            &mut warnings,
        );

        assert!(result.contains("-Djava.library.path=/mc/natives"));
        assert!(result.contains("--username Steve"));
        // Bilinmeyen değişken korunur ve uyarı üretir.
        assert!(result.contains("${bilinmeyen}"));
        assert_eq!(warnings.len(), 1);
    }
}

#[cfg(test)]
mod plan_tests {
    use super::*;

    /// Mojang'ın gerçek `version.json` yapısından türetilmiş örnek.
    const SAMPLE: &str = r#"{
        "id": "1.21.4",
        "type": "release",
        "mainClass": "net.minecraft.client.main.Main",
        "assets": "21",
        "assetIndex": { "id": "21", "sha1": "aaa", "size": 100, "totalSize": 5000,
                        "url": "https://example.com/21.json" },
        "javaVersion": { "component": "java-runtime-delta", "majorVersion": 21 },
        "downloads": { "client": { "sha1": "bbb", "size": 1234,
                                   "url": "https://example.com/client.jar" } },
        "libraries": [
            { "name": "com.mojang:brigadier:1.0.18",
              "downloads": { "artifact": { "path": "com/mojang/brigadier/1.0.18/brigadier-1.0.18.jar",
                                           "sha1": "c1", "size": 11, "url": "https://example.com/b.jar" } } },
            { "name": "org.lwjgl:lwjgl:3.3.3",
              "natives": { "windows": "natives-windows", "linux": "natives-linux" },
              "downloads": {
                "artifact": { "path": "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar",
                              "sha1": "c2", "size": 22, "url": "https://example.com/l.jar" },
                "classifiers": { "natives-windows": {
                    "path": "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-windows.jar",
                    "sha1": "c3", "size": 33, "url": "https://example.com/ln.jar" } } } },
            { "name": "org.lwjgl:lwjgl:3.3.3:natives-windows",
              "rules": [ { "action": "allow", "os": { "name": "windows" } } ],
              "downloads": { "artifact": { "path": "org/lwjgl/lwjgl/3.3.3/mw.jar",
                                           "sha1": "c4", "size": 44, "url": "https://example.com/mw.jar" } } },
            { "name": "com.example:mac-only:1.0",
              "rules": [ { "action": "allow", "os": { "name": "osx" } } ],
              "downloads": { "artifact": { "path": "com/example/mac-only/1.0/mac-only-1.0.jar",
                                           "sha1": "c5", "size": 55, "url": "https://example.com/mac.jar" } } }
        ],
        "arguments": {
            "jvm": [
                "-Djava.library.path=${natives_directory}",
                "-cp",
                "${classpath}",
                { "rules": [ { "action": "allow", "os": { "name": "windows" } } ],
                  "value": "-Dos.name=Windows" }
            ],
            "game": [
                "--username", "${auth_player_name}",
                "--uuid", "${auth_uuid}",
                "--accessToken", "${auth_access_token}",
                "--userType", "${user_type}",
                "--version", "${version_name}",
                "--gameDir", "${game_directory}",
                "--assetsDir", "${assets_root}",
                "--assetIndex", "${assets_index_name}",
                "--versionType", "${version_type}"
            ]
        }
    }"#;

    fn sample_detail() -> VersionDetail {
        serde_json::from_str(SAMPLE).expect("örnek version.json ayrıştırılamadı")
    }

    fn sample_paths() -> LaunchPaths {
        LaunchPaths::new("/mc/libraries", "/mc/natives", "/mc/assets", "/mc/game")
            .with_client_jar("/mc/versions/1.21.4/1.21.4.jar")
    }

    fn sample_identity() -> LaunchIdentity {
        LaunchIdentity {
            username: "Steve".to_string(),
            uuid: "00000000000000000000000000000001".to_string(),
            access_token: "token".to_string(),
            user_type: "legacy".to_string(),
            client_id: String::new(),
            xuid: String::new(),
        }
    }

    #[test]
    fn plan_windows_icin_dogru_kuruluyor() {
        let detail = sample_detail();
        let ctx = RuleContext::new("windows", "x86_64");
        let plan = build_launch_plan(&detail, &ctx, &sample_paths(), &sample_identity())
            .expect("plan üretilemedi");

        // Classpath: brigadier + lwjgl artefaktı + client jar (mac-only hariç)
        assert_eq!(plan.classpath.len(), 3);
        assert!(plan
            .classpath
            .iter()
            .any(|p| p.ends_with("brigadier-1.0.18.jar")));
        assert!(plan
            .classpath
            .iter()
            .any(|p| p.ends_with("lwjgl-3.3.3.jar")));
        assert!(plan.classpath.iter().any(|p| p.ends_with("1.21.4.jar")));
        assert!(!plan.classpath.iter().any(|p| p.contains("natives")));

        // Natives: classifiers jar'ı + modern natives artefaktı
        assert_eq!(plan.natives.len(), 2);

        // JVM: -cp ayıklanmış, java.library.path çözülmüş
        assert!(plan
            .jvm_args
            .iter()
            .any(|a| a == "-Djava.library.path=/mc/natives"));
        assert!(!plan.jvm_args.iter().any(|a| a == "-cp"));
        assert!(plan.jvm_args.iter().any(|a| a == "-Dos.name=Windows"));

        // Oyun argümanları: launcher'ın eklediği kimlik argümanları ayıklanmış
        assert_eq!(plan.game_args, vec!["--versionType", "release"]);

        assert_eq!(plan.asset_index.as_deref(), Some("21"));
        assert_eq!(plan.java_major_version, Some(21));
        assert_eq!(plan.main_class, "net.minecraft.client.main.Main");
    }

    #[test]
    fn plan_linux_icin_natives_uyarisi_uretir() {
        let detail = sample_detail();
        let ctx = RuleContext::new("linux", "x86_64");
        let plan = build_launch_plan(&detail, &ctx, &sample_paths(), &sample_identity())
            .expect("plan üretilemedi");

        // linux için classifiers'ta natives jar yok → uyarı
        assert!(plan
            .warnings
            .iter()
            .any(|w| w.contains("Natives sınıflandırıcısı")));
        assert!(!plan.jvm_args.iter().any(|a| a == "-Dos.name=Windows"));
        assert!(plan
            .classpath
            .iter()
            .any(|p| p.ends_with("lwjgl-3.3.3.jar")));
    }

    #[test]
    fn legacy_minecraft_arguments_cozuluyor() {
        let legacy = r#"{
            "id": "1.8.9",
            "mainClass": "net.minecraft.client.main.Main",
            "minecraftArguments": "--username ${auth_player_name} --version ${version_name} --gameDir ${game_directory} --assetsDir ${assets_root}",
            "libraries": []
        }"#;

        let detail: VersionDetail = serde_json::from_str(legacy).expect("legacy ayrıştırılamadı");
        assert!(detail.is_legacy_arguments());

        let plan = build_launch_plan(
            &detail,
            &RuleContext::new("windows", "x86_64"),
            &sample_paths(),
            &sample_identity(),
        )
        .expect("plan üretilemedi");

        // Legacy JVM argümanı launcher tarafından sağlanır.
        assert!(plan
            .jvm_args
            .iter()
            .any(|a| a == "-Djava.library.path=/mc/natives"));

        // --username / --version / --gameDir / --assetsDir launcher tarafından eklenir.
        assert!(plan.game_args.is_empty(), "game_args: {:?}", plan.game_args);
    }

    #[test]
    fn launcher_request_donusumu_uyumlu() {
        let detail = sample_detail();
        let plan = build_launch_plan(
            &detail,
            &RuleContext::new("windows", "x86_64"),
            &sample_paths(),
            &sample_identity(),
        )
        .expect("plan üretilemedi");

        let request = plan.to_launch_request(&LaunchRequestParams {
            java_path: "C:/Java/bin/javaw.exe".to_string(),
            instance_dir: "/mc/instances/test".to_string(),
            game_dir: "/mc/game".to_string(),
            memory_mb: 4096,
            min_memory_mb: None,
            identity: sample_identity(),
        });

        assert_eq!(request.main_class, plan.main_class);
        assert_eq!(request.classpath, plan.classpath);
        assert_eq!(request.asset_index.as_deref(), Some("21"));
        assert_eq!(request.version_id, "1.21.4");
        assert_eq!(request.username, "Steve");
        assert_eq!(request.memory_mb, 4096);
        assert!(request.extra_jvm_args.is_some());
        assert!(request.extra_game_args.is_some());
    }

    #[test]
    fn ana_sinif_yoksa_hata_doner() {
        let detail: VersionDetail =
            serde_json::from_str(r#"{ "id": "bozuk", "mainClass": "", "libraries": [] }"#)
                .expect("ayrıştırılamadı");

        let result = build_launch_plan(
            &detail,
            &RuleContext::new("windows", "x86_64"),
            &sample_paths(),
            &sample_identity(),
        );

        assert!(result.is_err());
    }
}
