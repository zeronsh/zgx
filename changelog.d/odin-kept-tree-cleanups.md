---
section: fixed
---
- **A native tree built again for its first animation keeps what it holds** (zgx-script, `bindings/odin`). A tree that names an element and was built before the app's first animation (or before an owner existed) is built again in its place. Building it again ran the first build's `on_cleanup` calls, which let go of state the new build still used, so an Odin `presence` (or a list with motion) in that tree crashed. The tree's own cleanups now run once, when the build that replaced it goes.
- **Odin: a `Tween` without a duration takes the animation's.** `ui.Tween{from = 0, to = 1}` was instant, because its zero duration was sent as 0 ms. A duration left 0 is now the animation's (`opts.duration`), as a delay left 0 already was.
- zgx-c's `zgx_anime_ready()` makes the showing interface's animation engine before a tree is built, so the elements in it are found by id from the start.
