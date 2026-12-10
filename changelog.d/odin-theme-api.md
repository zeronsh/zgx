---
section: added
---
- **Odin reads, registers and follows themes as Luau's `ui.theme` does** (zgx-c, `bindings/odin`): `ui.theme_name` and `ui.theme_kind` (followed in a computed value or an effect), `ui.theme_names`, `ui.register_theme` (a named theme of a kind, extending another, with tokens set), `ui.default_theme`, `ui.follow_system_theme` and `ui.token_value` (a colour, number, font, text or shadows). C: `zgx_theme_default`, `_current`, `_kind`, `_names`, `_register`, `_follow_system` and `_get`.
