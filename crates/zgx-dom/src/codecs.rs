//! The browser's video and sound encoders (WebCodecs, `js/zgx-codecs.js`),
//! for a video exported in the page: frames and samples in, encoded chunks
//! out, in order, for a container (zgx-video's `mux`) to hold.

use js_sys::{Float64Array, Reflect, Uint8Array, Uint32Array};
use wasm_bindgen::{JsCast, JsValue, prelude::*};
use wasm_bindgen_futures::JsFuture;

#[wasm_bindgen(module = "/js/zgx-codecs.js")]
extern "C" {
    fn zgx_codecs_video_open(
        codecs: Vec<String>,
        width: u32,
        height: u32,
        fps: f64,
        bitrate: f64,
    ) -> js_sys::Promise;
    fn zgx_codecs_video_frame(
        state: &JsValue,
        rgba: &[u8],
        width: u32,
        height: u32,
        timestamp: f64,
        duration: f64,
        key: bool,
    ) -> js_sys::Promise;
    fn zgx_codecs_audio_open(
        codecs: Vec<String>,
        sample_rate: u32,
        channels: u32,
        bitrate: f64,
    ) -> js_sys::Promise;
    fn zgx_codecs_audio_samples(
        state: &JsValue,
        planar: &[f32],
        frames: u32,
        timestamp: f64,
    ) -> js_sys::Promise;
    fn zgx_codecs_finish(state: &JsValue) -> js_sys::Promise;
    fn zgx_codecs_close(state: &JsValue);
}

/// What the page said went wrong.
fn said(error: JsValue) -> String {
    error
        .as_string()
        .or_else(|| (error.dyn_ref::<js_sys::Error>()).map(|error| String::from(error.message())))
        .unwrap_or_else(|| format!("{error:?}"))
}

async fn awaited(promise: js_sys::Promise) -> Result<JsValue, String> {
    JsFuture::from(promise).await.map_err(said)
}

fn field(object: &JsValue, name: &str) -> JsValue {
    Reflect::get(object, &JsValue::from_str(name)).unwrap_or(JsValue::UNDEFINED)
}

/// An encoded frame, or a stretch of sound.
#[derive(Clone, Debug, Default)]
pub struct Chunk {
    /// Its bytes.
    pub data: Vec<u8>,
    /// When it's shown, in microseconds.
    pub timestamp: i64,
    /// How long, in microseconds.
    pub duration: u64,
    /// Whether it's decoded on its own.
    pub key: bool,
}

/// What an encoder made: the codec's description of its stream, if it gave
/// one, and the chunks.
#[derive(Clone, Debug, Default)]
pub struct Encoded {
    /// `decoderConfig.description`.
    pub description: Option<Vec<u8>>,
    /// In order.
    pub chunks: Vec<Chunk>,
}

/// An encoder, open: closed if dropped before it's finished.
struct Open(Option<JsValue>);
impl Open {
    fn state(&self) -> &JsValue {
        self.0.as_ref().expect("open until finished")
    }
    async fn finish(mut self) -> Result<Encoded, String> {
        let state = self.0.take().expect("open until finished");
        let made = awaited(zgx_codecs_finish(&state)).await?;
        let description = field(&made, "description");
        let description = (!description.is_null()).then(|| Uint8Array::new(&description).to_vec());
        let bytes = Uint8Array::new(&field(&made, "bytes")).to_vec();
        let sizes = Uint32Array::new(&field(&made, "sizes")).to_vec();
        let keys = Uint8Array::new(&field(&made, "keys")).to_vec();
        let times = Float64Array::new(&field(&made, "times")).to_vec();
        let durations = Float64Array::new(&field(&made, "durations")).to_vec();
        let mut at = 0;
        let chunks = (sizes.iter().enumerate())
            .map(|(index, &size)| {
                let size = size as usize;
                let data = bytes[at..at + size].to_vec();
                at += size;
                Chunk {
                    data,
                    timestamp: times[index] as i64,
                    duration: durations[index].max(0.) as u64,
                    key: keys[index] != 0,
                }
            })
            .collect();
        Ok(Encoded {
            description,
            chunks,
        })
    }
}
impl Drop for Open {
    fn drop(&mut self) {
        if let Some(state) = self.0.take() {
            zgx_codecs_close(&state);
        }
    }
}

/// The first of `codecs` the browser can open, opened by `open`.
async fn first(promise: js_sys::Promise) -> Result<Option<(Open, String)>, String> {
    let opened = awaited(promise).await?;
    if opened.is_null() || opened.is_undefined() {
        return Ok(None);
    }
    let codec = field(&opened, "codec").as_string().unwrap_or_default();
    Ok(Some((Open(Some(field(&opened, "state"))), codec)))
}

/// A video encoder: RGBA frames in.
pub struct VideoEncoder {
    open: Open,
    width: u32,
    height: u32,
}
impl VideoEncoder {
    /// The first of `codecs` (WebCodecs' codec strings) the browser encodes
    /// at `width`×`height`, at about `bitrate` bits a second, and which one;
    /// `None` if it encodes none of them.
    pub async fn open(
        codecs: &[&str],
        width: u32,
        height: u32,
        fps: f64,
        bitrate: f64,
    ) -> Result<Option<(Self, String)>, String> {
        let codecs = codecs.iter().map(|&codec| codec.to_owned()).collect();
        let opened = first(zgx_codecs_video_open(codecs, width, height, fps, bitrate)).await?;
        Ok(opened.map(|(open, codec)| {
            (
                Self {
                    open,
                    width,
                    height,
                },
                codec,
            )
        }))
    }
    /// A frame, `rgba` its pixels a row at a time, shown at `timestamp` for
    /// `duration` microseconds; a key frame if `key`. Waits while the
    /// encoder is behind.
    pub async fn frame(
        &self,
        rgba: &[u8],
        timestamp: f64,
        duration: f64,
        key: bool,
    ) -> Result<(), String> {
        let (width, height) = (self.width, self.height);
        let promise = zgx_codecs_video_frame(
            self.open.state(),
            rgba,
            width,
            height,
            timestamp,
            duration,
            key,
        );
        awaited(promise).await.map(drop)
    }
    /// Everything encoded: the stream's description and its chunks.
    pub async fn finish(self) -> Result<Encoded, String> {
        self.open.finish().await
    }
}

/// A sound encoder: 32-bit float samples in.
pub struct AudioEncoder {
    open: Open,
    channels: u32,
}
impl AudioEncoder {
    /// The first of `codecs` the browser encodes `channels` channels in at
    /// `sample_rate`, at about `bitrate` bits a second, and which one;
    /// `None` if it encodes none of them.
    pub async fn open(
        codecs: &[&str],
        sample_rate: u32,
        channels: u32,
        bitrate: f64,
    ) -> Result<Option<(Self, String)>, String> {
        let codecs = codecs.iter().map(|&codec| codec.to_owned()).collect();
        let opened = first(zgx_codecs_audio_open(
            codecs,
            sample_rate,
            channels,
            bitrate,
        ))
        .await?;
        Ok(opened.map(|(open, codec)| (Self { open, channels }, codec)))
    }
    /// Samples, each channel's in a row after the one before
    /// (`planar.len()` a multiple of the channels), from `timestamp`
    /// microseconds.
    pub async fn samples(&self, planar: &[f32], timestamp: f64) -> Result<(), String> {
        let frames = planar.len() as u32 / self.channels.max(1);
        let promise = zgx_codecs_audio_samples(self.open.state(), planar, frames, timestamp);
        awaited(promise).await.map(drop)
    }
    /// Everything encoded: the stream's description and its chunks.
    pub async fn finish(self) -> Result<Encoded, String> {
        self.open.finish().await
    }
}
