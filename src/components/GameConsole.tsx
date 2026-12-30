import { useEffect, useMemo, useRef, useState } from "react";
import {
  AlertTriangle,
  ArrowDownToLine,
  Check,
  ChevronDown,
  Copy,
  Eraser,
  FileText,
  LoaderCircle,
  Terminal,
} from "lucide-react";
import { useT } from "@/i18n";
import { crashText } from "@/i18n/crash";
import { useLauncherStore } from "@/store/useLauncherStore";
import type { Language } from "@/types";

const formatTime = (iso: string, language: Language): string => {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return "";

  return date.toLocaleTimeString(language === "tr" ? "tr-TR" : "en-US", {
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  });
};

export default function GameConsole() {
  const t = useT();
  const language = useLauncherStore((state) => state.language);
  const consoleLines = useLauncherStore((state) => state.consoleLines);
  const runningInstanceId = useLauncherStore((state) => state.runningInstanceId);
  const lastLaunchExit = useLauncherStore((state) => state.lastLaunchExit);
  const lastCrashReport = useLauncherStore((state) => state.lastCrashReport);
  const instances = useLauncherStore((state) => state.instances);
  const clearConsole = useLauncherStore((state) => state.clearConsole);
  const openInstanceFolder = useLauncherStore((state) => state.openInstanceFolder);

  const formatDuration = (durationMs: number): string => {
    const totalSeconds = Math.round(durationMs / 1000);
    const minutes = Math.floor(totalSeconds / 60);
    const seconds = totalSeconds % 60;

    return minutes > 0
      ? t("console.durationMinutes", { minutes, seconds })
      : t("console.durationSeconds", { seconds });
  };

  const [autoScroll, setAutoScroll] = useState(true);
  const [collapsed, setCollapsed] = useState(false);
  const [copied, setCopied] = useState(false);

  const bodyRef = useRef<HTMLDivElement | null>(null);

  const runningInstance = useMemo(
    () => instances.find((instance) => instance.id === runningInstanceId) ?? null,
    [instances, runningInstanceId],
  );

  // Otomatik kaydırma: yeni satır geldiğinde en alta in.
  useEffect(() => {
    if (!autoScroll || collapsed) return;

    const body = bodyRef.current;
    if (body) body.scrollTop = body.scrollHeight;
  }, [consoleLines, autoScroll, collapsed]);

  const copyLogs = async () => {
    const text = consoleLines.map((line) => `[${line.stream}] ${line.line}`).join("\n");

    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1500);
    } catch {
      // Pano erişimi yoksa sessizce geç.
    }
  };

  const analysis = lastLaunchExit?.crashAnalysis ?? null;

  // Teşhis metni seçili dilde üretilir (`code` → çeviri; bilinmeyen kodda
  // Rust'ın Türkçe metinleri gösterilir).
  const crash = analysis
    ? crashText(language, analysis, {
        exitCode: lastLaunchExit?.exitCode ?? null,
        signal: lastLaunchExit?.signal ?? null,
        durationMs: lastLaunchExit?.durationMs,
      })
    : null;

  return (
    <section className="overflow-hidden rounded-2xl border border-white/5 bg-white/[0.03]">
      {/* Başlık */}
      <header className="flex flex-wrap items-center gap-3 border-b border-white/5 px-4 py-3">
        <div className="grid size-9 place-items-center rounded-lg bg-slate-900/70 text-slate-300">
          <Terminal className="size-4" />
        </div>
        <div className="min-w-0">
          <h2 className="text-sm font-semibold text-slate-100">{t("console.title")}</h2>
          <p className="text-[11px] text-slate-500">
            {runningInstanceId
              ? t("console.running", {
                  name: runningInstance?.name ?? t("console.profile"),
                  count: consoleLines.length,
                })
              : lastLaunchExit
                ? t("console.lastExit", {
                    code: lastLaunchExit.exitCode ?? lastLaunchExit.signal ?? "?",
                    duration: formatDuration(lastLaunchExit.durationMs),
                  })
                : t("console.idle")}
          </p>
        </div>

        {runningInstanceId ? (
          <span className="ml-auto flex items-center gap-1.5 rounded-full bg-forge-500/15 px-2.5 py-1 text-[11px] font-semibold text-forge-300">
            <LoaderCircle className="size-3.5 animate-spin" />
            {t("console.runningBadge")}
          </span>
        ) : null}

        <div
          className={
            runningInstanceId ? "flex items-center gap-1.5" : "ml-auto flex items-center gap-1.5"
          }
        >
          <button
            type="button"
            onClick={() => setAutoScroll((value) => !value)}
            title={autoScroll ? t("console.autoOff") : t("console.autoOn")}
            className={[
              "flex items-center gap-1.5 rounded-lg border px-2 py-1.5 text-[11px] font-medium transition-colors",
              autoScroll
                ? "border-forge-500/40 text-forge-300"
                : "border-white/10 text-slate-400 hover:text-slate-200",
            ].join(" ")}
          >
            <ArrowDownToLine className="size-3.5" />
            {t("console.auto")}
          </button>

          <button
            type="button"
            onClick={() => void copyLogs()}
            disabled={consoleLines.length === 0}
            title={t("console.copy")}
            className="rounded-lg border border-white/10 p-1.5 text-slate-400 transition-colors hover:text-slate-200 disabled:opacity-40"
          >
            {copied ? (
              <Check className="size-3.5 text-forge-400" />
            ) : (
              <Copy className="size-3.5" />
            )}
          </button>

          <button
            type="button"
            onClick={clearConsole}
            disabled={consoleLines.length === 0 && !lastLaunchExit}
            title={t("console.clear")}
            className="rounded-lg border border-white/10 p-1.5 text-slate-400 transition-colors hover:text-slate-200 disabled:opacity-40"
          >
            <Eraser className="size-3.5" />
          </button>

          <button
            type="button"
            onClick={() => setCollapsed((value) => !value)}
            title={collapsed ? t("console.expand") : t("console.collapse")}
            className="rounded-lg border border-white/10 p-1.5 text-slate-400 transition-colors hover:text-slate-200"
          >
            <ChevronDown className={collapsed ? "size-3.5" : "size-3.5 rotate-180"} />
          </button>
        </div>
      </header>

      {/* Çökme analizi kartı */}
      {analysis && crash ? (
        analysis.isCrash ? (
          <div className="mx-4 mt-4 rounded-xl border border-red-500/30 bg-red-500/10 p-4">
            <div className="flex items-start gap-3">
              <AlertTriangle className="mt-0.5 size-4 shrink-0 text-red-400" />
              <div className="min-w-0 flex-1">
                <p className="text-sm font-semibold text-red-200">{crash.title}</p>
                <p className="mt-1 text-[11px] leading-relaxed text-red-200/80">
                  {crash.detail}
                </p>

                {crash.suggestions.length > 0 ? (
                  <ul className="mt-2.5 space-y-1">
                    {crash.suggestions.map((suggestion) => (
                      <li key={suggestion} className="text-[11px] leading-relaxed text-red-100/90">
                        • {suggestion}
                      </li>
                    ))}
                  </ul>
                ) : null}

                <p className="mt-2.5 font-mono text-[10px] text-red-300/70">
                  {t("console.exitCode", { code: lastLaunchExit?.exitCode ?? "—" })}
                  {lastLaunchExit?.signal != null
                    ? ` · ${t("console.signal", { signal: lastLaunchExit.signal })}`
                    : ""}
                  {lastLaunchExit
                    ? ` · ${t("console.duration", { duration: formatDuration(lastLaunchExit.durationMs) })}`
                    : ""}
                </p>

                {/* crash-reports/*.txt özeti: ilk 20 satır + klasörü aç */}
                {lastCrashReport ? (
                  <div className="mt-3 rounded-lg border border-white/10 bg-slate-950/50 p-3">
                    <div className="flex items-center gap-2">
                      <FileText className="size-3.5 shrink-0 text-red-300" />
                      <span className="min-w-0 flex-1 truncate font-mono text-[10px] text-slate-300">
                        {lastCrashReport.fileName}
                      </span>
                      <button
                        type="button"
                        onClick={() =>
                          void openInstanceFolder(
                            lastLaunchExit?.instanceId ?? "",
                            "crash-reports",
                          )
                        }
                        className="shrink-0 rounded-md border border-white/10 px-2 py-1 text-[10px] font-medium text-slate-300 transition-colors hover:text-slate-100"
                      >
                        {t("console.crashReportOpen")}
                      </button>
                    </div>

                    <details className="mt-2">
                      <summary className="cursor-pointer text-[10px] text-slate-400 select-none hover:text-slate-300">
                        {t("console.crashReportPreview", {
                          shown: lastCrashReport.preview.length,
                          total: lastCrashReport.lineCount,
                        })}
                      </summary>
                      <pre className="mt-2 max-h-40 overflow-auto rounded-md bg-slate-950/70 p-2 font-mono text-[10px] leading-relaxed whitespace-pre-wrap text-slate-400">
                        {lastCrashReport.preview.join("\n")}
                      </pre>
                    </details>
                  </div>
                ) : null}
              </div>
            </div>
          </div>
        ) : (
          <p className="mx-4 mt-4 rounded-xl border border-white/5 bg-slate-950/40 px-3 py-2 text-[11px] text-slate-400">
            {crash.title}
            {lastLaunchExit ? ` · ${formatDuration(lastLaunchExit.durationMs)}` : ""}
          </p>
        )
      ) : null}

      {/* Satırlar */}
      {!collapsed ? (
        <div
          ref={bodyRef}
          className="mt-4 max-h-64 min-h-[120px] overflow-y-auto bg-slate-950/50 px-4 py-3 font-mono text-[11px] leading-relaxed"
        >
          {consoleLines.length === 0 ? (
            <p className="text-slate-600">{t("console.empty")}</p>
          ) : (
            consoleLines.map((line, index) => (
              <div
                key={`${line.timestamp}-${index}`}
                className={line.stream === "stderr" ? "text-red-300/90" : "text-slate-300"}
                // Sanallaştırma (ADIM 12): ekranda olmayan satırların düzeni
                // atlanır (`content-visibility: auto`) → 300 satırlık tamponda
                // uzun loglarda kaydırma akıcı kalır; satır yüksekliği önceden
                // bilindiği için scrollbar zıplamaz (bağımlılık eklenmedi).
                style={{
                  contentVisibility: "auto",
                  containIntrinsicSize: "auto 1.35em",
                }}
              >
                <span className="mr-2 text-slate-600 select-none">
                  {formatTime(line.timestamp, language)}
                </span>
                {line.line}
              </div>
            ))
          )}
        </div>
      ) : null}
    </section>
  );
}
