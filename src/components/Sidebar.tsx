import { Pickaxe, Puzzle, Settings as SettingsIcon, Home, LogOut, UserRound } from "lucide-react";
import type { LucideIcon } from "lucide-react";
import { useT } from "@/i18n";
import { useLauncherStore } from "@/store/useLauncherStore";
import type { LauncherPage } from "@/types";

interface NavItem {
  id: LauncherPage;
  labelKey: string;
  icon: LucideIcon;
}

const NAV_ITEMS: NavItem[] = [
  { id: "home", labelKey: "nav.home", icon: Home },
  { id: "mods", labelKey: "nav.mods", icon: Puzzle },
  { id: "settings", labelKey: "nav.settings", icon: SettingsIcon },
];

export default function Sidebar() {
  const t = useT();
  const activePage = useLauncherStore((state) => state.activePage);
  const setActivePage = useLauncherStore((state) => state.setActivePage);
  const account = useLauncherStore((state) => state.account);
  const logout = useLauncherStore((state) => state.logout);
  const appVersion = useLauncherStore((state) => state.appVersion);

  return (
    <aside className="flex w-64 shrink-0 flex-col border-r border-white/5 bg-slate-950/60 backdrop-blur-xl">
      {/* Logo */}
      <div className="flex items-center gap-3 px-6 pt-10 pb-8" data-tauri-drag-region>
        <div className="grid size-10 place-items-center rounded-xl bg-gradient-to-br from-forge-400 to-forge-700 shadow-lg shadow-forge-900/40">
          <Pickaxe className="size-5 text-slate-950" strokeWidth={2.4} />
        </div>
        <div data-tauri-drag-region>
          <p className="text-sm font-semibold tracking-wide">MineForge</p>
          <p className="text-[11px] text-slate-500">{t("sidebar.version", { version: appVersion })}</p>
        </div>
      </div>

      {/* Navigasyon */}
      <nav className="flex flex-1 flex-col gap-1 px-3">
        {NAV_ITEMS.map((item) => {
          const isActive = activePage === item.id;
          const Icon = item.icon;

          return (
            <button
              key={item.id}
              type="button"
              onClick={() => setActivePage(item.id)}
              className={[
                "group flex items-center gap-3 rounded-lg px-3 py-2.5 text-sm font-medium transition-colors",
                isActive
                  ? "bg-forge-500/15 text-forge-300"
                  : "text-slate-400 hover:bg-white/5 hover:text-slate-100",
              ].join(" ")}
            >
              <Icon
                className={isActive ? "size-4 text-forge-400" : "size-4 text-slate-500 group-hover:text-slate-300"}
              />
              {t(item.labelKey)}
            </button>
          );
        })}
      </nav>

      {/* Hesap özeti */}
      <div className="m-3 rounded-xl border border-white/5 bg-white/[0.03] p-3">
        {account ? (
          <div className="flex items-center gap-3">
            <div className="grid size-9 place-items-center rounded-lg bg-forge-500/15 text-forge-300">
              <UserRound className="size-4" />
            </div>
            <div className="min-w-0 flex-1">
              <p className="truncate text-sm font-medium">{account.username}</p>
              <p className="text-[11px] uppercase tracking-wider text-slate-500">
                {account.accountType === "offline" ? t("sidebar.offline") : t("sidebar.microsoft")}
              </p>
            </div>
            <button
              type="button"
              onClick={() => void logout()}
              title={t("sidebar.logout")}
              className="rounded-md p-1.5 text-slate-500 transition-colors hover:bg-red-500/10 hover:text-red-400"
            >
              <LogOut className="size-4" />
            </button>
          </div>
        ) : (
          <p className="text-center text-[11px] leading-relaxed text-slate-500">
            {t("sidebar.notLoggedIn")}
            <br />
            {t("sidebar.loginHint")}
          </p>
        )}
      </div>
    </aside>
  );
}
