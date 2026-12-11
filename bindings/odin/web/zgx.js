// Starts an Odin app built for the page (bindings/odin/web.sh): its
// module instantiated with wasm-bindgen's imports and Odin's, then its
// main run; zgx keeps it running with the page.
import init from "./app.js";
import { memory } from "./odin_env.js";
const wasm = await init({ module_or_path: new URL("./app_bg.wasm", import.meta.url) });
memory.setExports(wasm);
memory.setMemory(wasm.memory);
wasm._start();
