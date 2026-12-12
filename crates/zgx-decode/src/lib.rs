//! Bounded image decoding and SVG rasterization, independent of a GPU device:
//! zgx-gpu's (`zgx_gpu::assets`), and a page's, which has no renderer of
//! zgx's. And the files a picture made (`ui.render_canvas`) is written as,
//! the same bytes on the desktop and in a page.
use std::{fmt, io::Cursor, sync::Arc};
use zgx::image::ImageData;
const MAX_BYTES: usize = 64 * 1024 * 1024;
/// Why a picture didn't decode, in words.
#[derive(Debug)]
pub struct DecodeError(pub String);
impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
impl std::error::Error for DecodeError {}
/// A PNG or JPEG keeping its file (`ImageData::kept`): only its header is
/// read here; its pixels decode as `decode_image` does, off the main thread,
/// when it is drawn, at the size it is drawn, and go once a renderer has
/// them. The bytes are shared, not copied.
pub fn decode_image_kept(bytes: Arc<[u8]>) -> Result<Arc<ImageData>, DecodeError> {
    if bytes.len() > MAX_BYTES {
        return Err(DecodeError("encoded image exceeds 64 MiB".into()));
    }
    let reader = image::ImageReader::new(Cursor::new(&bytes[..]))
        .with_guessed_format()
        .map_err(|e| DecodeError(e.to_string()))?;
    let format = reader.format();
    let decodable = (cfg!(feature = "png") && format == Some(image::ImageFormat::Png))
        || (cfg!(feature = "jpeg") && format == Some(image::ImageFormat::Jpeg))
        || (cfg!(feature = "webp") && format == Some(image::ImageFormat::WebP));
    // Others (a GIF, a format left out) decode now, as they always did.
    if !decodable {
        return decode_image(&bytes);
    }
    #[cfg(feature = "jpeg")]
    if format == Some(image::ImageFormat::Jpeg) {
        let (width, height) = jpeg_size(&bytes)?;
        return ImageData::kept_scaled(width, height, bytes, redecode, redecode_scaled)
            .map(Arc::new)
            .map_err(|e| DecodeError(e.into()));
    }
    let (width, height) = decoder_of(reader, image::Limits::default())
        .map(|decoder| image::ImageDecoder::dimensions(&decoder))
        .map_err(|e| DecodeError(e.to_string()))?;
    if width > 8192 || height > 8192 || width as usize * height as usize * 4 > MAX_BYTES {
        return Err(DecodeError("decoded image exceeds 64 MiB".into()));
    }
    // An animated WebP plays as a GIF does: it keeps no file to decode as drawn.
    #[cfg(feature = "webp")]
    if format == Some(image::ImageFormat::WebP) && webp_is_animated(&bytes) {
        return decode_image(&bytes);
    }
    #[cfg(feature = "png")]
    if format == Some(image::ImageFormat::Png) {
        return ImageData::kept_scaled(width, height, bytes, redecode, png_scaled)
            .map(Arc::new)
            .map_err(|e| DecodeError(e.into()));
    }
    ImageData::kept(width, height, bytes, redecode)
        .map(Arc::new)
        .map_err(|e| DecodeError(e.into()))
}
/// Whether a WebP file holds an animation.
#[cfg(feature = "webp")]
fn webp_is_animated(bytes: &[u8]) -> bool {
    image::codecs::webp::WebPDecoder::new(Cursor::new(bytes)).is_ok_and(|d| d.has_animation())
}
/// An animated WebP's frames, composited, and how long each shows; it loops
/// for ever (the container's loop count isn't read).
#[cfg(feature = "webp")]
#[doc(hidden)]
pub fn decode_webp_animation(bytes: &[u8]) -> Result<Arc<zgx::animation::Animation>, DecodeError> {
    use image::AnimationDecoder;
    use zgx::animation::{Animation, Frame, LoopCount};
    if bytes.len() > MAX_BYTES {
        return Err(DecodeError("encoded WebP exceeds 64 MiB".into()));
    }
    let decoder = image::codecs::webp::WebPDecoder::new(Cursor::new(bytes))
        .map_err(|e| DecodeError(e.to_string()))?;
    let mut frames = Vec::new();
    let mut total = 0usize;
    for frame in decoder.into_frames() {
        let frame = frame.map_err(|e| DecodeError(e.to_string()))?;
        if frames.len() >= 4096 {
            return Err(DecodeError("WebP exceeds 4096 frames".into()));
        }
        let (numer, denom) = frame.delay().numer_denom_ms();
        let duration =
            std::time::Duration::from_secs_f64(f64::from(numer) / f64::from(denom.max(1)) / 1000.);
        let buffer = frame.into_buffer();
        let (width, height) = buffer.dimensions();
        total += buffer.as_raw().len();
        if total > 4 * MAX_BYTES {
            return Err(DecodeError("decoded WebP frames exceed 256 MiB".into()));
        }
        let image = ImageData::new(width, height, buffer.into_raw())
            .map(Arc::new)
            .map_err(|e| DecodeError(e.into()))?;
        frames.push(Frame { image, duration });
    }
    Animation::new(frames, LoopCount::Infinite)
        .map(Arc::new)
        .map_err(|e| DecodeError(e.into()))
}
/// A kept PNG's pixels at least `size`, read row by row and averaged in
/// whole blocks of `k` by `k` (the largest `k` that still covers `size`) as
/// they come: never decoded whole, so a photo drawn small holds a fraction
/// of its 48 MB. An interlaced one decodes whole, as its rows come out of
/// order.
#[cfg(feature = "png")]
fn png_scaled(bytes: &[u8], size: (u32, u32)) -> Result<(u32, u32, Arc<[u8]>), String> {
    use png::Transformations;
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(Transformations::EXPAND | Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let (width, height, interlaced) = {
        let info = reader.info();
        (info.width, info.height, info.interlaced)
    };
    if interlaced {
        return redecode(bytes).map(|pixels| (width, height, pixels));
    }
    let k = (1..=width.min(height))
        .rev()
        .find(|&k| width.div_ceil(k) >= size.0 && height.div_ceil(k) >= size.1)
        .unwrap_or(1);
    let (out_w, out_h) = (width.div_ceil(k) as usize, height.div_ceil(k) as usize);
    if out_w * out_h * 4 > MAX_BYTES {
        return Err("decoded image exceeds 64 MiB".into());
    }
    let channels = reader.output_color_type().0.samples();
    let mut out = vec![0u8; out_w * out_h * 4];
    let k = k as usize;
    let width_usize = width as usize;
    if k == 1 {
        let mut y = 0usize;
        while let Some(row) = reader.next_row().map_err(|e| e.to_string())? {
            let data = row.data();
            let dst = &mut out[y * out_w * 4..(y + 1) * out_w * 4];
            match channels {
                1 => {
                    let mut x = 0usize;
                    while x < width_usize {
                        let v = data[x];
                        let d = x * 4;
                        dst[d] = v;
                        dst[d + 1] = v;
                        dst[d + 2] = v;
                        dst[d + 3] = 255;
                        x += 1;
                    }
                }
                2 => {
                    let mut x = 0usize;
                    while x < width_usize {
                        let a = data[x * 2 + 1];
                        if a != 0 {
                            let v = data[x * 2];
                            let d = x * 4;
                            dst[d] = v;
                            dst[d + 1] = v;
                            dst[d + 2] = v;
                            dst[d + 3] = a;
                        }
                        x += 1;
                    }
                }
                3 => {
                    let mut x = 0usize;
                    while x < width_usize {
                        let s = x * 3;
                        let d = x * 4;
                        dst[d] = data[s];
                        dst[d + 1] = data[s + 1];
                        dst[d + 2] = data[s + 2];
                        dst[d + 3] = 255;
                        x += 1;
                    }
                }
                _ => {
                    dst.copy_from_slice(&data[..width_usize * 4]);
                    let mut d = 0usize;
                    while d < width_usize * 4 {
                        if dst[d + 3] == 0 {
                            dst[d] = 0;
                            dst[d + 1] = 0;
                            dst[d + 2] = 0;
                        }
                        d += 4;
                    }
                }
            }
            y += 1;
        }
        return Ok((out_w as u32, out_h as u32, out.into()));
    }
    // Alpha-weighted colour sums and alpha sums of the block row in progress.
    let mut sums = vec![[0u64; 4]; out_w];
    let mut rows_in_block = 0u64;
    let mut block_row = 0usize;
    let mut flush = |sums: &mut [[u64; 4]], rows: u64, block_row: usize| {
        let mut ox = 0usize;
        while ox < out_w {
            let sum = &mut sums[ox];
            let columns = (k.min(width_usize - ox * k)) as u64;
            let n = rows * columns;
            let at = (block_row * out_w + ox) * 4;
            if sum[3] > 0 {
                let half = sum[3] / 2;
                out[at] = ((sum[0] + half) / sum[3]) as u8;
                out[at + 1] = ((sum[1] + half) / sum[3]) as u8;
                out[at + 2] = ((sum[2] + half) / sum[3]) as u8;
                out[at + 3] = ((sum[3] + n / 2) / n) as u8;
            }
            *sum = [0; 4];
            ox += 1;
        }
    };
    let mut y = 0usize;
    while let Some(row) = reader.next_row().map_err(|e| e.to_string())? {
        let data = row.data();
        let mut ox = 0usize;
        let mut rem = k;
        match channels {
            1 => {
                let mut x = 0usize;
                while x < width_usize {
                    let v = data[x] as u64 * 255;
                    let sum = &mut sums[ox];
                    sum[0] += v;
                    sum[1] += v;
                    sum[2] += v;
                    sum[3] += 255;
                    rem -= 1;
                    if rem == 0 {
                        ox += 1;
                        rem = k;
                    }
                    x += 1;
                }
            }
            2 => {
                let mut x = 0usize;
                while x < width_usize {
                    let a = data[x * 2 + 1] as u64;
                    let v = data[x * 2] as u64 * a;
                    let sum = &mut sums[ox];
                    sum[0] += v;
                    sum[1] += v;
                    sum[2] += v;
                    sum[3] += a;
                    rem -= 1;
                    if rem == 0 {
                        ox += 1;
                        rem = k;
                    }
                    x += 1;
                }
            }
            3 => {
                let mut x = 0usize;
                while x < width_usize {
                    let s = x * 3;
                    let sum = &mut sums[ox];
                    sum[0] += data[s] as u64 * 255;
                    sum[1] += data[s + 1] as u64 * 255;
                    sum[2] += data[s + 2] as u64 * 255;
                    sum[3] += 255;
                    rem -= 1;
                    if rem == 0 {
                        ox += 1;
                        rem = k;
                    }
                    x += 1;
                }
            }
            _ => {
                let mut x = 0usize;
                while x < width_usize {
                    let s = x * 4;
                    let a = data[s + 3] as u64;
                    let sum = &mut sums[ox];
                    sum[0] += data[s] as u64 * a;
                    sum[1] += data[s + 1] as u64 * a;
                    sum[2] += data[s + 2] as u64 * a;
                    sum[3] += a;
                    rem -= 1;
                    if rem == 0 {
                        ox += 1;
                        rem = k;
                    }
                    x += 1;
                }
            }
        }
        y += 1;
        rows_in_block += 1;
        if y.is_multiple_of(k) || y == height as usize {
            flush(&mut sums, rows_in_block, block_row);
            rows_in_block = 0;
            block_row += 1;
        }
    }
    Ok((out_w as u32, out_h as u32, out.into()))
}
/// A kept JPEG's pixels at least `size`: decoded at the smallest of 1/8,
/// 1/4, 1/2 and whole that still covers it, never larger.
#[cfg(feature = "jpeg")]
fn redecode_scaled(bytes: &[u8], size: (u32, u32)) -> Result<(u32, u32, Arc<[u8]>), String> {
    let (width, height) = jpeg_size(bytes).map_err(|e| e.0)?;
    let scale = [8, 4, 2]
        .into_iter()
        .find(|&d| width.div_ceil(d) >= size.0 && height.div_ceil(d) >= size.1)
        .unwrap_or(1);
    jpeg(bytes, scale as u8).map_err(|e| e.0)
}
/// A JPEG's size, from its header.
#[cfg(feature = "jpeg")]
fn jpeg_size(bytes: &[u8]) -> Result<(u32, u32), DecodeError> {
    let mut decoder = jpeg_decoder(bytes);
    decoder
        .decode_headers()
        .map_err(|e| DecodeError(e.to_string()))?;
    let (width, height) = decoder
        .dimensions()
        .ok_or_else(|| DecodeError("JPEG without a size".into()))?;
    if width * height * 4 > MAX_BYTES {
        return Err(DecodeError("decoded image exceeds 64 MiB".into()));
    }
    Ok((width as u32, height as u32))
}
#[cfg(feature = "jpeg")]
fn jpeg_decoder(
    bytes: &[u8],
) -> zune_jpeg::JpegDecoder<zune_jpeg::zune_core::bytestream::ZCursor<&[u8]>> {
    use zune_jpeg::zune_core::options::DecoderOptions;
    let options = DecoderOptions::default()
        .set_max_width(8192)
        .set_max_height(8192);
    zune_jpeg::JpegDecoder::new_with_options(
        zune_jpeg::zune_core::bytestream::ZCursor::new(bytes),
        options,
    )
}
/// A JPEG decoded at 1/`scale` of its size (1, 2, 4 or 8), straight into its
/// final RGBA buffer, and that size.
#[cfg(feature = "jpeg")]
fn jpeg(bytes: &[u8], scale: u8) -> Result<(u32, u32, Arc<[u8]>), DecodeError> {
    use zune_jpeg::zune_core::colorspace::ColorSpace;
    let failed = |e: zune_jpeg::errors::DecodeErrors| DecodeError(e.to_string());
    let mut decoder = jpeg_decoder(bytes);
    decoder.set_scale(scale);
    decoder.decode_headers().map_err(failed)?;
    // Its own colours where RGB(A) or grey, RGB otherwise (YCbCr, CMYK,
    // YCCK), as `image` asks: the same pixels it made of them. (zune-jpeg's
    // CMYK to RGBA leaves alpha unset.)
    let colour = match decoder.input_colorspace() {
        Some(c @ (ColorSpace::RGB | ColorSpace::RGBA | ColorSpace::Luma | ColorSpace::LumaA)) => c,
        _ => ColorSpace::RGB,
    };
    decoder.set_options(decoder.options().jpeg_set_out_colorspace(colour));
    let (width, height) = decoder
        .dimensions()
        .ok_or_else(|| DecodeError("JPEG without a size".into()))?;
    let pixels = width * height;
    if pixels * 4 > MAX_BYTES {
        return Err(DecodeError("decoded image exceeds 64 MiB".into()));
    }
    // Decoded into the front of its final buffer, widened there.
    // SAFETY: Zeroed bytes are initialized `u8`s.
    let mut rgba = unsafe { Arc::<[u8]>::new_zeroed_slice(pixels * 4).assume_init() };
    let buffer = Arc::get_mut(&mut rgba).expect("a buffer just made");
    let channels = colour.num_components();
    decoder
        .decode_into(&mut buffer[..pixels * channels])
        .map_err(failed)?;
    widen(buffer, channels, pixels);
    Ok((width as u32, height as u32, rgba))
}
/// A kept file's pixels (`decode_image_kept`).
fn redecode(bytes: &[u8]) -> Result<Arc<[u8]>, String> {
    decode_image(bytes)
        .map(|image| image.pixels_arc())
        .map_err(|e| e.0)
}
/// Decode PNG/JPEG (or a GIF's first frame) into immutable, straight-alpha
/// RGBA8. No filesystem/network access.
///
/// The image is decoded into its final buffer, allocated once: 8-bit RGB,
/// grey and grey-with-alpha images decode into its front and widen to RGBA
/// in place, so a decode's peak is about the image itself, not the three
/// copies (decoder output, its RGBA form, `ImageData`'s) it once was.
pub fn decode_image(bytes: &[u8]) -> Result<Arc<ImageData>, DecodeError> {
    if bytes.len() > MAX_BYTES {
        return Err(DecodeError("encoded image exceeds 64 MiB".into()));
    }
    let reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| DecodeError(e.to_string()))?;
    match reader.format() {
        Some(image::ImageFormat::Png) if !cfg!(feature = "png") => {
            return Err(DecodeError(
                "PNG images need zgx-gpu's `png` feature".into(),
            ));
        }
        Some(image::ImageFormat::Jpeg) if !cfg!(feature = "jpeg") => {
            return Err(DecodeError(
                "JPEG images need zgx-gpu's `jpeg` feature".into(),
            ));
        }
        Some(image::ImageFormat::WebP) if !cfg!(feature = "webp") => {
            return Err(DecodeError(
                "WebP images need zgx-gpu's `webp` feature".into(),
            ));
        }
        #[cfg(feature = "webp")]
        Some(image::ImageFormat::WebP) if webp_is_animated(bytes) => {
            return decode_webp_animation(bytes)
                .map(|animation| Arc::new(ImageData::animated(animation)));
        }
        #[cfg(feature = "jpeg")]
        Some(image::ImageFormat::Jpeg) => {
            let (width, height, rgba) = jpeg(bytes, 1)?;
            return ImageData::new(width, height, rgba)
                .map(Arc::new)
                .map_err(|e| DecodeError(e.into()));
        }
        // A GIF through the `gif` crate (`image` reads none): its first
        // frame, composited as `decode_gif` composites them all, carrying
        // the rest, which an image view plays (`ImageData::animated`).
        Some(image::ImageFormat::Gif) if !cfg!(feature = "gif") => {
            return Err(DecodeError(
                "GIF images need zgx-gpu's `gif` feature".into(),
            ));
        }
        #[cfg(feature = "gif")]
        Some(image::ImageFormat::Gif) => {
            return decode_gif(bytes).map(|animation| Arc::new(ImageData::animated(animation)));
        }
        _ => {}
    }
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(MAX_BYTES as u64);
    let failed = |e: image::ImageError| DecodeError(e.to_string());
    let decoder = decoder_of(reader, limits).map_err(failed)?;
    use image::ImageDecoder;
    let (width, height) = decoder.dimensions();
    let pixels = width as usize * height as usize;
    if pixels * 4 > MAX_BYTES {
        return Err(DecodeError("decoded image exceeds 64 MiB".into()));
    }
    let channels = match decoder.color_type() {
        image::ColorType::Rgba8 => 4,
        image::ColorType::Rgb8 => 3,
        image::ColorType::La8 => 2,
        image::ColorType::L8 => 1,
        // Deeper or wider samples: as `image` converts them.
        _ => {
            let decoded = image::DynamicImage::from_decoder(decoder)
                .map_err(failed)?
                .into_rgba8();
            return ImageData::new(width, height, decoded.into_raw())
                .map(Arc::new)
                .map_err(|e| DecodeError(e.into()));
        }
    };
    // SAFETY: Zeroed bytes are initialized `u8`s.
    let mut rgba = unsafe { Arc::<[u8]>::new_zeroed_slice(pixels * 4).assume_init() };
    let buffer = Arc::get_mut(&mut rgba).expect("a buffer just made");
    decoder
        .read_image(&mut buffer[..pixels * channels])
        .map_err(failed)?;
    widen(buffer, channels, pixels);
    ImageData::new(width, height, rgba)
        .map(Arc::new)
        .map_err(|e| DecodeError(e.into()))
}
/// `reader`'s decoder, as `image`'s `ImageReader::into_decoder` makes it,
/// errors and all, for the formats that come to one here: a PNG and a still
/// WebP. JPEGs and GIFs decode apart (`jpeg`, `decode_gif`), so `image`'s
/// own JPEG decoder, a second zune-jpeg, which `into_decoder` would link
/// for a JPEG never sent to it, isn't in a binary (a page's 130 KB).
fn decoder_of(
    reader: image::ImageReader<Cursor<&[u8]>>,
    limits: image::Limits,
) -> image::ImageResult<Box<dyn image::ImageDecoder + '_>> {
    use image::{
        ImageDecoder, ImageError,
        error::{ImageFormatHint, UnsupportedError, UnsupportedErrorKind},
    };
    let format = reader.format();
    let decoder: image::ImageResult<Box<dyn ImageDecoder>> = match format {
        #[cfg(feature = "png")]
        Some(image::ImageFormat::Png) => Ok(Box::new(image::codecs::png::PngDecoder::with_limits(
            reader.into_inner(),
            limits.clone(),
        )?)),
        #[cfg(feature = "webp")]
        Some(image::ImageFormat::WebP) => Ok(Box::new(image::codecs::webp::WebPDecoder::new(
            reader.into_inner(),
        )?)),
        Some(format) => Err(ImageError::Unsupported(
            ImageFormatHint::Exact(format).into(),
        )),
        None => Err(ImageError::Unsupported(
            UnsupportedError::from_format_and_kind(
                ImageFormatHint::Unknown,
                UnsupportedErrorKind::Format(ImageFormatHint::Unknown),
            ),
        )),
    };
    let mut decoder = decoder?;
    decoder.set_limits(limits)?;
    Ok(decoder)
}
/// `pixels` pixels of `channels` bytes each (RGB, grey with alpha, grey) at
/// the front of `buffer`, widened in place to RGBA, last first: a pixel's
/// four bytes never reach a narrower pixel not yet read.
fn widen(buffer: &mut [u8], channels: usize, pixels: usize) {
    if channels == 4 {
        return;
    }
    for i in (0..pixels).rev() {
        let at = i * channels;
        let rgba = match channels {
            3 => [buffer[at], buffer[at + 1], buffer[at + 2], 255],
            2 => [buffer[at], buffer[at], buffer[at], buffer[at + 1]],
            _ => [buffer[at], buffer[at], buffer[at], 255],
        };
        buffer[i * 4..i * 4 + 4].copy_from_slice(&rgba);
    }
}
/// Rasterize an SVG at the requested physical size. External resources are disabled.
/// SVG text needs conversion to outlines; the lightweight SVG dependency disables fonts.
pub fn decode_svg(bytes: &[u8], width: u32, height: u32) -> Result<Arc<ImageData>, DecodeError> {
    decode_svg_in(bytes, width, height, None, None)
}
/// [`decode_svg`] with `currentColor` painting `color` (black when `None`),
/// drawn into `viewport` (a view's box, in points: its document's viewport,
/// as an image's box is a page's) scaled to `width` by `height`. Without a
/// viewport, the document's own size is fitted whole (`contain`).
#[doc(hidden)]
pub fn decode_svg_in(
    bytes: &[u8],
    width: u32,
    height: u32,
    color: Option<zgx::scene::Color>,
    viewport: Option<(f32, f32)>,
) -> Result<Arc<ImageData>, DecodeError> {
    if bytes.len() > 4 * 1024 * 1024
        || width == 0
        || height == 0
        || (u64::from(width) * u64::from(height))
            .checked_mul(4)
            .is_none_or(|bytes| bytes > MAX_BYTES as u64)
    {
        return Err(DecodeError("SVG input or output exceeds bounds".into()));
    }
    let mut pixmap = tiny_skia::Pixmap::new(width, height)
        .ok_or_else(|| DecodeError("SVG image allocation failed".into()))?;
    // A raster where an SVG was asked for (a URL that serves either): drawn
    // as that picture, fitted as an SVG is.
    if image::guess_format(bytes).is_ok() {
        let image = decode_image(bytes)?;
        let mut source = tiny_skia::Pixmap::new(image.width(), image.height())
            .ok_or_else(|| DecodeError("SVG image allocation failed".into()))?;
        for (to, from) in source
            .pixels_mut()
            .iter_mut()
            .zip(image.pixels().as_chunks::<4>().0)
        {
            *to = tiny_skia::ColorU8::from_rgba(from[0], from[1], from[2], from[3]).premultiply();
        }
        pixmap.draw_pixmap(
            0,
            0,
            source.as_ref(),
            &tiny_skia::PixmapPaint {
                quality: tiny_skia::FilterQuality::Bicubic,
                ..Default::default()
            },
            contain(image.width() as f32, image.height() as f32, width, height),
            None,
        );
    } else {
        render_svg(bytes, width, height, color, viewport, &mut pixmap)?;
    }
    let mut pixels = pixmap.take();
    for p in pixels.as_chunks_mut::<4>().0 {
        let alpha = p[3] as u32;
        if alpha > 0 {
            for c in &mut p[..3] {
                *c = (u32::from(*c) * 255 + alpha / 2)
                    .checked_div(alpha)
                    .unwrap_or(0)
                    .min(255) as u8;
            }
        }
    }
    ImageData::new(width, height, pixels)
        .map(Arc::new)
        .map_err(|e| DecodeError(e.into()))
}

/// A picture `w` by `h` scaled to fit `width` by `height` whole, centred,
/// keeping its proportions: an SVG's default `preserveAspectRatio`
/// (`xMidYMid meet`), so a wide mark in a square box is not squeezed.
fn contain(w: f32, h: f32, width: u32, height: u32) -> tiny_skia::Transform {
    let scale = (width as f32 / w).min(height as f32 / h);
    tiny_skia::Transform::from_row(
        scale,
        0.,
        0.,
        scale,
        (width as f32 - w * scale) / 2.,
        (height as f32 - h * scale) / 2.,
    )
}

/// An SVG document drawn into `pixmap`, its `currentColor` painting
/// `color`: in `viewport` scaled to the pixmap, or fitted to it
/// (`contain`) without one.
#[cfg(feature = "svg")]
fn render_svg(
    bytes: &[u8],
    width: u32,
    height: u32,
    color: Option<zgx::scene::Color>,
    viewport: Option<(f32, f32)>,
    pixmap: &mut tiny_skia::Pixmap,
) -> Result<(), DecodeError> {
    let mut options = resvg::usvg::Options::default();
    let mut resolvers = resvg::usvg::Resolvers::default();
    resolvers.image_href.resolve_string = Box::new(|_, _, _| None);
    // As the colour a page's inline `<svg>` inherits: usvg reads this sheet
    // before the document's own, whose rules win.
    options.style_sheet = color.map(|c| {
        format!(
            "svg{{color:rgba({},{},{},{})}}",
            c.0,
            c.1,
            c.2,
            f32::from(c.3) / 255.
        )
    });
    // As Blink draws an SVG image: the box is its viewport, which the
    // root's `viewBox` fits by its `preserveAspectRatio` (and a root with a
    // size but no `viewBox` stretches to).
    options.viewport = viewport.and_then(|(w, h)| resvg::usvg::Size::from_wh(w, h));
    let tree = resvg::usvg::Tree::from_data(bytes, &options, &resolvers)
        .map_err(|e| DecodeError(e.to_string()))?;
    let transform = match options.viewport {
        Some(_) => tiny_skia::Transform::from_scale(
            width as f32 / tree.size().width(),
            height as f32 / tree.size().height(),
        ),
        None => contain(tree.size().width(), tree.size().height(), width, height),
    };
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    Ok(())
}
#[cfg(not(feature = "svg"))]
fn render_svg(
    _: &[u8],
    _: u32,
    _: u32,
    _: Option<zgx::scene::Color>,
    _: Option<(f32, f32)>,
    _: &mut tiny_skia::Pixmap,
) -> Result<(), DecodeError> {
    Err(DecodeError(
        "SVG images need zgx-gpu's `svg` feature".into(),
    ))
}

/// Decode a GIF's frames, compositing offsets and Keep/Background/Previous
/// disposal into full straight-alpha frames. Background disposal is
/// transparent, matching GUI image compositing rather than filling the
/// window with GIF palette background. Absent looping extension plays once;
/// finite repetitions add to the initial play. Zero-delay GIF frames use
/// 100 ms; other delays floor at 10 ms.
///
/// Frames that fit `GIF_KEPT` between them are kept, decoded once. A larger
/// GIF (long, or large) keeps its file and its first frame: the rest are
/// decoded as they come (`Animation::streamed`), one frame and the canvas
/// held, so a GIF of hundreds of megabytes of frames holds a few of them.
#[cfg(feature = "gif")]
pub fn decode_gif(bytes: &[u8]) -> Result<Arc<zgx::animation::Animation>, DecodeError> {
    decode_gif_shared(Arc::from(bytes))
}
/// The decoded frames a GIF keeps at most (`decode_gif`): past it, they
/// stream. A small looping GIF (a spinner, an emoji) is decoded once and
/// costs nothing to play; a long one costs a frame's decode as each comes.
#[cfg(feature = "gif")]
pub const GIF_KEPT: usize = 4 << 20;
/// `decode_gif`, its file shared with the stream that decodes it as it plays.
#[cfg(feature = "gif")]
pub fn decode_gif_shared(bytes: Arc<[u8]>) -> Result<Arc<zgx::animation::Animation>, DecodeError> {
    decode_gif_keeping(bytes, GIF_KEPT)
}
/// `decode_gif_shared`, keeping decoded frames up to `keep` bytes between
/// them (`GIF_KEPT`): for tests of either way.
#[cfg(feature = "gif")]
#[doc(hidden)]
pub fn decode_gif_keeping(
    bytes: Arc<[u8]>,
    keep: usize,
) -> Result<Arc<zgx::animation::Animation>, DecodeError> {
    use zgx::animation::{Animation, Frame};
    if bytes.len() > MAX_BYTES {
        return Err(DecodeError("encoded GIF exceeds 64 MiB".into()));
    }
    let mut gif = GifFrames::new(bytes.clone())?;
    let mut kept: Vec<Frame> = Vec::new();
    let mut durations = Vec::new();
    let mut first = None;
    let mut keeping = true;
    while let Some((image, duration)) = gif.next_frame()? {
        if durations.len() >= 4096 {
            return Err(DecodeError("GIF exceeds 4096 frames".into()));
        }
        durations.push(duration);
        if first.is_none() {
            first = Some(image.clone());
        }
        keeping &= (durations.len() as u64) * gif.length() <= keep as u64;
        match keeping {
            true => kept.push(Frame { image, duration }),
            false => kept.clear(),
        }
    }
    let first = first.ok_or_else(|| DecodeError("GIF has no frames".into()))?;
    let loops = gif.loops();
    let animation = match keeping {
        true => Animation::new(kept, loops),
        false => Animation::streamed(
            first,
            durations,
            loops,
            Box::new(GifStream {
                bytes,
                frames: None,
            }),
        ),
    };
    animation.map(Arc::new).map_err(|e| DecodeError(e.into()))
}
/// A GIF's frames in order, each composited over the canvas the last left.
#[cfg(feature = "gif")]
struct GifFrames {
    decoder: gif::Decoder<Cursor<Arc<[u8]>>>,
    width: u32,
    height: u32,
    canvas: Vec<u8>,
}
#[cfg(feature = "gif")]
impl GifFrames {
    fn new(bytes: Arc<[u8]>) -> Result<Self, DecodeError> {
        let mut options = gif::DecodeOptions::new();
        options.set_color_output(gif::ColorOutput::RGBA);
        options.check_frame_consistency(true);
        options.set_memory_limit(gif::MemoryLimit::Bytes(
            std::num::NonZeroU64::new(MAX_BYTES as u64).unwrap(),
        ));
        let decoder = options
            .read_info(Cursor::new(bytes))
            .map_err(|e| DecodeError(e.to_string()))?;
        let (width, height) = (u32::from(decoder.width()), u32::from(decoder.height()));
        let length = u64::from(width) * u64::from(height) * 4;
        if length == 0 || length > MAX_BYTES as u64 {
            return Err(DecodeError("GIF canvas exceeds 64 MiB".into()));
        }
        Ok(Self {
            decoder,
            width,
            height,
            canvas: vec![0u8; length as usize],
        })
    }
    /// A frame's bytes.
    fn length(&self) -> u64 {
        self.canvas.len() as u64
    }
    fn loops(&self) -> zgx::animation::LoopCount {
        use zgx::animation::LoopCount;
        match self.decoder.repeat() {
            gif::Repeat::Infinite => LoopCount::Infinite,
            gif::Repeat::Finite(repeats) => {
                LoopCount::Finite(std::num::NonZeroU32::new(u32::from(repeats) + 1).unwrap())
            }
        }
    }
    /// The next frame, composited, and how long it shows.
    fn next_frame(&mut self) -> Result<Option<(Arc<ImageData>, std::time::Duration)>, DecodeError> {
        let width = self.width as usize;
        let Some(frame) = self
            .decoder
            .read_next_frame()
            .map_err(|e| DecodeError(e.to_string()))?
        else {
            return Ok(None);
        };
        let canvas = &mut self.canvas;
        let previous = (frame.dispose == gif::DisposalMethod::Previous).then(|| canvas.clone());
        let (fw, fh, left, top) = (
            usize::from(frame.width),
            usize::from(frame.height),
            usize::from(frame.left),
            usize::from(frame.top),
        );
        for y in 0..fh {
            for x in 0..fw {
                let source = 4 * (y * fw + x);
                let destination = 4 * ((top + y) * width + left + x);
                if frame.buffer[source + 3] > 0 {
                    canvas[destination..destination + 4]
                        .copy_from_slice(&frame.buffer[source..source + 4]);
                }
            }
        }
        let image = Arc::new(
            ImageData::new(self.width, self.height, canvas.clone())
                .map_err(|e| DecodeError(e.into()))?,
        );
        let delay = if frame.delay == 0 {
            100
        } else {
            u64::from(frame.delay) * 10
        };
        match frame.dispose {
            gif::DisposalMethod::Background => {
                for y in 0..fh {
                    let start = 4 * ((top + y) * width + left);
                    canvas[start..start + 4 * fw].fill(0);
                }
            }
            gif::DisposalMethod::Previous => *canvas = previous.unwrap(),
            _ => {}
        }
        Ok(Some((image, std::time::Duration::from_millis(delay))))
    }
}
/// A streamed GIF's frames (`Animation::streamed`), decoded from its file
/// again from the start as it loops.
#[cfg(feature = "gif")]
struct GifStream {
    bytes: Arc<[u8]>,
    frames: Option<GifFrames>,
}
#[cfg(feature = "gif")]
impl zgx::animation::FrameStream for GifStream {
    fn restart(&mut self) -> Result<(), String> {
        // The last decoder and canvas go first: not two of each at once.
        self.frames = None;
        self.frames = Some(GifFrames::new(self.bytes.clone()).map_err(|e| e.0)?);
        Ok(())
    }
    fn next(&mut self) -> Option<Arc<ImageData>> {
        if self.frames.is_none() {
            self.restart().ok()?;
        }
        let frames = self.frames.as_mut()?;
        frames.next_frame().ok().flatten().map(|(image, _)| image)
    }
    fn bytes(&self) -> usize {
        self.bytes.len() + self.frames.as_ref().map_or(0, |f| f.canvas.len())
    }
}
/// A GIF's frames: none without zgx-gpu's `gif` feature, an error saying so.
#[cfg(not(feature = "gif"))]
pub fn decode_gif(_: &[u8]) -> Result<Arc<zgx::animation::Animation>, DecodeError> {
    Err(DecodeError(
        "GIF images need zgx-gpu's `gif` feature".into(),
    ))
}

/// The most a picture (`ui.render_canvas`) may take: 32 MiB of pixels.
#[doc(hidden)]
pub const PICTURE_BUDGET: usize = 32 * 1024 * 1024;
/// The most a picture written to a file may take: 256 MiB of pixels, 8192
/// by 8192 or a 1440 by 900 screen at 4x.
#[doc(hidden)]
pub const FILE_BUDGET: usize = 256 * 1024 * 1024;
/// `image` (straight RGBA) as a JPEG file's bytes at `quality` (1 to 100).
/// JPEG keeps no transparency: what's see-through is laid over white.
#[doc(hidden)]
#[cfg(feature = "jpeg")]
pub fn encode_jpeg(image: &ImageData, quality: u8) -> Result<Vec<u8>, DecodeError> {
    let mut rgb = Vec::with_capacity(image.pixels().len() / 4 * 3);
    for px in image.pixels().as_chunks::<4>().0 {
        let a = u32::from(px[3]);
        for &c in &px[..3] {
            rgb.push(((u32::from(c) * a + 255 * (255 - a) + 127) / 255) as u8);
        }
    }
    let mut bytes = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, quality.clamp(1, 100))
        .encode(
            &rgb,
            image.width(),
            image.height(),
            image::ExtendedColorType::Rgb8,
        )
        .map_err(|e| DecodeError(e.to_string()))?;
    Ok(bytes)
}
/// `image` as a WebP file's bytes, lossless (8-bit RGBA).
#[doc(hidden)]
#[cfg(feature = "webp")]
pub fn encode_webp(image: &ImageData) -> Result<Vec<u8>, DecodeError> {
    use image::ImageEncoder;
    let mut bytes = Vec::new();
    image::codecs::webp::WebPEncoder::new_lossless(&mut bytes)
        .write_image(
            image.pixels(),
            image.width(),
            image.height(),
            image::ExtendedColorType::Rgba8,
        )
        .map_err(|e| DecodeError(e.to_string()))?;
    Ok(bytes)
}
/// `image` as a PNG file's bytes (8-bit RGBA).
#[doc(hidden)]
#[cfg(feature = "png")]
pub fn encode_png(image: &ImageData) -> Result<Vec<u8>, DecodeError> {
    use image::ImageEncoder;
    let mut bytes = Vec::new();
    image::codecs::png::PngEncoder::new(&mut bytes)
        .write_image(
            image.pixels(),
            image.width(),
            image.height(),
            image::ExtendedColorType::Rgba8,
        )
        .map_err(|e| DecodeError(e.to_string()))?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    /// An SVG in a box of other proportions keeps its own, centred: a 2:1
    /// mark in a square box fills its width and half its height.
    #[cfg(feature = "svg")]
    #[test]
    fn an_svg_keeps_its_proportions_in_a_box_of_others() {
        let wide = br#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="12" viewBox="0 0 2 1"><rect width="2" height="1"/></svg>"#;
        let image = super::decode_svg(wide, 8, 8).unwrap();
        let alpha = |x: usize, y: usize| image.pixels()[(y * 8 + x) * 4 + 3];
        for x in 0..8 {
            assert_eq!(
                [alpha(x, 1), alpha(x, 2), alpha(x, 5), alpha(x, 6)],
                [0, 255, 255, 0]
            );
        }
        let tall = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1 2"><rect width="1" height="2"/></svg>"#;
        let image = super::decode_svg(tall, 8, 8).unwrap();
        let alpha = |x: usize, y: usize| image.pixels()[(y * 8 + x) * 4 + 3];
        for y in 0..8 {
            assert_eq!(
                [alpha(1, y), alpha(2, y), alpha(5, y), alpha(6, y)],
                [0, 255, 255, 0]
            );
        }
    }
    /// A pattern's tile repeats at its own size, a fraction of a pixel
    /// included, as in Chrome: 7.5-pixel tiles put a square at 15, not 16.
    #[cfg(feature = "svg")]
    #[test]
    fn a_pattern_repeats_at_its_fractional_tile() {
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="30" height="4"><pattern id="p" patternUnits="userSpaceOnUse" width="7.5" height="4"><rect width="3.75" height="4"/></pattern><rect width="30" height="4" fill="url(#p)"/></svg>"#;
        let image = super::decode_svg(svg, 30, 4).unwrap();
        // Covered or not (the tile is resampled: an edge pixel is nearly so).
        let inked = |x: usize| image.pixels()[(2 * 30 + x) * 4 + 3] > 200;
        assert_eq!(
            [1, 5, 8, 15, 19, 23].map(inked),
            [true, false, true, true, false, true]
        );
    }
    /// A pattern placed half a pixel over is drawn half a pixel over, as
    /// Chrome samples it, not snapped to the pixel before.
    #[cfg(feature = "svg")]
    #[test]
    fn a_pattern_keeps_its_fractional_phase() {
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="2"><pattern id="p" patternUnits="userSpaceOnUse" x="0.5" width="10" height="2"><rect width="5" height="2"/></pattern><rect width="20" height="2" fill="url(#p)"/></svg>"#;
        let image = super::decode_svg(svg, 20, 2).unwrap();
        // Ink from 0.5 to 5.5 (and 10.5 to 15.5): its end pixels half covered.
        let alpha = |x: usize| image.pixels()[(20 + x) * 4 + 3];
        let half = |a: u8| (100..156).contains(&a);
        assert!(
            half(alpha(0)) && alpha(3) == 255 && half(alpha(5)) && alpha(8) == 0,
            "{:?}",
            [0, 3, 5, 8].map(alpha)
        );
        assert!(half(alpha(10)) && half(alpha(15)));
    }
    /// A non-scaling stroke keeps its width under its group's scale, as in
    /// Chrome: one pixel wide under `scale(4)`, not four.
    #[cfg(feature = "svg")]
    #[test]
    fn a_non_scaling_stroke_keeps_its_width_under_a_scale() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"><g transform="scale(4)"><path d="M0 1.125H5" stroke="#000" vector-effect="non-scaling-stroke"/></g></svg>"##;
        let image = super::decode_svg(svg, 20, 10).unwrap();
        // The line's centre is at 4.5: one row, the 4th, whole.
        let alpha = |y: usize| image.pixels()[(y * 20 + 10) * 4 + 3];
        assert_eq!([3, 4, 5].map(alpha), [0, 255, 0]);
    }
    /// A radial gradient's focal radius (`fr`): the first stop fills the
    /// circle it bounds.
    #[cfg(feature = "svg")]
    #[test]
    fn a_radial_gradient_keeps_its_focal_radius() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20"><radialGradient id="g" fr="0.4" r="0.5"><stop offset="0" stop-color="#f00"/><stop offset="1" stop-color="#00f"/></radialGradient><rect width="20" height="20" fill="url(#g)"/></svg>"##;
        let image = super::decode_svg(svg, 20, 20).unwrap();
        // Six pixels right of the centre: inside the focal circle (8).
        let p = &image.pixels()[(10 * 20 + 16) * 4..][..4];
        assert_eq!(p, [255, 0, 0, 255]);
    }
    /// A format left out fails to decode, with an error naming the feature
    /// that brings it back.
    #[cfg(not(all(feature = "svg", feature = "png", feature = "gif")))]
    #[test]
    fn a_format_left_out_names_its_feature() {
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"/>"#;
        let png = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0];
        for (left_out, error) in [
            (!cfg!(feature = "svg"), super::decode_svg(svg, 4, 4).err()),
            (!cfg!(feature = "png"), super::decode_image(&png).err()),
            (!cfg!(feature = "gif"), super::decode_gif(b"GIF89a").err()),
        ] {
            if left_out {
                let error = error.expect("an error").0;
                assert!(error.contains("feature"), "{error}");
            }
        }
    }
}
