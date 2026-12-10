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

/* A scrollbar's own look and timing, for ZGX_EXTRA_SCROLLBAR_STYLE on a
 * scroll view, list or text area: each over the platform's where set (a
 * length or a duration in ms NaN, a tri-state below 0, `ease` 0 and a
 * state null leave the platform's). `track` is a number state (its track's
 * length from the view's start), `hint` a boolean state (shown while it
 * holds); `ease` 1 linear, 2 out quad, 3 out cubic. Read once; released
 * once no tree being made uses it (built elements keep their own). */
typedef struct zgx_scrollbar_style {
    int8_t platform;
    float thickness, active_thickness, strip, side, ends, inset, min_thumb;
    double linger, fade;
    int8_t fade_in;
    uint8_t ease;
    const void *track, *hint;
    int8_t active_color, track_fill, press_jumps, linger_from_scroll, focusable, always_overlay, accessible;
} zgx_scrollbar_style;
const void *zgx_scrollbar_style_new(const zgx_scrollbar_style *style);
void zgx_scrollbar_style_release(const void *style);

/* A token's value in a subtree's theme: its token and a theme expression
 * ("#e5484d", "{surface.raised}"), `len` bytes. */
typedef struct zgx_theme_token {
    uint32_t token;
    const uint8_t *expr;
    size_t len;
} zgx_theme_token;
/* A subtree's theme, for ZGX_EXTRA_THEME: the theme named `name` (none, the
 * window's, if empty), the `count` tokens given these values over it, and
 * its font sizes kept whatever the system's text size if `fixed_text_size`.
 * NULL if a token is no token or its expression no value of it. Let go of
 * with zgx_theme_release once no tree being built names it. */
const void *zgx_theme_new(const uint8_t *name, size_t len, const zgx_theme_token *tokens, size_t count, bool fixed_text_size);
/* A theme named `name` of `kind`, from `extends` (empty: its kind's
 * built-in), setting `count` tokens to expressions. */
bool zgx_theme_register(const zgx_runtime *runtime, zgx_str name, uint32_t kind, zgx_str extends, const zgx_theme_token *tokens, size_t count);
void zgx_theme_release(const void *theme);

/* A focus hold, for ZGX_EXTRA_SWITCH_KEEP_FOCUS: a switch given it finds
 * focus again where zgx_focus_hold_take took it (before the app runs what
 * may move focus), not as it switches; _forget drops what was taken. */
const void *zgx_focus_hold_new(void);
void zgx_focus_hold_take(const void *hold);
void zgx_focus_hold_forget(const void *hold);
void zgx_focus_hold_free(const void *hold);

#ifdef __cplusplus
}
#endif

#endif
