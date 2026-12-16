import { useEffect, useState } from "react";
import { Coffee, FolderOpen, HardDrive, LoaderCircle, Save, X } from "lucide-react";
import { useLauncherStore } from "@/store/useLauncherStore";
import type { Instance } from "@/types";

const MIN_MAX_MB = 1024;
const MAX_MAX_MB = 16384;
const STEP_MB = 256;

/** "Klasörü Aç" için hızlı erişim alt klasörleri. */
const SUB_DIRS = ["mods", "saves", "config", "resourcepacks", "shaderpacks"] as const;

const formatGb = (mb: number): string => `${(mb / 1024).toFixed(1)} GB`;

interface InstanceSettingsModalProps {
  instance: Instance | null;
  onClose: () => void;
}

export default function InstanceSettingsModal({
  instance,
  onClose,
}: InstanceSettingsModalProps) {
  const javaInstallations = useLauncherStore((state) => state.javaInstallations);
  const updateInstanceSettings = useLauncherStore((state) => state.updateInstanceSettings);
  const openInstanceFolder = useLauncherStore((state) => state.openInstanceFolder);
  const loadJavaInstallations = useLauncherStore((state) => state.loadJavaInstallations);

  const [maxMemory, setMaxMemory] = useState(4096);
  const [minMemory, setMinMemory] = useState(2048);
  const [javaPath, setJavaPath] = useState("");
  const [isSaving, setIsSaving] = useState(false);

  // Modal açıldığında profil değerlerini forma yükle.
  useEffect(() => {
    if (!instance) return;

    setMaxMemory(instance.memoryMb);
    setMinMemory(instance.minMemoryMb ?? Math.max(256, Math.round(instance.memoryMb / 2)));
    setJavaPath(instance.javaPath ?? "");
    setIsSaving(false);

    if (javaInstallations.length === 0) {
      void loadJavaInstallations();
    }
  }, [instance, javaInstallations.length, loadJavaInstallations]);

  // Escape ile kapat.
  useEffect(() => {
    if (!instance) return;

    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };

    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [instance, onClose]);

  if (!instance) return null;

  const clampMax = (value: number) =>
    Math.min(MAX_MAX_MB, Math.max(MIN_MAX_MB, Math.round(value / STEP_MB) * STEP_MB));

  const handleMaxChange = (value: number) => {
    const next = clampMax(value);
    setMaxMemory(next);
    // Başlangıç belleği maksimumu aşmasın.
    if (minMemory > next) setMinMemory(next);
  };

  const handleSave = async () => {
    setIsSaving(true);
    await updateInstanceSettings(instance.id, {
      memoryMb: maxMemory,
      minMemoryMb: minMemory,
      javaPath: javaPath.trim(),
    });
    setIsSaving(false);
    onClose();
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/80 p-4 backdrop-blur-sm">
      <div className="flex max-h-[90vh] w-full max-w-lg flex-col overflow-hidden rounded-2xl border border-white/10 bg-surface-800 shadow-2xl">
        {/* Başlık */}
        <header className="flex items-center gap-3 border-b border-white/5 px-5 py-4">
          <div className="grid size-9 place-items-center rounded-lg bg-forge-500/15 text-forge-300">
            <HardDrive className="size-4" />
          </div>
          <div className="min-w-0">
            <h2 className="truncate text-sm font-semibold text-slate-100">
              {instance.name} · Profil Ayarları
            </h2>
            <p className="font-mono text-[11px] text-slate-500">{instance.mcVersion}</p>
          </div>
          <button
            type="button"
            onClick={onClose}
            title="Kapat"
            className="ml-auto rounded-lg p-1.5 text-slate-500 transition-colors hover:bg-white/5 hover:text-slate-200"
          >
            <X className="size-4" />
          </button>
        </header>

        {/* Gövde */}
        <div className="space-y-5 overflow-y-auto px-5 py-4">
          {/* RAM */}
          <section className="space-y-3">
            <div className="flex items-center justify-between">
              <h3 className="text-xs font-semibold text-slate-200">Bellek (RAM)</h3>
              <span className="rounded-md bg-slate-950/60 px-2 py-1 font-mono text-[11px] text-forge-300">
                {formatGb(minMemory)} – {formatGb(maxMemory)}
              </span>
            </div>

            <div>
              <label
                htmlFor="setting-min-memory"
                className="mb-1 flex items-center justify-between text-[11px] text-slate-400"
              >
                <span>Başlangıç belleği (minMb / -Xms)</span>
                <span className="font-mono text-slate-500">{minMemory} MB</span>
              </label>
              <input
                id="setting-min-memory"
                type="range"
                min={256}
                max={maxMemory}
                step={STEP_MB}
                value={minMemory}
                onChange={(event) => setMinMemory(Number(event.target.value))}
                className="w-full accent-forge-500"
              />
            </div>

            <div>
              <label
                htmlFor="setting-max-memory"
                className="mb-1 flex items-center justify-between text-[11px] text-slate-400"
              >
                <span>Maksimum bellek (maxMb / -Xmx)</span>
                <span className="font-mono text-slate-500">{maxMemory} MB</span>
              </label>
              <input
                id="setting-max-memory"
                type="range"
                min={MIN_MAX_MB}
                max={MAX_MAX_MB}
                step={STEP_MB}
                value={maxMemory}
                onChange={(event) => handleMaxChange(Number(event.target.value))}
                className="w-full accent-forge-500"
              />
            </div>

            <p className="text-[10px] leading-relaxed text-slate-600">
              Yetersiz bellek oyunun <code className="text-slate-500">OutOfMemoryError</code> ile
              çökmesine neden olur. 6 GB ve üzeri RAM'iniz varsa 4096 MB iyi bir başlangıçtır.
            </p>
          </section>

          {/* Java yolu */}
          <section className="space-y-2.5">
            <h3 className="flex items-center gap-1.5 text-xs font-semibold text-slate-200">
              <Coffee className="size-3.5 text-sky-300" />
              Özel Java yolu
            </h3>

            <input
              value={javaPath}
              onChange={(event) => setJavaPath(event.target.value)}
              placeholder="Boş bırakılırsa otomatik seçilir (örn. Java 21)"
              spellCheck={false}
              className="w-full rounded-lg border border-white/10 bg-slate-950/60 px-3 py-2 font-mono text-[11px] text-slate-100 outline-none transition-colors placeholder:text-slate-600 focus:border-forge-500/60 focus:ring-2 focus:ring-forge-500/20"
            />

            {javaInstallations.length > 0 ? (
              <div className="space-y-1">
                <p className="text-[10px] text-slate-500">Tespit edilen kurulumlar:</p>
                <div className="flex flex-wrap gap-1.5">
                  {javaInstallations.slice(0, 6).map((java) => (
                    <button
                      key={java.path}
                      type="button"
                      onClick={() => setJavaPath(java.path)}
                      title={java.path}
                      className={[
                        "rounded-md px-2 py-1 font-mono text-[10px] transition-colors",
                        javaPath === java.path
                          ? "bg-forge-500/20 text-forge-200"
                          : "bg-white/5 text-slate-400 hover:bg-white/10 hover:text-slate-200",
                      ].join(" ")}
                    >
                      Java {java.versionMajor}
                      {java.isManaged ? " · MineForge" : ""}
                    </button>
                  ))}
                </div>
              </div>
            ) : null}

            <p className="text-[10px] leading-relaxed text-slate-600">
              Sürüm uyumsuzluğu (<code className="text-slate-500">UnsupportedClassVersionError</code>)
              yaşarsanız Ayarlar sayfasından uygun Java'yı indirip burada seçin.
            </p>
          </section>

          {/* Hızlı klasör erişimi */}
          <section className="space-y-2">
            <h3 className="flex items-center gap-1.5 text-xs font-semibold text-slate-200">
              <FolderOpen className="size-3.5 text-forge-300" />
              Klasörler
            </h3>
            <div className="flex flex-wrap gap-1.5">
              {SUB_DIRS.map((subDir) => (
                <button
                  key={subDir}
                  type="button"
                  onClick={() => void openInstanceFolder(instance.id, subDir)}
                  className="rounded-md bg-white/5 px-2.5 py-1 font-mono text-[10px] text-slate-400 transition-colors hover:bg-white/10 hover:text-slate-200"
                >
                  {subDir}
                </button>
              ))}
            </div>
          </section>
        </div>

        {/* Alt eylem çubuğu */}
        <footer className="flex items-center gap-2 border-t border-white/5 px-5 py-3">
          <button
            type="button"
            onClick={() => void openInstanceFolder(instance.id)}
            className="flex items-center gap-1.5 rounded-lg border border-white/10 px-3 py-2 text-[11px] font-medium text-slate-300 transition-colors hover:border-forge-500/40 hover:text-forge-300"
          >
            <FolderOpen className="size-3.5" />
            Klasörü Aç
          </button>

          <button
            type="button"
            onClick={onClose}
            className="ml-auto rounded-lg border border-white/10 px-3 py-2 text-[11px] font-medium text-slate-400 transition-colors hover:text-slate-200"
          >
            Vazgeç
          </button>

          <button
            type="button"
            onClick={() => void handleSave()}
            disabled={isSaving}
            className="flex items-center gap-1.5 rounded-lg bg-forge-500 px-4 py-2 text-[11px] font-semibold text-slate-950 transition-colors hover:bg-forge-400 disabled:cursor-not-allowed disabled:bg-slate-700 disabled:text-slate-400"
          >
            {isSaving ? (
              <LoaderCircle className="size-3.5 animate-spin" />
            ) : (
              <Save className="size-3.5" />
            )}
            Kaydet
          </button>
        </footer>
      </div>
    </div>
  );
}
