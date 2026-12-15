---
section: performance
---
- **An element's string and boolean styles are read where they lie** (zgx-script): `align = "center"`, `w_full = true` and the like become their literal straight from the table being built, as numbers and colours already did, without the reference and the conversion layers the general path makes first (about 500 instructions less each). A list's rows are mostly such styles: the `library-scroll` gate cell takes 0.72% fewer instructions, `transcript-scroll` 0.38%, `library-scroll-lazy` 0.51%.
