// Starts an Odin app built for the page (bindings/odin/web/build.sh): its
// files handed to zgx, its module instantiated with wasm-bindgen's imports
// and Odin's, then its main run; zgx keeps it running with the page.
import init from "./app.js";
import { memory } from "./odin_env.js";
import { root, files } from "./files.js";
const bytes = (text) => Uint8Array.from(atob(text), (c) => c.charCodeAt(0));
globalThis.zgxAppFiles = {
	root,
	files: Object.fromEntries(Object.entries(files).map(([path, text]) => [path, bytes(text)])),
};
const wasm = await init({ module_or_path: new URL("./app_bg.wasm", import.meta.url) });
memory.setExports(wasm);
memory.setMemory(wasm.memory);
wasm._start();
