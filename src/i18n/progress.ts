/**
 * Rust ilerleme (`install://progress`, `loader://progress`, `java://progress`,
 * `mrpack://progress`, `mods://progress`) mesajlarının yerelleştirilmesi.
 *
 * Rust her olayda `message` (Türkçe) **ve** `messageKey` (i18n anahtarı)
 * gönderir. Arayüz önce anahtarı çevirir; anahtar boş ya da sözlükte yoksa
 * (ör. dinamik hata metinleri) `message` metnine düşer.
 */
import type {
  InstallProgress,
  JavaInstallProgress,
  LoaderInstallProgress,
  ModInstallProgress,
  MrpackProgress,
  UpdaterProgress,
} from "@/types";

export type Translator = (
  key: string,
  params?: Record<string, string | number>,
) => string;

/** Yükleyici kimliği → görünen ad (`{loader}` yer tutucusu için). */
const LOADER_LABELS: Record<string, string> = {
  fabric: "Fabric",
  quilt: "Quilt",
  forge: "Forge",
  neoforge: "NeoForge",
};

export const loaderLabel = (loader: string): string =>
  LOADER_LABELS[loader.toLowerCase()] ?? loader;

/** İnsan okunur bayt biçimi (bileşenlerdeki `formatBytes` ile aynı mantık). */
const formatBytes = (bytes: number): string => {
  if (!bytes) return "0 B";

  const units = ["B", "KB", "MB", "GB"];
  const exponent = Math.min(
    Math.floor(Math.log(bytes) / Math.log(1024)),
    units.length - 1,
  );

  return `${(bytes / 1024 ** exponent).toFixed(exponent === 0 ? 0 : 1)} ${units[exponent]}`;
};

/** Anahtarı çevirir; anahtar yoksa `fallback` (Rust `message`) metnine düşer. */
const localized = (
  t: Translator,
  key: string | undefined,
  fallback: string,
  params?: Record<string, string | number>,
): string => {
  if (!key) return fallback;

  const text = t(key, params);

  // `translate()` bilinmeyen anahtarda anahtarın kendisini döndürür.
  return text === key ? fallback : text;
};

/** Sürüm kurulumu (`install://progress`). */
export const installProgressText = (t: Translator, progress: InstallProgress): string =>
  localized(t, progress.messageKey, progress.message);

/** Mod yükleyicisi kurulumu (`loader://progress`). */
export const loaderProgressText = (
  t: Translator,
  progress: LoaderInstallProgress,
): string =>
  localized(t, progress.messageKey, progress.message, {
    loader: loaderLabel(progress.loader),
  });

/** Otomatik JRE kurulumu (`java://progress`). */
export const javaProgressText = (t: Translator, progress: JavaInstallProgress): string =>
  localized(t, progress.messageKey, progress.message, { major: progress.majorVersion });

/** `.mrpack` mod paketi içe aktarma (`mrpack://progress`). */
export const mrpackProgressText = (t: Translator, progress: MrpackProgress): string =>
  localized(t, progress.messageKey, progress.message);

/** Modrinth mod kurulumu (`mods://progress`). */
export const modProgressText = (t: Translator, progress: ModInstallProgress): string =>
  localized(t, progress.messageKey, progress.message, {
    n: progress.totalFiles,
    size: formatBytes(progress.totalBytes),
    file: progress.fileName,
  });

/**
 * Otomatik güncelleme (`updater://progress`).
 *
 * `finished` aşamasındaki metin sürüm numarası içerir; hedef sürüm ilerleme
 * yükünde taşınmadığı için `version` çağırandan gelir (`updaterStatus.version`).
 */
export const updaterProgressText = (
  t: Translator,
  progress: UpdaterProgress,
  version?: string | null,
): string =>
  localized(t, progress.messageKey, progress.message, {
    percent: progress.percent.toFixed(0),
    version: version ?? "",
  });
