-- The stripes rows (../stripes) in a column moved by a transform animation:
-- set `go` (`zgx inspect set go 1`) and its `y` runs from 0 to -9,600 points
-- in 10 s, linearly, 8 points a refresh at 120 Hz. Nothing lays out again.
local WORDS = { "the", "frame", "layout", "scroll", "reply", "measured", "row", "builds", "ahead", "of", "view", "and" }
local function bits(i: number): Node
	local cells: { Node } = {}
	for b = 11, 0, -1 do
		local on = bit32.band(bit32.rshift(i, b), 1) == 1
		table.insert(cells, ui.column { w = 8, h = 40, bg = if on then "#ffffff" else "#000000" })
	end
	return ui.row { table.unpack(cells) }
end
local rows: { Node } = {}
for i = 1, 260 do
	local text = table.create(14)
	for w = 1, 14 do
		text[w] = WORDS[(i * 7 + w * 13) % #WORDS + 1]
	end
	table.insert(
		rows,
		ui.row {
			w_full = true,
			h = 40,
			gap = 12,
			bits(i),
			ui.text { `{i}: ` .. table.concat(text, " "), text_size = 14, color = "#e6e6e6" },
		}
	)
end
local go = ui.state("go", 0)
ui.effect(function()
	if go:get() > 0 then
		anime.animate("#rows", { y = -9600, duration = 10000, ease = "linear" })
	end
end)
return ui.column {
	id = "stripes",
	w_full = true,
	h_full = true,
	bg = "#3a3a3a",
	overflow = "hidden",
	ui.column { id = "rows", w_full = true, table.unpack(rows) },
}
