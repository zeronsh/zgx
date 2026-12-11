---
section: added
---
- **Other windows open in a page, as panels over it.** An Odin app's `ui.open_window`, `ui.window` and `ui.windows` opened nothing in a page (0); each now opens a panel in the page's top layer, the page live around it, with its title in a title bar a drag moves and a close button that asks its `ui.on_close_request` first, `ui.on_window_closed` hearing it close; `ui.set_window_title`, `ui.set_window_size` and `ui.close_window` reach it. A Luau app's declared windows show the same way through `zgx_dom::show_windows`, each open while its state is true and its state set false as its close button closes it.
