import assert from "node:assert/strict";
import { chromium } from "../../build/web-tools/node_modules/playwright/index.mjs";
import { mkdirSync } from "node:fs";
import { serve } from "./serve.mjs";

export const round = n => Math.round(n * 10) / 10;
// Rune exposes each control once in its semantic accessibility mirror. At Rune d8452f85 the focus proxy
// (id rune-focus-*) also carries the focused control's role and name, so a role query finds that control
// twice. Role queries leave the proxies out, and keep matching the page's own elements.
export const byRole = (page, ...args) =>
  page.getByRole(...args).and(page.locator(':not([id^="rune-focus-"])'));
export function percentile(numbers, fraction) {
  const sorted = [...numbers].sort((a,b) => a-b);
  assert(sorted.length > 0, "No samples");
  return round(sorted[Math.ceil(sorted.length * fraction) - 1]);
}
export async function run(task, options = {}) {
  mkdirSync("output/playwright", { recursive: true });
  const { server, url, bytes } = await serve();
  let browser;
  try {
    browser = await chromium.launch({ headless: true, ...options });
    return await task({ browser, url, bytes });
  } finally {
    try {
      await browser?.close();
    } finally {
      server.close();
    }
  }
}

export async function observeRenderer(page) {
  await page.addInitScript(() => {
    const get = HTMLCanvasElement.prototype.getContext;
    const types = new WeakMap();
    HTMLCanvasElement.prototype.getContext = function(type, ...args) {
      const result = get.call(this, type, ...args);
      if (result) types.set(this, type);
      return result;
    };
    window.addEventListener("runegpufallback", () => { window.cpuFallback = true; });
    window.activeRenderer = () => document.querySelector("canvas[data-rune-cpu]")
      ? "cpu" : types.get(document.querySelector("canvas[data-rune-canvas]"));
    for (const event of ["keydown", "pointerup", "beforeinput", "wheel"]) {
      window.addEventListener(event, () => { window[event + "At"] = performance.now(); },
        { capture: true, passive: true });
    }
  });
}

export async function open({ browser, url }, params, options = {}) {
  const { noWebGPU, ...context } = options;
  const page = await browser.newPage({
    viewport: { width: 1280, height: 800 },
    permissions: ["clipboard-read", "clipboard-write"], ...context,
  });
  if (noWebGPU) {
    await page.addInitScript(() => Object.defineProperty(navigator, "gpu", { value: undefined }));
  }
  const errors = [];
  page.on("pageerror", e => errors.push(String(e)));
  page.on("console", m => {
    if (m.type() === "error") errors.push(m.text());
    if (process.env.WEB_TRACE) console.log(m.type(), m.text().slice(0, 240));
  });
  page.on("response", r => {
    if (r.status() >= 400) errors.push(r.status() + " " + r.url());
    if (r.url().endsWith(".wasm") && r.headers()["content-type"] !== "application/wasm")
      errors.push("Bad WASM MIME type");
  });
  await observeRenderer(page);
  const read = () => page.evaluate(() => window.readDispatch());
  async function until(predicate, arg, timeout = 12000) {
    try {
      await page.waitForFunction(predicate, arg, { timeout });
    } catch (e) {
      const actual = await page.evaluate(() => window.readDispatch?.()?.state);
      throw new Error([predicate, JSON.stringify(actual), ...errors, e.message].join("\n"));
    }
  }
  await page.goto(url + "?probe=1&" + params, { waitUntil: "domcontentloaded" });
  await until(() => window.readDispatch?.().drawn > 0, undefined, 30000);
  const initial = await read();
  const binaries = await page.evaluate(() => performance.getEntriesByType("resource")
    .filter(e => e.name.endsWith(".wasm")).map(e => new URL(e.name).pathname));
  assert.equal(binaries.length, 1, "Expected one WASM download: " + binaries);
  const snapshot = await page.locator("body").ariaSnapshot();
  assert.match(snapshot, /grid "Shipments"/);
  // Use the accessible mirror to locate the hit point, then deliver real input to the canvas.
  async function click(role, name) {
    const box = await byRole(page, role, { name, exact: true }).first().boundingBox({ timeout: 3000 });
    assert(box, "Missing bounds for " + name);
    await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
  }
  async function done() {
    await page.close();
    assert.deepEqual(errors, []);
  }
  return { page, read, until, click, initial, done, binary: binaries[0] };
}
