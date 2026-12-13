// Native dialogs keep form focus, Tab, Escape and IME separate from Rune's grid keymap.
const $=id=>document.getElementById(id);
const dialog=document.querySelector("dialog"), body=$("body");
const field=(schema,key)=>schema.fields.find(f=>f.key===key);
export function el(name,text,cls){
  const e=document.createElement(name);
  if(text!==undefined)e.textContent=text;
  if(cls)e.className=cls;
  return e;
}
function control(label,options,value=""){
  const e=el(options?"select":"input");
  const wrap=el("label",label);
  e.setAttribute("aria-label",label);
  if(options)for(const opt of options){
    const [id,text]=Array.isArray(opt)?opt:[opt,opt];
    e.add(new Option(text,id));
  }
  if(!options || value!=="")e.value=value;
  wrap.append(e);e.wrap=wrap;
  return e;
}
function button(label,run){
  const b=el("button",label,"quiet");b.type="button";
  b.onclick=async()=>{try{await run()}catch(e){$("error").textContent=e.message}};
  return b;
}
const show=(title,save,submit)=>{
  body.replaceChildren();$("title").textContent=title;
  $("save").textContent=save || "";$("save").hidden=!save;
  $("error").textContent="";$("cancel").textContent=save?"Cancel":"Close";
  $("panel").onsubmit=async e=>{
    e.preventDefault();
    if(!save)return;
    $("save").disabled=true;
    try{await submit();dialog.close()}catch(e){$("error").textContent=e.message}
    finally{$("save").disabled=false}
  };
  if(!dialog.open)dialog.showModal();
  requestAnimationFrame(()=>body.querySelector("input,select,button")?.focus());
};
$("cancel").onclick=$("dismiss").onclick=()=>dialog.close();
export const inDialog=()=>dialog.open;
const decimals=f=>["money","signed","percent","ratio"].includes(f.kind);
function amount(value){
  const n=BigInt(value),abs=n<0n?-n:n;
  return (n<0n?"-":"")+String(abs/100n)+"."+String(abs%100n).padStart(2,"0");
}
export const raw=(f,v)=>decimals(f)?amount(v):v;
function encoded(f,v){
  const text=v.trim();
  if(decimals(f)){
    const m=/^(-?)(\d+)(?:\.(\d{1,2}))?$/.exec(text);
    if(!m)throw Error(f.title+" needs a number with at most two decimal places.");
    return (BigInt(m[1]+m[2])*100n+(m[1]?-1n:1n)*BigInt((m[3]||"").padEnd(2,"0"))).toString();
  }
  if(f.kind==="integer"&&!/^-?\d+$/.test(text))throw Error(f.title+" needs a whole number.");
  return text;
}
function rules(ctx,sort){
  const {schema,query}=ctx;
  const existing=sort?query.sort:query.filters;
  const search=control("Search records",null,query.search);
  const matchMode=control("Match", [["all","All terms"],["phrase","Phrase"]],query.phrase?"phrase":"all");
  const marks=control("Highlight matches",[["on","On"],["off","Off"]],ctx.ui.layout.hide_highlights?"off":"on");
  const parts=[];
  const columns=schema.fields.map(f=>[f.key,f.title]);
  const list=el("div");
  const add=(rule={})=>{
    const line=el("div",undefined,"line");
    const col=control("Column",columns,rule.key??(sort?"id":schema.fields[1].key));
    const mode=sort?control("Direction",[["asc","Ascending"],["desc","Descending"]],rule.desc?"desc":"asc"):
      control("Condition",[["contains","Contains"],["eq","Equals"],["ne","Excludes"],["starts","Starts with"],["gte","At least"],["lte","At most"],["in","One of"]],rule.op||"contains");
    const value=control("Value",null,rule.values?.map(v=>raw(field(schema,col.value),v)).join(", ")||"");
    col.onchange=()=>{
      const f=field(schema,col.value);
      if(!sort && (decimals(f)||f.kind==="integer"))mode.value="eq";
    };
    line.append(col.wrap,mode.wrap);
    if(!sort)line.append(value.wrap);
    line.append(button("Remove",()=>{
      const next=line.nextElementSibling??line.previousElementSibling;
      line.remove();
      (next?.querySelector(sort?"select":"input")??addRule).focus();
    }));
    list.append(line);
    parts.push(()=>!line.isConnected?[]:sort?[{key:col.value,desc:mode.value==="desc"}]:
      !value.value.trim()?[]:[{key:col.value,op:mode.value,values:(mode.value==="in"?value.value.split(","):[value.value]).map(v=>encoded(field(schema,col.value),v))}]);
    return sort?col:value;
  };
  const addRule=button(sort?"Add sort":"Add condition",()=>add().focus());
  show(sort?"Sort records":"Filter records","Apply",async()=>{
    const values=parts.flatMap(get=>get());
    await ctx.change(sort?{sort:values}:{filters:values,search:search.value.trim(),phrase:matchMode.value==="phrase",expanded:null});
    if(!sort)ctx.send({layout:{...ctx.ui.layout,hide_highlights:marks.value==="off"}});
  });
  if(!sort)body.append(search.wrap);
  body.append(el("p",sort?"First rule takes priority. Remove all rules to restore ID order.":"All conditions must match. Use commas for One of. Amounts use dollars and cents."),list,
    addRule);
  if(!sort){
    // Preserve Shift+Tab from an empty condition list back to Search records.
    const options=el("div",undefined,"line");
    options.append(matchMode.wrap,marks.wrap);
    body.append(options);
  }
  if(existing.length)existing.forEach(add);else add();
}
function edit(ctx){
  const {schema,ui}=ctx, rows=ui.selection;
  if(!rows.length)throw Error("Select one or more record IDs.");
  const items=[];
  show(rows.length===1?"Edit "+rows[0].id:"Edit "+rows.length+" selected records","Save changes",async()=>{
    const values={};
    for(const {f,input,initial} of items){
      if(input.value!==initial && input.value.trim())values[f.key]=encoded(f,input.value);
    }
    if(!Object.keys(values).length)throw Error("Change at least one field.");
    await ctx.write(rows,()=>values);
  });
  if(rows.length>1)body.append(el("p","Only filled fields will change. All selected records are saved together."));
  schema.fields.forEach((f,i)=>{
    if(!f.editable)return;
    const initial=rows.length===1?raw(f,rows[0].values[i]):"";
    const input=control(f.title,f.options.length?[["","Unchanged"],...f.options]:null,initial);
    body.append(input.wrap);
    items.push({input,f,initial});
  });
}
function layout(ctx){
  const {schema,ui}=ctx;
  const p=structuredClone(ui.layout);
  const order=[...new Set([...p.order,...schema.fields.map(f=>f.key)])];
  const pins=control("Pinned columns from the left",Array.from({length:schema.fields.length},(_,i)=>String(i)),String(p.pins));
  const items=el("div");
  function draw(){
    items.replaceChildren();
    order.forEach((key,i)=>{
      const f=field(schema,key);
      const row=el("div",undefined,"line"),check=control(f.title);
      check.type="checkbox";check.wrap.className="check";check.checked=!p.hidden.includes(key);
      check.onchange=()=>{p.hidden=check.checked?p.hidden.filter(x=>x!==key):[...p.hidden,key]};
      const size=control("Width",null,p.widths[key]??"");
      size.type="number";size.min=80;size.max=2000;size.placeholder="Auto";
      size.oninput=()=>{if(size.value)p.widths[key]=Number(size.value);else delete p.widths[key]};
      row.append(check.wrap,size.wrap,button("Earlier",()=>{if(i){order.splice(i,1);order.splice(i-1,0,key);draw()}}));
      items.append(row);
    });
  }
  show("Column layout","Apply",async()=>{
    if(p.hidden.length>=schema.fields.length)throw Error("Keep one visible field.");
    const visible=order.filter(k=>!p.hidden.includes(k));
    if(+pins.value>=visible.length && +pins.value)throw Error("Keep one unpinned column.");
    ctx.send({layout:{...p,order,pins:+pins.value}});
  });
  body.append(pins.wrap,el("p","Drag the grid headers to reorder or resize. Uncheck a field to hide it."),items);
  draw();
}
function views(ctx){
  const name=control("View name");name.maxLength=42;
  show("Saved views","Save current view",async()=>{
    const key=name.value.trim();
    if(!key||ctx.views.has(key))throw Error("Choose a new view name.");
    ctx.views.set(key,{query:ctx.query,layout:ctx.ui.layout});
    await ctx.persist();
  });
  body.append(name.wrap);
  for(const [key,v] of ctx.views){
    const line=el("div",undefined,"line");
    line.append(button(key,async()=>{await ctx.change({phrase:false,...v.query});ctx.send({layout:v.layout});dialog.close()}),
      button("Delete",async()=>{ctx.views.delete(key);await ctx.persist();line.remove()}));body.append(line);
  }
}
function groups(ctx){
  const f=control("Subtotal by",[["","No grouping"],...ctx.schema.fields.filter(f=>["text","choice","status"].includes(f.kind)&&f.key!=="id").map(f=>[f.key,f.title])],ctx.query.group||"");
  show("Group records","Apply",()=>ctx.change({group:f.value||null,expanded:null}));
  body.append(f.wrap,el("p","Choose Subtotals in the grid to expand a group."));
}
function buckets(ctx){
  const metric=field(ctx.schema,ctx.schema.metric);
  show("Subtotals");
  body.append(el("p","Select a group to expand its records. Totals use the full filtered result."));
  for(const b of ctx.summary.buckets){
    body.append(button(b.label+" · "+b.count+" records · "+metric.title+" "+raw(metric,b.total),async()=>{
      await ctx.change({expanded:b.label});dialog.close();
    }));
  }
}
async function history(ctx){
  const list=await ctx.call("history?dataset="+ctx.schema.id);
  show("Change history");
  body.append(el("p","Latest changes · "+(ctx.role==="admin"?"All workspace editors":"Your edits")));
  if(!list.length)body.append(el("p","No recorded changes yet."));
  for(const entry of list){
    const item=el("section");
    item.append(el("strong",entry.row_id+" · "+entry.actor),el("p",new Date(entry.occurred).toLocaleString()));
    for(const [key,value] of Object.entries(entry.changes)){
      const f=field(ctx.schema,key);
      item.append(el("div",f.title+"  "+raw(f,entry.previous[key])+" → "+raw(f,value)));
    }
    body.append(item);
  }
}
function primary(ctx){
  const {schema,ui}=ctx;
  if(["portfolio","operations"].includes(schema.id))return ctx.toggleFeed();
  if(schema.id==="dispatch"){
    const id=control("Shipment ID");
    show("Find shipment","Find",()=>ctx.change({search:id.value.trim(),filters:[],group:null,expanded:null}));
    body.append(id.wrap);return;
  }
  if(schema.id==="inventory"){
    const sku=control("Scan or enter SKU"),n=control("Units received",null,"1");
    sku.required=true;n.type="number";n.min=1;n.max=100000;n.required=true;
    show("Receive stock","Receive",async()=>{
      const code=sku.value.trim().toUpperCase();
      const result=await ctx.call("query",{dataset:schema.id,filters:[{key:"id",op:"eq",values:[code]}]});
      if(!result.rows.length)throw Error("SKU not found.");
      await ctx.write(result.rows,r=>({qty:String(+r.values[schema.fields.findIndex(f=>f.key==="qty")]+Number(n.value))}));
      await ctx.change({search:code,filters:[],group:null,expanded:null});
    });
    body.append(sku.wrap,n.wrap);return;
  }
  if(!ui.selection.length)throw Error("Select a record ID first.");
  if(schema.id==="crm"){
    const company=ui.selection[0].values[2];
    return ctx.change({search:"",filters:[{key:"category",op:"eq",values:[company]}],group:null,expanded:null});
  }
  const balance=ui.selection.reduce((a,r)=>a+BigInt(r.values.at(-1)),0n);
  show("Reconcile entries","Mark cleared",async()=>{
    if(balance!==0n)throw Error("Select a balanced set of entries before clearing.");
    await ctx.write(ui.selection,()=>({stage:"Cleared"}));
  });
  body.append(el("p",ui.selection.length+" entries · Difference $"+amount(balance)));
}
export async function panel(ctx,action){
  switch(action){
    case "find":return rules(ctx,false);
    case "sort":return rules(ctx,true);
    case "edit":return edit(ctx);
    case "layout":return layout(ctx);
    case "views":return views(ctx);
    case "group":return groups(ctx);
    case "buckets":return buckets(ctx);
    case "history":return history(ctx);
    case "primary":return primary(ctx);
    case "jump":{
      const n=control("Row number",null,String(ctx.ui.top+1));
      n.type="number";n.min=1;n.max=Math.max(ctx.summary.count,1);n.required=true;
      show("Go to row","Go",()=>ctx.jump(+n.value-1));
      body.append(n.wrap);return;
    }
  }
}
export {control,show,body,button};
