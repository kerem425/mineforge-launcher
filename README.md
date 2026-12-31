# ⛏️ MineForge Launcher

> Modern, yüksek performanslı, **çevrimdışı (crack) destekli** Minecraft Launcher.
> Tauri v2 + Rust + React 19 + TypeScript + Tailwind CSS v4 ile geliştirilmektedir.

<p align="left">
  <img alt="Tauri" src="https://img.shields.io/badge/Tauri-v2-24C8DB?logo=tauri&logoColor=white" />
  <img alt="Rust" src="https://img.shields.io/badge/Rust-2021-000000?logo=rust&logoColor=white" />
  <img alt="React" src="https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=black" />
  <img alt="TypeScript" src="https://img.shields.io/badge/TypeScript-5.9-3178C6?logo=typescript&logoColor=white" />
  <img alt="Tailwind" src="https://img.shields.io/badge/Tailwind-v4-06B6D4?logo=tailwindcss&logoColor=white" />
  <img alt="Zustand" src="https://img.shields.io/badge/Zustand-v5-2D3748" />
</p>

---

## 📋 İçindekiler

- [Neden MineForge?](#-neden-mineforge)
- [Mimari](#-mimari)
- [Klasör Yapısı](#-klasör-yapısı)
- [Teknoloji Yığını](#-teknoloji-yığını)
- [Kurulum](#-kurulum)
- [Geliştirme Komutları](#-geliştirme-komutları)
- [Tauri Komut Sözleşmesi](#-tauri-komut-sözleşmesi)
- [Faz Planı](#-faz-planı)
- [Katkı Kuralları](#-katkı-kuralları)
- [Sıradaki Adımlar (ADIMLAR.md)](ADIMLAR.md)
- [Lisans](#-lisans)

---

## 🎯 Neden MineForge?

MineForge, resmi launcher'ın yavaşlığından ve crack/offline oyunculara yönelik
launcher'ların reklam/telemetri yükünden sıkılan oyuncular için tasarlandı.

| Hedef | Nasıl |
| --- | --- |
| **Akıcı arayüz** | Tüm ağır işler Rust'ta async; UI yalnızca `invoke` + event dinler |
| **Hızlı indirme** | Akış tabanlı indirme, SHA1 doğrulama, cache ile tekrar indirme yok |
| **Doğru Java** | Sistemdeki tüm JRE/JDK'lar tespit edilir, sürüme göre seçilir |
| **Çevrimdışı oyun** | Mojang uyumlu `OfflinePlayer:<ad>` MD5 UUID üretimi |
| **Mod desteği** | Modrinth API entegrasyonu (arama → kurulum) |

---

## 🏗 Mimari

```
┌──────────────────────────────────────────────┐
│            React + TypeScript (UI)           │
│   Zustand store  ·  Lucide ikonlar  ·  Tailwind│
└──────────────────────────┬───────────────────┘
                           │  invoke("komut")  /  listen("event")
┌──────────────────────────▼───────────────────┐
│              Tauri v2 (IPC köprüsü)          │
│         capabilities/default.json yetkileri   │
└──────────────────────────┬───────────────────┘
                           │
┌──────────────────────────▼───────────────────┐
│                 Rust (tokio)                 │
│  commands/  auth · downloader · java         │
│             launcher · modrinth              │
│  models/    serde (camelCase)                │
│  error.rs   AppError → Türkçe mesaj          │
└──────────────────────────────────────────────┘
```

**Temel kural:** Ağ, disk, hash ve süreç işlemleri **asla** frontend'de yapılmaz.
UI sadece komut çağırır, `download://progress` gibi event'leri dinler ve Zustand'a yazar.

---

## 📁 Klasör Yapısı

```
minecraft launcher/
├── .clinerules                  # Proje çalışma kuralları (teknoloji, git, raporlama)
├── .github/workflows/release.yml# Windows NSIS + MSI derlemesi → taslak sürüm
├── .gitignore                   # node_modules, src-tauri/target, instances, runtimes...
├── ADIMLAR.md                   # Sıradaki adımlar (yol haritası) — sırayla yapılır
├── CHANGELOG.md                 # Sürüm değişiklik kaydı (v0.1.0, v0.1.1)
├── LICENSE                      # GNU GPL v3.0 (GPL-3.0-or-later)
├── index.html                   # Vite giriş noktası
├── package.json                 # Frontend bağımlılıkları ve script'ler
├── tsconfig.json                # TS yapılandırması (@/* alias)
├── vite.config.ts               # Vite + React + Tailwind v4 eklentileri
├── app-icon.png                 # Launcher ikonunun kaynağı (1024x1024)
│
├── src/                         # ⬅️ ARAYÜZ
│   ├── main.tsx                 # React kökü
│   ├── App.tsx                  # Cam kabuk: ray + üst bar + sayfa içeriği
│   ├── index.css                # Tailwind v4 + tema tokenları (brand/forge)
│   ├── components/              # Sidebar (ray), TopBar, InstanceCard,
│   │                            #   VersionPickerModal, InstanceSettingsModal,
│   │                            #   GameConsole, InstalledModsPanel,
│   │                            #   MrpackImportModal, MicrosoftLoginCard,
│   │                            #   SkinPreview, Toast, DropOverlay...
│   ├── i18n/                    # TR/EN sözlükleri + translate() + useT()
│   ├── pages/                   # HomePage, ModsPage, SettingsPage
│   ├── store/                   # useLauncherStore (Zustand)
│   └── types/                   # Rust modelleriyle birebir eşleşen TS tipleri
│
└── src-tauri/                   # ⬅️ BACKEND (Rust)
    ├── Cargo.toml               # tauri, tokio, reqwest, sha1, thiserror...
    ├── tauri.conf.json          # Pencere, CSP, paketleme
    ├── capabilities/
    │   └── default.json         # Ana pencere yetkileri
    ├── icons/                   # Üretilmiş ikon seti (ico/icns/png)
    └── src/
        ├── main.rs              # Yürütülebilir giriş
        ├── lib.rs               # Tauri builder + AppState + komut kaydı
        ├── error.rs             # AppError (Serialize → Türkçe mesaj)
        ├── commands/
        │   ├── auth.rs          # Offline login + Microsoft cihaz kodu akışı
        │   │                    #   (XBL → XSTS → MC), keyring token deposu
        │   ├── downloader.rs    # SHA1 doğrulamalı akış indirme + event
        │   ├── installer.rs     # Paralel kurulum kuyruğu, asset ağacı,
        │   │                    #   natives çıkarma, install://progress
        │   ├── instances.rs     # Profil CRUD + instances.json
        │   ├── java.rs          # Java tespiti + Adoptium JRE kurulumu
        │   │                    #   (runtimes/, java://progress, SHA-256)
        │   ├── launcher.rs      # JVM komut satırı + çıktı akışı + çökme analizi
        │   ├── loader.rs        # Mod yükleyicileri: Fabric/Quilt (meta API),
        │   │                    #   Forge/NeoForge (installer jar), loader://progress
        │   ├── modrinth.rs      # Modrinth arama, detay, sürümler, bağımlılık
        │   │                    #   çözümleme ve mods/ kurulumu
        │   ├── updater.rs       # Tauri updater köprüsü (yer tutucu kontrolü,
        │   │                    #   updater://progress, Türkçe durum mesajları)
        │   └── versions.rs      # Manifest + version.json indirme/önbellek
        ├── launch_plan.rs       # Kural motoru (evaluate_rules), inheritsFrom
        │                        #   zinciri birleştirme + classpath/JVM/oyun
        │                        #   argüman üretimi → LaunchRequest
        └── models/
            ├── account.rs       # Account, AccountType, offline UUID
            ├── download.rs      # DownloadProgress/Result
            ├── install.rs       # InstallStage/Progress/Result
            ├── instance.rs      # Instance, InstanceStore, izole alt klasörler
            ├── java.rs          # JavaInstallation, required_major(),
            │                    #   JavaInstallProgress/Result/Stage
            ├── launch.rs        # LaunchRequest/Result, LaunchOutputLine,
            │                    #   LaunchExit, CrashAnalysis (Türkçe teşhis)
            ├── loader.rs        # LoaderStage, LoaderInstallProgress/Result,
            │                    #   LoaderVersionSummary
            ├── modrinth.rs      # Project(Detail), Version, File/Hashes,
            │                    #   Dependency, ModInstallProgress/Result
            ├── mods.rs          # InstalledMod + dosya adı yardımcıları
            ├── mrpack.rs        # MrpackIndex/File/Deps, Info/Progress/Result
            ├── version.rs       # Manifest: VersionType, VersionSummary
            └── version_detail.rs# version.json: Library, Rule, Arguments...
```

---

## 🔌 Tauri Komut Sözleşmesi

Frontend'deki `invoke("<ad>")` metni ile Rust fonksiyon adı **birebir** aynıdır.
Rust parametreleri `snake_case`, JS tarafı `camelCase` gönderir (Tauri otomatik eşler).

| Komut | Parametreler | Dönüş |
| --- | --- | --- |
| `auth_login_offline` | `username` | `Account` |
| `auth_logout` | — | `Account \| null` (etkin hesap kaldırılır; yenisi döner) |
| `auth_get_saved_account` | — | `Account \| null` |
| `auth_microsoft_start` | — | `MsDeviceCode` |
| `auth_microsoft_poll` | `deviceCode` | `MsPollStatus` (`pending` \| `complete`) |
| `auth_microsoft_refresh` | — | `Account` |
| `auth_list_accounts` | — | `Account[]` |
| `auth_switch_account` | `accountId` | `Account` |
| `auth_remove_account` | `accountId` | `Account \| null` |
| `java_detect_installations` | — | `JavaInstallation[]` |
| `java_install_runtime` | `majorVersion` | `JavaInstallResult` |
| `java_get_runtime` | `majorVersion` | `JavaInstallation \| null` |
| `launcher_build_command` | `request: LaunchRequest` | `LaunchResult` |
| `modrinth_search_mods` | `query`, `limit?`, `offset?`, `loaders?`, `projectType?` | `ModrinthSearchResponse` |
| `modrinth_get_project` | `projectId` | `ModrinthProjectDetail` |
| `modrinth_list_versions` | `projectId`, `mcVersion?`, `loader?` | `ModrinthVersion[]` |
| `modrinth_install_mod` | `instanceId`, `projectId`, `versionId?` | `ModInstallResult` |
| `mods_check_updates` | `instanceId` | `ModUpdateReport` |
| `versions_fetch_manifest` | `forceRefresh?` | `VersionManifestResponse` |
| `versions_fetch_detail` | `versionId`, `forceRefresh?` | `VersionDetail` |
| `versions_build_launch_plan` | `args: { versionId, librariesDir, nativesDir, assetsDir, gameDir, clientJar? }` | `LaunchPlan` |
| `installer_install_version` | `versionId`, `instanceId?` | `InstallResult` |
| `installer_cancel_install` | `taskId` | `()` |
| `instances_list` | — | `Instance[]` |
| `instances_create` | `args: { name, mcVersion, memoryMb?, minMemoryMb?, javaPath? }` | `Instance` |
| `instances_delete` | `instanceId` | `()` |
| `instances_update_settings` | `instanceId`, `memoryMb?`, `minMemoryMb?`, `javaPath?` | `Instance` |
| `instances_open_folder` | `instanceId`, `subDir?` | `string` |
| `instances_sub_dirs` | — | `string[]` |
| `instances_list_mods` | `instanceId` | `InstalledMod[]` |
| `mods_toggle_mod` | `instanceId`, `fileName`, `enabled` | `InstalledMod` |
| `mods_delete_mod` | `instanceId`, `fileName` | `()` |
| `installer_inspect_mrpack` | `mrpackPath` | `MrpackInfo` |
| `installer_import_mrpack` | `mrpackPath`, `instanceName?` | `MrpackImportResult` |
| `installer_install_modpack_version` | `projectId`, `versionId?` | `MrpackImportResult` |
| `installer_export_mrpack` | `instanceId`, `outPath` | `MrpackExportResult` |
| `installer_list_loader_versions` | `mcVersion`, `loader` | `LoaderVersionSummary[]` |
| `installer_install_loader` | `versionId`, `loader`, `loaderVersion`, `instanceId?` | `LoaderInstallResult` |
| `launcher_launch_instance` | `instanceId` | `LaunchResult` |
| `updater_check` | — | `UpdaterStatus` |
| `updater_install` | — | `UpdaterStatus` |
| `settings_get` | — | `LauncherSettings` |
| `settings_update` | `patch: { memoryMb?, language?, downloadConcurrency?, lastPage? }` | `LauncherSettings` |

> **Not (0.1.10 — güvenlik):** `downloader_download_file` ve `downloader_verify_sha1`
> komutları **kaldırıldı**. JS'e açık, URL/hedef yolu serbest kabul eden genel bir
> indirme yüzeyi WebView'e rastgele dosya yazma/okuma imkânı veriyordu ve JS'te hiç
> kullanılmıyordu. Tüm indirmeler Rust içinden `download_file_verified*` ile yapılır
> (SHA1 doğrulamalı, `.part` → atomik `rename`).

### Event'ler

| Event | Yük | Dinleyen |
| --- | --- | --- |
| `download://progress` | `DownloadProgress` | `useLauncherStore` (tek dosya ilerlemesi) |
| `install://progress` | `InstallProgress` | `useLauncherStore` (toplu kurulum ilerlemesi) |
| `java://progress` | `JavaInstallProgress` | `useLauncherStore` (Adoptium JRE indirme/çıkarma) |
| `launch://output` | `LaunchOutputLine` | `useLauncherStore` (canlı oyun konsolu, son 300 satır) |
| `launch://exit` | `LaunchExit` | `useLauncherStore` (çıkış kodu + Türkçe çökme analizi) |
| `mods://progress` | `ModInstallProgress` | `useLauncherStore` (mod + bağımlılık kurulumu) |
| `mrpack://progress` | `MrpackProgress` | `useLauncherStore` (`.mrpack` içe aktarma) |
| `loader://progress` | `LoaderInstallProgress` | `useLauncherStore` (yükleyici kurulumu/onarımı) |
| `updater://progress` | `UpdaterProgress` | `useLauncherStore` (güncelleme indirme/kurulum) |

### Hata sözleşmesi

Rust tarafındaki `AppError` `Serialize` edilir → UI'a **düz Türkçe metin** döner.
UI bunu `ErrorBanner` bileşeninde gösterir; ham panic/stacktrace asla gösterilmez.

### Microsoft girişi (cihaz kodu) yapılandırması

`auth_microsoft_start` bir Azure uygulama (`client_id`) kimliği ister. Çözümleme sırası:

1. **Ortam değişkeni:** `MINEFORGE_MS_CLIENT_ID=<azure-client-id>` (geliştirici geçersiz kılması)
2. **`settings.json → microsoftClientId`:** **Ayarlar → Microsoft hesabı** kartından girilir
   (uç kullanıcı için önerilen yol; değer `settings.json`'a kalıcı yazılır)
3. Hiçbiri yoksa Türkçe yapılandırma hatası döner ve kullanıcı Ayarlar sayfasına yönlendirilir

`client_id` **gizli bilgi değildir** (yalnızca Microsoft giriş ekranını gösterir); bu yüzden
düz ayar dosyasında tutulabilir. Token'lar ise yalnızca OS keyring'de saklanır.

Azure Portal'da uygulama: *Kimlik doğrulama → Genel istemci akışlarına izin ver = Evet*
("cihaz kodu akışı" etkin) ve **kişisel Microsoft hesapları** için `consumers` uç noktası kullanılır.

**Kurulum adımları (uç kullanıcı):**

1. https://portal.azure.com → *Microsoft Entra ID → App registrations → New registration*
2. Desteklenen hesap türü: **kişisel Microsoft hesapları**
3. *Authentication → Allow public client flows* = **Yes**
4. Uygulama (istemci) kimliğini kopyalayın
5. MineForge → **Ayarlar → Microsoft hesabı** → yapıştırın → **Kaydet**
6. **Kütüphane → Microsoft ile Giriş Yap** → kod + `microsoft.com/link`

Token'lar **OS keyring**'inde **hesap başına ayrı girdide** saklanır
(`com.mineforge.launcher` / `microsoft-tokens-<account.id>`): Windows Credential Manager,
macOS Keychain veya Linux Secret Service. Keyring kullanılamazsa
`app_config_dir/tokens.fallback.<account.id>.json` dosyasına yazılır ve hesap
`tokenStorage: "file"` olarak işaretlenip arayüzde uyarı gösterilir. Dosyanın izinleri
hemen kısıtlanır: **Unix'te `0600`**, **Windows'ta kullanıcı-only ACL**
(`icacls /inheritance:r /grant:r "<kullanici>:(F)"` — miras alınan izinler kaldırılır);
bu geri dönüşe düşüldüğünde stderr'e uyarı yazılır (token içeriği **asla loglanmaz**).
**`accounts.json` dosyası hiçbir zaman** `access_token` / `refresh_token` içermez (yalnızca
`Account::redacted()` kopyaları).

**Çoklu hesap:** hesaplar `app_config_dir/accounts.json` içinde
`{ activeId, accounts[] }` olarak tutulur. Tek hesap döneminden kalan `account.json` ilk
okumada otomatik olarak bu biçime **göç ettirilir** (eski `microsoft-tokens` keyring girdisi
de hesap başına anahtara taşınıp silinir). Komutlar: `auth_list_accounts`,
`auth_switch_account`, `auth_remove_account`; `auth_logout` etkin hesabı kaldırır ve kalan
ilk hesabı döner. Arayüzde **Kütüphane → Oturum** panelindeki *Hesaplar (N)* listesinden
hesap değiştirilir, kaldırılır ya da aynı panelden yeni Microsoft hesabı eklenir.

**Oturum yenileme:** `read_valid_account` (`auth_get_saved_account` ve `launcher_launch_instance`
tarafından kullanılır) token süresi dolmuşsa veya 5 dakikalık güvenlik payı içindeyse
`refresh_token` ile otomatik yenileme dener; yenileme başarısız olursa mevcut hesapla devam eder.

**Cilt önizleme:** `SkinPreview` bileşeni `skinUrl`'i `http://textures.minecraft.net` → `https://`
olarak yükseltir (mixed-content engelini aşmak için) ve CSP `img-src` listesinde
`https://textures.minecraft.net` bulunur. Doku yüklenemezse CSS tabanlı varsayılan karakter gösterilir.

### Çoklu dil (TR / EN)

Hafif, bağımlılıksız i18n yapısı `src/i18n/index.ts` içindedir:

- `tr` / `en` sözlükleri (düz `Record<string, string>`) ve `{ad}` biçiminde yer tutucu desteği
- `useT()` hook'u (`useLauncherStore.language` selector'ı) → dil değişince bileşen otomatik yenilenir
- Dil tercihi `localStorage["mineforge.language"]` altında saklanır, varsayılan **`tr`**
- Ayarlar sayfasının en üstündeki **Dil** kartından `Türkçe` / `English` seçilebilir
- `translate(language, key, params)` saf fonksiyonu React dışından da kullanılabilir

Yeni metin eklerken `tr` ve `en` sözlüklerine **aynı anahtarı** ekleyin; anahtar bulunamazsa
TR sözlüğüne, o da yoksa anahtarın kendisine düşülür.

#### Rust mesajları (ilerleme + çökme analizi)

Rust, kullanıcıya gösterilen metinleri **tamamen bırakmaz**; her olayda hem Türkçe
`message` (yedek) hem de `messageKey` (i18n anahtarı) gönderir:

| Olay | Anahtar biçimi | Örnek |
| --- | --- | --- |
| `install://progress` | `install.stage.<stage>` | `install.stage.libraries` |
| `loader://progress` | `loader.stage.<stage>` | `loader.stage.libraries` (`{loader}`) |
| `java://progress` | `java.stage.*` | `java.stage.finished` (`{major}`), `java.stage.alreadyInstalled` |
| `mrpack://progress` | `mrpack.stage.<stage>` | `mrpack.stage.overrides` |
| `mods://progress` | `mods.progress.*` | `mods.progress.preparing` (`{n}`, `{size}`) |
| `updater://progress` | `updater.stage.<stage>` | `updater.stage.downloading` (`{percent}`) |
| `launch://exit` → `crashAnalysis` | `code` alanı | `oom`, `sigkill`, `java_version`, `class_not_found`, `mod_conflict`, `opengl`, `access_violation`, `stack_overflow`, `normal`, `unknown` |

Arayüz metinleri `src/i18n/progress.ts` (`installProgressText`, `loaderProgressText`,
`javaProgressText`, `mrpackProgressText`, `modProgressText`, `updaterProgressText`) ve
`src/i18n/crash.ts` (`crashText`) üretir. `messageKey` boş ya da sözlükte yoksa **Rust'ın
`message` metnine düşülür** — bu yüzden `AppError` / dinamik hata metinleri Türkçe kalır.

`CrashAnalysis.code` tanınmıyorsa `title/detail/suggestions` (Türkçe) doğrudan gösterilir;
`unknown` kodu için ayrıntı satırı çıkış kodu/sinyalden ve 15 saniyenin altındaki çıkışlarda
"başlangıç hatası" ipucundan üretilir.

### Kalıcı ayarlar (`settings.json`)

`app_data_dir/settings.json` — uygulama geneli varsayılanlar (`models/settings.rs`,
`commands/settings.rs`):

```json
{
  "memoryMb": 4096,
  "language": "tr",
  "downloadConcurrency": 8,
  "lastPage": "home",
  "window": { "width": 1280, "height": 820, "x": 120, "y": 60, "maximized": false }
}
```

| Alan | Anlamı | Aralık / varsayılan |
| --- | --- | --- |
| `memoryMb` | Yeni profil için varsayılan maksimum bellek | `1024..=32768`, varsayılan `4096` |
| `language` | Arayüz dili | `tr` / `en`, varsayılan `tr` |
| `downloadConcurrency` | Paralel indirme sayısı (kurulum + `.mrpack`) | `1..=16`, varsayılan `8` |
| `lastPage` | Açılışta dönülecek sayfa | `home` / `mods` / `settings` |
| `window` | Son kapanıştaki pencere boyutu/konumu (**mantıksal piksel**) | `640..=16384` px, konum `±32000`, yoksa `1280×820` |
| `trayEnabled` | Sistem tepsisi simgesi (açıkken kapatmak uygulamayı sonlandırmaz) | varsayılan `true` |

**Sistem tepsisi (tray):** `trayEnabled: true` iken uygulama tepside simge gösterir;
pencereyi kapatmak (`X`) süreci sonlandırmaz, pencereyi gizler. Simgeye sol tıklama
veya menüdeki **"MineForge'u Aç"** pencereyi geri getirir, **"Çıkış"** uygulamayı
kapatır. Ayar **Ayarlar → Sistem tepsisi** anahtarından anında değiştirilir
(`settings_update` → `tray::apply`); kapatıldığında simge kaldırılır ve `X`
uygulamayı sonlandırır. Menü etiketleri arayüz dilini izler.

Pencere durumu `lib.rs` → `on_window_event` ile yazılır: `Resized`/`Moved` 800 ms
debounce ile, kapanışta (`CloseRequested`) anında; `settings_update` ile aynı
`SETTINGS_LOCK` altında. Açılışta pencere önce **gizli** oluşturulur
(`visible(false)`), kayıtlı durum uygulandıktan sonra gösterilir (zıplama yok).

Davranış kuralları:

- **Bozuk/eksik dosya uygulamayı kilitlemez:** bozuk içerik `settings.json.bak` olarak
  saklanır, varsayılanlarla devam edilir; eksik alanlar `#[serde(default)]` ile tamamlanır
- **Atomik yazım:** `<uuid>.tmp` dosyasına yazılır → `rename`. Geçici ad benzersizdir,
  yarışan yazımlar birbirinin dosyasını ezmez
- **Eşzamanlı çağrılar güvenli:** `settings_update` oku-değiştir-yaz adımı `SETTINGS_LOCK`
  (`tokio::sync::Mutex`) altındadır → alan kaybı (lost update) olmaz
- **Frontend debounce:** store tarafında 300 ms'lik birikim + yama birleştirme
  (`queueSettingsPatch`) → slider sürüklemede onlarca dosya yazımı olmaz
- `instances_create` çağrısında `memoryMb` gönderilmezse değer bu dosyadan okunur

### Otomatik güncelleme (Tauri updater)

`tauri-plugin-updater` eklentisi `lib.rs`'te kayıtlıdır ve `src-tauri/src/commands/updater.rs`
üzerinden iki komut sunar: `updater_check` (kontrol) ve `updater_install` (indir + imza doğrula + kur).

Yapılandırma `src-tauri/tauri.conf.json → plugins.updater` altındadır. **İmza açık anahtarı
(`pubkey`) artık gerçektir** (`npx tauri signer generate` ile üretildi); özel anahtar depoya
konulmaz, geliştirici makinesinde `~/.tauri/mineforge.key` dosyasında tutulur. `endpoints`
alanı hâlâ **yer tutucudur** (`OWNER`):

```json
"updater": {
  "pubkey": "<minisign açık anahtarı — base64>",
  "endpoints": ["https://github.com/OWNER/mineforge-launcher/releases/latest/download/latest.json"],
  "windows": { "installMode": "passive" }
}
```

Yer tutucu bir değer (`REPLACE`, `OWNER/repo`, `example.com`, `your-` …) tespit edilirse
`updater_check` **ağa çıkmadan** `configured: false` ve Türkçe bilgilendirme döner — uygulama
bu durumda da sorunsuz çalışır. Şu an endpoint `OWNER` içerdiği için otomatik güncelleme
**kapalı** kalır.

Yerel NSIS derlemesi (`createUpdaterArtifacts: true` olduğu için imza ister):

```powershell
# Özel anahtar bir kez üretilir (parolasız):
npx tauri signer generate -w "$env:USERPROFILE\.tauri\mineforge.key"
# Açık anahtarı tauri.conf.json → plugins.updater.pubkey alanına yazın (.key.pub içeriği)

$env:TAURI_SIGNING_PRIVATE_KEY = "$env:USERPROFILE\.tauri\mineforge.key"   # yol veya anahtar metni
npm run tauri:build -- --bundles nsis     # → .exe + .exe.sig + .nsis.zip
```

Gerçek yayın için kalan adımlar:

1. Endpoint'i kendi deponuza göre güncelleyin (`OWNER` → GitHub kullanıcı adınız).
2. Özel anahtarı GitHub → *Settings → Secrets* → `TAURI_SIGNING_PRIVATE_KEY` olarak ekleyin
   (parola kullanırsanız `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`).
3. `bundle.createUpdaterArtifacts: true` zaten açıktır; `.sig` dosyaları ve updater arşivi
   derleme çıktısına eklenir (`tauri-action` bunlardan `latest.json` üretir).

**İzinler:** `capabilities/default.json` içinde `updater:default` bulunur.

### Kod imzalama (Authenticode — opsiyonel, ADIM 13)

Windows SmartScreen'in **"bilinmeyen yayıncı"** uyarısını kaldırmak için paketler bir
*code signing* sertifikasıyla imzalanır. Sertifika **yıllık ücretli ve kimlik doğrulaması
gerektirir** (EV veya OV; dış bağımlılık).

Altyapı hazırdır — sertifika yoksa derleme **imzasız** devam eder, hiçbir şey kırılmaz:

| Yer | Ayar |
| --- | --- |
| `src-tauri/tauri.conf.json → bundle.windows` | `digestAlgorithm: "sha256"`, `timestampUrl: "http://timestamp.digicert.com"` (parmak izi **yazılmaz** — CI'dan gelir) |
| `.github/workflows/release.yml` → **"Kod imzalama sertifikası (opsiyonel)"** | `WINDOWS_CERT_PFX` varsa `.pfx`'i içe aktarır, parmak izini `--config signing-config.json` ile `tauri build`'e geçirir |
| GitHub Secrets | `WINDOWS_CERT_PFX` (.pfx'in **base64** hali) · `WINDOWS_CERT_PASSWORD` (.pfx parolası) |

**Sertifika alındığında yapılacaklar (3 adım):**

```powershell
# 1) .pfx dosyasını base64'e çevir
[Convert]::ToBase64String([IO.File]::ReadAllBytes("C:\path\mineforge-signing.pfx")) > cert.b64
# 2) GitHub → Settings → Secrets and variables → Actions:
#      WINDOWS_CERT_PFX      = cert.b64 içeriği
#      WINDOWS_CERT_PASSWORD = .pfx parolası
# 3) Yeni bir sürüm çıkar (tag push) → release.yml imzalı paket üretir
.\scripts\bump-version.ps1 patch
```

Doğrulama: kurulum `.exe` → **Özellikler → Dijital İmzalar** sekmesi (veya
`Get-AuthenticodeSignature MineForge_0.1.9_x64-setup.exe` → `Status: Valid`).

> Yerel imzalı derleme için `.pfx`'i kullanıcı deposuna aktarıp
> `tauri.conf.json → bundle.windows.certificateThumbprint` alanına parmak izini
> yazabilir ya da `npx tauri build --config signing-config.json` kullanabilirsiniz.

### CI / Release (`.github/workflows/`)

İki ayrı iş akışı vardır:

| Dosya | Tetikleyici | Ne yapar |
|---|---|---|
| **`ci.yml`** | her branch push'u, her PR, `workflow_dispatch` | **Kalite kapıları**: `cargo fmt --all -- --check` → `cargo check` → `cargo test --lib` → `npm run build`. Biri kırmızı olursa push/PR durur. Ayrıca `cargo audit` + `npm audit --audit-level=high` **rapor** üretir (`continue-on-error`) |
| **`release.yml`** | `v*` tag push'u, `workflow_dispatch` | Aynı kontroller (fmt dahil) → `tauri-action` ile **Windows NSIS `.exe` + MSI** + updater `.sig`/`latest.json` derlemesi ve **taslak (draft)** GitHub Release. Sürüm gövdesi `scripts/release-notes.ps1` ile **CHANGELOG.md'den** üretilir; sertifika secret'ı varsa paketler imzalanır |

```powershell
# release tetikleme (normalde scripts/bump-version.ps1 yapar)
git tag v0.1.1
git push origin v0.1.1
```

**CI adımları (`ci.yml`):** Node 22 + Rust stable (`rustfmt` bileşeni) kurulum →
`npm ci` → `cargo fmt --all -- --check` → `cargo check` → `cargo test --lib` →
`npm run build` → `cargo audit` → `npm audit --audit-level=high`.
`concurrency` grubu sayesinde aynı branch'te eski koşu iptal edilir.

**Bağımlılık güncellemeleri:** `.github/dependabot.yml` haftalık olarak
**cargo** (`/src-tauri`), **npm** (`/`) ve **github-actions** için PR açar;
npm'de araç zinciri (`react*`, `vite*`, `tailwindcss*`, `typescript*`) ve
`@types/*` + `@tauri-apps/*` gruplanır. Her PR `ci.yml`'i tetikler.

**Güvenlik denetimi:** `cargo audit` / `npm audit` bulguları CI'ı kırmaz ama
Actions log'unda görünür; bağımlılık güncellemesi dependabot PR'ı üzerinden gelir.

### E2E test (gerçek pencere)

`scripts/e2e/` — WebView2'nin `--remote-debugging-port` özelliğiyle uygulamayı
gerçekten sürer (CDP üzerinden):

| Dosya | Görev |
| --- | --- |
| `cdp.mjs` | Minimal CDP istemcisi: `info` · `eval <dosya.js>` · `shot <png>` · `mouse x1,y1,x2,y2` |
| `scenarios/*.js` | Sayfada çalışan senaryo ifadeleri (her biri `{"ok":true,...}` döner) |
| `smoke.ps1` | Uygulamayı açar, senaryoları koşar, **çıkış kodu** üretir |

```powershell
# 1) Derle — `tauri/custom-protocol` ZORUNLU: feature olmadan arayüz exe'ye
#    gömülmez ve pencere devUrl'i (http://localhost:1420) yükleyip boş açılır.
npm run build ; cd src-tauri ; cargo build --release --features tauri/custom-protocol ; cd ..

# 2) Smoke
powershell -ExecutionPolicy Bypass -File scripts\e2e\smoke.ps1 `
  -ExePath src-tauri\target\release\mineforge-launcher.exe

# (geliştirme sırasında: `npm run dev` açıkken debug exe ile de koşabilirsiniz)
```

**CDP portu nasıl açılıyor?** wry, WebView2 argümanlarını (`additional_browser_args`)
her zaman kendisi set ettiği için `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` ortam
değişkeni **yok sayılır**. Bu nedenle pencere `tauri.conf.json`'da
`"create": false` ile tanımlıdır ve `src-tauri/src/lib.rs` → `create_main_window`
tarafından oluşturulur: yalnızca `MINEFORGE_CDP_PORT` geçerli bir port ise
`--remote-debugging-port=<port>` eklenir (normal kullanımda hiçbir ek argüman
geçmez; port 9222 dışında bir değer verilebilir).

Senaryolar: ① ana sayfa render ② dil TR↔EN + `localStorage` ③ "Sürüm ekle"
modalı + manifest listesi ④ `SkinPreview` sürükleme (açı değişir) ⑤ güncelleme
kontrolü uygulamayı çökertmiyor ⑥ **Sistem tepsisi anahtarı** (`aria-checked`
değişir, sonra eski duruma geri alınır). Hepsi geçerse `smoke.ps1` **0** döner.

CI: `.github/workflows/smoke.yml` (`workflow_dispatch` — elle tetiklenir; release
derlemesi + gerçek pencere gerektirir).

### Sürüm çıkarma (`scripts/bump-version.ps1`)

Sürüm numarasını tek komutla yükseltir, test eder, commit'ler, tag'ler ve push'lar
(tag push'u release workflow'unu tetikler):

```powershell
# once ne degisecegini gor (hicbir dosya yazilmaz)
powershell -ExecutionPolicy Bypass -File scripts\bump-version.ps1 -DryRun 0.1.3

# gercek calistirma: 0.1.3 yazar, test eder, commit + tag + push
powershell -ExecutionPolicy Bypass -File scripts\bump-version.ps1 0.1.3

# veya semantik artis: patch | minor | major
powershell -ExecutionPolicy Bypass -File scripts\bump-version.ps1 patch
```

Script'in güncellediği dosyalar: `package.json`, `package-lock.json` (2 yer),
`src-tauri/Cargo.toml`, `src-tauri/Cargo.lock` (`mineforge-launcher` girdisi),
`src-tauri/tauri.conf.json` ve `CHANGELOG.md` (başına taslak bölüm).

Sırayla `npm run build`, `cargo check`, `cargo test --lib` çalıştırır; herhangi biri
hata verirse **hiçbir dosya değiştirilmez** ve script durur. Ardından:

```
git commit -m "chore(release): vX.Y.Z surum yukseltmesi"
git tag -a vX.Y.Z -m "..."
git push origin main
git push origin vX.Y.Z
```

Bayraklar:

| Bayrak | Etki |
|---|---|
| `-DryRun` | Hiçbir dosya yazılmaz; değişecek dosyalar + CHANGELOG taslağı yazdırılır |
| `-SkipVerify` | `npm run build` / `cargo check` / `cargo test --lib` atlanır |
| `-NoPush` | Commit + tag yerelde bırakılır (push edilmez) |
| `-Notes "metin"` | Commit gövdesine ve tag mesajına ek not eklenir |

> Doğrulama adımlarından biri hata verirse **hiçbir dosya değiştirilmez** —
> script değişiklikleri `git checkout --` ile geri alıp hata mesajıyla çıkar.

### Sürüm gösterimi (dinamik)

Sidebar'daki `Launcher vX.Y.Z` ve Kütüphane → Yol haritası kartındaki
`MineForge vX.Y.Z · GPL-3.0` satırı **koda gömülü değildir**:

- Tauri içinde `getVersion()` (`@tauri-apps/api/app`) → asıl kaynak
  **`src-tauri/tauri.conf.json`** sürümü (store: `appVersion`)
- Tarayıcı önizlemesi / ilk boyama için Vite `define: { __APP_VERSION__ }`
  (`package.json` sürümü, `vite.config.ts`)
- `store.bootstrap()` içinde bir kez `loadAppVersion()` çağrılır; okuma
  başarısız olursa derleme zamanı sabiti kalır

`scripts/bump-version.ps1` üç dosyayı birlikte güncellediği için sürüm
yükseltmesinden sonra **kod değişikliği gerekmez** — ekran otomatik güncellenir.

---

### Mod yükleyicileri (Fabric / Quilt / Forge / NeoForge)

`commands/loader.rs` — `installer_list_loader_versions` + `installer_install_loader`.

| Yükleyici | Kaynak | Yöntem |
| --- | --- | --- |
| **Fabric** | `meta.fabricmc.net/v2/versions/loader/{mc}/...` | `profile/json` indirilir → `versions/fabric-loader-<v>-<mc>/` yazılır → maven kütüphaneleri SHA1 doğrulamalı indirilir (Java gerekmez) |
| **Quilt** | `meta.quiltmc.org/v3/...` | Fabric ile aynı akış (`quilt-loader-<v>-<mc>`) |
| **Forge** | `maven.minecraftforge.net` | `forge-<mc>-<v>-installer.jar` (+ `.sha1`) indirilir → `java -jar installer.jar --installClient <kök>` çalıştırılır |
| **NeoForge** | `maven.neoforged.net` | `neoforge-<v>-installer.jar` (+ `.sha1`) aynı şekilde çalıştırılır |

- Sürüm listeleri: Fabric/Quilt meta API (JSON), Forge `maven-metadata.xml` + `promotions_slim.json`
  (önerilen/en son işaretlenir), NeoForge `maven-metadata.xml` (MC 1.21.4 → `21.4.*` eşlemesi).
- Temel sürüm kurulu değilse **önce o kurulur** (`install://progress`), ardından yükleyici kurulur.
- İlerleme `loader://progress` event'iyle yayınlanır; UI'da sürüm ekleme modalı ve Kütüphane'deki
  `LoaderProgressCard` gösterir.
- **Başlatma entegrasyonu (`launcher_launch_instance`):** profil bir yükleyici kullanıyorsa
  `versions/<id>/<id>.json` aranır; yoksa (ör. `.mrpack` ile oluşturulmuş profil) **otomatik kurulur**.
  Fabric/Quilt kütüphaneleri eksikse sessizce onarılır; Forge/NeoForge'da eksik dosya varsa
  Türkçe uyarı yükleyiciyi yeniden kurmaya yönlendirir.
- **`inheritsFrom` zinciri:** `launch_plan.rs::resolve_version_chain` yükleyici profilini temel
  sürümle birleştirir — `mainClass`/`assetIndex`/`javaVersion` çocukta önceliklidir, kütüphanelerde
  çocuk önce + tekrarlanan koordinat çocukla, argümanlarda temel → çocuk sırası korunur;
  döngü/derinlik koruması vardır.
- Fabric/Quilt profillerindeki **maven `url` tabanlı** kütüphaneler (`downloads.artifact` yok)
  `Library { url, sha1, size }` alanlarıyla desteklenir; `resolve_libraries` bunları
  `url + maven yolu` ile çözer.

---

## 🗺 Faz Planı

### ✅ Faz 0 — Temel İskelet *(tamamlandı)*
- [x] `.clinerules` çalışma kuralları
- [x] Tauri v2 + React 19 + TS + Tailwind v4 + Zustand + Lucide
- [x] `commands/` ve `models/` modül mimarisi (auth, downloader, java, launcher, modrinth)
- [x] Offline (crack) giriş — Mojang uyumlu UUID
- [x] SHA1 doğrulamalı akış indirme motoru + ilerleme event'i
- [x] Java tespiti (JAVA_HOME, PATH, JDK dizinleri, `.minecraft/runtime`)
- [x] JVM komut satırı kurulumu + `tokio::process` ile başlatma
- [x] Modrinth mod arama API'si
- [x] Sidebar + 3 sayfa (Kütüphane, Modlar, Ayarlar) arayüz iskeleti

### 🚧 Faz 1 — Sürüm Yöneticisi & İndirme Motoru
- [x] Mojang versiyon manifesti (`version_manifest_v2.json`) çekme + önbellek (TTL 1 saat, `force_refresh`, çevrimdışı bayat önbellek)
- [x] `version.json` çözümleyici (kütüphane kuralları, natives, argument'lar) — `app_cache_dir/versions/<id>.json`, SHA1 doğrulamalı
- [x] Kural motoru (`evaluate_rules`): os/arch/features allow-deny + Windows/Linux/macOS birim testleri
- [x] Classpath + JVM/oyun argüman üretimi (`LaunchPlan`) ve `LaunchRequest` dönüşümü
- [x] "Sürüm ekle" modalı: manifest listesi, sürüm arama, tür filtresi, detay paneli
- [x] Paralel kurulum motoru (8 eşzamanlı, 3 deneme, `AtomicBool` iptal, `install://progress`)
- [x] Asset ağacı `assets/objects/<ilk2>/<sha1>` + `assets/indexes/<id>.json`
- [x] Natives çıkarma: **düz (flat) çıkarım** — `natives/lwjgl.dll` (iç içe `windows/x64/...` yolu köke indirgenir), `extract.exclude` + `META-INF/` + yol geçişi koruması, `natives-*` sınıflandırıcılarının OS/arch süzgeci (`natives-windows` / `-x86_64` / `-arm64`)
- [x] Başlatma öncesi `natives/` doğrulaması: `lwjgl.dll` (veya kökte herhangi bir native ikili) yoksa `extract_natives_to_dir` ile **otomatik onarım** (`launch://output`'a Türkçe satır)
- [x] `-Djava.library.path` / `-Dorg.lwjgl.librarypath` **tek kaynaktan** (launcher `build_args`) gerçek `natives/` klasörünü gösterir; `version.json`'daki `${natives_directory}/java` gibi kopyalar plan transında ayıklanır
- [x] Profil CRUD (`instances.json`) + izole `mods/resourcepacks/shaderpacks/config/saves`
- [x] Profilden oyun başlatma (`launcher_launch_instance`): plan + Java seçimi + süreç
- [ ] Toplu indirme kuyruğu (paralel, iptal edilebilir, yeniden denemeli)
- [ ] Asset index + `objects/` hash ağacı kurulumu
- [ ] Instance oluşturma/silme + `instances.json` kalıcılığı
- [ ] Arayüzde ilerleme çubuğu (event tabanlı, 60 FPS)

### 🚧 Faz 2 — Java & Oyun Başlatma
- [x] Sürüme göre otomatik Java seçimi (`required_major`)
- [x] Eksikse Adoptium'dan JRE indirme + `runtimes/` yönetimi (`java://progress`, SHA-256, `.zip`/`.tar.gz`)
- [x] `runtimes/java-*` taraması (`isManaged`) + başlatmada otomatik JRE kurulumu
- [x] Oyun çıktısını (`stdout/stderr`) event ile UI'a akıtma (`launch://output`, satır bazlı)
- [x] Çökme analizi (exit code + log kalıpları → Türkçe tanı ve öneriler)
- [x] Oyun Konsolu paneli (otomatik kaydırma, kopyala, temizle, daralt)
- [x] Profil ayarları (minMb/maxMb RAM, özel Java yolu) + "Klasörü Aç"

### 🚧 Faz 3 — Modrinth Entegrasyonu
- [x] Mod sürüm listeleme + uyumluluk filtresi (`game_versions` + `loaders`, profil bazlı)
- [x] Bağımlılık çözümleme (`required`, BFS + `VisitedProjects` döngü koruması)
- [x] Tek tıkla `mods/` kurulumu (SHA1 doğrulamalı, `mods://progress`, önbellek farkındalığı)
- [x] Kurulu mod yönetimi: listeleme, `.jar` ↔ `.jar.disabled` aç/kapat, silme (yol geçişi koruması)
- [x] `.mrpack` mod paketi içe aktarma: `modrinth.index.json` → profil oluştur → paralel SHA1 indirme → `overrides/` kopyala

### 🚧 Faz 4 — Microsoft Hesabı
- [x] Cihaz kodu akışı (OAuth 2.0) + Xbox Live/XSTS zinciri → Minecraft token + profil
- [x] Token yenileme (`auth_microsoft_refresh`) + OS keyring'de saklama (dosya geri dönüşü + uyarı)
- [x] Giriş arayüzü: kod/bağlantı gösterimi + otomatik yoklama (`MicrosoftLoginCard`)
- [x] Cilt (skin) önizleme: döndürülebilir katmanlı görünüm (`SkinPreview`), bozuk URL → varsayılan görünüm
- [x] Otomatik token yenileme: `expiresAt` yaklaşınca `auth_get_saved_account` / `launcher_launch_instance`
- [x] Başlatmada `--userType msa` + geçerli erişim token'ı doğrulaması (token yoksa Türkçe hata)
- [ ] `client_id` yapılandırması: `MINEFORGE_MS_CLIENT_ID` ortam değişkeni veya `DEFAULT_MS_CLIENT_ID`

### 🚧 Mod Yükleyicileri (Fabric / Quilt / Forge / NeoForge) *(tamamlandı)*
- [x] `installer_list_loader_versions`: Fabric/Quilt meta API, Forge promosyon + maven, NeoForge maven eşlemesi
- [x] `installer_install_loader`: Fabric/Quilt profil JSON + SHA1'li kütüphane kuyruğu; Forge/NeoForge resmî installer (`java -jar --installClient`)
- [x] Temel sürüm kurulu değilse önce vanilla kurulur; `loader://progress` ile Türkçe ilerleme
- [x] `launch_plan.rs`: `inheritsFrom` zinciri birleştirme (kütüphane/argüman/mainClass/assetIndex, döngü koruması)
- [x] Maven `url` tabanlı kütüphaneler (Fabric/Quilt `downloads.artifact` olmadan)
- [x] `launcher_launch_instance`: eksik yükleyici profilini otomatik kurma; eksik kütüphanelerde Fabric/Quilt onarımı, Forge/NeoForge'da Türkçe uyarı
- [x] Frontend: sürüm ekleme modalında yükleyici + sürüm seçimi, `LoaderProgressCard`, i18n TR/EN

### ✅ Faz 5 — Cila & Yayın
- [x] Otomatik güncelleme (Tauri updater — `updater_check` / `updater_install`)
- [x] Çoklu dil (TR/EN) — `src/i18n/index.ts` + Ayarlar → Dil
- [x] GitHub Actions ile otomatik release (`.github/workflows/release.yml` — NSIS + MSI taslak sürüm)
- [x] Gerçek updater imza anahtarı (`pubkey`) + endpoint (`kerem425/mineforge-launcher`)
- [x] Sürüm etiketleri: `v0.1.0` (ilk yayın) · `v0.1.1` (NeoForge/Forge düzeltmesi)
- [x] UX rötuşları (ADIM 12): Toast bildirimleri · çökme raporu okuma (`crash-reports/*.txt`) ·
      konsol sanallaştırma (`content-visibility`) · `.mrpack` sürükle-bırak · pencere durumu hatırlama
- [ ] Kod imzalama sertifikası (SmartScreen uyarısını kaldırır)
- [ ] İkon/logo son rötuşları
- [ ] Sistem tepsisi (tray) — onay bekliyor (yeni bağımlılık: `tauri/tray-icon`)
- [ ] Açık tema (ADIM 12b) — renk token'ları CSS değişkenlerine taşınacak

---

## 🤝 Katkı Kuralları

- Commit formatı: **Conventional Commits** — `feat`, `fix`, `chore`, `docs`, `refactor`, `perf`, `test`, `style`

  ```text
  feat(downloader): sha1 doğrulamalı indirme motoru eklendi

  - Akış tabanlı indirme, .part dosyası + atomik rename
  - İlerleme download://progress event'i ile UI'a aktarılıyor
  ```

- Commit öncesi: `npm run build` **ve** `cargo check` hatasız olmalı.
- Rust: `snake_case` modül/komut adları, `#[serde(rename_all = "camelCase")]` zorunlu.
- TS: bileşenler `PascalCase`, store hook'ları `useXxxStore`, paylaşılan tipler `src/types/`.
- Hassas veri (token/parola) repoya yazılmaz; `instances/`, `runtimes/` commit edilmez.

Detaylı kurallar: [`.clinerules`](./.clinerules)

---

## 📄 Lisans

Bu proje **GNU General Public License v3.0** (GPL-3.0-or-later) altında
dağıtılmaktadır — tam metin: [`LICENSE`](./LICENSE).

Minecraft, Mojang Studios'un tescilli markasıdır; bu proje Mojang veya
Microsoft ile ilişkili değildir.

