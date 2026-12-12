---
section: fixed
---
- **An input method switched on from outside reaches a zgx editor on Windows** (zgx-desktop): while an editor has focus its window has IMM32's input context as well as the Text Services Framework's, as a Win32 edit's and WPF's text box's window has, so `WM_IME_CONTROL` and `ImmGetOpenStatus` (an IME switcher, a script opening the Japanese IME) open and read the input method there. Before, the window had no IMM32 context under TSF, and opening the IME that way did nothing.
