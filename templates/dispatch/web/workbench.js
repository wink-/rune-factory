import {analytics} from "./analytics.js";
import {initialLayout} from "./chart-options.js";
import {el,panel,inDialog,raw} from "./panels.js";

const $=id=>document.getElementById(id);
const params=new URL(location.href).searchParams;
const inspect=params.get("inspect")==="1";
const session="dispatch.session",app=params.get("app");
let key=sessionStorage.getItem(session);
const sleep=ms=>new Promise(resolve=>setTimeout(resolve,ms));
function logout(){sessionStorage.removeItem(session);location.replace("./apps.html")}
$("logout").onclick=logout;
async function request(path,body,signal){
  const headers={Authorization:"Bearer "+key};
  if(body) headers["Content-Type"]="application/json";
  const r=await fetch("./api/grid/"+path,{method:body?"POST":"GET",headers,signal,cache:"no-store",mode:"same-origin",body:body?JSON.stringify(body):undefined});
  if(!r.ok){
    if(r.status===401){
      sessionStorage.removeItem(session);
      if(!$("boot"))logout();
    }
    const data=await r.json().catch(()=>null);
    throw Error(data?.error||"Request failed ("+r.status+")");
  }
  return r;
}
async function call(...args){return (await request(...args)).json()}
const icons={
  portfolio:["#12745d","M3 19h18M4 15l6-6 4 3 6-8m-6 0h6v6"],
  inventory:["#995306","M3 7l9-5 9 5v10l-9 5-9-5zM3 7l9 5 9-5M12 12v10M7 5l9 5v4"],
  crm:["#6643bb","M4 21v-3q0-5 6-5t6 5v3M14 7a4 4 0 1 1-8 0 4 4 0 1 1 8 0M17 4q5 3 0 6m1 4q3 1 3 6"],
  ledger:["#aa3855","M4 3h16v18H4zM9 3v18M12 8h5m-5 4h5m-5 4h3"],
  operations:["#09559f","M2 12h5l3-8 4 16 3-8h5"],
  dispatch:["#236183","M2 17V5h13v12m0-8h4l3 5v3h-2m-12 0h8M8 17a2 2 0 1 1-4 0 2 2 0 0 1 4 0m12 0a2 2 0 1 1-4 0 2 2 0 0 1 4 0"]
};
function home(user){
  $("home").hidden=false;
  $("identity").textContent=user.tenant+" workspace  /  "+user.user+"  /  "+user.role;
  $("classic").hidden=!user.apps.some(a=>a.id==="dispatch");
  for(const schema of user.apps){
    const tile=el("a"),[color,path]=icons[schema.id]||icons.ledger;
    tile.href="./apps.html?app="+encodeURIComponent(schema.id)
      +(params.has("probe")?"&probe=1":"")+(inspect?"&inspect=1":"");
    tile.style.setProperty("--accent",color);
    const svg=document.createElementNS("http://www.w3.org/2000/svg","svg");
    svg.setAttribute("viewBox","0 0 24 24");svg.setAttribute("aria-hidden","true");
    const stroke=document.createElementNS(svg.namespaceURI,"path");
    for(const [name,value] of Object.entries({d:path,fill:"none",stroke:"currentColor","stroke-width":1.75,"stroke-linejoin":"round","stroke-linecap":"round"}))stroke.setAttribute(name,value);
    svg.append(stroke);
    tile.append(svg,el("strong",schema.name),el("small",schema.caption));
    document.querySelector("nav").append(tile);
  }
}
async function engine(){
  const renderer=params.get("renderer");
  // Rune can start directly on the CPU. Keep the slower WebGL2 path opt-in when WebGPU is absent.
  if(renderer==="cpu" || (!navigator.gpu?.requestAdapter&&renderer!=="webgl"))window.RUNE_CPU_FIRST="only";
  const name=renderer==="webgl"?"suite-webgl":"suite";
  const [api,binary]=await Promise.all([import("./"+name+".js"),WebAssembly.compileStreaming(fetch("./"+name+"_bg.wasm"))]);
  return {api,wasm:await api.default({module_or_path:binary})};
}
// Present the authorized first window during cold compilation. Honor hidden columns.
function preview(schema,layout,page){
  if(!page.rows.length)return;
  const fields=schema.fields;
  const order=new Set([...(layout?.order||[]),...fields.map(f=>f.key)]);
  const indices=[...order].filter(k=>!layout?.hidden?.includes(k)).map(k=>fields.findIndex(f=>f.key===k)).filter(i=>i>=0);
  const section=el("section"),table=el("table");
  section.id="preview";
  const head=table.createTHead().insertRow(),body=table.createTBody();
  for(const i of indices)head.append(el("th",fields[i].title));
  for(const record of page.rows.slice(0,Math.max(1,Math.floor((innerHeight-220)/34)))){
    const row=body.insertRow();
    for(const i of indices){
      const f=fields[i],value=raw(f,record.values[i]);
      const money=f.kind==="signed"||f.kind==="money";
      const price=value.startsWith("-")?"−$"+value.slice(1):"$"+value;
      row.insertCell().textContent=money?price:f.kind==="percent"?value+"%":value;
    }
  }
  body.rows[0].cells[0]?.setAttribute("elementtiming","grid-preview");
  section.append(el("h1",schema.name),el("p","Read-only preview · Opening grid…"),table);
  $("notice").textContent="";
  $("boot").append(section);
}
let ready=false;
// The diagnostic projection is separate from readGrid(), which includes actual records.
function installInspection(api){
  let request=0;
  const waiting=new Map();
  window.gridInspection=(id,value)=>{
    const pending=waiting.get(id);
    if(!pending)return;
    waiting.delete(id);
    clearTimeout(pending.timer);
    const report=JSON.parse(value);
    if(inDialog()){
      report.panel="dialog";
      for(const command of report.commands){
        command.enabled=false;
        command.disabled_reason="Close the dialog first";
      }
    }
    pending.resolve(report);
  };
  window.inspectGrid=()=>new Promise((resolve,reject)=>{
    const id=request=(request+1)>>>0;
    const timer=setTimeout(()=>{
      waiting.delete(id);
      reject(Error("Grid inspection timed out"));
    },5000);
    waiting.set(id,{resolve,timer});
    if(!api.request_inspection(id)){
      waiting.delete(id);
      clearTimeout(timer);
      reject(Error("Grid inspection is unavailable"));
    }
  });
}
const engineReady=app?engine().then(module=>{ready=true;return module}):null;
engineReady?.catch(()=>{$("notice").textContent="Could not load Rune. Reload to retry."});
async function open(){
  const user=await call("session");
  sessionStorage.setItem(session,key);
  $("key").value="";$("sign").hidden=true;$("notice").textContent="";
  const schema=user.apps.find(a=>a.id===app);
  if(!schema)return home(user);
  document.title=schema.name+" · Workbench";
  $("notice").textContent="Opening "+schema.name+"…";
  const defaults={dataset:app,search:"",phrase:false,sort:[],filters:[],group:null,expanded:null};
  const prefs=user.preferences[app]??{};
  const first=await call("query",{...defaults,summary:true});
  if(!ready)preview(schema,prefs.layout,first);
  const {api,wasm}=await engineReady;
  const editable=user.role!=="reader";
  const send=message=>api.deliver(JSON.stringify(message));
  let ui,page=first,summary=first.summary,query=defaults,serial=0,generation=0,controller;
  let writing=false,loading=false,watchRevision=-1,topOffset=0,blockedOffset=-1;
  let feed,tick=0,trend=[summary.total],layoutTimer,lastLayout,firstDraw;
  let saving=Promise.resolve(),exporting=false;
  const views=new Map(prefs.views||[]);
  function status(text){
    $("announce").textContent=text;
    send({status:text});
  }
  const fail=e=>status(e.message||"Unable to complete the request.");
  function persist(){
    clearTimeout(layoutTimer);
    const settings={layout:ui.layout,views:[...views]};
    saving=saving.catch(()=>{}).then(()=>call("preferences",{dataset:app,settings}));
    return saving;
  }
  const describe=q=>[q.search?("Search · "+q.search):"",q.filters.length?q.filters.length+(q.filters.length===1?" filter":" filters"):"",q.sort.length?q.sort.length+(q.sort.length===1?" sort rule":" sort rules"):""].filter(Boolean).join("   /   ");
  async function load(next,offset,totals,jump,clear=false,message=""){
    const ticket=++generation;
    controller?.abort();
    controller=new AbortController();loading=true;
    send({busy:true});
    try{
      const result=await call("query",{...next,offset,summary:totals},controller.signal);
      if(ticket!==generation)return;
      if(!totals && result.revision!==page.revision)return load(next,offset,true,jump,clear,message);
      if(result.summary && result.summary.count<=offset && offset>0)return load(next,0,true,0,true,message);
      blockedOffset=-1;
      // Keep the visible record fixed as Rune swaps its local scroll window.
      if(jump==null && result.offset!==page.offset)jump=ui.top;
      page=result;query=next;
      if(result.summary)summary=result.summary;
      if(app==="operations" && totals)trend=trend.concat(summary.total).slice(-24);
      send({page,query,jump,clear,busy:writing,status:message||describe(next),trend});
    }catch(e){
      if(ticket!==generation)return;
      blockedOffset=offset;
      send({busy:false,status:e.message});
      throw e;
    }finally{
      if(ticket===generation){
        loading=false;
        if(!writing && blockedOffset<0 && watchRevision>page.revision)queueMicrotask(invalidate);
      }
    }
  }
  function change(patch){
    const recompute=Object.keys(patch).some(k=>k!=="sort");
    return load({...query,...patch,dataset:app},0,recompute,0,true);
  }
  function jump(index){
    const start=Math.min(Math.max(0,Math.floor(index/64)*64-64),Math.max(0,summary.count-192));
    return load(query,start,false,index);
  }
  async function write(rows,values,stream=false){
    if(!editable)throw Error("Read-only access");
    if(loading||writing)throw Error("Wait for the current request.");
    const changes=rows.map(r=>({id:r.id,version:r.version,values:values(r)}));
    writing=true;send({busy:true,writing:true});
    try{
      await call("changes",{dataset:app,changes});
      await load(query,page.offset,true,null,!stream,stream?"Simulated feed running":"Saved "+changes.length+" records");
    }catch(e){
      await load(query,page.offset,true,null,true,e.message);
      throw e;
    }finally{writing=false;send({busy:loading,writing:false});}
  }
  function toggleFeed(){
    if(feed){clearInterval(feed);feed=null;send({streaming:false,status:"Feed paused"});return}
    if(!editable)throw Error("Only editors can start simulated updates.");
    const value=(r,k)=>Number(r.values[schema.fields.findIndex(f=>f.key===k)]);
    const update=async()=>{
      if(writing||loading||inDialog()||ui?.overlay||!page.rows.length)return;
      tick++;
      try{
        await write(page.rows.slice(0,16),r=>{
          const sign=(r.id.charCodeAt(0)+tick)%2?1:-1;
          if(app==="portfolio")return {cents:String(Math.min(100000000,Math.max(1,value(r,"cents")+sign*(tick%9+2))))};
          const n=Number(r.id.slice(2))+tick;
          return {base:String(25+(n*211)%550),qty:String(50+(n*731)%2600),cents:String((n*193)%550)};
        },true);
      }catch(e){if(feed)toggleFeed();fail(e)}
    };
    feed=setInterval(update,2500);send({streaming:true});update();
  }
  async function download(){
    if(exporting)throw Error("An export is already running.");
    exporting=true;send({exporting:true});
    try{
      const {job}=await call("export",query);
      status("Preparing all matching records…");
      for(;;){
        await sleep(600);
        const result=await call("status?job="+job);
        if(result.state==="failed")throw Error("Export failed.");
        if(result.state==="working")continue;
        const link=el("a");
        link.href=URL.createObjectURL(await (await request("download?job="+job)).blob());
        link.download=app+"-records.csv";link.click();setTimeout(()=>URL.revokeObjectURL(link.href),30000);
        status("Downloaded "+result.rows+" records");return;
      }
    }finally{exporting=false;send({exporting:false})}
  }
  const charts=analytics(schema,call,send,change,fail);
  async function act({id,data}){
    if(inDialog())return;
    if(id==="logout"){
      // Signing out must still work when the preferences service is offline.
      sessionStorage.removeItem(session);
      try{await Promise.race([persist(),sleep(800)])}finally{logout()}
      return;
    }
    if(id==="apps"){await persist();location.assign(inspect?"./apps.html?inspect=1":"./apps.html");return}
    if(id==="export")return download();
    if(id==="chart")return charts.act(data,ui,query);
    if(writing||(loading&&(id==="edit"||id==="refresh")))return;
    if(id==="header")return change({sort:[data]});
    if(id==="clear")return change(defaults);
    if(id==="collapse")return change({expanded:null});
    if(id==="refresh")return load(query,page.offset,true,null,true,"Refreshed");
    if(id==="primary"&&!editable&&["inventory","ledger"].includes(app))throw Error("Read-only access");
    return panel({schema,query,summary,ui,send,views,role:user.role,call,persist,change,jump,write,toggleFeed},id);
  }
  function invalidate(){
    if(watchRevision>page.revision&&!writing&&!loading&&!inDialog()&&!ui?.overlay){
      load(query,page.offset,true,null,true,"Updated from another session").catch(fail);
    }
  }
  async function watch(){
    for(;;){
      try{
        const r=await request("events?dataset="+app);
        send({connected:true});
        let buffer="";
        const stream=r.body.pipeThrough(new TextDecoderStream()).getReader();
        for(;;){
          const {done,value}=await stream.read();
          if(done)break;
          const lines=(buffer+value).split("\n");buffer=lines.pop();
          for(const line of lines)if(line.startsWith("data:")){
            watchRevision=JSON.parse(line.slice(5)).revision;invalidate();
          }
        }
      }catch{/* Refresh after reconnection. */}
      send({connected:false});await sleep(2500);
    }
  }
  document.querySelector("dialog").addEventListener("close",invalidate);
  const probe=params.has("probe");
  // Rune can skip a draw when the clicked mark is already focused.
  function dispatch(action){
    if(action.serial<=serial)return;
    serial=action.serial;
    queueMicrotask(()=>act(action).catch(fail));
  }
  window.gridIntent=value=>dispatch(JSON.parse(value));
  window.gridFrame=value=>{
    if(probe)window.lastGridFrame=performance.now();
    if(firstDraw===undefined){
      firstDraw=performance.now();$("boot").remove();
    }
    ui=JSON.parse(value);
    const next=JSON.stringify(ui.layout);
    if(lastLayout && lastLayout!==next){
      clearTimeout(layoutTimer);layoutTimer=setTimeout(()=>persist().catch(fail),350);
    }
    lastLayout=next;
    queueMicrotask(()=>charts.update(ui,query,page.revision,summary.total).catch(fail));
    if(!ui.overlay&&watchRevision>page.revision&&!loading&&!writing&&blockedOffset<0)queueMicrotask(invalidate);
    if(ui.intent?.serial>serial){dispatch(ui.intent);return}
    const target=ui.want;
    if(!writing&&!ui.overlay&&!loading&&target!==page.offset&&target!==blockedOffset){
      topOffset=target;
      queueMicrotask(()=>load(query,topOffset,false,null).catch(fail));
    }
  };
  if(params.has("probe"))window.readGrid=()=>({ui,summary,query,charts:charts.read(),records:page.rows,firstDraw,bytes:wasm.memory.buffer.byteLength,revision:page.revision});
  if(inspect)installInspection(api);
  const mount=inspect?api.mount_inspected:api.mount;
  mount(JSON.stringify({identity:user.tenant+" / "+user.user+" / "+user.role,can_edit:editable,schema,query:defaults,page:first,layout:initialLayout(app,prefs.layout)}));
  watch();
}
function promptLogin(message=""){
  $("preview")?.remove();
  $("notice").textContent=message;$("sign").hidden=false;$("key").focus();
}
$("login").onsubmit=async e=>{
  e.preventDefault();key=$("key").value.trim();
  try{await open()}catch(e){promptLogin(e.message)}
};
if(key)open().catch(e=>promptLogin(e.message));else promptLogin();
