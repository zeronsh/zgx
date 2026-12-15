---
section: performance
---
- **A text area scrolls by copying its pixels** (zgx-gpu): two things under the view no longer force it to repaint whole every frame. Its empty placeholder text draws nothing, and its own box's border and rounded corners lie outside the view, which is inset past them. Before, every scroll frame of a `ui.textarea` (an editor) repainted it.
