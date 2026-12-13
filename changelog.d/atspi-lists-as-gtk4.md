---
section: fixed
---
- **A list navigated by its rows tells Orca which row is chosen, as GTK4's list view does** (Linux, AT-SPI; through AccessKit, macOS and Windows too): a virtual list with keyboard navigation is a list (its rows were list items with no list), with AT-SPI's Selection interface saying which row is chosen and `selection-changed` as the arrows choose another; it still takes focus and scrolls by assistive technology's actions. A scroll view is AT-SPI's scroll pane, as a GtkScrolledWindow is, not a panel. Measured against GTK4 on X11 and Wayland (`scripts/atspi_text_survey.py`, which now covers a list's rows and a scrolled area and runs under Sway).
