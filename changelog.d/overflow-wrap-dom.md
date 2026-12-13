---
section: changed
---
- **On the web (zgx-dom), wrapping text says `overflow-wrap: break-word`, not `anywhere`**: its min-content is its widest word, as in native zgx, so boxes sized by min-content (`min-width: auto`, intrinsic grid tracks) are wider and no longer split words. Breaking a word too wide for its line is unchanged.
