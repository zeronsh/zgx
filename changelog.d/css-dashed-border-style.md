---
section: changed
---
- **CSS's dashes are a border style of their own** (zgx): `BorderStyle::CssDashed` replaces the `Dashed { -1, -1 }` sentinel behind `BorderStyle::CSS_DASHED`, so no dash length reads as CSS's by accident. Borders draw as before.
