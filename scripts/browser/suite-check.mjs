import assert from "node:assert/strict";
import {writeFileSync,mkdirSync,readFileSync} from "node:fs";
import {chromium} from "../../build/web-tools/node_modules/playwright/index.mjs";
import {origin,editor,reader,median} from "./live-api.mjs";
import {verify,call,rows,restore,checkExport} from "./suite-api.mjs";
import {observeRenderer} from "./session.mjs";
import { byRole } from "./role.mjs";

const report={};
const filters=await verify(report);
report.filtered=await checkExport(filters,(await call("query",filters)).summary.count);
report.full=await checkExport({dataset:"dispatch"},1_000_000);
const channel=process.env.DISPATCH_BROWSER||"chrome";
const browser=await chromium.launch({headless:true,...(channel==="chromium"?{}:{channel})});
report.version=browser.version();
const errors=[];
const user=await call("session");
const base=origin+"/apps.html?probe=1";
const restorePrefs=async app=>call("preferences",{dataset:app,settings:user.preferences[app]??{}});
mkdirSync("output/playwright",{recursive:true});
async function context(token){
  const page=await browser.newPage({viewport:{width:1440,height:900}});
  page.setDefaultTimeout(7000);
  await observeRenderer(page);
  if(token)await page.addInitScript(({token,origin})=>{if(location.origin===origin)sessionStorage.setItem("dispatch.session",token)},{token,origin});
  page.on("pageerror",e=>errors.push(e.message));
  page.on("response",r=>{if(r.status()>=400)errors.push(r.status()+" "+r.url())});
  return page;
}
const page=await context();
const read=()=>page.evaluate(()=>window.readGrid());
const wait=(check,arg)=>page.waitForFunction(check,arg,{timeout:12000});
const shot=async name=>{await page.waitForTimeout(350);await page.screenshot({path:"output/playwright/suite-"+name+".png"})};
const button=name=>byRole(page, "button",{name,exact:true}).first();
async function click(name,role="button"){
  await page.waitForTimeout(270);
  const l=byRole(page, role,{name,exact:true}).first();
  const b=await l.boundingBox();
  assert(b&&b.width>0&&b.x>=0&&b.x+b.width<=page.viewportSize().width+1,"clipped "+name);
  await page.mouse.click(b.x+b.width/2,b.y+b.height/2);
}
const dialog=byRole(page, "dialog");
const field=name=>dialog.getByLabel(name,{exact:true}).first();
async function save(label="Apply"){
  await dialog.getByRole("button",{name:label,exact:true}).last().click();
  await dialog.waitFor({state:"hidden"});
}
async function open(id,p=page){
  await p.goto(base+"&app="+id);
  await p.waitForFunction(()=>window.readGrid?.()?.ui?.loaded>0);
  await p.waitForFunction(()=>window.cpuFallback||["webgpu","webgl2","cpu"].includes(window.activeRenderer()));
  await p.waitForTimeout(1100);
  assert((await byRole(p, "grid").count())===1);
}
async function fixture(id,count,keys,test){
  const before=(await rows(id)).rows.slice(0,count);
  await call("preferences",{dataset:id,settings:{}});
  try{
    await open(id);
    await shot(id);
    await test(before);
  }catch(e){await shot("failed-"+id);console.log("Failed",id,await dialog.isVisible()?await dialog.innerText():"");throw e;}finally{
    await page.goto("about:blank");
    await restore(id,before,keys);
    await restorePrefs(id);
  }
  console.log(id,"passed");
}

async function startup(mode){
  const p=await context(reader);
  try{
    if(mode!=="auto")await p.addInitScript(()=>Object.defineProperty(navigator,"gpu",{value:undefined}));
    await p.addInitScript(()=>{
      if(PerformanceObserver.supportedEntryTypes.includes("element")){
        new PerformanceObserver(list=>{
          const item=list.getEntries().find(v=>v.identifier==="grid-preview");
          if(item)window.gridPreviewMs=item.renderTime;
        }).observe({type:"element",buffered:true});
      }
    });
    const dest=base+"&app=dispatch"+(mode==="webgl"?"&renderer=webgl":"");
    await p.goto(dest,{waitUntil:"domcontentloaded"});
    await p.waitForFunction(()=>window.readGrid?.()?.ui?.first==="SH-000000");
    if(mode!=="no-gpu")await p.waitForFunction(()=>window.cpuFallback||["webgpu","webgl2"].includes(window.activeRenderer()),null,{timeout:90000});
    const data=await p.evaluate(()=>({
      previewMs:window.gridPreviewMs||null,firstMs:Math.round(window.readGrid().firstDraw),renderer:window.activeRenderer(),readyMs:Math.round(performance.now()),
      modules:performance.getEntriesByType("resource").filter(r=>r.name.endsWith(".wasm")).map(r=>[new URL(r.name).pathname,r.encodedBodySize])
    }));
    assert.equal(data.modules.length,1);
    assert.equal(data.modules[0][0],mode==="webgl"?"/suite-webgl_bg.wasm":"/suite_bg.wasm");
    if(mode==="no-gpu")assert.equal(data.renderer,"cpu");
    if(mode==="auto"){
      const times=[];
      for(let i=0;i<3;i++){
        await p.reload({waitUntil:"domcontentloaded"});
        await p.waitForFunction(()=>window.readGrid?.()?.ui?.first==="SH-000000");
        times.push(await p.evaluate(()=>window.readGrid().firstDraw));
        await p.waitForTimeout(700);
      }
      data.reloadMedianMs=median(times);
    }
    return data;
  }finally{await p.close()}
}
try{
  report.cold=await startup("auto");
  const slow=await context(reader);
  let release;
  const hold=new Promise(resolve=>{release=resolve});
  await slow.route("**/*.wasm",async route=>{await hold;await route.continue()});
  try{
    await slow.goto(base+"&app=dispatch",{waitUntil:"domcontentloaded"});
    await slow.locator("#preview").getByText("SH-000000",{exact:true}).waitFor();
    assert.equal(await slow.locator("#preview button, #preview input").count(),0);
    release();
    await slow.waitForFunction(()=>window.readGrid?.()?.ui?.first==="SH-000000");
    assert.equal(await slow.locator("#preview").count(),0);
  }finally{release();await slow.close()}
  await page.goto(base);
  await page.getByLabel("Access key").fill(editor);
  await button("Continue").click();
  await page.locator("nav a").first().waitFor();
  assert.equal(await page.locator("nav a").count(),6);
  await shot("home");
  await page.locator('nav a[href*="app=dispatch"]').click();
  await wait(()=>window.readGrid?.()?.ui?.count===1000000);
  report.firstMs=Math.round((await read()).firstDraw);
  await page.waitForTimeout(1450);
  report.renderer=await page.evaluate(()=>window.activeRenderer());
  const mods=await page.evaluate(()=>performance.getEntriesByType("resource").filter(r=>r.name.endsWith(".wasm")).map(r=>r.encodedBodySize));
  assert.equal(mods.length,1);report.bytes=mods[0];
  await page.mouse.move(550,490);
  await page.mouse.wheel(0,5800);
  await wait(()=>{const s=window.readGrid().ui;return s.top>=150&&s.offset>0&&s.first&&!s.busy});
  await page.waitForTimeout(450);
  const {ui}=await read();
  assert.equal(ui.first,"SH-"+String(ui.top).padStart(6,"0"));
  assert.equal(ui.loaded,192);
  await page.mouse.wheel(0,-3400);
  await wait(()=>{const s=window.readGrid().ui; return s.offset===0&&s.top>0&&s.top<100&&!s.busy});
  const back=(await read()).ui;
  assert.equal(back.first,"SH-"+String(back.top).padStart(6,"0"));
  await click("Go to");await field("Row number").fill("1000000");await save("Go");
  await wait(()=>window.readGrid().ui.top>999900&&!!window.readGrid().ui.first);
  await button("Select SH-999999").waitFor({state:"attached"});
  report.jumpMs=await page.evaluate(()=>Math.round(performance.now()-window.pointerupAt));
  assert(report.jumpMs>0);
  report.lastWindow=(await read()).ui.offset;
  await shot("end");
  await click("Clear");await wait(()=>window.readGrid().ui.top===0&&!window.readGrid().ui.busy);
  const timings=[];
  for(let i=0;i<8;i++){
    await click("Freight","columnheader");
    await wait(desc=>{const m=window.readGrid();return m.query.sort[0]?.key==="cents"&&m.ui.sort[0]?.key==="cents"&&m.ui.sort[0].desc===desc&&m.ui.first===m.records[0].id&&!m.ui.busy&&
      (desc?Number(m.records[0].values[6])>870000:Number(m.records[0].values[6])===3000)},i%2===1);
    timings.push(await page.evaluate(()=>window.lastGridFrame-window.pointerupAt));
  }
  report.sortMedianMs=median(timings);report.sortP95Ms=median(timings,.95);
  report.memoryMiB=Math.round((await read()).bytes/1048576*10)/10;
  console.log("Dispatch measurements",report,timings);
  assert(report.memoryMiB<75&&report.sortMedianMs>0&&report.bytes>0);
  await fixture("inventory",2,["qty"],async before=>{
    const observer=await context(reader);
    try{
      await open("inventory",observer);await page.bringToFront();
      await click("Select SKU-00000");await click("Select SKU-00001");
      await wait(()=>window.readGrid().ui.selection.length===2);
      await click("Edit");await field("On hand").fill("82");await save("Save changes");
      await observer.waitForFunction(()=>window.readGrid().records[0].values[5]==="82");
      assert.equal((await rows("inventory")).rows[1].values[5],"82");
      await click("Scan SKU");await field("Scan or enter SKU").fill("SKU-00000");await save("Receive");
      await wait(()=>window.readGrid().ui.count===1&&window.readGrid().records[0].values[5]==="83");
      await click("History");await dialog.getByText(/SKU-00000/).first().waitFor();await save("Close");
      await click("Clear");await wait(()=>window.readGrid().ui.count===2500);
      await page.keyboard.press("Control+f");await field("Search records").fill("SKU-00002");await save();
      await wait(()=>window.readGrid().ui.count===1&&window.readGrid().ui.first==="SKU-00002");
    }finally{await observer.close()}
  });
  await fixture("crm",0,[],async()=>{
    await click("Select D-1000");await click("Related contacts");
    await wait(()=>window.readGrid().ui.count===20);
    assert((await read()).records.every(r=>r.values[2]==="Atlas Editions"));
    await click("Sort");await field("Column").selectOption("stage");
    await dialog.getByText("Add sort").click();
    await dialog.getByLabel("Column",{exact:true}).nth(1).selectOption("cents");
    await dialog.getByLabel("Direction").nth(1).selectOption("desc");await save();
    await wait(()=>window.readGrid().query.sort.length===2);
    await click("Columns");await field("Pinned columns from the left").selectOption("2");await save();
    await wait(()=>window.readGrid().ui.layout.pins===2);
    await click("Views");await field("View name").fill("Atlas pipeline");await save("Save current view");
    await page.reload();await wait(()=>window.readGrid?.()?.ui?.layout?.pins===2);
    await page.waitForTimeout(850);await click("Views");await save("Atlas pipeline");
    await wait(()=>window.readGrid().ui.count===20);
    await click("Group");await field("Subtotal by").selectOption("stage");await save();
    await wait(()=>window.readGrid().summary.buckets.length>1);
    await click("Subtotals");await dialog.locator("section button").first().click();
    await wait(()=>!!window.readGrid().query.expanded);
    const value=await read();
    assert.equal(value.ui.count,value.summary.buckets.find(g=>g.label===value.query.expanded).count);
    await click("Collapse");await wait(()=>window.readGrid().ui.count===20);
    const event=page.waitForEvent("download");await click("Export");await (await event).saveAs("build/suite-crm.csv");
    assert.equal(readFileSync("build/suite-crm.csv","utf8").trim().split("\n").length,21);
  });
  await fixture("ledger",2,["stage"],async()=>{
    assert.equal((await read()).summary.total,0);
    await click("Select JE-10000");await click("Select JE-10001");await click("Reconcile");
    await dialog.getByText(/Difference \$0.00/).waitFor();await save("Mark cleared");
    assert((await rows("ledger")).rows.slice(0,2).every(r=>r.values[4]==="Cleared"));
  });
  for(const id of ["portfolio","operations"])await fixture(id,16,id==="portfolio"?["cents"]:["qty","cents","base"],async()=>{
    if(id==="portfolio"){
      const row=await button("Select ARC").boundingBox();
      await page.mouse.dblclick(row.x+row.width+70,row.y+row.height/2,{delay:35});
      await dialog.getByText("Edit ARC",{exact:true}).waitFor();
      await dialog.getByRole("button",{name:"Cancel",exact:true}).click();
      await click("Deselect");
      await wait(()=>!window.readGrid().ui.selection.length);
    }
    const prior=(await read()).revision;
    await click(id==="portfolio"?"Live quotes":"Live metrics");
    await wait(rev=>window.readGrid().revision>rev,prior);
    await click("Pause feed");
    await wait(()=>{const s=window.readGrid();return !s.ui.busy&&s.revision===s.ui.board.revision});
    const live=await read();
    const latest=live.charts.plots[0].points.at(-1);
    if(id==="portfolio"){
      const holding=live.records.find(r=>r.id===live.ui.board.panels[0].ticker);
      assert.equal(latest.value,Number(holding.values[6])/100);
    }else{
      assert(live.ui.board.panels[0].n>=2);
      assert.equal(latest.value,live.summary.total);
    }
    await page.setViewportSize({width:390,height:805});
    await shot(id+"-phone");
    for(const label of ["Apps","Filter","Sort","Edit","Sign out"]){
      const b=await button(label).boundingBox();
      assert(b.x>=0&&b.x+b.width<=391,"Narrow layout "+label);
    }
    await page.setViewportSize({width:1440,height:900});
  });
  await open("portfolio");
  await page.route("**/api/grid/preferences",route=>route.abort());
  await click("Sign out");
  await page.getByLabel("Access key").waitFor();
  assert.equal(await page.evaluate(()=>sessionStorage.getItem("dispatch.session")),null);
  if(process.argv.includes("--fallbacks")){
    report.noGpu=await startup("no-gpu");
    report.webgl=await startup("webgl");
  }
  assert.deepEqual(errors,[]);
  console.log(report);
  writeFileSync("build/suite-results.json",JSON.stringify(report,null,2)+"\n");
  if(process.argv.includes("--strict"))assert(report.cold.firstMs<300&&report.cold.reloadMedianMs<120&&report.sortMedianMs<40&&report.memoryMiB<20&&report.bytes<3e6&&(!report.webgl||report.webgl.renderer==="webgl2"&&report.webgl.readyMs<3000));
} catch(e){
  console.error(errors.slice(0,4));await shot("error");throw e;
}finally{await browser.close()}
