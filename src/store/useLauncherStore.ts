import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  Account,
  InstallProgress,
  InstallResult,
  Instance,
  JavaInstallation,
  JavaInstallProgress,
  JavaInstallResult,
  LauncherPage,
  LaunchExit,
  LaunchOutputLine,
  LaunchResult,
  ModrinthSearchResponse,
  VersionDetail,
  VersionManifestResponse,
} from "@/types";

/**
 * Tauri içinde mi çalışıyoruz? `npm run dev` ile tarayıcıda açıldığında
 * Rust komutları çağrılamaz; bu yüzden UI'ı çökertmeden demo modda çalışırız.
 */
const isTauriRuntime = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

const DEFAULT_ERROR =
  "Bu özellik yalnızca masaüstü uygulamasında (Tauri) çalışır. `npm run tauri:dev` ile başlatın.";

interface LauncherState {
  /* Navigasyon */
  activePage: LauncherPage;
  setActivePage: (page: LauncherPage) => void;

  /* Hesap */
  account: Account | null;
  isLoggingIn: boolean;
  loginOffline: (username: string) => Promise<void>;
  logout: () => Promise<void>;
  restoreAccount: () => Promise<void>;

  /* Java */
  javaInstallations: JavaInstallation[];
  isLoadingJava: boolean;
  loadJavaInstallations: () => Promise<void>;
  javaProgress: JavaInstallProgress | null;
  installingJavaMajor: number | null;
  installJavaRuntime: (majorVersion: number) => Promise<void>;

  /* Modrinth */
  modrinthResults: ModrinthSearchResponse | null;
  isSearchingMods: boolean;
  searchMods: (query: string) => Promise<void>;

  /* Mojang sürüm manifesti */
  versionManifest: VersionManifestResponse | null;
  isLoadingManifest: boolean;
  loadVersionManifest: (forceRefresh?: boolean) => Promise<void>;

  /* Seçili sürüm detayı (version.json) */
  selectedVersionId: string | null;
  versionDetail: VersionDetail | null;
  isLoadingDetail: boolean;
  loadVersionDetail: (versionId: string, forceRefresh?: boolean) => Promise<void>;
  clearVersionDetail: () => void;

  /* Instance listesi */
  instances: Instance[];
  isLoadingInstances: boolean;
  refreshInstances: () => Promise<void>;
  createInstance: (name: string, mcVersion: string) => Promise<Instance | null>;
  deleteInstance: (instanceId: string) => Promise<void>;

  /* Kurulum */
  installProgress: InstallProgress | null;
  isInstalling: boolean;
  installTaskId: string | null;
  installVersion: (versionId: string, profileName?: string) => Promise<void>;
  cancelInstall: () => Promise<void>;
  clearInstallProgress: () => void;

  /* Oyun başlatma */
  launchingInstanceId: string | null;
  runningInstanceId: string | null;
  consoleLines: LaunchOutputLine[];
  lastLaunchExit: LaunchExit | null;
  launchInstance: (instanceId: string) => Promise<LaunchResult | null>;
  clearConsole: () => void;

  /* Profil ayarları / klasör */
  openInstanceFolder: (instanceId: string, subDir?: string | null) => Promise<void>;
  updateInstanceSettings: (
    instanceId: string,
    settings: { memoryMb?: number; minMemoryMb?: number; javaPath?: string | null },
  ) => Promise<void>;

  /* Event dinleyicileri */
  attachListeners: () => Promise<void>;
  detachListeners: () => void;

  /* Ayarlar */
  memoryMb: number;
  setMemoryMb: (memoryMb: number) => void;

  /* Genel durum */
  error: string | null;
  clearError: () => void;

  /* İlk açılış */
  bootstrap: () => Promise<void>;
}

const toErrorMessage = (err: unknown): string => {
  if (typeof err === "string") return err;
  if (err instanceof Error) return err.message;
  return "Beklenmeyen bir hata oluştu.";
};

/**
 * `install://progress` dinleyicisi tek sefer kurulur (HMR'de çoğalmasın diye
 * modül seviyesinde tutulur).
 */
let installUnlisten: UnlistenFn | null = null;

/** `java://progress` (otomatik JRE kurulumu) dinleyicisi — tek sefer kurulur. */
let javaUnlisten: UnlistenFn | null = null;

/** `launch://output` ve `launch://exit` dinleyicileri. */
let launchOutputUnlisten: UnlistenFn | null = null;
let launchExitUnlisten: UnlistenFn | null = null;

/** Konsolda tutulacak en fazla satır sayısı (bellek dostu). */
const MAX_CONSOLE_LINES = 300;

export const useLauncherStore = create<LauncherState>((set, get) => ({
  /* ------------------------------ Navigasyon ----------------------------- */
  activePage: "home",
  setActivePage: (page) => set({ activePage: page }),

  /* -------------------------------- Hesap -------------------------------- */
  account: null,
  isLoggingIn: false,

  loginOffline: async (username) => {
    const trimmed = username.trim();

    if (trimmed.length < 3 || trimmed.length > 16) {
      set({ error: "Kullanıcı adı 3-16 karakter arasında olmalıdır." });
      return;
    }

    if (!isTauriRuntime()) {
      set({ error: DEFAULT_ERROR });
      return;
    }

    set({ isLoggingIn: true, error: null });

    try {
      const account = await invoke<Account>("auth_login_offline", {
        username: trimmed,
      });
      set({ account, isLoggingIn: false });
    } catch (err) {
      set({ error: toErrorMessage(err), isLoggingIn: false });
    }
  },

  logout: async () => {
    if (!isTauriRuntime()) {
      set({ account: null });
      return;
    }

    try {
      await invoke("auth_logout");
      set({ account: null });
    } catch (err) {
      set({ error: toErrorMessage(err) });
    }
  },

  restoreAccount: async () => {
    if (!isTauriRuntime()) return;

    try {
      const account = await invoke<Account | null>("auth_get_saved_account");
      if (account) set({ account });
    } catch {
      // Kayıtlı hesap yoksa sessizce devam et.
    }
  },

  /* --------------------------------- Java -------------------------------- */
  javaInstallations: [],
  isLoadingJava: false,

  loadJavaInstallations: async () => {
    if (!isTauriRuntime()) return;

    set({ isLoadingJava: true });

    try {
      const javaInstallations = await invoke<JavaInstallation[]>(
        "java_detect_installations",
      );
      set({ javaInstallations, isLoadingJava: false });
    } catch (err) {
      set({ error: toErrorMessage(err), isLoadingJava: false });
    }
  },

  /* --------------------- Otomatik JRE kurulumu (Adoptium) ---------------- */
  javaProgress: null,
  installingJavaMajor: null,

  installJavaRuntime: async (majorVersion) => {
    if (!isTauriRuntime()) {
      set({ error: DEFAULT_ERROR });
      return;
    }

    set({ installingJavaMajor: majorVersion, javaProgress: null, error: null });

    try {
      // Rust: Adoptium API → arşiv indir (SHA-256) → runtimes/java-<major> altına çıkar.
      await invoke<JavaInstallResult>("java_install_runtime", { majorVersion });

      set({ installingJavaMajor: null });
      await get().loadJavaInstallations();
    } catch (err) {
      set({
        error: toErrorMessage(err),
        installingJavaMajor: null,
      });
    }
  },

  /* ------------------------------ Modrinth ------------------------------- */
  modrinthResults: null,
  isSearchingMods: false,

  searchMods: async (query) => {
    if (!isTauriRuntime()) {
      set({ error: DEFAULT_ERROR });
      return;
    }

    set({ isSearchingMods: true, error: null });

    try {
      const modrinthResults = await invoke<ModrinthSearchResponse>(
        "modrinth_search_mods",
        { query, limit: 20, offset: 0, loaders: null },
      );
      set({ modrinthResults, isSearchingMods: false });
    } catch (err) {
      set({ error: toErrorMessage(err), isSearchingMods: false });
    }
  },

  /* --------------------------- Sürüm manifesti --------------------------- */
  versionManifest: null,
  isLoadingManifest: false,

  loadVersionManifest: async (forceRefresh = false) => {
    if (!isTauriRuntime()) {
      set({ error: DEFAULT_ERROR });
      return;
    }

    set({ isLoadingManifest: true, error: null });

    try {
      // Rust tarafı: TTL (1 saat) içindeyse önbellekten, aksi halde ağdan döner.
      const versionManifest = await invoke<VersionManifestResponse>(
        "versions_fetch_manifest",
        { forceRefresh },
      );
      set({ versionManifest, isLoadingManifest: false });
    } catch (err) {
      set({ error: toErrorMessage(err), isLoadingManifest: false });
    }
  },

  /* --------------------------- Sürüm detayı ------------------------------ */
  selectedVersionId: null,
  versionDetail: null,
  isLoadingDetail: false,

  loadVersionDetail: async (versionId, forceRefresh = false) => {
    if (!isTauriRuntime()) {
      set({ error: DEFAULT_ERROR });
      return;
    }

    set({
      isLoadingDetail: true,
      selectedVersionId: versionId,
      versionDetail: null,
      error: null,
    });

    try {
      // Rust: SHA1 doğrulamalı indirme + `app_cache_dir/versions/<id>.json` önbelleği.
      const versionDetail = await invoke<VersionDetail>("versions_fetch_detail", {
        versionId,
        forceRefresh,
      });
      set({ versionDetail, isLoadingDetail: false });
    } catch (err) {
      set({ error: toErrorMessage(err), isLoadingDetail: false });
    }
  },

  clearVersionDetail: () =>
    set({ versionDetail: null, selectedVersionId: null, isLoadingDetail: false }),

  /* ------------------------------- Ayarlar ------------------------------- */
  memoryMb: 4096,
  setMemoryMb: (memoryMb) => set({ memoryMb }),

  /* ----------------------------- Instance'lar ---------------------------- */
  instances: [],
  isLoadingInstances: false,

  refreshInstances: async () => {
    if (!isTauriRuntime()) return;

    set({ isLoadingInstances: true });

    try {
      const instances = await invoke<Instance[]>("instances_list");
      set({ instances, isLoadingInstances: false });
    } catch (err) {
      set({ error: toErrorMessage(err), isLoadingInstances: false });
    }
  },

  createInstance: async (name, mcVersion) => {
    if (!isTauriRuntime()) {
      set({ error: DEFAULT_ERROR });
      return null;
    }

    try {
      const instance = await invoke<Instance>("instances_create", {
        args: { name, mcVersion },
      });
      await get().refreshInstances();
      return instance;
    } catch (err) {
      set({ error: toErrorMessage(err) });
      return null;
    }
  },

  deleteInstance: async (instanceId) => {
    if (!isTauriRuntime()) return;

    try {
      await invoke("instances_delete", { instanceId });
      await get().refreshInstances();
    } catch (err) {
      set({ error: toErrorMessage(err) });
    }
  },

  /* -------------------------------- Kurulum ------------------------------ */
  installProgress: null,
  isInstalling: false,
  installTaskId: null,

  installVersion: async (versionId, profileName) => {
    if (!isTauriRuntime()) {
      set({ error: DEFAULT_ERROR });
      return;
    }

    set({ isInstalling: true, error: null, installProgress: null });

    try {
      // 1) Profil oluştur (ad verilmezse sürüm kimliği kullanılır).
      const instance = await get().createInstance(profileName?.trim() || versionId, versionId);

      if (!instance) {
        // `createInstance` zaten hatayı yazdı.
        set({ isInstalling: false });
        return;
      }

      // 2) Rust tarafı görev kimliğiyle aynı formül (iptal için gerekli).
      const taskId = `install-${instance.id}-${versionId}`;
      set({ installTaskId: taskId });

      // 3) SHA1 doğrulamalı paralel kurulum.
      const result = await invoke<InstallResult>("installer_install_version", {
        versionId,
        instanceId: instance.id,
      });

      set({ isInstalling: false, installTaskId: null });

      // Son durumu koru (kullanıcı özeti görsün).
      set((state) => ({
        installProgress: state.installProgress
          ? {
              ...state.installProgress,
              finished: true,
              percent: 100,
              message: `${result.downloadedFiles} dosya indirildi, ${result.cachedFiles} önbellekten geldi, ${result.extractedNatives} native çıkarıldı.`,
            }
          : null,
      }));

      await get().refreshInstances();
    } catch (err) {
      set({
        error: toErrorMessage(err),
        isInstalling: false,
        installTaskId: null,
      });
    }
  },

  cancelInstall: async () => {
    const taskId = get().installTaskId;

    if (!taskId || !isTauriRuntime()) return;

    try {
      await invoke("installer_cancel_install", { taskId });
    } catch (err) {
      set({ error: toErrorMessage(err) });
    }
  },

  clearInstallProgress: () => set({ installProgress: null }),

  /* ----------------------------- Oyun başlatma --------------------------- */
  launchingInstanceId: null,
  runningInstanceId: null,
  consoleLines: [],
  lastLaunchExit: null,

  launchInstance: async (instanceId) => {
    if (!isTauriRuntime()) {
      set({ error: DEFAULT_ERROR });
      return null;
    }

    set({
      launchingInstanceId: instanceId,
      error: null,
      // Yeni oturum: konsol ve önceki çıkış bilgisi temizlenir.
      consoleLines: [],
      lastLaunchExit: null,
    });

    try {
      const result = await invoke<LaunchResult>("launcher_launch_instance", {
        instanceId,
      });
      set({ launchingInstanceId: null, runningInstanceId: instanceId });
      await get().refreshInstances();
      return result;
    } catch (err) {
      set({
        error: toErrorMessage(err),
        launchingInstanceId: null,
        runningInstanceId: null,
      });
      return null;
    }
  },

  clearConsole: () => set({ consoleLines: [], lastLaunchExit: null }),

  /* ------------------------ Profil ayarları / klasör --------------------- */
  openInstanceFolder: async (instanceId, subDir = null) => {
    if (!isTauriRuntime()) {
      set({ error: DEFAULT_ERROR });
      return;
    }

    try {
      await invoke<string>("instances_open_folder", { instanceId, subDir });
    } catch (err) {
      set({ error: toErrorMessage(err) });
    }
  },

  updateInstanceSettings: async (instanceId, settings) => {
    if (!isTauriRuntime()) {
      set({ error: DEFAULT_ERROR });
      return;
    }

    try {
      await invoke<Instance>("instances_update_settings", {
        instanceId,
        memoryMb: settings.memoryMb ?? null,
        minMemoryMb: settings.minMemoryMb ?? null,
        javaPath: settings.javaPath ?? null,
      });
      await get().refreshInstances();
    } catch (err) {
      set({ error: toErrorMessage(err) });
    }
  },

  /* --------------------------- Event dinleyicileri ----------------------- */
  attachListeners: async () => {
    if (!isTauriRuntime() || installUnlisten) return;

    installUnlisten = await listen<InstallProgress>("install://progress", (event) => {
      const progress = event.payload;

      // Yalnızca bu oturumda başlatılan kurulumun ilerlemesini göster.
      const activeTaskId = useLauncherStore.getState().installTaskId;

      if (activeTaskId && progress.taskId !== activeTaskId) return;

      useLauncherStore.setState({ installProgress: progress });
    });

    javaUnlisten = await listen<JavaInstallProgress>("java://progress", (event) => {
      const progress = event.payload;

      // Yalnızca etkin JRE kurulumunun ilerlemesini göster.
      const activeMajor = useLauncherStore.getState().installingJavaMajor;

      if (activeMajor !== null && progress.majorVersion !== activeMajor) return;

      useLauncherStore.setState({ javaProgress: progress });
    });

    // Canlı oyun çıktısı: son 300 satır tamponlanır.
    launchOutputUnlisten = await listen<LaunchOutputLine>("launch://output", (event) => {
      const entry = event.payload;
      const state = useLauncherStore.getState();

      // Yalnızca etkin çalışan profilin çıktısını göster.
      if (state.runningInstanceId && entry.instanceId !== state.runningInstanceId) return;

      const next = [...state.consoleLines, entry];

      if (next.length > MAX_CONSOLE_LINES) {
        next.splice(0, next.length - MAX_CONSOLE_LINES);
      }

      useLauncherStore.setState({ consoleLines: next });
    });

    // Süreç sonlandı: çökme analizi + durum güncellemesi.
    launchExitUnlisten = await listen<LaunchExit>("launch://exit", (event) => {
      const exit = event.payload;
      const state = useLauncherStore.getState();

      if (state.runningInstanceId && exit.instanceId !== state.runningInstanceId) return;

      useLauncherStore.setState({
        runningInstanceId: null,
        lastLaunchExit: exit,
      });

      void useLauncherStore.getState().refreshInstances();
    });
  },

  detachListeners: () => {
    installUnlisten?.();
    installUnlisten = null;

    javaUnlisten?.();
    javaUnlisten = null;

    launchOutputUnlisten?.();
    launchOutputUnlisten = null;

    launchExitUnlisten?.();
    launchExitUnlisten = null;
  },

  /* ----------------------------- Genel durum ----------------------------- */
  error: null,
  clearError: () => set({ error: null }),

  /* İlk açılışta kayıtlı hesabı geri yükle, event dinleyicilerini kur */
  bootstrap: async () => {
    await get().attachListeners();
    await get().restoreAccount();
    await get().refreshInstances();
  },
}));
