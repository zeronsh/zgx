//! An animated WebP's frames, timed as browsers time them.
use std::time::Duration;

/// `chunk`'s four-letter name, its size and its bytes, padded to even.
fn chunk(name: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut out = name.to_vec();
    out.extend((body.len() as u32).to_le_bytes());
    out.extend(body);
    if body.len() % 2 == 1 {
        out.push(0);
    }
    out
}
fn u24(v: u32) -> [u8; 3] {
    let [a, b, c, _] = v.to_le_bytes();
    [a, b, c]
}

/// A 2 by 1 animated WebP of one lossless frame for each of `durations`, in
/// milliseconds.
fn animated(durations: &[u32]) -> Vec<u8> {
    let mut still = Vec::new();
    image::codecs::webp::WebPEncoder::new_lossless(&mut still)
        .encode(
            &[255, 0, 0, 255, 0, 0, 255, 255],
            2,
            1,
            image::ExtendedColorType::Rgba8,
        )
        .unwrap();
    // The still file's VP8L chunk: past "RIFF", its size and "WEBP".
    let vp8l = &still[12..];
    assert_eq!(&vp8l[..4], b"VP8L");
    let mut body = b"WEBP".to_vec();
    let mut vp8x = vec![0x02 | 0x10, 0, 0, 0];
    vp8x.extend(u24(1));
    vp8x.extend(u24(0));
    body.extend(chunk(b"VP8X", &vp8x));
    body.extend(chunk(b"ANIM", &[0, 0, 0, 0, 0, 0]));
    for &ms in durations {
        let mut frame = Vec::new();
        frame.extend(u24(0));
        frame.extend(u24(0));
        frame.extend(u24(1));
        frame.extend(u24(0));
        frame.extend(u24(ms));
        frame.push(0);
        frame.extend(vp8l);
        body.extend(chunk(b"ANMF", &frame));
    }
    let mut file = b"RIFF".to_vec();
    file.extend((body.len() as u32).to_le_bytes());
    file.extend(body);
    file
}

/// A frame of 10 ms or less, 0 included, shows for 100 ms as browsers show
/// it, rather than the file failing to show at all; longer ones as long as
/// they say.
#[test]
fn an_animated_webps_frames_of_ten_ms_or_less_show_a_hundred_as_in_browsers() {
    let data = zgx_gpu::assets::decode_webp_animation(&animated(&[0, 10, 11, 40])).unwrap();
    let durations: Vec<_> = data.frames().iter().map(|f| f.duration).collect();
    let ms = Duration::from_millis;
    assert_eq!(durations, [ms(100), ms(100), ms(11), ms(40)]);
}
