---
section: fixed
---
- **A click on Windows lands where it is pressed**: a press that Windows delivers before the pointer's move to it (synthesized input from assistive tools and test drivers, or a click right after the cursor is placed) is placed by its own message, as Win32's controls place it. Before, it landed where the pointer had last moved, focusing the control clicked before.
