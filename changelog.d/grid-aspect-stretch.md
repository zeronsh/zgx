---
section: fixed
---
- **A grid item of an aspect ratio stretched to its row widens its column**, as in Chrome: an item of a ratio, auto in both axes, beside a taller one takes its width from the row's height and its `fr` column grows to hold it. Before, the column kept the width it had before the rows were sized when another item's contribution changed first (vendored taffy refreshed only the first).
