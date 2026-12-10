//! Optional detailed paint styles; ordinary quads keep their existing fast path.
use crate::{
    canvas::{Brush, GradientStop},
    scene::{BoxShadow, Insets},
};
use std::sync::Arc;
/// A radius for each corner of a box, in logical points.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Corners {
    /// The top-left corner's.
    pub top_left: f32,
    /// The top-right corner's.
    pub top_right: f32,
    /// The bottom-right corner's.
    pub bottom_right: f32,
    /// The bottom-left corner's.
    pub bottom_left: f32,
}
impl Corners {
    /// The same `radius` at every corner.
    pub fn all(radius: f32) -> Self {
        Self {
            top_left: radius,
            top_right: radius,
            bottom_right: radius,
            bottom_left: radius,
        }
    }
}
/// The shape of a box's rounded corners.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CornerCurve {
    /// A quarter circle of the radius.
    #[default]
    Circular,
    /// As `CALayer`'s `cornerCurve = continuous`, the corners of iOS: the
    /// curve eases out of the sides, starting 1.53 radii along them, and
    /// becomes the circular one as the box gets too small for that, each way
    /// on its own.
    ///
    /// Not for apps yet: on macOS and iOS a window that has drawn a
    /// continuous box leaves direct Metal for the wgpu path, for good, until
    /// direct Metal draws the curve. Direct3D 11 draws it circular.
    Continuous,
}
/// How a border is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum BorderStyle {
    /// One unbroken line.
    #[default]
    Solid,
    /// Dashes `length` long with `gap` between them. A `length` of 0 draws
    /// dots (CSS's `dotted`, `BorderStyle::DOTTED`): round, as wide as the
    /// line, `gap` apart (0: as far apart as they are wide), spaced evenly
    /// round the box.
    Dashed {
        /// Each dash's length, in logical points (above 0; 0, a dot).
        length: f32,
        /// The room between dashes, in logical points (above 0; for dots,
        /// 0 or more).
        gap: f32,
    },
}
impl BorderStyle {
    /// Round dots as wide as the line, as far apart as they are wide, evenly
    /// round the box (CSS's `dotted`): `Dashed` of length 0.
    pub const DOTTED: Self = Self::Dashed {
        length: 0.,
        gap: 0.,
    };
}
/// What fills a box, in place of or over its `fill` colour.
#[derive(Clone, Debug, PartialEq)]
pub enum Background {
    /// A brush: one colour, a gradient or stripes.
    Brush(Brush),
    /// Angle in clockwise radians; endpoints span the allocated box.
    Linear {
        /// The direction, in radians clockwise from left to right.
        angle: f32,
        /// The colours along it, in offset order.
        stops: Arc<[GradientStop]>,
    },
    /// An image filling the box as `fit` places it (centred; CSS
    /// `background-size` cover/contain, `object-fit` alike), over the
    /// box's `fill` colour, cut to its rounded corners, under its border
    /// and children.
    Image {
        /// The decoded image.
        image: Arc<crate::image::ImageData>,
        /// How it is fitted to the box.
        fit: crate::style::ObjectFit,
    },
    /// A fragment shader filling the box (see `FillShader`), over its
    /// `fill` colour where it returns transparency, cut to its rounded
    /// corners, under its border and children. Its uniforms are the node's
    /// (`Scene::set_shader_uniforms`).
    Shader(Arc<FillShader>),
}
/// A fill written as a WGSL function the GPU runs for every pixel of a box:
///
/// ```wgsl
/// fn fill(input: FillInput) -> vec4<f32>
/// ```
///
/// returning a straight-alpha colour. `FillInput` holds `p` (the pixel's
/// logical position from the box's top-left), `size` (the box's logical
/// size), `time` (seconds, as the node's uniforms set it), `scale` (device
/// pixels per logical pixel) and `params` (`array<vec4<f32>, 4>`: the
/// node's sixteen user floats, colours or anything else). Its helper
/// functions and constants may sit alongside; names starting `zgx_` are
/// reserved. A shader that fails to compile fills with the box's colour.
#[derive(Debug)]
pub struct FillShader {
    id: u64,
    source: Arc<str>,
    fps: Option<f32>,
    /// Whether its source calls `zgx_backdrop` (a layer shader's read of
    /// what lies behind it: `Scene::set_layer_shader`).
    reads_backdrop: bool,
    /// Whether what it draws depends on where things are in the window
    /// (`FillShader::reads_window`).
    reads_window: bool,
    /// Whether its inputs change as frames draw (`FillShader::runs_each_frame`).
    runs_each_frame: bool,
    /// What a layer shader reads besides its layer (`FillShader::with_inputs`).
    inputs: Option<Box<ShaderInputs>>,
}
/// How large a pass's texture is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PassSize {
    /// This many pixels, whatever the box's size (a simulation's grid).
    Pixels(u32, u32),
    /// This fraction of its box's device pixels: drawn again from nothing
    /// when that changes.
    OfBox(f32),
}
/// What a pass's texture holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PassFormat {
    /// Eight bits a channel, 0 to 1.
    #[default]
    Rgba8,
    /// Sixteen-bit floats a channel: past 1 and below 0, filterable.
    Rgba16Float,
}
/// One step of a layer shader's chain: a WGSL `run(input: PassInput)`,
/// drawing a texture the passes after it and the shader sample by its name.
#[derive(Clone, Debug)]
pub struct ShaderPass {
    /// Its name: `zgx_<name>(uv)` samples it, `zgx_<name>_texel(xy)` reads a
    /// texel and `zgx_<name>_size()` is its size. An identifier.
    pub name: String,
    /// Its WGSL.
    pub source: String,
    /// How large its texture is.
    pub size: PassSize,
    /// What its texture holds.
    pub format: PassFormat,
    /// Its own last result stays readable (under its name) as it draws the
    /// next: state from frame to frame. Costs a second texture.
    pub feedback: bool,
    /// Times it runs a frame (`PassInput::step` counts them): a solver's
    /// iterations.
    pub steps: u32,
    /// It draws once (again if its size changes), then only its texture is
    /// read: what doesn't move.
    pub once: bool,
}
/// What a layer shader reads besides its layer: see `FillShader::with_inputs`.
#[derive(Clone, Debug, Default)]
pub struct ShaderInputs {
    /// Passes, in the order they draw each frame.
    pub passes: Vec<ShaderPass>,
    /// Pictures to sample by name, as passes are.
    pub images: Vec<(String, Arc<crate::image::ImageData>)>,
    /// GPU views (`GpuView::id`) to sample by name, as passes are: each
    /// drawn into a texture of its box's size before each frame by its
    /// painter, with the renderer's device and an encoder of its own, so a
    /// Rust effect can run anything its device has (a compute pass). The
    /// caller keeps its `GpuView`.
    pub views: Vec<(String, u64)>,
    /// A tag: the rounded boxes of the nodes carrying it
    /// (`Styled::geometry_tag`), as data for the passes and the shader.
    pub geometry: Option<u64>,
}
/// The tag `name` is, for `ShaderInputs::geometry` and `Styled::geometry_tag`.
pub fn geometry_tag(name: &str) -> u64 {
    // FNV-1a: stable, and no table to keep.
    name.bytes().fold(0xcbf29ce484222325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
    })
}
impl FillShader {
    /// `source`, its time advancing at most `fps` times a second (a dither
    /// drifting at 30 fps redraws at 30 fps): `None` for every frame.
    pub fn new(source: impl Into<Arc<str>>, fps: Option<f32>) -> Arc<Self> {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let source: Arc<str> = source.into();
        Arc::new(Self {
            id: NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            reads_backdrop: source.contains("zgx_backdrop"),
            reads_window: names_window(&source),
            runs_each_frame: false,
            source,
            fps: fps.filter(|fps| fps.is_finite() && *fps > 0.),
            inputs: None,
        })
    }
    /// A layer shader that also samples `inputs`: passes the renderer runs
    /// before each frame showing it, pictures, and tagged nodes' boxes. One
    /// such shader is one running effect, with one set of textures: made
    /// when it first draws, freed with it, and nothing for a shader without.
    /// The nodes showing it share them, so give each effect its own.
    pub fn with_inputs(
        source: impl Into<Arc<str>>,
        fps: Option<f32>,
        inputs: ShaderInputs,
    ) -> Arc<Self> {
        let mut shader = Self::new(source, fps);
        let made = Arc::get_mut(&mut shader).expect("just made");
        made.reads_window |= inputs.geometry.is_some()
            || inputs.passes.iter().any(|pass| names_window(&pass.source));
        made.runs_each_frame =
            !inputs.views.is_empty() || inputs.passes.iter().any(|pass| !pass.once);
        made.inputs = Some(Box::new(inputs));
        shader
    }
    /// What it reads besides its layer (`with_inputs`).
    pub fn inputs(&self) -> Option<&ShaderInputs> {
        self.inputs.as_deref()
    }
    /// Stable for this shader's lifetime: renderers cache its pipeline by it.
    pub fn id(&self) -> u64 {
        self.id
    }
    /// Its WGSL source.
    pub fn source(&self) -> &str {
        &self.source
    }
    /// The most times a second its time advances; `None`, every frame.
    pub fn fps(&self) -> Option<f32> {
        self.fps
    }
    /// Whether, as a layer shader, it reads what lies behind it
    /// (`zgx_backdrop`): its source names it.
    pub fn reads_backdrop(&self) -> bool {
        self.reads_backdrop
    }
    /// Whether, as a layer shader, what it draws depends on where things are
    /// in the window, so that it doesn't move with its node: its source or a
    /// pass's names `zgx_window`, `zgx_rect` or a pass's `area`, or it reads
    /// tagged nodes' boxes.
    pub fn reads_window(&self) -> bool {
        self.reads_window
    }
    /// Whether what it samples changes with each frame rendered that shows
    /// its box, damaged or not: a pass that isn't `once`, or a GPU view.
    pub fn runs_each_frame(&self) -> bool {
        self.runs_each_frame
    }
}
/// Whether WGSL `source` names what places it in the window.
fn names_window(source: &str) -> bool {
    source.contains("zgx_window")
        || source.contains("zgx_rect")
        || source.contains("zgx_origin")
        || source.contains(".area")
}
impl PartialEq for FillShader {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}
static DECLARED_LAYERS: std::sync::Mutex<Vec<std::sync::Weak<FillShader>>> =
    std::sync::Mutex::new(Vec::new());
static LAYERS_DECLARED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// Have every renderer start compiling layer shader `shader` ahead of its
/// first draw: for what must show at once when it does (a one-shot), where it
/// holds no layer until then.
pub fn declare_layer_shader(shader: &Arc<FillShader>) {
    let mut declared = DECLARED_LAYERS.lock().unwrap_or_else(|p| p.into_inner());
    declared.retain(|shader| shader.strong_count() > 0);
    declared.push(Arc::downgrade(shader));
    LAYERS_DECLARED.fetch_add(1, std::sync::atomic::Ordering::Release);
}
/// How many layer shaders were declared (`declare_layer_shader`).
#[inline]
pub fn layer_shaders_declared() -> u64 {
    LAYERS_DECLARED.load(std::sync::atomic::Ordering::Acquire)
}
/// Those declared, if any were since `seen` (updated).
pub fn declared_layer_shaders(seen: &mut u64) -> Vec<Arc<FillShader>> {
    let count = layer_shaders_declared();
    if count == *seen {
        return Vec::new();
    }
    *seen = count;
    let declared = DECLARED_LAYERS.lock().unwrap_or_else(|p| p.into_inner());
    declared
        .iter()
        .filter_map(std::sync::Weak::upgrade)
        .collect()
}
/// A shader fill's per-node uniforms (`Scene::set_shader_uniforms`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShaderUniforms {
    /// Seconds.
    pub time: f32,
    /// Sixteen user values, as four vec4s.
    pub params: [[f32; 4]; 4],
}
/// One step of CSS's `filter` list (`Styled::filter`), its amount as CSS
/// writes it: `HueRotate` in degrees, the rest as fractions (`1.5` for
/// `150%`). Brightness, contrast and saturate take any amount from 0; the
/// rest stop at 1.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Filter {
    Brightness(f32),
    Contrast(f32),
    Grayscale(f32),
    Saturate(f32),
    Sepia(f32),
    HueRotate(f32),
    Invert(f32),
    Opacity(f32),
}
impl Filter {
    /// The step CSS's function `name` makes (`"hue-rotate"` or
    /// `"hue_rotate"`), or `None` for one it isn't.
    pub fn parse(name: &str, amount: f32) -> Option<Self> {
        Some(match name {
            "brightness" => Self::Brightness(amount),
            "contrast" => Self::Contrast(amount),
            "grayscale" => Self::Grayscale(amount),
            "saturate" => Self::Saturate(amount),
            "sepia" => Self::Sepia(amount),
            "hue_rotate" | "hue-rotate" => Self::HueRotate(amount),
            "invert" => Self::Invert(amount),
            "opacity" => Self::Opacity(amount),
            _ => return None,
        })
    }
    /// Its code in `color_filter_shader`'s uniforms and its amount, in the
    /// range CSS takes (negatives and NaN as 0), or `None` where it changes
    /// nothing.
    fn code(self) -> Option<(f32, f32)> {
        let (code, amount, none) = match self {
            Self::Brightness(a) => (1., a.max(0.), 1.),
            Self::Contrast(a) => (2., a.max(0.), 1.),
            Self::Grayscale(a) => (3., a.clamp(0., 1.).max(0.), 0.),
            Self::Saturate(a) => (4., a.max(0.), 1.),
            Self::Sepia(a) => (5., a.clamp(0., 1.).max(0.), 0.),
            Self::HueRotate(a) => (6., if a.is_finite() { a % 360. } else { 0. }, 0.),
            Self::Invert(a) => (7., a.clamp(0., 1.).max(0.), 0.),
            Self::Opacity(a) => (8., a.clamp(0., 1.).max(0.), 1.),
        };
        (amount != none).then_some((code, amount))
    }
}
/// How many steps `color_filter_shader` takes: its uniforms hold eight.
pub const FILTER_STEPS: usize = 8;
/// `color_filter_shader`'s uniforms for `steps`, after those `before` holds,
/// in order: steps changing nothing are left out, and those past
/// `FILTER_STEPS` dropped. `None` when no step is left.
#[doc(hidden)]
pub fn filter_uniforms(
    before: Option<&ShaderUniforms>,
    steps: impl IntoIterator<Item = Filter>,
) -> Option<ShaderUniforms> {
    let mut uniforms = before.copied().unwrap_or_default();
    let mut at = (0..FILTER_STEPS)
        .find(|&i| uniforms.params[i / 2][i % 2 * 2] == 0.)
        .unwrap_or(FILTER_STEPS);
    for (code, amount) in steps.into_iter().filter_map(Filter::code) {
        if at == FILTER_STEPS {
            break;
        }
        uniforms.params[at / 2][at % 2 * 2] = code;
        uniforms.params[at / 2][at % 2 * 2 + 1] = amount;
        at += 1;
    }
    (at > 0).then_some(uniforms)
}
/// What the shaders of CSS's colour filters share: `zgx_color_steps`, the
/// steps in their uniforms (`filter_uniforms`) in turn, in the straight
/// sRGB values CSS filters them in, clamped after each as Chrome's are.
const COLOR_STEPS: &str = "fn zgx_color_step(c: vec4<f32>, step: vec2<f32>) -> vec4<f32> {
    let a = step.y;
    var rgb = c.rgb;
    var alpha = c.a;
    switch u32(step.x) {
        case 1u: { rgb = rgb * a; }
        case 2u: { rgb = (rgb - 0.5) * a + 0.5; }
        case 3u: { rgb = mix(rgb, vec3(dot(rgb, vec3(0.2126, 0.7152, 0.0722))), a); }
        case 4u: { rgb = mix(vec3(dot(rgb, vec3(0.213, 0.715, 0.072))), rgb, a); }
        case 5u: {
            let s = vec3(
                dot(rgb, vec3(0.393, 0.769, 0.189)),
                dot(rgb, vec3(0.349, 0.686, 0.168)),
                dot(rgb, vec3(0.272, 0.534, 0.131)),
            );
            rgb = mix(rgb, s, a);
        }
        case 6u: {
            let t = radians(a);
            let k = cos(t);
            let s = sin(t);
            rgb = vec3(
                dot(rgb, vec3(0.213 + k * 0.787 - s * 0.213, 0.715 - k * 0.715 - s * 0.715, 0.072 - k * 0.072 + s * 0.928)),
                dot(rgb, vec3(0.213 - k * 0.213 + s * 0.143, 0.715 + k * 0.285 + s * 0.140, 0.072 - k * 0.072 - s * 0.283)),
                dot(rgb, vec3(0.213 - k * 0.213 - s * 0.787, 0.715 - k * 0.715 + s * 0.715, 0.072 + k * 0.928 + s * 0.072)),
            );
        }
        case 7u: { rgb = mix(rgb, 1.0 - rgb, a); }
        case 8u: { alpha = alpha * a; }
        default: {}
    }
    return vec4(clamp(rgb, vec3(0.0), vec3(1.0)), alpha);
}
// The colour `steps` (`filter_uniforms`) make of `c`, one after another.
fn zgx_color_steps(color: vec4<f32>, p: array<vec4<f32>, 4>) -> vec4<f32> {
    var c = color;
    // Unrolled, for the oldest compilers. A code of 0 ends the list.
    if p[0].x == 0.0 { return c; }
    c = zgx_color_step(c, p[0].xy);
    if p[0].z == 0.0 { return c; }
    c = zgx_color_step(c, p[0].zw);
    if p[1].x == 0.0 { return c; }
    c = zgx_color_step(c, p[1].xy);
    if p[1].z == 0.0 { return c; }
    c = zgx_color_step(c, p[1].zw);
    if p[2].x == 0.0 { return c; }
    c = zgx_color_step(c, p[2].xy);
    if p[2].z == 0.0 { return c; }
    c = zgx_color_step(c, p[2].zw);
    if p[3].x == 0.0 { return c; }
    c = zgx_color_step(c, p[3].xy);
    if p[3].z == 0.0 { return c; }
    return zgx_color_step(c, p[3].zw);
}
";
/// The layer shader CSS's colour filters share (`Styled::filter`, and
/// `hue_rotate`, `sepia` and `invert`): the layer's colours through
/// `COLOR_STEPS`. One for a thread: its pipeline is made once.
pub fn color_filter_shader() -> Arc<FillShader> {
    thread_local! {
        static SHADER: Arc<FillShader> = FillShader::new(
            format!("{COLOR_STEPS}fn layer(input: LayerInput) -> vec4<f32> {{
    return zgx_color_steps(input.color, input.params);
}}"),
            None,
        );
    }
    SHADER.with(Arc::clone)
}
/// The layer shader of CSS's `backdrop-filter` colour functions
/// (`Styled::backdrop_filter`): what lies behind the box, inside its
/// rounded corners, through `COLOR_STEPS`, under the box's own content.
/// Apart from `color_filter_shader`, so a filter on a view's own content
/// never reads what's behind it. One for a thread.
pub fn backdrop_filter_shader() -> Arc<FillShader> {
    thread_local! {
        static SHADER: Arc<FillShader> = FillShader::new(
            format!("{COLOR_STEPS}fn layer(input: LayerInput) -> vec4<f32> {{
    // Inside the box's rounded corners (top left, top right, bottom
    // right, bottom left), a device pixel's antialiasing at the curve.
    let half = input.size * 0.5;
    let q = input.p - half;
    let r = select(
        select(input.radii.w, input.radii.z, q.x > 0.0),
        select(input.radii.x, input.radii.y, q.x > 0.0),
        q.y < 0.0,
    );
    let d = abs(q) - half + vec2(r);
    let outside = length(max(d, vec2(0.0))) + min(max(d.x, d.y), 0.0) - r;
    let inside = clamp(0.5 - outside * input.scale, 0.0, 1.0);
    let behind = zgx_color_steps(zgx_backdrop(input.p), input.params);
    let under = behind.a * inside;
    let a = input.color.a + under * (1.0 - input.color.a);
    let rgb = input.color.rgb * input.color.a + behind.rgb * under * (1.0 - input.color.a);
    return vec4(rgb / max(a, 0.00001), a);
}}"),
            None,
        );
    }
    SHADER.with(Arc::clone)
}

/// Whether `shader` is one of zgx's colour filters' (`color_filter_shader`,
/// `backdrop_filter_shader`): what a view looks like, so frames wait for it
/// to compile, as they do for any of zgx's own.
#[doc(hidden)]
pub fn is_color_filter(shader: &FillShader) -> bool {
    let source = shader.source();
    source == color_filter_shader().source() || source == backdrop_filter_shader().source()
}

/// The fill shader `Styled::bg_radial` shares: `params[0]` its centre, as
/// fractions of the box, its size against CSS's default ellipse reaching the
/// farthest corner, and where its middle stop lies; `params[1..4]` its three
/// colours, mixed premultiplied as CSS's are. One for a thread: its pipeline
/// is made once.
pub fn radial_shader() -> Arc<FillShader> {
    thread_local! {
        static SHADER: Arc<FillShader> = FillShader::new(
            "fn fill(input: FillInput) -> vec4<f32> {
    let g = input.params[0];
    let centre = g.xy;
    let far = max(centre, vec2(1.0) - centre) * 1.41421356 * max(g.z, 0.0001);
    let t = clamp(length((input.p / input.size - centre) / far), 0.0, 1.0);
    let a = vec4(input.params[1].rgb * input.params[1].a, input.params[1].a);
    let b = vec4(input.params[2].rgb * input.params[2].a, input.params[2].a);
    let c = vec4(input.params[3].rgb * input.params[3].a, input.params[3].a);
    let m = select(
        mix(b, c, (t - g.w) / max(1.0 - g.w, 0.00001)),
        mix(a, b, t / max(g.w, 0.00001)),
        t < g.w,
    );
    return vec4(m.rgb / max(m.a, 0.00001), m.a);
}",
            None,
        );
    }
    SHADER.with(Arc::clone)
}
/// A radial gradient's stops: two or three, from the centre to the edge, as
/// an array of either length. More can't be written: they don't fit its
/// shader's uniforms (native gradients wait for 0.2).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RadialStops {
    first: crate::canvas::GradientStop,
    middle: Option<crate::canvas::GradientStop>,
    last: crate::canvas::GradientStop,
}
impl From<[crate::canvas::GradientStop; 2]> for RadialStops {
    fn from([first, last]: [crate::canvas::GradientStop; 2]) -> Self {
        Self {
            first,
            middle: None,
            last,
        }
    }
}
impl From<[crate::canvas::GradientStop; 3]> for RadialStops {
    fn from([first, middle, last]: [crate::canvas::GradientStop; 3]) -> Self {
        Self {
            first,
            middle: Some(middle),
            last,
        }
    }
}
impl RadialStops {
    /// Its stops, from the centre out.
    pub(crate) fn stops(&self) -> impl Iterator<Item = crate::canvas::GradientStop> {
        [Some(self.first), self.middle, Some(self.last)]
            .into_iter()
            .flatten()
    }
}
/// A linear or radial gradient over a node's box, at whatever size it is
/// laid out. As a mask (`Scene::set_mask_gradient`, CSS's `mask-image`
/// with a gradient) its alpha shows the subtree: where it's opaque the
/// subtree shows, where it's transparent it doesn't, its colours aside.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Gradient {
    /// Along `angle` (radians clockwise from left to right), its ends
    /// spanning the box, as `Background::Linear` (CSS's `linear-gradient`).
    Linear {
        /// The direction, in radians clockwise from left to right.
        angle: f32,
        /// The alphas along it, in offset order.
        stops: Arc<[crate::canvas::GradientStop]>,
    },
    /// An ellipse the box's shape about `center` (fractions of the box),
    /// `radius` 1 reaching its farthest corner, as `Styled::bg_radial`
    /// (CSS's `radial-gradient`): a vignette.
    Radial {
        /// Its middle, in fractions of the box.
        center: (f32, f32),
        /// How far it reaches: 1, the farthest corner.
        radius: f32,
        /// The alphas from the middle out.
        stops: RadialStops,
    },
}
impl Gradient {
    /// Its alpha over a `width` by `height` box, one texel a point (at most
    /// `MASK_TEXELS` a side, each then covering more), sampled at each
    /// texel's middle: a mask image (`ImageMask`) of the box.
    pub(crate) fn image(&self, width: f32, height: f32) -> Option<crate::image::ImageData> {
        self.raster(width, height, false)
    }
    /// Its colours over a `width` by `height` box, as `image` samples its
    /// alpha: what gradient text shows (`Scene::set_text_gradient`).
    pub(crate) fn colors(&self, width: f32, height: f32) -> Option<crate::image::ImageData> {
        self.raster(width, height, true)
    }
    fn raster(&self, width: f32, height: f32, colored: bool) -> Option<crate::image::ImageData> {
        if !(width.is_finite() && height.is_finite()) || width <= 0. || height <= 0. {
            return None;
        }
        let (columns, rows) = (
            (width.ceil() as u32).clamp(1, MASK_TEXELS),
            (height.ceil() as u32).clamp(1, MASK_TEXELS),
        );
        let stops: Vec<crate::canvas::GradientStop> = match self {
            Self::Linear { stops, .. } => stops.to_vec(),
            Self::Radial { stops, .. } => stops.stops().collect(),
        };
        // Its colour at `t`, or white of its alpha alone.
        let color = |t: f32| -> [u8; 4] {
            let t = if t.is_finite() { t.clamp(0., 1.) } else { 0. };
            let at = stops.iter().position(|stop| stop.offset >= t);
            let channels = |c: crate::scene::Color| [c.0, c.1, c.2, c.3].map(f32::from);
            let c = match at {
                None => stops.last().map_or([255.; 4], |stop| channels(stop.color)),
                Some(0) => channels(stops[0].color),
                Some(i) => {
                    let (before, after) = (stops[i - 1], stops[i]);
                    let span = after.offset - before.offset;
                    let f = if span > 0. {
                        (t - before.offset) / span
                    } else {
                        1.
                    };
                    let (b, a) = (channels(before.color), channels(after.color));
                    std::array::from_fn(|k| b[k] + (a[k] - b[k]) * f)
                }
            };
            let c = c.map(|v| v.round().clamp(0., 255.) as u8);
            if colored { c } else { [255, 255, 255, c[3]] }
        };
        let t: Box<dyn Fn(f32, f32) -> f32> = match *self {
            Self::Linear { angle, .. } => {
                let (sin, cos) = angle.sin_cos();
                let half = (width * cos.abs() + height * sin.abs()) * 0.5;
                Box::new(move |x, y| {
                    let along = (x - width * 0.5) * cos + (y - height * 0.5) * sin;
                    if half > 0. {
                        along / (2. * half) + 0.5
                    } else {
                        0.
                    }
                })
            }
            Self::Radial { center, radius, .. } => {
                // The farthest corner, in fractions of the box.
                let far = [(0., 0.), (1., 0.), (0., 1.), (1., 1.)]
                    .into_iter()
                    .map(|(x, y): (f32, f32)| (x - center.0).hypot(y - center.1))
                    .fold(0f32, f32::max);
                let reach = radius * far;
                Box::new(move |x, y| {
                    let d = (x / width - center.0).hypot(y / height - center.1);
                    if reach > 0. { d / reach } else { 1. }
                })
            }
        };
        let mut pixels = Vec::with_capacity((columns * rows * 4) as usize);
        for row in 0..rows {
            let y = (row as f32 + 0.5) * height / rows as f32;
            for column in 0..columns {
                let x = (column as f32 + 0.5) * width / columns as f32;
                pixels.extend(color(t(x, y)));
            }
        }
        crate::image::ImageData::new(columns, rows, pixels).ok()
    }
}
/// The most texels a gradient mask's image has a side (`Gradient::image`).
const MASK_TEXELS: u32 = 512;
/// `Styled::bg_radial`'s uniforms: `center` in fractions of the box, `radius`
/// 1 for CSS's default.
pub fn radial_uniforms(center: (f32, f32), radius: f32, stops: RadialStops) -> ShaderUniforms {
    let color = |stop: &crate::canvas::GradientStop| {
        let c = stop.color;
        [
            f32::from(c.0) / 255.,
            f32::from(c.1) / 255.,
            f32::from(c.2) / 255.,
            f32::from(c.3) / 255.,
        ]
    };
    let (first, last) = (color(&stops.first), color(&stops.last));
    let (middle, at) = match &stops.middle {
        Some(middle) => (color(middle), middle.offset),
        None => (mix_colors(first, last), 0.5),
    };
    ShaderUniforms {
        time: 0.,
        params: [[center.0, center.1, radius, at], first, middle, last],
    }
}
/// Halfway between two straight colours, as a premultiplied mix is.
fn mix_colors(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let alpha = (a[3] + b[3]) / 2.;
    let channel = |k: usize| {
        if alpha > 0. {
            (a[k] * a[3] + b[k] * b[3]) / 2. / alpha
        } else {
            0.
        }
    };
    [channel(0), channel(1), channel(2), alpha]
}
/// What a box's plain style can't say: per-corner radii, per-side and
/// dashed borders, gradient, image and shader backgrounds, more shadows.
/// Each unset field keeps the plain style's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Decoration {
    /// What fills the box; `None`, the style's `fill` colour.
    pub background: Option<Background>,
    /// Its corner radii; `None`, the style's `radius` at every corner.
    pub corners: Option<Corners>,
    /// Its border widths; `None`, the style's `border_width` on every side.
    pub border_widths: Option<Insets>,
    /// Solid or dashed.
    pub border_style: BorderStyle,
    /// Some(empty) explicitly clears all shadows; None inherits the legacy shadow.
    pub shadows: Option<Arc<[BoxShadow]>>,
    /// Shadows inside the box (CSS's `inset`), over its fill and under its
    /// children, from the padding edge inside its border: the padding box
    /// less itself moved by the offset and shrunk by the spread, cut to its
    /// inner corners (a 1-point top highlight is
    /// `inset 0 1px`), their blur as CSS's: softened into the box from that
    /// edge, half their colour on it. A box with a shader fill
    /// (`Background::Shader`) draws none: the shader shades it whole.
    pub inset_shadows: Option<Arc<[BoxShadow]>>,
    /// Where it clips (`overflow: hidden`), its descendants fade out over
    /// this many points inside its rounded edge, rather than being cut at
    /// it: a soft oval reveal, its clip inset animated. Computed per pixel
    /// in the shader quads already run for rounded clips: no layer, no
    /// mask. 0 cuts.
    pub clip_feather: f32,
}
