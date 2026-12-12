// zgx-dom's encoders (the `codecs` feature): the browser's WebCodecs, for a
// video exported in the page. Rust draws each frame and hands its RGBA
// pixels here; the encoded chunks are kept here, in order, until Rust takes
// them all at the end and puts them in a container (zgx-video's `mux`).

// Waits while more than `room` of an encoder's inputs wait to be encoded,
// so frames don't pile up in memory faster than they're encoded.
async function drain(encoder, room) {
  while (encoder.encodeQueueSize > room) {
    await new Promise((resolve) => encoder.addEventListener("dequeue", resolve, { once: true }));
  }
}

function kept(state) {
  return (chunk, meta) => {
    const data = new Uint8Array(chunk.byteLength);
    chunk.copyTo(data);
    state.chunks.push({ data, key: chunk.type === "key", timestamp: chunk.timestamp, duration: chunk.duration || 0 });
    const description = meta && meta.decoderConfig && meta.decoderConfig.description;
    if (description && !state.description) {
      state.description = new Uint8Array(ArrayBuffer.isView(description) ? description.buffer.slice(description.byteOffset, description.byteOffset + description.byteLength) : description.slice(0));
    }
  };
}

function failed(state) {
  return (error) => {
    state.error = String((error && error.message) || error);
  };
}

// The first of `codecs` the browser encodes at `width`×`height`, as
// { encoder state, codec }; null where it encodes none.
export async function zgx_codecs_video_open(codecs, width, height, fps, bitrate) {
  if (typeof VideoEncoder === "undefined") throw "this browser has no WebCodecs VideoEncoder";
  for (const codec of codecs) {
    const config = { codec, width, height, bitrate, framerate: fps, latencyMode: "quality" };
    if (codec.startsWith("avc1")) config.avc = { format: "avc" };
    if (codec.startsWith("hvc1") || codec.startsWith("hev1")) config.hevc = { format: "hevc" };
    let supported = false;
    try {
      supported = (await VideoEncoder.isConfigSupported(config)).supported;
    } catch (_) {}
    if (!supported) continue;
    const state = { chunks: [], description: null, error: null };
    state.encoder = new VideoEncoder({ output: kept(state), error: failed(state) });
    state.encoder.configure(config);
    return { state, codec };
  }
  return null;
}

// A frame of RGBA pixels (copied now), shown at `timestamp` for `duration`
// microseconds; waits while the encoder is behind.
export async function zgx_codecs_video_frame(state, rgba, width, height, timestamp, duration, key) {
  if (state.error) throw state.error;
  const frame = new VideoFrame(rgba, { format: "RGBA", codedWidth: width, codedHeight: height, timestamp, duration });
  try {
    state.encoder.encode(frame, { keyFrame: key });
  } finally {
    frame.close();
  }
  await drain(state.encoder, 2);
  if (state.error) throw state.error;
}

// The first of `codecs` the browser encodes sound in at `sampleRate` and
// `channels`, as { encoder state, codec }; null where it encodes none.
export async function zgx_codecs_audio_open(codecs, sampleRate, channels, bitrate) {
  if (typeof AudioEncoder === "undefined") throw "this browser has no WebCodecs AudioEncoder";
  for (const codec of codecs) {
    const config = { codec, sampleRate, numberOfChannels: channels, bitrate };
    if (codec.startsWith("mp4a")) config.aac = { format: "aac" };
    let supported = false;
    try {
      supported = (await AudioEncoder.isConfigSupported(config)).supported;
    } catch (_) {}
    if (!supported) continue;
    const state = { chunks: [], description: null, error: null, sampleRate, channels };
    state.encoder = new AudioEncoder({ output: kept(state), error: failed(state) });
    state.encoder.configure(config);
    return { state, codec };
  }
  return null;
}

// `frames` samples a channel, the channels one after another (copied now),
// starting at `timestamp` microseconds.
export async function zgx_codecs_audio_samples(state, planar, frames, timestamp) {
  if (state.error) throw state.error;
  const data = new AudioData({
    format: "f32-planar",
    sampleRate: state.sampleRate,
    numberOfFrames: frames,
    numberOfChannels: state.channels,
    timestamp,
    data: planar,
  });
  try {
    state.encoder.encode(data);
  } finally {
    data.close();
  }
  await drain(state.encoder, 4);
  if (state.error) throw state.error;
}

// All encoded, the encoder closed: its description (or null) and chunks,
// as one buffer of their bytes and, for each, its size, key flag, time and
// length.
export async function zgx_codecs_finish(state) {
  try {
    await state.encoder.flush();
  } catch (error) {
    failed(state)(error);
  }
  try {
    state.encoder.close();
  } catch (_) {}
  if (state.error) throw state.error;
  const total = state.chunks.reduce((sum, chunk) => sum + chunk.data.length, 0);
  const bytes = new Uint8Array(total);
  const sizes = new Uint32Array(state.chunks.length);
  const keys = new Uint8Array(state.chunks.length);
  const times = new Float64Array(state.chunks.length);
  const durations = new Float64Array(state.chunks.length);
  let at = 0;
  state.chunks.forEach((chunk, i) => {
    bytes.set(chunk.data, at);
    at += chunk.data.length;
    sizes[i] = chunk.data.length;
    keys[i] = chunk.key ? 1 : 0;
    times[i] = chunk.timestamp;
    durations[i] = chunk.duration;
  });
  state.chunks = [];
  return { description: state.description, bytes, sizes, keys, times, durations };
}

// Stops it, dropping what it holds (an export stopped or failed).
export function zgx_codecs_close(state) {
  try {
    state.encoder.close();
  } catch (_) {}
  state.chunks = [];
}
