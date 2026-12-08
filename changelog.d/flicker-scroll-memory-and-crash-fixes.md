---
section: fixed
---
- **Reduced flicker, smoother refresh-rate pacing, bounded memory, and crash fixes across core, GPU, desktop, components, and scripts** (zgx, zgx-text, zgx-gpu, zgx-desktop, zgx-components, zgx-script, zgx-run):
  - Fixed scroll-blit corruption under active `DamageGrid` (`shift_in_clip`), cleared `POPUPS_BIT` when the last popup closes, and fixed scrollbar `0/0` NaN spin and hot-path re-binding.
  - Aligned scroll/paging/reveal/selection timers and half-refresh wake slack to the window's refresh interval, re-zeroed trackpad scroll resampler drift, cleared coasting finger state on focus loss/suspend, and released the macOS display-link registry lock before delivering ticks.
  - Fixed macOS `layer_present` resize stalls and 1-frame unpresented flashes, added Vulkan `vkCmdPipelineBarrier` synchronization around `copy_lacking` swapchain blits, selected `PresentMode::Fifo` on Linux, kept showing prior textures while larger image decodes are pending, and fixed Windows DComp clock spin fallback.
  - Prevented duplicate-ID panics in `tree`, inverted-bound/NaN panics in `stepper`, meridiem Backspace clearing in `date`, `ui.object()` metatable loss across state roundtrips, `ui.async` synchronous completion races, `ui.popover`/`ui.menu` function `open` props, and stale `WindowHandle`/popup/shader/cache retention.
