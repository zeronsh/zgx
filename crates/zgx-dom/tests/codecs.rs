//! The browser's encoders (`codecs`): frames and samples in, chunks out in
//! order, the first a key frame, with the codec's description where it has
//! one; a codec the browser doesn't encode is skipped for the next.
#![cfg(target_arch = "wasm32")]

use wasm_bindgen_test::*;
use zgx_dom::codecs::{AudioEncoder, VideoEncoder};

wasm_bindgen_test_configure!(run_in_browser);

#[wasm_bindgen_test]
async fn frames_encode_in_order() {
    let (width, height) = (64, 48);
    let (encoder, codec) =
        VideoEncoder::open(&["no-such-codec", "vp09.00.10.08"], width, height, 30., 4e5)
            .await
            .unwrap()
            .expect("VP9, after a codec it can't");
    assert_eq!(codec, "vp09.00.10.08");
    let pixels = [200u8, 30, 30, 255].repeat((width * height) as usize);
    for frame in 0..5 {
        let at = (f64::from(frame) * 1e6 / 30.).round();
        encoder
            .frame(&pixels, at, 1e6 / 30., frame == 0)
            .await
            .unwrap();
    }
    let encoded = encoder.finish().await.unwrap();
    assert_eq!(encoded.chunks.len(), 5);
    assert!(encoded.chunks[0].key, "a key frame first");
    let times: Vec<i64> = encoded.chunks.iter().map(|c| c.timestamp).collect();
    assert_eq!(times, [0, 33333, 66667, 100000, 133333]);
    assert!(encoded.chunks.iter().all(|c| !c.data.is_empty()));
}

#[wasm_bindgen_test]
async fn h264_says_its_description() {
    let Some((encoder, _)) = VideoEncoder::open(&["avc1.42001f"], 64, 48, 30., 4e5)
        .await
        .unwrap()
    else {
        // (A Chromium without an H.264 encoder.)
        return;
    };
    let pixels = [30u8, 30, 200, 255].repeat(64 * 48);
    encoder.frame(&pixels, 0., 33333., true).await.unwrap();
    let encoded = encoder.finish().await.unwrap();
    let description = encoded.description.expect("avcC");
    assert_eq!(description[0], 1, "an AVCDecoderConfigurationRecord");
}

#[wasm_bindgen_test]
async fn sound_encodes_as_opus() {
    let (encoder, codec) = AudioEncoder::open(&["opus"], 48_000, 2, 64_000.)
        .await
        .unwrap()
        .expect("Opus");
    assert_eq!(codec, "opus");
    let frames = 4_800;
    let tone: Vec<f32> = (0..frames)
        .map(|i| (i as f32 * 440. * std::f32::consts::TAU / 48_000.).sin() * 0.5)
        .collect();
    let planar = [tone.clone(), tone].concat();
    encoder.samples(&planar, 0.).await.unwrap();
    let encoded = encoder.finish().await.unwrap();
    assert!(encoded.chunks.len() >= 5, "{} chunks", encoded.chunks.len());
    let head = encoded.description.expect("an OpusHead");
    assert!(head.starts_with(b"OpusHead"));
}

#[wasm_bindgen_test]
async fn none_it_can_encode_is_none() {
    let opened = VideoEncoder::open(&["no-such-codec"], 64, 48, 30., 4e5)
        .await
        .unwrap();
    assert!(opened.is_none());
}
