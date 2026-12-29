/*
 * Senaryo 3 — "Sürüm ekle" modalı ve manifest listesi.
 *
 * Beklenen: modal açılır, Mojang manifesti gelir ve listede sürüm satırları
 * (`ul > li`) görünür. Ağ yoksa senaryo başarısız sayılır (manifest gerekli).
 */
(async () => {
  const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

  const homeButton = [...document.querySelectorAll("aside nav button")].find((button) =>
    /kütüphane|library/i.test(button.textContent),
  );
  homeButton?.click();
  await sleep(700);

  const addButton = [...document.querySelectorAll("button")].find((button) =>
    /sürüm ekle|add version/i.test(button.textContent),
  );

  if (!addButton) {
    return JSON.stringify({ ok: false, check: "version-modal", reason: "Sürüm ekle butonu yok" });
  }

  addButton.click();

  // Manifest ağdan gelir — en fazla ~25 sn bekle.
  let rows = 0;

  for (let attempt = 0; attempt < 50; attempt += 1) {
    await sleep(500);
    rows = document.querySelectorAll("div.fixed ul li").length;
    if (rows > 0) break;
  }

  const modalOpen = document.querySelectorAll("div.fixed").length > 0;

  // Modalı kapat (Escape)
  window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
  await sleep(400);

  return JSON.stringify({ ok: modalOpen && rows > 0, check: "version-modal", modalOpen, rows });
})()
