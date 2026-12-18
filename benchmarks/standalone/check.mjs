import { chromium } from "playwright";
import { strict as assert } from "node:assert";
import { serve } from "./serve.mjs";

const server = await serve();
const browser = await chromium.launch();
const errors = [];
const page = await browser.newPage({viewport:{width:1280,height:860}});
page.setDefaultTimeout(7000);
page.on("pageerror",e=>errors.push(e.message));
page.on("response",r=>{ if (!r.ok()) errors.push(r.url()); });
page.on("console",m=>{ if (m.type()==="error") errors.push(m.text()); });

async function press(loc, offset) {
  await loc.waitFor({state:"attached"});
  const b = await loc.boundingBox();
  await page.mouse.click(b.x+(offset ?? b.width/2),b.y+b.height/2);
}
async function drag(x,y,dx) {
  await page.mouse.move(x,y);
  await page.mouse.down();
  await page.mouse.move(x+dx,y,{steps:9});
  await page.mouse.up();
}
const frame = () => page.frames().find(f=>f.url().endsWith("/grid/frame.html"));
async function ready() {
  await page.waitForFunction(()=>window.primaryGrid?.state?.count===100000 || window.failure);
  assert.equal(await page.evaluate(()=>window.failure),undefined);
  const root = frame() ?? page;
  await root.getByRole("gridcell").first().waitFor({state:"attached"});
  assert.equal(await root.getByRole("grid").count(),1);
  assert.equal(await root.getByRole("columnheader").count(),7);
  assert.equal(await root.getByRole("gridcell").first().textContent(),"SH-000000");
  return root;
}

try {
  await page.goto(server.url+"report.html");
  await page.getByRole("button",{name:"Accessible cell"}).click();
  await page.locator("#cell[aria-pressed=true]").waitFor();
  assert.equal(await page.locator("#times tr").count(),8);
  await page.getByRole("button",{name:"Grid state"}).click();
  await page.locator("#state[aria-pressed=true]").waitFor();
  await page.goto(server.url+"?impl=ag");
  await ready();
  await page.getByRole("gridcell",{name:"SH-000000",exact:true}).click();
  await page.keyboard.press("ArrowDown");
  assert.equal(await page.evaluate(()=>document.activeElement.textContent),"SH-000001");
  await page.getByRole("searchbox").fill("off port");
  await page.waitForFunction(()=>primaryGrid.state.count===1212);

  await page.goto(server.url+"?renderer=cpu");
  const grid = await ready();
  await press(grid.getByRole("gridcell").first());
  await page.keyboard.press("ArrowDown");
  await page.waitForFunction(()=>primaryGrid.state.selected[0]==="SH-000001");
  await press(grid.getByRole("button",{name:"Edit Units for SH-000000, 1",exact:true}));
  await page.keyboard.press("Control+a");
  await page.keyboard.type("789");
  await page.keyboard.press("Enter");
  await page.waitForFunction(()=>window.lastEdit?.value===789);
  assert.equal(await page.evaluate(()=>primaryGrid.rows[0].units),789);
  await page.keyboard.press("Control+f");
  await page.keyboard.type("off port");
  await page.waitForFunction(()=>primaryGrid.state.count===1212);
  await grid.getByRole("gridcell",{name:"SH-000010",exact:true}).waitFor({state:"attached"});
  assert.deepEqual(await page.evaluate(()=>primaryGrid.state.search),
    {highlight_matches:true,multi_term:true});
  await page.evaluate(()=>primaryGrid.search(""));
  await page.waitForFunction(()=>primaryGrid.state.count===100000);
  const b = await grid.getByRole("columnheader",{name:"Customer"}).boundingBox();
  await drag(b.x+b.width-2,b.y+16,-40);
  await page.waitForFunction(()=>primaryGrid.state.columns.widths?.[0][1]===198);
  await drag(b.x+30,b.y+16,355);
  await page.waitForFunction(()=>primaryGrid.state.columns.order?.[2]==="customer");
  await press(grid.getByRole("button",{name:"Columns",exact:true}));
  await press(grid.getByRole("button",{name:"Hide Service",exact:true}));
  await page.waitForFunction(()=>primaryGrid.state.columns.hidden?.[0]==="service");
  const saved = await page.evaluate(()=>primaryGrid.state.columns);
  await page.reload();
  await page.waitForFunction(()=>window.primaryGrid?.state);
  assert.deepEqual(await page.evaluate(()=>primaryGrid.state.columns),saved);
  await page.evaluate(()=>primaryGrid.resetColumns());
  await page.waitForFunction(()=>!Object.keys(primaryGrid.state.columns).length);
  assert.equal(await page.evaluate(()=>localStorage.length),0);

  // A replacement that stops remembering widths must drop the ones it published before.
  const current = frame() ?? page;
  const header = current.getByRole("columnheader",{name:"Customer"});
  let box = await header.boundingBox();
  // The reset above animates the declared width back, so wait for the divider to settle.
  for (let still = 0, i = 0; still < 3 && i < 30; i++) {
    await page.waitForTimeout(100);
    const next = await header.boundingBox();
    still = next && Math.abs(next.x-box.x) < 0.5 && Math.abs(next.width-box.width) < 0.5 ? still+1 : 0;
    box = next;
  }
  await drag(box.x+box.width-2,box.y+16,-40);
  await page.waitForFunction(()=>primaryGrid.state.columns.widths?.[0][1]===198);
  const revision = await page.evaluate(()=>primaryGrid.state.revision);
  await page.evaluate(()=>{primaryGrid.options={remember:{widths:false}};});
  await page.waitForFunction(r=>primaryGrid.state.revision>r && !primaryGrid.state.columns.widths, revision);
  await page.evaluate(()=>{primaryGrid.options={};});
  await page.waitForFunction(r=>primaryGrid.state.revision>r+1, revision);
  await page.evaluate(()=>primaryGrid.resetColumns());
  await page.waitForFunction(r=>primaryGrid.state.revision>r+2 && !Object.keys(primaryGrid.state.columns).length, revision);
  assert.equal(await page.evaluate(()=>localStorage.length),0);

  await page.evaluate(()=>{ window.addSecond(); });
  await page.waitForFunction(()=>window.peer?.state?.count===100000);
  await page.evaluate(()=>peer.search("off port"));
  await page.waitForFunction(()=>peer.state.count===1212);
  assert.equal(await page.evaluate(()=>primaryGrid.state.count),100000);
  await page.evaluate(()=> {
    peer.remove();
    peer.setAttribute("id-field","sku");
    peer.columns = [{field:"product",title:"Product"},{field:"price",type:"number"}];
    peer.rows = [{sku:42,product:"Aster Office",price:7},{sku:2,product:"Portland",price:11}];
    peer.options = {multiTerm:false,remember:false,highlightMatches:false};
    peer.search("");
    document.getElementById("secondary").append(peer);
  });
  await page.waitForFunction(()=>peer.state?.count===2);
  await page.evaluate(()=>peer.sort("price",true));
  await page.waitForFunction(()=>peer.state.firstId==="2");
  await page.evaluate(()=>{peer.rows=[{sku:31,product:"Hot tea",price:2}];});
  await page.waitForFunction(()=>peer.state.firstId==="31");
  assert.equal(await page.evaluate(()=>peer.state.search.multi_term),false);
  await page.evaluate(()=> {
    peer.addEventListener("grid-error",e=>window.invalid=e.detail,{once:true});
    peer.rows = [peer.rows[0],peer.rows[0]];
  });
  await page.waitForFunction(()=>window.invalid?.includes("duplicate row"));
  assert.equal(await page.evaluate(()=>peer.state.count),1);
  assert.equal(await page.evaluate(()=>peer.rows.length),1);
  await page.evaluate(()=>{peer.rows=[];});
  await page.waitForFunction(()=>peer.state.count===0);
  await page.evaluate(()=>{peer.remove();});
  assert.equal(await page.locator("iframe").count(),1);
  assert.deepEqual(errors,[]);

  // Startup failures reject ready and commands promptly instead of hanging, and height maps to CSS.
  const failedPage = await browser.newPage({viewport:{width:1280,height:860}});
  try {
    await failedPage.route("**/bindings_bg.wasm", route => route.fulfill({status:404, body:""}));
    await failedPage.goto(server.url+"?renderer=cpu");
    await failedPage.waitForFunction(()=>window.failure?.includes("404"));
    const failure = await failedPage.evaluate(async () => {
      const grid = document.createElement("rune-grid");
      grid.setAttribute("height","480");
      grid.columns = [{field:"name"}];
      grid.rows = [{id:"a",name:"A"}];
      document.body.append(grid);
      let ready, sort;
      try { await grid.ready; ready = "resolved"; } catch (error) { ready = String(error.message ?? error); }
      try { await grid.sort("name"); sort = "resolved"; } catch (error) { sort = String(error.message ?? error); }
      return {height:grid.style.height, ready, sort};
    });
    assert.equal(failure.height,"480px");
    assert.match(failure.ready,/Grid module request failed \(404\)/);
    assert.match(failure.sort,/Grid module request failed \(404\)/);
  } finally {
    await failedPage.close();
  }
  console.log("Passed keyboard, ARIA roles, filtering, editing, saved layout, a narrower remember policy, two instances, reconnection, schema and row replacement, errors and recovery, startup failure, and height.");
} finally {
  await browser.close();
  server.close();
}
