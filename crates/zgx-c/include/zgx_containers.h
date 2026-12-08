/* zgx's `containers` area (crates/zgx-c/src/containers.rs): included by zgx.h. */
#ifndef ZGX_CONTAINERS_H
#define ZGX_CONTAINERS_H

#ifdef __cplusplus
extern "C" {
#endif

/* Makes this area's kinds and properties work: call it before building
 * one. An app that never calls it doesn't link the area (its views and
 * their code); a kind or property of it built before is not made. */
void zgx_area_containers(void);

#ifdef __cplusplus
}
#endif

#endif
