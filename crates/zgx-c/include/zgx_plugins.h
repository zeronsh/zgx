/* Plugins (crates/zgx-c/src/plugins/, the `plugins` feature): wasm
 * modules written with zgx's Odin bindings, built for wasi_wasm64p32, whose
 * `main` calls `ui.run` (or `ui.plugin`). Each has a memory and handles of
 * its own and the system through WASI; its calls to zgx, every function of
 * these headers, are translated at the edge. */
#ifndef ZGX_PLUGINS_H
#define ZGX_PLUGINS_H
#include "zgx.h"
#ifdef __cplusplus
extern "C" {
#endif
typedef struct zgx_plugin zgx_plugin;
/* Loads the module (len bytes) into runtime and runs its main; null when it
 * isn't a plugin or its main failed (said on stderr). */
zgx_plugin *zgx_plugin_load(const zgx_runtime *runtime, const uint8_t *wasm, size_t len);
/* The view its ui.plugin build makes, as zgx_view_build's; null if none. */
zgx_view *zgx_plugin_view(zgx_plugin *plugin);
/* Ends it: once no view it made is mounted. */
void zgx_plugin_free(zgx_plugin *plugin);
#ifdef __cplusplus
}
#endif
#endif
