/*
 * Senaryo 5 — Güncelleme kontrolü uygulamayı çökertmiyor.
 *
 * Beklenen: "Güncelleme kontrol et" tıklanır; ağ hata verse ya da uygulama
 * güncel olsa da arayüz yanıt verir (gövde metni hâlâ dolu, sayfa canlı).
 */
(async () => {
  const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

  const settingsButton = [...document.querySelectorAll("aside nav button")].find((button) =>
    /ayar|setting/i.test(button.textContent),
  );
  settingsButton?.click();
  await sleep(700);

  const checkButton = [...document.querySelectorAll("button")].find((button) =>
    /güncelleme kontrol et|check for updates/i.test(button.textContent),
  );

  if (!checkButton) {
    return JSON.stringify({ ok: false, check: "updater-safe", reason: "kontrol butonu yok" });
  }

  checkButton.click();
  await sleep(3000);

  const text = document.body.innerText;
  const responsive = await Promise.race([
    Promise.resolve().then(() => true),
    sleep(2000).then(() => false),
  ]);

  return JSON.stringify({
    ok: responsive && text.length > 200 && /güncelleme|update/i.test(text),
    check: "updater-safe",
    textLength: text.length,
  });
})()
