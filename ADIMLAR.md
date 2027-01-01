# 🪜 MineForge Launcher — Sıradaki Adımlar

> **Son güncelleme:** 2026-12-26 · **Yayındaki sürüm:** `v0.1.1`
> Bu dosya, `.clinerules` kurallarına uygun olarak **sırayla** yapılacak
> adımların tek kaynağıdır. Bir adım bitince kutusu işaretlenir, commit atılır
> ve sıradakine geçilir.

---

## 📌 Nasıl Kullanılır?

1. Adımlar **bu sırayla** yapılır; bir adım tamamen bitmeden sonrakine geçilmez
   (istisna: dış bağımlılık bekleyen adımlar işaretlenir, atlanır).
2. Her adımda uyulacak kural: `.clinerules` → `cargo fmt --all -- --check`,
   `cargo check`, `cargo test --lib`, `npm run build`; Conventional Commits +
   **Türkçe** commit mesajı; remote varsa `git push`; 4 başlıklı Türkçe rapor.
3. Yeni bir fikir çıkarsa `## 💡 Fikir Havuzu` altına eklenir, sırası
   gelince yukarı taşınır.
4. Adım tamamlanınca `[ ]` → `[x]` yapılır, alttaki "Durum" satırı güncellenir.

---

## 🧭 Mevcut Durum (başlangıç noktası)

| Başlık | Değer |
|---|---|
| Sürüm | `0.1.2` (5 dosyada hizalı; `v0.1.0`, `v0.1.1`, `v0.1.2` tag'leri uzakta) |
| Branch | `main` ⟷ `origin/main` eşit, çalışma ağacı temiz |
| Repo | `github.com/kerem425/mineforge-launcher` (**public**, lisans `GPL-3.0`) |
| Release | `v0.1.2` yayında: NSIS `.exe` (2,78 MB) + MSI (3,82 MB) + `.sig`'ler + `latest.json` |
| CI | `.github/workflows/release.yml` — tag'de `cargo test --lib`, `cargo check`, `npm run build`, NSIS+MSI, taslak release |
| Test | `cargo test --lib` → 104 passed / 0 failed (7 canlı test ignore) |
| Kod | Rust ~11,5k satır (29 dosya) · TS/TSX ~5,8k satır (22 dosya) |
| Sözleşme | 36 Tauri komutu · 9 event · 273 i18n anahtarı × TR/EN |

### Bilinen açıklar (bu dosyanın çıkış nedeni)

1. ~~**Updater çalışmıyor:** repo private → 404~~ → ✅ **çözüldü** (repo public +
   imza anahtarı hizalandı; v0.1.0 → v0.1.2 güncellemesi doğrulandı).
2. ~~**Yerel git'te iki hesap kayıtlı:** `Nedz-z` + `kerem425`~~ → ✅ **çözüldü**
   (`git-credential-manager github logout Nedz-z`; yalnızca `kerem425`).
3. **Sürüm bump'ı elle:** 5 dosya + CHANGELOG + tag elle yapılıyor (ADIM 3).
4. **Kod imzalama yok:** SmartScreen "bilinmeyen yayıncı" uyarısı (ADIM 13).
5. **CI'da `cargo fmt --check` yok** (ADIM 4).
6. **`settings.json` yok:** Ayarlar'daki global RAM yalnızca bellekte (ADIM 5).
7. **Sidebar'da `Launcher v0.1.0` sabit yazıyor** (sürüm 0.1.2'ye rağmen — ADIM 6).
8. **Rust'tan gelen dinamik mesajlar Türkçe sabit** (ADIM 8).
9. ~~**`LICENSE` dosyası yok**~~ → ✅ **çözüldü** (GPL-3.0 eklendi).
10. **Mod güncelleme kontrolü yok** (ADIM 7).
11. **`crash-reports/*.txt` okunmuyor**, GameConsole sanallaştırma yok (ADIM 12).
12. **E2E betikleri repoda değil** (ADIM 9).

---

## 🗂 Adım Dizini

| # | Adım | Öncelik | Durum |
|---:|---|---|---|
| 1 | Repo görünürlüğü + updater'ın gerçekten çalışması | **P0** | ✅ |
| 2 | `LICENSE` (GPL-3.0) + README lisans bölümü | **P0** | ✅ |
| 3 | Yerel git kimlik temizliği + `bump-version` scripti | P1 | ⬜ |
| 4 | CI sertleştirme: `cargo fmt --check`, `cargo audit` | P1 | ⬜ |
| 5 | `settings.json` kalıcılığı (global RAM/dil/pencere) | P1 | ⬜ |
| 6 | Sidebar sürümünü dinamik yap (`getVersion()`) | P1 | ⬜ |
| 7 | Mod güncelleme kontrolü (Modrinth hash lookup) | P1 | ⬜ |
| 8 | Rust mesajlarının i18n'i (yapısal mesaj + UI'da `t()`) | P2 | ⬜ |
| 9 | E2E betiklerini repoya al + CI smoke | P2 | ⬜ |
| 10 | Modpack arama (Modrinth `project_type:modpack`) + `.mrpack` dışa aktarma | P2 | ⬜ |
| 11 | Çoklu hesap desteği | P2 | ⬜ |
| 12 | UX rötuşları: toast, crash-reports, sanallaştırma, tray, tema | P3 | ⬜ |
| 13 | Kod imzalama sertifikası (dış bağımlılık: sertifika) | P3 | ⬜ |
| 14 | CHANGELOG otomasyonu (git-cliff) + release gövdesi | P3 | ⬜ |

---

## ADIM 1 — Repo görünürlüğü ve updater'ın gerçekten çalışması  ·  [x] P0

**Hedef:** `Ayarlar → Güncelleme kontrol et` düğmesinin uç kullanıcıda
çalışması: `v0.1.0` kurulu bir makinede **v0.1.2**'yi görüp indirebilmek.

**Sorun:** Repo `private` → `https://github.com/kerem425/mineforge-launcher/releases/latest/download/latest.json`
anonim istekte **404** dönüyor. Tauri updater'ın `endpoints`'i bu adresi
kullanıyor (`src-tauri/tauri.conf.json`).

**Görevler:**
- [x] Repoyu **public** yap (GitHub API `PATCH /repos/... {private:false}` →
      `visibility=public`, GitHub lisansı `GPL-3.0` algıladı).
- [x] Geçmişte sır taraması (`ghp_`, `github_pat_`, `AKIA…`, private key,
      `.env`) → bulgu yok.
- [x] Doğrula: anonim `latest.json` → **HTTP 200**, `"version": "0.1.2"`;
      NSIS `.exe` HEAD → **200** (2,9 MB).
- [x] **Ek hata bulundu ve düzeltildi:** v0.1.0/v0.1.1 uygulamalarına gömülü
      `pubkey` (key id `D1B51A2A…`) ile CI imza anahtarı (`E6061F99…`) farklı
      anahtar çiftleriydi → `The signature was created with a different key
      than the one provided`. GitHub Secret `TAURI_SIGNING_PRIVATE_KEY`,
      pubkey ile eşleşen anahtara döndürüldü (`mineforge.key.bak`), lokal
      `~/.tauri/mineforge.key` de aynı anahtara çevrildi; `v0.1.2` bu anahtarla
      imzalandı.
- [x] Eski **v0.1.0** kurulumunda *Ayarlar → Güncelleme kontrol et* → "Yeni
      sürüm mevcut: v0.1.2" → **Kur** → indirme/`updater://progress`/imza
      doğrulama → uygulamanın yeniden başlaması. *(doğrulandı: registry
      `DisplayVersion 0.1.2`, uygulama yeniden başladı, CDP açık)*
- [x] `CHANGELOG.md` / `README.md`'de indirme bağlantılarının anonim çalıştığını
      teyit et (WebClient ile oturumsuz `latest.json` + NSIS exe 200).

**Kabul kriteri:** Anonim (oturumsuz) bir makinede `latest.json` 200 dönüyor
**ve** v0.1.0 → v0.1.2 güncellemesi uygulama içinden tamamlanıyor.

**Riskler:** Repo public olunca tüm geçmiş görünür — sır/token taraması yapılmalı
(`git log -p | Select-String -Pattern "token|secret|password"` benzeri kontrol).
`TAURI_SIGNING_PRIVATE_KEY` repoda **değil** (sadece GitHub Secret'ta) → güvenli.

---

## ADIM 2 — `LICENSE` (GPL-3.0) ve README lisans bölümü  ·  [x] P0

**Hedef:** Public repo için yasal netlik. Şu an `LICENSE` dosyası **yok**
(README'de yalnızca "Lisans" başlığı var ve **GPL-3.0** diyor).

**Görevler:**
- [x] Kökte `LICENSE` dosyası — **GNU GPL v3.0** tam metni
      (`https://www.gnu.org/licenses/gpl-3.0.txt`, 35.149 bayt,
      SHA-256: `3972DC9744F6499F…`).
- [x] `README.md → ## 📄 Lisans` bölümü GPL-3.0 + `LICENSE` bağlantısıyla yazıldı.
- [x] `package.json` içine `"license": "GPL-3.0-or-later"`.
- [x] `src-tauri/Cargo.toml` içine `license = "GPL-3.0-or-later"`.
- [x] README klasör ağacına `LICENSE` satırı eklendi.

**Kabul kriteri:** GitHub repo sayfasında lisans "GPL-3.0" olarak görünüyor;
README lisans bölümü `LICENSE` ile çelişmiyor.

---

## ADIM 3 — Yerel git kimlik temizliği + `bump-version` scripti  ·  [x] P1

**Hedef:** (a) Push'ta hesap karışıklığı olmasın, (b) sürüm çıkışı tek komut
olsun.

**Görevler:**
- [x] `git-credential-manager github logout Nedz-z` (yetkisiz hesabı kaldır;
      `kerem425` kalsın). Doğrula: `git-credential-manager github list` →
      yalnızca `kerem425`. ✅ *(list → yalnızca `kerem425`)*
- [x] `scripts/bump-version.ps1`:
      - girdi: `0.1.2` (veya `patch|minor|major`)
      - `package.json`, `package-lock.json` (2 yer), `src-tauri/Cargo.toml`,
        `src-tauri/Cargo.lock` (`mineforge-launcher` girdisi),
        `src-tauri/tauri.conf.json` güncellenir
      - `CHANGELOG.md` başına `## [x.y.z] — YYYY-MM-DD` taslağı ekler
      - `npm run build`, `cargo check`, `cargo test --lib` çalıştırır
      - commit (`chore(release): vX.Y.Z surum yukseltmesi`) + annotated tag
        (`vX.Y.Z`) + `git push origin main` + `git push origin vX.Y.Z`
      - `-DryRun` bayrağı: yalnızca ne değişeceğini yazar
      - *(ek)* `-SkipVerify`, `-NoPush`, `-Notes "..."` bayrakları; doğrulama
        hatasında değişiklikler `git checkout --` ile **otomatik geri alınır**
- [x] `README.md`'ye "Sürüm çıkarma" kısa bölümü (`scripts/bump-version.ps1 0.1.2`).

**Kabul kriteri:** `-DryRun` doğru 5 dosyayı listeliyor; gerçek çalıştırmada
tag push'u release workflow'unu tetikliyor.

**Bulunan 2 gerçek hata (düzeltildi):**
1. **Script `git add` adımında kesiliyordu** — Windows PowerShell 5.1'de
   `$ErrorActionPreference = "Stop"` iken git'in stderr'e yazdığı zararsız
   uyarı (`LF will be replaced by CRLF`) ölümcül hata sayılıyordu. Tüm git
   çağrıları `Invoke-Git` sarmalayıcısına alındı (stderr normal çıktı olarak
   basılır, hata kararı yalnızca `$LASTEXITCODE` ile verilir).
2. **CHANGELOG'da karışık satır sonu** — yeni bölüm dosyanın kendi satır sonunu
   (CRLF) kullanmıyor, link referansı `\n` ile ekleniyordu. Artık `$nl`
   dosyadan algılanıp bölüm + link satırı ona göre yazılıyor
   *(doğrulandı: CRLF=69, yalnız-LF=0)*.

**Doğrulama (gerçek çalıştırma):** `0.1.3 -NoPush -SkipVerify` ile denendi →
5 dosya + `CHANGELOG.md` güncellendi, `chore(release): v0.1.3 surum yukseltmesi`
commit'i ve `v0.1.3` annotated tag'i oluştu, `main`'deki 4 `version` alanı
(`package.json`, `Cargo.toml`, `Cargo.lock`, `tauri.conf.json`) 0.1.3 oldu.
Test sonrası `git reset --hard` + `git tag -d v0.1.3` ile geri alındı (sürüm
0.1.2'de bırakıldı, gereksiz release tetiklenmedi).

---

## ADIM 4 — CI sertleştirme: `cargo fmt --check`, `cargo audit`  ·  [x] P1

**Hedef:** Bozuk format/lisans ihlali CI'da yakalansın.

**Görevler:**
- [x] `.github/workflows/release.yml` içine `cargo fmt --all -- --check` adımı
      (`cargo check` öncesi).
- [x] (Opsiyonel) `cargo audit` + `npm audit --audit-level=high` adımları;
      bulgu çıkarsa `dependabot.yml` ile otomatik PR.
- [x] `.github/dependabot.yml` (cargo + npm + github-actions, haftalık).
- [x] README → "CI / Release" bölümünde adımları güncelle.

**Ek olarak yapılanlar:**
- **Yeni `.github/workflows/ci.yml`** (push `**` + PR + `workflow_dispatch`):
  ayrı bir CI akışı; kalite kapıları `cargo fmt --all -- --check` → `cargo check`
  → `cargo test --lib` → `npm run build`, ardından rapor amaçlı
  `cargo audit` + `npm audit --audit-level=high` (`continue-on-error: true`).
  `concurrency: ci-${{ github.ref }}` + `cancel-in-progress` aynı branch'te eski
  koşuyu iptal eder. `dtolnay/rust-toolchain@stable` üzerine `components: rustfmt`
  eklendi (fmt adımı için); `cargo-audit` binary'si `taiki-e/install-action@v2`
  ile hızlı kurulur.
- **dependabot.yml**: cargo (`/src-tauri`), npm (`/`) ve `github-actions`
  ekosistemleri; npm'de `frontend-toolchain` (react/vite/tailwindcss/typescript)
  ve `types` (`@types/*` + `@tauri-apps/*`) grupları. Başlangıçta başlıklar
  `chore(deps)(deps): …` çift kapsamlıydı → `prefix: "chore"` + `include: "scope"`
  yapılarak `chore(deps): …` biçimine getirildi (kapsamı dependabot ekliyor).

**Kabul kriteri:** Tag'siz de tetiklenebilen bir `workflow_dispatch` koşusunda
tüm adımlar yeşil; format hatası bilerek eklenip CI'ın kırmızıya döndüğü görülür.

**Canlı doğrulama (2026-12-27, GitHub Actions):**

| Run | Commit | Branch | Sonuç |
|---|---|---|---|
| `52142228228` | `78fc508` | `main` | ✅ **success** (ilk ci.yml koşusu, ~1 dk — rust-cache) |
| `52143138001` | `9e60a1f` | `main` | ✅ **success** (push `**` genişletmesi) |
| `52143345902` | `df6d703` | `ci-format-test` | ❌ **failure** — adım 7 `cargo fmt --check` düştü, adım 8+ **skipped** |

- Kırmızı test: geçici `ci-format-test` branch'ine `error.rs` içine
  `pub fn bicim_testi(a:i32,b:i32)->i32{a+b}` (bilerek bozuk biçim) commit'lendi;
  yerelde `cargo fmt --all -- --check` **EXIT=-1**, CI'da aynı adım **failure**,
  sonraki adımlar atlandı. Branch (uzak + yerel) silindi, `main` temiz kaldı.
- Dependabot eklenir eklenmez **12 PR** açtı (5 cargo, 4 npm/grup, 3 actions) ve
  her PR'da `ci.yml` koşmaya başladı → DEPENDABOT ↔ CI entegrasyonu canlı.

---

## ADIM 5 — `settings.json` kalıcılığı  ·  [x] P1

**Hedef:** Ayarlar gerçekten kalıcı olsun ve profillere uygulansın.

**Bugün (önce):** `store.memoryMb` yalnızca bellekte; `instances_create` çağrısı
`memoryMb` göndermiyor (`{ name, mcVersion }`) → yeni profiller her zaman 4096 MB
ile açılıyor, uygulama yeniden başlayınca RAM seçimi sıfırlanıyor.

**Görevler:**
- [x] `models/settings.rs`: `LauncherSettings { memory_mb, language,
      download_concurrency, last_page }` (`camelCase`, `#[serde(default)]`,
      `normalized()` clamp'leri + `SettingsPatch` yaması).
- [x] `commands/settings.rs`: `settings_get` / `settings_update` komutları;
      dosya: `app_data_dir/settings.json` (atomik yazım: `<uuid>.tmp` + rename).
      Eksik/bozuk dosya → varsayılanlar (4096 MB, `tr`, 8 eşzamanlı); bozuk
      içerik `settings.json.bak` olarak saklanır.
- [x] `lib.rs`'e iki komutu kaydet.
- [x] `store` bootstrap: ayarları yükle (`loadSettings`); `setMemoryMb` →
      `settings_update` + iyimser güncelleme; `setLanguage`,
      `setDownloadConcurrency`, `setActivePage` de kalıcı yazılıyor.
- [x] `createInstance`: `args: { name, mcVersion, memoryMb, minMemoryMb }`
      (`CreateInstanceArgs`'a `min_memory_mb` eklendi; `memoryMb` verilmezse
      Rust tarafı ayar dosyasından okur).
- [x] `HomePage` "RAM" kartı global ayarı, profil kartları kendi `memoryMb`'sini
      göstermeye devam ediyor.
- [x] Testler: dosya gidiş-dönüş, bozuk JSON → varsayılan, `memory_mb` clamp,
      eşzamanlı güncelleme (alan kaybı yok) — 6 model + 6 dosya testi.

**Kabul kriteri:** Ayarlar'dan 6144 MB seçip uygulamayı yeniden başlatınca
değer korunuyor; bu ayardan sonra oluşturulan yeni profilin `memoryMb` değeri
6144 oluyor.

**Ek: `downloadConcurrency` gerçekten kullanılıyor.** `installer.rs` içindeki
`MAX_CONCURRENT_DOWNLOADS` sabiti artık varsayılan; `run_queue` ve
`run_mrpack_queue` eşzamanlılık sayısını `settings.json`'dan (`download_concurrency`)
okuyor (dosya okunamazsa 8). Ayarlar sayfasına **Paralel indirme** slider'ı
(1-16) eklendi; bellek kartına "Yeni oluşturulan profiller bu değerle başlar." notu.

**E2E'de yakalanan 2 GERÇEK hata (düzeltildi):**

1. **Bozuk `settings.json` üretiliyordu.** Üç `settings_update` çağrısı art arda
   (page + memory + concurrency) aynı anda çalışınca hepsi aynı `.tmp` dosyasına
   yazıp `rename` ediyordu → dosya sonunda `}s"` gibi çöp baytlar kaldı.
   Fix: geçici dosya adı benzersiz (`settings.json.<uuid>.tmp`).
2. **Alan kaybı (lost update).** Oku-değiştir-yaz adımı kilitli değildi: son
   yazan diğer alanların değişikliğini eziyordu (memoryMb 6144 yazıldı ama
   `downloadConcurrency: 4` / `lastPage: "mods"` kayboldu).
   Fix: `static SETTINGS_LOCK: tokio::sync::Mutex<()>` + `update_settings_file()`;
   ayrıca frontend'de `queueSettingsPatch` (300 ms debounce + yama birleştirme)
   ile slider sürüklemede onlarca dosya yazımı engellendi.

**Canlı doğrulama (`npm run tauri:dev` + CDP, gerçek uygulama):**

| Senaryo | Sonuç |
|---|---|
| Temiz başlangıç (dosya yok) | `memoryMb 4096, tr, 8, home` yüklendi, **dosya oluşturulmadı** |
| Bozuk dosyayla açılış | `settings.json.bak` yazıldı, varsayılanlar yüklendi, uygulama açıldı |
| 7 eşzamanlı `settings_update` | Dosya geçerli JSON, **4 alanın tamamı korundu**, `.tmp` artığı yok |
| Store: `setMemoryMb(8192)` + `setDownloadConcurrency(6)` + `setActivePage("settings")` | Tek yazımda birleşti (`memoryMb 8192, concurrency 6, lastPage settings, language en` korundu) |
| Uygulamayı yeniden başlatma | `memoryMb 8192, language en, concurrency 6, activePage settings` ✔ **kabul kriteri** |
| Yeni profil (`ayar-testi`, 1.21.4) | `memoryMb 8192`, `minMemoryMb 4096` (maks'ın yarısı) ✔ |
| Ayarlar UI | "Paralel indirme" kartı + "8 eşzamanlı" + bellek notu render edildi |

Test sonrası: geçici profil silindi, ayarlar varsayılana (`4096 / tr / 8 / home`)
döndürüldü.

---

## ADIM 5.5 — Orijinal (Microsoft) hesap girişi  ·  [x] P1

**Hedef:** "Microsoft ile Giriş Yap" akışının gerçekten çalışması — kullanıcı
kod ayrı bir terminalden ortam değişkeni ayarlamak zorunda kalmadan.

**Sorun:** `commands/auth.rs` içindeki `microsoft_client_id()` yalnızca
`MINEFORGE_MS_CLIENT_ID` ortam değişkenine bakıyordu; tanımlı değilse
`DEFAULT_MS_CLIENT_ID` ("0000…") yer tutucusu yüzünden giriş
*"Azure uygulama kimliği (client_id) tanımlı değil"* hatasıyla duruyordu.
Yani uç kullanıcı için orijinal hesap girişi **kapalıydı**.

**Görevler:**
- [x] `models/settings.rs`: `LauncherSettings.microsoft_client_id`
      (`microsoftClientId`, varsayılan boş) + `SettingsPatch.microsoft_client_id`;
      `normalized()` değeri kırpar.
- [x] `commands/auth.rs`: `resolve_client_id(env, settings)` — öncelik
      **ortam değişkeni → `settings.json`**; ikisi de boş/yer tutucuysa Türkçe
      hata ("Ayarlar → Microsoft hesabı bölümünden … girin").
      `microsoft_client_id(app)` async; `auth_microsoft_start` `AppHandle` aldı.
- [x] Frontend: `LauncherSettings.microsoftClientId` tipi, store'da
      `microsoftClientId` + `setMicrosoftClientId` (debounce'lı kalıcı yazım),
      Ayarlar sayfasında **"Microsoft hesabı"** kartı (girdi + Kaydet +
      Yapılandırıldı/Yapılandırılmadı rozeti + 3 maddelik açıklama).
- [x] i18n: 9 yeni anahtar (tr + en).
- [x] Testler: `istemci_kimligi_cozuluyor` (öncelik sırası, kırpma, yer tutucu
      reddi), `microsoft_client_id_kirpilir_ve_yamayla_guncellenir`.

**Kullanım (uç kullanıcı):**

1. https://portal.azure.com → *Microsoft Entra ID → App registrations → New registration*
2. Desteklenen hesap türü: **kişisel Microsoft hesapları** (consumers)
3. *Authentication → Allow public client flows* = **Yes** (cihaz kodu akışı)
4. Uygulama (istemci) kimliğini kopyala
5. MineForge → **Ayarlar → Microsoft hesabı** → yapıştır → **Kaydet**
6. **Kütüphane → Microsoft ile Giriş Yap** → kod + microsoft.com/link

Token'lar yine OS keyring'de saklanır; `client_id` gizli bilgi değildir
(yalnızca giriş ekranını gösterir), bu yüzden düz ayar dosyasında tutulabilir.

---

## ADIM 6 — Sidebar sürümünü dinamik yap  ·  [x] P1

**Hedef:** `Launcher v0.1.0` sabit yazısı sürümle birlikte görünsün.

**Bugün (önce):** `src/components/Sidebar.tsx` → `Launcher v0.1.0` (sürüm 0.1.4'e rağmen).

**Görevler:**
- [x] `@tauri-apps/api/app` → `getVersion()` ile gerçek sürüm; tarayıcı yedeği
      için Vite `define: { __APP_VERSION__ }` (`package.json`'dan okunur).
- [x] Store'a `appVersion` (bootstrap'ta bir kez: `loadAppVersion()`).
- [x] `HomePage` yol haritası kartında da aynı değer (`home.about.version`).

**Kabul kriteri:** Sidebar `Launcher v0.1.x` gösteriyor; `tauri.conf.json`
sürümü değişince ekran da değişiyor (kod dokunmadan).

**Uygulama detayı:**
- `vite.config.ts`: `define: { __APP_VERSION__: JSON.stringify(package.json.version) }`
  → tarayıcı önizlemesi ve ilk boyama için derleme zamanı sabiti
  (`src/vite-env.d.ts`'te `declare const __APP_VERSION__: string`).
- `store`: `appVersion: __APP_VERSION__` başlangıç değeri +
  `loadAppVersion()` → Tauri içinde `getVersion()` (asıl kaynak
  `tauri.conf.json`) ile güncellenir; hata olursa sabit kalır.
- `bootstrap()` sırası: `loadSettings()` → **`loadAppVersion()`** → dinleyiciler…
- i18n: `sidebar.version` (`"Launcher v{version}"`) ve
  `home.about.version` (`"MineForge v{version} · GPL-3.0 lisansı"` / EN) —
  toplam 289 anahtar, tr/en dengeli.

**Canlı doğrulama (tauri:dev + CDP):**

| Kontrol | Sonuç |
|---|---|
| Tauri içinde `appVersion` | **0.1.4** (`getVersion()`), Sidebar `Launcher v0.1.4` |
| Eski sabit metin | `Launcher v0.1.0` **yok** |
| HomePage Hakkında satırı | `MineForge v0.1.4 · GPL-3.0 lisansı` (TR) / `… GPL-3.0 licensed` (EN) |
| **Kabul kriteri:** yalnızca `tauri.conf.json` sürümü `0.9.9` yapıldı (package.json 0.1.4 kaldı) | Sidebar **`Launcher v0.9.9`**, Hakkında `MineForge v0.9.9` → sürüm gerçekten dinamik; sonra `0.1.4`'e dönüldü |
| Tarayıcı (Tauri dışı, `__TAURI_INTERNALS__` yok) | Sidebar `Launcher v0.1.4` (`__APP_VERSION__` yedeği), konsol hatası **0** |
| `npm run build` | ✅ 379.6 kB (`@tauri-apps/api/app` ayrı 0.24 kB chunk) |

---

## ADIM 7 — Mod güncelleme kontrolü  ·  [x] P1

**Hedef:** Kurulu modlar için "güncelleme var" tespiti ve tek tık güncelleme.

**Görevler:**
- [x] `commands/modrinth.rs` → `mods_check_updates(instance_id)`:
      - `mods/` altındaki `.jar` / `.jar.disabled` dosyalarının **SHA1**'i (8 eşzamanlı,
        `downloader::hash_file_sha1` — artık `pub(crate)`)
      - `POST /v2/version_files` (`{ hashes, algorithm: "sha1" }`, 50'lik parçalar) →
        `sha1 → sürüm` haritası; bulunmayan özetler **sessizce** `unknown` sayılır
      - proje başına `GET /v2/project/{id}/version` + MC sürümü/yükleyici filtresi
        (`Compatibility`) → `latest_compatible_version` (yayın tarihine göre en yeni)
      - dönüş: `ModUpdateReport { checked, unknown, updates: ModUpdateInfo[], warnings }`;
        `ModUpdateInfo { fileName, modName, projectId, projectTitle, currentVersion,
        currentVersionId, latestVersion, latestVersionId, latestFileName, hasUpdate }`
      - **429 hız sınırı:** `fetch_versions_with_retry` 1.5 sn bekleyip bir kez daha
        dener (375+ modlu paketlerde Modrinth'in 300 istek/dk sınırına yaklaşılıyor)
      - başlıklar yalnızca güncellemesi olan projeler için çekilir (birkaç istek)
- [x] Güncelleme `modrinth_install_mod` + `mods_delete_mod` ile yapılır (frontend
      `updateMod`): yeni sürüm kurulur, `installed` listesinde eski ad yoksa eski
      dosya silinir, mod listesi yenilenir.
- [x] Frontend: `InstalledModsPanel` → **"Güncellemeleri kontrol et"** düğmesi,
      özet satırı (`N mod kontrol edildi` · `N mod Modrinth'te bulunamadı` ·
      `Tüm modlar güncel` / `N güncelleme bulundu`), satır başına **"Güncelleme var"
      rozeti + sürüm geçişi** ve **Güncelle** butonu, üstte **Hepsini güncelle**.
- [x] i18n: 9 yeni anahtar (tr + en) — `im.checkUpdates`, `im.checkingUpdates`,
      `im.updateAvailable`, `im.update`, `im.updateAll`, `im.upToDate`,
      `im.updatesFound`, `im.checkedSummary`, `im.unknownSummary`.
- [x] Testler (2 yeni, toplam **121**): `version_files_yaniti_hash_haritasina_cevrilir`,
      `uyumlu_en_yeni_surum_seciliyor`.

**Kabul kriteri:** Eski sürüm Sodium kurulu profilde "güncelleme var" görünüyor;
**Güncelle** → yeni jar iner, eski silinir, liste yenilenir.

**Canlı doğrulama (`tauri:dev` + CDP, gerçek uygulama):**

| Adım | Sonuç |
|---|---|
| `1.20.1` + fabric 0.20.1 profili (`sodium-test`) | kuruldu, `instances` içinde `fabric:0.20.1` |
| Eski Sodium `mc1.20.1-0.5.0` (`hiO9bwqc`) kur | `sodium-fabric-mc1.20.1-0.5.0.jar` |
| `checkModUpdates` | `checked: 1, unknown: 0`; update: `0.5.0 → mc1.20.1-0.5.13-fabric`, `projectTitle: "Sodium"` |
| UI: Modlar → profil seç → **Kurulu Modlar** → **Güncellemeleri kontrol et** | "1 mod kontrol edildi", **"Güncelleme var" rozeti**, `mc1.20.1-0.5.0 → mc1.20.1-0.5.13-fabric`, **Güncelle** butonu (1) |
| UI'da **Güncelle**'ye tıkla | mod listesi `sodium-fabric-0.5.13+mc1.20.1.jar`, `updates: 0`, rozet kayboldu, **"Tüm modlar güncel"** |
| Disk (`instances/<id>/mods`) | yalnız yeni jar (949 KB); eski `0.5.0` silinmiş |

Test sonrası: `sodium-test` profili silindi (kalan: `Homestead`).

**Not:** Modrinth API'si hash ile arama için `POST /v2/version_files` (çoklu) da
destekler — tek istekte 50+ dosya sorgulanabilir (uygulandı).

---

## ADIM 8 — Rust mesajlarının i18n'i  ·  [x] P2

**Hedef:** EN arayüzde Türkçe satır kalmasın.

**Bugün (önce):** `InstallProgress.message`, `LoaderInstallProgress.message`,
`MrpackProgress.message`, `ModInstallProgress.message`, `JavaInstallProgress.message`,
`UpdaterProgress.message` ve `CrashAnalysis.title/detail/suggestions` Rust'ta
**Türkçe sabit** üretiliyordu.

**Yaklaşım:** Rust `message` alanını **kaldırmadan** yanına `messageKey` (i18n
anahtarı) ekler; `CrashAnalysis`'a `code` eklenir. Arayüz önce anahtarı çevirir,
anahtar boş/bilinmiyorsa (dinamik hata metinleri) Türkçe `message`'a düşer.

- [x] Tüm ilerleme struct'larına `message_key: String`:
      `InstallProgress` (`install.stage.<stage>` — `snapshot()`'ta aşamadan
      türetilir), `LoaderInstallProgress` (`loader.stage.<stage>`; `fail()`
      anahtarsız → yedek metin), `JavaInstallProgress` (`java.stage.*` —
      resolving/downloading/downloaded/verifying/extracting/cached/finished/
      alreadyInstalled), `MrpackProgress` (`mrpack.stage.<stage>` — anahtarlar
      zaten vardı), `ModInstallProgress` (`mods.progress.preparing|cached|
      downloaded|finished`), `UpdaterProgress` (`updater.stage.downloading|
      installing|finished`)
- [x] `CrashAnalysis.code` (10 kod): `oom`, `sigkill`, `java_version`,
      `class_not_found`, `mod_conflict`, `opengl`, `access_violation`,
      `stack_overflow`, `normal`, `unknown` — `analyze_exit`'in her dalında
      ayarlandı; `CrashAnalysis::ok()` → `normal`
- [x] Yeni `src/i18n/progress.ts`: `installProgressText`, `loaderProgressText`
      ({loader} adı: Fabric/Quilt/Forge/NeoForge), `javaProgressText` ({major}),
      `mrpackProgressText`, `modProgressText` ({n}, {size}, {file}),
      `updaterProgressText` ({percent}, {version})
- [x] Yeni `src/i18n/crash.ts`: `crashText(language, analysis, context)` —
      10 kod için TR/EN başlık + açıklama + öneriler; `unknown` özel işlenir
      (çıkış kodu / sinyal / 15 sn altı "başlangıç hatası" ipucu), tanınmayan
      kodda Rust metnine düşer
- [x] i18n: 26 yeni anahtar (tr + en) — `install.stage.*` (6), `loader.stage.*` (5),
      `java.stage.*` (9), `mods.progress.*` (4), `updater.stage.*` (3);
      toplam **324 / 324 dengeli**
- [x] Bileşenler: `LoaderProgressCard`, `VersionPickerModal` (install + loader),
      `MrpackImportModal`, `ModsPage` (mod kurulumu), `SettingsPage` (java +
      updater), `GameConsole` (çökme kartı + normal kapanış satırı)
- [x] `AppError` metinleri **Türkçe kalır** (kural gereği); `loader::fail` ve
      `mods.progress` hata mesajları anahtarsız → yedek metin yolu
- [x] Testler: tüm çökme testlerine `assert_eq!(analysis.code, "...")` eklendi

**Kabul kriteri:** Arayüz EN iken kurulum + çökme + loader ilerlemesinde Türkçe
karakterli/kelimeli satır yok (kullanıcı adları/Minecraft logları hariç).

**Canlı doğrulama (`tauri:dev` + CDP):**

| Kontrol | Sonuç |
|---|---|
| `installProgressText("en", stage=libraries)` | `Downloading libraries...` (TR: `Kütüphaneler indiriliyor...`) |
| `loaderProgressText("en", loader=fabric)` | `Downloading Fabric libraries...` (TR, quilt: `Quilt kütüphaneleri indiriliyor...`) |
| `javaProgressText("en", finished, major=21)` | `Java 21 is ready` |
| `modProgressText("en", preparing, n=3)` | `Downloading 3 mod files (1.2 MB)...` · `Downloaded: sodium.jar` |
| `mrpackProgressText("en", overrides)` | `Copying overrides` |
| `messageKey` boş / bilinmeyen | Rust `message`'a düşer (`Dinamik hata`, `Yedek metin`) |
| `crashText("en", code=oom)` | `Out of memory (OutOfMemoryError)` + 3 EN öneri |
| `crashText("en", code=unknown, exit 1, 5 sn)` | `The game closed unexpectedly` / `The process exited with code 1.` / 3 öneri (kısa çıkış ipucu dahil) |
| `crashText("tr", code=unknown, signal 9, 60 sn)` | `Süreç sinyal 9 ile sonlandı.` (ipucu yok) |
| Gerçek UI (EN, `loaderProgress` + `lastLaunchExit` store'a yazıldı) | `Downloading Fabric libraries...`, `Out of memory (OutOfMemoryError)`, EN açıklama + öneri; **TR sızıntı: yok** |
| `npm run build` | ✅ 391 kB · i18n 324/324 |
| `cargo test --lib` · `cargo fmt --check` | ✅ **121 passed** · FMT_OK |

**Bilinen sınır (sonraki adım):** `ModUpdateReport.warnings` ve
`MrpackImportResult.warnings` hâlâ Rust'ta Türkçe üretilen **uyarı metinleri**
(ilerleme/analiz değil); istenirse `warningKey + params` yapısına taşınabilir.

---

## ADIM 9 — E2E betiklerini repoya al + CI smoke  ·  [x] P2

**Hedef:** Bu oturumda kullanılan gerçek pencere testleri kalıcı olsun.

**Görevler:**
- [x] `scripts/e2e/cdp.mjs` — minimal CDP istemcisi: `info` · `eval <dosya.js>` ·
      `shot <png>` · `mouse x1,y1,x2,y2`; port `MINEFORGE_CDP_PORT`
      (varsayılan 9222).
- [x] `scripts/e2e/smoke.ps1`: exe'yi `--remote-debugging-port` ile açar,
      CDP hazır olana kadar bekler, senaryoları koşar, **çıkış kodu** üretir
      (`-ExePath`, `-Port`, `-StartupTimeoutSeconds`). Sonda uygulamayı
      `taskkill /T /F` ile kapatır.
- [x] `scripts/e2e/scenarios/`: `01-home.js` (gövde metni > 200 + sidebar),
      `02-language.js` (TR↔EN + `localStorage` + `<html lang>`),
      `03-version-modal.js` (modal + manifest listesi, `ul > li`),
      `04-skin-login.js` + `04-skin-check.js` (çevrimdışı giriş, `SkinPreview`
      sürükleme → `rotateY` açısı değişir), `05-updater.js` (güncelleme kontrolü
      uygulamayı çökertmez).
- [x] `.github/workflows/smoke.yml` — `workflow_dispatch`; `npm run build` →
      `cargo build --release --features tauri/custom-protocol` (arayüz gömülü) →
      `smoke.ps1 -ExePath ...`.
- [x] `README.md` → "E2E test (gerçek pencere)" bölümü.

**Kabul kriteri:** `smoke.ps1` yerelde yeşil; Actions'ta manuel tetiklemede
yeşil.

**Canlı doğrulama (yerel, `npm run dev` + debug exe):**

```
MineForge E2E smoke
  [PASS] Ana sayfa render
  [PASS] Dil TR<->EN + localStorage
  [PASS] Surum ekle modali + manifest
  [PASS] Cilt surukleme (aci degisti)
  [PASS] Guncelleme kontrolu (uygulama ayakta)
Sonuc: 5 gecti, 0 basarisiz
```

**CI'yı kıran 2 kök neden (bulundu ve düzeltildi):**

| Belirti | Kök neden | Düzeltme |
|---|---|---|
| Uygulama CDP portunu hiç açmıyordu (`uygulama CDP portunu acmadi`) | **wry**, WebView2 argümanlarını (`additional_browser_args`) her zaman kendisi set ediyor → `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` ortam değişkeni **yok sayılıyor** (tauri 2.13 / wry 0.58) | Pencere `tauri.conf.json`'da `"create": false`; `lib.rs` → `create_main_window()` pencereyi `WebviewWindowBuilder::from_config` ile kurar ve **yalnızca** `MINEFORGE_CDP_PORT` geçerli bir port ise `--remote-debugging-port=<port>` ekler (wry varsayılanları `--disable-features=…` de elle eklenir). Port `parse_cdp_port` ile sayısal doğrulanır → **2 birim test** |
| Pencere bağlanıyordu ama boştu (`textLength: 189`), sayfa URL'i `http://localhost:1420/` | `cargo build --release` **`tauri/custom-protocol`** feature'ını içermiyor → `generate_context!()` devUrl'i seçiyor (`dev = cfg!(not(feature = "custom-protocol"))`, tauri-macros/context.rs) | `smoke.yml` + README + `smoke.ps1` dokümanı: `cargo build --release --features tauri/custom-protocol` (`tauri build` bunu CLI olarak zaten ekliyor → release workflow'u etkilenmiyor) |
| CI'da ilk senaryo `cdp.mjs:38`'de düştü (`new WebSocket(...)`) | Workflow'lar **Node 20** kuruyordu; global `WebSocket` Node 22+'da varsayılan, Node 20'de **yok** (yerelde Node 24 olduğu için görünmüyordu) | Üç workflow `node-version: 22` (Vite 8 zaten ≥20.19/22.12 istiyor) + `cdp.mjs` başında net Türkçe ön kontrol (`typeof WebSocket === "undefined"` → sürüm uyarısı) |

**Doğrulama (yerel, **release** exe: `npm run build` + `cargo build --release --features tauri/custom-protocol`):**

```
MineForge E2E smoke
  exe  : src-tauri\target\release\mineforge-launcher.exe
  port : 9222
  [PASS] Ana sayfa render
  [PASS] Dil TR<->EN + localStorage
  [PASS] Surum ekle modali + manifest
  [PASS] Cilt surukleme (aci degisti)
  [PASS] Guncelleme kontrolu (uygulama ayakta)
Sonuc: 5 gecti, 0 basarisiz
```

`cargo fmt --all -- --check` ✔ · `cargo check --all-targets` ✔ (0 uyarı) ·
`cargo test --lib` → **131 passed / 0 failed** · `npm run build` ✔

**CI (GitHub Actions, `smoke.yml` — `workflow_dispatch`, run 52823686907):**
`completed/success` · 5 senaryo `[PASS]` · *Sonuc: 5 gecti, 0 basarisiz* ·
Rust release derlemesi `--features tauri/custom-protocol` ile 6m 29s.

---

## ADIM 10 — Modpack arama + `.mrpack` dışa aktarma  ·  [x] P2

**Hedef:** Modrinth'in modpack ekosistemine giriş.

**Görevler:**
- [x] `modrinth_search_mods` → yeni `project_type` parametresi (varsayılan
      `mod`; `modpack` / `resourcepack` / `shader` / `datapack` da geçerli).
      Facet `search_project_type_facet` ile üretilir; bilinmeyen tür → Türkçe hata.
- [x] **`installer_install_modpack_version(projectId, versionId?)`** — Modrinth
      sürümünden `.mrpack`'i indirip içe aktarır: sürüm (verilmezse en yeni) →
      birincil dosya (SHA1) → `<app_cache_dir>/modpacks/` → `installer_import_mrpack`
      (profil oluştur + dosyalar + overrides).
- [x] **`installer_export_mrpack(instanceId, outPath)`** →
      `MrpackExportResult { path, files, overrides, unknownMods, totalBytes }`:
      - `mods/` jar'larının SHA1'i → `POST /v2/version_files` → tanınanlar
        `modrinth.index.json` `files[]` içine (`path`, `hashes.sha1/sha512`,
        `env`, `downloads`, `fileSize`)
      - tanınmayan jar'lar `overrides/mods/` altına
      - `config/`, `resourcepacks/`, `shaderpacks/`, `options.txt` → `overrides/`
      - `dependencies`: `minecraft` + `fabric-loader`/`quilt-loader`/`forge`/`neoforge`
      - zip `zip` crate (deflate) ile `spawn_blocking` içinde yazılır
- [x] Frontend: ModsPage'de **Modlar / Mod paketleri** alt sekmesi (arama
      `projectType` ile), modpack detayında **"Profili oluştur ve kur"** +
      `mrpack://progress` yüzdesi + sonuç satırı; `InstalledModsPanel`'de
      **".mrpack olarak dışa aktar"** (kaydetme diyaloğu) + sonuç satırı.
- [x] i18n: 14 yeni anahtar (tr + en) → **341 / 341 dengeli**
- [x] Testler: `mrpack_arsivi_index_ve_overrides_ile_yaziliyor`,
      `arsiv_yeniden_ice_aktarilabilir` (yazılan `.mrpack` içe aktarma
      ayrıştırıcısıyla geri okunuyor) → toplam **125 test**

**Kabul kriteri:** Bir modpack aramadan profil oluşturulabiliyor; mevcut profil
`.mrpack` olarak dışa aktarılıp başka yerde içe aktarılabiliyor.

**Canlı doğrulama (`npm run dev` + debug exe + CDP):**

| Kontrol | Sonuç |
|---|---|
| `modrinth_search_mods(projectType: "modpack")` | `OptiMized`, `Optimized`, `Fabulously Optimized` |
| `modrinth_search_mods(projectType: "mod")` | `Sodium`, `Sodium Extra` |
| `installer_install_modpack_version` (olmayan proje) | `Modrinth projesi bulunamadı: …` (komut kayıtlı, doğrulama çalışıyor) |
| `installer_export_mrpack` (1 modlu test profili) | `files: 1, overrides: 0, unknownMods: 0` |
| Arşiv içeriği | `modrinth.index.json` geçerli: `formatVersion 1`, `game minecraft`, `versionId 1.20.1`, `files[0].path = mods/sodium-fabric-0.5.13+mc1.20.1.jar`, Modrinth `downloads` + `sha1`/`sha512` + `fileSize`, `dependencies.minecraft` |

Test profili ve geçici `.mrpack` silindi.

---

## ADIM 11 — Çoklu hesap desteği  ·  [x] P2

**Hedef:** Birden fazla Microsoft/çevrimdışı hesap arasında hızlı geçiş.

**Görevler:**
- [x] `accounts.json` (`{ activeId, accounts[] }`) + `account.json` **göçü**:
      ilk okumada eski tek hesap dosyası yeni listeye taşınır ve silinir.
- [x] Keyring anahtarı hesap başına: **`microsoft-tokens-<account.id>`**;
      eski `microsoft-tokens` girdisi göç sırasında taşınıp silinir.
      Geri dönüş dosyası da hesap başına: `tokens.fallback.<id>.json`.
- [x] `auth_list_accounts`, **`auth_switch_account`**, `auth_remove_account`;
      `auth_logout` artık **etkin hesabı** kaldırır ve yeni etkin hesabı döner.
- [x] `Account` dedupe: aynı Minecraft UUID'si ile yeniden giriş yeni kayıt
      açmaz (`id`/`createdAt` korunur); aynı adlı çevrimdışı hesap yeniden
      kullanılır.
- [x] Arayüz: Kütüphane → Oturum panelinde **Hesaplar (N)** listesi
      (etkin rozeti, **Kullan** ile geçiş, 🗑 ile kaldırma) + **"Hesap ekle"**
      için Microsoft girişi aynı panelde.
- [x] Testler: `upsert` / `active` (yoksa ilk hesap) / `remove` (etkinlik devri)
      + `AccountStore` JSON camelCase gidiş-dönüşü → toplam **129 test**

**Kabul kriteri:** İki hesapla giriş yapılıyor; geçiş yapıldığında "Oyna" seçili
hesapla başlatıyor.

**Canlı doğrulama (`npm run dev` + debug exe + CDP):**

| Adım | Sonuç |
|---|---|
| Eski `account.json` (N3DZZ, offline) ile açılış | **Göç**: `accounts.json` oluştu (`activeId` = eski hesap), `account.json` silindi |
| `loginOffline("IkinciHesap")` | liste `[N3DZZ, IkinciHesap]`, etkin = IkinciHesap |
| `switchAccount(N3DZZ)` | etkin = N3DZZ (liste aynı) |
| `removeAccount(IkinciHesap)` | liste `[N3DZZ]`, etkin N3DZZ (hata yok) |
| UI (Kütüphane → Oturum) | "HESAPLAR (1)" bölümü + *Etkin* rozeti + ekleme ipucu görünüyor |

Test verisi temizlendi (N3DZZ etkin hesap olarak kaldı).

---

## ADIM 12 — UX rötuşları  ·  [x] P3 · 6/7 tamam

- [x] **Toast bildirimleri** (`components/Toast.tsx` + store kuyruğu):
      `toasts` kuyruğu + `pushToast`/`dismissToast` (aynı anahtar tekilleşir, en
      fazla 4 toast; 4,5 sn / hata 8 sn). Metin **i18n anahtarı** olarak tutulur →
      `ToastHost` `useT()` ile çevirir. Bağlı aksiyonlar: installVersion,
      installMod, toggleMod, deleteMod, importMrpack, installModpackVersion,
      exportMrpack, switchAccount, removeAccount, refreshMicrosoftAccount,
      installJavaRuntime.
- [x] **`crash-reports/*.txt` okuma**: `instances_read_crash_report(instanceId)`
      (en yeni rapor → ilk 20 satır + toplam satır sayısı; `None` = hata değil).
      `launch://exit` → `crashAnalysis.isCrash` ise otomatik yüklenir; çökme
      kartında dosya adı, "Raporu aç" (`crash-reports` klasörü — `INSTANCE_SUB_DIRS`'e
      eklendi) ve `<details>` önizleme. Saf `build_crash_report` + 3 birim test.
- [x] **GameConsole sanallaştırma**: her log satırına `content-visibility: auto` +
      `contain-intrinsic-size: auto 1.35em` (bağımlılık eklenmedi).
- [x] **Sistem tepsisi (tray)** — kullanıcı onayıyla: `tauri` → `tray-icon`
      feature'ı; `src-tauri/src/tray.rs` (`TrayIconBuilder`, menü: "MineForge'u Aç"
      / "Çıkış" — dile göre TR/EN, sol tık pencereyi öne getirir). Ayar:
      `settings.json` → **`trayEnabled`** (varsayılan `true`); Ayarlar → **Sistem
      tepsisi** switch'i (`role="switch"`). Açıkken `CloseRequested` →
      `api.prevent_close()` + `window.hide()` (uygulama tepside kalır), kapalıyken
      `X` uygulamayı kapatır. `AppState::tray_enabled` (AtomicBool) kapatma
      olayında senkron okunur; `settings_update` sonrası `tray::apply` anında
      uygular (dil değişince menü etiketleri yenilenir). 1 yeni birim test.
- [ ] **Tema seçimi** (koyu / sistem) — ⏳ **ayrı adım öneriliyor**: uygulama
      tamamen koyu sabit sınıflarla yazılı (`bg-slate-900` vb.); açık tema tüm
      bileşenlerde renk refactor'ü ister (bkz. "ADIM 12b" notu).
- [x] **Sürükle-bırak `.mrpack`**: `getCurrentWebview().onDragDropEvent` →
      `enter/leave/drop`; tam ekran `DropOverlay`; `drop` → ilk `.mrpack` yolu ile
      modal açılıp `inspectMrpack` (modal state store'a taşındı:
      `isMrpackModalOpen`). Diğer dosyalar için i18n toast uyarısı.
- [x] **Pencere boyutu/konumu hatırlama**: `settings.json` → `window`
      (`WindowState { width, height, x, y, maximized }`, mantıksal piksel).
      `create_main_window` kayıtlı durumla açar (`visible(false)` → uygula →
      `show()`), `on_window_event`: Resized/Moved → 800 ms debounce,
      CloseRequested → anında kayıt (`save_window_state`, `SETTINGS_LOCK` altında).
      `WindowState::normalized` sınırlar + 2 birim test.

**Doğrulama:** `cargo fmt --all -- --check` ✔ · `cargo check --all-targets` ✔
(0 uyarı) · `cargo test --lib` → **136 passed / 0 failed** · `npm run build` ✔ ·
i18n TR/EN parite **208/208** ✔

**ADIM 12b (öneri) — Açık tema:** tüm `slate/forge` sabit renklerini CSS
değişkenlerine taşıyıp `[data-theme="light"]` paleti eklemek (ayrı adım, büyük
refactor). Şimdilik "koyu" tek destekli temadır.

---

## ADIM 13 — Kod imzalama sertifikası  ·  [~] P3 · altyapı hazır, sertifika dış bağımlılık

**Hedef:** SmartScreen "bilinmeyen yayıncı" uyarısını kaldırmak.

**Görevler:**
- [ ] Sertifika edin (EV kod imzalama veya OV; yıllık ücretli, kimlik doğrulaması
      gerekir — **dış bağımlılık**, kullanıcı yapar). *→ Sertifika alınca 3 adım
      için bkz. README → "Kod imzalama (Authenticode — opsiyonel)".*
- [x] `tauri.conf.json → bundle.windows`: `digestAlgorithm: "sha256"`,
      `timestampUrl: "http://timestamp.digicert.com"` (parmak izi **yazılmaz**;
      CI'dan `--config` ile gelir → config'te sabit sertifika olmadan da çalışır).
- [x] CI: `WINDOWS_CERT_PFX` (base64 .pfx) / `WINDOWS_CERT_PASSWORD` secret'ları;
      `release.yml` → **"Kod imzalama sertifikası (opsiyonel)"** adımı: `.pfx`'i
      `Cert:\CurrentUser\My`'ye aktarır, parmak izini `signing-config.json` +
      `--config` ile `tauri build`'e geçirir. Secret yoksa adım boş geçer,
      paketler **imzasız** üretilir (akış kırılmaz).
- [ ] Doğrula: kurulum `.exe` özelliklerinde "Dijital İmzalar" sekmesi
      (`Get-AuthenticodeSignature … → Status: Valid`) — sertifika alınınca.

---

## ADIM 14 — CHANGELOG otomasyonu + release gövdesi  ·  [x] P3

**Not (git-cliff yerine bağımlılıksız çözüm):** `.clinerules` gereği yeni araç
eklenmedi; üretim PowerShell betikleriyle yapılıyor.

**Görevler:**
- [x] `scripts/bump-version.ps1`: `git log <sonTag>..HEAD` üzerinden Conventional
      Commits → `### Eklenenler` (`feat`), `### Düzeltmeler` (`fix`),
      `### Değişenler` (`perf`/`refactor`/`style`/`build`), `### Diğer`
      (`docs`/`chore`/`test`/`ci`). `chore(release)` ve merge'ler atlanır; başlık
      `- **kapsam:** konu` biçiminde. Commit bulunamazsa eski boş taslak kalır.
- [x] `scripts/release-notes.ps1` (yeni): `CHANGELOG.md`'den `## [x.y.z]`
      bölümünü sürüm gövdesine çevirir (başlık `## MineForge vX.Y.Z` + "İndirme"
      bölümü + CHANGELOG bağlantısı). Sürüm semver değilse/başlık yoksa genel
      gövde (workflow_dispatch güvenli).
- [x] `.github/workflows/release.yml`: **"Sürüm notları (CHANGELOG.md)"** adımı
      betiği koşar, sonucu `GITHUB_OUTPUT`'a heredoc ile yazar →
      `tauri-action` `releaseBody: ${{ steps.notes.outputs.body }}` (elle yazılan
      sabit gövde kaldırıldı).

**Doğrulama:** `v0.1.8` taslağı `scripts/release-notes.ps1 0.1.8` çıktısıyla
yayımlandı; `bump-version.ps1 patch -DryRun` commit yokken boş taslağa,
commit varsa üretilen notlara düşüyor.

---

## ADIM 15 — Güvenlik sıkılaştırması (v0.1.10)  ·  [x] P1

**Hedef:** Teknik denetim raporundaki güvenlik/bütünlük bulgularını kapatmak
(`fix/security-hardening` dalı).

- [x] **Kullanılmayan genel indirme komutları kaldırıldı** (`lib.rs`,
      `downloader.rs`): `downloader_download_file` / `downloader_verify_sha1`
      JS'te hiç çağrılmıyordu ve URL + hedef yolu serbest kabul ediyordu
      (WebView'e rastgele dosya yazma/okuma yüzeyi). Artık indirmeler yalnızca
      Rust içinden `download_file_verified*` ile yapılır; `Sha1Check`
      modeli/tipi kaldırıldı.
- [x] **`.part` temizliği** (`downloader.rs`): RAII `PartFile` guard'ı — hata /
      iptal / erken dönüşte `Drop` yarım dosyayı siler; başarılı `rename`
      sonrası `keep()` çağrılır.
- [x] **Token dosyası ACL'i** (`auth.rs`): Windows'ta `icacls /inheritance:r
      /grant:r "<kullanici>:(F)"` (Unix'te `0600`). Keyring'e yazılamayınca
      stderr'e uyarı düşer; **token içeriği loglanmaz**.
- [x] **`mask_command`** (`launcher.rs`): `--accessToken=...`,
      `--clientToken=...` ve `--session=...` birleşik biçimler de maskelenir.
- [x] **Zip-bomb koruması** (`installer.rs`): `MAX_EXTRACTED_BYTES = 512 MiB`;
      natives çıkarma + `.mrpack` overrides kopyalama **gerçek kopyalanan baytı**
      sayar (başlıktaki boyut sahte olabilir).
- [x] **Forge/NeoForge yükleyicisi** (`loader.rs`): `wait_child_guarded` —
      15 dk zaman aşımı + `AtomicBool` iptal (aynı `task_id`
      `installer_cancel_install` ile iptal edilebilir); `CancelCleanup` kaydı
      hata yollarında da temizler.
- [x] **CI/sürüm hattı**: `release.yml` → `workflow_dispatch` için zorunlu
      `tag` girdisi + "Sürüm etiketi denetimi" (`vX.Y.Z`); `bump-version.ps1`
      doğrulamasına `cargo fmt --all -- --check` eklendi.

**Testler:** 11 yeni birim testi → toplam **148** (`cargo test --lib`).
`downloader.rs`'in ilk testleri (`PartFile` drop/keep, SHA1 yardımcıları);
`auth.rs` ACL testi (Windows'ta `icacls` çıktısı), `launcher.rs` maskeleme
testleri, `installer.rs` boyut sınırı testi, `loader.rs` zaman aşımı / iptal /
dilim-kurtarma testleri.

---

## ADIM 16 — Arayüz yenileme (violet cam kabuk)  ·  [x] P2

**Hedef:** Referans tasarımdaki (`ui.jpg`) koyu-mor / cam panel diline geçmek;
işlevsellik ve E2E seçicileri korunur.

- [x] **Tema tokenları** (`index.css`): yeni `brand-*` (violet) paleti +
      `mf-shell` (yüzen cam kabuk), `mf-panel`, `mf-hero` (mor ışıma + ızgara
      dokusu), `mf-thumb`, `mf-rail-active`, `animate-glow-pulse`. Body arka
      planı mor/indigo radyal ışımalara çevrildi (yeşil `forge-*` yalnız CTA).
- [x] **Kabuk** (`App.tsx`): pencere içinde `p-3` boşluklu yüzen cam panel;
      sol ray + üst bar + kaydırılan içerik.
- [x] **Slim gezinme rayı** (`components/Sidebar.tsx`): 104px ikon rayı, aktif
      öğede mor ışık çubuğu (`mf-rail-active`), Ayarlar alta sabit, hesap
      baş harfleri + çıkış. **Etiketler görünür kalır** (`aside nav button`
      metni E2E senaryoları için korunur).
- [x] **Yeni üst bar** (`components/TopBar.tsx`): sayfa kırıntısı, durum
      pill'leri (profil / Java / hesap), güncelleme varsa "Güncelleme var"
      rozeti, sürüm çipi; `data-tauri-drag-region` sürükleme alanı.
- [x] **HomePage yeniden düzenlendi:** hero kartı (en son oynanan/çalışan
      profil, `OYNA <sürüm>` yeşil CTA + ayarlar yuvarlak düğmesi, istatistik
      çipleri), sağda cilt önizleme + hesap kartı ("Profili Yönet" mor düğme),
      4'lü **Hızlı işlemler** kartı, kütüphane + oturum/hesap/hesap listesi.
      Tekrarlanan "Sürüm ekle" düğmeleri kaldırıldı (hızlı işlem kartı).
- [x] **Diğer sayfalar:** ModsPage/SettingsPage kicker rengi `brand-300`,
      InstanceCard hover vurguları mor.
- [x] **i18n:** 16 yeni anahtar (TR/EN parite **222/222**): `topbar.*`,
      `home.hero.*`, `home.quick.*`, `home.account.manage`.

**Doğrulama:** `npm run build` ✔ (css 53.23 kB / js 435.67 kB) · i18n parite
222/222 ✔ · Playwright ile Kütüphane / Modlar / Ayarlar ekran görüntüleri
alındı (ray etiketi taşması ve 3x "Sürüm ekle" tekrarı bu turda düzeltildi).

### ADIM 16b — Arayüz rötuşları (`feat/ui-polish`, v0.1.12'ye)

- [x] **`HeroArt` (`components/HeroArt.tsx`)**: hero kartı için **satır içi SVG**
      izometrik küpler (Mojang görseli yok, harici istek yok → CSP değişmedi).
      `lg:block` + soldan maskeli (`mask-image`) → metinle çakışmaz; 2 iterasyonla
      boyut/opaklık ayarlandı (115% → 82%, 90% → 70%).
- [x] **Violet yüzey tokenları**: `surface-900/800/700` → `#0a0715 / #120d24 /
      #1a1430` (modallar `bg-surface-800` kullanıyor → yeni paletle uyumlu).
- [x] **Odak halkaları** mor: `focus:border-forge-500/60` + `focus:ring-forge-500/20`
      → `brand-500` (6 dosya: VersionPicker/MrpackImport/InstanceSettings/
      OfflineLogin/ModsPage/SettingsPage).
- [x] **E2E `06-tray-switch.js`**: Ayarlar → Sistem tepsisi anahtarı
      (`button[role=switch]`) tıklanır, `aria-checked` değişimi doğrulanır ve
      anahtar eski durumuna geri alınır. `smoke.ps1` → **6 senaryo**.

### ADIM 17 — Sadeleştirme & tasarım birleştirme (`feat/ui-simplify`, v0.1.13'e)

- [x] **Ana menü → Yol haritası kartı silindi** (faz listesi + `home.about.version`
      satırı). `home.roadmap*` ve `home.about.version` i18n anahtarları kaldırıldı.
- [x] **"Sürümler" bloğu hero (Oyna) bloğunun içine taşındı.** Yeni
      `components/InstanceStrip.tsx`: yatay kaydırılabilir kart şeridi; kart tıklanınca
      sürüm seçilir (`heroInstance` önceliği: seçili → çalışan → başlatılan → en son
      oynanan → ilk profil), kartın altındaki düğmeler **Oyna / Klasör / Ayarlar / Sil**
      işlevlerinin tümünü korur. `InstanceCard.tsx` silindi.
- [x] **Orijinal (Microsoft) hesapla ilgili her şey kaldırıldı:**
  `MicrosoftLoginCard.tsx`, Ayarlar → "Microsoft hesabı" (Azure client ID) kartı,
  TopBar'daki Microsoft pill'i, Kütüphane'deki "Oturumu yenile" düğmesi + token/keyring
  satırları; Rust'ta cihaz kodu akışı (`auth_microsoft_*`), XBL→XSTS→Minecraft zinciri,
  keyring token deposu ve `keyring` bağımlılığı; `AccountType` / `TokenStorage` /
  `microsoft_client_id` alanları; `ms.*`, `settings.ms.*`, `home.session.token*`,
  `toast.sessionRefreshed`, `sidebar.microsoft` i18n anahtarları.
- [x] **Modlar + Ayarlar sayfaları ana menü tasarım diline uyduruldu:** `mf-hero`
      başlık kartı (kicker + başlık + sağda pill), `mf-panel` kartlar, `mf-thumb` ikon
      kutucukları, mor `brand-*` vurgular, `rounded-[14px]` iç kutular.
- [x] **Eski hesap kayıtları:** `accounts.json` içinde kalan `accountType: "microsoft"`
      satırları okunurken atlanır (çevrimdışı hesaplar ve göç korunur).
- [x] **Doğrulama:** `cargo fmt --all -- --check` ✔ · `cargo check` ✔ ·
      `cargo test --lib` **132 passed / 7 ignored** ✔ · `npm run build` ✔
      (css 54.08 kB / js 421.96 kB) · Playwright ile Kütüphane / Modlar / Ayarlar
      ekran görüntüleri alındı.

---

## 📝 Yapılan Adımların Günlüğü

| Tarih | Adım | Commit | Not |
|---|---|---|---|
| 2026-12-26 | `ADIMLAR.md` oluşturuldu | `docs(roadmap): siradaki adimlar dosyasi eklendi` | v0.1.1 sonrası yol haritası |
| 2026-12-26 | **ADIM 2 — LICENSE (GPL-3.0)** | `docs(license): GPL-3.0 lisans dosyasi ve lisans alanlari eklendi` | LICENSE + README + package.json + Cargo.toml |
| 2026-12-27 | **ADIM 1 — repo public + updater** | `chore(release): v0.1.2 surum yukseltmesi` | Repo public, CI imza anahtarı pubkey ile hizalandı, v0.1.0 → v0.1.2 güncellemesi doğrulandı |
| 2027-01-01 | **ADIM 17 — sadeleştirme & tasarım birleştirme** | `refactor(ui): yol haritasi kaldirildi, surumler hero'ya tasindi, orijinal hesap akisi silindi` | Yol haritası kartı kaldırıldı · `InstanceStrip` ile sürümler hero içinde · Microsoft/OAuth + keyring tamamen silindi · Modlar & Ayarlar yeni tasarıma uyduruldu |
| 2027-01-01 | **v0.1.13 yayını** | `chore(release): v0.1.13 surum yukseltmesi` | Tag push → **Release (Windows) ✔** (run 53109486298) · taslak sürüm GitHub API ile yayımlandı · paketler: NSIS `.exe`, MSI, `.sig` ×2, `latest.json` · updater endpoint **0.1.13** döndürüyor |

---

## 💡 Fikir Havuzu (sırası gelince yukarı taşınır)

- **Mod filtreleri:** ModsPage'te yükleyici / MC sürümü çipleriyle daraltma
  (sunucu tarafında `loaders`+`game_versions` filtreli istek).
- **Mod sürümü sabitleme (pin):** bir profilde mod sürümlerini kilitle, geri al.
- **Profil dışa/içe aktarma:** `.mineforge-profile.zip` (instances.json satırı +
  `mods/`, `config/`, `options.txt`).
- **Kayıt (saves) yedeği:** zip + geri yükleme, ekran görüntüleri galerisi.
- **Sunucu listesi + hızlı bağlan:** `--quickPlayMultiplayer` (LaunchPlan zaten
  argümanı taşıyor) — mini sunucu listesi UI'ı.
- **Tamir et (Verify & repair):** eksik/bozuk kütüphane, asset, natives
  dosyalarını yeniden indir; `natives_ready` altyapısı hazır.
- **İndirme devamlılık (Range):** yarıda kalan indirmeleri sürdür; eşzamanlılık
  ayarı (settings.json).
- **Java yönetimi ekranı:** kurulu JRE'ler + "yönetilen JRE'yi sil".
- **Yönetilen JRE güncellemesi:** Adoptium "latest" değişince bildirim.
- **Bağımlılık grafiği:** mod çakışması / eksik zorunlu bağımlılık uyarıları.
- **Resource pack / shader pack yönetimi** (Modrinth kategori + kurulum).
- **Toplu güncelleme + ana sayfada "güncelleme var" rozeti.**
- **Tanılama paketi:** son loglar + `instances.json` + java listesi zip'i.
- **JVM bayrakları:** kullanıcı seçimli ek JVM argümanları (profil ayarları).
- **Tema (açık/koyu) + aksan rengi.**
- **Linux / macOS build matrisi** (kod platform-agnostik).
- **i18n dil ekleme:** DE/ES (sözlük yapısı hazır).
- **Otomatik başlatma (Windows startup) opsiyonu.**

---

## ⚠️ Uyulacak Notlar

- **ADIM 1–2 birlikte yapılmalı:** repo public yapılmadan önce `LICENSE`
  eklenmiş olmalı (GPL-3.0 — README'deki beyan).
- **Yeni bağımlılık kuralı:** `.clinerules` gereği yeni crate/npm paketi
  eklemeden önce **kullanıcıya sorulur** (ör. tray, sanallaştırma).
- **Sırlar:** `TAURI_SIGNING_PRIVATE_KEY` yalnızca GitHub Secret ve yerel
  `~/.tauri/mineforge.key`'te; repoya asla girmez.
- **İmza anahtarı (2026-12-27 itibarıyla):** `~/.tauri/mineforge.key`
  (parolasız, key id `D1B51A2A…`) ↔ GitHub Secret `TAURI_SIGNING_PRIVATE_KEY`
  **aynı**. `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` secret'ı **yok** (anahtar
  parolasız; varsa "Wrong password for that key" hatası). `mineforge.key.new`
  dosyası kullanılmıyor (eski, hizalanmamış anahtar).
- **Tag → sürüm:** `v*` tag push'u release workflow'unu tetikler ve **taslak**
  release oluşturur; yayımlamak elle (API/UI) yapılır.
- **Her adım sonunda:** `cargo fmt --all -- --check`, `cargo check`,
  `cargo test --lib`, `npm run build` → Conventional Commit (Türkçe) → `git push`.



