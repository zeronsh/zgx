---
section: added
---
- **Odin's 3D and sound take theme colours and eased numbers** (zgx-c, `bindings/odin`): `ui.token_color(token)` gives a theme token's colour, and read in an effect it runs again as the theme switches, so a material or light can follow the theme as Luau's `$token` colours do. `ui.eased(binding)` turns a `ui.tween`, `ui.spring` or `ui.loop` into a number state that moves frame by frame in Rust with no Odin called; anything that takes a `Num` follows it, a voice's gain or pan among them. `ui.scene_follow(s, object, part, n)` makes an object's position, scale or turn about an axis follow a number state.
