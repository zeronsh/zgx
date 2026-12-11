# zgx patch to accesskit_unix 0.22.1 and accesskit_atspi_common 0.19.1

Vendored from crates.io `accesskit_unix` 0.22.1 and `accesskit_atspi_common`
0.19.1 (`vendor/accesskit_atspi_common`), both MIT OR Apache-2.0 (the
published crates ship no license files), and applied through
`[patch.crates-io]` in the workspace `Cargo.toml`. Changes are marked
"zgx patch" in the source.

## Why

AccessKit's Linux adapter leaves out two things Orca reads, which GTK and
Chromium give it:

- AT-SPI's `Table` and `TableCell` interfaces. A data grid read as a table
  with no size, its cells with no row or column, and no header over them:
  Orca can't say "row 3 of 501, Size", or move by row and column. zgx
  already gives AccessKit the counts and indices (`TablePlace`).
- The `expandable`, `expanded` and `collapsed` states. A tree item, a
  select or a date picker says nothing of whether it is open, though zgx
  sets AccessKit's `expanded`.

`accesskit_atspi_common` 0.21 and `accesskit_unix` 0.24 (the latest, of
2026-09) still lack both.

## What

1. `accesskit_atspi_common/src/table.rs`: a table's size (its
   `row_count`/`column_count`, rows not in the tree counted, else what its
   cells reach), a cell's position (its `row_index`/`column_index`, else its
   row's index and its place in the row), spans, the cell at a row and
   column, headers, selected rows. Tests at its end.
2. `accesskit_atspi_common/src/node.rs`: a table role (`Table`, `Grid`,
   `TreeGrid`, `ListGrid`) takes the `Table` interface, a cell or header in
   one `TableCell`; `PlatformNode`'s `table_*` methods; `expanded` as
   `Expandable` with `Expanded` or `Collapsed`, as Chromium's ATK states do.
   AccessKit's state diffing announces the change.
3. `accesskit_unix/src/atspi/interfaces/table.rs`: the two D-Bus interfaces,
   registered and unregistered with the others in `src/atspi/bus.rs`. A
   cell's index is its row times the table's columns, plus its column.
   Selecting rows or columns through `Table` is refused (a table's rows are
   selected through `Selection`, or the keyboard); `Caption` and `Summary`
   are null.
4. `accesskit_unix/Cargo.toml`: built alone, it takes the vendored
   `accesskit_atspi_common`.

5. `accesskit_atspi_common/src/node.rs`: a form field's error
   (`aria-invalid`, `aria-errormessage`), from the vendored
   accesskit_consumer (vendor/accesskit_consumer/ZGX_PATCH.md): the
   `invalid-entry` state while it is invalid, its error message node as an
   `ErrorMessage` relation (as Orca reads it), and the nodes that describe
   it as `DescribedBy`. The crate's `accesskit_consumer` dependency is the
   vendored one (`path`).

6. Another process's tree embedded under a node (a web page's, WebKitGTK
   drawing it in a process of its own; zgx-desktop's `webkitgtk`). A node
   whose author ID is `accesskit_atspi_common::EMBED`, a bus name and an
   object path (and a count, changed to embed again), each on a line:
   - `accesskit_unix/src/atspi/interfaces/accessible.rs`: lists that object
     as its last child (`ChildCount`, `GetChildAtIndex`, `GetChildren`);
     the author ID is no `AccessibleId`.
   - `accesskit_unix/src/atspi/bus.rs`: as the node is registered, and
     whenever its embedding changes (`ObjectEvent::Embedded`, from
     `accesskit_atspi_common/src/adapter.rs`), calls
     `org.a11y.atspi.Socket.Embedded` on the object from the adapter's own
     connection, as an AT-SPI socket asks the plug it embeds: the object
     takes the node for its parent, so a reader following focus into it
     finds the app's window above it.
   - `accesskit_atspi_common/src/adapter.rs` and `node.rs`: the node itself
     is never focused for AT-SPI (no `Focused` state or event): the
     embedded tree says what is focused, and a reader hearing the node
     focused after the page's field would leave the page.

7. A slider's value text (`aria-valuetext`): AT-SPI 2.46's `Value.Text`
   property (`accesskit_unix/src/atspi/interfaces/value.rs`), from the
   node's text value (`accesskit_atspi_common/src/node.rs`, `value_text`).
   Orca reads it before the number: an effort slider is "High", not "3".
   zgx calls nothing it adds (it sets AccessKit's `value`), so a zgx crate
   built from crates.io, on upstream accesskit_unix, leaves only the text
   out.

8. A window already focused when its tree is first asked for
   (`accesskit_atspi_common/src/adapter.rs`,
   `with_wrapped_action_handler`) sends `window:activate` before its
   focused node's `focused`, as a focus moving into it does. A window
   manager focuses a window as it maps, before a reader asks for the
   tree, so AccessKit never said the window was active. libatspi's X11
   device (Orca's) moves its key grabs onto the focused X window only
   on `window:activate` and `window:deactivate`, so Orca's commands
   (keypad Enter's "where am I") reached the app as typing: a newline
   in a text area. GTK says it on each activation.

9. AT-SPI's older text calls, `GetTextAtOffset`, `GetTextBeforeOffset`
   and `GetTextAfterOffset` (`accesskit_unix/src/atspi/interfaces/text.rs`),
   and sentences in `GetStringAtOffset`, answered as GTK 3 answers them
   (`accesskit_atspi_common/src/boundaries.rs`, a port of `gtkpango.c`
   over Unicode's word and sentence boundaries). Orca still makes these
   calls for words and sentences; AccessKit had none of them, and refused
   sentences. Its tests hold GTK's own answers for an entry and a text
   view, recorded by `scripts/atspi_text_survey.py`.

10. AT-SPI's `EditableText` (`accesskit_unix/src/atspi/interfaces/editable_text.rs`)
   on an editor that can be edited, as GTK's editable entries and text
   views have it (`accesskit_atspi_common/src/node.rs`, `edit_text`).
   AccessKit has no such interface. Each call becomes the app's actions on
   the node: the text set as its value (`SetValue`), an insertion or a
   deletion as the range selected (`SetTextSelection`) then replaced
   (`ReplaceSelectedText`), and copy, cut and paste as the range selected
   then a custom action AccessKit has no name for (`COPY_TEXT`, `CUT_TEXT`,
   `PASTE_TEXT`, which zgx-desktop takes as its clipboard's commands on
   that editor). A copy puts the selection back.

11. A drop-down's choice (`accesskit_atspi_common/src/node.rs`,
   `attributes`): a combo box with a value that opens as a button does (a
   drop-down, not an editable one) has it as its `valuetext` object attribute, as GTK 4's
   drop-down does. Orca reads a combo box's value from `valuetext` first,
   then its selected child, then its name. AccessKit's combo box has none
   of these, so Orca said its name and role but never the choice.

12. A text's size in points (`accesskit_atspi_common/src/text_attributes.rs`,
   `size`), as ATK's `size` attribute is: AccessKit's font size is in
   pixels, which went out unchanged, so a 14 px text said "14" where GTK
   says "10.5".

13. A heading's or a tree item's level (`accesskit_atspi_common/src/node.rs`,
   `attributes`) as its `level` object attribute, as Chrome and WebKit tell
   it, which Orca reads for "heading level 2". AccessKit had it on the node
   but never told AT-SPI.

14. States and relations as GTK's and Chromium's are
   (`accesskit_atspi_common`): the old node's focus lost before the new
   one's gained (`adapter.rs`, `focus_moved`), where AccessKit said the
   new first; a window active but neither focusable nor focused
   (`node.rs`, `state`), where AccessKit's focus rests on it while nothing
   in it has focus; and a radio button a member of the radio buttons
   beside it (`relation_set`, `member-of`).

zgx-desktop's `atspi_tests` (`src/accessibility.rs`, Linux) read a zgx
data grid and tree, and an invalid field, through the patched adapter.
Run the vendored tests with
`cargo test --manifest-path vendor/accesskit_atspi_common/Cargo.toml --target-dir target`.

Drop the patch when an upstream release does the same.
