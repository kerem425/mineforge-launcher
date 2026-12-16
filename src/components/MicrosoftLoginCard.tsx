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

/** Microsoft giriş kartı: cihaz kodu akışı (kod + bağlantı + yoklama durumu). */
export default function MicrosoftLoginCard() {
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
          <h2 className="text-base font-semibold">Microsoft ile Giriş Yap</h2>
          <p className="text-xs text-slate-500">
            Java Edition hesabı · resmi Xbox Live doğrulaması
          </p>
        </div>
      </div>

      {msDeviceCode ? (
        <div className="space-y-3">
          <p className="text-[11px] leading-relaxed text-slate-400">
            Tarayıcıda aşağıdaki adresi açın ve bu kodu girin:
          </p>

          <div className="flex items-center gap-2 rounded-xl border border-white/10 bg-slate-950/60 px-3 py-3">
            <span className="flex-1 text-center font-mono text-2xl font-bold tracking-[0.25em] text-forge-300">
              {msDeviceCode.userCode}
            </span>
            <button
              type="button"
              onClick={() => void copy(msDeviceCode.userCode)}
              title="Kodu kopyala"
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
              {msLoginStatus === "checking"
                ? "Onay kontrol ediliyor..."
                : "Kod onaylanması bekleniyor..."}
            </span>

            <button
              type="button"
              onClick={cancelMicrosoftLogin}
              className="flex items-center gap-1 rounded-md px-1.5 py-1 text-slate-500 transition-colors hover:bg-white/5 hover:text-slate-200"
            >
              <X className="size-3" />
              İptal
            </button>
          </div>

          <p className="text-[10px] leading-relaxed text-slate-600">
            Kodun geçerlilik süresi: {Math.round(msDeviceCode.expiresIn / 60)} dakika. Token'lar
            işletim sistemi güvenlik kasasında (keyring) saklanır.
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
                Kod alınıyor...
              </>
            ) : (
              <>
                <ShieldCheck className="size-4" />
                Microsoft ile Giriş Yap
              </>
            )}
          </button>

          <p className="text-[10px] leading-relaxed text-slate-600">
            Küçük bir kod gösterilir; kodu <code className="text-slate-500">microsoft.com/link</code>{" "}
            sayfasına girerek oturum açın. Erişim/yenileme token'ları düz metin saklanmaz; Windows
            Credential Manager / macOS Keychain / Secret Service kullanılır.
          </p>
        </div>
      )}
    </section>
  );
}
