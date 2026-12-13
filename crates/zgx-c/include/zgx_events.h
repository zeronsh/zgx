/* zgx's `events` area (crates/zgx-c/src/events.rs): included by zgx.h. */
#ifndef ZGX_EVENTS_H
#define ZGX_EVENTS_H

#ifdef __cplusplus
extern "C" {
#endif

/* An event, as a handler is given it (zgx_script::native::areas::events):
 * live for the call. `kind` is ZGX_EVENT_*'s order in the Odin bindings'
 * events.odin (key, key up, press, release, pointer move, hover, focus,
 * blur, wheel, pinch, double click, aux click, resize, mount, visible, file hover,
 * navigate: `button` 0 back, 1 forward, pointer lock: `on` held while
 * locked); `flags`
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

/* Drag and drop (zgx_script::native::areas::events, ZGX_EXTRA_ON_DRAG on):
 * where a drag is, in the window's points and the element's own, its size,
 * where it was grabbed and whether it was dropped on a destination. */
typedef struct zgx_drag {
    float x, y, local_x, local_y, width, height, grab_x, grab_y;
    bool dropped;
} zgx_drag;
/* A source: false starts no drag; else its payload written at `payload`. */
typedef bool (*zgx_drag_fn)(void *data, void *user, uint64_t *payload);
/* A drag's handler: what it returns is read by drop_when (takes it),
 * on_drag_spring (sprang open) and drag_moves_window. */
typedef bool (*zgx_payload_fn)(void *data, void *user, uint64_t payload, const zgx_drag *at);
/* A paste's handler (ZGX_EXTRA_ON_PASTE): the clipboard's text, lent for
 * the call (`has_text` false where it holds none); true takes it. */
typedef bool (*zgx_paste_fn)(void *data, void *user, const uint8_t *text, size_t len, bool has_text);
/* Files dropped from another app: `count` of them (each its path, name,
 * size and media type: a zgx_file, zgx_platform.h's), lent for the call. */
struct zgx_file;
typedef bool (*zgx_files_fn)(void *data, void *user, const struct zgx_file *files, size_t count, const zgx_drag *at);
/* What a drag carries to other apps as it leaves the window
 * (ZGX_EXTRA_DRAG_EXPORT), listed by zgx_drag_export_item into `out`. */
typedef struct zgx_drag_export zgx_drag_export;
typedef void (*zgx_export_fn)(void *data, void *user, uint64_t payload, zgx_drag_export *out);
/* `kind`: 0 text, 1 a URL, 2 a file's path, 3 an encoded image (PNG, JPEG,
 * TIFF). */
void zgx_drag_export_item(zgx_drag_export *out, uint32_t kind, zgx_str bytes);

/* Makes this area's kinds and properties work: call it before building
 * one. An app that never calls it doesn't link the area (its views and
 * their code); a kind or property of it built before is not made. */
void zgx_area_events(void);

/* A copy out of a selectable region (ZGX_EXTRA_ON_COPY): its handler is
 * given the selection's text and HTML and `out`; it answers with
 * zgx_copy_answer(out, ...) and returns true, or returns false for the
 * selection's own text. */
typedef bool (*zgx_copy_fn)(void *data, void *user, const uint8_t *text, size_t text_len, const uint8_t *html, size_t html_len, void *out);
void zgx_copy_answer(void *out, zgx_str text, zgx_str html, bool has_html);
/* A type of the app's own beside it (after zgx_copy_answer): `mime`, its text. */
void zgx_copy_answer_type(void *out, zgx_str mime, zgx_str text);

/* A key binding (ZGX_EXTRA_KEYMAP: `a` points at `b` of them, live for
 * the build): its strokes ("cmd+k cmd+s": one to four, apart by spaces;
 * for a physical key, its modifiers alone), where it applies (a context
 * expression, empty: everywhere), the physical key it binds instead
 * ("Numpad1", empty: none), the app's action number, and whether pages
 * and terminals never get it first. */
typedef struct zgx_key_binding {
    zgx_str keys, when, code;
    uint64_t action;
    bool reserved;
} zgx_key_binding;
/* Told an action a keymap bound (ZGX_EXTRA_ON_ACTION); true handles it:
 * it goes no further and its key does nothing else. */
typedef bool (*zgx_action_fn)(void *data, void *user, uint64_t action);

#ifdef __cplusplus
}
#endif

#endif
