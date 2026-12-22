//! Glyphs drawn by DirectWrite (Windows), as Chrome draws them there, for
//! every face but a colour one's (`Font::is_color`), a pixel font's and one
//! DirectWrite can't read, whose glyphs are swash's (`text::glyph_image`).
//! Asked as Skia's DirectWrite scaler asks (`SkScalerContext_DW`) for
//! greyscale text where Chrome turns LCD text off (`--disable-lcd-text`, a
//! layer that can't take it): ClearType coverage (`DWRITE_TEXTURE_CLEARTYPE_3x1`)
//! averaged over each pixel's three subpixels (`kGenA8FromLCD`), with
//! DirectWrite's grid fitting on, as Chrome's medium hinting has it,
//! symmetric or not as the face's `gasp` table says, at the cache key's size
//! and subpixel offset. swash's coverage of the same outline differed from
//! Chrome's by more than 2 levels in nine pixels of ten along a stem's
//! edges, and DirectWrite's greyscale texture (some 40 levels) as much. The glyph comes out as swash's
//! would: an alpha mask placed from the pen position, for the atlas to take
//! like any other; Chrome's contrast is given it after
//! (`text::chrome_contrast`), as Skia gives it DirectWrite's.
use cosmic_text::{CacheKey, CacheKeyFlags, FontSystem, Placement, SwashContent, SwashImage};
use rustc_hash::FxHashMap;
use std::{
    cell::RefCell,
    sync::{Arc, Weak},
};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_AXIS_TAG, DWRITE_FONT_AXIS_VALUE,
    DWRITE_FONT_SIMULATIONS_NONE, DWRITE_GLYPH_OFFSET, DWRITE_GLYPH_RUN,
    DWRITE_GRID_FIT_MODE_DISABLED, DWRITE_GRID_FIT_MODE_ENABLED, DWRITE_MATRIX,
    DWRITE_MEASURING_MODE_NATURAL, DWRITE_RENDERING_MODE, DWRITE_RENDERING_MODE_NATURAL,
    DWRITE_RENDERING_MODE_NATURAL_SYMMETRIC, DWRITE_TEXT_ANTIALIAS_MODE_CLEARTYPE,
    DWRITE_TEXTURE_CLEARTYPE_3x1, DWriteCreateFactory, IDWriteFactory, IDWriteFactory2,
    IDWriteFactory6, IDWriteFontFace, IDWriteFontFace5, IDWriteFontFile, IDWriteFontResource,
    IDWriteInMemoryFontFileLoader,
};
use windows::core::{HSTRING, Interface};

/// DirectWrite font faces kept, by face, weight and optical size: a zoom or
/// an animated weight gives enough to clear it now and then.
const FACES: usize = 64;

/// DirectWrite's factory, and the loader of faces read from bytes (an
/// app's own fonts).
struct Factory {
    factory: IDWriteFactory6,
    analysis: IDWriteFactory2,
    loader: IDWriteInMemoryFontFileLoader,
}

/// A face as DirectWrite reads it, with what Skia chooses its drawing by.
struct Read {
    resource: IDWriteFontResource,
    /// Its `gasp` table's version and ranges (each its largest size, in
    /// pixels, and its flags), if it has one Skia reads.
    gasp: Option<(u16, Vec<(u16, u16)>)>,
    /// Whether it carries TrueType instructions (`maxp`'s
    /// `maxSizeOfInstructions`), as Skia's `is_hinted` asks.
    hinted: bool,
    /// Whether it has a weight axis and an optical size axis.
    wght: bool,
    opsz: bool,
}

#[derive(Default)]
struct Cache {
    factory: Option<Option<Factory>>,
    /// Each face read (none: DirectWrite can't read it), with the font it
    /// was read from: an id is one database's, and another's (a second
    /// window's, a replaced face's) can be the same.
    faces: FxHashMap<cosmic_text::fontdb::ID, (Weak<cosmic_text::Font>, Option<Read>)>,
    /// Font faces made from them, by face, weight and optical size.
    instances: FxHashMap<(cosmic_text::fontdb::ID, u16, u16), IDWriteFontFace>,
}
thread_local! {
    static CACHE: RefCell<Cache> = RefCell::new(Cache::default());
}

/// The faces kept between glyphs let go, for an app at rest. The factory
/// stays.
pub(crate) fn rest() {
    CACHE.with_borrow_mut(|cache| {
        cache.faces.clear();
        cache.instances.clear();
    });
}

/// `key`'s glyph through DirectWrite, as Chrome draws Windows text; none for
/// a colour face's (emoji: swash draws their bitmaps and layers), a pixel
/// font's, an inline box's (it draws nothing), a synthetic bold's, or where
/// DirectWrite can't read the face or draws nothing of the glyph. Skia
/// emboldens a glyph Chrome asks bold of a face without one by stroking its
/// outline (`SkScalerContext::internalGetPath`) and fills that path itself,
/// not through DirectWrite: swash's outline, stroked alike, is that glyph.
pub(crate) fn glyph_image(fonts: &mut FontSystem, key: CacheKey) -> Option<SwashImage> {
    if key.flags.intersects(
        CacheKeyFlags::INLINE_BOX | CacheKeyFlags::PIXEL_FONT | CacheKeyFlags::FAKE_BOLD,
    ) {
        return None;
    }
    let face = fonts.get_font(key.font_id, key.font_weight)?;
    if face.is_color() {
        return None;
    }
    CACHE.with_borrow_mut(|cache| draw(cache, fonts, key, None))
}

/// `key`'s glyph through `matrix` (`[a, b, c, d]`, y down: a point at x, y
/// lands at a·x + c·y, b·x + d·y) from `offset` pixels (y down), as Chrome
/// draws turned text on Windows: Skia's DirectWrite scaler takes the
/// matrix's vertical scale into the em size (`computeMatrices`,
/// `kVertical`), chooses its rendering as for upright text at that size,
/// and gives DirectWrite the rest of the matrix (`fXform`). None where
/// `glyph_image` gives none, or for a matrix that flattens the glyph.
pub(crate) fn glyph_image_transformed(
    fonts: &mut FontSystem,
    key: CacheKey,
    matrix: [f32; 4],
    offset: (f32, f32),
) -> Option<SwashImage> {
    if key
        .flags
        .intersects(CacheKeyFlags::INLINE_BOX | CacheKeyFlags::PIXEL_FONT)
    {
        return None;
    }
    let face = fonts.get_font(key.font_id, key.font_weight)?;
    if face.is_color() {
        return None;
    }
    CACHE.with_borrow_mut(|cache| draw(cache, fonts, key, Some((matrix, offset))))
}

/// `key`'s glyph through DirectWrite whatever its face; for tests to set
/// against swash's.
#[doc(hidden)]
pub fn direct_write_glyph(fonts: &mut FontSystem, key: CacheKey) -> Option<SwashImage> {
    CACHE.with_borrow_mut(|cache| draw(cache, fonts, key, None))
}

fn factory() -> Option<Factory> {
    // SAFETY: plain COM calls; each interface made is owned.
    unsafe {
        let factory: IDWriteFactory6 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).ok()?;
        let analysis: IDWriteFactory2 = factory.cast().ok()?;
        let loader = factory.CreateInMemoryFontFileLoader().ok()?;
        factory.RegisterFontFileLoader(&loader).ok()?;
        Some(Factory {
            factory,
            analysis,
            loader,
        })
    }
}

/// Face `id` as DirectWrite reads it: from its file where it has one (the
/// system's fonts), else from its bytes.
fn read(factory: &Factory, fonts: &mut FontSystem, id: cosmic_text::fontdb::ID) -> Option<Read> {
    let font = fonts.get_font(id, cosmic_text::fontdb::Weight::NORMAL)?;
    let face = fonts.db().face(id)?;
    let index = face.index;
    let path = match &face.source {
        cosmic_text::fontdb::Source::File(path)
        | cosmic_text::fontdb::Source::SharedFile(path, _) => Some(path.clone()),
        cosmic_text::fontdb::Source::Binary(_) => None,
    };
    // SAFETY: plain COM calls; the bytes passed are copied by the loader
    // (no owner given) before it returns.
    let resource = unsafe {
        let base: &IDWriteFactory = &factory.factory;
        let file: IDWriteFontFile = match &path {
            Some(path) => factory
                .factory
                .CreateFontFileReference(&HSTRING::from(path.as_os_str()), None)
                .ok()?,
            None => {
                let data = font.data();
                factory
                    .loader
                    .CreateInMemoryFontFileReference(
                        base,
                        data.as_ptr().cast(),
                        u32::try_from(data.len()).ok()?,
                        None,
                    )
                    .ok()?
            }
        };
        factory.factory.CreateFontResource(&file, index).ok()?
    };
    let swash = font.as_swash();
    let table = |tag: &[u8; 4]| swash.table(u32::from_be_bytes(*tag));
    let be16 = |data: &[u8], at: usize| {
        data.get(at..at + 2)
            .map(|b| u16::from_be_bytes([b[0], b[1]]))
    };
    // As Skia reads them (`get_gasp_range`, `is_hinted`).
    let gasp = table(b"gasp").and_then(|data| {
        let version = be16(data, 0)?;
        let count = usize::from(be16(data, 2)?);
        if version > 1 || count > 1024 {
            return None;
        }
        let ranges = (0..count)
            .map(|i| Some((be16(data, 4 + i * 4)?, be16(data, 6 + i * 4)?)))
            .collect::<Option<Vec<_>>>()?;
        Some((version, ranges))
    });
    let hinted = table(b"maxp").is_some_and(|data| {
        data.get(0..4) == Some(&[0, 1, 0, 0][..]) && be16(data, 26).is_some_and(|n| n != 0)
    });
    let axis = |tag: &[u8; 4]| {
        swash
            .variations()
            .find_by_tag(u32::from_be_bytes(*tag))
            .is_some()
    };
    Some(Read {
        resource,
        gasp,
        hinted,
        wght: axis(b"wght"),
        opsz: axis(b"opsz"),
    })
}

/// How Skia's DirectWrite scaler draws a face at `size` pixels: its
/// rendering mode and the size it draws at. A `gasp` table of version 1
/// says whether smoothing is symmetric; without one, a face above 20 pixels
/// or with no instructions is symmetric, and a hinted one below is drawn
/// at its rounded size, unsymmetric, as GDI's ClearType drew it. (Skia's
/// bitmap strikes, for faces with embedded bitmaps at their sizes, are
/// swash's outlines here.)
fn mode(read: &Read, size: f32) -> (DWRITE_RENDERING_MODE, f32) {
    let gdi = ((size * 64.).round() / 64.).max(1.);
    let ppem = gdi.round() as i32;
    let range = read.gasp.as_ref().and_then(|(version, ranges)| {
        let mut min = -1;
        for &(max, flags) in ranges {
            let max = i32::from(max);
            if min < ppem && ppem <= max {
                return Some((*version, flags));
            }
            min = max;
        }
        None
    });
    match range {
        Some((version, flags)) if version >= 1 => {
            let symmetric = flags & 0x8 != 0;
            match symmetric {
                true => (DWRITE_RENDERING_MODE_NATURAL_SYMMETRIC, size),
                false => (DWRITE_RENDERING_MODE_NATURAL, size),
            }
        }
        _ if size > 20. || !read.hinted => (DWRITE_RENDERING_MODE_NATURAL_SYMMETRIC, size),
        _ => (DWRITE_RENDERING_MODE_NATURAL, gdi),
    }
}

/// A turn for a glyph: its matrix and offset (`glyph_image_transformed`).
type Turn = ([f32; 4], (f32, f32));

fn draw(
    cache: &mut Cache,
    fonts: &mut FontSystem,
    key: CacheKey,
    turn: Option<Turn>,
) -> Option<SwashImage> {
    if cache.factory.is_none() {
        cache.factory = Some(factory());
    }
    let factory = cache.factory.as_ref()?.as_ref()?;
    let normal = fonts.get_font(key.font_id, cosmic_text::fontdb::Weight::NORMAL)?;
    let current = (cache.faces.get(&key.font_id))
        .is_some_and(|(from, _)| Weak::as_ptr(from) == Arc::as_ptr(&normal));
    if !current {
        cache.instances.retain(|slot, _| slot.0 != key.font_id);
        let read = read(factory, fonts, key.font_id);
        cache
            .faces
            .insert(key.font_id, (Arc::downgrade(&normal), read));
    }
    let read = cache.faces[&key.font_id].1.as_ref()?;
    let slot = (key.font_id, key.font_weight.0, key.font_optical);
    let face = match cache.instances.get(&slot) {
        Some(face) => face.clone(),
        None => {
            // At the weight it was shaped at, as swash sets `wght`, and at
            // its optical size where it was shaped at one.
            let tag = |t: &[u8; 4]| DWRITE_FONT_AXIS_TAG(u32::from_le_bytes(*t));
            let mut axes = Vec::new();
            if read.wght {
                axes.push(DWRITE_FONT_AXIS_VALUE {
                    axisTag: tag(b"wght"),
                    value: f32::from(key.font_weight.0),
                });
            }
            if read.opsz && key.font_optical > 0 {
                axes.push(DWRITE_FONT_AXIS_VALUE {
                    axisTag: tag(b"opsz"),
                    value: f32::from(key.font_optical),
                });
            }
            // SAFETY: a plain COM call; the face made is owned.
            let face: IDWriteFontFace5 = unsafe {
                read.resource
                    .CreateFontFace(DWRITE_FONT_SIMULATIONS_NONE, &axes)
                    .ok()?
            };
            let face: IDWriteFontFace = face.cast().ok()?;
            if cache.instances.len() >= FACES {
                cache.instances.clear();
            }
            cache.instances.insert(slot, face.clone());
            face
        }
    };
    // The matrix's vertical scale goes into the size, as Skia's does.
    let stretch = turn.map_or(1., |([_, _, c, d], _)| c.hypot(d));
    if !(stretch.is_finite() && stretch > 0.) {
        return None;
    }
    let size = f32::from_bits(key.font_size_bits) * stretch;
    let (mut rendering, at) = mode(read, size);
    let grid = match key.flags.contains(CacheKeyFlags::DISABLE_HINTING) {
        true => {
            rendering = DWRITE_RENDERING_MODE_NATURAL_SYMMETRIC;
            DWRITE_GRID_FIT_MODE_DISABLED
        }
        false => DWRITE_GRID_FIT_MODE_ENABLED,
    };
    // At its subpixel offset (y down here, up in the key), slanted as swash
    // slants a synthetic italic (14 degrees), then turned.
    let slant = match key.flags.contains(CacheKeyFlags::FAKE_ITALIC) {
        true => 14f32.to_radians().tan(),
        false => 0.,
    };
    let ([a, b, c, d], (dx, dy)) = turn.unwrap_or((
        [1., 0., 0., 1.],
        (key.x_bin.as_float(), -key.y_bin.as_float()),
    ));
    let transform = DWRITE_MATRIX {
        m11: a / stretch,
        m12: b / stretch,
        m21: (c - a * slant) / stretch,
        m22: (d - b * slant) / stretch,
        dx,
        dy,
    };
    let glyph = key.glyph_id;
    let advance = 0f32;
    let offset = DWRITE_GLYPH_OFFSET::default();
    let run = DWRITE_GLYPH_RUN {
        fontFace: std::mem::ManuallyDrop::new(Some(face)),
        fontEmSize: at,
        glyphCount: 1,
        glyphIndices: &glyph,
        glyphAdvances: &advance,
        glyphOffsets: &offset,
        isSideways: false.into(),
        bidiLevel: 0,
    };
    // SAFETY: the run's pointers are to locals alive through the calls; the
    // texture is as large as the bounds it is asked for.
    let drawn = unsafe {
        // As Skia asks: through `IDWriteFactory2` only to turn grid
        // fitting off, else the first factory's (DirectWrite 2's is poor at
        // ClearType with grid fitting, Skia notes).
        let analysis = match grid == DWRITE_GRID_FIT_MODE_DISABLED {
            true => factory.analysis.CreateGlyphRunAnalysis(
                &run,
                Some(&transform),
                rendering,
                DWRITE_MEASURING_MODE_NATURAL,
                grid,
                DWRITE_TEXT_ANTIALIAS_MODE_CLEARTYPE,
                0.,
                0.,
            ),
            false => {
                let base: &IDWriteFactory = &factory.factory;
                base.CreateGlyphRunAnalysis(
                    &run,
                    1.,
                    Some(&transform),
                    rendering,
                    DWRITE_MEASURING_MODE_NATURAL,
                    0.,
                    0.,
                )
            }
        };
        analysis.and_then(|analysis| {
            let bounds: RECT = analysis.GetAlphaTextureBounds(DWRITE_TEXTURE_CLEARTYPE_3x1)?;
            if bounds.left >= bounds.right || bounds.top >= bounds.bottom {
                return Ok(None);
            }
            let (w, h) = (
                (bounds.right - bounds.left) as usize,
                (bounds.bottom - bounds.top) as usize,
            );
            let mut rgb = vec![0u8; w * h * 3];
            analysis.CreateAlphaTexture(DWRITE_TEXTURE_CLEARTYPE_3x1, &bounds, &mut rgb)?;
            // Each pixel's three subpixels' mean, as Skia's `RGBToA8`.
            let data = (rgb.as_chunks::<3>().0.iter())
                .map(|&[r, g, b]| ((u16::from(r) + u16::from(g) + u16::from(b)) / 3) as u8)
                .collect();
            Ok(Some((bounds, w, h, data)))
        })
    };
    // The run's face reference, given back.
    drop(std::mem::ManuallyDrop::into_inner(run.fontFace));
    let (bounds, w, h, data) = drawn.ok()??;
    let mut image = SwashImage::new();
    image.content = SwashContent::Mask;
    image.placement = Placement {
        left: bounds.left,
        top: -bounds.top,
        width: w as u32,
        height: h as u32,
    };
    image.data = data;
    Some(image)
}
