//! Sound in space (zgx-audio's `spatial`): how loud an emitter is at a
//! distance, in its cone, through the air; where it sits between the
//! speakers; how its pitch moves as it passes. Pure functions on the
//! caller's thread, and an emitter's update sending its voice the gain,
//! pan and pitch (and its bus's low pass the air's cutoff) as ramps.
//!
//! Coordinates are right-handed, y up, the listener looking down -z by
//! default (glTF's and OpenAL's).
use super::audio::{cell, effect_handle_of};
use std::ffi::c_void;
use zgx_audio::spatial::{self, Cone, Emitter, Falloff, Listener, Placement};

/// The app's own fall-off: its gain at `distance`, kept from 0 to 1.
/// Called on the caller's thread, during an update or a place.
pub type FalloffFn =
    unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, distance: f32) -> f32;

/// How an emitter's gain falls with distance: `kind` 0 the inverse law, 1
/// linear, 2 exponential, from 1 at `reference` (and nearer) to what the
/// curve gives at `max` (and further, where it holds), by `rolloff`; or,
/// `curve` given, the app's own.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawFalloff {
    pub kind: u32,
    pub reference: f32,
    pub max: f32,
    pub rolloff: f32,
    pub curve: Option<FalloffFn>,
    pub data: *mut c_void,
    pub user: *mut c_void,
}
/// The app's curve with its words: called on the thread placing it.
struct Curve(FalloffFn, usize, usize);
// SAFETY: called only on the thread that placed the emitter, during the
// call: the Falloff never leaves it.
unsafe impl Send for Curve {}
// SAFETY: as above.
unsafe impl Sync for Curve {}
fn falloff(f: &RawFalloff) -> Falloff {
    if let Some(curve) = f.curve {
        let curve = Curve(curve, f.data as usize, f.user as usize);
        return Falloff::custom(move |distance| {
            let Curve(f, data, user) = &curve;
            // SAFETY: the caller's: a function of this type, its words live
            // for the call.
            unsafe { f(*data as *mut c_void, *user as *mut c_void, distance) }
        });
    }
    let (reference, max, rolloff) = (f.reference, f.max, f.rolloff);
    match f.kind {
        1 => Falloff::Linear {
            reference,
            max,
            rolloff,
        },
        2 => Falloff::Exponential {
            reference,
            max,
            rolloff,
        },
        _ => Falloff::Inverse {
            reference,
            max,
            rolloff,
        },
    }
}

/// Where an emitter sends its sound: whole within `inner` degrees of its
/// direction (the cone's full angle), `outer_gain` past `outer`, in a
/// straight line between.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawCone {
    pub inner: f32,
    pub outer: f32,
    pub outer_gain: f32,
}
/// Where the sound is heard from: a position, which way is ahead and which
/// up, and how fast it moves (for Doppler).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawListener {
    pub position: [f32; 3],
    pub forward: [f32; 3],
    pub up: [f32; 3],
    pub velocity: [f32; 3],
}
fn listener(l: &RawListener) -> Listener {
    Listener {
        position: l.position,
        forward: l.forward,
        up: l.up,
        velocity: l.velocity,
    }
}
/// A sound at a place: how it falls off, its cone (if `coned`), which way
/// it faces, its own gain and its Doppler factor (1 as the air would, 0
/// none).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawEmitter {
    pub falloff: RawFalloff,
    pub coned: bool,
    pub cone: RawCone,
    pub facing: [f32; 3],
    pub gain: f32,
    pub doppler: f32,
}
/// What an emitter's voice is given for where it is.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct RawPlacement {
    pub gain: f32,
    pub pan: f32,
    pub pitch: f32,
    pub cutoff: f32,
}
fn placement(p: Placement) -> RawPlacement {
    RawPlacement {
        gain: p.gain,
        pan: p.pan,
        pitch: p.pitch,
        cutoff: p.cutoff,
    }
}
fn emitter(e: &RawEmitter, voice: zgx_audio::Voice) -> Emitter {
    let mut emitter = Emitter::new(voice, falloff(&e.falloff));
    emitter.cone = e
        .coned
        .then(|| Cone::new(e.cone.inner, e.cone.outer, e.cone.outer_gain));
    emitter.facing = e.facing;
    emitter.gain = e.gain;
    emitter.doppler = e.doppler;
    emitter
}

/// What emitter `e` at `position` moving at `velocity`, heard by
/// `listener`, gives its voice, into `out`; nothing sent.
///
/// # Safety
/// Each points to one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_spatial_place(
    e: *const RawEmitter,
    position: *const [f32; 3],
    velocity: *const [f32; 3],
    l: *const RawListener,
    out: *mut RawPlacement,
) {
    // SAFETY: the caller's.
    let (e, position, velocity, l) = unsafe { (&*e, *position, *velocity, &*l) };
    // As `Emitter::place`, with no voice to send it to.
    let l = listener(l);
    let to_listener = [0, 1, 2].map(|i| l.position[i] - position[i]);
    let distance = to_listener.iter().map(|v| v * v).sum::<f32>().sqrt();
    let cone = e
        .coned
        .then(|| Cone::new(e.cone.inner, e.cone.outer, e.cone.outer_gain));
    let placed = Placement {
        gain: e.gain
            * falloff(&e.falloff).gain(distance)
            * cone.map_or(1., |c| c.gain(e.facing, to_listener)),
        pan: l.pan(position),
        pitch: spatial::doppler(position, velocity, l.position, l.velocity, e.doppler),
        cutoff: spatial::air_cutoff(distance),
    };
    // SAFETY: the caller's.
    unsafe { *out = placement(placed) };
}
/// Places emitter `e` and sends `voice` the gain, pan and pitch, and `air`
/// (a low pass on the bus it plays into, or null) the air's cutoff, each a
/// ramp over `until_next` seconds (the time to the next update), starting
/// where `zgx_voice_at` put the voice's next call. What it sent into `out`;
/// false if the voice isn't playing yet (its sound still decoding) or has
/// ended.
///
/// # Safety
/// `voice` is live, `air` null or live; the rest point to one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_spatial_update(
    voice: *const c_void,
    air: *const c_void,
    e: *const RawEmitter,
    position: *const [f32; 3],
    velocity: *const [f32; 3],
    l: *const RawListener,
    until_next: f64,
    out: *mut RawPlacement,
) -> bool {
    // SAFETY: the caller's.
    let (e, position, velocity, l) = unsafe { (&*e, *position, *velocity, &*l) };
    // SAFETY: the caller's.
    let cell = unsafe { cell(voice) };
    if !cell.playing.with_untracked(|p| *p) {
        return false;
    }
    let Some(voice) = cell.voice() else {
        return false;
    };
    let mut emitter = emitter(e, voice);
    // SAFETY: the caller's.
    emitter.air = (!air.is_null()).then(|| unsafe { effect_handle_of(air) });
    match emitter.update(position, velocity, &listener(l), until_next.max(0.)) {
        Ok(placed) => {
            // SAFETY: the caller's.
            unsafe { *out = placement(placed) };
            true
        }
        Err(_) => false,
    }
}
/// The gain falloff `f` gives at `distance`, from 0 to 1.
///
/// # Safety
/// `f` points to one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_spatial_falloff(f: *const RawFalloff, distance: f32) -> f32 {
    // SAFETY: the caller's.
    falloff(unsafe { &*f }).gain(distance)
}
/// The gain toward a listener `to_listener` from an emitter facing
/// `facing` with cone `c`.
///
/// # Safety
/// Each points to one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_spatial_cone(
    c: *const RawCone,
    facing: *const [f32; 3],
    to_listener: *const [f32; 3],
) -> f32 {
    // SAFETY: the caller's.
    let (c, facing, to) = unsafe { (*c, *facing, *to_listener) };
    Cone::new(c.inner, c.outer, c.outer_gain).gain(facing, to)
}
/// The cutoff, in hertz, of a 12 dB low pass standing for the air between
/// an emitter and a listener `distance` metres away.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_spatial_air_cutoff(distance: f32) -> f32 {
    spatial::air_cutoff(distance)
}
/// The pitch a listener hears an emitter at, for their positions and
/// velocities, by `factor` (1 as the air would).
///
/// # Safety
/// Each points to three.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_spatial_doppler(
    emitter: *const [f32; 3],
    emitter_velocity: *const [f32; 3],
    listener: *const [f32; 3],
    listener_velocity: *const [f32; 3],
    factor: f32,
) -> f32 {
    // SAFETY: the caller's.
    unsafe {
        spatial::doppler(
            *emitter,
            *emitter_velocity,
            *listener,
            *listener_velocity,
            factor,
        )
    }
}
/// Left and right gains for a pan from -1 to 1 by the equal-power law.
///
/// # Safety
/// `out` holds two.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_spatial_equal_power(pan: f32, out: *mut [f32; 2]) {
    // SAFETY: the caller's.
    unsafe { *out = spatial::equal_power(pan) };
}
/// The gain each of `len` speakers (azimuths in degrees, 0 ahead, positive
/// to the right) plays a sound from `azimuth` with, into `gains`:
/// vector-base amplitude panning.
///
/// # Safety
/// `speakers` and `gains` hold `len`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_spatial_vbap(
    speakers: *const f32,
    azimuth: f32,
    gains: *mut f32,
    len: usize,
) {
    if len == 0 {
        return;
    }
    // SAFETY: the caller's.
    let (speakers, gains) = unsafe {
        (
            std::slice::from_raw_parts(speakers, len),
            std::slice::from_raw_parts_mut(gains, len),
        )
    };
    spatial::vbap(speakers, azimuth, gains);
}
/// From -1 (left) to 1 (right): where `point` is round `l`'s head.
///
/// # Safety
/// Each points to one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_spatial_pan(l: *const RawListener, point: *const [f32; 3]) -> f32 {
    // SAFETY: the caller's.
    let (l, point) = unsafe { (&*l, *point) };
    listener(l).pan(point)
}
