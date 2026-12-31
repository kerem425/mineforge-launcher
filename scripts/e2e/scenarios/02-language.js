/*
 * Senaryo 2 — Dil TR ↔ EN geçişi + localStorage kalıcılığı.
 *
 * Beklenen: Ayarlar → English seçilince sidebar "Library" gösterir,
 * `localStorage["mineforge.language"] === "en"` ve `<html lang="en">` olur;
 * tekrar Türkçe'ye dönünce "Kütüphane" görünür.
 *
 * Not: Sidebar etiketleri CSS `text-transform: uppercase` ile BIOS-görünüm
 * kazandığı için `innerText` "KÜTÜPHANE" / "LIBRARY" döner → karşılaştırma
 * büyük/küçük harf duyarsız yapılır.
 */
(async () => {
  const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

  const navButton = (needle) =>
    [...document.querySelectorAll("aside nav button")].find((button) =>
      button.textContent.trim().toLowerCase().includes(needle),
    );

  const asideText = () => (document.querySelector("aside")?.innerText ?? "").toLowerCase();

  const settingsButton = navButton("ayar") ?? navButton("setting");

  if (!settingsButton) {
    return JSON.stringify({ ok: false, check: "language", reason: "ayarlar butonu yok" });
  }

  settingsButton.click();
  await sleep(700);

  const englishButton = [...document.querySelectorAll("button")].find((button) =>
    button.textContent.trim().endsWith("English"),
  );

  if (!englishButton) {
    return JSON.stringify({ ok: false, check: "language", reason: "English butonu yok" });
  }

  englishButton.click();
  await sleep(800);

  const sidebarEn = asideText().includes("library");
  const stored = localStorage.getItem("mineforge.language");
  const langAttr = document.documentElement.lang;

  const turkishButton = [...document.querySelectorAll("button")].find((button) =>
    button.textContent.trim().endsWith("Türkçe"),
  );

  turkishButton?.click();
  await sleep(800);

  const sidebarTr = asideText().includes("kütüphane");

  return JSON.stringify({
    ok: sidebarEn && stored === "en" && langAttr === "en" && sidebarTr,
    check: "language",
    sidebarEn,
    stored,
    langAttr,
    sidebarTr,
  });
})()
