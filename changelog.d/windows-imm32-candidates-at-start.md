---
section: fixed
---
- **IMM32's candidates stay at the composition's start on Windows** (zgx-desktop): with `ZGX_TSF=0`, an input method's candidate window stays where the composition began while it is typed, as a Win32 edit's and WPF's text box's do, and moves to the clause once it converts. Before, it followed the caret through the composition, a character's width at each key.
