/* zgx's `events` area (crates/zgx-c/src/events.rs): included by zgx.h. */
#ifndef ZGX_EVENTS_H
#define ZGX_EVENTS_H

#ifdef __cplusplus
extern "C" {
#endif

/* An event, as a handler is given it (zgx_script::native::areas::events):
 * live for the call. `kind` is ZGX_EVENT_*'s order in the Odin bindings'
 * events.odin (key, key up, press, release, pointer move, hover, focus,
 * blur, wheel, pinch, double click, aux click, resize, mount, visible); `flags`
 * shift 1, ctrl 2, alt 4, meta 8, cmd 16, repeat 32, editing 64, on 128,
 * locked 256. */
typedef struct zgx_event {
    uint32_t kind, flags, clicks, button;
    float x, y, local_x, local_y, dx, dy, scale, width, height;
    const uint8_t *key;
    size_t key_len;
    const uint8_t *code;
    size_t code_len;
} zgx_event;

/* A handler (the events area's properties): true back takes the event. */
typedef bool (*zgx_event_fn)(void *data, void *user, const zgx_event *event);

#ifdef __cplusplus
}
#endif

#endif
