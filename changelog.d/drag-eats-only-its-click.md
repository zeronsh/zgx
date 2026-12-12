---
section: fixed
---
- **A drag's end eats only its own click** (zgx-dom): the click a drag's release brings is eaten where it was released, and no other. A release with no click after it (over another element, or a synthetic one) used to leave the eater armed, so the next click on the page in that task, on anything, was lost.
