---
section: changed
---
- **`Background` and `Brush` are `#[non_exhaustive]`** (zgx): a `match` on either outside zgx needs a `_ =>` arm. They gain variants as CSS's paints arrive (`Css` in this release), and from now on that is no break. zgx's own renderers draw a variant they predate as the fill alone (a box) or nothing (a canvas path).
- Migrate: add `_ => …` to a `match` on `zgx::decoration::Background` or `zgx::canvas::Brush`.
