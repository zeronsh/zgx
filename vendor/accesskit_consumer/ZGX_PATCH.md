# zgx patch to accesskit_consumer 0.38.0

Vendored from crates.io `accesskit_consumer` 0.38.0 (MIT OR Apache-2.0)
and applied through `[patch.crates-io]` in the workspace `Cargo.toml`.
Changes are marked "zgx patch" in the source.

## Why

A form field's error (`aria-invalid`, `aria-errormessage`): AccessKit's
`Node` carries `invalid`, `error_message` and `described_by`, but the
consumer gives the adapters no way to reach the nodes those relations
name (`NodeId::with_same_tree` is the crate's own), so no adapter told
the platform a field was invalid or what said why.

## What

1. `Node::is_invalid`, `Node::error_message` and `Node::described_by`
   (`src/node.rs`): the targets as nodes, any not in the tree left out.
2. `links = "zgx_accesskit_consumer"` and a build script printing
   `cargo:patched=1`: zgx-desktop reads it (`DEP_ZGX_ACCESSKIT_CONSUMER_PATCHED`,
   its `zgx_accesskit_patched` cfg) to give the error message as a relation
   only where the adapters read it, and to say it in the description
   otherwise (crates.io's adapters read neither).

3. `State::shed` (`src/tree.rs`): after an update, a node table far larger than
   its nodes gives back its room. A hash table only grows by itself, so one
   long page kept its peak for as long as the window lived.

4. `Node::supports_text_ranges` (`src/text.rs`): a `Role::Heading` holding
   text runs reads as text, as a browser's heading does: AT-SPI's Text,
   macOS's text attributes (VoiceOver reads it a character or word at a
   time), UIA's TextPattern. It was a label's alone, so a heading's text
   was its name only.

5. `Node::controlled_by` (`src/node.rs`): the nodes whose `controls` name
   this one, for AT-SPI's `ControlledBy` (a notebook's page controlled by
   its tab). The tree keeps no reverse index, so it walks the nodes; it is
   asked for only when a relation set is.

6. `Node::is_container_with_selectable_children` (`src/node.rs`): a
   `Role::List` is one, as a GtkListView is to AT-SPI (its `Selection`
   interface, the rows chosen, and `selection-changed` as they change), a
   UIA list's Selection pattern and an `AXList`'s selected children. A
   list of rows a person moves through and chooses (zgx's virtual list
   with keyboard navigation) said nothing of what was chosen; a list
   with no row selectable has an empty selection.

The adapters' use of them is in vendor/accesskit_macos, accesskit_windows
and accesskit_atspi_common's ZGX_PATCH.md. Drop the patch when an
upstream release does the same.
