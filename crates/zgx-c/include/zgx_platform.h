/* zgx's `platform` area (crates/zgx-c/src/platform.rs): included by zgx.h. */
#ifndef ZGX_PLATFORM_H
#define ZGX_PLATFORM_H

#ifdef __cplusplus
extern "C" {
#endif

/* Text lent for the call. */
typedef void (*zgx_text_fn)(void *data, void *user, const uint8_t *at, size_t len);
/* The clipboard's text, lent to `f`; false (and `f` not called) when none. */
bool zgx_clipboard_read(zgx_text_fn f, void *data, void *user);
bool zgx_clipboard_write(const uint8_t *at, size_t len);
bool zgx_open_url(const uint8_t *at, size_t len);
/* A count on the app's icon; `len` 0 takes it off. */
bool zgx_badge(const uint8_t *at, size_t len);
/* How a notification went: 0 shown, 1 unsupported, 2 denied, 3 failed. */
typedef void (*zgx_notified_fn)(void *data, void *user, uint32_t outcome, const uint8_t *why, size_t why_len);
void zgx_notify(const uint8_t *title, size_t title_len, const uint8_t *body, size_t body_len,
                const uint8_t *tag, size_t tag_len, zgx_notified_fn done, void *data, void *user);

#ifdef __cplusplus
}
#endif

#endif
