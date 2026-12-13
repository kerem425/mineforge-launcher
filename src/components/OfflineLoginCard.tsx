import { LoaderCircle, LogIn, UserRound } from "lucide-react";
import { useState } from "react";
import { useLauncherStore } from "@/store/useLauncherStore";

export default function OfflineLoginCard() {
  const [username, setUsername] = useState("");
  const loginOffline = useLauncherStore((state) => state.loginOffline);
  const isLoggingIn = useLauncherStore((state) => state.isLoggingIn);

  const handleSubmit = async (event: React.FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    await loginOffline(username);
  };

  return (
    <section className="rounded-2xl border border-white/5 bg-white/[0.03] p-6">
      <div className="mb-4 flex items-center gap-3">
        <div className="grid size-10 place-items-center rounded-xl bg-forge-500/15 text-forge-300">
          <UserRound className="size-5" />
        </div>
        <div>
          <h2 className="text-base font-semibold">Çevrimdışı Giriş</h2>
          <p className="text-xs text-slate-500">Crack/offline mod — Microsoft hesabı gerekmez</p>
        </div>
      </div>

      <form onSubmit={handleSubmit} className="space-y-3">
        <div>
          <label htmlFor="offline-username" className="mb-1.5 block text-xs font-medium text-slate-400">
            Kullanıcı adı
          </label>
          <input
            id="offline-username"
            value={username}
            onChange={(event) => setUsername(event.target.value)}
            placeholder="Steve"
            maxLength={16}
            autoComplete="off"
            spellCheck={false}
            className="w-full rounded-lg border border-white/10 bg-slate-950/60 px-3 py-2 text-sm text-slate-100 outline-none transition-colors placeholder:text-slate-600 focus:border-forge-500/60 focus:ring-2 focus:ring-forge-500/20"
          />
          <p className="mt-1.5 text-[11px] text-slate-600">
            Offline UUID, Minecraft ile uyumlu olarak <code className="text-slate-500">OfflinePlayer:&lt;ad&gt;</code> MD5
            kuralıyla üretilir.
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
              Giriş yapılıyor...
            </>
          ) : (
            <>
              <LogIn className="size-4" />
              Çevrimdışı Giriş Yap
            </>
          )}
        </button>
      </form>
    </section>
  );
}
