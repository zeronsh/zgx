-- A focused text editor for scripts/macos_typing_probe.swift: light text
-- (#e6e6e6) on a dark ground, its caret in the ground's colour, so what the
-- typing changes on screen is the glyphs alone.
-- Launched with a count (`zgx-run … field 1200`), it starts with that many
-- characters of words, as TypingRef does, its caret in the middle.
local WORDS = {
	"the",
	"window",
	"server",
	"shows",
	"a",
	"frame",
	"each",
	"refresh",
	"and",
	"text",
	"wraps",
	"at",
	"its",
	"width",
	"while",
	"keys",
	"come",
	"in",
	"from",
	"one",
	"process",
	"alone",
	"so",
	"nothing",
	"else",
	"moves",
	"on",
	"screen",
}
local function prefill(count: number): string
	local out, length, i = {}, 0, 0
	while length < count do
		local word = WORDS[(i * 7) % #WORDS + 1]
		table.insert(out, word)
		length += #word + 1
		i += 1
	end
	return table.concat(out, " ")
end
local count = tonumber(ui.args[1] or "")
local text = ui.state("text", if count then prefill(count) else "")
return ui.column {
	id = "typing",
	w_full = true,
	h_full = true,
	bg = "#1e1e1e",
	px = 20,
	py = 20,
	ui.textarea {
		label = "Typing",
		value = text,
		w = 860,
		h = 300,
		wrap = true,
		bg = "#1e1e1e",
		color = "#e6e6e6",
		caret_color = "#1e1e1e",
		text_size = 14,
		on_mount = function(el)
			el:focus()
			if count then
				el:set_selection(math.floor(#text:get() / 2))
			end
		end,
	},
}
