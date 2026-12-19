// Run against the extracted release files or the public Pages URL.
import assert from "node:assert/strict";
import { mkdirSync, readFileSync } from "node:fs";
import { join, extname } from "node:path";
import { chromium } from "../../build/web-tools/node_modules/playwright/index.mjs";
import { byRole } from "./session.mjs";

const site=process.argv[2];
assert(site, "Pass the gallery directory or its public URL");
const local=!site.startsWith("https://");
const base=new URL(local ? "http://127.0.0.1/rune-factory/" : site);
const browser=await chromium.launch({headless:true});
try {
  const page=await browser.newPage({viewport:{width:1280,height:900}});
  const errors=[];
  page.on("pageerror", e=>errors.push(e.message));
  page.on("response", r=>{if(r.status()>=400 && !r.url().endsWith("favicon.ico")) errors.push(r.status()+" "+r.url())});
  if(local){
    const types={".js":"text/javascript",".wasm":"application/wasm",".ttf":"font/ttf",".html":"text/html"};
    await page.route("**/*", route=>{
      const url=new URL(route.request().url());
      const relative=url.pathname.slice(base.pathname.length)+(url.pathname.endsWith("/")?"index.html":"");
      if(url.origin!==base.origin || !url.pathname.startsWith(base.pathname) || !/^[\w./-]+$/.test(relative) || relative.includes(".."))
        return route.fulfill({status:404});
      try {
        return route.fulfill({body:readFileSync(join(site,relative)),contentType:types[extname(relative)]});
      } catch {
        return route.fulfill({status:404});
      }
    });
  }
  await page.goto(base.href);
  const input=byRole(page, "searchbox");
  await input.fill("Combobox");
  await input.press("Enter");
  assert.equal(new URL(page.url()).hash,"#preferences");
  await byRole(page, "button",{name:"confirm",exact:true}).click();
  await page.locator("#preview").evaluate(img=>img.decode());
  assert.match(await page.locator("#preview").getAttribute("alt"),/confirm scene/);
  assert.match(await page.locator("#layout").textContent(),/button/);
  assert.match(await page.locator("#code").textContent(),/fn /);
  await input.fill("");
  mkdirSync("output/playwright",{recursive:true});
  await page.screenshot({path:"output/playwright/gallery.png"});
  await page.setViewportSize({width:390,height:800});
  assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
  await page.screenshot({path:"output/playwright/gallery-mobile.png"});
  await page.setViewportSize({width:1280,height:900});
  await byRole(page, "link",{name:/live grid/}).click();
  await byRole(page, "gridcell",{name:"SH-000000",exact:true}).waitFor({timeout:60000});
  await page.keyboard.press("Control+f");
  await page.keyboard.type("off port");
  for(const id of ["SH-000000","SH-000001"]) {
    await byRole(page, "gridcell",{name:id,exact:true}).waitFor({state:"hidden",timeout:10000});
  }
  await byRole(page, "gridcell",{name:"SH-000010",exact:true}).waitFor({timeout:10000});
  await page.keyboard.press("Control+a");
  await page.keyboard.type("SH-000042");
  await byRole(page, "gridcell",{name:"SH-000042",exact:true}).waitFor();
  await byRole(page, "gridcell",{name:"SH-000000",exact:true}).waitFor({state:"hidden"});
  assert.deepEqual(errors,[]);
  console.log("Gallery passed search, scene preview, mobile width and filtering in the live WASM grid.");
} finally { await browser.close(); }
