/* zgx's `editing` area (crates/zgx-c/src/editing.rs): included by zgx.h. */
#ifndef ZGX_EDITING_H
#define ZGX_EDITING_H

#ifdef __cplusplus
extern "C" {
#endif

/* Makes this area's properties work: call it before giving an input one
 * (an input's ZGX_EXTRA_ON_CHANGE of the controls area is one: it makes the
 * input controlled). An app that never calls it doesn't link the area. */
void zgx_area_editing(void);

/* A long text state (tag 20, its handle in a: an input's value): a
 * document an editor holds once with its binding, past 64 KiB in chunks an
 * edit's new value shares where it didn't touch them. As a text state's
 * calls: UTF-8 in and out, copied; get copies as much as fits in `cap` and
 * returns the whole length. */
const void *zgx_state_text_new(const zgx_runtime *runtime, const uint8_t *text, size_t len);
size_t zgx_state_text_get(const void *state, uint8_t *out, size_t cap);
void zgx_state_text_set(const void *state, const uint8_t *text, size_t len);
void zgx_state_text_append(const void *state, const uint8_t *text, size_t len);
void zgx_state_text_release(const void *state);

#ifdef __cplusplus
}
#endif

#endif
