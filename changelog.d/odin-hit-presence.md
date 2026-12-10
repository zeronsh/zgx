---
section: added
---
- **Odin: hit targets, bubbling events and presence** (`bindings/odin`): `ui.hit_target` lets an element sliding away take hits where its animation goes, as Luau's `hit` does; `ui.on_event` hears an event bubble up to it and can stop it, as `View::on_event` does; `ui.presence` keeps what is leaving until its exit animation ends, optionally before the next item enters, as `ui.presence` does in Luau.
