package zgx

// Sound in space (zgx-audio's `spatial`): how loud an emitter is at a
// distance, in its cone, through the air; where it sits between the
// speakers; how its pitch moves as it passes. `emitter_update` sends a
// voice its gain, pan and pitch as ramps over the time to the next update,
// so a fast pass doesn't step: play the voice with `law = .Equal_Power`.
// Coordinates are right-handed, y up, the listener looking down -z by
// default (glTF's and OpenAL's), in metres.
//
//	car := ui.play_sound(engine, {loop = true, law = .Equal_Power})
//	e := ui.Emitter{falloff = {kind = .Inverse, reference = 1, max = 50}}
//	// each frame:
//	ui.emitter_update(car, e, position, velocity, {position = camera}, 1.0 / 60)

// The speed of sound in air at 20 °C, metres a second.
SPEED_OF_SOUND :: 343.3

Falloff_Kind :: enum u32 {
	// `reference / (reference + rolloff (d - reference))`: -6 dB a doubling
	// at a rolloff of 1.
	Inverse,
	// Straight down from 1 at the reference to `1 - rolloff` at the maximum.
	Linear,
	// `(d / reference)^-rolloff`.
	Exponential,
}
// How an emitter's gain falls with distance: from 1 at `reference` (and
// nearer) to what the curve gives at `max` (and further, where it holds),
// `rolloff` unsaid 1; or, `curve` given, the app's own (its gain at a
// distance, kept from 0 to 1).
Falloff :: struct {
	kind:           Falloff_Kind,
	reference, max: f32,
	rolloff:        Maybe(f32),
	curve:          proc(distance: f32, data: rawptr) -> f32,
	data:           rawptr,
}
// Where an emitter sends its sound: whole within `inner` degrees of its
// direction (the cone's full angle), `outer_gain` past `outer`, in a
// straight line between.
Cone :: struct {
	inner, outer, outer_gain: f32,
}
// Where the sound is heard from: a position, which way is ahead (unsaid
// -z) and which up (unsaid +y), and how fast it moves (for Doppler).
Listener :: struct {
	position:    [3]f32,
	forward, up: Maybe([3]f32),
	velocity:    [3]f32,
}
// A sound at a place: how it falls off, its cone, which way it faces
// (unsaid -z), its own gain (unsaid 1) and its Doppler factor (unsaid 1, as
// the air would; 0 none).
Emitter :: struct {
	falloff:       Falloff,
	cone:          Maybe(Cone),
	facing:        Maybe([3]f32),
	gain, doppler: Maybe(f32),
}
// What an emitter's voice is given for where it is: its gain (fall-off,
// cone, its own), its pan, its pitch (Doppler) and the air's cutoff (hertz).
Placement :: struct {
	gain, pan, pitch, cutoff: f32,
}

@(private)
Raw_Falloff :: struct {
	kind:                    Falloff_Kind,
	reference, max, rolloff: f32,
	curve:                   proc "c" (data, user: rawptr, distance: f32) -> f32,
	data, user:              rawptr,
}
@(private)
Raw_Listener :: struct {
	position, forward, up, velocity: [3]f32,
}
@(private)
Raw_Emitter :: struct {
	falloff: Raw_Falloff,
	coned:   bool,
	cone:    Cone,
	facing:  [3]f32,
	gain:    f32,
	doppler: f32,
}
@(private)
raw_falloff :: proc(f: ^Falloff) -> Raw_Falloff {
	raw := Raw_Falloff{f.kind, f.reference, f.max, f.rolloff.? or_else 1, nil, nil, nil}
	if f.curve != nil {
		raw.curve = proc "c" (data, _: rawptr, distance: f32) -> f32 {
			context = handler_context
			f := (^Falloff)(data)
			return f.curve(distance, f.data)
		}
		raw.data = f
	}
	return raw
}
@(private)
raw_listener :: proc(l: Listener) -> Raw_Listener {
	return {l.position, l.forward.? or_else {0, 0, -1}, l.up.? or_else {0, 1, 0}, l.velocity}
}
@(private)
raw_emitter :: proc(e: ^Emitter) -> Raw_Emitter {
	cone, coned := e.cone.?
	return {raw_falloff(&e.falloff), coned, cone, e.facing.? or_else {0, 0, -1}, e.gain.? or_else 1, e.doppler.? or_else 1}
}

// What emitter `e` at `position`, moving at `velocity`, heard by `l`,
// gives its voice: nothing sent.
emitter_place :: proc(e: Emitter, position: [3]f32, velocity: [3]f32 = {}, l: Listener = {}) -> (p: Placement) {
	e, position, velocity := e, position, velocity
	raw, listener := raw_emitter(&e), raw_listener(l)
	zgx_spatial_place(&raw, &position, &velocity, &listener, &p)
	return
}
// Places emitter `e` and sends `v` the gain, pan and pitch, and `air` (a
// low pass on the bus it plays into, if given) the air's cutoff, each a
// ramp over `until_next` seconds, from where `voice_at` put its next call.
// What it sent; not ok if the voice isn't playing yet (its sound still
// decoding) or has ended.
emitter_update :: proc(v: Voice, e: Emitter, position: [3]f32, velocity: [3]f32, l: Listener, until_next: f64, air: Audio_Effect = nil) -> (p: Placement, ok: bool) {
	e, position, velocity := e, position, velocity
	raw, listener := raw_emitter(&e), raw_listener(l)
	ok = zgx_spatial_update(rawptr(v), rawptr(air), &raw, &position, &velocity, &listener, until_next, &p)
	return
}
// The gain `f` gives at `distance`, from 0 to 1.
falloff_gain :: proc(f: Falloff, distance: f32) -> f32 {
	f := f
	raw := raw_falloff(&f)
	return zgx_spatial_falloff(&raw, distance)
}
// The gain toward a listener `to_listener` away, from an emitter facing
// `facing` with cone `c`.
cone_gain :: proc(c: Cone, facing, to_listener: [3]f32) -> f32 {
	c, facing, to_listener := c, facing, to_listener
	return zgx_spatial_cone(&c, &facing, &to_listener)
}
// The cutoff, in hertz, of a 12 dB low pass standing for the air between
// an emitter and a listener `distance` metres away.
air_cutoff :: proc(distance: f32) -> f32 {return zgx_spatial_air_cutoff(distance)}
// The pitch a listener hears an emitter at, for their positions and
// velocities, by `factor` (1 as the air would).
doppler :: proc(emitter, emitter_velocity, listener, listener_velocity: [3]f32, factor: f32 = 1) -> f32 {
	e, ev, l, lv := emitter, emitter_velocity, listener, listener_velocity
	return zgx_spatial_doppler(&e, &ev, &l, &lv, factor)
}
// Left and right gains for a pan from -1 to 1 by the equal-power law.
equal_power :: proc(pan: f32) -> (lr: [2]f32) {
	zgx_spatial_equal_power(pan, &lr)
	return
}
// The gain each speaker (azimuths in degrees, 0 ahead, positive to the
// right; 5.1's front and surrounds: {-30, 30, 0, -110, 110}) plays a sound
// from `azimuth` with, into `gains` (one a speaker): vector-base amplitude
// panning, the same power wherever it is.
vbap :: proc(speakers: []f32, azimuth: f32, gains: []f32) {
	zgx_spatial_vbap(raw_data(speakers), azimuth, raw_data(gains), uint(min(len(speakers), len(gains))))
}
// From -1 (left) to 1 (right): where `point` is round `l`'s head.
listener_pan :: proc(l: Listener, point: [3]f32) -> f32 {
	point := point
	listener := raw_listener(l)
	return zgx_spatial_pan(&listener, &point)
}
