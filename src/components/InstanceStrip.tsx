import { Clock3, FolderOpen, LoaderCircle, Play, Settings, Trash2 } from "lucide-react";
import { useT } from "@/i18n";
import { useLauncherStore } from "@/store/useLauncherStore";
import type { Instance, Language } from "@/types";

const LOADER_LABELS: Record<Instance["loader"], string> = {
  vanilla: "Vanilla",
  fabric: "Fabric",
  forge: "Forge",
  neoforge: "NeoForge",
  quilt: "Quilt",
};

const LOADER_STYLES: Record<Instance["loader"], string> = {
  vanilla: "bg-white/10 text-slate-300",
  fabric: "bg-amber-500/20 text-amber-200",
  forge: "bg-sky-500/20 text-sky-200",
  neoforge: "bg-violet-500/20 text-violet-200",
  quilt: "bg-pink-500/20 text-pink-200",
};

const formatDate = (
  value: string | null,
  language: Language,
  t: (key: string) => string,
): string => {
  if (!value) return t("card.neverPlayed");

  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return t("card.unknown");

  return date.toLocaleString(language === "tr" ? "tr-TR" : "en-US", {
    day: "2-digit",
    month: "short",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
};

export interface InstanceStripProps {
  instances: Instance[];
  /** Hero'daki "Oyna" bloğunun hedeflediği sürüm. */
  selectedId: string | null;
  launchingInstanceId: string | null;
  runningInstanceId: string | null;
  onSelect: (instanceId: string) => void;
  onLaunch: (instanceId: string) => void;
  onDelete: (instanceId: string) => void;
  onSettings: (instance: Instance) => void;
  onOpenFolder: (instanceId: string) => void;
}

/**
 * Hero ("Oyna") bloğunun içindeki **sürüm şeridi**.
 *
 * Kütüphane listesinin tüm işlevini taşır: kart tıklanınca sürüm seçilir
 * (hero'daki büyük "OYNA" düğmesi seçili sürümü başlatır), kartın altındaki
 * düğmelerle profil başlatılır, klasörü açılır, ayarları düzenlenir ve
 * profil silinir.
 */
export default function InstanceStrip({
  instances,
  selectedId,
  launchingInstanceId,
  runningInstanceId,
  onSelect,
  onLaunch,
  onDelete,
  onSettings,
  onOpenFolder,
}: InstanceStripProps) {
  const t = useT();
  const language = useLauncherStore((state) => state.language);

  return (
    <ul className="flex gap-3 overflow-x-auto px-0.5 pt-1 pb-2">
      {instances.map((instance) => {
        const isSelected = instance.id === selectedId;
        const isLaunching = instance.id === launchingInstanceId;
        const isRunning = instance.id === runningInstanceId;

        return (
          <li key={instance.id} className="shrink-0">
            <article
              className={[
                "flex w-[226px] flex-col rounded-[18px] border p-3 backdrop-blur transition-colors",
                isSelected
                  ? "border-forge-400/60 bg-white/[0.12] shadow-[0_18px_40px_-24px_rgba(16,185,129,0.9)]"
                  : "border-white/10 bg-white/[0.05] hover:border-white/25",
              ].join(" ")}
            >
              <button
                type="button"
                onClick={() => onSelect(instance.id)}
                aria-pressed={isSelected}
                title={t("card.playTitle", { name: instance.name })}
                className="w-full text-left"
              >
                <span className="flex items-center gap-2">
                  <span
                    className={`rounded-full px-2 py-0.5 text-[9px] font-semibold tracking-wide uppercase ${
                      LOADER_STYLES[instance.loader]
                    }`}
                  >
                    {LOADER_LABELS[instance.loader]}
                  </span>
                  {isRunning ? (
                    <span className="flex items-center gap-1 text-[9px] font-semibold text-forge-300">
                      <span className="animate-glow-pulse size-1.5 rounded-full bg-forge-400" />
                      {t("card.running")}
                    </span>
                  ) : null}
                </span>

                <span className="mt-1.5 block truncate text-[13px] font-semibold text-slate-100">
                  {instance.name}
                </span>
                <span className="mt-0.5 block truncate font-mono text-[11px] text-slate-400">
                  {instance.mcVersion} · {instance.memoryMb} MB
                </span>
                <span className="mt-1.5 flex items-center gap-1 text-[10px] text-slate-500">
                  <Clock3 className="size-3" />
                  {formatDate(instance.lastPlayedAt, language, t)}
                </span>
              </button>

              <div className="mt-2.5 flex items-center gap-1.5">
                <button
                  type="button"
                  onClick={() => onLaunch(instance.id)}
                  disabled={isLaunching || isRunning}
                  title={t("card.playTitle", { name: instance.name })}
                  className="flex flex-1 items-center justify-center gap-1.5 rounded-lg bg-forge-500/90 px-2 py-1.5 text-[11px] font-semibold text-slate-950 transition-colors hover:bg-forge-400 disabled:cursor-not-allowed disabled:bg-white/10 disabled:text-slate-400"
                >
                  {isLaunching || isRunning ? (
                    <LoaderCircle className="size-3 animate-spin" />
                  ) : (
                    <Play className="size-3" />
                  )}
                  {isRunning
                    ? t("card.running")
                    : isLaunching
                      ? t("card.launching")
                      : t("card.play")}
                </button>

                <button
                  type="button"
                  onClick={() => onOpenFolder(instance.id)}
                  title={t("card.openFolderTitle")}
                  className="rounded-lg border border-white/10 p-1.5 text-slate-400 transition-colors hover:border-brand-400/60 hover:text-brand-200"
                >
                  <FolderOpen className="size-3.5" />
                </button>

                <button
                  type="button"
                  onClick={() => onSettings(instance)}
                  title={t("card.settingsTitle")}
                  className="rounded-lg border border-white/10 p-1.5 text-slate-400 transition-colors hover:border-brand-400/60 hover:text-brand-200"
                >
                  <Settings className="size-3.5" />
                </button>

                <button
                  type="button"
                  onClick={() => onDelete(instance.id)}
                  disabled={isLaunching || isRunning}
                  title={t("card.deleteTitle")}
                  className="rounded-lg border border-white/10 p-1.5 text-slate-400 transition-colors hover:border-red-500/40 hover:text-red-300 disabled:cursor-not-allowed disabled:opacity-40"
                >
                  <Trash2 className="size-3.5" />
                </button>
              </div>
            </article>
          </li>
        );
      })}
    </ul>
  );
}
