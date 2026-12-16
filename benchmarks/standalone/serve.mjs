import { build } from "esbuild";
import { createServer } from "node:http";
import { readFile, readdir } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { extname, join } from "node:path";
import { brotliCompressSync, constants } from "node:zlib";

const mime = {".html":"text/html", ".ttf":"font/ttf", ".js":"text/javascript", ".wasm":"application/wasm"};
export async function serve(port = 0) {
  const files = new Map();
  function add(path, bytes) {
    const br = brotliCompressSync(bytes, {params: {[constants.BROTLI_PARAM_QUALITY]: 9}});
    files.set(path, {bytes,br});
  }
  const root = process.env.GRID_DIR || fileURLToPath(new URL("../../build/grid-element",import.meta.url));
  for (const file of await readdir(root,{recursive:true})) {
    if (mime[extname(file)]) add("/grid/" + file.replaceAll("\\","/"),await readFile(join(root,file)));
  }
  for (const file of ["host.html","host.js","data.js"])
    add("/" + file, await readFile(new URL(file,import.meta.url)));
  for (const file of ["report.html","results.json"])
    add("/" + file, await readFile(new URL(file,import.meta.url)));
  const bundle = await build({entryPoints:[fileURLToPath(new URL("./ag-entry.js",import.meta.url))],
    format:"esm",bundle:true,minify:true,write:false,define:{"process.env.NODE_ENV":'"production"'}});
  add("/ag.js",bundle.outputFiles[0].contents);

  const requests = [];
  const server = createServer((req,res) => {
    const path = new URL(req.url,"http://localhost").pathname;
    const key = path === "/" ? "/host.html" : path;
    const file = files.get(key);
    if (!file) { res.writeHead(404).end(); return; }
    const br = /\bbr\b/.test(req.headers["accept-encoding"] ?? "");
    const body = br ? file.br : file.bytes;
    if (key.startsWith("/grid/") || key === "/ag.js") {
      requests.push({key,bytes:file.bytes.length,transferred:body.length});
    }
    res.writeHead(200,{"Content-Type":mime[extname(key)] ?? "application/json","Content-Length":body.length,
      "Cache-Control":key === "/host.html" ? "no-store" : "public,max-age=3600",
      "Vary":"Accept-Encoding",...(br && {"Content-Encoding":"br"})});
    res.end(body);
  });
  await new Promise((resolve,reject) => server.on("error",reject).listen(port,"127.0.0.1",resolve));
  return {url:"http://127.0.0.1:" + server.address().port + "/",requests,
    close() { server.close(); server.closeAllConnections(); }};
}

if (import.meta.main) {
  const {url} = await serve(Number(process.argv[2] || 18759));
  console.log(url);
}
