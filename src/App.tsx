import { useEffect } from "react";
import DropOverlay from "@/components/DropOverlay";
import ErrorBanner from "@/components/ErrorBanner";
import Sidebar from "@/components/Sidebar";
import ToastHost from "@/components/Toast";
import TopBar from "@/components/TopBar";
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
    <div className="h-full p-3 text-slate-100">
      {/* Pencere içinde yüzen cam kabuk: mor ray + üst bar + içerik */}
      <div className="mf-shell flex h-full overflow-hidden">
        <Sidebar />

        <div className="flex min-w-0 flex-1 flex-col">
          <TopBar />

          {error ? <ErrorBanner message={error} onClose={clearError} /> : null}

          <main className="min-h-0 flex-1 overflow-y-auto px-6 pt-5 pb-8">
            <div className="mx-auto w-full max-w-[1180px]">
              {activePage === "home" && <HomePage />}
              {activePage === "mods" && <ModsPage />}
              {activePage === "settings" && <SettingsPage />}
            </div>
          </main>
        </div>
      </div>

      {/* Sağ altta kısa bildirimler (başarı/hata/bilgi) */}
      <ToastHost />

      {/* Pencereye .mrpack bırakılırken tam ekran ipucu */}
      <DropOverlay />
    </div>
  );
}
