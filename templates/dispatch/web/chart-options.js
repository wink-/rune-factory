import {el,control,show,body,button} from "./panels.js";

const spec=(title,kind,axis,measure,operation="sum",second="")=>({title,kind,axis,measure,operation,second});
const presets={
  portfolio:[
    spec("Price & volume","candle","id","cents","ohlc"),
    spec("Sector allocation","donut","category","market"),
    spec("Daily performance","area","id","cents","ohlc"),
    spec("Trading volume","volume","id","cents","ohlc"),
    spec("Unrealized return","bar","id","gain"),
    spec("Position size","treemap","id","market")
  ],
  inventory:[
    spec("Stock by warehouse","bar","category","qty"),
    spec("Reorder alerts","donut","stock","@count"),
    spec("30-day turnover","bar","category","turns","avg"),
    spec("Quantity distribution","histogram","qty","@count","bins"),
    spec("Carrying value","treemap","category","value")
  ],
  crm:[
    spec("Sales funnel","funnel","stage","@count"),
    spec("Pipeline by company","grouped","category","cents","sum","expected"),
    spec("Win rate by company","bar","category","@conversion"),
    spec("Opportunity mix","pie","stage","cents"),
    spec("Value vs. probability","bubble","category","cents","avg","qty")
  ],
  ledger:[
    spec("Cash flow","area","owner","debit"),
    spec("Expenses by account","donut","category","credit"),
    spec("Open balance changes","waterfall","owner","@open"),
    spec("Debit and credit","stacked","category","debit","sum","credit")
  ],
  operations:[
    spec("Requests per second","line","@time","qty"),
    spec("Latency by node","heatmap","id","base","avg"),
    spec("Service load","radar","label","qty"),
    spec("Latency vs. errors","scatter","id","base","avg","cents")
  ],
  dispatch:[
    spec("Freight by service","bar","service","cents"),
    spec("Delivery status","donut","status","@count"),
    spec("Volume by destination","bar","destination","units"),
    spec("Freight distribution","histogram","cents","@count","bins")
  ]
};
export function initialLayout(id,layout){
  const dashboard={visible:true,split:0.56,height:240,panels:presets[id].slice(0,2)};
  return {pins:1,...layout,dashboard:layout?.dashboard?.panels?.every(p=>p.title)?layout.dashboard:dashboard};
}
export const kinds={
  line:"Line", area:"Area",bar:"Bar",grouped:"Grouped bars",stacked:"Stacked bars",sparkline:"Sparkline",
  donut:"Donut",pie:"Pie",scatter:"Scatter",bubble:"Bubble",histogram:"Histogram",heatmap:"Heatmap",
  treemap:"Treemap",waterfall:"Waterfall",funnel:"Funnel",radar:"Radar",gauge:"Gauge",candle:"Candlesticks",volume:"Volume"
};
export const numeric=f=>["integer","percent","ratio","money","signed"].includes(f.kind);
export const title=(schema,key)=>schema.fields.find(f=>f.key===key)?.title??({"@count":"Records","@conversion":"Win rate","@open":"Open amount","@time":"Live observations"}[key]||"");
export function unit(schema,key){
  if(key==="@conversion")return "%";
  if(key==="@open")return "$";
  const k=schema.fields.find(f=>f.key===key)?.kind;
  return ["money","signed"].includes(k)?"$":k==="ratio"?"×":k==="percent"?"%":"";
}
export function configure(ctx,index){
  const {schema,ui,send}=ctx;
  const id=schema.id,base=ui.layout.dashboard.panels[index];
  const nums=schema.fields.filter(numeric).map(f=>[f.key,f.title]);
  const metrics=[["@count","Record count"],...nums];
  if(id==="crm")metrics.push(["@conversion","Win rate"]);
  if(id==="ledger")metrics.push(["@open","Open amount"]);
  const dims=schema.fields.map(f=>[f.key,f.title]);
  if(id==="operations")dims.push(["@time","Live observations"]);
  const pick=control("Preset",[["custom","Custom chart"],...presets[id].map((p,i)=>[String(i),p.title])]);
  const heading=control("Chart title");heading.maxLength=50;
  const type=control("Chart type",Object.entries(kinds).filter(([k])=>id==="portfolio"||!["candle","volume"].includes(k)));
  const axis=control("Group by",dims),value=control("Value",metrics),compare=control("Second value",metrics);
  const reducer=control("Calculation",[["sum","Sum"],["avg","Average"],["min","Minimum"],["max","Maximum"]]);
  const history=control("Price history");history.type="checkbox";history.wrap.className="check";
  const help=el("p");
  const current=()=>{
    const kind=type.value;
    const ohlc=["candle","volume"].includes(kind)||(id==="portfolio"&&["area","line"].includes(kind)&&history.checked);
    const bins=kind==="histogram",pair=["grouped","stacked","scatter","bubble"].includes(kind);
    const time=axis.value==="@time"&&!bins;
    return {kind,pair,bins,ohlc,time};
  };
  function refresh(){
    const {kind,pair,bins,ohlc,time}=current();
    history.wrap.hidden=!(id==="portfolio"&&["line","area"].includes(kind));
    axis.wrap.hidden=ohlc;value.wrap.hidden=bins||ohlc||time;compare.wrap.hidden=!pair;
    reducer.wrap.hidden=bins||ohlc||time||(!pair&&value.value.startsWith("@"));
    help.textContent=ohlc?"Uses the selected holding’s simulated history. Select a ticker to switch.":bins?"Group by a numeric field to count records in 16 equal-width intervals.":time?"Live totals update when fresh observations arrive.":kind==="gauge"?"Gauges are relative to the largest visible value.":pair?"Choose two measures. For a scatter or bubble plot, the second measure sets the horizontal axis. Bubble size reflects record count.":"Click a mark to filter the grid. Drag across a series to zoom into a range.";
  }
  function populate(p){
    type.value=p.kind;axis.value=p.axis;value.value=p.measure;heading.value=p.title;
    compare.value=p.second||nums.find(([key])=>key!==p.measure)?.[0]||"@count";
    reducer.value=["bins","ohlc"].includes(p.operation)?"sum":p.operation;
    history.checked=p.operation==="ohlc";refresh();
  }
  pick.onchange=()=>{if(pick.value!=="custom")populate(presets[id][Number(pick.value)])};
  for(const f of [axis,type,value,reducer,compare,history])f.onchange=()=>{pick.value="custom";refresh()};
  show("Configure chart "+(index+1),"Apply chart",async()=>{
    const {kind,pair,bins,ohlc,time}=current();
    if(bins&&!nums.some(([key])=>key===axis.value))throw Error("Histograms need a numeric grouping field.");
    if(time&&!["line","area","sparkline"].includes(kind))throw Error("Choose a line, area or sparkline for live observations.");
    if(pair&&compare.value===value.value)throw Error("Choose two different measures.");
    if(kind==="stacked"||kind==="grouped"){
      if(unit(schema,value.value)!==unit(schema,compare.value))throw Error("Bars on one axis need matching units.");
    }
    const name=heading.value.trim()||kinds[kind]+" · "+title(schema,axis.value);
    const next=spec(name,kind,ohlc?"id":axis.value,ohlc?"cents":bins?"@count":time?"qty":value.value,
      ohlc?"ohlc":bins?"bins":reducer.value,pair?compare.value:"");
    const layout=structuredClone(ui.layout);
    layout.dashboard.panels[index]=next;
    send({layout});
  });
  body.append(pick.wrap,heading.wrap,type.wrap,history.wrap,axis.wrap,value.wrap,compare.wrap,reducer.wrap,help,
    button("Restore both defaults",()=>{send({layout:initialLayout(id,{...ui.layout,dashboard:null})});document.querySelector("dialog").close()}));
  populate(base);
  const initial=presets[id].findIndex(p=>p.title===base.title&&p.kind===base.kind);
  if(initial>=0)pick.value=String(initial);
}
