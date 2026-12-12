// Odin's runtime for a page (odin.js, loaded first as a plain script) as
// the "odin_env" module wasm-bindgen's glue imports, over one memory
// interface: zgx.js gives it the module's exports once instantiated.
const odin = globalThis.odin;
export const memory = new odin.WasmMemoryInterface();
memory.setIntSize(4);
const env = odin.setupDefaultImports(memory).odin_env;
export const write = (...a) => env.write(...a);
export const trap = (...a) => env.trap(...a);
export const alert = (...a) => env.alert(...a);
export const abort = (...a) => env.abort(...a);
export const evaluate = (...a) => env.evaluate(...a);
export const open = (...a) => env.open(...a);
export const time_now = (...a) => env.time_now(...a);
export const tick_now = (...a) => env.tick_now(...a);
export const time_sleep = (...a) => env.time_sleep(...a);
export const sqrt = (...a) => env.sqrt(...a);
export const sin = (...a) => env.sin(...a);
export const cos = (...a) => env.cos(...a);
export const pow = (...a) => env.pow(...a);
export const fmuladd = (...a) => env.fmuladd(...a);
export const ln = (...a) => env.ln(...a);
export const exp = (...a) => env.exp(...a);
export const ldexp = (...a) => env.ldexp(...a);
export const rand_bytes = (...a) => env.rand_bytes(...a);
