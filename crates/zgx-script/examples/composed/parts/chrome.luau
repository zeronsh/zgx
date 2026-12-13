-- How the other parts look and behave, by their ids: the main region in a
-- card, the title's text and size, and the counter counting twice while
-- "double" is on (a switch this script adds to the toolbar).
local double = ui.shared("double", false)

ui.contribute {
	target = "#main",
	wrap = function(el)
		return ui.column { id = "card", m = 16, rounded = 8, border = 1, ui.text { id = "card-title", "Card" }, el }
	end,
}
ui.contribute {
	target = "#toolbar",
	append = ui.button {
		id = "double",
		function()
			return if double:get() then "Double: on" else "Double: off"
		end,
		on_click = ui.toggle(double),
	},
}
ui.filter {
	target = "#more",
	on_click = function(original)
		original()
		if double:get() then
			original()
		end
		return nil
	end,
}
ui.filter {
	target = "#title",
	text = function(text)
		return text .. " app"
	end,
	style = { text_size = "$font.size.lg" },
}
