//! Reusable shaped text geometry for editor hit testing, carets and bidi selections.
pub use cosmic_text::Affinity;
use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping};

/// `key`'s glyph image: swash's, on macOS thickened as `key`'s `SMOOTHING`
/// says, exactly as CoreGraphics thickens macOS's own text (its outline
/// dilated by `(0.0058 + 0.01 * level) * size` pixels, at most 0.3, read
/// from CoreGraphics); Core Text's only for a face whose shapes swash can't
/// draw (macOS 26's PingFang, `hvgl` only). On Windows DirectWrite's, as
/// Chrome asks it (`direct_write_glyphs`), swash's for a face it can't draw.
/// On Windows and Linux a mask's coverage takes Chrome's text contrast
/// there for `SMOOTHING`'s level (`chrome_contrast`).
/// Asked only on a glyph cache
/// miss. None past `MAX_GLYPH_SIZE` pixels: its mask grows with the size
/// squared, so a script's `size = 1e6` (or a canvas zoomed far in) would
/// ask for more memory than there is.
#[doc(hidden)]
pub fn glyph_image(
    swash: &mut cosmic_text::SwashCache,
    fonts: &mut FontSystem,
    key: cosmic_text::CacheKey,
) -> Option<cosmic_text::SwashImage> {
    let mut kept = std::mem::take(&mut swash.image_cache);
    let image = glyph_coverage(swash, fonts, key, Some(&mut kept)).map(|(image, contrast)| {
        let mut image = image.into_owned();
        if let Some(table) = contrast {
            for a in &mut image.data {
                *a = table[usize::from(*a)];
            }
        }
        image
    });
    swash.image_cache = kept;
    image
}
/// `glyph_image` before Chrome's contrast: the coverage, and for a mask on
/// Windows and Linux the table that gives it its class's (`chrome_contrast`),
/// for a caller that copies the mask anyway to take it there (the GPU
/// renderer's atlas texels). A coverage kept in `kept` (the swash cache's
/// image map, taken out of it while the caller reads one) is lent, not
/// copied; with none (a caller drawing its glyphs in one class), nothing
/// is kept.
#[doc(hidden)]
pub fn glyph_coverage<'a, S: std::hash::BuildHasher>(
    swash: &mut cosmic_text::SwashCache,
    fonts: &mut FontSystem,
    key: cosmic_text::CacheKey,
    kept: Option<
        &'a mut std::collections::HashMap<
            cosmic_text::CacheKey,
            Option<cosmic_text::SwashImage>,
            S,
        >,
    >,
) -> Option<(
    std::borrow::Cow<'a, cosmic_text::SwashImage>,
    Option<&'static [u8; 256]>,
)> {
    use std::borrow::Cow;
    let size = f32::from_bits(key.font_size_bits);
    if size.is_nan() || size > MAX_GLYPH_SIZE {
        return None;
    }
    // On macOS, Core Text's, as macOS and Chrome draw it: swash's outlines
    // cover the same area, but Core Graphics' coverage differs at small
    // sizes (a stem's top row whole where swash's is half), so a line of
    // Geist at 12px had 5% less ink than Chrome's and AppKit's, which match.
    // Elsewhere, and for a colour face or one Core Text can't read, swash's,
    // thickened by `SMOOTHING` as CoreGraphics would (zgx's swash fork,
    // `Render::dilate_box`).
    #[cfg(target_os = "macos")]
    if let Some(image) = crate::core_text_glyphs::glyph_image(fonts, key) {
        return Some((Cow::Owned(image), None));
    }
    let Some(platform) = ChromeText::HERE else {
        return drawn(swash, fonts, key).map(|image| (Cow::Owned(image), None));
    };
    // Every class's mask is one coverage given its class's table: drawn
    // once, at level 0's key, and kept in the swash cache's image map
    // (`KEPT_COVERAGE` at most, till the renderer rests: `GpuRenderer::trim`)
    // for the other classes' (a colour's own glyphs, beside the same
    // text's in another colour).
    let plain = smoothed(key, 0);
    let coverage = match kept {
        Some(kept) => {
            if kept.len() >= KEPT_COVERAGE && !kept.contains_key(&plain) {
                kept.clear();
            }
            Cow::Borrowed(
                kept.entry(plain)
                    .or_insert_with(|| drawn(swash, fonts, plain))
                    .as_ref()?,
            )
        }
        None => Cow::Owned(drawn(swash, fonts, plain)?),
    };
    let level = ((key.flags & cosmic_text::CacheKeyFlags::SMOOTHING).bits() >> 6) as u8;
    let contrast = (coverage.content == cosmic_text::SwashContent::Mask)
        .then(|| chrome_contrast_table(level, platform));
    Some((coverage, contrast))
}
/// The most glyphs' coverage `glyph_image` keeps for their other classes:
/// a few hundred kilobytes of small masks.
const KEPT_COVERAGE: usize = 1024;
/// `key`'s glyph as its rasterizer draws it: on Windows DirectWrite's, as
/// Chrome draws it there (`direct_write_glyphs`), else swash's.
fn drawn(
    swash: &mut cosmic_text::SwashCache,
    fonts: &mut FontSystem,
    key: cosmic_text::CacheKey,
) -> Option<cosmic_text::SwashImage> {
    #[cfg(target_os = "windows")]
    if let Some(image) = crate::direct_write_glyphs::glyph_image(fonts, key) {
        return Some(image);
    }
    swash.get_image_uncached(fonts, key)
}
/// The platforms whose text zgx gives Chrome's contrast (`chrome_contrast`),
/// each with the gamma and contrast Chromium builds Skia with there
/// (`skia/BUILD.gn`).
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChromeText {
    /// sRGB gamma, contrast 1 (`SK_GAMMA_SRGB`, `SK_GAMMA_CONTRAST=1.0`).
    Windows,
    /// Gamma 1.2, contrast 0.2 (`SK_GAMMA_EXPONENT=1.2`,
    /// `SK_GAMMA_CONTRAST=0.2`).
    Linux,
}
impl ChromeText {
    /// This platform's, where zgx draws text as Chrome does there: none on
    /// macOS, whose font smoothing thickens the glyph instead.
    pub const HERE: Option<ChromeText> = if cfg!(target_os = "windows") {
        Some(ChromeText::Windows)
    } else if cfg!(target_os = "linux") {
        Some(ChromeText::Linux)
    } else {
        None
    };
}
/// A glyph mask's coverage `a` as Chrome draws text on `platform`, for
/// `text::smoothing`'s `level`, the text's luminance class (0, black, to 7,
/// white): Skia's preblend table for the class against its opposite ground
/// (`SkMaskGamma`'s `SkTMaskGamma_build_correcting_lut`), the class's
/// luminance its 3 bits repeated through a byte (`sk_t_scale255`), with the
/// platform's gamma and contrast. On Windows, measured from Chrome's text
/// over DirectWrite's own coverage: black text's mid coverage drawn lighter
/// (a half-covered pixel 0.46), its nearly whole coverage firmer, and white
/// text's coverage sRGB-encoded (a half-covered pixel 188), as the table
/// says to a level; with contrast 0.5 dark text was 2 to 9 levels off. On
/// Linux, gamma 1.2 and a fifth of the contrast change it far less (white
/// text's half-covered pixel 144).
#[doc(hidden)]
pub fn chrome_contrast(a: u8, level: u8, platform: ChromeText) -> u8 {
    chrome_contrast_table(level, platform)[usize::from(a)]
}
/// `chrome_contrast` for every coverage at `level` on `platform`: Skia's
/// tables (`chrome_contrast_tables`, made by its formula there, to the
/// byte with glibc's and Apple's `powf` alike), kept as data so no text
/// works them out.
fn chrome_contrast_table(level: u8, platform: ChromeText) -> &'static [u8; 256] {
    let tables = match platform {
        ChromeText::Windows => &WINDOWS_CONTRAST,
        ChromeText::Linux => &LINUX_CONTRAST,
    };
    &tables[usize::from(level.min(7))]
}
/// Skia's preblend tables on Windows, by luminance class: sRGB gamma,
/// contrast 1.
#[rustfmt::skip]
static WINDOWS_CONTRAST: [[u8; 256]; 8] = [
    [
          0,   1,   2,   3,   4,   4,   5,   6,   7,   8,   9,  10,  11,  11,  12,  13,
         14,  15,  16,  17,  18,  19,  19,  20,  21,  22,  23,  24,  25,  26,  27,  28,
         28,  29,  30,  31,  32,  33,  34,  35,  36,  37,  37,  38,  39,  40,  41,  42,
         43,  44,  45,  46,  47,  47,  48,  49,  50,  51,  52,  53,  54,  55,  56,  57,
         58,  58,  59,  60,  61,  62,  63,  64,  65,  66,  67,  68,  69,  70,  71,  72,
         72,  73,  74,  75,  76,  77,  78,  79,  80,  81,  82,  83,  84,  85,  86,  87,
         88,  88,  89,  90,  91,  92,  93,  94,  95,  96,  97,  98,  99, 100, 101, 102,
        103, 104, 105, 106, 107, 108, 109, 110, 111, 112, 113, 114, 115, 116, 117, 118,
        119, 120, 121, 122, 122, 123, 124, 125, 126, 127, 128, 129, 130, 131, 132, 133,
        135, 136, 137, 138, 139, 140, 141, 142, 143, 144, 145, 146, 147, 148, 149, 150,
        151, 152, 153, 154, 155, 156, 157, 158, 159, 160, 161, 162, 163, 165, 166, 167,
        168, 169, 170, 171, 172, 173, 174, 175, 176, 177, 179, 180, 181, 182, 183, 184,
        185, 186, 187, 188, 190, 191, 192, 193, 194, 195, 196, 198, 199, 200, 201, 202,
        203, 204, 206, 207, 208, 209, 210, 212, 213, 214, 215, 216, 218, 219, 220, 221,
        223, 224, 225, 226, 228, 229, 230, 231, 233, 234, 235, 237, 238, 239, 241, 242,
        244, 245, 246, 248, 249, 250, 251, 252, 253, 253, 254, 254, 255, 255, 255, 255,
    ],
    [
          0,   1,   2,   3,   4,   4,   5,   6,   7,   8,   9,  10,  11,  12,  12,  13,
         14,  15,  16,  17,  18,  19,  20,  20,  21,  22,  23,  24,  25,  26,  27,  28,
         29,  29,  30,  31,  32,  33,  34,  35,  36,  37,  38,  38,  39,  40,  41,  42,
         43,  44,  45,  46,  47,  48,  49,  49,  50,  51,  52,  53,  54,  55,  56,  57,
         58,  59,  60,  60,  61,  62,  63,  64,  65,  66,  67,  68,  69,  70,  71,  72,
         72,  73,  74,  75,  76,  77,  78,  79,  80,  81,  82,  83,  84,  85,  86,  87,
         87,  88,  89,  90,  91,  92,  93,  94,  95,  96,  97,  98,  99, 100, 101, 102,
        103, 104, 105, 106, 107, 107, 108, 109, 110, 111, 112, 113, 114, 115, 116, 117,
        118, 119, 120, 121, 122, 123, 124, 125, 126, 127, 128, 129, 130, 131, 132, 133,
        134, 135, 136, 137, 138, 139, 140, 141, 142, 143, 144, 145, 146, 147, 148, 149,
        150, 151, 152, 153, 154, 155, 156, 157, 158, 159, 160, 161, 162, 163, 164, 165,
        166, 167, 168, 169, 170, 171, 172, 173, 174, 175, 176, 177, 179, 180, 181, 182,
        183, 184, 185, 186, 187, 188, 189, 190, 191, 192, 193, 194, 196, 197, 198, 199,
        200, 201, 202, 203, 204, 205, 206, 208, 209, 210, 211, 212, 213, 214, 215, 217,
        218, 219, 220, 221, 222, 223, 225, 226, 227, 228, 229, 230, 232, 233, 234, 235,
        236, 238, 239, 240, 241, 242, 244, 245, 246, 247, 249, 250, 251, 252, 254, 255,
    ],
    [
          0,   1,   2,   3,   4,   5,   6,   7,   8,   9,   9,  10,  11,  12,  13,  14,
         15,  16,  17,  18,  19,  20,  21,  22,  23,  24,  25,  26,  27,  28,  28,  29,
         30,  31,  32,  33,  34,  35,  36,  37,  38,  39,  40,  41,  42,  43,  44,  45,
         46,  47,  48,  49,  50,  51,  51,  52,  53,  54,  55,  56,  57,  58,  59,  60,
         61,  62,  63,  64,  65,  66,  67,  68,  69,  70,  71,  72,  73,  74,  75,  76,
         77,  78,  79,  80,  81,  82,  83,  84,  84,  85,  86,  87,  88,  89,  90,  91,
         92,  93,  94,  95,  96,  97,  98,  99, 100, 101, 102, 103, 104, 105, 106, 107,
        108, 109, 110, 111, 112, 113, 114, 115, 116, 117, 118, 119, 120, 121, 122, 123,
        124, 125, 126, 127, 128, 129, 130, 131, 132, 133, 134, 135, 136, 137, 138, 139,
        140, 141, 142, 143, 144, 145, 146, 147, 148, 149, 150, 151, 152, 153, 154, 155,
        156, 157, 158, 159, 160, 161, 162, 163, 164, 165, 166, 167, 168, 169, 170, 171,
        172, 173, 175, 176, 177, 178, 179, 180, 181, 182, 183, 184, 185, 186, 187, 188,
        189, 190, 191, 192, 193, 194, 195, 196, 197, 198, 199, 200, 201, 202, 203, 204,
        205, 207, 208, 209, 210, 211, 212, 213, 214, 215, 216, 217, 218, 219, 220, 221,
        222, 223, 224, 225, 226, 227, 229, 230, 231, 232, 233, 234, 235, 236, 237, 238,
        239, 240, 241, 242, 243, 244, 245, 246, 248, 249, 250, 251, 252, 253, 254, 255,
    ],
    [
          0,   1,   2,   3,   4,   5,   7,   8,   9,  10,  11,  12,  13,  14,  15,  16,
         17,  18,  19,  21,  22,  23,  24,  25,  26,  27,  28,  29,  30,  31,  32,  33,
         35,  36,  37,  38,  39,  40,  41,  42,  43,  44,  45,  46,  47,  48,  49,  51,
         52,  53,  54,  55,  56,  57,  58,  59,  60,  61,  62,  63,  64,  65,  66,  67,
         69,  70,  71,  72,  73,  74,  75,  76,  77,  78,  79,  80,  81,  82,  83,  84,
         85,  86,  87,  88,  90,  91,  92,  93,  94,  95,  96,  97,  98,  99, 100, 101,
        102, 103, 104, 105, 106, 107, 108, 109, 110, 111, 112, 113, 114, 115, 116, 117,
        118, 119, 120, 122, 123, 124, 125, 126, 127, 128, 129, 130, 131, 132, 133, 134,
        135, 136, 137, 138, 139, 140, 141, 142, 143, 144, 145, 146, 147, 148, 149, 150,
        151, 152, 153, 154, 155, 156, 157, 158, 159, 160, 161, 162, 163, 164, 165, 166,
        167, 168, 169, 170, 171, 172, 173, 174, 174, 175, 176, 177, 178, 179, 180, 181,
        182, 183, 184, 185, 186, 187, 188, 189, 190, 191, 192, 193, 194, 195, 196, 197,
        198, 199, 199, 200, 201, 202, 203, 204, 205, 206, 207, 208, 209, 210, 211, 212,
        213, 214, 215, 215, 216, 217, 218, 219, 220, 221, 222, 223, 224, 225, 226, 226,
        227, 228, 229, 230, 231, 232, 233, 234, 235, 236, 236, 237, 238, 239, 240, 241,
        242, 243, 244, 244, 245, 246, 247, 248, 249, 250, 251, 252, 252, 253, 254, 255,
    ],
    [
          0,   1,   3,   4,   6,   7,   8,  10,  11,  12,  14,  15,  17,  18,  19,  21,
         22,  23,  25,  26,  27,  29,  30,  31,  32,  34,  35,  36,  38,  39,  40,  41,
         43,  44,  45,  46,  48,  49,  50,  51,  53,  54,  55,  56,  58,  59,  60,  61,
         62,  64,  65,  66,  67,  68,  70,  71,  72,  73,  74,  76,  77,  78,  79,  80,
         81,  83,  84,  85,  86,  87,  88,  89,  91,  92,  93,  94,  95,  96,  97,  98,
         99, 101, 102, 103, 104, 105, 106, 107, 108, 109, 110, 111, 112, 114, 115, 116,
        117, 118, 119, 120, 121, 122, 123, 124, 125, 126, 127, 128, 129, 130, 131, 132,
        133, 134, 135, 136, 137, 138, 139, 140, 141, 142, 143, 144, 145, 146, 147, 148,
        149, 150, 151, 152, 153, 154, 155, 156, 157, 158, 159, 160, 161, 162, 162, 163,
        164, 165, 166, 167, 168, 169, 170, 171, 172, 173, 174, 174, 175, 176, 177, 178,
        179, 180, 181, 182, 182, 183, 184, 185, 186, 187, 188, 189, 190, 190, 191, 192,
        193, 194, 195, 196, 196, 197, 198, 199, 200, 201, 201, 202, 203, 204, 205, 206,
        207, 207, 208, 209, 210, 211, 211, 212, 213, 214, 215, 216, 216, 217, 218, 219,
        220, 220, 221, 222, 223, 223, 224, 225, 226, 227, 227, 228, 229, 230, 230, 231,
        232, 233, 234, 234, 235, 236, 237, 237, 238, 239, 240, 240, 241, 242, 243, 243,
        244, 245, 246, 246, 247, 248, 249, 249, 250, 251, 251, 252, 253, 254, 254, 255,
    ],
    [
          0,   2,   4,   6,   8,  10,  12,  14,  16,  18,  20,  22,  24,  25,  27,  29,
         31,  32,  34,  36,  38,  39,  41,  42,  44,  46,  47,  49,  50,  52,  53,  55,
         56,  58,  59,  61,  62,  64,  65,  67,  68,  69,  71,  72,  74,  75,  76,  78,
         79,  80,  82,  83,  84,  85,  87,  88,  89,  90,  92,  93,  94,  95,  97,  98,
         99, 100, 101, 102, 104, 105, 106, 107, 108, 109, 110, 112, 113, 114, 115, 116,
        117, 118, 119, 120, 121, 122, 124, 125, 126, 127, 128, 129, 130, 131, 132, 133,
        134, 135, 136, 137, 138, 139, 140, 141, 142, 143, 144, 145, 146, 146, 147, 148,
        149, 150, 151, 152, 153, 154, 155, 156, 157, 158, 158, 159, 160, 161, 162, 163,
        164, 165, 166, 166, 167, 168, 169, 170, 171, 172, 172, 173, 174, 175, 176, 177,
        177, 178, 179, 180, 181, 181, 182, 183, 184, 185, 185, 186, 187, 188, 189, 189,
        190, 191, 192, 193, 193, 194, 195, 196, 196, 197, 198, 199, 199, 200, 201, 202,
        202, 203, 204, 205, 205, 206, 207, 208, 208, 209, 210, 210, 211, 212, 213, 213,
        214, 215, 215, 216, 217, 218, 218, 219, 220, 220, 221, 222, 222, 223, 224, 224,
        225, 226, 226, 227, 228, 228, 229, 230, 230, 231, 232, 232, 233, 234, 234, 235,
        236, 236, 237, 238, 238, 239, 240, 240, 241, 241, 242, 243, 243, 244, 245, 245,
        246, 246, 247, 248, 248, 249, 250, 250, 251, 251, 252, 253, 253, 254, 254, 255,
    ],
    [
          0,   4,   8,  12,  16,  19,  22,  25,  28,  31,  33,  36,  39,  41,  43,  46,
         48,  50,  52,  54,  56,  58,  60,  62,  64,  65,  67,  69,  71,  72,  74,  76,
         77,  79,  80,  82,  83,  85,  86,  88,  89,  91,  92,  93,  95,  96,  98,  99,
        100, 101, 103, 104, 105, 106, 108, 109, 110, 111, 112, 114, 115, 116, 117, 118,
        119, 120, 122, 123, 124, 125, 126, 127, 128, 129, 130, 131, 132, 133, 134, 135,
        136, 137, 138, 139, 140, 141, 142, 143, 144, 145, 146, 147, 147, 148, 149, 150,
        151, 152, 153, 154, 155, 155, 156, 157, 158, 159, 160, 161, 161, 162, 163, 164,
        165, 166, 166, 167, 168, 169, 170, 170, 171, 172, 173, 173, 174, 175, 176, 177,
        177, 178, 179, 180, 180, 181, 182, 183, 183, 184, 185, 185, 186, 187, 188, 188,
        189, 190, 190, 191, 192, 193, 193, 194, 195, 195, 196, 197, 197, 198, 199, 199,
        200, 201, 201, 202, 203, 203, 204, 205, 205, 206, 207, 207, 208, 209, 209, 210,
        210, 211, 212, 212, 213, 214, 214, 215, 215, 216, 217, 217, 218, 218, 219, 220,
        220, 221, 221, 222, 223, 223, 224, 224, 225, 226, 226, 227, 227, 228, 229, 229,
        230, 230, 231, 231, 232, 233, 233, 234, 234, 235, 235, 236, 236, 237, 238, 238,
        239, 239, 240, 240, 241, 241, 242, 242, 243, 244, 244, 245, 245, 246, 246, 247,
        247, 248, 248, 249, 249, 250, 250, 251, 251, 252, 252, 253, 253, 254, 254, 255,
    ],
    [
          0,  13,  22,  28,  34,  38,  42,  46,  50,  53,  56,  59,  61,  64,  66,  69,
         71,  73,  75,  77,  79,  81,  83,  85,  86,  88,  90,  92,  93,  95,  96,  98,
         99, 101, 102, 104, 105, 106, 108, 109, 110, 112, 113, 114, 115, 117, 118, 119,
        120, 121, 122, 124, 125, 126, 127, 128, 129, 130, 131, 132, 133, 134, 135, 136,
        137, 138, 139, 140, 141, 142, 143, 144, 145, 146, 147, 148, 148, 149, 150, 151,
        152, 153, 154, 155, 155, 156, 157, 158, 159, 159, 160, 161, 162, 163, 163, 164,
        165, 166, 167, 167, 168, 169, 170, 170, 171, 172, 173, 173, 174, 175, 175, 176,
        177, 178, 178, 179, 180, 180, 181, 182, 182, 183, 184, 185, 185, 186, 187, 187,
        188, 189, 189, 190, 190, 191, 192, 192, 193, 194, 194, 195, 196, 196, 197, 197,
        198, 199, 199, 200, 200, 201, 202, 202, 203, 203, 204, 205, 205, 206, 206, 207,
        208, 208, 209, 209, 210, 210, 211, 212, 212, 213, 213, 214, 214, 215, 215, 216,
        216, 217, 218, 218, 219, 219, 220, 220, 221, 221, 222, 222, 223, 223, 224, 224,
        225, 226, 226, 227, 227, 228, 228, 229, 229, 230, 230, 231, 231, 232, 232, 233,
        233, 234, 234, 235, 235, 236, 236, 237, 237, 238, 238, 238, 239, 239, 240, 240,
        241, 241, 242, 242, 243, 243, 244, 244, 245, 245, 246, 246, 246, 247, 247, 248,
        248, 249, 249, 250, 250, 251, 251, 251, 252, 252, 253, 253, 254, 254, 255, 255,
    ],
];
/// Skia's preblend tables on Linux, by luminance class: gamma 1.2,
/// contrast 0.2.
#[rustfmt::skip]
static LINUX_CONTRAST: [[u8; 256]; 8] = [
    [
          0,   1,   2,   3,   4,   5,   6,   7,   8,   9,  10,  11,  12,  13,  14,  15,
         16,  17,  18,  19,  20,  21,  22,  23,  24,  25,  26,  27,  28,  29,  30,  31,
         32,  33,  34,  35,  36,  37,  38,  39,  40,  41,  42,  43,  44,  44,  45,  46,
         47,  48,  49,  50,  51,  52,  53,  54,  55,  56,  57,  58,  59,  60,  61,  62,
         63,  64,  65,  66,  67,  68,  69,  70,  71,  72,  73,  74,  75,  76,  77,  77,
         78,  79,  80,  81,  82,  83,  84,  85,  86,  87,  88,  89,  90,  91,  92,  93,
         94,  95,  96,  97,  98,  99, 100, 101, 101, 102, 103, 104, 105, 106, 107, 108,
        109, 110, 111, 112, 113, 114, 115, 116, 117, 118, 119, 120, 121, 122, 122, 123,
        124, 125, 126, 127, 128, 129, 130, 131, 132, 133, 134, 135, 136, 137, 138, 139,
        140, 141, 142, 142, 143, 144, 145, 146, 147, 148, 149, 150, 151, 152, 153, 154,
        155, 156, 157, 158, 159, 160, 161, 162, 162, 163, 164, 165, 166, 167, 168, 169,
        170, 171, 172, 173, 174, 175, 176, 177, 178, 179, 180, 181, 182, 183, 184, 185,
        186, 187, 188, 189, 189, 190, 191, 192, 193, 194, 195, 196, 197, 198, 199, 200,
        201, 202, 203, 204, 205, 206, 207, 208, 209, 210, 211, 212, 213, 214, 215, 216,
        218, 219, 220, 221, 222, 223, 224, 225, 226, 227, 228, 229, 230, 231, 233, 234,
        235, 236, 237, 238, 239, 241, 242, 243, 244, 246, 247, 248, 250, 251, 253, 255,
    ],
    [
          0,   1,   2,   3,   4,   5,   6,   7,   8,   9,  10,  11,  12,  13,  14,  15,
         16,  17,  18,  19,  21,  22,  23,  24,  25,  26,  27,  28,  29,  30,  31,  32,
         33,  34,  35,  36,  37,  38,  39,  40,  41,  42,  43,  44,  45,  46,  47,  48,
         49,  50,  51,  52,  53,  54,  55,  56,  57,  58,  59,  60,  61,  62,  63,  64,
         65,  66,  67,  68,  69,  70,  71,  72,  73,  74,  75,  76,  77,  78,  79,  80,
         81,  82,  83,  84,  85,  86,  87,  88,  89,  90,  91,  92,  93,  94,  95,  96,
         97,  98,  99, 100, 101, 102, 103, 104, 105, 106, 107, 108, 109, 110, 111, 112,
        113, 114, 115, 116, 117, 118, 119, 120, 121, 122, 123, 124, 125, 126, 127, 128,
        129, 130, 131, 132, 133, 134, 134, 135, 136, 137, 138, 139, 140, 141, 142, 143,
        144, 145, 146, 147, 148, 149, 150, 151, 152, 153, 154, 155, 156, 157, 158, 159,
        160, 161, 162, 163, 164, 165, 166, 167, 168, 169, 170, 171, 172, 173, 174, 175,
        176, 177, 178, 179, 180, 181, 182, 183, 184, 185, 186, 187, 188, 188, 189, 190,
        191, 192, 193, 194, 195, 196, 197, 198, 199, 200, 201, 202, 203, 204, 205, 206,
        207, 208, 209, 210, 211, 212, 213, 214, 215, 216, 217, 218, 219, 220, 221, 222,
        223, 224, 225, 226, 227, 228, 229, 230, 231, 232, 233, 234, 235, 236, 237, 238,
        239, 240, 241, 243, 244, 245, 246, 247, 248, 249, 250, 251, 252, 253, 254, 255,
    ],
    [
          0,   1,   2,   3,   4,   5,   6,   7,   8,   9,  10,  12,  13,  14,  15,  16,
         17,  18,  19,  20,  21,  22,  23,  24,  25,  26,  27,  28,  29,  30,  31,  32,
         33,  34,  35,  36,  38,  39,  40,  41,  42,  43,  44,  45,  46,  47,  48,  49,
         50,  51,  52,  53,  54,  55,  56,  57,  58,  59,  60,  61,  62,  63,  64,  65,
         66,  67,  68,  69,  70,  71,  72,  73,  74,  75,  77,  78,  79,  80,  81,  82,
         83,  84,  85,  86,  87,  88,  89,  90,  91,  92,  93,  94,  95,  96,  97,  98,
         99, 100, 101, 102, 103, 104, 105, 106, 107, 108, 109, 110, 111, 112, 113, 114,
        115, 116, 117, 118, 119, 120, 121, 122, 123, 124, 125, 126, 127, 128, 129, 130,
        131, 132, 133, 134, 135, 136, 137, 138, 139, 140, 141, 142, 143, 144, 145, 146,
        147, 148, 149, 150, 151, 152, 153, 154, 155, 156, 157, 158, 159, 160, 161, 162,
        163, 164, 165, 166, 167, 168, 169, 169, 170, 171, 172, 173, 174, 175, 176, 177,
        178, 179, 180, 181, 182, 183, 184, 185, 186, 187, 188, 189, 190, 191, 192, 193,
        194, 195, 196, 197, 198, 199, 200, 201, 202, 203, 204, 205, 206, 207, 208, 209,
        210, 211, 211, 212, 213, 214, 215, 216, 217, 218, 219, 220, 221, 222, 223, 224,
        225, 226, 227, 228, 229, 230, 231, 232, 233, 234, 235, 236, 237, 238, 239, 240,
        241, 241, 242, 243, 244, 245, 246, 247, 248, 249, 250, 251, 252, 253, 254, 255,
    ],
    [
          0,   1,   2,   3,   4,   5,   6,   7,   9,  10,  11,  12,  13,  14,  15,  16,
         17,  18,  19,  20,  21,  22,  23,  25,  26,  27,  28,  29,  30,  31,  32,  33,
         34,  35,  36,  37,  38,  39,  40,  41,  42,  43,  45,  46,  47,  48,  49,  50,
         51,  52,  53,  54,  55,  56,  57,  58,  59,  60,  61,  62,  63,  64,  65,  66,
         67,  69,  70,  71,  72,  73,  74,  75,  76,  77,  78,  79,  80,  81,  82,  83,
         84,  85,  86,  87,  88,  89,  90,  91,  92,  93,  94,  95,  96,  97,  98,  99,
        100, 101, 102, 103, 104, 105, 106, 107, 109, 110, 111, 112, 113, 114, 115, 116,
        117, 118, 119, 120, 121, 122, 123, 124, 125, 126, 127, 128, 129, 130, 131, 132,
        133, 134, 135, 136, 137, 138, 139, 140, 141, 142, 143, 144, 145, 146, 147, 148,
        149, 150, 151, 152, 153, 154, 155, 156, 157, 157, 158, 159, 160, 161, 162, 163,
        164, 165, 166, 167, 168, 169, 170, 171, 172, 173, 174, 175, 176, 177, 178, 179,
        180, 181, 182, 183, 184, 185, 186, 187, 188, 189, 190, 191, 192, 193, 194, 195,
        196, 196, 197, 198, 199, 200, 201, 202, 203, 204, 205, 206, 207, 208, 209, 210,
        211, 212, 213, 214, 215, 216, 217, 217, 218, 219, 220, 221, 222, 223, 224, 225,
        226, 227, 228, 229, 230, 231, 232, 233, 234, 234, 235, 236, 237, 238, 239, 240,
        241, 242, 243, 244, 245, 246, 247, 248, 249, 249, 250, 251, 252, 253, 254, 255,
    ],
    [
          0,   1,   2,   3,   4,   6,   7,   8,   9,  10,  11,  12,  13,  14,  15,  16,
         18,  19,  20,  21,  22,  23,  24,  25,  26,  27,  28,  30,  31,  32,  33,  34,
         35,  36,  37,  38,  39,  40,  41,  42,  44,  45,  46,  47,  48,  49,  50,  51,
         52,  53,  54,  55,  56,  57,  58,  59,  61,  62,  63,  64,  65,  66,  67,  68,
         69,  70,  71,  72,  73,  74,  75,  76,  77,  78,  79,  80,  81,  83,  84,  85,
         86,  87,  88,  89,  90,  91,  92,  93,  94,  95,  96,  97,  98,  99, 100, 101,
        102, 103, 104, 105, 106, 107, 108, 109, 110, 111, 112, 113, 114, 115, 116, 117,
        118, 119, 120, 121, 122, 123, 124, 125, 126, 127, 128, 129, 130, 131, 132, 133,
        134, 135, 136, 137, 138, 139, 140, 141, 142, 143, 144, 145, 146, 147, 148, 149,
        150, 151, 152, 153, 154, 155, 156, 157, 158, 159, 160, 161, 162, 163, 164, 165,
        166, 167, 168, 169, 170, 171, 172, 173, 174, 175, 176, 177, 178, 179, 180, 180,
        181, 182, 183, 184, 185, 186, 187, 188, 189, 190, 191, 192, 193, 194, 195, 196,
        197, 198, 199, 200, 200, 201, 202, 203, 204, 205, 206, 207, 208, 209, 210, 211,
        212, 213, 214, 215, 216, 216, 217, 218, 219, 220, 221, 222, 223, 224, 225, 226,
        227, 228, 229, 229, 230, 231, 232, 233, 234, 235, 236, 237, 238, 239, 240, 240,
        241, 242, 243, 244, 245, 246, 247, 248, 249, 250, 250, 251, 252, 253, 254, 255,
    ],
    [
          0,   1,   2,   3,   5,   6,   7,   8,   9,  10,  12,  13,  14,  15,  16,  17,
         18,  19,  21,  22,  23,  24,  25,  26,  27,  28,  30,  31,  32,  33,  34,  35,
         36,  37,  38,  40,  41,  42,  43,  44,  45,  46,  47,  48,  49,  51,  52,  53,
         54,  55,  56,  57,  58,  59,  60,  61,  62,  63,  65,  66,  67,  68,  69,  70,
         71,  72,  73,  74,  75,  76,  77,  78,  79,  80,  81,  82,  84,  85,  86,  87,
         88,  89,  90,  91,  92,  93,  94,  95,  96,  97,  98,  99, 100, 101, 102, 103,
        104, 105, 106, 107, 108, 109, 110, 111, 112, 113, 114, 115, 116, 117, 118, 119,
        120, 121, 122, 123, 124, 125, 126, 127, 128, 129, 130, 131, 132, 133, 134, 135,
        136, 137, 138, 139, 140, 141, 142, 143, 144, 145, 146, 147, 148, 149, 150, 151,
        152, 153, 154, 155, 156, 157, 158, 159, 160, 161, 162, 163, 164, 165, 166, 167,
        168, 168, 169, 170, 171, 172, 173, 174, 175, 176, 177, 178, 179, 180, 181, 182,
        183, 184, 185, 186, 187, 187, 188, 189, 190, 191, 192, 193, 194, 195, 196, 197,
        198, 199, 200, 201, 202, 202, 203, 204, 205, 206, 207, 208, 209, 210, 211, 212,
        213, 214, 214, 215, 216, 217, 218, 219, 220, 221, 222, 223, 224, 224, 225, 226,
        227, 228, 229, 230, 231, 232, 233, 234, 234, 235, 236, 237, 238, 239, 240, 241,
        242, 243, 243, 244, 245, 246, 247, 248, 249, 250, 251, 251, 252, 253, 254, 255,
    ],
    [
          0,   1,   3,   4,   5,   6,   8,   9,  10,  11,  13,  14,  15,  16,  17,  19,
         20,  21,  22,  24,  25,  26,  27,  28,  29,  31,  32,  33,  34,  35,  36,  38,
         39,  40,  41,  42,  43,  44,  46,  47,  48,  49,  50,  51,  52,  53,  54,  56,
         57,  58,  59,  60,  61,  62,  63,  64,  65,  66,  68,  69,  70,  71,  72,  73,
         74,  75,  76,  77,  78,  79,  80,  81,  82,  84,  85,  86,  87,  88,  89,  90,
         91,  92,  93,  94,  95,  96,  97,  98,  99, 100, 101, 102, 103, 104, 105, 106,
        107, 108, 109, 110, 111, 112, 113, 114, 115, 116, 117, 118, 119, 120, 121, 122,
        123, 124, 125, 126, 127, 128, 129, 130, 131, 132, 133, 134, 135, 136, 137, 138,
        139, 140, 141, 142, 143, 144, 145, 146, 147, 148, 149, 150, 151, 152, 152, 153,
        154, 155, 156, 157, 158, 159, 160, 161, 162, 163, 164, 165, 166, 167, 168, 169,
        170, 170, 171, 172, 173, 174, 175, 176, 177, 178, 179, 180, 181, 182, 183, 183,
        184, 185, 186, 187, 188, 189, 190, 191, 192, 193, 194, 195, 195, 196, 197, 198,
        199, 200, 201, 202, 203, 204, 205, 205, 206, 207, 208, 209, 210, 211, 212, 213,
        214, 214, 215, 216, 217, 218, 219, 220, 221, 222, 223, 223, 224, 225, 226, 227,
        228, 229, 230, 230, 231, 232, 233, 234, 235, 236, 237, 238, 238, 239, 240, 241,
        242, 243, 244, 245, 245, 246, 247, 248, 249, 250, 251, 252, 252, 253, 254, 255,
    ],
    [
          0,   3,   4,   6,   8,  10,  11,  13,  14,  16,  17,  19,  20,  21,  23,  24,
         25,  27,  28,  29,  31,  32,  33,  34,  36,  37,  38,  39,  40,  42,  43,  44,
         45,  46,  48,  49,  50,  51,  52,  53,  54,  56,  57,  58,  59,  60,  61,  62,
         63,  65,  66,  67,  68,  69,  70,  71,  72,  73,  74,  75,  76,  77,  78,  80,
         81,  82,  83,  84,  85,  86,  87,  88,  89,  90,  91,  92,  93,  94,  95,  96,
         97,  98,  99, 100, 101, 102, 103, 104, 105, 106, 107, 108, 109, 110, 111, 112,
        113, 114, 115, 116, 117, 118, 119, 120, 121, 122, 123, 124, 125, 126, 127, 128,
        128, 129, 130, 131, 132, 133, 134, 135, 136, 137, 138, 139, 140, 141, 142, 143,
        144, 145, 145, 146, 147, 148, 149, 150, 151, 152, 153, 154, 155, 156, 157, 157,
        158, 159, 160, 161, 162, 163, 164, 165, 166, 167, 168, 168, 169, 170, 171, 172,
        173, 174, 175, 176, 177, 177, 178, 179, 180, 181, 182, 183, 184, 185, 185, 186,
        187, 188, 189, 190, 191, 192, 193, 193, 194, 195, 196, 197, 198, 199, 200, 200,
        201, 202, 203, 204, 205, 206, 207, 207, 208, 209, 210, 211, 212, 213, 213, 214,
        215, 216, 217, 218, 219, 219, 220, 221, 222, 223, 224, 225, 225, 226, 227, 228,
        229, 230, 231, 231, 232, 233, 234, 235, 236, 237, 237, 238, 239, 240, 241, 242,
        242, 243, 244, 245, 246, 247, 247, 248, 249, 250, 251, 252, 252, 253, 254, 255,
    ],
];
/// A 3-bit value repeated through a byte, as Skia widens a luminance class
/// (`sk_t_scale255<3>`): 2 is 0x49.
#[inline]
fn scale255(class: u8) -> u8 {
    let class = class & 7;
    class << 5 | class << 2 | class >> 1
}
/// The luminance class (0 to 7) Skia draws text of `color` (its alpha
/// aside) with, as an A8 glyph mask's: each channel cut to its top 3 bits
/// and widened again (`SkMaskGamma::CanonicalColor`), their luminance
/// (`SkComputeLuminance`), and that cut to 3 bits
/// (`SkScalerContext::PreprocessRec`). So (50, 200, 30) is 5, where its
/// own channels' luminance, 155, would be 4.
#[doc(hidden)]
#[inline]
pub fn luminance_class(color: zgx::scene::Color) -> u8 {
    let channel = |c: u8| u32::from(scale255(c >> 5));
    let luminance = (channel(color.0) * 54 + channel(color.1) * 183 + channel(color.2) * 19) >> 8;
    (luminance >> 5) as u8
}
/// `key`'s glyph drawn in device space through `matrix` (`[a, b, c, d]`,
/// y down) and moved `offset` pixels, as Chrome draws text under a turned
/// or unevenly scaled transform: its outline taken through the matrix, not
/// a drawing of it upright resampled. Core Text's on macOS and
/// DirectWrite's on Windows, as upright glyphs are (`glyph_image`), else
/// swash's; on Windows given Chrome's contrast, as upright glyphs are.
#[doc(hidden)]
pub fn glyph_image_transformed(
    swash: &mut cosmic_text::SwashCache,
    fonts: &mut FontSystem,
    key: cosmic_text::CacheKey,
    matrix: [f32; 4],
    offset: (f32, f32),
) -> Option<cosmic_text::SwashImage> {
    let size = f32::from_bits(key.font_size_bits);
    let stretch = matrix.iter().fold(0_f32, |most, v| most.max(v.abs()));
    if size.is_nan() || size * stretch.max(1.) > MAX_GLYPH_SIZE {
        return None;
    }
    // Core Text's on macOS, as upright glyphs are (`glyph_image`).
    #[cfg(target_os = "macos")]
    if let Some(image) =
        crate::core_text_glyphs::glyph_image_transformed(fonts, key, matrix, offset)
    {
        return Some(image);
    }
    #[cfg(target_os = "windows")]
    let image = crate::direct_write_glyphs::glyph_image_transformed(fonts, key, matrix, offset)
        .or_else(|| swash.get_image_transformed(fonts, key, matrix, offset))
        .map(|mut image| {
            let level = ((key.flags & cosmic_text::CacheKeyFlags::SMOOTHING).bits() >> 6) as u8;
            if image.content == cosmic_text::SwashContent::Mask {
                for a in &mut image.data {
                    *a = chrome_contrast(*a, level, ChromeText::Windows);
                }
            }
            image
        });
    #[cfg(not(target_os = "windows"))]
    let image = swash.get_image_transformed(fonts, key, matrix, offset);
    image
}
/// `glyph_image` of each of `keys`, in `images` by index: Core Text's
/// drawn on the system's threads at once (a page's first frame draws a
/// thousand or more); one after another if one is too large for it.
#[cfg(target_os = "macos")]
#[doc(hidden)]
pub fn glyph_images(
    swash: &mut cosmic_text::SwashCache,
    fonts: &mut FontSystem,
    keys: &[cosmic_text::CacheKey],
    images: &mut Vec<Option<cosmic_text::SwashImage>>,
) {
    let fits = |key: &cosmic_text::CacheKey| {
        let size = f32::from_bits(key.font_size_bits);
        !size.is_nan() && size <= MAX_GLYPH_SIZE
    };
    #[cfg(target_os = "macos")]
    if keys.iter().all(fits) {
        crate::core_text_glyphs::glyph_images(fonts, keys, images);
        for (image, &key) in images.iter_mut().zip(keys) {
            if image.is_none() {
                *image = swash.get_image_uncached(fonts, key);
            }
        }
        return;
    }
    images.clear();
    images.extend(keys.iter().map(|&key| glyph_image(swash, fonts, key)));
}
/// How macOS's font smoothing thickens text of colour `color` (its alpha
/// aside), for `smoothed`: 0 not at all (where the user turned smoothing
/// off), else 1 to 5, its luminance in the four steps Core Graphics takes,
/// plus one. macOS thickens all text, light text most: a line of Geist at
/// 2x gains 17% coverage in black and 30% in white.
///
/// On Windows and Linux, the contrast Chrome gives text of `color`
/// (`chrome_contrast`): Skia's luminance class of it (`luminance_class`), 0
/// (black, as glyphs not keyed by a colour are drawn) to 7 (white). 0
/// elsewhere.
#[doc(hidden)]
#[inline]
pub fn smoothing(color: zgx::scene::Color) -> u8 {
    #[cfg(target_os = "macos")]
    if font_smoothing() {
        // As CoreGraphics buckets it (`CGFontRenderingGetCustomAntialiasingStyle`):
        // the colour's linear-light luminance, in quarters.
        let linear = |c: u8| {
            let c = f32::from(c) / 255.;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        let luminance =
            0.2126 * linear(color.0) + 0.7152 * linear(color.1) + 0.0722 * linear(color.2);
        return 1 + (4. * luminance + 0.5).floor().clamp(0., 4.) as u8;
    }
    // As Skia buckets it, where zgx gives Chrome's contrast.
    match ChromeText::HERE {
        Some(_) => luminance_class(color),
        None => 0,
    }
}
/// What `set_font_smoothing` was last given: 0 the system's, 1 on, 2 off.
static FONT_SMOOTHING: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
/// How many times `set_font_smoothing` changed it.
static FONT_SMOOTHING_EPOCH: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// Whether macOS text is thickened as macOS's font smoothing thickens it
/// (`smoothing`): `None` as the user's macOS setting says (on unless they
/// turned it off), `Some(false)` never (lighter text, as Core Text draws its
/// outlines alone), `Some(true)` always. For every window: each draws all
/// its text again on its next frame (`GpuRenderer::render`), which a host
/// asks for (a window's redraw). Nothing changes off macOS.
#[doc(hidden)]
pub fn set_font_smoothing(on: Option<bool>) {
    use std::sync::atomic::Ordering;
    let value = match on {
        None => 0,
        Some(true) => 1,
        Some(false) => 2,
    };
    if FONT_SMOOTHING.swap(value, Ordering::Relaxed) != value {
        FONT_SMOOTHING_EPOCH.fetch_add(1, Ordering::Relaxed);
    }
}
/// How many times `set_font_smoothing` has changed what text is drawn at:
/// a renderer that drew at another draws all its text again.
#[doc(hidden)]
pub fn font_smoothing_epoch() -> u64 {
    FONT_SMOOTHING_EPOCH.load(std::sync::atomic::Ordering::Relaxed)
}
/// Whether text is thickened now: as `set_font_smoothing` says, else as
/// the user's macOS setting does.
#[cfg(target_os = "macos")]
fn font_smoothing() -> bool {
    match FONT_SMOOTHING.load(std::sync::atomic::Ordering::Relaxed) {
        1 => true,
        2 => false,
        _ => crate::core_text_glyphs::font_smoothing_allowed(),
    }
}
/// `key` for its glyph drawn thickened as `smoothing` says.
#[doc(hidden)]
pub fn smoothed(key: cosmic_text::CacheKey, smoothing: u8) -> cosmic_text::CacheKey {
    use cosmic_text::CacheKeyFlags;
    let mut key = key;
    key.flags = (key.flags - CacheKeyFlags::SMOOTHING)
        | CacheKeyFlags::from_bits_retain(u32::from(smoothing.min(7)) << 6);
    key
}
/// `key` for its glyph drawn at `scale` device pixels a point on macOS:
/// hinted at 1x, unhinted above. swash's hinting (skrifa's autohinter, on
/// faces with no instructions such as SF) is none of macOS's: at 2x Core
/// Text hints nothing (CoreGraphics' own autohinter runs only on whole
/// pixel sizes from 7 to 18), and unhinted swash matches it to a mean of
/// 0.02 a pixel where hinted it was 0.13 off. At 1x CoreGraphics does
/// autohint, its own way, so swash's stays there for now.
#[cfg(target_os = "macos")]
#[doc(hidden)]
pub fn hinted_at(key: cosmic_text::CacheKey, scale: f32) -> cosmic_text::CacheKey {
    let mut key = key;
    if scale != 1. {
        key.flags |= cosmic_text::CacheKeyFlags::DISABLE_HINTING;
    }
    key
}
/// The largest glyph `glyph_image` draws, in pixels: the GPU renderer's
/// atlas side, past which it draws none either.
#[doc(hidden)]
pub const MAX_GLYPH_SIZE: f32 = 2048.;
use std::{ops::Range, sync::Arc};
use unicode_segmentation::UnicodeSegmentation;
use zgx::scene::Rect;
/// How far apart `font`'s lines are at `size`: its line height, or for
/// `normal` what Chrome gives CSS's, from the first face its family has
/// (its ascent, descent and line gap, `Font::line_metrics`, each rounded to
/// a whole pixel, then summed). Normal at a device scale
/// (`LineHeight::normal_at`) rounds each to a whole device pixel, as Chrome
/// does at that scale: in points, a multiple of a device pixel.
pub fn line_pitch(fonts: &mut FontSystem, font: &zgx::text_layout::FontStyle, size: f32) -> f32 {
    match font.line_height.pixels() {
        Some(pixels) => pixels,
        None => normal_pitch(fonts, font, size),
    }
}

fn normal_pitch(fonts: &mut FontSystem, font: &zgx::text_layout::FontStyle, size: f32) -> f32 {
    use zgx::text_layout::FontFamily;
    // Kept by the style's own fields as they are, a named family by its
    // name's allocation, which every copy of a style shares.
    let name = match &font.family {
        FontFamily::Named(name) => std::sync::Arc::as_ptr(name).cast::<u8>() as usize,
        FontFamily::SansSerif => 1,
        FontFamily::Serif => 2,
        FontFamily::Monospace => 3,
    };
    // A device scale's bits above the weight's 10 (`scale_bits`); none at
    // 1x.
    let key = cosmic_text::PitchKey {
        words: u64::from(size.to_bits()) << 32
            | u64::from(font.line_height.scale_bits())
            | u64::from(font.weight) << 1
            | u64::from(font.italic),
        name,
    };
    match fonts.kept_line_pitch(key) {
        Some(pitch) => pitch,
        None => new_pitch(fonts, font, size, key),
    }
}

/// `normal_pitch` of a style and size not kept: worked out and kept.
#[inline(never)]
fn new_pitch(
    fonts: &mut FontSystem,
    font: &zgx::text_layout::FontStyle,
    size: f32,
    key: cosmic_text::PitchKey,
) -> f32 {
    use zgx::text_layout::FontFamily;
    let clamped = if size.is_finite() { size.max(1.) } else { 1. };
    // On macOS Chrome, as Safari, gives Times, Helvetica and Courier the
    // vertical metrics of their Windows counterparts: 15% more ascent.
    let adjusted = |family: &str| {
        cfg!(target_os = "macos") && matches!(family, "Times" | "Helvetica" | "Courier")
    };
    let scale = font.line_height.normal_scale().unwrap_or(1.);
    fonts.primary_line_pitch(
        key,
        || cosmic_text::PitchAsk {
            family: family_of(font),
            attrs: attrs(font, clamped),
            held: match &font.family {
                FontFamily::Named(name) => Some(name),
                _ => None,
            },
        },
        adjusted,
        |found| match found {
            Some((metrics, adjusted)) => skia_pitch(metrics, adjusted, clamped, scale),
            None => font.line_height.resolve(size),
        },
    )
}

/// A face's pitch at `size` from its ascent, descent and line gap in ems,
/// each rounded to a whole device pixel at `scale` as Skia rounds them
/// (half up), the ascent grown by `adjusted`'s 15% (`normal_pitch`), in
/// points. Chrome lays out at the device's scale, so its fonts' metrics
/// round there: 12 px of Geist is 31 device pixels at 2x, twice 15.5, not
/// 16. Worked out once a face, size and scale
/// (`FontSystem::primary_line_pitch`).
fn skia_pitch([ascent, descent, gap]: [f32; 3], adjusted: bool, size: f32, scale: f32) -> f32 {
    let device = size * scale;
    let round = |ems: f32| (ems * device + 0.5).floor();
    let (mut ascent, descent) = (round(ascent), round(descent));
    if adjusted {
        ascent += ((ascent + descent) * 0.15 + 0.5).floor();
    }
    (ascent + descent + round(gap)) / scale
}

/// The width text wraps at: the box's, and a thousandth of a point more.
/// A box sized to its text gets that width back through layout arithmetic
/// (a bubble's padding added, then taken off), where a float's last bit
/// can come out short and break a line that fits: "hi" in two lines. The
/// measuring and drawing paths both wrap here, so they agree.
pub fn wrap_width(width: Option<f32>) -> Option<f32> {
    width.map(|w| if w.is_finite() { w + 1e-3 } else { w })
}

/// Validated TrueType/OpenType font or font collection, shared without copying
/// its bytes between windows. Registration is additive; choose its family by name.
#[derive(Clone, Debug)]
pub struct FontData {
    bytes: Arc<[u8]>,
    families: Arc<[String]>,
}
impl FontData {
    /// A font from `bytes`: 1 byte to 64 MiB of TrueType or OpenType data.
    pub fn new(bytes: impl Into<Arc<[u8]>>) -> Result<Self, &'static str> {
        let bytes = bytes.into();
        if bytes.is_empty() || bytes.len() > 64 * 1024 * 1024 {
            return Err("font must contain 1..=64 MiB of data");
        }
        let mut db = cosmic_text::fontdb::Database::new();
        let ids = db.load_font_source(cosmic_text::fontdb::Source::Binary(Arc::new(bytes.clone())));
        if ids.is_empty() {
            return Err("invalid or unsupported TrueType/OpenType font");
        }
        let mut families: Vec<_> = db
            .faces()
            .flat_map(|face| face.families.iter().map(|(name, _)| name.clone()))
            .collect();
        families.sort();
        families.dedup();
        Ok(Self {
            bytes,
            families: families.into(),
        })
    }
    /// The family names it holds, sorted.
    pub fn families(&self) -> &[String] {
        &self.families
    }
    /// Its file's bytes, shared.
    pub fn bytes(&self) -> Arc<[u8]> {
        self.bytes.clone()
    }
    /// Its size in bytes.
    pub fn byte_len(&self) -> usize {
        self.bytes.len()
    }
    /// Put it in `fonts` in place of the faces of every family it holds:
    /// text in those families shapes with it from now on. The shaped runs
    /// `fonts` keeps go too; callers must also drop retained text shapes and
    /// layout caches (`GpuContext::replace_font` does).
    pub fn replace_in(&self, fonts: &mut FontSystem) {
        let db = fonts.db_mut();
        let old: Vec<_> = db
            .faces()
            .filter(|face| {
                face.families
                    .iter()
                    .any(|(name, _)| self.families.binary_search(name).is_ok())
            })
            .map(|face| face.id)
            .collect();
        for id in old {
            db.remove_face(id);
        }
        self.install(fonts);
        fonts.shape_run_cache.clear();
    }
    /// Install before shaping text; callers replacing a live database must also
    /// invalidate retained text shapes and their layout caches.
    pub fn install(&self, fonts: &mut FontSystem) {
        fonts
            .db_mut()
            .load_font_source(cosmic_text::fontdb::Source::Binary(Arc::new(
                self.bytes.clone(),
            )));
    }
}
/// A text's OpenType features (`FontStyle::features`), apart from `attrs`'
/// path for the most text, which sets none.
#[inline(never)]
fn font_features(settings: &[([u8; 4], u32)]) -> cosmic_text::FontFeatures {
    let mut features = cosmic_text::FontFeatures::new();
    for (tag, value) in settings {
        // zgx's hyphenation tag, which no font has: the shaper reads it.
        if *tag == zgx::text_layout::FontFeatures::HYPHENS && *value != 0 {
            cosmic_text::note_hyphens();
        }
        features.set(cosmic_text::FeatureTag::new(tag), *value);
    }
    features
}
/// The family, weight and style `attrs` gives `font`.
fn family_of(
    font: &zgx::text_layout::FontStyle,
) -> (Family<'_>, cosmic_text::Weight, cosmic_text::Style) {
    use zgx::text_layout::FontFamily;
    let family = match &font.family {
        FontFamily::SansSerif => Family::SansSerif,
        FontFamily::Serif => Family::Serif,
        FontFamily::Monospace => Family::Monospace,
        FontFamily::Named(name) => Family::Name(name),
    };
    let style = if font.italic {
        cosmic_text::Style::Italic
    } else {
        cosmic_text::Style::Normal
    };
    (
        family,
        cosmic_text::Weight(font.weight.clamp(1, 1000)),
        style,
    )
}
// Inlined where it is called, as it was before `spaced` took the rare part
// out of it (LTO had stopped inlining it into the text cache).
#[inline(always)]
#[doc(hidden)]
pub fn attrs(font: &zgx::text_layout::FontStyle, size: f32) -> Attrs<'_> {
    use zgx::text_layout::FontFamily;
    let family = match &font.family {
        FontFamily::SansSerif => Family::SansSerif,
        FontFamily::Serif => Family::Serif,
        FontFamily::Monospace => Family::Monospace,
        FontFamily::Named(name) => Family::Name(name),
    };
    let features = match font.features.settings() {
        [] => cosmic_text::FontFeatures::new(),
        settings => font_features(settings),
    };
    let attrs = Attrs::new()
        .font_features(features)
        .family(family)
        // Variable fonts with an optical size axis (Inter's `opsz`) take the
        // font size, as browsers do (`font-optical-sizing: auto`): large
        // titles get their display cut, tighter and narrower.
        .optical(size.round().clamp(1., 1000.) as u16)
        .masked(font.masked)
        .weight(cosmic_text::Weight(font.weight.clamp(1, 1000)))
        .style(if font.italic {
            cosmic_text::Style::Italic
        } else {
            cosmic_text::Style::Normal
        });
    if font.letter_spacing == zgx::text_layout::LetterSpacing::ZERO {
        attrs
    } else {
        spaced(attrs, font.letter_spacing, size)
    }
}
/// `attrs` with `spacing`, tracking or a grid of cells (a terminal's), both
/// in EM: out of line, so text without spacing (most) pays nothing for it.
#[inline(never)]
fn spaced(
    attrs: cosmic_text::Attrs<'_>,
    spacing: zgx::text_layout::LetterSpacing,
    size: f32,
) -> cosmic_text::Attrs<'_> {
    match spacing.cell() {
        Some(cell) => attrs.cell_grid(cell / size.max(1.)),
        // cosmic-text 0.14 accepts tracking in EM, while our public styles
        // use logical pixels. Use the same effective size as Buffer's metrics.
        None => attrs.letter_spacing(spacing.pixels() / size.max(1.)),
    }
}
pub(crate) fn alignment(font: &zgx::text_layout::FontStyle) -> Option<cosmic_text::Align> {
    Some(match font.align {
        zgx::text_layout::TextAlign::Start => return None,
        zgx::text_layout::TextAlign::Left => cosmic_text::Align::Left,
        zgx::text_layout::TextAlign::Center => cosmic_text::Align::Center,
        zgx::text_layout::TextAlign::Right => cosmic_text::Align::Right,
        // The scene makes a plain text's `End` its side for its direction;
        // a paragraph's runs keep it, their line's end (its left, right to
        // left), as cosmic-text's `End` is.
        zgx::text_layout::TextAlign::End => cosmic_text::Align::End,
        zgx::text_layout::TextAlign::Justify => cosmic_text::Align::Justified,
    })
}
fn family(family: &zgx::text_layout::FontFamily) -> Family<'_> {
    use zgx::text_layout::FontFamily;
    match family {
        FontFamily::SansSerif => Family::SansSerif,
        FontFamily::Serif => Family::Serif,
        FontFamily::Monospace => Family::Monospace,
        FontFamily::Named(name) => Family::Name(name),
    }
}
/// Select explicit fallback families per grapheme without splitting combining
/// sequences. Adjacent matching attributes are coalesced before shaping, so
/// ligatures and contextual scripts retain continuous shaping.
fn fallback_spans<'a>(
    fonts: &mut FontSystem,
    text: &'a str,
    font: &'a zgx::text_layout::FontStyle,
    base: Attrs<'a>,
) -> Vec<(&'a str, Attrs<'a>)> {
    if font.fallbacks.is_empty() {
        return vec![(text, base)];
    }
    let families: Vec<_> = std::iter::once(&font.family)
        .chain(font.fallbacks.iter())
        .collect();
    let mut faces: Vec<_> = families
        .iter()
        .map(|f| {
            let id = fonts.query_face(
                family(f),
                cosmic_text::Weight(font.weight),
                if font.italic {
                    cosmic_text::Style::Italic
                } else {
                    cosmic_text::Style::Normal
                },
            );
            id.and_then(|id| fonts.get_font(id, cosmic_text::Weight(font.weight)))
        })
        .collect();
    // A generic family always has a face, as CSS's do: where the database
    // names none installed (macOS's sans-serif), the one shaping takes for
    // it. Without it the next family drew all it could: a Hebrew face the
    // digits and spaces of the system font's text.
    if faces[0].is_none() && !matches!(font.family, zgx::text_layout::FontFamily::Named(_)) {
        faces[0] = fonts.primary_font(&base);
    }
    let mut ranges: Vec<(std::ops::Range<usize>, usize)> = Vec::new();
    for (start, grapheme) in text.grapheme_indices(true) {
        let selected = faces
            .iter()
            .position(|face| {
                face.as_ref().is_some_and(|face| {
                    let map = face.as_swash().charmap();
                    grapheme.chars().all(|c| {
                        c.is_control()
                            || matches!(c, '\u{200c}' | '\u{200d}' | '\u{fe00}'..='\u{fe0f}')
                            || map.map(c) != 0
                    })
                })
            })
            .unwrap_or(0);
        if let Some((range, previous)) = ranges.last_mut()
            && *previous == selected
        {
            range.end = start + grapheme.len();
        } else {
            ranges.push((start..start + grapheme.len(), selected));
        }
    }
    // A fallback family's spans keep the first's face's ascent and descent:
    // a line box at a set line height takes only its primary font's.
    let strut = faces[0]
        .as_ref()
        .map_or(0, |face| fonts.strut_index(face.id()));
    ranges
        .into_iter()
        .map(|(range, index)| {
            let attrs = base.clone().family(family(families[index]));
            (
                &text[range],
                if index > 0 { attrs.strut(strut) } else { attrs },
            )
        })
        .collect()
}
/// Whether the buffer's last line ends in a line break, leaving no row for a
/// caret after it.
pub(crate) fn ends_open(buffer: &Buffer) -> bool {
    buffer
        .lines
        .last()
        .is_some_and(|line| line.ending() != cosmic_text::LineEnding::None)
}
/// Shared plain-text population: explicit fallback ordering is identical for
/// renderer, measurement, caret layout and the software rasterizer.
pub fn set_buffer_text(
    fonts: &mut FontSystem,
    buffer: &mut Buffer,
    text: &str,
    font: &zgx::text_layout::FontStyle,
    size: f32,
) {
    // A buffer wraps as cosmic-text's default (`wrap`'s for text breaking
    // its words) and takes the text as written until any text keeps its
    // words whole or its white space otherwise.
    if zgx::text_layout::FontFeatures::wrap_made_anywhere() {
        return set_buffer_text_kept(fonts, buffer, text, font, size);
    }
    set_buffer_text_as_is(fonts, buffer, text, font, size);
}
/// `set_buffer_text` once any text keeps its words whole or its white space
/// otherwise: the text as it keeps its white space (`collapsible`), wrapping as
/// it does.
#[cold]
#[inline(never)]
fn set_buffer_text_kept(
    fonts: &mut FontSystem,
    buffer: &mut Buffer,
    text: &str,
    font: &zgx::text_layout::FontStyle,
    size: f32,
) {
    let spaced = collapsible(text, font.features.white_space());
    set_buffer_text_as_is(fonts, buffer, spaced.as_deref().unwrap_or(text), font, size);
    buffer.set_wrap(wrap(font));
}
#[inline(always)]
fn set_buffer_text_as_is(
    fonts: &mut FontSystem,
    buffer: &mut Buffer,
    text: &str,
    font: &zgx::text_layout::FontStyle,
    size: f32,
) {
    let base = attrs(font, size);
    if font.fallbacks.is_empty() {
        buffer.set_text(text, &base, Shaping::Advanced, alignment(font));
    } else {
        let spans = fallback_spans(fonts, text, font, base.clone());
        buffer.set_rich_text(spans, &base, Shaping::Advanced, alignment(font));
    }
}
/// `text` as cosmic-text takes it where its white space collapses
/// (`WhiteSpace::Collapse`, `PreserveBreaks`): each tab a space, and each
/// line break one too where they collapse, byte for byte, so carets and
/// selections keep their offsets. Shaping draws a space no wider than
/// nothing where it collapses (`ShapeLine::collapse_spaces`). `None` where
/// the text is taken as written.
#[cold]
#[inline(never)]
pub(crate) fn collapsible(text: &str, white_space: zgx::text_layout::WhiteSpace) -> Option<String> {
    use zgx::text_layout::WhiteSpace;
    let breaks = match white_space {
        WhiteSpace::Collapse => true,
        WhiteSpace::PreserveBreaks => false,
        WhiteSpace::Preserve | WhiteSpace::BreakSpaces => return None,
    };
    let spaced = |byte: u8| byte == b'\t' || (breaks && matches!(byte, b'\n' | b'\r'));
    if !text.bytes().any(spaced) {
        return None;
    }
    let bytes = text
        .bytes()
        .map(|b| if spaced(b) { b' ' } else { b })
        .collect();
    // ASCII for ASCII: still UTF-8.
    Some(String::from_utf8(bytes).expect("ASCII replaced by ASCII"))
}
/// How `font`'s lines wrap: between words, and a word too wide for any
/// line between its graphemes, unless it keeps its words whole (CSS's
/// `overflow-wrap: normal`, `FontFeatures::keep_words`).
pub(crate) fn wrap(font: &zgx::text_layout::FontStyle) -> cosmic_text::Wrap {
    match font.features.keep_words() {
        true => cosmic_text::Wrap::Word,
        false => cosmic_text::Wrap::WordOrGlyph,
    }
}
/// Glyphs' clusters (start, end, x, width, right to left) by start, a
/// cluster drawn in several glyphs (`ß` in capitals, `SS`; a mark apart
/// from its letter) one, from its first glyph's side to its last's: a
/// caret inside it, or at its end, is past all of them.
fn clusters_by_start(clusters: &mut Vec<(usize, usize, f32, f32, bool)>) {
    clusters.sort_by_key(|c| c.0);
    clusters.dedup_by(|next, kept| {
        let same = next.0 == kept.0 && next.1 == kept.1;
        if same {
            let left = kept.2.min(next.2);
            let right = (kept.2 + kept.3).max(next.2 + next.3);
            (kept.2, kept.3) = (left, right - left);
        }
        same
    });
}
/// A caret position in shaped text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextCursor {
    /// The UTF-8 byte offset.
    pub byte_index: usize,
    /// Which side of the offset the caret sits on.
    pub affinity: Affinity,
}
#[cfg(test)]
thread_local! {
    /// Glyphs `carets_x` has walked: linear in a text's length, not more.
    static GLYPH_STEPS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
/// Owns a shaped text buffer. Reuse it until text/font/width changes.
/// Coordinates are logical pixels relative to the text node origin.
/// Ligature interiors divide the advance among graphemes, matching cosmic-text's
/// editor convention. This does not read font-specific GDEF ligature caret tables.
pub struct ShapedText {
    buffer: Buffer,
    text: Arc<str>,
    /// Where each line starts: boxed, not a `Vec`, so its 8 bytes of
    /// capacity hold `size` instead (a terminal's run is one a frame).
    line_offsets: Box<[usize]>,
    line_height: f32,
    /// Its lines' heights were set (`sets_lines`).
    set_lines: bool,
    /// Whether `buffer` ends with a synthetic `'…'` appended by truncation
    /// (`glyph.metadata == usize::MAX`), which is not part of `self.text`.
    has_ellipsis: bool,
    /// Its width and height (`size`), measured once: it is never laid out
    /// again.
    size: (f32, f32),
}
/// The start of the grapheme holding byte `at` of `text` (its end past it),
/// found from `at`: walking the text's graphemes from its start cost a key
/// in a long paragraph 2.6% of its main thread.
fn grapheme_start(text: &str, at: usize) -> usize {
    if at >= text.len() {
        return text.len();
    }
    let mut at = at;
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    let mut cursor = unicode_segmentation::GraphemeCursor::new(at, text.len(), true);
    match cursor.is_boundary(text, 0) {
        Ok(true) => at,
        _ => cursor.prev_boundary(text, 0).ok().flatten().unwrap_or(0),
    }
}
impl ShapedText {
    /// `text` shaped in the default font at `font_size`, wrapped at `width`
    /// if given.
    pub fn new(
        fonts: &mut FontSystem,
        text: impl Into<Arc<str>>,
        font_size: f32,
        width: Option<f32>,
    ) -> Self {
        Self::with_font(fonts, text, font_size, width, &Default::default())
    }
    /// `text` shaped in `font` at `font_size`, wrapped at `width` if given.
    pub fn with_font(
        fonts: &mut FontSystem,
        text: impl Into<Arc<str>>,
        font_size: f32,
        width: Option<f32>,
        font: &zgx::text_layout::FontStyle,
    ) -> Self {
        let text = text.into();
        let size = font_size.max(1.);
        let line_height = line_pitch(fonts, font, size);
        let mut buffer = Buffer::new_empty(Metrics::new(size, line_height));
        buffer.set_size(wrap_width(width), None);
        set_buffer_text(fonts, &mut buffer, &text, font, size);
        // Editors need a visual row for the caret after a final line ending;
        // add it unless cosmic-text already ended with that empty line.
        if text.ends_with(['\r', '\n', '\u{1e}']) && ends_open(&buffer) {
            buffer.lines.push(cosmic_text::BufferLine::new(
                "",
                cosmic_text::LineEnding::None,
                cosmic_text::AttrsList::new(&attrs(font, size)),
                Shaping::Advanced,
            ));
            buffer.lines.last_mut().unwrap().set_align(alignment(font));
        }
        buffer.shape_until_scroll(fonts, false);
        let mut offset = 0;
        let line_offsets = buffer
            .lines
            .iter()
            .map(|line| {
                let start = offset;
                offset += line.text().len() + line.ending().as_str().len();
                start
            })
            .collect();
        let size = runs_size(&buffer);
        let size = (layout_width(size.0, buffer.size().0), size.1);
        Self {
            buffer,
            text,
            line_offsets,
            line_height,
            set_lines: sets_lines(font),
            has_ellipsis: false,
            size,
        }
    }
    /// Shape all styled spans together, preserving paragraph bidi and wrapping.
    pub fn with_runs(
        fonts: &mut FontSystem,
        rich: &zgx::rich_text::RichText,
        width: Option<f32>,
    ) -> Self {
        // A last line cut at its start (`truncated`) begins where it says.
        let (mut buffer, has_ellipsis, cut_start) =
            rich_buffer_with_ellipsis(fonts, rich, width, None);
        let line_height = rich
            .runs()
            .first()
            .map_or(1., |run| line_pitch(fonts, &run.font, run.font_size));
        // An editor's line ending in a break of its own (U+001E) keeps its
        // last row whatever its options, unless truncation already cut it off
        // and appended a synthetic ellipsis.
        if !has_ellipsis
            && ((rich.options() == Default::default() && rich.text().ends_with(['\r', '\n']))
                || rich.text().ends_with('\u{1e}'))
            && ends_open(&buffer)
        {
            let font = rich.runs().last().unwrap();
            buffer.lines.push(cosmic_text::BufferLine::new(
                "",
                cosmic_text::LineEnding::None,
                cosmic_text::AttrsList::new(&attrs(&font.font, font.font_size)),
                Shaping::Advanced,
            ));
            buffer
                .lines
                .last_mut()
                .unwrap()
                .set_align(alignment(&font.font));
            // The buffer was shaped before the row joined it: lay the row out
            // too, where an editor's own break ends the text.
            if rich.text().ends_with('\u{1e}') {
                let last = buffer.lines.len() - 1;
                buffer.line_layout(fonts, last);
            }
            buffer.shape_until_scroll(fonts, false);
        }
        let mut offset = 0;
        let mut line_offsets: Box<[usize]> = buffer
            .lines
            .iter()
            .map(|line| {
                let start = offset;
                offset += line.text().len() + line.ending().as_str().len();
                start
            })
            .collect();
        if let (Some(start), Some(last)) = (cut_start, line_offsets.last_mut()) {
            *last = start;
        }
        let size = runs_size(&buffer);
        let size = match rich.options() == Default::default() {
            true => (layout_width(size.0, buffer.size().0), size.1),
            false => (clamped_width(size.0, width), size.1),
        };
        Self {
            buffer,
            text: rich.text_arc(),
            line_offsets,
            line_height,
            set_lines: rich_sets_lines(rich),
            has_ellipsis,
            size,
        }
    }
    /// The text.
    pub fn text(&self) -> &str {
        &self.text
    }
    /// Its width and height: its width up to a 64th of a pixel, as Blink
    /// lays text out (`layout_width`).
    pub fn size(&self) -> (f32, f32) {
        self.size
    }
    /// The caret position at `x`, `y`, if the text has one there.
    pub fn hit_test(&self, x: f32, y: f32) -> Option<TextCursor> {
        let cursor = self.buffer.hit(x, y)?;
        let line_offset = *self.line_offsets.get(cursor.line)?;
        let index = if self.has_ellipsis && cursor.line + 1 == self.buffer.lines.len() {
            // The synthetic `'…'` appended by truncation sits at the end of the
            // last buffer line and is not in `self.text`. Clamp hits on or past
            // it to the end of the real text prefix on that line in O(1).
            let limit = self.buffer.lines[cursor.line]
                .text()
                .strip_suffix('…')
                .map_or(cursor.index, str::len);
            cursor.index.min(limit)
        } else {
            cursor.index
        };
        Some(TextCursor {
            byte_index: line_offset + index,
            affinity: cursor.affinity,
        })
    }
    /// The caret's rectangle at `cursor`, if it is a char boundary in the
    /// text.
    pub fn caret(&self, cursor: TextCursor) -> Option<Rect> {
        if cursor.byte_index > self.text.len() || !self.text.is_char_boundary(cursor.byte_index) {
            return None;
        }
        let mut fallback = None;
        for run in self.buffer.layout_runs() {
            let offset = self.line_offsets[run.line_i];
            if run.glyphs.is_empty() && cursor.byte_index == offset {
                return Some(Rect::new(0., run.line_top, 1., run.line_height));
            }
            let mut has_real = false;
            for glyph in run.glyphs {
                if glyph.metadata == usize::MAX {
                    continue;
                }
                has_real = true;
                let start = offset + glyph.start;
                let end = offset + glyph.end;
                if cursor.byte_index < start || cursor.byte_index > end {
                    continue;
                }
                let cluster = &self.text[start..end];
                let count = cluster.graphemes(true).count().max(1);
                let before = cluster
                    .grapheme_indices(true)
                    .filter(|(i, _)| start + i < cursor.byte_index)
                    .count();
                let fraction = before as f32 / count as f32;
                let x = if glyph.level.is_rtl() {
                    glyph.x + glyph.w * (1. - fraction)
                } else {
                    glyph.x + glyph.w * fraction
                };
                let rect = Rect::new(x, run.line_top, 1., run.line_height);
                if (cursor.byte_index == start && cursor.affinity == Affinity::After)
                    || (cursor.byte_index == end && cursor.affinity == Affinity::Before)
                    || (cursor.byte_index > start && cursor.byte_index < end)
                {
                    return Some(rect);
                }
                fallback = Some(rect);
            }
            if !has_real
                && self.has_ellipsis
                && let Some(first) = run.glyphs.first()
                && cursor.byte_index == offset + first.start
            {
                return Some(Rect::new(0., run.line_top, 1., run.line_height));
            }
        }
        fallback
    }
    /// The caret after the glyph that ends nearest before `byte_index`:
    /// where an offset no glyph covers on either side shows. Spaces a wrap
    /// leaves hanging past the line's end have no glyph (a word that fills
    /// the line, then two spaces); the caret stays after the line's last,
    /// where they hang, as AppKit's text views keep it, not at the text's
    /// start.
    fn caret_after_nearest(&self, byte_index: usize) -> Option<Rect> {
        let mut before: Option<(usize, Rect)> = None;
        for run in self.buffer.layout_runs() {
            let offset = self.line_offsets[run.line_i];
            for glyph in run.glyphs {
                if glyph.metadata == usize::MAX {
                    continue;
                }
                let end = offset + glyph.end;
                if end <= byte_index && before.is_none_or(|(at, _)| end >= at) {
                    let x = if glyph.level.is_rtl() {
                        glyph.x
                    } else {
                        glyph.x + glyph.w
                    };
                    before = Some((end, Rect::new(x, run.line_top, 1., run.line_height)));
                }
            }
        }
        before.map(|(_, rect)| rect)
    }
    /// Returns visual rectangles, including disjoint spans for mixed-direction text.
    pub fn selection(&self, range: Range<usize>) -> Vec<Rect> {
        selection_in(
            self.buffer.layout_runs(),
            &self.line_offsets,
            &self.text,
            range,
            |offset| {
                let cursor = TextCursor {
                    byte_index: offset,
                    affinity: Affinity::After,
                };
                ShapedText::caret(self, cursor).map_or(0., |caret| caret.x)
            },
        )
    }
    /// Its line pitch.
    pub fn line_height(&self) -> f32 {
        self.line_height
    }
    /// Each visual line's baseline from its top, as it is drawn.
    #[doc(hidden)]
    pub fn baselines(&self) -> Vec<f32> {
        self.buffer.layout_runs().map(|run| run.line_y).collect()
    }
    /// Each visual line's baseline from its top in device pixels at
    /// `scale`, where the renderer draws it (`drawn_baseline`).
    #[doc(hidden)]
    pub fn drawn_baselines(&self, scale: f32) -> Vec<f32> {
        without_line_phase(|| self.baselines_at(scale))
    }
    fn baselines_at(&self, scale: f32) -> Vec<f32> {
        let (mut runs, mut at) = (self.buffer.layout_runs(), Baselines::new(self.set_lines));
        let mut out = Vec::new();
        while let Some(run) = runs.next() {
            out.push(at.of(&run, &runs, scale));
        }
        out
    }
}

/// Where `range` of `text` lies in `runs` (of lines starting at
/// `line_starts`): visual rectangles, disjoint spans for mixed-direction
/// text, an empty line in it a little wide at `empty_x` of its offset.
pub(crate) fn selection_in<'a>(
    runs: impl Iterator<Item = cosmic_text::LayoutRun<'a>>,
    line_starts: &[usize],
    text: &str,
    range: Range<usize>,
    empty_x: impl Fn(usize) -> f32,
) -> Vec<Rect> {
    let start = range.start.min(range.end);
    let end = range.start.max(range.end).min(text.len());
    if start >= end {
        return Vec::new();
    }
    let mut rectangles: Vec<Rect> = Vec::new();
    for run in runs {
        let offset = line_starts.get(run.line_i).copied().unwrap_or(0);
        // An empty line in the selection: its line break, a little wide.
        if run.glyphs.is_empty() && offset >= start && offset < end {
            let width = zgx::text_layout::empty_line_width(run.line_height);
            let x = empty_x(offset);
            rectangles.push(Rect::new(x, run.line_top, width, run.line_height));
            continue;
        }
        let mut spans = Vec::new();
        for glyph in run.glyphs {
            if glyph.metadata == usize::MAX {
                continue;
            }
            let cluster_start = offset + glyph.start;
            let cluster_end = offset + glyph.end;
            if cluster_start >= end || cluster_end <= start {
                continue;
            }
            let cluster = &text[cluster_start..cluster_end];
            let count = cluster.graphemes(true).count().max(1);
            for (index, (local, grapheme)) in cluster.grapheme_indices(true).enumerate() {
                if cluster_start + local >= end || cluster_start + local + grapheme.len() <= start {
                    continue;
                }
                let width = glyph.w / count as f32;
                let x = if glyph.level.is_rtl() {
                    glyph.x + glyph.w - (index + 1) as f32 * width
                } else {
                    glyph.x + index as f32 * width
                };
                // Strong negative tracking can reverse a glyph's advance.
                // Selection paint rectangles still need ordered edges.
                spans.push(Rect::new(
                    x.min(x + width),
                    run.line_top,
                    width.abs(),
                    run.line_height,
                ));
            }
        }
        spans.sort_by(|a, b| a.x.total_cmp(&b.x));
        for span in spans {
            if let Some(last) = rectangles.last_mut()
                && last.y == span.y
                && last.x + last.width >= span.x - 0.01
            {
                *last = last.union(span);
                continue;
            }
            rectangles.push(span);
        }
    }
    rectangles
}

/// Where the inline boxes of `runs` (of lines starting at `line_starts`)
/// are: each one's character's offset, its left and its top, as its glyph
/// says (`CacheKeyFlags::INLINE_BOX`: its `y_offset` is how far its top is
/// above the baseline).
pub(crate) fn inline_box_places<'a>(
    runs: impl Iterator<Item = cosmic_text::LayoutRun<'a>>,
    line_starts: &[usize],
) -> Vec<(usize, f32, f32)> {
    let mut boxes = Vec::new();
    for run in runs {
        for glyph in run.glyphs {
            if glyph.metadata != usize::MAX
                && glyph
                    .cache_key_flags
                    .contains(cosmic_text::CacheKeyFlags::INLINE_BOX)
            {
                boxes.push((
                    line_starts.get(run.line_i).copied().unwrap_or(0) + glyph.start,
                    glyph.x,
                    run.line_y - glyph.y_offset * glyph.font_size,
                ));
            }
        }
    }
    boxes
}
impl zgx::text_layout::TextLayout for ShapedText {
    fn inline_boxes(&self) -> Vec<(usize, f32, f32)> {
        inline_box_places(self.buffer.layout_runs(), &self.line_offsets)
    }
    fn cache_weight(&self) -> Option<usize> {
        // Charge capacities of all publicly inspectable owned shape/layout
        // vectors, including spare capacity. cosmic-text hides String capacity
        // and attribute allocation details, so private strings receive twice
        // their length plus a per-line allowance. This deliberately conservative
        // accounting estimate is not an allocator/RSS upper bound. FontSystem
        // and its shared font/shape scratch caches are not owned by this layout.
        fn vector_bytes<T>(values: &Vec<T>) -> usize {
            values.capacity().saturating_mul(std::mem::size_of::<T>())
        }
        let mut bytes = std::mem::size_of::<Self>()
            .saturating_add(self.text.len())
            .saturating_add(2 * std::mem::size_of::<usize>())
            .saturating_add(std::mem::size_of_val(&*self.line_offsets))
            .saturating_add(vector_bytes(&self.buffer.lines));
        for line in &self.buffer.lines {
            let family_bytes = match line.attrs_list().defaults().family {
                Family::Name(name) => name.len(),
                _ => 0,
            };
            bytes = bytes.saturating_add(
                line.text()
                    .len()
                    .saturating_add(family_bytes)
                    .saturating_mul(2)
                    .saturating_add(128),
            );
            if let Some(shape) = line.shape_opt() {
                bytes = bytes.saturating_add(vector_bytes(&shape.spans));
                for span in &shape.spans {
                    bytes = bytes.saturating_add(vector_bytes(&span.words));
                    for word in &span.words {
                        bytes = bytes.saturating_add(vector_bytes(&word.glyphs));
                    }
                }
            }
            if let Some(layout) = line.layout_opt() {
                bytes = bytes.saturating_add(vector_bytes(layout));
                for row in layout {
                    bytes = bytes.saturating_add(vector_bytes(&row.glyphs));
                }
            }
        }
        Some(bytes)
    }
    fn size(&self) -> (f32, f32) {
        ShapedText::size(self)
    }
    fn hit_test(&self, x: f32, y: f32) -> usize {
        ShapedText::hit_test(self, x, y).map_or(0, |cursor| cursor.byte_index)
    }
    fn hit_position(&self, x: f32, y: f32) -> zgx::text_layout::TextPosition {
        use zgx::text_layout::{TextAffinity, TextPosition};
        ShapedText::hit_test(self, x, y).map_or_else(TextPosition::default, |cursor| TextPosition {
            byte_offset: cursor.byte_index,
            affinity: match cursor.affinity {
                Affinity::Before => TextAffinity::Before,
                Affinity::After => TextAffinity::After,
            },
        })
    }
    fn caret(&self, byte_offset: usize) -> Rect {
        self.caret_position(zgx::text_layout::TextPosition {
            byte_offset,
            affinity: zgx::text_layout::TextAffinity::After,
        })
    }
    /// Every visual line from one walk of the glyphs: each layout run is a
    /// line, its bytes its glyphs' clusters, each grapheme's caret found
    /// among them.
    fn line_carets(&self, text: &str) -> Option<Vec<zgx::text_layout::LineCarets>> {
        if text != &*self.text {
            return None;
        }
        let mut lines = Vec::new();
        for run in self.buffer.layout_runs() {
            let offset = self.line_offsets[run.line_i];
            // (start, end, x, width, right to left), by start; skip synthetic
            // truncation ellipsis glyphs (`metadata == usize::MAX`), whose
            // byte range does not belong to `self.text`.
            let mut clusters: Vec<(usize, usize, f32, f32, bool)> = run
                .glyphs
                .iter()
                .filter(|g| g.metadata != usize::MAX)
                .map(|g| (offset + g.start, offset + g.end, g.x, g.w, g.level.is_rtl()))
                .collect();
            #[cfg(test)]
            GLYPH_STEPS.with(|steps| steps.set(steps.get() + clusters.len()));
            clusters_by_start(&mut clusters);
            let Some(start) = clusters.first().map(|c| c.0) else {
                // An empty or ellipsis-only line: its caret at its start.
                let at = if self.has_ellipsis {
                    run.glyphs
                        .iter()
                        .map(|g| offset + g.start)
                        .min()
                        .unwrap_or(offset)
                        .min(self.text.len())
                } else {
                    offset
                };
                lines.push(zgx::text_layout::LineCarets {
                    range: at..at,
                    top: run.line_top,
                    height: run.line_height,
                    carets: vec![0.],
                    ends: Vec::new(),
                });
                continue;
            };
            let end = clusters.iter().map(|c| c.1).max().unwrap_or(start);
            let mut carets = Vec::new();
            // Each grapheme's trailing edge too: where the direction changes
            // after it, the next caret is the other run's.
            let mut ends = Vec::new();
            for grapheme in zgx::text_layout::grapheme_ranges(&self.text[start..end]) {
                let at = start + grapheme.start;
                let k = clusters.partition_point(|c| c.0 <= at);
                let (x, trailing) = match k.checked_sub(1).map(|k| clusters[k]) {
                    Some((s, e, x, w, rtl)) if at < e => {
                        let cluster = &self.text[s..e];
                        let count = zgx::text_layout::grapheme_ranges(cluster).count().max(1);
                        let before = zgx::text_layout::grapheme_ranges(cluster)
                            .filter(|range| s + range.start < at)
                            .count();
                        let edge = |graphemes: usize| {
                            let fraction = graphemes as f32 / count as f32;
                            if rtl {
                                x + w * (1. - fraction)
                            } else {
                                x + w * fraction
                            }
                        };
                        (edge(before), edge(before + 1))
                    }
                    _ => (0., 0.),
                };
                carets.push(x);
                ends.push(trailing);
            }
            // Its end: the trailing edge of the cluster ending there.
            let last = clusters.iter().rev().find(|c| c.1 == end).copied();
            carets.push(match last {
                Some((_, _, x, _, true)) => x,
                Some((_, _, x, w, false)) => x + w,
                None => 0.,
            });
            lines.push(zgx::text_layout::LineCarets {
                range: start..end,
                top: run.line_top,
                height: run.line_height,
                carets,
                ends,
            });
        }
        Some(lines)
    }
    /// Every offset's caret from one walk of the glyphs: each glyph's
    /// cluster by where it starts, then each offset found among them (a
    /// caret each from the start would walk the text once per character).
    fn carets_x(&self, offsets: &[usize]) -> Vec<f32> {
        // (start, end, x, width, right to left), by start.
        let mut clusters: Vec<(usize, usize, f32, f32, bool)> = Vec::new();
        for run in self.buffer.layout_runs() {
            let offset = self.line_offsets[run.line_i];
            for glyph in run.glyphs {
                if glyph.metadata == usize::MAX {
                    continue;
                }
                clusters.push((
                    offset + glyph.start,
                    offset + glyph.end,
                    glyph.x,
                    glyph.w,
                    glyph.level.is_rtl(),
                ));
            }
        }
        #[cfg(test)]
        GLYPH_STEPS.with(|steps| steps.set(steps.get() + clusters.len()));
        clusters_by_start(&mut clusters);
        offsets
            .iter()
            .map(|&at| {
                // The cluster at or holding `at`: its first glyph.
                let i = clusters.partition_point(|c| c.0 <= at);
                match i.checked_sub(1).map(|i| clusters[i]) {
                    Some((start, end, x, w, rtl)) if at < end || (at == start && start == end) => {
                        let cluster = &self.text[start..end];
                        let count = cluster.graphemes(true).count().max(1);
                        let before = cluster
                            .grapheme_indices(true)
                            .filter(|(i, _)| start + i < at)
                            .count();
                        let fraction = before as f32 / count as f32;
                        if rtl {
                            x + w * (1. - fraction)
                        } else {
                            x + w * fraction
                        }
                    }
                    // No glyph holds it (a line's end, a break): ask.
                    _ => {
                        self.caret_position(zgx::text_layout::TextPosition {
                            byte_offset: at,
                            affinity: zgx::text_layout::TextAffinity::After,
                        })
                        .x
                    }
                }
            })
            .collect()
    }
    fn caret_position(&self, position: zgx::text_layout::TextPosition) -> Rect {
        use zgx::text_layout::TextAffinity;
        let offset = grapheme_start(&self.text, position.byte_offset);
        let affinity = match position.affinity {
            TextAffinity::Before => Affinity::Before,
            TextAffinity::After => Affinity::After,
        };
        ShapedText::caret(
            self,
            TextCursor {
                byte_index: offset,
                affinity,
            },
        )
        .or_else(|| {
            ShapedText::caret(
                self,
                TextCursor {
                    byte_index: offset,
                    affinity: match affinity {
                        Affinity::Before => Affinity::After,
                        Affinity::After => Affinity::Before,
                    },
                },
            )
        })
        .or_else(|| self.caret_after_nearest(offset))
        .unwrap_or(Rect::new(0., 0., 1., self.line_height))
    }
    fn visual_line_range(
        &self,
        position: zgx::text_layout::TextPosition,
    ) -> (
        zgx::text_layout::TextPosition,
        zgx::text_layout::TextPosition,
    ) {
        use zgx::text_layout::{TextAffinity, TextPosition};
        let caret = self.caret_position(position);
        let Some(run) = self
            .buffer
            .layout_runs()
            .find(|run| run.line_top == caret.y)
        else {
            return (position, position);
        };
        let offset = self.line_offsets[run.line_i];
        let line_len = self.buffer.lines[run.line_i].text().len();
        let mut real = run.glyphs.iter().filter(|g| g.metadata != usize::MAX);
        let (start, end) = match real.next() {
            Some(first) => {
                let (s, e) = real.fold((first.start, first.end), |(s, e), g| {
                    (s.min(g.start), e.max(g.end))
                });
                (s.min(line_len), e.min(line_len))
            }
            None => {
                let at = if self.has_ellipsis {
                    run.glyphs
                        .iter()
                        .map(|g| g.start)
                        .min()
                        .unwrap_or(0)
                        .min(self.text.len().saturating_sub(offset))
                } else {
                    0
                };
                (at, at)
            }
        };
        (
            TextPosition {
                byte_offset: offset + start,
                affinity: TextAffinity::After,
            },
            TextPosition {
                byte_offset: offset + end,
                affinity: TextAffinity::Before,
            },
        )
    }
    fn selection(&self, range: Range<usize>) -> Vec<Rect> {
        ShapedText::selection(self, range)
    }
}

/// Lazy software shaping/rasterization for the reference backend's styled fonts.
/// Glyph images are not retained in Swash's unbounded internal image map;
/// `glyph` and `layout` keep theirs in bounded caches of their own.
pub struct CpuTextRaster {
    fonts: FontSystem,
    swash: cosmic_text::SwashCache,
    glyphs: Generations<cosmic_text::CacheKey, Option<Arc<cosmic_text::SwashImage>>>,
    layouts: Generations<LayoutKey, Arc<[LaidLine]>>,
}
impl Default for CpuTextRaster {
    fn default() -> Self {
        Self {
            fonts: crate::font_cache::system_fonts(),
            swash: cosmic_text::SwashCache::new(),
            glyphs: Generations::default(),
            layouts: Generations::default(),
        }
    }
}
/// What a text is laid out from: its text, size, box's width and height
/// (their bits) and font.
type LayoutKey = (String, u32, u32, u32, zgx::text_layout::FontStyle);
/// Runs that say each one's strut (`LayoutRunIter::last_strut`): the
/// ascent, descent and line height of the text that sets its line's
/// baseline, from which `Baselines` places it.
#[doc(hidden)]
pub trait StrutRuns<'a>: Iterator<Item = cosmic_text::LayoutRun<'a>> {
    /// The strut of the run `next` last gave (zeros: none).
    fn strut(&self) -> [f32; 3];
}
/// Whether a text in `font` has its line heights set (`Baselines::new`): a
/// height in pixels, or normal at a device scale (`LineHeight::normal_at`),
/// measured where it is drawn. Not `NORMAL`, a normal line measured at 1x.
#[doc(hidden)]
pub fn sets_lines(font: &zgx::text_layout::FontStyle) -> bool {
    font.line_height != zgx::text_layout::LineHeight::NORMAL
}
/// `sets_lines` for a rich paragraph: its first run's, whose line height
/// is the paragraph's (`ShapedText::with_runs`).
#[doc(hidden)]
pub fn rich_sets_lines(rich: &zgx::rich_text::RichText) -> bool {
    rich.runs().first().is_some_and(|run| sets_lines(&run.font))
}
impl<'a> StrutRuns<'a> for cosmic_text::LayoutRunIter<'a> {
    #[inline]
    fn strut(&self) -> [f32; 3] {
        self.last_strut()
    }
}
/// A canvas's cached lines (`TextRaster::layout`) as runs, each with its
/// strut.
#[doc(hidden)]
pub struct LaidRuns<'a> {
    lines: std::slice::Iter<'a, LaidLine>,
    strut: [f32; 3],
}
impl<'a> LaidRuns<'a> {
    pub fn new(lines: &'a [LaidLine]) -> Self {
        Self {
            lines: lines.iter(),
            strut: [0.; 3],
        }
    }
}
impl<'a> Iterator for LaidRuns<'a> {
    type Item = cosmic_text::LayoutRun<'a>;
    fn next(&mut self) -> Option<Self::Item> {
        let line = self.lines.next()?;
        self.strut = line.strut;
        Some(line.run())
    }
}
impl<'a> StrutRuns<'a> for LaidRuns<'a> {
    fn strut(&self) -> [f32; 3] {
        self.strut
    }
}
/// Where each line's baseline is drawn, in whole device pixels from its
/// text's top at a scale, as CSS lays a line out there (Blink's
/// `FontHeight`, at the zoom a device scale is): its strut's ascent and
/// descent each rounded to a pixel, the strut's leading split with the half
/// above floored, the baseline that half and the ascent below the line's
/// top, and as far again below that as layout put it below the strut's own
/// place (a box reaching above the strut in a CSS line box: none in a line
/// of text alone). A line of normal height measured at 1x, as tall as its
/// strut's ascent and descent there (CSS's `normal`, which Chrome works
/// out in device pixels, so a pixel more or less than this at 2x), has no
/// leading; a line whose height was set (`Baselines::new`) as tall has the
/// leading Chrome gives it in device pixels. A run without a strut
/// keeps its own baseline.
///
/// A line's strut is looked up only when its height or its baseline's place
/// in it differs from the line before (in any text: a terminal's rows, a
/// list's, are mostly one) and from the few placed before it (a list whose
/// rows alternate a title and its detail); two struts of one height putting
/// a baseline at exactly one place share a pixel.
#[doc(hidden)]
pub struct Baselines {
    kept: Placed,
    /// Its lines' heights were set (`sets_lines`).
    set: bool,
}
/// What `Baselines` last worked out, for lines of `height` with the baseline
/// `offset` below their top at `scale`, their heights `set` or not: a line's
/// baseline, `less` above its own, `above` device pixels lower.
#[derive(Clone, Copy)]
struct Placed {
    height: f32,
    offset: f32,
    scale: f32,
    set: bool,
    less: f32,
    above: f32,
}
/// How many placements `Baselines` keeps, the last first.
const KEPT: usize = 4;
thread_local! {
    static PLACED: [std::cell::Cell<Placed>; KEPT] = const {
        [const {
            std::cell::Cell::new(Placed { height: f32::NAN, offset: 0., scale: 0., set: false, less: 0., above: 0. })
        }; KEPT]
    };
}
impl Default for Baselines {
    fn default() -> Self {
        Self::new(false)
    }
}
impl Baselines {
    /// Baselines of lines whose heights were `set` (`sets_lines`): a line
    /// as tall as its strut's ascent and descent at 1x has its leading.
    #[inline]
    pub fn new(set: bool) -> Self {
        // The last placement, if for lines like these: all this one places
        // are (`of` compares the rest).
        let last = PLACED.with(|placed| placed[0].get());
        Self {
            kept: match last.set == set {
                true => last,
                false => Placed {
                    height: f32::NAN,
                    ..last
                },
            },
            set,
        }
    }
    /// `run`'s baseline at `scale`, `runs` the iterator it came from.
    #[inline]
    pub fn of<'a>(
        &mut self,
        run: &cosmic_text::LayoutRun<'a>,
        runs: &impl StrutRuns<'a>,
        scale: f32,
    ) -> f32 {
        let offset = run.line_y - run.line_top;
        let kept = self.kept;
        if run.line_height != kept.height || offset != kept.offset || scale != kept.scale {
            self.place(run.line_height, offset, runs.strut(), scale);
        }
        baseline(run.line_y - self.kept.less, self.kept.above, scale)
    }
    #[cold]
    #[inline(never)]
    fn place(&mut self, height: f32, offset: f32, strut: [f32; 3], scale: f32) {
        PLACED.with(|placed| {
            // One placed before (not the last: `of` checked it), swapped
            // with the last.
            for kept in &placed[1..] {
                let p = kept.get();
                if p.height == height && p.offset == offset && p.scale == scale && p.set == self.set
                {
                    kept.set(placed[0].get());
                    placed[0].set(p);
                    self.kept = p;
                    return;
                }
            }
            self.work_out(height, offset, strut, scale);
            for i in (1..KEPT).rev() {
                placed[i].set(placed[i - 1].get());
            }
            placed[0].set(self.kept);
        });
    }
    /// The placement for lines of `height`, their baseline `offset` below
    /// their top, at `scale`, from their strut.
    #[inline(always)]
    fn work_out(
        &mut self,
        height: f32,
        offset: f32,
        [ascent, descent, strut_height]: [f32; 3],
        scale: f32,
    ) {
        let (less, above) = match strut_height > 0. {
            // As the fork centres it (`LayoutRunIter`), so a line of text
            // alone is exactly there.
            true => {
                let (a, d) = (round_px(ascent * scale), round_px(descent * scale));
                let above = match !self.set && strut_height == round_px(ascent) + round_px(descent)
                {
                    true => a,
                    false => floor_px((strut_height * scale - a - d) / 2.) + a,
                };
                ((strut_height - (ascent + descent)) / 2. + ascent, above)
            }
            false => (0., 0.),
        };
        self.kept = Placed {
            height,
            offset,
            scale,
            set: self.set,
            less,
            above,
        };
    }
}
/// `run`'s baseline at `scale`, in device pixels below its text's top, for
/// text drawn through a turn (`device_text`), unrounded: where Blink lays
/// it out at the scale. A line height set in pixels (not `normal`) is that
/// many points at the scale, the font's ascent and descent rounded there
/// and the half-leading floored, though their rounding in points fills it,
/// where `Baselines::of` takes a strut so filled for a normal line's (the
/// ascent alone, as a normal line's leading is none); a normal line is as
/// `of` places it. Chrome then puts a turned line's row on a whole pixel of
/// the layer's own space, as an upright one's on the window's: 14px/18px
/// Geist at 1.25x has its baseline 17 below its top there (`of`: 18), and
/// one starting 7.5 down sits on 25 (`of`: 25.5, unrounded).
#[doc(hidden)]
#[cold]
#[inline(never)]
pub fn turned_baseline(
    run: &cosmic_text::LayoutRun<'_>,
    strut: [f32; 3],
    scale: f32,
    normal: bool,
) -> f32 {
    let [ascent, descent, strut_height] = strut;
    if strut_height <= 0. {
        return run.line_y * scale;
    }
    let (a, d) = (round_px(ascent * scale), round_px(descent * scale));
    let above = match normal && strut_height == round_px(ascent) + round_px(descent) {
        true => a,
        false => floor_px((strut_height * scale - a - d) / 2.) + a,
    };
    let less = (strut_height - (ascent + descent)) / 2. + ascent;
    (run.line_y - less) * scale + above
}
thread_local! {
    /// The phase lines are placed for (`begin_line_phase`), in 64ths of a
    /// device pixel, and whether a line placed since lay part way into one.
    static LINE_PHASE: std::cell::Cell<(i32, bool)> = const { std::cell::Cell::new((0, false)) };
}
/// Lines placed from here (`Baselines::of`) are a text's whose top lies
/// `phase` 64ths of a device pixel past the pixel it is drawn from (-32 up
/// to 32): Chrome rounds a line's place on the page once, its box's and
/// the line's own together, so a line a fraction into a pixel goes to
/// whichever the two make. Until `end_line_phase`; with none, a phase of 0.
#[doc(hidden)]
#[inline]
pub fn begin_line_phase(phase: i32) {
    LINE_PHASE.set((phase, false));
}
/// The phase lines were placed for since `begin_line_phase`, if one of them
/// lay part way into a device pixel (only such a line's place moves with
/// it); lines placed after are for none.
#[doc(hidden)]
#[inline]
pub fn end_line_phase() -> Option<i32> {
    let (phase, moves) = LINE_PHASE.replace((0, false));
    moves.then_some(phase)
}
/// `f`, its lines placed for no text's phase (`begin_line_phase`): text
/// placed apart from a frame's shaping (a canvas's, a hit test's), the
/// phase a text being shaped armed kept for it.
#[doc(hidden)]
#[inline(never)]
pub fn without_line_phase<T>(f: impl FnOnce() -> T) -> T {
    let kept = LINE_PHASE.replace((0, false));
    let out = f();
    LINE_PHASE.set(kept);
    out
}
/// A line's baseline in device pixels, `y` (its place less its strut's
/// centring, in points) at `scale` and `above` on: to a 64th of a device
/// pixel first, as a LayoutUnit holds it (a line at a half, 54.5 for 18 px
/// lines at 1.75x, is one, not the float a hair short of it that layout's
/// sums leave), then with the text's phase (`begin_line_phase`), a half up.
/// A call of its own: inlined, it moved the frame's code about
/// (`render_flat_taking`, where lines are placed when a text is shaped).
#[inline(never)]
fn baseline(y: f32, above: f32, scale: f32) -> f32 {
    let exact = floor_i((y * scale + above) * 64. + 0.5);
    let (phase, moves) = LINE_PHASE.get();
    if exact & 63 != 0 && !moves {
        LINE_PHASE.set((phase, true));
    }
    ((exact + phase + 32) >> 6) as f32
}
/// `floor_px`, as an integer.
#[inline]
fn floor_i(x: f32) -> i32 {
    let whole = x as i32;
    whole - i32::from(x < whole as f32)
}
/// `x.round()` for a pixel coordinate (under 2^23), without the libm call
/// x86-64's baseline makes of it: exact, halves away from zero.
#[inline]
fn round_px(x: f32) -> f32 {
    let whole = x as i32 as f32;
    match x - whole {
        part if part >= 0.5 => whole + 1.,
        part if part <= -0.5 => whole - 1.,
        _ => whole,
    }
}
/// `x.floor()` for a pixel coordinate (`round_px`).
#[inline]
fn floor_px(x: f32) -> f32 {
    let whole = x as i32 as f32;
    if x < whole { whole - 1. } else { whole }
}
/// A line of laid-out text: its index, baseline and glyphs, in points.
#[doc(hidden)]
pub struct LaidLine {
    pub line_i: usize,
    pub line_y: f32,
    pub glyphs: Vec<cosmic_text::LayoutGlyph>,
    pub line_top: f32,
    /// Its strut (`LayoutRunIter::last_strut`), from which the renderer
    /// places its baseline (`Baselines`).
    pub strut: [f32; 3],
}
impl LaidLine {
    /// It as a buffer's layout run (without its text or decorations).
    pub fn run(&self) -> cosmic_text::LayoutRun<'_> {
        cosmic_text::LayoutRun {
            line_i: self.line_i,
            text: "",
            rtl: false,
            glyphs: &self.glyphs,
            decorations: &[],
            line_y: self.line_y,
            line_top: self.line_top,
            line_height: self.strut[2],
            line_w: 0.,
        }
    }
}
/// The bytes a `Generations`' new generation holds before it is the old one.
const GENERATION_BYTES: usize = 8 << 20;
/// A bounded cache: what is put in goes in the new generation; when that
/// holds `GENERATION_BYTES`, it becomes the old one and the old one goes.
/// What is asked from the old one moves back to the new.
struct Generations<K, V> {
    new: std::collections::HashMap<K, V>,
    old: std::collections::HashMap<K, V>,
    bytes: usize,
}
impl<K, V> Default for Generations<K, V> {
    fn default() -> Self {
        Self {
            new: Default::default(),
            old: Default::default(),
            bytes: 0,
        }
    }
}
impl<K: std::hash::Hash + Eq, V: Clone> Generations<K, V> {
    /// What `key` has, else `make`'s, kept as `bytes` big.
    fn get(&mut self, key: K, make: impl FnOnce() -> V, bytes: impl Fn(&V) -> usize) -> V {
        if let Some(value) = self.new.get(&key) {
            return value.clone();
        }
        let value = self.old.remove(&key).unwrap_or_else(make);
        self.bytes += bytes(&value) + 64;
        if self.bytes > GENERATION_BYTES {
            self.old = std::mem::take(&mut self.new);
            self.bytes = 0;
        }
        self.new.insert(key, value.clone());
        value
    }
    fn clear(&mut self) {
        self.new.clear();
        self.old.clear();
        self.bytes = 0;
    }
}
/// Rich text rasterized: each glyph's position, colour and image, then
/// the decorations (backgrounds, underlines, strikethroughs).
pub type RichRaster = (
    Vec<(i32, i32, zgx::scene::Color, cosmic_text::SwashImage)>,
    Vec<RichDecoration>,
);
impl CpuTextRaster {
    /// Make `font` available to the text it rasterizes.
    pub fn register_font(&mut self, font: &FontData) {
        font.install(&mut self.fonts);
        self.glyphs.clear();
        self.layouts.clear();
    }
    /// Shape `font`'s families with it alone from now on, in place of their
    /// faces (`FontData::replace_in`), as a window does after
    /// `GpuContext::replace_font`.
    pub fn replace_font(&mut self, font: &FontData) {
        font.replace_in(&mut self.fonts);
    }
    /// Rasterize `rich` laid out in `width` by `height`.
    pub fn rasterize_rich(
        &mut self,
        rich: &zgx::rich_text::RichText,
        width: f32,
        height: f32,
    ) -> RichRaster {
        let buffer = rich_buffer(&mut self.fonts, rich, Some(width), Some(height));
        let starts = line_starts(&buffer);
        let mut images = Vec::new();
        for run in buffer.layout_runs() {
            for glyph in run.glyphs {
                let p = glyph.physical((0., 0.), 1.);
                let color = rich.runs()[run_at(rich, starts[run.line_i] + glyph.start)].color;
                // Thickened for its run's colour, as the GPU renderer keys it.
                let key = smoothed(p.cache_key, smoothing(color));
                if let Some(image) = glyph_image(&mut self.swash, &mut self.fonts, key) {
                    images.push((p.x, p.y + run.line_y as i32, color, image));
                }
            }
        }
        (images, rich_decorations(&buffer, rich, &mut self.fonts, 1.))
    }
    /// Rasterize `text` at `size` in `font`, laid out in `width` by `height`:
    /// each glyph's position and image.
    pub fn rasterize(
        &mut self,
        text: &str,
        size: f32,
        width: f32,
        height: f32,
        font: &zgx::text_layout::FontStyle,
    ) -> Vec<(i32, i32, cosmic_text::SwashImage)> {
        let size = size.max(1.);
        let line_height = line_pitch(&mut self.fonts, font, size);
        let mut buffer = Buffer::new_empty(Metrics::new(size, line_height));
        buffer.set_size(wrap_width(Some(width)), Some(height));
        set_buffer_text(&mut self.fonts, &mut buffer, text, font, size);
        buffer.shape_until_scroll(&mut self.fonts, false);
        let mut images = Vec::new();
        for run in buffer.layout_runs() {
            for glyph in run.glyphs {
                let physical = glyph.physical((0., 0.), 1.);
                if let Some(image) =
                    glyph_image(&mut self.swash, &mut self.fonts, physical.cache_key)
                {
                    images.push((physical.x, physical.y + run.line_y as i32, image));
                }
            }
        }
        images
    }
    /// Its fonts and glyph cache, for a renderer that places glyphs its own
    /// way (zgx-gpu's canvas labels, as the GPU renderer places them).
    /// Its glyphs and layouts kept are dropped: the fonts may change.
    #[doc(hidden)]
    pub fn parts(&mut self) -> (&mut FontSystem, &mut cosmic_text::SwashCache) {
        self.glyphs.clear();
        self.layouts.clear();
        (&mut self.fonts, &mut self.swash)
    }
    /// `key`'s glyph drawn through `matrix` and moved `offset` pixels
    /// (`glyph_image_transformed`), not kept: a turned label's, as a
    /// window draws it in device space.
    #[doc(hidden)]
    pub fn glyph_transformed(
        &mut self,
        key: cosmic_text::CacheKey,
        matrix: [f32; 4],
        offset: (f32, f32),
    ) -> Option<cosmic_text::SwashImage> {
        glyph_image_transformed(&mut self.swash, &mut self.fonts, key, matrix, offset)
    }
    /// `key`'s glyph image (`glyph_image`), kept for the next time it is asked.
    #[doc(hidden)]
    pub fn glyph(&mut self, key: cosmic_text::CacheKey) -> Option<Arc<cosmic_text::SwashImage>> {
        let (swash, fonts) = (&mut self.swash, &mut self.fonts);
        self.glyphs.get(
            key,
            || glyph_image(swash, fonts, key).map(Arc::new),
            |image| image.as_ref().map_or(0, |image| image.data.len()),
        )
    }
    /// `text` at `size` in `font`, laid out in `width` by `height` as
    /// `rasterize` lays it out: its lines in points, kept for the next time
    /// it is asked.
    #[doc(hidden)]
    pub fn layout(
        &mut self,
        text: &str,
        size: f32,
        width: f32,
        height: f32,
        font: &zgx::text_layout::FontStyle,
    ) -> Arc<[LaidLine]> {
        let key = (
            text.to_owned(),
            size.to_bits(),
            width.to_bits(),
            height.to_bits(),
            font.clone(),
        );
        let fonts = &mut self.fonts;
        self.layouts.get(
            key,
            || {
                let size = size.max(1.);
                let line_height = line_pitch(fonts, font, size);
                let mut buffer = Buffer::new_empty(Metrics::new(size, line_height));
                buffer.set_size(wrap_width(Some(width)), Some(height));
                set_buffer_text(fonts, &mut buffer, text, font, size);
                buffer.shape_until_scroll(fonts, false);
                let mut runs = buffer.layout_runs();
                let mut lines = Vec::new();
                while let Some(run) = runs.next() {
                    lines.push(LaidLine {
                        line_i: run.line_i,
                        line_y: run.line_y,
                        glyphs: run.glyphs.to_vec(),
                        line_top: run.line_top,
                        strut: runs.strut(),
                    });
                }
                lines.into()
            },
            |lines| {
                text.len()
                    + lines
                        .iter()
                        .map(|line| line.glyphs.len() * size_of::<cosmic_text::LayoutGlyph>())
                        .sum::<usize>()
            },
        )
    }
    /// The width and height `text` takes at `size` in `font`, wrapped at
    /// `width` if given, as a scene measures it
    /// (`Scene::measure_text_with_font` with these fonts).
    pub fn measure(
        &mut self,
        text: &str,
        size: f32,
        width: Option<f32>,
        font: &zgx::text_layout::FontStyle,
    ) -> (f32, f32) {
        ShapedText::with_font(&mut self.fonts, text, size, width, font).size()
    }
}

#[cfg(test)]
mod visual_line_tests {
    use super::*;
    /// `grapheme_start` agrees with a walk of every grapheme from the start,
    /// at every byte: clusters of marks, emoji sequences, flags, Hangul.
    #[test]
    fn grapheme_start_finds_the_grapheme_from_its_byte() {
        for text in [
            "",
            "plain words",
            "e\u{301}a\u{308}\u{323}x",
            "a\u{1f469}\u{200d}\u{1f469}\u{200d}\u{1f467}b\u{1f1ef}\u{1f1f5}\u{1f1eb}\u{1f1f7}c",
            "\u{d55c}\u{ad6d}\u{c5b4} \u{1100}\u{1161}\u{11a8}",
            "\r\nline\r\n",
            "\u{fdfa} \u{645}\u{631}\u{62d}\u{628}\u{627}",
        ] {
            for at in 0..=text.len() + 2 {
                let walked = if at >= text.len() {
                    text.len()
                } else {
                    text.grapheme_indices(true)
                        .map(|(i, _)| i)
                        .take_while(|&i| i <= at)
                        .last()
                        .unwrap_or(0)
                };
                assert_eq!(grapheme_start(text, at), walked, "{text:?} at {at}");
            }
        }
    }
    use zgx::text_layout::{TextAffinity, TextLayout, TextPosition};

    /// Text in another case (CSS's `text-transform`) draws that case's
    /// glyphs, as Chrome does, each keeping its own character's place in
    /// the text: carets and selections are the text's.
    #[test]
    fn a_text_in_another_case_draws_its_glyphs_and_keeps_its_characters() {
        use zgx::text_layout::{FontFeatures, FontStyle, TextTransform};
        let mut fonts = crate::font_cache::system_fonts();
        let cased = |transform| FontStyle {
            features: FontFeatures::default().with_text_transform(transform),
            ..FontStyle::default()
        };
        let glyphs = |text: &str, font: &FontStyle, fonts: &mut FontSystem| {
            let shaped = ShapedText::with_font(fonts, text, 18., None, font);
            let runs = shaped.buffer.layout_runs();
            (runs.flat_map(|run| run.glyphs.iter().map(|g| (g.glyph_id, g.start, g.end))))
                .collect::<Vec<_>>()
        };
        let ids = |g: &[(u16, usize, usize)]| g.iter().map(|g| g.0).collect::<Vec<_>>();
        let plain = FontStyle::default();
        for (transform, text, drawn) in [
            (TextTransform::Uppercase, "hello, world", "HELLO, WORLD"),
            (TextTransform::Lowercase, "Hello, WORLD", "hello, world"),
            (
                TextTransform::Capitalize,
                "it's a foo-bar (test) 3rd \u{e9}t\u{e9} a.b x_y \u{df}a \u{1c9}ubav",
                "It's A Foo-Bar (Test) 3rd \u{c9}t\u{e9} A.B X_y \u{df}a \u{1c8}ubav",
            ),
        ] {
            let cased = glyphs(text, &cased(transform), &mut fonts);
            assert_eq!(
                ids(&cased),
                ids(&glyphs(drawn, &plain, &mut fonts)),
                "{transform:?}"
            );
            // Its own characters, not the case's.
            assert_eq!(cased.last().map(|g| g.2), Some(text.len()), "{transform:?}");
        }
        // A capital of two letters (`ß`, `SS`): both at its byte.
        let upper = glyphs("stra\u{df}e", &cased(TextTransform::Uppercase), &mut fonts);
        assert_eq!(ids(&upper), ids(&glyphs("STRASSE", &plain, &mut fonts)));
        let at: Vec<_> = upper.iter().map(|g| (g.1, g.2)).collect();
        assert_eq!(at, [(0, 1), (1, 2), (2, 3), (3, 4), (4, 6), (4, 6), (6, 7)]);
        // Its carets are the character's: `ß` from its first `S` to past
        // its second, the next letter after both.
        let text = "stra\u{df}e";
        let shaped = ShapedText::with_font(
            &mut fonts,
            text,
            18.,
            None,
            &cased(TextTransform::Uppercase),
        );
        let lines = shaped.line_carets(text).expect("its text");
        let x: Vec<f32> = (shaped.buffer.layout_runs())
            .flat_map(|run| run.glyphs.iter().map(|g| g.x).collect::<Vec<_>>())
            .collect();
        assert_eq!(
            &lines[0].carets[4..6],
            &[x[4], x[6]],
            "{:?} {x:?}",
            lines[0].carets
        );
        // A word's last sigma, small, is final.
        let lower = glyphs(
            "\u{39f}\u{394}\u{39f}\u{3a3} \u{3a3}\u{39f}",
            &cased(TextTransform::Lowercase),
            &mut fonts,
        );
        let drawn = glyphs(
            "\u{3bf}\u{3b4}\u{3bf}\u{3c2} \u{3c3}\u{3bf}",
            &plain,
            &mut fonts,
        );
        assert_eq!(ids(&lower), ids(&drawn));
        // Plain text is as it was.
        let none = glyphs("hello", &cased(TextTransform::None), &mut fonts);
        assert_eq!(ids(&none), ids(&glyphs("hello", &plain, &mut fonts)));
    }

    /// With hyphenation, words break inside at their points, a hyphen
    /// (holding no text) ending the line; without, at their ends.
    #[cfg(feature = "hyphens")]
    #[test]
    fn hyphenated_words_break_inside_with_a_hyphen() {
        use zgx::text_layout::{FontFeatures, FontStyle};
        let mut fonts = crate::font_cache::system_fonts();
        let text = "Characteristically incomprehensible internationalization";
        let plain = FontStyle::default();
        let hyphenated = FontStyle {
            features: FontFeatures::default().with_hyphens(true),
            ..FontStyle::default()
        };
        let lines = |font: &FontStyle, fonts: &mut FontSystem| {
            let shaped = ShapedText::with_font(fonts, text, 18., Some(140.), font);
            let mut rows = Vec::new();
            for run in shaped.buffer.layout_runs() {
                let glyphs: Vec<_> = run.glyphs.iter().map(|g| (g.start, g.end)).collect();
                rows.push(glyphs);
            }
            (rows, shaped)
        };
        let (plain_rows, _) = lines(&plain, &mut fonts);
        let (rows, shaped) = lines(&hyphenated, &mut fonts);
        let hyphen = |rows: &[Vec<(usize, usize)>]| {
            (rows.iter()).any(|row| row.iter().any(|(start, end)| start == end))
        };
        assert!(!hyphen(&plain_rows), "no hyphens without: {plain_rows:?}");
        // Some line ends with the hyphen: a glyph at the break, holding no
        // text, inside a word.
        let ends: Vec<usize> = rows
            .iter()
            .filter_map(|row| row.last().filter(|(start, end)| start == end).map(|g| g.0))
            .collect();
        assert!(!ends.is_empty(), "{rows:?}");
        for at in ends {
            let (before, after) = (text[..at].chars().last(), text[at..].chars().next());
            assert!(before.is_some_and(char::is_alphabetic), "{at}");
            assert!(after.is_some_and(char::is_alphabetic), "{at}");
        }
        // All the text is still there, and selects.
        let selected: f32 = shaped
            .selection(0..text.len())
            .iter()
            .map(|r| r.width)
            .sum();
        assert!(selected > 0.);
        assert!(shaped.hit_test(0., 0.).is_some());
    }

    /// A word that fills the line, then spaces: they hang past its end, as
    /// AppKit's text views hang them, and the caret after them stays at the
    /// line's end (it went to the text's start once the second space had no
    /// glyph). Typed on, the next word starts the next line.
    #[test]
    fn spaces_after_a_word_that_fills_the_line_keep_the_caret_at_its_end() {
        let mut fonts = FontSystem::new();
        let word = "sdfjsfkjdhsfjkdshfkjsdhfjdksfh";
        let w = ShapedText::new(&mut fonts, word, 14., None).size().0;
        let end_of_word = |shaped: &ShapedText| {
            shaped.caret_position(TextPosition {
                byte_offset: word.len(),
                affinity: TextAffinity::Before,
            })
        };
        for extra in [0., 0.5, 2., 3.5] {
            for spaces in 1..=3 {
                let text = format!("{word}{}", " ".repeat(spaces));
                let shaped = ShapedText::new(&mut fonts, text.as_str(), 14., Some(w + extra));
                let word_end = end_of_word(&shaped);
                for affinity in [TextAffinity::Before, TextAffinity::After] {
                    let caret = shaped.caret_position(TextPosition {
                        byte_offset: text.len(),
                        affinity,
                    });
                    // After the word on its line, where the spaces hang, or
                    // on a line the spaces wrapped to; never back before
                    // the word's end on its own line.
                    let after = caret.y == word_end.y && caret.x >= word_end.x - 0.5;
                    assert!(
                        after || caret.y > word_end.y,
                        "{spaces} space(s), width +{extra}: caret at ({}, {}), the word ends at ({}, {})",
                        caret.x,
                        caret.y,
                        word_end.x,
                        word_end.y
                    );
                    if spaces == 1 {
                        assert!(after, "one space hangs on the word's line (width +{extra})");
                    }
                }
            }
            // Typed on after two spaces: the next word starts the next line.
            let text = format!("{word}  x");
            let shaped = ShapedText::new(&mut fonts, text.as_str(), 14., Some(w + extra));
            let caret = shaped.caret_position(TextPosition {
                byte_offset: text.len(),
                affinity: TextAffinity::After,
            });
            assert!(
                caret.y > end_of_word(&shaped).y,
                "width +{extra}: the next word wraps"
            );
        }
    }

    #[test]
    fn a_selection_shows_an_empty_line_as_a_sliver() {
        let mut fonts = FontSystem::new();
        let layout = ShapedText::new(&mut fonts, "ab\n\ncd", 18., None);
        let rows = layout.selection(0..6);
        assert_eq!(rows.len(), 3);
        let sliver = rows[1];
        assert_eq!(
            sliver.width,
            zgx::text_layout::empty_line_width(sliver.height)
        );
        assert_eq!(sliver.y, rows[0].y + rows[0].height);
        assert_eq!(layout.selection(0..2).len(), 1, "no line break selected");
        assert_eq!(layout.selection(3..4), [sliver], "its break alone");
        let last = ShapedText::new(&mut fonts, "ab\n", 18., None);
        assert_eq!(last.selection(0..3).len(), 1, "the last line has no break");
    }

    #[test]
    fn logical_visual_row_range_includes_mixed_bidi_clusters_beyond_physical_edges() {
        // cosmic-text 0.14 put the physical edges of these rows inside the
        // logical range; 0.19 no longer does, but the range must hold either way.
        let mut fonts = FontSystem::new();
        for content in ["abc אבג", "אבג abc", "abc אבג xyz דהו", "אבג abc דהו xyz"]
        {
            for width in [None, Some(74.)] {
                let layout = ShapedText::new(&mut fonts, content, 18., width);
                for run in layout.buffer.layout_runs() {
                    let hit = layout.hit_position(run.line_w * 0.5, run.line_top + 1.);
                    let (start, end) = layout.visual_line_range(hit);
                    let offset = layout.line_offsets[run.line_i];
                    let expected_start = offset + run.glyphs.iter().map(|g| g.start).min().unwrap();
                    let expected_end = offset + run.glyphs.iter().map(|g| g.end).max().unwrap();
                    assert_eq!(
                        (start.byte_offset, end.byte_offset),
                        (expected_start, expected_end)
                    );
                    assert_eq!(start.affinity, TextAffinity::After);
                    assert_eq!(end.affinity, TextAffinity::Before);
                    for glyph in run.glyphs {
                        assert!(
                            start.byte_offset <= offset + glyph.start
                                && end.byte_offset >= offset + glyph.end
                        );
                    }
                    assert_eq!(layout.caret_position(start).y, run.line_top);
                    assert_eq!(layout.caret_position(end).y, run.line_top);
                }
            }
        }
    }

    #[test]
    fn visual_row_ranges_exclude_hard_endings_and_preserve_empty_rows_and_wrap_affinity() {
        let mut fonts = FontSystem::new();
        let content = "abc אבג\r\n\n";
        let layout = ShapedText::new(&mut fonts, content, 18., None);
        let first_end = content.find('\r').unwrap();
        for (offset, expected) in [
            (0, (0, first_end)),
            (first_end + 2, (first_end + 2, first_end + 2)),
            (content.len(), (content.len(), content.len())),
        ] {
            let range = layout.visual_line_range(TextPosition {
                byte_offset: offset,
                affinity: TextAffinity::After,
            });
            assert_eq!((range.0.byte_offset, range.1.byte_offset), expected);
        }
        let empty = ShapedText::new(&mut fonts, "", 18., None);
        let range = empty.visual_line_range(TextPosition::default());
        assert_eq!((range.0.byte_offset, range.1.byte_offset), (0, 0));
        let wrapped = ShapedText::new(&mut fonts, "abcdefghijklmnop", 18., Some(48.));
        let first = wrapped.visual_line_range(TextPosition::default());
        let second = wrapped.visual_line_range(TextPosition {
            affinity: TextAffinity::After,
            ..first.1
        });
        assert_eq!(first.1.byte_offset, second.0.byte_offset);
        assert!(wrapped.caret_position(first.1).y < wrapped.caret_position(second.0).y);
        assert_eq!(wrapped.visual_line_range(first.1), first);
    }

    #[test]
    fn wrapped_unicode_hit_caret_and_selection_share_visual_lines() {
        let mut fonts = FontSystem::new();
        let content = "aébcdefghijklmnop";
        let layout = ShapedText::new(&mut fonts, content, 18., Some(48.));
        let end = layout.visual_line_edge(TextPosition::default(), true);
        assert!(end.byte_offset > 0 && end.byte_offset < content.len());
        assert_eq!(end.affinity, TextAffinity::Before);
        let upstream = layout.caret_position(end);
        let next = TextPosition {
            affinity: TextAffinity::After,
            ..end
        };
        let downstream = layout.caret_position(next);
        assert_eq!(upstream.y, 0.);
        assert!(downstream.y > upstream.y);
        assert_eq!(
            layout.visual_line_edge(next, false).byte_offset,
            end.byte_offset
        );
        assert_eq!(layout.hit_position(f32::MAX, upstream.y + 1.), end);
        assert_eq!(layout.hit_position(-1., downstream.y + 1.), next);
        let selection = TextLayout::selection(&layout, 0..content.len());
        assert!(selection.len() > 1);
        assert!(selection.iter().all(|r| r.width > 0. && r.height > 0.));
        for rect in &selection {
            for x in [rect.x, rect.x + rect.width * 0.5, rect.x + rect.width] {
                let position = layout.hit_position(x, rect.y + 1.);
                assert!(
                    content
                        .grapheme_indices(true)
                        .any(|(i, _)| i == position.byte_offset)
                        || position.byte_offset == content.len()
                );
                assert!((layout.caret_position(position).y - rect.y).abs() < 0.1);
            }
        }
    }

    /// Each line as `Scene::text_lines` worked them out one by one: its
    /// range from `visual_line_range`, a caret a grapheme, its end's.
    fn lines_one_by_one(layout: &ShapedText, text: &str) -> Vec<(Range<usize>, Vec<f32>)> {
        let at = |byte, affinity| {
            layout
                .caret_position(TextPosition {
                    byte_offset: byte,
                    affinity,
                })
                .x
        };
        let mut lines = Vec::new();
        let mut start = 0;
        loop {
            let (first, last) = layout.visual_line_range(TextPosition {
                byte_offset: start,
                affinity: TextAffinity::After,
            });
            let range = first.byte_offset.max(start)..last.byte_offset.max(start);
            let mut carets: Vec<f32> = text[range.clone()]
                .grapheme_indices(true)
                .map(|(o, _)| at(range.start + o, TextAffinity::After))
                .collect();
            carets.push(at(range.end, TextAffinity::Before));
            lines.push((range.clone(), carets));
            let next = if text[range.end..].starts_with("\r\n") {
                range.end + 2
            } else if text[range.end..].starts_with(['\n', '\r']) {
                range.end + 1
            } else {
                range.end
            };
            if next <= start || next > text.len() || (next == range.end && next >= text.len()) {
                break;
            }
            start = next;
        }
        lines
    }

    #[test]
    fn a_grapheme_where_the_direction_changes_ends_at_its_own_edge() {
        let mut fonts = FontSystem::new();
        // Right to left, `ABC` a run left to right in it: the space before
        // it is the Hebrew run's, and the caret after it (before `A`) at the
        // far side of `ABC`.
        let content = "אב ABC גד";
        let layout = ShapedText::new(&mut fonts, content, 18., Some(400.));
        let lines = layout.line_carets(content).unwrap();
        let line = &lines[0];
        let count = content.graphemes(true).count();
        assert_eq!(line.ends.len(), count);
        let width = |i: usize| (line.ends[i] - line.carets[i]).abs();
        let (space, c) = (2, 5);
        assert!(width(space) > 1. && width(space) < 10., "{line:?}");
        assert!(
            (line.carets[space + 1] - line.carets[space]).abs() > 20.,
            "the next caret is past ABC: {line:?}"
        );
        assert!(width(c) > 1. && width(c) < 20., "{line:?}");
        // Within a run each grapheme ends at the next caret.
        for i in [0, 1, 3, 4, 6, 7] {
            assert!(
                (line.ends[i] - line.carets[i + 1]).abs() < 0.01,
                "{i}: {line:?}"
            );
        }
        // Each grapheme's edges hold it alone: none overlap.
        let mut spans: Vec<(f32, f32)> = (0..count)
            .map(|i| {
                (
                    line.carets[i].min(line.ends[i]),
                    line.carets[i].max(line.ends[i]),
                )
            })
            .collect();
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        for pair in spans.windows(2) {
            assert!(pair[0].1 <= pair[1].0 + 0.01, "{spans:?}");
        }
    }

    #[test]
    fn every_lines_carets_come_from_one_walk_as_they_did_line_by_line() {
        let mut fonts = FontSystem::new();
        // Unwrapped lines, as they were (one by one, a wrapped text's lines
        // after its first were lost: their start sat at the first's end).
        for (content, width) in [
            ("first line\nsecond line\r\nthird", 400.),
            ("abc אבג xyz אבג def", 400.),
            ("אבגדהוזחטיכלמנסעפצקרשת", 400.),
            ("e\u{301}x office words", 400.),
        ] {
            let layout = ShapedText::new(&mut fonts, content, 18., Some(width));
            let fast = layout.line_carets(content).expect("one pass");
            let slow = lines_one_by_one(&layout, content);
            assert_eq!(
                fast.len(),
                slow.len(),
                "{content:?}: lines {:?} vs {:?}",
                fast.iter().map(|l| l.range.clone()).collect::<Vec<_>>(),
                slow.iter().map(|l| l.0.clone()).collect::<Vec<_>>()
            );
            for (line, (range, carets)) in fast.iter().zip(&slow) {
                assert_eq!(&line.range, range, "{content:?}");
                assert_eq!(line.carets.len(), carets.len(), "{content:?} {range:?}");
                for (a, b) in line.carets.iter().zip(carets) {
                    assert!(
                        (a - b).abs() < 0.01,
                        "{content:?} {range:?}: {:?} not {carets:?}",
                        line.carets
                    );
                }
            }
        }
        // Wrapped: every row, in order, a caret a grapheme and its end.
        for (content, width) in [
            ("one two three four five six seven eight nine ten", 90.),
            ("abc אבג xyz אבג def", 70.),
        ] {
            let layout = ShapedText::new(&mut fonts, content, 18., Some(width));
            let lines = layout.line_carets(content).unwrap();
            assert!(lines.len() > 1, "{content:?} wraps");
            for pair in lines.windows(2) {
                assert!(pair[0].range.end <= pair[1].range.start, "{content:?}");
                assert!(pair[1].top > pair[0].top, "{content:?}: each row below");
            }
            for line in &lines {
                let graphemes = content[line.range.clone()].graphemes(true).count();
                assert_eq!(
                    line.carets.len(),
                    graphemes + 1,
                    "{content:?} {:?}",
                    line.range
                );
            }
            assert_eq!(lines.last().unwrap().range.end, content.len());
        }
        // A long, wrapped text: its glyphs walked once.
        let long = "a word ".repeat(1_500);
        let layout = ShapedText::new(&mut fonts, long.as_str(), 14., Some(300.));
        GLYPH_STEPS.with(|steps| steps.set(0));
        let lines = layout.line_carets(&long).unwrap();
        assert!(lines.len() > 100, "{} lines", lines.len());
        let steps = GLYPH_STEPS.with(|steps| steps.get());
        assert!(
            steps <= 2 * long.len(),
            "{steps} glyph steps for {} bytes",
            long.len()
        );
    }

    #[test]
    fn every_characters_caret_is_found_in_one_walk_of_the_glyphs() {
        let mut fonts = FontSystem::new();
        for content in [
            "plain words, e\u{301} combined, office (ligatures)".to_string(),
            "abc אבג xyz אבג def".to_string(),
        ] {
            let layout = ShapedText::new(&mut fonts, content.as_str(), 18., Some(120.));
            let offsets: Vec<usize> = content.grapheme_indices(true).map(|(i, _)| i).collect();
            let fast = layout.carets_x(&offsets);
            for (at, x) in offsets.iter().zip(fast) {
                let caret = layout.caret_position(TextPosition {
                    byte_offset: *at,
                    affinity: TextAffinity::After,
                });
                assert!(
                    (caret.x - x).abs() < 0.01,
                    "{content:?} at {at}: {x} not {}",
                    caret.x
                );
            }
        }
        // A long text's carets: the glyphs walked once, not once a character.
        let long = "a word ".repeat(1_500);
        let layout = ShapedText::new(&mut fonts, long.as_str(), 14., Some(600.));
        let offsets: Vec<usize> = long.grapheme_indices(true).map(|(i, _)| i).collect();
        GLYPH_STEPS.with(|steps| steps.set(0));
        let carets = layout.carets_x(&offsets);
        assert_eq!(carets.len(), 10_500);
        let steps = GLYPH_STEPS.with(|steps| steps.get());
        assert!(
            steps <= 2 * long.len(),
            "{steps} glyph steps for 10,500 characters"
        );
    }

    #[test]
    fn combining_interior_snaps_to_grapheme_and_crlf_edges_stay_on_line() {
        let mut fonts = FontSystem::new();
        let layout = ShapedText::new(&mut fonts, "e\u{301}x\r\n\n", 18., Some(200.));
        assert_eq!(TextLayout::caret(&layout, 1), TextLayout::caret(&layout, 0));
        assert_eq!(TextLayout::caret(&layout, 2), TextLayout::caret(&layout, 0));
        let end = layout.visual_line_edge(TextPosition::default(), true);
        assert_eq!(end.byte_offset, 4);
        assert_eq!(layout.caret_position(end).y, 0.);
        let final_line = TextPosition {
            byte_offset: 7,
            affinity: TextAffinity::After,
        };
        assert!(layout.caret_position(final_line).y > layout.line_height());
        assert_eq!(layout.visual_line_edge(final_line, false).byte_offset, 7);
    }

    #[test]
    fn bidi_visual_edges_stay_on_the_selected_wrapped_row() {
        let mut fonts = FontSystem::new();
        for content in ["אבגדהוזחטיכלמנסעפצקרשת", "abc אבג xyz אבג def"]
        {
            let layout = ShapedText::new(&mut fonts, content, 18., Some(70.));
            assert!(layout.size().1 > layout.line_height());
            for run in layout.buffer.layout_runs() {
                let position = layout.hit_position(run.line_w * 0.5, run.line_top + 1.);
                let start = layout.visual_line_edge(position, false);
                let end = layout.visual_line_edge(position, true);
                let left = layout.caret_position(start);
                let right = layout.caret_position(end);
                assert_eq!(left.y, run.line_top, "{content:?} {start:?}");
                assert_eq!(right.y, run.line_top, "{content:?} {end:?}");
                assert!(left.x <= right.x, "{content:?}: {left:?} {right:?}");
                assert!(content.is_char_boundary(start.byte_offset));
                assert!(content.is_char_boundary(end.byte_offset));
            }
        }
    }
}

#[cfg(test)]
mod line_height_tests {
    use super::*;
    use zgx::text_layout::{FontStyle, LineHeight, TextLayout, TextPosition};

    #[test]
    fn explicit_pitch_matches_carets_hit_selection_and_trailing_empty_line() {
        let mut fonts = FontSystem::new();
        for pitch in [8., 24., 40.] {
            let font = FontStyle {
                line_height: LineHeight::px(pitch),
                ..Default::default()
            };
            let layout = ShapedText::with_font(&mut fonts, "abc\ndef\n", 18., None, &font);
            assert_eq!(layout.line_height(), pitch);
            assert_eq!(layout.size().1, pitch * 3.);
            for (offset, row) in [(0, 0.), (4, 1.), (8, 2.)] {
                let caret = TextLayout::caret(&layout, offset);
                assert_eq!(caret.y, row * pitch);
                assert_eq!(caret.height, pitch);
                let hit = layout.hit_position(0., row * pitch + pitch * 0.5);
                assert_eq!(hit.byte_offset, offset);
                assert_eq!(layout.visual_line_edge(hit, false).byte_offset, offset);
            }
            let selection = layout.selection(0..7);
            assert_eq!(selection.len(), 2);
            assert_eq!(selection[0].height, pitch);
            assert_eq!(selection[1].y, pitch);
            assert_eq!(selection[1].height, pitch);
        }
    }

    #[test]
    fn custom_pitch_preserves_wrapping_and_visual_edges() {
        let mut fonts = FontSystem::new();
        let content = "alpha beta gamma delta";
        let normal = ShapedText::new(&mut fonts, content, 18., Some(60.));
        let font = FontStyle {
            line_height: LineHeight::px(37.),
            ..Default::default()
        };
        let spaced = ShapedText::with_font(&mut fonts, content, 18., Some(60.), &font);
        let normal_rows: Vec<_> = normal.buffer.layout_runs().collect();
        let spaced_rows: Vec<_> = spaced.buffer.layout_runs().collect();
        assert!(normal_rows.len() > 1);
        assert_eq!(normal_rows.len(), spaced_rows.len());
        assert_eq!(spaced.size().1, 37. * spaced_rows.len() as f32);
        for (index, (a, b)) in normal_rows.iter().zip(&spaced_rows).enumerate() {
            assert_eq!(a.line_w, b.line_w);
            assert_eq!(b.line_top, 37. * index as f32);
            let hit = spaced.hit_position(0., b.line_top + 1.);
            assert_eq!(spaced.caret_position(hit).y, b.line_top);
            let end = spaced.visual_line_edge(hit, true);
            assert_eq!(spaced.caret_position(end).y, b.line_top);
        }
        assert_eq!(
            normal
                .visual_line_edge(TextPosition::default(), true)
                .byte_offset,
            spaced
                .visual_line_edge(TextPosition::default(), true)
                .byte_offset
        );
    }

    #[test]
    fn a_raster_keeps_its_layouts_and_glyphs_until_its_fonts_change() {
        let mut raster = CpuTextRaster::default();
        let font = FontStyle::default();
        let text = "Kept text\nwraps";
        let laid = |raster: &mut CpuTextRaster, size| raster.layout(text, size, 60., 200., &font);
        let lines = laid(&mut raster, 18.);
        assert!(lines.len() >= 2);
        assert!(Arc::ptr_eq(&lines, &laid(&mut raster, 18.)));
        assert!(!Arc::ptr_eq(&lines, &laid(&mut raster, 19.)));
        // As `rasterize` lays it out: the same glyphs and lines.
        let images = raster.rasterize(text, 18., 60., 200., &font);
        let key = lines[0].glyphs[0].physical((0., 0.), 1.).cache_key;
        let image = raster.glyph(key).expect("a glyph image");
        assert_eq!(image.data, images[0].2.data);
        assert!(Arc::ptr_eq(&image, &raster.glyph(key).expect("kept")));
        // Its fonts lent out to change: what it kept goes.
        raster.parts();
        assert!(!Arc::ptr_eq(&lines, &laid(&mut raster, 18.)));
        let again = raster.glyph(key).expect("made again");
        assert!(!Arc::ptr_eq(&image, &again));
    }

    #[test]
    fn generations_hold_at_most_two_generations_and_keep_what_is_asked() {
        let mut cache = Generations::<u32, u32>::default();
        let chunk = GENERATION_BYTES / 4;
        for key in 0..100 {
            cache.get(key, || key, |_| chunk);
            // Asked every time: it never goes.
            assert_eq!(cache.get(0, || unreachable!(), |_| chunk), 0);
            assert!(cache.new.len() + cache.old.len() <= 9);
        }
        assert!(cache.new.contains_key(&0) || cache.old.contains_key(&0));
        assert!(!cache.new.contains_key(&1) && !cache.old.contains_key(&1));
    }

    #[test]
    fn software_shaping_uses_the_same_explicit_pitch() {
        let mut raster = CpuTextRaster::default();
        for pitch in [8., 40.] {
            let font = FontStyle {
                line_height: LineHeight::px(pitch),
                ..Default::default()
            };
            let images = raster.rasterize("M\nM", 18., 100., 100., &font);
            assert_eq!(images.len(), 2);
            assert_eq!(images[1].1 - images[0].1, pitch as i32);
            assert_eq!(images[0].2.data, images[1].2.data);
        }
    }

    #[test]
    fn default_measurement_includes_the_same_trailing_caret_row() {
        let mut fonts = FontSystem::new();
        let layout = ShapedText::new(&mut fonts, "text\n", 18., None);
        assert_eq!(
            super::super::measure_text(&mut fonts, "text\n", 18., None),
            layout.size()
        );
        assert_eq!(layout.size().1, layout.line_height() * 2.);
    }
}

#[cfg(test)]
mod cache_weight_tests {
    use super::*;
    use zgx::text_layout::TextLayout;

    #[test]
    fn native_accounting_includes_shape_and_layout_capacities() {
        let mut fonts = FontSystem::new();
        let mut layout = ShapedText::new(&mut fonts, "alpha beta\ngamma\n", 18., Some(45.));
        let weight = layout.cache_weight().unwrap();
        let rows: Vec<_> = layout.buffer.layout_runs().collect();
        let visible_glyph_bytes: usize = rows
            .iter()
            .map(|run| std::mem::size_of_val(run.glyphs))
            .sum();
        assert!(
            weight > std::mem::size_of::<ShapedText>() + layout.text.len() + visible_glyph_bytes
        );
        let prior_capacity = layout.buffer.lines.capacity();
        layout.buffer.lines.reserve(2048);
        assert_eq!(
            layout.cache_weight().unwrap() - weight,
            (layout.buffer.lines.capacity() - prior_capacity)
                * std::mem::size_of::<cosmic_text::BufferLine>()
        );
        let longer = ShapedText::new(&mut fonts, "alpha beta gamma\n".repeat(100), 18., Some(45.));
        assert!(longer.cache_weight().unwrap() > weight * 10);
    }
}

#[cfg(test)]
mod letter_spacing_tests {
    use super::*;
    use zgx::text_layout::{FontStyle, LetterSpacing, TextLayout};

    fn font(spacing: f32) -> FontStyle {
        FontStyle {
            letter_spacing: LetterSpacing::px(spacing),
            ..Default::default()
        }
    }

    #[test]
    fn pixel_tracking_changes_glyph_advances_not_by_font_size_multiple() {
        let mut fonts = FontSystem::new();
        for size in [12., 24.] {
            let normal = ShapedText::with_font(&mut fonts, "MMMM", size, None, &font(0.));
            for spacing in [-1., 3.] {
                let tracked = ShapedText::with_font(&mut fonts, "MMMM", size, None, &font(spacing));
                assert!((tracked.size().0 - normal.size().0 - spacing * 4.).abs() < 0.01);
                assert!(
                    (TextLayout::caret(&tracked, 4).x
                        - TextLayout::caret(&normal, 4).x
                        - spacing * 4.)
                        .abs()
                        < 0.01
                );
            }
            assert!(attrs(&font(0.), size).letter_spacing_opt.is_none());
            // A grid goes to cosmic-text as one, in EM, with no tracking.
            let grid = FontStyle {
                letter_spacing: LetterSpacing::cells(7.),
                ..Default::default()
            };
            let on_grid = attrs(&grid, size);
            // In the padding, a NaN no padding is; no tracking with it.
            let cell = on_grid.padding_opt.and_then(|spacing| spacing.cell());
            assert!((cell.unwrap() - 7. / size).abs() < 1e-5);
            assert!(on_grid.letter_spacing_opt.is_none());
            assert_eq!(
                attrs(&font(3.), size).letter_spacing_opt.unwrap().0,
                3. / size
            );
        }
    }

    #[test]
    fn unicode_and_negative_tracking_keep_finite_geometry_and_grapheme_hits() {
        let mut fonts = FontSystem::new();
        for content in ["e\u{301}x", "abc אבג xyz", "אבגדה", "MMMM"] {
            for spacing in [-100., -1., 0., 3.] {
                let layout =
                    ShapedText::with_font(&mut fonts, content, 18., Some(200.), &font(spacing));
                let size = layout.size();
                assert!(size.0.is_finite() && size.1.is_finite());
                let boundaries: Vec<_> = content
                    .grapheme_indices(true)
                    .map(|(i, _)| i)
                    .chain([content.len()])
                    .collect();
                for offset in &boundaries {
                    let caret = TextLayout::caret(&layout, *offset);
                    assert!(caret.x.is_finite() && caret.y.is_finite() && caret.height.is_finite());
                    let hit = layout.hit_position(caret.x, caret.y + caret.height * 0.5);
                    assert!(
                        boundaries.contains(&hit.byte_offset),
                        "{content:?} spacing={spacing} hit={hit:?}"
                    );
                }
                for span in layout.selection(0..content.len()) {
                    assert!(span.x.is_finite() && span.width.is_finite() && span.width >= 0.);
                }
            }
        }
    }

    #[test]
    fn cpu_raster_uses_pixel_tracking_for_each_shaped_glyph() {
        let mut raster = CpuTextRaster::default();
        let normal = raster.rasterize("MMMM", 18., 200., 80., &font(0.));
        let spaced = raster.rasterize("MMMM", 18., 200., 80., &font(3.));
        assert_eq!(normal.len(), 4);
        assert_eq!(spaced.len(), normal.len());
        for (index, (a, b)) in normal.iter().zip(spaced.iter()).enumerate() {
            assert_eq!(b.0 - a.0, index as i32 * 3);
            assert_eq!(b.1, a.1);
        }
    }

    #[test]
    fn extreme_tracking_remains_finite() {
        let mut fonts = FontSystem::new();
        for spacing in [-f32::MAX, f32::MAX] {
            let layout = ShapedText::with_font(&mut fonts, "MMMM", 18., None, &font(spacing));
            assert!(
                layout.size().0.is_finite(),
                "spacing={spacing} size={:?}",
                layout.size()
            );
            assert!(TextLayout::caret(&layout, 4).x.is_finite());
        }
    }
}

/// Display-only shaping. Truncation keeps an original UTF-8 prefix, then shapes
/// the ellipsis using the preceding run; semantic text remains the full source.
pub fn rich_buffer(
    fonts: &mut FontSystem,
    rich: &zgx::rich_text::RichText,
    width: Option<f32>,
    height: Option<f32>,
) -> Buffer {
    rich_buffer_with_ellipsis(fonts, rich, width, height).0
}
fn rich_buffer_with_ellipsis(
    fonts: &mut FontSystem,
    rich: &zgx::rich_text::RichText,
    width: Option<f32>,
    height: Option<f32>,
) -> (Buffer, bool, Option<usize>) {
    let Some(limit) = clamp(rich) else {
        return (
            rich_buffer_raw(fonts, rich, width, height, false),
            false,
            None,
        );
    };
    let original = rich_buffer_raw(fonts, rich, width, None, false);
    let rows = Rows::of(original.layout_runs(), &original.lines, limit);
    match truncated(fonts, rich, width, limit, &rows) {
        Some((buffer, start)) => (
            buffer,
            rich.options().overflow == zgx::text_layout::TextOverflow::Ellipsis,
            start,
        ),
        None => (original, false, None),
    }
}
/// The lines a clamped or ellipsized text keeps at most (`rich_buffer`),
/// or None for one that is neither.
pub(crate) fn clamp(rich: &zgx::rich_text::RichText) -> Option<usize> {
    use zgx::text_layout::TextOverflow;
    let options = rich.options();
    options
        .line_clamp
        .map(|n| n.get() as usize)
        .or((options.overflow == TextOverflow::Ellipsis).then_some(1))
}
/// What truncating a text needs of its layout uncut (`truncated`): each
/// row's line, byte range and width, where each line starts, and the
/// glyphs of the last row kept.
pub(crate) struct Rows {
    rows: Vec<(usize, usize, usize, f32)>,
    starts: Vec<usize>,
    kept: Vec<(usize, f32, f32, bool)>,
    /// The last row kept has its glyphs all running against its paragraph:
    /// left to right in a right-to-left box.
    against: bool,
}
impl Rows {
    /// From `runs`, the layout of `lines`, keeping at most `limit` rows.
    pub(crate) fn of<'a>(
        runs: impl Iterator<Item = cosmic_text::LayoutRun<'a>>,
        lines: &[cosmic_text::BufferLine],
        limit: usize,
    ) -> Self {
        let (mut rows, mut kept, mut against) = (Vec::new(), Vec::new(), false);
        for run in runs {
            if rows.len() < limit {
                against = !run.glyphs.is_empty()
                    && run.glyphs.iter().all(|g| g.level.is_rtl() != run.rtl);
            }
            rows.push((
                run.line_i,
                run.glyphs.iter().map(|g| g.start).min().unwrap_or(0),
                run.glyphs.iter().map(|g| g.end).max().unwrap_or(0),
                run.line_w,
            ));
            if rows.len() <= limit {
                kept = run
                    .glyphs
                    .iter()
                    .map(|g| (g.end, g.x, g.w, g.level.is_ltr()))
                    .collect();
            }
        }
        let mut start = 0;
        let starts = lines
            .iter()
            .map(|line| {
                let at = start;
                start += line.text().len() + line.ending().as_str().len();
                at
            })
            .collect();
        Self {
            rows,
            starts,
            kept,
            against,
        }
    }
}
/// `rich` cut to `limit` lines at `width` with an ellipsis, from its
/// layout uncut there (`rows`); None where it fits uncut.
///
/// A single line too long for its box is set from its start whatever its
/// alignment, as CSS sets a line whose content overflows, and is then cut
/// at its end: a centred or right-aligned label cut by an ellipsis starts
/// where a left-aligned one does.
///
/// The last row kept, where it runs against a box that runs right to left
/// (English there), has its end at the box's start edge: it keeps its end
/// and is cut at its start, as Chrome does, on a line of its own. Where
/// that line starts in `rich`'s text is given with it (None: where its
/// lines say).
pub(crate) fn truncated(
    fonts: &mut FontSystem,
    rich: &zgx::rich_text::RichText,
    width: Option<f32>,
    limit: usize,
    rows: &Rows,
) -> Option<(Buffer, Option<usize>)> {
    use zgx::text_layout::TextOverflow;
    // Its one line goes on past its width: wider than it uncut, or wrapped
    // onto a row of the same line (a new line's row is cut below it, not
    // across it).
    let overflows = limit == 1
        && rows.rows.first().is_some_and(|row| {
            width.is_some_and(|w| row.3 > w + 0.001)
                || rows.rows.get(1).is_some_and(|next| next.0 == row.0)
        });
    let cut_off = rows.rows.len() > limit
        || width.is_some_and(|w| rows.rows.iter().take(limit).any(|r| r.3 > w));
    let (mut buffer, start) = match width {
        Some(width)
            if cut_off
                && rows.against
                && rich.rtl()
                && rich.options().overflow == TextOverflow::Ellipsis =>
        {
            let (buffer, start) = cut_start(fonts, rich, width, limit, rows);
            (buffer, Some(start))
        }
        _ => (cut(fonts, rich, width, limit, rows)?, None),
    };
    if overflows
        && let [line] = &mut buffer.lines[..]
        && line.align().is_some()
    {
        line.set_align(None);
        buffer.shape_until_scroll(fonts, false);
    }
    Some((buffer, start))
}
/// `rich` cut to `limit` rows, its last kept from as late a grapheme as
/// lets it and an ellipsis after it fit on one row of `width`, on a line
/// of its own (`truncated`, for a row running against its paragraph), and
/// where in `rich`'s text that line starts.
#[cold]
fn cut_start(
    fonts: &mut FontSystem,
    rich: &zgx::rich_text::RichText,
    width: f32,
    limit: usize,
    rows: &Rows,
) -> (Buffer, usize) {
    let text = rich.text();
    let row = rows.rows[limit.min(rows.rows.len()) - 1];
    let offset = rows.starts.get(row.0).copied().unwrap_or(0);
    // One line keeps up to its end, a clamp up to its row's.
    let end = match limit {
        1 => (rows.rows.iter())
            .filter(|r| r.0 == row.0)
            .map(|r| offset + r.2)
            .max()
            .unwrap_or(offset),
        _ => offset + row.2,
    }
    .min(text.len());
    let start = (offset + row.1).min(end);
    // The rows before it as they were; a break before it where it doesn't
    // start a line.
    let before = match start > offset {
        true => format!("{}\n", &text[..start]),
        false => text[..offset].to_owned(),
    };
    let make = |fonts: &mut FontSystem, from: usize| {
        // Where a kept byte lands: after the rows before it.
        let shift = |at: usize| before.len() + at - from;
        let mut content = before.clone();
        content.push_str(&text[from..end]);
        let mut runs: Vec<_> = (rich.runs().iter())
            .filter(|r| r.range.start < end && (r.range.start < start || r.range.end > from))
            .cloned()
            .flat_map(|r| {
                // A run across the cut: its part before, its part kept.
                let head = (r.range.start < start).then(|| {
                    let mut head = r.clone();
                    head.range = r.range.start..r.range.end.min(start);
                    head
                });
                let tail = (r.range.start.max(from) < r.range.end.min(end)).then(|| {
                    let mut tail = r.clone();
                    tail.range = shift(r.range.start.max(from))..shift(r.range.end.min(end));
                    tail
                });
                head.into_iter().chain(tail)
            })
            .collect();
        // The break joins the run before it.
        if start > offset
            && let Some(run) = runs.iter_mut().find(|r| r.range.end == start)
        {
            run.range.end += 1;
        }
        let mut run = (runs.last())
            .or(rich.runs().last())
            .cloned()
            .unwrap_or_default();
        let at = content.len();
        content.push('…');
        run.range = at..content.len();
        run.background = None;
        run.underline = None;
        run.strikethrough = None;
        if run.font.features.is_inline_box() {
            run.font.features = run.font.features.without_inline_box();
            run.padding = [0.; 2];
        }
        runs.push(run);
        let cut = rich.remade(content, runs).unwrap();
        rich_buffer_raw(fonts, &cut, Some(width), None, true)
    };
    // The last line fits on one row: the rows before it are as they were.
    let fits = |probe: &Buffer| {
        probe.layout_runs().count() <= limit
            && (probe.layout_runs().last()).is_some_and(|r| r.line_w <= width + 0.001)
    };
    // The first boundary whose rest fits: a later one keeps less.
    let boundaries: Vec<usize> = (text[start..end].grapheme_indices(true))
        .map(|(i, _)| start + i)
        .chain(std::iter::once(end))
        .collect();
    let (mut low, mut high) = (0, boundaries.len() - 1);
    while low < high {
        let mid = low + (high - low) / 2;
        if fits(&make(fonts, boundaries[mid])) {
            high = mid;
        } else {
            low = mid + 1;
        }
    }
    let from = boundaries[low];
    (make(fonts, from), from)
}
/// `truncated`'s cut, aligned as `rich` says.
fn cut(
    fonts: &mut FontSystem,
    rich: &zgx::rich_text::RichText,
    width: Option<f32>,
    limit: usize,
    rows: &Rows,
) -> Option<Buffer> {
    use zgx::text_layout::TextOverflow;
    let options = rich.options();
    let (starts, kept, rows) = (&rows.starts, &rows.kept, &rows.rows);
    let overflow =
        rows.len() > limit || width.is_some_and(|w| rows.iter().take(limit).any(|r| r.3 > w));
    if !overflow {
        return None;
    }
    let row = rows
        .get(limit.saturating_sub(1))
        .or(rows.last())
        .copied()
        .unwrap_or((0, 0, 0, 0.));
    let offset = starts.get(row.0).copied().unwrap_or(0);
    let start = (offset + row.1).min(rich.text().len());
    let text_len = rich.text().len();
    // One line's ellipsis may cut inside the word that overflows, as CSS's
    // text-overflow does: up to where the next row (the rest of its line)
    // ends. A clip, and a clamp of several lines, cut the text of their own
    // last row, as -webkit-line-clamp does, and take none of the next.
    let raw_end = match rows.get(limit) {
        Some(next) if limit == 1 && next.0 == row.0 && options.overflow != TextOverflow::Clip => {
            (offset + next.2).min(text_len)
        }
        _ => (offset + row.2).min(text_len),
    };
    // Every grapheme boundary up to the cut, in order: the cut is the last.
    let scan = || {
        rich.text()
            .grapheme_indices(true)
            .map(|(i, _)| i)
            .chain(std::iter::once(text_len))
            .take_while(move |i| *i <= raw_end)
    };
    let make = |fonts: &mut FontSystem, cut: usize, ellipsis: bool| {
        let mut content = rich.text()[..cut].to_owned();
        let mut runs: Vec<_> = rich
            .runs()
            .iter()
            .take_while(|r| r.range.start < cut)
            .cloned()
            .map(|mut r| {
                r.range.end = r.range.end.min(cut);
                r
            })
            .collect();
        if ellipsis {
            let mut run = runs
                .last()
                .or(rich.runs().first())
                .cloned()
                .unwrap_or_default();
            content.push('…');
            run.range = cut..content.len();
            run.background = None;
            run.underline = None;
            run.strikethrough = None;
            // Taken from a box's run: it is text.
            if run.font.features.is_inline_box() {
                run.font.features = run.font.features.without_inline_box();
                run.padding = [0.; 2];
            }
            runs.push(run);
        }
        if content.is_empty()
            && let Some(run) = rich.runs().first()
        {
            let mut buffer = Buffer::new_empty(Metrics::new(
                run.font_size,
                line_pitch(fonts, &run.font, run.font_size),
            ));
            buffer.set_size(wrap_width(width), None);
            set_buffer_text(fonts, &mut buffer, "", &run.font, run.font_size);
            buffer.shape_until_scroll(fonts, false);
            return buffer;
        }
        let truncated = rich.remade(content, runs).unwrap();
        rich_buffer_raw(fonts, &truncated, width, None, ellipsis)
    };
    if options.overflow == TextOverflow::Clip {
        return Some(make(fonts, scan().last().unwrap_or(0), false));
    }
    // The row's boundaries and the cut, in one pass over the text: those
    // from where the row starts, the cut last; just the cut when it falls
    // before the row (none of the row kept).
    let mut boundaries: Vec<_> = scan().filter(|i| *i >= start).collect();
    let end = match boundaries.last() {
        Some(&end) => end,
        None => {
            let end = scan().last().unwrap_or(0);
            boundaries.push(end);
            end
        }
    };
    let fits = |probe: &Buffer| {
        probe.layout_runs().count() <= limit
            && width.is_none_or(|w| probe.layout_runs().all(|r| r.line_w <= w + 0.001))
    };
    // The cut is the last boundary whose prefix and an ellipsis fit (the
    // first that doesn't, less one). Searched from where the original's
    // own glyphs put it, each probe shaping the text again: two, near
    // always, where halving the row from the start took six or more for a
    // long preview. Found where fitting only stops once, as a longer
    // prefix does; past it, every boundary fits no more.
    #[cfg(test)]
    let halving = HALVING.with(std::cell::Cell::get);
    #[cfg(not(test))]
    let halving = false;
    let guess = (|| {
        if halving {
            return None;
        }
        if kept.is_empty() || !kept.iter().all(|g| g.3) {
            return None;
        }
        let left = kept.iter().map(|g| g.1).fold(f32::INFINITY, f32::min);
        let room = width? - ellipsis_width(fonts, rich, end);
        // Each boundary's prefix reaches as far right as the glyphs ending
        // at or before it: in order of their ends, one pass.
        let mut reach: Vec<(usize, f32)> = kept.iter().map(|g| (g.0, g.1 + g.2 - left)).collect();
        reach.sort_unstable_by_key(|&(end, _)| end);
        let (mut at, mut right) = (0, 0_f32);
        Some(
            boundaries
                .iter()
                .take_while(|&&cut| {
                    let cut = cut - offset;
                    while let Some(&(end, reach)) = reach.get(at)
                        && end <= cut
                    {
                        right = right.max(reach);
                        at += 1;
                    }
                    right <= room
                })
                .count()
                .saturating_sub(1),
        )
    })();
    let Some(guess) = guess else {
        let mut low = 0;
        let mut high = boundaries.len();
        while low < high {
            let mid = low + (high - low) / 2;
            if fits(&make(fonts, boundaries[mid], true)) {
                low = mid + 1;
            } else {
                high = mid;
            }
        }
        return Some(make(fonts, boundaries[low.saturating_sub(1)], true));
    };
    // The last boundary known to fit (with its buffer) and the first known
    // not to, galloping out from the guess, then halving between them.
    let mut fit: Option<(usize, Buffer)> = None;
    let mut unfit = boundaries.len();
    let probe = |fonts: &mut FontSystem, at: usize, fit: &mut Option<(usize, Buffer)>| {
        let buffer = make(fonts, boundaries[at], true);
        let fitted = fits(&buffer);
        if fitted {
            *fit = Some((at, buffer));
        }
        fitted
    };
    if probe(fonts, guess, &mut fit) {
        let mut step = 1;
        while guess + step < unfit {
            if probe(fonts, guess + step, &mut fit) {
                step *= 2;
            } else {
                unfit = guess + step;
                break;
            }
        }
    } else {
        unfit = guess;
        let mut step = 1;
        while unfit > 0 {
            let at = unfit.saturating_sub(step);
            if probe(fonts, at, &mut fit) {
                break;
            }
            unfit = at;
            step *= 2;
        }
    }
    while let Some(low) = fit.as_ref().map(|(at, _)| *at)
        && unfit - low > 1
    {
        let mid = low + (unfit - low) / 2;
        if !probe(fonts, mid, &mut fit) {
            unfit = mid;
        }
    }
    Some(match fit {
        Some((_, buffer)) => buffer,
        // None fits: the first, as halving from the start ends.
        None => make(fonts, boundaries[0], true),
    })
}
#[cfg(test)]
thread_local! {
    /// Truncation searched by halving the row from its start alone, as it
    /// was before the guess (`rich_buffer`): what the guess must match.
    static HALVING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
thread_local! {
    /// Ellipses' widths by the font and size they are shaped in
    /// (`ellipsis_width`): one a run's style, the same for every text.
    static ELLIPSES: std::cell::RefCell<rustc_hash::FxHashMap<(zgx::text_layout::FontStyle, u32), f32>> =
        Default::default();
}
/// The width of the ellipsis truncation appends to `rich` cut at `cut`, in
/// the run there, as `rich_buffer` shapes it. Kept by the run's font and
/// size: where fonts installed since change it, the search it starts
/// (`rich_buffer`) only takes another probe.
fn ellipsis_width(fonts: &mut FontSystem, rich: &zgx::rich_text::RichText, cut: usize) -> f32 {
    let Some(mut run) = rich
        .runs()
        .iter()
        .take_while(|r| r.range.start < cut)
        .last()
        .or(rich.runs().first())
        .cloned()
    else {
        return 0.;
    };
    let key = (run.font.clone(), run.font_size.to_bits());
    if let Some(width) = ELLIPSES.with(|known| known.borrow().get(&key).copied()) {
        return width;
    }
    run.range = 0.."…".len();
    let ellipsis = zgx::rich_text::RichText::new("…", vec![run]).unwrap();
    let width = rich_buffer_raw(fonts, &ellipsis, None, None, false)
        .layout_runs()
        .map(|r| r.line_w)
        .fold(0., f32::max);
    ELLIPSES.with(|known| {
        let mut known = known.borrow_mut();
        // Bounded: styles past it start the table again.
        if known.len() >= 256 {
            known.clear();
        }
        known.insert(key, width);
    });
    width
}
/// Shape plain display text through the same overflow implementation as spans.
pub fn display_buffer(
    fonts: &mut FontSystem,
    text: &str,
    font: &zgx::text_layout::FontStyle,
    size: f32,
    width: Option<f32>,
    height: Option<f32>,
    options: zgx::text_layout::TextOptions,
) -> Buffer {
    let runs = if text.is_empty() {
        Vec::new()
    } else {
        vec![zgx::rich_text::TextRun {
            range: 0..text.len(),
            font: font.clone(),
            font_size: size,
            ..Default::default()
        }]
    };
    let rich = zgx::rich_text::RichText::new(text, runs)
        .unwrap()
        .with_options(options);
    rich_buffer(fonts, &rich, width, height)
}
/// Shared native mixed-run shaping used for measurement and rasterization.
fn rich_buffer_raw(
    fonts: &mut FontSystem,
    rich: &zgx::rich_text::RichText,
    width: Option<f32>,
    height: Option<f32>,
    ellipsis: bool,
) -> Buffer {
    let mut buffer = rich_buffer_unshaped(fonts, rich, ellipsis, Vec::new());
    buffer.set_size(wrap_width(width), height);
    buffer.shape_until_scroll(fonts, false);
    buffer
}

/// `rich`'s lines and span attributes, not yet shaped or laid out.
/// Plain text's lines as `ShapedText::with_font` builds them, not yet shaped.
/// `recycled`: lines whose allocations (text, shapes, layout) the buffer's
/// lines reuse, as a buffer reuses its own when its text is set again.
pub(crate) fn plain_buffer_unshaped(
    fonts: &mut FontSystem,
    text: &str,
    font_size: f32,
    font: &zgx::text_layout::FontStyle,
    recycled: Vec<cosmic_text::BufferLine>,
) -> Buffer {
    let size = font_size.max(1.);
    let line_height = line_pitch(fonts, font, size);
    let mut buffer = Buffer::new_empty(Metrics::new(size, line_height));
    buffer.lines = recycled;
    set_buffer_text(fonts, &mut buffer, text, font, size);
    buffer
}
pub(crate) fn rich_buffer_unshaped(
    fonts: &mut FontSystem,
    rich: &zgx::rich_text::RichText,
    ellipsis: bool,
    recycled: Vec<cosmic_text::BufferLine>,
) -> Buffer {
    if rich.has_box_spans() {
        return rich_buffer_boxed(fonts, rich, ellipsis, recycled);
    }
    rich_buffer_built::<false>(fonts, rich, ellipsis, recycled)
}
/// `rich_buffer_unshaped` for text holding a span that is a box of its own
/// (`RichText::has_box_spans`): out of line, as few texts do.
#[cold]
#[inline(never)]
fn rich_buffer_boxed(
    fonts: &mut FontSystem,
    rich: &zgx::rich_text::RichText,
    ellipsis: bool,
    recycled: Vec<cosmic_text::BufferLine>,
) -> Buffer {
    rich_buffer_built::<true>(fonts, rich, ellipsis, recycled)
}
/// `rich_buffer_unshaped`, its spans that are boxes of their own read only
/// where `BOX_SPANS` says it holds one: other text builds as it did.
#[inline(always)]
fn rich_buffer_built<const BOX_SPANS: bool>(
    fonts: &mut FontSystem,
    rich: &zgx::rich_text::RichText,
    ellipsis: bool,
    recycled: Vec<cosmic_text::BufferLine>,
) -> Buffer {
    let base = rich.runs().first();
    let size = base.map_or(1., |run| run.font_size.max(1.));
    let line_height = base.map_or(1., |run| line_pitch(fonts, &run.font, size));
    let mut buffer = Buffer::new_empty(Metrics::new(size, line_height));
    buffer.lines = recycled;
    let default_font = zgx::text_layout::FontStyle::default();
    let default_attrs = attrs(base.map_or(&default_font, |run| &run.font), size);
    // The paragraph's white space, its first run's (as its lines wrap).
    let white_space = base.map_or(Default::default(), |run| run.font.features.white_space());
    let spaced = match white_space {
        zgx::text_layout::WhiteSpace::Preserve => None,
        white_space => collapsible(rich.text(), white_space),
    };
    let text = spaced.as_deref().unwrap_or(rich.text());
    let mut spans = Vec::new();
    // Shape only what changes shapes. cosmic-text's shaping cache keys on
    // every attribute of every span in a word, so colours (a streaming
    // fade-in animates them) or run boundaries between runs that differ only
    // in paint would reshape text each frame. Adjacent runs with the same
    // font and size share one span; glyphs find their run by byte offset
    // (`run_at`). The ellipsis run stays apart, marked by `usize::MAX`.
    let runs = rich.runs();
    let ellipsis_run = ellipsis.then(|| runs.len().saturating_sub(1));
    // Its inline boxes, found at the first: a box's run is a padded one,
    // which most text has none of.
    let mut boxes = None;
    // A run with room before it only (an atom's lead, `TextRun::padding`).
    let mut leads = false;
    let mut index = 0;
    while index < runs.len() {
        let run = &runs[index];
        let mut end = index + 1;
        while end < runs.len()
            && Some(end) != ellipsis_run
            && Some(index) != ellipsis_run
            && runs[end].font == run.font
            && runs[end].font_size == run.font_size
            && runs[end].range.start == runs[end - 1].range.end
            // A padded run's room goes around it alone (an inline box is one).
            && run.across_padding() == (0., 0.)
            && runs[end].across_padding() == (0., 0.)
        {
            end += 1;
        }
        let mut attributes = attrs(&run.font, run.font_size.max(1.));
        let (before, after) = run.across_padding();
        if before > 0. || after > 0. {
            let size = run.font_size.max(1.);
            // Negative down: asymmetric edge padding (`TextRun::padding`):
            // lead-only uses negative padding, trailing or both use edges.
            if run.padding[1] < 0. {
                if before > 0. {
                    leads = true;
                }
                if after > 0. {
                    attributes = attributes.padding_edges(before / size, after / size);
                } else {
                    attributes = attributes.padding(-before / size);
                }
            } else {
                attributes = attributes.padding(before / size);
            }
            if run.font.features.is_inline_box() {
                let boxes = boxes.get_or_insert_with(|| rich.inline_boxes());
                attributes = attributes.inline_box(box_at(boxes, run.range.start));
            }
        }
        let mut line_height = line_pitch(fonts, &run.font, run.font_size.max(1.));
        // A span that is a box of its own: its padding is its box's, around
        // its line height (CSS's inline-flex).
        if BOX_SPANS && run.font.features.is_box_span() {
            line_height += 2. * run.padding[1];
        }
        let attributes = attributes
            .metrics(Metrics::new(run.font_size.max(1.), line_height))
            .metadata(if Some(index) == ellipsis_run {
                usize::MAX
            } else {
                index
            });
        spans.extend(fallback_spans(
            fonts,
            &text[run.range.start..runs[end - 1].range.end],
            &run.font,
            attributes,
        ));
        index = end;
    }
    buffer.set_rich_text(
        spans,
        &default_attrs,
        Shaping::Advanced,
        alignment(base.map_or(&default_font, |run| &run.font)),
    );
    buffer.set_wrap(wrap(base.map_or(&default_font, |run| &run.font)));
    if boxes.is_some() {
        buffer.find_inline_boxes();
    }
    // An atom's lead (its icon): its line may break before it.
    if leads {
        buffer.find_leads();
    }
    // Its lines take CSS's line box.
    if BOX_SPANS {
        buffer.set_css_line_boxes();
    }
    buffer
}

/// The box at byte `at` of `boxes` (`RichText::inline_boxes`, in order),
/// as cosmic-text takes one.
fn box_at(boxes: &[zgx::rich_text::InlineBox], at: usize) -> cosmic_text::InlineBox {
    use zgx::rich_text::InlineAlign as A;
    let b = boxes.binary_search_by_key(&at, |b| b.at).map_or_else(
        |_| zgx::rich_text::InlineBox {
            baseline: 0.,
            ..zgx::rich_text::InlineBox::new(at)
        },
        |i| boxes[i],
    );
    cosmic_text::InlineBox {
        width: b.width,
        height: b.height,
        baseline: b.baseline,
        align: match b.align {
            A::Middle => cosmic_text::InlineAlign::Middle,
            A::TextTop => cosmic_text::InlineAlign::TextTop,
            A::TextBottom => cosmic_text::InlineAlign::TextBottom,
            A::Top => cosmic_text::InlineAlign::Top,
            A::Bottom => cosmic_text::InlineAlign::Bottom,
            A::Raise(by) => cosmic_text::InlineAlign::Raise(by),
            _ => cosmic_text::InlineAlign::Baseline,
        },
    }
}

#[cfg(test)]
mod rich_tests {
    use super::*;
    use zgx::{
        rich_text::{RichText, TextRun},
        scene::Color,
        text_layout::FontStyle,
    };
    // Use the licensed repository font, with two separately registered family
    // aliases, so selection and feature tests never depend on host font installs.
    fn bundled_test_fonts() -> FontSystem {
        let mut db = cosmic_text::fontdb::Database::new();
        db.load_font_data(include_bytes!("../../zgx-desktop/assets/DejaVuSans.ttf").to_vec());
        let face = db.faces().next().expect("bundled font").clone();
        for family in ["zgx test first", "zgx test second"] {
            let mut alias = face.clone();
            alias.families = vec![(family.into(), face.families[0].1)];
            db.push_face_info(alias);
        }
        FontSystem::new_with_locale_and_db("en-US".into(), db)
    }
    /// A family without the weight asked for draws in its own nearest
    /// face, as CSS's font matching does: Medium text in a family with
    /// Regular alone stays in that family rather than taking another's
    /// Medium (a custom interface font in an app whose labels are Medium).
    #[test]
    fn a_family_without_the_weight_asked_for_draws_in_its_nearest() {
        // DejaVu Sans's Book alone, under a name no fallback list holds,
        // and a Medium under the name this platform's fallback list puts
        // first (where a run without its family's weight went).
        let first_fallback = if cfg!(target_os = "macos") {
            ".SF NS"
        } else if cfg!(windows) {
            "Segoe UI"
        } else {
            "Noto Sans"
        };
        let mut db = cosmic_text::fontdb::Database::new();
        let mut renamed = |bytes: &[u8], family: &str| {
            let mut one = cosmic_text::fontdb::Database::new();
            one.load_font_data(bytes.to_vec());
            let mut face = one.faces().next().expect("bundled font").clone();
            face.families = vec![(family.into(), face.families[0].1)];
            db.push_face_info(face);
        };
        renamed(
            include_bytes!("../../zgx-desktop/assets/DejaVuSans.ttf"),
            "zgx test regular",
        );
        renamed(
            include_bytes!("../../zgx-gpu/tests/fonts/Geist-500-subset.ttf"),
            first_fallback,
        );
        let mut fonts = FontSystem::new_with_locale_and_db("en-US".into(), db);
        let width = |fonts: &mut FontSystem, family: &str, weight: u16| {
            let font = FontStyle {
                family: zgx::text_layout::FontFamily::Named(family.into()),
                weight,
                ..Default::default()
            };
            ShapedText::with_font(fonts, "The quick brown fox", 20., None, &font)
                .size()
                .0
        };
        let regular = width(&mut fonts, "zgx test regular", 400);
        let medium = width(&mut fonts, "zgx test regular", 500);
        let geist = width(&mut fonts, first_fallback, 500);
        assert!(
            (regular - geist).abs() > 1.,
            "the two families differ: {regular} {geist}"
        );
        assert_eq!(medium, regular, "its own Book, not Geist's Medium");
    }
    /// A feed whose messages go through more scripts and feature sets than
    /// six (DejaVu Sans's Latin, Greek, Cyrillic, Armenian, Georgian, Hebrew
    /// and Arabic, each plain and with tabular figures) makes each shape
    /// plan once: with six kept, each message's words wanted the plans the
    /// last ones had pushed out, and every word made one again.
    #[test]
    fn a_feed_in_many_scripts_makes_each_shape_plan_once() {
        let mut fonts = bundled_test_fonts();
        let words = [
            "hello",
            "καλημέρα",
            "привет",
            "բարեւ",
            "გამარჯობა",
            "שלום",
            "مرحبا",
        ];
        let plain = FontStyle {
            family: zgx::text_layout::FontFamily::Named("DejaVu Sans".into()),
            ..Default::default()
        };
        let figures = FontStyle {
            features: zgx::text_layout::FontFeatures::new([(*b"tnum", 1)]),
            ..plain.clone()
        };
        let before = fonts.shape_plans_made();
        let mut first = 0;
        for message in 0..50 {
            for font in [&plain, &figures] {
                for word in words {
                    // A word of its own each message (its figures take its
                    // script), so none is one shaped before.
                    let text = format!("{word}{message}");
                    let _ = ShapedText::with_font(&mut fonts, text, 16., None, font);
                }
            }
            if message == 0 {
                first = fonts.shape_plans_made() - before;
            }
        }
        // A plan for each script and feature set (and the figures' own
        // left-to-right runs in Hebrew and Arabic), made by the first message.
        assert!(first >= 2 * words.len(), "{first}");
        assert_eq!(fonts.shape_plans_made() - before, first, "none made again");
    }
    #[test]
    fn one_line_ellipsis_cuts_inside_the_word_that_overflows() {
        use zgx::text_layout::{TextOptions, TextOverflow};
        let mut fonts = FontSystem::new();
        let text = "aa bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
        let rich = RichText::new(
            text,
            vec![TextRun {
                range: 0..text.len(),
                font_size: 14.,
                ..Default::default()
            }],
        )
        .unwrap()
        .with_options(TextOptions {
            overflow: TextOverflow::Ellipsis,
            line_clamp: std::num::NonZeroU32::new(1),
        });
        let buffer = rich_buffer(&mut fonts, &rich, Some(120.), None);
        let shown: String = buffer
            .lines
            .iter()
            .map(|line| line.text().to_owned())
            .collect();
        assert!(
            shown.ends_with("b…"),
            "cut inside the long word, not after `aa`: {shown:?}"
        );
    }
    #[test]
    fn a_line_cut_by_its_ellipsis_starts_at_its_start_whatever_its_alignment() {
        use zgx::text_layout::{FontStyle, TextAlign, TextLayout, TextOptions, TextOverflow};
        let mut fonts = FontSystem::new();
        let set = |fonts: &mut FontSystem, text: &str, align: TextAlign| {
            let rich = RichText::new(
                text,
                vec![TextRun {
                    range: 0..text.len(),
                    font_size: 14.,
                    font: FontStyle {
                        align,
                        ..Default::default()
                    },
                    ..Default::default()
                }],
            )
            .unwrap()
            .with_options(TextOptions {
                overflow: TextOverflow::Ellipsis,
                line_clamp: std::num::NonZeroU32::new(1),
            });
            let layout = ShapedText::with_runs(fonts, &rich, Some(120.));
            (TextLayout::caret(&layout, 0).x, layout.has_ellipsis)
        };
        let long = "Retained views lay out once and repaint only what changed";
        let (left, cut) = set(&mut fonts, long, TextAlign::Left);
        assert!(cut);
        // CSS sets a line whose content overflows from its start, then cuts
        // it at its end: the cut line doesn't move with its alignment.
        for align in [TextAlign::Center, TextAlign::Right] {
            let (x, cut) = set(&mut fonts, long, align);
            assert!(cut);
            assert!((x - left).abs() < 0.01, "{align:?}: {x} against {left}");
        }
        // A line that fits keeps its alignment.
        let (short, cut) = set(&mut fonts, "Short", TextAlign::Center);
        assert!(!cut);
        assert!(short > left + 20., "{short}");
    }
    #[test]
    fn english_cut_by_an_ellipsis_in_a_right_to_left_box_keeps_its_end() {
        use zgx::text_layout::{TextOptions, TextOverflow};
        let mut fonts = FontSystem::new();
        let text = "Retained views lay out once and repaint only what changed";
        let set = |fonts: &mut FontSystem, rtl: bool| {
            let rich = RichText::new(
                text,
                vec![TextRun {
                    range: 0..text.len(),
                    font_size: 14.,
                    ..Default::default()
                }],
            )
            .unwrap()
            .with_options(TextOptions {
                overflow: TextOverflow::Ellipsis,
                line_clamp: std::num::NonZeroU32::new(1),
            })
            .with_rtl(rtl);
            ShapedText::with_runs(fonts, &rich, Some(120.))
        };
        let shown = |layout: &ShapedText| layout.buffer.lines[0].text().to_owned();
        // Left to right, its start is kept, as before.
        let ltr = set(&mut fonts, false);
        assert!(shown(&ltr).starts_with("Retained"), "{:?}", shown(&ltr));
        // In a right-to-left box its start edge is its right, where English
        // ends: Chrome keeps its end, the ellipsis at the left.
        let rtl = set(&mut fonts, true);
        assert!(rtl.has_ellipsis);
        let kept = shown(&rtl);
        let kept = kept
            .strip_suffix('…')
            .expect("an ellipsis after what it keeps");
        assert!(
            text.ends_with(kept) && kept.len() < text.len() && kept.len() > 5,
            "{kept:?}"
        );
        let from = text.len() - kept.len();
        // Its rows fit, set from the right; the ellipsis is the left glyph.
        let run = rtl.buffer.layout_runs().next().unwrap();
        assert!(run.line_w <= 120.001, "{}", run.line_w);
        let left = run
            .glyphs
            .iter()
            .min_by(|a, b| a.x.total_cmp(&b.x))
            .unwrap();
        assert_eq!(left.metadata, usize::MAX, "the ellipsis at the left");
        // Carets, hits and selections speak of the source text it keeps.
        let caret = |at: usize| {
            rtl.caret(TextCursor {
                byte_index: at,
                affinity: Affinity::After,
            })
        };
        let end = caret(text.len()).expect("a caret at the text's end");
        assert!(end.x > 110., "the end at the right: {}", end.x);
        // Its first word's caret is just right of the ellipsis (a space
        // before it, at the paragraph's level, sits at the right).
        let word = text.len() - kept.trim_start().len();
        let first = caret(word).expect("a caret where its first word starts");
        assert!(
            first.x > left.x + left.w - 0.5 && first.x < 60.,
            "{}",
            first.x
        );
        let mid = rtl.hit_test(90., 5.).expect("a hit on its text");
        assert!(
            (from..=text.len()).contains(&mid.byte_index),
            "{} not in {from}..",
            mid.byte_index
        );
        let selected = rtl.selection(from..text.len());
        assert!(!selected.is_empty());
        for rect in selected {
            assert!(
                rect.x >= left.x + left.w - 0.5 && rect.x + rect.width <= 120.5,
                "{rect:?}"
            );
        }
    }
    #[test]
    fn a_clamp_in_a_right_to_left_box_keeps_its_last_rows_end() {
        use zgx::text_layout::{TextOptions, TextOverflow};
        let mut fonts = FontSystem::new();
        let text = "Retained views lay out once and repaint only what changed, so an idle window does no work at all while it waits.";
        let rich = |options| {
            RichText::new(
                text,
                vec![TextRun {
                    range: 0..text.len(),
                    font_size: 14.,
                    ..Default::default()
                }],
            )
            .unwrap()
            .with_options(options)
            .with_rtl(true)
        };
        let rows = |layout: &ShapedText| -> Vec<String> {
            let mut out = Vec::new();
            for run in layout.buffer.layout_runs() {
                let offset = layout.line_offsets[run.line_i];
                let (a, b) = (run.glyphs.iter())
                    .filter(|g| g.metadata != usize::MAX)
                    .fold((usize::MAX, 0), |(a, b), g| (a.min(g.start), b.max(g.end)));
                out.push(text[offset + a..offset + b].trim().to_owned());
            }
            out
        };
        let mut cut_short = 0;
        for width in (130..=200).step_by(7).map(|w| w as f32) {
            let uncut =
                ShapedText::with_runs(&mut fonts, &rich(TextOptions::default()), Some(width));
            let clamped = ShapedText::with_runs(
                &mut fonts,
                &rich(TextOptions {
                    overflow: TextOverflow::Ellipsis,
                    line_clamp: std::num::NonZeroU32::new(3),
                }),
                Some(width),
            );
            let (whole, cut) = (rows(&uncut), rows(&clamped));
            assert!(clamped.has_ellipsis, "{width}");
            assert_eq!(cut.len(), 3, "{width}: {cut:?}");
            // The rows before the last are as they were.
            assert_eq!(cut[..2], whole[..2], "{width}");
            // The last keeps its row's end, cut at its start where the
            // ellipsis needs the room.
            assert!(
                whole[2].ends_with(&cut[2]),
                "{width}: {:?} against {:?}",
                cut[2],
                whole[2]
            );
            cut_short += usize::from(cut[2].len() < whole[2].len());
            let run = clamped.buffer.layout_runs().last().unwrap();
            assert!(run.line_w <= width + 0.001, "{width}: {}", run.line_w);
            let left = run
                .glyphs
                .iter()
                .min_by(|a, b| a.x.total_cmp(&b.x))
                .unwrap();
            assert_eq!(
                left.metadata,
                usize::MAX,
                "{width}: the ellipsis at the left"
            );
            // A hit on the last row speaks of the source text it keeps.
            let at = text.find(cut[2].as_str()).unwrap();
            let hit = clamped.hit_test(width - 10., run.line_top + 2.).unwrap();
            assert!(
                (at..=at + cut[2].len()).contains(&hit.byte_index),
                "{width}: {} not in {at}..",
                hit.byte_index
            );
        }
        assert!(cut_short > 0, "some width cuts the last row");
    }
    #[test]
    fn a_clamp_of_several_lines_ends_its_ellipsis_at_a_word() {
        use zgx::text_layout::{TextOptions, TextOverflow};
        let mut db = cosmic_text::fontdb::Database::new();
        db.load_font_data(
            include_bytes!("../../zgx-gpu/tests/fonts/Geist-500-subset.ttf").to_vec(),
        );
        let mut fonts = FontSystem::new_with_locale_and_db("en-US".into(), db);
        let text = "aa bb cc dd ee ff gg hh ii jj kk ll mm nn oo pp qq rr ss tt";
        let rich = RichText::new(
            text,
            vec![TextRun {
                range: 0..text.len(),
                font_size: 14.,
                ..Default::default()
            }],
        )
        .unwrap()
        .with_options(TextOptions {
            overflow: TextOverflow::Ellipsis,
            line_clamp: std::num::NonZeroU32::new(2),
        });
        // Whatever the width, the clamp ends at a word: no space is left before the ellipsis.
        for width in (40..=140).step_by(10) {
            let buffer = rich_buffer(&mut fonts, &rich, Some(width as f32), None);
            let shown: String = buffer
                .lines
                .iter()
                .map(|line| line.text().to_owned())
                .collect();
            assert!(shown.ends_with('\u{2026}'), "{width}: {shown:?}");
            assert!(!shown.contains(" \u{2026}"), "{width}: {shown:?}");
        }
    }

    #[test]
    fn display_line_clamp_shapes_ellipsis_and_excludes_hidden_link_geometry() {
        use zgx::text_layout::{TextOptions, TextOverflow};
        let mut fonts = FontSystem::new();
        let text = "alpha βeta 👩‍💻 words continue across several wrapped lines";
        let rich = RichText::new(
            text,
            vec![TextRun {
                range: 0..text.len(),
                font_size: 20.,
                ..Default::default()
            }],
        )
        .unwrap()
        .with_options(TextOptions {
            overflow: TextOverflow::Ellipsis,
            line_clamp: std::num::NonZeroU32::new(2),
        });
        let buffer = rich_buffer(&mut fonts, &rich, Some(130.), None);
        assert_eq!(buffer.layout_runs().count(), 2);
        assert!(
            buffer
                .layout_runs()
                .flat_map(|row| row.glyphs)
                .any(|g| g.metadata == usize::MAX),
            "ellipsis must have actual shaped glyphs"
        );
        assert!(buffer.lines.iter().any(|line| line.text().ends_with('…')));
        assert!(buffer.layout_runs().all(|row| row.line_w <= 130.001));
        let layout = ShapedText::with_runs(&mut fonts, &rich, Some(130.));
        assert_eq!(layout.text(), text, "accessible source remains complete");
        assert!(layout.selection(text.len() - 5..text.len()).is_empty());
        let clipped = rich.clone().with_options(TextOptions {
            overflow: TextOverflow::Clip,
            line_clamp: std::num::NonZeroU32::new(1),
        });
        let clipped = rich_buffer(&mut fonts, &clipped, Some(130.), None);
        assert_eq!(clipped.layout_runs().count(), 1);
        assert!(!clipped.lines.iter().any(|line| line.text().contains('…')));
        let restored = rich.with_options(Default::default());
        assert!(
            rich_buffer(&mut fonts, &restored, Some(130.), None)
                .layout_runs()
                .count()
                > 2
        );
    }
    /// A clamped text is cut where halving its last row from the start
    /// cut it: the same glyphs, in the same places, whatever its width,
    /// clamp, script or runs (emoji, combining marks, a cut inside a
    /// ligature, right-to-left text, sizes mixed in one row).
    #[test]
    fn a_clamped_text_is_cut_where_halving_the_row_cut_it() {
        use zgx::text_layout::{TextOptions, TextOverflow};
        type Glyphs = Vec<(usize, usize, u16, u32, u32, usize)>;
        fn glyphs(buffer: &Buffer) -> (Vec<String>, Vec<(usize, u32, Glyphs)>) {
            let lines = buffer.lines.iter().map(|l| l.text().to_owned()).collect();
            let rows = buffer
                .layout_runs()
                .map(|row| {
                    let glyphs = row
                        .glyphs
                        .iter()
                        .map(|g| {
                            (
                                g.start,
                                g.end,
                                g.glyph_id,
                                g.x.to_bits(),
                                g.w.to_bits(),
                                g.metadata,
                            )
                        })
                        .collect();
                    (row.line_i, row.line_w.to_bits(), glyphs)
                })
                .collect();
            (lines, rows)
        }
        let texts = [
            "alpha βeta 👩‍💻 words continue across several wrapped lines of text",
            "The office file affinity of fluffy waffles flies off the shelf ffi ffl",
            "e\u{301}cole cafe\u{301} na\u{ef}ve re\u{301}sume\u{301} a\u{308}\u{301}b combining marks over and over",
            "👍🏽 family 👨‍👩‍👧‍👦 flags 🇫🇷🇯🇵 keycaps 1️⃣ 2️⃣ and then more words",
            "שלום עולם and some mixed ascii text after the hebrew words",
            "a short one",
        ];
        for mut fonts in [bundled_test_fonts(), FontSystem::new()] {
            for text in texts {
                let split = text.char_indices().nth(text.chars().count() / 3).unwrap().0;
                let one = vec![TextRun {
                    range: 0..text.len(),
                    font_size: 16.,
                    ..Default::default()
                }];
                let mixed = vec![
                    TextRun {
                        range: 0..split,
                        font_size: 14.,
                        ..Default::default()
                    },
                    TextRun {
                        range: split..text.len(),
                        font_size: 22.,
                        ..Default::default()
                    },
                ];
                for runs in [one, mixed] {
                    for clamp in [1, 2, 3] {
                        let rich =
                            RichText::new(text, runs.clone())
                                .unwrap()
                                .with_options(TextOptions {
                                    overflow: TextOverflow::Ellipsis,
                                    line_clamp: std::num::NonZeroU32::new(clamp),
                                });
                        for width in (24..400).step_by(7) {
                            let width = Some(width as f32 + 0.37);
                            HALVING.with(|h| h.set(true));
                            let halved = glyphs(&rich_buffer(&mut fonts, &rich, width, None));
                            HALVING.with(|h| h.set(false));
                            let guessed = glyphs(&rich_buffer(&mut fonts, &rich, width, None));
                            assert_eq!(guessed, halved, "{text:?} clamped to {clamp} at {width:?}");
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn bundled_font_registration_and_alignment_use_real_native_geometry() {
        use zgx::text_layout::{FontFamily, TextAlign, TextLayout};
        assert!(FontData::new(Arc::<[u8]>::from(&b"invalid"[..])).is_err());
        let data = FontData::new(Arc::<[u8]>::from(
            &include_bytes!("../../zgx-desktop/assets/DejaVuSans.ttf")[..],
        ))
        .unwrap();
        assert!(data.families().iter().any(|name| name == "DejaVu Sans"));
        let mut fonts = FontSystem::new_with_locale_and_db(
            "en-US".into(),
            cosmic_text::fontdb::Database::new(),
        );
        data.install(&mut fonts);
        let mut font = FontStyle {
            family: FontFamily::from("DejaVu Sans"),
            align: TextAlign::Left,
            ..Default::default()
        };
        let left = ShapedText::with_font(&mut fonts, "abc", 20., Some(200.), &font);
        font.align = TextAlign::Center;
        let center = ShapedText::with_font(&mut fonts, "abc", 20., Some(200.), &font);
        font.align = TextAlign::Right;
        let right = ShapedText::with_font(&mut fonts, "abc", 20., Some(200.), &font);
        let x = |layout: &ShapedText| TextLayout::caret(layout, 0).x;
        assert_eq!(left.size(), center.size());
        assert_eq!(left.size(), right.size());
        assert!((x(&center) - (200. - left.size().0) * 0.5).abs() < 0.01);
        assert!((x(&right) - (200. - left.size().0)).abs() < 0.01);
        assert!(
            right
                .buffer
                .layout_runs()
                .flat_map(|r| r.glyphs)
                .all(|g| g.glyph_id != 0)
        );
    }
    #[test]
    fn explicit_fallback_order_selects_real_fonts_before_platform_fallback() {
        use zgx::text_layout::FontFamily;
        let mut fonts = bundled_test_fonts();
        let first = fonts
            .db()
            .query(&cosmic_text::fontdb::Query {
                families: &[Family::Name("zgx test first")],
                ..Default::default()
            })
            .expect("test font");
        let second = fonts
            .db()
            .query(&cosmic_text::fontdb::Query {
                families: &[Family::Name("zgx test second")],
                ..Default::default()
            })
            .expect("test font");
        assert_ne!(
            first, second,
            "fallback families must have distinct face IDs"
        );
        let mut style = FontStyle {
            family: FontFamily::from("zgx nonexistent family"),
            fallbacks: vec![
                FontFamily::from("zgx test first"),
                FontFamily::from("zgx test second"),
            ]
            .into(),
            ..Default::default()
        };
        let layout = ShapedText::with_font(&mut fonts, "office e\u{301}", 20., None, &style);
        let glyphs = layout
            .buffer
            .layout_runs()
            .flat_map(|r| r.glyphs)
            .collect::<Vec<_>>();
        assert!(!glyphs.is_empty(), "fallback must shape actual glyphs");
        assert!(glyphs.iter().all(|g| g.font_id == first));
        style.fallbacks = vec![
            FontFamily::from("zgx test second"),
            FontFamily::from("zgx test first"),
        ]
        .into();
        let layout = ShapedText::with_font(&mut fonts, "office e\u{301}", 20., None, &style);
        let glyphs = layout
            .buffer
            .layout_runs()
            .flat_map(|r| r.glyphs)
            .collect::<Vec<_>>();
        assert!(
            !glyphs.is_empty(),
            "reordered fallback must shape actual glyphs"
        );
        assert!(glyphs.iter().all(|g| g.font_id == second));
    }
    #[test]
    fn opentype_features_change_actual_ligatures_and_share_canonical_keys() {
        use zgx::text_layout::{FontFamily, FontFeatures};
        let mut fonts = bundled_test_fonts();
        let mut style = FontStyle {
            family: FontFamily::from("DejaVu Sans"),
            ..Default::default()
        };
        let enabled = ShapedText::with_font(&mut fonts, "office ffi", 24., None, &style);
        let enabled_glyphs = enabled
            .buffer
            .layout_runs()
            .map(|r| r.glyphs.len())
            .sum::<usize>();
        style.features = FontFeatures::new([(*b"liga", 0), (*b"clig", 0)]);
        let disabled = ShapedText::with_font(&mut fonts, "office ffi", 24., None, &style);
        let disabled_glyphs = disabled
            .buffer
            .layout_runs()
            .map(|r| r.glyphs.len())
            .sum::<usize>();
        assert!(
            disabled_glyphs > enabled_glyphs,
            "font must expose real standard ligatures"
        );
        assert_eq!(
            style.features,
            FontFeatures::new([(*b"clig", 0), (*b"liga", 1), (*b"liga", 0)])
        );
        let rich = RichText::new(
            "office ffi",
            vec![TextRun {
                range: 0..10,
                font: style,
                font_size: 24.,
                ..Default::default()
            }],
        )
        .unwrap();
        assert_eq!(
            rich_buffer(&mut fonts, &rich, None, None)
                .layout_runs()
                .map(|r| r.glyphs.len())
                .sum::<usize>(),
            disabled_glyphs
        );
    }
    #[test]
    fn mixed_runs_shape_colors_metrics_and_wrapped_unicode_continuously() {
        let mut fonts = FontSystem::new();
        let content = "Hello العربية world e\u{301} end";
        let split = "Hello ".len();
        let rich = RichText::new(
            content,
            vec![
                TextRun {
                    range: 0..split,
                    font: FontStyle::default(),
                    font_size: 14.,
                    color: Color(255, 0, 0, 255),
                    ..Default::default()
                },
                TextRun {
                    range: split..content.len(),
                    font: FontStyle {
                        weight: 700,
                        ..Default::default()
                    },
                    font_size: 28.,
                    color: Color(0, 255, 0, 255),
                    ..Default::default()
                },
            ],
        )
        .unwrap();
        let wide = ShapedText::with_runs(&mut fonts, &rich, None);
        let narrow = ShapedText::with_runs(&mut fonts, &rich, Some(100.));
        assert!(narrow.size().1 > wide.size().1);
        assert!(wide.size().1 >= 28.);
        let buffer = rich_buffer(&mut fonts, &rich, None, None);
        let starts = line_starts(&buffer);
        let colors: Vec<_> = buffer
            .layout_runs()
            .flat_map(|r| {
                let start = starts[r.line_i];
                let rich = &rich;
                r.glyphs
                    .iter()
                    .map(move |g| rich.runs()[run_at(rich, start + g.start)].color)
            })
            .collect();
        assert!(colors.contains(&Color(255, 0, 0, 255)));
        assert!(colors.contains(&Color(0, 255, 0, 255)));
        assert!(
            buffer
                .layout_runs()
                .flat_map(|r| r.glyphs)
                .any(|g| g.font_size == 28.)
        );
        assert_eq!(narrow.text(), content);
    }

    #[test]
    fn synthetic_ellipsis_never_panics_or_exposes_invalid_offsets() {
        use zgx::text_layout::{TextAffinity, TextLayout, TextOptions, TextOverflow, TextPosition};
        let mut fonts = bundled_test_fonts();
        // Exercise:
        // - 23-byte ASCII truncated at byte 21 -> synthetic `'…'` ends at 24 > 23 (live crash)
        // - multi-byte UTF-8 (`'ô'`, `'é'`, CJK, ZWJ emoji) where `cut + 3` lands mid-char
        // - ellipsis-only lines at ultra-narrow widths (single-line and multi-line)
        // - RTL & mixed BiDi truncation
        // - trailing U+001E editor break with ellipsis truncation
        let cases = [
            ("mention_target_file.txt", 1), // 23 bytes
            ("café hôtel résumé naïve", 1),
            ("aôbôcôdôeôfôgôhô", 1),
            ("alpha βeta 👩‍💻 gamma δelta", 1),
            ("中文测试文本截断边界", 1),
            ("line one\nvery_long_second_line_here", 2),
            ("line one\n\nline three overflow", 2),
            ("שלום עולם ועוד מילים ארוכות", 1),
            ("abc שלום עולם xyz overflow", 1),
            ("truncated editor line\u{1e}", 1),
        ];
        let mut saw_oob_ellipsis = false;
        let mut saw_midchar_ellipsis = false;
        let mut saw_ellipsis_only = false;
        for (content, clamp) in cases {
            let rich = RichText::new(
                content,
                vec![TextRun {
                    range: 0..content.len(),
                    font: FontStyle {
                        family: zgx::text_layout::FontFamily::from("DejaVu Sans"),
                        ..Default::default()
                    },
                    font_size: 16.,
                    ..Default::default()
                }],
            )
            .unwrap()
            .with_options(TextOptions {
                overflow: TextOverflow::Ellipsis,
                line_clamp: std::num::NonZeroU32::new(clamp),
            });
            let full_w = ShapedText::with_runs(&mut fonts, &rich, None).size().0;
            // Sweep from ultra-narrow (ellipsis-only) up past full width (no truncation).
            let mut widths: Vec<f32> = vec![1., 4., 12., 24., 40., 64., 96., 128., full_w + 40.];
            // Dense sweep near full width so `cut = len - 1` or `len - 2` (`cut + 3 > len`) hits.
            for step in 1..=25 {
                let w = (full_w - step as f32 * 2.5).max(1.);
                widths.push(w);
            }
            let boundaries: Vec<usize> = content
                .grapheme_indices(true)
                .map(|(i, _)| i)
                .chain([content.len()])
                .collect();
            for width in widths {
                let layout = ShapedText::with_runs(&mut fonts, &rich, Some(width));
                let has_synth = layout
                    .buffer
                    .layout_runs()
                    .flat_map(|r| r.glyphs)
                    .any(|g| g.metadata == usize::MAX);
                assert_eq!(layout.has_ellipsis, has_synth, "{content:?} w={width}");
                for run in layout.buffer.layout_runs() {
                    let offset = layout.line_offsets[run.line_i];
                    if !run.glyphs.is_empty() && run.glyphs.iter().all(|g| g.metadata == usize::MAX)
                    {
                        saw_ellipsis_only = true;
                    }
                    for g in run.glyphs {
                        if g.metadata == usize::MAX {
                            let end = offset + g.end;
                            if end > content.len() {
                                saw_oob_ellipsis = true;
                            } else if !content.is_char_boundary(end) {
                                saw_midchar_ellipsis = true;
                            }
                        }
                    }
                }
                // 1. line_carets (the live accessibility crash path)
                let lines = layout.line_carets(content).expect("matching text");
                for pair in lines.windows(2) {
                    assert!(
                        pair[0].range.end <= pair[1].range.start,
                        "{content:?} w={width}: non-monotonic ranges {:?} {:?}",
                        pair[0].range,
                        pair[1].range
                    );
                }
                for line in &lines {
                    let slice = content.get(line.range.clone()).unwrap_or_else(|| {
                        panic!(
                            "{content:?} w={width}: invalid range {:?} (len {})",
                            line.range,
                            content.len()
                        )
                    });
                    assert_eq!(
                        line.carets.len(),
                        slice.graphemes(true).count() + 1,
                        "{content:?} w={width} {:?}",
                        line.range
                    );
                    assert!(line.carets.iter().all(|x| x.is_finite()));
                }
                // 2. carets_x for every grapheme boundary + end
                let xs = layout.carets_x(&boundaries);
                assert_eq!(xs.len(), boundaries.len());
                assert!(xs.iter().all(|x| x.is_finite()));
                // 3. caret, caret_position, visual_line_range, visual_line_edge
                for &at in &boundaries {
                    for affinity in [TextAffinity::Before, TextAffinity::After] {
                        let pos = TextPosition {
                            byte_offset: at,
                            affinity,
                        };
                        let rect = layout.caret_position(pos);
                        assert!(
                            rect.x.is_finite() && rect.y.is_finite() && rect.height.is_finite()
                        );
                        let (start, end) = layout.visual_line_range(pos);
                        assert!(
                            start.byte_offset <= end.byte_offset
                                && end.byte_offset <= content.len()
                                && content.is_char_boundary(start.byte_offset)
                                && content.is_char_boundary(end.byte_offset),
                            "{content:?} w={width} pos={pos:?} range=({start:?}, {end:?})"
                        );
                        for to_end in [false, true] {
                            let edge = layout.visual_line_edge(pos, to_end);
                            assert!(
                                edge.byte_offset <= content.len()
                                    && content.is_char_boundary(edge.byte_offset),
                                "{content:?} w={width} edge={edge:?}"
                            );
                        }
                    }
                }
                // 4. hit_test & hit_position across left, middle, ellipsis, right edge, below
                let (w_size, h_size) = layout.size();
                for y in [-5., 1., h_size * 0.5, h_size - 1., h_size + 20.] {
                    for x in [-10., 0., w_size * 0.5, w_size - 2., w_size, w_size + 50.] {
                        if let Some(hit) = layout.hit_test(x, y) {
                            assert!(
                                hit.byte_index <= content.len()
                                    && content.is_char_boundary(hit.byte_index),
                                "{content:?} w={width} hit({x},{y})={hit:?}"
                            );
                            if has_synth {
                                // Must never point past the last visible real character.
                                let max_real = lines.last().map_or(0, |l| l.range.end);
                                assert!(
                                    hit.byte_index <= max_real,
                                    "{content:?} w={width} hit({x},{y})={} > max_real={max_real}",
                                    hit.byte_index
                                );
                            }
                        }
                    }
                }
                // 5. selection & inline_boxes
                for rect in layout.selection(0..content.len()) {
                    assert!(rect.x.is_finite() && rect.width >= 0.);
                }
                assert!(layout.inline_boxes().is_empty());
            }
        }
        assert!(saw_oob_ellipsis, "test must exercise end > text.len()");
        assert!(
            saw_midchar_ellipsis,
            "test must exercise end inside multi-byte UTF-8 char"
        );
        assert!(
            saw_ellipsis_only,
            "test must exercise ellipsis-only visual line"
        );
    }

    #[test]
    fn literal_ellipsis_in_source_text_stays_intact() {
        use zgx::text_layout::{TextLayout, TextOptions, TextOverflow, TextPosition};
        let mut fonts = bundled_test_fonts();
        let content = "Wait… more";
        let make_rich = |options| {
            RichText::new(
                content,
                vec![TextRun {
                    range: 0..content.len(),
                    font: FontStyle {
                        family: zgx::text_layout::FontFamily::from("DejaVu Sans"),
                        ..Default::default()
                    },
                    font_size: 16.,
                    ..Default::default()
                }],
            )
            .unwrap()
            .with_options(options)
        };
        // Non-truncated literal `'…'` even with TextOverflow::Ellipsis enabled.
        let full = ShapedText::with_runs(
            &mut fonts,
            &make_rich(TextOptions {
                overflow: TextOverflow::Ellipsis,
                line_clamp: std::num::NonZeroU32::new(1),
            }),
            Some(500.),
        );
        assert!(!full.has_ellipsis);
        let lines = full.line_carets(content).unwrap();
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].range, 0..content.len());
        assert_eq!(full.hit_position(500., 4.).byte_offset, content.len());
        let after_literal = "Wait…".len();
        let caret_after = TextLayout::caret(&full, after_literal);
        let caret_before = TextLayout::caret(&full, "Wait".len());
        assert!(caret_after.x > caret_before.x);
        assert_eq!(
            full.visual_line_range(TextPosition::default())
                .1
                .byte_offset,
            content.len()
        );
        // Truncated right after the literal `'…'` -> `"Wait……"` (literal + synthetic).
        // Clicking past the synthetic `'…'` clamps to after the literal `'…'`, not before it.
        let w_with_two = ShapedText::with_runs(
            &mut fonts,
            &RichText::new(
                "Wait……",
                vec![TextRun {
                    range: 0.."Wait……".len(),
                    font: FontStyle {
                        family: zgx::text_layout::FontFamily::from("DejaVu Sans"),
                        ..Default::default()
                    },
                    font_size: 16.,
                    ..Default::default()
                }],
            )
            .unwrap(),
            None,
        )
        .size()
        .0;
        let truncated = ShapedText::with_runs(
            &mut fonts,
            &make_rich(TextOptions {
                overflow: TextOverflow::Ellipsis,
                line_clamp: std::num::NonZeroU32::new(1),
            }),
            Some(w_with_two + 1.),
        );
        assert!(truncated.has_ellipsis);
        let lines = truncated.line_carets(content).unwrap();
        assert_eq!(lines[0].range, 0..after_literal);
        assert_eq!(truncated.hit_position(500., 4.).byte_offset, after_literal);
    }
}

#[cfg(test)]
mod variation_axis_tests {
    //! A font's variation axes come from its file, which an application may
    //! not trust: an axis whose minimum is above its maximum shapes and draws
    //! like any other, where `f32::clamp` on its range would panic.
    use super::*;
    use zgx::text_layout::{FontFamily, FontStyle};

    /// The bundled font, given an `fvar` table with one `tag` axis.
    fn with_axis(tag: &[u8; 4], min: f32, default: f32, max: f32) -> Vec<u8> {
        let font: &[u8] = include_bytes!("../../zgx-desktop/assets/DejaVuSans.ttf");
        let u16_at = |at: usize| usize::from(u16::from_be_bytes([font[at], font[at + 1]]));
        let u32_at = |at: usize| u32::from_be_bytes(font[at..at + 4].try_into().unwrap()) as usize;
        // Version 1.0, axes at 16, one 20-byte axis, no named instances.
        let mut fvar: Vec<u8> = [1u16, 0, 16, 2, 1, 20, 0, 8]
            .iter()
            .flat_map(|field| field.to_be_bytes())
            .collect();
        fvar.extend(tag);
        for value in [min, default, max] {
            fvar.extend(((value * 65536.) as i32).to_be_bytes());
        }
        fvar.extend([0, 0, 1, 0]); // No flags; name 256.
        let mut tables: Vec<([u8; 4], &[u8])> = (0..u16_at(4))
            .map(|index| {
                let record = 12 + 16 * index;
                let (offset, len) = (u32_at(record + 8), u32_at(record + 12));
                (
                    font[record..record + 4].try_into().unwrap(),
                    &font[offset..offset + len],
                )
            })
            .collect();
        tables.push((*b"fvar", &fvar));
        tables.sort_by_key(|(tag, _)| *tag);
        let count = tables.len();
        let selector = count.ilog2() as usize;
        let mut out = font[..4].to_vec();
        for field in [
            count,
            16 << selector,
            selector,
            (count - (1 << selector)) * 16,
        ] {
            out.extend((field as u16).to_be_bytes());
        }
        let mut data = Vec::new();
        for (tag, table) in &tables {
            out.extend(tag);
            out.extend([0; 4]); // Checksums go unchecked.
            out.extend(((12 + 16 * count + data.len()) as u32).to_be_bytes());
            out.extend((table.len() as u32).to_be_bytes());
            data.extend(*table);
            data.resize(data.len().next_multiple_of(4), 0);
        }
        out.extend(data);
        out
    }

    /// Shapes "Hello" in `font` at `weight` through `FontData`, then draws
    /// each glyph as an image and as an outline.
    fn shape_and_draw(font: Vec<u8>, weight: u16) {
        let data = FontData::new(font).expect("a font with an fvar table");
        let mut fonts = FontSystem::new_with_locale_and_db(
            "en-US".into(),
            cosmic_text::fontdb::Database::new(),
        );
        data.install(&mut fonts);
        let style = FontStyle {
            family: FontFamily::from("DejaVu Sans"),
            weight,
            ..Default::default()
        };
        let shaped = ShapedText::with_font(&mut fonts, "Hello", 13., None, &style);
        let glyphs: Vec<_> = shaped
            .buffer
            .layout_runs()
            .flat_map(|run| {
                run.glyphs
                    .iter()
                    .map(|g| g.physical((0., 0.), 1.).cache_key)
            })
            .collect();
        assert_eq!(glyphs.len(), 5);
        let mut swash = cosmic_text::SwashCache::new();
        for glyph in glyphs {
            assert!(swash.get_image_uncached(&mut fonts, glyph).is_some());
            assert!(
                swash
                    .get_outline_commands_uncached(&mut fonts, glyph)
                    .is_some()
            );
        }
    }

    #[test]
    fn an_optical_size_axis_shapes_and_draws_whichever_way_its_range_runs() {
        shape_and_draw(with_axis(b"opsz", 17., 28., 96.), 400);
        shape_and_draw(with_axis(b"opsz", 96., 28., 17.), 400);
    }

    #[test]
    fn a_weight_axis_shapes_and_draws_whichever_way_its_range_runs() {
        shape_and_draw(with_axis(b"wght", 100., 400., 900.), 700);
        shape_and_draw(with_axis(b"wght", 900., 400., 100.), 700);
    }
}

/// A visual fragment of a run decoration, relative to the paragraph origin.
#[derive(Clone, Copy, Debug)]
pub struct RichDecoration {
    /// Its box, from the paragraph's origin.
    pub bounds: Rect,
    /// Its colour.
    pub color: zgx::scene::Color,
    /// Whether it is a background (else a line).
    pub background: bool,
    /// A background's corner radius.
    pub radius: f32,
    /// The styled run it decorates, to recolour it without re-shaping.
    pub run: usize,
    /// A line decoration: strikethrough rather than underline.
    pub strike: bool,
}
impl RichDecoration {
    /// How this line is drawn under `rich`; solid for a background.
    pub fn line_style(&self, rich: &zgx::rich_text::RichText) -> zgx::rich_text::LineStyle {
        let run = rich.runs().get(self.run);
        let line = if self.strike {
            run.and_then(|run| run.strikethrough)
        } else {
            run.and_then(|run| run.underline)
        };
        line.map(|line| line.line_style()).unwrap_or_default()
    }
    /// This decoration's colour under `rich`, which has the same shape.
    pub fn color_in(&self, rich: &zgx::rich_text::RichText) -> zgx::scene::Color {
        let run = &rich.runs()[self.run];
        if self.background {
            return run.background.unwrap_or(self.color);
        }
        let line = if self.strike {
            run.strikethrough
        } else {
            run.underline
        };
        line.and_then(|d| d.color).unwrap_or(run.color)
    }
}
/// Where each of `buffer`'s lines starts in its source text.
pub fn line_starts(buffer: &Buffer) -> Vec<usize> {
    let mut offset = 0;
    buffer
        .lines
        .iter()
        .map(|line| {
            let start = offset;
            offset += line.text().len() + line.ending().as_str().len();
            start
        })
        .collect()
}
/// The rich run holding source byte `index` (the last run past the end,
/// where an ellipsis is appended).
pub fn run_at(rich: &zgx::rich_text::RichText, index: usize) -> usize {
    let runs = rich.runs();
    runs.partition_point(|run| run.range.end <= index)
        .min(runs.len().saturating_sub(1))
}
/// A decoration line's thickness in device pixels at `scale`, as Blink
/// resolves it (`TextDecorationThickness::Resolve`, at least a pixel:
/// `TextDecorationInfo::ComputeThickness`): `None`, CSS's `auto`, a tenth of
/// the font size; a length, rounded to whole pixels.
fn line_thickness(thickness: Option<f32>, font_size: f32, scale: f32) -> f32 {
    match thickness {
        None => font_size * scale / 10.,
        Some(points) => round_px(points * scale),
    }
    .max(1.)
}
/// How far below the baseline, in device pixels, an underline `thick`
/// device pixels thick starts (Blink's `ComputeUnderlineOffsetAuto`):
/// unset, a gap of a pixel, or half its thickness where that is more; a
/// set offset rounded, with no gap.
fn underline_below(offset: Option<f32>, thick: f32, scale: f32) -> f32 {
    match offset {
        None => (thick / 2.).ceil().max(1.),
        Some(points) => round_px(points * scale),
    }
}
/// A line's box in points from `top` and `thick`, both in device pixels at
/// `scale`, on whole rows as Blink fills it (`SnapYAxis`): its top on the
/// nearest pixel, its thickness rounded down, a pixel at least.
fn line_rows(left: f32, width: f32, top: f32, thick: f32, scale: f32) -> Rect {
    Rect::new(
        left,
        floor_px(top + 0.5) / scale,
        width,
        floor_px(thick).max(1.) / scale,
    )
}
/// A plain text node's underline (`FontStyle::underline`): a line under
/// each laid-out line's glyphs, drawn in the text's colour, where CSS's
/// `text-decoration: underline` draws it at `scale`: as thick as `auto`
/// and below each line's baseline as glyphs are drawn on it
/// (`Baselines`).
pub fn plain_underlines<'a>(
    mut runs: impl StrutRuns<'a>,
    font_size: f32,
    underline: zgx::text_layout::TextUnderline,
    scale: f32,
) -> Vec<RichDecoration> {
    let thick = line_thickness(None, font_size, scale);
    let below = underline_below(underline.offset(), thick, scale);
    let mut baselines = Baselines::default();
    let mut out = Vec::new();
    while let Some(line) = runs.next() {
        let baseline = baselines.of(&line, &runs, scale);
        let (left, right) = line
            .glyphs
            .iter()
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(l, r), g| {
                (l.min(g.x), r.max(g.x + g.w))
            });
        if right > left {
            out.push(RichDecoration {
                bounds: line_rows(left, right - left, baseline + below, thick, scale),
                color: zgx::scene::Color(255, 255, 255, 255),
                background: false,
                radius: 0.,
                run: 0,
                strike: false,
            });
        }
    }
    out
}
/// The background `output` has for the run before `index` that a wash of
/// `run`'s (`bounds`, `color`, `radius`) joins: on its line, touching it,
/// the same, and one of the two only word joiners (room kept in the line).
fn joined_wash<'o>(
    output: &'o mut [RichDecoration],
    rich: &zgx::rich_text::RichText,
    index: usize,
    bounds: Rect,
    color: zgx::scene::Color,
    radius: f32,
) -> Option<&'o mut Rect> {
    let runs = rich.runs();
    let spacer = |run: &zgx::rich_text::TextRun| {
        let text = &rich.text()[run.range.clone()];
        !text.is_empty() && text.chars().all(|c| c == '\u{2060}')
    };
    let before = output.iter_mut().rev().find(|d| d.background)?;
    let joins = index > 0
        && before.run + 1 == index
        && (spacer(&runs[index]) || spacer(&runs[index - 1]))
        && before.color == color
        && before.radius == radius
        && (before.bounds.y - bounds.y).abs() < 0.01
        && (before.bounds.height - bounds.height).abs() < 0.01
        && ((bounds.x - (before.bounds.x + before.bounds.width)).abs() < 0.5
            || (before.bounds.x - (bounds.x + bounds.width)).abs() < 0.5);
    if joins {
        // The next run joins it as the run it now ends with.
        before.run = index;
        Some(&mut before.bounds)
    } else {
        None
    }
}
/// How far the box of `run`, a span that is a box of its own, reaches above
/// the baseline: its line height's half-leading above its font's ascent
/// (`glyph`'s font), then its padding, as `inline_line_box` lays it out.
#[cold]
#[inline(never)]
fn box_span_above(
    fonts: &mut FontSystem,
    run: &zgx::rich_text::TextRun,
    glyph: &cosmic_text::LayoutGlyph,
) -> f32 {
    let size = glyph.font_size;
    let height = line_pitch(fonts, &run.font, run.font_size);
    let (ascent, descent) =
        fonts
            .get_font(glyph.font_id, glyph.font_weight)
            .map_or((0.8 * size, 0.2 * size), |font| {
                let m = font.metrics();
                let upem = f32::from(m.units_per_em.max(1));
                (m.ascent / upem * size, -m.descent / upem * size)
            });
    ascent + (height - ascent - descent) / 2. + run.padding[1]
}
/// Derive decoration geometry from shaped visual fragments, including bidi and wrapping.
/// `fonts` are those it was shaped in: a span that is a box of its own
/// reads its font's metrics there, as its line's box did.
pub fn rich_decorations(
    buffer: &Buffer,
    rich: &zgx::rich_text::RichText,
    fonts: &mut FontSystem,
    scale: f32,
) -> Vec<RichDecoration> {
    rich_decorations_in(
        buffer.layout_runs(),
        &line_starts(buffer),
        rich,
        fonts,
        scale,
    )
}
/// `rich_decorations` over any laid-out runs, given where each line starts.
pub fn rich_decorations_in<'a>(
    mut runs: impl StrutRuns<'a>,
    starts: &[usize],
    rich: &zgx::rich_text::RichText,
    fonts: &mut FontSystem,
    scale: f32,
) -> Vec<RichDecoration> {
    let mut output = Vec::new();
    let mut baselines = Baselines::default();
    while let Some(line) = runs.next() {
        // Lines go under and through glyphs as they are drawn: from the
        // line's baseline on its whole device pixel, worked out for a line
        // that has one.
        let mut drawn = None;
        let start = starts[line.line_i];
        for (index, run) in rich.runs().iter().enumerate() {
            if run.background.is_none() && run.underline.is_none() && run.strikethrough.is_none() {
                continue;
            }
            let glyphs = line.glyphs.iter().filter(|g| {
                g.metadata != usize::MAX && {
                    let byte = start + g.start;
                    byte >= run.range.start
                        && (byte < run.range.end || index + 1 == rich.runs().len())
                }
            });
            // A box of its own: how far its box reaches above the baseline,
            // in its first glyph's font, as its line's box has it.
            let box_above = if rich.has_box_spans() && run.font.features.is_box_span() {
                glyphs.clone().next().map(|g| box_span_above(fonts, run, g))
            } else {
                None
            };
            let mut spans: Vec<_> = line
                .glyphs
                .iter()
                .filter(|g| {
                    g.metadata != usize::MAX && {
                        let byte = start + g.start;
                        // Runs cover the text in order (`RichText::new`): as
                        // `run_at` has it, the last run also takes any
                        // position past the end.
                        byte >= run.range.start
                            && (byte < run.range.end || index + 1 == rich.runs().len())
                    }
                })
                .map(|g| (g.x, g.x + g.w))
                .collect();
            spans.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut merged: Vec<(f32, f32)> = Vec::new();
            for (left, right) in spans {
                if let Some(last) = merged.last_mut()
                    && left <= last.1 + 0.01
                {
                    last.1 = last.1.max(right);
                } else {
                    merged.push((left, right));
                }
            }
            for (left, right) in merged {
                if let Some(color) = run.background {
                    // A padded or rounded background hugs the text (CSS's
                    // content area, about 0.92 em above the baseline and
                    // 0.24 below) plus its padding; a plain one fills the line.
                    let bounds = if let Some(above) = box_above {
                        // A box of its own (inline-flex): its line height
                        // and padding, about its baseline as CSS has them.
                        let height = line_pitch(fonts, &run.font, run.font_size);
                        let top = line.line_y - above;
                        Rect::new(left, top, right - left, height + 2. * run.padding[1])
                    } else if run.padding != [0.; 2] || run.radius > 0. {
                        let (above, below) = (run.font_size * 0.92, run.font_size * 0.24);
                        let py = run.padding[1].max(0.);
                        let top = line.line_y - above - py;
                        Rect::new(left, top, right - left, above + below + 2. * py)
                    } else {
                        Rect::new(left, line.line_top, right - left, line.line_height)
                    };
                    // A run of word joiners alone keeps room in its line
                    // (an icon's, a span's padding beside it): its
                    // background and its neighbour's, the same and touching
                    // on its line, are one wash (a chip's), not three.
                    if let Some(joined) =
                        joined_wash(&mut output, rich, index, bounds, color, run.radius)
                    {
                        *joined = joined.union(bounds);
                        continue;
                    }
                    output.push(RichDecoration {
                        bounds,
                        color,
                        background: true,
                        radius: run.radius,
                        run: index,
                        strike: false,
                    });
                }
                // Edge padding (`TextRun::padding` negative down: an atom's
                // icon/inset room) is no text: its lines cover the text only.
                let (left, right) = if run.padding[1] < 0. {
                    let (before, after) = run.across_padding();
                    let left = (left + before).min(right);
                    let right = (right - after).max(left);
                    (left, right)
                } else {
                    (left, right)
                };
                for (decoration, strike) in [(run.underline, false), (run.strikethrough, true)] {
                    if let Some(style) = decoration {
                        let baseline =
                            *drawn.get_or_insert_with(|| baselines.of(&line, &runs, scale));
                        let thick = line_thickness(Some(style.thickness()), run.font_size, scale);
                        // An underline below the baseline (Blink's
                        // `ComputeUnderlineOffsetAuto`); a line-through
                        // centred two thirds down the font's ascent, in whole
                        // pixels (`ComputeLineThroughLineData`).
                        let top = if strike {
                            let ascent = glyphs
                                .clone()
                                .next()
                                .and_then(|g| {
                                    let font = fonts.get_font(g.font_id, g.font_weight)?;
                                    let m = font.metrics();
                                    Some(m.ascent / f32::from(m.units_per_em.max(1)))
                                })
                                .unwrap_or(0.9);
                            let ascent = round_px(ascent * run.font_size * scale);
                            baseline - ascent / 3. - thick / 2.
                        } else {
                            baseline + underline_below(style.offset_px(), thick, scale)
                        };
                        output.push(RichDecoration {
                            bounds: line_rows(left, right - left, top, thick, scale),
                            color: style.color.unwrap_or(run.color),
                            background: false,
                            radius: 0.,
                            run: index,
                            strike,
                        });
                    }
                }
            }
        }
    }
    output
}

#[cfg(test)]
mod monospace_fallback_tests {
    use super::*;

    #[test]
    fn cjk_in_monospaced_text_takes_finite_room() {
        // macOS's monospaced fallback for CJK found GB18030Bitmap, a font
        // without units per em, and laid it out infinitely wide.
        let mut fonts = FontSystem::new();
        let font = zgx::text_layout::FontStyle {
            family: zgx::text_layout::FontFamily::Monospace,
            ..Default::default()
        };
        for text in ["中文", "a中b", "表示 ok"] {
            let (width, height) = ShapedText::with_font(&mut fonts, text, 13., None, &font).size();
            assert!(width.is_finite() && width > 0., "{text:?}: {width}");
            assert!(height.is_finite() && height > 0., "{text:?}: {height}");
        }
    }

    /// Monospaced text is upright wherever the system has an upright
    /// monospaced face (on Linux it took DejaVu Sans Mono Oblique).
    #[test]
    fn monospaced_text_takes_an_upright_face() {
        let mut fonts = crate::font_cache::system_fonts();
        if !fonts
            .db()
            .faces()
            .any(|face| face.monospaced && face.style == cosmic_text::fontdb::Style::Normal)
        {
            return;
        }
        let font = zgx::text_layout::FontStyle {
            family: zgx::text_layout::FontFamily::Monospace,
            ..Default::default()
        };
        let shaped = ShapedText::with_font(&mut fonts, "abc", 13., None, &font);
        let glyph = shaped
            .buffer
            .layout_runs()
            .next()
            .and_then(|run| run.glyphs.first().cloned())
            .expect("a glyph");
        let face = fonts.db().face(glyph.font_id).expect("its face");
        assert_eq!(
            face.style,
            cosmic_text::fontdb::Style::Normal,
            "{:?}",
            face.post_script_name
        );
    }
}

#[cfg(test)]
mod wash_tests {
    use super::*;
    use zgx::{
        rich_text::{RichText, TextRun},
        scene::Color,
    };

    fn run(range: std::ops::Range<usize>, wash: Option<(Color, [f32; 2])>) -> TextRun {
        TextRun {
            range,
            background: wash.map(|(color, _)| color),
            padding: wash.map_or([0.; 2], |(_, padding)| padding),
            radius: if wash.is_some() { 5. } else { 0. },
            font_size: 18.,
            ..Default::default()
        }
    }
    fn washes(rich: &RichText) -> Vec<Rect> {
        let mut fonts = FontSystem::new();
        let buffer = rich_buffer(&mut fonts, rich, Some(600.), None);
        rich_decorations(&buffer, rich, &mut fonts, 1.)
            .into_iter()
            .filter(|d| d.background)
            .map(|d| d.bounds)
            .collect()
    }

    /// A mention's underline starts at its name, after its icon's room
    /// (a lead: half across, negative down), not under the icon.
    #[test]
    fn an_underline_starts_after_a_leads_room() {
        let text = "ask Ada now";
        let lined = |range: std::ops::Range<usize>, padding: [f32; 2]| TextRun {
            range,
            padding,
            underline: Some(zgx::rich_text::Decoration::new(1.)),
            font_size: 18.,
            ..Default::default()
        };
        let underline_left = |padding: [f32; 2]| {
            let rich = RichText::new(
                text,
                vec![
                    run(0..4, None),
                    lined(4..5, padding),
                    lined(5..7, [0.; 2]),
                    run(7..11, None),
                ],
            )
            .unwrap();
            let mut fonts = FontSystem::new();
            let buffer = rich_buffer(&mut fonts, &rich, Some(600.), None);
            rich_decorations(&buffer, &rich, &mut fonts, 1.)
                .into_iter()
                .filter(|d| !d.background && d.run == 1)
                .map(|d| d.bounds.x)
                .fold(f32::MAX, f32::min)
        };
        let plain = underline_left([0.; 2]);
        let led = underline_left([10., -1.]);
        assert!(
            (led - plain - 20.).abs() < 0.5,
            "after the 20 point room: {plain} {led}"
        );
    }

    /// An atom with a lead (its icon, an atomic inline box as the web's
    /// inline-flex chip) right after text, no space between: a narrow line
    /// breaks before it, the atom whole on the next. Text glued to text
    /// still breaks only where it did.
    #[test]
    fn a_line_breaks_before_an_atoms_lead() {
        let text = "see 2010.pdfAda";
        let rich = |padding: [f32; 2]| {
            let at = |range: std::ops::Range<usize>, padding: [f32; 2]| TextRun {
                range,
                padding,
                font_size: 18.,
                ..Default::default()
            };
            RichText::new(
                text,
                vec![at(0..12, [0.; 2]), at(12..13, padding), at(13..15, [0.; 2])],
            )
            .unwrap()
        };
        let mut fonts = FontSystem::new();
        let line_of = |buffer: &Buffer, at: usize| {
            buffer
                .layout_runs()
                .position(|line| line.glyphs.iter().any(|g| g.start == at))
                .unwrap()
        };
        // As wide as "see 2010.pdf" and a little: no room for the atom too.
        let whole = rich_buffer(&mut fonts, &rich([10., -1.]), None, None);
        let pdf = whole
            .layout_runs()
            .flat_map(|line| line.glyphs.iter())
            .find(|g| g.start == 11)
            .map(|g| g.x + g.w)
            .unwrap();
        let led = rich_buffer(&mut fonts, &rich([10., -1.]), Some(pdf + 4.), None);
        assert_eq!(line_of(&led, 4), 0, "the file name stays on the first line");
        assert_eq!(
            [12, 13, 14].map(|at| line_of(&led, at)),
            [1; 3],
            "the atom whole on the next"
        );
        let plain = rich_buffer(&mut fonts, &rich([0.; 2]), Some(pdf + 4.), None);
        assert_eq!(
            line_of(&plain, 4),
            line_of(&plain, 12),
            "text glued to text keeps together"
        );
    }

    /// A chip with an icon is runs of its own (the icon's room, its text,
    /// the padding after it): they wash as one, not three. Spans side by
    /// side, the same colour, each keep theirs.
    #[test]
    fn a_chips_icon_text_and_padding_wash_as_one() {
        let red = Color(255, 0, 0, 255);
        let text = "Look at \u{2060}chat.rs\u{2060} please";
        let (icon, name) = (8..11, 11..18);
        let rich = RichText::new(
            text,
            vec![
                run(0..8, None),
                run(icon, Some((red, [11., 2.]))),
                run(name.clone(), Some((red, [0., 2.]))),
                run(18..21, Some((red, [2., 2.]))),
                run(21..text.len(), None),
            ],
        )
        .unwrap();
        let found = washes(&rich);
        assert_eq!(found.len(), 1, "one wash: {found:?}");
        let alone = RichText::new("chat.rs", vec![run(0..7, Some((red, [0., 2.])))]).unwrap();
        assert!(
            found[0].width > washes(&alone)[0].width + 20.,
            "it holds the icon and padding"
        );
        let apart = RichText::new(
            "ab",
            vec![
                run(0..1, Some((red, [0., 2.]))),
                run(1..2, Some((red, [0., 2.]))),
            ],
        )
        .unwrap();
        assert_eq!(washes(&apart).len(), 2, "two spans side by side: two");
    }

    #[test]
    fn asymmetric_atom_edge_padding_shapes_lead_and_trail() {
        let mut fonts = FontSystem::new();
        let width_of = |fonts: &mut FontSystem, padding: [f32; 2]| {
            let rich = RichText::new(
                "a x b",
                vec![
                    TextRun {
                        range: 0..2,
                        font_size: 14.,
                        ..Default::default()
                    },
                    TextRun {
                        range: 2..3,
                        font_size: 14.,
                        padding,
                        underline: Some(zgx::rich_text::Decoration::new(1.)),
                        ..Default::default()
                    },
                    TextRun {
                        range: 3..5,
                        font_size: 14.,
                        ..Default::default()
                    },
                ],
            )
            .unwrap();
            let buffer = rich_buffer(fonts, &rich, None, None);
            let run = buffer.layout_runs().next().unwrap();
            let g = run.glyphs.iter().find(|g| g.start == 2).unwrap();
            let ul = rich_decorations(&buffer, &rich, fonts, 1.)
                .into_iter()
                .find(|d| !d.background && d.run == 1)
                .unwrap();
            (g.x, g.w, ul.bounds.x, ul.bounds.width)
        };
        let (px, pw, pul_x, pul_w) = width_of(&mut fonts, [0.; 2]);
        // Trail-only: 7pt after 'x'
        let (tx, tw, tul_x, tul_w) = width_of(&mut fonts, [0., -8.]);
        assert!(
            (tx - px).abs() < 0.25,
            "trail-only keeps glyph start: {px} {tx}"
        );
        assert!(
            ((tw - pw) - 7.).abs() < 0.5,
            "trail-only widens glyph advance by 7pt: {pw} -> {tw}"
        );
        assert!(
            (tul_x - pul_x).abs() < 0.25 && (tul_w - pul_w).abs() < 0.5,
            "trail-only trims underline back to text width: plain=({pul_x},{pul_w}) trail=({tul_x},{tul_w})"
        );
        // Combined lead (21pt) + trail (7pt) on a 1-char atom
        let (cx, cw, cul_x, cul_w) = width_of(&mut fonts, [10.5, -8.]);
        assert!(
            (cx - px).abs() < 0.25,
            "glyph box starts at lead edge: {px} {cx}"
        );
        assert!(
            ((cw - pw) - 28.).abs() < 0.75,
            "lead+trail widens glyph advance by 28pt: {pw} -> {cw}"
        );
        assert!(
            ((cul_x - pul_x) - 21.).abs() < 0.75 && (cul_w - pul_w).abs() < 0.75,
            "underline skips 21pt lead and 7pt trail: plain=({pul_x},{pul_w}) both=({cul_x},{cul_w})"
        );
    }
}

#[cfg(test)]
mod line_pitch_tests {
    use super::*;
    use zgx::text_layout::{FontFamily, FontStyle, LineHeight};

    const GEIST: &[u8] =
        include_bytes!("../../zgx-desktop/examples/support/fonts/GeistVariable.ttf");

    /// `normal` is the face's own pitch, as Chrome gives CSS's: these are
    /// the heights Chrome lays a line of each out at.
    #[test]
    fn line_pitch_is_the_fonts_own() {
        let mut fonts = FontSystem::new();
        crate::text::FontData::new(GEIST)
            .unwrap()
            .install(&mut fonts);
        let geist = FontStyle {
            family: FontFamily::Named("Geist".into()),
            ..Default::default()
        };
        // Geist's ascent, descent and gap (1.005, 0.295 and 0 em), each
        // rounded: 13 is 13 + 4, not 13 × 1.4 rounded up (19).
        for (size, pitch) in [
            (12., 16.),
            (13., 17.),
            (14., 18.),
            (16., 21.),
            (20., 26.),
            (28., 36.),
        ] {
            assert_eq!(
                line_pitch(&mut fonts, &geist, size),
                pitch,
                "Geist at {size}"
            );
        }
        // At 2x each metric rounds to a whole device pixel, as Chrome's do
        // laying out at the device's scale: 12 px is 12.06 + 3.54 device
        // pixels doubled, 24 + 7 = 31, half 15.5 points; 1x's 16 doubled
        // would be 32. Chrome's own at 2x: 31, 34, 47 and 73.
        let at_2x = FontStyle {
            line_height: LineHeight::normal_at(2.),
            ..geist.clone()
        };
        for (size, pitch) in [(12., 15.5), (13., 17.), (18., 23.5), (28., 36.5)] {
            assert_eq!(
                line_pitch(&mut fonts, &at_2x, size),
                pitch,
                "Geist at {size}, 2x"
            );
        }
        // Not kept as 1x's, nor 1x's as it.
        assert_eq!(line_pitch(&mut fonts, &geist, 12.), 16.);
        let set = FontStyle {
            line_height: LineHeight::px(30.),
            ..geist
        };
        assert_eq!(
            line_pitch(&mut fonts, &set, 13.),
            30.,
            "a set height stands"
        );
    }

    /// Each line's baseline is drawn where Chrome lays it out, at 1x and
    /// 2x (the parity harness's text scenes, Chrome's numbers): Geist's
    /// ascent and descent (1.005 and 0.295 em) rounded in device pixels,
    /// the half leading above floored. Centred unrounded, as before, 13 px
    /// in a 20 px line was drawn at 15, Chrome's 14.
    #[test]
    fn a_baseline_is_drawn_where_chrome_lays_it_out() {
        let mut fonts = FontSystem::new();
        crate::text::FontData::new(GEIST)
            .unwrap()
            .install(&mut fonts);
        let geist = |line: Option<f32>| FontStyle {
            family: FontFamily::Named("Geist".into()),
            line_height: line.map_or(LineHeight::default(), LineHeight::px),
            ..Default::default()
        };
        // Size, line height (`None`: normal), scale, and the first
        // baseline from the text's top in device pixels.
        for (size, line, scale, baseline) in [
            (13., Some(20.), 1., 14.),
            (11., Some(16.), 1., 12.),
            (15., Some(22.), 1., 16.),
            (13., Some(20.), 2., 29.),
            (32., Some(40.), 2., 62.),
            (24., Some(30.), 2., 47.),
            (20., Some(26.), 2., 40.),
            (13., None, 1., 13.),
            (18., None, 2., 36.),
            // A line set as tall as its font's ascent and descent at 1x
            // (22 and 6) takes the leading Chrome gives it at 2x: 44 and 13
            // in a line of 56, a pixel less above. A normal one measured at
            // 1x, as tall, has none.
            (22., Some(28.), 2., 43.),
            (22., None, 2., 44.),
            // 28 and 8 at 1x, 56 and 17 in 72 at 2x.
            (28., Some(36.), 2., 55.),
        ] {
            let laid = ShapedText::with_font(&mut fonts, "Quartz", size, None, &geist(line));
            assert_eq!(
                laid.drawn_baselines(scale)[0],
                baseline,
                "{size} px in {line:?} at {scale}x"
            );
        }
        // A second line one line height below the first.
        let two = ShapedText::with_font(&mut fonts, "Quartz\nQuartz", 15., None, &geist(Some(22.)));
        assert_eq!(two.drawn_baselines(1.), [16., 38.]);
        // 18 px lines at 1.75x are 31.5 device pixels apart: the second's
        // baseline at 54.5 below the top, which Chrome (a LayoutUnit holds
        // the half exactly) rounds to 55.
        let wrapped = ShapedText::with_font(
            &mut fonts,
            "Toggle switch help text that wraps onto a second line",
            13.,
            Some(196.),
            &geist(Some(18.)),
        );
        assert_eq!(wrapped.drawn_baselines(1.75), [23., 55.]);
        // Texts of five styles in turn, more than `Baselines` keeps: each
        // its own baseline whichever was placed before it.
        let styles = [(13., 20.), (11., 16.), (15., 22.), (13., 17.), (20., 26.)];
        let alone: Vec<f32> = styles
            .iter()
            .map(|&(size, line)| {
                ShapedText::with_font(&mut fonts, "Quartz", size, None, &geist(Some(line)))
                    .drawn_baselines(1.)[0]
            })
            .collect();
        for round in 0..3 {
            for (i, &(size, line)) in styles.iter().enumerate().skip(round % 2) {
                let laid =
                    ShapedText::with_font(&mut fonts, "Quartz", size, None, &geist(Some(line)));
                assert_eq!(laid.drawn_baselines(1.)[0], alone[i], "{size} in {line}");
            }
        }
    }

    /// Text drawn through a turn has its baseline where Chrome lays it out
    /// at the scale (`turned_baseline`): 14 px in an 18 px line at 1.25x
    /// is 17 below its top (Chrome's H, in a box on row 213 holding it 7.5
    /// down, stands on row 238: 25 down, which only a baseline in [17,
    /// 17.5) rounds to), where `Baselines::of`, rounding the strut in
    /// points, gives 18; 15 in 20 there is 19 (Chrome's in [19, 20)). At
    /// 1x and 2x it is upright text's, as is a normal line's at any scale.
    #[test]
    fn a_turned_baseline_is_laid_out_at_the_scale() {
        let mut fonts = FontSystem::new();
        crate::text::FontData::new(GEIST)
            .unwrap()
            .install(&mut fonts);
        let geist = |line: f32| FontStyle {
            family: FontFamily::Named("Geist".into()),
            line_height: LineHeight::px(line),
            ..Default::default()
        };
        for (size, line, scale, turned) in [
            (14., 18., 1.25, 17.),
            (15., 20., 1.25, 19.),
            (14., 18., 1., 14.),
            (14., 18., 2., 28.),
            (15., 20., 1., 15.),
            (15., 20., 2., 30.),
        ] {
            let laid = ShapedText::with_font(&mut fonts, "Quartz", size, None, &geist(line));
            let mut runs = laid.buffer.layout_runs();
            let run = runs.next().unwrap();
            let below = turned_baseline(&run, runs.last_strut(), scale, false);
            assert_eq!(
                (below * 100.).round() / 100.,
                turned,
                "{size} px in {line} at {scale}x"
            );
            if scale != 1.25 {
                assert_eq!(laid.drawn_baselines(scale)[0], turned, "upright's");
            }
        }
        // A normal line is placed as upright text's is: its leading none.
        for (size, scale) in [(18., 2.), (14., 1.25), (13., 1.)] {
            let laid = ShapedText::with_font(
                &mut fonts,
                "Quartz",
                size,
                None,
                &FontStyle {
                    family: FontFamily::Named("Geist".into()),
                    ..Default::default()
                },
            );
            let mut runs = laid.buffer.layout_runs();
            let run = runs.next().unwrap();
            let below = turned_baseline(&run, runs.last_strut(), scale, true);
            assert_eq!(
                (below * 100.).round() / 100.,
                laid.drawn_baselines(scale)[0],
                "normal {size} px at {scale}x"
            );
        }
    }

    /// A kept pitch answers every copy of a style, its family named by
    /// any allocation of the name, and is forgotten when a face is added.
    #[test]
    fn a_kept_pitch_is_the_familys_by_name() {
        let mut fonts = FontSystem::new();
        let named = |name: &str| FontStyle {
            family: FontFamily::Named(name.into()),
            ..Default::default()
        };
        let before = line_pitch(&mut fonts, &named("Geist"), 13.);
        crate::text::FontData::new(GEIST)
            .unwrap()
            .install(&mut fonts);
        assert_eq!(line_pitch(&mut fonts, &named("Geist"), 13.), 17.);
        assert_ne!(before, 17., "Geist itself only once installed");
        let style = named("Geist");
        for copy in [style.clone(), named("Geist"), style] {
            assert_eq!(line_pitch(&mut fonts, &copy, 13.), 17.);
            assert_eq!(line_pitch(&mut fonts, &copy, 20.), 26.);
        }
    }

    /// SF's run widths are Chrome's at every size: its tracking table
    /// (`trak`) applies at the text's size, as HarfBuzz applies it where
    /// Chrome shapes (0 at 12 px, -12/2048 em a glyph at 13, -46 at 20, +6
    /// at 24). Untracked, only 12 px was Chrome's: 16 px was 6.25 px wider
    /// over these 20 glyphs, 24 px 1.39 narrower. (Chrome's widths, the
    /// parity harness's `line_height_system`, glyph 20's left edge less
    /// glyph 0's.)
    #[cfg(target_os = "macos")]
    #[test]
    fn sf_advances_are_chromes_at_every_size() {
        let mut fonts = crate::font_cache::system_fonts();
        for (size, chrome) in [
            (12., 121.25),
            (13., 129.828_13),
            (14., 138.453_13),
            (16., 155.421_88),
            (20., 187.1875),
            (24., 219.265_63),
        ] {
            let run = ShapedText::new(&mut fonts, "System font at norma", size, None);
            let width = run.size().0;
            assert!(
                (width - chrome).abs() < 0.05,
                "SF at {size}: {width}, Chrome {chrome}"
            );
        }
    }

    /// The system's interface face (SF) and Chrome's adjusted Helvetica, at
    /// Chrome's heights for `system-ui` and `Helvetica`.
    #[cfg(target_os = "macos")]
    #[test]
    fn line_pitch_on_macos_is_chromes() {
        let mut fonts = crate::font_cache::system_fonts();
        let system = FontStyle::default();
        for (size, pitch) in [
            (12., 15.),
            (13., 16.),
            (14., 17.),
            (16., 18.),
            (20., 23.),
            (28., 33.),
        ] {
            assert_eq!(line_pitch(&mut fonts, &system, size), pitch, "SF at {size}");
        }
        // At 2x, Chrome's `system-ui` heights: 28, 30, 33, 38, 47 and 56
        // device pixels, each metric rounded there.
        let at_2x = FontStyle {
            line_height: LineHeight::normal_at(2.),
            ..FontStyle::default()
        };
        for (size, pitch) in [
            (12., 14.),
            (13., 15.),
            (14., 16.5),
            (16., 19.),
            (20., 23.5),
            (24., 28.),
        ] {
            assert_eq!(
                line_pitch(&mut fonts, &at_2x, size),
                pitch,
                "SF at {size}, 2x"
            );
        }
        let helvetica = FontStyle {
            family: FontFamily::Named("Helvetica".into()),
            ..Default::default()
        };
        for (size, pitch) in [(13., 15.), (16., 18.), (32., 37.)] {
            assert_eq!(
                line_pitch(&mut fonts, &helvetica, size),
                pitch,
                "Helvetica at {size}"
            );
        }
    }
}

#[cfg(test)]
mod hinted_outline_tests {
    use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, SwashCache};

    /// A glyph drawn at each subpixel place from the outline it was scaled
    /// and hinted to once (`SwashCache`'s hinted outlines) is what scaling,
    /// hinting and drawing it at that place by itself gives, pixel for pixel:
    /// in a hinted face (DejaVu Sans) and one without hints (Geist).
    #[test]
    fn each_place_is_drawn_from_one_hinted_outline_as_by_itself() {
        let mut db = cosmic_text::fontdb::Database::new();
        db.load_font_data(include_bytes!("../../zgx-desktop/assets/DejaVuSans.ttf").to_vec());
        db.load_font_data(
            include_bytes!("../../zgx-gpu/tests/fonts/Geist-500-subset.ttf").to_vec(),
        );
        let mut fonts = FontSystem::new_with_locale_and_db("en-US".into(), db);
        let (mut kept, mut each) = (SwashCache::new(), SwashCache::new());
        each.keep_hinted(false);
        let mut drawn = 0;
        for family in ["DejaVu Sans", "Geist"] {
            for size in [11., 13., 14.5, 17., 24.] {
                let mut buffer = Buffer::new_empty(Metrics::new(size, size * 1.4));
                let attrs = Attrs::new().family(Family::Name(family));
                buffer.set_text("Rag Hamburgefonts, 0.5%!", &attrs, Shaping::Advanced, None);
                buffer.shape_until_scroll(&mut fonts, false);
                for run in buffer.layout_runs() {
                    for glyph in run.glyphs {
                        for x in [0., 0.25, 0.5, 0.75, 0.1] {
                            for scale in [1., 2.] {
                                let key = glyph.physical((x, 0.), scale).cache_key;
                                let a = kept.get_image_uncached(&mut fonts, key);
                                let b = each.get_image_uncached(&mut fonts, key);
                                let same = match (&a, &b) {
                                    (Some(a), Some(b)) => {
                                        drawn += 1;
                                        a.data == b.data
                                            && a.placement.left == b.placement.left
                                            && a.placement.top == b.placement.top
                                            && a.placement.width == b.placement.width
                                            && a.placement.height == b.placement.height
                                            && a.content == b.content
                                    }
                                    (None, None) => true,
                                    _ => false,
                                };
                                assert!(same, "{family} at {size}, {x} and {scale}x: {key:?}");
                            }
                        }
                    }
                }
            }
        }
        assert!(drawn > 1000, "{drawn} glyphs drawn");
        assert!(kept.hinted().0 > 0, "outlines kept");
        assert_eq!(each.hinted(), (0, 0), "none kept when off");
    }
}

#[cfg(test)]
mod skia_glyph_masks {
    //! Linux glyph masks are Skia's (`cosmic_text::skia_glyph_mask`, its
    //! analytic anti-aliasing as Chrome fills an A8 glyph mask): each
    //! outline's bytes as skia-python 144.1 fills it, translated to its
    //! bounds rounded out, as `SkScalerContext::GenerateImageFromPath` draws.
    use swash::zeno::{Format, Mask, Origin, Vector, Verb};

    #[derive(Clone, Copy)]
    enum C {
        M(f32, f32),
        L(f32, f32),
        Q(f32, f32, f32, f32),
        Z,
    }
    use C::*;

    fn outline(cmds: &[C]) -> (Vec<Vector>, Vec<Verb>) {
        let (mut points, mut verbs) = (Vec::new(), Vec::new());
        for &c in cmds {
            match c {
                M(x, y) => {
                    points.push(Vector::new(x, y));
                    verbs.push(Verb::MoveTo);
                }
                L(x, y) => {
                    points.push(Vector::new(x, y));
                    verbs.push(Verb::LineTo);
                }
                Q(x1, y1, x, y) => {
                    points.extend([Vector::new(x1, y1), Vector::new(x, y)]);
                    verbs.push(Verb::QuadTo);
                }
                Z => verbs.push(Verb::Close),
            }
        }
        (points, verbs)
    }

    /// The outline (y up) at `offset` gives Skia's mask: where it is (left,
    /// top up from the baseline, width, height) and its rows in hex.
    fn check(cmds: &[C], offset: (f32, f32), at: (i32, i32, u32, u32), rows: &[&str]) {
        let (points, verbs) = outline(cmds);
        let offset = Vector::new(offset.0, offset.1);
        let (placement, data) = cosmic_text::skia_glyph_mask(&points, &verbs, offset);
        let got = (
            placement.left,
            placement.top,
            placement.width,
            placement.height,
        );
        assert_eq!(got, at, "placement");
        let hex: Vec<String> = data
            .chunks(placement.width as usize)
            .map(|row| row.iter().map(|b| format!("{b:02x}")).collect())
            .collect();
        assert_eq!(hex, rows);
    }

    /// A rectangle two pixels wide at fractional edges: too narrow for
    /// `blitFatAntiRect`, filled by AAA into its mask.
    #[test]
    fn fractional_rect() {
        check(
            &[M(0.4, 0.3), L(1.7, 0.3), L(1.7, 6.8), L(0.4, 6.8), Z],
            (0.25, 0.0),
            (0, 7, 2, 7),
            &["43b6", "5af2", "5af2", "5af2", "5af2", "5af2", "43b6"],
        );
    }

    /// A rectangle under a pixel tall: `blitFatAntiRect`.
    #[test]
    fn thin_rect() {
        check(
            &[
                M(0.25, -0.4),
                L(12.6, -0.4),
                L(12.6, -1.1),
                L(0.25, -1.1),
                Z,
            ],
            (0.0, 0.0),
            (0, 0, 13, 2),
            &["7299999999999999999999995b", "1319191919191919191919190f"],
        );
    }

    /// A triangle (convex: `walk_convex_edges`).
    #[test]
    fn triangle() {
        check(
            &[M(1.0, 1.0), L(9.5, 2.25), L(4.3, 8.8), Z],
            (0.5, 0.25),
            (1, 10, 9, 9),
            &[
                "000000000000000000",
                "000000633c00000000",
                "000001d5ea15000000",
                "000048ffffc3050000",
                "0000b0ffffff980000",
                "001dfbffffffff6800",
                "0088fffffffffffa3c",
                "0aebfffffffee0ba78",
                "3e9a744f2906000000",
            ],
        );
    }

    /// A contour of quadratic curves and a line.
    #[test]
    fn quad_contour() {
        check(
            &[
                M(14.3, 8.0),
                Q(14.3, 14.3, 8.0, 14.3),
                Q(1.7, 14.3, 1.7, 8.0),
                Q(1.7, 1.7, 8.0, 1.7),
                L(11.2, 1.9),
                Q(14.3, 3.1, 14.3, 8.0),
                Z,
            ],
            (0.0, 0.0),
            (1, 15, 14, 14),
            &[
                "0000000000022c2c020000000000",
                "0000045fc6f8fffff8c65d040000",
                "0007d2ffffffffffffffffd00700",
                "0078ffffffffffffffffffff7800",
                "00efffffffffffffffffffffe700",
                "18ffffffffffffffffffffffff10",
                "40ffffffffffffffffffffffff38",
                "40ffffffffffffffffffffffff40",
                "18ffffffffffffffffffffffff28",
                "00f0fffffffffffffffffffff106",
                "0090ffffffffffffffffffffa800",
                "000cd5fffffffffffffffff52800",
                "00000786faffffffffffd33f0000",
                "00000000041e3537230f00000000",
            ],
        );
    }

    /// A square with a square hole wound the other way (`walk_edges`).
    #[test]
    fn hole() {
        check(
            &[
                M(0.0, 0.0),
                L(10.5, 0.0),
                L(10.5, 10.5),
                L(0.0, 10.5),
                Z,
                M(3.2, 3.2),
                L(3.2, 7.6),
                L(7.6, 7.6),
                L(7.6, 3.2),
                Z,
            ],
            (0.25, 0.0),
            (0, 11, 11, 11),
            &[
                "6080808080808080808060",
                "c0ffffffffffffffffffc0",
                "c0ffffffffffffffffffc0",
                "c0ffffb980808093ffffc0",
                "c0ffff7300000027ffffc0",
                "c0ffff7300000027ffffc0",
                "c0ffff7300000027ffffc0",
                "c0ffff954040405cffffc0",
                "c0ffffffffffffffffffc0",
                "c0ffffffffffffffffffc0",
                "c0ffffffffffffffffffc0",
            ],
        );
    }

    /// Wider than 32 pixels and not convex: Skia's safe run blitter, a row
    /// at a time.
    #[test]
    fn wide() {
        check(
            &[
                M(0.3, 0.2),
                L(44.7, 3.1),
                Q(30.0, 9.0, 44.2, 15.6),
                L(1.1, 12.4),
                Q(15.0, 6.5, 0.3, 0.2),
                Z,
            ],
            (0.75, 0.5),
            (1, 17, 45, 17),
            &[
                "000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
                "0000000000000000000000000000000000000000000000000000000000011022344557697b8d9eb0c2d4ba3300",
                "0000000000000000000000000000000017293b4d5f718294a6b8cadbedffffffffffffffffffffffe95f000000",
                "000b1d2f41536476889aacbdcfe1f3ffffffffffffffffffffffffffffffffffffffffffffffffb11200000000",
                "0053d3ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff75000000000000",
                "00000054e2ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff9a00000000000000",
                "000000000ea5ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff3000000000000000",
                "00000000000095ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff0800000000000000",
                "00000000000000d2ffffffffffffffffffffffffffffffffffffffffffffffffffffffffff4e00000000000000",
                "0000000000000085ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffdd16000000000000",
                "0000000000000095ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffd5220000000000",
                "00000000000015edffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7900000000",
                "000000000012d6ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffdb660600",
                "0000000033e0ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffefdfcfbfaf9f7b0a",
                "0000006fffffffffffffffffffffffffffffffffffecdccdbcad9d8d7d6e5e4e3d2e1e0e000000000000000000",
                "096de0fff9e9d9c9b9aa9a8a7a6a5a4a3b2b1b0b00000000000000000000000000000000000000000000000000",
                "26291a0a0000000000000000000000000000000000000000000000000000000000000000000000000000000000",
            ],
        );
    }

    /// Where coverage lies (its centre, y up from the baseline).
    fn centre(left: i32, top: i32, width: u32, data: &[u8]) -> (f32, f32) {
        let (mut x, mut y, mut sum) = (0., 0., 0.);
        for (i, &a) in data.iter().enumerate() {
            let (col, row) = ((i % width as usize) as f32, (i / width as usize) as f32);
            x += a as f32 * (left as f32 + col + 0.5);
            y += a as f32 * (top as f32 - row - 0.5);
            sum += a as f32;
        }
        (x / sum, y / sum)
    }

    /// A subpixel offset moves Skia's mask as it moves zeno's: right for x,
    /// up for y, both up from the baseline. (Their edges differ by a level
    /// here and there, Skia snapping edges to quarter pixels in y, so their
    /// centres differ by a few hundredths; a flipped offset would move one
    /// the other way by twice the offset.)
    #[test]
    fn an_offset_moves_the_mask_as_zenos() {
        let (points, verbs) = outline(&[
            M(14.3, 8.0),
            Q(14.3, 14.3, 8.0, 14.3),
            Q(1.7, 14.3, 1.7, 8.0),
            Q(1.7, 1.7, 8.0, 1.7),
            L(11.2, 1.9),
            Q(14.3, 3.1, 14.3, 8.0),
            Z,
        ]);
        let centres = |x: f32, y: f32| {
            let offset = Vector::new(x, y);
            let (p, data) = cosmic_text::skia_glyph_mask(&points, &verbs, offset);
            let skia = centre(p.left, p.top, p.width, &data);
            // As cosmic-text draws a glyph with zeno.
            let mut data = Vec::new();
            let p = Mask::new((&points[..], &verbs[..]))
                .format(Format::Alpha)
                .origin(Origin::BottomLeft)
                .offset(offset)
                .render_offset(offset)
                .inspect(|fmt, w, h| data.resize(fmt.buffer_size(w, h), 0))
                .render_into(&mut data[..], None);
            (skia, centre(p.left, p.top, p.width, &data))
        };
        let (skia_0, zeno_0) = centres(0., 0.);
        for (x, y) in [
            (0.25, 0.),
            (0., 0.25),
            (0.5, 0.5),
            (0.75, 0.75),
            (0., -0.4),
            (0.3, 1.6),
        ] {
            let (skia, zeno) = centres(x, y);
            let moved = (skia.0 - skia_0.0, skia.1 - skia_0.1);
            let zeno_moved = (zeno.0 - zeno_0.0, zeno.1 - zeno_0.1);
            assert!(
                (moved.0 - zeno_moved.0).abs() < 0.06 && (moved.1 - zeno_moved.1).abs() < 0.06,
                "at ({x}, {y}): Skia's moved {moved:?}, zeno's {zeno_moved:?}"
            );
            assert!(
                (skia.0 - zeno.0).abs() < 0.1 && (skia.1 - zeno.1).abs() < 0.1,
                "at ({x}, {y}): Skia's {skia:?}, zeno's {zeno:?}"
            );
        }
    }

    /// A contour after a close with no move of its own starts where the
    /// last one did (`SkPathBuilder`'s implicit move), and verbs past the
    /// points are dropped: masks as of the paths spelled out.
    #[test]
    fn an_implicit_move_and_points_run_short() {
        let mask = |points: &[Vector], verbs: &[Verb]| {
            let (p, data) = cosmic_text::skia_glyph_mask(points, verbs, Vector::new(0.25, 0.));
            ((p.left, p.top, p.width, p.height), data)
        };
        let square = [M(0.3, 0.2), L(6.1, 0.2), L(6.1, 6.4), L(0.3, 6.4), Z];
        let (points, mut verbs) = outline(&[&square[..], &[L(9.6, 0.2), L(9.6, 3.7), Z]].concat());
        let spelled = outline(&[&square[..], &[M(0.3, 0.2), L(9.6, 0.2), L(9.6, 3.7), Z]].concat());
        assert_eq!(mask(&points, &verbs), mask(&spelled.0, &spelled.1));
        verbs.extend([Verb::MoveTo, Verb::QuadTo]);
        assert_eq!(mask(&points, &verbs), mask(&spelled.0, &spelled.1));
        // A line with no point left: the path up to it.
        let short = &points[..points.len() - 1];
        let spelled = outline(&[&square[..], &[M(0.3, 0.2), L(9.6, 0.2)]].concat());
        assert_eq!(mask(short, &verbs[..7]), mask(&spelled.0, &spelled.1));
    }
}
/// A text's width as Blink lays it out (`zgx::text_layout::layout_width`).
pub(crate) use zgx::text_layout::layout_width;

/// A clamped or ellipsized text's width (`layout_width`): measured at each
/// width of its own, never held over a range, so within its room it is
/// Blink's as an unwrapped text's is; only a rounding past its room's edge
/// is left out.
pub(crate) fn clamped_width(width: f32, room: Option<f32>) -> f32 {
    let rounded = layout_width(width, None);
    match room {
        Some(room) if rounded > room => width,
        _ => rounded,
    }
}

/// The width and height `buffer`'s lines take.
fn runs_size(buffer: &Buffer) -> (f32, f32) {
    buffer.layout_runs().fold((0_f32, 0_f32), |(w, h), run| {
        (w.max(run.line_w), h.max(run.line_top + run.line_height))
    })
}

#[cfg(test)]
mod white_space_tests {
    use super::*;
    use zgx::text_layout::{FontFeatures, FontStyle, WhiteSpace};
    fn fonts() -> FontSystem {
        let mut db = cosmic_text::fontdb::Database::new();
        db.load_font_data(include_bytes!("../../zgx-desktop/assets/DejaVuSans.ttf").to_vec());
        FontSystem::new_with_locale_and_db("en-US".into(), db)
    }
    fn kept(white_space: WhiteSpace) -> FontStyle {
        FontStyle {
            features: FontFeatures::default().with_white_space(white_space),
            ..FontStyle::default()
        }
    }
    /// Each line's text and width.
    fn lines(text: &str, font: &FontStyle, width: Option<f32>) -> Vec<(String, f32)> {
        let mut fonts = fonts();
        let shaped = ShapedText::with_font(&mut fonts, text, 13., width, font);
        shaped
            .buffer
            .layout_runs()
            .map(|run| {
                let (start, end) = (
                    run.glyphs.first().map_or(0, |g| g.start),
                    run.glyphs.last().map_or(0, |g| g.end),
                );
                (run.text[start..end].to_string(), run.line_w)
            })
            .collect()
    }
    fn width(text: &str, font: &FontStyle) -> f32 {
        lines(text, font, None)
            .iter()
            .map(|(_, w)| *w)
            .fold(0., f32::max)
    }
    /// CSS's `white-space: normal` (`collapse`): a run of spaces, tabs and
    /// line breaks takes one space's room, and none at the text's start or
    /// end; the text stays one line. On main each is drawn as written.
    #[test]
    fn collapsed_white_space_takes_one_spaces_room() {
        let collapse = kept(WhiteSpace::Collapse);
        let one = width("one two", &FontStyle::default());
        for text in [
            "one   two",
            "one\ttwo",
            "one \n\t two",
            "  one two  ",
            "\none two\n",
        ] {
            let laid = lines(text, &collapse, None);
            assert_eq!(laid.len(), 1, "{text:?}: {laid:?}");
            assert!(
                (laid[0].1 - one).abs() < 0.01,
                "{text:?}: {laid:?}, not {one}"
            );
        }
        // Drawn as written without it.
        assert!(width("one   two", &FontStyle::default()) > one + 1.);
    }
    /// CSS's `pre-line` (`preserve-breaks`): its line breaks part its lines,
    /// and spaces collapse around them.
    #[test]
    fn preserved_breaks_keep_lines_and_collapse_spaces() {
        let laid = lines(
            "one   two  \n  three",
            &kept(WhiteSpace::PreserveBreaks),
            None,
        );
        let plain = FontStyle::default();
        assert_eq!(laid.len(), 2, "{laid:?}");
        assert!(
            (laid[0].1 - width("one two", &plain)).abs() < 0.01,
            "{laid:?}"
        );
        assert!(
            (laid[1].1 - width("three", &plain)).abs() < 0.01,
            "{laid:?}"
        );
    }
    /// CSS's `break-spaces`: spaces take room at a line's end and wrap to the
    /// next line's start, where zgx's own hang past the end. A run's first
    /// space stays with the word before it.
    #[test]
    fn broken_spaces_take_room_and_wrap() {
        let text = "aaaa     bbbb      cccc";
        let plain = FontStyle::default();
        let bbbb = width("aaaa     bbbb", &plain);
        // Room for "aaaa     bbbb" and its first space, not the rest.
        let room = width("aaaa     bbbb  ", &plain) - 0.5;
        let hanging = lines(text, &plain, Some(room));
        let broken = lines(text, &kept(WhiteSpace::BreakSpaces), Some(room));
        assert_eq!(hanging[0].0, "aaaa     bbbb ", "{hanging:?}");
        assert_eq!(broken[0].0, "aaaa     bbbb ", "{broken:?}");
        assert!(broken[0].1 > bbbb + 1., "its space takes room: {broken:?}");
        assert_eq!(broken[1].0, "     cccc", "the rest wrap: {broken:?}");
        let cccc = width("cccc", &plain);
        assert!(
            broken[1].1 > cccc + 4. * (width("a a", &plain) - width("aa", &plain)),
            "{broken:?}"
        );
    }
    /// Collapsed text keeps its own characters: a caret after the spaces of
    /// a run that collapses stands where one after the first does.
    #[test]
    fn carets_in_collapsed_white_space_keep_their_offsets() {
        let mut fonts = fonts();
        let text = "one   two";
        let shaped =
            ShapedText::with_font(&mut fonts, text, 13., None, &kept(WhiteSpace::Collapse));
        let x = |byte_index| {
            let cursor = TextCursor {
                byte_index,
                affinity: Affinity::Before,
            };
            shaped.caret(cursor).expect("a caret").x
        };
        assert!(x(4) > x(3) + 1., "the first space takes room");
        assert!(
            (x(6) - x(4)).abs() < 0.01,
            "the rest take none: {} {}",
            x(4),
            x(6)
        );
        assert!(x(7) > x(6) + 1., "{}", x(7));
    }
}

#[cfg(test)]
mod chrome_contrast_tables {
    use super::{ChromeText, chrome_contrast_table, scale255};

    /// Skia's `SkTMaskGamma_build_correcting_lut` for luminance class
    /// `class`: gamma `None` for sRGB's curve, else a power.
    fn skia_table(gamma: Option<f32>, contrast: f32, class: u8) -> [u8; 256] {
        // `SkColorSpaceLuminance`.
        let to_luma = |c: f32| match gamma {
            None if c <= 0.04045 => c / 12.92,
            None => ((c + 0.055) / 1.055).powf(2.4),
            Some(gamma) => c.powf(gamma),
        };
        let from_luma = |l: f32| match gamma {
            None if l <= 0.0031308 => l * 12.92,
            None => 1.055 * l.powf(1. / 2.4) - 0.055,
            Some(gamma) => l.powf(1. / gamma),
        };
        // `sk_float_round2int`.
        let round = |v: f32| (v + 0.5).floor().clamp(0., 255.) as u8;
        // The class's luminance, and the ground it is drawn against.
        let src = f32::from(scale255(class)) / 255.;
        let dst = 1. - src;
        let (lin_src, lin_dst) = (to_luma(src), to_luma(dst));
        let adjusted = contrast * lin_dst;
        let mut table = [0_u8; 256];
        for (a, out) in (0_u8..=255).zip(table.iter_mut()) {
            let raw = f32::from(a) / 255.;
            let srca = raw + (1. - raw) * adjusted * raw;
            *out = if (src - dst).abs() < 1. / 256. {
                round(255. * srca)
            } else {
                let lin_out = lin_src * srca + (1. - srca) * lin_dst;
                round(255. * (from_luma(lin_out) - dst) / (src - dst))
            };
        }
        table
    }

    #[test]
    fn the_tables_are_skias() {
        for class in 0..8 {
            assert_eq!(
                *chrome_contrast_table(class, ChromeText::Windows),
                skia_table(None, 1., class),
                "Windows, class {class}"
            );
            assert_eq!(
                *chrome_contrast_table(class, ChromeText::Linux),
                skia_table(Some(1.2), 0.2, class),
                "Linux, class {class}"
            );
        }
    }

    #[test]
    fn a_class_is_its_bits_through_a_byte() {
        assert_eq!(
            (0..8).map(scale255).collect::<Vec<_>>(),
            [0, 36, 73, 109, 146, 182, 219, 255]
        );
    }
}
