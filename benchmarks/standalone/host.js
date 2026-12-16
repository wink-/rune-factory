import { columns, manifest } from "./data.js";
const params = new URLSearchParams(location.search);
const rune = params.get("impl") !== "ag";
const testing = params.has("bench");
const rows = manifest(100000);
const byId = id => document.getElementById(id);
const link = byId("switch");
link.textContent = rune ? "View AG Grid →" : "View Rune Grid →";
link.href = rune ? "?impl=ag" : "?impl=rune";
const count = byId("count");
const note = byId("note");
const second = byId("second");
byId("reset").href = location.href;
function failure(error) {
  window.failure = note.textContent = String(error);
}
function mount(parent) {
  if (!rune) return lib.mount(parent, columns, rows);
  const grid = document.createElement("rune-grid");
  grid.setAttribute("label","Shipments");
  if (testing || params.get("renderer") === "cpu") grid.setAttribute("renderer","cpu");
  if (testing) grid.options = {highlightMatches:false,remember:false};
  else grid.setAttribute("storage-key","dispatch.demo."+parent.id);
  grid.addEventListener("grid-error",e => failure(e.detail));
  grid.addEventListener("cell-change",e => {
    note.textContent = e.detail.id + " updated to " + e.detail.value + " units in this grid.";
    window.lastEdit = e.detail;
  });
  grid.columns = columns;
  grid.rows = rows;
  parent.append(grid);
  return grid;
}
// Separate the model and accessible DOM milestones. Both include one more
// frame after observing the correct result. Neither is a physical paint clock.
async function settle(grid,expected,start) {
  let sawState = false, sawCell = false, stateMs;
  for (;;) {
    await new Promise(requestAnimationFrame);
    if (sawState) stateMs ??= performance.now()-start;
    if (sawCell) return {stateMs,cellMs:performance.now()-start};
    const state = grid.state;
    if (window.failure || performance.now()-start > 12000)
      throw Error(window.failure || JSON.stringify({expected,state}));
    if (!state || Object.keys(expected).some(k => expected[k] !== state[k])) continue;
    sawState = true;
    const root = rune ? grid.shadowRoot.querySelector("iframe")?.contentDocument : grid.root;
    const id = root?.querySelector('[role=row][aria-rowindex="' + (rune ? 1 : 2) +
      '"] [role=gridcell][aria-colindex="1"]')?.textContent;
    sawCell = id === expected.firstId;
  }
}
window.measure = async (method, args, expected) => {
  const start = performance.now();
  let grid = window.primaryGrid;
  if (method === "second") {
    grid = window.addSecond();
    byId("secondary").scrollIntoView();
  } else await grid[method](...args);
  return settle(grid,expected,start);
};
let lib;
try {
  window.started = performance.now();
  lib = await import(rune ? "./grid/grid.js" : "./ag.js");
  const first = window.primaryGrid = mount(byId("primary"));
  window.addSecond = () => window.peer = mount(byId("secondary"));
  if (testing) {
    window.boot = settle(first,{count:rows.length,firstId:rows[0].id,lastId:rows.at(-1).id},window.started);
  } else {
    const show = () => { count.value = first.state.count.toLocaleString("en-US") + " rows"; };
    if (rune) first.addEventListener("state-change",show);
    else byId("primary").addEventListener("input",show);
    await first.ready;
    show();
    second.disabled = false;
    second.onclick = () => {
      if (window.peer) {
        if (rune) window.peer.remove();
        else window.peer.dispose();
        window.peer = undefined;
        second.textContent = "Add second grid";
      } else {
        window.addSecond();
        second.textContent = "Remove second grid";
      }
    };
  }
} catch (e) { failure(e); }
