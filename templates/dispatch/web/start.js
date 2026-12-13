import { connect } from "./live.js";

const form = document.getElementById("login");
const key = document.getElementById("key");
const output = form.querySelector("output");
const submit = form.querySelector("button");
const opening = document.getElementById("opening");
const renderer = new URL(location.href).searchParams.get("renderer");
const cpu = renderer === "cpu";
if (cpu) window.RUNE_CPU_FIRST = "only";

async function load() {
  // Rune probes the device after CPU startup. A second adapter request here serializes cold starts.
  const useGL = renderer === "webgl" || (!cpu && !navigator.gpu?.requestAdapter);
  const bundle = useGL ? "app-webgl" : "app";
  const [api, binary] = await Promise.all([
    import("./" + bundle + ".js"),
    WebAssembly.compileStreaming(fetch("./" + bundle + "_bg.wasm")),
  ]);
  const wasm = await api.default({ module_or_path: binary });
  return { api, wasm };
}
let ready = false;
const module = load().then(result=>{ready=true;return result;});
module.catch(() => {output.textContent="The grid failed to load. Reload to retry.";});

// Reuse the authenticated response. Rune removes this read-only preview on its first draw.
function preview(page) {
  if(ready || !page.rows.length) return;
  const table=opening.querySelector("table");
  const body=table.tBodies[0];
  body.replaceChildren();
  const visibleRows=Math.max(1,Math.floor((innerHeight-205)/34));
  for(const shipment of page.rows.slice(0,visibleRows)) {
    const row=body.insertRow();
    for(const value of [shipment.id,shipment.client,shipment.destination,shipment.mode,
      shipment.status,shipment.units,"$"+(shipment.cents/100).toFixed(2)]) {
      row.insertCell().textContent=value;
    }
  }
  body.rows[0].cells[0].setAttribute("elementtiming","first-shipment");
  table.hidden=false;
  form.hidden=true;
  opening.hidden=false;
}
async function login(token) {
  submit.disabled = true;
  submit.textContent = "Opening…";
  output.textContent = "";
  try {
    await connect(token, module, preview);
    sessionStorage.setItem("dispatch.session",token);
    key.value = "";
  } catch (error) {
    opening.hidden=true;
    form.hidden=false;
    sessionStorage.removeItem("dispatch.session");
    output.textContent = error.message;
    key.value = "";
    key.focus();
    submit.disabled = false;
    submit.textContent = "Open manifest";
  }
}
form.addEventListener("submit", e => {e.preventDefault(); login(key.value.trim());});
const prior = sessionStorage.getItem("dispatch.session");
if (prior) {
  form.hidden=true;
  opening.hidden=false;
  login(prior);
}
else key.focus();
