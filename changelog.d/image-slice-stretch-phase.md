---
section: fixed
---
- **A nine-slice image's stretched pieces map their texels edge to edge, as browsers draw a border image** (zgx-gpu): each piece's first texel starts at its edge and its last ends at the other, reads held half a texel inside a cut so nothing comes in from the next piece; each end was inset half a texel, stretching the piece's texels on another phase.
