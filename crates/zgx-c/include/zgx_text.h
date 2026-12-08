/* zgx's `text` area (crates/zgx-c/src/text.rs): included by zgx.h. */
#ifndef ZGX_TEXT_H
#define ZGX_TEXT_H

#ifdef __cplusplus
extern "C" {
#endif

/* A font file's bytes (copied) shaping text from now on, in every window
 * and with none: each family it holds told to `family`; false, `why` told,
 * if it isn't a font (`zgx_text_fn`: zgx_platform.h). */
bool zgx_load_font(const uint8_t *bytes, size_t len, zgx_text_fn family, zgx_text_fn why, void *data, void *user);
/* Milliseconds since the Unix epoch on zgx's clock: a span's fade start. */
double zgx_fade_now(void);

#ifdef __cplusplus
}
#endif

#endif
