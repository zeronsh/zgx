---
section: performance
---
- **On macOS, a text's new glyphs are drawn together, on the system's threads** (zgx-text, zgx-gpu): Core Text's glyphs (2 µs each) had made a text-heavy page's first frame 5 ms slower than with swash's; it is now within 0.2 ms of it (25.4 ms against 25.3, 30.6 before; Apple M5 Max). A face loaded from bytes is no longer looked up by name in the system's fonts first (2 ms a face), and a run's glyphs find their font without a map lookup each.
