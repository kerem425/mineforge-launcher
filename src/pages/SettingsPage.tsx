import {
  CheckCircle2,
  Coffee,
  DownloadCloud,
  HardDriveDownload,
  LoaderCircle,
  MemoryStick,
  RefreshCw,
} from "lucide-react";
import { useEffect } from "react";
import { useLauncherStore } from "@/store/useLauncherStore";

const MIN_MEMORY_MB = 1024;
const MAX_MEMORY_MB = 16384;
const MEMORY_STEP_MB = 512;

/** Sık kullanılan Minecraft sürümlerinin istediği Java ana sürümleri. */
const SUGGESTED_MAJORS = [
  { major: 8, label: "Minecraft 1.16 ve öncesi" },
  { major: 17, label: "Minecraft 1.17 - 1.20.4" },
  { major: 21, label: "Minecraft 1.20.5 - 1.21.x" },
  { major: 25, label: "Minecraft 1.21.9+" },
] as const;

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
  const memoryMb = useLauncherStore((state) => state.memoryMb);
  const setMemoryMb = useLauncherStore((state) => state.setMemoryMb);

  const javaInstallations = useLauncherStore((state) => state.javaInstallations);
  const isLoadingJava = useLauncherStore((state) => state.isLoadingJava);
  const loadJavaInstallations = useLauncherStore((state) => state.loadJavaInstallations);

  const javaProgress = useLauncherStore((state) => state.javaProgress);
  const installingJavaMajor = useLauncherStore((state) => state.installingJavaMajor);
  const installJavaRuntime = useLauncherStore((state) => state.installJavaRuntime);

  useEffect(() => {
    if (javaInstallations.length === 0) {
      void loadJavaInstallations();
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  return (
    <div className="animate-fade-up space-y-8">
      <header>
        <p className="text-[11px] font-semibold uppercase tracking-[0.35em] text-forge-400">Sistem</p>
        <h1 className="mt-2 text-3xl font-semibold tracking-tight">Ayarlar</h1>
        <p className="mt-1.5 max-w-2xl text-sm leading-relaxed text-slate-400">
          Bellek, Java çalışma zamanı ve başlatma tercihlerini yönetin. Ayarlar Faz 1'de kalıcı hale
          getirilecek (`settings.json`).
        </p>
      </header>

      {/* Bellek */}
      <section className="rounded-2xl border border-white/5 bg-white/[0.03] p-6">
        <div className="flex items-center gap-3">
          <div className="grid size-10 place-items-center rounded-xl bg-forge-500/15 text-forge-300">
            <MemoryStick className="size-5" />
          </div>
          <div>
            <h2 className="text-base font-semibold">Bellek (RAM)</h2>
            <p className="text-xs text-slate-500">Oyun JVM'ine ayrılacak maksimum bellek</p>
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
      </section>

      {/* Otomatik JRE (Adoptium) */}
      <section className="rounded-2xl border border-white/5 bg-white/[0.03] p-6">
        <div className="flex items-center gap-3">
          <div className="grid size-10 place-items-center rounded-xl bg-emerald-500/15 text-emerald-300">
            <HardDriveDownload className="size-5" />
          </div>
          <div>
            <h2 className="text-base font-semibold">Otomatik JRE (Adoptium Temurin)</h2>
            <p className="text-xs text-slate-500">
              Eksik Java sürümlerini tek tıkla indir — <code>runtimes/java-&lt;sürüm&gt;</code>{" "}
              altına kurulur
            </p>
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
                      <p className="text-[11px] text-slate-500">{target.label}</p>
                    )}
                  </div>

                  {installed ? (
                    <div className="flex items-center gap-2">
                      <span className="flex items-center gap-1 text-[11px] font-medium text-forge-300">
                        <CheckCircle2 className="size-4" />
                        Kurulu
                      </span>
                      <button
                        type="button"
                        onClick={() => void installJavaRuntime(target.major)}
                        disabled={isBusy}
                        title={`Java ${target.major} sürümünü yeniden kur`}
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
                      İndir
                    </button>
                  )}
                </div>

                {progress ? (
                  <div className="mt-2.5 space-y-1.5">
                    <div className="flex items-center justify-between text-[10px]">
                      <span className="flex items-center gap-1.5 text-slate-300">
                        <LoaderCircle className="size-3 animate-spin text-forge-400" />
                        {progress.message}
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
            <h2 className="text-base font-semibold">Java Çalışma Zamanları</h2>
            <p className="text-xs text-slate-500">
              `JAVA_HOME` ve yaygın kurulum dizinleri Rust tarafında taranır
            </p>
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
            Yeniden tara
          </button>
        </div>

        <div className="mt-5 space-y-2">
          {javaInstallations.length === 0 ? (
            <p className="rounded-lg border border-dashed border-white/10 px-4 py-6 text-center text-xs text-slate-500">
              {isLoadingJava ? "Java kurulumları taranıyor..." : "Java bulunamadı ya da masaüstü uygulaması çalışmıyor."}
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
    </div>
  );
}
