/**
 * Çökme teşhisi (çökme analizi) metinlerinin yerelleştirilmesi.
 *
 * Rust `CrashAnalysis` gönderir: `code` (teşhis kodu) + Türkçe `title/detail/
 * suggestions` (yedek). Arayüz `code` üzerinden kendi dilindeki metni üretir;
 * bilinmeyen kodda Rust'ın metnine düşer.
 */
import type { CrashAnalysis, Language } from "@/types";

export interface CrashText {
  title: string;
  detail: string;
  suggestions: string[];
}

/** `unknown` teşhisi için dinamik ayrıntı (çıkış kodu / sinyal / süre). */
export interface CrashContext {
  exitCode?: number | null;
  signal?: number | null;
  durationMs?: number;
}

/** Kısa süreli çıkış eşiği (ms) — altında "başlangıç hatası" ipucu eklenir. */
const QUICK_EXIT_MS = 15_000;

type CrashTable = Record<string, CrashText>;

const tr: CrashTable = {
  oom: {
    title: "Bellek yetersiz (OutOfMemoryError)",
    detail: "Java sanal makinesi ayrılan belleği tüketti ve oyun çöktü.",
    suggestions: [
      "Profil ayarlarından ayrılan RAM miktarını artırın (örn. 4096 → 6144 MB).",
      "Çok sayıda mod kullanıyorsanız daha az bellek tüketen modları tercih edin.",
      "Render distance (görüş mesafesi) değerini düşürmeyi deneyin.",
    ],
  },
  sigkill: {
    title: "Süreç zorla sonlandırıldı (SIGKILL / OOM)",
    detail:
      "İşletim sistemi süreci aniden sonlandırdı; en yaygın nedeni sistem belleğinin tükenmesidir.",
    suggestions: [
      "Sistemdeki diğer uygulamaları kapatıp tekrar deneyin.",
      "Swap / sanal bellek alanını artırın veya profilin RAM ayarını düşürün.",
      "Kaynak tüketimi yüksek shader/modları geçici olarak devre dışı bırakın.",
    ],
  },
  java_version: {
    title: "Java sürümü uyumsuz",
    detail:
      "Sürüm bu Java sürümüyle derlenmiş ve mevcut çalışma zamanı daha eski. Oyun daha yeni bir Java istiyor.",
    suggestions: [
      "Ayarlar → Otomatik JRE bölümünden sürümün istediği Java'yı indirin (örn. Java 21).",
      "Profil ayarlarından özel Java yolunu güncelleyin.",
    ],
  },
  class_not_found: {
    title: "Eksik kütüphane veya bozuk kurulum",
    detail:
      "Oyunun ihtiyaç duyduğu bir sınıf/dosya bulunamadı; kurulum yarım kalmış veya bir kütüphane dosyası bozulmuş olabilir.",
    suggestions: [
      "Sürümü tekrar kurun (Sürüm ekle → aynı sürüm → Bu sürümü kur).",
      "Profildeki modları geçici olarak kaldırıp tekrar deneyin.",
      "Logda geçen eksik sınıf adını kontrol edin; ilgili kütüphane uyumsuz olabilir.",
    ],
  },
  mod_conflict: {
    title: "Mod çakışması / bozuk mod",
    detail:
      "Yüklenen modlardan biri diğeriyle veya oyun sürümüyle uyumsuz görünüyor (Mixin/mod yükleme hatası).",
    suggestions: [
      "Profilin mods klasörünü açıp son eklenen modları kaldırarak tekrar deneyin.",
      "Modların oyun sürümüyle ve birbirleriyle uyumlu olduğundan emin olun.",
      "Logdaki 'Mixin' veya 'requires' satırı hangi modu işaret ediyorsa onu güncelleyin/kaldırın.",
    ],
  },
  opengl: {
    title: "Grafik sürücüsü / OpenGL hatası",
    detail:
      "Oyun penceresi veya OpenGL bağlamı oluşturulamadı. Ekran kartı sürücüsü güncel değil ya da donanım desteklenmiyor olabilir.",
    suggestions: [
      "Ekran kartı sürücünüzü güncelleyin (NVIDIA/AMD/Intel).",
      "Minecraft'ı yönetici olarak çalıştırmayı deneyin.",
      "Sürücüde özel grafik profili varsa Minecraft/Java için yüksek performans GPU seçin.",
    ],
  },
  access_violation: {
    title: "Erişim ihlali (0xC0000005)",
    detail:
      "Java süreci geçersiz bir bellek adresine erişti. Genellikle uyumsuz grafik sürücüsü, bozuk natives dosyası veya yanlış Java mimarisi (32/64-bit) nedenidir.",
    suggestions: [
      "Sürümü tekrar kurun (natives dosyaları yeniden çıkarılsın).",
      "Ekran kartı sürücüsünü güncelleyin.",
      "Java'nın 64-bit sürümünü kullandığınızdan emin olun (Ayarlar → Java).",
    ],
  },
  stack_overflow: {
    title: "Yığın taşması (0xC00000FD)",
    detail:
      "Süreç yığını tükendi; genellikle derin özyinelemeli bir mod veya bozuk bir kütüphane nedenidir.",
    suggestions: [
      "Profildeki modları tek tek devre dışı bırakarak hangisinin neden olduğunu bulun.",
      "Sürümü tekrar kurun.",
    ],
  },
  normal: {
    title: "Oyun normal şekilde kapandı",
    detail: "Süreç hata kodu olmadan sonlandı.",
    suggestions: [],
  },
};

const en: CrashTable = {
  oom: {
    title: "Out of memory (OutOfMemoryError)",
    detail: "The Java virtual machine ran out of its allocated memory and the game crashed.",
    suggestions: [
      "Increase the RAM allocated in the profile settings (e.g. 4096 → 6144 MB).",
      "If you use many mods, prefer mods that consume less memory.",
      "Try lowering the render distance.",
    ],
  },
  sigkill: {
    title: "Process was killed (SIGKILL / OOM)",
    detail:
      "The operating system terminated the process abruptly; the most common cause is running out of system memory.",
    suggestions: [
      "Close other applications and try again.",
      "Increase swap space or lower the profile's RAM setting.",
      "Temporarily disable resource-heavy shaders/mods.",
    ],
  },
  java_version: {
    title: "Incompatible Java version",
    detail:
      "This version was compiled with a newer Java and the current runtime is older. The game needs a newer Java.",
    suggestions: [
      "Download the Java the version requires from Settings → Automatic JRE (e.g. Java 21).",
      "Update the custom Java path in the profile settings.",
    ],
  },
  class_not_found: {
    title: "Missing library or broken installation",
    detail:
      "A class/file the game needs could not be found; the installation may be incomplete or a library file corrupted.",
    suggestions: [
      "Reinstall the version (Add version → same version → Install this version).",
      "Temporarily remove the profile's mods and try again.",
      "Check the missing class name in the log; the related library may be incompatible.",
    ],
  },
  mod_conflict: {
    title: "Mod conflict / broken mod",
    detail:
      "One of the loaded mods appears incompatible with another or with the game version (Mixin/mod loading error).",
    suggestions: [
      "Open the profile's mods folder and remove the most recently added mods, then try again.",
      "Make sure the mods are compatible with the game version and with each other.",
      "Update/remove the mod pointed to by the 'Mixin' or 'requires' line in the log.",
    ],
  },
  opengl: {
    title: "Graphics driver / OpenGL error",
    detail:
      "The game window or OpenGL context could not be created. Your GPU driver may be outdated or the hardware unsupported.",
    suggestions: [
      "Update your graphics driver (NVIDIA/AMD/Intel).",
      "Try running Minecraft as administrator.",
      "If your driver has per-app profiles, select the high-performance GPU for Minecraft/Java.",
    ],
  },
  access_violation: {
    title: "Access violation (0xC0000005)",
    detail:
      "The Java process accessed an invalid memory address. Usually caused by an incompatible graphics driver, a corrupt natives file or the wrong Java architecture (32/64-bit).",
    suggestions: [
      "Reinstall the version (so natives are extracted again).",
      "Update your graphics driver.",
      "Make sure you are using 64-bit Java (Settings → Java).",
    ],
  },
  stack_overflow: {
    title: "Stack overflow (0xC00000FD)",
    detail:
      "The process stack was exhausted; usually caused by a deeply recursive mod or a corrupt library.",
    suggestions: [
      "Disable the profile's mods one by one to find the culprit.",
      "Reinstall the version.",
    ],
  },
  normal: {
    title: "The game closed normally",
    detail: "The process exited without an error code.",
    suggestions: [],
  },
};

const TABLES: Record<Language, CrashTable> = { tr, en };

/** `unknown` teşhisinin ayrıntı satırı (çıkış kodu / sinyal). */
const unknownDetail = (language: Language, context?: CrashContext): string => {
  if (language === "en") {
    if (context?.exitCode != null) return `The process exited with code ${context.exitCode}.`;
    if (context?.signal != null) return `The process was terminated by signal ${context.signal}.`;
    return "The process exited for an unknown reason.";
  }

  if (context?.exitCode != null) return `Süreç çıkış kodu ${context.exitCode} ile sonlandı.`;
  if (context?.signal != null) return `Süreç sinyal ${context.signal} ile sonlandı.`;
  return "Süreç bilinmeyen nedenle sonlandı.";
};

const unknownText = (language: Language, context?: CrashContext): CrashText => {
  const quickExit = context?.durationMs != null && context.durationMs < QUICK_EXIT_MS;

  const suggestions =
    language === "en"
      ? [
          "Inspect the last lines in the game console; they usually show the real cause.",
          "Try reinstalling the version.",
          ...(quickExit
            ? ["The game closed in under 15 seconds; this usually indicates a startup error."]
            : []),
        ]
      : [
          "Oyun konsolundaki son satırları inceleyin; genellikle gerçek nedeni gösterir.",
          "Sürümü tekrar kurmayı deneyin.",
          ...(quickExit
            ? [
                "Oyun 15 saniyeden kısa sürede kapandı; bu genellikle başlangıç hatasına işaret eder.",
              ]
            : []),
        ];

  return {
    title:
      language === "en" ? "The game closed unexpectedly" : "Oyun beklenmedik şekilde kapandı",
    detail: unknownDetail(language, context),
    suggestions,
  };
};

/**
 * Çökme analizi için yerelleştirilmiş metni döndürür.
 *
 * - Bilinen kod → seçili dildeki metin
 * - `unknown` → dinamik ayrıntı (çıkış kodu/sinyal/süre)
 * - Tanınmayan kod ya da boş kod → Rust'ın Türkçe metinleri
 */
export const crashText = (
  language: Language,
  analysis: CrashAnalysis,
  context?: CrashContext,
): CrashText => {
  const code = analysis.code?.trim() ?? "";

  if (!code) {
    return {
      title: analysis.title,
      detail: analysis.detail,
      suggestions: analysis.suggestions,
    };
  }

  if (code === "unknown") {
    return unknownText(language, context);
  }

  const entry = TABLES[language][code] ?? TABLES.tr[code];

  if (!entry) {
    return {
      title: analysis.title,
      detail: analysis.detail,
      suggestions: analysis.suggestions,
    };
  }

  return entry;
};
