---
section: fixed
---
- **A scroll view keeps the offset it mounts with**: a position restored as the view mounts (a scroll state given an initial value, in Rust or Luau) holds until the view and its content are laid out and is clamped then, as CSS clamps `scrollTop` after layout. Before, the binding clamped it to 0 against the not-yet-laid-out content and wrote that back, so the view showed its top.
