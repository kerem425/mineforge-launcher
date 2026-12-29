/**
 * Rust uyarı notlarının (`Notice`) yerelleştirilmesi.
 *
 * Rust her uyarıda `key` (i18n anahtarı), `params` (yer tutucu değerleri —
 * anahtarda `{0}`, `{1}` …) ve Türkçe `message` (yedek) gönderir. Arayüz
 * anahtarı çevirir; bulunamazsa `message` metnine düşer.
 */
import type { Notice } from "@/types";

export type NoticeTranslator = (
  key: string,
  params?: Record<string, string | number>,
) => string;

/** Uyarı metnini seçili dilde üretir. */
export const noticeText = (t: NoticeTranslator, notice: Notice): string => {
  if (!notice.key) return notice.message;

  // `params` dizisi `{0}`, `{1}` … yer tutucularına eşlenir.
  const params: Record<string, string> = {};

  notice.params.forEach((value, index) => {
    params[String(index)] = value;
  });

  const text = t(notice.key, params);

  // `translate()` bilinmeyen anahtarda anahtarın kendisini döndürür.
  return text === notice.key ? notice.message : text;
};
