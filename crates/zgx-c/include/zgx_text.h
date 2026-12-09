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
/* `n` as Luau's `ui.number` formats it, lent to `f`: `decimals` after the
 * point (negative: none for whole numbers, else 2); `flags` 1 a percent (`n`
 * a fraction), 2 compact (1.2K), 4 no thousands separators; `sign` 0 auto,
 * 1 always, 2 except zero, 3 never; `currency` a symbol before it. */
void zgx_number(double n, int32_t decimals, uint32_t flags, uint32_t sign, const uint8_t *currency, size_t currency_len, zgx_text_fn f, void *data, void *user);
/* Keys ("cmd+shift+s") as this platform's menus show them (⇧⌘S, or
 * Ctrl+Shift+S), lent to `f`: Luau's `ui.shortcut_text`. */
void zgx_shortcut_text(const uint8_t *keys, size_t len, zgx_text_fn f, void *data, void *user);

#ifdef __cplusplus
}
#endif

#endif
