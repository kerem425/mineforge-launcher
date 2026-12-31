import { useState } from "react";
import {
  ArrowUpRight,
  Boxes,
  FileArchive,
  FolderPlus,
  LoaderCircle,
  Play,
  Puzzle,
  RefreshCw,
  Settings as SettingsIcon,
  Trash2,
} from "lucide-react";
import type { LucideIcon } from "lucide-react";
import GameConsole from "@/components/GameConsole";
import InstanceCard from "@/components/InstanceCard";
import InstanceSettingsModal from "@/components/InstanceSettingsModal";
import LoaderProgressCard from "@/components/LoaderProgressCard";
import MicrosoftLoginCard from "@/components/MicrosoftLoginCard";
import MrpackImportModal from "@/components/MrpackImportModal";
import OfflineLoginCard from "@/components/OfflineLoginCard";
import SkinPreview from "@/components/SkinPreview";
import VersionPickerModal from "@/components/VersionPickerModal";
import { useT } from "@/i18n";
import { useLauncherStore } from "@/store/useLauncherStore";
import type { Instance, Language } from "@/types";

const LOADER_LABELS: Record<Instance["loader"], string> = {
  vanilla: "Vanilla",
  fabric: "Fabric",
  forge: "Forge",
  neoforge: "NeoForge",
  quilt: "Quilt",
};

const formatPlayedAt = (value: string, language: Language): string => {
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return value;

  return date.toLocaleString(language === "tr" ? "tr-TR" : "en-US", {
    day: "2-digit",
    month: "short",
    hour: "2-digit",
    minute: "2-digit",
  });
};

interface QuickAction {
  id: string;
  titleKey: string;
  hintKey: string;
  icon: LucideIcon;
  onClick: () => void;
}

/** Hızlı işlem kartı (referanstaki alt sıra kartlarının karşılığı). */
function QuickActionCard({ action }: { action: QuickAction }) {
  const t = useT();
  const Icon = action.icon;

  return (
    <button
      type="button"
      onClick={action.onClick}
      className="mf-panel group flex items-stretch gap-3 p-3 text-left transition-colors hover:border-brand-500/40"
    >
      <span className="mf-thumb grid w-[72px] shrink-0 place-items-center rounded-[14px]">
        <Icon className="size-6 text-white/90" />
      </span>
      <span className="flex min-w-0 flex-1 flex-col">
        <span className="text-sm font-semibold text-slate-100">{t(action.titleKey)}</span>
        <span className="mt-1 text-[11px] leading-relaxed text-slate-500">
          {t(action.hintKey)}
        </span>
        <span className="mt-2 ml-auto grid size-7 place-items-center rounded-lg bg-brand-500/15 text-brand-300 transition-colors group-hover:bg-brand-500/35">
          <ArrowUpRight className="size-3.5" />
        </span>
      </span>
    </button>
  );
}

export default function HomePage() {
  const t = useT();
  const [isPickerOpen, setIsPickerOpen] = useState(false);
  const [settingsInstance, setSettingsInstance] = useState<Instance | null>(null);

  // Mod paketi modalı store'da: pencereye `.mrpack` sürüklenince de açılır.
  const isMrpackOpen = useLauncherStore((state) => state.isMrpackModalOpen);
  const setMrpackModalOpen = useLauncherStore((state) => state.setMrpackModalOpen);
  const setActivePage = useLauncherStore((state) => state.setActivePage);

  const account = useLauncherStore((state) => state.account);
  const language = useLauncherStore((state) => state.language);
  const appVersion = useLauncherStore((state) => state.appVersion);
  const accounts = useLauncherStore((state) => state.accounts);
  const switchAccount = useLauncherStore((state) => state.switchAccount);
  const removeAccount = useLauncherStore((state) => state.removeAccount);
  const logout = useLauncherStore((state) => state.logout);
  const instances = useLauncherStore((state) => state.instances);
  const memoryMb = useLauncherStore((state) => state.memoryMb);
  const javaInstallations = useLauncherStore((state) => state.javaInstallations);
  const launchingInstanceId = useLauncherStore((state) => state.launchingInstanceId);
  const runningInstanceId = useLauncherStore((state) => state.runningInstanceId);
  const consoleLines = useLauncherStore((state) => state.consoleLines);
  const lastLaunchExit = useLauncherStore((state) => state.lastLaunchExit);
  const launchInstance = useLauncherStore((state) => state.launchInstance);
  const deleteInstance = useLauncherStore((state) => state.deleteInstance);
  const openInstanceFolder = useLauncherStore((state) => state.openInstanceFolder);
  const refreshMicrosoftAccount = useLauncherStore((state) => state.refreshMicrosoftAccount);
  const isRefreshingAccount = useLauncherStore((state) => state.isRefreshingAccount);

  // Konsol paneli yalnızca bir etkinlik varsa gösterilir (sade arayüz).
  const showConsole =
    runningInstanceId !== null || consoleLines.length > 0 || lastLaunchExit !== null;

  // Hero: çalışan → başlatılan → en son oynanan → ilk profil.
  const heroInstance =
    instances.find((item) => item.id === runningInstanceId) ??
    instances.find((item) => item.id === launchingInstanceId) ??
    [...instances].sort((a, b) => (b.lastPlayedAt ?? "").localeCompare(a.lastPlayedAt ?? ""))[0] ??
    null;

  const heroLaunching = heroInstance !== null && launchingInstanceId === heroInstance.id;
  const heroIsRunning = heroInstance !== null && runningInstanceId === heroInstance.id;

  const quickActions: QuickAction[] = [
    {
      id: "version",
      titleKey: "home.addVersion",
      hintKey: "home.quick.addVersionHint",
      icon: FolderPlus,
      onClick: () => setIsPickerOpen(true),
    },
    {
      id: "mrpack",
      titleKey: "home.importPack",
      hintKey: "home.quick.importHint",
      icon: FileArchive,
      onClick: () => setMrpackModalOpen(true),
    },
    {
      id: "mods",
      titleKey: "nav.mods",
      hintKey: "home.quick.modsHint",
      icon: Puzzle,
      onClick: () => setActivePage("mods"),
    },
    {
      id: "settings",
      titleKey: "nav.settings",
      hintKey: "home.quick.settingsHint",
      icon: SettingsIcon,
      onClick: () => setActivePage("settings"),
    },
  ];

  return (
    <div className="animate-fade-up space-y-5">
      {/* Üst sıra: hero + hesap kartı */}
      <div className="grid gap-5 xl:grid-cols-[minmax(0,1fr)_310px]">
        <section className="mf-hero relative flex min-h-[272px] flex-col overflow-hidden rounded-[22px] p-7">
          <Boxes className="pointer-events-none absolute -right-8 -bottom-10 size-56 text-white/[0.05]" />

          <div className="relative z-10 flex flex-1 flex-col gap-3">
            <div className="flex flex-wrap items-center gap-2">
              <span className="rounded-full border border-white/15 bg-white/10 px-3 py-1 text-[10px] font-semibold tracking-[0.18em] text-brand-100 uppercase backdrop-blur">
                {heroInstance ? LOADER_LABELS[heroInstance.loader] : "MineForge"}
              </span>
              {heroIsRunning ? (
                <span className="flex items-center gap-1.5 rounded-full bg-forge-500/20 px-3 py-1 text-[10px] font-semibold text-forge-200">
                  <span className="animate-glow-pulse size-1.5 rounded-full bg-forge-400" />
                  {t("card.running")}
                </span>
              ) : null}
            </div>

            <h1 className="text-3xl leading-tight font-bold tracking-tight text-white sm:text-4xl">
              {heroInstance ? `Minecraft ${heroInstance.mcVersion}` : t("home.hero.empty")}
            </h1>

            <p className="max-w-xl text-xs leading-relaxed text-slate-300/85">
              {heroInstance
                ? t("home.hero.summary", {
                    name: heroInstance.name,
                    memory: heroInstance.memoryMb,
                    played: heroInstance.lastPlayedAt
                      ? formatPlayedAt(heroInstance.lastPlayedAt, language)
                      : t("card.neverPlayed"),
                  })
                : t("home.hero.emptyHint")}
            </p>

            <div className="flex flex-wrap items-center gap-2">
              <span className="rounded-lg border border-white/10 bg-white/[0.06] px-2.5 py-1 text-[10px] font-medium text-slate-300">
                {t("home.stat.instances")}: {instances.length}
              </span>
              <span className="rounded-lg border border-white/10 bg-white/[0.06] px-2.5 py-1 text-[10px] font-medium text-slate-300">
                {t("home.stat.ram")}: {(memoryMb / 1024).toFixed(1)} GB
              </span>
              <span className="rounded-lg border border-white/10 bg-white/[0.06] px-2.5 py-1 text-[10px] font-medium text-slate-300">
                {t("home.stat.java")}: {javaInstallations.length}
              </span>
            </div>

            <div className="mt-auto flex flex-wrap items-center gap-3 pt-3">
              {heroInstance ? (
                <>
                  <button
                    type="button"
                    onClick={() => void launchInstance(heroInstance.id)}
                    disabled={heroLaunching || heroIsRunning}
                    title={t("card.playTitle", { name: heroInstance.name })}
                    className="flex items-center gap-2 rounded-xl bg-forge-500 px-6 py-3 text-sm font-bold tracking-wide text-slate-950 uppercase shadow-[0_18px_40px_-16px_rgba(16,185,129,0.95)] transition-colors hover:bg-forge-400 disabled:cursor-not-allowed disabled:bg-slate-700/80 disabled:text-slate-400 disabled:shadow-none"
                  >
                    {heroLaunching || heroIsRunning ? (
                      <LoaderCircle className="size-4 animate-spin" />
                    ) : (
                      <Play className="size-4" />
                    )}
                    {t("home.hero.launch")} {heroInstance.mcVersion}
                  </button>

                  <button
                    type="button"
                    onClick={() => setSettingsInstance(heroInstance)}
                    title={t("home.hero.quickSettings")}
                    className="grid size-11 place-items-center rounded-xl border border-white/15 bg-white/5 text-slate-200 transition-colors hover:border-forge-400/60 hover:text-forge-300"
                  >
                    <SettingsIcon className="size-4" />
                  </button>
                </>
              ) : (
                <button
                  type="button"
                  onClick={() => setIsPickerOpen(true)}
                  className="flex items-center gap-2 rounded-xl bg-forge-500 px-6 py-3 text-sm font-bold tracking-wide text-slate-950 uppercase shadow-[0_18px_40px_-16px_rgba(16,185,129,0.95)] transition-colors hover:bg-forge-400"
                >
                  <FolderPlus className="size-4" />
                  {t("home.addVersion")}
                </button>
              )}
            </div>
          </div>
        </section>

        {/* Hesap kartı (referanstaki sağ kart) */}
        <div className="space-y-4">
          {account ? (
            <>
              <SkinPreview skinUrl={account.skinUrl} username={account.username} />

              <section className="mf-panel p-4">
                <div className="mx-auto h-1 w-28 rounded-full bg-gradient-to-r from-brand-300 via-brand-500 to-brand-700" />
                <p className="mt-3 truncate text-center text-base font-semibold text-slate-100">
                  {account.username}
                </p>
                <p className="text-center text-[10px] font-semibold tracking-[0.22em] text-brand-300/80 uppercase">
                  {account.accountType === "offline"
                    ? t("sidebar.offline")
                    : t("sidebar.microsoft")}
                </p>

                <div className="mt-4 grid gap-2">
                  <button
                    type="button"
                    onClick={() => setActivePage("settings")}
                    className="w-full rounded-xl border border-brand-500/40 bg-brand-500/15 px-3 py-2 text-xs font-semibold text-brand-100 transition-colors hover:bg-brand-500/25"
                  >
                    {t("home.account.manage")}
                  </button>

                  {account.accountType === "microsoft" ? (
                    <button
                      type="button"
                      onClick={() => void refreshMicrosoftAccount()}
                      disabled={isRefreshingAccount}
                      title={t("home.session.refreshTitle")}
                      className="flex w-full items-center justify-center gap-2 rounded-xl border border-sky-500/30 bg-sky-500/10 px-3 py-2 text-xs font-medium text-sky-200 transition-colors hover:bg-sky-500/20 disabled:cursor-not-allowed disabled:opacity-50"
                    >
                      {isRefreshingAccount ? (
                        <>
                          <LoaderCircle className="size-3.5 animate-spin" />
                          {t("home.session.refreshing")}
                        </>
                      ) : (
                        <>
                          <RefreshCw className="size-3.5" />
                          {t("home.session.refresh")}
                        </>
                      )}
                    </button>
                  ) : null}

                  <button
                    type="button"
                    onClick={() => void logout()}
                    className="w-full rounded-xl border border-white/10 px-3 py-2 text-xs font-medium text-slate-400 transition-colors hover:border-red-500/30 hover:text-red-300"
                  >
                    {t("sidebar.logout")}
                  </button>
                </div>
              </section>
            </>
          ) : (
            <>
              <MicrosoftLoginCard />
              <OfflineLoginCard />
            </>
          )}
        </div>
      </div>

      {/* Hızlı işlemler (referanstaki alt kart satırı) */}
      <section>
        <h2 className="mb-3 text-[11px] font-semibold tracking-[0.28em] text-slate-500 uppercase">
          {t("home.quick.title")}
        </h2>
        <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-4">
          {quickActions.map((action) => (
            <QuickActionCard key={action.id} action={action} />
          ))}
        </div>
      </section>

      {/* Kütüphane + oturum */}
      <div className="grid gap-5 xl:grid-cols-[minmax(0,1fr)_310px]">
        <section className="space-y-4">
          <div className="flex items-center justify-between gap-2">
            <h2 className="text-[11px] font-semibold tracking-[0.28em] text-slate-500 uppercase">
              {t("home.versions")}
            </h2>
            <span className="text-[11px] text-slate-500">
              {t("topbar.profiles", { count: instances.length })}
            </span>
          </div>

          {instances.length === 0 ? (
            <div className="rounded-[20px] border border-dashed border-white/10 bg-white/[0.02] px-6 py-14 text-center">
              <Boxes className="mx-auto size-8 text-slate-700" />
              <p className="mt-3 text-sm font-medium text-slate-300">{t("home.empty.title")}</p>
              <p className="mx-auto mt-1 max-w-sm text-xs leading-relaxed text-slate-500">
                {t("home.empty.hint")}
              </p>
            </div>
          ) : (
            <div className="grid gap-4 sm:grid-cols-2">
              {instances.map((instance) => (
                <InstanceCard
                  key={instance.id}
                  instance={instance}
                  isLaunching={launchingInstanceId === instance.id}
                  isRunning={runningInstanceId === instance.id}
                  onLaunch={(instanceId) => void launchInstance(instanceId)}
                  onDelete={(instanceId) => void deleteInstance(instanceId)}
                  onSettings={setSettingsInstance}
                  onOpenFolder={(instanceId) => void openInstanceFolder(instanceId)}
                />
              ))}
            </div>
          )}

          <LoaderProgressCard />

          {showConsole ? <GameConsole /> : null}
        </section>

        <aside className="space-y-4">
          {account ? (
            <>
              {/* Oturum bilgileri */}
              <section className="mf-panel p-5">
                <h2 className="text-sm font-semibold text-slate-100">{t("home.session")}</h2>
                <dl className="mt-3 space-y-2.5 text-xs">
                  <div className="flex items-center justify-between gap-3">
                    <dt className="text-slate-500">{t("home.session.user")}</dt>
                    <dd className="font-medium text-slate-200">{account.username}</dd>
                  </div>
                  <div className="flex items-center justify-between gap-3">
                    <dt className="text-slate-500">{t("home.session.mode")}</dt>
                    <dd className="font-medium text-slate-200">
                      {account.accountType === "offline"
                        ? t("home.session.offlineMode")
                        : t("sidebar.microsoft")}
                    </dd>
                  </div>
                  <div className="flex items-start justify-between gap-3">
                    <dt className="shrink-0 text-slate-500">{t("home.session.uuid")}</dt>
                    <dd className="text-right font-mono text-[11px] break-all text-slate-300">
                      {account.uuid}
                    </dd>
                  </div>
                  {account.accountType === "microsoft" ? (
                    <>
                      <div className="flex items-center justify-between gap-3">
                        <dt className="text-slate-500">{t("home.session.tokenStorage")}</dt>
                        <dd
                          className={[
                            "font-medium",
                            account.tokenStorage === "file" ? "text-amber-300" : "text-forge-300",
                          ].join(" ")}
                        >
                          {account.tokenStorage === "file"
                            ? t("home.session.storageFile")
                            : t("home.session.storageKeyring")}
                        </dd>
                      </div>
                      {account.expiresAt ? (
                        <div className="flex items-center justify-between gap-3">
                          <dt className="text-slate-500">{t("home.session.tokenExpires")}</dt>
                          <dd className="font-medium text-slate-300">
                            {new Date(account.expiresAt).toLocaleString(
                              language === "tr" ? "tr-TR" : "en-US",
                              {
                                day: "2-digit",
                                month: "short",
                                hour: "2-digit",
                                minute: "2-digit",
                              },
                            )}
                          </dd>
                        </div>
                      ) : null}
                    </>
                  ) : null}
                </dl>

                {account.tokenStorage === "file" ? (
                  <p className="mt-3 rounded-xl border border-amber-500/30 bg-amber-500/10 px-3 py-2 text-[10px] leading-relaxed text-amber-200/90">
                    {t("home.session.keyringWarning")}
                  </p>
                ) : null}
              </section>

              {/* Çoklu hesap listesi */}
              {accounts.length > 0 ? (
                <section className="mf-panel p-5">
                  <p className="text-[11px] font-semibold tracking-wider text-slate-500 uppercase">
                    {t("home.accounts.title")} ({accounts.length})
                  </p>

                  <ul className="mt-2.5 space-y-1.5">
                    {accounts.map((item) => {
                      const isActive = item.id === account.id;

                      return (
                        <li
                          key={item.id}
                          className={[
                            "flex items-center gap-2 rounded-xl border px-2.5 py-2",
                            isActive
                              ? "border-brand-500/40 bg-brand-500/10"
                              : "border-white/5 bg-slate-950/40",
                          ].join(" ")}
                        >
                          <div className="min-w-0 flex-1">
                            <p className="truncate text-xs font-medium text-slate-200">
                              {item.username}
                            </p>
                            <p className="text-[10px] tracking-wider text-slate-500 uppercase">
                              {item.accountType === "offline"
                                ? t("sidebar.offline")
                                : t("sidebar.microsoft")}
                              {isActive ? ` · ${t("home.accounts.active")}` : ""}
                            </p>
                          </div>

                          {isActive ? null : (
                            <button
                              type="button"
                              onClick={() => void switchAccount(item.id)}
                              className="shrink-0 rounded-md border border-white/10 px-2 py-1 text-[10px] font-medium text-slate-300 transition-colors hover:border-brand-500/40 hover:text-brand-200"
                            >
                              {t("home.accounts.use")}
                            </button>
                          )}

                          <button
                            type="button"
                            onClick={() => void removeAccount(item.id)}
                            title={t("home.accounts.remove")}
                            className="shrink-0 rounded-md border border-white/10 p-1 text-slate-500 transition-colors hover:border-red-500/30 hover:text-red-400"
                          >
                            <Trash2 className="size-3" />
                          </button>
                        </li>
                      );
                    })}
                  </ul>

                  <p className="mt-2.5 text-[10px] leading-relaxed text-slate-500">
                    {t("home.accounts.addHint")}
                  </p>

                  <div className="mt-3">
                    <MicrosoftLoginCard />
                  </div>
                </section>
              ) : null}
            </>
          ) : null}

          <section className="mf-panel p-5">
            <h2 className="text-sm font-semibold text-slate-100">{t("home.roadmap")}</h2>
            <ul className="mt-3 space-y-1.5 text-[11px] leading-relaxed text-slate-400">
              <li>• {t("home.roadmap.1")}</li>
              <li>• {t("home.roadmap.2")}</li>
              <li>• {t("home.roadmap.3")}</li>
              <li>• {t("home.roadmap.4")}</li>
              <li>• {t("home.roadmap.5")}</li>
            </ul>
            <p className="mt-3 border-t border-white/5 pt-3 text-[11px] text-slate-500">
              {t("home.about.version", { version: appVersion })}
            </p>
          </section>
        </aside>
      </div>

      <VersionPickerModal open={isPickerOpen} onClose={() => setIsPickerOpen(false)} />

      <MrpackImportModal open={isMrpackOpen} onClose={() => setMrpackModalOpen(false)} />

      <InstanceSettingsModal
        instance={settingsInstance}
        onClose={() => setSettingsInstance(null)}
      />
    </div>
  );
}
