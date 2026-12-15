// Sound: sounds, music and the buses they play through, mixed by zgx-audio:
// every start, stop and change lands on an exact frame, and a limiter on
// master keeps the sum below full scale. Luau's `audio`; the C functions
// are `crates/zgx-c/src/embed/audio.rs`'s.
//
// The engine is the app's, made as first asked for (zgx-c's `audio`
// feature: without it an app's sounds play nothing), or one the app makes:
// `audio_offline`, rendered by `audio_render` on a clock of its own (tests,
// a file), or `audio_pulled`, whose frames the app's own output pulls.
//
//	click := ui.load_sound("assets/click.wav")      // once: decoded off the main thread
//	ui.button("Save", {ui.sound(click), ui.on_click(save)})
//	music := ui.play_music("assets/dawn.ogg", {loop = true, fade_in = 2})
//	ui.bus_gain(ui.bus("music"), volume)            // a Num state, followed
package zgx

import "base:runtime"
import "core:math"

// zgx-audio's bounds: the most a voice's or a bus's gain can be (+18 dB),
// a sample's magnitude, and the voices an engine can have.
MAX_GAIN :: f32(8)
MAX_SAMPLE :: f32(8)
MAX_VOICES :: 4096

// A number given as it is, a Num state followed (one command a change),
// or a state's tween or spring (`ui.tween(volume, 600)`): eased in Rust,
// one command a frame while it moves and none at rest, as Luau's binding.
Audio_Num :: union {
	f32,
	Num,
	Binding,
}

// How a fade moves: in straight steps, power in straight steps (for
// crossfades), or decibels in straight steps (even to the ear).
Curve :: enum u32 {
	Linear,
	Equal_Power,
	Exponential,
}
// How a voice pans: a balance (the near side stays whole: UI, music), or
// equal power (the same power anywhere: sounds moving round the listener).
Pan_Law :: enum u32 {
	Balance,
	Equal_Power,
}
// How voices read between frames when a sound's rate or pitch isn't the
// output's.
Interpolation :: enum u32 {
	Cubic,
	Linear,
}

// The engine.

// How an engine is made, each 0 for zgx-audio's default (48 kHz, stereo,
// 64 voices, master's limiter at -1 dB, gain 1): its rate, channels, voices
// at once, the ceiling of master's limiter (below 0: none), how voices read
// between frames, master's gain to start with.
Audio_Config :: struct {
	rate, channels, voices: u32,
	limiter:                f32,
	interpolation:          Interpolation,
	gain:                   f32,
}

// The thread's engine from now on: one rendered by `audio_render`, on a
// clock of its own. False for a config zgx-audio refuses.
audio_offline :: proc(config := Audio_Config{}) -> bool {
	config := config
	return zgx_audio_offline(current_runtime, &config)
}
// Renders the offline engine's next frames into `out` (whole frames of its
// channels, interleaved), then delivers what it has done: voices ended,
// sounds decoded. False with no offline engine.
audio_render :: proc(out: []f32) -> bool {return zgx_audio_render(raw_data(out), uint(len(out)))}

// An engine whose frames the app's own output pulls (`audio_pull_fill`, on
// its audio thread), once `wake` is called (from the thread that played,
// as the first sound starts): the thread's engine from now on. Nil for a
// config zgx-audio refuses.
Audio_Pull :: distinct rawptr
audio_pulled :: proc(wake: proc "c" (data, user: rawptr), data: rawptr = nil, config := Audio_Config{}) -> Audio_Pull {
	config := config
	return Audio_Pull(zgx_audio_pulled(current_runtime, &config, wake, data, nil, nil))
}
// Fills `out` with the engine's next frames, interleaved: false once the
// quiet after the last sound has lasted (the output may stop until woken).
audio_pull_fill :: proc "c" (p: Audio_Pull, out: []f32) -> bool {
	return zgx_audio_pull_fill(rawptr(p), raw_data(out), uint(len(out)))
}
release_audio_pull :: proc(p: Audio_Pull) {zgx_audio_pull_release(rawptr(p))}
// Whether the app's output should be running: false once the quiet after
// the last sound has lasted, until a sound wakes it.
audio_pull_running :: proc "c" (p: Audio_Pull) -> bool {return zgx_audio_pull_running(rawptr(p))}
// The app's output now runs at `rate` frames a second (its device changed).
audio_pull_set_rate :: proc "c" (p: Audio_Pull, rate: u32) {zgx_audio_pull_set_rate(rawptr(p), rate)}

// Lets go of the thread's engine, if it isn't an app's: what plays stops.
audio_end :: proc() {zgx_audio_end()}
// Delivers what the engine has done since last asked (voices ended,
// sounds decoded): an app's engine does on its own, an offline one as it
// renders.
audio_update :: proc() {zgx_audio_update()}
// The engine's clock in seconds: times given to `at` are on it.
audio_now :: proc() -> f64 {return zgx_audio_now()}
// Starts the output now, for a sound soon to come.
audio_prewarm :: proc() {zgx_audio_prewarm()}
// Whether interface sounds (the `ui` bus) play: the user's setting,
// followed in a computed value or an effect.
ui_sounds_enabled :: proc() -> bool {return zgx_audio_ui_sounds_enabled()}
// Follows the user's interface-sound setting, as an app with its own
// output passes it on (an app's window does on its own): off, the `ui` bus
// is silent and every other plays on. False with no engine.
set_ui_sounds :: proc(enabled: bool) -> bool {return zgx_audio_set_ui_sounds(enabled)}
// The engine's frames a second (0 with none): `seconds * audio_rate()`
// frames on its clock.
audio_rate :: proc() -> u32 {return zgx_audio_rate()}
// How many blocks took each number of microseconds to mix (the last
// entry: that long or longer), since the engine was made.
audio_block_times :: proc(allocator := context.temp_allocator) -> []u32 {
	n := zgx_audio_block_times(nil, 0)
	times := make([]u32, n, allocator)
	zgx_audio_block_times(raw_data(times), n)
	return times
}

// What the mixer has done: voices playing, stolen, plays never started,
// plays and commands applied late, times a stream ran dry, streams open,
// underruns, output starts and stops, frames mixed, the loudest sample
// sent, whether the output runs. And when sound is heard: `latency`
// frames from a command's time to its sound leaving the mixer; on the
// device's clock in nanoseconds (0 until a device says), when the last
// block was asked for and when its first frame will be heard, when the
// latest play's first frame will be heard and when the block that started
// it was asked for; the last start's microseconds, streams lost and
// started again, starts that failed (`audio_device_error`).
Audio_Stats :: struct {
	voices, stolen, dropped, late, dry, streams, underruns, starts, stops, frames: u64,
	latency:                                                                       u64,
	block_asked, block_heard, play_heard, play_asked:                              u64,
	start_micros, losses, failures:                                                u64,
	peak:                                                                          f32,
	running:                                                                       bool,
}
audio_stats :: proc() -> (s: Audio_Stats) {
	zgx_audio_stats(&s)
	return
}

// Why the output last failed to start: not ok if it hasn't.
audio_device_error :: proc(allocator := context.temp_allocator) -> (why: string, ok: bool) {
	into := Read_Into{allocator = allocator}
	ok = zgx_audio_device_error(read_into, &into, nil)
	return into.text, ok
}

// Sounds.

// A sound, decoded whole: live until `release_sound` (what plays it plays on).
Sound :: distinct rawptr

// A sound from a file (WAV; Ogg Vorbis, MP3 and Opus with zgx-c's features
// of those names), decoded on a thread of its own: now, or as it's first
// played if not `preload`. A play asked for before it's ready starts when
// it is, if that's within 250 ms. Load sounds once, not in a builder.
load_sound :: proc(path: string, preload := true) -> Sound {
	return Sound(zgx_sound_load(current_runtime, raw_data(path), uint(len(path)), preload))
}
// A sound from a file's bytes, copied, decoded as `load_sound`'s.
load_sound_bytes :: proc(bytes: []u8) -> Sound {
	return Sound(zgx_sound_load_bytes(current_runtime, raw_data(bytes), uint(len(bytes))))
}
// A sound of samples (`channels` interleaved, at `rate`), copied: ready at once.
sound_from_samples :: proc(samples: []f32, channels: u32 = 1, rate: u32 = 48_000) -> Sound {
	return Sound(zgx_sound_from_samples(current_runtime, raw_data(samples), uint(len(samples)), channels, rate))
}
release_sound :: proc(s: Sound) {zgx_sound_release(rawptr(s))}
// Whether it's decoded, followed.
sound_ready :: proc(s: Sound) -> bool {return zgx_sound_ready(rawptr(s))}
// Its length in seconds once ready (else 0), followed.
sound_duration :: proc(s: Sound) -> f64 {return zgx_sound_duration(rawptr(s))}
// Its frames, channels and rate; not ok until it's decoded.
sound_format :: proc(s: Sound) -> (frames: u64, channels, rate: u32, ok: bool) {
	out: [3]u64
	ok = zgx_sound_format(rawptr(s), &out)
	return out[0], u32(out[1]), u32(out[2]), ok
}
// Why it couldn't be loaded, followed: not ok while it could.
sound_error :: proc(s: Sound, allocator := context.temp_allocator) -> (why: string, ok: bool) {
	into := Read_Into{allocator = allocator}
	ok = zgx_sound_error(rawptr(s), read_into, &into, nil)
	return into.text, ok
}

// A control's sound at a level and pitch of its own (each 0 to 16).
Sound_With :: struct {
	sound:       Sound,
	gain, pitch: f32,
}
sound_with :: proc(s: Sound, gain: f32 = 1, pitch: f32 = 1) -> Sound_With {return {s, gain, pitch}}

sound_plain :: proc(s: Sound) -> Arg {
	return Prop{prop = EXTRA_SOUND, tag = TAG_FN, a = u64(uintptr(rawptr(zgx_sound_activate))), b = u64(uintptr(rawptr(s)))}
}
sound_leveled :: proc(w: Sound_With) -> Arg {
	return Prop {
		prop = EXTRA_SOUND,
		tag = TAG_FN,
		a = u64(uintptr(rawptr(zgx_sound_activate))),
		b = u64(uintptr(rawptr(w.sound))),
		c = u64(uintptr(zgx_sound_level(w.gain, w.pitch))),
	}
}
// What plays on the `ui` bus as the element is activated (a press, Enter
// or Space, assistive technology's), before its click handler. The sound
// must live as long as what shows it.
sound :: proc {
	sound_plain,
	sound_leveled,
}

@(private)
call_choose :: proc "c" (data, _: rawptr) {
	context = handler_context
	if w, ok := (cast(proc() -> Maybe(Sound_With))data)().?; ok {
		zgx_sound_activate(rawptr(w.sound), zgx_sound_level(w.gain, w.pitch))
	}
}
// The sound `choose` answers as the element is activated (none: nothing
// plays): it reads state as it's called, so a state can choose it.
choose_sound :: proc(choose: proc() -> Maybe(Sound_With)) -> Arg {
	return Prop{prop = EXTRA_SOUND, tag = TAG_FN, a = u64(uintptr(rawptr(call_choose))), b = u64(uintptr(rawptr(choose)))}
}

// Playing.

// How a sound plays: into `bus` (nil: `world` for a sound, `music` for
// music), at `gain` (1 as recorded), `pan` (-1 left to 1 right) and `pitch`
// (2 an octave up), each a number or a Num state it follows while it
// plays; starting `at` a time on `audio_now`'s clock (on that frame);
// looping, between `loop_start` and `loop_end` seconds into it (`loop_end`
// 0: the whole); kept over lower `priority` when every voice plays; faded
// in over `fade_in` seconds; through its own low-pass at `cutoff` Hz (0:
// none, `voice_cutoff`); started `offset` seconds into a sound (not
// music); mixed into up to two more buses at their levels (`voice_send`).
Play_Options :: struct {
	bus:                  Bus,
	gain, pan, pitch:     Audio_Num,
	at:                   Maybe(f64),
	loop:                 bool,
	loop_start, loop_end: f64,
	priority:             i8,
	fade_in:              f64,
	fade_curve:           Curve,
	law:                  Pan_Law,
	cutoff:               f32,
	offset:               f64,
	sends:                [2]Audio_Send,
}
// A send: a voice mixed into `bus` too, at `level` (a gain).
Audio_Send :: struct {
	bus:   Bus,
	level: f32,
}
@(private)
Raw_Play :: struct {
	bus:                                rawptr,
	gain, pan, pitch:                   f32,
	gain_state, pan_state, pitch_state: rawptr,
	at, loop_start, loop_end, fade_in:  f64,
	fade_curve:                         Curve,
	law:                                Pan_Law,
	priority:                           i8,
	looping:                            bool,
	cutoff:                             f32,
	offset:                             f64,
	send_buses:                         [2]rawptr,
	send_levels:                        [2]f32,
}
@(private)
audio_num :: proc(n: Audio_Num, default: f32, made: ^Eased) -> (f32, rawptr) {
	switch v in n {
	case f32:
		return v, nil
	case Num:
		return default, rawptr(v)
	case Binding:
		// A state of its own, eased in Rust: what's given it holds it.
		state := zgx_eased(v.tag, v.state, v.spec, say_why, nil, nil)
		if state != nil {
			made.states[made.count] = state
			made.count += 1
		}
		return default, state
	}
	return default, nil
}
// The eased states a call was given (`audio_num`), let go of after it.
@(private)
Eased :: struct {
	states: [8]rawptr,
	count:  int,
}
@(private)
let_go_eased :: proc(made: ^Eased) {
	for state in made.states[:made.count] {zgx_state_num_release(state)}
}
@(private)
raw_play :: proc(o: Play_Options, made: ^Eased) -> (r: Raw_Play) {
	r.bus = rawptr(o.bus)
	r.gain, r.gain_state = audio_num(o.gain, 1, made)
	r.pan, r.pan_state = audio_num(o.pan, 0, made)
	r.pitch, r.pitch_state = audio_num(o.pitch, 1, made)
	r.at = o.at.? or_else -1
	r.loop_start, r.loop_end = o.loop_start, o.loop_end
	r.fade_in, r.fade_curve, r.law = o.fade_in, o.fade_curve, o.law
	r.priority, r.looping = o.priority, o.loop
	r.cutoff, r.offset = o.cutoff, o.offset
	for send, i in o.sends {
		r.send_buses[i], r.send_levels[i] = rawptr(send.bus), send.level
	}
	return
}

// A sound playing, or waiting for its sound to be decoded: live until
// `release_voice` (it plays on, and stops following state).
Voice :: distinct rawptr

// Plays `s` as `o` says: its voice.
play_sound :: proc(s: Sound, o := Play_Options{}) -> Voice {
	made: Eased
	defer let_go_eased(&made)
	r := raw_play(o, &made)
	return Voice(zgx_audio_play(rawptr(s), &r))
}
// Streams the file at `path` as it decodes: music, ambience, anything long.
// It loops whole, without a seam.
play_music :: proc(path: string, o := Play_Options{}) -> Voice {
	made: Eased
	defer let_go_eased(&made)
	r := raw_play(o, &made)
	return Voice(zgx_audio_music(raw_data(path), uint(len(path)), &r))
}
release_voice :: proc(v: Voice) {zgx_voice_release(rawptr(v))}
// Whether it plays: true until it has ended or been stopped, followed.
voice_playing :: proc(v: Voice) -> bool {return zgx_voice_playing(rawptr(v))}
// Its number (zgx-audio's): 0 until it has started.
voice_id :: proc(v: Voice) -> u64 {return zgx_voice_id(rawptr(v))}
// The same voice, for the next call to land on the frame `seconds` on the
// engine's clock: `ui.voice_stop(ui.voice_at(v, ui.audio_now() + 1))`.
voice_at :: proc(v: Voice, seconds: f64) -> Voice {
	zgx_voice_at(rawptr(v), seconds)
	return v
}
// Fades it out over `seconds` (5 ms if not given) and stops it.
voice_stop :: proc(v: Voice, seconds: f64 = -1) {zgx_voice_stop(rawptr(v), seconds)}
// Moves its gain along a curve, taking it over from a state it followed.
voice_fade :: proc(v: Voice, gain: f32, seconds: f64, curve := Curve.Linear) {
	zgx_voice_fade(rawptr(v), gain, seconds, curve)
}
@(private)
voice_set :: proc(v: Voice, which: u32, n: Audio_Num, default: f32) {
	made: Eased
	defer let_go_eased(&made)
	value, state := audio_num(n, default, &made)
	zgx_voice_set(rawptr(v), which, value, state)
}
// Its gain, pan or pitch: a number, or a Num state followed (replacing
// what followed before).
voice_gain :: proc(v: Voice, gain: Audio_Num) {voice_set(v, 0, gain, 1)}
voice_pan :: proc(v: Voice, pan: Audio_Num) {voice_set(v, 1, pan, 0)}
voice_pitch :: proc(v: Voice, pitch: Audio_Num) {voice_set(v, 2, pitch, 1)}
// Its own low-pass's cutoff in Hz (12 dB an octave; 20 000: none): for
// what's between a sound and its listener, a wall or the air.
voice_cutoff :: proc(v: Voice, hz: Audio_Num) {voice_set(v, 3, hz, 20_000)}
// Mixes it into `bus` too, at `level` (a gain) over `seconds`: a send, to
// a bus with a reverb or a binaural effect. Two buses at most: a third is
// refused until one is brought to 0, which takes it away.
voice_send :: proc(v: Voice, b: Bus, level: f32, seconds: f64 = 0) {zgx_voice_send(rawptr(v), rawptr(b), level, seconds)}
// Fades it out (and stops it) while `to`, started silent (gain 0), comes
// up to `gain`, along equal-power curves.
voice_crossfade :: proc(v, to: Voice, seconds: f64, gain: f32 = 1) {
	zgx_voice_crossfade(rawptr(v), rawptr(to), seconds, gain)
}

// Buses.

// A bus: every voice plays into one, and every bus into master. `ui`,
// `music` and `world` are there from the start; the `ui` bus follows the
// user's interface-sound setting.
Bus :: distinct rawptr

// The bus named `name` (empty: master), or nil.
bus :: proc(name: string = "") -> Bus {return Bus(zgx_audio_bus(raw_data(name), uint(len(name))))}
// A bus under `parent` (empty: master), or the one of that name there is.
add_bus :: proc(name: string, parent: string = "") -> Bus {
	return Bus(zgx_audio_add_bus(raw_data(name), uint(len(name)), raw_data(parent), uint(len(parent))))
}
// Lets go of the handle: the bus stays, and what follows state into it.
release_bus :: proc(b: Bus) {zgx_bus_release(rawptr(b))}
bus_name :: proc(b: Bus, allocator := context.temp_allocator) -> string {
	into := Read_Into{allocator = allocator}
	zgx_bus_name(rawptr(b), read_into, &into, nil)
	return into.text
}
// The same bus, for the next call to land on the frame `seconds` on the
// engine's clock.
bus_at :: proc(b: Bus, seconds: f64) -> Bus {
	zgx_bus_at(rawptr(b), seconds)
	return b
}
// Its gain: a number glided to over 10 ms, or a Num state the mixer reads
// each block (replacing what followed before).
bus_gain :: proc(b: Bus, gain: Audio_Num) {
	made: Eased
	defer let_go_eased(&made)
	value, state := audio_num(gain, 1, &made)
	zgx_bus_set(rawptr(b), 0, value, state)
}
bus_mute_value :: proc(b: Bus, on: bool) {zgx_bus_set(rawptr(b), 1, on ? 1 : 0, nil)}
bus_mute_state :: proc(b: Bus, on: Bool) {zgx_bus_set(rawptr(b), 1, 0, rawptr(on))}
// Mutes it, over 5 ms: a flag, or a Bool state followed.
bus_mute :: proc {
	bus_mute_value,
	bus_mute_state,
}
bus_solo_value :: proc(b: Bus, on: bool) {zgx_bus_set(rawptr(b), 2, on ? 1 : 0, nil)}
bus_solo_state :: proc(b: Bus, on: Bool) {zgx_bus_set(rawptr(b), 2, 0, rawptr(on))}
// Solos it: every bus not on the way to or from a soloed one is silent.
bus_solo :: proc {
	bus_solo_value,
	bus_solo_state,
}
// Moves its gain along a curve, taking it over from a state it followed.
bus_fade :: proc(b: Bus, gain: f32, seconds: f64, curve := Curve.Linear) {
	zgx_bus_fade(rawptr(b), gain, seconds, curve)
}
// Its level: the root of its mean square over about 300 ms and its loudest
// sample since last asked (1 full scale); metered from the first ask.
bus_level :: proc(b: Bus) -> (rms, peak: f32) {
	out: [2]f32
	zgx_bus_level(rawptr(b), &out)
	return out[0], out[1]
}

// Effects: a bus runs its effects in order on its sum, before its gain (8
// at most). Each parameter is a number or a Num state followed; nil is its
// default.

Effect_Kind :: enum u32 {
	Low_Pass,
	High_Pass,
	Peaking,
	Delay,
	Reverb,
	Compressor,
}
// A stock effect, as `low_pass` and its kin describe it.
Effect_Spec :: struct {
	kind:    Effect_Kind,
	values:  [8]Audio_Num,
	slope:   u32,
	longest: f32,
}
// `cutoff` (Hz, 10 to 24000), `resonance` (Q, 0.1 to 20; 0.707 flat), and
// how steeply it falls (12 or 24 dB an octave, set once).
low_pass :: proc(cutoff: Audio_Num = nil, resonance: Audio_Num = nil, slope: u32 = 12) -> Effect_Spec {
	return {kind = .Low_Pass, values = {0 = cutoff, 1 = resonance}, slope = slope}
}
high_pass :: proc(cutoff: Audio_Num = nil, resonance: Audio_Num = nil, slope: u32 = 12) -> Effect_Spec {
	return {kind = .High_Pass, values = {0 = cutoff, 1 = resonance}, slope = slope}
}
// A band of EQ: `frequency`, `q`, `gain` (dB, -36 to 36).
peaking :: proc(frequency: Audio_Num = nil, q: Audio_Num = nil, gain: Audio_Num = nil) -> Effect_Spec {
	return {kind = .Peaking, values = {0 = frequency, 1 = q, 2 = gain}}
}
// `time` (seconds), `feedback` (0 to 0.98), `wet`, `dry`; `longest` the
// longest `time` its line holds (0: 1 s, or `time` if longer; 10 at most).
delay :: proc(time: Audio_Num = nil, feedback: Audio_Num = nil, wet: Audio_Num = nil, dry: Audio_Num = nil, longest: f32 = 0) -> Effect_Spec {
	return {kind = .Delay, values = {0 = time, 1 = feedback, 2 = wet, 3 = dry}, longest = longest}
}
// `size` (0.25 to 2), `decay` (seconds to fall 60 dB), `damping` (0 to 1),
// `pre_delay` (up to 0.25 s), `wet`, `dry`.
reverb :: proc(size: Audio_Num = nil, decay: Audio_Num = nil, damping: Audio_Num = nil, pre_delay: Audio_Num = nil, wet: Audio_Num = nil, dry: Audio_Num = nil) -> Effect_Spec {
	return {kind = .Reverb, values = {0 = size, 1 = decay, 2 = damping, 3 = pre_delay, 4 = wet, 5 = dry}}
}
// `threshold` (dB), `ratio`, `attack`, `release` (seconds), `knee`, `makeup` (dB).
compressor :: proc(threshold: Audio_Num = nil, ratio: Audio_Num = nil, attack: Audio_Num = nil, release: Audio_Num = nil, knee: Audio_Num = nil, makeup: Audio_Num = nil) -> Effect_Spec {
	return {kind = .Compressor, values = {0 = threshold, 1 = ratio, 2 = attack, 3 = release, 4 = knee, 5 = makeup}}
}

@(private)
Raw_Effect :: struct {
	kind:    Effect_Kind,
	values:  [8]f32,
	states:  [8]rawptr,
	slope:   u32,
	longest: f32,
}
@(private)
raw_values :: proc(given: []Audio_Num, values: []f32, states: []rawptr, made: ^Eased) {
	for n, i in given {
		values[i], states[i] = audio_num(n, math.nan_f32(), made)
	}
}

// An effect on a bus: live until `release_audio_effect` (it stays on its
// bus, and stops following state).
Audio_Effect :: distinct rawptr

// Puts `e` on the bus, after its others: it, or nil.
bus_add_effect :: proc(b: Bus, e: Effect_Spec) -> Audio_Effect {
	r := Raw_Effect{kind = e.kind, slope = e.slope, longest = e.longest}
	e := e
	made: Eased
	defer let_go_eased(&made)
	raw_values(e.values[:], r.values[:], r.states[:], &made)
	return Audio_Effect(zgx_bus_add_effect(rawptr(b), &r))
}
// How a bus ducks: down by `depth` dB (-60 to 0) while the side bus sounds
// past `threshold` dB, over `attack` and `release` seconds.
Duck_Options :: struct {
	depth, threshold, attack, release: Audio_Num,
}
// Ducks the bus under `side` (music under dialogue): the duck, an effect
// whose parameters are `depth`, `threshold`, `attack` and `release`.
bus_duck :: proc(b, side: Bus, o := Duck_Options{}) -> Audio_Effect {
	given := [4]Audio_Num{o.depth, o.threshold, o.attack, o.release}
	values: [4]f32
	states: [4]rawptr
	made: Eased
	defer let_go_eased(&made)
	raw_values(given[:], values[:], states[:], &made)
	return Audio_Effect(zgx_bus_duck(rawptr(b), rawptr(side), &values, &states))
}
release_audio_effect :: proc(e: Audio_Effect) {zgx_audio_effect_release(rawptr(e))}
// The same effect, for the next call to land on the frame `seconds` on
// the engine's clock.
audio_effect_at :: proc(e: Audio_Effect, seconds: f64) -> Audio_Effect {
	zgx_audio_effect_at(rawptr(e), seconds)
	return e
}
// Its parameter `name`: a number, or a Num state followed from now on.
// False for a name it hasn't.
audio_effect_set :: proc(e: Audio_Effect, name: string, value: Audio_Num) -> bool {
	made: Eased
	defer let_go_eased(&made)
	v, state := audio_num(value, 0, &made)
	return zgx_audio_effect_set(rawptr(e), raw_data(name), uint(len(name)), v, state)
}
// Moves its parameter `name` along a curve, taking it over from a state.
audio_effect_fade :: proc(e: Audio_Effect, name: string, value: f32, seconds: f64, curve := Curve.Linear) -> bool {
	return zgx_audio_effect_fade(rawptr(e), raw_data(name), uint(len(name)), value, seconds, curve)
}
// Takes it off its bus, its tail cut.
audio_effect_remove :: proc(e: Audio_Effect) {zgx_audio_effect_remove(rawptr(e))}

// The app's own effects: its procs on the audio thread (each sets its
// own context: `context = runtime.default_context()`, and allocates
// nothing there).

// A parameter of the app's effect: what `audio_effect_set` moves and
// `effect_value` reads back each block, smoothed; `wraps` for an angle.
Effect_Parameter :: struct {
	name:               string,
	default, min, max: f32,
	wraps:              bool,
}
// Before the first block, off the audio thread (make buffers here): the
// output's rate and channels, and the most frames a block will have.
Effect_Prepare :: #type proc "c" (data, user: rawptr, rate, channels: u32, max_block: uint)
// Each block, on the audio thread: the bus's frames (two channels,
// interleaved) to change in place, and the block's context for
// `effect_value` and its kin.
Effect_Process :: #type proc "c" (data, user: rawptr, block: [^]f32, len: uint, ctx: rawptr)
// How long its sound outlasts its input, in seconds (infinite: for ever).
Effect_Tail :: #type proc "c" (data, user: rawptr) -> f64
Custom_Effect :: struct {
	parameters: []Effect_Parameter,
	prepare:    Effect_Prepare,
	process:    Effect_Process,
	tail:       Effect_Tail,
	data:       rawptr,
	// Called once the effect is gone, on the app's thread.
	free:       proc "c" (data, user: rawptr),
	// A bus whose level it's given each block (`effect_side_chain`).
	side:       Bus,
}
@(private)
Raw_Effect_Parameter :: struct {
	name:               Raw_Str,
	default, min, max: f32,
	wraps:              bool,
}
@(private)
Raw_Custom_Effect :: struct {
	parameters: [^]Raw_Effect_Parameter,
	count:      uint,
	prepare:    Effect_Prepare,
	process:    Effect_Process,
	tail:       Effect_Tail,
	data, user: rawptr,
	free:       proc "c" (data, user: rawptr),
	side:       rawptr,
}
// Puts the app's effect on the bus: it, or nil.
bus_add_custom_effect :: proc(b: Bus, e: Custom_Effect) -> Audio_Effect {
	params := make([]Raw_Effect_Parameter, len(e.parameters), context.temp_allocator)
	for p, i in e.parameters {
		params[i] = {raw_str(p.name), p.default, p.min, p.max, p.wraps}
	}
	r := Raw_Custom_Effect{raw_data(params), uint(len(params)), e.prepare, e.process, e.tail, e.data, nil, e.free, rawptr(e.side)}
	return Audio_Effect(zgx_bus_add_custom_effect(rawptr(b), &r))
}
// Parameter `index`'s value for the block's first frame, smoothed.
effect_value :: proc "c" (ctx: rawptr, index: int) -> f32 {return zgx_effect_context_value(ctx, uint(index))}
// Parameter `index`'s value at `frame` of the block, as it moves.
effect_value_at :: proc "c" (ctx: rawptr, index, frame: int) -> f32 {
	return zgx_effect_context_value_at(ctx, uint(index), uint(frame))
}
// The block's first frame on the engine's clock, its frames, the output's rate.
effect_block :: proc "c" (ctx: rawptr) -> (time: u64, frames: int, rate: u32) {
	out: [3]u64
	zgx_effect_context_block(ctx, &out)
	return out[0], int(out[1]), u32(out[2])
}
// The level of the bus the effect was given as its side chain over the
// block before (the root of its mean square); not ok without one.
effect_side_chain :: proc "c" (ctx: rawptr) -> (level: f32, ok: bool) {
	level = zgx_effect_context_side_chain(ctx)
	return level, level == level
}

// Sound in two ears.

// A set of head-related impulse responses (a SOFA file's, read by the
// app): directions (unit vectors, y up, -z ahead, x right) and each one's
// left and right responses, `len(left) / len(directions)` samples each,
// direction by direction, at `rate` (copied); why not, if they aren't one.
Hrtf_Set :: distinct rawptr
hrtf_set :: proc(rate: u32, directions: [][3]f32, left, right: []f32, allocator := context.temp_allocator) -> (set: Hrtf_Set, error: string) {
	into := Read_Into{allocator = allocator}
	n := len(directions)
	taps := n > 0 && len(left) == len(right) ? len(left) / n : 0
	set = Hrtf_Set(zgx_hrtf_set_new(rate, raw_data(directions), uint(n), raw_data(left), raw_data(right), uint(taps), read_into, &into, nil))
	return set, into.text
}
// Lets go of it: effects made with it keep it.
release_hrtf_set :: proc(set: Hrtf_Set) {zgx_hrtf_set_release(rawptr(set))}
// Puts the bus's sound in two ears, from `azimuth` degrees (-180 to 180,
// 0 ahead, 90 right) and `elevation` (-90 to 90), each a number or a Num
// state followed, through `set` (nil: a spherical head, a head's size and
// shadow without outer ears): the effect, whose parameters are `azimuth`
// and `elevation`; or nil. Send voices to its bus (`voice_send`).
bus_add_binaural :: proc(b: Bus, azimuth: Audio_Num = nil, elevation: Audio_Num = nil, set: Hrtf_Set = nil) -> Audio_Effect {
	given := [2]Audio_Num{azimuth, elevation}
	values: [2]f32
	states: [2]rawptr
	made: Eased
	defer let_go_eased(&made)
	raw_values(given[:], values[:], states[:], &made)
	return Audio_Effect(zgx_bus_add_binaural(rawptr(b), rawptr(set), &values, &states))
}

// WAV files.

Wav_Encoding :: enum u32 {
	Pcm16,
	Pcm24,
	Float32,
}
// Writes samples (`channels` interleaved, at `rate`) to `path` as a WAV
// file: not ok, with why, if it couldn't be.
wav_write :: proc(path: string, samples: []f32, channels: u32 = 2, rate: u32 = 48_000, encoding := Wav_Encoding.Pcm16, allocator := context.temp_allocator) -> (why: string, ok: bool) {
	into := Read_Into{allocator = allocator}
	ok = zgx_wav_write(raw_data(path), uint(len(path)), raw_data(samples), uint(len(samples)), channels, rate, u32(encoding), read_into, &into, nil)
	return into.text, ok
}
// A WAV file's bytes read (8, 16, 24 or 32-bit PCM, or 32 or 64-bit float):
// its samples, `channels` interleaved, at `rate`; why not, if they aren't
// one.
wav_read :: proc(bytes: []u8, allocator := context.allocator) -> (samples: []f32, channels, rate: u32, error: string) {
	Read :: struct {
		samples:        []f32,
		channels, rate: u32,
		error:          Read_Into,
		allocator:      runtime.Allocator,
	}
	read := Read{error = {allocator = allocator}, allocator = allocator}
	took :: proc "c" (data, _: rawptr, at: [^]f32, len: uint, channels, rate: u32) {
		r := (^Read)(data)
		context = handler_context
		r.samples = make([]f32, int(len), r.allocator)
		copy(r.samples, at[:len])
		r.channels, r.rate = channels, rate
	}
	failed :: proc "c" (data, _: rawptr, at: [^]u8, len: uint) {
		r := (^Read)(data)
		read_into(&r.error, nil, at, len)
	}
	zgx_wav_read(raw_data(bytes), uint(len(bytes)), took, failed, &read, nil)
	return read.samples, read.channels, read.rate, read.error.text
}
