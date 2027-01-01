# Değişiklik Kaydı (CHANGELOG)

Bu proje [Semantic Versioning](https://semver.org/lang/tr/) ve
[Conventional Commits](https://www.conventionalcommits.org/tr/) kullanır.
Sürümler `vX.Y.Z` biçiminde tag'lenir; GitHub Actions bu tag'de Windows
NSIS/MSI paketlerini üretir.

## [0.1.13] — 2027-01-01

### Kaldırılanlar
- **auth:** Microsoft (orijinal) hesap girişi tamamen kaldırıldı — cihaz kodu akışı
  (`auth_microsoft_start` / `_poll` / `_refresh`), XBL → XSTS → Minecraft token zinciri,
  OS keyring token deposu (`keyring` bağımlılığı dahil), `AccountType` / `TokenStorage`
  alanları, sistem tepsisi dışındaki tüm oturum yenileme mantığı
- **ui:** `MicrosoftLoginCard`, Ayarlar'daki "Microsoft hesabı" (Azure client ID) kartı,
  TopBar'daki Microsoft pill'i ve Kütüphane'deki "Oturumu yenile" düğmesi
- **ui:** Ana menüdeki "Yol haritası" kartı (faz listesi + sürüm satırı)
- **settings:** `microsoftClientId` ayarı (Rust + TS + `settings.json` alanı)

### Değişenler
- **ui:** Kütüphane'deki "Sürümler" bloğu **hero (Oyna) bloğunun içine** taşındı;
  yeni `InstanceStrip` bileşeni tüm işlevi korur (sürüm seçimi, oyna, klasör, ayarlar, sil)
  - Kart tıklanınca sürüm seçilir; hero'daki büyük **OYNA** düğmesi seçili sürümü başlatır
  - `InstanceCard` bileşeni kaldırıldı (yerini `InstanceStrip` aldı)
- **ui:** Modlar ve Ayarlar sayfaları ana menü tasarım diline uyduruldu (`mf-hero` başlık,
  `mf-panel` kartlar, `mf-thumb` ikon kutucukları, mor `brand-*` vurgular)
- **ui:** `OfflineLoginCard` başka panelin içine gömülebildiği için `embedded` prop'u kazandı
- **ui:** Boş "Oturum" paneli artık yalnızca giriş yapılmışken gösteriliyor

### Düzeltmeler
- **auth:** `accounts.json` içinde eski sürümlerden kalan `microsoft` hesapları okunurken
  sessizce atlanır (çevrimdışı hesaplar korunur)

## [0.1.12] — 2027-01-01

### Eklenenler
- **ui:** hero illustrasyonu ve violet yuzey tokenlari

### Diğer
- adim 16b arayuz rotuslari ve 6. e2e senaryosu
- **e2e:** sistem tepsisi anahtari senaryosu (06-tray-switch)

## [0.1.11] — 2027-01-01

### Eklenenler
- **ui:** violet cam kabuk ve yeni ana sayfa duzeni

### Diğer
- **git:** ui.jpg referans gorseli gitignore'a eklendi
- adim 16 arayuz yenileme kaydi
- **e2e:** dil senaryosu buyuk/kucuk harf duyarsiz

## [0.1.10] — 2026-12-31

### Düzeltmeler
- **loader:** forge/neoforge yukleyicisi icin zaman asimi ve iptal
- **integrity:** zip cikariminda toplam boyut siniri (zip-bomb)
- **security:** mask_command bitisik --accessToken=/--clientToken= formlari
- **security:** keyring yedek token dosyasina kullanici-only ACL
- **security:** kullanilmayan genel indirme/sha1 komutlari kaldirildi

### Diğer
- **security:** adim 15 guvenlik sikilastirmasi kaydi
- **release:** workflow_dispatch tag guard ve bump fmt denetimi

## [0.1.9] — 2026-12-31

### Eklenenler
- **tray:** sistem tepsisi (acilir kapanir) ve ayarlar anahtari

### Diğer
- adim 12 tray, adim 13 ve adim 14 durumlari guncellendi
- **release:** kod imzalama adimi ve changelogdan surum govdesi (ADIM 13/14)

## [0.1.8] — 2026-12-31

### Eklenenler
- **Toast bildirimleri (ADIM 12):** sağ altta başarı/hata/bilgi kartları
  (`components/Toast.tsx` + `store.toasts`). Metinler **i18n anahtarı** olarak
  tutulur → dil değişince açık toast'lar da çevrilir. Aynı anahtar tekilleşir, en
  fazla 4 toast; 4,5 sn (hata 8 sn) sonra kendiliğinden kapanır. Kurulum, mod
  işlemleri, hesap değiştirme, oturum yenileme ve JRE kurulumu bildirim üretir
- **Çökme raporu okuma:** `instances_read_crash_report(instanceId)` profilindeki
  `crash-reports/*.txt` içinden en yeni raporu bulur (ilk 20 satır + toplam satır
  sayısı). Çökme cardında dosya adı, **"Raporu aç"** (klasörü açar) ve
  `<details>` önizlemesi; `INSTANCE_SUB_DIRS`'e `crash-reports` eklendi
- **`.mrpack` sürükle-bırak:** pencereye `.mrpack` bırakınca tam ekran
  `DropOverlay` ipucu → bırakınca içe aktarma modalı açılır ve paket incelenir
  (`getCurrentWebview().onDragDropEvent`, modal state store'a taşındı)
- **Pencere boyutu/konumu hatırlama:** `settings.json` → `window`
  (`WindowState { width, height, x, y, maximized }`, mantıksal piksel). Pencere
  önce gizli açılır, kayıtlı durum uygulanır sonra gösterilir; `Resized`/`Moved`
  800 ms debounce, kapanışta anında kayıt

### Düzeltmeler
- `lib.rs`: `Manager::get_window` Tauri 2.13'te `unstable` feature altında →
  pencere durumu kaydı `get_webview_window(label)` ile yapılıyor

### Değişenler
- **`GameConsole` sanallaştırma:** her log satırı `content-visibility: auto` +
  `contain-intrinsic-size: auto 1.35em` → 300 satırlık tamponda akıcı kaydırma
  (yeni bağımlılık yok)
- i18n: `toast.*` (13), `console.crashReport*` (2), `drop.*` (2),
  `toast.dropUnsupported` → TR/EN parite **208/208**
- Testler: **136 birim test** (5 yeni: çökme raporu özeti, 20 satır sınırı,
  `crash-reports` alt klasörü, `WindowState::normalized`, JSON camelCase)
- Doküman: `README.md` → `settings.json` `window` alanı; `ADIMLAR.md` → ADIM 12

## [0.1.7] — 2026-12-30

### Eklenenler
- **Çoklu hesap desteği (ADIM 11):**
  - `accounts.json` (`{ activeId, accounts[] }`) + eski tek hesap `account.json`
    dosyasından **otomatik göç** (ilk okumada yeni listeye taşınır ve silinir)
  - Keyring anahtarı hesap başına: `microsoft-tokens-<account.id>`; geri dönüş
    dosyası `tokens.fallback.<id>.json` (eski `microsoft-tokens` girdisi göç eder)
  - Yeni komutlar: **`auth_list_accounts`**, **`auth_switch_account`**,
    **`auth_remove_account`**; `auth_logout` etkin hesabı kaldırır ve yeni
    etkin hesabı döndürür
  - Aynı Minecraft UUID'si ile yeniden giriş yeni kayıt açmaz (`id`/`createdAt`
    korunur); aynı adlı çevrimdışı hesap yeniden kullanılır
  - Kütüphane → Oturum panelinde **Hesaplar (N)** listesi: etkin rozeti,
    **Kullan** ile geçiş, kaldırma düğmesi + "Hesap ekle" akışı

### Düzeltmeler
- **E2E smoke testi (CI) 5/5 yeşil** — bulunan 3 kök neden:
  - CDP portu hiç açılmıyordu: wry `additional_browser_args` değerini her zaman
    kendisi set ettiği için `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` yok sayılıyor.
    Pencere artık `tauri.conf.json`'da `"create": false` + `lib.rs` →
    `create_main_window()`; yalnızca `MINEFORGE_CDP_PORT` geçerli bir port ise
    `--remote-debugging-port=<port>` eklenir (`parse_cdp_port` + 2 birim test)
  - Pencere boş açılıyordu: `cargo build --release` `tauri/custom-protocol`
    feature'ı olmadan arayüzü gömmez (devUrl `localhost:1420` yüklenir).
    `smoke.yml`, README ve `smoke.ps1` dokümanı artık
    `cargo build --release --features tauri/custom-protocol` kullanıyor
  - CI'da `cdp.mjs` global `WebSocket` hatası: üç workflow **Node 22**'ye
    çekildi (global `WebSocket` Node 22+'da varsayılan) + `cdp.mjs` başında
    net Türkçe ön kontrol

### Değişenler
- `scripts/e2e/smoke.ps1`: CDP teşhisi `MINEFORGE_CDP_PORT` üzerinden;
  `docs(adimlar)`: ADIM 9'a kök neden tablosu + yerel/CI doğrulama kanıtları
- Testler: **131 birim test** (2 yeni: CDP port doğrulama)

## [0.1.6] — 2026-12-30

### Eklenenler
- **Modpack arama ve `.mrpack` dışa aktarma (ADIM 10):**
  - `modrinth_search_mods` artık `project_type` parametresi alıyor
    (`mod` | `modpack` | `resourcepack` | `shader` | `datapack`) → Modrinth
    facet'i bu türe göre kurulur; bilinmeyen tür Türkçe hata döner
  - **`installer_install_modpack_version(projectId, versionId?)`** — Modrinth'teki
    bir modpack sürümünü (verilmezse en yeni) `app_cache_dir/modpacks/` altına
    SHA1 doğrulamalı indirip mevcut `.mrpack` içe aktarma akışını çalıştırır
  - **`installer_export_mrpack(instanceId, outPath)`** — profili `.mrpack` olarak
    dışa aktarır: `mods/` jar'ları Modrinth SHA1 aramasıyla eşleştirilir
    (`modrinth.index.json` → `path`, `hashes.sha1/sha512`, `env`, `downloads`,
    `fileSize`), tanınmayan jar'lar `overrides/mods/` altına, `config/`,
    `resourcepacks/`, `shaderpacks/`, `options.txt` → `overrides/`; `dependencies`
    (minecraft + yükleyici sürümü) yazılır; zip `spawn_blocking` içinde üretilir
  - Modlar sayfasında **Modlar / Mod paketleri** alt sekmesi, modpack detayında
    **"Profili oluştur ve kur"** + `mrpack://progress` yüzdesi + sonuç satırı;
    Kurulu Modlar panelinde **".mrpack olarak dışa aktar"** (kaydetme diyaloğu)
- **Gerçek pencere E2E testleri (ADIM 9):** `scripts/e2e/cdp.mjs` (CDP istemcisi:
  `info`/`eval`/`shot`/`mouse`), `smoke.ps1` (çıkış kodlu) ve
  `scenarios/*.js` (ana sayfa, dil TR↔EN + localStorage, sürüm ekle modalı +
  manifest, cilt sürükleme, güncelleme kontrolü). CI: `.github/workflows/smoke.yml`
  (`workflow_dispatch`)
- **Uyarı metinleri de çevrilebilir (i18n borcu kapandı):** `Notice { key, params,
  message }` modeli; `ModInstallResult`, `ModUpdateReport`, `MrpackImportResult`
  uyarıları i18n anahtarlı (9 anahtar, tr + en) — `src/i18n/notice.ts`
- 14 yeni i18n anahtarı (modpack arama/kurulum/dışa aktarma) → **341 / 341 dengeli**
- 4 yeni birim testi (toplam **125**): `Notice` serde, `.mrpack` arşiv yazımı
  (index + overrides) ve yazılan arşivin içe aktarma ayrıştırıcısıyla geri okunması

### Düzeltmeler
- Modrinth'te bulunamayan/uyumsuz bağımlılık uyarıları artık anahtarlı `Notice`
  olarak dönüyor; İngilizce arayüzde Türkçe uyarı kalmıyor
- `.mrpack` dışa aktarımında `zip` hataları `AppError`'ya çevriliyor (ham hata
  yerine Türkçe "Arşiv yazılamadı: …")

### Değişenler
- **Bağımlılıklar (Dependabot):** `zip` 2.6.1 → **9.9.0**, `dirs` 6.0.0 → **7.0.0**
- `README`: "E2E test (gerçek pencere)" bölümü, Tauri komut sözleşmesine
  `installer_install_modpack_version`, `installer_export_mrpack` ve
  `modrinth_search_mods.projectType` eklendi
- `ADIMLAR.md`: ADIM 9 ve ADIM 10 tamamlandı olarak işaretlendi (kanıtlarla)

## [0.1.5] — 2026-12-29

### Eklenenler
- **Mod güncelleme kontrolü ve tek tık güncelleme** (`mods_check_updates`):
  `mods/` altındaki `.jar` / `.jar.disabled` dosyalarının **SHA1'i** hesaplanır
  (8 eşzamanlı), `POST /v2/version_files` (50'lik parçalar) ile Modrinth'te
  eşleştirilir ve her proje için profil uyumlu (**MC sürümü + yükleyici**) en
  yeni sürüm bulunur. Modrinth'te olmayan (özel/elle atılmış) dosyalar
  **sessizce** `unknown` sayılır, hata üretmez.
  - **429 hız sınırı** için `fetch_versions_with_retry`: 1.5 sn bekleyip bir kez
    daha dener (375+ modlu paketlerde Modrinth'in 300 istek/dk sınırına yaklaşılıyor)
  - **Kurulu Modlar** panelinde **"Güncellemeleri kontrol et"** düğmesi, özet
    satırı (`N mod kontrol edildi` · `N mod Modrinth'te bulunamadı` ·
    `Tüm modlar güncel` / `N güncelleme bulundu`), satır başına **"Güncelleme var"
    rozeti + sürüm geçişi** (`0.5.0 → 0.5.13`), **Güncelle** ve üstte
    **Hepsini güncelle** düğmeleri
  - Güncelleme `modrinth_install_mod` + `mods_delete_mod` akışıyla yapılır: yeni
    jar indirilir, eski dosya silinir, liste yenilenir
- **Sürüm gösterimi dinamik:** Sidebar'daki `Launcher vX.Y.Z` ve Kütüphane →
  Yol haritası kartındaki `MineForge vX.Y.Z · GPL-3.0` satırı artık koda gömülü
  değil — Tauri içinde `getVersion()` (`tauri.conf.json` sürümü), tarayıcı
  önizlemesinde Vite `define: __APP_VERSION__` (`package.json`) kullanılır.
  Sürüm yükseltmesinden sonra **kod değişikliği gerekmez**.
- 2 yeni birim testi (toplam **121**): `version_files_yaniti_hash_haritasina_cevrilir`,
  `uyumlu_en_yeni_surum_seciliyor`
- i18n: 9 yeni anahtar (tr + en) — güncelleme kontrolü metinleri

### Düzeltmeler
- **`scripts/bump-version.ps1` doğrulaması askıda kalıyordu.** `Invoke-Verify`
  içindeki `Start-Process -RedirectStandardOutput -Wait`, .NET **boru (pipe)**
  tanıtacı kullanıyordu; `rustc`/`node` gibi alt süreçler bu tanıtacı miras alıp
  yaşamaya devam edince akış EOF'a ulaşmıyor ve `-Wait` hiç dönmüyordu (v0.1.4
  çıkışında `cargo check` sonrası yaşandı). Artık `cmd.exe` kendi yönlendirmesiyle
  çalışır (`> out 2> err`), bekleme `Wait-Process -Timeout` (yeni
  `-VerifyTimeoutSeconds`, varsayılan 900 sn) ile sınırlıdır; zaman aşımında
  `taskkill /T /F` + değişiklikleri geri alma yapılır.
- **TypeScript 7 uyumu:** TS 7 `baseUrl` seçeneğini kaldırdı (`error TS5102`);
  `tsconfig.json`'dan `baseUrl` çıkarıldı (`paths` zaten tsconfig'e göre çözülür,
  TS 5.9 ile de aynı sonuç — dist hash'leri birebir aynı). Dependabot
  `frontend-toolchain` grubu bu yüzden CI'da kırmızı dönüyordu.
- **CHANGELOG:** v0.1.4 bölümünün boş taslak kopyası temizlendi.

### Değişenler
- **Bağımlılık güncellemeleri (Dependabot, 12 PR):**
  - Rust: `sha1` 0.11, `uuid` 1.30, `md-5` 0.11, `tokio` 1.55, `thiserror` 2.0.24
  - Frontend: `typescript` **5.9.3 → 7.1.2**, `vite` 8.4.6, `@vitejs/plugin-react`
    6.4.0, `zustand` 5.1.1, `lucide-react` 1.96.0, `@types/*` grubu
  - Actions: `actions/checkout` v7, `actions/setup-node` v7,
    `tauri-apps/tauri-action` v1
- **README / ADIMLAR.md:** ADIM 6 (dinamik sürüm) ve ADIM 7 (mod güncelleme)
  tamamlandı olarak işaretlendi; `mods_check_updates` komut sözleşmesine eklendi,
  "Sürüm gösterimi (dinamik)" bölümü eklendi.

## [0.1.4] — 2026-12-27

### Eklenenler
- **Microsoft hesabı (orijinal giriş) artık Ayarlar'dan yapılandırılıyor.**
  Azure uygulama (client) kimliği `settings.json → microsoftClientId` alanında
  saklanır ve Ayarlar sayfasındaki yeni **"Microsoft hesabı"** kartından
  girilir (girdi + **Kaydet** + *Yapılandırıldı / Yapılandırılmadı* rozeti +
  Azure kurulum ipuçları). Çözümleme sırası: `MINEFORGE_MS_CLIENT_ID` ortam
  değişkeni → `settings.json` → Türkçe yönlendirici hata.
- **OAuth hataları Türkçeleştirildi:** `invalid_client` / `unauthorized_client`
  → *"Azure uygulama kimliği geçersiz ya da cihaz kodu akışına izin verilmemiş
  (Azure'da 'genel istemci akışları' etkin olmalı)"*, `invalid_scope` →
  *"XboxLive.signin iznini ekleyin"*; Microsoft'un teknik kodu (ör.
  `AADSTS700016`) 180 karaktere kısaltılıp mesaja eklenir. Önceden yalnızca
  "HTTP 400 Bad Request" görünüyordu.
- **3 yeni birim testi** (toplam 119): `istemci_kimligi_cozuluyor` (öncelik
  sırası / kırpma / yer tutucu reddi), `oauth_hatasi_turkce_mesaja_cevrilir`,
  `microsoft_client_id_kirpilir_ve_yamayla_guncellenir`.
- **Regresyon testi:** `fabric_jvm_argumani_boslukta_bolunmez`.

### Düzeltmeler
- **Mod paketi (Fabric/Quilt) başlatma hatası — "Could not find or load main
  class net.minecraft.client.main.Main".** `launch_plan.rs` içindeki
  `resolve_argument_entries`, düz metin (`ArgumentEntry::Plain`) JVM/oyun
  argümanlarını `split_whitespace()` ile boşluktan bölüyordu. Fabric
  profillerinin `arguments.jvm` listesindeki
  `"-DFabricMcEmu= net.minecraft.client.main.Main "` tek argüman olması
  gerekirken ikiye bölünüyor, ikinci parça `-cp`'den önce **çıplak argüman**
  olarak JVM'e gidiyor ve Java onu ana sınıf sanıyordu. Artık düz metin girişi
  **tek argüman** (boşsa atılır); 1.12 `minecraftArguments` şablonu bölünmeye
  devam eder. *(Homestead 2.0.2 mod paketi — 1.20.1 + fabric-loader 0.20.1,
  375 mod — canlı yakalandı; düzeltmeyle oyun sorunsuz açıldı.)*
- **375+ modlu oyunda launcher arayüzünün donması.** `launch://output` her log
  satırı için diziyi kopyalayıp ayrı `setState` (1 IPC + 1 React render)
  tetikliyordu; mod paketi yüklenirken `latest.log` 455 KB'ı aşınca pencere
  yanıt vermez hâle geliyordu. Satırlar artık **200 ms'lik tamponda** birikip
  **tek** `setState` ile yazılıyor (`queueConsoleLine` / `flushConsoleBuffer`);
  tampon üst sınırı `MAX_CONSOLE_LINES * 4`, çıkış olayında anında boşaltılır,
  yeni oturum / "Konsolu temizle" / dinleyici ayırma tamponu sıfırlar.
  *(Ölçüm: oyun açıkken UI yanıt süresi 0.4–1.1 sn.)*

### Değişenler
- **README / ADIMLAR.md:** Microsoft girişi için uçtan uca kurulum adımları
  (Azure App registration → kişisel hesaplar → *Allow public client flows* →
  kimliği Ayarlar'a yapıştır) ve **ADIM 5.5** başlığı eklendi.
- `client_id` gizli bilgi sayılmaz (yalnızca giriş ekranını gösterir) — düz ayar
  dosyasında tutulur; erişim/yenileme token'ları yine yalnızca **OS keyring**'de.

## [0.1.3] — 2026-12-27

### Eklenenler
- **Kalıcı ayarlar (`settings.json`)** — `app_data_dir/settings.json` artık
  uygulama geneli varsayılanları saklıyor: `memoryMb` (yeni profiller için
  bellek), `language` (tr/en), `downloadConcurrency` (paralel indirme) ve
  `lastPage` (açılışta dönülecek sayfa). Yeni komutlar: **`settings_get`** ve
  **`settings_update`**.
  - Atomik yazım (benzersiz `<uuid>.tmp` → `rename`), bozuk dosyada içerik
    `settings.json.bak` olarak saklanır ve varsayılanlarla devam edilir
  - `SETTINGS_LOCK` (`tokio::sync::Mutex`) sayesinde eşzamanlı güncellemeler
    birbirinin alanlarını ezmez; frontend'de 300 ms debounce + yama birleştirme
  - Değerler güvenli aralığa kırpılır (`memoryMb 1024-32768`,
    `downloadConcurrency 1-16`)
- **Ayarlar sayfasında "Paralel indirme" kartı (1-16).** Kurulum ve `.mrpack`
  indirme kuyrukları sabit 8 yerine bu ayarı kullanır.
- **Yeni profiller global ayarı miras alır:** `instances_create` artık
  `minMemoryMb` kabul eder; `memoryMb` gönderilmezse `settings.json`
  değeri kullanılır, başlangıç belleği maksimumun yarısı olur.
- **CI akışı (`.github/workflows/ci.yml`)** — her branch push'u, her PR ve
  `workflow_dispatch`: `cargo fmt --all -- --check` → `cargo check` →
  `cargo test --lib` → `npm run build` kalite kapıları + rapor amaçlı
  `cargo audit` / `npm audit --audit-level=high`. `release.yml`'e de biçim
  denetimi eklendi.
- **Dependabot (`.github/dependabot.yml`)** — haftalık cargo (`/src-tauri`),
  npm (`/`) ve github-actions PR'ları; npm'de araç zinciri ve
  `@types/*`/`@tauri-apps/*` grupları.
- **`scripts/bump-version.ps1`** — tek komutla sürüm çıkarma: 5 dosyada sürüm
  hizalama, `CHANGELOG.md` taslağı, `npm run build` + `cargo check` +
  `cargo test --lib` doğrulaması, Conventional Commit + annotated tag + push.
  `-DryRun`, `-SkipVerify`, `-NoPush`, `-Notes` bayrakları; doğrulama hatasında
  değişiklikler otomatik geri alınır.
- **`ADIMLAR.md`** — 14 adımlık yol haritası dosyası (öncelik, kabul kriteri,
  kanıtlar).
- **`LICENSE`** — GNU GPL v3.0 tam metni; `package.json` ve `Cargo.toml`
  içinde `GPL-3.0-or-later`.
- **12 yeni birim testi** (toplam 116): ayar JSON gidiş-dönüşü, eksik alanların
  varsayılanla tamamlanması, değer kırpma, bozuk dosya davranışı ve eşzamanlı
  güncellemede alan kaybı olmadığının doğrulanması.

### Düzeltmeler
- **Bozuk `settings.json` üretimi (E2E'de yakalandı):** art arda gelen
  `settings_update` çağrıları aynı `.tmp` dosyasına yazıp `rename` edince dosya
  sonunda çöp baytlar kalıyordu → geçici dosya adı artık benzersiz (uuid).
- **Ayar kaybı (lost update):** oku-değiştir-yaz adımı kilitli değildi; son
  yazan diğer alanların değişikliğini eziyordu → `SETTINGS_LOCK` + tek
  `update_settings_file()` yolu.
- **`bump-version` doğrulama komutları yanlış dizinde:** `cargo check` ve
  `cargo test --lib` repo kökünde koşup "could not find Cargo.toml" ile
  başarısız oluyordu → `src-tauri` içinde çalışıyor.
- **`bump-version` git uyarısıyla kesiliyordu:** Windows PowerShell'de git'in
  stderr'e yazdığı "LF will be replaced by CRLF" uyarısı betiği sonlandırıyordu
  → git çağrıları `Invoke-Git` sarmalayıcısında (hata kararı yalnız çıkış kodu).
- **`CHANGELOG.md` satır sonu karışıklığı:** yeni bölüm ve link referansı artık
  dosyanın kendi satır sonunu kullanıyor (CRLF).
- **Dependabot commit başlıkları:** `chore(deps)(deps): …` çift kapsamı
  `chore(deps): …` biçimine çevrildi.

### Değişenler
- **Repo public** (updater `latest.json` ve kurulum dosyaları anonim erişilebilir);
  yerel git kimlikleri yalnızca `kerem425` hesabını içeriyor.
- **README:** "CI / Release", "Sürüm çıkarma" (bayrak tablosu) ve
  "Kalıcı ayarlar (`settings.json`)" bölümleri eklendi; Tauri komut sözleşmesi
  `settings_get` / `settings_update` ve `instances_create.minMemoryMb` ile güncellendi.
- **Ayarlar sayfası:** bellek kartına "Yeni oluşturulan profiller bu değerle
  başlar." notu; 6 yeni i18n anahtarı (tr + en).

## [0.1.2] — 2026-12-27

### Düzeltmeler
- **Otomatik güncelleme (updater) imza uyumu:** v0.1.0 / v0.1.1 uygulamalarına
  gömülen `pubkey` (key id `D1B51A2A…`) ile CI'da kullanılan imza anahtarı
  (`E6061F99…`) farklı anahtar çiftlerine aitti → "The signature was created
  with a different key than the one provided" hatası. CI imza anahtarı
  uygulamadaki `pubkey` ile eşleşecek şekilde hizalandı; **v0.1.0 ve v0.1.1
  kurulumları artık yeni sürümü doğrulayıp güncelleyebiliyor**.
- **Repo public:** `latest.json` ve kurulum dosyaları anonim erişilebilir
  (updater endpoint HTTP 200) — `Ayarlar → Güncelleme kontrol et` uçtan uca çalışır.

## [0.1.1] — 2026-12-22

### Düzeltmeler
- **NeoForge / Forge kurulumu:** Resmî yükleyici, `minecraft` kökünde
  `launcher_profiles.json` (resmî launcher'ın oluşturduğu dosya) beklediği için
  `--installClient` *"There is no minecraft launcher profile in ..., you need
  to run the launcher first!"* hatasıyla sonlanıyordu. Yükleyici başlatılmadan
  önce artık:
  - `launcher_profiles.json` yoksa resmî launcher yapısıyla uyumlu minimal
    `launcher_profiles.json` yazılır (mevcut dosya ve Microsoft Store varyantı
    `launcher_profiles_microsoft_store.json` **ezilmez**),
  - `versions/<mc>/<mc>.json` eksikse önbellekteki ham `version.json`'dan yazılır,
  - `versions/` ve `libraries/` dizinleri garanti edilir.
- **Vanilla kurulum:** `versions/<id>/<id>.json` artık standart Mojang düzeni
  olarak yazılır (ham `version.json` kopyası).
- **Profil adı çakışması:** Başarısız bir yükleyici kurulumundan kalan aynı
  adlı **vanilla** profil, aynı adla tekrar denendiğinde yeniden kullanılır
  (*"Bu adda bir profil zaten var"* hatası çıkmaz) ve yükleyici başarılı olunca
  NeoForge/Forge profiline dönüşür.

## [0.1.0] — 2026-12-19

İlk yayın.

### Öne çıkanlar
- Tauri v2 + Rust (tokio) + React 19 + TypeScript + Vite + Tailwind v4 + Zustand + Lucide.
- Mojang sürüm manifesti ve `version.json` (SHA1 doğrulamalı, önbellekli).
- Paralel kurulum motoru (8 eşzamanlı, yeniden deneme, iptal) + asset ağacı + düz (flat) natives çıkarma.
- Java tespiti + Adoptium'dan otomatik JRE indirme/çıkarma (SHA-256).
- Oyun başlatma: canlı konsol (`launch://output`), çıkış analizi + Türkçe çökme teşhisi (`launch://exit`), otomatik natives onarımı.
- Mod yükleyicileri: Fabric, Quilt (meta API) · Forge, NeoForge (resmî installer `java -jar`).
- Modrinth: arama, proje/sürüm, BFS bağımlılık çözümleme, `mods/` kurulumu, kurulu mod yönetimi, `.mrpack` içe aktarma.
- Hesap: çevrimdışı giriş (Mojang uyumlu UUID) + Microsoft cihaz kodu akışı (XBL → XSTS → MC), OS keyring'de token saklama, otomatik token yenileme.
- Cilt önizleme (sürükle-döndür), TR/EN i18n (273 anahtar), Tauri updater, GitHub Actions release iş akışı.
- 104 birim testi + canlı doğrulama testleri; gerçek WebView2 E2E testi.

[0.1.13]: https://github.com/kerem425/mineforge-launcher/releases/tag/v0.1.13
[0.1.12]: https://github.com/kerem425/mineforge-launcher/releases/tag/v0.1.12
[0.1.11]: https://github.com/kerem425/mineforge-launcher/releases/tag/v0.1.11
[0.1.10]: https://github.com/kerem425/mineforge-launcher/releases/tag/v0.1.10
[0.1.9]: https://github.com/kerem425/mineforge-launcher/releases/tag/v0.1.9
[0.1.8]: https://github.com/kerem425/mineforge-launcher/releases/tag/v0.1.8
[0.1.7]: https://github.com/kerem425/mineforge-launcher/releases/tag/v0.1.7
[0.1.6]: https://github.com/kerem425/mineforge-launcher/releases/tag/v0.1.6
[0.1.5]: https://github.com/kerem425/mineforge-launcher/releases/tag/v0.1.5
[0.1.4]: https://github.com/kerem425/mineforge-launcher/releases/tag/v0.1.4
[0.1.3]: https://github.com/kerem425/mineforge-launcher/releases/tag/v0.1.3
[0.1.2]: https://github.com/kerem425/mineforge-launcher/releases/tag/v0.1.2
[0.1.1]: https://github.com/kerem425/mineforge-launcher/releases/tag/v0.1.1
[0.1.0]: https://github.com/kerem425/mineforge-launcher/releases/tag/v0.1.0
