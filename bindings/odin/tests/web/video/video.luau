-- A composition previewed in a page (hello.odin's player): a bar as wide
-- as the frame, and the frame said.
local video = require("@video")
return video.compositions {
	video.composition {
		id = "Pulse",
		w = 80,
		h = 40,
		fps = 30,
		duration = 60,
		render = function()
			local f = video.frame()
			return ui.div {
				w_full = true,
				h_full = true,
				bg = "#000000",
				ui.div {
					h = 20,
					w = function()
						return f:get()
					end,
					bg = "#00ff00",
				},
				ui.text {
					color = "#ffffff",
					function()
						return string.format("pulse %d", f:get())
					end,
				},
			}
		end,
	},
}
