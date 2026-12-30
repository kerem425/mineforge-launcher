import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import type {
  Account,
  CrashReport,
  InstallProgress,
  InstallResult,
  InstalledMod,
  Instance,
  JavaInstallation,
  JavaInstallProgress,
  JavaInstallResult,
  Language,
  LauncherPage,
  LauncherSettings,
  SettingsPatch,
  LoaderInstallProgress,
  LoaderInstallResult,
  LoaderKind,
  LoaderSelection,
  LoaderVersionSummary,
  LaunchExit,
  LaunchOutputLine,
  LaunchResult,
  ModInstallProgress,
  ModInstallResult,
  ModUpdateInfo,
  ModUpdateReport,
  ModrinthProjectDetail,
  ModrinthSearchResponse,
  ModrinthVersion,
  MsDeviceCode,
  MsLoginStatus,
  MsPollStatus,
  MrpackImportResult,
  MrpackExportResult,
  MrpackInfo,
  MrpackProgress,
  UpdaterProgress,
  UpdaterStatus,
  VersionDetail,
  VersionManifestResponse,
  ToastItem,
} from "@/types";

/**
 * Tauri içinde mi çalışıyoruz? `npm run dev` ile tarayıcıda açıldığında
 * Rust komutları çağrılamaz; bu yüzden UI'ı çökertmeden demo modda çalışırız.
 */
const isTauriRuntime = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

const DEFAULT_ERROR =
  "Bu özellik yalnızca masaüstü uygulamasında (Tauri) çalışır. `npm run tauri:dev` ile başlatın.";

/** Dil tercihi — localStorage anahtarı ve varsayılan (TR). */
const LANGUAGE_STORAGE_KEY = "mineforge.language";
const DEFAULT_LANGUAGE: Language = "tr";

const readStoredLanguage = (): Language => {
  if (typeof localStorage === "undefined") return DEFAULT_LANGUAGE;

  try {
    const stored = localStorage.getItem(LANGUAGE_STORAGE_KEY);
    return stored === "en" || stored === "tr" ? stored : DEFAULT_LANGUAGE;
  } catch {
    return DEFAULT_LANGUAGE;
  }
};

const storeLanguage = (language: Language): void => {
  try {
    localStorage?.setItem(LANGUAGE_STORAGE_KEY, language);
  } catch {
    /* depolama kapalıysa sessizce yut — dil yalnızca oturumluk olur */
  }
};

/**
 * `settings_update` çağrılarını biriktirip geciktirir.
 *
 * Neden: slider sürükleme onlarca `change` olayı üretir; her biri ayrı dosya
 * yazımı olsun istemiyoruz. Ayrıca farklı alanların yamaları **birleştirilir**
 * (`{ memoryMb }` + `{ lastPage }` → tek istek) — böylece hiçbir değişiklik
 * atlanmaz (Rust tarafındaki `SETTINGS_LOCK` ile birlikte çalışır).
 */
const SETTINGS_WRITE_DEBOUNCE_MS = 300;
let pendingSettingsPatch: SettingsPatch = {};
let settingsWriteTimer: ReturnType<typeof setTimeout> | null = null;

const queueSettingsPatch = (patch: SettingsPatch, onError: (err: unknown) => void): void => {
  if (!isTauriRuntime()) return;

  pendingSettingsPatch = { ...pendingSettingsPatch, ...patch };

  if (settingsWriteTimer) clearTimeout(settingsWriteTimer);

  settingsWriteTimer = setTimeout(() => {
    const toSend = pendingSettingsPatch;
    pendingSettingsPatch = {};
    settingsWriteTimer = null;

    void invoke<LauncherSettings>("settings_update", { patch: toSend }).catch(onError);
  }, SETTINGS_WRITE_DEBOUNCE_MS);
};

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

  /* Çoklu hesap (accounts.json) */
  accounts: Account[];
  loadAccounts: () => Promise<void>;
  switchAccount: (accountId: string) => Promise<void>;
  removeAccount: (accountId: string) => Promise<void>;

  /* Microsoft girişi (cihaz kodu akışı) */
  msDeviceCode: MsDeviceCode | null;
  msLoginStatus: MsLoginStatus;
  isStartingMsLogin: boolean;
  startMicrosoftLogin: () => Promise<void>;
  cancelMicrosoftLogin: () => void;
  refreshMicrosoftAccount: () => Promise<void>;
  isRefreshingAccount: boolean;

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
  searchMods: (query: string, projectType?: string) => Promise<void>;

  /* Modrinth proje detayı, sürüm seçimi ve kurulum */
  modProject: ModrinthProjectDetail | null;
  modVersions: ModrinthVersion[];
  isLoadingModProject: boolean;
  isLoadingModVersions: boolean;
  selectedModVersionId: string | null;
  isInstallingMod: boolean;
  modInstallTaskId: string | null;
  modInstallProgress: ModInstallProgress | null;
  lastModInstall: ModInstallResult | null;
  loadModProject: (
    projectId: string,
    mcVersion?: string | null,
    loader?: string | null,
  ) => Promise<void>;
  selectModVersion: (versionId: string | null) => void;
  installMod: (instanceId: string, projectId: string, versionId?: string | null) => Promise<void>;
  clearModProject: () => void;

  /* Kurulu modlar (profilin mods/ klasörü) */
  instanceMods: InstalledMod[];
  isLoadingMods: boolean;
  modsInstanceId: string | null;
  loadInstanceMods: (instanceId: string) => Promise<void>;
  toggleMod: (instanceId: string, fileName: string, enabled: boolean) => Promise<void>;
  deleteMod: (instanceId: string, fileName: string) => Promise<void>;

  /* Mod güncelleme kontrolü (Modrinth SHA1 → proje → uyumlu en yeni sürüm) */
  modUpdateReport: ModUpdateReport | null;
  isCheckingModUpdates: boolean;
  /** Şu anda güncellenmekte olan dosya adı (satır bazlı spinner için). */
  updatingModFile: string | null;
  checkModUpdates: (instanceId: string) => Promise<void>;
  updateMod: (instanceId: string, update: ModUpdateInfo) => Promise<void>;
  updateAllMods: (instanceId: string) => Promise<void>;

  /* `.mrpack` mod paketi içe aktarma */
  mrpackPath: string | null;
  mrpackInfo: MrpackInfo | null;
  isInspectingMrpack: boolean;
  isImportingMrpack: boolean;
  mrpackImportTaskId: string | null;
  mrpackProgress: MrpackProgress | null;
  lastMrpackImport: MrpackImportResult | null;
  inspectMrpack: (mrpackPath: string) => Promise<void>;
  importMrpack: (mrpackPath: string, instanceName?: string | null) => Promise<void>;
  clearMrpackState: () => void;

  /* Sürükle-bırak (pencereye dosya bırakma) — ADIM 12 */
  /** Pencerenin üzerinde dosya sürükleniyor mu? (tam ekran overlay) */
  draggingFiles: boolean;
  /** Mod paketi içe aktarma modalı açık mı? (HomePage bunu okur) */
  isMrpackModalOpen: boolean;
  setMrpackModalOpen: (open: boolean) => void;
  /** Bırakılan dosya yollarını işler: `.mrpack` ise modalı açar ve inceler. */
  handleDroppedFiles: (paths: string[]) => Promise<void>;

  /* Modrinth modpack sürümünden kurulum (proje oluştur + kur) */
  isInstallingModpack: boolean;
  installModpackVersion: (
    projectId: string,
    versionId?: string | null,
  ) => Promise<MrpackImportResult | null>;

  /* `.mrpack` dışa aktarma (profil → dosya) */
  isExportingMrpack: boolean;
  lastMrpackExport: MrpackExportResult | null;
  exportMrpack: (instanceId: string, outPath: string) => Promise<MrpackExportResult | null>;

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
  installVersion: (
    versionId: string,
    profileName?: string,
    loader?: LoaderSelection,
  ) => Promise<void>;
  cancelInstall: () => Promise<void>;
  clearInstallProgress: () => void;

  /* Yükleyici (Fabric / Quilt / Forge / NeoForge) */
  loaderProgress: LoaderInstallProgress | null;
  isInstallingLoader: boolean;
  loaderVersions: LoaderVersionSummary[];
  isLoadingLoaderVersions: boolean;
  loaderVersionsError: string | null;
  loadLoaderVersions: (
    mcVersion: string,
    loader: Exclude<LoaderKind, "vanilla">,
  ) => Promise<void>;
  clearLoaderVersions: () => void;
  clearLoaderProgress: () => void;

  /* Oyun başlatma */
  launchingInstanceId: string | null;
  runningInstanceId: string | null;
  consoleLines: LaunchOutputLine[];
  lastLaunchExit: LaunchExit | null;
  launchInstance: (instanceId: string) => Promise<LaunchResult | null>;
  clearConsole: () => void;
  /** Çökme sonrası `crash-reports/*.txt` özeti (yoksa `null`). */
  lastCrashReport: CrashReport | null;
  /** Profilin en yeni çökme raporunu okur (`instances_read_crash_report`). */
  loadCrashReport: (instanceId: string) => Promise<void>;

  /* Profil ayarları / klasör */
  openInstanceFolder: (instanceId: string, subDir?: string | null) => Promise<void>;
  updateInstanceSettings: (
    instanceId: string,
    settings: { memoryMb?: number; minMemoryMb?: number; javaPath?: string | null },
  ) => Promise<void>;

  /* Event dinleyicileri */
  attachListeners: () => Promise<void>;
  detachListeners: () => void;

  /* Ayarlar — `app_data_dir/settings.json` içinde kalıcı */
  memoryMb: number;
  setMemoryMb: (memoryMb: number) => void;
  downloadConcurrency: number;
  setDownloadConcurrency: (downloadConcurrency: number) => void;
  /** Ayarlar dosyası en az bir kez okundu mu (bootstrap göstergesi). */
  settingsLoaded: boolean;
  loadSettings: () => Promise<void>;
  /** Microsoft girişi için Azure istemci kimliği (Ayarlar'dan girilir). */
  microsoftClientId: string;
  setMicrosoftClientId: (microsoftClientId: string) => void;
  /** Sistem tepsisi (tray) açık mı? (Ayarlar → Sistem tepsisi) */
  trayEnabled: boolean;
  setTrayEnabled: (enabled: boolean) => void;

  /**
   * Uygulama sürümü. Tauri içinde `getVersion()` ile asıl kaynaktan
   * (`tauri.conf.json`) okunur; tarayıcıda derleme zamanı sabiti kullanılır.
   */
  appVersion: string;
  loadAppVersion: () => Promise<void>;

  /* Dil (i18n) — localStorage önbellek + settings.json kalıcı */
  language: Language;
  setLanguage: (language: Language) => void;

  /* Güncelleme (Tauri updater) */
  updaterStatus: UpdaterStatus | null;
  updaterProgress: UpdaterProgress | null;
  isCheckingUpdates: boolean;
  isInstallingUpdate: boolean;
  checkForUpdates: () => Promise<void>;
  installUpdate: () => Promise<void>;

  /* Genel durum */
  error: string | null;
  clearError: () => void;

  /* Toast bildirimleri (sağ altta kısa mesajlar) */
  toasts: ToastItem[];
  pushToast: (toast: ToastInput) => void;
  dismissToast: (id: number) => void;

  /* İlk açılış */
  bootstrap: () => Promise<void>;
}

/**
 * `pushToast` için giriş: `id` ve `durationMs` store tarafından doldurulur
 * (varsayılan süre: başarı/bilgi 4,5 sn, hata 8 sn).
 */
export type ToastInput = Omit<ToastItem, "id" | "durationMs"> & { durationMs?: number };

/** Toast kimliği — sıra numarası (aynı anahtarlı toast'lar tekilleştirilir). */
let nextToastId = 1;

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

/**
 * Pencereye dosya sürükle-bırak dinleyicisi (`onDragDropEvent`) — tek sefer
 * kurulur. Tauri v2 WebView2'de HTML5 drop olaylarını devralır; dosya yolları
 * bu olayla gelir (bkz. `handleDroppedFiles`).
 */
let dragDropUnlisten: UnlistenFn | null = null;

/** `java://progress` (otomatik JRE kurulumu) dinleyicisi — tek sefer kurulur. */
let javaUnlisten: UnlistenFn | null = null;

/** `launch://output` ve `launch://exit` dinleyicileri. */
let launchOutputUnlisten: UnlistenFn | null = null;
let launchExitUnlisten: UnlistenFn | null = null;

/** `mods://progress` (Modrinth mod kurulumu) dinleyicisi — tek sefer kurulur. */
let modsProgressUnlisten: UnlistenFn | null = null;

/** `mrpack://progress` (mod paketi içe aktarma) dinleyicisi. */
let mrpackProgressUnlisten: UnlistenFn | null = null;

/** `updater://progress` (otomatik güncelleme) dinleyicisi. */
let updaterProgressUnlisten: UnlistenFn | null = null;

/** `loader://progress` (mod yükleyicisi kurulumu) dinleyicisi. */
let loaderProgressUnlisten: UnlistenFn | null = null;

/** Konsolda tutulacak en fazla satır sayısı (bellek dostu). */
const MAX_CONSOLE_LINES = 300;

/**
 * `launch://output` satırları doğrudan state'e yazılmaz; bu tamponda birikir ve
 * kısa aralıklarla **tek** `setState` ile arayüze aktarılır.
 *
 * Neden: mod paketiyle (375+ mod) açılan oyun saniyede binlerce log satırı
 * üretir. Satır başına dizi kopyası + `setState` (1 IPC + 1 React render)
 * webview'i kilitliyordu — Homestead oturumunda launcher penceresi yanıt
 * vermez hâle geldi (`latest.log` 455 KB, ~3.8k satır).
 */
const CONSOLE_FLUSH_INTERVAL_MS = 200;
let pendingConsoleLines: LaunchOutputLine[] = [];
let consoleFlushHandle: ReturnType<typeof setTimeout> | null = null;

/** Tampondaki satırları tek seferde `consoleLines`'a yazar. */
const flushConsoleBuffer = (): void => {
  consoleFlushHandle = null;

  if (pendingConsoleLines.length === 0) return;

  const incoming = pendingConsoleLines;
  pendingConsoleLines = [];

  const merged = useLauncherStore.getState().consoleLines.concat(incoming);

  useLauncherStore.setState({
    consoleLines:
      merged.length > MAX_CONSOLE_LINES
        ? merged.slice(merged.length - MAX_CONSOLE_LINES)
        : merged,
  });
};

/** Gelen satırı tampona ekler; ilk satırda boşaltma zamanlayıcısını kurar. */
const queueConsoleLine = (entry: LaunchOutputLine): void => {
  pendingConsoleLines.push(entry);

  // Aşırı log selinde tampon da sınırsız büyümesin (son satırlar korunur).
  if (pendingConsoleLines.length > MAX_CONSOLE_LINES * 4) {
    pendingConsoleLines.splice(0, pendingConsoleLines.length - MAX_CONSOLE_LINES * 2);
  }

  if (consoleFlushHandle === null) {
    consoleFlushHandle = setTimeout(flushConsoleBuffer, CONSOLE_FLUSH_INTERVAL_MS);
  }
};

/** Tamponu ve zamanlayıcıyı sıfırlar (yeni oturum / konsolu temizle). */
const resetConsoleBuffer = (): void => {
  pendingConsoleLines = [];

  if (consoleFlushHandle !== null) {
    clearTimeout(consoleFlushHandle);
    consoleFlushHandle = null;
  }
};

/** Microsoft cihaz kodu yoklama zamanlayıcısı (tek sefer). */
let msPollTimer: ReturnType<typeof setTimeout> | null = null;

const clearMsPollTimer = () => {
  if (msPollTimer !== null) {
    clearTimeout(msPollTimer);
    msPollTimer = null;
  }
};

/** Bir sonraki yoklamayı `intervalSeconds` sonra planlar. */
const scheduleMsPoll = (deviceCode: string, intervalSeconds: number) => {
  clearMsPollTimer();
  msPollTimer = setTimeout(
    () => {
      void pollMsDeviceCode(deviceCode);
    },
    Math.max(1, intervalSeconds) * 1000,
  );
};

/**
 * Cihaz kodunu yoklar: `pending` → yeniden planla, `complete` → hesabı yaz.
 * Kullanıcı iptal ettiyse ya da kod değiştiyse sessizce durur.
 */
const pollMsDeviceCode = async (deviceCode: string) => {
  const current = useLauncherStore.getState();

  if (current.msDeviceCode?.deviceCode !== deviceCode) return;

  useLauncherStore.setState({ msLoginStatus: "checking" });

  try {
    const result = await invoke<MsPollStatus>("auth_microsoft_poll", { deviceCode });

    if (useLauncherStore.getState().msDeviceCode?.deviceCode !== deviceCode) return;

    if (result.status === "pending") {
      useLauncherStore.setState({ msLoginStatus: "waiting" });
      scheduleMsPoll(deviceCode, result.interval);
      return;
    }

    // Giriş tamamlandı.
    clearMsPollTimer();
    useLauncherStore.setState({
      account: result.account,
      msDeviceCode: null,
      msLoginStatus: "idle",
      isStartingMsLogin: false,
      isLoggingIn: false,
    });

    // Çoklu hesap listesi yeni hesapla birlikte güncellenir.
    void useLauncherStore.getState().loadAccounts();
  } catch (err) {
    clearMsPollTimer();
    useLauncherStore.setState({
      error: toErrorMessage(err),
      msDeviceCode: null,
      msLoginStatus: "error",
    });
  }
};

export const useLauncherStore = create<LauncherState>((set, get) => ({
  /* ------------------------------ Navigasyon ----------------------------- */
  activePage: "home",
  setActivePage: (page) => {
    set({ activePage: page });
    // Son açık sayfa kalıcıdır (açılışta oraya dönülür).
    queueSettingsPatch({ lastPage: page }, () => {
      /* sayfa geçişini engellemeye değmez — sessizce yut */
    });
  },

  /* -------------------------------- Hesap -------------------------------- */
  account: null,
  accounts: [],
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

      // Çevrimdışı giriş, yarım kalmış Microsoft akışını iptal eder.
      clearMsPollTimer();
      set({
        account,
        isLoggingIn: false,
        msDeviceCode: null,
        msLoginStatus: "idle",
      });

      await get().loadAccounts();
    } catch (err) {
      set({ error: toErrorMessage(err), isLoggingIn: false });
    }
  },

  /**
   * Etkin hesabın oturumunu kapatır.
   *
   * Rust tarafı hesabı ve token'larını kaldırır; başka hesap kaldıysa o hesap
   * etkin olur ve döner (yoksa `null`).
   */
  logout: async () => {
    clearMsPollTimer();

    if (!isTauriRuntime()) {
      set({ account: null });
      return;
    }

    try {
      const next = await invoke<Account | null>("auth_logout");
      set({ account: next, msDeviceCode: null, msLoginStatus: "idle" });

      await get().loadAccounts();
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

    await get().loadAccounts();
  },

  /* -------------------------- Çoklu hesap -------------------------------- */
  loadAccounts: async () => {
    if (!isTauriRuntime()) return;

    try {
      const accounts = await invoke<Account[]>("auth_list_accounts");
      set({ accounts });
    } catch {
      // Hesap listesi okunamazsa sessizce devam et.
    }
  },

  /** Kayıtlı hesaplar arasında geçiş yapar (token gerekirse yenilenir). */
  switchAccount: async (accountId) => {
    if (!isTauriRuntime()) {
      set({ error: DEFAULT_ERROR });
      return;
    }

    set({ error: null });

    try {
      const account = await invoke<Account>("auth_switch_account", { accountId });
      set({ account });

      await get().loadAccounts();

      get().pushToast({
        kind: "success",
        key: "toast.accountSwitched",
        params: { name: account.username },
      });
    } catch (err) {
      set({ error: toErrorMessage(err) });
    }
  },

  /** Bir hesabı (token'larıyla birlikte) listeden kaldırır. */
  removeAccount: async (accountId) => {
    if (!isTauriRuntime()) {
      set({ error: DEFAULT_ERROR });
      return;
    }

    set({ error: null });

    try {
      const next = await invoke<Account | null>("auth_remove_account", { accountId });
      set({ account: next });

      await get().loadAccounts();

      get().pushToast({ kind: "info", key: "toast.accountRemoved" });
    } catch (err) {
      set({ error: toErrorMessage(err) });
    }
  },

  /* ------------------- Microsoft girişi (cihaz kodu akışı) --------------- */
  msDeviceCode: null,
  msLoginStatus: "idle",
  isStartingMsLogin: false,
  isRefreshingAccount: false,

  startMicrosoftLogin: async () => {
    if (!isTauriRuntime()) {
      set({ error: DEFAULT_ERROR });
      return;
    }

    clearMsPollTimer();

    set({
      isStartingMsLogin: true,
      msLoginStatus: "starting",
      msDeviceCode: null,
      error: null,
    });

    try {
      // Rust: devicecode uç noktası → kullanıcı kodu + doğrulama adresi.
      const msDeviceCode = await invoke<MsDeviceCode>("auth_microsoft_start");

      set({
        msDeviceCode,
        isStartingMsLogin: false,
        msLoginStatus: "waiting",
      });

      // Yoklama döngüsü: onaylanana kadar `interval` saniyede bir sorar.
      scheduleMsPoll(msDeviceCode.deviceCode, msDeviceCode.interval);
    } catch (err) {
      set({
        error: toErrorMessage(err),
        isStartingMsLogin: false,
        msLoginStatus: "error",
      });
    }
  },

  cancelMicrosoftLogin: () => {
    clearMsPollTimer();
    set({ msDeviceCode: null, msLoginStatus: "idle", isStartingMsLogin: false });
  },

  refreshMicrosoftAccount: async () => {
    if (!isTauriRuntime()) {
      set({ error: DEFAULT_ERROR });
      return;
    }

    set({ isRefreshingAccount: true, error: null });

    try {
      // Rust: refresh_token → XBL → XSTS → Minecraft token zinciri.
      const account = await invoke<Account>("auth_microsoft_refresh");
      set({ account, isRefreshingAccount: false });

      get().pushToast({ kind: "success", key: "toast.sessionRefreshed" });
    } catch (err) {
      set({ error: toErrorMessage(err), isRefreshingAccount: false });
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

      get().pushToast({
        kind: "success",
        key: "toast.javaInstalled",
        params: { major: majorVersion },
      });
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

  searchMods: async (query, projectType = "mod") => {
    if (!isTauriRuntime()) {
      set({ error: DEFAULT_ERROR });
      return;
    }

    set({ isSearchingMods: true, error: null });

    try {
      const modrinthResults = await invoke<ModrinthSearchResponse>(
        "modrinth_search_mods",
        { query, limit: 20, offset: 0, loaders: null, projectType },
      );
      set({ modrinthResults, isSearchingMods: false });
    } catch (err) {
      set({ error: toErrorMessage(err), isSearchingMods: false });
    }
  },

  /* ------------------- Modrinth detay / sürüm / kurulum ------------------ */
  modProject: null,
  modVersions: [],
  isLoadingModProject: false,
  isLoadingModVersions: false,
  selectedModVersionId: null,
  isInstallingMod: false,
  modInstallTaskId: null,
  modInstallProgress: null,
  lastModInstall: null,

  loadModProject: async (projectId, mcVersion = null, loader = null) => {
    if (!isTauriRuntime()) {
      set({ error: DEFAULT_ERROR });
      return;
    }

    set({
      isLoadingModProject: true,
      isLoadingModVersions: true,
      modProject: null,
      modVersions: [],
      selectedModVersionId: null,
      modInstallProgress: null,
      lastModInstall: null,
      error: null,
    });

    try {
      // Proje detayı + profille uyumlu sürümler paralel çekilir.
      const [modProject, modVersions] = await Promise.all([
        invoke<ModrinthProjectDetail>("modrinth_get_project", { projectId }),
        invoke<ModrinthVersion[]>("modrinth_list_versions", { projectId, mcVersion, loader }),
      ]);

      set({
        modProject,
        modVersions,
        selectedModVersionId: modVersions[0]?.id ?? null,
        isLoadingModProject: false,
        isLoadingModVersions: false,
      });
    } catch (err) {
      set({
        error: toErrorMessage(err),
        isLoadingModProject: false,
        isLoadingModVersions: false,
      });
    }
  },

  selectModVersion: (versionId) => set({ selectedModVersionId: versionId }),

  installMod: async (instanceId, projectId, versionId = null) => {
    if (!isTauriRuntime()) {
      set({ error: DEFAULT_ERROR });
      return;
    }

    // Rust tarafındaki görev kimliğiyle aynı formül (ilerleme filtresi için).
    const taskId = `mod-${instanceId}-${projectId}`;

    set({
      isInstallingMod: true,
      modInstallTaskId: taskId,
      modInstallProgress: null,
      lastModInstall: null,
      error: null,
    });

    try {
      const result = await invoke<ModInstallResult>("modrinth_install_mod", {
        instanceId,
        projectId,
        versionId,
      });

      set({
        isInstallingMod: false,
        modInstallTaskId: null,
        lastModInstall: result,
      });

      get().pushToast({
        kind: "success",
        key: "toast.modsInstalled",
        params: { count: result.installed.length },
      });
    } catch (err) {
      set({
        error: toErrorMessage(err),
        isInstallingMod: false,
        modInstallTaskId: null,
      });
    }
  },

  clearModProject: () =>
    set({
      modProject: null,
      modVersions: [],
      selectedModVersionId: null,
      modInstallProgress: null,
      lastModInstall: null,
    }),

  /* ---------------------- Kurulu modlar (mods/ klasörü) ------------------- */
  instanceMods: [],
  isLoadingMods: false,
  modsInstanceId: null,

  loadInstanceMods: async (instanceId) => {
    if (!isTauriRuntime()) return;

    // Başka profile geçildiyse önceki güncelleme raporu geçersizdir.
    if (get().modsInstanceId !== instanceId) {
      set({ modUpdateReport: null });
    }

    set({ isLoadingMods: true, modsInstanceId: instanceId });

    try {
      const instanceMods = await invoke<InstalledMod[]>("instances_list_mods", {
        instanceId,
      });

      // Profil bu arada değiştiyse eski yanıtı yazma.
      if (get().modsInstanceId !== instanceId) return;

      set({ instanceMods, isLoadingMods: false });
    } catch (err) {
      set({ error: toErrorMessage(err), isLoadingMods: false });
    }
  },

  toggleMod: async (instanceId, fileName, enabled) => {
    if (!isTauriRuntime()) {
      set({ error: DEFAULT_ERROR });
      return;
    }

    try {
      await invoke<InstalledMod>("mods_toggle_mod", { instanceId, fileName, enabled });
      await get().loadInstanceMods(instanceId);

      get().pushToast({
        kind: "info",
        key: enabled ? "toast.modEnabled" : "toast.modDisabled",
        params: { name: fileName },
      });
    } catch (err) {
      set({ error: toErrorMessage(err) });
    }
  },

  deleteMod: async (instanceId, fileName) => {
    if (!isTauriRuntime()) {
      set({ error: DEFAULT_ERROR });
      return;
    }

    try {
      await invoke("mods_delete_mod", { instanceId, fileName });
      await get().loadInstanceMods(instanceId);

      get().pushToast({
        kind: "info",
        key: "toast.modDeleted",
        params: { name: fileName },
      });
    } catch (err) {
      set({ error: toErrorMessage(err) });
    }
  },

  /* --------------------- Mod güncelleme kontrolü ------------------------- */
  modUpdateReport: null,
  isCheckingModUpdates: false,
  updatingModFile: null,

  /**
   * Kurulu modlar için Modrinth'te güncelleme arar.
   *
   * Rust tarafı `mods/` altındaki jar'ların SHA1'ini `POST /v2/version_files`
   * ile sorgular, her proje için profil uyumlu (MC sürümü + yükleyici) en yeni
   * sürümü bulur. Modrinth'te olmayan (özel) dosyalar `unknown` sayılır.
   */
  checkModUpdates: async (instanceId) => {
    if (!isTauriRuntime()) {
      set({ error: DEFAULT_ERROR });
      return;
    }

    set({ isCheckingModUpdates: true, modUpdateReport: null, error: null });

    try {
      const report = await invoke<ModUpdateReport>("mods_check_updates", { instanceId });

      // Profil bu arada değiştiyse eski yanıtı yazma.
      if (get().modsInstanceId !== instanceId) {
        set({ isCheckingModUpdates: false });
        return;
      }

      set({ modUpdateReport: report, isCheckingModUpdates: false });
    } catch (err) {
      set({ error: toErrorMessage(err), isCheckingModUpdates: false });
    }
  },

  /**
   * Tek bir modu günceller: yeni sürümü kurar, eski jar'ı kaldırır.
   *
   * Silme, yeni dosya farklı adla geldiyse yapılır (`installed` listesi yeni
   * dosyayı içeriyorsa eski ad hâlâ duruyor demektir → kaldırılır).
   */
  updateMod: async (instanceId, update) => {
    if (!isTauriRuntime()) {
      set({ error: DEFAULT_ERROR });
      return;
    }

    set({ updatingModFile: update.fileName, error: null });

    try {
      const result = await invoke<ModInstallResult>("modrinth_install_mod", {
        instanceId,
        projectId: update.projectId,
        versionId: update.latestVersionId,
      });

      const installedNames = new Set(result.installed.map((file) => file.fileName));

      // Yeni sürüm eski adıyla gelmediyse eski dosyayı kaldır.
      if (!installedNames.has(update.fileName)) {
        try {
          await invoke("mods_delete_mod", { instanceId, fileName: update.fileName });
        } catch {
          // Dosya zaten yoksa sorun değil — kurulum başarılı sayılır.
        }
      }

      await get().loadInstanceMods(instanceId);

      // Güncellenen mod artık listede değil.
      set((state) => ({
        modUpdateReport: state.modUpdateReport
          ? {
              ...state.modUpdateReport,
              updates: state.modUpdateReport.updates.filter(
                (item) => item.fileName !== update.fileName,
              ),
            }
          : null,
        updatingModFile: null,
      }));
    } catch (err) {
      set({ error: toErrorMessage(err), updatingModFile: null });
    }
  },

  /** Listelenen tüm güncellemeleri sırayla uygular. */
  updateAllMods: async (instanceId) => {
    const report = get().modUpdateReport;

    if (!report || report.updates.length === 0) return;

    // Kopya üzerinden ilerle: `updateMod` listeyi günceller.
    for (const update of [...report.updates]) {
      await get().updateMod(instanceId, update);
    }
  },

  /* ------------------------- `.mrpack` içe aktarma ------------------------ */
  mrpackPath: null,
  mrpackInfo: null,
  isInspectingMrpack: false,
  isImportingMrpack: false,
  mrpackImportTaskId: null,
  mrpackProgress: null,
  lastMrpackImport: null,

  inspectMrpack: async (mrpackPath) => {
    if (!isTauriRuntime()) {
      set({ error: DEFAULT_ERROR });
      return;
    }

    set({
      mrpackPath,
      mrpackInfo: null,
      mrpackProgress: null,
      lastMrpackImport: null,
      isInspectingMrpack: true,
      error: null,
    });

    try {
      const mrpackInfo = await invoke<MrpackInfo>("installer_inspect_mrpack", {
        mrpackPath,
      });
      set({ mrpackInfo, isInspectingMrpack: false });
    } catch (err) {
      set({ error: toErrorMessage(err), isInspectingMrpack: false });
    }
  },

  importMrpack: async (mrpackPath, instanceName = null) => {
    if (!isTauriRuntime()) {
      set({ error: DEFAULT_ERROR });
      return;
    }

    set({
      isImportingMrpack: true,
      mrpackProgress: null,
      lastMrpackImport: null,
      error: null,
    });

    try {
      const result = await invoke<MrpackImportResult>("installer_import_mrpack", {
        mrpackPath,
        instanceName,
      });

      set({
        isImportingMrpack: false,
        mrpackImportTaskId: null,
        lastMrpackImport: result,
      });

      await get().refreshInstances();

      get().pushToast({
        kind: "success",
        key: "toast.mrpackImported",
        params: { name: result.packName },
      });
    } catch (err) {
      set({
        error: toErrorMessage(err),
        isImportingMrpack: false,
        mrpackImportTaskId: null,
      });
    }
  },

  clearMrpackState: () =>
    set({
      mrpackPath: null,
      mrpackInfo: null,
      mrpackProgress: null,
      lastMrpackImport: null,
      isImportingMrpack: false,
      mrpackImportTaskId: null,
    }),

  /* ------------------------ Sürükle-bırak (.mrpack) ---------------------- */
  draggingFiles: false,
  isMrpackModalOpen: false,
  setMrpackModalOpen: (open) => set({ isMrpackModalOpen: open }),

  handleDroppedFiles: async (paths) => {
    // Yalnızca `.mrpack` kabul edilir (çoklu bırakmada ilki seçilir).
    const mrpack = paths.find((path) => path.toLowerCase().endsWith(".mrpack"));

    if (!mrpack) {
      get().pushToast({ kind: "info", key: "toast.dropUnsupported" });
      return;
    }

    set({ isMrpackModalOpen: true });
    await get().inspectMrpack(mrpack);
  },

  /* ------------------ Modrinth modpack sürümünden kurulum ----------------- */
  isInstallingModpack: false,

  /**
   * Modrinth'teki bir modpack sürümünü indirip içe aktarır (yeni profil).
   *
   * Rust `.mrpack` dosyasını önbelleğe indirir, profili oluşturur ve dosyaları
   * SHA1 doğrulamalı indirir (`mrpack://progress` olayları yayınlanır).
   */
  installModpackVersion: async (projectId, versionId = null) => {
    if (!isTauriRuntime()) {
      set({ error: DEFAULT_ERROR });
      return null;
    }

    set({
      isInstallingModpack: true,
      mrpackProgress: null,
      lastMrpackImport: null,
      error: null,
    });

    try {
      const result = await invoke<MrpackImportResult>(
        "installer_install_modpack_version",
        { projectId, versionId },
      );

      set({ isInstallingModpack: false, lastMrpackImport: result });

      await get().refreshInstances();

      get().pushToast({
        kind: "success",
        key: "toast.mrpackImported",
        params: { name: result.packName },
      });

      return result;
    } catch (err) {
      set({ error: toErrorMessage(err), isInstallingModpack: false });
      return null;
    }
  },

  /* -------------------------- .mrpack dışa aktarma ------------------------ */
  isExportingMrpack: false,
  lastMrpackExport: null,

  /**
   * Profili `.mrpack` dosyası olarak dışa aktarır.
   *
   * Tanınan modlar `modrinth.index.json` içine (Modrinth bağlantılarıyla),
   * tanınmayanlar + `config/` + `options.txt` vb. `overrides/` altına yazılır.
   */
  exportMrpack: async (instanceId, outPath) => {
    if (!isTauriRuntime()) {
      set({ error: DEFAULT_ERROR });
      return null;
    }

    set({ isExportingMrpack: true, lastMrpackExport: null, error: null });

    try {
      const result = await invoke<MrpackExportResult>("installer_export_mrpack", {
        instanceId,
        outPath,
      });

      set({ isExportingMrpack: false, lastMrpackExport: result });

      get().pushToast({ kind: "success", key: "toast.mrpackExported" });

      return result;
    } catch (err) {
      set({ error: toErrorMessage(err), isExportingMrpack: false });
      return null;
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
  downloadConcurrency: 8,
  microsoftClientId: "",
  trayEnabled: true,
  appVersion: __APP_VERSION__,
  settingsLoaded: false,

  /** Ayarları `settings.json`'dan yükler (bootstrap). */
  loadSettings: async () => {
    if (!isTauriRuntime()) {
      set({ settingsLoaded: true });
      return;
    }

    try {
      const settings = await invoke<LauncherSettings>("settings_get");
      storeLanguage(settings.language);
      set((state) => ({
        memoryMb: settings.memoryMb,
        language: settings.language,
        microsoftClientId: settings.microsoftClientId ?? "",
        downloadConcurrency: settings.downloadConcurrency,
        trayEnabled: settings.trayEnabled ?? true,
        settingsLoaded: true,
        // Kayıtlı sayfa geçerliyse açılışta ona dön.
        activePage: settings.lastPage ?? state.activePage,
      }));
    } catch {
      // Ayar dosyası okunamazsa varsayılanlarla devam — uygulama kilitlenmez.
      set({ settingsLoaded: true });
    }
  },

  /**
   * Belleği günceller: iyimser olarak UI'a yazar, ardından `settings_update`
   * ile `settings.json`'a işler. Yazma başarısızsa hata banner'ı gösterilir.
   */
  setMemoryMb: (memoryMb) => {
    set({ memoryMb });
    queueSettingsPatch({ memoryMb }, (err) => set({ error: toErrorMessage(err) }));
  },

  /** Paralel indirme sayısını günceller ve kalıcı yazar. */
  setDownloadConcurrency: (downloadConcurrency) => {
    set({ downloadConcurrency });
    queueSettingsPatch({ downloadConcurrency }, (err) => set({ error: toErrorMessage(err) }));
  },

  /** Azure istemci kimliğini günceller ve kalıcı yazar (Microsoft girişi). */
  setMicrosoftClientId: (microsoftClientId) => {
    const trimmed = microsoftClientId.trim();
    set({ microsoftClientId: trimmed });
    queueSettingsPatch({ microsoftClientId: trimmed }, (err) =>
      set({ error: toErrorMessage(err) }),
    );
  },

  /**
   * Sistem tepsisini açar/kapatır (kalıcı).
   *
   * Rust tarafı `settings_update` içinde anında uygular: simge eklenir veya
   * kaldırılır, pencere kapatma davranışı buna göre değişir.
   */
  setTrayEnabled: (trayEnabled) => {
    set({ trayEnabled });
    queueSettingsPatch({ trayEnabled }, (err) => set({ error: toErrorMessage(err) }));
  },

  /**
   * Uygulama sürümünü okur (bir kez, bootstrap).
   *
   * Tauri çalışma zamanında `getVersion()` → `tauri.conf.json` sürümü
   * (sürüm yükseltmesi kodu değiştirmeden ekrana yansır). Tarayıcı
   * önizlemesinde `__APP_VERSION__` (derleme zamanı) değeri korunur.
   */
  loadAppVersion: async () => {
    if (!isTauriRuntime()) return;

    try {
      const { getVersion } = await import("@tauri-apps/api/app");
      const version = await getVersion();

      if (version && version.trim().length > 0) {
        set({ appVersion: version.trim() });
      }
    } catch {
      // Sürüm okunamazsa derleme zamanı sabiti kalır — uygulama çalışmaya devam eder.
    }
  },

  /* Dil (i18n) */
  language: readStoredLanguage(),
  setLanguage: (language) => {
    storeLanguage(language);
    set({ language });

    // Dil de settings.json'da saklanır (asıl kaynak); localStorage hızlı
    // ilk boyama için önbellektir.
    queueSettingsPatch({ language }, (err) => set({ error: toErrorMessage(err) }));
  },

  /* --------------------------- Güncelleme (updater) ---------------------- */
  updaterStatus: null,
  updaterProgress: null,
  isCheckingUpdates: false,
  isInstallingUpdate: false,

  checkForUpdates: async () => {
    if (!isTauriRuntime()) {
      set({ error: DEFAULT_ERROR });
      return;
    }

    set({ isCheckingUpdates: true, error: null, updaterProgress: null });

    try {
      const updaterStatus = await invoke<UpdaterStatus>("updater_check");
      set({ updaterStatus, isCheckingUpdates: false });
    } catch (err) {
      set({ error: toErrorMessage(err), isCheckingUpdates: false });
    }
  },

  installUpdate: async () => {
    if (!isTauriRuntime()) {
      set({ error: DEFAULT_ERROR });
      return;
    }

    set({ isInstallingUpdate: true, error: null, updaterProgress: null });

    try {
      const updaterStatus = await invoke<UpdaterStatus>("updater_install");
      set({ updaterStatus, isInstallingUpdate: false });
    } catch (err) {
      set({ error: toErrorMessage(err), isInstallingUpdate: false });
    }
  },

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
      const memoryMb = get().memoryMb;
      const instance = await invoke<Instance>("instances_create", {
        args: {
          name,
          mcVersion,
          memoryMb,
          // Başlangıç belleği: maksimumun yarısı (Rust tarafında 256..=memoryMb kırpılır).
          minMemoryMb: Math.max(256, Math.round(memoryMb / 2)),
        },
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

  installVersion: async (versionId, profileName, loader) => {
    if (!isTauriRuntime()) {
      set({ error: DEFAULT_ERROR });
      return;
    }

    set({
      isInstalling: true,
      error: null,
      installProgress: null,
      loaderProgress: null,
    });

    try {
      // 1) Profil oluştur (ad verilmezse sürüm kimliği kullanılır).
      //
      // Önceki bir yükleyici kurulumu (ör. Forge/NeoForge) başarısız olduysa
      // geride aynı adla bir **vanilla** profil kalır; aynı adla tekrar denemek
      // `instances_create`'in "Bu adda bir profil zaten var" hatasına takılır.
      // Bu durumda mevcut vanilla profil yeniden kullanılır (yükleyici kurulumu
      // başarılı olunca `instances_update` onu zaten yükleyiciye çevirir).
      await get().refreshInstances();

      const requestedName = profileName?.trim() || versionId;
      const reusable = get().instances.find(
        (item) =>
          item.name.toLowerCase() === requestedName.toLowerCase() &&
          item.mcVersion === versionId &&
          item.loader === "vanilla",
      );

      const instance = reusable ?? (await get().createInstance(requestedName, versionId));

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

      // 4) Seçilen mod yükleyicisi (varsa) — `isInstalling` bu süre boyunca açık kalır.
      if (loader) {
        set({ isInstallingLoader: true });

        try {
          const loaderResult = await invoke<LoaderInstallResult>(
            "installer_install_loader",
            {
              versionId,
              loader: loader.loader,
              loaderVersion: loader.loaderVersion,
              instanceId: instance.id,
            },
          );

          set((state) => ({
            loaderProgress: state.loaderProgress
              ? {
                  ...state.loaderProgress,
                  finished: true,
                  percent: 100,
                  message: `${loaderResult.loaderVersionId} kuruldu`,
                }
              : state.loaderProgress,
          }));
        } finally {
          set({ isInstallingLoader: false });
        }
      }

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

      get().pushToast({
        kind: "success",
        key: "toast.installDone",
        params: { name: instance.name },
      });
    } catch (err) {
      set({
        error: toErrorMessage(err),
        isInstalling: false,
        isInstallingLoader: false,
        installTaskId: null,
      });
    }
  },

  /* --------------------------- Yükleyici (loader) ------------------------ */
  loaderProgress: null,
  isInstallingLoader: false,
  loaderVersions: [],
  isLoadingLoaderVersions: false,
  loaderVersionsError: null,

  loadLoaderVersions: async (mcVersion, loader) => {
    if (!isTauriRuntime()) {
      set({ error: DEFAULT_ERROR });
      return;
    }

    set({
      isLoadingLoaderVersions: true,
      loaderVersions: [],
      loaderVersionsError: null,
    });

    try {
      const loaderVersions = await invoke<LoaderVersionSummary[]>(
        "installer_list_loader_versions",
        { mcVersion, loader },
      );

      set({ loaderVersions, isLoadingLoaderVersions: false });
    } catch (err) {
      set({
        loaderVersions: [],
        isLoadingLoaderVersions: false,
        loaderVersionsError: toErrorMessage(err),
      });
    }
  },

  clearLoaderVersions: () =>
    set({
      loaderVersions: [],
      isLoadingLoaderVersions: false,
      loaderVersionsError: null,
    }),

  clearLoaderProgress: () => set({ loaderProgress: null }),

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
  lastCrashReport: null,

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
      lastCrashReport: null,
      // Yükleyici otomatik onarımı gerekirse ilerlemesi burada görünür.
      loaderProgress: null,
    });

    // Önceki oturumdan kalan tampon satırları yeni konsola sızmasın.
    resetConsoleBuffer();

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

  clearConsole: () => {
    resetConsoleBuffer();
    set({ consoleLines: [], lastLaunchExit: null, lastCrashReport: null });
  },

  loadCrashReport: async (instanceId) => {
    if (!isTauriRuntime()) return;

    try {
      const report = await invoke<CrashReport | null>("instances_read_crash_report", {
        instanceId,
      });
      set({ lastCrashReport: report });
    } catch {
      // Rapor okunamazsa sessizce geç — çökme analizi zaten gösteriliyor.
    }
  },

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

    // Canlı oyun çıktısı: satırlar tamponlanır, 200 ms'de bir tek `setState`
    // ile `consoleLines`'a (son 300 satır) yazılır — bkz. `queueConsoleLine`.
    launchOutputUnlisten = await listen<LaunchOutputLine>("launch://output", (event) => {
      const entry = event.payload;
      const state = useLauncherStore.getState();

      // Yalnızca etkin çalışan profilin çıktısını göster.
      if (state.runningInstanceId && entry.instanceId !== state.runningInstanceId) return;

      queueConsoleLine(entry);
    });

    // Süreç sonlandı: çökme analizi + durum güncellemesi.
    launchExitUnlisten = await listen<LaunchExit>("launch://exit", (event) => {
      const exit = event.payload;
      const state = useLauncherStore.getState();

      if (state.runningInstanceId && exit.instanceId !== state.runningInstanceId) return;

      // Son satırlar kaybolmasın: bekleyen tamponu hemen boşalt, sonra çıkışı yaz.
      flushConsoleBuffer();

      useLauncherStore.setState({
        runningInstanceId: null,
        lastLaunchExit: exit,
      });

      // Çökme tespit edildiyse profil klasöründeki en yeni raporu oku
      // (`crash-reports/*.txt`) — çökme kartında önizleme + "raporu aç" görünür.
      if (exit.crashAnalysis?.isCrash) {
        void useLauncherStore.getState().loadCrashReport(exit.instanceId);
      }

      void useLauncherStore.getState().refreshInstances();
    });

    // Mod kurulumu ilerlemesi (yalnızca etkin görevin olayları).
    modsProgressUnlisten = await listen<ModInstallProgress>("mods://progress", (event) => {
      const progress = event.payload;
      const state = useLauncherStore.getState();

      if (state.modInstallTaskId && progress.taskId !== state.modInstallTaskId) return;

      useLauncherStore.setState({ modInstallProgress: progress });
    });

    // Mod paketi içe aktarma ilerlemesi.
    mrpackProgressUnlisten = await listen<MrpackProgress>("mrpack://progress", (event) => {
      const progress = event.payload;
      const state = useLauncherStore.getState();

      if (state.mrpackImportTaskId && progress.taskId !== state.mrpackImportTaskId) return;

      useLauncherStore.setState({ mrpackProgress: progress });
    });

    // Otomatik güncelleme ilerlemesi.
    updaterProgressUnlisten = await listen<UpdaterProgress>("updater://progress", (event) => {
      useLauncherStore.setState({ updaterProgress: event.payload });
    });

    // Mod yükleyicisi (Fabric/Quilt/Forge/NeoForge) kurulum ilerlemesi.
    loaderProgressUnlisten = await listen<LoaderInstallProgress>(
      "loader://progress",
      (event) => {
        useLauncherStore.setState({ loaderProgress: event.payload });
      },
    );

    // Pencereye dosya bırakma (sürükle-bırak): `.mrpack` → içe aktarma modalı.
    //
    // Tauri v2 WebView2'de HTML5 drop olaylarını devralır; dosya yolları bu
    // olaydan gelir. `over` olayları üst üste geldiği için yalnızca `enter`
    // ve `drop` durumu değiştirir.
    dragDropUnlisten = await getCurrentWebview().onDragDropEvent((event) => {
      const payload = event.payload;

      if (payload.type === "enter") {
        useLauncherStore.setState({ draggingFiles: true });
        return;
      }

      if (payload.type === "leave") {
        useLauncherStore.setState({ draggingFiles: false });
        return;
      }

      if (payload.type === "drop") {
        useLauncherStore.setState({ draggingFiles: false });
        void useLauncherStore.getState().handleDroppedFiles(payload.paths);
      }
    });
  },

  detachListeners: () => {
    installUnlisten?.();
    installUnlisten = null;

    // Dinleyiciler gidince bekleyen konsol tamponu da temizlenir.
    resetConsoleBuffer();

    javaUnlisten?.();
    javaUnlisten = null;

    launchOutputUnlisten?.();
    launchOutputUnlisten = null;

    launchExitUnlisten?.();
    launchExitUnlisten = null;

    modsProgressUnlisten?.();
    modsProgressUnlisten = null;

    mrpackProgressUnlisten?.();
    mrpackProgressUnlisten = null;

    updaterProgressUnlisten?.();
    updaterProgressUnlisten = null;

    loaderProgressUnlisten?.();
    loaderProgressUnlisten = null;

    dragDropUnlisten?.();
    dragDropUnlisten = null;
  },

  /* ----------------------------- Genel durum ----------------------------- */
  error: null,
  clearError: () => set({ error: null }),

  /* -------------------------------- Toast -------------------------------- */
  toasts: [],
  pushToast: (toast) => {
    const id = nextToastId++;
    const durationMs = toast.durationMs ?? (toast.kind === "error" ? 8000 : 4500);

    set((state) => ({
      // Aynı anahtarlı toast varsa eskisi kaldırılır (art arda tıklamada
      // birikmez); en fazla 4 toast görünür.
      toasts: [
        ...state.toasts.filter((item) => item.key !== toast.key).slice(-3),
        { ...toast, id, durationMs },
      ],
    }));

    if (durationMs > 0) {
      window.setTimeout(() => get().dismissToast(id), durationMs);
    }
  },
  dismissToast: (id) =>
    set((state) => ({ toasts: state.toasts.filter((item) => item.id !== id) })),

  /* İlk açılışta kayıtlı hesabı geri yükle, event dinleyicilerini kur */
  bootstrap: async () => {
    // Ayarlar ilk sırada: dil, bellek ve açılış sayfası diğer her şeyi etkiler.
    await get().loadSettings();
    // Sürüm bilgisi (Sidebar + Hakkında kartı) — hızlı tek IPC.
    await get().loadAppVersion();
    await get().attachListeners();
    await get().restoreAccount();
    await get().refreshInstances();
    // HomePage "Java" kartı ilk açılışta doğru sayı göstersin (Ayarlar'ı
    // ziyaret etmeyi beklemeden).
    await get().loadJavaInstallations();
  },
}));
