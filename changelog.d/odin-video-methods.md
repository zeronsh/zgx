---
section: added
---
- **Odin: a video script followed as it's saved, encoded parts joined, and frame helpers** (`bindings/odin`, zgx-c), as zgx-video gives them:
  - `ui.video_script_watch(script, changed)` follows a composition script as it's saved (zgx-video's `ScriptWatch`): loaded again when a file of it changes, as the system says, `changed` told as each load lists its compositions (`ui.script_watch_compositions`), until `ui.release_script_watch`.
  - `ui.concat_encoded(parts, output, format, audio)` joins segments of one encoding without encoding them again; `ui.video_entry_of(path)` finds the file a script directory starts at.
  - `ui.straighten_pixels` makes premultiplied frames straight; `ui.video_is_sequence` says whether an output path is a PNG sequence.
  - `odin_parity` now lists every zgx-video method and its modules' items, each mapped to its Odin proc or reason.
