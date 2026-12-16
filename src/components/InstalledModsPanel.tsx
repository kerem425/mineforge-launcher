import { useEffect } from "react";
import { FolderOpen, LoaderCircle, Package, Power, RefreshCw, Trash2 } from "lucide-react";
import { useLauncherStore } from "@/store/useLauncherStore";
import type { Instance } from "@/types";

const formatBytes = (bytes: number): string => {
  if (!bytes) return "0 B";

  const units = ["B", "KB", "MB", "GB"];
  const exponent = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1);

  return `${(bytes / 1024 ** exponent).toFixed(exponent === 0 ? 0 : 1)} ${units[exponent]}`;
};

const formatDate = (value: string | null): string => {
  if (!value) return "—";

  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return "—";

  return date.toLocaleDateString("tr-TR", {
    day: "2-digit",
    month: "short",
    year: "numeric",
  });
};

interface InstalledModsPanelProps {
  profile: Instance | null;
}

export default function InstalledModsPanel({ profile }: InstalledModsPanelProps) {
  const instanceMods = useLauncherStore((state) => state.instanceMods);
  const isLoadingMods = useLauncherStore((state) => state.isLoadingMods);
  const loadInstanceMods = useLauncherStore((state) => state.loadInstanceMods);
  const toggleMod = useLauncherStore((state) => state.toggleMod);
  const deleteMod = useLauncherStore((state) => state.deleteMod);
  const openInstanceFolder = useLauncherStore((state) => state.openInstanceFolder);

  const profileId = profile?.id ?? null;

  // Profil değiştiğinde ya da sekmeye geçildiğinde modları yükle.
  useEffect(() => {
    if (profileId) void loadInstanceMods(profileId);
  }, [profileId, loadInstanceMods]);

  if (!profile) {
    return (
      <div className="rounded-2xl border border-dashed border-white/10 bg-white/[0.02] px-6 py-14 text-center">
        <Package className="mx-auto size-8 text-slate-700" />
        <p className="mt-3 text-sm font-medium text-slate-300">Profil seçin</p>
        <p className="mx-auto mt-1 max-w-sm text-xs leading-relaxed text-slate-500">
          Kurulu modları görmek için önce Kütüphane sayfasından bir sürüm kurun.
        </p>
      </div>
    );
  }

  const enabledCount = instanceMods.filter((mod) => mod.enabled).length;

  return (
    <section className="space-y-3">
      <div className="flex flex-wrap items-center gap-3">
        <p className="text-xs text-slate-500">
          <span className="font-semibold text-slate-300">{instanceMods.length}</span> mod ·{" "}
          <span className="text-forge-300">{enabledCount} etkin</span>
          {instanceMods.length - enabledCount > 0
            ? ` · ${instanceMods.length - enabledCount} devre dışı`
            : ""}
        </p>

        <div className="ml-auto flex items-center gap-2">
          <button
            type="button"
            onClick={() => void openInstanceFolder(profile.id, "mods")}
            className="flex items-center gap-1.5 rounded-lg border border-white/10 px-3 py-1.5 text-[11px] font-medium text-slate-300 transition-colors hover:border-forge-500/40 hover:text-forge-300"
          >
            <FolderOpen className="size-3.5" />
            mods klasörünü aç
          </button>

          <button
            type="button"
            onClick={() => void loadInstanceMods(profile.id)}
            disabled={isLoadingMods}
            className="flex items-center gap-1.5 rounded-lg border border-white/10 px-3 py-1.5 text-[11px] font-medium text-slate-300 transition-colors hover:border-forge-500/40 hover:text-forge-300 disabled:opacity-50"
          >
            <RefreshCw className={isLoadingMods ? "size-3.5 animate-spin" : "size-3.5"} />
            Yenile
          </button>
        </div>
      </div>

      {isLoadingMods && instanceMods.length === 0 ? (
        <div className="flex items-center gap-2 rounded-xl border border-white/5 bg-white/[0.02] px-4 py-10 text-xs text-slate-500">
          <LoaderCircle className="size-4 animate-spin" />
          Kurulu modlar taranıyor...
        </div>
      ) : instanceMods.length === 0 ? (
        <div className="rounded-2xl border border-dashed border-white/10 bg-white/[0.02] px-6 py-14 text-center">
          <Package className="mx-auto size-8 text-slate-700" />
          <p className="mt-3 text-sm font-medium text-slate-300">Bu profilde kurulu mod yok</p>
          <p className="mx-auto mt-1 max-w-sm text-xs leading-relaxed text-slate-500">
            "Keşfet" sekmesinden mod kurun veya Kütüphane'den bir <code>.mrpack</code> mod paketi içe
            aktarın.
          </p>
        </div>
      ) : (
        <ul className="space-y-2">
          {instanceMods.map((mod) => (
            <li
              key={mod.fileName}
              className="flex items-center gap-3 rounded-xl border border-white/5 bg-white/[0.03] px-4 py-3"
            >
              <div
                className={[
                  "grid size-9 shrink-0 place-items-center rounded-lg",
                  mod.enabled ? "bg-forge-500/15 text-forge-300" : "bg-slate-800 text-slate-600",
                ].join(" ")}
              >
                <Package className="size-4" />
              </div>

              <div className="min-w-0 flex-1">
                <p
                  className={[
                    "truncate text-sm font-medium",
                    mod.enabled ? "text-slate-100" : "text-slate-500 line-through",
                  ].join(" ")}
                >
                  {mod.modName}
                </p>
                <p className="truncate font-mono text-[10px] text-slate-600">
                  {mod.fileName} · {formatBytes(mod.size)} · {formatDate(mod.modifiedAt)}
                </p>
              </div>

              <button
                type="button"
                role="switch"
                aria-checked={mod.enabled}
                onClick={() => void toggleMod(profile.id, mod.fileName, !mod.enabled)}
                title={mod.enabled ? "Modu devre dışı bırak" : "Modu etkinleştir"}
                className={[
                  "flex items-center gap-1.5 rounded-lg border px-2.5 py-1.5 text-[11px] font-medium transition-colors",
                  mod.enabled
                    ? "border-forge-500/40 bg-forge-500/10 text-forge-300"
                    : "border-white/10 text-slate-500 hover:text-slate-300",
                ].join(" ")}
              >
                <Power className="size-3.5" />
                {mod.enabled ? "Etkin" : "Kapalı"}
              </button>

              <button
                type="button"
                onClick={() => void deleteMod(profile.id, mod.fileName)}
                title="Modu sil"
                className="rounded-lg border border-white/10 p-1.5 text-slate-500 transition-colors hover:border-red-500/30 hover:text-red-400"
              >
                <Trash2 className="size-3.5" />
              </button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
