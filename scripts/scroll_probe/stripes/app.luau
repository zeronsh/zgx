-- 4,096 rows 40 pt tall, each with its index as 12 cells of 8 pt, black for
-- 0 and white for 1, most significant first: a capture of the window reads
-- where the list stands at any height (pixel check for torn or stale frames).
local WORDS = { "the", "frame", "layout", "scroll", "reply", "measured", "row", "builds", "ahead", "of", "view", "and" }
local function bits(i: number): Node
	local cells: { Node } = {}
	for b = 11, 0, -1 do
		local on = bit32.band(bit32.rshift(i, b), 1) == 1
		table.insert(cells, ui.column { w = 8, h = 40, bg = if on then "#ffffff" else "#000000" })
	end
	return ui.row { table.unpack(cells) }
end
return ui.list {
	id = "stripes",
	w_full = true,
	h_full = true,
	bg = "#3a3a3a",
	count = 4096,
	height = 40,
	row = function(i: number)
		local text = table.create(14)
		for w = 1, 14 do
			text[w] = WORDS[(i * 7 + w * 13) % #WORDS + 1]
		end
		return ui.row {
			w_full = true,
			h = 40,
			gap = 12,
			bits(i),
			ui.text { `{i}: ` .. table.concat(text, " "), text_size = 14, color = "#e6e6e6" },
		}
	end,
}
