import {
  CheckCircle2,
  Coffee,
  DownloadCloud,
  Globe,
  HardDriveDownload,
  KeyRound,
  LoaderCircle,
  MemoryStick,
  Minimize2,
  RefreshCw,
  Sparkles,
} from "lucide-react";
import { useEffect, useState } from "react";
import { useT } from "@/i18n";
import { javaProgressText, updaterProgressText } from "@/i18n/progress";
import { useLauncherStore } from "@/store/useLauncherStore";
import type { Language } from "@/types";

const MIN_MEMORY_MB = 1024;
const MAX_MEMORY_MB = 16384;
const MEMORY_STEP_MB = 512;

/** Paralel indirme sınırları (Rust tarafındaki clamp ile aynı). */
const MIN_CONCURRENCY = 1;
const MAX_CONCURRENCY = 16;

/** Sık kullanılan Minecraft sürümlerinin istediği Java ana sürümleri. */
const SUGGESTED_MAJORS = [
  { major: 8, labelKey: "settings.jre.range8" },
  { major: 17, labelKey: "settings.jre.range17" },
  { major: 21, labelKey: "settings.jre.range21" },
  { major: 25, labelKey: "settings.jre.range25" },
] as const;

/** Desteklenen arayüz dilleri (i18n). */
const LANGUAGES: { id: Language; labelKey: string; badge: string }[] = [
  { id: "tr", labelKey: "settings.language.tr", badge: "TR" },
  { id: "en", labelKey: "settings.language.en", badge: "EN" },
];

const formatBytes = (bytes: number): string => {
  if (!bytes) return "0 B";

  const units = ["B", "KB", "MB", "GB"];
  const exponent = Math.min(
    Math.floor(Math.log(bytes) / Math.log(1024)),
    units.length - 1,
  );

  return `${(bytes / 1024 ** exponent).toFixed(exponent === 0 ? 0 : 1)} ${units[exponent]}`;
};

export default function SettingsPage() {
  const t = useT();

  const memoryMb = useLauncherStore((state) => state.memoryMb);
  const setMemoryMb = useLauncherStore((state) => state.setMemoryMb);

  const downloadConcurrency = useLauncherStore((state) => state.downloadConcurrency);
  const setDownloadConcurrency = useLauncherStore((state) => state.setDownloadConcurrency);

  const language = useLauncherStore((state) => state.language);
  const setLanguage = useLauncherStore((state) => state.setLanguage);

  const microsoftClientId = useLauncherStore((state) => state.microsoftClientId);
  const setMicrosoftClientId = useLauncherStore((state) => state.setMicrosoftClientId);

  const trayEnabled = useLauncherStore((state) => state.trayEnabled);
  const setTrayEnabled = useLauncherStore((state) => state.setTrayEnabled);
  const [clientIdDraft, setClientIdDraft] = useState(microsoftClientId);

  // Kayıtlı değer (bootstrap) sonradan gelirse taslağı senkronla.
  useEffect(() => {
    setClientIdDraft(microsoftClientId);
  }, [microsoftClientId]);

  const clientIdDirty = clientIdDraft.trim() !== microsoftClientId.trim();
  const isMsConfigured = microsoftClientId.trim().length > 0;

  const saveClientId = () => {
    setMicrosoftClientId(clientIdDraft);
  };

  const javaInstallations = useLauncherStore((state) => state.javaInstallations);
  const isLoadingJava = useLauncherStore((state) => state.isLoadingJava);
  const loadJavaInstallations = useLauncherStore((state) => state.loadJavaInstallations);

  const javaProgress = useLauncherStore((state) => state.javaProgress);
  const installingJavaMajor = useLauncherStore((state) => state.installingJavaMajor);
  const installJavaRuntime = useLauncherStore((state) => state.installJavaRuntime);

  const updaterStatus = useLauncherStore((state) => state.updaterStatus);
  const updaterProgress = useLauncherStore((state) => state.updaterProgress);
  const isCheckingUpdates = useLauncherStore((state) => state.isCheckingUpdates);
  const isInstallingUpdate = useLauncherStore((state) => state.isInstallingUpdate);
  const checkForUpdates = useLauncherStore((state) => state.checkForUpdates);
  const installUpdate = useLauncherStore((state) => state.installUpdate);

  useEffect(() => {
    if (javaInstallations.length === 0) {
      void loadJavaInstallations();
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  return (
    <div className="animate-fade-up space-y-8">
      <header>
        <p className="text-[11px] font-semibold uppercase tracking-[0.35em] text-brand-300">
          {t("settings.kicker")}
        </p>
        <h1 className="mt-2 text-3xl font-semibold tracking-tight">{t("settings.title")}</h1>
        <p className="mt-1.5 max-w-2xl text-sm leading-relaxed text-slate-400">
          {t("settings.subtitle")}
        </p>
      </header>

      {/* Dil (i18n) */}
      <section className="rounded-2xl border border-white/5 bg-white/[0.03] p-6">
        <div className="flex items-center gap-3">
          <div className="grid size-10 place-items-center rounded-xl bg-indigo-500/15 text-indigo-300">
            <Globe className="size-5" />
          </div>
          <div>
            <h2 className="text-base font-semibold">{t("settings.language.title")}</h2>
            <p className="text-xs text-slate-500">{t("settings.language.desc")}</p>
          </div>
        </div>

        <div className="mt-5 grid gap-2 sm:grid-cols-2">
          {LANGUAGES.map((option) => {
            const isActive = language === option.id;

            return (
              <button
                key={option.id}
                type="button"
                onClick={() => setLanguage(option.id)}
                aria-pressed={isActive}
                className={[
                  "flex items-center gap-3 rounded-lg border px-4 py-3 text-left transition-colors",
                  isActive
                    ? "border-forge-500/50 bg-forge-500/10"
                    : "border-white/5 bg-slate-950/40 hover:border-white/15",
                ].join(" ")}
              >
                <span
                  className={[
                    "rounded-md px-2 py-1 font-mono text-[11px] font-semibold",
                    isActive ? "bg-forge-500/20 text-forge-300" : "bg-white/5 text-slate-400",
                  ].join(" ")}
                >
                  {option.badge}
                </span>
                <span className="flex-1 text-sm font-medium text-slate-200">
                  {t(option.labelKey)}
                </span>
                {isActive ? <CheckCircle2 className="size-4 text-forge-300" /> : null}
              </button>
            );
          })}
        </div>
      </section>

      {/* Sistem tepsisi (tray) */}
      <section className="rounded-2xl border border-white/5 bg-white/[0.03] p-6">
        <div className="flex items-center gap-3">
          <div className="grid size-10 place-items-center rounded-xl bg-sky-500/15 text-sky-300">
            <Minimize2 className="size-5" />
          </div>
          <div className="min-w-0">
            <h2 className="text-base font-semibold">{t("settings.tray.title")}</h2>
            <p className="text-xs text-slate-500">{t("settings.tray.desc")}</p>
          </div>

          <button
            type="button"
            role="switch"
            aria-checked={trayEnabled}
            aria-label={t("settings.tray.title")}
            onClick={() => setTrayEnabled(!trayEnabled)}
            className={[
              "ml-auto flex items-center gap-2 rounded-lg border px-3 py-1.5 text-[11px] font-medium transition-colors",
              trayEnabled
                ? "border-forge-500/50 bg-forge-500/10 text-forge-300"
                : "border-white/10 text-slate-400 hover:text-slate-200",
            ].join(" ")}
          >
            <span
              className={[
                "relative h-4 w-7 rounded-full transition-colors",
                trayEnabled ? "bg-forge-500/70" : "bg-slate-700",
              ].join(" ")}
            >
              <span
                className={[
                  "absolute top-0.5 size-3 rounded-full bg-white transition-all",
                  trayEnabled ? "left-3.5" : "left-0.5",
                ].join(" ")}
              />
            </span>
            {trayEnabled ? t("settings.tray.on") : t("settings.tray.off")}
          </button>
        </div>

        <p className="mt-4 rounded-lg bg-slate-950/40 px-3 py-2 text-[11px] leading-relaxed text-slate-500">
          {trayEnabled ? t("settings.tray.hintOn") : t("settings.tray.hintOff")}
        </p>
      </section>

      {/* Microsoft hesabı (Azure uygulama kimliği) */}
      <section className="rounded-2xl border border-white/5 bg-white/[0.03] p-6">
        <div className="flex items-center gap-3">
          <div className="grid size-10 place-items-center rounded-xl bg-emerald-500/15 text-emerald-300">
            <KeyRound className="size-5" />
          </div>
          <div>
            <h2 className="text-base font-semibold">{t("settings.ms.title")}</h2>
            <p className="text-xs text-slate-500">{t("settings.ms.desc")}</p>
          </div>
          <span
            className={[
              "ml-auto rounded-lg px-3 py-1.5 text-[11px] font-medium",
              isMsConfigured
                ? "bg-emerald-500/15 text-emerald-300"
                : "bg-amber-500/15 text-amber-300",
            ].join(" ")}
          >
            {isMsConfigured ? t("settings.ms.configured") : t("settings.ms.notConfigured")}
          </span>
        </div>

        <div className="mt-5 flex flex-col gap-2 sm:flex-row">
          <input
            type="text"
            value={clientIdDraft}
            onChange={(event) => setClientIdDraft(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter") saveClientId();
            }}
            spellCheck={false}
            autoComplete="off"
            placeholder={t("settings.ms.placeholder")}
            className="min-w-0 flex-1 rounded-lg border border-white/10 bg-slate-950/60 px-3 py-2.5 font-mono text-xs text-slate-200 outline-none transition-colors placeholder:font-sans placeholder:text-slate-600 focus:border-brand-500/60"
          />
          <button
            type="button"
            onClick={saveClientId}
            disabled={!clientIdDirty}
            className="shrink-0 rounded-lg bg-forge-500 px-4 py-2.5 text-xs font-semibold text-slate-950 transition-colors hover:bg-forge-400 disabled:cursor-not-allowed disabled:bg-white/10 disabled:text-slate-500"
          >
            {t("settings.ms.save")}
          </button>
        </div>

        <ul className="mt-4 space-y-1.5 text-[11px] leading-relaxed text-slate-500">
          <li>• {t("settings.ms.hint1")}</li>
          <li>• {t("settings.ms.hint2")}</li>
          <li>• {t("settings.ms.hint3")}</li>
        </ul>
      </section>

      {/* Bellek */}
      <section className="rounded-2xl border border-white/5 bg-white/[0.03] p-6">
        <div className="flex items-center gap-3">
          <div className="grid size-10 place-items-center rounded-xl bg-forge-500/15 text-forge-300">
            <MemoryStick className="size-5" />
          </div>
          <div>
            <h2 className="text-base font-semibold">{t("settings.memory.title")}</h2>
            <p className="text-xs text-slate-500">{t("settings.memory.desc")}</p>
          </div>
          <span className="ml-auto rounded-lg bg-slate-950/60 px-3 py-1.5 font-mono text-sm text-forge-300">
            {memoryMb} MB
          </span>
        </div>

        <input
          type="range"
          min={MIN_MEMORY_MB}
          max={MAX_MEMORY_MB}
          step={MEMORY_STEP_MB}
          value={memoryMb}
          onChange={(event) => setMemoryMb(Number(event.target.value))}
          className="mt-5 w-full accent-forge-500"
        />
        <div className="mt-1 flex justify-between text-[11px] text-slate-600">
          <span>{(MIN_MEMORY_MB / 1024).toFixed(0)} GB</span>
          <span>{(MAX_MEMORY_MB / 1024).toFixed(0)} GB</span>
        </div>
        <p className="mt-3 text-[11px] leading-relaxed text-slate-500">
          {t("settings.memory.hint")}
        </p>
      </section>

      {/* Paralel indirme */}
      <section className="rounded-2xl border border-white/5 bg-white/[0.03] p-6">
        <div className="flex items-center gap-3">
          <div className="grid size-10 place-items-center rounded-xl bg-forge-500/15 text-forge-300">
            <DownloadCloud className="size-5" />
          </div>
          <div>
            <h2 className="text-base font-semibold">{t("settings.concurrency.title")}</h2>
            <p className="text-xs text-slate-500">{t("settings.concurrency.desc")}</p>
          </div>
          <span className="ml-auto rounded-lg bg-slate-950/60 px-3 py-1.5 font-mono text-sm text-forge-300">
            {t("settings.concurrency.value", { n: downloadConcurrency })}
          </span>
        </div>

        <input
          type="range"
          min={MIN_CONCURRENCY}
          max={MAX_CONCURRENCY}
          step={1}
          value={downloadConcurrency}
          onChange={(event) => setDownloadConcurrency(Number(event.target.value))}
          className="mt-5 w-full accent-forge-500"
        />
        <div className="mt-1 flex justify-between text-[11px] text-slate-600">
          <span>{MIN_CONCURRENCY}</span>
          <span>{MAX_CONCURRENCY}</span>
        </div>
        <p className="mt-3 text-[11px] leading-relaxed text-slate-500">
          {t("settings.concurrency.hint")}
        </p>
      </section>


      {/* Otomatik JRE (Adoptium) */}
      <section className="rounded-2xl border border-white/5 bg-white/[0.03] p-6">
        <div className="flex items-center gap-3">
          <div className="grid size-10 place-items-center rounded-xl bg-emerald-500/15 text-emerald-300">
            <HardDriveDownload className="size-5" />
          </div>
          <div>
            <h2 className="text-base font-semibold">{t("settings.jre.title")}</h2>
            <p className="text-xs text-slate-500">{t("settings.jre.desc")}</p>
          </div>
        </div>

        <div className="mt-5 space-y-2">
          {SUGGESTED_MAJORS.map((target) => {
            const installed = javaInstallations.find(
              (java) => java.versionMajor === target.major,
            );
            const isInstallingThis = installingJavaMajor === target.major;
            const progress = isInstallingThis ? javaProgress : null;
            const isBusy = installingJavaMajor !== null;

            return (
              <div
                key={target.major}
                className="rounded-lg border border-white/5 bg-slate-950/40 px-4 py-3"
              >
                <div className="flex items-center gap-3">
                  <span className="rounded-md bg-sky-500/15 px-2 py-1 font-mono text-[11px] font-semibold text-sky-300">
                    Java {target.major}
                  </span>
                  <div className="min-w-0 flex-1">
                    {installed ? (
                      <>
                        <p className="truncate text-[11px] text-slate-300">
                          {installed.vendor} · {installed.versionString}
                          {installed.isManaged ? " · MineForge" : ""}
                        </p>
                        <p className="truncate font-mono text-[10px] text-slate-600">
                          {installed.path}
                        </p>
                      </>
                    ) : (
                      <p className="text-[11px] text-slate-500">{t(target.labelKey)}</p>
                    )}
                  </div>

                  {installed ? (
                    <div className="flex items-center gap-2">
                      <span className="flex items-center gap-1 text-[11px] font-medium text-forge-300">
                        <CheckCircle2 className="size-4" />
                        {t("settings.jre.installed")}
                      </span>
                      <button
                        type="button"
                        onClick={() => void installJavaRuntime(target.major)}
                        disabled={isBusy}
                        title={t("settings.jre.reinstallTitle", { major: target.major })}
                        className="rounded-lg border border-white/10 p-1.5 text-slate-400 transition-colors hover:border-forge-500/40 hover:text-forge-300 disabled:cursor-not-allowed disabled:opacity-50"
                      >
                        {isInstallingThis ? (
                          <LoaderCircle className="size-3.5 animate-spin" />
                        ) : (
                          <RefreshCw className="size-3.5" />
                        )}
                      </button>
                    </div>
                  ) : (
                    <button
                      type="button"
                      onClick={() => void installJavaRuntime(target.major)}
                      disabled={isBusy}
                      className="flex items-center gap-1.5 rounded-lg bg-forge-500 px-3 py-1.5 text-[11px] font-semibold text-slate-950 transition-colors hover:bg-forge-400 disabled:cursor-not-allowed disabled:bg-slate-700 disabled:text-slate-400"
                    >
                      {isInstallingThis ? (
                        <LoaderCircle className="size-3.5 animate-spin" />
                      ) : (
                        <DownloadCloud className="size-3.5" />
                      )}
                      {t("settings.jre.download")}
                    </button>
                  )}
                </div>

                {progress ? (
                  <div className="mt-2.5 space-y-1.5">
                    <div className="flex items-center justify-between text-[10px]">
                      <span className="flex items-center gap-1.5 text-slate-300">
                        <LoaderCircle className="size-3 animate-spin text-forge-400" />
                        {javaProgressText(t, progress)}
                      </span>
                      <span className="font-mono text-slate-400">
                        {progress.percent.toFixed(0)}%
                      </span>
                    </div>

                    <div className="h-1.5 w-full overflow-hidden rounded-full bg-white/10">
                      <div
                        className="h-full rounded-full bg-forge-500 transition-[width] duration-200"
                        style={{ width: `${progress.percent}%` }}
                      />
                    </div>

                    {progress.totalBytes > 0 ? (
                      <p className="font-mono text-[10px] text-slate-600">
                        {formatBytes(progress.downloadedBytes)} /{" "}
                        {formatBytes(progress.totalBytes)}
                        {progress.fileName ? ` · ${progress.fileName}` : ""}
                      </p>
                    ) : null}
                  </div>
                ) : null}
              </div>
            );
          })}
        </div>
      </section>


      {/* Java */}
      <section className="rounded-2xl border border-white/5 bg-white/[0.03] p-6">
        <div className="flex items-center gap-3">
          <div className="grid size-10 place-items-center rounded-xl bg-sky-500/15 text-sky-300">
            <Coffee className="size-5" />
          </div>
          <div>
            <h2 className="text-base font-semibold">{t("settings.java.title")}</h2>
            <p className="text-xs text-slate-500">{t("settings.java.desc")}</p>
          </div>
          <button
            type="button"
            onClick={() => void loadJavaInstallations()}
            disabled={isLoadingJava}
            className="ml-auto flex items-center gap-2 rounded-lg border border-white/10 px-3 py-1.5 text-xs font-medium text-slate-300 transition-colors hover:border-forge-500/40 hover:text-forge-300 disabled:opacity-50"
          >
            {isLoadingJava ? (
              <LoaderCircle className="size-3.5 animate-spin" />
            ) : (
              <RefreshCw className="size-3.5" />
            )}
            {t("settings.java.rescan")}
          </button>
        </div>

        <div className="mt-5 space-y-2">
          {javaInstallations.length === 0 ? (
            <p className="rounded-lg border border-dashed border-white/10 px-4 py-6 text-center text-xs text-slate-500">
              {isLoadingJava ? t("settings.java.scanning") : t("settings.java.empty")}
            </p>
          ) : (
            javaInstallations.map((java) => (
              <div
                key={java.path}
                className="flex items-center gap-3 rounded-lg border border-white/5 bg-slate-950/40 px-4 py-3"
              >
                <span className="rounded-md bg-sky-500/15 px-2 py-1 font-mono text-[11px] font-semibold text-sky-300">
                  Java {java.versionMajor}
                </span>
                <div className="min-w-0 flex-1">
                  <p className="truncate font-mono text-[11px] text-slate-300">{java.path}</p>
                  <p className="text-[10px] text-slate-500">
                    {java.vendor} · {java.versionString} · {java.is64Bit ? "64-bit" : "32-bit"}
                  </p>
                </div>
                {java.isManaged ? (
                  <span className="rounded-full bg-forge-500/15 px-2 py-0.5 text-[10px] font-semibold text-forge-300">
                    MineForge
                  </span>
                ) : null}
              </div>
            ))
          )}
        </div>
      </section>

      {/* Güncellemeler (Tauri updater) */}
      <section className="rounded-2xl border border-white/5 bg-white/[0.03] p-6">
        <div className="flex items-center gap-3">
          <div className="grid size-10 place-items-center rounded-xl bg-amber-500/15 text-amber-300">
            <Sparkles className="size-5" />
          </div>
          <div>
            <h2 className="text-base font-semibold">{t("settings.updates.title")}</h2>
            <p className="text-xs text-slate-500">{t("settings.updates.desc")}</p>
          </div>
          <button
            type="button"
            onClick={() => void checkForUpdates()}
            disabled={isCheckingUpdates || isInstallingUpdate}
            className="ml-auto flex items-center gap-2 rounded-lg border border-white/10 px-3 py-1.5 text-xs font-medium text-slate-300 transition-colors hover:border-forge-500/40 hover:text-forge-300 disabled:opacity-50"
          >
            {isCheckingUpdates ? (
              <LoaderCircle className="size-3.5 animate-spin" />
            ) : (
              <RefreshCw className="size-3.5" />
            )}
            {isCheckingUpdates ? t("settings.updates.checking") : t("settings.updates.check")}
          </button>
        </div>

        {updaterStatus ? (
          <div className="mt-4 space-y-2">
            <p
              className={[
                "rounded-lg border px-4 py-3 text-xs leading-relaxed",
                updaterStatus.available
                  ? "border-forge-500/40 bg-forge-500/10 text-forge-200"
                  : updaterStatus.configured
                    ? "border-emerald-500/30 bg-emerald-500/10 text-emerald-200"
                    : "border-amber-500/30 bg-amber-500/10 text-amber-200",
              ].join(" ")}
            >
              {updaterStatus.available && updaterStatus.version
                ? t("settings.updates.available", { version: updaterStatus.version })
                : updaterStatus.configured
                  ? t("settings.updates.upToDate", { version: updaterStatus.currentVersion })
                  : t("settings.updates.notConfigured")}
            </p>

            {updaterStatus.available && updaterStatus.version ? (
              <button
                type="button"
                onClick={() => void installUpdate()}
                disabled={isInstallingUpdate}
                className="flex items-center gap-2 rounded-lg bg-forge-500 px-3 py-2 text-xs font-semibold text-slate-950 transition-colors hover:bg-forge-400 disabled:cursor-not-allowed disabled:bg-slate-700 disabled:text-slate-400"
              >
                {isInstallingUpdate ? (
                  <LoaderCircle className="size-3.5 animate-spin" />
                ) : (
                  <DownloadCloud className="size-3.5" />
                )}
                v{updaterStatus.version}
              </button>
            ) : null}

            {updaterProgress ? (
              <div className="space-y-1.5">
                <p className="text-[11px] text-slate-400">
                  {updaterProgressText(t, updaterProgress, updaterStatus?.version)}
                </p>
                <div className="h-1.5 w-full overflow-hidden rounded-full bg-white/10">
                  <div
                    className="h-full rounded-full bg-forge-500 transition-[width] duration-200"
                    style={{ width: `${updaterProgress.percent}%` }}
                  />
                </div>
              </div>
            ) : null}
          </div>
        ) : null}
      </section>
    </div>
  );
}

