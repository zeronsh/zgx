//! Encoded frames and sound put in a file's container, in memory: what a
//! page's encoders (the browser's WebCodecs) make, written as an MP4
//! (H.264, HEVC or AV1, with AAC or Opus) or a WebM (VP9 with Opus). On the
//! desktop ffmpeg or macOS writes the container with the frames.
//!
//! A track's chunks come in decode order, each with its time and length in
//! microseconds, as WebCodecs gives them, and the codec's description of
//! its stream where it has one (`decoderConfig.description`). Frames
//! aren't reordered (the browser's encoders make none): a chunk earlier
//! than the one before it is an error.

/// A video codec a container takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VideoCodec {
    /// Its description an `AVCDecoderConfigurationRecord` (`avcC`).
    H264,
    /// Its description an `HEVCDecoderConfigurationRecord` (`hvcC`).
    Hevc,
    /// No description.
    Vp9,
    /// No description: the stream's sequence header, from its first key
    /// frame, and the profile, level, tier and depth it was asked for.
    Av1 {
        /// `seq_profile`.
        profile: u8,
        /// `seq_level_idx`.
        level: u8,
        /// The high tier.
        high_tier: bool,
        /// 10 bits a sample, not 8.
        ten_bit: bool,
    },
}

/// A sound codec a container takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioCodec {
    /// Its description an `AudioSpecificConfig`.
    Aac,
    /// Its description an `OpusHead`, if any.
    Opus,
}

/// An encoded frame, or a stretch of sound.
#[derive(Clone, Debug, Default)]
pub struct Chunk {
    /// Its bytes.
    pub data: Vec<u8>,
    /// When it's shown, in microseconds from the start.
    pub timestamp: i64,
    /// How long, in microseconds.
    pub duration: u64,
    /// Whether it's decoded on its own (a key frame).
    pub key: bool,
}

/// A video's frames.
#[derive(Clone, Debug)]
pub struct VideoTrack {
    /// Their codec.
    pub codec: VideoCodec,
    /// Their size, in pixels.
    pub width: u32,
    /// Their size, in pixels.
    pub height: u32,
    /// The codec's description of the stream.
    pub description: Option<Vec<u8>>,
    /// The frames, in decode order.
    pub chunks: Vec<Chunk>,
}

/// A video's sound.
#[derive(Clone, Debug)]
pub struct AudioTrack {
    /// Its codec.
    pub codec: AudioCodec,
    /// Samples a second.
    pub sample_rate: u32,
    /// Channels.
    pub channels: u16,
    /// The codec's description of the stream.
    pub description: Option<Vec<u8>>,
    /// Its chunks, in order.
    pub chunks: Vec<Chunk>,
}

fn in_order(what: &str, chunks: &[Chunk]) -> Result<(), String> {
    match chunks
        .windows(2)
        .position(|pair| pair[1].timestamp < pair[0].timestamp)
    {
        Some(at) => Err(format!(
            "{what} chunk {} comes before the one ahead of it: reordered frames can't be muxed",
            at + 1
        )),
        None => Ok(()),
    }
}

fn check(video: &VideoTrack, audio: Option<&AudioTrack>) -> Result<(), String> {
    if video.chunks.is_empty() {
        return Err("no frames to mux".into());
    }
    if !video.chunks[0].key {
        return Err("the first frame isn't a key frame".into());
    }
    in_order("video", &video.chunks)?;
    if let Some(audio) = audio {
        in_order("sound", &audio.chunks)?;
    }
    if matches!(video.codec, VideoCodec::H264 | VideoCodec::Hevc) && video.description.is_none() {
        return Err(format!(
            "{:?} needs its description to be muxed (WebCodecs' `avc`/`hevc` format)",
            video.codec
        ));
    }
    if audio.is_some_and(|audio| audio.codec == AudioCodec::Aac && audio.description.is_none()) {
        return Err("AAC needs its description to be muxed (`aac: {format: \"aac\"}`)".into());
    }
    Ok(())
}

/// The pre-skip an `OpusHead` names (samples at 48 kHz the decoder drops
/// first), or the usual 312.
fn opus_pre_skip(audio: &AudioTrack) -> u16 {
    match audio.description.as_deref() {
        Some(head) if head.len() >= 12 && head.starts_with(b"OpusHead") => {
            u16::from_le_bytes([head[10], head[11]])
        }
        _ => 312,
    }
}

/// The AV1 sequence header OBU at the start of a key frame, which `av1C`
/// carries.
fn av1_sequence_header(frame: &[u8]) -> Option<&[u8]> {
    let mut at = 0;
    while at < frame.len() {
        let header = frame[at];
        let kind = (header >> 3) & 0xF;
        let extended = header & 4 != 0;
        let sized = header & 2 != 0;
        let mut body = at + 1 + usize::from(extended);
        if !sized {
            return (kind == 1).then(|| &frame[at..]);
        }
        let mut size = 0usize;
        for shift in 0..8 {
            let byte = *frame.get(body)?;
            body += 1;
            size |= usize::from(byte & 0x7F) << (7 * shift);
            if byte & 0x80 == 0 {
                break;
            }
        }
        let end = body.checked_add(size)?;
        if kind == 1 {
            return frame.get(at..end);
        }
        at = end;
    }
    None
}

fn av1_config(video: &VideoTrack) -> Vec<u8> {
    let VideoCodec::Av1 {
        profile,
        level,
        high_tier,
        ten_bit,
    } = video.codec
    else {
        unreachable!("an AV1 track");
    };
    // 4:2:0 (profile 0's, as WebCodecs asks), colocated chroma unknown.
    let mut config = vec![
        0x81,
        (profile << 5) | (level & 0x1F),
        (u8::from(high_tier) << 7) | (u8::from(ten_bit) << 6) | 0b0000_1100,
        0,
    ];
    if let Some(header) = av1_sequence_header(&video.chunks[0].data) {
        config.extend_from_slice(header);
    }
    config
}

/// An AV1 track's frames without their temporal delimiters, which both
/// containers leave out (the browser's encoder starts each frame with one).
fn without_delimiters(video: &VideoTrack) -> std::borrow::Cow<'_, VideoTrack> {
    const DELIMITER: [u8; 2] = [0x12, 0];
    let delimited = |chunk: &Chunk| chunk.data.starts_with(&DELIMITER);
    if !matches!(video.codec, VideoCodec::Av1 { .. }) || !video.chunks.iter().any(delimited) {
        return std::borrow::Cow::Borrowed(video);
    }
    let mut owned = video.clone();
    for chunk in &mut owned.chunks {
        if delimited(chunk) {
            chunk.data.drain(..DELIMITER.len());
        }
    }
    std::borrow::Cow::Owned(owned)
}

// MP4 (ISO base media file format).

fn mp4_box(out: &mut Vec<u8>, kind: &[u8; 4], body: impl FnOnce(&mut Vec<u8>)) {
    let at = out.len();
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(kind);
    body(out);
    let size = u32::try_from(out.len() - at).expect("a box under 4 GiB");
    out[at..at + 4].copy_from_slice(&size.to_be_bytes());
}

fn full_box(
    out: &mut Vec<u8>,
    kind: &[u8; 4],
    version: u8,
    flags: u32,
    body: impl FnOnce(&mut Vec<u8>),
) {
    mp4_box(out, kind, |out| {
        out.push(version);
        out.extend_from_slice(&flags.to_be_bytes()[1..]);
        body(out);
    });
}

fn be16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_be_bytes());
}
fn be32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_be_bytes());
}
fn be64(out: &mut Vec<u8>, value: u64) {
    out.extend_from_slice(&value.to_be_bytes());
}

const MATRIX: [u32; 9] = [0x10000, 0, 0, 0, 0x10000, 0, 0, 0, 0x4000_0000];

/// A track's samples on its own timescale: each one's length, from the
/// next one's time (none lost to rounding), and its size.
struct Samples {
    timescale: u32,
    durations: Vec<u32>,
    sizes: Vec<u32>,
    keys: Option<Vec<u32>>,
    total: u64,
}
impl Samples {
    fn of(chunks: &[Chunk], timescale: u32, video: bool) -> Self {
        let tick = |micros: i64| (micros as i128 * i128::from(timescale) / 1_000_000) as i64;
        let start = chunks.first().map_or(0, |chunk| chunk.timestamp);
        let mut durations = Vec::with_capacity(chunks.len());
        for (at, chunk) in chunks.iter().enumerate() {
            let end = match chunks.get(at + 1) {
                Some(next) => tick(next.timestamp - start),
                None => tick(chunk.timestamp - start + chunk.duration as i64),
            };
            durations.push((end - tick(chunk.timestamp - start)).max(1) as u32);
        }
        let keys = video.then(|| {
            (chunks.iter().enumerate())
                .filter(|(_, chunk)| chunk.key)
                .map(|(at, _)| at as u32 + 1)
                .collect()
        });
        Self {
            timescale,
            total: durations.iter().map(|&d| u64::from(d)).sum(),
            durations,
            sizes: chunks.iter().map(|chunk| chunk.data.len() as u32).collect(),
            keys,
        }
    }
}

enum Entry<'a> {
    Video(&'a VideoTrack),
    Audio(&'a AudioTrack),
}

fn descriptor(out: &mut Vec<u8>, tag: u8, body: &[u8]) {
    out.push(tag);
    // Four bytes, as the format's writers write it.
    let len = body.len() as u32;
    out.extend_from_slice(&[
        0x80 | (len >> 21) as u8 & 0x7F,
        0x80 | (len >> 14) as u8 & 0x7F,
        0x80 | (len >> 7) as u8 & 0x7F,
        len as u8 & 0x7F,
    ]);
    out.extend_from_slice(body);
}

fn sample_entry(out: &mut Vec<u8>, entry: &Entry) {
    match entry {
        Entry::Video(video) => {
            let kind = match video.codec {
                VideoCodec::H264 => b"avc1",
                VideoCodec::Hevc => b"hvc1",
                VideoCodec::Vp9 => b"vp09",
                VideoCodec::Av1 { .. } => b"av01",
            };
            mp4_box(out, kind, |out| {
                out.extend_from_slice(&[0; 6]);
                be16(out, 1); // data reference
                out.extend_from_slice(&[0; 16]);
                be16(out, video.width as u16);
                be16(out, video.height as u16);
                be32(out, 0x0048_0000); // 72 dpi
                be32(out, 0x0048_0000);
                be32(out, 0);
                be16(out, 1); // a frame a sample
                out.extend_from_slice(&[0; 32]); // compressor name
                be16(out, 0x18); // depth
                be16(out, 0xFFFF);
                match video.codec {
                    VideoCodec::H264 => mp4_box(out, b"avcC", |out| {
                        out.extend_from_slice(video.description.as_deref().unwrap_or_default())
                    }),
                    VideoCodec::Hevc => mp4_box(out, b"hvcC", |out| {
                        out.extend_from_slice(video.description.as_deref().unwrap_or_default())
                    }),
                    VideoCodec::Vp9 => full_box(out, b"vpcC", 1, 0, |out| {
                        // Profile 0, level 1 (unknown to the muxer), 8 bits
                        // 4:2:0 colocated, BT.709 limited range.
                        out.extend_from_slice(&[0, 10, (8 << 4) | (1 << 1), 1, 1, 1]);
                        be16(out, 0);
                    }),
                    VideoCodec::Av1 { .. } => mp4_box(out, b"av1C", |out| {
                        out.extend_from_slice(&av1_config(video))
                    }),
                }
                // BT.709, as zgx draws in sRGB and the browser's encoders
                // tag.
                mp4_box(out, b"colr", |out| {
                    out.extend_from_slice(b"nclx");
                    be16(out, 1);
                    be16(out, 1);
                    be16(out, 1);
                    out.push(0);
                });
            });
        }
        Entry::Audio(audio) => {
            let kind = match audio.codec {
                AudioCodec::Aac => b"mp4a",
                AudioCodec::Opus => b"Opus",
            };
            mp4_box(out, kind, |out| {
                out.extend_from_slice(&[0; 6]);
                be16(out, 1);
                out.extend_from_slice(&[0; 8]);
                be16(out, audio.channels);
                be16(out, 16);
                be32(out, 0);
                be32(out, audio.sample_rate.min(0xFFFF) << 16);
                match audio.codec {
                    AudioCodec::Aac => full_box(out, b"esds", 0, 0, |out| {
                        let mut config = Vec::new();
                        config.push(0x40); // MPEG-4 audio
                        config.push(0x15); // an audio stream
                        config.extend_from_slice(&[0; 3]); // buffer size
                        be32(&mut config, 0);
                        be32(&mut config, 0);
                        descriptor(
                            &mut config,
                            5,
                            audio.description.as_deref().unwrap_or_default(),
                        );
                        let mut es = Vec::new();
                        be16(&mut es, 0); // ES id
                        es.push(0);
                        descriptor(&mut es, 4, &config);
                        descriptor(&mut es, 6, &[2]);
                        descriptor(out, 3, &es);
                    }),
                    AudioCodec::Opus => mp4_box(out, b"dOps", |out| {
                        out.push(0);
                        out.push(audio.channels as u8);
                        be16(out, opus_pre_skip(audio));
                        be32(out, audio.sample_rate);
                        be16(out, 0);
                        out.push(0);
                    }),
                }
            });
        }
    }
}

/// `video`, and `audio` if any, as an MP4: its index (`moov`) first, so it
/// plays as it loads.
pub fn mp4(video: &VideoTrack, audio: Option<&AudioTrack>) -> Result<Vec<u8>, String> {
    check(video, audio)?;
    let video = &without_delimiters(video);
    let mut tracks = vec![(
        Entry::Video(video),
        &video.chunks,
        Samples::of(&video.chunks, 90_000, true),
    )];
    if let Some(audio) = audio.filter(|audio| !audio.chunks.is_empty()) {
        tracks.push((
            Entry::Audio(audio),
            &audio.chunks,
            Samples::of(&audio.chunks, audio.sample_rate, false),
        ));
    }
    let mut ftyp = Vec::new();
    mp4_box(&mut ftyp, b"ftyp", |out| {
        out.extend_from_slice(b"isom");
        be32(out, 0x200);
        out.extend_from_slice(b"isomiso2mp41");
        out.extend_from_slice(match video.codec {
            VideoCodec::H264 => b"avc1",
            VideoCodec::Hevc => b"hvc1",
            VideoCodec::Vp9 => b"vp09",
            VideoCodec::Av1 { .. } => b"av01",
        });
    });
    let payload: usize = tracks
        .iter()
        .map(|(_, chunks, _)| chunks.iter().map(|c| c.data.len()).sum::<usize>())
        .sum();
    // 64-bit offsets once the data reaches past 4 GiB.
    let wide = payload as u64 + (1 << 20) > u64::from(u32::MAX);
    let moov = |offsets: &[u64]| {
        let mut out = Vec::new();
        let movie = |samples: &Samples| samples.total * 1000 / u64::from(samples.timescale);
        let duration = tracks.iter().map(|(_, _, s)| movie(s)).max().unwrap_or(0);
        mp4_box(&mut out, b"moov", |out| {
            full_box(out, b"mvhd", 1, 0, |out| {
                be64(out, 0);
                be64(out, 0);
                be32(out, 1000);
                be64(out, duration);
                be32(out, 0x10000); // rate
                be16(out, 0x100); // volume
                out.extend_from_slice(&[0; 10]);
                MATRIX.iter().for_each(|&m| be32(out, m));
                out.extend_from_slice(&[0; 24]);
                be32(out, tracks.len() as u32 + 1);
            });
            for (index, ((entry, _, samples), &offset)) in tracks.iter().zip(offsets).enumerate() {
                let audio = matches!(entry, Entry::Audio(_));
                mp4_box(out, b"trak", |out| {
                    full_box(out, b"tkhd", 1, 3, |out| {
                        be64(out, 0);
                        be64(out, 0);
                        be32(out, index as u32 + 1);
                        be32(out, 0);
                        be64(out, movie(samples));
                        out.extend_from_slice(&[0; 8]);
                        be16(out, 0); // layer
                        be16(out, u16::from(audio)); // alternate group
                        be16(out, if audio { 0x100 } else { 0 });
                        be16(out, 0);
                        MATRIX.iter().for_each(|&m| be32(out, m));
                        let (width, height) = match entry {
                            Entry::Video(video) => (video.width, video.height),
                            Entry::Audio(_) => (0, 0),
                        };
                        be32(out, width << 16);
                        be32(out, height << 16);
                    });
                    mp4_box(out, b"mdia", |out| {
                        full_box(out, b"mdhd", 1, 0, |out| {
                            be64(out, 0);
                            be64(out, 0);
                            be32(out, samples.timescale);
                            be64(out, samples.total);
                            be16(out, 0x55C4); // undetermined language
                            be16(out, 0);
                        });
                        full_box(out, b"hdlr", 0, 0, |out| {
                            be32(out, 0);
                            out.extend_from_slice(if audio { b"soun" } else { b"vide" });
                            out.extend_from_slice(&[0; 12]);
                            out.extend_from_slice(if audio { b"Sound\0" } else { b"Video\0" });
                        });
                        mp4_box(out, b"minf", |out| {
                            if audio {
                                full_box(out, b"smhd", 0, 0, |out| be32(out, 0));
                            } else {
                                full_box(out, b"vmhd", 0, 1, |out| out.extend_from_slice(&[0; 8]));
                            }
                            mp4_box(out, b"dinf", |out| {
                                full_box(out, b"dref", 0, 0, |out| {
                                    be32(out, 1);
                                    full_box(out, b"url ", 0, 1, |_| {});
                                });
                            });
                            mp4_box(out, b"stbl", |out| {
                                full_box(out, b"stsd", 0, 0, |out| {
                                    be32(out, 1);
                                    sample_entry(out, entry);
                                });
                                full_box(out, b"stts", 0, 0, |out| {
                                    let mut runs: Vec<(u32, u32)> = Vec::new();
                                    for &d in &samples.durations {
                                        match runs.last_mut() {
                                            Some((count, last)) if *last == d => *count += 1,
                                            _ => runs.push((1, d)),
                                        }
                                    }
                                    be32(out, runs.len() as u32);
                                    for (count, d) in runs {
                                        be32(out, count);
                                        be32(out, d);
                                    }
                                });
                                if let Some(keys) = &samples.keys
                                    && keys.len() < samples.sizes.len()
                                {
                                    full_box(out, b"stss", 0, 0, |out| {
                                        be32(out, keys.len() as u32);
                                        keys.iter().for_each(|&k| be32(out, k));
                                    });
                                }
                                // One chunk holding every sample, in a row.
                                full_box(out, b"stsc", 0, 0, |out| {
                                    be32(out, 1);
                                    be32(out, 1);
                                    be32(out, samples.sizes.len() as u32);
                                    be32(out, 1);
                                });
                                full_box(out, b"stsz", 0, 0, |out| {
                                    be32(out, 0);
                                    be32(out, samples.sizes.len() as u32);
                                    samples.sizes.iter().for_each(|&s| be32(out, s));
                                });
                                if wide {
                                    full_box(out, b"co64", 0, 0, |out| {
                                        be32(out, 1);
                                        be64(out, offset);
                                    });
                                } else {
                                    full_box(out, b"stco", 0, 0, |out| {
                                        be32(out, 1);
                                        be32(out, offset as u32);
                                    });
                                }
                            });
                        });
                    });
                });
            }
        });
        out
    };
    // Its size doesn't hang on the offsets it holds: measured with none.
    let moov_len = moov(&vec![0; tracks.len()]).len();
    let mdat_header = if wide { 16 } else { 8 };
    let mut offset = (ftyp.len() + moov_len + mdat_header) as u64;
    let offsets: Vec<u64> = tracks
        .iter()
        .map(|(_, chunks, _)| {
            let at = offset;
            offset += chunks.iter().map(|c| c.data.len() as u64).sum::<u64>();
            at
        })
        .collect();
    let mut out = ftyp;
    out.reserve(moov_len + mdat_header + payload);
    out.extend_from_slice(&moov(&offsets));
    if wide {
        be32(&mut out, 1);
        out.extend_from_slice(b"mdat");
        be64(&mut out, (16 + payload) as u64);
    } else {
        be32(&mut out, (8 + payload) as u32);
        out.extend_from_slice(b"mdat");
    }
    for (_, chunks, _) in &tracks {
        for chunk in chunks.iter() {
            out.extend_from_slice(&chunk.data);
        }
    }
    Ok(out)
}

// WebM (Matroska).

fn ebml_size(out: &mut Vec<u8>, size: u64) {
    let length = (1..=8)
        .find(|&n| size < (1u64 << (7 * n)) - 1)
        .expect("an element under 2^56 bytes");
    let marked = size | (1 << (7 * length));
    out.extend_from_slice(&marked.to_be_bytes()[8 - length as usize..]);
}

fn element(out: &mut Vec<u8>, id: u32, body: &[u8]) {
    let id = id.to_be_bytes();
    let skip = id.iter().position(|&b| b != 0).unwrap_or(3);
    out.extend_from_slice(&id[skip..]);
    ebml_size(out, body.len() as u64);
    out.extend_from_slice(body);
}

fn uint(out: &mut Vec<u8>, id: u32, value: u64) {
    let bytes = value.to_be_bytes();
    let skip = bytes.iter().position(|&b| b != 0).unwrap_or(7);
    element(out, id, &bytes[skip..]);
}

fn float(out: &mut Vec<u8>, id: u32, value: f64) {
    element(out, id, &value.to_be_bytes());
}

fn nested(out: &mut Vec<u8>, id: u32, body: impl FnOnce(&mut Vec<u8>)) {
    let mut inner = Vec::new();
    body(&mut inner);
    element(out, id, &inner);
}

const SEGMENT: u32 = 0x1853_8067;
const SEEK_HEAD: u32 = 0x114D_9B74;
const INFO: u32 = 0x1549_A966;
const TRACKS: u32 = 0x1654_AE6B;
const CLUSTER: u32 = 0x1F43_B675;
const CUES: u32 = 0x1C53_BB6B;

/// `video` (VP9 or AV1), and `audio` (Opus) if any, as a WebM: its frames
/// and sound interleaved in time, a cluster from each key frame, and cues
/// to seek by.
pub fn webm(video: &VideoTrack, audio: Option<&AudioTrack>) -> Result<Vec<u8>, String> {
    check(video, audio)?;
    let video = &without_delimiters(video);
    let codec = match video.codec {
        VideoCodec::Vp9 => "V_VP9",
        VideoCodec::Av1 { .. } => "V_AV1",
        other => return Err(format!("{other:?} goes in an MP4")),
    };
    let audio = audio.filter(|audio| !audio.chunks.is_empty());
    if audio.is_some_and(|audio| audio.codec != AudioCodec::Opus) {
        return Err("a WebM's sound is Opus".into());
    }
    let mut info = Vec::new();
    let end = |chunks: &[Chunk]| chunks.last().map_or(0, |c| c.timestamp + c.duration as i64);
    let duration = end(&video.chunks).max(audio.map_or(0, |a| end(&a.chunks)));
    nested(&mut info, INFO, |out| {
        uint(out, 0x2AD7B1, 1_000_000); // a millisecond a tick
        float(out, 0x4489, duration as f64 / 1000.);
        element(out, 0x4D80, b"zgx");
        element(out, 0x5741, b"zgx");
    });
    let mut tracks = Vec::new();
    nested(&mut tracks, TRACKS, |out| {
        nested(out, 0xAE, |out| {
            uint(out, 0xD7, 1);
            uint(out, 0x73C5, 1);
            uint(out, 0x83, 1); // video
            uint(out, 0x9C, 0);
            element(out, 0x86, codec.as_bytes());
            if matches!(video.codec, VideoCodec::Av1 { .. }) {
                element(out, 0x63A2, &av1_config(video));
            }
            nested(out, 0xE0, |out| {
                uint(out, 0xB0, u64::from(video.width));
                uint(out, 0xBA, u64::from(video.height));
            });
        });
        if let Some(audio) = audio {
            nested(out, 0xAE, |out| {
                uint(out, 0xD7, 2);
                uint(out, 0x73C5, 2);
                uint(out, 0x83, 2); // audio
                uint(out, 0x9C, 0);
                element(out, 0x86, b"A_OPUS");
                let head = match audio.description.as_deref() {
                    Some(head) if head.starts_with(b"OpusHead") => head.to_vec(),
                    _ => {
                        let mut head = b"OpusHead".to_vec();
                        head.push(1);
                        head.push(audio.channels as u8);
                        head.extend_from_slice(&312u16.to_le_bytes());
                        head.extend_from_slice(&audio.sample_rate.to_le_bytes());
                        head.extend_from_slice(&[0, 0, 0]);
                        head
                    }
                };
                element(out, 0x63A2, &head);
                // The pre-skip, and Opus's 80 ms to settle after a seek, in
                // nanoseconds.
                uint(
                    out,
                    0x56AA,
                    u64::from(opus_pre_skip(audio)) * 1_000_000_000 / 48_000,
                );
                uint(out, 0x56BB, 80_000_000);
                nested(out, 0xE1, |out| {
                    float(out, 0xB5, f64::from(audio.sample_rate));
                    uint(out, 0x9F, u64::from(audio.channels));
                });
            });
        }
    });
    // The blocks in time, video first where they tie.
    let mut blocks: Vec<(i64, u8, &Chunk)> =
        video.chunks.iter().map(|c| (c.timestamp, 1, c)).collect();
    if let Some(audio) = audio {
        blocks.extend(audio.chunks.iter().map(|c| (c.timestamp, 2, c)));
    }
    blocks.sort_by_key(|&(at, track, _)| (at, track));
    let millis = |micros: i64| micros.div_euclid(1000);
    let mut clusters = Vec::new();
    let mut cues: Vec<(i64, usize)> = Vec::new();
    let mut cluster: Option<(i64, Vec<u8>)> = None;
    let close = |cluster: Option<(i64, Vec<u8>)>, clusters: &mut Vec<u8>| {
        if let Some((at, body)) = cluster {
            let mut out = Vec::new();
            uint(&mut out, 0xE7, at.max(0) as u64);
            out.extend_from_slice(&body);
            element(clusters, CLUSTER, &out);
        }
    };
    for (at, track, chunk) in blocks {
        let time = millis(at);
        let starts = match &cluster {
            None => true,
            Some((start, _)) => (track == 1 && chunk.key) || time - start > 30_000,
        };
        if starts {
            close(cluster.take(), &mut clusters);
            if track == 1 {
                cues.push((time, clusters.len()));
            }
            cluster = Some((time, Vec::new()));
        }
        let (start, body) = cluster.as_mut().expect("started above");
        let mut block = vec![0x80 | track];
        block.extend_from_slice(&((time - *start) as i16).to_be_bytes());
        block.push(if chunk.key { 0x80 } else { 0 });
        block.extend_from_slice(&chunk.data);
        element(body, 0xA3, &block);
    }
    close(cluster.take(), &mut clusters);
    // The seek head's positions are 8 bytes each, so its size is known
    // before them.
    let seek_head = |info: u64, tracks: u64, cues: u64| {
        let mut out = Vec::new();
        nested(&mut out, SEEK_HEAD, |out| {
            for (id, at) in [(INFO, info), (TRACKS, tracks), (CUES, cues)] {
                nested(out, 0x4DBB, |out| {
                    element(out, 0x53AB, &id.to_be_bytes());
                    element(out, 0x53AC, &at.to_be_bytes());
                });
            }
        });
        out
    };
    let head_len = seek_head(0, 0, 0).len();
    let clusters_at = head_len + info.len() + tracks.len();
    let mut cue_list = Vec::new();
    nested(&mut cue_list, CUES, |out| {
        for (time, at) in &cues {
            nested(out, 0xBB, |out| {
                uint(out, 0xB3, *time as u64);
                nested(out, 0xB7, |out| {
                    uint(out, 0xF7, 1);
                    uint(out, 0xF1, (clusters_at + at) as u64);
                });
            });
        }
    });
    let mut segment = seek_head(
        head_len as u64,
        (head_len + info.len()) as u64,
        (clusters_at + clusters.len()) as u64,
    );
    segment.extend_from_slice(&info);
    segment.extend_from_slice(&tracks);
    segment.extend_from_slice(&clusters);
    segment.extend_from_slice(&cue_list);
    let mut out = Vec::new();
    nested(&mut out, 0x1A45_DFA3, |out| {
        uint(out, 0x4286, 1);
        uint(out, 0x42F7, 1);
        uint(out, 0x42F2, 4);
        uint(out, 0x42F3, 8);
        element(out, 0x4282, b"webm");
        uint(out, 0x4287, 4);
        uint(out, 0x4285, 2);
    });
    element(&mut out, SEGMENT, &segment);
    Ok(out)
}

// Reading back what these write, to join files without encoding them again.

/// A file [`mp4`] or [`webm`] wrote (or one laid out as they lay theirs:
/// one video track, and a sound track if any), read back: its video, and
/// its sound if any.
#[doc(hidden)]
pub fn read(bytes: &[u8]) -> Result<(VideoTrack, Option<AudioTrack>), String> {
    if bytes.get(4..8) == Some(b"ftyp") {
        read_mp4(bytes)
    } else if bytes.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) {
        read_webm(bytes)
    } else {
        Err("neither an MP4 nor a WebM".into())
    }
}

/// `parts`, files of one encoding read back, one after another: each
/// starting where the one before ends, its sound with it. They must share
/// a codec, a size and a description, and all have sound or none.
#[doc(hidden)]
pub fn join(
    parts: Vec<(VideoTrack, Option<AudioTrack>)>,
) -> Result<(VideoTrack, Option<AudioTrack>), String> {
    let mut parts = parts.into_iter();
    let (mut video, mut audio) = parts.next().ok_or("no parts to join")?;
    for (at, (next, sound)) in parts.enumerate() {
        let same = next.codec == video.codec
            && (next.width, next.height) == (video.width, video.height)
            && next.description == video.description;
        if !same {
            return Err(format!(
                "part {} isn't of the first's encoding (codec, size or parameters): it can't be joined without encoding it again",
                at + 2
            ));
        }
        let end = video
            .chunks
            .last()
            .map_or(0, |c| c.timestamp + c.duration as i64);
        let shift = end - next.chunks.first().map_or(0, |c| c.timestamp);
        video.chunks.extend(next.chunks.into_iter().map(|mut c| {
            c.timestamp += shift;
            c
        }));
        audio = match (audio, sound) {
            (None, None) => None,
            (Some(mut audio), Some(sound))
                if sound.codec == audio.codec
                    && sound.description == audio.description
                    && (sound.sample_rate, sound.channels)
                        == (audio.sample_rate, audio.channels) =>
            {
                audio.chunks.extend(sound.chunks.into_iter().map(|mut c| {
                    c.timestamp += shift;
                    c
                }));
                Some(audio)
            }
            _ => {
                return Err(format!(
                    "part {}'s sound isn't the first's: it can't be joined without encoding it again",
                    at + 2
                ));
            }
        };
    }
    Ok((video, audio))
}

/// Times on `timescale` from 0, as chunks' microseconds: each chunk's
/// length to the next one's time.
fn timed(starts: &[u64], end: u64, timescale: u64) -> Vec<(i64, u64)> {
    let micros = |t: u64| (u128::from(t) * 1_000_000 / u128::from(timescale.max(1))) as i64;
    (0..starts.len())
        .map(|at| {
            let next = starts.get(at + 1).copied().unwrap_or(end);
            let start = micros(starts[at]);
            (start, (micros(next) - start).max(0) as u64)
        })
        .collect()
}

fn be(bytes: &[u8], at: usize, n: usize) -> Result<u64, String> {
    let field = bytes
        .get(at..at + n)
        .ok_or("the file ends inside its index")?;
    Ok(field.iter().fold(0, |v, &b| (v << 8) | u64::from(b)))
}

/// Boxes' kinds and bodies.
type Boxes<'a> = Vec<([u8; 4], &'a [u8])>;
/// The boxes in `data`, in order: each one's kind and body.
fn mp4_boxes(mut data: &[u8]) -> Result<Boxes<'_>, String> {
    let mut out = Vec::new();
    while data.len() >= 8 {
        let size = be(data, 0, 4)?;
        let kind: [u8; 4] = data[4..8].try_into().expect("four bytes");
        let (header, size) = match size {
            0 => (8, data.len() as u64),
            1 => (16, be(data, 8, 8)?),
            n => (8, n),
        };
        let size = usize::try_from(size).map_err(|_| "a box too large")?;
        if size < header || size > data.len() {
            return Err(format!(
                "a `{}` box overruns the file",
                String::from_utf8_lossy(&kind)
            ));
        }
        out.push((kind, &data[header..size]));
        data = &data[size..];
    }
    Ok(out)
}

fn mp4_child<'a>(data: &'a [u8], kind: &[u8; 4]) -> Result<&'a [u8], String> {
    mp4_boxes(data)?
        .into_iter()
        .find(|(k, _)| k == kind)
        .map(|(_, body)| body)
        .ok_or_else(|| format!("no `{}` box", String::from_utf8_lossy(kind)))
}

/// The body of the descriptor tagged `tag` in an `esds`' descriptors.
fn es_descriptor(mut data: &[u8], tag: u8) -> Option<&[u8]> {
    while data.len() >= 2 {
        let found = data[0];
        let mut len = 0usize;
        let mut at = 1;
        loop {
            let byte = *data.get(at)?;
            at += 1;
            len = (len << 7) | usize::from(byte & 0x7F);
            if byte & 0x80 == 0 || at > 4 {
                break;
            }
        }
        let body = data.get(at..at + len)?;
        if found == tag {
            return Some(body);
        }
        let inner = match found {
            // ES: its id and flags, and what the flags say follows.
            3 => {
                let flags = *body.get(2)?;
                let mut skip = 3;
                if flags & 0x80 != 0 {
                    skip += 2;
                }
                if flags & 0x40 != 0 {
                    skip += 1 + usize::from(*body.get(skip)?);
                }
                if flags & 0x20 != 0 {
                    skip += 2;
                }
                body.get(skip..)
            }
            // The decoder's configuration: 13 bytes, then its own.
            4 => body.get(13..),
            _ => None,
        };
        if let Some(found) = inner.and_then(|inner| es_descriptor(inner, tag)) {
            return Some(found);
        }
        data = &data[at + len..];
    }
    None
}

enum Read {
    Video(VideoTrack),
    Audio(AudioTrack),
}

fn read_mp4(bytes: &[u8]) -> Result<(VideoTrack, Option<AudioTrack>), String> {
    let moov = mp4_child(bytes, b"moov")?;
    let (mut video, mut audio) = (None, None);
    for (kind, trak) in mp4_boxes(moov)? {
        if &kind != b"trak" {
            continue;
        }
        let mdia = mp4_child(trak, b"mdia")?;
        let mdhd = mp4_child(mdia, b"mdhd")?;
        let timescale = match mdhd.first() {
            Some(1) => be(mdhd, 20, 4)?,
            _ => be(mdhd, 12, 4)?,
        };
        let stbl = mp4_child(mp4_child(mdia, b"minf")?, b"stbl")?;
        let stsd = mp4_child(stbl, b"stsd")?;
        let (entry_kind, entry) = *mp4_boxes(stsd.get(8..).unwrap_or_default())?
            .first()
            .ok_or("a track describes no samples")?;
        // Each sample's length, size and place.
        let stts = mp4_child(stbl, b"stts")?;
        let mut starts = Vec::new();
        let mut time = 0u64;
        for run in 0..be(stts, 4, 4)? as usize {
            let (count, delta) = (be(stts, 8 + run * 8, 4)?, be(stts, 12 + run * 8, 4)?);
            for _ in 0..count {
                starts.push(time);
                time += delta;
            }
        }
        let stsz = mp4_child(stbl, b"stsz")?;
        let (fixed, count) = (be(stsz, 4, 4)?, be(stsz, 8, 4)? as usize);
        let sizes = (0..count)
            .map(|at| {
                if fixed > 0 {
                    Ok(fixed)
                } else {
                    be(stsz, 12 + at * 4, 4)
                }
            })
            .collect::<Result<Vec<_>, _>>()?;
        let offsets = match mp4_child(stbl, b"stco") {
            Ok(stco) => (0..be(stco, 4, 4)? as usize)
                .map(|at| be(stco, 8 + at * 4, 4))
                .collect::<Result<Vec<_>, _>>()?,
            Err(_) => {
                let co64 = mp4_child(stbl, b"co64")?;
                (0..be(co64, 4, 4)? as usize)
                    .map(|at| be(co64, 8 + at * 8, 8))
                    .collect::<Result<Vec<_>, _>>()?
            }
        };
        let stsc = mp4_child(stbl, b"stsc")?;
        let runs = (0..be(stsc, 4, 4)? as usize)
            .map(|at| Ok((be(stsc, 8 + at * 12, 4)?, be(stsc, 12 + at * 12, 4)?)))
            .collect::<Result<Vec<_>, String>>()?;
        let keys = match mp4_child(stbl, b"stss") {
            Ok(stss) => Some(
                (0..be(stss, 4, 4)? as usize)
                    .map(|at| be(stss, 8 + at * 4, 4))
                    .collect::<Result<std::collections::HashSet<_>, _>>()?,
            ),
            Err(_) => None,
        };
        if sizes.len() != starts.len() {
            return Err("a track's sizes and times disagree".into());
        }
        let times = timed(&starts, time, timescale);
        let mut chunks = Vec::with_capacity(sizes.len());
        let mut sample = 0usize;
        for (index, &offset) in offsets.iter().enumerate() {
            let number = index as u64 + 1;
            let per = runs
                .iter()
                .rev()
                .find(|(first, _)| *first <= number)
                .map_or(0, |&(_, per)| per);
            let mut at = offset as usize;
            for _ in 0..per {
                let Some(&size) = sizes.get(sample) else {
                    break;
                };
                let data = bytes
                    .get(at..at + size as usize)
                    .ok_or("a sample lies past the file's end")?;
                let (timestamp, duration) = times[sample];
                chunks.push(Chunk {
                    data: data.to_vec(),
                    timestamp,
                    duration,
                    key: keys
                        .as_ref()
                        .is_none_or(|keys| keys.contains(&(sample as u64 + 1))),
                });
                at += size as usize;
                sample += 1;
            }
        }
        match read_entry(&entry_kind, entry, chunks)? {
            Some(Read::Video(track)) if video.is_none() => video = Some(track),
            Some(Read::Audio(track)) if audio.is_none() => audio = Some(track),
            _ => {}
        }
    }
    Ok((video.ok_or("no video track")?, audio))
}

/// A sample entry's track, given its chunks; none for a kind not written
/// here.
fn read_entry(kind: &[u8; 4], entry: &[u8], chunks: Vec<Chunk>) -> Result<Option<Read>, String> {
    let video = |codec, description, chunks| -> Result<Option<Read>, String> {
        Ok(Some(Read::Video(VideoTrack {
            codec,
            width: be(entry, 24, 2)? as u32,
            height: be(entry, 26, 2)? as u32,
            description,
            chunks,
        })))
    };
    let video_child = |kind: &[u8; 4]| mp4_child(entry.get(78..).unwrap_or_default(), kind);
    match kind {
        b"avc1" | b"avc3" => video(
            VideoCodec::H264,
            Some(video_child(b"avcC")?.to_vec()),
            chunks,
        ),
        b"hvc1" | b"hev1" => video(
            VideoCodec::Hevc,
            Some(video_child(b"hvcC")?.to_vec()),
            chunks,
        ),
        b"vp09" => video(VideoCodec::Vp9, None, chunks),
        b"av01" => video(av1_codec(video_child(b"av1C")?)?, None, chunks),
        b"mp4a" | b"Opus" => {
            let children = entry.get(28..).unwrap_or_default();
            let (codec, description) = if kind == b"mp4a" {
                let esds = mp4_child(children, b"esds")?;
                let config = es_descriptor(esds.get(4..).unwrap_or_default(), 5)
                    .ok_or("AAC with no AudioSpecificConfig")?;
                (AudioCodec::Aac, Some(config.to_vec()))
            } else {
                let dops = mp4_child(children, b"dOps")?;
                let mut head = b"OpusHead".to_vec();
                head.push(1);
                head.push(*dops.get(1).ok_or("a short dOps")?);
                head.extend_from_slice(&(be(dops, 2, 2)? as u16).to_le_bytes());
                head.extend_from_slice(&(be(dops, 4, 4)? as u32).to_le_bytes());
                head.extend_from_slice(&(be(dops, 8, 2)? as u16).to_le_bytes());
                head.push(*dops.get(10).ok_or("a short dOps")?);
                (AudioCodec::Opus, Some(head))
            };
            Ok(Some(Read::Audio(AudioTrack {
                codec,
                sample_rate: (be(entry, 24, 4)? >> 16) as u32,
                channels: be(entry, 16, 2)? as u16,
                description,
                chunks,
            })))
        }
        _ => Ok(None),
    }
}

/// The codec an `av1C` record names.
fn av1_codec(config: &[u8]) -> Result<VideoCodec, String> {
    let (a, b) = (
        *config.get(1).ok_or("a short av1C")?,
        *config.get(2).ok_or("a short av1C")?,
    );
    Ok(VideoCodec::Av1 {
        profile: a >> 5,
        level: a & 0x1F,
        high_tier: b & 0x80 != 0,
        ten_bit: b & 0x40 != 0,
    })
}

/// An EBML number at `at`: its value (the length marker kept for an id,
/// taken off for a size) and its length; a size of all ones is unknown.
fn ebml_number(data: &[u8], at: usize, id: bool) -> Result<(u64, usize, bool), String> {
    let first = *data.get(at).ok_or("the file ends inside an element")?;
    let length = first.leading_zeros() as usize + 1;
    if length > 8 {
        return Err("a malformed element".into());
    }
    let mut value = u64::from(if id { first } else { first & (0xFF >> length) });
    let mut all_ones = value == u64::from(0xFFu8 >> length);
    for byte in data
        .get(at + 1..at + length)
        .ok_or("the file ends inside an element")?
    {
        value = (value << 8) | u64::from(*byte);
        all_ones &= *byte == 0xFF;
    }
    Ok((value, length, !id && all_ones))
}

/// The elements in `data`, in order: each one's id and body (an unknown
/// size runs to the end).
fn ebml_elements(data: &[u8]) -> Result<Vec<(u32, &[u8])>, String> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < data.len() {
        let (id, id_len, _) = ebml_number(data, at, true)?;
        let (size, size_len, unknown) = ebml_number(data, at + id_len, false)?;
        let start = at + id_len + size_len;
        let end = if unknown {
            data.len()
        } else {
            start
                .checked_add(usize::try_from(size).map_err(|_| "an element too large")?)
                .filter(|&end| end <= data.len())
                .ok_or("an element overruns the file")?
        };
        out.push((id as u32, &data[start..end]));
        at = end;
    }
    Ok(out)
}

fn ebml_uint(body: &[u8]) -> u64 {
    body.iter().take(8).fold(0, |v, &b| (v << 8) | u64::from(b))
}

fn ebml_float(body: &[u8]) -> f64 {
    match body.len() {
        4 => f64::from(f32::from_be_bytes(body.try_into().expect("four bytes"))),
        8 => f64::from_be_bytes(body.try_into().expect("eight bytes")),
        _ => 0.,
    }
}

fn read_webm(bytes: &[u8]) -> Result<(VideoTrack, Option<AudioTrack>), String> {
    let segment = ebml_elements(bytes)?
        .into_iter()
        .find(|(id, _)| *id == SEGMENT)
        .map(|(_, body)| body)
        .ok_or("no segment")?;
    let mut scale = 1_000_000u64;
    let mut duration = None;
    // Track number: its codec, private data, size or rate and channels.
    struct Entry {
        codec: Vec<u8>,
        private: Option<Vec<u8>>,
        size: (u32, u32),
        sound: (f64, u16),
        blocks: Vec<(i64, bool, Vec<u8>)>,
    }
    let mut entries: Vec<(u64, Entry)> = Vec::new();
    for (id, body) in ebml_elements(segment)? {
        match id {
            INFO => {
                for (id, body) in ebml_elements(body)? {
                    match id {
                        0x2AD7B1 => scale = ebml_uint(body).max(1),
                        0x4489 => duration = Some(ebml_float(body)),
                        _ => {}
                    }
                }
            }
            TRACKS => {
                for (_, track) in ebml_elements(body)?
                    .into_iter()
                    .filter(|(id, _)| *id == 0xAE)
                {
                    let mut number = 0;
                    let mut entry = Entry {
                        codec: Vec::new(),
                        private: None,
                        size: (0, 0),
                        sound: (48_000., 2),
                        blocks: Vec::new(),
                    };
                    for (id, body) in ebml_elements(track)? {
                        match id {
                            0xD7 => number = ebml_uint(body),
                            0x86 => entry.codec = body.to_vec(),
                            0x63A2 => entry.private = Some(body.to_vec()),
                            0xE0 => {
                                for (id, body) in ebml_elements(body)? {
                                    match id {
                                        0xB0 => entry.size.0 = ebml_uint(body) as u32,
                                        0xBA => entry.size.1 = ebml_uint(body) as u32,
                                        _ => {}
                                    }
                                }
                            }
                            0xE1 => {
                                for (id, body) in ebml_elements(body)? {
                                    match id {
                                        0xB5 => entry.sound.0 = ebml_float(body),
                                        0x9F => entry.sound.1 = ebml_uint(body) as u16,
                                        _ => {}
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                    entries.push((number, entry));
                }
            }
            CLUSTER => {
                let mut time = 0i64;
                for (id, body) in ebml_elements(body)? {
                    let (block, key) = match id {
                        0xE7 => {
                            time = ebml_uint(body) as i64;
                            continue;
                        }
                        0xA3 => (body, None),
                        // A block group: a key frame if it refers to none.
                        0xA0 => {
                            let children = ebml_elements(body)?;
                            let Some((_, block)) = children.iter().find(|(id, _)| *id == 0xA1)
                            else {
                                continue;
                            };
                            (*block, Some(!children.iter().any(|(id, _)| *id == 0xFB)))
                        }
                        _ => continue,
                    };
                    let (track, len, _) = ebml_number(block, 0, false)?;
                    let relative = be(block, len, 2)? as u16 as i16;
                    let flags = *block.get(len + 2).ok_or("a short block")?;
                    if flags & 0x06 != 0 {
                        return Err("laced blocks aren't read here".into());
                    }
                    let data = block[len + 3..].to_vec();
                    if let Some((_, entry)) = entries.iter_mut().find(|(n, _)| *n == track) {
                        let at = time + i64::from(relative);
                        entry
                            .blocks
                            .push((at, key.unwrap_or(flags & 0x80 != 0), data));
                    }
                }
            }
            _ => {}
        }
    }
    let micros = |ticks: i64| (i128::from(ticks) * i128::from(scale) / 1000) as i64;
    let end = duration.map(|d| micros(d.round() as i64));
    let chunks = |blocks: Vec<(i64, bool, Vec<u8>)>, end: Option<i64>| {
        let times: Vec<i64> = blocks.iter().map(|b| micros(b.0)).collect();
        (blocks.into_iter().enumerate())
            .map(|(at, (_, key, data))| {
                let next = times
                    .get(at + 1)
                    .copied()
                    .or(end.filter(|&e| e > times[at]));
                let gap = match next {
                    Some(next) => next - times[at],
                    None if at > 0 => times[at] - times[at - 1],
                    None => 0,
                };
                Chunk {
                    data,
                    timestamp: times[at],
                    duration: gap.max(0) as u64,
                    key,
                }
            })
            .collect::<Vec<_>>()
    };
    let (mut video, mut audio) = (None, None);
    for (_, entry) in entries {
        let codec = String::from_utf8_lossy(&entry.codec).into_owned();
        let video_codec = match codec.as_str() {
            "V_VP9" => Some(VideoCodec::Vp9),
            "V_AV1" => Some(av1_codec(entry.private.as_deref().unwrap_or_default())?),
            "V_MPEG4/ISO/AVC" => Some(VideoCodec::H264),
            "V_MPEGH/ISO/HEVC" => Some(VideoCodec::Hevc),
            _ => None,
        };
        if let Some(codec) = video_codec
            && video.is_none()
        {
            let description = matches!(codec, VideoCodec::H264 | VideoCodec::Hevc)
                .then(|| entry.private.clone())
                .flatten();
            video = Some(VideoTrack {
                codec,
                width: entry.size.0,
                height: entry.size.1,
                description,
                chunks: chunks(entry.blocks, end),
            });
            continue;
        }
        let audio_codec = match codec.as_str() {
            "A_OPUS" => Some(AudioCodec::Opus),
            "A_AAC" => Some(AudioCodec::Aac),
            _ => None,
        };
        if let Some(codec) = audio_codec
            && audio.is_none()
        {
            audio = Some(AudioTrack {
                codec,
                sample_rate: entry.sound.0.round() as u32,
                channels: entry.sound.1,
                description: entry.private,
                chunks: chunks(entry.blocks, None),
            });
        }
    }
    Ok((video.ok_or("no video track")?, audio))
}
