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
                // Düz metin girişi **tek** argümandır; boşluktan BÖLÜNMEZ.
                //
                // Fabric/Quilt profilleri `arguments.jvm` içinde
                // `"-DFabricMcEmu= net.minecraft.client.main.Main "` gibi tek
                // giriş içinde boşluk barındıran argümanlar taşır. Bölündüğünde
                // ikinci parça (`net.minecraft.client.main.Main`) `-cp`'den önce
                // çıplak argüman olarak JVM'e gider, Java onu **ana sınıf** sanar ve
                // `ClassNotFoundException: net.minecraft.client.main.Main` ile çöker
                // (Homestead mod paketi kurulumunda canlı yakalandı).
                //
                // 1.12 ve öncesi `minecraftArguments` (tek şablon metni) bu yolu
                // kullanmaz; orada boşluktan bölme zaten gereklidir (bkz. aşağısı).
                let expanded = substitute(value, vars, warnings);
                if !expanded.is_empty() {
                    resolved.push(expanded);
                }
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
pub fn maven_to_path(name: &str) -> String {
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

/// Maven adındaki `natives-*` sınıflandırıcısını döndürür (varsa).
///
/// Örnek: `org.lwjgl:lwjgl:3.4.3-mojang:natives-windows` → `Some("natives-windows")`.
/// Eski biçimde (`natives` eşlemesi + `classifiers`) sınıflandırıcı adın içinde
/// yer almaz; o yüzden `None` döner.
pub fn native_classifier_of(name: &str) -> Option<&str> {
    name.split(':')
        .nth(3)
        .map(str::trim)
        .filter(|classifier| classifier.contains("natives"))
}

/// Maven adında `natives-*` sınıflandırıcısı var mı? (1.19+ modern biçim)
fn is_native_classifier_name(name: &str) -> bool {
    native_classifier_of(name).is_some()
}

/// `natives-*` sınıflandırıcısının hedeflediği işletim sistemi bu bağlamla uyumlu mu?
///
/// Örnek: `natives-windows` → `windows`, `natives-macos-arm64` → `osx`.
/// Sınıflandırıcıda işletim sistemi adı yoksa (`natives-64` gibi) uyumlu sayılır.
pub fn native_classifier_matches_os(classifier: &str, ctx: &RuleContext) -> bool {
    let lower = classifier.to_ascii_lowercase();
    let tokens: Vec<&str> = lower.split('-').collect();

    let os = if tokens
        .iter()
        .any(|token| *token == "windows" || *token == "win")
    {
        Some("windows")
    } else if tokens.iter().any(|token| *token == "linux") {
        Some("linux")
    } else if tokens
        .iter()
        .any(|token| *token == "macos" || *token == "osx" || *token == "mac")
    {
        Some("osx")
    } else {
        None
    };

    match os {
        Some(os) => ctx.os_name.eq_ignore_ascii_case(os),
        None => true,
    }
}

/// `natives-*` sınıflandırıcısının hedeflediği mimari bu bağlamla uyumlu mu?
///
/// **Kritik:** Yeni Mojang manifestlerinde (ör. 26.4.1) `natives-windows-arm64`
/// girdisi `rules` içinde `os.arch` taşımaz — yalnızca `os.name = windows`
/// vardır. Yani x64 makinede hem `natives-windows` hem `natives-windows-arm64`
/// kuralı geçer! Mimariyi yalnızca sınıflandırıcı adı söyler; yanlış mimarili
/// jar'lar hem indirilmemeli hem de `natives/` klasörüne çıkarılmamalıdır
/// (aksi halde x64 `lwjgl.dll` arm64 sürümüyle ezilir).
pub fn native_classifier_matches_arch(classifier: &str, ctx: &RuleContext) -> bool {
    let lower = classifier.to_ascii_lowercase();
    let tokens: Vec<&str> = lower.split('-').collect();

    let requested = if tokens
        .iter()
        .any(|token| *token == "arm64" || *token == "aarch64")
    {
        Some("arm64")
    } else if tokens
        .iter()
        .any(|token| *token == "x86_64" || *token == "amd64")
    {
        Some("x86_64")
    } else if tokens
        .iter()
        .any(|token| *token == "x86" || *token == "i386" || *token == "32")
    {
        Some("x86")
    } else if tokens.iter().any(|token| *token == "64") {
        Some("x86_64")
    } else {
        None
    };

    match requested {
        Some(arch) => ctx.arch.eq_ignore_ascii_case(arch),
        // Mimarisi belirtilmeyen (genel) sınıflandırıcı: tüm mimarilerde geçerli.
        None => true,
    }
}

/// Platforma göre `natives` sınıflandırıcısını üretir (örn. `natives-windows-64`).
fn native_classifier(library: &Library, ctx: &RuleContext) -> Option<String> {
    let template = library.natives.as_ref()?.get(&ctx.os_name)?;
    let bits = if ctx.arch.contains("64") { "64" } else { "32" };

    Some(template.replace("${arch}", bits))
}

/// Sınıflandırıcı doğrudan ARM64 mü hedefliyor? (`arm64` / `aarch64`)
pub fn is_arm64_classifier(classifier: &str) -> bool {
    classifier
        .to_ascii_lowercase()
        .split('-')
        .any(|token| token == "arm64" || token == "aarch64")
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

        // `natives-*` sınıflandırıcılı jar'lar: işletim sistemi/mimari sınıflandırıcı
        // adından da doğrulanır. Yeni manifestlerde `rules` yalnızca `os.name`
        // taşır (ör. `natives-windows-arm64` x64'te de "allow" olur); mimariyi
        // sınıflandırıcı belirler.
        if let Some(classifier) = native_classifier_of(&library.name) {
            if !native_classifier_matches_os(classifier, ctx)
                || !native_classifier_matches_arch(classifier, ctx)
            {
                continue;
            }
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
        } else if let Some(base_url) = library
            .url
            .as_deref()
            .map(str::trim)
            .filter(|url| !url.is_empty())
        {
            // Fabric / Quilt profilleri: `downloads.artifact` yok, maven tabanı
            // `url` + koordinat `name` var. Jar, taban + maven yolu ile indirilir.
            let relative_path = maven_to_path(&library.name);
            let resolved = ResolvedLibrary {
                name: library.name.clone(),
                url: format!("{}/{}", base_url.trim_end_matches('/'), relative_path),
                sha1: library.sha1.clone().unwrap_or_default(),
                size: library.size.unwrap_or(0),
                relative_path,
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

    // ARM64'te mimarisi belirtilmeyen (genel → pratikte x64) natives jar'ı,
    // arm64'e özel jar varsa kullanılmaz. ARM64'e özel jar yoksa (eski
    // sürümler) genel jar'a düşülür.
    if ctx.arch.eq_ignore_ascii_case("arm64") {
        let has_arm64_specific = natives
            .iter()
            .filter_map(|native| native_classifier_of(&native.name))
            .any(is_arm64_classifier);

        if has_arm64_specific {
            natives.retain(|native| match native_classifier_of(&native.name) {
                Some(classifier) => is_arm64_classifier(classifier),
                // Eski biçim (`classifiers` eşlemesi) — kural motoru zaten süzdü.
                None => true,
            });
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

/// Launcher'ın kendisi tarafından yönetilen JVM `-D` argümanları.
///
/// `commands::launcher::build_args` bu iki yolu **gerçekten var olan** `natives/`
/// klasörüne işaret edecek şekilde her platformda kendisi ekler.
/// `version.json`'dan gelen kopyalar (ör. 26.x: `-Djava.library.path=${natives_directory}/java`)
/// çift/çelişkili argüman üretmesin diye plan dışında tutulur.
const LAUNCHER_MANAGED_JVM_PREFIXES: &[&str] =
    &["-Djava.library.path=", "-Dorg.lwjgl.librarypath="];

/// Launcher'ın yönettiği `-D...` argümanlarını listeden çıkarır.
fn strip_launcher_managed_jvm_args(args: Vec<String>) -> Vec<String> {
    args.into_iter()
        .filter(|arg| {
            !LAUNCHER_MANAGED_JVM_PREFIXES
                .iter()
                .any(|prefix| arg.starts_with(prefix))
        })
        .collect()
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
            // 1.12 ve öncesi: `-cp`, `-Djava.library.path` ve
            // `-Dorg.lwjgl.librarypath` launcher (`build_args`) tarafından eklenir;
            // sürümden gelen başka JVM argümanı yoktur.
            let legacy_jvm: Vec<String> = Vec::new();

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
        jvm_args: strip_launcher_managed_jvm_args(strip_classpath_args(jvm_args)),
        game_args: strip_launcher_managed_args(game_args),
        libraries: library_jars,
        natives,
        asset_index,
        assets_dir: paths.assets_dir.to_string_lossy().to_string(),
        java_major_version: detail.required_java_major(),
        warnings,
    })
}

/* ------------------------ inheritsFrom zinciri ---------------------------- */

/// `inheritsFrom` zincirinin izin verilen en fazla derinliği (döngü/patoloji koruması).
const MAX_INHERITANCE_DEPTH: usize = 8;

/// Bir yükleyici profili (çocuk) katmanını birleşik sürüme uygular.
///
/// Mojang/Forge/Fabric birleştirme kuralları:
/// - `mainClass` / `assetIndex` / `javaVersion` / `versionType`: çocukta varsa çocuğun,
///   yoksa temel sürümün değeri korunur.
/// - `libraries`: önce çocuğun kütüphaneleri, ardından temelde olup çocukta
///   **olmayanlar** (aynı maven koordinatı → çocuk kazanır).
/// - `arguments`: `game` ve `jvm` listelerinde temel önce, çocuk sonra (resmî
///   launcher sırası).
/// - `minecraftArguments` (legacy): çocukta varsa çocuğun şablonu geçerlidir.
fn apply_child_layer(base: &VersionDetail, child: &VersionDetail) -> VersionDetail {
    let mut merged = base.clone();

    if !child.main_class.trim().is_empty() {
        merged.main_class = child.main_class.clone();
    }

    if child.version_type.is_some() {
        merged.version_type = child.version_type.clone();
    }

    if child.assets.is_some() {
        merged.assets = child.assets.clone();
    }

    if child.asset_index.is_some() {
        merged.asset_index = child.asset_index.clone();
    }

    if child.java_version.is_some() {
        merged.java_version = child.java_version.clone();
    }

    if child.downloads.client.is_some() {
        merged.downloads = child.downloads.clone();
    }

    // Kütüphaneler: çocuk önce, temel sonra (tekrarlanan koordinat → çocuk).
    let mut libraries: Vec<Library> = child.libraries.clone();

    for library in &merged.libraries {
        if !libraries
            .iter()
            .any(|existing| existing.name == library.name)
        {
            libraries.push(library.clone());
        }
    }

    merged.libraries = libraries;

    // Argümanlar: temel önce, çocuk sonra.
    if let Some(child_arguments) = child.arguments.as_ref() {
        match merged.arguments.as_mut() {
            Some(base_arguments) => {
                let mut game = base_arguments.game.clone();
                game.extend(child_arguments.game.iter().cloned());
                base_arguments.game = game;

                let mut jvm = base_arguments.jvm.clone();
                jvm.extend(child_arguments.jvm.iter().cloned());
                base_arguments.jvm = jvm;
            }
            None => merged.arguments = Some(child_arguments.clone()),
        }
    }

    if child.minecraft_arguments.is_some() {
        merged.minecraft_arguments = child.minecraft_arguments.clone();
    }

    merged.id = child.id.clone();

    merged
}

/// `details` listesinde `version_id`'yi bulur ve `inheritsFrom` zincirini
/// çözüp tek bir birleşik `VersionDetail`'e indirger.
///
/// Zincir: `version_id` (en türev) → `inheritsFrom` → ... → temel sürüm.
/// Döngü tespit edilirse Türkçe hata döner; temel sürüm listede yoksa da
/// anlaşılır bir hata verilir.
pub fn resolve_version_chain(
    details: &[VersionDetail],
    version_id: &str,
) -> AppResult<VersionDetail> {
    let find = |id: &str| {
        details
            .iter()
            .find(|detail| detail.id == id)
            .cloned()
            .ok_or_else(|| {
                AppError::Config(format!(
                    "Temel sürüm detayı bulunamadı: {id}. Sürüm detayını (version.json) önce indirin."
                ))
            })
    };

    let top = find(version_id)?;

    // En türevden temele doğru zincir (çocuk → temel).
    let mut chain: Vec<VersionDetail> = vec![top];
    let mut visited: Vec<String> = vec![version_id.to_string()];

    while let Some(next_id) = chain
        .last()
        .and_then(|detail| detail.inherits_from.clone())
        .filter(|id| !id.trim().is_empty())
    {
        if visited.iter().any(|seen| seen == &next_id) {
            return Err(AppError::Config(format!(
                "Sürüm zinciri döngüsel (inheritsFrom): {next_id}"
            )));
        }

        if chain.len() >= MAX_INHERITANCE_DEPTH {
            return Err(AppError::Config(format!(
                "Sürüm zinciri çok derin ({MAX_INHERITANCE_DEPTH} katman sınırı): {version_id}"
            )));
        }

        visited.push(next_id.clone());
        chain.push(find(&next_id)?);
    }

    // Temelden çocuğa doğru birleştir.
    let mut iter = chain.into_iter().rev();
    let mut merged = iter
        .next()
        .ok_or_else(|| AppError::Config("Sürüm zinciri boş olamaz.".to_string()))?;

    for child in iter {
        merged = apply_child_layer(&merged, &child);
    }

    merged.inherits_from = None;
    merged.id = version_id.to_string();

    Ok(merged)
}

/// `details` listesindeki zinciri çözüp başlatma planı üretir.
///
/// Yükleyici profilleri (`inheritsFrom` taşıyan Fabric/Quilt/Forge/NeoForge
/// JSON'ları) için kullanılır: `details` içinde hem yükleyici profili hem de
/// temel Mojang sürümü bulunmalıdır.
pub fn build_launch_plan_with_inheritance(
    details: &[VersionDetail],
    version_id: &str,
    ctx: &RuleContext,
    paths: &LaunchPaths,
    identity: &LaunchIdentity,
) -> AppResult<LaunchPlan> {
    let merged = resolve_version_chain(details, version_id)?;
    build_launch_plan(&merged, ctx, paths, identity)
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
mod chain_tests {
    use super::*;

    /// Fabric benzeri yükleyici profili (maven `url` tabanlı kütüphaneler, `inheritsFrom`).
    fn fabric_profile() -> VersionDetail {
        serde_json::from_str(
            r#"{
                "id": "fabric-loader-0.16.9-1.21.4",
                "inheritsFrom": "1.21.4",
                "type": "release",
                "mainClass": "net.fabricmc.loader.impl.launch.knot.KnotClient",
                "arguments": {
                    "game": [],
                    "jvm": ["-DFabricMcEmu= net.minecraft.client.main.Main "]
                },
                "libraries": [
                    { "name": "org.ow2.asm:asm:9.7.1", "url": "https://maven.fabricmc.net/", "sha1": "f0ed132a49244b042cd0e15702ab9f2ce3cc8436", "size": 126093 },
                    { "name": "net.fabricmc:fabric-loader:0.16.9", "url": "https://maven.fabricmc.net/", "sha1": "", "size": 0 }
                ]
            }"#,
        )
        .expect("fabric profili ayrıştırılamadı")
    }

    /// Temel Mojang sürümü.
    fn base_version() -> VersionDetail {
        serde_json::from_str(
            r#"{
                "id": "1.21.4",
                "type": "release",
                "mainClass": "net.minecraft.client.main.Main",
                "assets": "19",
                "assetIndex": { "id": "19", "sha1": "abc", "size": 100, "url": "https://example.invalid/19.json" },
                "javaVersion": { "component": "java-runtime-gamma", "majorVersion": 21 },
                "libraries": [
                    { "name": "com.google.guava:guava:33.3.1-jre", "downloads": { "artifact": { "path": "com/google/guava/guava/33.3.1-jre/guava-33.3.1-jre.jar", "sha1": "aaa", "size": 10, "url": "https://libraries.minecraft.net/com/google/guava/guava/33.3.1-jre/guava-33.3.1-jre.jar" } } },
                    { "name": "org.ow2.asm:asm:9.6", "downloads": { "artifact": { "path": "org/ow2/asm/asm/9.6/asm-9.6.jar", "sha1": "bbb", "size": 20, "url": "https://libraries.minecraft.net/org/ow2/asm/asm/9.6/asm-9.6.jar" } } }
                ],
                "arguments": {
                    "game": ["--username", "${auth_player_name}", "--version", "${version_name}"],
                    "jvm": ["-Djava.library.path=${natives_directory}", "-cp", "${classpath}"]
                }
            }"#,
        )
        .expect("temel sürüm ayrıştırılamadı")
    }

    fn test_paths() -> LaunchPaths {
        LaunchPaths::new("/mc/libraries", "/mc/natives", "/mc/assets", "/mc/game")
            .with_client_jar("/mc/versions/1.21.4/1.21.4.jar")
    }

    #[test]
    fn zincir_birlestirilir_mainclass_ve_argumanlar_cocuktan() {
        let details = vec![fabric_profile(), base_version()];
        let merged = resolve_version_chain(&details, "fabric-loader-0.16.9-1.21.4")
            .expect("zincir çözülemedi");

        // mainClass yükleyiciden gelir.
        assert_eq!(
            merged.main_class,
            "net.fabricmc.loader.impl.launch.knot.KnotClient"
        );
        // assetIndex / javaVersion çocukta yok → temelden gelir.
        assert_eq!(
            merged.asset_index.as_ref().map(|i| i.id.as_str()),
            Some("19")
        );
        assert_eq!(merged.required_java_major(), Some(21));

        // Kütüphaneler: çocuk önce, temel sonra.
        let names: Vec<&str> = merged.libraries.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "org.ow2.asm:asm:9.7.1",
                "net.fabricmc:fabric-loader:0.16.9",
                "com.google.guava:guava:33.3.1-jre",
                "org.ow2.asm:asm:9.6",
            ]
        );

        // Argümanlar: temel önce, çocuk sonra (jvm: 3 temel + 1 fabric).
        let arguments = merged.arguments.expect("arguments yok");
        assert_eq!(arguments.game.len(), 4);
        assert_eq!(arguments.jvm.len(), 4);
    }

    #[test]
    fn ayni_koordinatli_kutuphane_cocuk_surumuyle_tekrarlanmaz() {
        // Temelde guava:33.3.1-jre, çocukta aynı koordinat (farklı url) → tek kayıt, çocuğunki.
        let child = serde_json::from_str::<VersionDetail>(
            r#"{ "id": "child", "inheritsFrom": "1.21.4", "mainClass": "x.Main",
                 "libraries": [ { "name": "com.google.guava:guava:33.3.1-jre", "url": "https://maven.fabricmc.net/" } ] }"#,
        )
        .unwrap();

        let merged = resolve_version_chain(&[child, base_version()], "child").unwrap();

        let guava: Vec<&Library> = merged
            .libraries
            .iter()
            .filter(|l| l.name.starts_with("com.google.guava:guava:"))
            .collect();

        assert_eq!(guava.len(), 1, "aynı koordinat tekrar etmemeli");
        assert_eq!(guava[0].url.as_deref(), Some("https://maven.fabricmc.net/"));
    }

    #[test]
    fn zincir_dongusu_turkce_hata_doner() {
        let a: VersionDetail =
            serde_json::from_str(r#"{ "id": "a", "inheritsFrom": "b" }"#).unwrap();
        let b: VersionDetail =
            serde_json::from_str(r#"{ "id": "b", "inheritsFrom": "a" }"#).unwrap();

        let error = resolve_version_chain(&[a, b], "a").unwrap_err().to_string();
        assert!(error.contains("döngüsel"), "hata: {error}");
    }

    #[test]
    fn temel_surum_listede_yoksa_turkce_hata() {
        let error = resolve_version_chain(&[fabric_profile()], "fabric-loader-0.16.9-1.21.4")
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("Temel sürüm detayı bulunamadı: 1.21.4"),
            "hata: {error}"
        );
    }

    #[test]
    fn fabric_profili_maven_url_tabanli_kutuphane_cozumlenir() {
        let details = vec![fabric_profile(), base_version()];
        let plan = build_launch_plan_with_inheritance(
            &details,
            "fabric-loader-0.16.9-1.21.4",
            &RuleContext::new("windows", "x86_64"),
            &test_paths(),
            &LaunchIdentity::default(),
        )
        .expect("plan üretilemedi");

        assert_eq!(
            plan.main_class,
            "net.fabricmc.loader.impl.launch.knot.KnotClient"
        );

        // Fabric kütüphanesi maven tabanı + koordinattan üretilmiş olmalı.
        let loader = plan
            .libraries
            .iter()
            .find(|l| l.name == "net.fabricmc:fabric-loader:0.16.9")
            .expect("fabric-loader kütüphanesi yok");

        assert_eq!(
            loader.relative_path,
            "net/fabricmc/fabric-loader/0.16.9/fabric-loader-0.16.9.jar"
        );
        assert_eq!(
            loader.url,
            "https://maven.fabricmc.net/net/fabricmc/fabric-loader/0.16.9/fabric-loader-0.16.9.jar"
        );
        assert!(loader.sha1.is_empty());

        // asm kütüphanesinin sha1'i profilden gelir.
        let asm = plan
            .libraries
            .iter()
            .find(|l| l.name == "org.ow2.asm:asm:9.7.1")
            .unwrap();
        assert_eq!(asm.sha1, "f0ed132a49244b042cd0e15702ab9f2ce3cc8436");

        // Classpath sonunda client jar (temel sürüm) bulunur.
        assert!(plan
            .classpath
            .last()
            .map(|path| path.ends_with("1.21.4.jar"))
            .unwrap_or(false));
    }

    /// Regresyon: Fabric profilinin `-DFabricMcEmu= …` JVM argümanı **tek**
    /// argüman olarak kalmalı.
    ///
    /// Bölünürse (`-DFabricMcEmu=` + `net.minecraft.client.main.Main`) ikinci
    /// parça `-cp`'den önce çıplak argümana dönüşür, Java onu ana sınıf sanar ve
    /// oyun `ClassNotFoundException: net.minecraft.client.main.Main` ile çöker.
    /// Homestead mod paketi (fabric 1.20.1, loader 0.20.1) kurulumunda canlı
    /// yakalandı.
    #[test]
    fn fabric_jvm_argumani_boslukta_bolunmez() {
        let details = vec![fabric_profile(), base_version()];
        let plan = build_launch_plan_with_inheritance(
            &details,
            "fabric-loader-0.16.9-1.21.4",
            &RuleContext::new("windows", "x86_64"),
            &test_paths(),
            &LaunchIdentity::default(),
        )
        .expect("plan üretilemedi");

        let emu = plan
            .jvm_args
            .iter()
            .find(|arg| arg.starts_with("-DFabricMcEmu="))
            .expect("FabricMcEmu argümanı yok");

        // Değer tek parça olarak korunur (boşluklar dahil).
        assert!(
            emu.contains("net.minecraft.client.main.Main"),
            "FabricMcEmu değeri bölünmüş: {emu}"
        );
        assert!(!emu.trim().ends_with("=FabricMcEmu="), "bos deger: {emu}");

        // Aynı metin çıplak argüman olarak ikinci kez geçmemeli.
        assert!(
            !plan
                .jvm_args
                .iter()
                .any(|arg| arg.trim() == "net.minecraft.client.main.Main"),
            "çıplak `net.minecraft.client.main.Main` argümanı oluşmuş: {:?}",
            plan.jvm_args
        );
    }

    #[test]
    fn legacy_minecraft_arguments_cocuk_tarafindan_ezilir() {
        let base: VersionDetail = serde_json::from_str(
            r#"{ "id": "1.12.2", "mainClass": "net.minecraft.client.main.Main", "minecraftArguments": "--username ${auth_player_name} --version ${version_name}" }"#,
        )
        .unwrap();
        let child: VersionDetail = serde_json::from_str(
            r#"{ "id": "1.12.2-forge-14.23.5.2860", "inheritsFrom": "1.12.2", "minecraftArguments": "--username ${auth_player_name} --version ${version_name} --tweakClass net.minecraftforge.fml.common.launcher.FMLTweaker" }"#,
        )
        .unwrap();

        let merged = resolve_version_chain(&[child, base], "1.12.2-forge-14.23.5.2860").unwrap();

        let template = merged.minecraft_arguments.expect("legacy şablon yok");
        assert!(template.contains("--tweakClass"));
        // mainClass çocukta boş → temelden gelir.
        assert_eq!(merged.main_class, "net.minecraft.client.main.Main");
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

    #[test]
    fn natives_siniflandiricisi_ad_ve_mimari_eslesmesi() {
        // Sınıflandırıcı ayrıştırma: yalnızca 4. parça `natives` içeriyorsa.
        assert_eq!(
            native_classifier_of("org.lwjgl:lwjgl:3.4.3-mojang:natives-windows"),
            Some("natives-windows")
        );
        assert_eq!(
            native_classifier_of("org.lwjgl:lwjgl:3.4.3-mojang:natives-windows-arm64"),
            Some("natives-windows-arm64")
        );
        assert_eq!(native_classifier_of("org.lwjgl:lwjgl:3.3.3"), None);
        assert_eq!(native_classifier_of("com.mojang:brigadier:1.0.18"), None);

        let win64 = RuleContext::new("windows", "x86_64");
        let win_arm = RuleContext::new("windows", "arm64");
        let linux64 = RuleContext::new("linux", "x86_64");
        let mac_arm = RuleContext::new("osx", "arm64");

        // İşletim sistemi eşleşmesi
        assert!(native_classifier_matches_os("natives-windows", &win64));
        assert!(!native_classifier_matches_os("natives-linux", &win64));
        assert!(native_classifier_matches_os(
            "natives-macos-arm64",
            &mac_arm
        ));
        assert!(native_classifier_matches_os("natives-macos", &mac_arm));
        assert!(native_classifier_matches_os("natives-64", &linux64)); // OS belirtilmemiş

        // Mimari eşleşmesi: 26.x'te `rules` os.arch taşımaz, sınıflandırıcı belirler.
        assert!(native_classifier_matches_arch("natives-windows", &win64));
        assert!(!native_classifier_matches_arch(
            "natives-windows-arm64",
            &win64
        ));
        assert!(native_classifier_matches_arch(
            "natives-windows-arm64",
            &win_arm
        ));
        assert!(native_classifier_matches_arch(
            "natives-windows-x86_64",
            &win64
        ));
        assert!(!native_classifier_matches_arch(
            "natives-windows-x86",
            &win64
        ));
        assert!(native_classifier_matches_arch(
            "natives-windows-x86",
            &RuleContext::new("windows", "x86")
        ));
        // Eski biçim: `natives-windows-64` / `natives-windows-32`
        assert!(native_classifier_matches_arch("natives-windows-64", &win64));
        assert!(!native_classifier_matches_arch(
            "natives-windows-64",
            &win_arm
        ));
        assert!(native_classifier_matches_arch(
            "natives-windows-32",
            &RuleContext::new("windows", "x86")
        ));
    }

    #[test]
    fn kullanici_yonetimli_jvm_argumanlari_ayiklanir() {
        let args = vec![
            "-Djava.library.path=/eski/yol/java".to_string(),
            "-Dorg.lwjgl.librarypath=/eski/yol".to_string(),
            "-Dorg.lwjgl.system.SharedLibraryExtractPath=/mc/natives/lwjgl".to_string(),
            "-Djna.tmpdir=/mc/natives/jna".to_string(),
        ];

        let stripped = strip_launcher_managed_jvm_args(args);

        assert_eq!(
            stripped,
            vec![
                "-Dorg.lwjgl.system.SharedLibraryExtractPath=/mc/natives/lwjgl",
                "-Djna.tmpdir=/mc/natives/jna",
            ]
        );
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

        // JVM: `-cp` ayıklanmış; `-Djava.library.path` / `-Dorg.lwjgl.librarypath`
        // plan dışında tutulur (launcher `build_args` gerçek natives klasörüyle
        // her platformda kendisi ekler → çakışma olmaz).
        assert!(
            !plan
                .jvm_args
                .iter()
                .any(|a| a.starts_with("-Djava.library.path")),
            "jvm_args: {:?}",
            plan.jvm_args
        );
        assert!(
            !plan
                .jvm_args
                .iter()
                .any(|a| a.starts_with("-Dorg.lwjgl.librarypath")),
            "jvm_args: {:?}",
            plan.jvm_args
        );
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

        // Legacy sürümlerde `-Djava.library.path` / `-Dorg.lwjgl.librarypath`
        // ve `-cp` launcher (`build_args`) tarafından eklenir → plan boş kalır.
        assert!(plan.jvm_args.is_empty(), "jvm_args: {:?}", plan.jvm_args);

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

    /* ------------------- Modern (26.x / LWJGL 3.4) natives ------------------- */

    /// 26.x manifesti: `natives-*` sınıflandırıcılı jar'lar, `os.arch` taşımayan
    /// `rules` (arm64 de `windows` için "allow") ve `${natives_directory}/java`
    /// gibi launcher tarafından yönetilen JVM argümanları.
    const SAMPLE_MODERN_NATIVES: &str = r#"{
        "id": "26.4.1",
        "type": "release",
        "mainClass": "net.minecraft.client.main.Main",
        "arguments": {
            "jvm": [
                "-Djava.library.path=${natives_directory}/java",
                "-Dorg.lwjgl.librarypath=${natives_directory}",
                "-Dorg.lwjgl.system.SharedLibraryExtractPath=${natives_directory}/lwjgl",
                "-Djava.library.path=/yanlis/yol",
                "-cp",
                "${classpath}"
            ],
            "game": ["--versionType", "${version_type}"]
        },
        "libraries": [
            { "name": "org.lwjgl:lwjgl:3.4.3-mojang",
              "downloads": { "artifact": { "path": "org/lwjgl/lwjgl/3.4.3-mojang/lwjgl-3.4.3-mojang.jar",
                                           "sha1": "a1", "size": 1, "url": "https://example.com/lwjgl.jar" } } },
            { "name": "org.lwjgl:lwjgl:3.4.3-mojang:natives-windows",
              "rules": [ { "action": "allow", "os": { "name": "windows" } } ],
              "downloads": { "artifact": { "path": "org/lwjgl/lwjgl/3.4.3-mojang/lwjgl-3.4.3-mojang-natives-windows.jar",
                                           "sha1": "a2", "size": 2, "url": "https://example.com/nw.jar" } } },
            { "name": "org.lwjgl:lwjgl:3.4.3-mojang:natives-windows-arm64",
              "rules": [ { "action": "allow", "os": { "name": "windows" } } ],
              "downloads": { "artifact": { "path": "org/lwjgl/lwjgl/3.4.3-mojang/lwjgl-3.4.3-mojang-natives-windows-arm64.jar",
                                           "sha1": "a3", "size": 3, "url": "https://example.com/nwa.jar" } } },
            { "name": "org.lwjgl:lwjgl:3.4.3-mojang:natives-linux",
              "rules": [ { "action": "allow", "os": { "name": "linux" } } ],
              "downloads": { "artifact": { "path": "org/lwjgl/lwjgl/3.4.3-mojang/lwjgl-3.4.3-mojang-natives-linux.jar",
                                           "sha1": "a4", "size": 4, "url": "https://example.com/nl.jar" } } }
        ]
    }"#;

    fn modern_detail() -> VersionDetail {
        serde_json::from_str(SAMPLE_MODERN_NATIVES).expect("modern örnek ayrıştırılamadı")
    }

    #[test]
    fn modern_natives_jar_lari_natives_listesine_girer_arm64_x64_te_elenir() {
        let detail = modern_detail();
        let plan = build_launch_plan(
            &detail,
            &RuleContext::new("windows", "x86_64"),
            &sample_paths(),
            &sample_identity(),
        )
        .expect("plan üretilemedi");

        let native_names: Vec<&str> = plan.natives.iter().map(|n| n.name.as_str()).collect();

        // Yalnızca x64 Windows natives jar'ı: `natives-windows-arm64` aynı
        // `rules`'a (os.name = windows) sahip olsa da sınıflandırıcı adından elenir.
        assert_eq!(
            native_names,
            vec!["org.lwjgl:lwjgl:3.4.3-mojang:natives-windows"],
            "natives: {:?}",
            native_names
        );
        assert!(plan.natives.iter().all(|native| native.is_native));
        assert_eq!(
            plan.natives[0].relative_path,
            "org/lwjgl/lwjgl/3.4.3-mojang/lwjgl-3.4.3-mojang-natives-windows.jar"
        );

        // Natives jar'ları classpath'e girmez; arm64/linux jar'ları da hiç listelenmez.
        assert!(!plan.classpath.iter().any(|path| path.contains("natives")));
        assert!(!plan
            .libraries
            .iter()
            .any(|lib| lib.name.contains("natives")));

        // ARM64 makinede ise arm64 jar'ı seçilir.
        let arm_plan = build_launch_plan(
            &detail,
            &RuleContext::new("windows", "arm64"),
            &sample_paths(),
            &sample_identity(),
        )
        .expect("plan üretilemedi");

        assert_eq!(arm_plan.natives.len(), 1);
        assert!(arm_plan.natives[0].name.ends_with(":natives-windows-arm64"));
    }

    #[test]
    fn jvm_argumanlarinda_java_library_path_ve_org_lwjgl_librarypath_cakismaz() {
        let detail = modern_detail();
        let plan = build_launch_plan(
            &detail,
            &RuleContext::new("windows", "x86_64"),
            &sample_paths(),
            &sample_identity(),
        )
        .expect("plan üretilemedi");

        let library_path_args: Vec<&String> = plan
            .jvm_args
            .iter()
            .filter(|arg| arg.starts_with("-Djava.library.path"))
            .collect();
        let lwjgl_path_args: Vec<&String> = plan
            .jvm_args
            .iter()
            .filter(|arg| arg.starts_with("-Dorg.lwjgl.librarypath"))
            .collect();

        // `version.json`'daki `${natives_directory}/java` gibi girdiler ayıklanır;
        // bu iki özellik yalnızca launcher (`build_args`) tarafından eklenir.
        assert!(
            library_path_args.is_empty(),
            "java.library.path plan'da kalmamalı: {:?}",
            library_path_args
        );
        assert!(
            lwjgl_path_args.is_empty(),
            "org.lwjgl.librarypath plan'da kalmamalı: {:?}",
            lwjgl_path_args
        );

        // Çalışma klasörleri korunur ve gerçek natives yolunu gösterir.
        assert!(plan
            .jvm_args
            .iter()
            .any(|arg| arg == "-Dorg.lwjgl.system.SharedLibraryExtractPath=/mc/natives/lwjgl"));
        assert!(!plan.jvm_args.iter().any(|arg| arg == "-cp"));
    }
}
