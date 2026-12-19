import { useState } from "react";
import {
  Check,
  Copy,
  ExternalLink,
  LoaderCircle,
  ShieldCheck,
  X,
} from "lucide-react";
import { useLauncherStore } from "@/store/useLauncherStore";
import { useT } from "@/i18n";

/** Microsoft giriş kartı: cihaz kodu akışı (kod + bağlantı + yoklama durumu). */
export default function MicrosoftLoginCard() {
  const t = useT();
  const msDeviceCode = useLauncherStore((state) => state.msDeviceCode);
  const msLoginStatus = useLauncherStore((state) => state.msLoginStatus);
  const isStarting = useLauncherStore((state) => state.isStartingMsLogin);
  const startMicrosoftLogin = useLauncherStore((state) => state.startMicrosoftLogin);
  const cancelMicrosoftLogin = useLauncherStore((state) => state.cancelMicrosoftLogin);

  const [copied, setCopied] = useState(false);

  const copy = async (value: string) => {
    try {
      await navigator.clipboard.writeText(value);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1500);
    } catch {
      // Pano erişimi yoksa sessizce geç.
    }
  };

  const isBusy = isStarting || msLoginStatus === "starting";

  return (
    <section className="rounded-2xl border border-white/5 bg-white/[0.03] p-6">
      <div className="mb-4 flex items-center gap-3">
        <div className="grid size-10 place-items-center rounded-xl bg-sky-500/15 text-sky-300">
          <ShieldCheck className="size-5" />
        </div>
        <div>
          <h2 className="text-base font-semibold">{t("ms.title")}</h2>
          <p className="text-xs text-slate-500">{t("ms.subtitle")}</p>
        </div>
      </div>

      {msDeviceCode ? (
        <div className="space-y-3">
          <p className="text-[11px] leading-relaxed text-slate-400">{t("ms.openHint")}</p>

          <div className="flex items-center gap-2 rounded-xl border border-white/10 bg-slate-950/60 px-3 py-3">
            <span className="flex-1 text-center font-mono text-2xl font-bold tracking-[0.25em] text-forge-300">
              {msDeviceCode.userCode}
            </span>
            <button
              type="button"
              onClick={() => void copy(msDeviceCode.userCode)}
              title={t("ms.copyCode")}
              className="rounded-lg border border-white/10 p-2 text-slate-400 transition-colors hover:text-slate-200"
            >
              {copied ? (
                <Check className="size-4 text-forge-400" />
              ) : (
                <Copy className="size-4" />
              )}
            </button>
          </div>

          <a
            href={msDeviceCode.verificationUri}
            target="_blank"
            rel="noreferrer"
            className="flex items-center justify-center gap-1.5 rounded-lg bg-sky-500 px-3 py-2 text-xs font-semibold text-slate-950 transition-colors hover:bg-sky-400"
          >
            <ExternalLink className="size-3.5" />
            {msDeviceCode.verificationUri.replace(/^https?:\/\//, "")}
          </a>

          <div className="flex items-center justify-between gap-2 rounded-lg border border-white/5 bg-slate-950/40 px-3 py-2 text-[11px] text-slate-400">
            <span className="flex items-center gap-1.5">
              <LoaderCircle className="size-3.5 animate-spin text-forge-400" />
              {msLoginStatus === "checking" ? t("ms.checking") : t("ms.waiting")}
            </span>

            <button
              type="button"
              onClick={cancelMicrosoftLogin}
              className="flex items-center gap-1 rounded-md px-1.5 py-1 text-slate-500 transition-colors hover:bg-white/5 hover:text-slate-200"
            >
              <X className="size-3" />
              {t("ms.cancel")}
            </button>
          </div>

          <p className="text-[10px] leading-relaxed text-slate-600">
            {t("ms.expires", { minutes: Math.round(msDeviceCode.expiresIn / 60) })}
          </p>
        </div>
      ) : (
        <div className="space-y-3">
          <button
            type="button"
            onClick={() => void startMicrosoftLogin()}
            disabled={isBusy}
            className="flex w-full items-center justify-center gap-2 rounded-lg bg-sky-500 px-4 py-2.5 text-sm font-semibold text-slate-950 transition-colors hover:bg-sky-400 disabled:cursor-not-allowed disabled:bg-slate-700 disabled:text-slate-400"
          >
            {isBusy ? (
              <>
                <LoaderCircle className="size-4 animate-spin" />
                {t("ms.gettingCode")}
              </>
            ) : (
              <>
                <ShieldCheck className="size-4" />
                {t("ms.submit")}
              </>
            )}
          </button>

          <p className="text-[10px] leading-relaxed text-slate-600">
            {t("ms.hintBefore")} <code className="text-slate-500">microsoft.com/link</code>{" "}
            {t("ms.hintAfter")}
          </p>
        </div>
      )}
    </section>
  );
}
