// Serve this directory intact on the application's origin. No global CSS or bundler required.
const local = file => new URL(file, import.meta.url);
let compiled;
function getModule() {
  return compiled ??= (async () => {
    const response = await fetch(local("bindings_bg.wasm"));
    if (!response.ok) throw Error("Grid module request failed (" + response.status + ")");
    return response.headers.get("content-type")?.split(";")[0] === "application/wasm"
      ? WebAssembly.compileStreaming(response)
      : WebAssembly.compile(await response.arrayBuffer());
  })().catch(error => { compiled = null; throw error; });
}

function pack(columns, rows, idField) {
  if (!Array.isArray(columns) || !columns.length || !Array.isArray(rows))
    throw TypeError("Supply columns and rows as arrays");
  const seen = new Set();
  const fields = columns.map(({field, title = field, type = "text", width = 0, editable = false}) => {
    if (typeof field !== "string" || !field || seen.has(field) || typeof title !== "string")
      throw TypeError("Column fields must be unique, nonempty strings");
    if (!["number","text"].includes(type) || !Number.isFinite(width) || width < 0 || width > 10000)
      throw TypeError("Invalid column type or width for " + field);
    if (field === idField && editable) throw TypeError("Row IDs are read-only");
    seen.add(field);
    return {field, title, numeric: type === "number", width, editable};
  });
  const ids = new Set();
  const records = rows.map(row => {
    const key = row[idField];
    if (!((typeof key === "string" && key.length) || Number.isSafeInteger(key)))
      throw TypeError("Each row needs a nonempty string or safe integer " + idField);
    const id = String(key);
    if (ids.has(id)) throw TypeError("Missing or duplicate row ID " + id);
    ids.add(id);
    return [id, fields.map(({field,numeric}) => {
      const value = Object.hasOwn(row,field) ? row[field] : null;
      if (value == null) return null;
      if (!numeric) return String(value);
      if (!Number.isFinite(value)) throw TypeError("Expected a finite number in " + field);
      return value;
    })];
  });
  return {columns:fields, rows:records};
}

export class RuneGrid extends HTMLElement {
  #columns;
  #rows = [];
  #options = {};
  #frame;
  #api;
  #queued = false;
  #query = "";
  #state;
  #status;
  #resolve;
  #reject;
  #configured = false;
  #failed = false;
  #saved;
  #activeKey;
  #applied;
  #remember;
  ready = this.#promise();

  #promise() {
    const promise = new Promise((resolve,reject) => {
      this.#resolve = resolve;
      this.#reject = reject;
    });
    // Hosts can use grid-error without also subscribing to the promise.
    promise.catch(() => {});
    return promise;
  }

  constructor() {
    super();
    const root = this.attachShadow({mode:"open"});
    const style = document.createElement("style");
    style.textContent = ":host{display:block;min-width:0;height:440px;position:relative}:host([hidden]){display:none}iframe{display:block;border:0;width:100%;height:100%}[role=status]{position:absolute;inset:0;display:grid;place-items:center;font:14px system-ui;color:#425573;background:#f6f8fb;padding:16px}[hidden]{display:none}";
    this.#status = document.createElement("div");
    this.#status.setAttribute("role","status");
    this.#status.textContent = "Loading grid…";
    root.append(style,this.#status);
  }

  static observedAttributes = ["height","storage-key","label","dark","id-field"];
  attributeChangedCallback(name, old, value) {
    if (old === value) return;
    if (name === "height") {
      this.style.height = value && /^\d+$/.test(value) ? value + "px" : value ?? "";
    } else this.#schedule();
  }

  connectedCallback() {
    for (const prop of ["columns","rows","options"]) {
      if (Object.hasOwn(this,prop)) {
        const value = this[prop];
        delete this[prop];
        this[prop] = value;
      }
    }
    this.#schedule();
  }

  disconnectedCallback() {
    this.#api?.dispose();
    this.#frame?.remove();
    this.#api = this.#frame = this.#state = this.#applied = undefined;
    this.#configured = false;
    this.#failed = false;
    this.#reject(new DOMException("Grid removed","AbortError"));
    this.ready = this.#promise();
  }

  get columns() { return this.#columns; }
  set columns(value) { this.#columns = value; this.#schedule(); }
  get rows() { return this.#rows; }
  set rows(value) { this.#rows = value; this.#schedule(); }
  get options() { return this.#options; }
  set options(value) { this.#options = value ?? {}; this.#schedule(); }
  get state() { return this.#state; }
  get wasmBytes() { return this.#api?.bytes() ?? 0; }
  get #rowKey() { return this.getAttribute("id-field") || "id"; }

  search(text) {
    this.#query = String(text);
    if (this.#api) this.#api.command(JSON.stringify({search:this.#query}));
    else this.#configured = false;
  }

  async sort(field, descending = false) {
    await this.ready;
    this.#api.command(JSON.stringify({sort:[field,descending]}));
  }

  async resetColumns() {
    await this.ready;
    this.#api.command(JSON.stringify("resetColumns"));
  }

  #schedule() {
    if (!this.isConnected || !this.#columns || this.#queued) return;
    if (this.#failed && !this.#frame) {
      this.#failed = false;
      this.ready = this.#promise();
    }
    this.#queued = true;
    queueMicrotask(() => {
      this.#queued = false;
      if (!this.isConnected) return;
      if (!this.#frame) this.#mount();
      else if (this.#api) {
        try {
          this.#api.command('{"replace":' + this.#snapshot() + '}');
          this.#accept();
        } catch (error) {
          if (this.#applied) {
            this.#columns = this.#applied.columns;
            this.#rows = this.#applied.rows;
            this.#options = this.#applied.options;
          }
          this.#fail(error);
        }
      } else this.#configured = false;
    });
  }

  #accept() {
    this.#applied = {columns:this.#columns, rows:this.#rows, options:this.#options};
  }

  #snapshot() {
    const {multiTerm=true,highlightMatches=true,remember=true} = this.#options;
    const schema = pack(this.#columns,this.#rows,this.#rowKey);
    const key = this.getAttribute("storage-key");
    this.#remember = remember === false ? {widths:false,order:false,hidden:false}
      : {widths:true,order:true,hidden:true,...remember};
    this.#activeKey = key && Object.values(this.#remember).some(Boolean)
      ? "rune-grid.columns.v1." + key : null;
    let preferences;
    if (this.#activeKey) {
      try { preferences = JSON.parse(localStorage.getItem(this.#activeKey)); }
      catch { this.#emit("storage-error",this.#activeKey); }
    }
    this.#configured = true;
    this.#saved = undefined;
    const label = this.getAttribute("label") || "Records";
    this.#frame.title = label;
    return JSON.stringify({...schema, label, preferences, remember:this.#remember,
      dark:this.hasAttribute("dark"), query:this.#query,
      search:{multi_term:multiTerm,highlight_matches:highlightMatches}});
  }

  async #mount() {
    const frame = this.#frame = document.createElement("iframe");
    try {
      if (local("frame.html").origin !== location.origin) throw Error("Host Rune Grid on the page's origin");
      this.#status.hidden = false;
      this.#status.textContent = "Loading grid…";
      const loaded = new Promise((resolve,reject) => {
        frame.onload = resolve;
        frame.onerror = () => reject(Error("Unable to load grid frame"));
      });
      frame.src = local("frame.html").href;
      this.shadowRoot.prepend(frame);
      const [module] = await Promise.all([getModule(),loaded]);
      if (this.#frame !== frame) return;
      const api = await frame.contentWindow.runeMount(module,this.#snapshot(),
        (name,detail) => {
          if (frame === this.#frame) this.#receive(name,detail);
        },this.getAttribute("renderer") === "cpu");
      if (this.#frame !== frame) { api.dispose(); return; }
      this.#api = api;
      if (!this.#configured) this.#schedule();
      else this.#accept();
    } catch(error) {
      if (this.#frame === frame) this.#fail(error);
    }
  }

  #emit(name,detail) {
    this.dispatchEvent(new CustomEvent(name,{detail,bubbles:true,composed:true}));
  }

  #receive(name,detail) {
    if (name === "grid-error") return this.#fail(detail);
    if (name === "cell-change") {
      const index = this.#rows.findIndex(row => String(row[this.#rowKey]) === detail.id);
      if (index >= 0) {
        this.#rows = this.#rows.slice();
        this.#rows[index] = {...this.#rows[index],[detail.field]:detail.value};
        if (this.#applied) this.#applied.rows = this.#rows;
      }
    }
    if (name === "state-change") {
      this.#state = detail;
      this.#query = detail.query;
      this.#status.hidden = true;
      if (this.#activeKey) {
        const saved = JSON.stringify(detail.columns);
        if (this.#saved !== undefined && saved !== this.#saved) {
          try {
            if (saved === "{}") localStorage.removeItem(this.#activeKey);
            else localStorage.setItem(this.#activeKey,saved);
          } catch { this.#emit("storage-error",this.#activeKey); }
        }
        this.#saved = saved;
      }
      this.#resolve(this);
    }
    this.#emit(name,detail);
  }

  #fail(error) {
    const message = String(error?.message ?? error);
    this.#reject(new Error(message));
    if (!this.#state) {
      this.#failed = true;
      this.#status.textContent = message;
      this.#status.hidden = false;
      this.#frame?.remove();
      this.#frame = this.#api = undefined;
    }
    this.#emit("grid-error",message);
  }
}

if (!customElements.get("rune-grid")) customElements.define("rune-grid",RuneGrid);
