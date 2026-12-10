---
section: performance
---
- **Windows with a translucent group keep their frames** (zgx-gpu): a group below opacity 1 painted as a layer stopped frame keeping, and worse, each frame then walked and drew the whole window to keep one it gave up. A kept frame now holds a plain layer's composite as one item: a change inside the group paints its layer again and makes that item again, wherever the damage lies. With a 340×200 group in a 1180×780 window, 600 frames cost 12% fewer instructions with values ticking across the window, 17% with one inside the group too, and 42% scrolling a list beside it.
