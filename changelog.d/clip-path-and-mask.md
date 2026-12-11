---
section: fixed
---

- **`clip_path` and `mask_image` on one box both apply, as Chrome's do** (zgx, zgx-script): the box shows inside the clip's shape and through the mask's alpha, multiplied, where the clip path alone used to win. The two are made into one mask at the flush, as large as where they meet.
