---
section: added
---
- **Odin: sound in space** (`bindings/odin`): zgx-audio's `spatial` in Odin and C. An `Emitter` (a falloff, inverse, linear, exponential or the app's own curve; a cone; which way it faces; its own gain; its Doppler factor) heard by a `Listener` gives a voice its gain, pan and pitch and the air's low-pass cutoff: `emitter_update` sends them as ramps over the time to the next update, from where `voice_at` put the voice's next call, and `emitter_place` says what it would send. The numbers alone are there too: `falloff_gain`, `cone_gain`, `air_cutoff`, `doppler`, `equal_power`, `vbap` (any speaker layout) and `listener_pan`.
