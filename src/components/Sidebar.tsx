import { Home, LogOut, Pickaxe, Puzzle, Settings as SettingsIcon } from "lucide-react";
import type { LucideIcon } from "lucide-react";
import { useT } from "@/i18n";
import { useLauncherStore } from "@/store/useLauncherStore";
import type { LauncherPage } from "@/types";

interface NavItem {
  id: LauncherPage;
  labelKey: string;
  icon: LucideIcon;
}

/** Üstte toplanan ana gezinme öğeleri (Ayarlar rayın altına sabitlenir). */
const NAV_ITEMS: NavItem[] = [
  { id: "home", labelKey: "nav.home", icon: Home },
  { id: "mods", labelKey: "nav.mods", icon: Puzzle },
];

const SETTINGS_ITEM: NavItem = { id: "settings", labelKey: "nav.settings", icon: SettingsIcon };

interface RailButtonProps {
  item: NavItem;
  isActive: boolean;
  onSelect: (page: LauncherPage) => void;
  className?: string;
}

/**
 * Gezinme rayı düğmesi: ikon + mikro etiket.
 *
 * Etiket görünür kalır (E2E senaryoları `aside nav button` metninden
 * sayfayı bulur; erişilebilirlik için de gereklidir).
 */
function RailButton({ item, isActive, onSelect, className }: RailButtonProps) {
  const t = useT();
  const Icon = item.icon;

  return (
    <button
      type="button"
      onClick={() => onSelect(item.id)}
      title={t(item.labelKey)}
      aria-current={isActive ? "page" : undefined}
      className={[
        "group relative flex w-full flex-col items-center gap-1.5 rounded-2xl px-1 py-2.5 transition-colors",
        isActive
          ? "mf-rail-active bg-brand-500/[0.14] text-brand-100"
          : "text-slate-500 hover:bg-white/[0.04] hover:text-slate-200",
        className ?? "",
      ].join(" ")}
    >
      <span
        className={[
          "grid size-9 place-items-center rounded-xl transition-all",
          isActive
            ? "bg-brand-500/25 text-brand-100 shadow-[0_0_20px_-4px_rgba(139,92,246,0.95)]"
            : "bg-white/[0.04] group-hover:bg-white/[0.08]",
        ].join(" ")}
      >
        <Icon className="size-4" />
      </span>
      <span className="w-full px-0.5 text-center text-[8.5px] leading-tight font-semibold break-words uppercase">
        {t(item.labelKey)}
      </span>
    </button>
  );
}

export default function Sidebar() {
  const t = useT();
  const activePage = useLauncherStore((state) => state.activePage);
  const setActivePage = useLauncherStore((state) => state.setActivePage);
  const account = useLauncherStore((state) => state.account);
  const logout = useLauncherStore((state) => state.logout);
  const appVersion = useLauncherStore((state) => state.appVersion);

  return (
    <aside className="relative z-10 flex w-[104px] shrink-0 flex-col items-center gap-5 border-r border-white/[0.06] bg-[#0d0a1c]/60 px-3 py-6">
      {/* Logo */}
      <div className="flex flex-col items-center gap-2" data-tauri-drag-region>
        <div className="grid size-11 place-items-center rounded-2xl bg-gradient-to-br from-brand-400 via-brand-500 to-brand-700 shadow-[0_12px_32px_-10px_rgba(139,92,246,0.95)]">
          <Pickaxe className="size-5 text-white" strokeWidth={2.4} />
        </div>
      </div>

      {/* Navigasyon rayı */}
      <nav className="flex w-full flex-1 flex-col items-center gap-1.5">
        {NAV_ITEMS.map((item) => (
          <RailButton
            key={item.id}
            item={item}
            isActive={activePage === item.id}
            onSelect={setActivePage}
          />
        ))}

        <RailButton
          item={SETTINGS_ITEM}
          isActive={activePage === "settings"}
          onSelect={setActivePage}
          className="mt-auto"
        />
      </nav>

      {/* Hesap / çıkış (rayın altı) */}
      {account ? (
        <div className="flex w-full flex-col items-center gap-2 border-t border-white/[0.06] pt-4">
          <div
            title={account.username}
            className="grid size-9 place-items-center rounded-xl border border-brand-500/30 bg-brand-500/10 text-[11px] font-semibold text-brand-200 uppercase"
          >
            {account.username.slice(0, 2)}
          </div>
          <button
            type="button"
            onClick={() => void logout()}
            title={t("sidebar.logout")}
            className="grid size-7 place-items-center rounded-lg text-slate-600 transition-colors hover:bg-red-500/10 hover:text-red-400"
          >
            <LogOut className="size-3.5" />
          </button>
        </div>
      ) : null}

      <p className="text-[9px] font-medium tracking-wider text-slate-600">
        {t("sidebar.version", { version: appVersion })}
      </p>
    </aside>
  );
}
