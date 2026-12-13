-- An app of three empty regions, each named: all it shows comes from its
-- owners (`parts/`, each a script of its own, and the host's Rust owner),
-- which add to the regions and to each other's parts, wrap and filter
-- them. Nothing here names a part, and the parts name only the regions and
-- the ids they agree on.
return ui.column {
	id = "app",
	w_full = true,
	h_full = true,
	ui.row { id = "toolbar", px = 16, py = 12, gap = 8, items = "center", bg = "$surface.raised" },
	ui.column { id = "main", p = 16, gap = 8, grow = 1 },
	ui.row { id = "status", px = 16, py = 6, gap = 12 },
}
