-- A focused text editor for scripts/macos_typing_probe.swift: light text
-- (#e6e6e6) on a dark ground, its caret in the ground's colour, so what the
-- typing changes on screen is the glyphs alone.
local text = ui.state("text", "")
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
		end,
	},
}
