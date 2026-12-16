import { createGrid, ClientSideRowModelModule, QuickFilterModule, ColumnApiModule,
  RowApiModule, NumberEditorModule, RowSelectionModule } from "ag-grid-community";

export function mount(parent, columns, rows) {
  const shell = document.createElement("div");
  shell.className = "ag-shell";
  const filter = document.createElement("input");
  filter.type = "search";
  filter.placeholder = "Search all columns";
  filter.setAttribute("aria-label",filter.placeholder);
  const div = document.createElement("div");
  shell.append(filter,div);
  parent.append(shell);
  const api = createGrid(div,{
    columnDefs:columns.map(({field,title,width,type,editable}) => ({
      field,headerName:title,width,editable,cellDataType:type ?? "text"
    })),
    rowData:rows, getRowId:p => p.data.id, animateRows:false,
    cacheQuickFilter:true, rowHeight:34,headerHeight:35,
    rowSelection:{mode:"multiRow",checkboxes:false,headerCheckbox:false,enableClickSelection:true}
  }, { modules:[ClientSideRowModelModule,QuickFilterModule,ColumnApiModule,
                RowApiModule,NumberEditorModule,RowSelectionModule] });
  const search = q => { filter.value = q; api.setGridOption("quickFilterText",q); };
  filter.oninput = () => search(filter.value);
  return {
    root:div, search,
    sort(field,descending) {
      if (!api.applyColumnState({state:[{colId:field,sort:descending?"desc":"asc"}],
          defaultState:{sort:null}})) throw Error("Unknown column");
    },
    get state() {
      const count = api.getDisplayedRowCount();
      return { count, firstId:api.getDisplayedRowAtIndex(0)?.data.id,
        lastId:api.getDisplayedRowAtIndex(count-1)?.data.id };
    },
    get selection() { return api.getSelectedRows().map(row => row.id); },
    dispose() { api.destroy(); shell.remove(); }
  };
}
