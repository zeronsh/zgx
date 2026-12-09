---
section: added
---
- **Odin: the rest of Luau's core** (`bindings/odin`): a list takes a scroll view's options (`overscroll_contain`, `scrollbar`, `scroll_padding`), rows of the `heights` it gives with `sticky` rows held at its top and pushed up by the next (section headers), and measured rows that stand at what `estimate` says at the list's width until shown. A subtree takes a theme of its own (`ui.make_theme`, `ui.theme`, fixed or picked as a state says); an element is disabled now or as a state says (`ui.disabled`); a style follows a number state mapped from one range to another with no proc called as it changes (`ui.mapped`, Luau's `ui.map`). A sized list gives the list it wraps its own options, so its scrollbar, keys and edges' events stay the list's.
