import { useEffect } from "react";
import DropOverlay from "@/components/DropOverlay";
import ErrorBanner from "@/components/ErrorBanner";
import Sidebar from "@/components/Sidebar";
import ToastHost from "@/components/Toast";
import HomePage from "@/pages/HomePage";
import ModsPage from "@/pages/ModsPage";
import SettingsPage from "@/pages/SettingsPage";
import { useLauncherStore } from "@/store/useLauncherStore";

export default function App() {
  const activePage = useLauncherStore((state) => state.activePage);
  const bootstrap = useLauncherStore((state) => state.bootstrap);
  const error = useLauncherStore((state) => state.error);
  const clearError = useLauncherStore((state) => state.clearError);
  const language = useLauncherStore((state) => state.language);

  useEffect(() => {
    void bootstrap();
  }, [bootstrap]);

  // `<html lang>` özniteliği dile göre güncellenir: CSS `uppercase`
  // (örn. "Offline" → "OFFLINE") ve ekran okuyucular doğru dili kullanır.
  useEffect(() => {
    document.documentElement.lang = language;
  }, [language]);

  return (
    <div className="flex h-full text-slate-100">
      <Sidebar />

      <main className="relative flex-1 overflow-y-auto">
        {/* Pencerenin üst kısmından sürüklenebilir alan */}
        <div data-tauri-drag-region className="h-9 w-full shrink-0" />

        {error ? <ErrorBanner message={error} onClose={clearError} /> : null}

        <div className="mx-auto w-full max-w-7xl px-8 pb-12">
          {activePage === "home" && <HomePage />}
          {activePage === "mods" && <ModsPage />}
          {activePage === "settings" && <SettingsPage />}
        </div>
      </main>

      {/* Sağ altta kısa bildirimler (başarı/hata/bilgi) */}
      <ToastHost />

      {/* Pencereye .mrpack bırakılırken tam ekran ipucu */}
      <DropOverlay />
    </div>
  );
}
