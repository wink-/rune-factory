import {title,configure,unit} from "./chart-options.js";
const scaled=(value,suffix)=>Number(value??0)/(suffix?100:1);
function display(key,suffix){
  if(!suffix)return key;
  const s=scaled(key,suffix).toLocaleString("en-US",{maximumFractionDigits:2});
  return suffix==="$"?"$"+s:s+suffix;
}
const stages=["Lead","Qualified","Proposal","Won","Lost"];
function series(schema,p,rows,history){
  if(rows.error)return {error:rows.error};
  const ticker=rows[0]?.ticker||"";
  const main=unit(schema,p.measure),second=unit(schema,p.second);
  const dim=unit(schema,p.axis);
  const legend=title(schema,p.measure)+(p.second?" / "+title(schema,p.second):"");
  const points=rows.map(v=>({
    key:v.key,end:v.end||"",count:v.count,
    label:v.end?display(v.key,dim)+" – "+display(v.end,dim):display(v.key,dim),
    value:scaled(v.value,main),other:scaled(v.other,second),open:scaled(v.open,main),
    low:scaled(v.low,main),high:scaled(v.high,main)
  }));
  if(p.axis==="@time")return {points:history,legend:"Requests / s"};
  if(p.operation==="ohlc"){
    if(p.kind==="volume"){
      for(const d of points)d.value=d.other;
      return {points,ticker,legend:"Trading volume"};
    }
    return {points,ticker,unit:"$",legend:"Closing price"};
  }
  if(p.axis==="stage"&&schema.id==="crm")points.sort((a,b)=>stages.indexOf(a.key)-stages.indexOf(b.key));
  if(p.kind==="funnel"){
    if(p.axis==="stage"&&schema.id==="crm"){
      const kept=points.filter(v=>v.key!=="Lost");
      for(let i=kept.length-2;i>=0;i--)kept[i].value+=kept[i+1].value;
      return {points:kept,unit:main,legend:"At this stage or later",cumulative:true};
    }
    points.sort((a,b)=>b.value-a.value);
  }
  if(["treemap","pie","donut","gauge","radar","funnel"].includes(p.kind)&&points.length){
    if(points.some(v=>v.value<0)||points.every(v=>!v.value))return {error:"Use a positive measure or choose bars for signed values."};
    if(p.kind==="radar"&&points.length<3)return {error:"Radar requires at least three groups."};
  }
  return {points,unit:main,second_unit:second,legend:p.kind==="gauge"?legend+" · relative to max":legend};
}
export function analytics(schema,call,send,change,fail){
  let cache,signature,selection,controller,generation=0,history=[],previousScope;
  const id=schema.id;
  function highlight(ui){
    if(!cache||generation!==cache.generation)return;
    const selected=ui.selection.map(r=>[r.id,r.version]);
    const hash=JSON.stringify(selected);
    if(hash===selection)return;
    selection=hash;
    const plots=cache.plots.map((plot,i)=>{
      const p=ui.layout.dashboard.panels[i];
      const col=schema.fields.findIndex(f=>f.key===p.axis);
      const values=new Set(ui.selection.map(r=>r.values[col]));
      const marks=[];
      plot.points?.forEach((v,j)=>{
        if(p.operation==="ohlc")return;
        if(v.end?[...values].some(n=>+n>=+v.key&&+n<=+v.end):values.has(v.key))marks.push(j);
      });
      return {...plot,selected:marks};
    });
    send({charts:{...cache,plots}});
  }
  async function update(ui,query,revision,total){
    const layout=ui.layout.dashboard;
    if(!layout.visible){
      if(signature){controller?.abort();generation++;signature=null;cache=null}
      return;
    }
    if(ui.busy||ui.revision!==revision)return;
    const {search,phrase,filters,group,expanded}=query;
    const scope=JSON.stringify([search,phrase,filters,group,expanded]);
    const specs=layout.panels;
    const ticker=specs.some(p=>p.operation==="ohlc")?ui.selection[0]?.id||"":"";
    const hash=JSON.stringify([scope,revision,specs,ticker]);
    if(hash===signature){highlight(ui);return}
    signature=hash;selection=null;
    const ticket=++generation;
    controller?.abort();controller=new AbortController();
    if(scope!==previousScope){history=[];previousScope=scope}
    if(id==="operations"&&String(revision)!==history.at(-1)?.key){
      history=history.concat({key:String(revision),label:new Date().toLocaleTimeString(),value:total,count:1}).slice(-96);
    }
    const plots=specs.map(({axis,measure,second,operation})=>({
      axis:axis==="@time"?"category":axis,measure,second,operation,ticker
    }));
    try{
      const result=await call("chart",{query,plots},controller.signal);
      if(ticket!==generation)return;
      if(result.revision!==revision){signature=null;return}
      cache={revision,generation:ticket,sparks:result.sparks,plots:specs.map((p,i)=>series(schema,p,result.plots[i],history))};
      highlight(ui);
    }catch(e){
      if(ticket!==generation)return;
      cache=null;
      send({charts:{revision,generation:ticket,plots:[{error:e.message},{error:e.message}]}});
      fail(e);
    }
  }
  async function act(data,ui,query){
    if(data.type==="configure")return configure({schema,ui,send},data.panel);
    if(!cache||cache.generation!==data.generation||generation!==data.generation||ui.busy)throw Error("Chart is refreshing.");
    const {start,end,panel}=data;
    const p=ui.layout.dashboard.panels[panel];
    if(p.axis==="@time")throw Error("Drag to inspect a time range. Node totals are captured per update.");
    const plot=cache.plots[panel],last=plot.cumulative?plot.points.length-1:end;
    const marks=plot.points.slice(start,last+1);
    if(!marks.length)return;
    const filters=[...query.filters];
    const add=(op,...values)=>filters.push({key:p.axis,op,values});
    if(p.operation==="ohlc")add("eq",plot.ticker);
    else if(p.operation==="bins"){
      add("gte",marks[0].key);add("lte",marks.at(-1).end);
    }else if(marks.length>40&&p.axis==="owner"&&id==="ledger"){
      add("gte",marks[0].key);add("lte",marks.at(-1).key);
    }else if(marks.length>40)throw Error("Select a range of 40 groups or fewer.");
    else add(marks.length===1?"eq":"in",...marks.map(m=>m.key));
    return change({filters});
  }
  return {update,act,read:()=>cache};
}
