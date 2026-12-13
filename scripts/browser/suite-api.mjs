import assert from "node:assert/strict";
import {performance} from "node:perf_hooks";
import {origin,editor,reader} from "./live-api.mjs";

export const studio=process.env.GRID_SECOND_KEY, admin=process.env.GRID_ADMIN_KEY;
assert(studio && admin && studio!==editor && admin!==reader);
export async function call(name,body=null,token=editor,expected=200){
  const r=await fetch(origin+"/api/grid/"+name,{
    headers:{Authorization:"Bearer "+token,"Content-Type":"application/json"},
    method:body?"POST":"GET",body:body?JSON.stringify(body):undefined,
  });
  assert.equal(r.status,expected,name+" returned "+r.status);
  if(name.startsWith("download?")&&r.ok)return r;
  return r.json();
}
export const rows=(dataset,q={},key=editor)=>call("query",{dataset,...q},key);
const change=(r,values)=>({id:r.id,version:r.version,values});
export async function restore(dataset,before,keys){
  const {rows:current}=await rows(dataset), schema=(await call("session")).apps.find(s=>s.id===dataset);
  const updates=[];
  for(const r of before){
    const latest=current.find(c=>c.id===r.id);
    assert(latest);
    const values={};
    for(const key of keys){
      const col=schema.fields.findIndex(f=>f.key===key);
      if(latest.values[col]!==r.values[col]) values[key]=r.values[col];
    }
    if(Object.keys(values).length) updates.push(change(latest,values));
  }
  if(updates.length)await call("changes",{dataset,changes:updates});
}
export async function verify(report){
  const user=await call("session"),other=await call("session",null,studio);
  assert.equal(user.role,"editor");assert.equal(other.apps.length,5);
  assert.notEqual(other.tenant,user.tenant);
  await call("session",null,"invalid",401);
  await call("query",{dataset:"dispatch"},studio,403);
  await call("history?dataset=inventory",null,reader,403);
  await call("query",{dataset:"inventory",sort:[{key:"unknown",desc:false}]},reader,422);
  const q={dataset:"inventory",filters:[{key:"category",op:"in",values:["Austin","Boston"]},{key:"qty",op:"gte",values:["20"]}],sort:[{key:"category",desc:false},{key:"qty",desc:true}],summary:true};
  const page=await call("query",q);
  assert.equal(page.rows.length,192);
  assert(page.summary.count>192);
  for(const [i,r] of page.rows.entries()){
    assert(["Austin","Boston"].includes(r.values[2])&&Number(r.values[5])>=20);
    const prior=page.rows[i-1];
    if(prior)assert(prior.values[2]<r.values[2] || (prior.values[2]===r.values[2]&&Number(prior.values[5])>=Number(r.values[5])));
  }
  const a=(await rows("inventory")).rows.slice(0,2), b=(await rows("inventory",{},studio)).rows[0];
  const edits=changes=>({dataset:"inventory",changes});
  const patch=change(a[0],{qty:"155"});
  await call("changes",edits([patch]),reader,403);
  await call("changes",edits([change(a[0],{qty:"-1"})]),editor,422);
  await call("changes",edits([change(a[0],{value:"50"})]),editor,422);
  await call("changes",edits([patch,{...change(a[1],{qty:"33"}),version:0x7fffffff}]),editor,409);
  assert.deepEqual((await rows("inventory")).rows[0],a[0]);
  try{
    await call("changes",edits([patch]));
    assert.equal((await rows("inventory")).rows[0].values[5],"155");
    assert.deepEqual((await rows("inventory",{},studio)).rows[0],b);
    const latest=(await call("history?dataset=inventory",null,admin))[0];
    assert.equal(latest.actor,user.user);
    assert.equal(latest.changes.qty,"155");
    assert.equal(String(latest.previous.qty),a[0].values[5]);
    assert(!(await call("history?dataset=inventory",null,studio)).some(e=>e.actor===user.user));
  }finally{await restore("inventory",a,["qty"])}
  const all={dataset:"dispatch",summary:true};
  const first=await call("query",all);
  assert.equal(first.summary.count,1_000_000);
  const mark=performance.now();
  const cached=await call("query",all);
  report.repeatSummaryMs=Math.round((performance.now()-mark)*10)/10;
  console.log("Repeated shipment totals and page (ms)",report.repeatSummaryMs);
  assert.deepEqual(first.summary,cached.summary);
  const tail=await rows("dispatch",{offset:999997});
  assert.deepEqual(tail.rows.map(r=>r.id),["SH-999997","SH-999998","SH-999999"]);
  assert.equal((await rows("dispatch",{offset:1000000})).rows.length,0);
  // Check descending tie order and a nonzero offset in the reversed index.
  const ascending=await rows("dispatch",{sort:[{key:"status",desc:false}],offset:13});
  const descending=await rows("dispatch",{sort:[{key:"status",desc:true}],offset:1000000-192-13});
  assert.deepEqual(descending.rows,ascending.rows.reverse());
  const shipment=first.rows[0],cents=Number(shipment.values[6]);
  const adjust=(row,amount)=>call("changes",{dataset:"dispatch",changes:[change(row,{cents:String(amount)})]});
  const delta=cents<2_000_000_000?1:-1;
  try{
    await adjust(shipment,cents+delta);
    const changed=await call("query",all);
    assert(changed.revision>first.revision);
    assert.equal(changed.summary.total,first.summary.total+delta);
    const single=await call("query",{...all,search:shipment.id});
    assert.equal(single.summary.count,1);
    assert.equal(single.summary.total,cents+delta);
  }finally{
    const latest=(await rows("dispatch")).rows[0];
    if(Number(latest.values[6])!==cents)await adjust(latest,cents);
  }
  assert.deepEqual((await call("query",all)).summary,first.summary);
  console.log("Tenant isolation, roles, audit, numeric comparisons, sort precedence and atomic rollback passed");
  return q;
}
export async function checkExport(q,count){
  const start=performance.now();
  const {job}=await call("export",q);
  await call("status?job="+job,null,studio,403);
  await call("download?job="+job,null,reader,403);
  let result;
  do{
    if(performance.now()-start>180000)throw Error("Export timed out");
    await new Promise(r=>setTimeout(r,250));
    result=await call("status?job="+job);
  }while(result.state==="working");
  assert.equal(result.state,"ready");assert.equal(result.rows,count);
  const r=await call("download?job="+job);
  let size=0,lines=0;
  for await(const buf of r.body){size+=buf.length;for(const ch of buf)if(ch===10)lines++;}
  assert.equal(lines,count+1);
  return {rows:count,bytes:size,elapsedMs:Math.round(performance.now()-start)};
}
