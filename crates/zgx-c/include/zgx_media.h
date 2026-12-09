/* zgx's `media` area (crates/zgx-c/src/media.rs): included by zgx.h. */
#ifndef ZGX_MEDIA_H
#define ZGX_MEDIA_H

#ifdef __cplusplus
extern "C" {
#endif

/* Text lent for the call: `len` bytes at `at` (an error, a picture file). */
typedef void (*zgx_media_text_fn)(void *data, void *user, const uint8_t *at, size_t len);

/* Bitmaps: counted handles, the caller's until released; views showing one
 * hold their own count. Null when they can't be made (`why` told). */
typedef float (*zgx_alpha_fn)(void *data, void *user, uint32_t x, uint32_t y);
const void *zgx_bitmap_alpha(uint32_t w, uint32_t h, zgx_alpha_fn alpha, void *data, void *user);
const void *zgx_bitmap_rgba(uint32_t w, uint32_t h, const uint8_t *pixels, size_t len);
const void *zgx_decode_image(const uint8_t *bytes, size_t len, zgx_media_text_fn why, void *data, void *user);
void zgx_bitmap_size(const void *bitmap, uint32_t *out);
void zgx_bitmap_release(const void *bitmap);
bool zgx_image_size(const uint8_t *path, size_t len, float *out, zgx_media_text_fn why, void *data, void *user);

/* Shaders (WGSL): a fill's, or a layer's with `layer`. */
const void *zgx_shader_new(const uint8_t *source, size_t len, float fps, bool layer, zgx_media_text_fn why, void *data, void *user);
void zgx_shader_release(const void *shader);

/* Paths: built until first drawn, then kept. Angles in degrees. */
typedef struct zgx_path zgx_path;
zgx_path *zgx_path_new(void);
void zgx_path_release(zgx_path *path);
void zgx_path_move(zgx_path *path, float x, float y);
void zgx_path_line(zgx_path *path, float x, float y);
void zgx_path_quad(zgx_path *path, float cx, float cy, float x, float y);
void zgx_path_cubic(zgx_path *path, float ax, float ay, float bx, float by, float x, float y);
void zgx_path_arc(zgx_path *path, float cx, float cy, float r, float start, float sweep);
void zgx_path_rect(zgx_path *path, float x, float y, float w, float h, float r);
void zgx_path_ellipse(zgx_path *path, float x, float y, float w, float h);
void zgx_path_close(zgx_path *path);

/* Gradient brushes: colours 0xRRGGBBAA spread evenly; `transform` six
 * floats { a, b, c, d, e, f } or null. */
typedef struct zgx_brush zgx_brush;
zgx_brush *zgx_brush_linear(float x1, float y1, float x2, float y2, const uint32_t *colors, size_t n);
zgx_brush *zgx_brush_radial(float cx, float cy, float r, float ry, const uint32_t *colors, size_t n, const float *transform);
zgx_brush *zgx_brush_conic(float cx, float cy, float angle, const uint32_t *colors, size_t n, const float *transform);
void zgx_brush_release(zgx_brush *brush);

/* What a canvas's draw function records into `drawing`. */
typedef struct {
	uint32_t tag;  /* ZGX_TAG_COLOR or ZGX_TAG_TOKEN (word), or a brush */
	uint32_t word;
	const zgx_brush *brush;
} zgx_paint;
typedef struct {
	float width;
	uint32_t cap;  /* 0 butt, 1 round, 2 square */
	uint32_t join; /* 0 miter, 1 round, 2 bevel */
	uint32_t draw; /* shows draw_from..draw_to of its length */
	const float *dash;
	size_t dash_len;
	float dash_offset, draw_from, draw_to;
} zgx_stroke;
typedef struct {
	float size, weight, line_height, letter_spacing, width;
	uint32_t align;    /* 0 start, 1 centre, 2 end */
	uint32_t baseline; /* 0 top, 1 middle, 2 bottom */
	uint32_t flags;    /* 1 italic, 2 tabular figures */
	const uint8_t *font;
	size_t font_len;
	zgx_paint color; /* tag 0: the theme's text colour */
	const float *transform;
} zgx_text_style;
typedef void (*zgx_draw_fn)(void *data, void *user, void *drawing, float w, float h);
typedef void (*zgx_item_draw_fn)(void *data, void *user, void *drawing, uint64_t key, uint64_t index, float w, float h);
void zgx_canvas_rect(void *drawing, float x, float y, float w, float h, const zgx_paint *paint, float radius);
void zgx_canvas_circle(void *drawing, float cx, float cy, float r, const zgx_paint *paint);
void zgx_canvas_line(void *drawing, float x1, float y1, float x2, float y2, const zgx_paint *paint, const zgx_stroke *stroke);
void zgx_canvas_fill(void *drawing, zgx_path *path, const zgx_paint *paint, bool even_odd);
void zgx_canvas_stroke(void *drawing, zgx_path *path, const zgx_paint *paint, const zgx_stroke *stroke);
/* fit: 0 fill, 1 contain, 2 cover, 3 none, 4 scale down. */
void zgx_canvas_image(void *drawing, const void *bitmap, const uint8_t *path, size_t len, float x, float y, float w, float h, uint32_t fit, float radius, float opacity);
void zgx_canvas_shadow(void *drawing, zgx_path *path, float x, float y, float blur, float spread, const zgx_paint *paint);
void zgx_canvas_clip(void *drawing, zgx_path *path);
void zgx_canvas_restore(void *drawing);
void zgx_canvas_text(void *drawing, const uint8_t *text, size_t len, float x, float y, const zgx_text_style *style);
void zgx_canvas_measure_text(const uint8_t *text, size_t len, const zgx_text_style *style, float *out);

/* A drawing made into a picture file, with no window: format 0 PNG, 1
 * JPEG (quality 1 to 100), 2 lossless WebP; its bytes lent to `done`. */
typedef struct {
	float width, height, scale, x, y;
	uint32_t format, quality;
	zgx_paint background;
} zgx_render;
bool zgx_render_canvas(const zgx_runtime *runtime, const zgx_render *render, zgx_draw_fn draw, zgx_media_text_fn done, zgx_media_text_fn why, void *data, void *user);

/* Ready-made effects (zgx-fx's), by name as the Luau module has them
 * ("glow"), from a preset, parameters by name over it. A counted handle,
 * the caller's until released; an element draws one by its `FX` property
 * (or a zgx_fx_fn's, the handle it returns the view's). A field's kind: 0
 * a number, 1 a colour (rgba), 2 a choice by name (text), 3 yes or no. */
typedef struct {
	const uint8_t *name;
	size_t name_len;
	uint32_t kind;
	float number;
	uint32_t rgba;
	const uint8_t *text;
	size_t text_len;
} zgx_fx_field;
/* kind: 0 a layer shader, 1 a shader fill; rate 0: every frame. */
typedef struct {
	uint32_t kind;
	float bleed, reach, frost, rate;
	bool animated, idle, one_shot;
} zgx_fx_about;
typedef const void *(*zgx_fx_fn)(void *data, void *user);
const void *zgx_fx_new(const uint8_t *name, size_t name_len, const uint8_t *preset, size_t preset_len, const zgx_fx_field *fields, size_t len, zgx_media_text_fn why, void *data, void *user);
void zgx_fx_fire(const void *fx, float x, float y);
void zgx_fx_info(const void *fx, zgx_fx_about *out);
void zgx_fx_source(const void *fx, zgx_media_text_fn f, void *data, void *user);
bool zgx_fx_name(size_t at, zgx_media_text_fn f, void *data, void *user);
void zgx_fx_release(const void *fx);

#ifdef __cplusplus
}
#endif

#endif
