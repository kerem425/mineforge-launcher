import { useEffect, useMemo, useState } from "react";
import {
  AlertTriangle,
  Boxes,
  CheckCircle2,
  DownloadCloud,
  ExternalLink,
  Layers,
  LoaderCircle,
  Package,
  Search,
  Sparkles,
  User,
  X,
} from "lucide-react";
import { useLauncherStore } from "@/store/useLauncherStore";
import InstalledModsPanel from "@/components/InstalledModsPanel";
import { useT } from "@/i18n";
import { modProgressText, mrpackProgressText } from "@/i18n/progress";
import { noticeText } from "@/i18n/notice";
import type { Instance, Language, ModrinthVersion } from "@/types";

/** Vanilla profil için Modrinth yükleyici filtresi uygulanmaz. */
const loaderFilter = (profile: Instance): string | null =>
  profile.loader === "vanilla" ? null : profile.loader;

const VERSION_BADGES: Record<string, string> = {
  release: "bg-forge-500/15 text-forge-300",
  beta: "bg-amber-500/15 text-amber-300",
  alpha: "bg-red-500/15 text-red-300",
};

const versionBadgeClass = (versionType: string): string =>
  VERSION_BADGES[versionType] ?? "bg-slate-500/15 text-slate-300";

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

/** Sürümün indirilecek ana dosyasını seçer (Rust `pick_primary_file` ile aynı sıra). */
const primaryFile = (version: ModrinthVersion) =>
  version.files.find((file) => file.primary) ??
  version.files.find((file) => file.filename.toLowerCase().endsWith(".jar")) ??
  version.files[0] ??
  null;

export default function ModsPage() {
  const t = useT();
  const language = useLauncherStore((state) => state.language);
  const [query, setQuery] = useState("sodium");
  const [profileId, setProfileId] = useState("");
  const [tab, setTab] = useState<"discover" | "installed">("discover");
  const [projectType, setProjectType] = useState<"mod" | "modpack">("mod");

  const searchMods = useLauncherStore((state) => state.searchMods);
  const results = useLauncherStore((state) => state.modrinthResults);
  const isSearching = useLauncherStore((state) => state.isSearchingMods);

  const instances = useLauncherStore((state) => state.instances);

  const modProject = useLauncherStore((state) => state.modProject);
  const modVersions = useLauncherStore((state) => state.modVersions);
  const isLoadingModProject = useLauncherStore((state) => state.isLoadingModProject);
  const isLoadingModVersions = useLauncherStore((state) => state.isLoadingModVersions);
  const selectedModVersionId = useLauncherStore((state) => state.selectedModVersionId);
  const isInstallingMod = useLauncherStore((state) => state.isInstallingMod);
  const modInstallProgress = useLauncherStore((state) => state.modInstallProgress);
  const lastModInstall = useLauncherStore((state) => state.lastModInstall);
  const loadModProject = useLauncherStore((state) => state.loadModProject);
  const selectModVersion = useLauncherStore((state) => state.selectModVersion);
  const installMod = useLauncherStore((state) => state.installMod);
  const clearModProject = useLauncherStore((state) => state.clearModProject);

  const isInstallingModpack = useLauncherStore((state) => state.isInstallingModpack);
  const installModpackVersion = useLauncherStore((state) => state.installModpackVersion);
  const mrpackProgress = useLauncherStore((state) => state.mrpackProgress);
  const lastMrpackImport = useLauncherStore((state) => state.lastMrpackImport);

  // Varsayılan hedef profil: listedeki ilk profil.
  useEffect(() => {
    if (instances.length === 0) return;
    if (!profileId || !instances.some((instance) => instance.id === profileId)) {
      setProfileId(instances[0].id);
    }
  }, [instances, profileId]);

  const selectedProfile = useMemo(
    () => instances.find((instance) => instance.id === profileId) ?? null,
    [instances, profileId],
  );

  const selectedVersion = useMemo(
    () => modVersions.find((version) => version.id === selectedModVersionId) ?? null,
    [modVersions, selectedModVersionId],
  );

  const selectedFile = useMemo(
    () => (selectedVersion ? primaryFile(selectedVersion) : null),
    [selectedVersion],
  );

  const requiredDeps = useMemo(
    () =>
      selectedVersion
        ? selectedVersion.dependencies.filter(
            (dependency) => dependency.dependencyType === "required",
          )
        : [],
    [selectedVersion],
  );

  const handleSearch = async (event: React.FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (!query.trim()) return;
    await searchMods(query.trim(), projectType);
  };

  const handleOpenProject = async (projectId: string) => {
    await loadModProject(
      projectId,
      selectedProfile?.mcVersion ?? null,
      selectedProfile ? loaderFilter(selectedProfile) : null,
    );
  };

  const handleProfileChange = (nextProfileId: string) => {
    setProfileId(nextProfileId);

    // Açık bir mod varsa sürüm listesi yeni profile göre yenilenir.
    const profile = instances.find((instance) => instance.id === nextProfileId);
    if (modProject && profile) {
      void loadModProject(modProject.id, profile.mcVersion, loaderFilter(profile));
    }
  };

  const handleInstall = async () => {
    if (!modProject) return;

    // Mod paketi: yeni profil oluşturulur (mevcut profil gerekmez).
    if (projectType === "modpack") {
      await installModpackVersion(modProject.id, selectedModVersionId);
      return;
    }

    if (!selectedProfile) return;
    await installMod(selectedProfile.id, modProject.id, selectedModVersionId);
  };

  return (
    <div className="animate-fade-up space-y-5">
      <header className="mf-hero relative overflow-hidden rounded-[22px] px-7 py-6">
        <div className="relative z-10 flex flex-wrap items-end justify-between gap-4">
          <div>
            <p className="text-[11px] font-semibold tracking-[0.35em] text-brand-200/90 uppercase">
              {t("mods.kicker")}
            </p>
            <h1 className="mt-2 text-3xl font-bold tracking-tight text-white">
              {t("mods.title")}
            </h1>
            <p className="mt-1.5 max-w-2xl text-xs leading-relaxed text-slate-300/85">
              {t("mods.subtitle")}
            </p>
          </div>
          <span className="rounded-full border border-white/15 bg-white/10 px-3 py-1.5 text-[11px] text-brand-100 backdrop-blur">
            {t("topbar.profiles", { count: instances.length })}
          </span>
        </div>
      </header>

      {/* Hedef profil seçimi */}
      <section className="mf-panel px-4 py-3">
        <div className="flex flex-wrap items-center gap-3">
          <div className="grid size-9 place-items-center rounded-lg bg-forge-500/15 text-forge-300">
            <Boxes className="size-4" />
          </div>
          <div className="min-w-0">
            <p className="text-xs font-semibold text-slate-200">{t("mods.targetProfile")}</p>
            <p className="text-[11px] text-slate-500">{t("mods.targetProfileDesc")}</p>
          </div>

          {instances.length === 0 ? (
            <p className="ml-auto text-[11px] text-amber-300/90">{t("common.noProfile")}</p>
          ) : (
            <select
              value={profileId}
              onChange={(event) => handleProfileChange(event.target.value)}
              className="ml-auto rounded-xl border border-white/10 bg-white/[0.04] px-3 py-2 text-xs text-slate-100 outline-none transition-colors focus:border-brand-500/60 focus:ring-2 focus:ring-brand-500/20"
            >
              {instances.map((instance) => (
                <option key={instance.id} value={instance.id}>
                  {instance.name} · {instance.mcVersion}
                  {instance.loader === "vanilla" ? "" : ` · ${instance.loader}`}
                </option>
              ))}
            </select>
          )}
        </div>
      </section>

      {/* Sekmeler */}
      <div className="flex gap-1.5 border-b border-white/5 pb-3">
        <button
          type="button"
          onClick={() => setTab("discover")}
          className={[
            "rounded-lg px-3.5 py-2 text-xs font-medium transition-colors",
            tab === "discover"
              ? "bg-brand-500/20 text-brand-100"
              : "text-slate-400 hover:bg-white/5 hover:text-slate-200",
          ].join(" ")}
        >
          {t("mods.tab.discover")}
        </button>
        <button
          type="button"
          onClick={() => setTab("installed")}
          className={[
            "rounded-lg px-3.5 py-2 text-xs font-medium transition-colors",
            tab === "installed"
              ? "bg-brand-500/20 text-brand-100"
              : "text-slate-400 hover:bg-white/5 hover:text-slate-200",
          ].join(" ")}
        >
          {t("mods.tab.installed")}
        </button>
      </div>

      {tab === "installed" ? (
        <InstalledModsPanel profile={selectedProfile} />
      ) : (
        <>
      {/* Alt sekme: mod mu mod paketi mi aranıyor */}
      <div className="flex gap-1.5">
        {(["mod", "modpack"] as const).map((type) => (
          <button
            key={type}
            type="button"
            onClick={() => {
              setProjectType(type);
              clearModProject();
            }}
            aria-pressed={projectType === type}
            className={[
              "rounded-lg border px-3 py-1.5 text-[11px] font-medium transition-colors",
              projectType === type
                ? "border-brand-500/50 bg-brand-500/10 text-brand-100"
                : "border-white/10 text-slate-400 hover:border-white/20 hover:text-slate-200",
            ].join(" ")}
          >
            {t(type === "mod" ? "mods.kind.mod" : "mods.kind.modpack")}
          </button>
        ))}
      </div>

      <form onSubmit={handleSearch} className="flex gap-2">
        <div className="relative flex-1">
          <Search className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-slate-500" />
          <input
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            placeholder={t("mods.searchPlaceholder")}
            className="w-full rounded-xl border border-white/10 bg-white/[0.04] py-2.5 pr-3 pl-9 text-sm text-slate-100 outline-none transition-colors placeholder:text-slate-600 focus:border-brand-500/60 focus:ring-2 focus:ring-brand-500/20"
          />
        </div>
        <button
          type="submit"
          disabled={isSearching || query.trim().length === 0}
          className="flex items-center gap-2 rounded-xl bg-forge-500 px-5 text-sm font-semibold text-slate-950 transition-colors hover:bg-forge-400 disabled:cursor-not-allowed disabled:bg-slate-700 disabled:text-slate-400"
        >
          {isSearching ? (
            <LoaderCircle className="size-4 animate-spin" />
          ) : (
            <Search className="size-4" />
          )}
          {t("mods.search")}
        </button>
      </form>


      <div className="grid gap-6 lg:grid-cols-[1fr_1.05fr]">
        {/* Sonuç listesi */}
        <section className="space-y-3">
          {!results && !isSearching ? (
            <div className="rounded-[20px] border border-dashed border-white/10 bg-white/[0.02] px-6 py-14 text-center">
              <Sparkles className="mx-auto size-8 text-slate-700" />
              <p className="mt-3 text-sm font-medium text-slate-300">{t("mods.ready.title")}</p>
              <p className="mx-auto mt-1 max-w-md text-xs leading-relaxed text-slate-500">
                {t("mods.ready.hint")}
              </p>
            </div>
          ) : null}

          {results ? (
            <>
              <p className="text-xs text-slate-500">
                <span className="font-semibold text-slate-300">
                  {results.totalHits.toLocaleString(language === "tr" ? "tr-TR" : "en-US")}
                </span>{" "}
                {t("mods.resultsPrefix", { shown: results.hits.length })}
              </p>

              <div className="grid gap-3">
                {results.hits.map((project) => {
                  const isActive = modProject?.id === project.projectId;

                  return (
                    <button
                      key={project.projectId}
                      type="button"
                      onClick={() => void handleOpenProject(project.projectId)}
                      className={[
                        "flex w-full items-start gap-4 rounded-xl border p-4 text-left transition-colors",
                        isActive
                          ? "border-brand-500/50 bg-brand-500/10"
                          : "border-white/5 bg-white/[0.03] hover:border-brand-500/40",
                      ].join(" ")}
                    >
                      <div className="grid size-12 shrink-0 place-items-center overflow-hidden rounded-lg bg-slate-900/80">
                        {project.iconUrl ? (
                          <img
                            src={project.iconUrl}
                            alt=""
                            className="size-12 object-cover"
                            loading="lazy"
                          />
                        ) : (
                          <Sparkles className="size-5 text-slate-600" />
                        )}
                      </div>

                      <div className="min-w-0 flex-1">
                        <h3 className="truncate text-sm font-semibold text-slate-100">
                          {project.title}
                        </h3>
                        <p className="mt-0.5 line-clamp-2 text-xs leading-relaxed text-slate-400">
                          {project.description}
                        </p>
                        <div className="mt-2 flex flex-wrap items-center gap-x-3 gap-y-1 text-[11px] text-slate-500">
                          <span>
                            {t("mods.downloads", {
                              n: project.downloads.toLocaleString(
                                language === "tr" ? "tr-TR" : "en-US",
                              ),
                            })}
                          </span>
                          {project.author ? <span>· {project.author}</span> : null}
                          {project.categories.slice(0, 3).map((category) => (
                            <span
                              key={category}
                              className="rounded-full bg-white/5 px-2 py-0.5 text-[10px] text-slate-400"
                            >
                              {category}
                            </span>
                          ))}
                        </div>
                      </div>
                    </button>
                  );
                })}
              </div>
            </>
          ) : null}
        </section>

        {/* Detay paneli */}
        <aside className="lg:sticky lg:top-6 lg:self-start">
          {isLoadingModProject ? (
            <div className="mf-panel flex items-center justify-center gap-2 px-6 py-16 text-xs text-slate-500">
              <LoaderCircle className="size-4 animate-spin" />
              {t("mods.loadingProject")}
            </div>
          ) : modProject ? (
            <div className="space-y-4">
              {/* Proje kartı */}
              <section className="mf-panel p-5">
                <div className="flex items-start gap-4">
                  <div className="grid size-16 shrink-0 place-items-center overflow-hidden rounded-xl bg-slate-900/80">
                    {modProject.iconUrl ? (
                      <img src={modProject.iconUrl} alt="" className="size-16 object-cover" />
                    ) : (
                      <Package className="size-6 text-slate-600" />
                    )}
                  </div>

                  <div className="min-w-0 flex-1">
                    <div className="flex items-start gap-2">
                      <h2 className="min-w-0 flex-1 truncate text-base font-semibold text-slate-100">
                        {modProject.title}
                      </h2>
                      <button
                        type="button"
                        onClick={clearModProject}
                        title={t("mods.closeDetail")}
                        className="rounded-md p-1 text-slate-500 transition-colors hover:bg-white/5 hover:text-slate-200"
                      >
                        <X className="size-3.5" />
                      </button>
                    </div>
                    <p className="mt-1 text-xs leading-relaxed text-slate-400">
                      {modProject.description}
                    </p>

                    <div className="mt-2.5 flex flex-wrap items-center gap-x-3 gap-y-1 text-[11px] text-slate-500">
                      <span className="flex items-center gap-1">
                        <DownloadCloud className="size-3" />
                        {modProject.downloads.toLocaleString(
                          language === "tr" ? "tr-TR" : "en-US",
                        )}
                      </span>
                      <span className="flex items-center gap-1">
                        <User className="size-3" />
                        {t("mods.followers", {
                          n: modProject.followers.toLocaleString(
                            language === "tr" ? "tr-TR" : "en-US",
                          ),
                        })}
                      </span>
                      {modProject.license?.name ? <span>· {modProject.license.name}</span> : null}
                      {modProject.sourceUrl ? (
                        <a
                          href={modProject.sourceUrl}
                          target="_blank"
                          rel="noreferrer"
                          className="flex items-center gap-1 text-forge-300 hover:underline"
                        >
                          <ExternalLink className="size-3" />
                          {t("mods.source")}
                        </a>
                      ) : null}
                    </div>

                    <div className="mt-2 flex flex-wrap gap-1.5">
                      {modProject.loaders.map((loader) => (
                        <span
                          key={loader}
                          className="rounded-full bg-white/5 px-2 py-0.5 text-[10px] text-slate-400"
                        >
                          {loader}
                        </span>
                      ))}
                      {modProject.categories.slice(0, 4).map((category) => (
                        <span
                          key={category}
                          className="rounded-full bg-white/5 px-2 py-0.5 text-[10px] text-slate-400"
                        >
                          {category}
                        </span>
                      ))}
                    </div>
                  </div>
                </div>
              </section>

              {/* Sürüm seçimi */}
              <section className="mf-panel p-5">
                <div className="flex items-center justify-between gap-3">
                  <h3 className="flex items-center gap-2 text-sm font-semibold text-slate-100">
                    <Layers className="size-4 text-forge-300" />
                    {t("mods.versionsTitle")}
                  </h3>
                  <span className="text-[11px] text-slate-500">
                    {isLoadingModVersions
                      ? t("common.loading")
                      : t("mods.versionsCount", { n: modVersions.length })}
                  </span>
                </div>

                {isLoadingModVersions ? (
                  <div className="mt-4 flex items-center gap-2 text-xs text-slate-500">
                    <LoaderCircle className="size-4 animate-spin" />
                    {t("mods.versionsLoading")}
                  </div>
                ) : modVersions.length === 0 ? (
                  <p className="mt-4 rounded-lg border border-dashed border-white/10 px-3 py-4 text-center text-[11px] leading-relaxed text-slate-500">
                    {t("mods.noCompat")}
                    {selectedProfile
                      ? ` (Minecraft ${selectedProfile.mcVersion}${
                          selectedProfile.loader === "vanilla"
                            ? ""
                            : `, ${selectedProfile.loader}`
                        })`
                      : ""}
                    . {t("mods.noCompatHint")}
                  </p>
                ) : (
                  <ul className="mt-3 max-h-72 space-y-1.5 overflow-y-auto pr-1">
                    {modVersions.slice(0, 40).map((version) => {
                      const isSelected = version.id === selectedModVersionId;
                      const file = primaryFile(version);

                      return (
                        <li key={version.id}>
                          <button
                            type="button"
                            onClick={() => selectModVersion(version.id)}
                            className={[
                              "w-full rounded-lg border px-3 py-2.5 text-left transition-colors",
                              isSelected
                                ? "border-brand-500/50 bg-brand-500/10"
                                : "border-white/5 bg-slate-950/40 hover:border-white/15",
                            ].join(" ")}
                          >
                            <div className="flex items-center gap-2">
                              <span
                                className={`shrink-0 rounded-full px-2 py-0.5 text-[10px] font-semibold ${versionBadgeClass(
                                  version.versionType,
                                )}`}
                              >
                                {version.versionType}
                              </span>
                              <span className="truncate text-xs font-medium text-slate-200">
                                {version.name}
                              </span>
                              <span className="ml-auto shrink-0 font-mono text-[10px] text-slate-500">
                                {formatDate(version.datePublished, language)}
                              </span>
                            </div>
                            <div className="mt-1.5 flex flex-wrap items-center gap-x-2 gap-y-1 text-[10px] text-slate-500">
                              <span className="font-mono">{version.versionNumber}</span>
                              <span>· {version.gameVersions.slice(0, 3).join(", ")}</span>
                              <span>· {version.loaders.join(", ")}</span>
                              {file ? <span>· {formatBytes(file.size)}</span> : null}
                            </div>
                          </button>
                        </li>
                      );
                    })}
                  </ul>
                )}
              </section>

              {/* Kurulum */}
              <section className="mf-panel p-5">
                <div className="flex items-center justify-between gap-3">
                  <h3 className="flex items-center gap-2 text-sm font-semibold text-slate-100">
                    <DownloadCloud className="size-4 text-forge-300" />
                    {t("mods.installTitle")}
                  </h3>
                  {selectedProfile ? (
                    <span className="truncate text-[11px] text-slate-500">
                      {t("mods.target", { name: selectedProfile.name })}
                    </span>
                  ) : null}
                </div>

                {selectedVersion && selectedFile ? (
                  <p className="mt-3 rounded-lg bg-slate-950/40 px-3 py-2 text-[11px] text-slate-400">
                    {t("mods.selected")} <span className="text-slate-200">{selectedVersion.name}</span> ·{" "}
                    <span className="font-mono text-[10px]">{selectedFile.filename}</span> ·{" "}
                    {formatBytes(selectedFile.size)}
                  </p>
                ) : (
                  <p className="mt-3 text-[11px] text-slate-500">{t("mods.selectVersionHint")}</p>
                )}

                {selectedVersion && requiredDeps.length > 0 ? (
                  <p className="mt-2 text-[11px] leading-relaxed text-slate-500">
                    <span className="font-semibold text-slate-300">{requiredDeps.length}</span>{" "}
                    {t("mods.requiredDeps")}
                  </p>
                ) : null}

                <div className="mt-3">
                  <button
                    type="button"
                    onClick={() => void handleInstall()}
                    disabled={
                      isInstallingMod ||
                      isInstallingModpack ||
                      !selectedVersion ||
                      (projectType === "mod" && !selectedProfile)
                    }
                    className="flex w-full items-center justify-center gap-2 rounded-lg bg-forge-500 px-4 py-2.5 text-xs font-semibold text-slate-950 transition-colors hover:bg-forge-400 disabled:cursor-not-allowed disabled:bg-slate-700 disabled:text-slate-400"
                  >
                    {isInstallingMod || isInstallingModpack ? (
                      <>
                        <LoaderCircle className="size-4 animate-spin" />
                        {t(projectType === "modpack" ? "mods.creatingProfile" : "mods.installing")}
                      </>
                    ) : (
                      <>
                        <DownloadCloud className="size-4" />
                        {t(projectType === "modpack" ? "mods.installModpack" : "mods.install")}
                      </>
                    )}
                  </button>
                </div>

                {projectType === "mod" && !selectedProfile ? (
                  <p className="mt-2 text-[11px] text-amber-300/90">{t("mods.noProfileHint")}</p>
                ) : null}

                {projectType === "modpack" && mrpackProgress ? (
                  <p className="mt-2 text-[11px] text-slate-400">
                    {mrpackProgressText(t, mrpackProgress)}
                    {" · "}
                    <span className="font-mono">{mrpackProgress.percent.toFixed(0)}%</span>
                  </p>
                ) : null}

                {projectType === "modpack" && lastMrpackImport ? (
                  <p className="mt-2 rounded-lg border border-forge-500/30 bg-forge-500/10 px-3 py-2 text-[11px] text-forge-200">
                    {t("mods.modpackImported", {
                      name: lastMrpackImport.instance.name,
                      files: lastMrpackImport.filesInstalled,
                    })}
                  </p>
                ) : null}

                {modInstallProgress ? (
                  <div className="mt-3 space-y-1.5 rounded-lg border border-white/5 bg-slate-950/40 p-3">
                    <div className="flex items-center justify-between text-[11px]">
                      <span className="flex items-center gap-1.5 text-slate-300">
                        {modInstallProgress.finished ? (
                          <CheckCircle2 className="size-3.5 text-forge-400" />
                        ) : (
                          <LoaderCircle className="size-3.5 animate-spin text-forge-400" />
                        )}
                        {modProgressText(t, modInstallProgress)}
                      </span>
                      <span className="font-mono text-slate-400">
                        {modInstallProgress.percent.toFixed(0)}%
                      </span>
                    </div>

                    <div className="h-1.5 w-full overflow-hidden rounded-full bg-white/10">
                      <div
                        className="h-full rounded-full bg-forge-500 transition-[width] duration-200"
                        style={{ width: `${modInstallProgress.percent}%` }}
                      />
                    </div>

                    <p className="truncate font-mono text-[10px] text-slate-600">
                      {t("mods.filesSummary", {
                        completed: modInstallProgress.completedFiles,
                        total: modInstallProgress.totalFiles,
                        downloaded: formatBytes(modInstallProgress.downloadedBytes),
                        totalBytes: formatBytes(modInstallProgress.totalBytes),
                      })}
                    </p>
                  </div>
                ) : null}

                {lastModInstall ? (
                  <div className="mt-3 space-y-1.5 rounded-lg border border-white/5 bg-slate-950/40 p-3">
                    <p className="flex items-center gap-1.5 text-[11px] text-slate-300">
                      <CheckCircle2 className="size-3.5 text-forge-400" />
                      {t("mods.filesInstalled", { n: lastModInstall.installed.length })}
                      {lastModInstall.cachedFiles > 0
                        ? ` · ${t("mods.fromCache", { n: lastModInstall.cachedFiles })}`
                        : ""}
                      {lastModInstall.downloadedFiles > 0
                        ? ` · ${t("mods.downloaded", { n: lastModInstall.downloadedFiles })}`
                        : ""}
                    </p>

                    <ul className="space-y-1">
                      {lastModInstall.installed.map((file) => (
                        <li
                          key={file.fileName}
                          className="flex items-center gap-2 font-mono text-[10px] text-slate-500"
                        >
                          <span className="truncate">{file.fileName}</span>
                          {file.isDependency ? (
                            <span className="shrink-0 rounded-full bg-sky-500/15 px-1.5 py-0.5 text-[9px] font-semibold text-sky-300">
                              {t("mods.badgeDependency")}
                            </span>
                          ) : null}
                          {file.cached ? (
                            <span className="shrink-0 rounded-full bg-white/5 px-1.5 py-0.5 text-[9px] text-slate-400">
                              {t("mods.badgeCache")}
                            </span>
                          ) : null}
                        </li>
                      ))}
                    </ul>
                  </div>
                ) : null}

                {lastModInstall && lastModInstall.warnings.length > 0 ? (
                  <div className="mt-2 space-y-1 rounded-lg border border-amber-500/30 bg-amber-500/10 p-3">
                    {lastModInstall.warnings.map((warning) => (
                      <p
                        key={`${warning.key}:${warning.message}`}
                        className="flex items-start gap-1.5 text-[10px] leading-relaxed text-amber-200/90"
                      >
                        <AlertTriangle className="mt-0.5 size-3 shrink-0" />
                        {noticeText(t, warning)}
                      </p>
                    ))}
                  </div>
                ) : null}
              </section>
            </div>
          ) : (
            <div className="rounded-[20px] border border-dashed border-white/10 bg-white/[0.02] px-6 py-14 text-center">
              <Package className="mx-auto size-8 text-slate-700" />
              <p className="mt-3 text-sm font-medium text-slate-300">{t("mods.selectMod")}</p>
              <p className="mx-auto mt-1 max-w-sm text-xs leading-relaxed text-slate-500">
                {t("mods.selectModHint")}
              </p>
            </div>
          )}
        </aside>
      </div>
        </>
      )}
    </div>
  );
}

