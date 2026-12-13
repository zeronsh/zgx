---
section: added
---
- **Grids size the tracks past their template**, as CSS's `grid-auto-rows` and `grid-auto-columns`: `.grid_auto_rows("30 min-content".parse()?)` in Rust, `auto_rows = "30 min-content"` / `auto_cols` in Luau, `ui.auto_rows(…)` in Odin. Each new track takes the next size in turn. Before, every track past the template was `auto`.
