//! A page's renders (`video-render`): a script's composition among the
//! app's files, its frames drawn through the browser's WebGPU at the
//! page's turns, encoded by its WebCodecs and put in a container here
//! (zgx-video's `mux`), or written as PNGs or a GIF; the file written
//! where the person let the page write (a folder they opened, a file they
//! saved to). ProRes, and alpha in an encoded video, the browser can't
//! encode.
use super::*;
use zgx::scene::Color;
use zgx_dom::codecs::{AudioEncoder, Encoded, VideoEncoder};
use zgx_script::native::areas::reactive::{platform, spawn};
use zgx_video::{
    RenderOptions, Report, ScriptStage,
    encode::{Gif, numbered, png, straighten},
    mux::{self, AudioCodec, AudioTrack, VideoCodec, VideoTrack},
    render::{heard_mixed, is_sequence},
};

/// [`zgx_video_render`], what it did told to `done` (or why it failed to
/// `error`) once the file is written: its frames are drawn and encoded at
/// the page's later turns, the call returning at once.
///
/// # Safety
/// `options` points to one whose texts are live for the call; `done`,
/// `error` and `progress` may be called with `data` and `user` until one of
/// `done` and `error` has been, once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_render_then(
    options: *const RawRenderOptions,
    progress: Option<ProgressFn>,
    done: Option<RenderDoneFn>,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) {
    // SAFETY: the caller's.
    let options = unsafe { render_options(&*options) };
    let (data, user) = (data as usize, user as usize);
    spawn(async move {
        let heard = |done: u64, total: u64| match progress {
            // SAFETY: the caller's.
            Some(f) => unsafe { f(data as *mut c_void, user as *mut c_void, done, total) },
            None => true,
        };
        let made = match options {
            Ok(options) => export(&options, heard).await,
            Err(why) => Err(why),
        };
        let (data, user) = (data as *mut c_void, user as *mut c_void);
        match made {
            Ok(r) => {
                if let Some(done) = done {
                    // SAFETY: the caller's: once.
                    unsafe { done(data, user, &report(&r)) }
                }
            }
            Err(message) => tell(error, data, user, &message),
        }
    });
}

/// A page can't wait for a render: false, and that `zgx_video_render_then`
/// renders here, to `error`.
///
/// # Safety
/// As the desktop's.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_video_render(
    _options: *const RawRenderOptions,
    _progress: Option<ProgressFn>,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
    _out: *mut RawReport,
) -> bool {
    let why = "a page can't wait for a render: zgx_video_render_then renders, telling its report once written";
    tell(error, data, user, why);
    false
}

/// The browser's codec strings for `format`, best first: each at a level
/// large enough for a 4K frame, then lower ones a browser may take instead.
fn video_codecs(format: Format) -> &'static [&'static str] {
    match format {
        Format::H264 => &["avc1.640033", "avc1.4d0033", "avc1.42e033", "avc1.42001f"],
        Format::Hevc => &["hvc1.1.6.L153.B0", "hvc1.1.6.L123.B0", "hvc1.1.6.L93.B0"],
        Format::Av1 => &["av01.0.13M.08", "av01.0.08M.08", "av01.0.04M.08"],
        _ => &["vp09.00.41.08", "vp09.00.31.08", "vp09.00.10.08"],
    }
}

/// The container's codec for the browser's codec string `codec`.
fn video_codec(codec: &str) -> VideoCodec {
    let mut parts = codec.split('.');
    match parts.next() {
        Some("avc1") => VideoCodec::H264,
        Some("hvc1" | "hev1") => VideoCodec::Hevc,
        Some("av01") => {
            // `av01.P.LLT.DD`: profile, level and tier, bit depth.
            let profile = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
            let level = parts.next().unwrap_or("08M");
            let (number, tier) = level.split_at(level.len().saturating_sub(1));
            VideoCodec::Av1 {
                profile,
                level: number.parse().unwrap_or(8),
                high_tier: tier == "H",
                ten_bit: parts.next() == Some("10"),
            }
        }
        _ => VideoCodec::Vp9,
    }
}

/// About how many bits a second a frame size and rate takes at `quality`
/// (the desktop's: constant quality, lower better, 16 by default): 0.12 of
/// a bit a pixel at 16 for H.264, twice that for each 6 lower, and 0.6 of
/// it for the newer codecs.
fn bitrate(format: Format, size: (u32, u32), fps: f64, quality: Option<u32>) -> f64 {
    let quality = f64::from(quality.unwrap_or(16));
    let per_pixel = 0.12 * 2f64.powf((16. - quality) / 6.);
    let newer = if format == Format::H264 { 1. } else { 0.6 };
    (f64::from(size.0) * f64::from(size.1) * fps * per_pixel * newer).clamp(1e5, 2e8)
}

/// Where a render's frames go in a page.
enum Writer {
    Video {
        encoder: VideoEncoder,
        codec: VideoCodec,
        /// A key frame each this many, so it seeks.
        keys_every: u64,
        fps: f64,
    },
    Pngs,
    Gif(Box<Gif<Vec<u8>>>),
}

/// The page's file at `path`, written: in a folder the person opened, or
/// the file they saved to.
async fn write(path: &Path, bytes: Vec<u8>) -> Result<(), String> {
    let platform = platform()
        .filter(|platform| platform.0.file_size(path).is_some())
        .ok_or_else(|| {
            format!(
                "{}: a page writes only in a folder or file the person gave it \
                 (ui.open_folder, ui.save_file)",
                path.display()
            )
        })?;
    match platform.0.write_file(path, bytes, false) {
        Some(write) => write.await,
        None => Err(format!("{}: no longer kept here", path.display())),
    }
}

async fn export(
    options: &RenderOptions,
    mut progress: impl FnMut(u64, u64) -> bool,
) -> Result<Report, String> {
    let started = zgx::clock::Instant::now();
    let format = match options.format {
        Some(format) => format,
        None if is_sequence(&options.output) => Format::Png,
        None => Format::of_path(&options.output).ok_or_else(|| {
            format!(
                "{}: say which format (h264, hevc, vp9, av1, png, gif)",
                options.output.display()
            )
        })?,
    };
    if format == Format::ProRes {
        return Err("a page can't write ProRes: the browser has no encoder for it".into());
    }
    zgx_dom::webgpu::context().await?;
    let script = script_at(&options.script.to_string_lossy())?;
    // The browser's encoders keep no alpha: only PNGs and GIFs do here.
    let transparent = options.transparent && matches!(format, Format::Png | Format::Gif);
    let background = match transparent {
        true => Color(0, 0, 0, 0),
        false => Color(0, 0, 0, 255),
    };
    let stage_of = |scale: f32, timing: Timing| {
        ScriptStage::of(
            &script,
            options.composition.as_deref(),
            &options.props,
            scale,
            background,
            timing,
        )
    };
    let mut stage = stage_of(options.scale, options.timing())?;
    let ticks = stage.film.ticks();
    let last = stage.film.output_frames().saturating_sub(1);
    let (first, end) = options.frames.unwrap_or((0, last));
    let end = end.min(last);
    if first > end {
        return Err(format!(
            "frames {first} to {end} hold nothing; it has {} frames",
            last + 1
        ));
    }
    let size = stage.film.stage.pixel_size();
    let every = options.every_nth.max(1);
    let total = (end - first) / every + 1;
    let fps = ticks.output_fps / every as f64;
    let mut writer = match format {
        Format::Png => Writer::Pngs,
        Format::Gif => Writer::Gif(Box::new(Gif::new(Vec::new(), size, fps)?)),
        _ => {
            let rate = bitrate(format, size, fps, options.quality);
            let opened =
                VideoEncoder::open(video_codecs(format), size.0, size.1, fps, rate).await?;
            let (encoder, codec) = opened.ok_or_else(|| {
                format!(
                    "this browser encodes no {format:?} at {}×{}",
                    size.0, size.1
                )
            })?;
            Writer::Video {
                encoder,
                codec: video_codec(&codec),
                keys_every: (fps * 2.).round().max(1.) as u64,
                fps,
            }
        }
    };
    let mut pixels = Vec::new();
    for (done, frame) in (first..=end).step_by(every as usize).enumerate() {
        let done = done as u64;
        let draw = stage
            .film
            .draw_output_async(frame, &mut pixels, options.hold_timeout);
        draw.await?;
        if transparent {
            straighten(&mut pixels);
        }
        match &mut writer {
            Writer::Video {
                encoder,
                keys_every,
                fps,
                ..
            } => {
                let at = |n: u64| (n as f64 * 1e6 / *fps).round();
                let shown = encoder.frame(
                    &pixels,
                    at(done),
                    at(done + 1) - at(done),
                    done.is_multiple_of(*keys_every),
                );
                shown.await?;
            }
            Writer::Pngs => {
                let mut bytes = Vec::new();
                png(&mut bytes, &pixels, size)?;
                write(&numbered(&options.output, done as usize), bytes).await?;
            }
            Writer::Gif(gif) => gif.frame(&pixels, done as usize)?,
        }
        if !progress(done + 1, total) {
            return Err("stopped".into());
        }
    }
    match writer {
        Writer::Pngs => {}
        Writer::Gif(gif) => write(&options.output, gif.finish()?).await?,
        Writer::Video { encoder, codec, .. } => {
            let video = encoder.finish().await?;
            let mut sound = Vec::new();
            if !options.mute {
                let decoded: RefCell<std::collections::HashMap<PathBuf, Option<Rc<_>>>> =
                    RefCell::default();
                sound = heard_mixed(
                    &mut stage,
                    || stage_of(0.1, Timing::default()),
                    ticks.output_fps,
                    first,
                    end,
                    // A sound among the app's files; a video's, silent.
                    |path| {
                        let mut decoded = decoded.borrow_mut();
                        let sound = decoded
                            .entry(path.to_owned())
                            .or_insert_with(|| decode(path).ok().map(Rc::new));
                        sound.clone()
                    },
                )?;
            }
            let audio = match sound.iter().any(|&sample| sample != 0.) {
                true => Some(encode_sound(format, &sound).await?),
                false => None,
            };
            let video = VideoTrack {
                codec,
                width: size.0,
                height: size.1,
                description: video.description,
                chunks: chunks(video.chunks),
            };
            let bytes = match format {
                Format::WebM => mux::webm(&video, audio.as_ref())?,
                _ => mux::mp4(&video, audio.as_ref())?,
            };
            write(&options.output, bytes).await?;
        }
    }
    let elapsed = started.elapsed();
    Ok(Report {
        output: options.output.clone(),
        frames: total,
        size,
        elapsed,
        rate: total as f64 / elapsed.as_secs_f64().max(1e-6),
    })
}

fn chunks(encoded: Vec<zgx_dom::codecs::Chunk>) -> Vec<mux::Chunk> {
    encoded
        .into_iter()
        .map(|chunk| mux::Chunk {
            data: chunk.data,
            timestamp: chunk.timestamp,
            duration: chunk.duration,
            key: chunk.key,
        })
        .collect()
}

/// A mix (interleaved stereo at 48 kHz) encoded for `format`'s container:
/// AAC in an MP4 where the browser encodes it, else Opus.
async fn encode_sound(format: Format, mix: &[f32]) -> Result<AudioTrack, String> {
    const RATE: u32 = zgx_video::audio::SAMPLE_RATE;
    let codecs: &[&str] = match format {
        Format::H264 | Format::Hevc => &["mp4a.40.2", "opus"],
        Format::Av1 => &["opus", "mp4a.40.2"],
        _ => &["opus"],
    };
    let (encoder, codec) = AudioEncoder::open(codecs, RATE, 2, 128_000.)
        .await?
        .ok_or("this browser encodes no sound for this format")?;
    // A second at a time, each channel's samples in a row.
    let second = RATE as usize * 2;
    for (index, block) in mix.chunks(second).enumerate() {
        let frames = block.len() / 2;
        let mut planar = vec![0.; frames * 2];
        for (at, pair) in block.as_chunks::<2>().0.iter().enumerate() {
            planar[at] = pair[0];
            planar[frames + at] = pair[1];
        }
        encoder.samples(&planar, index as f64 * 1e6).await?;
    }
    let Encoded {
        description,
        chunks: encoded,
    } = encoder.finish().await?;
    Ok(AudioTrack {
        codec: match codec.as_str() {
            "opus" => AudioCodec::Opus,
            _ => AudioCodec::Aac,
        },
        sample_rate: RATE,
        channels: 2,
        description,
        chunks: chunks(encoded),
    })
}
