import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import {
  AlertTriangle,
  CheckCircle2,
  FileArchive,
  FolderOpen,
  LoaderCircle,
  PackagePlus,
  X,
} from "lucide-react";
import { useT } from "@/i18n";
import { mrpackProgressText } from "@/i18n/progress";
import { noticeText } from "@/i18n/notice";
import { useLauncherStore } from "@/store/useLauncherStore";

/** `npm run dev` (tarayıcı) modunda Rust/dialog yoktur. */
const isDesktopRuntime = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

const formatBytes = (bytes: number): string => {
  if (!bytes) return "0 B";

  const units = ["B", "KB", "MB", "GB"];
  const exponent = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1);

  return `${(bytes / 1024 ** exponent).toFixed(exponent === 0 ? 0 : 1)} ${units[exponent]}`;
};

const LOADER_LABELS: Record<string, string> = {
  vanilla: "Vanilla",
  fabric: "Fabric",
  forge: "Forge",
  neoforge: "NeoForge",
  quilt: "Quilt",
};

/** İlerleme aşamaları → i18n anahtarları. */
const STAGE_KEYS: Record<string, string> = {
  preparing: "mrpack.stage.preparing",
  downloading: "mrpack.stage.downloading",
  overrides: "mrpack.stage.overrides",
  finished: "mrpack.stage.finished",
};

interface MrpackImportModalProps {
  open: boolean;
  onClose: () => void;
}

export default function MrpackImportModal({ open: isOpen, onClose }: MrpackImportModalProps) {
  const t = useT();
  const mrpackPath = useLauncherStore((state) => state.mrpackPath);
  const mrpackInfo = useLauncherStore((state) => state.mrpackInfo);
  const isInspecting = useLauncherStore((state) => state.isInspectingMrpack);
  const isImporting = useLauncherStore((state) => state.isImportingMrpack);
  const progress = useLauncherStore((state) => state.mrpackProgress);
  const lastImport = useLauncherStore((state) => state.lastMrpackImport);
  const inspectMrpack = useLauncherStore((state) => state.inspectMrpack);
  const importMrpack = useLauncherStore((state) => state.importMrpack);
  const clearMrpackState = useLauncherStore((state) => state.clearMrpackState);

  const [instanceName, setInstanceName] = useState("");

  // Önizleme gelince profil adını paket adıyla doldur.
  useEffect(() => {
    if (mrpackInfo) setInstanceName(mrpackInfo.name);
  }, [mrpackInfo]);

  // Escape ile kapat (içe aktarma sürerken engelle).
  useEffect(() => {
    if (!isOpen) return;

    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || isImporting) return;
      clearMrpackState();
      onClose();
    };

    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [isOpen, isImporting, clearMrpackState, onClose]);

  if (!isOpen) return null;

  const handleClose = () => {
    if (isImporting) return;
    clearMrpackState();
    onClose();
  };

  const pickFile = async () => {
    if (!isDesktopRuntime()) return;

    try {
      const selected = await open({
        multiple: false,
        title: t("mrpack.pickTitle"),
        filters: [{ name: t("mrpack.pickFilter"), extensions: ["mrpack"] }],
      });

      if (typeof selected === "string" && selected.length > 0) {
        await inspectMrpack(selected);
      }
    } catch {
      // Kullanıcı iptal etti ya da dialog açılamadı; sessizce geç.
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/80 p-4 backdrop-blur-sm">
      <div className="flex max-h-[90vh] w-full max-w-lg flex-col overflow-hidden rounded-2xl border border-white/10 bg-surface-800 shadow-2xl">
        <header className="flex items-center gap-3 border-b border-white/5 px-5 py-4">
          <div className="grid size-9 place-items-center rounded-lg bg-forge-500/15 text-forge-300">
            <FileArchive className="size-4" />
          </div>
          <div className="min-w-0">
            <h2 className="text-sm font-semibold text-slate-100">{t("mrpack.title")}</h2>
            <p className="text-[11px] text-slate-500">{t("mrpack.subtitle")}</p>
          </div>
          <button
            type="button"
            onClick={handleClose}
            disabled={isImporting}
            title={t("common.close")}
            className="ml-auto rounded-lg p-1.5 text-slate-500 transition-colors hover:bg-white/5 hover:text-slate-200 disabled:opacity-40"
          >
            <X className="size-4" />
          </button>
        </header>

        <div className="space-y-4 overflow-y-auto px-5 py-4">
          {!isDesktopRuntime() ? (
            <p className="rounded-lg border border-dashed border-white/10 px-3 py-3 text-[11px] leading-relaxed text-slate-500">
              {t("mrpack.desktopOnly")} <code>npm run tauri:dev</code> {t("mrpack.startHint")}
            </p>
          ) : null}

          {/* Adım 1: dosya seçimi */}
          {!mrpackPath && !isInspecting ? (
            <div className="space-y-3">
              <button
                type="button"
                onClick={() => void pickFile()}
                className="flex w-full items-center justify-center gap-2 rounded-xl border border-dashed border-white/15 px-4 py-8 text-xs font-medium text-slate-300 transition-colors hover:border-forge-500/50 hover:text-forge-300"
              >
                <FolderOpen className="size-4" />
                {t("mrpack.pick")}
              </button>
              <p className="text-[11px] leading-relaxed text-slate-600">
                {t("mrpack.pickHint")}
              </p>
            </div>
          ) : null}

          {/* Adım 2: inceleniyor */}
          {isInspecting ? (
            <div className="flex items-center gap-2 rounded-lg border border-white/5 bg-slate-950/40 px-3 py-4 text-xs text-slate-500">
              <LoaderCircle className="size-4 animate-spin" />
              {t("mrpack.inspecting")}
            </div>
          ) : null}

          {/* Adım 3: önizleme */}
          {mrpackInfo && !lastImport ? (
            <div className="space-y-4">
              <div className="rounded-xl border border-white/5 bg-slate-950/40 p-4">
                <p className="text-sm font-semibold text-slate-100">{mrpackInfo.name}</p>
                {mrpackInfo.versionId ? (
                  <p className="font-mono text-[10px] text-slate-500">v{mrpackInfo.versionId}</p>
                ) : null}
                {mrpackInfo.summary ? (
                  <p className="mt-1.5 text-[11px] leading-relaxed text-slate-400">
                    {mrpackInfo.summary}
                  </p>
                ) : null}

                <dl className="mt-3 grid grid-cols-2 gap-x-4 gap-y-2 text-[11px]">
                  <div>
                    <dt className="text-slate-500">{t("common.minecraft")}</dt>
                    <dd className="font-mono text-slate-200">{mrpackInfo.mcVersion}</dd>
                  </div>
                  <div>
                    <dt className="text-slate-500">{t("mrpack.loader")}</dt>
                    <dd className="text-slate-200">
                      {LOADER_LABELS[mrpackInfo.loader] ?? mrpackInfo.loader}
                      {mrpackInfo.loaderVersion ? ` ${mrpackInfo.loaderVersion}` : ""}
                    </dd>
                  </div>
                  <div>
                    <dt className="text-slate-500">{t("mrpack.files")}</dt>
                    <dd className="text-slate-200">
                      {t("mrpack.filesCount", { n: mrpackInfo.fileCount })}
                    </dd>
                  </div>
                  <div>
                    <dt className="text-slate-500">{t("mrpack.size")}</dt>
                    <dd className="text-slate-200">{formatBytes(mrpackInfo.totalSize)}</dd>
                  </div>
                </dl>

                {mrpackInfo.skippedCount > 0 ? (
                  <p className="mt-3 text-[10px] text-slate-500">
                    {t("mrpack.skippedNote", { n: mrpackInfo.skippedCount })}
                  </p>
                ) : null}
              </div>

              <div className="space-y-1.5">
                <label
                  htmlFor="mrpack-instance-name"
                  className="block text-[11px] font-medium text-slate-400"
                >
                  {t("vp.profileName")}
                </label>
                <input
                  id="mrpack-instance-name"
                  value={instanceName}
                  onChange={(event) => setInstanceName(event.target.value)}
                  maxLength={48}
                  disabled={isImporting}
                  spellCheck={false}
                  className="w-full rounded-lg border border-white/10 bg-slate-950/60 px-3 py-2 text-xs text-slate-100 outline-none transition-colors placeholder:text-slate-600 focus:border-brand-500/60 focus:ring-2 focus:ring-brand-500/20 disabled:opacity-50"
                />
              </div>
            </div>
          ) : null}

          {/* İlerleme */}
          {progress ? (
            <div className="space-y-1.5 rounded-lg border border-white/5 bg-slate-950/40 p-3">
              <div className="flex items-center justify-between text-[11px]">
                <span className="flex items-center gap-1.5 text-slate-300">
                  {progress.finished ? (
                    <CheckCircle2 className="size-3.5 text-forge-400" />
                  ) : (
                    <LoaderCircle className="size-3.5 animate-spin text-forge-400" />
                  )}
                  {mrpackProgressText(t, progress)}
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

              <p className="truncate font-mono text-[10px] text-slate-600">
                {t("mrpack.stageSummary", {
                  stage: STAGE_KEYS[progress.stage]
                    ? t(STAGE_KEYS[progress.stage])
                    : progress.stage,
                  completed: progress.completedFiles,
                  total: progress.totalFiles,
                  downloaded: formatBytes(progress.downloadedBytes),
                  totalBytes: formatBytes(progress.totalBytes),
                })}
              </p>
            </div>
          ) : null}

          {/* Sonuç */}
          {lastImport ? (
            <div className="space-y-2 rounded-xl border border-forge-500/30 bg-forge-500/10 p-4">
              <p className="flex items-center gap-2 text-sm font-semibold text-forge-200">
                <CheckCircle2 className="size-4" />
                {t("mrpack.imported", { name: lastImport.packName })}
              </p>
              <p className="text-[11px] leading-relaxed text-slate-300">
                {t("mrpack.resultProfile", {
                  name: lastImport.instance.name,
                  mc: lastImport.instance.mcVersion,
                  loader:
                    LOADER_LABELS[lastImport.instance.loader] ?? lastImport.instance.loader,
                })}{" "}
                · {t("mrpack.resultFiles", { n: lastImport.filesInstalled })}
                {lastImport.filesSkipped > 0
                  ? ` · ${t("mrpack.resultSkipped", { n: lastImport.filesSkipped })}`
                  : ""}
                {lastImport.overridesCopied > 0
                  ? ` · ${t("mrpack.resultOverrides", { n: lastImport.overridesCopied })}`
                  : ""}{" "}
                · {formatBytes(lastImport.totalBytes)}
              </p>

              {lastImport.warnings.length > 0 ? (
                <ul className="space-y-1">
                  {lastImport.warnings.map((warning) => (
                    <li
                      key={`${warning.key}:${warning.message}`}
                      className="flex items-start gap-1.5 text-[10px] leading-relaxed text-amber-200/90"
                    >
                      <AlertTriangle className="mt-0.5 size-3 shrink-0" />
                      {noticeText(t, warning)}
                    </li>
                  ))}
                </ul>
              ) : null}
            </div>
          ) : null}
        </div>

        <footer className="flex items-center gap-2 border-t border-white/5 px-5 py-3">
          <button
            type="button"
            onClick={handleClose}
            disabled={isImporting}
            className="ml-auto rounded-lg border border-white/10 px-3 py-2 text-[11px] font-medium text-slate-400 transition-colors hover:text-slate-200 disabled:opacity-40"
          >
            {lastImport ? t("common.close") : t("common.cancel")}
          </button>

          {mrpackInfo && !lastImport ? (
            <button
              type="button"
              onClick={() => void importMrpack(mrpackPath ?? "", instanceName)}
              disabled={isImporting || instanceName.trim().length < 2}
              className="flex items-center gap-1.5 rounded-lg bg-forge-500 px-4 py-2 text-[11px] font-semibold text-slate-950 transition-colors hover:bg-forge-400 disabled:cursor-not-allowed disabled:bg-slate-700 disabled:text-slate-400"
            >
              {isImporting ? (
                <LoaderCircle className="size-3.5 animate-spin" />
              ) : (
                <PackagePlus className="size-3.5" />
              )}
              {t("mrpack.import")}
            </button>
          ) : null}
        </footer>
      </div>
    </div>
  );
}
