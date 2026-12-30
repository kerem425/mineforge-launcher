import { FileArchive } from "lucide-react";
import { useT } from "@/i18n";
import { useLauncherStore } from "@/store/useLauncherStore";

/**
 * Pencereye dosya sürüklenirken görünen tam ekran ipucu (ADIM 12).
 *
 * `pointer-events-none` — bırakma olayını Tauri (WebView2) alır; bu katman
 * yalnızca görsel geri bildirimdir ve tıklamaları engellemez.
 */
export default function DropOverlay() {
  const t = useT();
  const draggingFiles = useLauncherStore((state) => state.draggingFiles);

  if (!draggingFiles) return null;

  return (
    <div className="pointer-events-none fixed inset-0 z-[60] grid place-items-center bg-slate-950/80 backdrop-blur-sm">
      <div className="animate-fade-up flex flex-col items-center gap-3 rounded-2xl border-2 border-dashed border-forge-400/60 bg-slate-900/80 px-10 py-8 text-center shadow-2xl">
        <FileArchive className="size-10 text-forge-300" />
        <p className="text-base font-semibold text-slate-100">{t("drop.title")}</p>
        <p className="max-w-xs text-xs leading-relaxed text-slate-400">{t("drop.hint")}</p>
      </div>
    </div>
  );
}
