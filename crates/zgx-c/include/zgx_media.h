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
/* Its straight RGBA (w * h * 4 bytes) into `out`, if `len` holds it. */
bool zgx_bitmap_pixels(const void *bitmap, uint8_t *out, size_t len);
void zgx_bitmap_release(const void *bitmap);
bool zgx_image_size(const uint8_t *path, size_t len, float *out, zgx_media_text_fn why, void *data, void *user);

/* Shaders (WGSL): a fill's, or a layer's with `layer`. */
const void *zgx_shader_new(const uint8_t *source, size_t len, float fps, bool layer, zgx_media_text_fn why, void *data, void *user);
void zgx_shader_release(const void *shader);
/* A layer shader of its own reading passes (drawn into textures each
 * frame; width/height 0: `scale` of its box; format 0 rgba8, 1
 * rgba16float), bitmaps and GPU views by name, and the boxes tagged
 * `geometry` (empty: none). */
typedef struct zgx_shader_pass {
    const uint8_t *name;
    size_t name_len;
    const uint8_t *source;
    size_t source_len;
    uint32_t width, height;
    float scale;
    uint32_t format, steps;
    bool feedback, once;
} zgx_shader_pass;
typedef struct zgx_shader_image {
    const uint8_t *name;
    size_t name_len;
    const void *bitmap;
} zgx_shader_image;
typedef struct zgx_shader_view {
    const uint8_t *name;
    size_t name_len;
    const struct zgx_gpu_view *view;
} zgx_shader_view;
const void *zgx_layer_shader_with(const uint8_t *source, size_t len, float fps, const zgx_shader_pass *passes, size_t passes_len, const zgx_shader_image *images, size_t images_len, const zgx_shader_view *views, size_t views_len, const uint8_t *geometry, size_t geometry_len, zgx_media_text_fn why, void *data, void *user);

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
/* `other`'s segments added (it is built, as drawing builds it); every
 * point mapped by `m` ({ a, b, c, d, e, f }) as it's built. */
void zgx_path_append(zgx_path *path, zgx_path *other);
void zgx_path_transform(zgx_path *path, const float *m);

/* Gradient brushes: colours 0xRRGGBBAA spread evenly; `transform` six
 * floats { a, b, c, d, e, f } or null. */
typedef struct zgx_brush zgx_brush;
zgx_brush *zgx_brush_linear(float x1, float y1, float x2, float y2, const uint32_t *colors, size_t n);
zgx_brush *zgx_brush_radial(float cx, float cy, float r, float ry, const uint32_t *colors, size_t n, const float *transform);
zgx_brush *zgx_brush_conic(float cx, float cy, float angle, const uint32_t *colors, size_t n, const float *transform);
/* Its colours at `offsets` (0 to 1, in order, one a colour), not evenly. */
bool zgx_brush_at(zgx_brush *brush, const float *offsets, size_t n);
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
/* The same drawing kept as a bitmap (format and quality unread), or null. */
const void *zgx_render_canvas_bitmap(const zgx_runtime *runtime, const zgx_render *render, zgx_draw_fn draw, zgx_media_text_fn why, void *data, void *user);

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
/* GPU views an app draws natively (`ui.gpu_view`): its own Metal, Vulkan or
 * Direct3D 12 commands into a texture zgx composites as an image (clipped,
 * rounded, faded, transformed). The contract:
 *
 * When. `paint` runs on the UI thread while a renderer prepares a frame that
 * shows the view (shown, resized, invalidated, or every display refresh
 * while it animates), once for each box showing it, before that frame's own
 * commands. It records its commands into `frame->texture` and submits them
 * on `frame->queue` before it returns; zgx submits the frame sampling the
 * texture after, on the same queue. Queue order and zgx's barrier make the
 * writes visible: no fence or semaphore is the app's. It must not call zgx
 * (set states, build, invalidate): to keep painting, animate.
 *
 * State. As `paint` starts the texture is in the render-target state
 * (Vulkan: VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL; Direct3D 12:
 * D3D12_RESOURCE_STATE_RENDER_TARGET; Metal: hazard-tracked), and `paint`
 * leaves it so. It draws every pixel, premultiplied alpha.
 *
 * Ownership. The device, queue and texture are zgx's, lent for the call:
 * not retained, released or kept past it (the texture changes with the
 * box's size). What the app makes with the device is its own, kept across
 * calls until `retire`, which runs on the UI thread, never during a
 * `paint`, while the device still lives: before a frame is painted on
 * another device, when the view is released and no box shows it, and when
 * the renderer that last painted it goes (its window closed, the app
 * ended). `frame->texture` is null there. `free` (if given) runs once, after
 * the last `paint` and `retire`, for `user`.
 *
 * Under GL (and on a device with no native handles) `paint` isn't called:
 * the box shows nothing, and `zgx_gpu_view_backend` says so. Under Direct3D
 * 11 a view paints on a Direct3D 12 device of zgx's own on the same
 * adapter, handed over to Direct3D 11 with a fence zgx waits on. */
#define ZGX_GPU_NONE 0
#define ZGX_GPU_METAL 1       /* id<MTLDevice>, id<MTLCommandQueue>, id<MTLTexture> */
#define ZGX_GPU_VULKAN 2      /* VkDevice, VkQueue, VkImage, and the rest below */
#define ZGX_GPU_D3D12 3       /* ID3D12Device*, ID3D12CommandQueue*, ID3D12Resource* */
#define ZGX_GPU_UNSUPPORTED 4 /* GL: nothing is painted */
typedef struct {
	uint32_t backend;
	uint32_t queue_family; /* Vulkan: the queue's family */
	void *device;
	void *queue;
	void *texture; /* null in `retire` */
	/* Vulkan: VkInstance, VkPhysicalDevice and vkGetInstanceProcAddr. */
	void *instance;
	void *physical_device;
	const void *get_instance_proc_addr;
	/* MTLPixelFormat, VkFormat or DXGI_FORMAT; and the sRGB format to view
	 * it as to shade in linear light (0 where it can't be). */
	uint32_t format, srgb_format;
	uint32_t width, height; /* device pixels */
	float scale;            /* device pixels a point */
	double time;            /* seconds since the view was made, on the interface's clock */
} zgx_gpu_frame;
typedef void (*zgx_gpu_frame_fn)(void *data, void *user, const zgx_gpu_frame *frame);
typedef void (*zgx_gpu_free_fn)(void *data, void *user);
typedef struct zgx_gpu_view zgx_gpu_view;
/* Null, and `free` never called, without `paint`. The view is the caller's
 * until released; boxes showing it hold their own. */
zgx_gpu_view *zgx_gpu_view_new(zgx_gpu_frame_fn paint, zgx_gpu_frame_fn retire, zgx_gpu_free_fn free, void *data, void *user);
void zgx_gpu_view_release(zgx_gpu_view *view);
void zgx_gpu_view_invalidate(const zgx_gpu_view *view);
void zgx_gpu_view_animate(const zgx_gpu_view *view, bool animating);
void zgx_gpu_view_set_opaque(const zgx_gpu_view *view, bool opaque);
uint32_t zgx_gpu_view_backend(const zgx_gpu_view *view);
/* What ZGX_EXTRA_GPU_VIEW takes, in a ZGX_KIND_GPU_VIEW node. */
const void *zgx_gpu_view_of(const zgx_gpu_view *view);

#ifdef __cplusplus
}
#endif

#endif
