---
section: performance
---
- **A terminal's pictures change without its rows built again** (zgx-terminal): placing a picture, sending it again where it's placed, or deleting it marked the whole screen damaged, so every row's text was built again though none had changed. Pictures are drawn apart from the text and worked out at each paint, so they now damage no line. terminal_pictures_bench counts 13.5% fewer instructions (345.1 M to 298.3 M, x86 cachegrind); the other terminal cells are unchanged.
