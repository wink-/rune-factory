// Rune selects the host renderer. Use ?renderer=cpu for the CPU fallback.
const params = new URL(location.href).searchParams;
if (params.get("renderer") === "cpu") window.RUNE_CPU_FIRST = "only";
// Choose before preloading. Fetching the combined WebGL2 backend costs extra on WebGPU hosts.
async function chooseBundle() {
    if (params.get("renderer") === "cpu") return "app";
    try {
        const adapter = await navigator.gpu?.requestAdapter();
        if (adapter && !adapter.info?.isFallbackAdapter) return "app";
    } catch {
        // A browser can expose WebGPU but decline to grant an adapter.
    }
    return "app-webgl";
}
const fromApi = params.get("source") === "api";
async function snapshot() {
    if (!fromApi) return undefined;
    const response = await fetch("./api/shipments", {
        headers: { Accept: "application/json" },
        mode: "same-origin",
        cache: "no-store",
    });
    if (!response.ok) throw new Error("Shipment request failed (" + response.status + ")");
    return response.text();
}
try {
    const bundle = await chooseBundle();
    const preload = document.createElement("link");
    preload.rel = "preload";
    preload.as = "fetch";
    preload.crossOrigin = "anonymous";
    preload.href = new URL(`./${bundle}_bg.wasm`, import.meta.url);
    document.head.append(preload);
    const { default: init, report, start } = await import(`./${bundle}.js`);
    const [wasm, rows] = await Promise.all([init(), snapshot()]);
    start(rows);
    if (params.get("probe") === "1") {
        window.readDispatch = () => ({
            ...JSON.parse(report()),
            wasmBytes: wasm.memory.buffer.byteLength,
        });
    }
} catch (err) {
    const boot = document.getElementById("boot");
    if (boot) boot.textContent = fromApi
        ? "Could not open the shipment snapshot. Check the data service and reload."
        : "Dispatch could not start. Serve this folder over HTTPS or localhost and reload.";
    console.error(err);
}
