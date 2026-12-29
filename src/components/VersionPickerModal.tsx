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
import { useT } from "@/i18n";
import { installProgressText, loaderProgressText } from "@/i18n/progress";
import { useLauncherStore } from "@/store/useLauncherStore";
import type { Language, LoaderKind, VersionType } from "@/types";

/** Seçilebilir mod yükleyicileri (yükleme sırası). */
const LOADERS: { id: LoaderKind; label: string }[] = [
  { id: "vanilla", label: "Vanilla" },
  { id: "fabric", label: "Fabric" },
  { id: "quilt", label: "Quilt" },
  { id: "forge", label: "Forge" },
  { id: "neoforge", label: "NeoForge" },
];

const TYPE_FILTERS = [
  { id: "all", labelKey: "vp.filterAll" },
  { id: "release", labelKey: null },
  { id: "snapshot", labelKey: null },
  { id: "old_beta", labelKey: null },
  { id: "old_alpha", labelKey: null },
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

const formatDate = (value: string, language: Language): string => {
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return value;

  return date.toLocaleDateString(language === "tr" ? "tr-TR" : "en-US", {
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
  const t = useT();
  const language = useLauncherStore((state) => state.language);
  const [query, setQuery] = useState("");
  const [typeFilter, setTypeFilter] = useState<TypeFilterId>("release");
  const [profileName, setProfileName] = useState("");
  const [selectedLoader, setSelectedLoader] = useState<LoaderKind>("vanilla");
  const [loaderVersion, setLoaderVersion] = useState("");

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

  const loaderVersions = useLauncherStore((state) => state.loaderVersions);
  const isLoadingLoaderVersions = useLauncherStore((state) => state.isLoadingLoaderVersions);
  const loaderVersionsError = useLauncherStore((state) => state.loaderVersionsError);
  const loadLoaderVersions = useLauncherStore((state) => state.loadLoaderVersions);
  const clearLoaderVersions = useLauncherStore((state) => state.clearLoaderVersions);
  const loaderProgress = useLauncherStore((state) => state.loaderProgress);
  const clearLoaderProgress = useLauncherStore((state) => state.clearLoaderProgress);

  // Sürüm seçildiğinde yükleyici sürüm listesi yeniden yüklenir.
  useEffect(() => {
    if (!versionDetail) return;
    if (selectedLoader === "vanilla") {
      clearLoaderVersions();
      setLoaderVersion("");
      return;
    }

    setLoaderVersion("");
    void loadLoaderVersions(versionDetail.id, selectedLoader);
  }, [versionDetail?.id, selectedLoader, loadLoaderVersions, clearLoaderVersions]);

  // Yükleyici listesi gelince önerilen/ilk sürümü seç.
  useEffect(() => {
    if (loaderVersions.length === 0) return;
    if (loaderVersion && loaderVersions.some((item) => item.version === loaderVersion)) return;

    const preferred =
      loaderVersions.find((item) => item.recommended === true) ??
      loaderVersions.find((item) => item.stable === true) ??
      loaderVersions[0];

    setLoaderVersion(preferred.version);
  }, [loaderVersions, loaderVersion]);

  // Modal ilk açıldığında manifest yoksa getir (TTL içindeyse önbellekten döner).
  useEffect(() => {
    if (open && !versionManifest && !isLoadingManifest) {
      void loadVersionManifest();
    }
  }, [open, versionManifest, isLoadingManifest, loadVersionManifest]);

  const resetModalState = () => {
    clearVersionDetail();
    clearInstallProgress();
    clearLoaderVersions();
    clearLoaderProgress();
    setProfileName("");
    setSelectedLoader("vanilla");
    setLoaderVersion("");
  };

  const handleClose = () => {
    resetModalState();
    onClose();
  };

  // Escape ile kapat.
  useEffect(() => {
    if (!open) return;

    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        // Kurulum sürerken kazara kapanmayı engelle.
        if (isInstalling) return;
        resetModalState();
        onClose();
      }
    };

    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open, onClose, isInstalling]);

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
            <h2 className="text-sm font-semibold text-slate-100">{t("vp.title")}</h2>
            <p className="text-[11px] text-slate-500">
              {versionManifest
                ? t("vp.summary", {
                    count: versionManifest.versions.length,
                    source:
                      versionManifest.source === "cache"
                        ? t("vp.sourceCache")
                        : t("vp.sourceNetwork"),
                  })
                : t("vp.loadingManifest")}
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
              {t("common.refresh")}
            </button>
            <button
              type="button"
              onClick={handleClose}
              title={t("common.close")}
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
              placeholder={t("vp.searchPlaceholder")}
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
                {filter.labelKey ? t(filter.labelKey) : filter.id}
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
                <p className="text-xs text-slate-400">{t("vp.desktopOnly")}</p>
                <p className="text-[11px] leading-relaxed text-slate-600">
                  {t("vp.desktopOnlyHint1")} <code>npm run tauri:dev</code>{" "}
                  {t("vp.desktopOnlyHint2")}
                </p>
              </div>
            ) : isLoadingManifest && !versionManifest ? (
              <div className="flex h-full items-center justify-center gap-2 text-xs text-slate-500">
                <LoaderCircle className="size-4 animate-spin" />
                {t("vp.listLoading")}
              </div>
            ) : filteredVersions.length === 0 ? (
              <div className="flex h-full flex-col items-center justify-center gap-2 px-6 text-center">
                <Search className="size-6 text-slate-700" />
                <p className="text-xs text-slate-400">{t("vp.noMatch")}</p>
                <p className="text-[11px] text-slate-600">{t("vp.noMatchHint")}</p>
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
                          {formatDate(version.releaseTime, language)}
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
                {t("vp.detailLoading")}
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
                      {versionDetail.versionType ?? t("vp.unknown")}
                    </span>
                    <h3 className="font-mono text-sm font-semibold text-slate-100">
                      {versionDetail.id}
                    </h3>
                  </div>
                  <p className="mt-2 rounded-lg bg-slate-950/50 px-3 py-2 font-mono text-[11px] break-all text-slate-400">
                    {versionDetail.mainClass || t("vp.mainClassMissing")}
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
                        : t("vp.unspecified")}
                    </dd>
                  </div>
                  <div className="flex items-center justify-between gap-3">
                    <dt className="flex items-center gap-1.5 text-slate-500">
                      <Database className="size-3.5" /> {t("vp.clientJar")}
                    </dt>
                    <dd className="font-medium text-slate-200">
                      {formatBytes(versionDetail.downloads.client?.size ?? 0)}
                    </dd>
                  </div>
                  <div className="flex items-center justify-between gap-3">
                    <dt className="flex items-center gap-1.5 text-slate-500">
                      <Package className="size-3.5" /> {t("vp.library")}
                    </dt>
                    <dd className="font-medium text-slate-200">
                      {t("vp.libraryCount", { n: versionDetail.libraries.length })}
                    </dd>
                  </div>
                  <div className="flex items-center justify-between gap-3">
                    <dt className="text-slate-500">{t("vp.assetIndex")}</dt>
                    <dd className="font-mono text-[11px] text-slate-300">
                      {versionDetail.assetIndex?.id ?? versionDetail.assets ?? "legacy"}
                    </dd>
                  </div>
                  <div className="flex items-center justify-between gap-3">
                    <dt className="text-slate-500">{t("vp.argumentsFormat")}</dt>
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
                      <dt className="text-slate-500">{t("vp.baseVersion")}</dt>
                      <dd className="font-mono text-[11px] text-slate-300">
                        {versionDetail.inheritsFrom}
                      </dd>
                    </div>
                  ) : null}
                </dl>

                <p className="rounded-lg border border-dashed border-white/10 px-3 py-2.5 text-[11px] leading-relaxed text-slate-500">
                  {t("vp.detailSaved1")} <code className="text-slate-400">app_cache_dir/versions/</code>{" "}
                  {t("vp.detailSaved2")}
                </p>

                {/* Kurulum */}
                <div className="space-y-2.5 border-t border-white/5 pt-4">
                  <label
                    htmlFor="profile-name"
                    className="block text-[11px] font-medium text-slate-400"
                  >
                    {t("vp.profileName")}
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

                  {/* Mod yükleyicisi seçimi */}
                  <div className="space-y-1.5">
                    <span className="block text-[11px] font-medium text-slate-400">
                      {t("loader.title")}
                    </span>

                    <div className="flex flex-wrap gap-1.5">
                      {LOADERS.map((option) => (
                        <button
                          key={option.id}
                          type="button"
                          onClick={() => setSelectedLoader(option.id)}
                          disabled={isInstalling}
                          className={[
                            "rounded-lg border px-2.5 py-1 text-[11px] font-medium transition-colors disabled:opacity-50",
                            selectedLoader === option.id
                              ? "border-forge-500/50 bg-forge-500/10 text-forge-200"
                              : "border-white/10 text-slate-400 hover:text-slate-200",
                          ].join(" ")}
                        >
                          {option.id === "vanilla" ? t("loader.none") : option.label}
                        </button>
                      ))}
                    </div>

                    {selectedLoader !== "vanilla" ? (
                      <div className="space-y-1.5">
                        <label
                          htmlFor="loader-version"
                          className="block text-[11px] text-slate-400"
                        >
                          {t("loader.versionLabel")}
                        </label>

                        {isLoadingLoaderVersions ? (
                          <p className="flex items-center gap-1.5 text-[11px] text-slate-500">
                            <LoaderCircle className="size-3 animate-spin" />
                            {t("loader.loading")}
                          </p>
                        ) : loaderVersionsError ? (
                          <p className="text-[11px] leading-relaxed text-amber-300/90">
                            {loaderVersionsError}
                          </p>
                        ) : loaderVersions.length === 0 ? (
                          <p className="text-[11px] text-slate-500">{t("loader.empty")}</p>
                        ) : (
                          <select
                            id="loader-version"
                            value={loaderVersion}
                            onChange={(event) => setLoaderVersion(event.target.value)}
                            disabled={isInstalling}
                            className="w-full rounded-lg border border-white/10 bg-slate-950/60 px-3 py-2 text-xs text-slate-100 outline-none transition-colors focus:border-forge-500/60 focus:ring-2 focus:ring-forge-500/20 disabled:opacity-50"
                          >
                            {loaderVersions.map((item) => (
                              <option key={item.version} value={item.version}>
                                {item.version}
                                {item.recommended === true ? ` · ${t("loader.recommended")}` : ""}
                                {item.recommended === false ? ` · ${t("loader.latest")}` : ""}
                                {item.stable === true ? ` · ${t("loader.stable")}` : ""}
                              </option>
                            ))}
                          </select>
                        )}

                        <p className="text-[10px] leading-relaxed text-slate-600">
                          {t("loader.hint")}
                        </p>
                      </div>
                    ) : null}
                  </div>

                  {installProgress ? (
                    <div className="space-y-1.5 rounded-lg border border-white/5 bg-slate-950/40 p-3">
                      <div className="flex items-center justify-between text-[11px]">
                        <span className="flex items-center gap-1.5 text-slate-300">
                          {installProgress.finished ? (
                            <CheckCircle2 className="size-3.5 text-forge-400" />
                          ) : (
                            <LoaderCircle className="size-3.5 animate-spin text-forge-400" />
                          )}
                          {installProgressText(t, installProgress)}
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
                        {t("mods.filesSummary", {
                          completed: installProgress.completedFiles,
                          total: installProgress.totalFiles,
                          downloaded: formatBytes(installProgress.downloadedBytes),
                          totalBytes: formatBytes(installProgress.totalBytes),
                        })}
                        {installProgress.fileName ? ` · ${installProgress.fileName}` : ""}
                      </p>
                    </div>
                  ) : null}

                  {/* Yükleyici kurulum ilerlemesi */}
                  {loaderProgress ? (
                    <div className="space-y-1.5 rounded-lg border border-white/5 bg-slate-950/40 p-3">
                      <div className="flex items-center justify-between gap-2 text-[11px]">
                        <span className="flex min-w-0 items-center gap-1.5 text-slate-300">
                          {loaderProgress.finished ? (
                            <CheckCircle2 className="size-3.5 shrink-0 text-forge-400" />
                          ) : (
                            <LoaderCircle className="size-3.5 shrink-0 animate-spin text-forge-400" />
                          )}
                          <span className="truncate">{loaderProgressText(t, loaderProgress)}</span>
                        </span>
                        <span className="shrink-0 font-mono text-slate-400">
                          {loaderProgress.percent.toFixed(0)}%
                        </span>
                      </div>

                      <div className="h-1.5 w-full overflow-hidden rounded-full bg-white/10">
                        <div
                          className="h-full rounded-full bg-sky-500 transition-[width] duration-200"
                          style={{ width: `${loaderProgress.percent}%` }}
                        />
                      </div>

                      {loaderProgress.totalFiles > 0 ? (
                        <p className="truncate font-mono text-[10px] text-slate-600">
                          {t("loader.fileNote", {
                            completed: loaderProgress.completedFiles,
                            total: loaderProgress.totalFiles,
                            downloaded: formatBytes(loaderProgress.downloadedBytes),
                            totalBytes: formatBytes(loaderProgress.totalBytes),
                          })}
                          {loaderProgress.fileName ? ` · ${loaderProgress.fileName}` : ""}
                        </p>
                      ) : null}
                    </div>
                  ) : null}

                  <div className="flex gap-2">
                    <button
                      type="button"
                      onClick={() =>
                        void installVersion(
                          versionDetail.id,
                          profileName || versionDetail.id,
                          selectedLoader !== "vanilla" && loaderVersion
                            ? { loader: selectedLoader, loaderVersion }
                            : undefined,
                        )
                      }
                      disabled={
                        isInstalling ||
                        (selectedLoader !== "vanilla" &&
                          (!loaderVersion || isLoadingLoaderVersions))
                      }
                      className="flex flex-1 items-center justify-center gap-2 rounded-lg bg-forge-500 px-4 py-2.5 text-xs font-semibold text-slate-950 transition-colors hover:bg-forge-400 disabled:cursor-not-allowed disabled:bg-slate-700 disabled:text-slate-400"
                    >
                      {isInstalling ? (
                        <>
                          <LoaderCircle className="size-4 animate-spin" />
                          {t("vp.installing")}
                        </>
                      ) : (
                        <>
                          <DownloadCloud className="size-4" />
                          {t("vp.install")}
                        </>
                      )}
                    </button>

                    {isInstalling ? (
                      <button
                        type="button"
                        onClick={() => void cancelInstall()}
                        className="rounded-lg border border-red-500/30 px-3 py-2.5 text-xs font-medium text-red-300 transition-colors hover:bg-red-500/10"
                      >
                        {t("common.cancel")}
                      </button>
                    ) : null}
                  </div>

                  <p className="text-[10px] leading-relaxed text-slate-600">
                    {t("vp.installHint")}
                  </p>
                </div>
              </div>
            ) : (
              <div className="flex h-full flex-col items-center justify-center gap-2 px-6 text-center">
                <Package className="size-6 text-slate-700" />
                <p className="text-xs text-slate-400">{t("vp.selectVersion")}</p>
                <p className="text-[11px] leading-relaxed text-slate-600">
                  {t("vp.selectVersionHint1")} <code>version.json</code>{" "}
                  {t("vp.selectVersionHint2")}
                </p>
              </div>
            )}
          </aside>
        </div>
      </div>
    </div>
  );
}
