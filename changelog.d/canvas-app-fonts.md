---
section: fixed
---
- **A canvas's text draws in the fonts the app registered** (zgx-desktop, `Application::font`): a window's context took them into its text system alone, never into what canvases rasterize their text with (`GpuContext::add_font`), so a canvas naming the app's family (Zeron's Geist) drew in whatever face the system's fallback found, and at a weight it lacked in a face of another family entirely. Fonts loaded later (`ui.load_font`) already reached canvases.
