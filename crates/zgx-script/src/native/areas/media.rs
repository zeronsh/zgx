//! Pictures and painting, made as lower.rs and canvas.rs make a script's:
//! `ui.image` (a file, a bitmap, or what a function returns, with its
//! fallback and its load and error events), `ui.svg`, `ui.canvas` (an app's
//! drawing function recording into zgx's canvas, its pan, zoom and grid),
//! `ui.glass`, and on any element a shader fill, a layer shader, a mask,
//! `hollow` and `pixel_snap`.
//!
//! A bitmap, a shader and a layer shader cross as handles (`a`, whatever
//! the tag): counted (`Arc::into_raw`), the caller's until it lets go, and
//! counted again by each view holding one. Up to four vec4s of a shader's
//! parameters cross as `SHADER_PARAM`/`LAYER_PARAM` properties, one row
//! each (`word`), two `f32`s in each of `a` and `b`.
//!
//! Kinds `7 * kind::AREA..`, properties `0xF000 + 7 * 0x100..`: this
//! area's own, so it grows without touching another's.
use super::{Area, Made, first_extra, first_kind};
use crate::native::{
    Called, RawNode, RawProp, RawTree, RowFn, StyleFn, Tree, build_row, called, held, str_of, tag,
    token,
};
use std::{
    cell::RefCell,
    collections::HashMap,
    ffi::c_void,
    rc::Rc,
    sync::{Arc, Weak},
};
use zgx::{
    canvas::Canvas,
    compose::{View, canvas, component, image_signal, svg, svg_signal, switch},
    decoration::{Corners, FillShader, ShaderUniforms},
    image::ImageData,
    reactive::Signal,
    scene::Color,
    style::Styled,
    svg::SvgData,
    theme::ThemeScope,
};

/// This area's number.
pub const AREA_NUMBER: u16 = 7;

pub(super) const AREA: Area = Area {
    name: "media",
    number: AREA_NUMBER,
    kinds: &[
        ("IMAGE", kind::IMAGE),
        ("SVG", kind::SVG),
        ("CANVAS", kind::CANVAS),
        ("GLASS", kind::GLASS),
        ("GPU_VIEW", kind::GPU_VIEW),
    ],
    extras: &[
        ("SRC", extra::SRC),
        ("CODE", extra::CODE),
        ("FALLBACK", extra::FALLBACK),
        ("ON_LOAD", extra::ON_LOAD),
        ("ON_ERROR", extra::ON_ERROR),
        ("DITHER", extra::DITHER),
        ("TRANSFORM", extra::TRANSFORM),
        ("TINT", extra::TINT),
        ("DRAW", extra::DRAW),
        ("VIEW", extra::VIEW),
        ("GRID", extra::GRID),
        ("CLEAR", extra::CLEAR),
        ("RADIUS", extra::RADIUS),
        ("CORNERS", extra::CORNERS),
        ("MASK", extra::MASK),
        ("MASK_SWEEP", extra::MASK_SWEEP),
        ("BG_SHADER", extra::BG_SHADER),
        ("SHADER_PARAM", extra::SHADER_PARAM),
        ("SHADER_CLOCK", extra::SHADER_CLOCK),
        ("LAYER_SHADER", extra::LAYER_SHADER),
        ("LAYER_PARAM", extra::LAYER_PARAM),
        ("LAYER_PARAMS_FN", extra::LAYER_PARAMS_FN),
        ("LAYER_BLEED", extra::LAYER_BLEED),
        ("LAYER_REACH", extra::LAYER_REACH),
        ("LAYER_CLOCK", extra::LAYER_CLOCK),
        ("LAYER_ON", extra::LAYER_ON),
        ("HOLLOW", extra::HOLLOW),
        ("PIXEL_SNAP", extra::PIXEL_SNAP),
        ("CHARACTERS", extra::CHARACTERS),
        ("ITEM_COUNT", extra::ITEM_COUNT),
        ("ITEM_KEYS", extra::ITEM_KEYS),
        ("DRAW_ITEM", extra::DRAW_ITEM),
        ("PLAYING", extra::PLAYING),
        ("FX", extra::FX),
        ("GPU_VIEW", extra::GPU_VIEW),
    ],
};

/// This area's kinds.
pub mod kind {
    use super::{AREA_NUMBER, first_kind};
    const AT: u16 = first_kind(AREA_NUMBER);
    /// A picture (`extra::SRC`), named by `native::extra::LABEL`.
    pub const IMAGE: u16 = AT;
    /// An SVG: a file (`SRC`) or its markup (`CODE`), 24 points square
    /// unless sized.
    pub const SVG: u16 = AT + 1;
    /// What an app's function draws (`DRAW`), again as its size or the
    /// states it read change.
    pub const CANVAS: u16 = AT + 2;
    /// A box of glass: the system's own where it can be, drawn elsewhere.
    pub const GLASS: u16 = AT + 3;
    /// What an app's GPU painter draws (`extra::GPU_VIEW`), composited as
    /// an image, named by `native::extra::LABEL`. None: empty.
    pub const GPU_VIEW: u16 = AT + 4;
}
/// This area's properties.
pub mod extra {
    use super::{AREA_NUMBER, first_extra};
    const AT: u16 = first_extra(AREA_NUMBER);
    /// What a picture shows: a path (`tag::STR`; a text state,
    /// `STATE_STR`, followed), a bitmap's handle (any other tag), or a
    /// [`super::BitmapFn`] (`tag::FN`) read again as what it reads changes.
    pub const SRC: u16 = AT;
    /// An SVG's markup (text).
    pub const CODE: u16 = AT + 1;
    /// What shows in a picture's place while it can't be: a
    /// [`crate::native::RowFn`], made as it shows.
    pub const FALLBACK: u16 = AT + 2;
    /// A [`super::SizeFn`]: the picture's size in pixels, once each `src`.
    pub const ON_LOAD: u16 = AT + 3;
    /// A [`crate::native::SubmitFn`]: why a picture can't be shown, once
    /// each `src`.
    pub const ON_ERROR: u16 = AT + 4;
    /// A picture dithered in dots this many points square (a number).
    pub const DITHER: u16 = AT + 5;
    /// A picture's or an SVG's painting mapped by a matrix about its
    /// centre: `a, b` in `a`, `c, d` in `b`, `e, f` in `c` (two `f32`s
    /// each, the first low).
    pub const TRANSFORM: u16 = AT + 6;
    /// An SVG's or a glass's colour: a colour or a token, or followed
    /// (`tag::STATE_INT`, its value `0xRRGGBBAA`, below 0 none); for an
    /// SVG, a boolean true for the text's colour (`"currentColor"`).
    pub const TINT: u16 = AT + 7;
    /// A canvas's drawing: a [`super::DrawFn`].
    pub const DRAW: u16 = AT + 8;
    /// A canvas's pan and zoom: a [`super::ViewFn`], followed.
    pub const VIEW: u16 = AT + 9;
    /// A grid under a canvas's drawing, following `VIEW`: `word` its
    /// colour (`tag::COLOR` or `TOKEN`), `a` its step and smallest step
    /// shown, `b` its mark's width and whether it is lines (1) or dots (0),
    /// two `f32`s each.
    pub const GRID: u16 = AT + 10;
    /// The more see-through glass: a boolean, or a boolean state.
    pub const CLEAR: u16 = AT + 11;
    /// A glass's corners' radius: a number, or a 32-bit number state.
    pub const RADIUS: u16 = AT + 12;
    /// A glass's corners each: top left and right in `a`, bottom right and
    /// left in `b`; or followed, a [`StyleFn`](crate::native::StyleFn)
    /// giving them so (`tag::FN`).
    pub const CORNERS: u16 = AT + 13;
    /// Its content shown through a bitmap's alpha: the bitmap's handle in
    /// `a`, its size in points in `b` (0: its pixels'), where it is in `c`
    /// (two `f32`s each).
    pub const MASK: u16 = AT + 14;
    /// The mask moving by `a` (x, y) every `b` milliseconds (an `f64`), at
    /// most `c` (an `f64`; 0: 60) steps a second, on the engine's clock.
    pub const MASK_SWEEP: u16 = AT + 15;
    /// A shader fill's handle ([`super::shader`]).
    pub const BG_SHADER: u16 = AT + 16;
    /// A shader parameter row (`word`, 0 to 3): x, y in `a`, z, w in `b`;
    /// or a colour token's (`tag::TOKEN`, `c` its id), following the theme.
    pub const SHADER_PARAM: u16 = AT + 17;
    /// A shader fill's time steps on the frame clock (a boolean).
    pub const SHADER_CLOCK: u16 = AT + 18;
    /// A layer shader's handle ([`super::layer_shader`]).
    pub const LAYER_SHADER: u16 = AT + 19;
    /// A layer shader's parameter row, as `SHADER_PARAM`.
    pub const LAYER_PARAM: u16 = AT + 20;
    /// A layer shader's parameters, all sixteen: a [`super::ParamsFn`]
    /// read again as what it reads changes.
    pub const LAYER_PARAMS_FN: u16 = AT + 21;
    pub const LAYER_BLEED: u16 = AT + 22;
    pub const LAYER_REACH: u16 = AT + 23;
    /// A layer shader's time steps on the frame clock (a boolean).
    pub const LAYER_CLOCK: u16 = AT + 24;
    /// While false, no layer shader, layer or clock: a boolean, or a
    /// boolean state.
    pub const LAYER_ON: u16 = AT + 25;
    /// The pointer passes through it while nothing it holds shows.
    pub const HOLLOW: u16 = AT + 26;
    /// Its translation on whole device pixels.
    pub const PIXEL_SNAP: u16 = AT + 27;
    /// A picture drawn as characters, in font pixels this many points
    /// square (a number).
    pub const CHARACTERS: u16 = AT + 28;
    /// A canvas's items, each drawn by `DRAW_ITEM` after `DRAW`: a number,
    /// or a whole-number state.
    pub const ITEM_COUNT: u16 = AT + 29;
    /// Each item's key ([`crate::native::KeysFn`]): an item's drawing is
    /// kept while its key is (an item that changed takes a new one).
    pub const ITEM_KEYS: u16 = AT + 30;
    /// One item's drawing: an [`super::ItemDrawFn`], reading no state.
    pub const DRAW_ITEM: u16 = AT + 31;
    /// An animated picture (a GIF's, an animated WebP's) plays while this
    /// flag state is true: `tag::STATE_BOOL`. Without it, one plays.
    pub const PLAYING: u16 = AT + 32;
    /// A ready-made effect (zgx-fx's, made by zgx-c): its handle in `a`,
    /// or (`tag::FN`) a [`super::FxFn`] read again as what it reads
    /// changes. Read by the hook zgx-c sets ([`super::set_fx`]), so an app
    /// that never makes one links none of zgx-fx.
    pub const FX: u16 = AT + 33;
    /// A GPU view's view: a `zgx::gpu_view::GpuView` (`tag::INDEX`, lent
    /// for the build; zgx-c's `zgx_gpu_view_of`).
    pub const GPU_VIEW: u16 = AT + 34;
}

/// An effect now: a handle, the view's (its count given), or null for
/// the one before.
pub type FxFn = unsafe extern "C" fn(data: *mut c_void, user: *mut c_void) -> *const c_void;
/// What wraps a view in its `extra::FX` effect.
#[doc(hidden)]
pub type FxHook = unsafe fn(View, &RawProp) -> View;
/// Lets go of an effect's handle (one an [`FxFn`] gave, its count given).
#[doc(hidden)]
pub type FxRelease = unsafe fn(*const c_void);
static FX_HOOK: std::sync::OnceLock<(FxHook, FxRelease)> = std::sync::OnceLock::new();
/// Sets what reads `extra::FX`, and lets go of an effect's handle (zgx-c's,
/// as an app makes its first effect).
#[doc(hidden)]
pub fn set_fx(hook: FxHook, release: FxRelease) {
    let _ = FX_HOOK.set((hook, release));
}

/// A picture's size in pixels.
pub type SizeFn = unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, w: f32, h: f32);
/// A picture's bitmap now (a handle, lent: the caller keeps its count), or
/// null for none.
pub type BitmapFn = unsafe extern "C" fn(data: *mut c_void, user: *mut c_void) -> *const c_void;
/// A canvas's drawing, into `drawing` (a [`Drawing`]), `w` by `h` points.
pub type DrawFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    drawing: *mut c_void,
    w: f32,
    h: f32,
);
/// One canvas item's drawing: the item keyed `key`, at `index`.
pub type ItemDrawFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    drawing: *mut c_void,
    key: u64,
    index: u64,
    w: f32,
    h: f32,
);
/// A canvas's pan and zoom: x, y and zoom, into `out`.
pub type ViewFn = unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, out: *mut f32);
/// Sixteen shader parameters, four rows of four, into `out`.
pub type ParamsFn = unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, out: *mut f32);

/// A canvas drawing as the app's function records it: its commands, and the
/// theme its colour tokens resolve in.
#[doc(hidden)]
pub struct Drawing {
    pub canvas: Canvas,
    pub theme: Option<Rc<ThemeScope>>,
}
impl Drawing {
    /// A drawing with no theme: its tokens resolve in the runtime's root.
    pub fn new(theme: Option<Rc<ThemeScope>>) -> Self {
        Drawing {
            canvas: Canvas::new(),
            theme,
        }
    }
    /// Token `id`'s colour where the drawing is (transparent for none).
    pub fn token_color(&self, id: u32) -> Color {
        let Some(token) = token(id) else {
            return Color(0, 0, 0, 0);
        };
        self.theme
            .as_ref()
            .and_then(|theme| theme.get(token).color())
            .unwrap_or(Color(0, 0, 0, 0))
    }
}

/// Two `f32`s in one word, the first low.
pub fn pair(word: u64) -> (f32, f32) {
    (
        f32::from_bits(word as u32),
        f32::from_bits((word >> 32) as u32),
    )
}
fn on(p: &RawProp) -> bool {
    p.tag == tag::BOOL && p.word != 0
}
fn number(p: &RawProp) -> Option<f32> {
    (p.tag == tag::NUM).then(|| f64::from_bits(p.a) as f32)
}
fn color_of(p: &RawProp) -> Color {
    let [r, g, b, a] = p.word.to_be_bytes();
    Color(r, g, b, a)
}
/// A tint read where it shows: a colour or a token (`TINT`'s own), or a
/// state's `0xRRGGBBAA` (below 0, none), followed.
#[derive(Clone)]
enum Tint {
    Given(RawProp),
    State(Signal<i64>),
}
impl Tint {
    /// # Safety
    /// As [`crate::native::build`]'s.
    unsafe fn of(p: &RawProp) -> Self {
        match p.tag {
            // SAFETY: the caller's.
            tag::STATE_INT if p.a != 0 => Self::State(unsafe { held(p.a) }),
            _ => Self::Given(*p),
        }
    }
    fn color(&self, theme: &ThemeScope) -> Option<Color> {
        match self {
            Self::Given(p) => themed(p, Some(theme)),
            Self::State(s) => {
                let n = s.get();
                let [r, g, b, a] = (n as u32).to_be_bytes();
                (n >= 0).then_some(Color(r, g, b, a))
            }
        }
    }
}
/// A colour or a token (`word`) where `theme` is.
fn themed(p: &RawProp, theme: Option<&ThemeScope>) -> Option<Color> {
    match p.tag {
        tag::COLOR => Some(color_of(p)),
        tag::TOKEN => theme?.get(token(p.word)?).color(),
        _ => None,
    }
}
/// A counted handle of `T` the caller lends in `a`.
///
/// # Safety
/// `a` is null or a live `Arc<T>`'s (`Arc::into_raw`).
pub unsafe fn handle<T>(a: u64) -> Option<Arc<T>> {
    let raw = a as usize as *const T;
    if raw.is_null() {
        return None;
    }
    // SAFETY: the caller's; counted once more for this holder.
    Some(unsafe {
        Arc::increment_strong_count(raw);
        Arc::from_raw(raw)
    })
}
fn fn_of<F: Copy>(p: &RawProp) -> Option<Called<F>> {
    (p.tag == tag::FN && p.a != 0).then(|| {
        // SAFETY: a function of this type, the caller's (`F` a function
        // pointer, the size of `usize`).
        let f: F = unsafe { std::mem::transmute_copy::<usize, F>(&(p.a as usize)) };
        called(f, p)
    })
}

/// A picture with nothing to show yet.
fn placeholder() -> Arc<ImageData> {
    thread_local! {
        static EMPTY: Arc<ImageData> =
            Arc::new(ImageData::new(1, 1, vec![0, 0, 0, 0]).expect("a 1×1 image"));
    }
    EMPTY.with(Clone::clone)
}

thread_local! {
    /// Pictures by their path, while any view shows them.
    static LOADED: RefCell<HashMap<Box<str>, Weak<ImageData>>> = RefCell::default();
}
/// The picture at `path` (as given: relative to the working directory),
/// read once while something holds it, its pixels decoded as it is drawn;
/// `None` for an empty path, or why it can't be shown (a file gone or no
/// picture, a remote one: native apps fetch theirs and hand over a bitmap).
pub fn load_image(path: &str) -> Result<Option<Arc<ImageData>>, String> {
    if path.is_empty() {
        return Ok(None);
    }
    if let Some(image) = LOADED.with_borrow(|loaded| loaded.get(path).and_then(Weak::upgrade)) {
        return Ok(Some(image));
    }
    if path.starts_with("https://") || path.starts_with("http://") {
        return Err(format!(
            "{path}: fetch it and hand its bytes to decode_image (a native app has no fetcher)"
        ));
    }
    let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let image =
        crate::gpu::decode_image_kept(Arc::from(bytes)).map_err(|e| format!("{path}: {e}"))?;
    LOADED.with_borrow_mut(|loaded| {
        loaded.retain(|_, kept| kept.strong_count() > 0);
        loaded.insert(path.into(), Arc::downgrade(&image));
    });
    Ok(Some(image))
}

/// An SVG's markup or file (`code:` before markup), read once while
/// something holds it.
pub fn load_svg(src: &str) -> Result<Arc<SvgData>, String> {
    thread_local! {
        static SVGS: RefCell<HashMap<Box<str>, Weak<SvgData>>> = RefCell::default();
    }
    if let Some(svg) = SVGS.with_borrow(|svgs| svgs.get(src).and_then(Weak::upgrade)) {
        return Ok(svg);
    }
    let bytes: Arc<[u8]> = match src.strip_prefix("code:") {
        Some(code) => Arc::from(code.as_bytes()),
        None => Arc::from(std::fs::read(src).map_err(|e| format!("{src}: {e}"))?),
    };
    let svg = Arc::new(SvgData::new(bytes).map_err(|e| format!("{src}: {e}"))?);
    SVGS.with_borrow_mut(|svgs| {
        svgs.retain(|_, kept| kept.strong_count() > 0);
        svgs.insert(src.into(), Arc::downgrade(&svg));
    });
    Ok(svg)
}
/// An SVG's markup, read once while something holds it: found by the
/// markup itself, with nothing made to look it up.
pub fn load_svg_code(code: &str) -> Result<Arc<SvgData>, String> {
    thread_local! {
        static CODES: RefCell<HashMap<Box<str>, Weak<SvgData>>> = RefCell::default();
    }
    if let Some(svg) = CODES.with_borrow(|codes| codes.get(code).and_then(Weak::upgrade)) {
        return Ok(svg);
    }
    let svg = Arc::new(
        SvgData::new(Arc::<[u8]>::from(code.as_bytes())).map_err(|e| format!("code: {e}"))?,
    );
    CODES.with_borrow_mut(|codes| {
        codes.retain(|_, kept| kept.strong_count() > 0);
        codes.insert(code.into(), Arc::downgrade(&svg));
    });
    Ok(svg)
}
fn no_svg() -> Arc<SvgData> {
    thread_local! {
        static NOTHING: Arc<SvgData> = Arc::new(
            SvgData::new(&b"<svg xmlns='http://www.w3.org/2000/svg'/>"[..]).expect("an empty svg"),
        );
    }
    NOTHING.with(Clone::clone)
}

/// The fill shader `source` makes (`ui.shader`), one per source and rate,
/// compiled from now, off the frame; or why it doesn't compile.
pub fn shader(source: &str, fps: Option<f32>) -> Result<Arc<FillShader>, String> {
    type Shaders = HashMap<(String, Option<u32>), Arc<FillShader>>;
    thread_local! {
        static SHADERS: RefCell<Shaders> = RefCell::default();
    }
    let key = (source.to_owned(), fps.map(f32::to_bits));
    if let Some(made) = SHADERS.with_borrow(|s| s.get(&key).cloned()) {
        return Ok(made);
    }
    crate::gpu::check_fill_shader(source).map_err(|e| format!("ui.shader: {e}"))?;
    let made = FillShader::new(source.to_owned(), fps);
    crate::gpu::warm_fill_shader(&made);
    SHADERS.with_borrow_mut(|s| s.insert(key, made.clone()));
    Ok(made)
}
/// The layer shader `source` makes (`ui.layer_shader`), one per source and
/// rate; or why it doesn't compile.
pub fn layer_shader(source: &str, fps: Option<f32>) -> Result<Arc<FillShader>, String> {
    type Shaders = HashMap<(String, Option<u32>), Arc<FillShader>>;
    thread_local! {
        static SHADERS: RefCell<Shaders> = RefCell::default();
    }
    let key = (source.to_owned(), fps.map(f32::to_bits));
    if let Some(made) = SHADERS.with_borrow(|s| s.get(&key).cloned()) {
        return Ok(made);
    }
    crate::gpu::check_layer_shader(source).map_err(|e| format!("ui.layer_shader: {e}"))?;
    let made = FillShader::new(source.to_owned(), fps);
    zgx::decoration::declare_layer_shader(&made);
    SHADERS.with_borrow_mut(|s| s.insert(key, made.clone()));
    Ok(made)
}

/// A layer shader of its own reading `inputs` besides its layer (passes,
/// pictures, GPU views, a geometry tag: `ui.layer_shader`'s options), or
/// why it doesn't compile. Not shared: each has its textures.
pub fn layer_shader_with(
    source: &str,
    fps: Option<f32>,
    inputs: zgx::decoration::ShaderInputs,
) -> Result<Arc<FillShader>, String> {
    crate::gpu::check_layer_inputs(source, &inputs).map_err(|e| format!("ui.layer_shader: {e}"))?;
    let made = FillShader::with_inputs(source.to_owned(), fps, inputs);
    zgx::decoration::declare_layer_shader(&made);
    Ok(made)
}

/// A picture's straight RGBA, four bytes a pixel, row by row
/// (`Bitmap:pixels()`).
pub fn bitmap_pixels(image: &ImageData) -> Vec<u8> {
    crate::node::bitmap_pixels(image)
}

/// How long a path is, in points (what a stroke's `draw` measures).
pub fn path_length(path: &zgx::canvas::Path) -> f32 {
    crate::anime::svg::canvas_length(path) as f32
}

/// The view of a node of one of this area's kinds.
///
/// # Safety
/// As [`crate::native::build`]'s.
pub(super) unsafe fn made<const COMPOSED: bool>(
    _tree: &Tree,
    _at: usize,
    raw: &RawNode,
    own: &[RawProp],
) -> Option<Made> {
    // SAFETY (each): the caller's.
    let view = match raw.kind {
        kind::IMAGE => unsafe { image_of(own) },
        kind::SVG => unsafe { svg_of(own) },
        kind::CANVAS => unsafe { canvas_of(own) },
        kind::GLASS => unsafe { glass_of(own) },
        kind::GPU_VIEW => unsafe { gpu_view_of(own) },
        _ => return None,
    };
    Some(Made {
        view,
        kids_made: false,
    })
}

fn label_of(own: &[RawProp]) -> String {
    own.iter()
        .find(|p| p.prop == crate::native::extra::LABEL && p.tag == tag::STR)
        // SAFETY: the caller's.
        .map(|p| unsafe { str_of(p) }.to_owned())
        .unwrap_or_default()
}

/// A GPU view's box, or an empty one without a view.
///
/// # Safety
/// As [`made`]'s: a `GPU_VIEW`'s view lives for the call.
unsafe fn gpu_view_of(own: &[RawProp]) -> View {
    let view = own
        .iter()
        .find(|p| p.prop == extra::GPU_VIEW && p.tag == tag::INDEX && p.a != 0)
        // SAFETY: the caller's.
        .map(|p| unsafe { &*(p.a as *const zgx::gpu_view::GpuView) });
    match view {
        Some(view) => zgx::compose::gpu_view(label_of(own), view),
        None => zgx::compose::div(),
    }
}

/// What a picture shows.
#[derive(Clone)]
enum Src {
    Path(Rc<str>),
    State(Signal<String>),
    Bitmap(Arc<ImageData>),
    Fn(Called<BitmapFn>),
    None,
}
impl Src {
    /// Its picture now (tracked), the key its events are told by, or why
    /// it can't be shown.
    fn now(&self) -> (Rc<str>, Result<Option<Arc<ImageData>>, String>) {
        match self {
            Src::Path(path) => (path.clone(), load_image(path)),
            Src::State(state) => {
                let path: Rc<str> = state.with(|p| Rc::from(p.as_str()));
                let image = load_image(&path);
                (path, image)
            }
            Src::Bitmap(image) => ("bitmap".into(), Ok(Some(image.clone()))),
            Src::Fn((f, data, user)) => {
                // SAFETY: the caller's: live as long as the view; the handle
                // it returns lent.
                let image = unsafe { handle::<ImageData>(f(*data, *user) as usize as u64) };
                let key = match &image {
                    Some(image) => format!("bitmap:{}", image.id()).into(),
                    None => "".into(),
                };
                (key, Ok(image))
            }
            Src::None => ("".into(), Ok(None)),
        }
    }
}

/// A picture's events, each told once a `src`, after the frame.
struct Told {
    on_load: Option<Called<SizeFn>>,
    on_error: Option<Called<crate::native::SubmitFn>>,
    last: RefCell<Option<(Rc<str>, bool)>>,
    tasks: RefCell<Option<zgx::compose::Tasks>>,
}
impl Told {
    fn first(&self, src: &Rc<str>, loaded: bool) -> bool {
        let mut last = self.last.borrow_mut();
        if last
            .as_ref()
            .is_some_and(|(at, was)| at == src && *was == loaded)
        {
            return false;
        }
        *last = Some((src.clone(), loaded));
        true
    }
    fn later(&self, call: impl FnOnce() + 'static) {
        match self.tasks.borrow().as_ref() {
            Some(tasks) => tasks.spawn(async move { call() }),
            None => call(),
        }
    }
    fn loaded(&self, src: &Rc<str>, image: &ImageData) {
        let Some((f, data, user)) = self.on_load else {
            return;
        };
        if !self.first(src, true) {
            return;
        }
        let (w, h) = (image.width() as f32, image.height() as f32);
        // SAFETY: the caller's: live as long as the view.
        self.later(move || unsafe { f(data, user, w, h) });
    }
    #[cold]
    fn failed(&self, src: &Rc<str>, why: String) {
        if !self.first(src, false) {
            return;
        }
        match self.on_error {
            Some((f, data, user)) => {
                // SAFETY: the caller's: live as long as the view.
                self.later(move || unsafe { f(data, user, why.as_ptr(), why.len()) })
            }
            None => eprintln!("zgx: {why}"),
        }
    }
}

/// # Safety
/// As [`crate::native::build`]'s.
unsafe fn image_of(own: &[RawProp]) -> View {
    let label = label_of(own);
    let mut src = Src::None;
    let (mut fallback, mut on_load, mut on_error) = (None, None, None);
    let (mut dither, mut characters, mut transform) = (None, None, None);
    let mut playing = None;
    for p in own {
        match p.prop {
            // SAFETY: the caller's.
            extra::PLAYING if p.tag == tag::STATE_BOOL => {
                playing = Some(unsafe { held::<bool>(p.a) })
            }
            extra::SRC => {
                src = match p.tag {
                    // SAFETY (each): the caller's.
                    tag::STR => Src::Path(unsafe { str_of(p) }.into()),
                    tag::STATE_STR => Src::State(unsafe { held(p.a) }),
                    tag::FN => fn_of::<BitmapFn>(p).map_or(Src::None, Src::Fn),
                    _ => unsafe { handle::<ImageData>(p.a) }.map_or(Src::None, Src::Bitmap),
                }
            }
            extra::FALLBACK => fallback = fn_of::<RowFn>(p),
            extra::ON_LOAD => on_load = fn_of::<SizeFn>(p),
            extra::ON_ERROR => on_error = fn_of::<crate::native::SubmitFn>(p),
            extra::DITHER => dither = number(p).filter(|n| *n > 0.),
            extra::CHARACTERS => characters = number(p).filter(|n| *n > 0.),
            extra::TRANSFORM => transform = Some(affine(p)),
            _ => {}
        }
    }
    // A picture playing as a state says: its frames are known as it's made.
    if let Some(playing) = playing
        && let (_, Ok(Some(image))) = match &src {
            Src::Bitmap(_) | Src::Path(_) => src.now(),
            _ => ("".into(), Ok(None)),
        }
        && let Some(animation) = image.animation()
    {
        let view = zgx::compose::animated_image_controlled(label, animation.clone(), playing);
        return match transform {
            Some(transform) => view.with_transformation(transform),
            None => view,
        };
    }
    let told = Rc::new(Told {
        on_load,
        on_error,
        last: RefCell::default(),
        tasks: RefCell::default(),
    });
    let picture = {
        let (src, told) = (src.clone(), told.clone());
        move || {
            let (src, told, label) = (src.clone(), told.clone(), label.clone());
            let mut view = image_signal(label, move || {
                let (key, now) = src.now();
                let image = match now {
                    Ok(Some(image)) => {
                        told.loaded(&key, &image);
                        image
                    }
                    Ok(None) => placeholder(),
                    Err(why) => {
                        told.failed(&key, why);
                        placeholder()
                    }
                };
                match (dither, characters) {
                    (_, Some(pixel)) => Arc::new(image.characters(pixel)),
                    (Some(dot), None) => Arc::new(image.dithered(dot)),
                    (None, None) => image,
                }
            });
            if let Some(transform) = transform {
                view = view.with_transformation(transform);
            }
            view
        }
    };
    // Told after the frame that read it, on the interface's tasks.
    let made = move |cx: &mut zgx::compose::Context| {
        *told.tasks.borrow_mut() = Some(cx.tasks());
        match fallback {
            None => picture(),
            Some(fallback) => {
                let (src, told) = (src.clone(), told.clone());
                // Why it can't be shown is told here: its picture isn't made.
                let shown = move || match src.now() {
                    (_, Ok(Some(_))) => true,
                    (key, Err(why)) => {
                        told.failed(&key, why);
                        false
                    }
                    (_, Ok(None)) => false,
                };
                let picture = Some(picture.clone());
                switch(shown, move |shows, _| match shows {
                    true => picture.as_ref().map_or_else(zgx::compose::div, |p| p()),
                    // SAFETY: the caller's: a whole tree written, or none.
                    false => unsafe { row_view(fallback, 0) },
                })
            }
        }
    };
    component(made)
}

/// The view a row function makes.
///
/// # Safety
/// The caller's: `f` writes a whole tree, or none.
unsafe fn row_view((f, data, user): Called<RowFn>, index: u64) -> View {
    let mut out = RawTree::EMPTY;
    // SAFETY: the caller's.
    unsafe {
        f(data, user, index, &mut out);
        build_row(&out)
    }
}

fn affine(p: &RawProp) -> zgx::affine::Affine {
    let ((a, b), (c, d), (tx, ty)) = (pair(p.a), pair(p.b), pair(p.c));
    zgx::affine::Affine { a, b, c, d, tx, ty }
}

/// # Safety
/// As [`crate::native::build`]'s.
unsafe fn svg_of(own: &[RawProp]) -> View {
    #[derive(Clone)]
    enum Of {
        Path(String),
        State(Signal<String>),
    }
    let label = label_of(own);
    let (mut of, mut tint, mut transform) = (None, None, None);
    // Markup or a file, as written: read where it is (`fixed`).
    let (mut code, mut path) = (None, None);
    for p in own {
        match (p.prop, p.tag) {
            // SAFETY (each): the caller's.
            (extra::SRC, tag::STR) => (path, code, of) = (Some(unsafe { str_of(p) }), None, None),
            (extra::SRC, tag::STATE_STR) => {
                (path, code, of) = (None, None, Some(Of::State(unsafe { held(p.a) })))
            }
            (extra::CODE, tag::STR) => (code, path, of) = (Some(unsafe { str_of(p) }), None, None),
            (extra::TINT, _) => tint = Some(unsafe { Tint::of(p) }),
            (extra::TRANSFORM, _) => transform = Some(affine(p)),
            _ => {}
        }
    }
    // A picture that can't change (its markup or file, uncoloured or in a
    // colour of its own): drawn as Rust's `svg` draws one, with nothing to
    // follow (a theme's colour, a state) and its markup read once while
    // something holds it, found by the markup itself.
    if code.is_some() || path.is_some() {
        enum Fixed {
            AsIs,
            Current,
            In(Color),
        }
        let fixed = match &tint {
            None => Some(Fixed::AsIs),
            Some(Tint::Given(p)) if p.tag == tag::BOOL && on(p) => Some(Fixed::Current),
            Some(Tint::Given(p)) if p.tag == tag::BOOL => Some(Fixed::AsIs),
            Some(Tint::Given(p)) if p.tag == tag::COLOR => Some(Fixed::In(color_of(p))),
            Some(_) => None,
        };
        if let Some(fixed) = fixed {
            let data = match (code, path) {
                (Some(code), _) => load_svg_code(code),
                (_, Some(path)) => load_svg(path),
                _ => unreachable!(),
            }
            .unwrap_or_else(|why| {
                if path.is_none_or(|p| !p.is_empty()) {
                    eprintln!("zgx: {why}");
                }
                no_svg()
            });
            let data = match fixed {
                Fixed::AsIs => data,
                // `"currentColor"`: the text's colour, as CSS's.
                Fixed::Current => Arc::new(data.current_color()),
                Fixed::In(color) => Arc::new(data.tinted(color)),
            };
            let view = svg(label, data);
            return match transform {
                Some(transform) => view.with_transformation(transform),
                None => view,
            };
        }
        of = Some(Of::Path(match (code, path) {
            (Some(code), _) => format!("code:{code}"),
            (_, Some(path)) => path.to_owned(),
            _ => unreachable!(),
        }));
    }
    let shown = move |src: &str| {
        load_svg(src).unwrap_or_else(|why| {
            if !src.is_empty() {
                eprintln!("zgx: {why}");
            }
            no_svg()
        })
    };
    component(move |cx| {
        let (theme, of, tint) = (cx.theme(), of.clone(), tint.clone());
        let mut view = svg_signal(label.clone(), move || {
            let data = match &of {
                Some(Of::Path(src)) => shown(src),
                Some(Of::State(state)) => state.with(|src| shown(src)),
                None => no_svg(),
            };
            match &tint {
                // `"currentColor"`: the text's colour, as CSS's.
                Some(Tint::Given(p)) if p.tag == tag::BOOL => match on(p) {
                    true => Arc::new(data.current_color()),
                    false => data,
                },
                Some(tint) => match tint.color(&theme) {
                    Some(color) => Arc::new(data.tinted(color)),
                    None => data,
                },
                None => data,
            }
        });
        if let Some(transform) = transform {
            view = view.with_transformation(transform);
        }
        view
    })
}

/// A canvas's items drawn last pass, by key.
#[derive(Default)]
struct Kept {
    size: (f32, f32),
    items: HashMap<u64, Canvas>,
}

/// # Safety
/// As [`crate::native::build`]'s.
unsafe fn canvas_of(own: &[RawProp]) -> View {
    let label = label_of(own);
    let (mut draw, mut view_fn, mut grid) = (None, None, None);
    let (mut count, mut count_state, mut keys, mut draw_item) = (0usize, None, None, None);
    for p in own {
        match p.prop {
            extra::DRAW => draw = fn_of::<DrawFn>(p),
            extra::VIEW => view_fn = fn_of::<ViewFn>(p),
            extra::GRID => grid = Some(*p),
            extra::ITEM_COUNT => match p.tag {
                tag::NUM => count = f64::from_bits(p.a).max(0.) as usize,
                // SAFETY: the caller's.
                tag::STATE_INT => count_state = Some(unsafe { held::<i64>(p.a) }),
                _ => {}
            },
            extra::ITEM_KEYS => keys = fn_of::<crate::native::KeysFn>(p),
            extra::DRAW_ITEM => draw_item = fn_of::<ItemDrawFn>(p),
            _ => {}
        }
    }
    component(move |cx| {
        let (theme, runtime) = (cx.theme(), cx.runtime());
        let drawn_theme = theme.clone();
        let mut kept = Kept::default();
        let count_state = count_state.clone();
        let mut view = canvas(move |(w, h)| {
            let mut drawing = Drawing::new(Some(drawn_theme.clone()));
            if let Some((f, data, user)) = draw {
                // SAFETY: the caller's: live as long as the view.
                unsafe { f(data, user, (&raw mut drawing).cast(), w, h) };
            }
            let Some((item, data, user)) = draw_item else {
                return drawing.canvas;
            };
            let n = match &count_state {
                Some(state) => state.get().max(0) as usize,
                None => count,
            };
            let mut ids = vec![0u64; n];
            match keys {
                // SAFETY: the caller's; `n` keys' room.
                Some((keys, kd, ku)) => unsafe { keys(kd, ku, n as u64, ids.as_mut_ptr()) },
                None => ids
                    .iter_mut()
                    .enumerate()
                    .for_each(|(i, id)| *id = i as u64),
            }
            if kept.size != (w, h) {
                kept.size = (w, h);
                kept.items.clear();
            }
            let mut last = std::mem::take(&mut kept.items);
            for (index, key) in ids.into_iter().enumerate() {
                let commands = match last.remove(&key) {
                    Some(commands) => commands,
                    None => {
                        let mut one = Drawing::new(Some(drawn_theme.clone()));
                        let at = (&raw mut one).cast();
                        // SAFETY: the caller's: an item's drawing reads no
                        // state (kept until its key changes).
                        runtime
                            .untracked(|| unsafe { item(data, user, at, key, index as u64, w, h) });
                        one.canvas
                    }
                };
                drawing.canvas.extend(&commands);
                kept.items.insert(key, commands);
            }
            drawing.canvas
        });
        if let Some((f, data, user)) = view_fn {
            view = view.canvas_view(move || {
                let mut out = [0f32, 0., 1.];
                // SAFETY: the caller's: three `f32`s' room.
                unsafe { f(data, user, out.as_mut_ptr()) };
                zgx::scene::CanvasView {
                    x: out[0],
                    y: out[1],
                    scale: out[2],
                }
            });
        }
        if let Some(p) = grid {
            let ((step, min_step), (mark, lines)) = (pair(p.a), pair(p.b));
            let mark = match lines != 0. {
                true => zgx::scene::GridMark::Lines(mark),
                false => zgx::scene::GridMark::Dot(mark),
            };
            view = view.grid_fill(move || {
                let at = match view_fn {
                    Some((f, data, user)) => {
                        let mut out = [0f32, 0., 1.];
                        // SAFETY: as above.
                        unsafe { f(data, user, out.as_mut_ptr()) };
                        out
                    }
                    None => [0., 0., 1.],
                };
                Some(zgx::scene::GridFill {
                    step: if step > 0. { step } else { 16. },
                    x: at[0],
                    y: at[1],
                    scale: at[2],
                    min_step,
                    mark,
                    color: themed(&p, Some(&*theme))?,
                })
            });
        }
        if !label.is_empty() {
            view = view.accessible_label(label.clone());
        }
        view
    })
}

/// # Safety
/// As [`crate::native::build`]'s.
unsafe fn glass_of(own: &[RawProp]) -> View {
    use zgx::glass::{GlassStyle, GlassVariant, glass};
    let (mut clear, mut clear_state, mut tint) = (false, None, None);
    let (mut radius, mut radius_state, mut corners) = (None, None, None);
    let mut corners_fn = None;
    for p in own {
        match (p.prop, p.tag) {
            (extra::CLEAR, tag::BOOL) => clear = on(p),
            // SAFETY (each): the caller's.
            (extra::CLEAR, tag::STATE_BOOL) => clear_state = Some(unsafe { held::<bool>(p.a) }),
            (extra::TINT, _) => tint = Some(unsafe { Tint::of(p) }),
            (extra::CORNERS, tag::FN) if p.a != 0 => {
                // SAFETY: a function of this type, the caller's.
                let f = unsafe { std::mem::transmute::<usize, StyleFn>(p.a as usize) };
                corners_fn = Some(called(f, p));
            }
            (extra::RADIUS, tag::NUM) => radius = number(p),
            (extra::RADIUS, tag::STATE_F32) => radius_state = Some(unsafe { held::<f32>(p.a) }),
            (extra::CORNERS, _) => {
                let ((tl, tr), (br, bl)) = (pair(p.a), pair(p.b));
                corners = Some(Corners {
                    top_left: tl,
                    top_right: tr,
                    bottom_right: br,
                    bottom_left: bl,
                });
            }
            _ => {}
        }
    }
    component(move |cx| {
        let theme = cx.theme();
        let (clear_state, radius_state, tint) =
            (clear_state.clone(), radius_state.clone(), tint.clone());
        glass(move || {
            let mut style = GlassStyle::default();
            if clear_state.as_ref().map_or(clear, Signal::get) {
                style.variant = GlassVariant::Clear;
            }
            style.tint = tint.as_ref().and_then(|t| t.color(&theme));
            if let Some(r) = radius_state.as_ref().map(Signal::get).or(radius) {
                style.radius = r;
            }
            style.corners = match corners_fn {
                // SAFETY: the caller's: live as long as the view.
                Some(f) => unsafe { corners_given(f) },
                None => corners,
            };
            style
        })
    })
}

/// A glass's corners as its function gives them now (a `CORNERS` prop's
/// `a` and `b`), or none.
///
/// # Safety
/// The caller's: the function lives as long as the view.
#[cold]
#[inline(never)]
unsafe fn corners_given((f, data, user): Called<StyleFn>) -> Option<Corners> {
    let mut out = RawProp {
        prop: u16::MAX,
        tag: 0,
        slot: 0,
        word: 0,
        a: 0,
        b: 0,
        c: 0,
    };
    // SAFETY: the caller's.
    unsafe { f(data, user, &mut out) };
    (out.prop == extra::CORNERS).then(|| {
        let ((tl, tr), (br, bl)) = (pair(out.a), pair(out.b));
        Corners {
            top_left: tl,
            top_right: tr,
            bottom_right: br,
            bottom_left: bl,
        }
    })
}

/// A shader's sixteen parameters from its rows' properties, and the rows
/// a theme's colour fills.
fn params_of(
    own: &[RawProp],
    prop: u16,
) -> Option<([[f32; 4]; 4], zgx::shader_drive::ShaderTokens)> {
    let mut params = [[0f32; 4]; 4];
    let mut tokens = [None; 4];
    let mut any = false;
    for p in own.iter().filter(|p| p.prop == prop) {
        let Some(row) = params.get_mut(p.word as usize) else {
            continue;
        };
        any = true;
        if p.tag == tag::TOKEN {
            tokens[p.word as usize] = token(p.c as u32);
            continue;
        }
        let ((x, y), (z, w)) = (pair(p.a), pair(p.b));
        *row = [x, y, z, w];
    }
    any.then_some((params, tokens))
}

/// `view` given this area's properties among its node's (`own`): those any
/// element takes (a shader, a mask, `hollow`, `pixel_snap`, an effect).
///
/// # Safety
/// As [`crate::native::build`]'s.
pub(super) unsafe fn apply(view: View, own: &[RawProp]) -> View {
    // SAFETY: the caller's.
    let view = unsafe { shaded(view, own) };
    // An effect wraps the view, already styled, as `FxExt::fx` does.
    let Some(p) = own.iter().find(|p| p.prop == extra::FX) else {
        return view;
    };
    if FX_HOOK.get().is_none() && p.tag == tag::FN && p.a != 0 {
        // SAFETY: the caller's.
        unsafe { first_effect(p) };
    }
    match FX_HOOK.get() {
        // SAFETY: the caller's.
        Some((hook, _)) => unsafe { hook(view, p) },
        None => view,
    }
}

/// An app's first effect a function's (`p`, an [`FxFn`]): the function
/// run once, which makes it (zgx-c's `zgx_fx_new`, which sets the hook
/// that reads `FX`), and what it made let go of. The hook then runs it
/// again where what it reads is followed. Without this, nothing read the
/// function until another effect had been made: the element drew none.
///
/// # Safety
/// As [`apply`]'s: `p.a` an [`FxFn`], `p.b` and `p.c` its data.
#[cold]
#[inline(never)]
unsafe fn first_effect(p: &RawProp) {
    // SAFETY: the caller's.
    let f: FxFn = unsafe { std::mem::transmute::<usize, FxFn>(p.a as usize) };
    // SAFETY: the caller's; a handle it gives is ours to let go of.
    let made = unsafe { f(p.b as usize as *mut c_void, p.c as usize as *mut c_void) };
    if let (false, Some((_, release))) = (made.is_null(), FX_HOOK.get()) {
        // SAFETY: from the function, its count given.
        unsafe { release(made) };
    }
}

/// [`apply`] but the effect.
///
/// # Safety
/// As [`crate::native::build`]'s.
unsafe fn shaded(mut view: View, own: &[RawProp]) -> View {
    let (mut fill, mut layer, mut mask, mut sweep) = (None, None, None, None);
    let (mut shader_clock, mut layer_clock, mut layer_on, mut layer_on_state) =
        (false, false, true, None);
    let (mut bleed, mut reach, mut params_fn) = (0., 0., None);
    for p in own {
        match p.prop {
            // SAFETY (each): the caller's.
            extra::BG_SHADER => fill = unsafe { handle::<FillShader>(p.a) },
            extra::LAYER_SHADER => layer = unsafe { handle::<FillShader>(p.a) },
            extra::MASK => mask = Some(*p),
            extra::MASK_SWEEP => sweep = Some(*p),
            extra::SHADER_CLOCK => shader_clock = on(p),
            extra::LAYER_CLOCK => layer_clock = on(p),
            extra::LAYER_ON => match p.tag {
                tag::STATE_BOOL => layer_on_state = Some(unsafe { held::<bool>(p.a) }),
                _ => layer_on = on(p),
            },
            extra::LAYER_BLEED => bleed = number(p).unwrap_or(0.),
            extra::LAYER_REACH => reach = number(p).unwrap_or(0.),
            extra::LAYER_PARAMS_FN => params_fn = fn_of::<ParamsFn>(p),
            extra::HOLLOW if on(p) => view = view.hollow(),
            extra::PIXEL_SNAP if on(p) => view = view.pixel_snap(),
            _ => {}
        }
    }
    if let Some(p) = mask
        // SAFETY: the caller's.
        && let Some(image) = unsafe { handle::<ImageData>(p.a) }
    {
        let ((w, h), (x, y)) = (pair(p.b), pair(p.c));
        let size = match w > 0. && h > 0. {
            true => (w, h),
            false => (image.width() as f32, image.height() as f32),
        };
        view = view.mask(image, size).mask_offset(x, y);
        if let Some(s) = sweep {
            let by = pair(s.a);
            let period = std::time::Duration::from_secs_f64(f64::from_bits(s.b).max(1.) / 1000.);
            let rate = match f64::from_bits(s.c) {
                r if r > 0. => r,
                _ => 60.,
            };
            // Swept on the window's frame clock: still where there is none
            // (a headless interface).
            view = component(move |cx| {
                let view = std::mem::replace(&mut view, zgx::compose::div());
                let Some(frames) = cx.try_service::<zgx::frame::FrameClock>() else {
                    return view;
                };
                let (tasks, frames) = (cx.tasks(), (*frames).clone());
                view.on_mount(move |mounted| {
                    tasks.spawn(mounted.sweep_mask(frames, by, period, rate));
                })
            });
        }
    }
    let fill_params = params_of(own, extra::SHADER_PARAM);
    let layer_params = params_of(own, extra::LAYER_PARAM);
    let driven = shader_clock || layer_clock || params_fn.is_some() || layer_on_state.is_some();
    if !driven {
        if let Some(shader) = fill {
            view = view.bg_shader(shader);
            if let Some((params, tokens)) = fill_params {
                view = view.shader_uniforms(ShaderUniforms { time: 0., params });
                for (slot, token) in tokens.iter().enumerate() {
                    if let Some(token) = token {
                        view = view.token(zgx::theme::Field::ShaderParam(slot as u8), *token);
                    }
                }
            }
        } else if let Some((params, _)) = fill_params {
            // An image's `characters` reveal reads these.
            view = view.shader_uniforms(ShaderUniforms { time: 0., params });
        }
        if let Some(shader) = layer.filter(|_| layer_on) {
            let params = layer_params.map(|(p, _)| p).unwrap_or_default();
            view = view
                .layer_shader(shader)
                .layer_bleed(bleed)
                .layer_reach(reach)
                .layer_uniforms(ShaderUniforms { time: 0., params });
        }
        return view;
    }
    // Kept up by the engine: its time stepped, its parameters and whether
    // it shows read again as what they read changes.
    let is_fill = layer.is_none();
    let Some(shader) = layer.or(fill) else {
        return view;
    };
    let (literal, tokens) = match is_fill {
        true => fill_params.unwrap_or_default(),
        false => layer_params.unwrap_or_default(),
    };
    let clock = if is_fill { shader_clock } else { layer_clock };
    let mut last = literal;
    let make = move || {
        if let Some((f, data, user)) = params_fn {
            let mut out = [0f32; 16];
            // SAFETY: the caller's: sixteen `f32`s' room.
            unsafe { f(data, user, out.as_mut_ptr()) };
            for (row, at) in last.iter_mut().zip(out.as_chunks::<4>().0) {
                *row = *at;
            }
        }
        let shows = layer_on_state.as_ref().map_or(layer_on, Signal::get);
        zgx::shader_drive::ShaderDrive {
            shader: shows.then(|| shader.clone()),
            fill: is_fill,
            params: last,
            bleed,
            reach,
            frost: 0.,
            running: clock,
        }
    };
    component(move |cx| {
        zgx::shader_drive::attach_themed(
            cx,
            std::mem::replace(&mut view, zgx::compose::div()),
            tokens,
            make.clone(),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::load_svg_code;
    use std::sync::Arc;

    /// A list's thousand icons of one markup read it once: each finds the
    /// picture the first made, by the markup itself, while one holds it.
    #[test]
    fn one_markup_is_read_once_while_held() {
        let code = r#"<svg viewBox="0 0 4 4"><rect width="4" height="4"/></svg>"#;
        let first = load_svg_code(code).unwrap();
        for _ in 0..1000 {
            assert!(Arc::ptr_eq(&first, &load_svg_code(code).unwrap()));
        }
        let other = load_svg_code(r#"<svg viewBox="0 0 4 4"><circle r="2"/></svg>"#).unwrap();
        assert!(!Arc::ptr_eq(&first, &other));
        let weak = Arc::downgrade(&first);
        drop(first);
        assert!(weak.upgrade().is_none(), "the cache holds nothing itself");
    }
}
