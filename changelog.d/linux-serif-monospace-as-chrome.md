---
section: changed
---
- **On Linux, serif and monospace text draws in the faces Chrome draws them in** (`FontFamily::Serif`, `FontFamily::Monospace`, Luau's `font = "serif"` and `"monospace"`): Times New Roman and Courier New as fontconfig resolves them, Liberation Serif and Liberation Mono (or Tinos and Cousine) on most systems, where zgx took DejaVu Serif and DejaVu Sans Mono, fontconfig's own serif and monospace. Chrome on Linux keeps those two generics as its own font preferences rather than asking fontconfig. Without any of them installed, fontconfig's order for the generic, as before. Sans-serif is unchanged: fontconfig's, as Chrome's `system-ui` is.
