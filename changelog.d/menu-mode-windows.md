---
section: added
---
- **`app_menu_bar` keeps Windows' menu mode**:
  - Alt pressed and released alone goes to the bar's first menu, focused but not opened. Alt alone again, or Escape on the bar, goes back to what had focus. With a menu open, Alt alone closes it and goes back too.
  - On the bar, a menu's letter opens it without Alt.
  - F10 enters the same mode, so Escape on the bar returns from F10 as well.
  - This matches Win32's menu bar (`SC_KEYMENU`) and WPF's main menu. Alt with another key in between is not Alt alone, and neither is Alt released as the window loses focus (Alt+Tab).
  - Linux (GTK's bars take F10) and macOS are unchanged.
