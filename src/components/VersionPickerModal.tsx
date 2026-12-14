import { useEffect, useMemo, useState } from "react";
import {
  CheckCircle2,
  Coffee,
  Database,
  DownloadCloud,
  LoaderCircle,
  Package,
  RefreshCw,
  Search,
  X,
} from "lucide-react";
import { useLauncherStore } from "@/store/useLauncherStore";
import type { VersionType } from "@/types";

const TYPE_FILTERS = [
  { id: "all", label: "Tümü" },
  { id: "release", label: "Release" },
  { id: "snapshot", label: "Snapshot" },
  { id: "old_beta", label: "Old Beta" },
  { id: "old_alpha", label: "Old Alpha" },
] as const;

type TypeFilterId = (typeof TYPE_FILTERS)[number]["id"];

const TYPE_BADGES: Record<string, string> = {
  release: "bg-forge-500/15 text-forge-300",
  snapshot: "bg-amber-500/15 text-amber-300",
  old_beta: "bg-sky-500/15 text-sky-300",
  old_alpha: "bg-violet-500/15 text-violet-300",
};

const typeBadgeClass = (versionType: VersionType): string =>
  TYPE_BADGES[versionType] ?? "bg-slate-500/15 text-slate-300";

const formatBytes = (bytes: number): string => {
  if (!bytes) return "—";

  const units = ["B", "KB", "MB", "GB"];
  const exponent = Math.min(
    Math.floor(Math.log(bytes) / Math.log(1024)),
    units.length - 1,
  );

  return `${(bytes / 1024 ** exponent).toFixed(exponent === 0 ? 0 : 1)} ${units[exponent]}`;
};

const formatDate = (value: string): string => {
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return value;

  return date.toLocaleDateString("tr-TR", {
    day: "2-digit",
    month: "short",
    year: "numeric",
  });
};

interface VersionPickerModalProps {
  open: boolean;
  onClose: () => void;
}

/** `npm run dev` (tarayıcı) modunda Rust komutları yoktur. */
const isDesktopRuntime = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export default function VersionPickerModal({ open, onClose }: VersionPickerModalProps) {
  const [query, setQuery] = useState("");
  const [typeFilter, setTypeFilter] = useState<TypeFilterId>("release");
  const [profileName, setProfileName] = useState("");

  const versionManifest = useLauncherStore((state) => state.versionManifest);
  const isLoadingManifest = useLauncherStore((state) => state.isLoadingManifest);
  const loadVersionManifest = useLauncherStore((state) => state.loadVersionManifest);

  const selectedVersionId = useLauncherStore((state) => state.selectedVersionId);
  const versionDetail = useLauncherStore((state) => state.versionDetail);
  const isLoadingDetail = useLauncherStore((state) => state.isLoadingDetail);
  const loadVersionDetail = useLauncherStore((state) => state.loadVersionDetail);
  const clearVersionDetail = useLauncherStore((state) => state.clearVersionDetail);

  const installProgress = useLauncherStore((state) => state.installProgress);
  const isInstalling = useLauncherStore((state) => state.isInstalling);
  const installVersion = useLauncherStore((state) => state.installVersion);
  const cancelInstall = useLauncherStore((state) => state.cancelInstall);
  const clearInstallProgress = useLauncherStore((state) => state.clearInstallProgress);

  // Modal ilk açıldığında manifest yoksa getir (TTL içindeyse önbellekten döner).
  useEffect(() => {
    if (open && !versionManifest && !isLoadingManifest) {
      void loadVersionManifest();
    }
  }, [open, versionManifest, isLoadingManifest, loadVersionManifest]);

  const handleClose = () => {
    clearVersionDetail();
    clearInstallProgress();
    setProfileName("");
    onClose();
  };

  // Escape ile kapat.
  useEffect(() => {
    if (!open) return;

    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        // Kurulum sürerken kazara kapanmayı engelle.
        if (isInstalling) return;
        clearVersionDetail();
        clearInstallProgress();
        setProfileName("");
        onClose();
      }
    };

    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [open, onClose, clearVersionDetail, clearInstallProgress, isInstalling]);

  const filteredVersions = useMemo(() => {
    if (!versionManifest) return [];

    const needle = query.trim().toLowerCase();

    return versionManifest.versions
      .filter((version) => {
        const matchesType = typeFilter === "all" || version.versionType === typeFilter;
        const matchesQuery = !needle || version.id.toLowerCase().includes(needle);

        return matchesType && matchesQuery;
      })
      .slice(0, 300);
  }, [versionManifest, query, typeFilter]);

  if (!open) return null;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/80 p-4 backdrop-blur-sm">
      <div className="flex h-[90vh] w-full max-w-5xl flex-col overflow-hidden rounded-2xl border border-white/10 bg-surface-800 shadow-2xl">
        {/* Başlık */}
        <header className="flex items-center gap-3 border-b border-white/5 px-5 py-4">
          <div className="grid size-9 place-items-center rounded-lg bg-forge-500/15 text-forge-300">
            <Package className="size-4" />
          </div>
          <div>
            <h2 className="text-sm font-semibold text-slate-100">Sürüm ekle</h2>
            <p className="text-[11px] text-slate-500">
              {versionManifest
                ? `${versionManifest.versions.length} sürüm · kaynak: ${
                    versionManifest.source === "cache" ? "önbellek" : "ağ"
                  }`
                : "Mojang manifesti yükleniyor..."}
            </p>
          </div>

          <div className="ml-auto flex items-center gap-2">
            <button
              type="button"
              onClick={() => void loadVersionManifest(true)}
              disabled={isLoadingManifest}
              className="flex items-center gap-2 rounded-lg border border-white/10 px-3 py-1.5 text-xs font-medium text-slate-300 transition-colors hover:border-forge-500/40 hover:text-forge-300 disabled:opacity-50"
            >
              <RefreshCw className={isLoadingManifest ? "size-3.5 animate-spin" : "size-3.5"} />
              Yenile
            </button>
            <button
              type="button"
              onClick={handleClose}
              title="Kapat"
              className="rounded-lg p-1.5 text-slate-500 transition-colors hover:bg-white/5 hover:text-slate-200"
            >
              <X className="size-4" />
            </button>
          </div>
        </header>

        {/* Arama + tür filtresi */}
        <div className="space-y-3 border-b border-white/5 px-5 py-3">
          <div className="relative">
            <Search className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-slate-500" />
            <input
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              placeholder="Sürüm ara: 1.21.4, 1.8.9, 24w45a..."
              spellCheck={false}
              className="w-full rounded-lg border border-white/10 bg-slate-950/60 py-2 pr-3 pl-9 text-sm text-slate-100 outline-none transition-colors placeholder:text-slate-600 focus:border-forge-500/60 focus:ring-2 focus:ring-forge-500/20"
            />
          </div>

          <div className="flex flex-wrap gap-1.5">
            {TYPE_FILTERS.map((filter) => (
              <button
                key={filter.id}
                type="button"
                onClick={() => setTypeFilter(filter.id)}
                className={[
                  "rounded-full px-3 py-1 text-[11px] font-medium transition-colors",
                  typeFilter === filter.id
                    ? "bg-forge-500/20 text-forge-200"
                    : "bg-white/5 text-slate-400 hover:bg-white/10 hover:text-slate-200",
                ].join(" ")}
              >
                {filter.label}
              </button>
            ))}
          </div>
        </div>

        {/* Liste + detay */}
        <div className="grid min-h-0 flex-1 lg:grid-cols-[1.1fr_1fr]">
          <div className="min-h-0 overflow-y-auto border-r border-white/5">
            {!isDesktopRuntime() ? (
              <div className="flex h-full flex-col items-center justify-center gap-2 px-6 text-center">
                <Package className="size-6 text-slate-700" />
                <p className="text-xs text-slate-400">Yalnızca masaüstü uygulamasında</p>
                <p className="text-[11px] leading-relaxed text-slate-600">
                  Mojang manifesti Rust tarafında indirilir. <code>npm run tauri:dev</code> ile
                  başlatın.
                </p>
              </div>
            ) : isLoadingManifest && !versionManifest ? (
              <div className="flex h-full items-center justify-center gap-2 text-xs text-slate-500">
                <LoaderCircle className="size-4 animate-spin" />
                Sürüm listesi yükleniyor...
              </div>
            ) : filteredVersions.length === 0 ? (
              <div className="flex h-full flex-col items-center justify-center gap-2 px-6 text-center">
                <Search className="size-6 text-slate-700" />
                <p className="text-xs text-slate-400">Eşleşen sürüm bulunamadı</p>
                <p className="text-[11px] text-slate-600">Farklı bir arama veya tür filtresi deneyin.</p>
              </div>
            ) : (
              <ul className="divide-y divide-white/5">
                {filteredVersions.map((version) => {
                  const isSelected = selectedVersionId === version.id;

                  return (
                    <li key={version.id}>
                      <button
                        type="button"
                        onClick={() => void loadVersionDetail(version.id)}
                        className={[
                          "flex w-full items-center gap-3 px-4 py-2.5 text-left transition-colors",
                          isSelected ? "bg-forge-500/10" : "hover:bg-white/5",
                        ].join(" ")}
                      >
                        <span
                          className={`shrink-0 rounded-full px-2 py-0.5 text-[10px] font-semibold ${typeBadgeClass(
                            version.versionType,
                          )}`}
                        >
                          {version.versionType}
                        </span>
                        <span className="font-mono text-xs text-slate-200">{version.id}</span>
                        <span className="ml-auto text-[10px] text-slate-600">
                          {formatDate(version.releaseTime)}
                        </span>
                        {isSelected && isLoadingDetail ? (
                          <LoaderCircle className="size-3.5 shrink-0 animate-spin text-forge-400" />
                        ) : null}
                      </button>
                    </li>
                  );
                })}
              </ul>
            )}
          </div>

          {/* Seçili sürüm detayı */}
          <aside className="min-h-0 overflow-y-auto p-5">
            {isLoadingDetail ? (
              <div className="flex h-full items-center justify-center gap-2 text-xs text-slate-500">
                <LoaderCircle className="size-4 animate-spin" />
                Sürüm detayı indiriliyor (SHA1 doğrulamalı)...
              </div>
            ) : versionDetail ? (
              <div className="space-y-5">
                <div>
                  <div className="flex items-center gap-2">
                    <span
                      className={`rounded-full px-2 py-0.5 text-[10px] font-semibold ${typeBadgeClass(
                        versionDetail.versionType ?? "release",
                      )}`}
                    >
                      {versionDetail.versionType ?? "bilinmiyor"}
                    </span>
                    <h3 className="font-mono text-sm font-semibold text-slate-100">
                      {versionDetail.id}
                    </h3>
                  </div>
                  <p className="mt-2 rounded-lg bg-slate-950/50 px-3 py-2 font-mono text-[11px] break-all text-slate-400">
                    {versionDetail.mainClass || "mainClass tanımlı değil"}
                  </p>
                </div>

                <dl className="space-y-2.5 text-xs">
                  <div className="flex items-center justify-between gap-3">
                    <dt className="flex items-center gap-1.5 text-slate-500">
                      <Coffee className="size-3.5" /> Java
                    </dt>
                    <dd className="font-medium text-slate-200">
                      {versionDetail.javaVersion?.majorVersion
                        ? `Java ${versionDetail.javaVersion.majorVersion}`
                        : "Belirtilmemiş"}
                    </dd>
                  </div>
                  <div className="flex items-center justify-between gap-3">
                    <dt className="flex items-center gap-1.5 text-slate-500">
                      <Database className="size-3.5" /> Client jar
                    </dt>
                    <dd className="font-medium text-slate-200">
                      {formatBytes(versionDetail.downloads.client?.size ?? 0)}
                    </dd>
                  </div>
                  <div className="flex items-center justify-between gap-3">
                    <dt className="flex items-center gap-1.5 text-slate-500">
                      <Package className="size-3.5" /> Kütüphane
                    </dt>
                    <dd className="font-medium text-slate-200">
                      {versionDetail.libraries.length} adet
                    </dd>
                  </div>
                  <div className="flex items-center justify-between gap-3">
                    <dt className="text-slate-500">Asset indeksi</dt>
                    <dd className="font-mono text-[11px] text-slate-300">
                      {versionDetail.assetIndex?.id ?? versionDetail.assets ?? "legacy"}
                    </dd>
                  </div>
                  <div className="flex items-center justify-between gap-3">
                    <dt className="text-slate-500">Argüman biçimi</dt>
                    <dd className="text-[11px] text-slate-300">
                      {versionDetail.arguments
                        ? "arguments (1.13+)"
                        : versionDetail.minecraftArguments
                          ? "minecraftArguments (legacy)"
                          : "—"}
                    </dd>
                  </div>
                  {versionDetail.inheritsFrom ? (
                    <div className="flex items-center justify-between gap-3">
                      <dt className="text-slate-500">Temel sürüm</dt>
                      <dd className="font-mono text-[11px] text-slate-300">
                        {versionDetail.inheritsFrom}
                      </dd>
                    </div>
                  ) : null}
                </dl>

                <p className="rounded-lg border border-dashed border-white/10 px-3 py-2.5 text-[11px] leading-relaxed text-slate-500">
                  Sürüm detayı <code className="text-slate-400">app_cache_dir/versions/</code> altına
                  SHA1 doğrulanarak kaydedildi.
                </p>

                {/* Kurulum */}
                <div className="space-y-2.5 border-t border-white/5 pt-4">
                  <label
                    htmlFor="profile-name"
                    className="block text-[11px] font-medium text-slate-400"
                  >
                    Profil adı
                  </label>
                  <input
                    id="profile-name"
                    value={profileName}
                    onChange={(event) => setProfileName(event.target.value)}
                    placeholder={versionDetail.id}
                    maxLength={48}
                    disabled={isInstalling}
                    spellCheck={false}
                    className="w-full rounded-lg border border-white/10 bg-slate-950/60 px-3 py-2 text-xs text-slate-100 outline-none transition-colors placeholder:text-slate-600 focus:border-forge-500/60 focus:ring-2 focus:ring-forge-500/20 disabled:opacity-50"
                  />

                  {installProgress ? (
                    <div className="space-y-1.5 rounded-lg border border-white/5 bg-slate-950/40 p-3">
                      <div className="flex items-center justify-between text-[11px]">
                        <span className="flex items-center gap-1.5 text-slate-300">
                          {installProgress.finished ? (
                            <CheckCircle2 className="size-3.5 text-forge-400" />
                          ) : (
                            <LoaderCircle className="size-3.5 animate-spin text-forge-400" />
                          )}
                          {installProgress.message}
                        </span>
                        <span className="font-mono text-slate-400">
                          {installProgress.percent.toFixed(1)}%
                        </span>
                      </div>

                      <div className="h-1.5 w-full overflow-hidden rounded-full bg-white/10">
                        <div
                          className="h-full rounded-full bg-forge-500 transition-[width] duration-200"
                          style={{ width: `${installProgress.percent}%` }}
                        />
                      </div>

                      <p className="truncate font-mono text-[10px] text-slate-600">
                        {installProgress.completedFiles}/{installProgress.totalFiles} dosya ·{" "}
                        {formatBytes(installProgress.downloadedBytes)} /{" "}
                        {formatBytes(installProgress.totalBytes)}
                        {installProgress.fileName ? ` · ${installProgress.fileName}` : ""}
                      </p>
                    </div>
                  ) : null}

                  <div className="flex gap-2">
                    <button
                      type="button"
                      onClick={() =>
                        void installVersion(versionDetail.id, profileName || versionDetail.id)
                      }
                      disabled={isInstalling}
                      className="flex flex-1 items-center justify-center gap-2 rounded-lg bg-forge-500 px-4 py-2.5 text-xs font-semibold text-slate-950 transition-colors hover:bg-forge-400 disabled:cursor-not-allowed disabled:bg-slate-700 disabled:text-slate-400"
                    >
                      {isInstalling ? (
                        <>
                          <LoaderCircle className="size-4 animate-spin" />
                          Kuruluyor...
                        </>
                      ) : (
                        <>
                          <DownloadCloud className="size-4" />
                          Bu sürümü kur
                        </>
                      )}
                    </button>

                    {isInstalling ? (
                      <button
                        type="button"
                        onClick={() => void cancelInstall()}
                        className="rounded-lg border border-red-500/30 px-3 py-2.5 text-xs font-medium text-red-300 transition-colors hover:bg-red-500/10"
                      >
                        İptal
                      </button>
                    ) : null}
                  </div>

                  <p className="text-[10px] leading-relaxed text-slate-600">
                    Kütüphaneler, client jar, asset'ler ve natives SHA1 doğrulanarak indirilir; profil
                    klasörü (<code className="text-slate-500">mods</code>,{" "}
                    <code className="text-slate-500">saves</code>...) otomatik hazırlanır.
                  </p>
                </div>
              </div>
            ) : (
              <div className="flex h-full flex-col items-center justify-center gap-2 px-6 text-center">
                <Package className="size-6 text-slate-700" />
                <p className="text-xs text-slate-400">Bir sürüm seçin</p>
                <p className="text-[11px] leading-relaxed text-slate-600">
                  Sol listeden sürüm seçtiğinizde <code>version.json</code> indirilip
                  çözümlenecek.
                </p>
              </div>
            )}
          </aside>
        </div>
      </div>
    </div>
  );
}
