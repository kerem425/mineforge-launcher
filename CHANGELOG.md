# Değişiklik Kaydı (CHANGELOG)

Bu proje [Semantic Versioning](https://semver.org/lang/tr/) ve
[Conventional Commits](https://www.conventionalcommits.org/tr/) kullanır.
Sürümler `vX.Y.Z` biçiminde tag'lenir; GitHub Actions bu tag'de Windows
NSIS/MSI paketlerini üretir.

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

[0.1.2]: https://github.com/kerem425/mineforge-launcher/releases/tag/v0.1.2
[0.1.1]: https://github.com/kerem425/mineforge-launcher/releases/tag/v0.1.1
[0.1.0]: https://github.com/kerem425/mineforge-launcher/releases/tag/v0.1.0
