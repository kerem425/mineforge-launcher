import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import type {
  Account,
  Instance,
  JavaInstallation,
  LauncherPage,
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
  // Faz 1'de Rust tarafındaki instance tarayıcısından doldurulacak.
  instances: [] as Instance[],

  /* ----------------------------- Genel durum ----------------------------- */
  error: null,
  clearError: () => set({ error: null }),

  /* İlk açılışta kayıtlı hesabı geri yükle */
  bootstrap: async () => {
    await get().restoreAccount();
  },
}));
