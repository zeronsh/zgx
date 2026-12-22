//! Bitmap scaling.

#![allow(dead_code)]

use alloc::vec::Vec;
#[cfg(feature = "libm")]
use core_maths::CoreFloat;

mod png;

/// Decodes a PNG image.
pub fn decode_png(data: &[u8], scratch: &mut Vec<u8>, target: &mut [u8]) -> Option<(u32, u32)> {
    png::decode(data, scratch, target)
        .map(|(w, h, _)| (w, h))
        .ok()
}

pub fn blit(
    mask: &[u8],
    mask_width: u32,
    mask_height: u32,
    x: i32,
    y: i32,
    color: [u8; 4],
    target: &mut [u8],
    target_width: u32,
    target_height: u32,
) {
    if mask_width == 0 || mask_height == 0 || target_width == 0 || target_height == 0 {
        return;
    }
    let source_width = mask_width as usize;
    let source_height = mask_height as usize;
    let dest_width = target_width as usize;
    let dest_height = target_height as usize;
    let source_x = if x < 0 { -x as usize } else { 0 };
    let source_y = if y < 0 { -y as usize } else { 0 };
    if source_x >= source_width || source_y >= source_height {
        return;
    }
    let dest_x = if x < 0 { 0 } else { x as usize };
    let dest_y = if y < 0 { 0 } else { y as usize };
    if dest_x >= dest_width || dest_y >= dest_height {
        return;
    }
    let source_end_x = (source_width).min(dest_width - dest_x + source_x);
    let source_end_y = (source_height).min(dest_height - dest_y + source_y);
    let source_columns = source_y..source_end_y;
    let source_rows = source_x..source_end_x;
    let dest_pitch = target_width as usize * 4;
    let color_a = color[3] as u32;
    // zgx: products of two 0-255 values divided by 255, rounded: a shift by 8
    // divided by 256, so a layer fully covered in an opaque colour came out
    // 254, and composited over nothing 253: no colour glyph was opaque.
    let div255 = |x: u32| (x + 128 + ((x + 128) >> 8)) >> 8;
    let mut dy = dest_y;
    for sy in source_columns {
        let src_row = &mask[sy * mask_width as usize..];
        let dst_row = &mut target[dy * dest_pitch..];
        dy += 1;
        let mut dx = dest_x * 4;
        for sx in source_rows.clone() {
            let a = div255(src_row[sx] as u32 * color_a);
            if a >= 255 {
                dst_row[dx + 3] = 255;
                dst_row[dx..(dx + 3)].copy_from_slice(&color[..3]);
                dst_row[dx + 3] = 255;
            } else if a != 0 {
                let inverse_a = 255 - a;
                for i in 0..3 {
                    let d = dst_row[dx + i] as u32;
                    let c = div255((inverse_a * d) + (a * color[i] as u32));
                    dst_row[dx + i] = c as u8;
                }
                let d = dst_row[dx + 3] as u32;
                let c = div255((inverse_a * d) + a * 255);
                dst_row[dx + 3] = c as u8;
            }
            dx += 4;
        }
    }
}

#[derive(Copy, Clone, PartialEq)]
pub enum Filter {
    Nearest,
    Bilinear,
    Bicubic,
    Mitchell,
    Lanczos3,
    Gaussian,
}

pub fn resize(
    image: &[u8],
    width: u32,
    height: u32,
    channels: u32,
    target: &mut [u8],
    target_width: u32,
    target_height: u32,
    filter: Filter,
    scratch: Option<&mut Vec<u8>>,
) -> bool {
    if target_width == 0 || target_height == 0 {
        return true;
    }
    let mut tmp = Vec::new();
    let scratch = if let Some(scratch) = scratch {
        scratch
    } else {
        &mut tmp
    };
    let image_size = (width * height * channels) as usize;
    if image.len() < image_size {
        return false;
    }
    let target_size = (target_width * target_height * channels) as usize;
    if target.len() < target_size {
        return false;
    }
    let scratch_size = (target_width * height * channels) as usize;
    scratch.resize(scratch_size, 0);
    use Filter::*;
    match filter {
        Nearest => resample(
            image,
            width,
            height,
            channels,
            target,
            target_width,
            target_height,
            scratch,
            0.,
            &nearest,
        ),
        Bilinear => resample(
            image,
            width,
            height,
            channels,
            target,
            target_width,
            target_height,
            scratch,
            1.,
            &bilinear,
        ),
        Bicubic => resample(
            image,
            width,
            height,
            channels,
            target,
            target_width,
            target_height,
            scratch,
            2.,
            &bicubic,
        ),
        Mitchell => resample(
            image,
            width,
            height,
            channels,
            target,
            target_width,
            target_height,
            scratch,
            2.,
            &mitchell,
        ),
        Lanczos3 => resample(
            image,
            width,
            height,
            channels,
            target,
            target_width,
            target_height,
            scratch,
            3.,
            &lanczos3,
        ),
        Gaussian => resample(
            image,
            width,
            height,
            channels,
            target,
            target_width,
            target_height,
            scratch,
            3.,
            &|x| gaussian(x, 0.5),
        ),
    }
}

fn resample<Filter>(
    image: &[u8],
    width: u32,
    height: u32,
    channels: u32,
    target: &mut [u8],
    target_width: u32,
    target_height: u32,
    scratch: &mut [u8],
    support: f32,
    filter: &Filter,
) -> bool
where
    Filter: Fn(f32) -> f32,
{
    let tmp_width = target_width;
    let tmp_height = height;
    let s = 1. / 255.;
    if channels == 1 {
        sample_dir(
            &|x, y| [0., 0., 0., image[(y * width + x) as usize] as f32 * s],
            width,
            height,
            target_width,
            filter,
            support,
            &mut |x, y, p| scratch[(y * tmp_width + x) as usize] = (p[3] * 255.) as u8,
        );
        sample_dir(
            &|y, x| [0., 0., 0., scratch[(y * tmp_width + x) as usize] as f32 * s],
            tmp_height,
            tmp_width,
            target_height,
            filter,
            support,
            &mut |y, x, p| target[(y * target_width + x) as usize] = (p[3] * 255.) as u8,
        );
        true
    } else if channels == 4 {
        sample_dir(
            &|x, y| {
                let row = (y * width * channels + x * channels) as usize;
                [
                    image[row] as f32 * s,
                    image[row + 1] as f32 * s,
                    image[row + 2] as f32 * s,
                    image[row + 3] as f32 * s,
                ]
            },
            width,
            height,
            target_width,
            filter,
            support,
            &mut |x, y, p| {
                let row = (y * target_width * channels + x * channels) as usize;
                scratch[row] = (p[0] * 255.) as u8;
                scratch[row + 1] = (p[1] * 255.) as u8;
                scratch[row + 2] = (p[2] * 255.) as u8;
                scratch[row + 3] = (p[3] * 255.) as u8;
            },
        );
        sample_dir(
            &|y, x| {
                let row = (y * tmp_width * channels + x * channels) as usize;
                [
                    scratch[row] as f32 * s,
                    scratch[row + 1] as f32 * s,
                    scratch[row + 2] as f32 * s,
                    scratch[row + 3] as f32 * s,
                ]
            },
            tmp_height,
            tmp_width,
            target_height,
            filter,
            support,
            &mut |y, x, p| {
                let row = (y * target_width * channels + x * channels) as usize;
                target[row] = (p[0] * 255.) as u8;
                target[row + 1] = (p[1] * 255.) as u8;
                target[row + 2] = (p[2] * 255.) as u8;
                target[row + 3] = (p[3] * 255.) as u8;
            },
        );
        true
    } else {
        false
    }
}

fn sample_dir<Input, Output, Filter>(
    input: &Input,
    width: u32,
    height: u32,
    new_width: u32,
    filter: &Filter,
    support: f32,
    output: &mut Output,
) where
    Input: Fn(u32, u32) -> [f32; 4],
    Output: FnMut(u32, u32, &[f32; 4]),
    Filter: Fn(f32) -> f32,
{
    const MAX_WEIGHTS: usize = 64;
    let mut weights = [0f32; MAX_WEIGHTS];
    let mut num_weights;
    let ratio = width as f32 / new_width as f32;
    let sratio = ratio.max(1.);
    let src_support = support * sratio;
    let isratio = 1. / sratio;
    for outx in 0..new_width {
        let inx = (outx as f32 + 0.5) * ratio;
        let left = (inx - src_support).floor() as i32;
        let mut left = left.max(0).min(width as i32 - 1) as usize;
        let right = (inx + src_support).ceil() as i32;
        let mut right = right.max(left as i32 + 1).min(width as i32) as usize;
        let inx = inx - 0.5;
        while right - left > MAX_WEIGHTS {
            right -= 1;
            left += 1;
        }
        num_weights = 0;
        let mut sum = 0.;
        for i in left..right {
            let w = filter((i as f32 - inx) * isratio);
            weights[num_weights] = w;
            num_weights += 1;
            sum += w;
        }
        let isum = 1. / sum;
        let weights = &weights[..num_weights];
        for y in 0..height {
            let mut accum = [0f32; 4];
            for (i, w) in weights.iter().enumerate() {
                let p = input((left + i) as u32, y);
                let a = p[3];
                accum[0] += p[0] * w * a;
                accum[1] += p[1] * w * a;
                accum[2] += p[2] * w * a;
                accum[3] += p[3] * w;
            }
            if accum[3] != 0. {
                let a = 1. / accum[3];
                accum[0] *= a;
                accum[1] *= a;
                accum[2] *= a;
                accum[3] *= isum;
            }
            output(outx, y, &accum);
        }
    }
}

fn sinc(t: f32) -> f32 {
    let a = t * core::f32::consts::PI;
    if t == 0. {
        1.
    } else {
        a.sin() / a
    }
}

fn lanczos3(x: f32) -> f32 {
    if x.abs() < 3. {
        (sinc(x) * sinc(x / 3.)).abs()
    } else {
        0.
    }
}

fn bilinear(x: f32) -> f32 {
    let x = x.abs();
    if x < 1. {
        1. - x
    } else {
        0.
    }
}

fn bicubic(x: f32) -> f32 {
    let a = x.abs();
    let b = 0.;
    let c = 0.5;
    let k = if a < 1. {
        (12. - 9. * b - 6. * c) * a.powi(3) + (-18. + 12. * b + 6. * c) * a.powi(2) + (6. - 2. * b)
    } else if a < 2. {
        (-b - 6. * c) * a.powi(3)
            + (6. * b + 30. * c) * a.powi(2)
            + (-12. * b - 48. * c) * a
            + (8. * b + 24. * c)
    } else {
        0.
    };
    (k / 6.).abs()
}

fn mitchell(x: f32) -> f32 {
    let x = x.abs();
    if x < 1. {
        ((16. + x * x * (21. * x - 36.)) / 18.).abs()
    } else if x < 2. {
        ((32. + x * (-60. + x * (36. - 7. * x))) / 18.).abs()
    } else {
        0.
    }
}

fn nearest(_x: f32) -> f32 {
    1.
}

fn gaussian(x: f32, r: f32) -> f32 {
    ((2. * core::f32::consts::PI).sqrt() * r).recip() * (-x.powi(2) / (2. * r.powi(2))).exp()
}

/// zgx: a colour strike's `size` RGBA bitmap (straight alpha), its bearing
/// `left` and `top` (up), scaled by `scale` for a pen at subpixel `offset`,
/// as Chrome's Skia scales it on Linux
/// (`SkScalerContext_FreeType_Base::generateGlyphImage`): its bearing and
/// size kept fractional, the image's bounds those rounded out, a pixel drawn
/// where its centre falls in them, sampled bilinearly from the nearest
/// mipmap level (`SkFilterMode::kLinear`, `SkMipmapMode::kNearest`),
/// premultiplied. Upstream scaled to whole pixels, its bearing and size
/// truncated and the pen's subpixel place dropped: colour emoji sat up to a
/// pixel left of and below Chrome's. Written to `out` as straight alpha.
#[cfg(not(any(target_vendor = "apple", windows)))]
pub fn skia_scaled(
    image: &[u8],
    (width, height): (u32, u32),
    (left, top): (i32, i32),
    scale: f32,
    offset: zeno::Vector,
    out: &mut Vec<u8>,
) -> zeno::Placement {
    // The bitmap premultiplied, then halved down to the nearest level as
    // Skia picks it (`SkMipmapAccessor`, `kNearest`): log2 of the downscale
    // less half a level (`SkMipmap::ComputeLevel`'s bias, as a GPU's
    // sharpening), rounded, which is log2 of the downscale floored. Rounded
    // without the bias, Noto Color Emoji's 109 ppem strike took a level
    // smaller than Chrome's at 16 and 32 px (blurrier: 3 halvings, Chrome 2).
    let mut level: Vec<[f32; 4]> = image
        .chunks_exact(4)
        .map(|p| {
            let a = p[3] as f32 / 255.;
            [
                p[0] as f32 * a,
                p[1] as f32 * a,
                p[2] as f32 * a,
                p[3] as f32,
            ]
        })
        .collect();
    let (mut lw, mut lh) = (width as usize, height as usize);
    let mut texel = 1.;
    if scale < 1. {
        let levels = (1. / scale).log2().floor() as u32;
        for _ in 0..levels {
            if lw < 2 && lh < 2 {
                break;
            }
            let (nw, nh) = ((lw / 2).max(1), (lh / 2).max(1));
            let mut next = Vec::with_capacity(nw * nh);
            for y in 0..nh {
                for x in 0..nw {
                    // Skia's 2x2 box; a last odd row or column folds in.
                    let xs = [(2 * x).min(lw - 1), (2 * x + 1).min(lw - 1)];
                    let ys = [(2 * y).min(lh - 1), (2 * y + 1).min(lh - 1)];
                    let mut sum = [0.; 4];
                    for &sy in &ys {
                        for &sx in &xs {
                            let p = level[sy * lw + sx];
                            for c in 0..4 {
                                sum[c] += p[c];
                            }
                        }
                    }
                    next.push(sum.map(|v| v / 4.));
                }
            }
            texel *= lw as f32 / nw as f32;
            level = next;
            (lw, lh) = (nw, nh);
        }
    }
    // The bitmap's rect in device pixels (y down), and its bounds rounded out.
    let x0 = offset.x + left as f32 * scale;
    let y0 = -(top as f32 * scale) - offset.y;
    let (x1, y1) = (x0 + width as f32 * scale, y0 + height as f32 * scale);
    let (ix0, iy0) = (x0.floor() as i32, y0.floor() as i32);
    let (ix1, iy1) = (x1.ceil() as i32, y1.ceil() as i32);
    let (ow, oh) = ((ix1 - ix0).max(0) as u32, (iy1 - iy0).max(0) as u32);
    out.clear();
    out.resize(ow as usize * oh as usize * 4, 0);
    // Device pixels per texel of the level.
    let step = scale * texel;
    let at = |x: isize, y: isize| {
        let x = x.clamp(0, lw as isize - 1) as usize;
        let y = y.clamp(0, lh as isize - 1) as usize;
        level[y * lw + x]
    };
    for j in 0..oh {
        let cy = iy0 as f32 + j as f32 + 0.5;
        if cy < y0 || cy >= y1 {
            continue;
        }
        let v = (cy - y0) / step - 0.5;
        let (vy, fy) = (v.floor(), v - v.floor());
        for i in 0..ow {
            let cx = ix0 as f32 + i as f32 + 0.5;
            if cx < x0 || cx >= x1 {
                continue;
            }
            let u = (cx - x0) / step - 0.5;
            let (ux, fx) = (u.floor(), u - u.floor());
            let (ux, vy) = (ux as isize, vy as isize);
            let (p00, p10, p01, p11) = (
                at(ux, vy),
                at(ux + 1, vy),
                at(ux, vy + 1),
                at(ux + 1, vy + 1),
            );
            let mut p = [0.; 4];
            for c in 0..4 {
                let top = p00[c] + (p10[c] - p00[c]) * fx;
                let bottom = p01[c] + (p11[c] - p01[c]) * fx;
                p[c] = top + (bottom - top) * fy;
            }
            let o = (j as usize * ow as usize + i as usize) * 4;
            let a = p[3];
            if a > 0. {
                for c in 0..3 {
                    out[o + c] = (p[c] * 255. / a).round().clamp(0., 255.) as u8;
                }
                out[o + 3] = a.round().clamp(0., 255.) as u8;
            }
        }
    }
    zeno::Placement {
        left: ix0,
        top: -iy0,
        width: ow,
        height: oh,
    }
}
