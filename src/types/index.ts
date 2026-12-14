/**
 * Uygulama genelinde paylaşılan tipler.
 *
 * ÖNEMLİ: Bu tipler `src-tauri/src/models/` altındaki Rust struct'ları ile
 * birebir eşleşmelidir. Rust tarafında tüm struct'lar
 * `#[serde(rename_all = "camelCase")]` kullandığı için alanlar camelCase'dir.
 */

/* ------------------------------- Navigasyon ------------------------------- */

export type LauncherPage = "home" | "mods" | "settings";

/* -------------------------------- Hesap ---------------------------------- */

export type AccountType = "offline" | "microsoft";

export interface Account {
  id: string;
  username: string;
  uuid: string;
  accountType: AccountType;
  accessToken: string | null;
  skinUrl: string | null;
  createdAt: string;
}

/* ------------------------------- Instance -------------------------------- */

export type LoaderKind = "vanilla" | "fabric" | "forge" | "neoforge" | "quilt";

export interface Instance {
  id: string;
  name: string;
  mcVersion: string;
  loader: LoaderKind;
  loaderVersion: string | null;
  javaPath: string | null;
  memoryMb: number;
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
  extraJvmArgs: string[] | null;
  extraGameArgs: string[] | null;
}

export interface LaunchResult {
  pid: number;
  command: string;
  startedAt: string;
}
