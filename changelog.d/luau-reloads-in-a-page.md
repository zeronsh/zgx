---
section: added
---
- **A page reloads as its app's files are saved.** Under `zgx serve`, zgx-dom subscribes to the server's changes, reads each changed file into the page's app files (`globalThis.zgxAppFiles`) and tells zgx-script. A Luau host of files in memory whose `watch` runs (`zgx_dom::app_script` makes one of the page's app files) then reloads with them, its state kept, as a desktop host reloads with a save. A page served otherwise subscribes to nothing, and `watch` ends at once.
