import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
import { fileURLToPath, URL } from "node:url";

// Tauri dev sunucusu için sabit host/port (src-tauri/tauri.conf.json ile eşleşmeli)
const host = process.env.TAURI_DEV_HOST;

export default defineConfig({
  plugins: [react(), tailwindcss()],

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
