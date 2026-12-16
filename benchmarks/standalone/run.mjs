import { chromium } from "playwright";
import { writeFile } from "node:fs/promises";
import { cpus, platform, release } from "node:os";
import { strict as assert } from "node:assert";
import { serve } from "./serve.mjs";
import { manifest } from "./data.js";
import dependencies from "./package.json" with {type:"json"};

const trials = Number(process.argv[2] ?? 5);
if (!Number.isInteger(trials) || trials < 1) throw Error("Supply a positive integer");
const viewport = {width:1280,height:860};
const server = await serve();
const rows = manifest(100000);
const order = [...rows].sort((a,b)=>a.units-b.units);
const hits = rows.filter(r=>r.customer.includes("Off") && r.destination.includes("Port"));
const describe = arr => ({count:arr.length,firstId:arr[0].id,lastId:arr.at(-1).id});
const all = describe(rows), filtered = describe(hits), asc = describe(order), desc = describe([...order].reverse());
const round = n=>Math.round(n*10)/10;
const percentile = (values,p)=>[...values].sort((a,b)=>a-b)[Math.ceil(values.length*p)-1];
const median = arr=>{
  const a = [...arr].sort((x,y)=>x-y), i=a.length>>1;
  return a.length%2 ? a[i] : (a[i]+a[i-1])/2;
};
const result = {
  date:new Date().toISOString(),environment:{cpu:cpus()[0].model,os:platform()+" "+release(),
    node:process.version,viewport,dependencies:dependencies.dependencies,renderer:"Rune CPU"},
  all,filtered,asc,desc,runs:[]
};

async function memory(page,session) {
  await session.send("HeapProfiler.collectGarbage");
  const {usedSize} = await session.send("Runtime.getHeapUsage");
  const wasm = await page.evaluate(()=> (primaryGrid.wasmBytes || 0) + (window.peer?.wasmBytes || 0));
  return {heapMiB:round(usedSize/2**20),wasmMiB:round(wasm/2**20)};
}

async function wheel(page) {
  await page.mouse.move(310,348);
  await page.evaluate(()=> {
    window.times = [];
    requestAnimationFrame(function frame(t) {
      if (window.times) {
        window.times.push(t);
        requestAnimationFrame(frame);
      }
    });
  });
  for (let i=0;i<60;i++) await page.mouse.wheel(0,204);
  const times = await page.evaluate(()=> {
    const times = window.times;
    window.times = null;
    return times;
  });
  const gaps = times.slice(1).map((t,i)=>t-times[i]);
  assert(gaps.length > 10);
  // Both start on Units ascending. Each 204px pulse advances six 34px rows.
  await page.waitForTimeout(250);
  await page.mouse.click(103,237);
  await page.waitForFunction(()=> (primaryGrid.selection ?? primaryGrid.state.selected).length === 1);
  const id = await page.evaluate(()=> (primaryGrid.selection ?? primaryGrid.state.selected)[0]);
  assert.equal(id,order[360].id,"Scroll ended at the wrong row");
  return {p95FrameMs:round(percentile(gaps,.95)),frames:times.length,
    wheelMs:round(times.at(-1)-times[0]),over25Ms:gaps.filter(g=>g>25).length,selected:id};
}

function timings({stateMs,cellMs}) {
  return {state:round(stateMs),cell:round(cellMs)};
}

async function run(impl) {
  const browser = await chromium.launch();
  result.environment.chromium = browser.version();
  try {
    const page = await browser.newPage({viewport});
    page.setDefaultTimeout(15000);
    const errors = [];
    page.on("pageerror",e => errors.push(String(e)));
    page.on("response",r=> { if (!r.ok()) errors.push(r.status()+" "+r.url()); });
    page.on("console",m=> { if (m.type()==="error") errors.push(m.text()); });
    const session = await page.context().newCDPSession(page);
    server.requests.length = 0;
    async function boot(reload) {
      if (reload) await page.reload();
      else await page.goto(server.url+"?bench&impl="+impl);
      await page.waitForFunction(()=>!!window.boot || window.failure);
      return timings(await page.evaluate(()=> {
        if (window.failure) throw Error(window.failure);
        return window.boot;
      }));
    }
    const cold = await boot(false);
    const files = server.requests.splice(0);
    assert(files.length);
    const bytes = files.reduce((n,f)=>n+f.bytes,0);
    const brotli = files.reduce((n,f)=>n+f.transferred,0);
    const warm = await boot(true);
    const warmBytes = server.requests.reduce((n,f)=>n+f.transferred,0);
    const one = await memory(page,session);
    const operation = async (method,args,expected) =>
      timings(await page.evaluate(p=>window.measure(...p),[method,args,expected]));
    const filters=[], clears=[], sorts=[];
    for (let i=0;i<6;i++) {
      filters.push(await operation("search",["off port"],filtered));
      clears.push(await operation("search",[""],all));
    }
    for (let i=0;i<6;i++)
      sorts.push(await operation("sort",["units",i%2===0],i%2===0 ? desc : asc));
    const scroll = await wheel(page);
    const after = await memory(page,session);
    const second = await operation("second",[],all);
    const two = await memory(page,session);
    assert.equal(await page.evaluate(()=>primaryGrid.state.lastId),asc.lastId);
    assert.deepEqual(errors,[]);
    const summary = {bytes,brotli,warmBytes,p95FrameMs:scroll.p95FrameMs,
      jsMiB:one.heapMiB,wasmMiB:one.wasmMiB,afterJsMiB:after.heapMiB,afterWasmMiB:after.wasmMiB,
      twoJsMiB:two.heapMiB,twoWasmMiB:two.wasmMiB};
    for (const [label,values] of Object.entries({cold:[cold],warm:[warm],firstFilter:filters.slice(0,1),
      repeatFilter:filters.slice(1),clear:clears,firstSort:sorts.slice(0,1),reverse:sorts.slice(1),second:[second]})) {
      for (const [key,suffix] of [["state","Ms"],["cell","CellMs"]]) {
        summary[label+suffix] = round(median(values.map(x=>x[key])));
      }
    }
    result.runs.push({impl,summary,filters,clears,sorts,scroll});
    console.log(impl,JSON.stringify(summary));
  } finally { await browser.close(); }
}

try {
  for (let n=0;n<trials;n++) {
    for (const impl of n%2 ? ["ag","rune"] : ["rune","ag"]) await run(impl);
  }
  result.medians = {};
  for (const impl of ["rune","ag"]) {
    const runs = result.runs.filter(x=>x.impl===impl);
    result.medians[impl] = Object.fromEntries(Object.keys(runs[0].summary)
      .map(k=>[k,round(median(runs.map(x=>x.summary[k])))]));
  }
  console.table(Object.fromEntries(Object.keys(result.medians.rune).map(k=>[k,{rune:result.medians.rune[k],ag:result.medians.ag[k]}])));
  if (process.argv[3]) await writeFile(process.argv[3],JSON.stringify(result,null,2)+"\n");
} finally { server.close(); }
