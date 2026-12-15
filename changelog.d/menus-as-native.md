---
section: changed
---
- **A submenu opens and closes after the pointer as each platform's do**:
  - **Windows:** a submenu opens once the pointer has rested on its item for the menu show delay (400 ms), and an open one closes as long after the pointer moves to another item, as Win32's and WPF's do (`MenuShowDelay`).
  - **Linux:** a submenu opens at once, but with one already open the switch waits 80 ms, as GTK's popover menus do (`OPEN_TIMEOUT`).
  - On both, a pointer crossing another item on its way into an open submenu keeps it open. Before, every platform opened and closed submenus the moment the pointer entered an item.
  - **macOS:** a submenu opens 200 ms after its item is highlighted, by the pointer or by the keys (focus staying on the item), and an open one closes the moment the pointer moves to another item, unless the pointer is heading into it: then the item it crosses takes over only after 200 ms, as AppKit's menus do (measured on CI's macOS runner by `scripts/macos_menu_survey.py`).
  - The delays need a task runner; without one, as in most tests, nothing waits.
- **Escape in a submenu on Linux and macOS closes every menu of its chain** and gives focus back to what opened the first, as GTK's popover menus and AppKit's menus do (before, it closed the submenu alone, which it still does on Windows, as Win32's and WPF's do; Left closes the submenu alone everywhere).
