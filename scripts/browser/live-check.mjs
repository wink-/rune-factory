import { chromium } from "../../build/web-tools/node_modules/playwright/index.mjs";
import assert from "node:assert/strict";
import { mkdirSync,writeFileSync } from "node:fs";
import { origin,editor,reader,contract,page as query,restore,loadTest,searchTest,median } from "./live-api.mjs";
import { observeRenderer } from "./session.mjs";
import { byRole } from "./role.mjs";

mkdirSync("output/playwright",{recursive:true});
await contract();
const report={rows:1000000,concurrency:await loadTest(),search:await searchTest()};
const channel=process.env.DISPATCH_BROWSER || "chrome";
const browser=await chromium.launch({headless:true,...(channel==="chromium"?{}:{channel})});
const errors=[];
async function previewCheck(){
  const p=await browser.newPage({viewport:{width:1440,height:900}});
  // Hold the module until after the authorized preview has presented.
  let release;
  const wait=new Promise(resolve=>{release=resolve;});
  await p.route("**/*.wasm",async route=>{await wait;await route.continue();});
  try{
    await p.goto(origin+"/?probe=1",{waitUntil:"domcontentloaded"});
    const input=p.getByLabel("Access key");
    const submit=byRole(p, "button",{name:"Open manifest"});
    await input.fill("invalid");
    await submit.click();
    await p.locator("output").filter({hasText:"valid access key"}).waitFor({timeout:5000});
    assert.equal(await p.locator("#opening tbody tr").count(),0);
    await input.fill(reader);
    await submit.click();
    await p.locator("#opening").getByText("SH-000000").waitFor({timeout:5000});
    await p.screenshot({path:"output/playwright/live-preview.png"});
    release();
    await p.waitForFunction(()=>window.readLive?.()?.drawn>0);
    assert.equal(await p.locator("#opening").count(),0);
  } finally {
    release();
    await p.close();
  }
}
// Use an isolated browser context with a pre-existing session to exclude time typing a key.
async function startup(mode="auto") {
  const p=await browser.newPage({viewport:{width:1440,height:900}});
  await observeRenderer(p);
  await p.addInitScript(({reader,origin,mode})=>{
    if(location.origin===origin) sessionStorage.setItem("dispatch.session",reader);
    if(mode==="no-webgpu") Object.defineProperty(navigator,"gpu",{value:undefined});
    if(PerformanceObserver.supportedEntryTypes.includes("element")){
      new PerformanceObserver(entries=>{
        const entry=entries.getEntries().find(e=>e.identifier==="first-shipment");
        if(entry)window.firstShipment=entry.renderTime;
      }).observe({type:"element",buffered:true});
    }
  },{reader,origin,mode});
  const modules=[];
  p.on("response",r=>{if(r.url().endsWith(".wasm"))modules.push(r);});
  await p.goto(origin+"/?probe=1"+(mode==="cpu"?"&renderer=cpu":""),{waitUntil:"domcontentloaded"});
  await p.waitForFunction(()=>window.readLive?.()?.drawn>0);
  const draw=await p.evaluate(()=>window.readLive().firstMs);
  if(mode!=="cpu") {
    await p.waitForFunction(()=>window.cpuFallback || ["webgpu","webgl2"].includes(window.activeRenderer()),null,{timeout:90000});
  }
  const renderer=await p.evaluate(()=>window.activeRenderer());
  const readyMs=await p.evaluate(()=>Math.round(performance.now()*10)/10);
  assert.equal(modules.length,1);
  const headers=modules[0].headers();
  assert.equal(headers["content-type"],"application/wasm");
  assert.equal(headers["content-encoding"],"br");
  const bytes=await p.evaluate(()=>performance.getEntriesByType("resource").find(e=>e.name.endsWith(".wasm")).encodedBodySize);
  assert(bytes>0);
  if(mode==="cpu")assert.equal(renderer,"cpu");
  if(mode==="no-webgpu")assert(["webgl2","cpu"].includes(renderer));
  const module=new URL(modules[0].url()).pathname;
  if(mode==="no-webgpu")assert.equal(module,"/app-webgl_bg.wasm");
  const previewMs=await p.evaluate(()=>window.firstShipment || null);
  assert.equal(await p.locator("#opening").count(),0);
  await p.close();
  return {renderer,module,bytes,previewMs,drawMs:Math.round(draw*10)/10,readyMs};
}
async function open(key) {
  const p=await browser.newPage({viewport:{width:1440,height:900},permissions:["clipboard-read","clipboard-write"]});
  await observeRenderer(p);
  p.on("pageerror",e=>errors.push(e.message));
  p.on("response",r=>{if (r.status()>=400)errors.push(r.url()+" "+r.status())});
  const read=()=>p.evaluate(()=>window.readLive?.());
  async function until(fn, arg){
    try {await p.waitForFunction(fn,arg,{timeout:12000});}
    catch(e){
      const s=await read();
      console.log("Expected",fn.toString(),arg,"Actual",s?.meta,s?.ui,s?.state,errors);
      await p.screenshot({path:"output/playwright/live-error.png"});
      throw e;
    }
  }
  await p.goto(origin+"/?probe=1");
  assert.match(await p.locator("body").ariaSnapshot(),/Access key/);
  await p.getByLabel("Access key").fill(key);
  await byRole(p, "button",{name:"Open manifest"}).click();
  await until(()=>window.readLive?.()?.meta?.connected && window.readLive().drawn>0);
  await p.waitForFunction(()=>window.cpuFallback || ["webgpu","webgl2"].includes(window.activeRenderer()),null,{timeout:90000});
  await p.waitForTimeout(1200);
  const click=async(name,role="button",n=1)=>{
    // Hit the painted canvas only after animated panel and pin transitions settle.
    await p.waitForTimeout(role==="columnheader"?120:370);
    const loc=byRole(p, role,{name,exact:true}).first();
    const b=await loc.boundingBox({timeout:5000});
    assert(b && b.x>=0 && b.x+b.width<=p.viewportSize().width+1,"Missing or clipped "+name);
    await p.mouse.click(b.x+b.width/2,b.y+b.height/2,{clickCount:n});
  };
  return {p,read,until,click};
}
const original=(await query()).rows.slice(0,2);
try{
  report.fresh=await startup();
  report.newContext=await startup();
  if(process.argv.includes("--fallbacks")){
    report.cpu=await startup("cpu");
    report.fallback=await startup("no-webgpu");
  }
  await previewCheck();
  const {p,read,until,click}=await open(editor);
  report.renderer=await p.evaluate(()=>window.activeRenderer());
  const press=key=>p.keyboard.press(key);
  const shot=async name=>{await p.waitForTimeout(450);await p.screenshot({path:"output/playwright/live-"+name+".png"});};
  const start=await read();
  assert.equal(start.ids.length,100);
  report.version=browser.version();
  report.linearMiB=Math.round(start.bytes/1048576*10)/10;
  report.elements=start.elements;
  assert(report.linearMiB < 75);
  await shot("manifest");
  await click("Next");
  await until(()=>window.readLive().ids[0]==="SH-000100");
  await click("Previous");
  await until(()=>window.readLive().ids[0]==="SH-000000");
  const a=original[0], b=original[1];
  await click("Units for "+a.id+", "+a.units);
  await until(()=>window.readLive().ui.range?.left===5);
  await press("Shift+ArrowRight");
  await press("Shift+ArrowDown");
  await until(()=>window.readLive().ui.range?.right===6 && window.readLive().ui.range?.bottom===1);
  await shot("range");
  await press("Control+c");
  await until(async()=> (await navigator.clipboard.readText()).includes("\t$"));
  assert.equal((await p.evaluate(()=>navigator.clipboard.readText())).trim().split("\n").length,2);
  await p.evaluate(()=>navigator.clipboard.writeText("87\t31.00\n0\t12.50"));
  await press("Control+v");
  await until(()=>window.readLive().meta.error);
  assert.equal((await query()).rows[0].units,a.units);
  const other=await open(reader);
  assert.equal((await other.read()).meta.editor,false);
  await p.bringToFront();
  await p.evaluate(()=>navigator.clipboard.writeText("87\t31.00\n99\t12.50"));
  await press("Control+v");
  await until(()=>window.readLive().state.units===87 && !window.readLive().meta.busy);
  assert.equal((await query()).rows[1].cents,1250);
  await other.until(()=>window.readLive().state.units===87);
  await other.p.close();
  await click("Undo");
  await until(n=>window.readLive().state.units===n&&!window.readLive().meta.busy,a.units);
  await click("Redo");
  await until(()=>window.readLive().state.units===87&&!window.readLive().meta.busy);
  await press("Control+z");
  await until(n=>window.readLive().state.units===n&&!window.readLive().meta.busy,a.units);
  console.log("Range, clipboard, validation, cross-session SSE, undo and redo passed");
  const target="Units for "+a.id+", "+a.units;
  await click(target,"button",2);
  await until(()=>window.readLive().ui.editing);
  await press("Control+a");await p.keyboard.type("121");await press("Enter");
  await until(()=>window.readLive().state.units===121&&!window.readLive().meta.busy);
  assert.equal((await query()).rows[0].units,121);
  await click("Undo");
  await until(n=>window.readLive().state.units===n&&!window.readLive().meta.busy,a.units);
  await click(target);
  await until(()=>window.readLive().ui.selected==="SH-000000");
  await click("Freeze row");
  await until(()=>window.readLive().meta.pins.length===1);
  await click("Next");
  await until(()=>window.readLive().ids[0]==="SH-000100");
  assert.equal((await read()).meta.pins[0].id,a.id);
  await click("Unfreeze "+a.id);
  await until(()=>!window.readLive().meta.pins.length);
  await click("Pin first");
  await until(()=>window.readLive().ui.layout.pin_first);
  await click("Fields");
  await click("Delivery");
  await until(()=>window.readLive().ui.layout.hidden.includes("mode"));
  await click("Views");
  await click("Save view");
  await p.getByLabel("Name",{exact:true}).fill("Freight audit");
  await byRole(p, "button",{name:"Save",exact:true}).click();
  await until(()=>window.readLive().meta.views.includes("Freight audit"));
  await click("Default view");
  await until(()=>!window.readLive().ui.layout.pin_first&&!window.readLive().meta.busy);
  await click("Views");await click("Freight audit");
  await until(()=>window.readLive().ui.layout.pin_first && !window.readLive().meta.busy);
  await click("Group");
  await until(()=>window.readLive().meta.groups.length===4);
  await shot("groups");
  await click("Delivered");
  await until(()=>window.readLive().meta.filter==="Delivered"&&!window.readLive().meta.busy);
  await click("Delivered ×");
  await until(()=>!window.readLive().meta.filter&&!window.readLive().meta.busy);
  await click("Export");
  for(const [label,ext] of [["CSV","csv"],["Excel","xlsx"]]){
    const download=p.waitForEvent("download",{timeout:5000});
    await click(label);
    await (await download).saveAs("build/live-shipments."+ext);
  }
  await click("Export");
  console.log("Inline edit, frozen row, column groups, pinned column, saved view, aggregation and downloads passed");
  await press("Control+f");
  await until(()=>window.readLive().ui.typing);
  await p.keyboard.type("No matching shipment");
  await until(()=>window.readLive().ids.length===0 && !window.readLive().meta.busy);
  await press("Control+a");
  await p.keyboard.type("SH-999999");
  await until(()=>window.readLive().ids.length===1&&window.readLive().ids[0]==="SH-999999");
  await press("Control+Shift+f");
  await until(()=>window.readLive().ids.length===100);
  await p.evaluate(()=>addEventListener("pointerup",()=>{window.lastUp=performance.now();},true));
  const times=[];
  for(let n=0;n<10;n++){
    const desc=n%2===1;
    await click("Freight","columnheader");
    await until(reverse=>{
      const live=window.readLive();
      return live.ui.layout.sort?.[0]==="charge" && live.ui.layout.sort[1]===reverse &&
        !live.meta.busy && (reverse ? live.state.cents>870000 : live.state.cents===3000);
    },desc);
    times.push(await p.evaluate(()=>window.readLive().state.at-window.lastUp));
  }
  report.sortMedianMs=median(times);
  report.sortP95Ms=median(times,.95);
  const top=()=>byRole(p, "row").nth(1).innerText();
  const before=await top();
  await p.mouse.move(670,430);
  await p.waitForTimeout(400);await read();
  for(let i=0;i<32;i++) await p.mouse.wheel(0,78);
  await p.waitForTimeout(180);
  const {frames,bytes}=await read();
  assert.notEqual(await top(),before);
  report.afterScrollMiB=Math.round(bytes/1048576*10)/10;
  assert(report.afterScrollMiB<75);
  assert(frames.length>10);
  const gaps=frames.slice(1).map((t,i)=>t-frames[i]);
  report.scrollMedianMs=median(gaps);report.scrollP95Ms=median(gaps,.95);
  await p.setViewportSize({width:390,height:800});
  await shot("phone");
  for(const name of ["Group","Views","Export","Sign out","Refresh","Columns"]){
    const b=await byRole(p, "button",{name,exact:true}).first().boundingBox({timeout:2000});
    assert(b.x>=0&&b.x+b.width<=391,name+" clipped");
  }
  await p.setViewportSize({width:1440,height:900});
  const firstDraw=[];
  for(let n=0;n<3;n++){
    await p.reload({waitUntil:"domcontentloaded"});
    await until(()=>window.readLive?.()?.drawn>0);
    const metrics=await read();
    firstDraw.push(metrics.firstMs);
    assert(metrics.meta.views.includes("Freight audit"));
    await p.waitForTimeout(650);
  }
  report.authenticatedReloadMedianMs=median(firstDraw);
  await click("Sign out");await p.getByLabel("Access key").waitFor({timeout:5000});
  assert.deepEqual(errors,[]);
  writeFileSync("build/live-results.json",JSON.stringify(report,null,2)+"\n");
  console.log(report);
  for(const n of [report.fresh.drawMs,report.sortMedianMs,report.scrollMedianMs,report.authenticatedReloadMedianMs]){
    assert(Number.isFinite(n)&&n>0,"Missing measurement");
  }
  if(process.argv.includes("--strict")){
    assert([report.fresh,report.fallback].filter(Boolean).every(run=>run.bytes<4_000_000),"WASM download reached 4 MB");
    assert(report.fresh.drawMs < 400 && report.authenticatedReloadMedianMs < 400,"First draw reached 400 ms");
    assert(report.sortMedianMs < 150,"Median freight sort reached 150 ms");
    assert(report.scrollMedianMs <= 16.7,"Median wheel draw interval exceeded 16.7 ms");
  }
} finally {
  await browser.close();
  await restore(original);
}
