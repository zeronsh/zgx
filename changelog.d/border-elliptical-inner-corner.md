---
section: fixed
---
- **Sides of two border widths meet round an elliptical inner corner** (zgx, zgx-gpu): a rounded box whose style's top and side borders differ (10 and 2 px at radius 20) drew its inner corner as a circle of their mean, thickening the thin side along the curve. It is now CSS's padding edge, the outer radius less each side's width across and down, as in Chrome. Equal borders draw as before.
