---
section: fixed
---
- **An Odin interface mounted over another animates the elements it mounted with** (a stage over an app's window, a second headless interface): a tree built while another interface showed is built again, as it mounts, on its own interface's runtime, and its named elements wait for its engine, not the other's. The one below keeps its animations meanwhile. A second headless interface on a thread waits on the thread's virtual clock (`ui.wait`), where before its waits passed no time.
