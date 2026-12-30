/**
 * MineForge — minimal Chrome DevTools Protocol (CDP) istemcisi.
 *
 * WebView2 `--remote-debugging-port` ile açıldığında uygulamayı gerçek
 * pencerede sürmek için kullanılır (bkz. `scripts/e2e/smoke.ps1`).
 *
 * Kullanım:
 *   node scripts/e2e/cdp.mjs info
 *   node scripts/e2e/cdp.mjs eval <dosya.js>      # ifade dosyasını çalıştırır
 *   node scripts/e2e/cdp.mjs shot <çıktı.png>     # ekran görüntüsü
 *   node scripts/e2e/cdp.mjs mouse x1,y1,x2,y2    # sürükle-bırak
 *
 * Ortam değişkeni: `MINEFORGE_CDP_PORT` (varsayılan 9222).
 *
 * Gereksinim: Node.js 22+ (global `WebSocket`). Node 20 ve altında bu API
 * tanımlı değildir; aşağıdaki kontrol net bir mesajla çıkar.
 */
import { readFileSync, writeFileSync } from "node:fs";

if (typeof WebSocket === "undefined") {
  console.error(
    `HATA: bu betik global WebSocket gerektirir (Node.js 22+). ` +
      `Çalışan sürüm: ${process.version}. ` +
      `Sürümü yükseltin veya Node 22 ile koşun.`,
  );
  process.exit(1);
}

const PORT = process.env.MINEFORGE_CDP_PORT ?? "9222";
const BASE = `http://127.0.0.1:${PORT}`;

const [, , cmd, arg] = process.argv;

const pages = await (await fetch(`${BASE}/json/list`)).json();

if (cmd === "info") {
  for (const page of pages) {
    console.log(`${page.id}\t${page.type}\t${page.url}\t${page.title}`);
  }
  process.exit(0);
}

const target = pages.find((page) => page.type === "page" && !page.url.startsWith("devtools://"));

if (!target) {
  console.error("Sayfa bulunamadı (uygulama açık mı?)");
  process.exit(1);
}

const ws = new WebSocket(target.webSocketDebuggerUrl);
let nextId = 0;
const pending = new Map();

const send = (method, params = {}) =>
  new Promise((resolve, reject) => {
    const id = ++nextId;
    pending.set(id, { resolve, reject });
    ws.send(JSON.stringify({ id, method, params }));
  });

ws.addEventListener("message", (event) => {
  const message = JSON.parse(event.data);

  if (!message.id || !pending.has(message.id)) return;

  const { resolve, reject } = pending.get(message.id);
  pending.delete(message.id);

  if (message.error) reject(new Error(JSON.stringify(message.error)));
  else resolve(message.result);
});

await new Promise((resolve) => ws.addEventListener("open", resolve));

const evaluate = async (expression) => {
  const result = await send("Runtime.evaluate", {
    expression,
    awaitPromise: true,
    returnByValue: true,
  });

  if (result.exceptionDetails) {
    console.error(
      "HATA:",
      JSON.stringify(result.exceptionDetails.exception ?? result.exceptionDetails),
    );
    process.exit(2);
  }

  const value = result.result?.value;

  return typeof value === "string" ? value : JSON.stringify(value, null, 1);
};

if (cmd === "eval") {
  console.log(await evaluate(readFileSync(arg, "utf8")));
}

if (cmd === "shot") {
  const result = await send("Page.captureScreenshot", { format: "png" });
  writeFileSync(arg, Buffer.from(result.data, "base64"));
  console.log(`ekran görüntüsü: ${arg}`);
}

if (cmd === "mouse") {
  // `x1,y1,x2,y2` — sürükle-bırak (pointer/mouse event'leri)
  const [x1, y1, x2, y2] = (arg ?? "0,0,0,0").split(",").map(Number);
  const steps = 8;

  await send("Input.dispatchMouseEvent", {
    type: "mousePressed",
    x: x1,
    y: y1,
    button: "left",
    clickCount: 1,
  });

  for (let step = 1; step <= steps; step += 1) {
    const ratio = step / steps;

    await send("Input.dispatchMouseEvent", {
      type: "mouseMoved",
      x: Math.round(x1 + (x2 - x1) * ratio),
      y: Math.round(y1 + (y2 - y1) * ratio),
      button: "left",
      buttons: 1,
    });
  }

  await send("Input.dispatchMouseEvent", {
    type: "mouseReleased",
    x: x2,
    y: y2,
    button: "left",
    clickCount: 1,
  });

  console.log(JSON.stringify({ ok: true, from: [x1, y1], to: [x2, y2] }));
}

ws.close();
