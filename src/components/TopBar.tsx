import { CloudDownload, Coffee, Gamepad2, Star, UserRound } from "lucide-react";
import type { LucideIcon } from "lucide-react";
import { useT } from "@/i18n";
import { useLauncherStore } from "@/store/useLauncherStore";
import type { LauncherPage } from "@/types";

/** Sayfa → gezinme anahtarı (üst bardaki kırıntı etiketi için). */
const PAGE_LABEL_KEYS: Record<LauncherPage, string> = {
  home: "nav.home",
  mods: "nav.mods",
  settings: "nav.settings",
};

interface PillProps {
  icon: LucideIcon;
  label: string;
  tone: "brand" | "mint" | "amber" | "dim";
}

const PILL_TONES: Record<PillProps["tone"], string> = {
  brand: "border-brand-500/30 bg-brand-500/[0.12] text-brand-200",
  mint: "border-forge-500/30 bg-forge-500/[0.12] text-forge-200",
  amber: "border-amber-500/30 bg-amber-500/[0.12] text-amber-200",
  dim: "border-white/10 bg-white/[0.04] text-slate-400",
};

function Pill({ icon: Icon, label, tone }: PillProps) {
  return (
    <span
      className={`flex items-center gap-1.5 rounded-full border px-3 py-1.5 text-[11px] font-medium whitespace-nowrap ${PILL_TONES[tone]}`}
    >
      <Icon className="size-3.5" />
      {label}
    </span>
  );
}

/**
 * Üst durum çubuğu: geçerli sayfa etiketi, profil/Java/hesap bilgi
 * pill'leri ve (varsa) güncelleme uyarısı.
 *
 * Referans tasarımdaki "oyuncu sayısı" + "Premium Profile" pill'lerinin
 * MineForge karşılığıdır; tüm veriler store'dan okunur (yalnızca görüntü).
 */
export default function TopBar() {
  const t = useT();
  const activePage = useLauncherStore((state) => state.activePage);
  const setActivePage = useLauncherStore((state) => state.setActivePage);
  const instances = useLauncherStore((state) => state.instances);
  const javaInstallations = useLauncherStore((state) => state.javaInstallations);
  const account = useLauncherStore((state) => state.account);
  const updaterStatus = useLauncherStore((state) => state.updaterStatus);
  const appVersion = useLauncherStore((state) => state.appVersion);

  const updateAvailable = Boolean(updaterStatus?.available);

  return (
    <header
      data-tauri-drag-region
      className="flex flex-wrap items-center gap-3 border-b border-white/[0.05] px-6 py-3.5"
    >
      <p
        data-tauri-drag-region
        className="text-[11px] font-semibold tracking-[0.3em] text-brand-300/80 uppercase"
      >
        {t(PAGE_LABEL_KEYS[activePage])}
      </p>

      <div className="mx-auto flex flex-wrap items-center gap-2">
        <Pill
          icon={Gamepad2}
          tone="brand"
          label={t("topbar.profiles", { count: instances.length })}
        />
        <Pill
          icon={Coffee}
          tone="mint"
          label={t("topbar.java", { count: javaInstallations.length })}
        />
        {account ? (
          account.accountType === "microsoft" ? (
            <Pill icon={Star} tone="brand" label={`${t("sidebar.microsoft")} · ${account.username}`} />
          ) : (
            <Pill icon={UserRound} tone="amber" label={`${t("topbar.offline")} · ${account.username}`} />
          )
        ) : (
          <Pill icon={UserRound} tone="dim" label={t("topbar.guest")} />
        )}
      </div>

      <div className="flex items-center gap-2">
        {updateAvailable ? (
          <button
            type="button"
            onClick={() => setActivePage("settings")}
            className="flex items-center gap-1.5 rounded-full border border-forge-500/40 bg-forge-500/[0.14] px-3 py-1.5 text-[11px] font-semibold text-forge-200 transition-colors hover:bg-forge-500/25"
          >
            <span className="animate-glow-pulse size-1.5 rounded-full bg-forge-400" />
            <CloudDownload className="size-3.5" />
            {t("topbar.update")}
          </button>
        ) : null}
        <span className="rounded-full border border-white/[0.07] bg-white/[0.03] px-3 py-1.5 font-mono text-[10px] text-slate-500">
          v{appVersion}
        </span>
      </div>
    </header>
  );
}
