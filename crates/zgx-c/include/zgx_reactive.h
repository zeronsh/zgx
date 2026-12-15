/* zgx's `reactive` area (crates/zgx-c/src/reactive.rs): included by zgx.h. */
#ifndef ZGX_REACTIVE_H
#define ZGX_REACTIVE_H

#ifdef __cplusplus
extern "C" {
#endif

/* Effects: `f` now, then each time a state it read changes, until released. */
void *zgx_effect_new(const zgx_runtime *runtime, zgx_callback f, void *data, void *user);
void zgx_effect_release(void *effect);
/* `f`, what it sets updating what follows it once, after it returns. */
void zgx_batch(const zgx_runtime *runtime, zgx_callback f, void *data, void *user);

/* Timers: `f` after `ms`, then every `ms` while `repeat` and it returns true. */
typedef bool (*zgx_tick_fn)(void *data, void *user);
void *zgx_timer_new(double ms, bool repeat, zgx_tick_fn f, void *data, void *user);
bool zgx_timer_running(void *timer);
void zgx_timer_stop(void *timer);
/* Milliseconds since 1970 (a virtual clock's where one runs). */
double zgx_now(void);

/* Refs: what nodes with ZGX_EXTRA_REF set to one hold while mounted. Places
 * (`block`, `inline`, `align`): 0 start, 1 center, 2 end, 3 nearest. */
const void *zgx_ref_new(const zgx_runtime *runtime);
void zgx_ref_release(const void *ref);
uint32_t zgx_ref_count(const void *ref);
bool zgx_ref_bounds(const void *ref, float *out);
/* Its first node's laid-out width and height, followed (a container
   query): an effect or computed reading it runs again as it resizes. */
bool zgx_ref_size(const void *ref, float *out);
bool zgx_ref_hold_out(const void *ref);
bool zgx_ref_focus(const void *ref);
void zgx_ref_blur(const void *ref);
bool zgx_ref_select_all(const void *ref);
bool zgx_ref_scroll_into_view(const void *ref, uint32_t block, uint32_t inline_);
bool zgx_ref_scroll_to_row(const void *ref, uint64_t index, uint32_t align);
bool zgx_ref_lock_pointer(const void *ref);
void zgx_ref_unlock_pointer(const void *ref);

/* Lists: a state of words in order, changed in place; `each` makes a row
 * per word, keyed by it (ZGX_EXTRA_EACH_LIST). Reads are followed. */
const void *zgx_list_new(const zgx_runtime *runtime, const uint64_t *items, size_t count);
void zgx_list_release(const void *list);
uint64_t zgx_list_len(const void *list);
bool zgx_list_at(const void *list, uint64_t index, uint64_t *out);
uint64_t zgx_list_read(const void *list, uint64_t *out, uint64_t room);
int64_t zgx_list_index_of(const void *list, uint64_t word);
void zgx_list_push(const void *list, uint64_t word);
void zgx_list_insert(const void *list, uint64_t index, uint64_t word);
bool zgx_list_remove(const void *list, uint64_t index, uint64_t *out);
bool zgx_list_set(const void *list, uint64_t index, uint64_t word);
void zgx_list_move(const void *list, uint64_t from, uint64_t to);
void zgx_list_replace(const void *list, const uint64_t *items, size_t count);

/* A ref's first element beyond its box. An input's selection (anchor, focus)
 * in characters, or bytes with `bytes`; set it (equal: a caret); replace it
 * as typing would. False for other elements. */
bool zgx_ref_selection(const void *r, bool bytes, uint64_t *out);
bool zgx_ref_set_selection(const void *r, uint64_t anchor, uint64_t focus, bool bytes);
bool zgx_ref_replace_selection(const void *r, const uint8_t *text, size_t len);
bool zgx_ref_edit(const void *r, uint32_t edit, bool extend);
bool zgx_ref_history_limits(const void *r, uint64_t entries, uint64_t bytes);
bool zgx_ref_select_all_text(const void *r);
/* An input's selected text as Copy gives it (lent to `f` for the call),
 * then deleted with `cut` where editable; the box of each line its text
 * from `start` to `end` (characters, or bytes with `bytes`) runs on, the
 * first `cap` written to `out` as x, y, width, height, how many returned. */
bool zgx_ref_copy(const void *r, bool cut, void (*f)(void *data, void *user, const uint8_t *at, size_t len),
                  void *data, void *user);
size_t zgx_ref_range_boxes(const void *r, uint64_t start, uint64_t end, bool bytes, float *out, size_t cap);
/* A scroll view's, list's or text area's offset and range along its axis, in points. */
bool zgx_ref_scroll_info(const void *r, float *out);
/* An input's text measured at `width` points. */
typedef struct zgx_text_metrics {
    float width, unwrapped_width, wrapped_height, line_height;
    uint64_t revision;
} zgx_text_metrics;
bool zgx_ref_text_metrics(const void *r, float width, zgx_text_metrics *out);
/* A picture of it as the window last showed it, at most `max_width` pixels
 * wide: a bitmap (zgx_bitmap_release), or null if not laid out or the host
 * takes none. */
const void *zgx_ref_snapshot(const void *r, uint32_t max_width);

/* States read without being followed: a computed value or an effect reading
 * one isn't run again as it changes. */
int64_t zgx_state_int_peek(const void *state);
double zgx_state_num_peek(const void *state);
bool zgx_state_bool_peek(const void *state);
float zgx_state_f32_peek(const void *state);
size_t zgx_state_str_peek(const void *state, uint8_t *out, size_t cap);
/* Bytes `from` to `to` (not included) of a text state's text, only those
 * copied; their length returned. Followed as zgx_state_str_get is. */
size_t zgx_state_str_sub(const void *state, size_t from, size_t to, uint8_t *out, size_t cap);
/* Where `query` is in a text state's text: each match's byte range written
 * as two words into `out` (room for `cap` matches), at most `limit` (ASCII
 * case folded unless `match_case`); how many returned, `more` whether there
 * were more than `limit`. Followed as zgx_state_str_get is. */
size_t zgx_state_str_find(const void *state, const uint8_t *query, size_t len, bool match_case, size_t limit, uint64_t *out, size_t cap, bool *more);
/* How many times `query` is in a text state's text, as zgx_state_str_find
 * finds them (at most `limit`), with no list of them made; `more` whether
 * there were more than `limit`. Followed as zgx_state_str_get is. */
size_t zgx_state_str_count(const void *state, const uint8_t *query, size_t len, bool match_case, size_t limit, bool *more);

/* How smoothly the interface's frames came (ui.frames), lent for the call:
 * each frame's time from the start in ms; duration_ms to the second frame,
 * settled_ms and blocked_ms (gaps over 50 ms) by the web's rules, NaN for
 * none; capped if it ran 30 s. */
typedef struct zgx_frames {
    double start_ms;
    const double *times;
    size_t count, long_frames;
    double duration_ms, settled_ms, blocked_ms;
    bool capped;
} zgx_frames;
typedef void (*zgx_frames_fn)(void *data, void *user, const zgx_frames *frames);
typedef struct zgx_frame_measure zgx_frame_measure;
/* Records frames from now: until `window_ms` has passed with two frames at
 * least (0: until zgx_frames_finish, 30 s at most), then tells `done` once;
 * with no interface shown, at once with none. zgx_frames_finish ends it now
 * and lets go; zgx_frames_free lets go, leaving it to its window. */
const zgx_frame_measure *zgx_frames_begin(double window_ms, zgx_frames_fn done, void *data, void *user);
void zgx_frames_finish(const zgx_frame_measure *measure);
void zgx_frames_free(const zgx_frame_measure *measure);

/* Context: a node's PROVIDE gives its subtree a value (`a`) under a name
 * (`b` its bytes, `c` their length); a COMPONENT node's BUILD_FN writes its
 * tree as it mounts, and there zgx_use_context reads the value the nearest
 * node above provided under `name` (false when none did). */
bool zgx_use_context(const uint8_t *name, size_t len, uint64_t *out);

/* Persisted states: each key one JSON file in the storage (an application
 * id's data directory, else dir; neither: none), read as it is first asked
 * for, saved within 250 ms of a change; NULL if key holds another type's.
 * zgx_persist_save saves now and waits. */
bool zgx_persist_storage(const uint8_t *app_id, size_t app_id_len, const uint8_t *dir, size_t dir_len);
const void *zgx_persist_int(const zgx_runtime *runtime, const uint8_t *key, size_t len, int64_t initial);
const void *zgx_persist_num(const zgx_runtime *runtime, const uint8_t *key, size_t len, double initial);
const void *zgx_persist_bool(const zgx_runtime *runtime, const uint8_t *key, size_t len, bool initial);
const void *zgx_persist_str(const zgx_runtime *runtime, const uint8_t *key, size_t len, const uint8_t *initial, size_t initial_len);
void zgx_persist_save(void);

/* Through a ref's first node: whether other's lies inside it; whether a
 * text field holds focus; whether assistive technology reads (followed);
 * the display's refresh period in ms; the pointer's place (two floats); f
 * once after the next layout, or after each that changes it. */
bool zgx_ref_holds(const void *r, const void *other);
bool zgx_ref_editing(const void *r);
bool zgx_ref_assistive(const void *r);
double zgx_ref_refresh_ms(const void *r);
bool zgx_ref_pointer(const void *r, float *out);
bool zgx_ref_layout_bounds(const void *r, float *out);
uint64_t zgx_ref_text_geometry(const void *r);
bool zgx_ref_after_layout(const void *r, zgx_callback f, void *data, void *user);
bool zgx_ref_on_layout(const void *r, zgx_callback f, void *data, void *user);
/* f with what it reads not followed; what waits to run, now. */
void zgx_untracked(const zgx_runtime *runtime, zgx_callback f, void *data, void *user);
void zgx_settle(const zgx_runtime *runtime);

#ifdef __cplusplus
}
#endif

#endif
