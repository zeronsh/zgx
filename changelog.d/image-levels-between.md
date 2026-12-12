---
section: fixed
---
- **An image drawn smaller samples between its mip levels, as Chrome's does**: each draw takes the level at least its size and leans towards the next, half a level down, also when the same image is drawn larger elsewhere in the frame (a photo and its thumbnail). Before, such a draw took one level alone, and a draw readied before a larger one sampled the larger one's texture. Under Direct3D 11 an image keeps sampling one level.
