import assert from "node:assert/strict";
import { open, percentile, round } from "./session.mjs";
import { byRole } from "./role.mjs";

export async function benchmark(env, rows, mode) {
  const { initial, page, read, until, click, done, binary } = await open(
    env, "rows=" + rows + (mode === "cpu" ? "&renderer=cpu" : ""), { noWebGPU: mode === "no-webgpu" });
  if (mode === "cpu") assert.equal(binary, "/app_bg.wasm");
  if (mode === "no-webgpu") assert.equal(binary, "/app-webgl_bg.wasm");
  assert.equal(initial.state.rows, rows);
  const rowCount = () => byRole(page, "row").count();
  const materialized = await rowCount();
  assert(materialized > 10 && materialized < 100);
  // The CPU canvas can be interactive long before WebGL2 compiles its pipelines.
  // Measure the selected renderer only after takeover or Rune's explicit fallback.
  if (mode !== "cpu") {
    await until(() => window.cpuFallback || ["webgpu", "webgl2"].includes(window.activeRenderer()),
      undefined, 90000);
  }
  const rendererObservedMs = await page.evaluate(() => performance.now());
  await page.waitForTimeout(1200);
  const renderer = await page.evaluate(() => window.activeRenderer());
  if (mode === "cpu") assert.equal(renderer, "cpu");
  if (mode === "no-webgpu") assert(["webgl2", "cpu"].includes(renderer));
  const steady = await read();
  await page.waitForTimeout(400);
  const idle = (await read()).drawn - steady.drawn;
  const topRow = () => byRole(page, "row").nth(1).innerText();
  const before = await topRow();
  await page.mouse.move(560, 420);
  await page.waitForTimeout(350);
  await read();
  for (let i = 0; i < 48; i++) await page.mouse.wheel(0, 102);
  await page.waitForTimeout(150);
  const { frames } = await read();
  assert.notEqual(await topRow(), before, "wheel did not move rows");
  assert(await rowCount() < 100);
  const intervals = frames.slice(1).map((t,i) => t - frames[i]);
  assert(intervals.length >= 8, "too few wheel draws");
  const press = key => page.keyboard.press(key);
  // Retain draw timestamps across polls. The DOM event and Rune callback use the same clock.
  await page.evaluate(() => {
    const report = window.readDispatch;
    window.draws = [];
    window.readDispatch = () => {
      const m = report();
      window.draws.push(...m.frames);
      return m;
    };
  });
  const elapsed = event => page.evaluate(name => {
    window.readDispatch();
    const start = window[name + "At"];
    return window.draws.find(t => t >= start) - start;
  }, event);
  await click("columnheader", "Freight");
  await until(() => document.querySelector('[role=columnheader][aria-sort=ascending]'));
  const sortMs = await elapsed("pointerup");
  assert.equal((await read()).state.cents, 3000);
  await click("columnheader", "Freight");
  await until(() => window.readDispatch().state.cents > 870000);
  const reverseMs = await elapsed("pointerup");
  await press("Control+f");
  await until(() => window.readDispatch().state.focus === "input");
  await page.keyboard.insertText("sh-00004");
  await until(() => window.readDispatch().state.rows === 10);
  const filterMs = await elapsed("beforeinput");
  await page.keyboard.insertText("2");
  await until(() => window.readDispatch().state.rows === 1);
  const refineMs = await elapsed("beforeinput");
  await page.waitForTimeout(600); // Let the animated return to row zero settle before hit testing.
  await click("gridcell", "SH-000042");
  await until(() => window.readDispatch().state.selected === "SH-000042");
  await press("F2");
  await until(() => window.readDispatch().state.focus === "input");
  await page.waitForTimeout(100);
  await press("Control+a");
  await page.keyboard.type("123");
  await press("Enter");
  await until(() => window.readDispatch().state.units === 123);
  const editMs = await elapsed("keydown");
  const timings = [sortMs, reverseMs, filterMs, refineMs, editMs];
  assert(timings.every(n => Number.isFinite(n) && n >= 0), JSON.stringify(timings));
  await done();
  return {
    rows, mode, renderer, binary, rendererObservedMs: round(rendererObservedMs), firstDrawMs: round(initial.firstMs), modelMs: round(initial.buildMs),
    linearMiB: round(steady.wasmBytes / 1048576), elements: initial.elements, materialized, idle,
    wheelDraws: frames.length, wheelP50Ms: percentile(intervals, .5), wheelP95Ms: percentile(intervals, .95),
    sortMs: round(sortMs), reverseMs: round(reverseMs), filterMs: round(filterMs),
    refineMs: round(refineMs), editMs: round(editMs),
  };
}
