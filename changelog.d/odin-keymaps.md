---
section: added
---
- **Odin: keymaps and actions** (`bindings/odin`): `ui.keymap({...})` binds keys to named actions on an element, `ui.key_context(name)` names where a binding applies, and `ui.on_action(name, proc)` runs an action as it bubbles up, as Luau's `keymap`, `key_context` and `on_action` do. Headless tests press ⌘ shortcuts as the platform does.
