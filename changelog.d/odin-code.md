---
section: added
---
- **Odin has the code editor example, measured against Luau and Rust** (`bindings/odin/examples/code`): the Luau code editor's text area of any length, coloured a line at a time by a Rust, Luau or JSON tokenizer, with line numbers, the current line, Tab indenting, every match of a search marked, the find bar (count, previous and next, match case, replace and replace all), the status bar following the caret, files opened and saved, with a Rust twin (`code_twin_bench`). A headless test turns the wheel over an id or target (`ui.wheel_target`), and `ui.count_matches` counts a text state's matches as Luau's `state:count` does.
