---
section: fixed
---
- **`ui.bitmap` is white, as documented** (zgx-script, Odin's `ui.bitmap`): its pixels were premultiplied grey stored as straight RGBA, so a partly transparent pixel drew darker than white where a bitmap was shown as a picture. Masks, which read only alpha, are unchanged.
