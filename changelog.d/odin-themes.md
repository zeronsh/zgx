---
section: added
---
- **Themes and locales in Odin match Luau's** (zgx-script, `bindings/odin`):
  - Odin reads, registers and follows themes as `ui.theme` does: `ui.register_theme(json)` (a theme file's JSON or a VS Code colour theme's), `ui.theme_names()`, `ui.default_theme(name)`, `ui.current_theme()` (name and kind), `ui.token_value(token)` and `ui.follow_system_theme({dark, light})`.
  - The locale says which way it runs and which locales the app has: `ui.locale.direction` (`"ltr"` or `"rtl"`) and `ui.locale:locales()`; in Odin `ui.locale_direction()` and `ui.locales()`.
  - `odin_parity` lists zgx's `theme`, `i18n`, `semantics`, `actions` and `keyed` modules whole.
