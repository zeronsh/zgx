---
section: fixed
---
- **Windows' Text size and "Always show scrollbars" are followed while an app runs, and a dark contrast theme is dark** (zgx-desktop, winit):
  - WinUI's apps follow these two through `UISettings`' events. zgx read them again only on a `WM_SETTINGCHANGE` or when its window came to the front. zgx now follows `TextScaleFactorChanged` and `AutoHideScrollBarsChanged` as WinUI does, and with them `ColorValuesChanged`, `AdvancedEffectsEnabledChanged` and `AnimationsEnabledChanged`.
  - Under a contrast theme the system appearance was light, Night sky's black included. It is now the theme's own, dark where its window colour's relative luminance is under 0.33, as Chrome takes `prefers-color-scheme` there.
