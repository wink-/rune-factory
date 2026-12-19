import assert from "node:assert/strict";
import { open } from "./session.mjs";
import { byRole } from "./role.mjs";

export async function interactions(env) {
  const { page, until, click, initial, read, done } = await open(env, "rows=100000", { hasTouch: true });
  const press = key => page.keyboard.press(key);
  const button = name => click("button", name);
  const shot = async name => {
    // Capture after Rune's focus, hover and layout transitions have finished.
    await page.waitForTimeout(420);
    await page.screenshot({ path: "output/playwright/" + name + ".png" });
  };
  assert.equal(initial.state.total, 100000);
  await until(() => window.cpuFallback || ["webgpu", "webgl2"].includes(window.activeRenderer()),
    undefined, 90000);
  await page.waitForTimeout(1000);
  const renderer = await page.evaluate(() => window.activeRenderer());
  console.log("Checking interaction on " + renderer);
  await shot("dispatch");
  await click("gridcell", "SH-000000");
  await until(() => window.readDispatch().state.selected === "SH-000000");
  await press("End");
  await until(() => window.readDispatch().state.selected === "SH-099999");
  await byRole(page, "gridcell", { name: "SH-099999", exact: true }).waitFor({ timeout: 4000 });
  await press("Control+f");
  await until(() => window.readDispatch().state.focus === "input");
  await page.keyboard.insertText("MONTRÉAL");
  await until(() => {
    const n = window.readDispatch().state.rows;
    return n > 0 && n < 100000;
  });
  assert(await byRole(page, "gridcell", { name: "Montréal" }).count() > 0);
  for (const query of ["off port", "  PORT   Off  "]) {
    await press("Control+a");
    await page.keyboard.type(query);
    await until(() => window.readDispatch().state.rows === 1212);
    assert.equal((await read()).state.first, "SH-000010");
  }
  await page.keyboard.type(" impossible");
  await until(() => window.readDispatch().state.rows === 0);
  await press("Control+a");
  await page.keyboard.type("SH-000042");
  await until(() => window.readDispatch().state.rows === 1);
  await page.waitForTimeout(750); // Finish the animated scroll from the final row.
  await click("gridcell", "SH-000042");
  await until(() => window.readDispatch().state.selected === "SH-000042");
  await press("Control+c");
  await until(async () => (await navigator.clipboard.readText()).includes("SH-000042"));
  const tsv = await page.evaluate(() => navigator.clipboard.readText());
  assert.match(tsv, /SH-000042\tLinden & Co\.\tBoston\tGround\tIn transit\t256\t\$4975\.62/);
  assert.equal(tsv.trim().split("\n").length, 2);
  await press("F2");
  await until(() => window.readDispatch().state.focus === "input");
  await press("Control+a");
  await page.keyboard.type("0");
  await press("Enter");
  await until(() => window.readDispatch().state.message === "Enter 1 to 9999 units");
  assert.equal((await read()).state.units, 256);
  await press("Control+a");
  await page.keyboard.type("123");
  await press("Enter");
  await until(() => window.readDispatch().state.units === 123);
  await press("Control+Shift+f");
  await until(() => window.readDispatch().state.rows === 100000);
  await press("Control+Shift+p");
  await until(() => window.readDispatch().state.commands);
  await press("Escape");
  await until(() => !window.readDispatch().state.commands);
  await press("Control+Shift+k");
  await until(() => window.readDispatch().state.settings);
  await page.waitForTimeout(300);
  await button("Shortcut for Find rows");
  await until(() => window.readDispatch().state.focus === "record-grid.search");
  await press("Control+j");
  await until(() => window.readDispatch().state.searchKey === "Ctrl+J");
  await press("Escape");
  await until(() => !window.readDispatch().state.settings);
  // Reload with a hidden field and a customized shortcut. The query and sample edits are temporary.
  await button("Columns");
  await button("Hide Service");
  const serviceToggle = label => byRole(page, "button", {name: label + " Service", exact: true});
  await serviceToggle("Show").waitFor({timeout: 4000});
  await page.reload({ waitUntil: "domcontentloaded" });
  await until(() => window.readDispatch?.().state?.searchKey === "Ctrl+J");
  await page.waitForTimeout(1200);
  await button("Columns");
  await serviceToggle("Show").waitFor({timeout: 4000});
  await button("Reset columns");
  await serviceToggle("Hide").waitFor({timeout: 4000});
  await press("Escape");
  await serviceToggle("Hide").waitFor({state:"hidden",timeout: 4000});
  await press("Control+j");
  await until(() => window.readDispatch().state.focus === "input");
  await page.keyboard.type("SH-000042");
  await until(() => window.readDispatch().state.rows === 1);
  assert.equal((await read()).state.units, 256, "Sample edits must reset on reload");
  await press("Control+Shift+f");
  await until(() => window.readDispatch().state.rows === 100000);
  await button("Pin first");
  await byRole(page, "button", { name: "Unpin first" }).waitFor({ timeout: 3000 });
  await button("Roomy");
  await byRole(page, "button", { name: "Compact" }).waitFor({ timeout: 3000 });
  await button("Dark");
  await until(() => window.readDispatch().state.dark);
  await shot("dispatch-dark");
  await page.mouse.move(4, 4);
  await page.setViewportSize({ width: 390, height: 780 });
  await until(() => document.querySelector("[data-rune-canvas]").clientWidth === 390);
  // Canvas CSS updates before the accessibility mirror finishes its responsive layout.
  const light = byRole(page, "button", { name: "Light", exact: true });
  await until(el => el.getBoundingClientRect().right <= 390, await light.elementHandle({ timeout: 3000 }));
  await page.waitForTimeout(700);
  const toggle = await light.boundingBox({ timeout: 3000 });
  assert(toggle && toggle.x > 0 && toggle.x + toggle.width <= 390);
  await page.touchscreen.tap(toggle.x + toggle.width / 2, toggle.y + toggle.height / 2);
  await until(() => !window.readDispatch().state.dark);
  await shot("dispatch-narrow");
  for (const name of ["Keyboard shortcuts", "Commands", "Columns", "Unpin first", "Copy rows"]) {
    const b = await byRole(page, "button", { name, exact: true }).boundingBox({ timeout: 3000 });
    assert(b && b.x >= 0 && b.x + b.width <= 391, name + " clipped");
  }
  await done();
  return renderer;
}

export async function apiCheck(env) {
  // Exercise the same URL contract a Laravel route can serve, including the non-instrumented loader.
  const page = await env.browser.newPage();
  const errors = [];
  page.on("pageerror", e => errors.push(String(e)));
  const url = env.url + "?source=api";
  await page.goto(url);
  // Match the other cold WASM starts. Capture the loader and renderer failure
  // if the browser never presents the first authorized row.
  try {
    await byRole(page, "gridcell", { name: "WH-012", exact: true }).waitFor({ timeout: 30000 });
  } catch (error) {
    const status = await page.locator("#boot").allTextContents();
    throw new Error([error.message, ...status, ...errors].join("\n"), { cause: error });
  }
  const tree = await page.locator("body").ariaSnapshot();
  assert.match(tree, /North Loop/);
  assert.match(tree, /\$142\.35/);
  assert.match(tree, /2 of 2 rows/);
  assert.equal(await page.evaluate(() => typeof window.readDispatch), "undefined");
  await page.route("**/api/shipments", route => route.fulfill({ json: [{ id: "bad" }] }));
  await page.reload();
  await byRole(page, "status").filter({ hasText: "Could not open the shipment snapshot" })
    .waitFor({ timeout: 12000 });
  assert.equal(await byRole(page, "grid").count(), 0);
  await page.close();
  assert.deepEqual(errors, []);
  console.log("Verified snapshot loading and malformed response handling");
}
