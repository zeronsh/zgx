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
void zgx_clear_toasts(const zgx_runtime *runtime);
/* Each toast showing, oldest first, to `f`: its id and title, lent for the
 * call. How many there are; read in an effect, it follows them. */
typedef void (*zgx_toast_fn)(void *data, void *user, uint64_t id, const uint8_t *title, size_t len);
size_t zgx_toasts_showing(const zgx_runtime *runtime, zgx_toast_fn f, void *data, void *user);

/* How tooltips wait on this thread from now on, in ms (null: the system's
 * again): the rest before one shows; how soon after another the next is a
 * reshow, and how long that waits; whether the soon counts from the last
 * one's opening. A tooltip's own delay (ZGX_EXTRA_TOOLTIP_DELAY) waits its
 * own. */
typedef struct zgx_tooltip_timing {
    double delay_ms, reshow_within_ms, reshow_delay_ms;
    bool reshow_from_open;
} zgx_tooltip_timing;
void zgx_set_tooltip_timing(const zgx_tooltip_timing *timing);

/* Makes this area's kinds and properties work: call it before building
 * one. An app that never calls it doesn't link the area (its views and
 * their code); a kind or property of it built before is not made. */
void zgx_area_overlays(void);
/* From now on an element's id is what a menu's `open_over` finds its item
 * by: call it before the first tree holding an `open_over` builds. Until
 * then named elements pay nothing for it. */
void zgx_ids_on(void);

#ifdef __cplusplus
}
#endif

#endif
