import assert from "node:assert/strict";
import {call,studio} from "./suite-api.mjs";
import {reader,median} from "./live-api.mjs";

export async function projections(){
  const query={dataset:"dispatch"};
  const costs={axis:"status",measure:"cents",operation:"sum"};
  const req=(query,...plots)=>call("chart",{query,plots},reader);
  const expect=(q,plot,status,key=reader)=>call("chart",{query:q,plots:[plot]},key,status);
  await expect(query,costs,403,studio);
  await expect(query,costs,401,"invalid");
  for(const bad of [{axis:"tenant"},{measure:"id"},{second:"other"},{operation:"other"},{operation:"ohlc"}]){
    await expect(query,{...costs,...bad},422);
  }
  const result=await req(query,costs);
  const total=await call("query",{...query,summary:true});
  const buckets=result.plots[0];
  assert.equal(buckets.reduce((a,b)=>a+b.count,0),1_000_000);
  assert.equal(buckets.reduce((a,b)=>a+b.value,0),total.summary.total);
  const narrow={...query,filters:[{key:"status",op:"eq",values:["Delayed"]}]};
  const filtered=await req(narrow,costs);
  assert.deepEqual(filtered.plots[0],[buckets.find(b=>b.key==="Delayed")]);
  const inv={dataset:"inventory"};
  const limited=await req(inv,{axis:"id",measure:"@count",operation:"sum"});
  assert.match(limited.plots[0].error,/512 groups/);
  await call("chart",{query,plots:[costs,costs,costs]},reader,422);
  const [bins,turns]=(await req(inv,{axis:"qty",measure:"@count",operation:"bins"},{axis:"category",measure:"turns",operation:"avg"})).plots;
  assert.equal(bins.reduce((a,b)=>a+b.count,0),2500);
  assert.equal(turns.length,3);
  assert(bins.every((b,i)=>!i||Number(b.key)===Number(bins[i-1].end)+1));
  const single=await call("query",{...inv,summary:true,filters:[{key:"qty",op:"gte",values:[bins[2].key]},{key:"qty",op:"lte",values:[bins[2].end]}]});
  assert.equal(single.summary.count,bins[2].count);
  const quote={axis:"id",measure:"cents",operation:"ohlc",ticker:"ARC"};
  const pf=await req({dataset:"portfolio"},quote);
  assert.equal(pf.plots[0].length,64);
  assert(pf.plots[0].every(c=>c.low<=Math.min(c.open,c.value)&&Math.max(c.open,c.value)<=c.high&&c.ticker==="ARC"));
  assert.equal(pf.sparks.ARC.at(-1),pf.plots[0].at(-1).value);
  const empty=await req({dataset:"portfolio",search:"never-a-ticker"},quote);
  assert.deepEqual(empty.plots,[[]]);assert.deepEqual(empty.sparks,{});
  console.log("Chart totals, numeric bins, identities, candle ranges, empty filters and roles passed");
  const timings=[];
  for(let i=0;i<6;i++){
    const start=performance.now();
    const {plots}=await req(query,{...costs,axis:"service"},{axis:"status",measure:"@count",operation:"sum"});
    const elapsed=performance.now()-start;
    for(const plot of plots)assert.equal(plot.reduce((n,p)=>n+p.count,0),1_000_000);
    if(i)timings.push(elapsed);
  }
  return {rows:1_000_000,panels:2,requests:timings.length,medianMs:median(timings),maxMs:median(timings,1)};
}
