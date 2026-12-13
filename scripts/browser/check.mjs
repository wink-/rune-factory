import assert from "node:assert/strict";
import { writeFileSync } from "node:fs";
import { run } from "./session.mjs";
import { benchmark } from "./bench.mjs";
import { interactions, apiCheck } from "./interactions.mjs";

const [channel = "chromium", runs = "1", million = "False"] = process.argv.slice(2);
const sizes = [1000, 10000, 100000];
if (million.toLowerCase() === "true") sizes.push(1000000);
await run(async env => {
  const version = env.browser.version();
  const samples = [];
  console.log(channel, version, env.bytes);
  const interactionRenderer = await interactions(env);
  await apiCheck(env);
  const cases = sizes.map(n => [n, "auto"]);
  cases.push([100000, "cpu"], [100000, "no-webgpu"]);
  for (const [n, mode] of cases) {
    for (let i = 0; i < Number(runs); i++) {
      const m = await benchmark(env, n, mode);
      // Gate correctness and virtualization. Milliseconds vary with the host and the GPU.
      assert.equal(m.elements, samples[0]?.elements ?? m.elements, "View tree grew with dataset size");
      assert(m.idle <= 2, "Grid continued to redraw while idle");
      samples.push(m);
      console.log(JSON.stringify(m));
    }
  }
  const report = { channel, version, wasmBytes: env.bytes, interactionRenderer, samples };
  const path = "build/web-results-" + channel + ".json";
  writeFileSync(path, JSON.stringify(report, null, 2) + "\n");
  console.log("Browser checks passed. See " + path);
}, channel === "chromium" ? {} : { channel });
