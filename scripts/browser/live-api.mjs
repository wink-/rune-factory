import assert from "node:assert/strict";
import { performance } from "node:perf_hooks";

export const origin=process.env.APP_URL;
assert.match(origin,/^http:\/\/127\.0\.0\.1:\d+$/, "Only test the isolated local database");
export const editor=process.env.DISPATCH_EDITOR_KEY;
export const reader=process.env.DISPATCH_READER_KEY;
assert(editor && reader && editor!==reader);

export async function api(path,body,key=editor,status=200) {
  const r=await fetch(origin+"/api/"+path,{
    method:body?"POST":"GET", headers:{Authorization:"Bearer "+key,"Content-Type":"application/json"},
    body:body?JSON.stringify(body):undefined,
  });
  assert([status].flat().includes(r.status),path+" returned "+r.status);
  return r;
}
export async function page(query="") {
  return (await api("shipments?"+query)).json();
}
export function change(row,units=row.units,cents=row.cents){
  return {id:row.id,version:row.version,units,cents};
}
export async function restore(original) {
  const {rows}=await page();
  const corrections=original.map(r=>{
    const now=rows.find(s=>s.id===r.id);
    return now.units===r.units && now.cents===r.cents ? null : change(now,r.units,r.cents);
  }).filter(Boolean);
  if(corrections.length) await api("edits",corrections);
}

export function median(array,p=.5) {
  return Math.round([...array].sort((a,b)=>a-b)[Math.ceil(array.length*p)-1]*10)/10;
}
export async function multiTermSearch() {
  const {rows}=await (await api("shipments?q=off+port",null,reader)).json();
  assert.equal(rows.length,100);
  assert.equal(rows[0].id,"SH-000010");
  assert(rows.every(r=>r.client==="Aster Office" && r.destination==="Portland"));
  const groups=await (await api("groups?group=status&q=off+port",null,reader)).json();
  const result=await (await api("grid/query",{
    dataset:"dispatch",search:"  PORT   Off  ",summary:true
  },reader)).json();
  assert.equal(result.summary.count,12121);
  assert.equal(groups.reduce((n,g)=>n+g.shipments,0),result.summary.count);
  assert.deepEqual(result.rows.slice(0,100).map(r=>r.id),rows.map(r=>r.id));
  for (const text of ["off port","Office Portland"]) {
    const query=new URLSearchParams({q:text,phrase:"true"});
    assert.equal((await page(query)).rows.length,0);
    const exact=await (await api("grid/query",{dataset:"dispatch",search:text,phrase:true,summary:true},reader)).json();
    assert.equal(exact.summary.count,0);
  }
  const phrase=await page("q=Aster+Off&phrase=true");
  assert.equal(phrase.rows.length,100);
  assert(phrase.rows.every(row=>row.client==="Aster Office"));
  // LIKE wildcards in a term are literal characters.
  assert.equal((await (await api("shipments?q=off+%25",null,reader)).json()).rows.length,0);
}
export async function contract() {
  await api("shipments",null,"wrong",401);
  const {rows,editor:canEdit}=await page();
  assert(canEdit && rows.length===100);
  assert.equal(rows[0].id,"SH-000000");
  const x=rows[0], y=rows[1];
  await api("edits",[change(x)],reader,403);
  assert.equal((await (await api("shipments",null,reader)).json()).editor,false);
  await api("edits",[change(x,0)],editor,422);
  await api("edits",[change(x),change(x)],editor,422);
  await api("edits",[change(x,47),{...change(y),version:y.version+1}],editor,409);
  assert.deepEqual((await page()).rows[0],x,"Conflicting paste committed a partial update");
  // Overlap two writes against the same version. Only the winning transaction can be visible.
  try {
    const attempts=await Promise.all([47,48].map(n=>api("edits",[change(x,n)],editor,[200,409])));
    assert.deepEqual(attempts.map(r=>r.status).sort(),[200,409]);
    const winner=attempts.findIndex(r=>r.status===200);
    const saved=(await page()).rows[0];
    assert.equal(saved.units,47+winner);
    assert.equal(saved.version,x.version+1);
  } finally {
    await restore([x]);
  }
  const a=await page("sort=charge&desc=true");
  const b=await page("sort=charge&desc=true&after="+a.next);
  const combined=[...a.rows,...b.rows];
  assert.equal(new Set(combined.map(r=>r.id)).size,200);
  assert(combined.slice(1).every((r,i)=>combined[i].cents>r.cents || (combined[i].cents===r.cents && combined[i].id>r.id)));
  const narrow=await page("q=SH-999999");
  assert.deepEqual(narrow.rows.map(r=>r.id),["SH-999999"]);
  await multiTermSearch();
  const groups=await (await api("groups?group=status")).json();
  const total=groups.reduce((a,g)=>a+g.shipments,0);
  assert.equal(total,1000000);
  for(const format of ["csv","xlsx"]){
    const response=await api("export",{format,ids:[x.id,y.id]},reader);
    const file=Buffer.from(await response.arrayBuffer());
    if(format==="csv")assert(file.toString().includes(x.id));
    else assert.equal(file.toString("ascii",0,2),"PK");
  }
  console.log("Authorization, concurrent and atomic writes, keyset pages, grouping, export and one million rows passed");
}

export async function loadTest(){
  const samples=[];
  const start=performance.now();
  await Promise.all(Array.from({length:8},async(_,i)=>{
    for(let n=0;n<8;n++){
      const mark=performance.now();
      const {rows}=await page("sort="+["charge","id","units","mode"][(n+i)%4]+"&desc="+!!(n%2));
      assert.equal(rows.length,100);
      samples.push(performance.now()-mark);
    }
  }));
  return {requests:samples.length,clients:8,medianMs:median(samples),p95Ms:median(samples,.95),elapsedMs:Math.round(performance.now()-start)};
}

export async function searchTest(){
  const results={};
  for(const [name,q] of [["id","SH-999999"],["text","Montréal"],["empty","missing destination"]]){
    const samples=[];
    for(let n=0;n<5;n++){
      const start=performance.now();
      const {rows}=await page("q="+encodeURIComponent(q));
      samples.push(performance.now()-start);
      if(name==="id")assert.deepEqual(rows.map(r=>r.id),[q]);
      if(name==="text")assert(rows.length===100 && rows.every(r=>r.destination===q));
      if(name==="empty")assert.equal(rows.length,0);
    }
    results[name]={firstMs:Math.round(samples[0]*10)/10,medianMs:median(samples)};
  }
  return results;
}
