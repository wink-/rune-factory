import {execFileSync} from "node:child_process";
import {randomBytes} from "node:crypto";
import assert from "node:assert/strict";
import {api,editor,origin,page,change} from "./live-api.mjs";

// The release gate provisions and revokes one dedicated local reader.
assert.equal(process.env.APP_ENV,"local");
assert.match(process.env.DATABASE_URL,/^postgres:\/\/dispatch:[a-f0-9]+@127\.0\.0\.1:55489\/postgres$/i);
const key=randomBytes(32).toString("hex");
const command=action=>execFileSync(process.argv[2],[action],{windowsHide:true,env:{
  ...process.env,GRID_TENANT:"main",GRID_USER:"local-check-reader",GRID_ROLE:"reader",GRID_ACCESS_KEY:key
}});
command("account");
try {
  const account=await (await api("grid/session",null,key)).json();
  assert.equal(account.role,"reader");
  const stream=await fetch(origin+"/api/events",{headers:{Authorization:"Bearer "+key},signal:AbortSignal.timeout(15000)});
  assert.equal(stream.status,200);
  const reader=stream.body.pipeThrough(new TextDecoderStream()).getReader();
  const first=await reader.read();
  assert.match(first.value,/data:\s*\d+/);
  command("revoke");
  await api("grid/session",null,key,401);
  await api("shipments",null,key,401);
  const {rows}=await page();
  await api("edits",[change(rows[0])],editor);
  const next=await reader.read();
  assert(next.done,"A revoked account still received revisions");
  console.log("Account provisioning, revocation and event stream shutdown passed");
} finally {
  command("revoke");
}
