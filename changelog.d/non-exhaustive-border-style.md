---
section: changed
---
- **`BorderStyle` is `#[non_exhaustive]`** (zgx): a `match` on it outside zgx needs a `_ =>` arm. It gained CSS's double, groove, ridge, inset and outset in this release, and later styles are no break from now on.
- Migrate: add `_ => …` to a `match` on `zgx::decoration::BorderStyle`.
