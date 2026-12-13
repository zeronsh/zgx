# Plugins: scripts that extend an app

A zgx-script app can be extended by scripts that run beside it, each in a VM of its own, and add to the app, filter what it shows or replace parts of it. They can reach places the app never prepared, the way WordPress plugins reach into a theme. zgx has no idea of a plugin: every script is equal, and each reaches everything the app's own script does. What tells them apart is mechanism, not permission: each has its own VM, its own errors, its own limits, and reloads on its own. This guide walks through the example in `crates/zgx-script/examples/plugins` (run it with `cargo run --release -p zgx-script --example plugins`). The reference is [state.md](reference/state.md#plugins-and-slots), and the design is [design/plugin-hooks.md](design/plugin-hooks.md).

## The example

A task list. Two scripts extend it:

- **focus** adds a Focus button beside the app's Add button. While focus is on, it filters the list down to the tasks not yet done.
- **stamps** puts a mark before the title and replaces the empty state with its own. It also replaces the app's row module with one that wraps the original and adds a "done" badge from a package the app uses.

```
examples/plugins/          the app
  app.luau
  components/task_row.luau required as @app/components/task_row
  plugins/focus/init.luau
  plugins/stamps/init.luau, task_row.luau
examples/plugins_kit/      a package (`kit`), outside the app
examples/support/plugins_host.rs   the host: tasks, actions, the scripts it loads
```

## Loading scripts

The script the host is made with is the root script: its view is the one that mounts. Others load beside it, each in a VM of its own:

```rust
host.set_scripts(vec![
    Script::file("focus", plugins.join("focus/init.luau")),
    Script::file("stamps", plugins.join("stamps/init.luau")),
]);
```

- `Script::file(name, path)` loads a file, which hot reloading watches; `Script::code(name, code)` loads source held in memory. The name is what its errors, its saved state and the reports below call it.
- `set_scripts` takes effect from the next `reload`. A script no longer given is unloaded: its effects, timers, windows, sockets and calls end before the next load is in.
- `ScriptHost::scripts_in(dir, limits)` loads every `.luau` file in a folder beside the root, by name, before those `set_scripts` gives; a file added to the folder loads as the host hot-reloads.
- Scripts beside the root load before it, so their slots and targets are there as the root lowers. One that fails to load is left out and its error reported; the root and the others load.
- A script's files are source, always: Luau checks no bytecode it loads, so a script's bytecode is read as source and fails to parse, rather than run. Only an app's bundle carries bytecode, its build's.

**Limits.** Each script runs within its own `Limits`, which the host sets: `Script::file(..).limits(Limits { … })` for one beside the root, `ScriptHost::limits` for the root's.

| `Limits` field | What it bounds |
| --- | --- |
| `memory` | its VM's heap: past it an allocation fails as the script's error |
| `load` | how long evaluating the script as it loads may take |
| `call` | how long one handler or computed call may take |
| `voices` | how many sounds it plays at once |

`count_state` counts what the script's states hold in Rust against `memory` too (sounds and effects with them): the meter, which weighs each state write, so it's off unless set.

`Limits::default()` has none of them: a script given no limits has no memory cap and no time budget, and pays no watchdog or clock overhead per call. `zgx run`, `zgx test` and `zgx audit` run the root script with `Limits::default()` (as does `Limits::app_budgets()`); hosts that want hard bounds opt in with explicit `Limits` fields.

## Rules are the app's

zgx enforces no rule between scripts: any script may call any host action, read and write any shared state, fetch anything, open windows, replace any module. An app that wants rules (a plugin store, a template someone shares, a manifest a person approves) enforces them itself, where it decides what a script's request does:

- **A host action, function or async action** can read `host.calling_script()`: the name of the script calling it now, inside the call, and `None` outside one. So an action can answer each script in its own way, or refuse one.
- **A transport** (`streaming_fetcher`, `socket_connector`) reads `Body::script()` and `Socket::script()`: the script that made the request, the root's included. So a host's fetcher decides where each script may reach.
- **Which scripts load, and within what limits,** is the host's: `set_scripts` and `Limits`.

The terminal example (`crates/zgx-desktop/examples/terminal/plugins.rs`) is a whole system on top: a folder per plugin with a manifest saying what it needs, a sheet asking the person to allow it, and its panels opened from ⌘K. The list is for the person to decide by; running, a plugin reaches what zterm's own scripts do.

## Making an app extensible

**Every element with an `id` is a target.** A script names it as `#id`, and adds before or after it, as its first or last child, replaces it, removes it or filters it. Nothing else is needed: an app with ids is already extensible.

**Declare the points you mean to keep.** `hook = "toolbar.add"` names a stable point that scripts target as `hook:toolbar.add`. Ids are your internals: a script targeting one works today and may break when the app changes, which the docs of an extensible app should say plainly. Declared hooks are the ones you promise to keep. The example's Add button carries both:

```lua
ui.button { id = "add", hook = "toolbar.add", "Add", on_click = add }
```

**Keep the host's own controls on top.** A view a host composes around the app's (`render`) can hold `modal(label, open).top_layer()` (`View::top_layer`): a layer filling the window, above whatever a script opens (`ui.modal`, `ui.layer`, a popover, a fixed node at any `z`), and live under them, so its controls take the pointer while a script's modal is up. The pointer passes through it but for its controls, and it takes no focus. A script's `z` orders its element among its siblings and can't reach it.

Scripts may also target an element by role and name, as the app writes them (`role:button "Add"`, or `"Add"`). That is convenient and the most fragile form; prefer declared hooks.

**Classes and chains.** `.session-row` targets every element with that class (`class = "session-row"`), and a contribution goes beside or in place of each. `#sidebar >> .session-row` targets those inside `#sidebar`, at any depth: each part before a `>>` is an element above the one before it. Parts combine as one element's (`#save .primary`, `role:button "Add"`). A chain is checked as the element mounts, so one in a row of a `ui.each` inside the sidebar matches, and the same class elsewhere doesn't. `ui.filter` takes the same targets.

Targets match every owner's elements: the app's, and what other scripts and native code added (its ids, classes and hooks are targets as the app's are). Each element knows who made it (its origin), and two rules keep composition finite: a hook never applies at its own owner's elements, and never inside what it added itself. So each hook applies once at most along a path, a replacement matching its own target doesn't replace itself, and two scripts targeting each other's additions end. A node another script put in a slot is no target.

**An app can be its regions alone.** `crates/zgx-script/examples/composed` is three empty, named regions (`#toolbar`, `#main`, `#status`); everything in them comes from owners: one script adds a title and a counter, another wraps the main region in a card, adds a switch, and filters the counter's button and title by their ids; the host's Rust owner adds a status line following the shared count and filters the count's text (`examples/support/composed_host.rs`; run it with `cargo run --release -p zgx-script --example composed`). Taken back, the regions are empty again. The same app in Odin is `bindings/odin/examples/composed`. Named regions replace `ui.slot`, which is deprecated: `ui.column { id = "sidebar" }` takes `ui.contribute { target = "#sidebar", append = node }`, and everything else owners do at an element.

**Let modules be replaced where that makes sense.** A module the app requires as `@app/<path>` (from its own directory) can be replaced by any script. A relative `require("./x")` never can. The example requires its row as `@app/components/task_row` on purpose.

## What scripts do

| | call |
|---|---|
| add beside an element | `ui.contribute { target, before = node }`, `after = node` |
| add its first or last child | `ui.contribute { target, prepend = node }`, `append = node` |
| put a node in its place | `ui.contribute { target, replace = node }` |
| leave it out | `ui.contribute { target, remove = true }` |
| wrap it | `ui.contribute { target, wrap = function(el) return ui.column { header, el } end }` |
| pass a prop through a function, or set it | `ui.filter { target, text = fn, w = 120, … }` (text, label, hidden, disabled, tooltip, items, order, class, any style, a handler) |
| replace an app module | `ui.override { module = "@app/…", with = "./file" }` |
| add to a slot the app made (deprecated: append to a named element) | `ui.contribute(name, node)` |

From the focus script:

```lua
ui.contribute { target = "hook:toolbar.add", after = ui.button { id = "focus", on_click = ui.toggle(focus), … } }
ui.filter {
	target = "#tasks",
	items = function(items)
		if not focus:get() then return items end
		…
	end,
}
```

A filter runs in the script's VM. It runs again whenever what it reads changes: the list it filters, and `focus`, the shared state it reads. It never runs per frame. A filter that fails is reported as the script's error, and the value shows as it was.

**Styles, classes and handlers**: a filter takes any style by its name (`w = function(w) return w * 2 end`, `bg = "$accent"`, or several as `style = { p = 8, opacity = 0.5 }`), `class` (the classes as one string, which selectors then find), and any handler, `on_click = function(original, …) … end`: the function is given the element's handler and what it is called with, and calls it or not, as often as it likes. A value instead of a function sets the prop; a state sets it to what the state holds, followed. A handler filter wraps only a handler the element has (one without stays without), and the last by order is called first. A style is given as a script writes it (a number, `"50%"`, a colour's `"#rrggbbaa"`). A pointer move through a Luau handler filter that passes what it was given on costs about 28k instructions more than without (a pointer move is about 16k): the event crosses into the filter's VM once, and comes back as the element's own.

Before and after work among a container's children. The app's root element, and the panes of a split or a library component, are not targets. The root of a `ui.each` or `ui.list` row takes them a row each: what is added lays out as the list's own items, moves with its row as the list reorders, goes with it when it is removed, and reads what the row's root provides (`provide`), live. So does the root of a `ui.show`'s or `ui.switch`'s branch, or of a component: the additions are siblings in the parent's flow, come and go with the branch, and read what the root provides. So does a `ui.presence`'s content: what is added enters with it, and as it leaves, stays where it was until its exit animation ends, then goes in the same frame. Where a root can't have siblings (the app's root, a window's root), adding before or after it is an error in `host.contributions()` and to the script.

What a script adds reads what the app provides above where it lands (`provide`, `ui.use_context`), nearest first. A value arrives as a copy in the script's own VM; a state arrives as the same state, so what reads it follows the app's changes and a write changes the app's; a name nobody provides gives the default. A function can't cross into another script: providing one where another script's node reads it is an error naming it.

**Order among scripts** never comes from which loaded first: what several scripts add at one element (before it, after it, a filter, a slot's contributions) goes by script (a file script by its path from the app's folder, so `a/init.luau` comes before `b/init.luau`; a script given as code by its name), then in the order each script added it. Two entries that are the same script (one path, or one code script's name) load once: the second is left out, and the load says so. Of several scripts replacing one element, the last in that order shows, whichever loaded first; in a debug build the others are told, in `host.contributions()` and as their script's error, never dropped in silence. One script replacing an element twice shows its last, and is told nothing.

**First and last children, and removing**: `prepend` and `append` add an element's first and last child; its own children stay, their state kept, as these come and go (the first owner adding so builds the interface again, once). `remove = true` leaves the element out: it isn't built at all, and as the removal goes (the script reloads without it, the native owner is taken back) it is built fresh, its state starting again; of a removal and a replacement at one element, the later in the order below shows. In a native tree (C, Odin), whose elements are made once, a removed element is hidden instead, as if it weren't there: no room in layout, no accessible node, no focus (one it had goes) or tab stop, no hits, no paint, and nothing of it laid out or walked a frame. As the removal goes it shows again as it was, its state kept, where a script's element starts again.

**Wrapping**: `wrap = function(el) … end` puts the element inside what the function makes, `el` standing for the element. It runs once, as a component does. Wraps at one element stack by `priority`, the lowest innermost, and the element is moved between them, not built again: its state is kept as wraps come and go (the first owner wrapping anywhere builds the interface again, once). A function that fails or returns no node is reported, and the element shows unwrapped. A Rust owner wraps with `owner.contribute(target, Place::Wrap, |el: View| …)` (at a priority, `owner.priority(n).contribute(…)`).

**A priority** puts an entry before or after others' whatever their names: `ui.contribute { target = "#save", after = node, priority = -1 }`, and `priority = 1` on a `ui.filter` (where `order` stays the children's order). Entries go by priority (lower first, 0 unless given), then by owner, then as each owner added them.

**A script adds while its app shows too**: `ui.contribute { target, … }` or `ui.filter { … }` called after the script has loaded (in a handler, a command, a task) applies at once, where its target is mounted (in rows and branches already built as well). What a script adds so is its own, as what it adds as it loads: it goes, at once, with the script (`set_scripts` without it, a reload of the app or of the script). A slot's contribution (`ui.contribute(name, node)`) applies with the next load.

**Native code adds too, while the app shows** (doc-hidden, for a plugin engine around the host): `host.composition()`, or `Composition::of(runtime)` where there is no host, gives the runtime's `Composition`; `let me = composition.owner(name)` makes an owner, a handle (neither `Copy` nor `Clone`) that takes back all it added as it drops (or `me.retract()`), so a plugin holding it, or a component keeping it (`cx.retain(me)`), takes its additions with it; `me.contribute(target, Place::Before | After | Replace | Prepend | Append | Remove, || view)` (`zgx_script::composition::Place`; the crate's own `Place` is a store's) adds a Rust view at each element the selector names, built as it mounts (never for `Remove`), and `Place::Wrap` takes `|el: View| view`; `me.filter(target, prop, |value| value)` passes a prop through a Rust function, given and returning the prop's `Value` as a script sees it (a handler's is given what it is called with as a list, and returns what the element's is called with, or nil for not at all). The typed forms take one kind of prop each, as C's and Odin's do: `filter_text` (`|text: &str| String`: text, label, tooltip, class, order, a style as text), `filter_bool` (hidden, disabled), `filter_number` (a style's number, NaN where none is set), `filter_handler` (`|| bool`: whether the element's runs) and `filter_style` (a style's `StyleValue`: a number, text, yes or no, or none). Each goes at priority 0, as a script's does unless it says; `me.priority(n)` adds at another (`me.priority(10).filter_text(…)`). A target that is no selector (`ComposeError::BadTarget`) or a prop that isn't filtered (`BadProp`) is refused, nothing changed. A Rust view is found as a script's element is, by the same names: `.id("sidebar")` (`#sidebar`), `.class("card primary")` (`.card`), `.hook("toolbar.add")` (`hook:toolbar.add`), and `.label("Save")` with its role, its `.role(…)` or a button's own (`role:button "Save"`; `accessible_label` names it to assistive technology alone); the DOM takes the id and classes as its own `id` and `class`. Named so, a view mounted while the thread has a composition (its runtime's first `Composition::of` or owner, or a script's) is a mount point, as a native tree's named element is; one mounted before isn't, and stays plain, where a script's interface builds again as its first owner comes. So make the composition before mounting the Rust views it should find; a debug build says so, once per runtime, when its first composition comes after named views mounted. A view naming none costs nothing. Scripts' owners are their host and identity, native owners their name, distinct (`OwnerKey`): a native owner named `plug.luau` and a script `plug.luau` both apply, scripts' first at one priority. A native owner applies at every host on the runtime, whether it loaded before the registry was made or after; a script's, at its own host.

Each change builds only where it applies: an element with an id or a hook (every element of the app's, once a target names neither) is a mount point, what it shows kept by key, so the element, its siblings and their state stay as an owner adds beside it or takes back, and what is added stays as owners change elsewhere. A replacement or filter coming or going builds that element again. The first entry, a target naming neither an id nor a hook, or a new `>>` part, where the interface was built without, builds the interface again, once. A list's rows and a branch's root are mount points too: a change reaches the rows and branches already built. What changes the registry while the interface builds (in a contribution's builder, a filter, or a host function a script calls as it builds) applies when the build ends, as one change. A Rust filter that reads a signal runs again as it changes, as a script's does. What an owner took back drops: its builders and filters, and what they hold (a filter's text is a function of the app's script until its collector runs).

**From C and Odin** (zgx-c, ABI 5; `bindings/odin/README.md`): `zgx_owner_new`, `zgx_contribute` (`ZGX_BEFORE`, `ZGX_AFTER`, `ZGX_REPLACE`, `ZGX_PREPEND`, `ZGX_APPEND`, `ZGX_REMOVE` or `ZGX_WRAP`, whose tree holds the element at its node of kind `ORIGINAL`, Odin's `.Wrap` with a `proc(el: Node) -> Node`; a builder function, its data, and a `free` called once as the owner is taken back, the runtime ends, or the call is refused), `zgx_filter_text` (text, label, tooltip, class, a style written as text), `zgx_filter_bool`, `zgx_filter_number` (a style's number), `zgx_filter_handler` (whether a handler runs) and `zgx_retract` are these calls, each giving a code (0 done, −1 stale owner, −2 bad target, −3 bad prop, −4 a panic caught, nothing changed). A native tree's element marked `ZGX_NODE_NAMED` (the Odin bindings mark each with `ui.id`, `ui.class`, `ui.hook`, `ui.role` or `ui.label`) is a mount point: what native owners add at it applies at once, owners made after the tree mounted too. Built while the thread has no owner, a tree holding one costs its names nothing: it is kept, its texts copied, and builds once more as its runtime's first owner comes, its named elements then mount points, its lists' rows too. A tree naming no element is never kept, so a list whose rows name theirs is named itself (`ui.id` on the list) for them to follow an owner made later. It takes every contribution and every filter a script's element does, from any owner (a script's too), by one-part targets: `text` (a text of one literal), `label`, `hidden`, `disabled`, `tooltip`, `class` (read once as it is made: what selectors then find of it), `order` (its children moved, not made again), every style, each filter given the element's own value (C's number filter NaN, its text filter empty text, where it sets none), and all 17 handlers, each filter given the event's table as a script's handler is. `items` filters lists of values, which a native list (a count and a row function) isn't. C and Odin owners filter `order` as text: the children's keys, each its id or else its place from 1, apart by spaces, given back in the order they go. Rust views named by `id`, `class` or `hook` take the same. A native app composing links none of the script engine: what script owners' entries hold drops by the script side.

**A module override** runs in the app's VM, as the app's own code, wherever the app requires the module—and therefore runs under the root VM's limits (top-level `limits` in `zgx.json` or `ScriptHost::limits`), not the overriding script's `scripts.<name>.limits`. That is why stamps' row can `require("@app-original/components/task_row")` (the module it replaces, to wrap it) and `require("@kit/badge")`. Of several scripts replacing one module, the last one's wins. `with` is one of the script's own files.

## Reports

**Where a script can put something, and what it can read there**, is `host.elements(&ui, &handle)`: the app's named elements (ids, classes, hooks) grouped by the elements that `provide` context, the app's root outermost. Each group gives a selector that reaches it (its id, or its classes inside the nearest element with one: `#sidebar >> .session-row`), the context names it provides and those it inherits, and its named elements down to the next group. Rows a list repeats are one group with a count; names the source declares that aren't showing (a page not open) are listed `mounted: false`. `zgx inspect elements` (MCP `zgx_elements`) gives the same, a line each and then as JSON. The mounted tree is kept only while scripts beside the root are loaded; without, it lists the source's names (`live: false`).

**What each contribution does now** is `host.contributions()`: for each `ui.contribute { target }` and `ui.filter`, in the order they apply (below), a `ContributionReport { script, target, place, matches, error }`: the script, its target, its place (`before`, `after`, `replace`, `filter`), how many elements it applies at now, and its latest error. A target matching nothing reads `matches: 0`, so a host can say "not shown here" without reading the script's source. The count follows the interface: an element a `ui.show` hides drops out, and one in each row of a list counts a match a row. `zgx inspect contributions` (MCP `zgx_contributions`) gives the same, a line each and then as JSON. Without scripts beside the root the list is empty and nothing is counted.

**Commands** share one namespace: a command `id` two scripts declare is declared twice, an error. A shortcut two commands claim, spelled the same or not, stays with the root script's command first, then with the others' in load order, and the later one is published without it. The contributions list says so after the contributions: place `shortcut`, the command's id as its target, and an error naming the key, why ("taken by the root script", or "taken by the script `focus`") and the command that holds it. `host.dropped_shortcuts()` gives the same typed (`DroppedShortcut { script, command, key, reason, holder }`), to read as `host.commands()` changes.

**Where it shows now** is `host.contribution_bounds("focus")`: a box in the window for each thing that script has mounted in a slot or before, after or in place of an element (what a `ui.filter` changes stays the app's own), for a host to say whose a control is or outline it.

**Removing a script for good**, `host.forget_state("focus")` leaves nothing of its state: its `ui.state` and `ui.persist` values, what waits to be saved and its saved files. Call it once the script is no longer loaded (`set_scripts` without it, then `reload`); loaded again, it starts from its `initial`. A script's saved values are kept under `script:<name>`; one saved by an older zgx under `plugin:<name>` is moved there on its first load.

## Shared state and actions

Each script's `ui.state` is its own. What scripts share with each other and with Rust:

- **Shared state.** `host.shared("tasks", …)` is state Rust and every script share, read and written by each (`ui.shared("tasks", {})`). Its first value is the host's, then the root script's default, then the first other script's. The example's tasks live in Rust: the focus script counts the open ones on its button and filters the list; `focus` is shared state the focus script sets.
- **Actions.** `host.action("complete", …)` is a Rust handler that every script calls with `ui.action("complete", id)` (as a handler) or `ui.invoke`. A name registered twice keeps the later handler; in a debug build, a second registration from another place in the host's code warns (stderr, `ScriptHost::warnings`, the lint strip), naming both places. One from the same place (a host rebuilt) doesn't. An action that should answer one script otherwise than another reads `host.calling_script()`.
- **Everything else** (fetching, the clipboard, files, windows, web views, terminals, audio) every script reaches as the root does.

## Scripts in a Luau app: zgx.json

An app run with `zgx run` has no Rust of its own. Its `zgx.json` names the scripts it loads beside its own, and `zgx test` and `zgx audit` load the same:

```json
{
  "packages": { "kit": "../plugins_kit" },
  "scripts": {
    "focus": "plugins/focus",
    "stamps": { "path": "plugins/stamps", "limits": { "memory_mb": 32, "call_ms": 50 } }
  }
}
```

- **`limits`** (optional) sets bounds for the app's own root script VM (and any module overrides it evaluates): `memory_mb`, `load_ms`, `call_ms`, `voices` and `count_state` (`true` or `false`); each left out is unbounded (`Limits::default()`).
- **`scripts`** maps each script's name to its path from the app's directory: a folder with an `init.luau`, or a file. Or to `{ "path", "limits" }`, where `limits` takes `memory_mb`, `load_ms`, `call_ms`, `voices` and `count_state` (`true` or `false`); each left out has none. A missing path is an error as the app loads.
- `plugins` and `expose`, from older zgx versions, are errors that say what replaced them.
- **The app's script defines its actions** with `ui.actions`, as a Rust host defines its own. Every script calls them as it calls a Rust host's: `ui.invoke("complete", id)`, or `ui.action("complete", id)` as a handler.

  ```lua
  local tasks = ui.shared("tasks", {})
  ui.actions {
      complete = function(id)
          tasks:update(function(list)
              for _, task in list do
                  if task.id == id then
                      task.done = true
                  end
              end
          end)
      end,
  }
  ```

## Packages

Modules several apps share go in a package, a folder outside the app: `ScriptHost::package("kit", dir)` or zgx.json's `"packages": { "kit": "../plugins_kit" }`. Every script requires them as `@kit/…`, and a `.luaurc` alias into the folder lets `zgx check` follow them. Packages are read only and are bundled with the app. A module of one loads in the VM of the script that requires it, with state of its own there. When a package's files change, every script that required from it reloads.

An app using its design system lets each script match whichever template is active:

```lua
local Badge = require("@ds/badge")
ui.contribute { target = "#header", after = Badge { label = "beta" } }
```

`zgx types <script folder>` adds the app's packages as aliases to that script's `.luaurc`, pointing at the folders zgx.json gives, so an editor's luau-lsp completes `@ds/…`. It never changes an alias already there.

## Checking

`zgx lint <dir>` and `zgx check <dir>` cover every script as they do the app. `check` resolves `@app/…` and `@app-original/…` against the app's directory, the nearest holding an `app.luau`. The example's test (`tests/plugins_example.rs`) runs the app, its host and both scripts headless: each contribution, the filter following shared state, the host's actions, and the replaced empty state.
