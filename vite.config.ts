import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
import { readFileSync } from "node:fs";
import { fileURLToPath, URL } from "node:url";

// Tauri dev sunucusu için sabit host/port (src-tauri/tauri.conf.json ile eşleşmeli)
const host = process.env.TAURI_DEV_HOST;

/**
 * Sürüm numarası `package.json`'dan okunur ve derleme sırasında `__APP_VERSION__`
 * olarak gömülür. `scripts/bump-version.ps1` `package.json` + `tauri.conf.json`
 * + `Cargo.toml` sürümlerini birlikte güncellediği için tek kaynak yeterlidir.
 *
 * Çalışma zamanında Tauri içinde `getVersion()` (asıl kaynak: `tauri.conf.json`)
 * kullanılır; bu sabit yalnızca tarayıcı/ilk boyama yedeğidir.
 */
const packageVersion = (
  JSON.parse(readFileSync(new URL("./package.json", import.meta.url), "utf8")) as {
    version: string;
  }
).version;

export default defineConfig({
  plugins: [react(), tailwindcss()],

  define: {
    __APP_VERSION__: JSON.stringify(packageVersion),
  },

  resolve: {
    alias: {
      "@": fileURLToPath(new URL("./src", import.meta.url)),
    },
  },

  // Tauri CLI çıktısını gizlemesin
  clearScreen: false,

  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      // Rust tarafındaki değişiklikler Vite'ı yeniden başlatmasın
      ignored: ["**/src-tauri/**"],
    },
  },

  build: {
    // Windows WebView2 (Chromium 105+) hedefi
    target: "chrome105",
    sourcemap: false,
  },
});
