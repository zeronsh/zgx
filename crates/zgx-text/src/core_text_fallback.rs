//! The face macOS draws a character in that a run's face lacks, as Chrome
//! asks Core Text for it (Blink's `font_cache_mac.mm`,
//! `PlatformFallbackFontForCharacter`): the run's own face at the size and
//! weight (system-ui's, or a named or web font's, whose cascades differ:
//! a web font's `▾` is Lucida Grande's, system-ui's SF's), Core
//! Text's substitute for the character (`CTFontCreateForString`), then the
//! substitute's family again at the weight Blink gives Core Text, which is
//! where `.PingFang UI SC`'s Display face and `.CJK Symbols Fallback SC`'s
//! Medium come from. cosmic-text asks it before its fallback lists
//! (`FontSystem::set_platform_fallback`), which can't name those faces.
//! Their optical size is the text's, clamped to the axis, and their tracking
//! (`trak`) applies at it, as HarfBuzz shapes them in Chrome: both by
//! zgx-cosmic-text's instances (`Font::sized`).
use crate::core_text_glyphs::CGAffineTransform;
use cosmic_text::PlatformFace;
use std::ffi::c_void;

type CFTypeRef = *const c_void;

#[repr(C)]
#[derive(Clone, Copy)]
struct CFRange {
    location: isize,
    length: isize,
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFTypeDictionaryKeyCallBacks: c_void;
    static kCFTypeDictionaryValueCallBacks: c_void;
    fn CFRelease(object: CFTypeRef);
    fn CFRetain(object: CFTypeRef) -> CFTypeRef;
    fn CFGetTypeID(object: CFTypeRef) -> usize;
    fn CFNumberGetTypeID() -> usize;
    fn CFDictionaryGetTypeID() -> usize;
    fn CFArrayGetTypeID() -> usize;
    fn CFNumberCreate(allocator: CFTypeRef, kind: isize, value: *const c_void) -> CFTypeRef;
    fn CFNumberGetValue(number: CFTypeRef, kind: isize, value: *mut c_void) -> bool;
    fn CFDictionaryCreate(
        allocator: CFTypeRef,
        keys: *const CFTypeRef,
        values: *const CFTypeRef,
        count: isize,
        key_callbacks: *const c_void,
        value_callbacks: *const c_void,
    ) -> CFTypeRef;
    fn CFDictionaryGetValue(dictionary: CFTypeRef, key: CFTypeRef) -> CFTypeRef;
    fn CFDictionaryCreateMutableCopy(
        allocator: CFTypeRef,
        capacity: isize,
        dictionary: CFTypeRef,
    ) -> CFTypeRef;
    fn CFDictionarySetValue(dictionary: CFTypeRef, key: CFTypeRef, value: CFTypeRef);
    fn CFArrayGetCount(array: CFTypeRef) -> isize;
    fn CFArrayGetValueAtIndex(array: CFTypeRef, index: isize) -> CFTypeRef;
    fn CFStringCreateWithCharacters(
        allocator: CFTypeRef,
        characters: *const u16,
        length: isize,
    ) -> CFTypeRef;
    fn CFStringGetCString(string: CFTypeRef, buffer: *mut u8, size: isize, encoding: u32) -> bool;
    fn CFCharacterSetIsLongCharacterMember(set: CFTypeRef, character: u32) -> bool;
    fn CFDataCreate(allocator: CFTypeRef, bytes: *const u8, length: isize) -> CFTypeRef;
    fn CFStringCreateWithBytes(
        allocator: CFTypeRef,
        bytes: *const u8,
        length: isize,
        encoding: u32,
        external: bool,
    ) -> CFTypeRef;
    fn CFURLGetFileSystemRepresentation(
        url: CFTypeRef,
        resolve: bool,
        buffer: *mut u8,
        length: isize,
    ) -> bool;
}
#[link(name = "CoreText", kind = "framework")]
unsafe extern "C" {
    static kCTFontVariationAttribute: CFTypeRef;
    static kCTFontFamilyNameAttribute: CFTypeRef;
    static kCTFontTraitsAttribute: CFTypeRef;
    static kCTFontWeightTrait: CFTypeRef;
    static kCTFontSymbolicTrait: CFTypeRef;
    static kCTFontURLAttribute: CFTypeRef;
    static kCTFontVariationAxisIdentifierKey: CFTypeRef;
    static kCTFontVariationAxisDefaultValueKey: CFTypeRef;
    fn CTFontCreateUIFontForLanguage(kind: u32, size: f64, language: CFTypeRef) -> CFTypeRef;
    fn CTFontDescriptorCreateWithAttributes(attributes: CFTypeRef) -> CFTypeRef;
    fn CTFontCreateCopyWithAttributes(
        font: CFTypeRef,
        size: f64,
        matrix: *const c_void,
        attributes: CFTypeRef,
    ) -> CFTypeRef;
    fn CTFontCreateForString(font: CFTypeRef, string: CFTypeRef, range: CFRange) -> CFTypeRef;
    fn CTFontCreateWithName(name: CFTypeRef, size: f64, matrix: *const c_void) -> CFTypeRef;
    fn CTFontManagerCreateFontDescriptorsFromData(data: CFTypeRef) -> CFTypeRef;
    fn CTFontCreateWithFontDescriptor(
        descriptor: CFTypeRef,
        size: f64,
        matrix: *const CGAffineTransform,
    ) -> CFTypeRef;
    fn CTFontCopyFamilyName(font: CFTypeRef) -> CFTypeRef;
    fn CTFontCopyPostScriptName(font: CFTypeRef) -> CFTypeRef;
    fn CTFontCopyTraits(font: CFTypeRef) -> CFTypeRef;
    fn CTFontGetSymbolicTraits(font: CFTypeRef) -> u32;
    fn CTFontCopyCharacterSet(font: CFTypeRef) -> CFTypeRef;
    fn CTFontCopyAttribute(font: CFTypeRef, attribute: CFTypeRef) -> CFTypeRef;
    fn CTFontCopyVariation(font: CFTypeRef) -> CFTypeRef;
    fn CTFontCopyVariationAxes(font: CFTypeRef) -> CFTypeRef;
    fn CTFontGetGlyphsForCharacters(
        font: CFTypeRef,
        characters: *const u16,
        glyphs: *mut u16,
        count: isize,
    ) -> bool;
    fn CTFontGetAdvancesForGlyphs(
        font: CFTypeRef,
        orientation: u32,
        glyphs: *const u16,
        advances: *mut c_void,
        count: isize,
    ) -> f64;
}

/// `kCTFontUIFontSystem`: the system's interface font (CSS's `system-ui`).
const UI_FONT_SYSTEM: u32 = 2;
/// `kCFNumberSInt32Type`, `kCFNumberFloat64Type`.
const SINT32: isize = 3;
const FLOAT64: isize = 6;
/// `kCFStringEncodingUTF8`.
const UTF8: u32 = 0x0800_0100;
/// `kCTFontOrientationHorizontal`.
const HORIZONTAL: u32 = 1;
/// The weight axis's tag, as Core Text identifies axes.
const WGHT: i32 = i32::from_be_bytes(*b"wght");
/// The optical size axis's tag.
const OPSZ: i32 = i32::from_be_bytes(*b"opsz");

/// `ZGX_LOG_FACES=1`: log the face each character falls back to.
static LOG_FACES: std::sync::LazyLock<bool> =
    std::sync::LazyLock::new(|| zgx::env::var_os("ZGX_LOG_FACES").is_some_and(|v| v != "0"));

/// A Core Foundation object this holds a reference to (none: null).
struct Owned(CFTypeRef);
impl Owned {
    fn new(object: CFTypeRef) -> Option<Self> {
        // (Made only if there is one: an `Owned` of null, dropped, would
        // release null, which Core Foundation traps on.)
        (!object.is_null()).then(|| Self(object))
    }
}
impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: made by a Create or Copy function, released once.
        unsafe { CFRelease(self.0) }
    }
}

fn number_i32(value: i32) -> Option<Owned> {
    // SAFETY: an SInt32 read from `value`.
    Owned::new(unsafe { CFNumberCreate(std::ptr::null(), SINT32, (&raw const value).cast()) })
}
fn number_f64(value: f64) -> Option<Owned> {
    // SAFETY: a Float64 read from `value`.
    Owned::new(unsafe { CFNumberCreate(std::ptr::null(), FLOAT64, (&raw const value).cast()) })
}
/// A number's value as a float, if `number` is one.
fn read_f64(number: CFTypeRef) -> Option<f64> {
    let mut value = 0f64;
    // SAFETY: read only if it is a CFNumber.
    (is(number, unsafe { CFNumberGetTypeID() })
        && unsafe { CFNumberGetValue(number, FLOAT64, (&raw mut value).cast()) })
    .then_some(value)
}
/// Whether `object` is a live object of the type `id` (not null).
fn is(object: CFTypeRef, id: usize) -> bool {
    // SAFETY: a type's ID, of a live Core Foundation object.
    !object.is_null() && unsafe { CFGetTypeID(object) } == id
}
fn dictionary(pairs: &[(CFTypeRef, CFTypeRef)]) -> Option<Owned> {
    let keys: Vec<CFTypeRef> = pairs.iter().map(|pair| pair.0).collect();
    let values: Vec<CFTypeRef> = pairs.iter().map(|pair| pair.1).collect();
    // SAFETY: as many keys as values, all live CF objects, retained by the
    // dictionary with the CFType callbacks.
    Owned::new(unsafe {
        CFDictionaryCreate(
            std::ptr::null(),
            keys.as_ptr(),
            values.as_ptr(),
            pairs.len() as isize,
            &raw const kCFTypeDictionaryKeyCallBacks,
            &raw const kCFTypeDictionaryValueCallBacks,
        )
    })
}
fn string(string: CFTypeRef) -> Option<String> {
    let mut buffer = [0u8; 256];
    // SAFETY: a CFString into a buffer of its length.
    let read =
        unsafe { CFStringGetCString(string, buffer.as_mut_ptr(), buffer.len() as isize, UTF8) };
    let end = buffer.iter().position(|&b| b == 0)?;
    read.then(|| String::from_utf8_lossy(&buffer[..end]).into_owned())
}

/// The weight Blink gives Core Text for a CSS weight (`ToCTFontWeight`,
/// `font_matcher_mac.mm`): each hundred's step, 450 taking 500's.
fn core_text_weight(weight: u16) -> f64 {
    const STEPS: [f64; 9] = [-0.8, -0.6, -0.4, 0.0, 0.23, 0.3, 0.4, 0.56, 0.62];
    STEPS[usize::from(weight.saturating_sub(50) / 100).min(8)]
}

/// A font's weight trait.
fn weight_trait(font: CFTypeRef) -> Option<f64> {
    // SAFETY: a live font's traits, a dictionary read by a constant key.
    let traits = Owned::new(unsafe { CTFontCopyTraits(font) })?;
    if !is(traits.0, unsafe { CFDictionaryGetTypeID() }) {
        return None;
    }
    read_f64(unsafe { CFDictionaryGetValue(traits.0, kCTFontWeightTrait) })
}

/// Apple Color Emoji at `size`.
fn emoji_font(size: f64) -> Option<Owned> {
    let units: Vec<u16> = "AppleColorEmoji".encode_utf16().collect();
    // SAFETY: a string of the name's units and a font made by it, each
    // released once.
    unsafe {
        let name = Owned::new(CFStringCreateWithCharacters(
            std::ptr::null(),
            units.as_ptr(),
            units.len() as isize,
        ))?;
        Owned::new(CTFontCreateWithName(name.0, size, std::ptr::null()))
    }
}

/// The face of a run that lacks a character, in its font system's database
/// (`cosmic_text::PlatformFallbackFn`).
type Base<'a> = (&'a cosmic_text::fontdb::Database, cosmic_text::fontdb::ID);

/// Core Text's font for `c` in the run's face `base` (none: system-ui) at
/// `weight` and `size`, as Blink picks it, and `c` as UTF-16.
fn fallback_font(c: char, weight: u16, size: f64, base: Option<Base>) -> Option<(Owned, Vec<u16>)> {
    // SAFETY: Core Text and Core Foundation calls on objects made here,
    // each released once (`Owned`), null results checked.
    unsafe {
        // The run's face, else system-ui (Blink's `MatchSystemUIFont`), at
        // the weight: its wght axis, which SF has.
        let face = match base.and_then(|(db, id)| run_font(db, id, size)) {
            Some(face) => face,
            None => Owned::new(CTFontCreateUIFontForLanguage(
                UI_FONT_SYSTEM,
                size,
                std::ptr::null(),
            ))?,
        };
        let tag = number_i32(WGHT)?;
        let value = number_f64(f64::from(weight))?;
        let axes = dictionary(&[(tag.0, value.0)])?;
        let attributes = dictionary(&[(kCTFontVariationAttribute, axes.0)])?;
        let descriptor = Owned::new(CTFontDescriptorCreateWithAttributes(attributes.0))?;
        let base = if has_axis(face.0, WGHT) {
            Owned::new(CTFontCreateCopyWithAttributes(
                face.0,
                size,
                std::ptr::null(),
                descriptor.0,
            ))?
        } else {
            face
        };
        // Core Text's substitute for the character.
        let mut units = [0u16; 2];
        let units = c.encode_utf16(&mut units).to_vec();
        let text = Owned::new(CFStringCreateWithCharacters(
            std::ptr::null(),
            units.as_ptr(),
            units.len() as isize,
        ))?;
        let range = CFRange {
            location: 0,
            length: units.len() as isize,
        };
        // With no language, as Blink asks it (a language picks Chrome's
        // per-script standard font first: `standard_families`).
        let substitute = Owned::new(CTFontCreateForString(base.0, text.0, range))?;
        let name = Owned::new(CTFontCopyPostScriptName(substitute.0))?;
        let name = string(name.0);
        if name
            .as_deref()
            .is_none_or(|name| name == "LastResort" || name == ".LastResort")
        {
            return None;
        }
        // Emoji in Apple Color Emoji itself, as Blink draws them
        // (`kColorEmojiFontMac`), not the interface face Core Text gives
        // system-ui (`.AppleColorEmojiUI`, the collection's second): that
        // face's bitmaps sit 1/8 em higher and further right, and are
        // tracked wider.
        if name.as_deref() == Some(".AppleColorEmojiUI")
            && let Some(emoji) = emoji_font(size)
        {
            return Some((emoji, units));
        }
        // Its family again at Blink's weight, where it differs, if that face
        // holds the character.
        let wanted = core_text_weight(weight);
        let substitute_weight = weight_trait(substitute.0).unwrap_or(0.);
        if (substitute_weight - wanted).abs() < 1e-3 {
            return Some((substitute, units));
        }
        let family = Owned::new(CTFontCopyFamilyName(substitute.0))?;
        let symbolic = number_i32(CTFontGetSymbolicTraits(base.0) as i32)?;
        let weight_value = number_f64(wanted)?;
        let traits = dictionary(&[
            (kCTFontSymbolicTrait, symbolic.0),
            (kCTFontWeightTrait, weight_value.0),
        ])?;
        let attributes = dictionary(&[
            (kCTFontFamilyNameAttribute, family.0),
            (kCTFontTraitsAttribute, traits.0),
        ])?;
        let descriptor = Owned::new(CTFontDescriptorCreateWithAttributes(attributes.0))?;
        let Some(best) = Owned::new(CTFontCreateWithFontDescriptor(
            descriptor.0,
            size,
            std::ptr::null(),
        )) else {
            return Some((substitute, units));
        };
        let differs = weight_trait(best.0).is_some_and(|w| (w - substitute_weight).abs() >= 1e-3)
            || CTFontGetSymbolicTraits(best.0) != CTFontGetSymbolicTraits(substitute.0);
        let holds = Owned::new(CTFontCopyCharacterSet(best.0))
            .is_some_and(|set| CFCharacterSetIsLongCharacterMember(set.0, u32::from(c)));
        Some((if differs && holds { best } else { substitute }, units))
    }
}

/// A font's file, if it has one.
fn file_of(font: CFTypeRef) -> Option<std::path::PathBuf> {
    // SAFETY: a live font's URL attribute, read into a buffer of its length.
    unsafe {
        let url = Owned::new(CTFontCopyAttribute(font, kCTFontURLAttribute))?;
        let mut buffer = [0u8; 1024];
        if !CFURLGetFileSystemRepresentation(
            url.0,
            true,
            buffer.as_mut_ptr(),
            buffer.len() as isize,
        ) {
            return None;
        }
        let end = buffer.iter().position(|&b| b == 0)?;
        Some(std::path::PathBuf::from(
            String::from_utf8_lossy(&buffer[..end]).into_owned(),
        ))
    }
}

/// system-ui's file (SF's), which a run in it falls back from as system-ui.
static SYSTEM_UI_FILE: std::sync::LazyLock<Option<std::path::PathBuf>> =
    std::sync::LazyLock::new(|| {
        // SAFETY: a font made here, released once.
        let ui = Owned::new(unsafe {
            CTFontCreateUIFontForLanguage(UI_FONT_SYSTEM, 12., std::ptr::null())
        })?;
        file_of(ui.0)
    });

/// A face made from its bytes: its PostScript name, index and length.
type MadeKey = (String, u32, usize);

thread_local! {
    /// The Core Text descriptors of faces made from their bytes (an app's
    /// own fonts), by `MadeKey`: a few an app.
    static MADE: std::cell::RefCell<Vec<(MadeKey, Owned)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// The run's face `id` in `db` as Core Text has it at `size`, to fall back
/// from as Blink does: none for system-ui's (asked for as system-ui), an
/// installed face by its name, an app's own from its bytes.
fn run_font(
    db: &cosmic_text::fontdb::Database,
    id: cosmic_text::fontdb::ID,
    size: f64,
) -> Option<Owned> {
    let info = db.face(id)?;
    let file = match &info.source {
        cosmic_text::fontdb::Source::File(path)
        | cosmic_text::fontdb::Source::SharedFile(path, _) => Some(path.as_path()),
        cosmic_text::fontdb::Source::Binary(_) => None,
    };
    if file.is_some() && file == SYSTEM_UI_FILE.as_deref() {
        return None;
    }
    let name = &info.post_script_name;
    // SAFETY: Core Text and Core Foundation calls on objects made here,
    // each released once (`Owned`), null results checked; the face's bytes
    // copied into a CFData while lent.
    unsafe {
        if let Some(file) = file {
            let cf_name = Owned::new(CFStringCreateWithBytes(
                std::ptr::null(),
                name.as_ptr(),
                name.len() as isize,
                UTF8,
                false,
            ))?;
            let font = Owned::new(CTFontCreateWithName(cf_name.0, size, std::ptr::null()));
            if let Some(font) = font.filter(|font| file_of(font.0).as_deref() == Some(file)) {
                return Some(font);
            }
        }
        let made = |descriptor: &Owned| {
            Owned::new(CTFontCreateWithFontDescriptor(
                descriptor.0,
                size,
                std::ptr::null(),
            ))
        };
        MADE.with_borrow_mut(|kept| {
            db.with_face_data(id, |data, index| {
                let key = (name.clone(), index, data.len());
                if let Some((_, descriptor)) = kept.iter().find(|(known, _)| *known == key) {
                    return made(descriptor);
                }
                let bytes = Owned::new(CFDataCreate(
                    std::ptr::null(),
                    data.as_ptr(),
                    data.len() as isize,
                ))?;
                let all = Owned::new(CTFontManagerCreateFontDescriptorsFromData(bytes.0))?;
                if !is(all.0, CFArrayGetTypeID()) || CFArrayGetCount(all.0) <= index as isize {
                    return None;
                }
                let descriptor = CFArrayGetValueAtIndex(all.0, index as isize);
                // (Got from the array: retained to be kept past it.)
                let descriptor = Owned::new(CFRetain(descriptor))?;
                let font = made(&descriptor);
                if kept.len() == 8 {
                    kept.remove(0);
                }
                kept.push((key, descriptor));
                font
            })
            .flatten()
        })
    }
}

/// `font`'s weight axis's value: as set, else the axis's default; none
/// without the axis.
fn wght(font: CFTypeRef) -> Option<f64> {
    // SAFETY: a live font's variation and axes, read by constant keys and
    // the axis's tag.
    unsafe {
        let tag = number_i32(WGHT)?;
        // (Each object of the type it's read as: Apple Color Emoji's UI
        // face gave one Core Foundation trapped on, read as another.)
        let dictionary = CFDictionaryGetTypeID();
        if let Some(variation) = Owned::new(CTFontCopyVariation(font))
            && is(variation.0, dictionary)
            && let Some(value) = read_f64(CFDictionaryGetValue(variation.0, tag.0))
        {
            return Some(value);
        }
        let axes = Owned::new(CTFontCopyVariationAxes(font))?;
        if !is(axes.0, CFArrayGetTypeID()) {
            return None;
        }
        (0..CFArrayGetCount(axes.0)).find_map(|i| {
            let axis = CFArrayGetValueAtIndex(axes.0, i);
            if !is(axis, dictionary) {
                return None;
            }
            let id = read_f64(CFDictionaryGetValue(
                axis,
                kCTFontVariationAxisIdentifierKey,
            ))?;
            (id as i32 == WGHT)
                .then(|| {
                    read_f64(CFDictionaryGetValue(
                        axis,
                        kCTFontVariationAxisDefaultValueKey,
                    ))
                })
                .flatten()
        })
    }
}

#[link(name = "objc")]
unsafe extern "C" {
    fn objc_autoreleasePoolPush() -> *mut c_void;
    fn objc_autoreleasePoolPop(pool: *mut c_void);
}
/// An autorelease pool while it lives: what Core Text hands back autoreleased
/// as a character's face is looked up goes as the lookup ends. Text is laid
/// out outside a frame's drawing, where only an app's event loop drains a
/// pool: laid out without one (headless, on a thread of its own), a page's
/// new characters kept some 9 MB.
struct Pool(*mut c_void);
impl Pool {
    fn push() -> Self {
        // SAFETY: popped by this value's drop, on this thread (not Send),
        // after any pool pushed inside it.
        Self(unsafe { objc_autoreleasePoolPush() })
    }
}
impl Drop for Pool {
    fn drop(&mut self) {
        // SAFETY: the pool `push` made, on its thread.
        unsafe { objc_autoreleasePoolPop(self.0) }
    }
}

/// The face Core Text, as Chrome asks it, draws `c` in at `weight` and
/// `size` (pixels; 0 for 12), for cosmic-text's fallback
/// (`FontSystem::set_platform_fallback`).
pub(crate) fn face(c: char, weight: u16, size: u16, base: Option<Base>) -> Option<PlatformFace> {
    let _pool = Pool::push();
    let size = if size == 0 { 12. } else { f64::from(size) };
    let (font, _) = fallback_font(c, weight, size, base)?;
    // SAFETY: the font's name, read once.
    let name = string(unsafe { Owned::new(CTFontCopyPostScriptName(font.0))? }.0)?;
    let path = file_of(font.0)?;
    let wght = wght(font.0).map_or(weight, |w| w.round().clamp(1., 1000.) as u16);
    // `ZGX_LOG_FACES=1`: each character's face as it is first asked for
    // (once a character, weight and size: cosmic-text keeps the answer).
    if *LOG_FACES {
        eprintln!(
            "zgx: {c} (U+{:04X}) at {size} px, weight {weight}: {name} (wght {wght}), {}",
            u32::from(c),
            path.display()
        );
    }
    Some(PlatformFace {
        post_script_name: name,
        path,
        weight: wght,
    })
}

/// Core Text's own measure of `c` in the face it falls back to from
/// system-ui at `weight` and `size`: that face's PostScript name and the
/// character's advance in pixels, tracking included. For tests, against
/// what zgx shapes.
#[doc(hidden)]
pub fn core_text_advance(c: char, weight: u16, size: f32) -> Option<(String, f64)> {
    core_text_advance_from(c, weight, size, None)
}

/// `core_text_advance` from the run's face `base` (none: system-ui).
#[doc(hidden)]
pub fn core_text_advance_from(
    c: char,
    weight: u16,
    size: f32,
    base: Option<(&cosmic_text::fontdb::Database, cosmic_text::fontdb::ID)>,
) -> Option<(String, f64)> {
    let _pool = Pool::push();
    let (font, units) = fallback_font(c, weight, f64::from(size), base)?;
    // Blink's last step (`FontPlatformDataFromCTFont`): the face's optical
    // size is the text's, which Core Text clamps to the axis; its other
    // axes as they are.
    let font = with_optical(font, f64::from(size))?;
    let mut glyphs = vec![0u16; units.len()];
    // SAFETY: the font's glyph for the character's units, and its advance.
    unsafe {
        if !CTFontGetGlyphsForCharacters(
            font.0,
            units.as_ptr(),
            glyphs.as_mut_ptr(),
            units.len() as isize,
        ) {
            return None;
        }
        let advance = CTFontGetAdvancesForGlyphs(
            font.0,
            HORIZONTAL,
            glyphs.as_ptr(),
            std::ptr::null_mut(),
            1,
        );
        let name = Owned::new(CTFontCopyPostScriptName(font.0))?;
        Some((string(name.0)?, advance))
    }
}

/// The size (pixels) Core Text sets Apple Color Emoji's glyphs at for `size`
/// pixels on the device, as Blink makes its fonts (no optical size:
/// `NSCTFontOpticalSizeAttribute` 0): its emoji's advance, an em at the
/// size it is set at. Below 25 it is larger (12 → 15, 16 → 20, 20 → 22),
/// and Chrome, laying out in device pixels, draws and advances emoji so.
/// Asked once a size (cosmic-text's `FontSystem::set_emoji_size`).
pub(crate) fn emoji_size(size: u16) -> f32 {
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
    static SIZES: [AtomicU32; 25] = [const { AtomicU32::new(0) }; 25];
    let Some(kept) = SIZES.get(usize::from(size)) else {
        return f32::from(size);
    };
    match kept.load(Relaxed) {
        0 => {
            let _pool = Pool::push();
            let set = emoji_advance(f64::from(size)).map_or(f32::from(size), |a| a as f32);
            kept.store(set.to_bits(), Relaxed);
            set
        }
        bits => f32::from_bits(bits),
    }
}

/// Core Text's advance of Apple Color Emoji's 😀 at `size`, with no optical
/// size (`emoji_size`).
fn emoji_advance(size: f64) -> Option<f64> {
    let utf16 = |text: &str| text.encode_utf16().collect::<Vec<u16>>();
    let (name, smiley) = (utf16("AppleColorEmoji"), utf16("😀"));
    // SAFETY: a string of the units above and a font made by name, each
    // released once; one glyph's advance.
    unsafe {
        let name = Owned::new(CFStringCreateWithCharacters(
            std::ptr::null(),
            name.as_ptr(),
            name.len() as isize,
        ))?;
        let font = Owned::new(CTFontCreateWithName(name.0, size, std::ptr::null()))?;
        let font = Owned::new(without_optical_size(font.0, size)?)?;
        let mut glyphs = [0u16; 2];
        if !CTFontGetGlyphsForCharacters(
            font.0,
            smiley.as_ptr(),
            glyphs.as_mut_ptr(),
            smiley.len() as isize,
        ) {
            return None;
        }
        let advance = CTFontGetAdvancesForGlyphs(
            font.0,
            HORIZONTAL,
            glyphs.as_ptr(),
            std::ptr::null_mut(),
            1,
        );
        (advance > 0.).then_some(advance)
    }
}

/// A copy of `font` at `size` with no optical size
/// (`NSCTFontOpticalSizeAttribute` 0), as Chrome asks Core Text for an emoji
/// face: Apple Color Emoji sets its glyphs larger so below 25 pixels
/// (`emoji_size`). Owned by the caller, who releases it once.
pub(crate) fn without_optical_size(font: CFTypeRef, size: f64) -> Option<CFTypeRef> {
    let key: Vec<u16> = "NSCTFontOpticalSizeAttribute".encode_utf16().collect();
    // SAFETY: a string of the units above, a number, a dictionary and a
    // descriptor, each released once; the copy is handed over.
    unsafe {
        let key = Owned::new(CFStringCreateWithCharacters(
            std::ptr::null(),
            key.as_ptr(),
            key.len() as isize,
        ))?;
        let none = number_f64(0.)?;
        let attributes = dictionary(&[(key.0, none.0)])?;
        let descriptor = Owned::new(CTFontDescriptorCreateWithAttributes(attributes.0))?;
        let copy = CTFontCreateCopyWithAttributes(font, size, std::ptr::null(), descriptor.0);
        (!copy.is_null()).then_some(copy)
    }
}

/// `font` with its optical size axis at `size` (Core Text clamps it to the
/// axis), its other axes kept; itself without the axis.
fn with_optical(font: Owned, size: f64) -> Option<Owned> {
    // SAFETY: a live font's variation, copied and set by the axis's tag;
    // objects made here released once.
    unsafe {
        let tag = number_i32(OPSZ)?;
        let value = number_f64(size)?;
        if !has_axis(font.0, OPSZ) {
            return Some(font);
        }
        // Its variation as Core Text set it (a face at its defaults has
        // none), the optical size set in a copy.
        let current = match Owned::new(CTFontCopyVariation(font.0)) {
            Some(current) => current,
            None => dictionary(&[])?,
        };
        let variation = Owned::new(CFDictionaryCreateMutableCopy(
            std::ptr::null(),
            0,
            current.0,
        ))?;
        CFDictionarySetValue(variation.0, tag.0, value.0);
        let attributes = dictionary(&[(kCTFontVariationAttribute, variation.0)])?;
        let descriptor = Owned::new(CTFontDescriptorCreateWithAttributes(attributes.0))?;
        Owned::new(CTFontCreateCopyWithAttributes(
            font.0,
            size,
            std::ptr::null(),
            descriptor.0,
        ))
    }
}

/// Whether `font` has the axis `tag`.
fn has_axis(font: CFTypeRef, tag: i32) -> bool {
    // SAFETY: a live font's axes, read by a constant key.
    unsafe {
        let Some(axes) = Owned::new(CTFontCopyVariationAxes(font)) else {
            return false;
        };
        if !is(axes.0, CFArrayGetTypeID()) {
            return false;
        }
        (0..CFArrayGetCount(axes.0)).any(|i| {
            let axis = CFArrayGetValueAtIndex(axes.0, i);
            is(axis, CFDictionaryGetTypeID())
                && read_f64(CFDictionaryGetValue(
                    axis,
                    kCTFontVariationAxisIdentifierKey,
                ))
                .is_some_and(|id| id as i32 == tag)
        })
    }
}

/// The standard font for `locale`'s script tried for a character the text's
/// families lack, before Core Text's substitute: Chrome's for Japanese,
/// Korean and Chinese (`chrome_standard_families`), all sans. None for the
/// rest, where Chrome's is Times: a sans face's missing character (Geist
/// has no `…`) drew in a serif. Core Text's substitute from the system font
/// is AppKit's choice there, a sans (SF) at the text's weight.
pub(crate) fn standard_families(locale: &str) -> &'static [&'static str] {
    match chrome_standard_families(locale) {
        ["Times"] => &[],
        families => families,
    }
}

/// Chrome's standard font for `locale`'s script on macOS
/// (`locale_settings_mac.grd`'s `IDS_STANDARD_FONT_FAMILY_*`), which Blink
/// tries for a character the text's families lack before Core Text's
/// substitute (`FontFallbackList::GetFontData`'s `-webkit-standard`, by the
/// content language's script): Japanese, Korean, simplified and traditional
/// Chinese (Hong Kong and Macau take traditional), else Times. For text
/// drawn as Chrome draws it (`install_chrome_core_text_fallback`); zgx's
/// own is `standard_families`.
pub(crate) fn chrome_standard_families(locale: &str) -> &'static [&'static str] {
    let mut subtags = locale.split(['-', '_']).map(str::to_ascii_lowercase);
    let language = subtags.next().unwrap_or_default();
    let rest: Vec<String> = subtags.collect();
    let has = |tag: &str| rest.iter().any(|subtag| subtag == tag);
    match language.as_str() {
        "ja" => &["Hiragino Kaku Gothic ProN"],
        "ko" => &["Apple SD Gothic Neo"],
        "zh" if has("hant") || has("tw") || has("hk") || has("mo") => &["PingFang TC", "Heiti TC"],
        "zh" => &["PingFang SC", "STHeiti"],
        _ => &["Times"],
    }
}

/// Install Core Text's fallback on `fonts` (`FontSystem::set_platform_fallback`),
/// with the standard font of the language text is in first (the font
/// system's locale, which `FontSystem::set_language` sets), as zgx's own
/// font system has it:
/// for tests that make one of another locale.
#[doc(hidden)]
pub fn install_core_text_fallback(fonts: &mut cosmic_text::FontSystem) {
    fonts.set_platform_fallback(Some(Box::new(face)), standard_families);
    fonts.set_emoji_size(Some(emoji_size));
}

/// Install Core Text's fallback on `fonts` with Chrome's standard fonts
/// first (`chrome_standard_families`: Times for Latin text), for text drawn
/// as Chrome draws it.
#[doc(hidden)]
pub fn install_chrome_core_text_fallback(fonts: &mut cosmic_text::FontSystem) {
    fonts.set_platform_fallback(Some(Box::new(face)), chrome_standard_families);
    fonts.set_emoji_size(Some(emoji_size));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latin_text_has_no_standard_font_and_chromes_is_times() {
        assert_eq!(standard_families("en-US"), &[] as &[&str]);
        assert_eq!(standard_families("fr"), &[] as &[&str]);
        assert_eq!(standard_families("ja-JP"), &["Hiragino Kaku Gothic ProN"]);
        assert_eq!(
            standard_families("zh-Hant-HK"),
            &["PingFang TC", "Heiti TC"]
        );
        assert_eq!(chrome_standard_families("en-US"), &["Times"]);
        assert_eq!(chrome_standard_families("ko"), &["Apple SD Gothic Neo"]);
    }
}
