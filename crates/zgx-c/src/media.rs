//! The C functions of zgx's `media` area (`zgx_script::native::areas::media`):
//! declared in `include/zgx_media.h`, called from `bindings/odin/zgx/media.odin`.
//!
//! Bitmaps (`ui.bitmap`, `ui.decode_image`, a picture's size), shaders
//! (`ui.shader`, `ui.layer_shader`), paths (`ui.path`), gradient brushes
//! (`ui.linear`, `ui.radial`, `ui.conic`), what a canvas's drawing function
//! records (`c:rect`, `c:fill`, `c:text`…), and a drawing made into a
//! picture file with no window (`ui.render_canvas`).
//!
//! A bitmap and a shader are counted handles (`Arc::into_raw`): the caller's
//! until it lets go, every view showing one holding its own count. A path
//! and a brush are the caller's alone, drawn by copy.
pub mod gpu_view;

use crate::platform::TextFn;
use std::{ffi::c_void, sync::Arc};
use zgx::{
    affine::Affine,
    canvas::{
        Brush, CanvasText, FillRule, GradientStop, LineCap, LineJoin, Path, PathBuilder, Point,
        Stroke, TextAnchor, TextBaseline,
    },
    decoration::FillShader,
    image::ImageData,
    reactive::Runtime,
    scene::{Color, Rect},
    style::ObjectFit,
    text_layout::{FontFamily, FontFeatures, FontStyle, LetterSpacing, LineHeight, TextAlign},
};
use zgx_script::native::areas::media::{
    DrawFn, Drawing, layer_shader, layer_shader_with, load_image, shader,
};

pub mod fx;

pub(crate) unsafe fn told(f: Option<TextFn>, data: *mut c_void, user: *mut c_void, why: &str) {
    if let Some(f) = f {
        // SAFETY: the caller's.
        unsafe { f(data, user, why.as_ptr(), why.len()) };
    }
}

// Bitmaps.

/// What tells the caller a pixel's alpha (0 to 1).
pub type AlphaFn =
    unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, x: u32, y: u32) -> f32;

/// White pixels `w` by `h` (1 to 4096 each), each with the alpha `alpha`
/// gives it (`ui.bitmap`): a mask's. Null for a size out of range.
///
/// # Safety
/// `alpha` may be called with `data` and `user` during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_bitmap_alpha(
    w: u32,
    h: u32,
    alpha: AlphaFn,
    data: *mut c_void,
    user: *mut c_void,
) -> *const c_void {
    if w == 0 || h == 0 || w > 4096 || h > 4096 {
        return std::ptr::null();
    }
    let mut pixels = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            // SAFETY: the caller's.
            let a = unsafe { alpha(data, user, x, y) };
            let a = (a.clamp(0., 1.) * 255.).round() as u8;
            // White, straight: what `ImageData::new` takes.
            pixels.extend_from_slice(&[255, 255, 255, a]);
        }
    }
    ImageData::new(w, h, pixels).map_or(std::ptr::null(), |image| {
        Arc::into_raw(Arc::new(image)).cast()
    })
}

/// A bitmap of `w` by `h` pixels, straight RGBA, `len` bytes at `pixels`
/// (copied). Null if the bytes aren't `w * h * 4`.
///
/// # Safety
/// `pixels` is `len` bytes, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_bitmap_rgba(
    w: u32,
    h: u32,
    pixels: *const u8,
    len: usize,
) -> *const c_void {
    // SAFETY: the caller's.
    let bytes = unsafe { crate::bytes(pixels, len) };
    match ImageData::new(w, h, bytes.to_vec()) {
        Ok(image) => Arc::into_raw(Arc::new(image)).cast(),
        Err(_) => std::ptr::null(),
    }
}

/// A picture file's bitmap from its bytes (a PNG, JPEG, GIF or WebP a
/// server handed over: `ui.decode_image`), decoded on the calling thread
/// (any): null, and `why` told, if it isn't one.
///
/// # Safety
/// `bytes` is `len` bytes, live for the call; `why` may be called with
/// `data` and `user` during it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_decode_image(
    bytes: *const u8,
    len: usize,
    why: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> *const c_void {
    // SAFETY: the caller's.
    let bytes = unsafe { crate::bytes(bytes, len) };
    // Not in a browser yet, as Luau's there.
    #[cfg(target_arch = "wasm32")]
    let decoded: Result<Arc<zgx::image::ImageData>, String> = {
        let _ = bytes;
        Err("images aren't decoded in the browser yet".into())
    };
    #[cfg(not(target_arch = "wasm32"))]
    let decoded = zgx_gpu::assets::decode_image(bytes).map_err(|e| e.0);
    match decoded {
        Ok(image) => Arc::into_raw(image).cast(),
        Err(e) => {
            // SAFETY: the caller's.
            unsafe { told(why, data, user, &e) };
            std::ptr::null()
        }
    }
}

/// A bitmap's size in pixels, into `out` (two).
///
/// # Safety
/// `bitmap` is a live handle; `out` holds two `u32`s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_bitmap_size(bitmap: *const c_void, out: *mut u32) {
    // SAFETY: the caller's.
    let image = unsafe { &*bitmap.cast::<ImageData>() };
    // SAFETY: the caller's.
    unsafe { *out.cast::<[u32; 2]>() = [image.width(), image.height()] };
}

/// A bitmap's straight RGBA (four bytes a pixel, row by row) into `out`,
/// if it holds them all (`zgx_bitmap_size`'s width times height times 4).
///
/// # Safety
/// `bitmap` is a live handle; `out` holds `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_bitmap_pixels(
    bitmap: *const c_void,
    out: *mut u8,
    len: usize,
) -> bool {
    // SAFETY: the caller's.
    let image = unsafe { &*bitmap.cast::<ImageData>() };
    let pixels = zgx_script::native::areas::media::bitmap_pixels(image);
    if out.is_null() || len < pixels.len() {
        return false;
    }
    // SAFETY: the caller's: `len` bytes, at least these.
    unsafe { std::ptr::copy_nonoverlapping(pixels.as_ptr(), out, pixels.len()) };
    true
}

/// Lets go of the caller's count of a bitmap (views showing it keep theirs).
///
/// # Safety
/// `bitmap` came from this area, let go once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_bitmap_release(bitmap: *const c_void) {
    // SAFETY: the caller's.
    drop(unsafe { Arc::from_raw(bitmap.cast::<ImageData>()) });
}

/// The size in pixels of the picture file at `path` (`ui.image_size`),
/// read from its header, into `out` (two). False, and `why` told, if it
/// can't be read or isn't a picture.
///
/// # Safety
/// `path` is `len` bytes, live for the call; `out` holds two `f32`s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_image_size(
    path: *const u8,
    len: usize,
    out: *mut f32,
    why: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    let Some(path) = (unsafe { crate::text(path, len) }) else {
        return false;
    };
    match load_image(path) {
        Ok(Some(image)) => {
            // SAFETY: the caller's.
            unsafe { *out.cast::<[f32; 2]>() = [image.width() as f32, image.height() as f32] };
            true
        }
        Ok(None) => false,
        Err(e) => {
            // SAFETY: the caller's.
            unsafe { told(why, data, user, &e) };
            false
        }
    }
}

// Shaders.

/// A WGSL fill (`fn fill(input: FillInput) -> vec4<f32>`: `ui.shader`), at
/// most `fps` frames a second (0: as the display's), compiled from now:
/// null, and `why` told, if it doesn't compile. `layer` makes a layer
/// shader instead (`fn layer(input: LayerInput)`: `ui.layer_shader`).
///
/// # Safety
/// `source` is `len` bytes, live for the call; `why` may be called with
/// `data` and `user` during it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_shader_new(
    source: *const u8,
    len: usize,
    fps: f32,
    layer: bool,
    why: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> *const c_void {
    // SAFETY: the caller's.
    let Some(source) = (unsafe { crate::text(source, len) }) else {
        return std::ptr::null();
    };
    let fps = (fps > 0.).then_some(fps);
    let made = match layer {
        true => layer_shader(source, fps),
        false => shader(source, fps),
    };
    match made {
        Ok(shader) => Arc::into_raw(shader).cast(),
        Err(e) => {
            // SAFETY: the caller's.
            unsafe { told(why, data, user, &e) };
            std::ptr::null()
        }
    }
}

/// A pass of [`zgx_layer_shader_with`]: drawn each frame into a texture the
/// shader samples by `name` (`ShaderPass`). `width` and `height` of 0 make
/// it `scale` (0: 1) of its box; `format` 0 is rgba8, 1 rgba16float;
/// `steps` 0 is one.
#[repr(C)]
pub struct RawShaderPass {
    pub name: *const u8,
    pub name_len: usize,
    pub source: *const u8,
    pub source_len: usize,
    pub width: u32,
    pub height: u32,
    pub scale: f32,
    pub format: u32,
    pub steps: u32,
    pub feedback: bool,
    pub once: bool,
}
/// A picture (`zgx_bitmap_*`) a layer shader samples by `name`.
#[repr(C)]
pub struct RawShaderImage {
    pub name: *const u8,
    pub name_len: usize,
    pub bitmap: *const c_void,
}
/// A GPU view (`zgx_gpu_view_new`) a layer shader samples by `name`, drawn
/// into a texture of its box's size before each frame. The caller keeps it.
#[repr(C)]
pub struct RawShaderView {
    pub name: *const u8,
    pub name_len: usize,
    pub view: *const gpu_view::NativeView,
}

/// `len` entries at `at` (none if null).
unsafe fn list<'a, T>(at: *const T, len: usize) -> &'a [T] {
    match at.is_null() {
        true => &[],
        // SAFETY: the caller's.
        false => unsafe { std::slice::from_raw_parts(at, len) },
    }
}
/// A layer shader of its own reading passes, pictures and GPU views besides
/// its layer, and the rounded boxes tagged `geometry` (empty: none):
/// `ui.layer_shader(source, { passes, images, geometry })`. Null, and `why`
/// told, if it doesn't compile or a name is wrong.
///
/// # Safety
/// Each list is its count of entries, their strings, bitmaps and views live
/// for the call (bitmaps are counted again); `why` may be called with
/// `data` and `user` during it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_layer_shader_with(
    source: *const u8,
    len: usize,
    fps: f32,
    passes: *const RawShaderPass,
    passes_len: usize,
    images: *const RawShaderImage,
    images_len: usize,
    views: *const RawShaderView,
    views_len: usize,
    geometry: *const u8,
    geometry_len: usize,
    why: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> *const c_void {
    use zgx::decoration::{PassFormat, PassSize, ShaderInputs, ShaderPass};
    let fail = |e: &str| {
        // SAFETY: the caller's.
        unsafe { told(why, data, user, e) };
        std::ptr::null()
    };
    // SAFETY: the caller's.
    let Some(source) = (unsafe { crate::text(source, len) }) else {
        return fail("the source isn't UTF-8");
    };
    // SAFETY: the caller's, for each list.
    let (passes, images, views) = unsafe {
        (
            list(passes, passes_len),
            list(images, images_len),
            list(views, views_len),
        )
    };
    // SAFETY: the caller's.
    let name = |at, len| unsafe { crate::text(at, len) }.map(str::to_owned);
    let mut inputs = ShaderInputs::default();
    for pass in passes {
        let (Some(name), Some(source)) = (
            name(pass.name, pass.name_len),
            name(pass.source, pass.source_len),
        ) else {
            return fail("ui.layer_shader: a pass needs a `name` and a `shader`");
        };
        inputs.passes.push(ShaderPass {
            name,
            source,
            size: match (pass.width, pass.height) {
                (0, _) | (_, 0) => PassSize::OfBox(match pass.scale {
                    0. => 1.,
                    scale => scale.clamp(0.01, 4.),
                }),
                (width, height) => PassSize::Pixels(width, height),
            },
            format: match pass.format {
                1 => PassFormat::Rgba16Float,
                _ => PassFormat::Rgba8,
            },
            feedback: pass.feedback,
            steps: pass.steps.clamp(1, 128),
            once: pass.once,
        });
    }
    for image in images {
        let Some(name) = name(image.name, image.name_len).filter(|_| !image.bitmap.is_null())
        else {
            return fail("ui.layer_shader: an image needs a `name` and a bitmap");
        };
        // SAFETY: a live bitmap of `zgx_bitmap_*`; this count is the shader's.
        let bitmap = unsafe {
            Arc::increment_strong_count(image.bitmap.cast::<ImageData>());
            Arc::from_raw(image.bitmap.cast::<ImageData>())
        };
        inputs.images.push((name, bitmap));
    }
    for view in views {
        let Some(name) = name(view.name, view.name_len).filter(|_| !view.view.is_null()) else {
            return fail("ui.layer_shader: a view needs a `name` and a GPU view");
        };
        // SAFETY: a live view of `zgx_gpu_view_new`.
        inputs.views.push((name, unsafe { &*view.view }.id()));
    }
    // SAFETY: the caller's.
    inputs.geometry = unsafe { crate::text(geometry, geometry_len) }
        .filter(|tag| !tag.is_empty())
        .map(zgx::decoration::geometry_tag);
    match layer_shader_with(source, (fps > 0.).then_some(fps), inputs) {
        Ok(shader) => Arc::into_raw(shader).cast(),
        Err(e) => fail(&e),
    }
}

/// Lets go of the caller's count of a shader.
///
/// # Safety
/// `shader` came from [`zgx_shader_new`], let go once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_shader_release(shader: *const c_void) {
    // SAFETY: the caller's.
    drop(unsafe { Arc::from_raw(shader.cast::<FillShader>()) });
}

// Paths.

/// A path being built, or built (drawn once, it's kept as it is).
pub struct PathHandle {
    builder: Option<PathBuilder>,
    built: Option<Path>,
}
impl PathHandle {
    fn path(&mut self) -> Option<Path> {
        if let Some(builder) = self.builder.take() {
            self.built = builder.build().ok();
        }
        self.built.clone()
    }
    fn with(&mut self, f: impl FnOnce(&mut PathBuilder)) {
        if let Some(builder) = &mut self.builder {
            f(builder);
        }
    }
}

/// A new path (`ui.path()`): built by the calls below until it is first
/// drawn, then kept as it is. The caller's, until [`zgx_path_release`].
#[unsafe(no_mangle)]
pub extern "C" fn zgx_path_new() -> *mut PathHandle {
    Box::into_raw(Box::new(PathHandle {
        builder: Some(Path::builder()),
        built: None,
    }))
}

/// # Safety
/// `path` came from [`zgx_path_new`], released once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_path_release(path: *mut PathHandle) {
    // SAFETY: the caller's.
    drop(unsafe { Box::from_raw(path) });
}

unsafe fn path_of<'a>(path: *mut PathHandle) -> &'a mut PathHandle {
    // SAFETY: the caller's: a live path.
    unsafe { &mut *path }
}

/// Starts a subpath at (`x`, `y`).
///
/// # Safety
/// `path` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_path_move(path: *mut PathHandle, x: f32, y: f32) {
    // SAFETY: the caller's.
    unsafe { path_of(path) }.with(|b| {
        b.move_to(x, y);
    });
}
/// A line to (`x`, `y`).
///
/// # Safety
/// `path` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_path_line(path: *mut PathHandle, x: f32, y: f32) {
    // SAFETY: the caller's.
    unsafe { path_of(path) }.with(|b| {
        b.line_to(x, y);
    });
}
/// A quadratic curve by (`cx`, `cy`) to (`x`, `y`).
///
/// # Safety
/// `path` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_path_quad(path: *mut PathHandle, cx: f32, cy: f32, x: f32, y: f32) {
    // SAFETY: the caller's.
    unsafe { path_of(path) }.with(|b| {
        b.quadratic_to(cx, cy, x, y);
    });
}
/// A cubic curve by (`ax`, `ay`) and (`bx`, `by`) to (`x`, `y`).
///
/// # Safety
/// `path` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_path_cubic(
    path: *mut PathHandle,
    ax: f32,
    ay: f32,
    bx: f32,
    by: f32,
    x: f32,
    y: f32,
) {
    // SAFETY: the caller's.
    unsafe { path_of(path) }.with(|b| {
        b.cubic_to(Point::new(ax, ay), Point::new(bx, by), Point::new(x, y));
    });
}
/// An arc round (`cx`, `cy`), `start` and `sweep` in degrees clockwise from
/// +x, as screen coordinates run.
///
/// # Safety
/// `path` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_path_arc(
    path: *mut PathHandle,
    cx: f32,
    cy: f32,
    r: f32,
    start: f32,
    sweep: f32,
) {
    // SAFETY: the caller's.
    unsafe { path_of(path) }.with(|b| {
        b.arc(
            Point::new(cx, cy),
            r,
            start.to_radians(),
            sweep.to_radians(),
        );
    });
}
/// A rectangle, its corners rounded by `r`, as a closed subpath.
///
/// # Safety
/// `path` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_path_rect(
    path: *mut PathHandle,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
) {
    // SAFETY: the caller's.
    unsafe { path_of(path) }.with(|b| {
        b.rounded_rect(Rect::new(x, y, w, h), r.max(0.));
    });
}
/// An ellipse in a box, as a closed subpath.
///
/// # Safety
/// `path` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_path_ellipse(path: *mut PathHandle, x: f32, y: f32, w: f32, h: f32) {
    // SAFETY: the caller's.
    unsafe { path_of(path) }.with(|b| {
        b.ellipse(Rect::new(x, y, w, h));
    });
}
/// Closes the subpath.
///
/// # Safety
/// `path` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_path_close(path: *mut PathHandle) {
    // SAFETY: the caller's.
    unsafe { path_of(path) }.with(|b| {
        b.close();
    });
}

/// Adds `other`'s segments (`other` is built, as drawing it would build
/// it).
///
/// # Safety
/// `path` and `other` are live, and not the same path.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_path_append(path: *mut PathHandle, other: *mut PathHandle) {
    // SAFETY: the caller's.
    let Some(other) = (unsafe { path_of(other) }).path() else {
        return;
    };
    // SAFETY: the caller's.
    unsafe { path_of(path) }.with(|b| {
        b.append(&other);
    });
}
/// Maps every point, those added before too, by `m` (`{ a, b, c, d, e, f }`:
/// x' = a x + c y + e) as it's built, after any transform already given.
///
/// # Safety
/// `path` is live, `m` six floats.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_path_transform(path: *mut PathHandle, m: *const f32) {
    // SAFETY: the caller's.
    let m = unsafe { matrix(m) };
    // SAFETY: the caller's.
    unsafe { path_of(path) }.with(|b| {
        b.transform(m);
    });
}

// Brushes.

/// `n` colours (`0xRRGGBBAA`) spread evenly from 0 to 1.
unsafe fn stops(colors: *const u32, n: usize) -> Vec<GradientStop> {
    // SAFETY: the caller's.
    let colors = unsafe { crate::bytes(colors.cast::<u8>(), n * 4) };
    let colors: Vec<u32> = colors
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| u32::from_ne_bytes(*c))
        .collect();
    let last = colors.len().max(2) - 1;
    colors
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let [r, g, b, a] = c.to_be_bytes();
            GradientStop {
                offset: i as f32 / last as f32,
                color: Color(r, g, b, a),
            }
        })
        .collect()
}
/// A matrix `{ a, b, c, d, e, f }` (x' = a x + c y + e), or identity for null.
unsafe fn matrix(at: *const f32) -> Affine {
    if at.is_null() {
        return Affine::IDENTITY;
    }
    // SAFETY: the caller's: six `f32`s.
    let [a, b, c, d, tx, ty] = unsafe { *at.cast::<[f32; 6]>() };
    Affine { a, b, c, d, tx, ty }
}
fn brush_handle(made: Result<Brush, &'static str>) -> *mut Brush {
    made.map_or(std::ptr::null_mut(), |b| Box::into_raw(Box::new(b)))
}

/// A gradient from (`x1`, `y1`) to (`x2`, `y2`) through `n` colours
/// (`ui.linear`). The caller's, until [`zgx_brush_release`]; null for
/// fewer than two colours.
///
/// # Safety
/// `colors` holds `n` colours.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_brush_linear(
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    colors: *const u32,
    n: usize,
) -> *mut Brush {
    // SAFETY: the caller's.
    let stops = unsafe { stops(colors, n) };
    brush_handle(Brush::linear(Point::new(x1, y1), Point::new(x2, y2), stops))
}
/// Out from (`cx`, `cy`) to radius `r` across and `ry` down, the last
/// colour past it (`ui.radial`), mapped after by `transform` (six, or null).
///
/// # Safety
/// `colors` holds `n` colours; `transform` is null or six `f32`s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_brush_radial(
    cx: f32,
    cy: f32,
    r: f32,
    ry: f32,
    colors: *const u32,
    n: usize,
    transform: *const f32,
) -> *mut Brush {
    // SAFETY: the caller's.
    let (stops, transform) = unsafe { (stops(colors, n), matrix(transform)) };
    let placed = Affine::scale(r, ry)
        .then(Affine::translation(cx, cy))
        .then(transform);
    brush_handle(Brush::radial(placed, stops))
}
/// Round (`cx`, `cy`) clockwise, from `angle` degrees clockwise of +x
/// (`ui.conic`), mapped after by `transform` (six, or null).
///
/// # Safety
/// As [`zgx_brush_radial`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_brush_conic(
    cx: f32,
    cy: f32,
    angle: f32,
    colors: *const u32,
    n: usize,
    transform: *const f32,
) -> *mut Brush {
    // SAFETY: the caller's.
    let (stops, transform) = unsafe { (stops(colors, n), matrix(transform)) };
    let placed = Affine::rotation(angle.to_radians())
        .then(Affine::translation(cx, cy))
        .then(transform);
    brush_handle(Brush::conic(placed, stops))
}
/// Places a gradient's colours at `offsets` (0 to 1, in order, one a
/// colour) in place of evenly: false, and it as it was, if they aren't, or
/// it's no gradient.
///
/// # Safety
/// `brush` is live; `offsets` holds `n` floats.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_brush_at(brush: *mut Brush, offsets: *const f32, n: usize) -> bool {
    // SAFETY: the caller's.
    let (brush, offsets) = (unsafe { &mut *brush }, unsafe { list(offsets, n) });
    let at = |stops: &[GradientStop]| {
        (stops.len() == offsets.len()).then(|| {
            let placed = stops.iter().zip(offsets);
            placed
                .map(|(s, &offset)| GradientStop { offset, ..*s })
                .collect::<Vec<_>>()
        })
    };
    let made = match brush {
        Brush::Linear { start, end, stops } => at(stops).map(|s| Brush::linear(*start, *end, s)),
        Brush::Radial { transform, stops } => at(stops).map(|s| Brush::radial(**transform, s)),
        Brush::Conic { transform, stops } => at(stops).map(|s| Brush::conic(**transform, s)),
        _ => None,
    };
    match made {
        Some(Ok(made)) => {
            *brush = made;
            true
        }
        _ => false,
    }
}
/// # Safety
/// `brush` came from this area, released once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_brush_release(brush: *mut Brush) {
    // SAFETY: the caller's.
    drop(unsafe { Box::from_raw(brush) });
}

// A canvas's drawing.

/// What a shape is painted with: a colour (`tag::COLOR`, `word`
/// `0xRRGGBBAA`), a theme's colour (`tag::TOKEN`, `word` its id, resolved
/// where the canvas is), or a brush (`brush`, when not null).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawPaint {
    pub tag: u32,
    pub word: u32,
    pub brush: *const Brush,
}

/// How a line is drawn: its width, its ends (`cap`: 0 butt, 1 round, 2
/// square), its corners (`join`: 0 miter, 1 round, 2 bevel), its dashes,
/// and how much of it shows (`draw`, `draw_from` to `draw_to` of its
/// length, as anime.js draws SVG lines).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawStroke {
    pub width: f32,
    pub cap: u32,
    pub join: u32,
    pub draw: u32,
    pub dash: *const f32,
    pub dash_len: usize,
    pub dash_offset: f32,
    pub draw_from: f32,
    pub draw_to: f32,
}

/// A text's look on a canvas (`ui.measure_text`'s too): its size (12 on a
/// canvas if 0), `weight` (0: regular), `line_height` and `letter_spacing`
/// in points (0: the font's), the width it wraps to (0: one line),
/// `align` (0 start, 1 centre, 2 end) and `baseline` (0 top, 1 middle, 2
/// bottom) about its point, `flags` (1 italic, 2 tabular figures), its
/// font (empty: the app's; "mono", "sans", "serif" or a family), its colour
/// (`tag` 0: the theme's text) and a matrix mapping it once placed (null:
/// none).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawTextStyle {
    pub size: f32,
    pub weight: f32,
    pub line_height: f32,
    pub letter_spacing: f32,
    pub width: f32,
    pub align: u32,
    pub baseline: u32,
    pub flags: u32,
    pub font: *const u8,
    pub font_len: usize,
    pub color: RawPaint,
    pub transform: *const f32,
}

unsafe fn drawing<'a>(at: *mut c_void) -> &'a mut Drawing {
    // SAFETY: the caller's: the drawing its draw function was handed.
    unsafe { &mut *at.cast::<Drawing>() }
}
unsafe fn paint(drawing: &Drawing, p: *const RawPaint) -> Brush {
    if p.is_null() {
        return Brush::Solid(Color(0, 0, 0, 255));
    }
    // SAFETY: the caller's.
    let p = unsafe { &*p };
    if !p.brush.is_null() {
        // SAFETY: the caller's: a live brush.
        return unsafe { &*p.brush }.clone();
    }
    Brush::Solid(color_of(drawing, p))
}
fn color_of(drawing: &Drawing, p: &RawPaint) -> Color {
    match p.tag as u8 {
        zgx_script::native::tag::TOKEN => drawing.token_color(p.word),
        _ => {
            let [r, g, b, a] = p.word.to_be_bytes();
            Color(r, g, b, a)
        }
    }
}
unsafe fn stroke(s: *const RawStroke) -> Stroke {
    if s.is_null() {
        return Stroke {
            width: 1.,
            ..Default::default()
        };
    }
    // SAFETY: the caller's.
    let s = unsafe { &*s };
    Stroke {
        width: if s.width > 0. { s.width } else { 1. },
        cap: match s.cap {
            1 => LineCap::Round,
            2 => LineCap::Square,
            _ => LineCap::Butt,
        },
        join: match s.join {
            1 => LineJoin::Round,
            2 => LineJoin::Bevel,
            _ => LineJoin::Miter,
        },
        // SAFETY: the caller's.
        dash: unsafe { crate::bytes(s.dash.cast::<u8>(), s.dash_len * 4) }
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| f32::from_ne_bytes(*c))
            .collect(),
        dash_offset: s.dash_offset,
        ..Default::default()
    }
}

/// A canvas text's size and font, from its look (`fallback` its size where
/// it gives none).
///
/// # Safety
/// `style` is null or live, its font `font_len` bytes.
pub(crate) unsafe fn text_style(style: *const RawTextStyle, fallback: f32) -> (f32, FontStyle) {
    let mut font = FontStyle::default();
    if style.is_null() {
        return (fallback, font);
    }
    // SAFETY: the caller's.
    let s = unsafe { &*style };
    if s.line_height > 0. {
        font.line_height = LineHeight::px(s.line_height);
    }
    if s.letter_spacing != 0. {
        font.letter_spacing = LetterSpacing::px(s.letter_spacing);
    }
    if s.weight > 0. {
        font.weight = s.weight as u16;
    }
    font.italic = s.flags & 1 != 0;
    if s.flags & 2 != 0 {
        font.features = FontFeatures::new([(*b"tnum", 1)]);
    }
    // SAFETY: the caller's.
    match unsafe { crate::text(s.font, s.font_len) }.unwrap_or("") {
        "" => {}
        "mono" | "monospace" => font.family = FontFamily::Monospace,
        "sans" | "sans-serif" => font.family = FontFamily::SansSerif,
        "serif" => font.family = FontFamily::Serif,
        name => font.family = FontFamily::Named(name.into()),
    }
    font.align = match s.align {
        1 => TextAlign::Center,
        2 => TextAlign::End,
        _ => TextAlign::Start,
    };
    let size = if s.size > 0. { s.size } else { fallback };
    (size.max(1.), font)
}

/// A rounded rectangle, filled.
///
/// # Safety
/// `drawing` is the one the draw function was handed, during the call;
/// `paint` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_canvas_rect(
    drawing: *mut c_void,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    paint: *const RawPaint,
    radius: f32,
) {
    // SAFETY: the caller's.
    let d = unsafe { self::drawing(drawing) };
    // SAFETY: the caller's.
    let brush = unsafe { self::paint(d, paint) };
    if let Ok(path) = Path::rounded_rect(Rect::new(x, y, w, h), radius.max(0.)) {
        d.canvas.fill(path, brush);
    }
}
/// A circle, filled.
///
/// # Safety
/// As [`zgx_canvas_rect`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_canvas_circle(
    drawing: *mut c_void,
    cx: f32,
    cy: f32,
    r: f32,
    paint: *const RawPaint,
) {
    // SAFETY: the caller's.
    let d = unsafe { self::drawing(drawing) };
    // SAFETY: the caller's.
    let brush = unsafe { self::paint(d, paint) };
    let r = r.max(0.);
    if let Ok(path) = Path::ellipse(Rect::new(cx - r, cy - r, 2. * r, 2. * r)) {
        d.canvas.fill(path, brush);
    }
}
/// A line from (`x1`, `y1`) to (`x2`, `y2`), as `stroke` says (null: 1
/// point wide).
///
/// # Safety
/// As [`zgx_canvas_rect`]; `stroke` is null or live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_canvas_line(
    drawing: *mut c_void,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    paint: *const RawPaint,
    stroke: *const RawStroke,
) {
    // SAFETY: the caller's.
    let d = unsafe { self::drawing(drawing) };
    // SAFETY: the caller's.
    let (brush, style) = unsafe { (self::paint(d, paint), self::stroke(stroke)) };
    if let Ok(path) = Path::line(Point::new(x1, y1), Point::new(x2, y2)) {
        d.canvas.stroke(path, brush, style);
    }
}
/// A path, filled (`even_odd`: by the even-odd rule, else nonzero).
///
/// # Safety
/// As [`zgx_canvas_rect`]; `path` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_canvas_fill(
    drawing: *mut c_void,
    path: *mut PathHandle,
    paint: *const RawPaint,
    even_odd: bool,
) {
    // SAFETY: the caller's.
    let (d, path) = unsafe { (self::drawing(drawing), path_of(path)) };
    // SAFETY: the caller's.
    let brush = unsafe { self::paint(d, paint) };
    let rule = match even_odd {
        true => FillRule::EvenOdd,
        false => FillRule::Winding,
    };
    if let Some(path) = path.path() {
        d.canvas.fill_rule(path, brush, rule);
    }
}
/// A path's outline, as `stroke` says (null: 1 point wide).
///
/// # Safety
/// As [`zgx_canvas_line`]; `path` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_canvas_stroke(
    drawing: *mut c_void,
    path: *mut PathHandle,
    paint: *const RawPaint,
    stroke: *const RawStroke,
) {
    // SAFETY: the caller's.
    let (d, handle) = unsafe { (self::drawing(drawing), path_of(path)) };
    // SAFETY: the caller's.
    let (brush, mut style) = unsafe { (self::paint(d, paint), self::stroke(stroke)) };
    let Some(path) = handle.path() else {
        return;
    };
    // SAFETY: the caller's.
    if let Some(s) = (!stroke.is_null()).then(|| unsafe { &*stroke })
        && s.draw != 0
    {
        let length = zgx_script::native::areas::media::path_length(&path);
        let (start, end) = (s.draw_from.clamp(0., 1.), s.draw_to.clamp(0., 1.));
        if end <= start {
            return;
        }
        style.dash = vec![length * (end - start), length * 2. + 1.];
        style.dash_offset = -length * start;
    }
    d.canvas.stroke(path, brush, style);
}
/// A picture in a box: a bitmap (`bitmap`, if not null) or the file at
/// `path`, fitted as `fit` says (0 fill, 1 contain, 2 cover, 3 none, 4
/// scale down), its corners rounded by `radius`, at `opacity`. A file that
/// can't be read draws nothing.
///
/// # Safety
/// As [`zgx_canvas_rect`]; `bitmap` is null or live; `path` is `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_canvas_image(
    drawing: *mut c_void,
    bitmap: *const c_void,
    path: *const u8,
    len: usize,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    fit: u32,
    radius: f32,
    opacity: f32,
) {
    // SAFETY: the caller's.
    let d = unsafe { self::drawing(drawing) };
    let image = match bitmap.is_null() {
        // SAFETY: the caller's: a live handle, counted once more here.
        false => Some(unsafe {
            Arc::increment_strong_count(bitmap.cast::<ImageData>());
            Arc::from_raw(bitmap.cast::<ImageData>())
        }),
        // SAFETY: the caller's.
        true => unsafe { crate::text(path, len) }.and_then(|p| load_image(p).ok().flatten()),
    };
    let Some(image) = image else {
        return;
    };
    let fit = match fit {
        1 => ObjectFit::Contain,
        2 => ObjectFit::Cover,
        3 => ObjectFit::None,
        4 => ObjectFit::ScaleDown,
        _ => ObjectFit::Fill,
    };
    d.canvas.image(
        image,
        Rect::new(x, y, w, h),
        fit,
        radius.max(0.),
        opacity.clamp(0., 1.),
    );
}
/// The shadow a path casts, under what is drawn after it: moved by `x`,
/// `y`, blurred by `blur` (CSS's), grown by `spread`, in `paint`'s colour
/// (null: a `shadow` property's).
///
/// # Safety
/// As [`zgx_canvas_fill`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_canvas_shadow(
    drawing: *mut c_void,
    path: *mut PathHandle,
    x: f32,
    y: f32,
    blur: f32,
    spread: f32,
    paint: *const RawPaint,
) {
    // SAFETY: the caller's.
    let (d, path) = unsafe { (self::drawing(drawing), path_of(path)) };
    let color = match paint.is_null() {
        true => Color(0, 0, 0, 90),
        // SAFETY: the caller's.
        false => color_of(d, unsafe { &*paint }),
    };
    if let Some(path) = path.path() {
        // CSS's blur is twice the Gaussian's sigma zgx takes.
        d.canvas
            .shadow(path, color, Point::new(x, y), blur.max(0.) / 2., spread);
    }
}
/// Clips what follows to the path, until [`zgx_canvas_restore`].
///
/// # Safety
/// As [`zgx_canvas_fill`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_canvas_clip(drawing: *mut c_void, path: *mut PathHandle) {
    // SAFETY: the caller's.
    let (d, path) = unsafe { (self::drawing(drawing), path_of(path)) };
    if let Some(path) = path.path() {
        d.canvas.clip(path, FillRule::Winding);
    }
}
/// Ends the last clip.
///
/// # Safety
/// As [`zgx_canvas_rect`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_canvas_restore(drawing: *mut c_void) {
    // SAFETY: the caller's.
    unsafe { self::drawing(drawing) }.canvas.restore();
}
/// A line of text at (`x`, `y`), or a paragraph wrapped to `style`'s
/// width, in the drawing's order.
///
/// # Safety
/// As [`zgx_canvas_rect`]; `text` is `len` bytes; `style` is null or live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_canvas_text(
    drawing: *mut c_void,
    text: *const u8,
    len: usize,
    x: f32,
    y: f32,
    style: *const RawTextStyle,
) {
    // SAFETY: the caller's.
    let d = unsafe { self::drawing(drawing) };
    // SAFETY: the caller's.
    let Some(text) = (unsafe { crate::text(text, len) }) else {
        return;
    };
    // SAFETY: the caller's.
    let (size, font) = unsafe { text_style(style, 12.) };
    // SAFETY: the caller's.
    let s = (!style.is_null()).then(|| unsafe { &*style });
    let color = match s.map(|s| s.color).filter(|c| c.tag != 0) {
        Some(c) => color_of(d, &c),
        None => d.token_color(zgx::theme::token("text.primary").raw()),
    };
    let anchor = match s.map_or(0, |s| s.align) {
        1 => TextAnchor::Center,
        2 => TextAnchor::End,
        _ => TextAnchor::Start,
    };
    let baseline = match s.map_or(0, |s| s.baseline) {
        1 => TextBaseline::Middle,
        2 => TextBaseline::Bottom,
        _ => TextBaseline::Top,
    };
    let width = s.map(|s| s.width).filter(|w| *w > 0.);
    // SAFETY: the caller's.
    let transform = unsafe { matrix(s.map_or(std::ptr::null(), |s| s.transform)) };
    d.canvas.text_transformed(
        CanvasText {
            text: text.into(),
            x,
            y,
            size,
            color,
            font,
            anchor,
            baseline,
            width: width.unwrap_or(f32::INFINITY),
            known_size: zgx::canvas::KnownSize::NONE,
        },
        transform,
    );
}
/// A canvas text's width and height, into `out` (two): what placing a
/// label around another needs.
///
/// # Safety
/// `text` is `len` bytes; `style` is null or live; `out` holds two `f32`s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_canvas_measure_text(
    text: *const u8,
    len: usize,
    style: *const RawTextStyle,
    out: *mut f32,
) {
    // SAFETY: the caller's.
    let text = unsafe { crate::text(text, len) }.unwrap_or("");
    // SAFETY: the caller's.
    let (size, font) = unsafe { text_style(style, 12.) };
    // SAFETY: the caller's.
    let wrap = (!style.is_null())
        .then(|| unsafe { (*style).width })
        .filter(|w| *w > 0.);
    // In a draw function, in its canvas's text; elsewhere, in a scene of
    // the app's fonts with no window.
    let measure = || zgx::canvas::measure_text_in(text, size, wrap, &font);
    let (w, h) = measure()
        .or_else(|| zgx::canvas::drawing_for(&crate::text::measuring(), measure))
        .unwrap_or((0., 0.));
    // SAFETY: the caller's.
    unsafe { *out.cast::<[f32; 2]>() = [w, h] };
}

// A drawing made into a picture file.

/// `ui.render_canvas`'s picture: its size in points, pixels a point (1 if
/// 0), the drawing's point at its top left, what's under it (`tag` 0:
/// transparent), its file (`format` 0 PNG, 1 JPEG at `quality` 1 to 100
/// (90 if 0), laid over white; 2 lossless WebP).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawRender {
    pub width: f32,
    pub height: f32,
    pub scale: f32,
    pub x: f32,
    pub y: f32,
    pub format: u32,
    pub quality: u32,
    pub background: RawPaint,
}

/// `draw`'s drawing (called once, now, `width` by `height`) as `r` asks,
/// on the calling thread with no window; why not, if it couldn't be.
///
/// # Safety
/// As [`zgx_render_canvas`]'s.
unsafe fn rendered(
    runtime: &Runtime,
    r: &RawRender,
    draw: DrawFn,
    data: *mut c_void,
    user: *mut c_void,
) -> Result<ImageData, String> {
    if !(r.width.is_finite() && r.width > 0. && r.height.is_finite() && r.height > 0.) {
        return Err("ui.render_canvas: `width` and `height` are sizes in points, over 0".into());
    }
    let theme = zgx::theme::Themes::of(runtime).root().clone();
    let mut drawing = Drawing::new(Some(theme));
    let scene = crate::text::measuring();
    zgx::canvas::drawing_for(&scene, || {
        // SAFETY: the caller's.
        unsafe { draw(data, user, (&raw mut drawing).cast(), r.width, r.height) }
    });
    let background = (r.background.tag != 0).then(|| color_of(&drawing, &r.background));
    let view = zgx::scene::CanvasView {
        scale: 1.,
        x: -r.x,
        y: -r.y,
    };
    let scale = if r.scale > 0. { r.scale } else { 1. };
    raster(&drawing, view, r, scale, background)
}

/// `drawing` rastered, as `r` says.
#[cfg(not(target_arch = "wasm32"))]
fn raster(
    drawing: &Drawing,
    view: zgx::scene::CanvasView,
    r: &RawRender,
    scale: f32,
    background: Option<Color>,
) -> Result<ImageData, String> {
    crate::text::with_raster(|text| {
        zgx_gpu::canvas::picture(
            &drawing.canvas,
            view,
            r.width,
            r.height,
            scale,
            background,
            text,
        )
    })
    .map_err(|e| e.0)
}
/// No pictures in a browser yet, as Luau's there: the drawing is made, and
/// goes unread.
#[cfg(target_arch = "wasm32")]
fn raster(
    _: &Drawing,
    _: zgx::scene::CanvasView,
    _: &RawRender,
    _: f32,
    _: Option<Color>,
) -> Result<ImageData, String> {
    Err("ui.render_canvas: pictures aren't made in the browser yet".into())
}

/// `image` as the picture file `r` asks for.
#[cfg(not(target_arch = "wasm32"))]
fn encoded(image: &ImageData, r: &RawRender) -> Result<Vec<u8>, String> {
    let bytes = match r.format {
        1 => zgx_gpu::canvas::jpeg(
            image,
            if r.quality == 0 {
                90
            } else {
                r.quality.min(100) as u8
            },
        ),
        2 => zgx_gpu::canvas::webp(image),
        _ => zgx_gpu::canvas::png(image),
    };
    bytes.map_err(|e| e.0)
}
#[cfg(target_arch = "wasm32")]
fn encoded(_: &ImageData, _: &RawRender) -> Result<Vec<u8>, String> {
    Err("ui.render_canvas: pictures aren't made in the browser yet".into())
}

/// `draw`'s drawing (called once, now, `width` by `height`) as a picture
/// file, made on the calling thread with no window (`ui.render_canvas`):
/// its bytes lent to `done` for the call. False, and `why` told, if it
/// couldn't be made.
///
/// # Safety
/// `runtime` is live; `render` is live; `draw` and `done` may be called
/// with `data` and `user` during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_render_canvas(
    runtime: *const Runtime,
    render: *const RawRender,
    draw: DrawFn,
    done: TextFn,
    why: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    let (runtime, r) = unsafe { (&*runtime, &*render) };
    let fail = |e: &str| {
        // SAFETY: the caller's.
        unsafe { told(why, data, user, e) };
        false
    };
    // SAFETY: the caller's.
    let image = match unsafe { rendered(runtime, r, draw, data, user) } {
        Ok(image) => image,
        Err(e) => return fail(&e),
    };
    match encoded(&image, r) {
        Ok(bytes) => {
            // SAFETY: the caller's.
            unsafe { done(data, user, bytes.as_ptr(), bytes.len()) };
            true
        }
        Err(e) => fail(&e),
    }
}

/// `draw`'s drawing as [`zgx_render_canvas`] makes it, kept as a bitmap
/// (`format` and `quality` unread) to show in an image or draw again; null,
/// and `why` told, if it couldn't be made.
///
/// # Safety
/// As [`zgx_render_canvas`]'s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_render_canvas_bitmap(
    runtime: *const Runtime,
    render: *const RawRender,
    draw: DrawFn,
    why: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> *const c_void {
    // SAFETY: the caller's.
    let (runtime, r) = unsafe { (&*runtime, &*render) };
    // SAFETY: the caller's.
    match unsafe { rendered(runtime, r, draw, data, user) } {
        Ok(image) => Arc::into_raw(Arc::new(image)).cast(),
        Err(e) => {
            // SAFETY: the caller's.
            unsafe { told(why, data, user, &e) };
            std::ptr::null()
        }
    }
}
