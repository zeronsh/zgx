---
section: added
---
- **Menus take mnemonics on Linux and Windows** (`View::access_key`, still hidden):
  - A letter typed in an open menu, with or without Alt, chooses the item it marks or opens its submenu. Items sharing a letter take turns and choose nothing, as Win32's (`WM_MENUCHAR`), WPF's (`AccessKeyManager`) and GTK's do. Typing a letter no item marks finds an item by its label, as before; Alt and such a letter does nothing.
  - The letter is underlined in the item's label while the keyboard works the menu (opened from the keyboard, or a key moved in it) or Alt is held, as Windows shows keyboard cues and GTK shows a popover menu's mnemonics.
  - Assistive technology is told each item's access key, on macOS too, where AppKit's menus have no mnemonics and typing only finds an item, as before.
- **`app_menu_bar` reads muda's `&`**: `&File` shows as "File" with F as its mnemonic, and `&&` shows as an ampersand. Off macOS, Alt and a menu's letter opens that menu from anywhere in the window, as Win32's and GTK's menu bars do; Alt and another menu's letter moves to that one.
