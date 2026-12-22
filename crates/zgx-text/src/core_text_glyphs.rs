//! Glyphs drawn by Core Text (macOS), as macOS and Chrome draw them, for
//! every face but a colour one's (`Font::is_color`) and one Core Text can't
//! read, whose glyphs are swash's (`text::glyph_image`). Core Text also reads
//! the faces swash can't (Apple's `hvgl`, as macOS 26's PingFang keeps them). The glyph comes out
//! as swash's would: an alpha mask at the cache key's size and subpixel
//! offset, placed from the pen position, for the atlas to take like any
//! other. Its strokes are thickened as macOS's font smoothing thickens them
//! for the text's colour (`CacheKeyFlags::SMOOTHING`, `text::smoothing`).
//! Apple Color Emoji's glyphs are drawn so too, in colour (`emoji_image`).
use cosmic_text::{CacheKey, CacheKeyFlags, FontSystem, Placement, SwashContent, SwashImage};
use rustc_hash::FxHashMap;
use std::{
    cell::RefCell,
    ffi::c_void,
    sync::{Arc, Weak},
};

type CFTypeRef = *const c_void;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct CGPoint {
    x: f64,
    y: f64,
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct CGSize {
    width: f64,
    height: f64,
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct CGRect {
    origin: CGPoint,
    size: CGSize,
}
#[repr(C)]
pub(crate) struct CGAffineTransform {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    tx: f64,
    ty: f64,
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFDataCreate(allocator: CFTypeRef, bytes: *const u8, length: isize) -> CFTypeRef;
    fn CFDataCreateWithBytesNoCopy(
        allocator: CFTypeRef,
        bytes: *const u8,
        length: isize,
        bytes_deallocator: CFTypeRef,
    ) -> CFTypeRef;
    fn CFAllocatorCreate(allocator: CFTypeRef, context: *mut AllocatorContext) -> CFTypeRef;
    fn CFArrayGetCount(array: CFTypeRef) -> isize;
    fn CFArrayGetValueAtIndex(array: CFTypeRef, index: isize) -> CFTypeRef;
    fn CFStringGetCString(string: CFTypeRef, buffer: *mut u8, size: isize, encoding: u32) -> bool;
    fn CFRetain(object: CFTypeRef) -> CFTypeRef;
    fn CFNumberCreate(allocator: CFTypeRef, kind: isize, value: *const c_void) -> CFTypeRef;
    fn CFStringCreateWithBytes(
        allocator: CFTypeRef,
        bytes: *const u8,
        length: isize,
        encoding: u32,
        external: bool,
    ) -> CFTypeRef;
    fn CFURLCreateFromFileSystemRepresentation(
        allocator: CFTypeRef,
        path: *const u8,
        length: isize,
        directory: bool,
    ) -> CFTypeRef;
    fn CFRelease(object: CFTypeRef);
    fn CFGetTypeID(object: CFTypeRef) -> usize;
    fn CFNumberGetTypeID() -> usize;
    fn CFNumberGetValue(number: CFTypeRef, kind: isize, value: *mut c_void) -> bool;
    fn CFPreferencesCopyAppValue(key: CFTypeRef, application: CFTypeRef) -> CFTypeRef;
    static kCFPreferencesCurrentApplication: CFTypeRef;
}
#[link(name = "CoreText", kind = "framework")]
unsafe extern "C" {
    fn CTFontManagerCreateFontDescriptorsFromData(data: CFTypeRef) -> CFTypeRef;
    fn CTFontManagerCreateFontDescriptorFromData(data: CFTypeRef) -> CFTypeRef;
    fn CTFontManagerCreateFontDescriptorsFromURL(url: CFTypeRef) -> CFTypeRef;
    fn CTFontDescriptorCreateWithNameAndSize(name: CFTypeRef, size: f64) -> CFTypeRef;
    fn CTFontDescriptorCreateCopyWithVariation(
        original: CFTypeRef,
        axis: CFTypeRef,
        value: f64,
    ) -> CFTypeRef;
    fn CTFontCreateWithFontDescriptor(
        descriptor: CFTypeRef,
        size: f64,
        matrix: *const CGAffineTransform,
    ) -> CFTypeRef;
    fn CTFontCopyPostScriptName(font: CFTypeRef) -> CFTypeRef;
    fn CTFontGetBoundingRectsForGlyphs(
        font: CFTypeRef,
        orientation: u32,
        glyphs: *const u16,
        rects: *mut CGRect,
        count: isize,
    ) -> CGRect;
    fn CTFontDrawGlyphs(
        font: CFTypeRef,
        glyphs: *const u16,
        positions: *const CGPoint,
        count: usize,
        context: CFTypeRef,
    );
}
// libdispatch, in libSystem.
unsafe extern "C" {
    /// `work(context, i)` for each `i` below `iterations`, across the
    /// system's threads (a null queue: as many as suit), returning when all
    /// have.
    fn dispatch_apply_f(
        iterations: usize,
        queue: *const c_void,
        context: *mut c_void,
        work: extern "C" fn(*mut c_void, usize),
    );
}
#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGBitmapContextCreate(
        data: *mut c_void,
        width: usize,
        height: usize,
        bits_per_component: usize,
        bytes_per_row: usize,
        space: CFTypeRef,
        bitmap_info: u32,
    ) -> CFTypeRef;
    fn CGContextSetGrayFillColor(context: CFTypeRef, gray: f64, alpha: f64);
    fn CGContextSetShouldAntialias(context: CFTypeRef, on: bool);
    fn CGContextSetShouldSmoothFonts(context: CFTypeRef, on: bool);
    fn CGContextSetAllowsFontSmoothing(context: CFTypeRef, on: bool);
    fn CGContextSetAllowsFontSubpixelPositioning(context: CFTypeRef, on: bool);
    fn CGContextSetShouldSubpixelPositionFonts(context: CFTypeRef, on: bool);
    fn CGContextSetAllowsFontSubpixelQuantization(context: CFTypeRef, on: bool);
    fn CGContextSetShouldSubpixelQuantizeFonts(context: CFTypeRef, on: bool);
    fn CGContextClearRect(context: CFTypeRef, rect: CGRect);
    fn CGColorSpaceCreateDeviceRGB() -> CFTypeRef;
    fn CGContextSaveGState(context: CFTypeRef);
    fn CGContextRestoreGState(context: CFTypeRef);
    fn CGContextConcatCTM(context: CFTypeRef, transform: CGAffineTransform);
}
/// `kCGImageAlphaOnly`: a context of one alpha byte a pixel.
const ALPHA_ONLY: u32 = 7;
/// `kCGImageAlphaPremultipliedFirst | kCGBitmapByteOrder32Little`: four
/// bytes a pixel, blue, green, red and alpha, premultiplied (Skia's
/// `kCGBitmapByteOrder32Host` on a Mac), as Chrome draws a colour glyph.
const BGRA: u32 = 2 | (2 << 12);
/// `kCTFontOrientationHorizontal`.
const HORIZONTAL: u32 = 1;
/// `kCFStringEncodingUTF8`.
const UTF8: u32 = 0x0800_0100;
/// `kCFNumberSInt32Type`.
const SINT32: isize = 3;
/// The weight axis's tag, as Core Text identifies axes.
const WGHT: i32 = i32::from_be_bytes(*b"wght");
/// The optical size axis's.
const OPSZ: i32 = i32::from_be_bytes(*b"opsz");
/// Core Text fonts kept, by face, size, slant and weight: each glyph a size draws
/// alike, so a run of them makes one font. A zoom gives sizes enough to
/// clear it now and then.
const FONTS: usize = 64;

/// `CFAllocatorContext`: an allocator's callbacks, here one that only lets
/// go of bytes it never allocated (`first_face`).
#[repr(C)]
struct AllocatorContext {
    version: isize,
    info: *mut c_void,
    retain: Option<extern "C" fn(*const c_void) -> *const c_void>,
    release: Option<extern "C" fn(*const c_void)>,
    copy_description: Option<extern "C" fn(*const c_void) -> CFTypeRef>,
    allocate: Option<extern "C" fn(isize, usize, *mut c_void) -> *mut c_void>,
    reallocate: Option<extern "C" fn(*mut c_void, isize, usize, *mut c_void) -> *mut c_void>,
    deallocate: Option<extern "C" fn(*mut c_void, *mut c_void)>,
    preferred_size: Option<extern "C" fn(isize, usize, *mut c_void) -> isize>,
}

/// A Core Foundation object this holds a reference to.
struct Owned(CFTypeRef);
impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: made by a Create or Copy function (or retained), released
        // once.
        unsafe { CFRelease(self.0) }
    }
}

#[derive(Default)]
struct Cache {
    /// Each face's descriptor (none: Core Text can't read it), with the font
    /// it was read from: an id is one database's, and another's (a second
    /// window's, a replaced face's) can be the same. And its bold instance's
    /// other axes (`bold_axes`).
    faces: FxHashMap<cosmic_text::fontdb::ID, (Weak<cosmic_text::Font>, Option<Owned>, BoldAxes)>,
    /// Fonts made from them, by face, size, slant, weight and optical size.
    fonts: FxHashMap<FontSlot, Owned>,
    /// The last font asked for and the face it was read from: a run's glyphs
    /// ask for one font after another, so each asks no map.
    last: Option<(FontSlot, Weak<cosmic_text::Font>, CFTypeRef)>,
}
/// The axes, other than its weight and optical size, at which a variable
/// face's bold named instance (`wght` 700) is not at their defaults: SF's
/// italic (`.SFNS-BoldItalic`) has its `YAXS` at 430, its regular at 400.
type BoldAxes = Box<[(i32, f64)]>;
/// A Core Text font's face, size, slant, weight and optical size.
type FontSlot = (cosmic_text::fontdb::ID, u32, bool, u16, u16);
thread_local! {
    static CACHE: RefCell<Cache> = RefCell::new(Cache::default());
    /// For tests: faces read as before the first of their bytes was tried
    /// (`read_faces_whole`), and how many were that first face.
    static WHOLE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static FIRST_FACES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// The bitmap glyphs are drawn into, kept: made, set up and released
    /// for each glyph, a context costs as much as the glyph's drawing.
    static CANVAS: RefCell<Option<Canvas>> = const { RefCell::new(None) };
    /// The one colour glyphs are drawn into (`emoji_image`), kept likewise.
    static COLOR_CANVAS: RefCell<Option<Canvas>> = const { RefCell::new(None) };
}
/// A one-byte-a-pixel context over `pixels`, `width` by `height`, set up to
/// draw glyphs as macOS draws its text: each glyph cleared for and drawn in
/// its bottom left corner (Core Graphics' origin), then copied out.
struct Canvas {
    // Dropped (released) before `pixels`, which it draws into.
    context: Owned,
    pixels: Vec<u8>,
    width: usize,
    height: usize,
    /// Bytes a pixel: 1 (coverage) or 4 (colour, `BGRA`).
    depth: usize,
}
impl Canvas {
    /// One at least `width` by `height`, grown in steps of 64 so a few
    /// sizes make all of them: of coverage, or of `color` (premultiplied
    /// `BGRA` in the device's RGB, as Skia draws a colour glyph on macOS).
    fn at_least(width: usize, height: usize, color: bool) -> Option<Canvas> {
        let (width, height) = (width.next_multiple_of(64), height.next_multiple_of(64));
        let depth = if color { 4 } else { 1 };
        let mut pixels = vec![0u8; width * height * depth];
        // SAFETY: `pixels` is the context's `width` by `height` pixels of
        // `depth` bytes, kept beside it in `Canvas` and dropped after it;
        // the colour space is released once, the context keeping its own.
        unsafe {
            let space = match color {
                true => match CGColorSpaceCreateDeviceRGB() {
                    space if space.is_null() => return None,
                    space => Some(Owned(space)),
                },
                false => None,
            };
            let context = CGBitmapContextCreate(
                pixels.as_mut_ptr().cast(),
                width,
                height,
                8,
                width * depth,
                space.as_ref().map_or(std::ptr::null(), |space| space.0),
                if color { BGRA } else { ALPHA_ONLY },
            );
            if context.is_null() {
                return None;
            }
            CGContextSetAllowsFontSmoothing(context, true);
            CGContextSetShouldAntialias(context, true);
            CGContextSetAllowsFontSubpixelPositioning(context, true);
            CGContextSetShouldSubpixelPositionFonts(context, true);
            CGContextSetAllowsFontSubpixelQuantization(context, false);
            CGContextSetShouldSubpixelQuantizeFonts(context, false);
            Some(Canvas {
                context: Owned(context),
                pixels,
                width,
                height,
                depth,
            })
        }
    }
}
/// The fonts and canvas kept between glyphs let go, for an app at rest:
/// Core Text keeps each font's glyphs while the font lives (some 40 MB after
/// a page of CJK text read through at three sizes). The faces' descriptors
/// stay: letting them go gave nothing back.
pub(crate) fn rest() {
    CACHE.with_borrow_mut(|cache| {
        cache.fonts.clear();
        cache.last = None;
    });
    CANVAS.with_borrow_mut(|canvas| *canvas = None);
    COLOR_CANVAS.with_borrow_mut(|canvas| *canvas = None);
}
/// The largest canvas kept between glyphs, a side in pixels: a glyph past
/// it (a heading zoomed far in) draws in one of its own, let go after.
const KEPT_CANVAS: usize = 256;

/// `key`'s glyph through Core Text, as macOS draws its own text; none for a
/// colour face's (Apple Color Emoji's are `emoji_image`'s, other faces'
/// swash's bitmaps and layers) or an inline box's (it draws nothing), or
/// where Core Text can't read the face.
pub(crate) fn glyph_image(fonts: &mut FontSystem, key: CacheKey) -> Option<SwashImage> {
    if key.flags.contains(CacheKeyFlags::INLINE_BOX) {
        return None;
    }
    // A colour face's glyphs are swash's: Core Text's here are coverage alone.
    let face = fonts.get_font(key.font_id, key.font_weight)?;
    if face.is_color() || swash_bold(&face, key) {
        return None;
    }
    draw(fonts, &face, key)
}

/// Whether `key`'s glyph is synthetic bold (`CacheKeyFlags::FAKE_BOLD`),
/// which swash draws from its outline grown by Skia's stroke, as Chrome
/// draws it from the stroked path (Skia's `fGenerateImageFromPath`), not
/// through Core Graphics; unless only Core Text can read the face's shapes.
fn swash_bold(face: &cosmic_text::Font, key: CacheKey) -> bool {
    key.flags.contains(CacheKeyFlags::FAKE_BOLD) && !face.needs_platform_outlines()
}

/// Whether macOS thickens text as its font smoothing does: unless the user
/// turned it off (`defaults write -g AppleFontSmoothing -int 0`), as Core
/// Text's own drawing reads it. Read once.
pub(crate) fn font_smoothing_allowed() -> bool {
    static ALLOWED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ALLOWED.get_or_init(|| {
        let key = b"AppleFontSmoothing";
        // SAFETY: the key and the value are owned and released here; the
        // value is read as a number only if it is one.
        unsafe {
            let key = Owned(CFStringCreateWithBytes(
                std::ptr::null(),
                key.as_ptr(),
                key.len() as isize,
                UTF8,
                false,
            ));
            if key.0.is_null() {
                return true;
            }
            let value = CFPreferencesCopyAppValue(key.0, kCFPreferencesCurrentApplication);
            if value.is_null() {
                return true;
            }
            let value = Owned(value);
            if CFGetTypeID(value.0) != CFNumberGetTypeID() {
                return true;
            }
            let mut level = 1i32;
            // Only an explicit 0 turns it off.
            !CFNumberGetValue(value.0, SINT32, (&raw mut level).cast()) || level != 0
        }
    })
}

/// For tests, on this thread: faces read without trying the first of their
/// bytes (`on`), as before, and the faces read so far let go; and how many
/// faces were read as the first of their bytes.
#[doc(hidden)]
pub fn read_faces_whole(on: bool) -> usize {
    WHOLE.set(on);
    CACHE.with_borrow_mut(|cache| *cache = Cache::default());
    FIRST_FACES.get()
}

/// `key`'s glyph through Core Text whatever its face; for tests to set
/// against swash's.
#[doc(hidden)]
pub fn core_text_glyph(fonts: &mut FontSystem, key: CacheKey) -> Option<SwashImage> {
    let face = fonts.get_font(key.font_id, key.font_weight)?;
    draw(fonts, &face, key)
}

/// The descriptor of face `id`, found by its PostScript name: the system's
/// face of that name (macOS's own fonts, PingFang among them, are Core
/// Text's already), else the first face of its bytes, else one of its file's
/// faces, else one of the faces Core Text reads from its data. (Core Text reads no face from PingFang's data,
/// though it does from its file.)
fn descriptor(fonts: &mut FontSystem, id: cosmic_text::fontdb::ID) -> Option<Owned> {
    let font = fonts.get_font(id, cosmic_text::fontdb::Weight::NORMAL)?;
    let face = fonts.db().face(id)?;
    let name = face.post_script_name.clone();
    let path = match &face.source {
        cosmic_text::fontdb::Source::File(path)
        | cosmic_text::fontdb::Source::SharedFile(path, _) => Some(path.clone()),
        cosmic_text::fontdb::Source::Binary(_) => None,
    };
    // SAFETY: each object made is owned (`Owned`), or borrowed from an
    // array while the array lives; the bytes passed outlive each call.
    unsafe {
        let cf_name = Owned(CFStringCreateWithBytes(
            std::ptr::null(),
            name.as_ptr(),
            name.len() as isize,
            UTF8,
            false,
        ));
        if cf_name.0.is_null() {
            return None;
        }
        // Core Text gives another font for a name it doesn't know: kept only
        // if its name is the face's. Not for the system's hidden faces
        // (`.SFNS-Regular`): asked for by name, Core Text gives Times and
        // logs that it did; their file has them. Nor for a face read from
        // bytes (an app's own): not the system's, and asking for a name it
        // doesn't know took Core Text 2 ms a face.
        if !name.starts_with('.') && path.is_some() {
            let by_name = Owned(CTFontDescriptorCreateWithNameAndSize(cf_name.0, 0.));
            if !by_name.0.is_null() && named(by_name.0, &name) {
                return Some(Owned(CFRetain(by_name.0)));
            }
        }
        // The first face of its bytes, if it is this one: a file is
        // otherwise read whole below, each of its faces a descriptor, and
        // the system's SFNS.ttf holds 369 (its named instances), 5 ms on an
        // M5 in every app's first frame, where its first is the face asked
        // for (`.SFNS-Regular`): 0.1 ms, its glyphs the same.
        if !WHOLE.get()
            && let Some(first) = first_face(&font)
            && named(first.0, &name)
        {
            FIRST_FACES.set(FIRST_FACES.get() + 1);
            return Some(first);
        }
        let all = match path.as_deref().and_then(|path| path.to_str()) {
            Some(path) => CTFontManagerCreateFontDescriptorsFromURL(
                Owned(CFURLCreateFromFileSystemRepresentation(
                    std::ptr::null(),
                    path.as_ptr(),
                    path.len() as isize,
                    false,
                ))
                .0,
            ),
            None => {
                let data = font.data();
                let bytes = Owned(CFDataCreate(
                    std::ptr::null(),
                    data.as_ptr(),
                    data.len() as isize,
                ));
                CTFontManagerCreateFontDescriptorsFromData(bytes.0)
            }
        };
        if all.is_null() {
            return None;
        }
        let all = Owned(all);
        (0..CFArrayGetCount(all.0))
            .map(|i| CFArrayGetValueAtIndex(all.0, i))
            .find(|candidate| named(*candidate, &name))
            .map(|found| Owned(CFRetain(found)))
    }
}

/// The descriptor of the first face Core Text reads from `font`'s bytes,
/// read where they are: they stay while Core Text holds them (its data's
/// deallocator holds `font`).
fn first_face(font: &Arc<cosmic_text::Font>) -> Option<Owned> {
    extern "C" fn keep(_: *mut c_void, _: *mut c_void) {}
    extern "C" fn release(info: *const c_void) {
        // SAFETY: `info` is the `Box` `first_face` leaked, released once, as
        // its allocator goes.
        drop(unsafe { Box::from_raw(info.cast_mut().cast::<Arc<cosmic_text::Font>>()) });
    }
    // Let go on whichever thread Core Text lets go of the data on.
    const _: fn() = || {
        fn sent<T: Send + Sync>() {}
        sent::<Arc<cosmic_text::Font>>();
    };
    let data = font.data();
    let held = Box::into_raw(Box::new(font.clone()));
    let mut context = AllocatorContext {
        version: 0,
        info: held.cast(),
        retain: None,
        release: Some(release),
        copy_description: None,
        allocate: None,
        reallocate: None,
        deallocate: Some(keep),
        preferred_size: None,
    };
    // SAFETY: the allocator takes `held` (dropped by `release` as it goes),
    // and the data, which keeps the allocator, reads `font`'s bytes, alive
    // while `held` is. What is made is owned.
    unsafe {
        let allocator = CFAllocatorCreate(std::ptr::null(), &raw mut context);
        if allocator.is_null() {
            drop(Box::from_raw(held));
            return None;
        }
        let allocator = Owned(allocator);
        let bytes = CFDataCreateWithBytesNoCopy(
            std::ptr::null(),
            data.as_ptr(),
            data.len() as isize,
            allocator.0,
        );
        if bytes.is_null() {
            return None;
        }
        let bytes = Owned(bytes);
        let first = CTFontManagerCreateFontDescriptorFromData(bytes.0);
        (!first.is_null()).then(|| Owned(first))
    }
}

/// Whether a font of `descriptor` has PostScript name `name`.
///
/// # Safety
/// `descriptor` is a live `CTFontDescriptor`.
unsafe fn named(descriptor: CFTypeRef, name: &str) -> bool {
    // SAFETY: the font and its name are owned and released here.
    unsafe {
        let probe = CTFontCreateWithFontDescriptor(descriptor, 12., std::ptr::null());
        if probe.is_null() {
            return false;
        }
        let probe = Owned(probe);
        let found = CTFontCopyPostScriptName(probe.0);
        if found.is_null() {
            return false;
        }
        let found = Owned(found);
        let mut buffer = [0u8; 256];
        if !CFStringGetCString(found.0, buffer.as_mut_ptr(), buffer.len() as isize, UTF8) {
            return false;
        }
        let end = buffer.iter().position(|b| *b == 0).unwrap_or(buffer.len());
        buffer[..end] == *name.as_bytes()
    }
}

/// The Core Text font for `key`, of `face` (its font, as `fonts` gives it
/// for the key's weight): its face at its size, slanted as swash slants a
/// synthetic italic (14 degrees).
fn font_for(
    cache: &mut Cache,
    fonts: &mut FontSystem,
    face: &Arc<cosmic_text::Font>,
    key: CacheKey,
) -> Option<CFTypeRef> {
    let italic = key.flags.contains(CacheKeyFlags::FAKE_ITALIC);
    let slot = (
        key.font_id,
        key.font_size_bits,
        italic,
        key.font_weight.0,
        key.font_optical,
    );
    if let Some((last, from, font)) = &cache.last
        && *last == slot
        && Weak::as_ptr(from) == Arc::as_ptr(face)
    {
        return Some(*font);
    }
    let normal = fonts.get_font(key.font_id, cosmic_text::fontdb::Weight::NORMAL)?;
    let read = (cache.faces.get(&key.font_id))
        .is_some_and(|(from, _, _)| Weak::as_ptr(from) == Arc::as_ptr(&normal));
    if !read {
        cache.fonts.retain(|slot, _| slot.0 != key.font_id);
        cache.last = None;
        let read = descriptor(fonts, key.font_id);
        let bold = bold_axes(&normal);
        cache
            .faces
            .insert(key.font_id, (Arc::downgrade(&normal), read, bold));
    }
    if let Some(font) = cache.fonts.get(&slot) {
        cache.last = Some((slot, Arc::downgrade(face), font.0));
        return Some(font.0);
    }
    let (_, descriptor, bold) = &cache.faces[&key.font_id];
    let descriptor = descriptor.as_ref()?;
    let skew = CGAffineTransform {
        a: 1.,
        b: 0.,
        c: if italic { 14f64.to_radians().tan() } else { 0. },
        d: 1.,
        tx: 0.,
        ty: 0.,
    };
    let size = f64::from(f32::from_bits(key.font_size_bits));
    // SAFETY: the descriptor lives in the cache; what is made is owned.
    let font = unsafe {
        // At the weight it was shaped at, as swash sets `wght` (PingFang is
        // one variable face, Medium by default, Regular at 400), and at its
        // optical size where it was shaped at one, as swash sets `opsz`:
        // Core Text leaves a face without the axis as it is.
        let vary = |descriptor: CFTypeRef, tag: i32, value: f64| {
            let axis = Owned(CFNumberCreate(
                std::ptr::null(),
                SINT32,
                (&raw const tag).cast(),
            ));
            Owned(CTFontDescriptorCreateCopyWithVariation(
                descriptor, axis.0, value,
            ))
        };
        let weighted = vary(descriptor.0, WGHT, f64::from(key.font_weight.0));
        let mut at = match weighted.0.is_null() {
            true => descriptor.0,
            false => weighted.0,
        };
        // Bold (600 and up), its bold instance's other axes, as Chrome's
        // Core Text font of a bold system-ui italic has them at any bold
        // weight (`bold_axes`): SF's italic strokes are heavier there.
        let mut emboldened = Vec::new();
        if key.font_weight.0 >= 600 {
            for &(tag, value) in bold.iter() {
                let varied = vary(at, tag, value);
                if !varied.0.is_null() {
                    at = varied.0;
                    emboldened.push(varied);
                }
            }
        }
        let sized = (key.font_optical > 0).then(|| vary(at, OPSZ, f64::from(key.font_optical)));
        let at = match &sized {
            Some(sized) if !sized.0.is_null() => sized.0,
            _ => at,
        };
        CTFontCreateWithFontDescriptor(at, size, &skew)
    };
    if font.is_null() {
        return None;
    }
    if cache.fonts.len() >= FONTS {
        cache.fonts.clear();
    }
    cache.fonts.insert(slot, Owned(font));
    cache.last = Some((slot, Arc::downgrade(face), font));
    Some(font)
}

/// `font`'s `BoldAxes`: the axes of its first named instance at weight
/// 700 that aren't its weight or optical size and aren't at their default.
/// Chrome makes a bold system-ui italic by Core Text's italic of the bold
/// system font (`CTFontCreateCopyWithSymbolicTraits`), and Core Text takes
/// that instance's axes for every bold weight, its weight the text's: SF's
/// italic at 600 to 900 matches Chrome's to the byte with `YAXS` at 430, and
/// is lighter at its default 400 (at 400 and 500 it matches at 400).
fn bold_axes(font: &cosmic_text::Font) -> BoldAxes {
    let swash = font.as_swash();
    let axes: Vec<_> = swash.variations().collect();
    let tag = |name: &[u8; 4]| u32::from_be_bytes(*name);
    let Some(weight) = axes.iter().position(|axis| axis.tag() == tag(b"wght")) else {
        return Box::default();
    };
    let Some(bold) = swash
        .instances()
        .find(|instance| instance.values().nth(weight) == Some(700.))
    else {
        return Box::default();
    };
    (axes.iter().zip(bold.values()))
        .filter(|(axis, value)| {
            !matches!(&axis.tag().to_be_bytes(), b"wght" | b"opsz")
                && *value != axis.default_value()
        })
        .map(|(axis, value)| (axis.tag() as i32, f64::from(value)))
        .collect()
}

fn draw(
    fonts: &mut FontSystem,
    face: &Arc<cosmic_text::Font>,
    key: CacheKey,
) -> Option<SwashImage> {
    let font = CACHE.with_borrow_mut(|cache| font_for(cache, fonts, face, key))?;
    CANVAS.with_borrow_mut(|kept| draw_on(font, key, kept, false))
}

/// An Apple Color Emoji glyph of `key`'s through Core Text, in colour, as
/// Chrome's Skia draws one on macOS: from the face at the key's size with no
/// optical size, so Core Text sets it larger below 25 pixels (as it is
/// advanced, `FontSystem::emoji_size`), and from its own strike, placed at
/// the pen's subpixel offset within bounds rounded out a pixel. None for
/// other faces' glyphs (swash's).
pub(crate) fn emoji_image(fonts: &mut FontSystem, key: CacheKey) -> Option<SwashImage> {
    if key.flags.contains(CacheKeyFlags::INLINE_BOX) {
        return None;
    }
    let face = fonts.get_font(key.font_id, key.font_weight)?;
    if !face.is_apple_emoji() {
        return None;
    }
    let font = CACHE.with_borrow_mut(|cache| emoji_font_for(cache, fonts, &face, key))?;
    COLOR_CANVAS.with_borrow_mut(|kept| draw_on(font, key, kept, true))
}

/// `font_for`'s font with no optical size (`emoji_image`), kept beside it.
fn emoji_font_for(
    cache: &mut Cache,
    fonts: &mut FontSystem,
    face: &Arc<cosmic_text::Font>,
    key: CacheKey,
) -> Option<CFTypeRef> {
    let slot = (
        key.font_id,
        key.font_size_bits,
        false,
        key.font_weight.0,
        UNSIZED,
    );
    if let Some(font) = cache.fonts.get(&slot) {
        return Some(font.0);
    }
    let sized = font_for(cache, fonts, face, key)?;
    let size = f64::from(f32::from_bits(key.font_size_bits));
    let font = crate::core_text_fallback::without_optical_size(sized, size)?;
    if cache.fonts.len() >= FONTS {
        cache.fonts.clear();
        cache.last = None;
    }
    cache.fonts.insert(slot, Owned(font));
    Some(font)
}
/// A font slot's optical size for one with none (`emoji_font_for`): no face
/// has an optical size so large.
const UNSIZED: u16 = u16::MAX;

/// `key`'s glyph drawn through `matrix` from `offset` (`draw_transformed_on`),
/// where Core Text draws it (`glyph_image` says where).
pub(crate) fn glyph_image_transformed(
    fonts: &mut FontSystem,
    key: CacheKey,
    matrix: [f32; 4],
    offset: (f32, f32),
) -> Option<SwashImage> {
    if key.flags.contains(CacheKeyFlags::INLINE_BOX) {
        return None;
    }
    let face = fonts.get_font(key.font_id, key.font_weight)?;
    if face.is_color() {
        return None;
    }
    let font = CACHE.with_borrow_mut(|cache| font_for(cache, fonts, &face, key))?;
    CANVAS.with_borrow_mut(|kept| draw_transformed_on(font, key, matrix, offset, kept))
}

/// The glyphs of `keys` that Core Text draws, in `drawn` by index (none
/// where swash's are wanted, as `glyph_image` says), drawn on the system's
/// threads: the fonts are found here, each retained for the batch (finding a
/// later key's can clear the cache, which let go of an earlier key's font
/// while the threads still drew with it), and Core Text's fonts may be drawn
/// with from any thread. Each thread draws a run of them on a canvas of its
/// own, let go after. A page's first frame draws its glyphs in a few
/// threads' time (2 µs a glyph in Core Text, a thousand or more of them).
pub(crate) fn glyph_images(
    fonts: &mut FontSystem,
    keys: &[CacheKey],
    drawn: &mut Vec<Option<SwashImage>>,
) {
    let found: Vec<Option<Owned>> = CACHE.with_borrow_mut(|cache| {
        (keys.iter())
            .map(|&key| {
                if key.flags.contains(CacheKeyFlags::INLINE_BOX) {
                    return None;
                }
                let face = fonts.get_font(key.font_id, key.font_weight)?;
                if face.is_color() || swash_bold(&face, key) {
                    return None;
                }
                let font = font_for(cache, fonts, &face, key)?;
                // SAFETY: a font the cache holds, retained here and let go
                // once every run is drawn, whatever the cache lets go of
                // as later keys' fonts are found.
                Some(Owned(unsafe { CFRetain(font) }))
            })
            .collect()
    });
    drawn.clear();
    drawn.resize_with(keys.len(), || None);
    /// Glyphs a thread draws at least: fewer aren't worth its wake.
    const RUN: usize = 16;
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let runs = keys.len().div_ceil(RUN).min(threads).max(1);
    let job = Job {
        found: found.as_ptr(),
        keys: keys.as_ptr(),
        drawn: drawn.as_mut_ptr(),
        len: keys.len(),
        run: keys.len().div_ceil(runs),
    };
    if runs == 1 {
        CANVAS.with_borrow_mut(|kept| job.draw(0, kept));
        return;
    }
    // SAFETY: `job` outlives the call, which returns once every run is
    // drawn; each run writes its own indices of `drawn`. The fonts are
    // `found`'s, retained until it drops, after the call.
    unsafe {
        dispatch_apply_f(
            runs,
            std::ptr::null(),
            (&raw const job).cast_mut().cast(),
            draw_run,
        )
    };
}
/// A batch of glyphs to draw across threads (`glyph_images`).
struct Job {
    found: *const Option<Owned>,
    keys: *const CacheKey,
    drawn: *mut Option<SwashImage>,
    len: usize,
    /// Glyphs a run draws.
    run: usize,
}
impl Job {
    /// Run `index`'s glyphs, on `kept`.
    fn draw(&self, index: usize, kept: &mut Option<Canvas>) {
        let start = index * self.run;
        for i in start..(start + self.run).min(self.len) {
            // SAFETY: `i` is below `len`, and this run's alone.
            unsafe {
                if let Some(font) = &*self.found.add(i) {
                    *self.drawn.add(i) = draw_on(font.0, *self.keys.add(i), kept, false);
                }
            }
        }
    }
}
/// A run of a `Job`, on one of the system's threads (or this one).
extern "C" fn draw_run(job: *mut c_void, index: usize) {
    // SAFETY: `glyph_images` passes its `Job`, alive until every run ends.
    let job = unsafe { &*job.cast::<Job>().cast_const() };
    let mut kept = None;
    // An unwind can't leave a C call: a run that panics draws nothing more.
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job.draw(index, &mut kept)));
}

/// `key`'s glyph in `font`, drawn on `kept` (grown to fit it, or a canvas of
/// its own past `KEPT_CANVAS`): its coverage, or in `color`.
fn draw_on(
    font: CFTypeRef,
    key: CacheKey,
    kept: &mut Option<Canvas>,
    color: bool,
) -> Option<SwashImage> {
    let glyph = key.glyph_id;
    let (dx, dy) = match key.flags.contains(CacheKeyFlags::PIXEL_FONT) {
        true => (key.x_bin.as_float().round(), key.y_bin.as_float().round()),
        false => (key.x_bin.as_float(), key.y_bin.as_float()),
    };
    let (dx, dy) = (f64::from(dx), f64::from(dy));
    let mut rect = CGRect::default();
    // SAFETY: one glyph, one rect.
    unsafe { CTFontGetBoundingRectsForGlyphs(font, HORIZONTAL, &glyph, &mut rect, 1) };
    if rect.size.width <= 0. || rect.size.height <= 0. {
        return None;
    }
    // Whole pixels round its box (y up), a pixel of room each side for
    // antialiasing, as swash's outlines have.
    let left = (rect.origin.x + dx).floor() as i32 - 1;
    let right = (rect.origin.x + rect.size.width + dx).ceil() as i32 + 1;
    let bottom = (rect.origin.y + dy).floor() as i32 - 1;
    let top = (rect.origin.y + rect.size.height + dy).ceil() as i32 + 1;
    drawn((left, right, bottom, top), kept, color, |context| {
        // SAFETY: the canvas's context, cleared where it draws.
        unsafe {
            smoothed(context, key, color);
            // The pen where its offset puts it, from the box's corner.
            let at = CGPoint {
                x: dx - f64::from(left),
                y: dy - f64::from(bottom),
            };
            CTFontDrawGlyphs(font, &glyph, &at, 1, context);
        }
    })
}
/// `key`'s glyph in `font` drawn through `matrix` (a, b, c, d: the window's
/// device space, y down) from its quarter-pixel `offset`, on `kept`, as
/// `draw_on` draws it upright: Chrome draws a turned text's glyphs through
/// Core Text with the turn (Skia's `SkScalerContext_Mac`), smoothed as
/// upright ones are, not as outlines filled flat.
fn draw_transformed_on(
    font: CFTypeRef,
    key: CacheKey,
    matrix: [f32; 4],
    (dx, dy): (f32, f32),
    kept: &mut Option<Canvas>,
) -> Option<SwashImage> {
    let glyph = key.glyph_id;
    let mut rect = CGRect::default();
    // SAFETY: one glyph, one rect.
    unsafe { CTFontGetBoundingRectsForGlyphs(font, HORIZONTAL, &glyph, &mut rect, 1) };
    if rect.size.width <= 0. || rect.size.height <= 0. {
        return None;
    }
    // y up, as Core Graphics draws: the map flipped, its offset too.
    let [a, b, c, d] = matrix.map(f64::from);
    let (b, c, tx, ty) = (-b, -c, f64::from(dx), -f64::from(dy));
    let (x0, y0) = (rect.origin.x, rect.origin.y);
    let (x1, y1) = (x0 + rect.size.width, y0 + rect.size.height);
    let corners = [(x0, y0), (x1, y0), (x0, y1), (x1, y1)]
        .map(|(x, y)| (a * x + c * y + tx, b * x + d * y + ty));
    let most = |f: fn(f64, f64) -> f64, pick: fn(&(f64, f64)) -> f64| {
        corners.iter().map(pick).reduce(f).unwrap_or_default()
    };
    // Whole pixels round its turned box, a pixel of room each side.
    let left = most(f64::min, |p| p.0).floor() as i32 - 1;
    let right = most(f64::max, |p| p.0).ceil() as i32 + 1;
    let bottom = most(f64::min, |p| p.1).floor() as i32 - 1;
    let top = most(f64::max, |p| p.1).ceil() as i32 + 1;
    drawn((left, right, bottom, top), kept, false, |context| {
        // SAFETY: the canvas's context, cleared where it draws; its state
        // as it was after.
        unsafe {
            smoothed(context, key, false);
            CGContextSaveGState(context);
            CGContextConcatCTM(
                context,
                CGAffineTransform {
                    a,
                    b,
                    c,
                    d,
                    tx: tx - f64::from(left),
                    ty: ty - f64::from(bottom),
                },
            );
            CTFontDrawGlyphs(font, &glyph, &CGPoint::default(), 1, context);
            CGContextRestoreGState(context);
        }
    })
}
/// Font smoothing thickens strokes, the more the lighter the fill, as
/// macOS's own text is thickened by its colour's (four steps, plus one:
/// `text::smoothing`; 0 not smoothed). An alpha-only context keeps only the
/// coverage, so the fill colour says how much. A `color` glyph is its own
/// colours, unsmoothed (Skia's `Offscreen::getCG`).
///
/// # Safety
/// `context` is a canvas's.
unsafe fn smoothed(context: CFTypeRef, key: CacheKey, color: bool) {
    let smoothing = (key.flags & CacheKeyFlags::SMOOTHING).bits() >> 6;
    // SAFETY: as the caller says.
    unsafe {
        CGContextSetShouldSmoothFonts(context, smoothing > 0 && !color);
        let level = smoothing.saturating_sub(1).min(4);
        CGContextSetGrayFillColor(context, f64::from(level) * 0.25, 1.);
    }
}
/// A glyph's image from what `paint` draws on a canvas (`kept`, grown to
/// fit, or one of its own past `KEPT_CANVAS`) in the box `left`, `right`,
/// `bottom`, `top` (whole pixels, y up), cut to its ink: its coverage, or
/// in `color` (straight RGBA).
fn drawn(
    (left, right, bottom, top): (i32, i32, i32, i32),
    kept: &mut Option<Canvas>,
    color: bool,
    paint: impl FnOnce(CFTypeRef),
) -> Option<SwashImage> {
    let (width, height) = ((right - left) as u32, (top - bottom) as u32);
    let (w, h) = (width as usize, height as usize);
    let data = {
        let mut own = None;
        let canvas = if w > KEPT_CANVAS || h > KEPT_CANVAS {
            own.insert(Canvas::at_least(w, h, color)?)
        } else {
            if kept.as_ref().is_none_or(|c| c.width < w || c.height < h) {
                let (was_w, was_h) = kept.as_ref().map_or((0, 0), |c| (c.width, c.height));
                *kept = None;
                *kept = Some(Canvas::at_least(w.max(was_w), h.max(was_h), color)?);
            }
            kept.as_mut()?
        };
        let context = canvas.context.0;
        // SAFETY: the context lives in the canvas, its pixels beside it;
        // what it draws stays in the corner cleared for it.
        unsafe {
            let corner = CGRect {
                origin: CGPoint::default(),
                size: CGSize {
                    width: f64::from(width),
                    height: f64::from(height),
                },
            };
            CGContextClearRect(context, corner);
        }
        paint(context);
        // Its rows, top first: the corner's are the canvas's last `h`,
        // cut to its ink (the room left for antialiasing and smoothing
        // took a third more of the atlas than swash's glyphs).
        let depth = canvas.depth;
        let row = |y: usize| {
            let start = (canvas.height - h + y) * canvas.width * depth;
            &canvas.pixels[start..start + w * depth]
        };
        // A pixel's alpha: its byte, or a colour one's last.
        let alphas = |y: usize| row(y).iter().skip(depth - 1).step_by(depth);
        let (mut x0, mut x1, mut y0, mut y1) = (w, 0, h, 0);
        for y in 0..h {
            if let Some(first) = alphas(y).position(|&a| a != 0) {
                let last = alphas(y).rposition(|&a| a != 0).unwrap_or(first);
                (x0, x1) = (x0.min(first), x1.max(last + 1));
                (y0, y1) = (y0.min(y), y + 1);
            }
        }
        if y1 == 0 {
            return None;
        }
        let mut data = Vec::with_capacity((x1 - x0) * (y1 - y0) * depth);
        for y in y0..y1 {
            let pixels = &row(y)[x0 * depth..x1 * depth];
            match color {
                false => data.extend_from_slice(pixels),
                // Straight RGBA, as swash gives a colour glyph.
                true => data.extend(pixels.as_chunks::<4>().0.iter().flat_map(|&[b, g, r, a]| {
                    let straight = |c: u8| match a {
                        0 => 0,
                        a => {
                            ((u32::from(c) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8
                        }
                    };
                    [straight(r), straight(g), straight(b), a]
                })),
            }
        }
        Some((data, x0, y0, x1 - x0, y1 - y0))
    }?;
    let (data, x0, y0, w, h) = data;
    let mut image = SwashImage::new();
    image.content = match color {
        true => SwashContent::Color,
        false => SwashContent::Mask,
    };
    image.placement = Placement {
        left: left + x0 as i32,
        top: top - y0 as i32,
        width: w as u32,
        height: h as u32,
    };
    image.data = data;
    Some(image)
}
