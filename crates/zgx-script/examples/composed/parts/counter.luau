-- The app's title, and a counter in the main region.
local count = ui.shared("count", 0)

ui.contribute { target = "#toolbar", prepend = ui.text { id = "title", "Composed", bold = true } }
ui.contribute {
	target = "#main",
	append = ui.button {
		id = "more",
		"More",
		on_click = function()
			count:update(function(n)
				return n + 1
			end)
		end,
	},
}
ui.contribute { target = "#main", append = ui.text { id = "count", "Clicked {count} times" } }
