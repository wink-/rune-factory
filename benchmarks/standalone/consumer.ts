import "@rune-factory/grid";
import type { CellChange, GridColumn, GridOptions, RuneGrid } from "@rune-factory/grid";

const grid: RuneGrid = document.createElement("rune-grid");
const columns: GridColumn[] = [{field:"units",type:"number",editable:true}];
const options: GridOptions = {remember:{hidden:false},highlightMatches:true};
grid.columns = columns;
grid.options = options;
grid.rows = [{id:"a",units:100}];
grid.addEventListener("cell-change", e => {
  const change: CellChange = e.detail;
  console.log(change.value);
});
grid.addEventListener("state-change", e => console.log(e.detail.firstId));
grid.addEventListener("click", e => console.log(e.clientX));
void grid.ready.then(g => g.sort("units"));
