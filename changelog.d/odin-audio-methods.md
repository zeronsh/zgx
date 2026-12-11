---
section: added
---
- **Odin: binaural sound, sends, a voice's own low-pass, partway starts, WAV reading and every zgx-audio method** (`bindings/odin`, zgx-c), as zgx-audio gives them:
  - `ui.bus_add_binaural(bus, azimuth, elevation, set)` puts a bus's sound in two ears, through a spherical head or the app's own responses (`ui.hrtf_set`). zgx-c now builds zgx-audio's `hrtf` (it has no dependencies of its own).
  - `ui.voice_send` and `Play_Options.sends` mix a voice into up to two more buses; `ui.voice_cutoff` and `Play_Options.cutoff` set its own low-pass; `Play_Options.offset` starts a sound partway through.
  - `ui.wav_read` reads a WAV file's samples; `ui.sound_format` gives a sound's frames, channels and rate.
  - `ui.set_ui_sounds` passes the user's interface-sound setting on; `ui.audio_rate`, `ui.audio_block_times`, `ui.audio_pull_running` and `ui.audio_pull_set_rate` round out the engine.
  - A custom effect can be given a bus's level each block (`Custom_Effect.side`, read with `ui.effect_side_chain`).
  - The same in C (`zgx_embed.h`). `odin_parity` now lists every zgx-audio method and its modules' items, each mapped to its Odin proc or reason.
