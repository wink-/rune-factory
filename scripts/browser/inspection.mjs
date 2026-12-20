// Exercise the real Workbench WASM and dialogs without a server, account or database.
import assert from "node:assert/strict";
import { mkdirSync } from "node:fs";
import { chromium } from "../../build/web-tools/node_modules/playwright/index.mjs";
import { byRole } from "./role.mjs";

const secret = "private-fixture";
const field = (key, title) => ({key,title,kind:"text",editable:false,width:155,options:[]});
const schema = {
  id:"inventory",name:"Inventory",caption:"Sample warehouse",action:"Receive",metric:"qty",
  fields:[field("id","Item"),field("label","Description"),{...field("qty","Quantity"),kind:"integer",editable:true}]
};
const result = {
  rows:[{id:"A1",version:1,values:["A1",secret,"12"]}],offset:0,revision:2,
  summary:{count:1,total:12,buckets:[]}
};
const url = "http://127.0.0.1/apps.html?app=inventory&renderer=cpu";
const browser = await chromium.launch({headless:true, ...(process.argv[2] && process.argv[2]!=="chromium" ? {channel:process.argv[2]} : {})});
try {
  const page = await browser.newPage({viewport:{width:1350,height:850}});
  page.setDefaultTimeout(9000);
  const errors = [];
  page.on("pageerror", e=>errors.push(e.message));
  await page.addInitScript(()=>sessionStorage.setItem("dispatch.session","local-test"));
  const dashboard = {visible:false,panels:[{title:"Quantity"},{title:"Orders"}]};
  const session = {user:secret,tenant:secret,role:"editor",apps:[schema],preferences:{inventory:{layout:{dashboard}}}};
  let failExport;
  const exportPending=new Promise(resolve=>{failExport=resolve});
  let failWrite;
  const writePending=new Promise(resolve=>{failWrite=resolve});
  await page.route("**/*", route=>{
    const path = new URL(route.request().url()).pathname.slice(1);
    if(path==="api/grid/session")return route.fulfill({json:session});
    if(path==="api/grid/query")return route.fulfill({json:result});
    if(path==="api/grid/events")return route.fulfill({contentType:"text/event-stream",body:": ready\n\n"});
    if(path==="api/grid/preferences")return route.fulfill({json:{}});
    if(path==="api/grid/export")return exportPending.then(()=>route.fulfill({status:503,json:{error:secret}}));
    if(path==="api/grid/changes")return writePending.then(()=>route.fulfill({status:409,json:{error:secret}}));
    if(/^(apps\.html|workbench\.css|[a-z-]+\.js)$/.test(path) && !path.startsWith("suite"))
      return route.fulfill({path:"templates/dispatch/web/"+path});
    if(/^(suite\.js|suite_bg\.wasm|Inter-[a-zA-Z]+\.ttf|snippets\/[\w./-]+\.js)$/.test(path))
      return route.fulfill({path:"build/web-grid/"+path});
    errors.push("Unexpected request "+path);
    return route.abort();
  });
  const read = ()=>page.evaluate(()=>window.inspectGrid());
  // A command reaches the host and is reflected back into Rune on a later frame.
  // Await the actual report on each poll so a pending Promise cannot satisfy the check.
  const waitForState=async (field,value)=>{
    const deadline=Date.now()+9000;
    do {
      const report=await read();
      if(report.state[field]===value)return report;
      await page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(resolve)));
    } while (Date.now()<deadline);
    assert.fail("Timed out waiting for "+field+" = "+value);
  };
  // Fails with the accessibility tree at the moment of the failure, the fixture's secret redacted. The
  // tree says whether a control was missing, disabled or named differently when a wait ran out.
  const failWithTree=async message=>{
    const tree=(await page.locator("body").ariaSnapshot().catch(()=>"(the accessibility tree could not be read)"))
      .split(secret).join("[redacted]");
    throw new Error([message,"Accessibility tree at the failure:","```yaml",tree,"```"].join("\n"));
  };
  // Waits for a locator; on a failed wait, fails with the accessibility tree.
  const showing=async locator=>{
    try { await locator.waitFor(); }
    catch (error) { await failWithTree(error.message); }
  };
  // A disabled control's mirror node carries aria-disabled until Rune has reflected the host's latest
  // state, which happens on a later frame than the host reports that state. A click sent in that gap
  // lands on a control Rune still holds disabled, and nothing happens: the Sort dialog then never
  // appeared. Wait for the control to be enabled, then deliver real input to the canvas at its box.
  const clickRune=async name=>{
    const control=byRole(page, "button",{name,exact:true});
    const deadline=Date.now()+9000;
    while (!(await control.isEnabled())) {
      if (Date.now()>deadline) await failWithTree("Timed out waiting for the button \""+name+"\" to be enabled");
      await page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(resolve)));
    }
    const box=await control.boundingBox();
    assert(box,name);
    await page.mouse.click(box.x+box.width/2,box.y+box.height/2);
  };
  const grid = byRole(page, "grid");
  await page.goto(url);
  await grid.waitFor();
  assert.equal(await page.evaluate(()=>typeof window.inspectGrid),"undefined");
  assert.equal(await page.evaluate(async()=> (await import("./suite.js")).request_inspection(1)),false);
  await page.goto(url+"&inspect=1");
  await grid.waitFor();
  const [first, second]=await Promise.all([read(),read()]);
  assert.deepEqual(first,second);
  const edit = report=>report.commands.find(c=>c.id==="grid.edit");
  assert.equal(edit(first).disabled_reason,"Select a row");
  assert.equal(await page.evaluate(()=>typeof window.readGrid),"undefined");
  await clickRune("Select A1");
  const selected=await waitForState("selected",1);
  assert.equal(edit(selected).enabled,true);
  assert(!JSON.stringify(selected).includes(secret));
  assert(selected.history.events.some(e=>e.reason==="selection" && e.after.selected===1));
  await clickRune("Export");
  const pending=await waitForState("exporting",true);
  assert.equal(pending.commands.find(c=>c.id==="grid.export").disabled_reason,"Export in progress");
  assert(edit(pending).enabled);
  failExport();
  const retriable=await waitForState("exporting",false);
  assert(retriable.commands.find(c=>c.id==="grid.export").enabled);
  assert(!JSON.stringify(retriable).includes(secret));
  await page.keyboard.press("Control+f");
  const dialog=byRole(page, "dialog",{name:"Filter records"});
  await dialog.waitFor();
  const search=dialog.getByLabel("Search records");
  await page.waitForFunction(()=>document.activeElement?.getAttribute("aria-label")==="Search records");
  await search.pressSequentially("sample");
  const modal=await read();
  assert(modal.commands.every(c=>!c.enabled));
  assert(!JSON.stringify(modal).includes("sample"));
  assert(modal.history.events.some(e=>e.command==="find" && e.source==="binding"));
  const add=dialog.getByRole("button",{name:"Add condition"});
  await add.click();
  await page.keyboard.type("North");
  assert.equal(await dialog.getByLabel("Value").last().inputValue(),"North");
  const remove=dialog.getByRole("button",{name:"Remove"});
  await remove.first().click();
  assert(await dialog.getByLabel("Value").evaluate(n=>n===document.activeElement));
  await remove.first().click();
  assert(await add.evaluate(n=>n===document.activeElement));
  await page.keyboard.press("Shift+Tab");
  assert(await search.evaluate(n=>n===document.activeElement));
  await page.keyboard.press("Escape");
  await dialog.waitFor({state:"hidden"});
  assert.equal((await read()).panel,"grid");
  await page.keyboard.press("Control+f");
  await dialog.waitFor();
  assert.equal(await search.inputValue(),"");
  mkdirSync("output/playwright",{recursive:true});
  await page.screenshot({path:"output/playwright/inspection.png"});
  await page.keyboard.press("Escape");
  await dialog.waitFor({state:"hidden"});
  await clickRune("Edit");
  const editor=byRole(page, "dialog",{name:"Edit A1"});
  await editor.getByLabel("Quantity").fill("94736");
  await editor.getByRole("button",{name:"Save changes"}).click();
  const saving=await waitForState("writing",true);
  assert(!JSON.stringify(saving).includes("94736"));
  await page.keyboard.press("Escape");
  await editor.waitFor({state:"hidden"});
  assert.equal((await read()).commands.find(c=>c.id==="grid.find").disabled_reason,"Save in progress");
  failWrite();
  const conflict=await waitForState("writing",false);
  assert(conflict.commands.find(c=>c.id==="grid.find").enabled);
  assert(!JSON.stringify(conflict).includes(secret));
  assert.equal(edit(conflict).disabled_reason,"Select a row");
  await clickRune("Sort");
  const sort=byRole(page, "dialog",{name:"Sort records"});
  const addSort=sort.getByRole("button",{name:"Add sort"});
  const columns=sort.getByLabel("Column");
  await showing(addSort);
  await addSort.click();
  assert.equal(await columns.count(),2);
  assert(await columns.last().evaluate(n=>n===document.activeElement));
  const removeSort=sort.getByRole("button",{name:"Remove"});
  await removeSort.last().click();
  assert(await columns.first().evaluate(n=>n===document.activeElement));
  await removeSort.first().click();
  assert(await addSort.evaluate(n=>n===document.activeElement));
  await page.keyboard.press("Escape");
  await sort.waitFor({state:"hidden"});
  session.role="reader";
  await page.reload();
  await grid.waitFor();
  const reader=await read();
  for(const id of ["grid.edit","grid.history","grid.primary"]){
    const command=reader.commands.find(c=>c.id===id);
    assert.equal(command.enabled,false);
    assert.equal(command.disabled_reason,"Read-only access");
  }
  await clickRune("Apps");
  const tile=byRole(page, "link",{name:/Inventory/});
  await tile.waitFor();
  assert.equal(new URL(page.url()).searchParams.get("inspect"),"1");
  const target=new URL(await tile.getAttribute("href"),page.url());
  assert.equal(target.searchParams.get("inspect"),"1");
  assert(!target.searchParams.has("probe"));
  assert.deepEqual(errors,[]);
  console.log("Workbench passed inspection opt-in, concurrent reads, redaction, selection, save and export failure recovery, command routing, dialog focus and app navigation.");
} finally {
  await browser.close();
}
