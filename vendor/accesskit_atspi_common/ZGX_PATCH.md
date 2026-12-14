# zgx patch to accesskit_atspi_common 0.19.1

Vendored from crates.io with `accesskit_unix` 0.22.1 and patched with it:
AT-SPI's `Table` and `TableCell` interfaces, and the `expandable`,
`expanded` and `collapsed` states. See `vendor/accesskit_unix/ZGX_PATCH.md`.

A node whose author ID embeds another process's tree (`EMBED`, a web page's
root) says it is focused when focus moves to it, and names the embedded
tree's toolkit (`embedded_toolkit`) as its `toolkit` attribute.

A text field's one action (`Action::Click`, Return in it) is named
"activate", as a GtkEntry's is, not "click".

A node controlled by another (`controls` the other way, the consumer's
`Node::controlled_by`) has the `ControlledBy` relation, as GTK gives a
notebook's page beside its tab's `ControllerFor`.

A scroll view (`Role::ScrollView`) is a scroll pane, as GTK3's and GTK4's
GtkScrolledWindow is, not a panel (Chromium's choice for a scrolling
`div`, which has no scroll view role).

A grid's selection (`Selection`, and `selection-changed` as one of its rows
is chosen) is its rows chosen, as a GtkColumnView's is: upstream counted its
item-like children alone, which a grid's rows are not, so Orca heard none.

An item's `setsize` is its own size of set, else its container's (upstream
read the container's alone): each of a tree's items counts its own
siblings, as GTK's tree rows do, where before a tree's items had none and
a branch's leaves took their parent's count.
