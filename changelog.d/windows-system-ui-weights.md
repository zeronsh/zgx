---
section: fixed
---
- **Windows draws `system-ui` and `sans-serif` in Segoe UI, its weights matched as Chrome matches them**: the nearest weight, the heavier of two as near, as DirectWrite matches an installed family, so 500 is Segoe UI Semibold and 800 its Black, as in Chrome (CSS's matching took its Regular and its Bold). Segoe UI Variable, which zgx took where Windows 11 has it, drew 500 and 800 at weights Chrome never shows. A font the app loads from memory keeps CSS's matching, as a web font does in Chrome.
