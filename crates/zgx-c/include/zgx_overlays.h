/* zgx's `overlays` area (crates/zgx-c/src/overlays.rs): included by zgx.h. */
#ifndef ZGX_OVERLAYS_H
#define ZGX_OVERLAYS_H

#ifdef __cplusplus
extern "C" {
#endif

/* Toasts, shown over the interface: texts empty for
 * none; kind 0 info, 1 success, 2 warning, 3 error; duration_ms below 0 for
 * its kind's default. */
typedef struct zgx_toast_spec {
    zgx_str title, body;
    uint32_t kind;
    double duration_ms;
    zgx_str action_label;
    zgx_callback action;
    void *data, *user;
} zgx_toast_spec;
uint64_t zgx_toast(const zgx_runtime *runtime, const zgx_toast_spec *toast);
void zgx_dismiss_toast(const zgx_runtime *runtime, uint64_t id);

/* Makes this area's kinds and properties work: call it before building
 * one. An app that never calls it doesn't link the area (its views and
 * their code); a kind or property of it built before is not made. */
void zgx_area_overlays(void);

#ifdef __cplusplus
}
#endif

#endif
