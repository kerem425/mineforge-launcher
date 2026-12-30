/**
 * Uygulama genelinde paylaşılan tipler.
 *
 * ÖNEMLİ: Bu tipler `src-tauri/src/models/` altındaki Rust struct'ları ile
 * birebir eşleşmelidir. Rust tarafında tüm struct'lar
 * `#[serde(rename_all = "camelCase")]` kullandığı için alanlar camelCase'dir.
 */

/* ------------------------------- Navigasyon ------------------------------- */

export type LauncherPage = "home" | "mods" | "settings";

/** Arayüz dilleri (i18n). Varsayılan: `tr`. */
export type Language = "tr" | "en";

/* --------------------------------- Toast ---------------------------------- */

export type ToastKind = "success" | "error" | "info";

/**
 * Bildirim kutusunda gösterilen kısa mesaj.
 *
 * Metin store'da değil **i18n anahtarı** olarak tutulur; `ToastHost` bileşeni
 * `useT()` ile çevirir (dil değişince açık toast'lar da doğru dile döner).
 */
export interface ToastItem {
  id: number;
  kind: ToastKind;
  /** i18n anahtarı (ör. `toast.installDone`). */
  key: string;
  /** `{name}` gibi yer tutucular için parametreler. */
  params?: Record<string, string | number>;
  /** Otomatik kapanma süresi (ms); `0` = kullanıcı kapatana kadar kalır. */
  durationMs: number;
}

/** Uygulama geneli kalıcı ayarlar (`app_data_dir/settings.json`). */
export interface LauncherSettings {
  /** Yeni profiller için varsayılan maksimum bellek (MB). */
  memoryMb: number;
  /** Arayüz dili. */
  language: Language;
  /** Aynı anda yapılacak indirme sayısı (1-16). */
  downloadConcurrency: number;
  /** Uygulama açılışında gösterilecek sayfa. */
  lastPage: LauncherPage;
  /** Microsoft girişi için Azure uygulama (client) kimliği; boşsa giriş kapalı. */
  microsoftClientId: string;
  /** Son kapanıştaki pencere boyutu/konumu (mantıksal piksel). */
  window?: WindowState | null;
  /**
   * Sistem tepsisi (tray) simgesi açık mı?
   *
   * Açıkken pencereyi kapatmak uygulamayı sonlandırmaz, tepside çalışmaya
   * devam eder; simgeden geri açılır (bkz. `src-tauri/src/tray.rs`).
   */
  trayEnabled: boolean;
}

/**
 * Pencere boyutu/konumu (`settings.json` → `window`).
 *
 * Değerler **mantıksal pikseldir**; Rust tarafı pencereyi bu değerlerle açar
 * (`src-tauri/src/lib.rs` → `apply_window_state`).
 */
export interface WindowState {
  width: number | null;
  height: number | null;
  x: number | null;
  y: number | null;
  maximized: boolean;
}

/** `settings_update` için kısmi güncelleme isteği. */
export type SettingsPatch = Partial<LauncherSettings>;

/* -------------------------------- Hesap ---------------------------------- */

export type AccountType = "offline" | "microsoft";

/** Hassas token'ların saklandığı yer (`file` = keyring geri dönüşü). */
export type TokenStorage = "keyring" | "file";

export interface Account {
  id: string;
  username: string;
  uuid: string;
  accountType: AccountType;
  /** Frontend'e her zaman `null` gelir; token Rust tarafında tutulur. */
  accessToken: string | null;
  skinUrl: string | null;
  createdAt: string;
  /** Erişim token'ının son kullanma zamanı (RFC3339). */
  expiresAt: string | null;
  /** Token'ların saklandığı yer (Microsoft hesabı). */
  tokenStorage: TokenStorage | null;
}

/** Microsoft cihaz kodu akışı: kullanıcıya gösterilecek kod ve bilgiler. */
export interface MsDeviceCode {
  deviceCode: string;
  userCode: string;
  verificationUri: string;
  expiresIn: number;
  interval: number;
  message: string;
}

/** `auth_microsoft_poll` yanıtı (`status` alanı ile ayrılır). */
export type MsPollStatus =
  | { status: "pending"; interval: number }
  | { status: "complete"; account: Account };

/** Microsoft giriş arayüzü durumu. */
export type MsLoginStatus = "idle" | "starting" | "waiting" | "checking" | "error";


/* ------------------------------- Instance -------------------------------- */

export type LoaderKind = "vanilla" | "fabric" | "forge" | "neoforge" | "quilt";

export interface Instance {
  id: string;
  name: string;
  mcVersion: string;
  loader: LoaderKind;
  loaderVersion: string | null;
  /** `versions/<id>/<id>.json` profil kimliği (örn. `fabric-loader-0.16.9-1.21.4`). */
  loaderVersionId?: string | null;
  javaPath: string | null;
  memoryMb: number;
  /** Başlangıç belleği (`-Xms`). `null` ise `memoryMb / 2`. */
  minMemoryMb: number | null;
  gameDir: string;
  createdAt: string;
  lastPlayedAt: string | null;
}

/* --------------------------------- Java ---------------------------------- */

export interface JavaInstallation {
  path: string;
  versionMajor: number;
  versionString: string;
  vendor: string;
  is64Bit: boolean;
  /** `runtimes/` altında MineForge tarafından kuruldu mu? */
  isManaged: boolean;
}

/** JRE indirme/kurulum aşaması. */
export type JavaInstallStage =
  | "resolving"
  | "downloading"
  | "verifying"
  | "extracting"
  | "finished";

/** `java://progress` event yükü. */
export interface JavaInstallProgress {
  taskId: string;
  majorVersion: number;
  stage: JavaInstallStage;
  fileName: string;
  downloadedBytes: number;
  totalBytes: number;
  percent: number;
  finished: boolean;
  message: string;
  /** Arayüz çeviri anahtarı (boşsa `message` metni gösterilir). */
  messageKey: string;
}

/** `java_install_runtime` sonucu. */
export interface JavaInstallResult {
  majorVersion: number;
  path: string;
  home: string;
  versionString: string;
  vendor: string;
  /** `false` ise zaten kuruluydu, ağa çıkılmadı. */
  downloaded: boolean;
}

/* ------------------------------- İndirme --------------------------------- */

export interface DownloadProgress {
  taskId: string;
  fileName: string;
  downloadedBytes: number;
  totalBytes: number;
  bytesPerSecond: number;
  percent: number;
  finished: boolean;
}

export interface DownloadResult {
  taskId: string;
  path: string;
  bytes: number;
  sha1: string;
}

export interface Sha1Check {
  path: string;
  expected: string;
  actual: string;
  matches: boolean;
}

/* ------------------------------- Modrinth -------------------------------- */

export interface ModrinthProject {
  projectId: string;
  slug: string;
  title: string;
  description: string;
  downloads: number;
  follows: number;
  iconUrl: string | null;
  author: string | null;
  projectType: string;
  categories: string[];
  versions: string[];
}

export interface ModrinthSearchResponse {
  hits: ModrinthProject[];
  offset: number;
  limit: number;
  totalHits: number;
}

/** Proje lisansı. */
export interface ModrinthLicense {
  id: string;
  name: string;
}

/** `modrinth_get_project` yanıtı (detay paneli). */
export interface ModrinthProjectDetail {
  id: string;
  slug: string;
  title: string;
  description: string;
  body: string;
  projectType: string;
  downloads: number;
  followers: number;
  categories: string[];
  loaders: string[];
  gameVersions: string[];
  iconUrl: string | null;
  sourceUrl: string | null;
  issuesUrl: string | null;
  published: string;
  updated: string;
  license: ModrinthLicense | null;
}

/** Modrinth dosya hash'leri. */
export interface ModrinthHashes {
  sha1: string;
  sha512: string;
}

/** Sürüme ait indirilebilir dosya. */
export interface ModrinthFile {
  filename: string;
  primary: boolean;
  size: number;
  url: string;
  hashes: ModrinthHashes;
}

/** `required` | `optional` | `incompatible` */
export type ModrinthDependencyType = "required" | "optional" | "incompatible" | (string & {});

/** Sürümün bağımlılık kaydı. */
export interface ModrinthDependency {
  versionId: string | null;
  projectId: string | null;
  fileName: string | null;
  dependencyType: ModrinthDependencyType;
}

/** `modrinth_list_versions` dizisinin elemanı. */
export interface ModrinthVersion {
  id: string;
  projectId: string;
  name: string;
  versionNumber: string;
  versionType: "release" | "beta" | "alpha" | (string & {});
  datePublished: string;
  downloads: number;
  gameVersions: string[];
  loaders: string[];
  files: ModrinthFile[];
  dependencies: ModrinthDependency[];
}

/** `mods://progress` event yükü. */
export interface ModInstallProgress {
  taskId: string;
  instanceId: string;
  projectId: string;
  fileName: string;
  completedFiles: number;
  totalFiles: number;
  downloadedBytes: number;
  totalBytes: number;
  percent: number;
  finished: boolean;
  message: string;
  /** Arayüz çeviri anahtarı (boşsa `message` metni gösterilir). */
  messageKey: string;
}

/** Kurulumu yapılan tek mod dosyası. */
export interface InstalledModFile {
  projectId: string;
  versionId: string;
  name: string;
  fileName: string;
  path: string;
  sha1: string;
  size: number;
  isDependency: boolean;
  cached: boolean;
}

/** Rust'tan gelen i18n anahtarlı uyarı (bkz. `src/i18n/notice.ts`). */
export interface Notice {
  /** Arayüz çeviri anahtarı (örn. `mods.warn.depNoCompatible`). */
  key: string;
  /** Yer tutucu değerleri — anahtarda `{0}`, `{1}` sırayla kullanılır. */
  params: string[];
  /** Türkçe yedek metin (anahtar sözlükte yoksa gösterilir). */
  message: string;
}

/** `installer_export_mrpack` yanıtı: profil `.mrpack` olarak dışa aktarıldı. */
export interface MrpackExportResult {
  path: string;
  /** `modrinth.index.json` içine yazılan (Modrinth'te tanınan) mod sayısı. */
  files: number;
  /** `overrides/` altına kopyalanan dosya sayısı. */
  overrides: number;
  /** Modrinth'te bulunamayan (overrides'a taşınan) mod sayısı. */
  unknownMods: number;
  totalBytes: number;
}

/** `modrinth_install_mod` yanıtı. */
export interface ModInstallResult {
  taskId: string;
  instanceId: string;
  projectId: string;
  installed: InstalledModFile[];
  warnings: Notice[];
  downloadedFiles: number;
  cachedFiles: number;
  totalBytes: number;
}

/* --------------------------- Mod güncelleme kontrolü --------------------- */

/**
 * Kurulu bir mod için güncelleme bilgisi (`mods_check_updates`).
 *
 * Eşleşme **SHA1** üzerinden yapılır: `mods/` altındaki jar'ın özeti
 * Modrinth'e sorulur, proje için profil uyumlu (MC sürümü + yükleyici)
 * en yeni sürüm aranır.
 */
export interface ModUpdateInfo {
  /** Diskteki dosya adı (`.jar` / `.jar.disabled`). */
  fileName: string;
  /** Kullanıcıya gösterilen mod adı (dosya adından türetilir). */
  modName: string;
  projectId: string;
  projectTitle: string | null;
  currentVersion: string | null;
  currentVersionId: string | null;
  latestVersion: string | null;
  latestVersionId: string | null;
  latestFileName: string | null;
  hasUpdate: boolean;
}

/** `mods_check_updates` yanıtı. */
export interface ModUpdateReport {
  /** Modrinth'te eşleşen (SHA1 → sürüm) dosya sayısı. */
  checked: number;
  /** Modrinth'te bulunamayan (özel/yerel) dosya sayısı — sessizce atlanır. */
  unknown: number;
  /** Yalnızca güncellemesi olan modlar. */
  updates: ModUpdateInfo[];
  warnings: Notice[];
}

/* --------------------------- Kurulu modlar (mods/) ------------------------ */

/** `mods/` klasöründeki tek bir mod dosyası. */
export interface InstalledMod {
  /** Diskteki gerçek dosya adı (`.jar` veya `.jar.disabled`). */
  fileName: string;
  /** `.disabled` atılmış temel ad. */
  baseName: string;
  /** Kullanıcıya gösterilen okunaklı mod adı (dosya adından türetilir). */
  modName: string;
  size: number;
  enabled: boolean;
  modifiedAt: string | null;
}

/* ------------------------ `.mrpack` mod paketi ---------------------------- */

/** `installer_inspect_mrpack` yanıtı: içe aktarma öncesi paket özeti. */
export interface MrpackInfo {
  name: string;
  versionId: string;
  summary: string;
  mcVersion: string;
  loader: LoaderKind;
  loaderVersion: string | null;
  fileCount: number;
  skippedCount: number;
  totalSize: number;
}

/** `mrpack://progress` event yükü. */
export interface MrpackProgress {
  taskId: string;
  packName: string;
  stage: "preparing" | "downloading" | "overrides" | "finished" | (string & {});
  fileName: string;
  completedFiles: number;
  totalFiles: number;
  downloadedBytes: number;
  totalBytes: number;
  percent: number;
  finished: boolean;
  message: string;
  /** Arayüz çeviri anahtarı (boşsa `message` metni gösterilir). */
  messageKey: string;
}

/** `installer_import_mrpack` sonucu. */
export interface MrpackImportResult {
  taskId: string;
  instance: Instance;
  packName: string;
  filesInstalled: number;
  filesSkipped: number;
  overridesCopied: number;
  downloadedFiles: number;
  cachedFiles: number;
  totalBytes: number;
  warnings: Notice[];
}



/* --------------------------- Mojang sürüm manifesti ----------------------- */

/**
 * Mojang yayın türleri (`type` alanı).
 * Bilinmeyen yeni türler için serbest metne açıktır (Rust: `VersionType::Other`).
 */
export type VersionType = "release" | "snapshot" | "old_beta" | "old_alpha" | (string & {});

/** Manifestin `latest` alanı: son kararlı ve son snapshot sürüm kimlikleri. */
export interface LatestVersions {
  release: string;
  snapshot: string;
}

/** Manifestteki tek bir sürüm özeti (`url` → sürümün `version.json` adresi). */
export interface VersionSummary {
  id: string;
  versionType: VersionType;
  url: string;
  time: string;
  releaseTime: string;
  sha1: string | null;
  complianceLevel: number | null;
}

/** Manifest verisinin kaynağı. */
export type ManifestSource = "network" | "cache";

/** `versions_fetch_manifest` komutunun yanıtı. */
export interface VersionManifestResponse {
  latest: LatestVersions;
  versions: VersionSummary[];
  source: ManifestSource;
  /** Önbellekten geldiyse dosyanın yaşı (saniye), ağdan geldiyse `null`. */
  cacheAgeSeconds: number | null;
}

/* ------------------------------ Sürüm detayı ----------------------------- */

/** Kuralın sonucu. */
export type RuleAction = "allow" | "disallow";

/** Kuralın işletim sistemi koşulu. */
export interface OsRule {
  name: string | null;
  arch: string | null;
  version: string | null;
}

/** `version.json` içindeki tek bir kural. */
export interface VersionRule {
  action: RuleAction;
  os: OsRule | null;
  features: Record<string, boolean> | null;
}

/** Tek bir dosya indirme bilgisi. */
export interface VersionDownloadInfo {
  path: string | null;
  sha1: string;
  size: number;
  url: string;
}

/** Kütüphanenin indirme girdileri. */
export interface VersionLibraryDownloads {
  artifact: VersionDownloadInfo | null;
  classifiers: Record<string, VersionDownloadInfo> | null;
}

/** Sürümün bağımlı olduğu kütüphane. */
export interface VersionLibrary {
  name: string;
  downloads: VersionLibraryDownloads;
  natives: Record<string, string> | null;
  rules: VersionRule[];
  extract: { exclude: string[] } | null;
}

/** Asset (ses/dil/doku) endeksi. */
export interface AssetIndexRef {
  id: string;
  sha1: string;
  size: number;
  totalSize: number;
  url: string;
}

/** Sürümün gerektirdiği Java çalışma zamanı. */
export interface JavaVersionRef {
  component: string;
  majorVersion: number;
}

/** Argüman değeri: tek metin veya metin dizisi. */
export type VersionArgumentValue = string | string[];

/** Kurallı argüman. */
export interface ConditionalArgument {
  rules: VersionRule[];
  value: VersionArgumentValue;
}

/** Argüman girdisi: düz metin ya da kurallı nesne. */
export type VersionArgumentEntry = string | ConditionalArgument;

/** JVM ve oyun argümanları. */
export interface VersionArguments {
  game: VersionArgumentEntry[];
  jvm: VersionArgumentEntry[];
}

/** `versions_fetch_detail` yanıtı (Mojang `version.json`). */
export interface VersionDetail {
  id: string;
  versionType: VersionType | null;
  mainClass: string;
  assets: string | null;
  assetIndex: AssetIndexRef | null;
  javaVersion: JavaVersionRef | null;
  downloads: {
    client: VersionDownloadInfo | null;
    server: VersionDownloadInfo | null;
    clientMappings: VersionDownloadInfo | null;
    serverMappings: VersionDownloadInfo | null;
  };
  libraries: VersionLibrary[];
  arguments: VersionArguments | null;
  minecraftArguments: string | null;
  inheritsFrom: string | null;
}

/* -------------------------------- Kurulum -------------------------------- */

/** Kurulum aşaması. */
export type InstallStage =
  | "preparing"
  | "libraries"
  | "client"
  | "assets"
  | "natives"
  | "finished";

/** `install://progress` event yükü. */
export interface InstallProgress {
  taskId: string;
  versionId: string;
  stage: InstallStage;
  fileName: string;
  completedFiles: number;
  totalFiles: number;
  downloadedBytes: number;
  totalBytes: number;
  percent: number;
  finished: boolean;
  message: string;
  /** Arayüz çeviri anahtarı (boşsa `message` metni gösterilir). */
  messageKey: string;
}

/** `installer_install_version` sonucu. */
export interface InstallResult {
  taskId: string;
  versionId: string;
  instanceId: string | null;
  downloadedFiles: number;
  cachedFiles: number;
  downloadedBytes: number;
  clientJar: string;
  librariesDir: string;
  assetsDir: string;
  nativesDir: string;
  extractedNatives: number;
}

/* ------------------------- Mod yükleyicisi (loader) ---------------------- */

/** Yükleyici kurulum aşaması (`loader://progress`). */
export type LoaderStage = "preparing" | "profile" | "libraries" | "installing" | "finished";

/** `loader://progress` event yükü. */
export interface LoaderInstallProgress {
  taskId: string;
  versionId: string;
  loader: string;
  loaderVersion: string;
  stage: LoaderStage;
  fileName: string;
  completedFiles: number;
  totalFiles: number;
  downloadedBytes: number;
  totalBytes: number;
  percent: number;
  finished: boolean;
  message: string;
  /** Arayüz çeviri anahtarı (boşsa `message` metni gösterilir). */
  messageKey: string;
}

/** `installer_install_loader` sonucu. */
export interface LoaderInstallResult {
  taskId: string;
  versionId: string;
  loader: string;
  loaderVersion: string;
  /** `versions/<id>/<id>.json` profil kimliği. */
  loaderVersionId: string;
  profilePath: string;
  downloadedFiles: number;
  cachedFiles: number;
  downloadedBytes: number;
  notes: string[];
}

/** `installer_list_loader_versions` yanıtındaki tek sürüm. */
export interface LoaderVersionSummary {
  version: string;
  mcVersion: string;
  loader: string;
  /** Fabric / Quilt `stable` alanı. */
  stable?: boolean | null;
  /** Forge: `true` önerilen, `false` en son sürüm. */
  recommended?: boolean | null;
}

/** Sürüm ekleme modalında seçilen yükleyici. */
export interface LoaderSelection {
  loader: Exclude<LoaderKind, "vanilla">;
  loaderVersion: string;
}

/* -------------------------------- Başlatma ------------------------------- */

export interface LaunchRequest {
  instanceDir: string;
  javaPath: string;
  mainClass: string;
  classpath: string[];
  gameDir: string;
  assetsDir: string | null;
  assetIndex: string | null;
  versionId: string;
  username: string;
  uuid: string;
  accessToken: string;
  userType: string;
  memoryMb: number;
  minMemoryMb?: number | null;
  extraJvmArgs: string[] | null;
  extraGameArgs: string[] | null;
}

export interface LaunchResult {
  pid: number;
  command: string;
  startedAt: string;
}

/* --------------------------- Canlı oyun çıktısı -------------------------- */

export type LaunchStream = "stdout" | "stderr";

/** `launch://output` event yükü: tek satır çıktı. */
export interface LaunchOutputLine {
  instanceId: string;
  stream: LaunchStream;
  line: string;
  timestamp: string;
}

/** Çökme teşhisinin önem derecesi. */
export type CrashSeverity = "info" | "warning" | "error";

/** Türkçe çökme teşhisi. */
export interface CrashAnalysis {
  isCrash: boolean;
  severity: CrashSeverity;
  /**
   * Teşhis kodu — arayüz metni buna göre çevrilir (bkz. `src/i18n/crash.ts`).
   * `oom` | `sigkill` | `java_version` | `class_not_found` | `mod_conflict` |
   * `opengl` | `access_violation` | `stack_overflow` | `normal` | `unknown`
   */
  code: string;
  /** Türkçe başlık (yedek; bilinmeyen kodda gösterilir). */
  title: string;
  detail: string;
  suggestions: string[];
}

/** `launch://exit` event yükü: süreç sonlandı. */
export interface LaunchExit {
  instanceId: string;
  exitCode: number | null;
  signal: number | null;
  status: string;
  durationMs: number;
  crashAnalysis: CrashAnalysis;
}

/** Profilin `crash-reports/*.txt` dosyasından okunan özet (`instances_read_crash_report`). */
export interface CrashReport {
  fileName: string;
  /** Dosyanın tam yolu (klasörde göstermek / açmak için). */
  path: string;
  /** Son değiştirilme (RFC 3339). */
  modifiedAt: string | null;
  size: number;
  /** İlk satırlar (en fazla 20). */
  preview: string[];
  lineCount: number;
}


/* ------------------------------ Güncelleme (updater) --------------------- */

/** `updater_check` / `updater_install` yanıtı. */
export interface UpdaterStatus {
  /** `plugins.updater` gerçek bir anahtar/adresle doldurulmuş mu? */
  configured: boolean;
  currentVersion: string;
  endpoint: string | null;
  available: boolean;
  version: string | null;
  notes: string | null;
  pubDate: string | null;
  /** Kullanıcıya gösterilen Türkçe özet. */
  message: string;
}

/** `updater://progress` event yükü. */
export interface UpdaterProgress {
  /** `downloading` | `installing` | `finished` */
  stage: string;
  downloaded: number;
  total: number | null;
  percent: number;
  /** Türkçe durum mesajı (yedek). */
  message: string;
  /** Arayüz çeviri anahtarı (`updater.stage.<aşama>`). */
  messageKey: string;
}

