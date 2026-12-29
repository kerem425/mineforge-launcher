import { CheckCircle2, LoaderCircle, Puzzle, X } from "lucide-react";
import { useT } from "@/i18n";
import { loaderProgressText } from "@/i18n/progress";
import { useLauncherStore } from "@/store/useLauncherStore";

/**
 * Yükleyici (Fabric / Quilt / Forge / NeoForge) kurulum ve otomatik onarım
 * ilerleme kartı.
 *
 * `loader://progress` event'leriyle beslenir: sürüm ekleme sırasında ya da
 * başlatma sırasında eksik yükleyici dosyaları otomatik indirilirken görünür.
 */
export default function LoaderProgressCard() {
  const t = useT();
  const progress = useLauncherStore((state) => state.loaderProgress);
  const clearLoaderProgress = useLauncherStore((state) => state.clearLoaderProgress);

  if (!progress) return null;

  return (
    <section className="rounded-2xl border border-white/5 bg-white/[0.03] p-4">
      <div className="flex items-start gap-3">
        <div className="grid size-9 shrink-0 place-items-center rounded-lg bg-sky-500/15 text-sky-300">
          {progress.finished ? (
            <CheckCircle2 className="size-4" />
          ) : (
            <LoaderCircle className="size-4 animate-spin" />
          )}
        </div>

        <div className="min-w-0 flex-1">
          <div className="flex items-center justify-between gap-3">
            <h2 className="truncate text-sm font-semibold text-slate-100">
              {t("loader.cardTitle")} · {progress.loader}
              {progress.loaderVersion ? ` ${progress.loaderVersion}` : ""}
            </h2>
            <span className="shrink-0 font-mono text-[11px] text-slate-400">
              {progress.percent.toFixed(0)}%
            </span>
          </div>

          <p className="mt-0.5 truncate text-[11px] text-slate-400">
            {loaderProgressText(t, progress)}
          </p>

          <div className="mt-2 h-1.5 w-full overflow-hidden rounded-full bg-white/10">
            <div
              className={[
                "h-full rounded-full transition-[width] duration-200",
                progress.finished ? "bg-forge-500" : "bg-sky-500",
              ].join(" ")}
              style={{ width: `${progress.percent}%` }}
            />
          </div>

          {progress.finished ? null : (
            <p className="mt-2 flex items-center gap-1.5 text-[10px] leading-relaxed text-slate-500">
              <Puzzle className="size-3 shrink-0" />
              {t("loader.cardHint")}
            </p>
          )}
        </div>

        <button
          type="button"
          onClick={clearLoaderProgress}
          title={t("common.close")}
          disabled={!progress.finished}
          className="rounded-lg p-1.5 text-slate-500 transition-colors hover:bg-white/5 hover:text-slate-200 disabled:opacity-40"
        >
          <X className="size-3.5" />
        </button>
      </div>
    </section>
  );
}
