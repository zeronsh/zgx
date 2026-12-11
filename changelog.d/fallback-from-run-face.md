---
section: fixed
---
- **On macOS a character a font lacks falls back from that font** (zgx-text): Core Text is asked for the character's face starting from the run's own face (an app's font, or an installed one), as Chrome and AppKit ask it, rather than from the system font. Text in an app's font now draws `▾` and `✓` in Lucida Grande, as Chrome does, not SF: a `▾` at 12 px is 2 px wider, and a control holding one is as wide as Chrome makes it. Text in the system font falls back as before.
