import { useEffect, useMemo, useRef, useState } from "react";
import {
  AlertTriangle,
  ArrowDownToLine,
  Check,
  ChevronDown,
  Copy,
  Eraser,
  LoaderCircle,
  Terminal,
} from "lucide-react";
import { useLauncherStore } from "@/store/useLauncherStore";

const formatDuration = (durationMs: number): string => {
  const totalSeconds = Math.round(durationMs / 1000);
  const minutes = Math.floor(totalSeconds / 60);
  const seconds = totalSeconds % 60;

  return minutes > 0 ? `${minutes} dk ${seconds} sn` : `${seconds} sn`;
};

const formatTime = (iso: string): string => {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return "";

  return date.toLocaleTimeString("tr-TR", {
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  });
};

export default function GameConsole() {
  const consoleLines = useLauncherStore((state) => state.consoleLines);
  const runningInstanceId = useLauncherStore((state) => state.runningInstanceId);
  const lastLaunchExit = useLauncherStore((state) => state.lastLaunchExit);
  const instances = useLauncherStore((state) => state.instances);
  const clearConsole = useLauncherStore((state) => state.clearConsole);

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

  return (
    <section className="overflow-hidden rounded-2xl border border-white/5 bg-white/[0.03]">
      {/* Başlık */}
      <header className="flex flex-wrap items-center gap-3 border-b border-white/5 px-4 py-3">
        <div className="grid size-9 place-items-center rounded-lg bg-slate-900/70 text-slate-300">
          <Terminal className="size-4" />
        </div>
        <div className="min-w-0">
          <h2 className="text-sm font-semibold text-slate-100">Oyun Konsolu</h2>
          <p className="text-[11px] text-slate-500">
            {runningInstanceId
              ? `${runningInstance?.name ?? "Profil"} çalışıyor · ${consoleLines.length} satır`
              : lastLaunchExit
                ? `Son çıkış: ${lastLaunchExit.exitCode ?? lastLaunchExit.signal ?? "?"} · ${formatDuration(
                    lastLaunchExit.durationMs,
                  )}`
                : "Henüz çalışan oyun yok"}
          </p>
        </div>

        {runningInstanceId ? (
          <span className="ml-auto flex items-center gap-1.5 rounded-full bg-forge-500/15 px-2.5 py-1 text-[11px] font-semibold text-forge-300">
            <LoaderCircle className="size-3.5 animate-spin" />
            Çalışıyor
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
            title={autoScroll ? "Otomatik kaydırmayı kapat" : "Otomatik kaydırmayı aç"}
            className={[
              "flex items-center gap-1.5 rounded-lg border px-2 py-1.5 text-[11px] font-medium transition-colors",
              autoScroll
                ? "border-forge-500/40 text-forge-300"
                : "border-white/10 text-slate-400 hover:text-slate-200",
            ].join(" ")}
          >
            <ArrowDownToLine className="size-3.5" />
            Otomatik
          </button>

          <button
            type="button"
            onClick={() => void copyLogs()}
            disabled={consoleLines.length === 0}
            title="Logları panoya kopyala"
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
            title="Konsolu temizle"
            className="rounded-lg border border-white/10 p-1.5 text-slate-400 transition-colors hover:text-slate-200 disabled:opacity-40"
          >
            <Eraser className="size-3.5" />
          </button>

          <button
            type="button"
            onClick={() => setCollapsed((value) => !value)}
            title={collapsed ? "Konsolu aç" : "Konsolu daralt"}
            className="rounded-lg border border-white/10 p-1.5 text-slate-400 transition-colors hover:text-slate-200"
          >
            <ChevronDown className={collapsed ? "size-3.5" : "size-3.5 rotate-180"} />
          </button>
        </div>
      </header>

      {/* Çökme analizi kartı */}
      {analysis ? (
        analysis.isCrash ? (
          <div className="mx-4 mt-4 rounded-xl border border-red-500/30 bg-red-500/10 p-4">
            <div className="flex items-start gap-3">
              <AlertTriangle className="mt-0.5 size-4 shrink-0 text-red-400" />
              <div className="min-w-0 flex-1">
                <p className="text-sm font-semibold text-red-200">{analysis.title}</p>
                <p className="mt-1 text-[11px] leading-relaxed text-red-200/80">
                  {analysis.detail}
                </p>

                {analysis.suggestions.length > 0 ? (
                  <ul className="mt-2.5 space-y-1">
                    {analysis.suggestions.map((suggestion) => (
                      <li key={suggestion} className="text-[11px] leading-relaxed text-red-100/90">
                        • {suggestion}
                      </li>
                    ))}
                  </ul>
                ) : null}

                <p className="mt-2.5 font-mono text-[10px] text-red-300/70">
                  çıkış kodu: {lastLaunchExit?.exitCode ?? "—"}
                  {lastLaunchExit?.signal != null ? ` · sinyal: ${lastLaunchExit.signal}` : ""}
                  {lastLaunchExit ? ` · süre: ${formatDuration(lastLaunchExit.durationMs)}` : ""}
                </p>
              </div>
            </div>
          </div>
        ) : (
          <p className="mx-4 mt-4 rounded-xl border border-white/5 bg-slate-950/40 px-3 py-2 text-[11px] text-slate-400">
            {analysis.title}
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
            <p className="text-slate-600">
              Oyun başlatıldığında çıktı burada canlı olarak görünecek. "Oyna" ile başlatın.
            </p>
          ) : (
            consoleLines.map((line, index) => (
              <div
                key={`${line.timestamp}-${index}`}
                className={line.stream === "stderr" ? "text-red-300/90" : "text-slate-300"}
              >
                <span className="mr-2 text-slate-600 select-none">
                  {formatTime(line.timestamp)}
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
