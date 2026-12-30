/**
 * MineForge — hafif TR/EN çoklu dil altyapısı.
 *
 * Bağımlılık yoktur: düz sözlük + `useT()` hook'u. Dil tercihi
 * `useLauncherStore.language` içinde tutulur ve `localStorage` ile kalıcıdır
 * (varsayılan: `tr`).
 *
 * Kullanım:
 *   const t = useT();
 *   t("nav.home")
 *   t("console.running", { name: "Fabric 1.21.4", count: 12 })
 */
import { useCallback } from "react";
import { useLauncherStore } from "@/store/useLauncherStore";
import type { Language } from "@/types";

export type TranslationParams = Record<string, string | number>;
type Dict = Record<string, string>;

const tr: Dict = {
  /* -------------------------------- Ortak -------------------------------- */
  "common.close": "Kapat",
  "common.cancel": "Vazgeç",
  "common.refresh": "Yenile",
  "common.loading": "Yükleniyor...",
  "common.minecraft": "Minecraft",
  "common.noProfile": "Henüz profil yok — önce Kütüphane sayfasından bir sürüm kurun.",

  /* ------------------------------- Sidebar ------------------------------- */
  "nav.home": "Kütüphane",
  "nav.mods": "Modlar",
  "nav.settings": "Ayarlar",
  "sidebar.version": "Launcher v{version}",
  "sidebar.offline": "Çevrimdışı",
  "sidebar.microsoft": "Microsoft",
  "sidebar.logout": "Çıkış yap",
  "sidebar.notLoggedIn": "Giriş yapılmadı.",
  "sidebar.loginHint": "Kütüphane sayfasından Microsoft veya çevrimdışı giriş yapabilirsiniz.",

  /* -------------------------------- HomePage ----------------------------- */
  "home.welcome": "Tekrar hoş geldin, {name}",
  "home.library": "Kütüphane",
  "home.subtitle":
    "Sürümleri ve mod paketlerini yönet, Java çalışma zamanlarını otomatik doğrula ve tek tıkla oyuna gir. Tüm ağır işler Rust tarafında asenkron çalışır; arayüz akıcı kalır.",
  "home.stat.instances": "Instance",
  "home.stat.instancesHint": "Kurulu sürüm profili",
  "home.stat.ram": "RAM",
  "home.stat.ramHint": "Ayrılan maksimum bellek",
  "home.stat.java": "Java",
  "home.stat.javaHint": "Tespit edilen çalışma zamanı",
  "home.stat.account": "Hesap",
  "home.stat.accountOffline": "Çevrimdışı mod",
  "home.stat.accountWaiting": "Giriş bekleniyor",
  "home.stat.accountNone": "Yok",
  "home.versions": "Sürümler",
  "home.importPack": "Mod paketi içe aktar",
  "home.importPackTitle": "Modrinth .mrpack mod paketi içe aktar",
  "home.addVersion": "Sürüm ekle",
  "home.empty.title": "Henüz sürüm yok",
  "home.empty.hint":
    "\"Sürüm ekle\" ile Mojang sürüm listesini açın; seçtiğiniz sürüm için profil oluşturulup kütüphaneler, asset'ler ve natives SHA1 doğrulanarak indirilir.",
  "home.session": "Oturum",
  "home.session.user": "Kullanıcı",
  "home.session.mode": "Mod",
  "home.session.offlineMode": "Çevrimdışı (crack)",
  "home.session.uuid": "UUID",
  "home.session.tokenStorage": "Token deposu",
  "home.session.storageKeyring": "OS Keyring",
  "home.session.storageFile": "Dosya (keyring yok)",
  "home.session.tokenExpires": "Token bitişi",
  "home.session.refresh": "Oturumu yenile",
  "home.session.refreshing": "Oturum yenileniyor...",
  "home.session.refreshTitle": "Oturum token'larını yenile",
  "home.session.keyringWarning":
    "Sistem güvenlik kasası (keyring) kullanılamadı; token'lar kısıtlı izinli bir dosyaya yazıldı. Güvenlik için işletim sisteminizin kimlik bilgisi yöneticisini etkinleştirmeniz önerilir.",
  "home.accounts.title": "Hesaplar",
  "home.accounts.active": "Etkin",
  "home.accounts.use": "Kullan",
  "home.accounts.remove": "Hesabı kaldır",
  "home.accounts.addHint":
    "Başka bir Microsoft hesabı eklemek için aşağıdaki girişi kullanın; hesap listeye eklenir ve etkin olur.",
  "home.roadmap": "Yol haritası",
  "home.roadmap.1": "Faz 1 — Sürüm yöneticisi + indirme motoru (SHA1)",
  "home.roadmap.2": "Faz 2 — Java tespiti + oyun başlatma",
  "home.roadmap.3": "Faz 3 — Modrinth entegrasyonu (mod/modpack)",
  "home.roadmap.4": "Faz 4 — Microsoft OAuth + cilt (skin) yönetimi",
  "home.roadmap.5": "Faz 5 — Otomatik güncelleme + paketleme",
  "home.about.version": "MineForge v{version} · GPL-3.0 lisansı",

  /* ------------------------------ InstanceCard --------------------------- */
  "card.neverPlayed": "Hiç oynanmadı",
  "card.unknown": "Bilinmiyor",
  "card.play": "Oyna",
  "card.launching": "Başlatılıyor...",
  "card.running": "Çalışıyor",
  "card.playTitle": "{name} profilini başlat",
  "card.openFolderTitle": "Profil klasörünü aç",
  "card.settingsTitle": "Profil ayarları (RAM, Java yolu)",
  "card.deleteTitle": "Profili ve dosyalarını sil",

  /* --------------------------- Microsoft giriş kartı --------------------- */
  "ms.title": "Microsoft ile Giriş Yap",
  "ms.subtitle": "Java Edition hesabı · resmi Xbox Live doğrulaması",
  "ms.openHint": "Tarayıcıda aşağıdaki adresi açın ve bu kodu girin:",
  "ms.copyCode": "Kodu kopyala",
  "ms.checking": "Onay kontrol ediliyor...",
  "ms.waiting": "Kod onaylanması bekleniyor...",
  "ms.cancel": "İptal",
  "ms.expires":
    "Kodun geçerlilik süresi: {minutes} dakika. Token'lar işletim sistemi güvenlik kasasında (keyring) saklanır.",
  "ms.gettingCode": "Kod alınıyor...",
  "ms.submit": "Microsoft ile Giriş Yap",
  "ms.hintBefore": "Küçük bir kod gösterilir; kodu",
  "ms.hintAfter":
    "sayfasına girerek oturum açın. Erişim/yenileme token'ları düz metin saklanmaz; Windows Credential Manager / macOS Keychain / Secret Service kullanılır.",

  /* --------------------------- Çevrimdışı giriş kartı -------------------- */
  "offline.title": "Çevrimdışı Giriş",
  "offline.subtitle": "Crack/offline mod — Microsoft hesabı gerekmez",
  "offline.username": "Kullanıcı adı",
  "offline.uuidHintBefore": "Offline UUID, Minecraft ile uyumlu olarak",
  "offline.uuidHintAfter": "MD5 kuralıyla üretilir.",
  "offline.submitting": "Giriş yapılıyor...",
  "offline.submit": "Çevrimdışı Giriş Yap",

  /* ------------------------------- Ayarlar ------------------------------- */
  "settings.kicker": "Sistem",
  "settings.title": "Ayarlar",
  "settings.subtitle": "Bellek, Java çalışma zamanı, dil ve başlatma tercihlerini yönetin.",
  "settings.language.title": "Dil",
  "settings.language.desc": "Arayüz dili — anında uygulanır ve kalıcı kaydedilir",
  "settings.language.tr": "Türkçe",
  "settings.language.en": "English",
  "settings.tray.title": "Sistem tepsisi",
  "settings.tray.desc": "Pencereyi kapattığınızda arka planda çalışmaya devam et",
  "settings.tray.on": "Açık",
  "settings.tray.off": "Kapalı",
  "settings.tray.hintOn":
    "Pencere kapatıldığında uygulama sonlanmaz, tepside kalır. Simgeye tıklayarak veya menüdeki \"MineForge'u Aç\" ile geri getirin; \"Çıkış\" uygulamayı kapatır.",
  "settings.tray.hintOff":
    "Tepsi simgesi gösterilmez ve pencereyi kapatmak (X) uygulamayı sonlandırır.",
  "settings.memory.title": "Bellek (RAM)",
  "settings.memory.desc": "Oyun JVM'ine ayrılacak maksimum bellek",
  "settings.memory.hint": "Yeni oluşturulan profiller bu değerle başlar.",
  "settings.concurrency.title": "Paralel indirme",
  "settings.concurrency.desc":
    "Aynı anda indirilecek dosya sayısı — kurulum ve mod paketi indirmelerinde kullanılır",
  "settings.concurrency.value": "{n} eşzamanlı",
  "settings.concurrency.hint":
    "Yüksek değer daha hızlı indirir; bağlantınız yavaşsa düşürün (1-16).",
  "settings.ms.title": "Microsoft hesabı",
  "settings.ms.desc": "Orijinal (Microsoft) hesapla giriş için Azure uygulama kimliği",
  "settings.ms.configured": "Yapılandırıldı",
  "settings.ms.notConfigured": "Yapılandırılmadı",
  "settings.ms.placeholder": "xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx",
  "settings.ms.save": "Kaydet",
  "settings.ms.hint1":
    "Azure portalında bir uygulama kaydedin: genel istemci (public client) + \"cihaz kodu akışı\" etkin olmalı.",
  "settings.ms.hint2":
    "Bu kimlik gizli bir bilgi değildir; yalnızca Microsoft giriş ekranını gösterir. Token'lar OS keyring'de saklanır.",
  "settings.ms.hint3":
    "Kimlik girilince Kütüphane sayfasındaki \"Microsoft ile Giriş Yap\" akışı çalışır.",
  "settings.jre.title": "Otomatik JRE (Adoptium Temurin)",
  "settings.jre.desc":
    "Eksik Java sürümlerini tek tıkla indir (runtimes/java-<sürüm> altına kurulur)",
  "settings.jre.range8": "Minecraft 1.16 ve öncesi",
  "settings.jre.range17": "Minecraft 1.17 - 1.20.4",
  "settings.jre.range21": "Minecraft 1.20.5 - 1.21.x",
  "settings.jre.range25": "Minecraft 1.21.9+",
  "settings.jre.installed": "Kurulu",
  "settings.jre.reinstallTitle": "Java {major} sürümünü yeniden kur",
  "settings.jre.download": "İndir",
  "settings.java.title": "Java Çalışma Zamanları",
  "settings.java.desc": "JAVA_HOME ve yaygın kurulum dizinleri Rust tarafında taranır",
  "settings.java.rescan": "Yeniden tara",
  "settings.java.scanning": "Java kurulumları taranıyor...",
  "settings.java.empty": "Java bulunamadı ya da masaüstü uygulaması çalışmıyor.",
  "settings.updates.title": "Güncellemeler",
  "settings.updates.desc": "Tauri updater ile otomatik güncelleme",
  "settings.updates.check": "Güncelleme kontrol et",
  "settings.updates.checking": "Kontrol ediliyor...",
  "settings.updates.upToDate": "Uygulama güncel (v{version}).",
  "settings.updates.available": "Yeni sürüm mevcut: v{version}",
  "settings.updates.notConfigured":
    "Otomatik güncelleme henüz yapılandırılmadı (updater endpoint ve imza anahtarı gerekli).",

  /* ------------------------------ SkinPreview ----------------------------- */
  "skin.title": "Cilt Önizleme",
  "skin.dragHint": "{name} · sürükleyerek döndür",
  "skin.character": "Karakter",
  "skin.autoOff": "Otomatik dönüşü kapat",
  "skin.autoOn": "Otomatik dönüşü aç",
  "skin.reset": "Başlangıç açısına dön",
  "skin.aria": "{name} cilt önizlemesi",
  "skin.loading": "Cilt dokusu yükleniyor...",
  "skin.loaded": "Microsoft hesabındaki cilt dokusu gösteriliyor.",
  "skin.fallback": "Varsayılan görünüm — cilt dokusu bulunamadı ya da hesap çevrimdışı.",

  /* ------------------------------ GameConsole ----------------------------- */
  "console.title": "Oyun Konsolu",
  "console.profile": "Profil",
  "console.running": "{name} çalışıyor · {count} satır",
  "console.lastExit": "Son çıkış: {code} · {duration}",
  "console.idle": "Henüz çalışan oyun yok",
  "console.runningBadge": "Çalışıyor",
  "console.autoOff": "Otomatik kaydırmayı kapat",
  "console.autoOn": "Otomatik kaydırmayı aç",
  "console.auto": "Otomatik",
  "console.copy": "Logları panoya kopyala",
  "console.clear": "Konsolu temizle",
  "console.expand": "Konsolu aç",
  "console.collapse": "Konsolu daralt",
  "console.exitCode": "çıkış kodu: {code}",
  "console.signal": "sinyal: {signal}",
  "console.duration": "süre: {duration}",
  "console.durationMinutes": "{minutes} dk {seconds} sn",
  "console.durationSeconds": "{seconds} sn",
  "console.empty":
    "Oyun başlatıldığında çıktı burada canlı olarak görünecek. \"Oyna\" ile başlatın.",
  "console.crashReportOpen": "Raporu aç",
  "console.crashReportPreview": "Rapor önizlemesi ({shown}/{total} satır)",

  /* --------------------- Rust ilerleme mesajları (i18n) ------------------ */
  "install.stage.preparing": "Hazırlanıyor...",
  "install.stage.libraries": "Kütüphaneler indiriliyor...",
  "install.stage.client": "Client jar indiriliyor...",
  "install.stage.assets": "Oyun dosyaları (asset) indiriliyor...",
  "install.stage.natives": "Natives çıkarılıyor...",
  "install.stage.finished": "Kurulum tamamlandı",
  "loader.stage.preparing": "{loader} yükleyicisi hazırlanıyor...",
  "loader.stage.profile": "{loader} profili alınıyor...",
  "loader.stage.libraries": "{loader} kütüphaneleri indiriliyor...",
  "loader.stage.installing": "{loader} kuruluyor...",
  "loader.stage.finished": "{loader} kuruldu",
  "java.stage.resolving": "Adoptium'da uygun JRE aranıyor...",
  "java.stage.downloading": "JRE indiriliyor...",
  "java.stage.downloaded": "JRE indirildi.",
  "java.stage.verifying": "Arşiv doğrulanıyor...",
  "java.stage.extracting": "Arşiv çıkarılıyor...",
  "java.stage.cached": "Arşiv önbellekten kullanılıyor.",
  "java.stage.finished": "Java {major} hazır",
  "java.stage.alreadyInstalled": "Java {major} zaten kurulu.",
  "mods.progress.preparing": "{n} mod dosyası indiriliyor ({size})...",
  "mods.progress.cached": "Önbellekten kullanıldı: {file}",
  "mods.progress.downloaded": "İndirildi: {file}",
  "mods.progress.finished": "Mod kurulumu tamamlandı",
  "updater.stage.downloading": "Güncelleme indiriliyor... %{percent}",
  "updater.stage.installing": "Güncelleme doğrulandı, kurulum başlatılıyor...",
  "updater.stage.finished": "Güncelleme v{version} kuruldu.",

  /* ------------------ Rust uyarı notları (Notice, TR) -------------------- */
  "mods.warn.depInfoFailed": "Bağımlılık bilgisi alınamadı: {0}",
  "mods.warn.depVersionIncompatible":
    "{0}: bağımlılığın sabitlenmiş sürümü bu profille uyumlu değil; uyumlu sürüm aranıyor.",
  "mods.warn.depNoCompatible": "{0} için bu profille uyumlu sürüm bulunamadı.",
  "mods.warn.depProjectNotFound": "Bağımlılık projesi bulunamadı: {0}",
  "mods.warn.noDownloadableFile": "{0}: indirilebilir dosya bulunamadı.",
  "mods.warn.updateNoCompatible":
    "Uyumlu sürüm bulunamadı (proje: {0}); güncelleme önerilmedi.",
  "mods.warn.updateListFailed": "Sürüm listesi alınamadı ({0}): {1}",
  "mrpack.warn.invalidPath": "Geçersiz dosya yolu atlandı: {0}",
  "mrpack.warn.noDownloadUrl": "İndirme adresi yok, atlandı: {0}",

  /* -------------------------- InstanceSettingsModal ----------------------- */
  "is.title": "{name} · Profil Ayarları",
  "is.ram.title": "Bellek (RAM)",
  "is.ram.min": "Başlangıç belleği (minMb / -Xms)",
  "is.ram.max": "Maksimum bellek (maxMb / -Xmx)",
  "is.ram.hint1": "Yetersiz bellek oyunun",
  "is.ram.hint2":
    "ile çökmesine neden olur. 6 GB ve üzeri RAM'iniz varsa 4096 MB iyi bir başlangıçtır.",
  "is.java.title": "Özel Java yolu",
  "is.java.placeholder": "Boş bırakılırsa otomatik seçilir (örn. Java 21)",
  "is.java.detected": "Tespit edilen kurulumlar:",
  "is.java.hint1": "Sürüm uyumsuzluğu",
  "is.java.hint2": " yaşarsanız Ayarlar sayfasından uygun Java'yı indirip burada seçin.",
  "is.folders.title": "Klasörler",
  "is.openFolder": "Klasörü Aç",
  "is.save": "Kaydet",

  /* -------------------------------- ModsPage ------------------------------ */
  "mods.kicker": "Modrinth",
  "mods.title": "Modlar",
  "mods.subtitle":
    "Mod arayın, profilinize uygun sürümü seçin ve tek tıkla kurun. Zorunlu bağımlılıklar otomatik çözülür; tüm indirmeler Rust tarafında SHA1 doğrulamalı yapılır.",
  "mods.targetProfile": "Hedef profil",
  "mods.targetProfileDesc":
    "Sürüm listesi bu profilin Minecraft sürümü ve yükleyicisine göre filtrelenir",
  "mods.tab.discover": "Keşfet",
  "mods.tab.installed": "Kurulu Modlar",
  "mods.searchPlaceholder": "Mod adı, örn. sodium, create, jei...",
  "mods.search": "Ara",
  "mods.ready.title": "Aramaya hazır",
  "mods.ready.hint":
    "Bir mod adı yazıp \"Ara\" butonuna basın; sonuçlardan birine tıklayarak sürümleri görün ve kurun.",
  "mods.resultsPrefix": "sonuç — ilk {shown} tanesi gösteriliyor.",
  "mods.downloads": "{n} indirme",
  "mods.loadingProject": "Mod bilgileri alınıyor...",
  "mods.closeDetail": "Detayı kapat",
  "mods.followers": "{n} takipçi",
  "mods.source": "Kaynak",
  "mods.versionsTitle": "Sürümler",
  "mods.versionsCount": "{n} uyumlu sürüm",
  "mods.versionsLoading": "Sürümler yükleniyor...",
  "mods.noCompat": "Bu profil için uyumlu sürüm bulunamadı",
  "mods.noCompatHint": "Farklı bir profil seçmeyi deneyin.",
  "mods.installTitle": "Kurulum",
  "mods.target": "Hedef: {name}",
  "mods.selected": "Seçili:",
  "mods.selectVersionHint": "Kurmak için listeden bir sürüm seçin.",
  "mods.requiredDeps": "zorunlu bağımlılık otomatik olarak çözülüp kurulacak.",
  "mods.installing": "Kuruluyor...",
  "mods.install": "Kur",
  "mods.noProfileHint": "Kurulum için önce bir profil oluşturun.",
  "mods.filesSummary": "{completed}/{total} dosya · {downloaded} / {totalBytes}",
  "mods.filesInstalled": "{n} dosya kuruldu",
  "mods.fromCache": "{n} önbellekten",
  "mods.downloaded": "{n} indirildi",
  "mods.badgeDependency": "bağımlılık",
  "mods.badgeCache": "önbellek",
  "mods.selectMod": "Bir mod seçin",
  "mods.selectModHint":
    "Soldaki sonuçlardan birine tıkladığınızda detayları, uyumlu sürümler ve kurulum seçenekleri burada görünecek.",
  "mods.kind.mod": "Modlar",
  "mods.kind.modpack": "Mod paketleri",
  "mods.installModpack": "Profili oluştur ve kur",
  "mods.creatingProfile": "Profil oluşturuluyor...",
  "mods.modpackImported": "{name} içe aktarıldı · {files} dosya",

  /* ------------------------- InstalledModsPanel --------------------------- */
  "im.count": "{total} mod · {enabled} etkin",
  "im.disabledCount": "{n} devre dışı",
  "im.openFolder": "mods klasörünü aç",
  "im.scanning": "Kurulu modlar taranıyor...",
  "im.empty.title": "Bu profilde kurulu mod yok",
  "im.empty.hint":
    "\"Keşfet\" sekmesinden mod kurun veya Kütüphane'den bir .mrpack mod paketi içe aktarın.",
  "im.noProfile.title": "Profil seçin",
  "im.noProfile.hint": "Kurulu modları görmek için önce Kütüphane sayfasından bir sürüm kurun.",
  "im.disableTitle": "Modu devre dışı bırak",
  "im.enableTitle": "Modu etkinleştir",
  "im.enabled": "Etkin",
  "im.disabled": "Kapalı",
  "im.deleteTitle": "Modu sil",
  "im.checkUpdates": "Güncellemeleri kontrol et",
  "im.checkingUpdates": "Güncellemeler kontrol ediliyor...",
  "im.updateAvailable": "Güncelleme var",
  "im.update": "Güncelle",
  "im.updateAll": "Hepsini güncelle",
  "im.upToDate": "Tüm modlar güncel",
  "im.updatesFound": "{n} güncelleme bulundu",
  "im.checkedSummary": "{n} mod kontrol edildi",
  "im.unknownSummary": "{n} mod Modrinth'te bulunamadı",
  "im.exportMrpack": ".mrpack olarak dışa aktar",
  "im.exportTitle": "Mod paketini kaydet",
  "im.exportDone":
    "Dışa aktarıldı: {files} mod (index) · {overrides} overrides dosyası · {unknown} bilinmeyen mod",

  /* ---------------------------- VersionPickerModal ------------------------ */
  "vp.title": "Sürüm ekle",
  "vp.summary": "{count} sürüm · kaynak: {source}",
  "vp.sourceCache": "önbellek",
  "vp.sourceNetwork": "ağ",
  "vp.loadingManifest": "Mojang manifesti yükleniyor...",
  "vp.searchPlaceholder": "Sürüm ara: 1.21.4, 1.8.9, 24w45a...",
  "vp.filterAll": "Tümü",
  "vp.desktopOnly": "Yalnızca masaüstü uygulamasında",
  "vp.desktopOnlyHint1": "Mojang manifesti Rust tarafında indirilir.",
  "vp.desktopOnlyHint2": "ile başlatın.",
  "vp.listLoading": "Sürüm listesi yükleniyor...",
  "vp.noMatch": "Eşleşen sürüm bulunamadı",
  "vp.noMatchHint": "Farklı bir arama veya tür filtresi deneyin.",
  "vp.detailLoading": "Sürüm detayı indiriliyor (SHA1 doğrulamalı)...",
  "vp.unknown": "bilinmiyor",
  "vp.mainClassMissing": "mainClass tanımlı değil",
  "vp.unspecified": "Belirtilmemiş",
  "vp.clientJar": "Client jar",
  "vp.library": "Kütüphane",
  "vp.libraryCount": "{n} adet",
  "vp.assetIndex": "Asset indeksi",
  "vp.argumentsFormat": "Argüman biçimi",
  "vp.baseVersion": "Temel sürüm",
  "vp.detailSaved1": "Sürüm detayı",
  "vp.detailSaved2": "altına SHA1 doğrulanarak kaydedildi.",
  "vp.profileName": "Profil adı",
  "vp.installing": "Kuruluyor...",
  "vp.install": "Bu sürümü kur",
  "vp.installHint":
    "Kütüphaneler, client jar, asset'ler ve natives SHA1 doğrulanarak indirilir; profil klasörü (mods, saves...) otomatik hazırlanır.",
  "vp.selectVersion": "Bir sürüm seçin",
  "vp.selectVersionHint1": "Sol listeden sürüm seçtiğinizde",
  "vp.selectVersionHint2": "indirilip çözümlenecek.",

  /* ------------------------- Mod yükleyicisi (loader) -------------------- */
  "loader.title": "Mod yükleyicisi",
  "loader.none": "Yok (Vanilla)",
  "loader.versionLabel": "Yükleyici sürümü",
  "loader.loading": "Yükleyici sürümleri yükleniyor...",
  "loader.empty": "Bu sürüm için yükleyici sürümü bulunamadı",
  "loader.recommended": "önerilen",
  "loader.latest": "en son",
  "loader.stable": "kararlı",
  "loader.hint":
    "Fabric/Quilt profili doğrudan yazılır ve kütüphaneleri indirilir. Forge/NeoForge resmî yükleyiciyi Java ile çalıştırır; bu biraz sürebilir.",
  "loader.cardTitle": "Mod yükleyicisi",
  "loader.cardHint":
    "Eksik yükleyici dosyaları otomatik indiriliyor; işlem bitince oyun başlayacak.",
  "loader.fileNote": "{completed}/{total} dosya · {downloaded} / {totalBytes}",

  /* ---------------------------- MrpackImportModal ------------------------- */
  "mrpack.title": "Mod paketi içe aktar",
  "mrpack.subtitle": "Modrinth .mrpack dosyasından yeni profil",
  "mrpack.pickTitle": "Modrinth mod paketi seç (.mrpack)",
  "mrpack.pickFilter": "Modrinth Mod Paketi",
  "mrpack.desktopOnly": "Mod paketi içe aktarma yalnızca masaüstü uygulamasında çalışır.",
  "mrpack.startHint": "ile başlatın.",
  "mrpack.pick": ".mrpack dosyası seç",
  "mrpack.pickHint":
    "Paketten Minecraft sürümü ve yükleyici (Fabric / Forge / NeoForge / Quilt) okunur; yeni bir profil oluşturulup dosyalar SHA1 doğrulanarak indirilir.",
  "mrpack.inspecting": "Paket okunuyor...",
  "mrpack.stage.preparing": "Hazırlanıyor",
  "mrpack.stage.downloading": "Dosyalar indiriliyor",
  "mrpack.stage.overrides": "Yapılandırmalar kopyalanıyor",
  "mrpack.stage.finished": "Tamamlandı",
  "mrpack.loader": "Yükleyici",
  "mrpack.files": "Dosya",
  "mrpack.filesCount": "{n} adet",
  "mrpack.size": "Boyut",
  "mrpack.skippedNote": "Sunucuya özel {n} dosya atlanacak.",
  "mrpack.stageSummary": "{stage} · {completed}/{total} dosya · {downloaded} / {totalBytes}",
  "mrpack.imported": "{name} içe aktarıldı",
  "mrpack.resultProfile": "Profil: {name} · {mc} · {loader}",
  "mrpack.resultFiles": "{n} dosya indirildi",
  "mrpack.resultSkipped": "{n} atlandı",
  "mrpack.resultOverrides": "{n} yapılandırma kopyalandı",
  "mrpack.import": "İçe aktar",

  /* --------------------------------- Toast -------------------------------- */
  "toast.installDone": "{name} kuruldu",
  "toast.modsInstalled": "{count} mod dosyası kuruldu",
  "toast.modDeleted": "Mod silindi: {name}",
  "toast.modEnabled": "Mod etkinleştirildi: {name}",
  "toast.modDisabled": "Mod devre dışı bırakıldı: {name}",
  "toast.accountSwitched": "Hesap değiştirildi: {name}",
  "toast.accountRemoved": "Hesap kaldırıldı",
  "toast.sessionRefreshed": "Oturum yenilendi",
  "toast.javaInstalled": "Java {major} kuruldu",
  "toast.mrpackImported": "Mod paketi içe aktarıldı: {name}",
  "toast.mrpackExported": "Mod paketi dışa aktarıldı",
  "toast.loaderInstalled": "{loader} kuruldu",
  "toast.copied": "Panoya kopyalandı",
  "toast.dropUnsupported": "Yalnızca .mrpack dosyaları içe aktarılabilir",

  /* ----------------------------- Sürükle-bırak ---------------------------- */
  "drop.title": "Mod paketini bırakın",
  "drop.hint": ".mrpack dosyası yeni bir profil olarak içe aktarılacak.",
};

const en: Dict = {
  /* -------------------------------- Common ------------------------------- */
  "common.close": "Close",
  "common.cancel": "Cancel",
  "common.refresh": "Refresh",
  "common.loading": "Loading...",
  "common.minecraft": "Minecraft",
  "common.noProfile": "No profiles yet — install a version from the Library page first.",

  /* -------------------------------- Sidebar ------------------------------ */
  "nav.home": "Library",
  "nav.mods": "Mods",
  "nav.settings": "Settings",
  "sidebar.version": "Launcher v{version}",
  "sidebar.offline": "Offline",
  "sidebar.microsoft": "Microsoft",
  "sidebar.logout": "Sign out",
  "sidebar.notLoggedIn": "Not signed in.",
  "sidebar.loginHint": "You can sign in with Microsoft or offline from the Library page.",

  /* -------------------------------- HomePage ----------------------------- */
  "home.welcome": "Welcome back, {name}",
  "home.library": "Library",
  "home.subtitle":
    "Manage versions and modpacks, verify Java runtimes automatically and launch with one click. All heavy work runs asynchronously in Rust; the interface stays smooth.",
  "home.stat.instances": "Instances",
  "home.stat.instancesHint": "Installed version profiles",
  "home.stat.ram": "RAM",
  "home.stat.ramHint": "Allocated maximum memory",
  "home.stat.java": "Java",
  "home.stat.javaHint": "Detected runtimes",
  "home.stat.account": "Account",
  "home.stat.accountOffline": "Offline mode",
  "home.stat.accountWaiting": "Awaiting sign-in",
  "home.stat.accountNone": "None",
  "home.versions": "Versions",
  "home.importPack": "Import modpack",
  "home.importPackTitle": "Import Modrinth .mrpack modpack",
  "home.addVersion": "Add version",
  "home.empty.title": "No versions yet",
  "home.empty.hint":
    "Open the Mojang version list with \"Add version\"; a profile is created for the selected version and libraries, assets and natives are downloaded with SHA1 verification.",
  "home.session": "Session",
  "home.session.user": "User",
  "home.session.mode": "Mode",
  "home.session.offlineMode": "Offline (crack)",
  "home.session.uuid": "UUID",
  "home.session.tokenStorage": "Token storage",
  "home.session.storageKeyring": "OS Keyring",
  "home.session.storageFile": "File (no keyring)",
  "home.session.tokenExpires": "Token expires",
  "home.session.refresh": "Refresh session",
  "home.session.refreshing": "Refreshing session...",
  "home.session.refreshTitle": "Refresh session tokens",
  "home.session.keyringWarning":
    "The system keyring is unavailable; tokens were written to a restricted file. For better security, enable your operating system's credential manager.",
  "home.accounts.title": "Accounts",
  "home.accounts.active": "Active",
  "home.accounts.use": "Use",
  "home.accounts.remove": "Remove account",
  "home.accounts.addHint":
    "Use the sign-in below to add another Microsoft account; it is added to the list and becomes active.",
  "home.roadmap": "Roadmap",
  "home.roadmap.1": "Phase 1 — Version manager + download engine (SHA1)",
  "home.roadmap.2": "Phase 2 — Java detection + game launch",
  "home.roadmap.3": "Phase 3 — Modrinth integration (mods/modpacks)",
  "home.roadmap.4": "Phase 4 — Microsoft OAuth + skin management",
  "home.roadmap.5": "Phase 5 — Auto-update + packaging",
  "home.about.version": "MineForge v{version} · GPL-3.0 licensed",

  /* ------------------------------ InstanceCard --------------------------- */
  "card.neverPlayed": "Never played",
  "card.unknown": "Unknown",
  "card.play": "Play",
  "card.launching": "Launching...",
  "card.running": "Running",
  "card.playTitle": "Launch profile {name}",
  "card.openFolderTitle": "Open profile folder",
  "card.settingsTitle": "Profile settings (RAM, Java path)",
  "card.deleteTitle": "Delete profile and its files",

  /* --------------------------- Microsoft login card ---------------------- */
  "ms.title": "Sign in with Microsoft",
  "ms.subtitle": "Java Edition account · official Xbox Live verification",
  "ms.openHint": "Open the address below in your browser and enter this code:",
  "ms.copyCode": "Copy code",
  "ms.checking": "Checking approval...",
  "ms.waiting": "Waiting for code approval...",
  "ms.cancel": "Cancel",
  "ms.expires":
    "The code is valid for {minutes} minutes. Tokens are stored in the operating system keyring.",
  "ms.gettingCode": "Requesting code...",
  "ms.submit": "Sign in with Microsoft",
  "ms.hintBefore": "A short code is shown; enter it on",
  "ms.hintAfter":
    "to sign in. Access/refresh tokens are never stored in plain text; Windows Credential Manager / macOS Keychain / Secret Service is used.",

  /* ----------------------------- Offline login card ---------------------- */
  "offline.title": "Offline Login",
  "offline.subtitle": "Crack/offline mode — no Microsoft account required",
  "offline.username": "Username",
  "offline.uuidHintBefore": "The offline UUID is generated from",
  "offline.uuidHintAfter": "using the MD5 rule compatible with Minecraft.",
  "offline.submitting": "Signing in...",
  "offline.submit": "Log in Offline",

  /* -------------------------------- Settings ----------------------------- */
  "settings.kicker": "System",
  "settings.title": "Settings",
  "settings.subtitle": "Manage memory, Java runtimes, language and launch preferences.",
  "settings.language.title": "Language",
  "settings.language.desc": "Interface language — applied instantly and saved",
  "settings.language.tr": "Türkçe",
  "settings.language.en": "English",
  "settings.tray.title": "System tray",
  "settings.tray.desc": "Keep running in the background when the window is closed",
  "settings.tray.on": "On",
  "settings.tray.off": "Off",
  "settings.tray.hintOn":
    "Closing the window keeps the app in the tray. Click the icon or choose \"Open MineForge\" to bring it back; \"Quit\" exits the app.",
  "settings.tray.hintOff": "No tray icon is shown and closing the window (X) exits the app.",
  "settings.memory.title": "Memory (RAM)",
  "settings.memory.desc": "Maximum memory allocated to the game JVM",
  "settings.memory.hint": "Newly created profiles start with this value.",
  "settings.concurrency.title": "Parallel downloads",
  "settings.concurrency.desc":
    "Number of files downloaded at the same time — used for version and modpack installs",
  "settings.concurrency.value": "{n} concurrent",
  "settings.concurrency.hint":
    "Higher values download faster; lower it if your connection is slow (1-16).",
  "settings.ms.title": "Microsoft account",
  "settings.ms.desc": "Azure application ID for signing in with a real (Microsoft) account",
  "settings.ms.configured": "Configured",
  "settings.ms.notConfigured": "Not configured",
  "settings.ms.placeholder": "xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx",
  "settings.ms.save": "Save",
  "settings.ms.hint1":
    "Register an app in the Azure portal: it must be a public client with the \"device code flow\" enabled.",
  "settings.ms.hint2":
    "This ID is not a secret — it only shows the Microsoft sign-in page. Tokens are stored in the OS keyring.",
  "settings.ms.hint3":
    "Once the ID is set, the \"Sign in with Microsoft\" flow on the Library page works.",
  "settings.jre.title": "Automatic JRE (Adoptium Temurin)",
  "settings.jre.desc":
    "Download missing Java versions with one click (installed under runtimes/java-<version>)",
  "settings.jre.range8": "Minecraft 1.16 and earlier",
  "settings.jre.range17": "Minecraft 1.17 - 1.20.4",
  "settings.jre.range21": "Minecraft 1.20.5 - 1.21.x",
  "settings.jre.range25": "Minecraft 1.21.9+",
  "settings.jre.installed": "Installed",
  "settings.jre.reinstallTitle": "Reinstall Java {major}",
  "settings.jre.download": "Download",
  "settings.java.title": "Java Runtimes",
  "settings.java.desc": "JAVA_HOME and common install directories are scanned by Rust",
  "settings.java.rescan": "Rescan",
  "settings.java.scanning": "Scanning Java installations...",
  "settings.java.empty": "No Java found, or the desktop app is not running.",
  "settings.updates.title": "Updates",
  "settings.updates.desc": "Automatic updates via Tauri updater",
  "settings.updates.check": "Check for updates",
  "settings.updates.checking": "Checking...",
  "settings.updates.upToDate": "The app is up to date (v{version}).",
  "settings.updates.available": "New version available: v{version}",
  "settings.updates.notConfigured":
    "Auto-update is not configured yet (updater endpoint and signing key required).",

  /* ------------------------------ SkinPreview ---------------------------- */
  "skin.title": "Skin Preview",
  "skin.dragHint": "{name} · drag to rotate",
  "skin.character": "Character",
  "skin.autoOff": "Pause auto-rotation",
  "skin.autoOn": "Resume auto-rotation",
  "skin.reset": "Reset rotation",
  "skin.aria": "{name} skin preview",
  "skin.loading": "Loading skin texture...",
  "skin.loaded": "Showing the skin texture from your Microsoft account.",
  "skin.fallback": "Default view — skin texture unavailable or the account is offline.",

  /* ------------------------------ GameConsole ---------------------------- */
  "console.title": "Game Console",
  "console.profile": "Profile",
  "console.running": "{name} is running · {count} lines",
  "console.lastExit": "Last exit: {code} · {duration}",
  "console.idle": "No game running yet",
  "console.runningBadge": "Running",
  "console.autoOff": "Disable auto-scroll",
  "console.autoOn": "Enable auto-scroll",
  "console.auto": "Auto",
  "console.copy": "Copy logs to clipboard",
  "console.clear": "Clear console",
  "console.expand": "Expand console",
  "console.collapse": "Collapse console",
  "console.exitCode": "exit code: {code}",
  "console.signal": "signal: {signal}",
  "console.duration": "duration: {duration}",
  "console.durationMinutes": "{minutes}m {seconds}s",
  "console.durationSeconds": "{seconds}s",
  "console.empty":
    "Output will appear here live once the game starts. Press \"Play\" to launch.",
  "console.crashReportOpen": "Open report",
  "console.crashReportPreview": "Report preview ({shown}/{total} lines)",

  /* ------------------- Rust progress messages (i18n) --------------------- */
  "install.stage.preparing": "Preparing...",
  "install.stage.libraries": "Downloading libraries...",
  "install.stage.client": "Downloading client jar...",
  "install.stage.assets": "Downloading game assets...",
  "install.stage.natives": "Extracting natives...",
  "install.stage.finished": "Installation complete",
  "loader.stage.preparing": "Preparing the {loader} loader...",
  "loader.stage.profile": "Fetching the {loader} profile...",
  "loader.stage.libraries": "Downloading {loader} libraries...",
  "loader.stage.installing": "Installing {loader}...",
  "loader.stage.finished": "{loader} installed",
  "java.stage.resolving": "Looking up a matching JRE on Adoptium...",
  "java.stage.downloading": "Downloading JRE...",
  "java.stage.downloaded": "JRE downloaded.",
  "java.stage.verifying": "Verifying archive...",
  "java.stage.extracting": "Extracting archive...",
  "java.stage.cached": "Using the cached archive.",
  "java.stage.finished": "Java {major} is ready",
  "java.stage.alreadyInstalled": "Java {major} is already installed.",
  "mods.progress.preparing": "Downloading {n} mod files ({size})...",
  "mods.progress.cached": "Used from cache: {file}",
  "mods.progress.downloaded": "Downloaded: {file}",
  "mods.progress.finished": "Mod installation complete",
  "updater.stage.downloading": "Downloading update... {percent}%",
  "updater.stage.installing": "Update verified, starting installation...",
  "updater.stage.finished": "Update v{version} installed.",

  /* ------------------ Rust warning notices (Notice, EN) ------------------ */
  "mods.warn.depInfoFailed": "Could not fetch dependency info: {0}",
  "mods.warn.depVersionIncompatible":
    "{0}: the pinned dependency version is not compatible with this profile; looking for a compatible version.",
  "mods.warn.depNoCompatible": "No compatible version found for {0} in this profile.",
  "mods.warn.depProjectNotFound": "Dependency project not found: {0}",
  "mods.warn.noDownloadableFile": "{0}: no downloadable file found.",
  "mods.warn.updateNoCompatible":
    "No compatible version found (project: {0}); update not suggested.",
  "mods.warn.updateListFailed": "Could not fetch the version list ({0}): {1}",
  "mrpack.warn.invalidPath": "Invalid file path skipped: {0}",
  "mrpack.warn.noDownloadUrl": "No download URL, skipped: {0}",

  /* -------------------------- InstanceSettingsModal ---------------------- */
  "is.title": "{name} · Profile Settings",
  "is.ram.title": "Memory (RAM)",
  "is.ram.min": "Initial memory (minMb / -Xms)",
  "is.ram.max": "Maximum memory (maxMb / -Xmx)",
  "is.ram.hint1": "Not enough memory causes the game to crash with",
  "is.ram.hint2": ". If you have 6 GB RAM or more, 4096 MB is a good starting point.",
  "is.java.title": "Custom Java path",
  "is.java.placeholder": "Leave empty for automatic selection (e.g. Java 21)",
  "is.java.detected": "Detected installations:",
  "is.java.hint1": "If you get",
  "is.java.hint2": ", download the right Java from the Settings page and select it here.",
  "is.folders.title": "Folders",
  "is.openFolder": "Open Folder",
  "is.save": "Save",

  /* -------------------------------- ModsPage ----------------------------- */
  "mods.kicker": "Modrinth",
  "mods.title": "Mods",
  "mods.subtitle":
    "Search mods, pick a version compatible with your profile and install with one click. Required dependencies are resolved automatically; all downloads are SHA1-verified in Rust.",
  "mods.targetProfile": "Target profile",
  "mods.targetProfileDesc":
    "The version list is filtered by this profile's Minecraft version and loader",
  "mods.tab.discover": "Discover",
  "mods.tab.installed": "Installed Mods",
  "mods.searchPlaceholder": "Mod name, e.g. sodium, create, jei...",
  "mods.search": "Search",
  "mods.ready.title": "Ready to search",
  "mods.ready.hint":
    "Type a mod name and press \"Search\"; click a result to see versions and install.",
  "mods.resultsPrefix": "results — showing the first {shown}.",
  "mods.downloads": "{n} downloads",
  "mods.loadingProject": "Loading mod details...",
  "mods.closeDetail": "Close details",
  "mods.followers": "{n} followers",
  "mods.source": "Source",
  "mods.versionsTitle": "Versions",
  "mods.versionsCount": "{n} compatible versions",
  "mods.versionsLoading": "Loading versions...",
  "mods.noCompat": "No compatible version found for this profile",
  "mods.noCompatHint": "Try selecting a different profile.",
  "mods.installTitle": "Installation",
  "mods.target": "Target: {name}",
  "mods.selected": "Selected:",
  "mods.selectVersionHint": "Select a version from the list to install.",
  "mods.requiredDeps": "required dependencies will be resolved and installed automatically.",
  "mods.installing": "Installing...",
  "mods.install": "Install",
  "mods.noProfileHint": "Create a profile first to install mods.",
  "mods.filesSummary": "{completed}/{total} files · {downloaded} / {totalBytes}",
  "mods.filesInstalled": "{n} files installed",
  "mods.fromCache": "{n} from cache",
  "mods.downloaded": "{n} downloaded",
  "mods.badgeDependency": "dependency",
  "mods.badgeCache": "cached",
  "mods.selectMod": "Select a mod",
  "mods.selectModHint":
    "Click a result on the left to see its details, compatible versions and installation options here.",
  "mods.kind.mod": "Mods",
  "mods.kind.modpack": "Modpacks",
  "mods.installModpack": "Create profile and install",
  "mods.creatingProfile": "Creating profile...",
  "mods.modpackImported": "{name} imported · {files} files",

  /* ------------------------- InstalledModsPanel --------------------------- */
  "im.count": "{total} mods · {enabled} enabled",
  "im.disabledCount": "{n} disabled",
  "im.openFolder": "open mods folder",
  "im.scanning": "Scanning installed mods...",
  "im.empty.title": "No mods installed in this profile",
  "im.empty.hint":
    "Install mods from the \"Discover\" tab or import a .mrpack modpack from the Library.",
  "im.noProfile.title": "Select a profile",
  "im.noProfile.hint": "Install a version from the Library page first to see installed mods.",
  "im.disableTitle": "Disable mod",
  "im.enableTitle": "Enable mod",
  "im.enabled": "Enabled",
  "im.disabled": "Disabled",
  "im.deleteTitle": "Delete mod",
  "im.checkUpdates": "Check for updates",
  "im.checkingUpdates": "Checking for updates...",
  "im.updateAvailable": "Update available",
  "im.update": "Update",
  "im.updateAll": "Update all",
  "im.upToDate": "All mods up to date",
  "im.updatesFound": "{n} updates available",
  "im.checkedSummary": "{n} mods checked",
  "im.unknownSummary": "{n} mods not found on Modrinth",
  "im.exportMrpack": "Export as .mrpack",
  "im.exportTitle": "Save modpack",
  "im.exportDone":
    "Exported: {files} mods (index) · {overrides} override files · {unknown} unknown mods",

  /* ---------------------------- VersionPickerModal ----------------------- */
  "vp.title": "Add version",
  "vp.summary": "{count} versions · source: {source}",
  "vp.sourceCache": "cache",
  "vp.sourceNetwork": "network",
  "vp.loadingManifest": "Loading Mojang manifest...",
  "vp.searchPlaceholder": "Search versions: 1.21.4, 1.8.9, 24w45a...",
  "vp.filterAll": "All",
  "vp.desktopOnly": "Desktop app only",
  "vp.desktopOnlyHint1": "The Mojang manifest is downloaded by Rust. Start with",
  "vp.desktopOnlyHint2": ".",
  "vp.listLoading": "Loading version list...",
  "vp.noMatch": "No matching versions",
  "vp.noMatchHint": "Try a different search or type filter.",
  "vp.detailLoading": "Downloading version detail (SHA1 verified)...",
  "vp.unknown": "unknown",
  "vp.mainClassMissing": "mainClass not defined",
  "vp.unspecified": "Not specified",
  "vp.clientJar": "Client jar",
  "vp.library": "Libraries",
  "vp.libraryCount": "{n} items",
  "vp.assetIndex": "Asset index",
  "vp.argumentsFormat": "Arguments format",
  "vp.baseVersion": "Base version",
  "vp.detailSaved1": "Version detail was saved under",
  "vp.detailSaved2": "with SHA1 verification.",
  "vp.profileName": "Profile name",
  "vp.installing": "Installing...",
  "vp.install": "Install this version",
  "vp.installHint":
    "Libraries, client jar, assets and natives are downloaded with SHA1 verification; the profile folder (mods, saves...) is created automatically.",
  "vp.selectVersion": "Select a version",
  "vp.selectVersionHint1": "When you select a version on the left,",
  "vp.selectVersionHint2": "will be downloaded and resolved.",

  /* ------------------------- Mod loader (loader) -------------------------- */
  "loader.title": "Mod loader",
  "loader.none": "None (Vanilla)",
  "loader.versionLabel": "Loader version",
  "loader.loading": "Loading loader versions...",
  "loader.empty": "No loader versions found for this version",
  "loader.recommended": "recommended",
  "loader.latest": "latest",
  "loader.stable": "stable",
  "loader.hint":
    "Fabric/Quilt writes the profile directly and downloads its libraries. Forge/NeoForge runs the official installer with Java; this may take a while.",
  "loader.cardTitle": "Mod loader",
  "loader.cardHint":
    "Missing loader files are being downloaded automatically; the game will launch when it finishes.",
  "loader.fileNote": "{completed}/{total} files · {downloaded} / {totalBytes}",

  /* ---------------------------- MrpackImportModal ------------------------ */
  "mrpack.title": "Import modpack",
  "mrpack.subtitle": "New profile from a Modrinth .mrpack file",
  "mrpack.pickTitle": "Select Modrinth modpack (.mrpack)",
  "mrpack.pickFilter": "Modrinth Modpack",
  "mrpack.desktopOnly": "Modpack import only works in the desktop app.",
  "mrpack.startHint": "to start.",
  "mrpack.pick": "Choose .mrpack file",
  "mrpack.pickHint":
    "Minecraft version and loader (Fabric / Forge / NeoForge / Quilt) are read from the pack; a new profile is created and files are downloaded with SHA1 verification.",
  "mrpack.inspecting": "Reading package...",
  "mrpack.stage.preparing": "Preparing",
  "mrpack.stage.downloading": "Downloading files",
  "mrpack.stage.overrides": "Copying overrides",
  "mrpack.stage.finished": "Finished",
  "mrpack.loader": "Loader",
  "mrpack.files": "Files",
  "mrpack.filesCount": "{n} files",
  "mrpack.size": "Size",
  "mrpack.skippedNote": "{n} server-only files will be skipped.",
  "mrpack.stageSummary": "{stage} · {completed}/{total} files · {downloaded} / {totalBytes}",
  "mrpack.imported": "{name} imported",
  "mrpack.resultProfile": "Profile: {name} · {mc} · {loader}",
  "mrpack.resultFiles": "{n} files downloaded",
  "mrpack.resultSkipped": "{n} skipped",
  "mrpack.resultOverrides": "{n} overrides copied",
  "mrpack.import": "Import",

  /* --------------------------------- Toast -------------------------------- */
  "toast.installDone": "{name} installed",
  "toast.modsInstalled": "{count} mod file(s) installed",
  "toast.modDeleted": "Mod deleted: {name}",
  "toast.modEnabled": "Mod enabled: {name}",
  "toast.modDisabled": "Mod disabled: {name}",
  "toast.accountSwitched": "Switched account: {name}",
  "toast.accountRemoved": "Account removed",
  "toast.sessionRefreshed": "Session refreshed",
  "toast.javaInstalled": "Java {major} installed",
  "toast.mrpackImported": "Modpack imported: {name}",
  "toast.mrpackExported": "Modpack exported",
  "toast.loaderInstalled": "{loader} installed",
  "toast.copied": "Copied to clipboard",
  "toast.dropUnsupported": "Only .mrpack files can be imported",

  /* ---------------------------------- Drop -------------------------------- */
  "drop.title": "Drop the modpack",
  "drop.hint": "The .mrpack file will be imported as a new profile.",
};

/* ------------------------------ Translate API ---------------------------- */

const dictionaries: Record<Language, Dict> = { tr, en };

/** Yer tutucuları (`{name}`) parametrelerle değiştirir. */
const interpolate = (template: string, params?: TranslationParams): string => {
  if (!params) return template;

  return template.replace(/\{(\w+)\}/g, (match, key: string) =>
    key in params ? String(params[key]) : match,
  );
};

/**
 * Saf çeviri fonksiyonu (React dışından da kullanılabilir).
 * Anahtar bulunamazsa TR sözlüğüne, o da yoksa anahtarın kendisine düşer.
 */
export const translate = (
  language: Language,
  key: string,
  params?: TranslationParams,
): string => {
  const template = dictionaries[language]?.[key] ?? tr[key] ?? key;
  return interpolate(template, params);
};

/**
 * Bileşenlerde kullanılan çeviri hook'u.
 *
 * Dil değiştiğinde `useT` yeni bir fonksiyon döndürür, böylece bileşen
 * otomatik olarak yeniden render olur (React 19, Zustand selector).
 */
export const useT = (): ((key: string, params?: TranslationParams) => string) => {
  const language = useLauncherStore((state) => state.language);

  return useCallback(
    (key: string, params?: TranslationParams) => translate(language, key, params),
    [language],
  );
};
