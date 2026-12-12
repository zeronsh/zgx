//! Containers written around what a browser's encoders made (`mux`): the
//! chunks in `data/webcodecs.json` are headless Chrome's WebCodecs output
//! for four 64×48 frames, red on the left and blue on the right, at 30 fps
//! (H.264, HEVC, VP9 and AV1), and 0.1 s of a 440 Hz tone (AAC and Opus).
//! Each file is read back by ffmpeg, where there is one: its frames
//! decoded to their colours, and its sound to the tone.
use zgx_video::mux::{AudioCodec, AudioTrack, Chunk, VideoCodec, VideoTrack, mp4, webm};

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
        assert!(
            out.status.success() && out.stderr.is_empty(),
            "ffmpeg read {name} with: {}",
            String::from_utf8_lossy(&out.stderr)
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
    let Some((frames, samples)) = decoded(name, bytes, sounds) else {
        eprintln!("no ffmpeg: {name} not read back");
        return;
    };
    let frame = 64 * 48 * 3;
    assert_eq!(frames.len(), 4 * frame, "{name}: four frames");
    for at in 0..4 {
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
