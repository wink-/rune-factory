import init, { start, command, dispose } from "./bindings.js";

// Each element has its own global scope, WASM memory and focus.
window.runeMount = async (module, snapshot, receive, cpu) => {
  if (cpu) window.RUNE_CPU_FIRST = "only";
  const { memory } = await init({module_or_path: module});
  window.runeGridNotify = (name, raw) => {
    const data = JSON.parse(raw);
    queueMicrotask(() => receive(name, data));
  };
  start(snapshot);
  return { command, dispose, bytes: () => memory.buffer.byteLength };
};
