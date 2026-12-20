import assert from "node:assert/strict";
import {mkdirSync,writeFileSync} from "node:fs";
import {chromium} from "../../build/web-tools/node_modules/playwright/index.mjs";
import {origin,reader,median} from "./live-api.mjs";
import {call} from "./suite-api.mjs";
import {projections} from "./chart-api.mjs";
import {observeRenderer} from "./session.mjs";
import { byRole } from "./role.mjs";
const projection=await projections();
const channel=process.env.DISPATCH_BROWSER||"chrome";
const browser=await chromium.launch({headless:true,...(channel==="chromium"?{}:{channel})});
const page=await browser.newPage({viewport:{width:1440,height:900}});
const result={version:browser.version(),projection,apps:[]},errors=[];
const before=(await call("session",null,reader)).preferences;
const settings=(dataset,settings)=>call("preferences",{dataset,settings},reader);
await observeRenderer(page);
await page.addInitScript(({reader,origin})=>{
  if(location.origin===origin)sessionStorage.setItem("dispatch.session",reader);
  window.addEventListener("pointermove",()=>window.moveAt=performance.now(),true);
},{reader,origin});
page.on("pageerror",e=>errors.push(e.message));
page.on("response",r=>{if(r.status()>=400)errors.push(r.status()+" "+r.url())});
page.setDefaultTimeout(5500);
mkdirSync("output/playwright",{recursive:true});
const read=()=>page.evaluate(()=>window.readGrid());
const until=(test,arg)=>page.waitForFunction(test,arg,{timeout:8000});
const settle=async()=>page.waitForTimeout(260);
const shot=async name=>{await settle();await page.screenshot({path:"output/playwright/charts-"+name+".png"})};
const bounds=async (name,role="button")=>{
  await settle();
  const b=await byRole(page, role,{name,exact:true}).first().boundingBox();
  assert(b&&b.width>0&&b.height>0&&b.x>=-1&&b.x+b.width<=page.viewportSize().width+1,"Invalid bounds for "+name);
  return b;
};
const click=async name=>{
  const b=await bounds(name);
  await page.mouse.click(b.x+b.width/2,b.y+b.height/2);
};
const plot=async n=>bounds("Plot "+n+" "+(await read()).ui.layout.dashboard.panels[n-1].title,"group");
async function drag(b,from,to,dx=0,dy=0){
  await page.mouse.move(b.x+b.width*from,b.y+b.height/2);
  await page.mouse.down();
  await page.mouse.move(b.x+b.width*to+dx,b.y+b.height/2+dy,{steps:10});
  await page.mouse.up();
}
const ready=async()=>until(()=>{
  const s=window.readGrid?.();
  return s?.ui?.board?.generation&&s.ui.board.panels.every(p=>p.n>0)&&s.ui.board.revision===s.revision&&!s.ui.busy;
});
async function open(id,cpu=false){
  await page.goto(origin+"/apps.html?probe=1&app="+id+(cpu?"&renderer=cpu":""),{waitUntil:"domcontentloaded"});
  await page.waitForFunction(()=>window.readGrid?.()?.ui?.board?.generation,null,{timeout:30000});
  await ready();
  if(!cpu)await page.waitForFunction(()=>window.cpuFallback||["webgpu","webgl2"].includes(window.activeRenderer()),null,{timeout:90000});
  await settle();
}
const apply=()=>byRole(page, "button",{name:"Apply chart",exact:true}).click();
async function preset(n,label){
  const old=(await read()).ui.board.generation;
  await click("Configure chart "+n);
  await page.getByLabel("Preset",{exact:true}).selectOption({label});
  await apply();
  await until(({old,n,label})=>{
    const s=window.readGrid();
    return s.ui.board.generation>old&&s.ui.layout.dashboard.panels[n-1].title===label&&s.ui.board.panels[n-1].n>0;
  },{old,n,label});
  await plot(n);
}
async function measure(){
  const b=await plot(1);
  const latency=[],times=[];
  for(let i=1;i<50;i++){
    await page.mouse.move(b.x+(i+.5)*b.width/64,b.y+b.height*.42);
    await until(k=>window.readGrid().ui.board.panels[0].focus===k,i);
    const [at,start]=await page.evaluate(()=>[window.lastGridFrame,window.moveAt]);
    latency.push(at-start);times.push(at);
  }
  const deltas=times.slice(1).map((t,i)=>t-times[i]);
  const stats={renderer:await page.evaluate(()=>window.activeRenderer()),samples:latency.length,
    inputToDrawMs:median(latency),p95Ms:median(latency,.95),stepIntervalMs:median(deltas)};
  assert(stats.inputToDrawMs>0);
  // One synthetic move per animation callback. Count distinct completed Rune
  // snapshots. This measures update throughput, not monitor presentation.
  const sweep=await page.evaluate(async (b)=>{
    const canvas=document.elementFromPoint(b.x+b.width*.4,b.y+b.height*.4);
    if(!(canvas instanceof HTMLCanvasElement))throw Error("No chart canvas");
    const target=192,times=[],draws=[];
    for(let i=0;i<=target;i++){
      await new Promise(resolve=>requestAnimationFrame(resolve));
      if(i>=12){times.push(performance.now());draws.push(window.lastGridFrame)}
      if(i===target)break;
      const index=1+(i%60);
      canvas.dispatchEvent(new PointerEvent("pointermove",{bubbles:true,pointerType:"mouse",pointerId:1,isPrimary:true,
        clientX:b.x+(index+.5)*b.width/64,clientY:b.y+b.height*.42}));
    }
    return {times,draws};
  },b);
  const elapsed=sweep.times.at(-1)-sweep.times[0];
  const frames=new Set(sweep.draws).size-1;
  stats.sweep={inputs:sweep.times.length-1,frames,elapsedMs:Math.round(elapsed),
    drawsPerSecond:Math.round(frames*10000/elapsed)/10};
  assert(frames>0);
  console.log("Chart cursor",stats);
  return stats;
}
async function portfolio(){
  const s=await read();
  assert.equal(s.ui.board.sparks,16);
  assert.equal(s.ui.board.panels[0].n,64);
  result.primary=await measure();
  await click("Select ARC");
  await until(()=>window.readGrid().ui.board.panels[0].ticker==="ARC"&&window.readGrid().ui.board.panels[1].selected.length===1);
  await shot("holding");
  await drag(await plot(1),.17,.62);
  await until(()=>{const p=window.readGrid().ui.board.panels[0];return p.first>0&&p.end<64});
  const left=(await read()).ui.board.panels[0].first;
  await click("Pan right chart 1");
  await until(x=>window.readGrid().ui.board.panels[0].first>x,left);
  await click("Reset chart 1");
  await until(()=>window.readGrid().ui.board.panels[0].end===64);
  const hole=await plot(2);
  await page.mouse.click(hole.x+hole.width/2,hole.y+hole.height/2);await settle();
  assert.equal((await read()).ui.count,16);
  const x=hole.x+hole.width/2+hole.height*.25,y=hole.y+hole.height*.24;
  await page.mouse.move(x,y);await until(()=>window.readGrid().ui.board.panels[1].focus===0);
  await page.mouse.click(x,y,{delay:55});
  await until(()=>window.readGrid().ui.count===3&&!window.readGrid().ui.busy);
  assert((await read()).records.every(r=>r.values[2]==="Consumer"));
  await click("Clear");await until(()=>window.readGrid().ui.count===16);await ready();
  await page.mouse.move(x,y);
  await until(()=>window.readGrid().ui.board.panels[1].focus===0);
  await page.keyboard.press("Alt+ArrowRight");
  await until(()=>window.readGrid().ui.board.panels[1].focus===1);
  await page.keyboard.press("Alt+Enter");
  await until(()=>window.readGrid().query.filters[0]?.values[0]==="Energy"&&!window.readGrid().ui.busy);
  await click("Clear");await until(()=>window.readGrid().ui.count===16);await ready();
  await click("Dark");await shot("night");await click("Light");
  // Rune's DOM mirror omits non-focusable separators. Target the handles
  // next to the second plot and above the grid toolbar.
  const right=await plot(2);
  await drag({...right,x:right.x-19,width:0},.5,.5,-120);
  await until(()=>window.readGrid().ui.layout.dashboard.split<.5);
  const toolbar=await bounds("Charts");
  await drag({x:720,y:toolbar.y-26,width:0,height:0},.5,.5,0,56);
  await until(()=>window.readGrid().ui.layout.dashboard.height>280);
  await preset(1,"Daily performance");
  await page.waitForTimeout(650);
  await page.reload({waitUntil:"domcontentloaded"});await ready();
  const layout=(await read()).ui.layout.dashboard;
  assert(layout.height>280&&layout.split<.5&&layout.panels[0].kind==="area");
  await page.waitForTimeout(1100);
  await preset(1,"Trading volume");await preset(2,"Position size");await shot("treemap");
  await page.setViewportSize({width:390,height:805});await settle();
  await click("Switch chart 2");await until(()=>window.readGrid().ui.board.active===0);
  await shot("phone");await page.setViewportSize({width:1440,height:900});
  await settle();await page.keyboard.press("Control+Shift+d");
  await until(()=>!window.readGrid().ui.layout.dashboard.visible);
  await page.keyboard.press("Control+Shift+d");await ready();
}
async function inventory(){
  await preset(1,"Quantity distribution");
  const b=await plot(1);
  const bin=(await read()).charts.plots[0].points[2];
  await page.mouse.click(b.x+b.width*2.5/16,b.y+b.height*.8);
  await until(n=>window.readGrid().ui.count===n,bin.count);
  assert((await read()).records.every(r=>+r.values[5]>=+bin.key&&+r.values[5]<=+bin.end));
  await click("Clear");await until(()=>window.readGrid().ui.count===2500);
  await preset(2,"30-day turnover");
  await click("Configure chart 2");
  await page.getByLabel("Chart type",{exact:true}).selectOption("stacked");
  await page.getByLabel("Second value",{exact:true}).selectOption("cents");
  await apply();
  await page.getByText("Bars on one axis need matching units.",{exact:true}).waitFor();
  await page.getByLabel("Chart type",{exact:true}).selectOption("gauge");
  await page.getByLabel("Chart title",{exact:true}).fill("Turns by location");
  await apply();
  await until(()=>window.readGrid().ui.layout.dashboard.panels[1].kind==="gauge");
  await ready();await shot("gauge");
}
async function ledger(){
  await preset(1,"Open balance changes");await preset(2,"Debit and credit");await shot("waterfall");
  await drag(await plot(1),.22,.41);await click("Filter range chart 1");
  await until(()=>window.readGrid().ui.count<1200&&window.readGrid().ui.count>0);
  const s=await read();assert.equal(s.query.filters.length,2);
  assert(s.records.every(r=>r.values[1]>=s.query.filters[0].values[0]&&r.values[1]<=s.query.filters[1].values[0]));
}
try{
  for(const id of ["portfolio","inventory","crm","ledger","operations","dispatch"]){
    result.apps.push(id);await settings(id,{});await open(id);
    await plot(1);await plot(2);await shot(id);
    if(id==="portfolio")await portfolio();
    if(id==="inventory")await inventory();
    if(id==="ledger")await ledger();
    if(id==="crm"){
      await preset(1,"Win rate by company");await preset(2,"Opportunity mix");
      await preset(1,"Value vs. probability");await shot("bubble");
    }
    if(id==="operations"){
      await preset(1,"Service load");await preset(2,"Latency vs. errors");await shot("radar");
    }
    if(id==="dispatch"){
      assert.equal((await read()).charts.plots[1].points.reduce((n,p)=>n+p.count,0),1_000_000);
      await click("Filter Delayed in chart 2");
      await until(()=>window.readGrid().ui.count===179487);
    }
    console.log("Passed charts",id);
    await page.goto("about:blank");
  }
  await settings("portfolio",{});await open("portfolio",true);
  result.cpu=await measure();
  assert.equal(result.cpu.renderer,"cpu");
  assert.deepEqual(errors,[]);
  writeFileSync("build/chart-results.json",JSON.stringify(result,null,2)+"\n");
}catch(e){
  const view=await read().catch(()=>null);
  console.error("Failed in",result.apps.at(-1),view?.ui?.board,view?.ui?.intent,errors.slice(0,3));await shot("failed");throw e;
}finally{
  await browser.close();
  for(const id of result.apps)await settings(id,before[id]??{});
}
