---
section: changed
---
- **Windows text is set in Segoe UI, in the face DirectWrite matches for each weight, as Chrome's is** (zgx-text): sans-serif is static Segoe UI, Chrome's `system-ui` on Windows, not Windows 11's Segoe UI Variable. A system family's face at a weight and style is the one DirectWrite's `GetFirstMatchingFont` gives, as Skia asks it for Chrome, not CSS's nearest. Medium (500) text is in Segoe UI Semibold and Extra Bold (800) in Segoe UI Black, where they were Regular and Bold. Thin (100) and Extra Light (200) text is in Segoe UI Light. An app's own fonts are still matched as CSS matches them, as Chrome matches web fonts. Interface text on Windows 11 changes slightly: Segoe UI Variable's optical sizes are gone, along with its weights between Segoe UI's own cuts.
