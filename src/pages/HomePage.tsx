import { useState } from "react";
import {
  Boxes,
  Coffee,
  FileArchive,
  FolderPlus,
  LoaderCircle,
  MemoryStick,
  RefreshCw,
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
import type { Instance } from "@/types";

interface StatCardProps {
  label: string;
  value: string;
  hint: string;
  icon: LucideIcon;
}

function StatCard({ label, value, hint, icon: Icon }: StatCardProps) {
  return (
    <div className="rounded-xl border border-white/5 bg-white/[0.02] p-4">
      <div className="flex items-center justify-between">
        <p className="text-[11px] uppercase tracking-wider text-slate-500">{label}</p>
        <Icon className="size-4 text-forge-500/70" />
      </div>
      <p className="mt-2 text-xl font-semibold text-slate-100">{value}</p>
      <p className="mt-0.5 text-[11px] text-slate-600">{hint}</p>
    </div>
  );
}

export default function HomePage() {
  const t = useT();
  const [isPickerOpen, setIsPickerOpen] = useState(false);
  const [settingsInstance, setSettingsInstance] = useState<Instance | null>(null);

  // Mod paketi modalı store'da: pencereye `.mrpack` sürüklenince de açılır.
  const isMrpackOpen = useLauncherStore((state) => state.isMrpackModalOpen);
  const setMrpackModalOpen = useLauncherStore((state) => state.setMrpackModalOpen);

  const account = useLauncherStore((state) => state.account);
  const language = useLauncherStore((state) => state.language);
  const appVersion = useLauncherStore((state) => state.appVersion);
  const accounts = useLauncherStore((state) => state.accounts);
  const switchAccount = useLauncherStore((state) => state.switchAccount);
  const removeAccount = useLauncherStore((state) => state.removeAccount);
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

  return (
    <div className="animate-fade-up space-y-8">
      <header>
        <p className="text-[11px] font-semibold uppercase tracking-[0.35em] text-forge-400">MineForge</p>
        <h1 className="mt-2 text-3xl font-semibold tracking-tight">
          {account ? t("home.welcome", { name: account.username }) : t("home.library")}
        </h1>
        <p className="mt-1.5 max-w-2xl text-sm leading-relaxed text-slate-400">
          {t("home.subtitle")}
        </p>
      </header>

      <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
        <StatCard
          label={t("home.stat.instances")}
          value={String(instances.length)}
          hint={t("home.stat.instancesHint")}
          icon={Boxes}
        />
        <StatCard
          label={t("home.stat.ram")}
          value={`${(memoryMb / 1024).toFixed(1)} GB`}
          hint={t("home.stat.ramHint")}
          icon={MemoryStick}
        />
        <StatCard
          label={t("home.stat.java")}
          value={String(javaInstallations.length)}
          hint={t("home.stat.javaHint")}
          icon={Coffee}
        />
        <StatCard
          label={t("home.stat.account")}
          value={account ? account.username : t("home.stat.accountNone")}
          hint={
            account
              ? account.accountType === "offline"
                ? t("home.stat.accountOffline")
                : t("sidebar.microsoft")
              : t("home.stat.accountWaiting")
          }
          icon={FolderPlus}
        />
      </div>

      <div className="grid gap-6 lg:grid-cols-[1.6fr_1fr]">
        <section className="space-y-4">
          <div className="flex items-center justify-between gap-2">
            <h2 className="text-sm font-semibold uppercase tracking-wider text-slate-400">
              {t("home.versions")}
            </h2>
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={() => setMrpackModalOpen(true)}
                title={t("home.importPackTitle")}
                className="flex items-center gap-2 rounded-lg border border-white/10 px-3 py-1.5 text-xs font-medium text-slate-300 transition-colors hover:border-forge-500/40 hover:text-forge-300"
              >
                <FileArchive className="size-3.5" />
                {t("home.importPack")}
              </button>
              <button
                type="button"
                onClick={() => setIsPickerOpen(true)}
                className="flex items-center gap-2 rounded-lg border border-white/10 px-3 py-1.5 text-xs font-medium text-slate-300 transition-colors hover:border-forge-500/40 hover:text-forge-300"
              >
                <FolderPlus className="size-3.5" />
                {t("home.addVersion")}
              </button>
            </div>
          </div>

          {instances.length === 0 ? (
            <div className="rounded-2xl border border-dashed border-white/10 bg-white/[0.02] px-6 py-14 text-center">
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
              <SkinPreview skinUrl={account.skinUrl} username={account.username} />

              <section className="rounded-2xl border border-white/5 bg-white/[0.03] p-6">
                <h2 className="text-base font-semibold">{t("home.session")}</h2>
                <dl className="mt-4 space-y-3 text-xs">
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
                    <dd className="text-right font-mono text-[11px] break-all text-slate-300">{account.uuid}</dd>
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

                {account.accountType === "microsoft" ? (
                  <button
                    type="button"
                    onClick={() => void refreshMicrosoftAccount()}
                    disabled={isRefreshingAccount}
                    title={t("home.session.refreshTitle")}
                    className="mt-4 flex w-full items-center justify-center gap-2 rounded-lg border border-sky-500/30 bg-sky-500/10 px-3 py-2 text-xs font-medium text-sky-200 transition-colors hover:bg-sky-500/20 disabled:cursor-not-allowed disabled:opacity-50"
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

                {account.tokenStorage === "file" ? (
                  <p className="mt-3 rounded-lg border border-amber-500/30 bg-amber-500/10 px-3 py-2 text-[10px] leading-relaxed text-amber-200/90">
                    {t("home.session.keyringWarning")}
                  </p>
                ) : null}

                {/* Çoklu hesap listesi */}
                {accounts.length > 0 ? (
                  <div className="mt-5 border-t border-white/5 pt-4">
                    <p className="text-[11px] font-semibold tracking-wider text-slate-500 uppercase">
                      {t("home.accounts.title")} ({accounts.length})
                    </p>

                    <ul className="mt-2 space-y-1.5">
                      {accounts.map((item) => {
                        const isActive = item.id === account.id;

                        return (
                          <li
                            key={item.id}
                            className={[
                              "flex items-center gap-2 rounded-lg border px-2.5 py-2",
                              isActive
                                ? "border-forge-500/40 bg-forge-500/10"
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
                                className="shrink-0 rounded-md border border-white/10 px-2 py-1 text-[10px] font-medium text-slate-300 transition-colors hover:border-forge-500/40 hover:text-forge-300"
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
                  </div>
                ) : null}
              </section>
            </>
          ) : (
            <>
              <MicrosoftLoginCard />
              <OfflineLoginCard />
            </>
          )}

          <section className="rounded-2xl border border-white/5 bg-white/[0.03] p-6">
            <h2 className="text-base font-semibold">{t("home.roadmap")}</h2>
            <ul className="mt-3 space-y-2 text-xs leading-relaxed text-slate-400">
              <li>• {t("home.roadmap.1")}</li>
              <li>• {t("home.roadmap.2")}</li>
              <li>• {t("home.roadmap.3")}</li>
              <li>• {t("home.roadmap.4")}</li>
              <li>• {t("home.roadmap.5")}</li>
            </ul>
            <p className="mt-4 border-t border-white/5 pt-3 text-[11px] text-slate-500">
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
