/*
 * Senaryo 1 — Ana sayfa render.
 *
 * Beklenen: gövde metni yeterince uzun (arayüz gerçekten çizilmiş).
 */
(async () => {
  const textLength = document.body.innerText.length;
  const hasSidebar = (document.querySelector("aside")?.innerText ?? "").length > 10;

  return JSON.stringify({
    ok: textLength > 200 && hasSidebar,
    check: "home-render",
    textLength,
    hasSidebar,
  });
})()
