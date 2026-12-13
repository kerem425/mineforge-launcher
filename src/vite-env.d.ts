/// <reference types="vite/client" />

/**
 * Vite ortam değişkenleri tip tanımları.
 * Tauri derleme sırasında bu değişkenler otomatik olarak enjekte edilir.
 */
interface ImportMetaEnv {
  readonly TAURI_ENV_PLATFORM?: "windows" | "macos" | "linux" | "android" | "ios";
  readonly TAURI_ENV_ARCH?: string;
  readonly TAURI_ENV_PLATFORM_VERSION?: string;
  readonly TAURI_ENV_FAMILY?: "windows" | "unix";
  readonly TAURI_ENV_DEBUG?: string;
}

interface ImportMeta {
  readonly env: ImportMetaEnv;
}
