import { LoaderCircle, LogIn, UserRound } from "lucide-react";
import { useState } from "react";
import { useT } from "@/i18n";
import { useLauncherStore } from "@/store/useLauncherStore";

interface OfflineLoginCardProps {
  /**
   * `true` ise kart kendi panel çerçevesini çizmez (başka bir panelin içine
   * gömülü kullanılır — ör. Kütüphane'deki "Hesaplar" paneli).
   */
  embedded?: boolean;
}

export default function OfflineLoginCard({ embedded = false }: OfflineLoginCardProps) {
  const t = useT();
  const [username, setUsername] = useState("");
  const loginOffline = useLauncherStore((state) => state.loginOffline);
  const isLoggingIn = useLauncherStore((state) => state.isLoggingIn);

  const handleSubmit = async (event: React.FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    await loginOffline(username);
  };

  return (
    <section className={embedded ? "" : "mf-panel p-6"}>
      <div className="mb-4 flex items-center gap-3">
        <div className="mf-thumb grid size-10 place-items-center rounded-xl">
          <UserRound className="size-[18px] text-white/90" />
        </div>
        <div>
          <h2 className="text-base font-semibold text-slate-100">{t("offline.title")}</h2>
          <p className="text-[11px] text-slate-500">{t("offline.subtitle")}</p>
        </div>
      </div>

      <form onSubmit={handleSubmit} className="space-y-3">
        <div>
          <label htmlFor="offline-username" className="mb-1.5 block text-xs font-medium text-slate-400">
            {t("offline.username")}
          </label>
          <input
            id="offline-username"
            value={username}
            onChange={(event) => setUsername(event.target.value)}
            placeholder="Steve"
            maxLength={16}
            autoComplete="off"
            spellCheck={false}
            className="w-full rounded-xl border border-white/10 bg-white/[0.04] px-3 py-2 text-sm text-slate-100 outline-none transition-colors placeholder:text-slate-600 focus:border-brand-500/60 focus:ring-2 focus:ring-brand-500/20"
          />
          <p className="mt-1.5 text-[11px] text-slate-600">
            {t("offline.uuidHintBefore")}{" "}
            <code className="text-slate-500">OfflinePlayer:&lt;ad&gt;</code> {t("offline.uuidHintAfter")}
          </p>
        </div>

        <button
          type="submit"
          disabled={isLoggingIn || username.trim().length < 3}
          className="flex w-full items-center justify-center gap-2 rounded-lg bg-forge-500 px-4 py-2.5 text-sm font-semibold text-slate-950 transition-colors hover:bg-forge-400 disabled:cursor-not-allowed disabled:bg-slate-700 disabled:text-slate-400"
        >
          {isLoggingIn ? (
            <>
              <LoaderCircle className="size-4 animate-spin" />
              {t("offline.submitting")}
            </>
          ) : (
            <>
              <LogIn className="size-4" />
              {t("offline.submit")}
            </>
          )}
        </button>
      </form>
    </section>
  );
}
