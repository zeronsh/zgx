---
section: fixed
---
- **Odin's `ui.animate` animates a video stage's elements** (`ui.video_stage`, a film or a rendered view): their views are the interface shown while they live, as a window's is, where before it said "no interface shows yet". An interface mounted over another on a thread has an engine of its own, and the one before shows again as it goes, its animations still running and `ui.animate` taking new ones. Odin's media, text and animation views are checked against their Luau twins, drawn pixel for pixel alike (`twins_test.odin`).
