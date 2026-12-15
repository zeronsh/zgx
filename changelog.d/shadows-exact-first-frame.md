---
section: fixed
---
- **A page's box shadows are exact on its first frame**: a blurred shadow's corner tile took the whole of a frame's allowance for new tiles, so with more than one on a page the rest drew their distance's blur first (up to 55/(r/σ) levels off at a rounded corner) and changed to the exact shadow a frame or two later. Tiles are now as fine as their blur needs (a card's σ 8 shadow rounded 16 takes 32 texels a side, not 128) and hold only what the distance's blur leaves out, so a page of cards fits in one frame, within 0.6 of a level of the blurred box.
