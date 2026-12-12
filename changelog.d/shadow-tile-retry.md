---
section: fixed
---
- **A page with more large box shadows than a frame's tile credit draws them all exact a few frames later**: a shadow refused a new corner tile (new tiles in frames one after another share a quarter of the atlas, so a blur animated frame by frame can't fill it) drew the erfc of its distance, rounded corners and all, for as long as frames kept coming. Now a tile wanted again the frame after it was refused (a shadow holding still) is made from a credit of its own, and the frame refusing it asks for that frame.
