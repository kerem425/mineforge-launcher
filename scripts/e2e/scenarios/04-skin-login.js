/*
 * Senaryo 4a — Çevrimdışı giriş + SkinPreview ölçümü.
 *
 * Beklenen: (giriş yoksa) çevrimdışı giriş yapar, SkinPreview görünür ve
 * sürükleme koordinatları (`drag`) döner. Açı `window.__skinBefore`'e yazılır.
 */
(async () => {
  const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

  const usernameInput = document.querySelector("#offline-username");

  if (usernameInput) {
    const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set;
    setter.call(usernameInput, "SmokeTester");
    usernameInput.dispatchEvent(new Event("input", { bubbles: true }));
    await sleep(200);

    usernameInput.closest("form")?.querySelector('button[type="submit"]')?.click();
    await sleep(1800);
  }

  const skin = document.querySelector('[role="img"][aria-label*="cilt"], [role="img"][aria-label*="skin"]');

  if (!skin) {
    return JSON.stringify({ ok: false, check: "skin-drag", reason: "SkinPreview görünmedi" });
  }

  const inner = skin.querySelector("div");

  if (!inner) {
    return JSON.stringify({ ok: false, check: "skin-drag", reason: "SkinPreview iç öğesi yok" });
  }

  const match = /rotateY\((-?[\d.]+)deg\)/.exec(inner.style.transform ?? "");

  window.__skinBefore = match ? Number(match[1]) : 0;

  const rect = skin.getBoundingClientRect();
  const centerX = Math.round(rect.left + rect.width / 2);
  const centerY = Math.round(rect.top + rect.height / 2);

  return JSON.stringify({
    ok: true,
    check: "skin-login",
    before: window.__skinBefore,
    drag: `${centerX - 40},${centerY},${centerX + 40},${centerY}`,
  });
})()
