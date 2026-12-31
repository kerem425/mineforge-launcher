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
  vanilla: "bg-slate-500/15 text-slate-300",
  fabric: "bg-amber-500/15 text-amber-300",
  forge: "bg-sky-500/15 text-sky-300",
  neoforge: "bg-violet-500/15 text-violet-300",
  quilt: "bg-pink-500/15 text-pink-300",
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

interface InstanceCardProps {
  instance: Instance;
  isLaunching?: boolean;
  isRunning?: boolean;
  onLaunch: (instanceId: string) => void;
  onDelete: (instanceId: string) => void;
  onSettings: (instance: Instance) => void;
  onOpenFolder: (instanceId: string) => void;
}

export default function InstanceCard({
  instance,
  isLaunching = false,
  isRunning = false,
  onLaunch,
  onDelete,
  onSettings,
  onOpenFolder,
}: InstanceCardProps) {
  const t = useT();
  const language = useLauncherStore((state) => state.language);

  return (
    <article className="group relative overflow-hidden rounded-2xl border border-white/5 bg-white/[0.03] p-5 transition-colors hover:border-brand-500/40 hover:bg-white/[0.05]">
      <div className="flex items-start justify-between gap-3">
        <div>
          <h3 className="text-base font-semibold text-slate-100">{instance.name}</h3>
          <p className="mt-0.5 font-mono text-xs text-slate-500">
            {instance.mcVersion}
            {instance.loaderVersion ? ` · ${instance.loaderVersion}` : ""}
            {" · "}
            {instance.memoryMb} MB
          </p>
        </div>
        <span
          className={`rounded-full px-2.5 py-1 text-[11px] font-semibold ${LOADER_STYLES[instance.loader]}`}
        >
          {LOADER_LABELS[instance.loader]}
        </span>
      </div>

      <p className="mt-4 flex items-center gap-1.5 text-[11px] text-slate-500">
        <Clock3 className="size-3.5" />
        {formatDate(instance.lastPlayedAt, language, t)}
        {isRunning ? (
          <span className="ml-auto flex items-center gap-1 text-forge-300">
            <span className="size-1.5 animate-pulse rounded-full bg-forge-400" />
            {t("card.running")}
          </span>
        ) : null}
      </p>

      <div className="mt-4 flex items-center gap-2">
        <button
          type="button"
          onClick={() => onLaunch(instance.id)}
          disabled={isLaunching || isRunning}
          title={t("card.playTitle", { name: instance.name })}
          className="flex flex-1 items-center justify-center gap-2 rounded-lg bg-forge-500/90 px-3 py-2 text-sm font-semibold text-slate-950 transition-colors hover:bg-forge-400 disabled:cursor-not-allowed disabled:bg-slate-700/80 disabled:text-slate-400"
        >
          {isLaunching ? (
            <>
              <LoaderCircle className="size-4 animate-spin" />
              {t("card.launching")}
            </>
          ) : isRunning ? (
            <>
              <LoaderCircle className="size-4 animate-spin" />
              {t("card.running")}
            </>
          ) : (
            <>
              <Play className="size-4" />
              {t("card.play")}
            </>
          )}
        </button>

        <button
          type="button"
          onClick={() => onOpenFolder(instance.id)}
          title={t("card.openFolderTitle")}
          className="rounded-lg border border-white/10 p-2 text-slate-500 transition-colors hover:border-brand-500/50 hover:text-brand-200"
        >
          <FolderOpen className="size-4" />
        </button>

        <button
          type="button"
          onClick={() => onSettings(instance)}
          title={t("card.settingsTitle")}
          className="rounded-lg border border-white/10 p-2 text-slate-500 transition-colors hover:border-brand-500/50 hover:text-brand-200"
        >
          <Settings className="size-4" />
        </button>

        <button
          type="button"
          onClick={() => onDelete(instance.id)}
          disabled={isLaunching || isRunning}
          title={t("card.deleteTitle")}
          className="rounded-lg border border-white/10 p-2 text-slate-500 transition-colors hover:border-red-500/30 hover:text-red-400 disabled:cursor-not-allowed disabled:opacity-50"
        >
          <Trash2 className="size-4" />
        </button>
      </div>
    </article>
  );
}

