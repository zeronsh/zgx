---
section: added
---
- **The encoder in a page.** `start_encode_then`, `encode_frame_then` and `finish_encode_then` (zgx-c's `zgx_video_sink_start_then`, `_push_then`, `_finish_then`) encode an app's own frames, telling `done` rather than returning: on the desktop before they return, in a page (`video-render`) through WebCodecs into an MP4 or a WebM where the page may write. `concat_encoded_then` (`zgx_video_concat_then`) joins MP4s or WebMs of one encoding without encoding them again, a WAV given encoded in place of their sound; zgx-video's mux reads back the files it writes to do so.
