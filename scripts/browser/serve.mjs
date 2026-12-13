// Static preview for the browser build. Keep the binary, JS glue, fonts and snippets together.
import { createServer } from "node:http";
import { readFileSync, readdirSync } from "node:fs";
import { extname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { gzipSync } from "node:zlib";

const root = fileURLToPath(new URL("../../build/web-grid/", import.meta.url));
const mime = {
  ".wasm": "application/wasm", ".js": "text/javascript", ".html": "text/html",
  ".ttf": "font/ttf", ".txt": "text/plain",
};
export async function serve(port = 0) {
  const files = new Map();
  function load(dir = "") {
    for (const entry of readdirSync(join(root, dir), { withFileTypes: true })) {
      const name = dir + entry.name;
      if (entry.isDirectory()) load(name + "/");
      if (!entry.isFile() || !mime[extname(name)]) continue;
      const raw = readFileSync(join(root, name));
      files.set("/" + name, { raw, gzip: gzipSync(raw), type: mime[extname(name)] });
    }
  }
  load();
  const bytes = {};
  for (const name of ["app", "app-webgl"]) {
    const wasm = files.get("/" + name + "_bg.wasm");
    if (!wasm) throw new Error("Run scripts/build-web.ps1 first");
    bytes[name] = { raw: wasm.raw.length, gzip: wasm.gzip.length };
  }
  // A host only needs a same-origin route returning these typed fields.
  const shipments = JSON.stringify([
    { id: "WH-012", client: "North Loop", destination: "Montréal", mode: "Air",
      status: "In transit", units: 12, cents: 14235 },
    { id: "WH-034", client: "Pine Street", destination: "Detroit", mode: "Ground",
      status: "Delivered", units: 87, cents: 9300 },
  ]);
  const server = createServer((req, res) => {
    const path = req.url.split("?")[0];
    if (path === "/api/shipments") {
      return res.writeHead(200, { "Content-Type": "application/json", "Cache-Control": "no-store" })
        .end(shipments);
    }
    const file = files.get(path === "/" ? "/index.html" : path);
    if (!file) return res.writeHead(path === "/favicon.ico" ? 204 : 404).end();
    const gzip = /\bgzip\b/.test(req.headers["accept-encoding"] || "");
    const data = gzip ? file.gzip : file.raw;
    res.setHeader("Content-Type", file.type);
    res.setHeader("Cache-Control", "no-cache");
    res.setHeader("Vary", "Accept-Encoding");
    if (gzip) res.setHeader("Content-Encoding", "gzip");
    res.setHeader("Content-Length", data.length);
    res.end(data);
  });
  await new Promise((ok, fail) => server.once("error", fail).listen(port, "127.0.0.1", ok));
  const url = "http://127.0.0.1:" + server.address().port + "/";
  return { server, url, bytes };
}
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const { url } = await serve(Number(process.argv[2] ?? 8088));
  console.log("Dispatch is available at " + url + " (Ctrl+C to stop)");
}
