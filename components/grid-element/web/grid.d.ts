export interface GridColumn {
  field: string;
  title?: string;
  type?: "text" | "number";
  width?: number;
  editable?: boolean;
}
export interface GridOptions {
  multiTerm?: boolean;
  highlightMatches?: boolean;
  remember?: boolean | {widths?: boolean; order?: boolean; hidden?: boolean};
}
export interface GridState {
  revision: number;
  count: number;
  firstId: string | null;
  lastId: string | null;
  query: string;
  sort: [field: string, descending: boolean] | null;
  selected: string[];
  columns: {widths?: [string, number][]; order?: string[]; hidden?: string[]};
  search: {multi_term: boolean; highlight_matches: boolean};
}
export interface CellChange {
  id: string;
  field: string;
  oldValue: string | number | null;
  value: string | number;
}
export interface RuneGridEvents {
  "cell-change": CustomEvent<CellChange>;
  "state-change": CustomEvent<GridState>;
  "storage-error": CustomEvent<string>;
  "grid-error": CustomEvent<string>;
}
export class RuneGrid<Row extends object = Record<string,unknown>> extends HTMLElement {
  columns: GridColumn[] | undefined;
  rows: Row[];
  options: GridOptions;
  readonly ready: Promise<this>;
  readonly state: GridState | undefined;
  readonly wasmBytes: number;
  search(query: string): void;
  sort(field: string, descending?: boolean): Promise<void>;
  resetColumns(): Promise<void>;
  addEventListener<K extends keyof RuneGridEvents>(type: K,
    listener: (this: this, event: RuneGridEvents[K]) => void,
    options?: boolean | AddEventListenerOptions): void;
  addEventListener<K extends keyof HTMLElementEventMap>(type: K,
    listener: (this: HTMLElement,event: HTMLElementEventMap[K]) => void,
    options?: boolean | AddEventListenerOptions): void;
  addEventListener(type:string,listener:EventListenerOrEventListenerObject | null,
    options?:boolean | AddEventListenerOptions):void;
}
declare global {
  interface HTMLElementTagNameMap { "rune-grid": RuneGrid }
}
