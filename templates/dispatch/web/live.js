import { parsePaste, history } from "./cells.js";

const money = cents => (cents/100).toLocaleString("en-US",{style:"currency",currency:"USD"});
const count = n => n.toLocaleString("en-US");
const viewKey = "dispatch.views.v1";
const pin = row => ({ id:row.id, line:[row.client, row.destination, row.mode, row.status, count(row.units)+" units", money(row.cents)].join("   ·   ") });
const baseLayout = { order:[], hidden:[], widths:[], sort:null, pin_first:false };
function readViews() {
  try {
    const saved = JSON.parse(localStorage.getItem(viewKey) ?? "[]");
    return new Map(saved);
  } catch { return new Map(); }
}

export async function connect(token, module, preview) {
  const headers = {Authorization:"Bearer "+token, Accept:"application/json"};
  async function request(path, body, signal) {
    const response = await fetch("./api/"+path,{
      headers:body ? {...headers,"Content-Type":"application/json"} : headers,
      method: body ? "POST":"GET", body:body && JSON.stringify(body),
      signal, mode:"same-origin", cache:"no-store",
    });
    if (!response.ok) {
      const message = await response.json().catch(()=>null);
      throw Error(message?.error || "Request failed ("+response.status+").");
    }
    return response;
  }
  const first=await (await request("shipments")).json();
  preview(first);
  const {api,wasm}=await module;
  let page=first, revision=first.revision, query="", sort=null, group="status", value="";
  let phrase=false;
  let cursors=[""], incoming=0, writing=false, loading=false, stopped=false;
  let seq=0, groupSeq=0, abort, timer, ui={}, prevChange="";
  const stack=history(), views=readViews();
  const meta={
    connected:false, editor:first.editor, panel:"", groups:[], pins:[], error:false,
    status:first.editor ? "Select cells with Shift. Double-click Units or Freight to edit." : "Read-only access",
  };
  function state(extras={}) {
    return JSON.stringify({meta:{...meta, ...stack.flags(),busy:writing||loading, page:cursors.length,
      filter:value, next:!!page.next, views:[...views.keys()]},...extras});
  }
  const send = extras => api.deliver(state(extras));
  function note(text="",error=false) {
    meta.status=text;
    meta.error=error;
    send();
  }
  function fail(error) {note(error.message||"Unable to complete the operation.", true);}
  function params() {
    return new URLSearchParams({q:query,phrase:String(phrase),sort:sort?.[0]||"id",desc:String(!!sort?.[1]),group,value,after:cursors.at(-1)});
  }
  async function groups() {
    if(meta.panel!=="group") return;
    const ticket=++groupSeq;
    const data=await (await request("groups?"+params())).json();
    if (ticket!==groupSeq || meta.panel!=="group") return;
    meta.groups=data.map(g=>({label:g.label,summary:count(g.shipments)+" shipments  ·  "+count(g.units)+" units  ·  "+money(g.cents)}));
    send();
  }
  async function refreshPins() {
    const ids=meta.pins.map(p=>p.id);
    const pins=await Promise.all(ids.map(async id=>{
      const row=page.rows.find(r=>r.id===id) ?? (await (await request("shipments?q="+encodeURIComponent(id))).json()).rows[0];
      return row && pin(row);
    }));
    if (ids.join()===meta.pins.map(p=>p.id).join()) {
      meta.pins=pins.filter(Boolean);
      send();
    }
  }
  async function load(reset=true, message="", error=false) {
    clearTimeout(timer);
    const ticket=++seq;
    abort?.abort();
    abort=new AbortController();
    loading=true;
    note("Loading shipments…");
    try {
      const next=await (await request("shipments?"+params(),null,abort.signal)).json();
      if(ticket!==seq) return;
      if(ui.editing) {loading=false; note("Finish the edit, then refresh."); return;}
      page=next;
      revision=next.revision;
      loading=false;
      meta.status=message || (page.rows.length ? (meta.editor?"Shift-select a range  ·  Double-click Units or Freight to edit":"Read-only access"):"No shipments match the filters");
      meta.error=error;
      send({rows:page.rows,reset});
      if(meta.pins.length) refreshPins().catch(fail);
      invalidate();
      groups().catch(fail);
    } catch(e) {
      if(ticket!==seq) return;
      loading=false;
      // Roll back optimistic input if the authoritative refresh was unreachable.
      if (!ui.editing) send({rows:page.rows});
      fail(e);
    }
  }
  function reloadLater() {
    cursors=[""];
    clearTimeout(timer);
    abort?.abort();
    ++seq;
    ++groupSeq;
    loading=true;
    note("Searching…");
    timer=setTimeout(()=>load(),120);
  }
  function invalidate() {
    if(incoming<=revision || writing || loading || ui.editing || ui.overlay) return;
    stack.clear();
    load(false,"Updated from another session");
  }
  async function write(which,changes) {
    if (!meta.editor) throw Error("Read-only access");
    if (writing || loading) throw Error("Wait for the current request to finish.");
    writing=true;
    note("Saving…");
    try {
      const entry=changes && stack.entry(page.rows,changes);
      const result=await stack.run(which,entry,async body=>(await request("edits",body)).json());
      if(!result) return;
      revision=result.revision;
      const editNotice=which==="undo"?"Undone":which==="redo"?"Redone":"Saved";
      await load(false,editNotice);
    } catch(error) {
      // Restore the authoritative values on conflicts, including an optimistic inline edit.
      stack.clear();
      await load(false,error.message,true);
    } finally {
      writing=false;
      send();
      invalidate();
    }
  }
  async function watch() {
    while(!stopped) {
      try {
        const response=await request("events");
        meta.connected=true;
        send();
        const reader=response.body.pipeThrough(new TextDecoderStream()).getReader();
        let buffer="";
        while(!stopped) {
          const {value:chunk,done}=await reader.read();
          if(done) break;
          buffer+=chunk;
          const lines=buffer.split("\n");
          buffer=lines.pop();
          for(const line of lines) {
            if(!line.startsWith("data:")) continue;
            incoming=Math.max(incoming,Number(line.slice(5).trim())||0);
            invalidate();
          }
        }
        await reader.cancel();
      } catch { /* Resume from the current database revision after reconnect. */ }
      meta.connected=false;
      if(!stopped) {send();await new Promise(ok=>setTimeout(ok,2000));}
    }
  }
  function applyView(view) {
    meta.panel="";
    group=view.group;
    value=view.value;
    query=view.query;
    phrase=view.layout.search_options?.multi_term===false;
    sort=view.layout.sort;
    send({layout:view.layout,query});
    cursors=[""];
    return load();
  }
  function persist() {
    localStorage.setItem(viewKey,JSON.stringify([...views]));
    send();
  }
  function saveView() {
    const dialog=document.getElementById("save");
    const input=document.getElementById("view-name");
    input.value="";
    dialog.returnValue="";
    dialog.onclose=()=>{
      if(dialog.returnValue!=="save"||!input.value.trim()) return;
      const name=input.value.trim();
      if(views.has(name)) return note("Choose a different view name.",true);
      views.set(name,{group,value,query,layout:ui.layout});
      try{persist();note("View saved");}catch(e){views.delete(name);fail(e);}
    };
    dialog.showModal();
    input.focus();
  }
  async function dispatch(action,data) {
    if(action==="state") {
      const prev=ui;
      ui=data;
      const changed=JSON.stringify(ui.changed);
      if(ui.changed && changed!==prevChange) {
        prevChange=changed;
        return write("edit",[ui.changed]);
      }
      prevChange=changed;
      const nextPhrase=ui.layout.search_options?.multi_term===false;
      const filterChanged=query!==ui.query || (nextPhrase!==phrase && !!ui.query.trim());
      phrase=nextPhrase;
      if(filterChanged || JSON.stringify(sort)!==JSON.stringify(ui.layout.sort)) {
        query=ui.query; sort=ui.layout.sort;
        if(filterChanged) reloadLater();
        else {cursors=[""];return load();}
      }
      if(prev.editing&&!ui.editing || prev.overlay&&!ui.overlay) invalidate();
      return;
    }
    if(action==="logout") {
      stopped=true;sessionStorage.removeItem("dispatch.session");location.reload();return;
    }
    if(writing||loading||ui.editing) return;
    switch(action) {
      case "refresh": return load(false,"Refreshed");
      case "next": if(page.next){cursors.push(page.next);return load();} return;
      case "back": if(cursors.length>1){cursors.pop();return load();} return;
      case "panel":
        meta.panel=meta.panel===data?"":data;
        send();return groups();
      case "group":
        if(data) group=data;
        meta.groups=[]; value=""; cursors=[""];
        if(!data)meta.panel="";
        return load();
      case "filter":
        value=data;meta.panel="";cursors=[""];return load();
      case "pin": {
        const row=page.rows.find(r=>r.id===ui.selected);
        if(!row) throw Error("Select a shipment first.");
        if(!meta.pins.some(p=>p.id===row.id)) {
          if(meta.pins.length>=3) throw Error("Unfreeze a row first. Three rows are already frozen.");
          meta.pins.push(pin(row));
        }
        return send();
      }
      case "unpin":meta.pins=meta.pins.filter(p=>p.id!==data);return send();
      case "undo":case "redo":return write(action);
      case "paste":return write("paste",parsePaste(data,ui.range,page.rows));
      case "saveView":return saveView();
      case "view":return applyView(views.get(data));
      case "deleteView":views.delete(data);return persist();
      case "reset":return applyView({layout:baseLayout,query:"",group:"status",value:""});
      case "columns": {
        const layout=structuredClone(ui.layout);
        const show=data.some(id=>layout.hidden.includes(id));
        layout.hidden=show?layout.hidden.filter(id=>!data.includes(id)):[...layout.hidden,...data];
        if(layout.hidden.length===7) throw Error("Keep at least one column visible.");
        if(layout.hidden.includes(layout.sort?.[0]))layout.sort=null;
        return send({layout});
      }
      case "export": {
        const response=await request("export",{ids:page.rows.map(r=>r.id),format:data});
        const link=document.createElement("a");
        link.href=URL.createObjectURL(await response.blob());
        link.download="shipments."+data;
        link.click();
        setTimeout(()=>URL.revokeObjectURL(link.href),5000);
        return note("Downloaded "+page.rows.length+" shipments");
      }
    }
  }
  window.dispatchBridge=(action,payload)=>queueMicrotask(()=>dispatch(action,JSON.parse(payload)).catch(fail));
  // Capture grid-only shortcuts before Rune. Leave form and shortcut-recording input untouched.
  window.addEventListener("keydown", e=>{
    if(ui.typing||ui.editing||ui.overlay||document.querySelector("dialog[open]")||!(e.metaKey||e.ctrlKey))return;
    const k=e.key.toLowerCase();
    let operation;
    if(k==="z"||k==="y") operation=()=>dispatch(k==="y"||e.shiftKey?"redo":"undo");
    if(k==="v"&&ui.range) {
      const selected=JSON.stringify(ui.range), source=page;
      operation=async()=>{
        if(!meta.editor) throw Error("Read-only access");
        const text=await navigator.clipboard.readText();
        if(page!==source || JSON.stringify(ui.range)!==selected || ui.editing || ui.typing) {
          throw Error("Selection changed. Select the cells and paste again.");
        }
        return dispatch("paste",text);
      };
    }
    if(!operation)return;
    e.preventDefault();e.stopImmediatePropagation();operation().catch(fail);
  },true);
  api.start(undefined,state({rows:first.rows}));
  if(new URL(location.href).searchParams.has("probe")) {
    window.readLive=()=>({ ...JSON.parse(api.report()),ui,meta:JSON.parse(state()).meta,
       revision, ids:page.rows.map(r=>r.id),bytes:wasm.memory.buffer.byteLength });
  }
  watch().catch(fail);
}
