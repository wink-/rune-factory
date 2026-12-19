import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFile, readdir, mkdir } from "node:fs/promises";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { byRole } from "./session.mjs";

const playwright = process.env.RF_PLAYWRIGHT
  ? pathToFileURL(resolve(process.env.RF_PLAYWRIGHT))
  : new URL("../../build/web-tools/node_modules/playwright/index.mjs", import.meta.url);
const { chromium } = await import(playwright.href);
const bundle = new URL("../../build/trade-log/", import.meta.url);
const evidence = new URL("../../output/playwright/trade-log/", import.meta.url);
const types = { html: "text/html", js: "text/javascript", wasm: "application/wasm", ttf: "font/ttf" };

const files = new Map();
async function load(dir, prefix = "") {
  for (const entry of await readdir(dir, { withFileTypes: true })) {
    const path = prefix + entry.name;
    if (entry.isDirectory()) {
      await load(new URL(entry.name + "/", dir), path + "/");
      continue;
    }
    const contentType = types[entry.name.split(".").pop()];
    if (contentType && entry.isFile()) {
      files.set("/" + path, [contentType, await readFile(new URL(entry.name, dir))]);
    }
  }
}
await load(bundle);
await mkdir(evidence, { recursive: true });
const server = createServer((request, response) => {
  const pathname = new URL(request.url, "http://localhost").pathname;
  const file = files.get(pathname === "/" ? "/index.html" : pathname);
  if (!file) return response.writeHead(pathname === "/favicon.ico" ? 204 : 404).end();
  const [type, contents] = file;
  response.writeHead(200, { "Content-Type": type }).end(contents);
});
await new Promise((ok, fail) => server.once("error", fail).listen(0, "127.0.0.1", ok));
const url = "http://127.0.0.1:" + server.address().port + "/";

async function check(browser, { width, touch, light }) {
  const page = await browser.newPage({
    viewport: { width, height: 690 },
    hasTouch: touch,
    isMobile: touch,
    reducedMotion: touch ? "reduce" : "no-preference",
  });
  page.setDefaultTimeout(8000);
  const errors = [];
  const modules = [];
  page.on("pageerror", error => errors.push(String(error)));
  page.on("console", message => {
    if (message.type() === "error") errors.push(message.text());
  });
  page.on("response", response => {
    if (response.url().endsWith(".wasm")) {
      modules.push([response.status(), response.headers()["content-type"]]);
    }
  });
  const role = (name, accessibleName) => byRole(page, name, { name: accessibleName });
  const popup = () => role("dialog", "Trade dates");
  const trigger = () => role("button", /^Trade dates:/);
  const day = (month, date) => role("gridcell", new RegExp(month + " " + date + "\\b"));
  async function point(locator) {
    await locator.waitFor();
    const box = await locator.boundingBox();
    assert(box && box.width > 0 && box.height > 0, "Control must have bounds");
    assert(box.x >= -1 && box.x + box.width <= width + 1 &&
           box.y >= -1 && box.y + box.height <= 691, JSON.stringify(box));
    return [box.x + box.width / 2, box.y + box.height / 2];
  }
  async function tap(locator) {
    const [x, y] = await point(locator);
    if (touch) await page.touchscreen.tap(x, y);
    else await page.mouse.click(x, y);
  }
  async function focus(name) {
    await page.waitForFunction(expected => {
      const active = document.activeElement;
      const target = document.getElementById(active?.getAttribute("aria-activedescendant")) || active;
      return target?.getAttribute("aria-label")?.includes(expected);
    }, name);
  }
  async function showCount(n) {
    await page.getByText(n + " of 6 trades", { exact: true }).first().waitFor();
  }
  async function enter(label, value) {
    await tap(role("textbox", label));
    await page.keyboard.press("ControlOrMeta+a");
    await page.keyboard.type(value);
  }

  try {
    await page.goto(url + (light ? "?theme=light" : ""));
    await trigger().waitFor();
    assert.deepEqual(modules, [[200, "application/wasm"]]);
    await showCount(6);
    await tap(trigger());
    await popup().waitFor();
    assert.equal(await trigger().getAttribute("aria-expanded"), "true");
    await Promise.all([point(role("textbox", "Start date")), point(role("textbox", "End date")),
      point(role("grid", /February 2024/)), point(role("button", "Apply"))]);

    if (touch) {
      await tap(role("button", "This month"));
      await role("status").filter({ hasText: "Selected 2024-02-01 through 2024-02-29." }).waitFor();
      await page.screenshot({ path: resolve("output/playwright/trade-log/light-touch.png") });
      await showCount(6);
      await tap(role("button", "Apply"));
      await popup().waitFor({ state: "hidden" });
      await showCount(3);
      await tap(trigger());
      await tap(role("button", "Clear"));
      await showCount(3);
      await tap(role("button", "Apply"));
      await showCount(6);

      await tap(trigger());
      await tap(day("February", 29));
      await tap(day("March", 1));
      await role("status").filter({ hasText: "Selected 2024-02-29 through 2024-03-01." }).waitFor();
      await tap(role("button", "Apply"));
      await showCount(2);
    } else {
      await focus("February 29");
      await page.keyboard.press("ArrowLeft");
      await focus("February 28");
      await page.keyboard.press("Enter");
      await page.keyboard.press("Escape");
      await popup().waitFor({ state: "hidden" });
      await focus("Trade dates");
      await page.keyboard.press("Enter");
      await popup().waitFor();

      await enter("Start date", "2023-12-29");
      await enter("End date", "2024-02-30");
      await tap(role("button", "Apply"));
      await byRole(page, "alert").filter({ hasText: "Enter a real end date" }).waitFor();
      await showCount(6);
      await enter("End date", "2024-02-29");
      await role("status").filter({ hasText: "Selected 2023-12-29 through 2024-02-29." }).waitFor();
      await page.screenshot({ path: resolve("output/playwright/trade-log/dark-wide.png") });
      await tap(role("button", "Apply"));
      await showCount(5);
      await tap(trigger());
      await tap(role("button", "Last 7 days"));
      await tap(role("button", "Cancel"));
      await showCount(5);
    }
    assert.deepEqual(errors, []);
    console.log(`${width}x690 ${light ? "light" : "dark"} ${touch ? "emulated touch" : "mouse and keyboard"}: loaded WASM and verified range interactions`);
  } catch (error) {
    await page.screenshot({ path: resolve("output/playwright/trade-log/failure.png") });
    console.error((await page.locator("body").ariaSnapshot()).slice(0, 2600));
    console.error(errors);
    throw error;
  } finally {
    await page.close();
  }
}

let browser;
try {
  browser = await chromium.launch();
  await check(browser, { width: 1040, touch: false, light: false });
  await check(browser, { width: 360, touch: true, light: true });
} finally {
  await browser?.close();
  server.close();
}
