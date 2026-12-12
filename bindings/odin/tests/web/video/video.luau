-- Compositions in a page: one previewed (hello.odin's player), a bar as
-- wide as the frame, and the frame said; one exported to a WebM, red on
-- the left and blue on the right, with the beep.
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
	video.composition {
		id = "Tone",
		w = 64,
		h = 48,
		fps = 30,
		duration = 15,
		render = function()
			return ui.row {
				w_full = true,
				h_full = true,
				ui.div { w = 32, h_full = true, bg = "#dc1e1e" },
				ui.div { w = 32, h_full = true, bg = "#1e1edc" },
				video.audio { src = "beep.wav" },
			}
		end,
	},
}
