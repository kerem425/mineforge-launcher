/*
 * Senaryo 6 — Ayarlar → Sistem tepsisi anahtarı.
 *
 * Beklenen: anahtar (`role="switch"`, erişilebilir adı "Sistem tepsisi" /
 * "System tray") bulunur, tıklanınca `aria-checked` değişir ve ipucu metni
 * yeni duruma göre güncellenir. Anahtar iki kez tıklanarak başlangıç
 * durumuna geri döndürülür (build sırasında kullanıcının ayarı bozulmasın).
 */
(async () => {
  const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

  const navButton = (needle) =>
    [...document.querySelectorAll("aside nav button")].find((button) =>
      button.textContent.trim().toLowerCase().includes(needle),
    );

  const settingsButton = navButton("ayar") ?? navButton("setting");

  if (!settingsButton) {
    return JSON.stringify({ ok: false, check: "tray-switch", reason: "ayarlar butonu yok" });
  }

  settingsButton.click();
  await sleep(700);

  const findSwitch = () =>
    [...document.querySelectorAll('button[role="switch"]')].find((button) =>
      /sistem tepsisi|system tray/i.test(button.getAttribute("aria-label") ?? ""),
    );

  const toggle = findSwitch();

  if (!toggle) {
    return JSON.stringify({ ok: false, check: "tray-switch", reason: "tepsi anahtari yok" });
  }

  const before = toggle.getAttribute("aria-checked");
  toggle.click();
  await sleep(700);

  const afterFirst = findSwitch()?.getAttribute("aria-checked");

  // Başlangıç durumuna geri al (iki kez tıklama: toggle → geri toggle).
  findSwitch()?.click();
  await sleep(700);

  const restored = findSwitch()?.getAttribute("aria-checked");

  return JSON.stringify({
    ok: before !== afterFirst && restored === before,
    check: "tray-switch",
    before,
    afterFirst,
    restored,
  });
})()
