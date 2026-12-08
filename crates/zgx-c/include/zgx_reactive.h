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

#ifdef __cplusplus
}
#endif

#endif
