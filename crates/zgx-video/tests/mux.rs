//! Containers written around what a browser's encoders made (`mux`): the
//! chunks in `data/webcodecs.json` are headless Chrome's WebCodecs output
//! for four 64×48 frames, red on the left and blue on the right, at 30 fps
//! (H.264, HEVC, VP9 and AV1), and 0.1 s of a 440 Hz tone (AAC and Opus).
//! Each file is read back by ffmpeg, where there is one: its frames
//! decoded to their colours, and its sound to the tone.
use zgx_video::mux::{
    AudioCodec, AudioTrack, Chunk, VideoCodec, VideoTrack, join, mp4, read, webm,
};

fn fixture(name: &str) -> (Option<Vec<u8>>, Vec<Chunk>) {
    let text = include_str!("data/webcodecs.json");
    let all: serde_json::Value = serde_json::from_str(text).unwrap();
    let one = &all[name];
    let hex = |text: &str| -> Vec<u8> {
        (0..text.len())
            .step_by(2)
            .map(|at| u8::from_str_radix(&text[at..at + 2], 16).unwrap())
            .collect()
    };
    let description = one["description"].as_str().map(hex);
    let chunks = (one["chunks"].as_array().unwrap().iter())
        .map(|chunk| Chunk {
            data: hex(chunk["data"].as_str().unwrap()),
            timestamp: chunk["timestamp"].as_i64().unwrap(),
            duration: chunk["duration"].as_u64().unwrap(),
            key: chunk["key"].as_bool().unwrap(),
        })
        .collect();
    (description, chunks)
}

fn video(codec: VideoCodec, name: &str) -> VideoTrack {
    let (description, chunks) = fixture(name);
    VideoTrack {
        codec,
        width: 64,
        height: 48,
        description,
        chunks,
    }
}

fn audio(codec: AudioCodec, name: &str) -> AudioTrack {
    let (description, chunks) = fixture(name);
    AudioTrack {
        codec,
        sample_rate: 48_000,
        channels: 2,
        description,
        chunks,
    }
}

const AV1: VideoCodec = VideoCodec::Av1 {
    profile: 0,
    level: 4,
    high_tier: false,
    ten_bit: false,
};

/// What ffmpeg decodes `bytes` (a file named `name`) to: its frames as RGB,
/// and its sound as 16-bit samples if it `sounds` (if not, ffmpeg finds no
/// stream to decode). None without ffmpeg.
fn decoded(name: &str, bytes: &[u8], sounds: bool) -> Option<(Vec<u8>, Vec<i16>)> {
    let ffmpeg = zgx_video::encode::ffmpeg()?;
    let dir = std::env::temp_dir().join(format!("zgx-video-mux-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(name);
    std::fs::write(&file, bytes).unwrap();
    let run = |args: &[&str]| {
        let out = std::process::Command::new(&ffmpeg)
            .args(["-v", "error", "-i"])
            .arg(&file)
            .args(args)
            .output()
            .unwrap();
        // ffmpeg 8.0 (Ubuntu 26.04's) says this of any Matroska file's Opus
        // track as it probes it, one it wrote itself too, and then decodes
        // every packet; 8.1 says nothing.
        let said = String::from_utf8_lossy(&out.stderr);
        let errors = (said.lines())
            .filter(|line| !line.ends_with("] Error parsing Opus packet header."))
            .collect::<Vec<_>>();
        assert!(
            out.status.success() && errors.is_empty(),
            "ffmpeg read {name} with: {said}"
        );
        out.stdout
    };
    let frames = run(&["-f", "rawvideo", "-pix_fmt", "rgb24", "-"]);
    let sound = match sounds {
        true => run(&["-vn", "-f", "s16le", "-ac", "1", "-ar", "48000", "-"]),
        false => Vec::new(),
    };
    let _ = std::fs::remove_file(&file);
    let samples = sound
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&pair| i16::from_le_bytes(pair))
        .collect();
    Some((frames, samples))
}

/// Four frames, red on the left and blue on the right, and the tone if
/// `sounds`.
fn plays(name: &str, bytes: &[u8], sounds: bool) {
    plays_frames(name, bytes, sounds, 4);
}
/// `count` such frames.
fn plays_frames(name: &str, bytes: &[u8], sounds: bool, count: usize) {
    let Some((frames, samples)) = decoded(name, bytes, sounds) else {
        eprintln!("no ffmpeg: {name} not read back");
        return;
    };
    let frame = 64 * 48 * 3;
    assert_eq!(frames.len(), count * frame, "{name}: {count} frames");
    for at in 0..count {
        let pixel = |x: usize, y: usize| &frames[at * frame + (y * 64 + x) * 3..][..3];
        let (left, right) = (pixel(10, 24), pixel(54, 24));
        assert!(
            left[0] > 160 && left[2] < 90,
            "{name}: frame {at}'s left is red: {left:?}"
        );
        assert!(
            right[2] > 160 && right[0] < 90,
            "{name}: frame {at}'s right is blue: {right:?}"
        );
    }
    if sounds {
        let loud = samples
            .iter()
            .map(|s| i32::from(*s).abs())
            .max()
            .unwrap_or(0);
        assert!(loud > 8_000, "{name}: the tone sounds (peak {loud})");
    }
}

#[test]
fn mp4s_of_each_codec_play() {
    let cases = [
        (
            "h264-aac.mp4",
            video(VideoCodec::H264, "h264"),
            Some(audio(AudioCodec::Aac, "aac")),
        ),
        (
            "h264-opus.mp4",
            video(VideoCodec::H264, "h264"),
            Some(audio(AudioCodec::Opus, "opus")),
        ),
        (
            "hevc-aac.mp4",
            video(VideoCodec::Hevc, "hevc"),
            Some(audio(AudioCodec::Aac, "aac")),
        ),
        (
            "av1-opus.mp4",
            video(AV1, "av1"),
            Some(audio(AudioCodec::Opus, "opus")),
        ),
        ("vp9.mp4", video(VideoCodec::Vp9, "vp9"), None),
        ("h264.mp4", video(VideoCodec::H264, "h264"), None),
    ];
    for (name, video, audio) in cases {
        let bytes = mp4(&video, audio.as_ref()).unwrap();
        assert_eq!(&bytes[4..8], b"ftyp", "{name}");
        // Its index first, so it plays as it loads.
        let ftyp = u32::from_be_bytes(bytes[..4].try_into().unwrap()) as usize;
        assert_eq!(&bytes[ftyp + 4..ftyp + 8], b"moov", "{name}");
        plays(name, &bytes, audio.is_some());
    }
}

#[test]
fn webms_play() {
    let cases = [
        (
            "vp9-opus.webm",
            video(VideoCodec::Vp9, "vp9"),
            Some(audio(AudioCodec::Opus, "opus")),
        ),
        ("vp9.webm", video(VideoCodec::Vp9, "vp9"), None),
        (
            "av1-opus.webm",
            video(AV1, "av1"),
            Some(audio(AudioCodec::Opus, "opus")),
        ),
    ];
    for (name, video, audio) in cases {
        let bytes = webm(&video, audio.as_ref()).unwrap();
        assert_eq!(&bytes[..4], [0x1A, 0x45, 0xDF, 0xA3], "{name}: EBML");
        plays(name, &bytes, audio.is_some());
    }
}

#[test]
fn what_a_container_cant_hold_is_said() {
    let h264 = video(VideoCodec::H264, "h264");
    let vp9 = video(VideoCodec::Vp9, "vp9");
    let aac = audio(AudioCodec::Aac, "aac");
    assert!(webm(&h264, None).unwrap_err().contains("MP4"));
    assert!(webm(&vp9, Some(&aac)).unwrap_err().contains("Opus"));
    let mut bare = h264.clone();
    bare.description = None;
    assert!(mp4(&bare, None).unwrap_err().contains("description"));
    let mut late = h264.clone();
    late.chunks.swap(1, 2);
    assert!(mp4(&late, None).unwrap_err().contains("reordered"));
    let mut keyless = h264;
    keyless.chunks.remove(0);
    assert!(mp4(&keyless, None).unwrap_err().contains("key frame"));
}

/// `read` gives back what was muxed: each chunk's bytes, key and time (a
/// WebM's to the millisecond), the codec, size and descriptions.
fn reads_back(name: &str, bytes: &[u8], video: &VideoTrack, audio: Option<&AudioTrack>) {
    let (got, sound) = read(bytes).unwrap_or_else(|why| panic!("{name}: {why}"));
    assert_eq!(got.codec, video.codec, "{name}");
    assert_eq!((got.width, got.height), (64, 48), "{name}");
    if matches!(video.codec, VideoCodec::H264 | VideoCodec::Hevc) {
        assert_eq!(
            got.description, video.description,
            "{name}: its description"
        );
    }
    assert_eq!(got.chunks.len(), video.chunks.len(), "{name}: its frames");
    let start = video.chunks[0].timestamp;
    for (got, put) in got.chunks.iter().zip(&video.chunks) {
        // AV1's leading temporal delimiter isn't kept in a container.
        assert!(put.data.ends_with(&got.data), "{name}: a frame's bytes");
        assert_eq!(got.key, put.key, "{name}: a frame's key");
        assert!(
            (got.timestamp - (put.timestamp - start)).abs() < 1000,
            "{name}: a frame's time, {} for {}",
            got.timestamp,
            put.timestamp
        );
    }
    match (sound, audio) {
        (Some(got), Some(put)) => {
            assert_eq!(got.codec, put.codec, "{name}: its sound's codec");
            assert_eq!(got.chunks.len(), put.chunks.len(), "{name}: its sound");
            assert!(
                got.chunks
                    .iter()
                    .zip(&put.chunks)
                    .all(|(g, p)| g.data == p.data)
            );
            if put.codec == AudioCodec::Aac {
                assert_eq!(got.description, put.description, "{name}: AAC's config");
            }
        }
        (None, None) => {}
        (got, _) => panic!("{name}: sound read back as {:?}", got.map(|g| g.codec)),
    }
}

#[test]
fn what_is_muxed_reads_back() {
    let opus = audio(AudioCodec::Opus, "opus");
    let aac = audio(AudioCodec::Aac, "aac");
    let h264 = video(VideoCodec::H264, "h264");
    let hevc = video(VideoCodec::Hevc, "hevc");
    let vp9 = video(VideoCodec::Vp9, "vp9");
    let av1 = video(AV1, "av1");
    for (name, video, audio) in [
        ("h264-aac.mp4", &h264, Some(&aac)),
        ("hevc-opus.mp4", &hevc, Some(&opus)),
        ("av1.mp4", &av1, None),
        ("vp9.mp4", &vp9, None),
    ] {
        reads_back(name, &mp4(video, audio).unwrap(), video, audio);
    }
    for (name, video, audio) in [
        ("vp9-opus.webm", &vp9, Some(&opus)),
        ("av1.webm", &av1, None),
    ] {
        reads_back(name, &webm(video, audio).unwrap(), video, audio);
    }
    assert!(read(b"not a video").is_err());
}

#[test]
fn files_of_one_encoding_join_one_after_another() {
    let opus = audio(AudioCodec::Opus, "opus");
    for (name, file) in [
        (
            "joined.mp4",
            mp4(&video(VideoCodec::H264, "h264"), None).unwrap(),
        ),
        (
            "joined.webm",
            webm(&video(VideoCodec::Vp9, "vp9"), Some(&opus)).unwrap(),
        ),
    ] {
        let part = read(&file).unwrap();
        let (video, audio) = join(vec![part.clone(), part.clone()]).unwrap();
        assert_eq!(video.chunks.len(), 8, "{name}");
        // The second starts where the first ends.
        let first_end = part.0.chunks[3].timestamp + part.0.chunks[3].duration as i64;
        assert_eq!(video.chunks[4].timestamp, first_end, "{name}");
        assert!(
            video.chunks[4].key,
            "{name}: the second part starts on its key frame"
        );
        assert_eq!(
            audio.is_some(),
            name.ends_with("webm"),
            "{name}: its sound joined too"
        );
        let bytes = match name.ends_with("mp4") {
            true => mp4(&video, audio.as_ref()).unwrap(),
            false => webm(&video, audio.as_ref()).unwrap(),
        };
        plays_frames(name, &bytes, false, 8);
    }
    // Parts of different encodings aren't joined.
    let h264 = read(&mp4(&video(VideoCodec::H264, "h264"), None).unwrap()).unwrap();
    let hevc = read(&mp4(&video(VideoCodec::Hevc, "hevc"), None).unwrap()).unwrap();
    assert!(
        join(vec![h264.clone(), hevc])
            .unwrap_err()
            .contains("part 2")
    );
    let sounding = read(&mp4(&video(VideoCodec::H264, "h264"), Some(&opus)).unwrap()).unwrap();
    assert!(join(vec![h264, sounding]).unwrap_err().contains("sound"));
    assert!(join(Vec::new()).is_err());
}
