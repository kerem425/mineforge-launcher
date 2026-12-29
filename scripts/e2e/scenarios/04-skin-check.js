/*
 * Senaryo 4b — Sürükleme sonrası cilt açısı değişti mi?
 *
 * `smoke.ps1` bu senaryodan önce `cdp.mjs mouse <drag>` çalıştırır.
 */
(async () => {
  const skin = document.querySelector('[role="img"][aria-label*="cilt"], [role="img"][aria-label*="skin"]');

  if (!skin) {
    return JSON.stringify({ ok: false, check: "skin-drag", reason: "SkinPreview yok" });
  }

  const inner = skin.querySelector("div");
  const match = /rotateY\((-?[\d.]+)deg\)/.exec(inner?.style.transform ?? "");
  const after = match ? Number(match[1]) : 0;
  const before = Number(window.__skinBefore ?? 0);

  return JSON.stringify({
    ok: Math.abs(after - before) > 1,
    check: "skin-drag",
    before,
    after,
  });
})()
