---
section: changed
---
- **Linux text takes Chrome's text contrast there** (zgx-gpu, zgx-text): each glyph mask takes Skia's preblend table for its colour's luminance class as Chromium builds Skia on Linux (gamma 1.2, contrast 0.2). White text's half-covered pixel draws at 144, black text's at 124. Before, coverage was drawn as it came. Light text on Linux now looks a little heavier, dark text a little lighter at its edges. On Windows and Linux a colour's class now comes from its channels cut to 3 bits first, as Skia's does: (50, 200, 30) is class 5, not 4. The tables take each class's luminance as Skia does, its 3 bits repeated through a byte (class 5 is 182, not 5/7 of 255).
