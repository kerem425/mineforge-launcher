/*
 * Senaryo 2 — Dil TR ↔ EN geçişi + localStorage kalıcılığı.
 *
 * Beklenen: Ayarlar → English seçilince sidebar "Library" gösterir,
 * `localStorage["mineforge.language"] === "en"` ve `<html lang="en">` olur;
 * tekrar Türkçe'ye dönünce "Kütüphane" görünür.
 */
(async () => {
  const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

  const navButton = (needle) =>
    [...document.querySelectorAll("aside nav button")].find((button) =>
      button.textContent.trim().toLowerCase().includes(needle),
    );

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

  const sidebarEn = (document.querySelector("aside")?.innerText ?? "").includes("Library");
  const stored = localStorage.getItem("mineforge.language");
  const langAttr = document.documentElement.lang;

  const turkishButton = [...document.querySelectorAll("button")].find((button) =>
    button.textContent.trim().endsWith("Türkçe"),
  );

  turkishButton?.click();
  await sleep(800);

  const sidebarTr = (document.querySelector("aside")?.innerText ?? "").includes("Kütüphane");

  return JSON.stringify({
    ok: sidebarEn && stored === "en" && langAttr === "en" && sidebarTr,
    check: "language",
    sidebarEn,
    stored,
    langAttr,
    sidebarTr,
  });
})()
