---
section: changed
---
- **A drag begins once the pointer is past the drag threshold along either axis** (zgx), as Windows' `DragDetect`, GTK's and Chrome's drags measure it, rather than past a circle of that radius. A press moved 3 points across and 3 down is still a click at the default threshold of 4. This covers text drags, selection by dragging, menus' press-drag-release and the Linux title bar's move. `zgx::input::past_drag_threshold` measures it.
