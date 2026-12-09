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

#ifdef __cplusplus
}
#endif

#endif
