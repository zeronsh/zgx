# Validation record

Development checks run on Linux x86_64. They establish behavior of the tested builds; they do not establish macOS runtime correctness, hardware GPU performance, production readiness, or minimum possible resource usage.

## Automated checks

The current integrated workspace run passes **600 tests**, with three tests ignored by the ordinary suite: opt-in independent-device GPU stress, native clipboard shutdown, and native host suspension/recreation (the two native tests run separately on X11). Coverage includes reactive collections, retained component ownership, constrained and absolute layout, fluent styles, editors and controls, ordinary/virtual scrolling, owned modal/popover/menu portals, reentrant focus and disposal, lexical providers/slots, tasks, native accessibility-tree consumers, software differential rendering, surface recovery and GPU pixel/resource tests. All **31 documentation examples**, formatting and strict workspace Clippy pass. The workspace also cross-checks for macOS ARM64; that is not native runtime validation. Rerun the complete commands after integration:

```sh
cargo test --workspace --all-targets --locked
cargo test --workspace --doc --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo fmt --all -- --check
```

GPU tests use an actual Vulkan adapter here, implemented by Mesa llvmpipe on the CPU. They check premultiplied color, damage, DPI, shaped text, rounded geometry, images, blur, bounded caches, isolated group opacity, nested invalidation, fractional movement, texture reuse and teardown. They fail if an adapter is unavailable. The 1,000-frame streaming stress test checks bounded caches and reused vertex storage.

The software differential tests compare incremental output against a cleared full redraw across 1,550 deterministic mutation frames, including fractional bounds, alpha, nested clipping, text, layout, moves, node reuse and filter toggles/removal. These caught a fractional damage boundary bug. Unit tests also guard the separate layout preparation path used by input, which must preserve damage for the next renderer frame.

Surface acquisition uses the same bounded recovery policy exercised by injected Lost, Outdated, Timeout, Occluded, recreation-error and validation-error tests. Desktop presentation retains skipped frames, retries timeouts after 16/32/64 ms without rerendering, then sleeps until new damage or exposure. Occlusion waits for visibility. Focus lifecycle tests cover repeated deactivation, removed/disabled targets, consumed restoration state and canceled pointer presses. These deterministic tests do not substitute for native OS suspension or real driver surface-loss testing.

## Soak and failure checks

`crates/zgx-script/tests/soak.rs` uses an app for a while, headless: each cycle mounts a large tree (rows with tooltips and context menus), opens a menu, a popover and a modal, streams markdown, switches theme and direction, draws on the GPU where there is one, and every few cycles hot-reloads its script, then closes everything. After a warm-up, scene nodes, effects and semantic nodes must be what they were a reload period earlier, and the Luau heap, the GPU's caches and allocations, file descriptors, Mach ports and the physical footprint must stay within what the warm-up reached. CI runs 12 cycles (two seconds) on Linux and macOS. A long run:

```sh
ZGX_SOAK_CYCLES=600 cargo test --release -p zgx-script --test soak -- --nocapture
```

Measured on macOS (M-series, Metal), 600 cycles: everything zgx holds is flat from the first cycles; the footprint grows 8 MB over the first 300 cycles (the allocator and the driver warming up) and then not at all.

`examples/desktop_soak.rs` does the same with real windows: each cycle opens three (a large tree each, a menu and a popover open, which macOS shows in popup windows, a tooltip, a prompt sheet), closes them, and prints the process's footprint, descriptors, ports and threads; `scripts/desktop_soak.py` judges that they level off:

```sh
cargo build --release -p zgx-desktop --example desktop_soak
python3 scripts/desktop_soak.py target/release/examples/desktop_soak --cycles 300
```

It opens windows for the whole run (a cycle a second); leave the machine to it. `desktop_soak 400 --pause 100` pauses with its windows closed every 100 cycles, a still moment to compare the heap (`heap -s`, or with `MallocStackLogging=1` and a binary signed with `get-task-allow`, `malloc_history -allBySize`). That found two leaks per closed window, both fixed: its popup host stayed registered with the popup windows' watcher when it closed with a menu open, and its Metal layer, freed after the view it observes, left AppKit's records of the observation behind. Measured after the fixes on macOS, 600 cycles: descriptors, ports and threads flat, the footprint's quarter means 290.5, 303.7, 303.9 and 305.6 MB (warm-up, then within 2 MB); the live heap, paused, 17.4 MB at cycles 100, 200 and 300 within 0.3 MB, what grows being libdispatch's own cached blocks.

`examples/rest_memory.rs` says what a window holds at rest after a list scrolled, by footprint category and the engine's memory report (macOS). Build a footprint measurement with `--features mimalloc`, the allocator apps have: the system allocator keeps about 28 MiB more of what's been freed, which no trim gets back. A window another covers gives nothing back until it next draws, so `scripts/rest_memory.py` says when a run wasn't presenting.

```sh
cargo build --release -p zgx-desktop --example rest_memory --features mimalloc
python3 scripts/rest_memory.py target/release/examples/rest_memory
```

`examples/viewport.rs` draws a lit cube with wgpu in a GPU view (`docs/gpu-views.md`), for `scripts/viewport_smoke.py` (a Linux native smoke): one frame as it shows, one a refresh over 30 refreshes of spinning, none once it stops. `crates/zgx-gpu/tests/gpu_views.rs` checks frames' sizes, compositing (rounded clips, opacity, perspective) and that nothing else draws one; `crates/zgx/tests/gpu_views.rs` the frames and damage the core makes.

`examples/failures.rs` fails twice while it animates, for `scripts/failures_smoke.py` (a Linux native smoke): a task panics, which the host contains and shows in a banner, then its GPU device is lost (`WindowHandle::debug_lose_gpu`), and it makes a new renderer and draws on. `crates/zgx-gpu/tests/device_loss.rs` checks the renderer's side; `crates/zgx-script/tests/failures.rs` a script's runtime error, a missing image and a missing font.

### A window at rest on macOS

A window left alone after a scroll sets no timer, runs no display link and wakes no thread of its own. Measured on an M5 Max, release build, with a plain scroll app: real system scroll events were posted (a flick and its coast), then the window was left for 60 s. The process's own counters (`proc_pid_rusage`) and a 20 s `sample` were read over that time. Two runs of each:

- Scrolled, then 60 s at rest: 24.7–25.2 ms CPU and 20 interrupt wakeups, the same as a window never scrolled (23.0–25.4 ms, 19–20). A scroll leaves nothing running.
- A bare AppKit window, active and key: 33.9–35.0 ms CPU and 6–7 wakeups over the same 60 s.
- What wakes it: once the startup trim has run, 1.35 s after launch, every wait is untimed (`ControlFlow::Wait`). Every thread is parked. The main thread works 10 ms in 20 s, answering system messages on its run loop, mostly an accessibility client reading the focused element, and updates once after each.

zgx's extra wakeups over a bare window are those messages; the run loop has no timer of zgx's in it. A richer accessibility tree may draw more queries from a client, and their number depends on the clients running.

### Typing on macOS, against AppKit

`scripts/macos_typing_probe.py` types into a zgx text field (`ui.input`) and editor (`ui.textarea`), and into AppKit's `NSTextField` and `NSTextView`, each alone in a window (`scripts/typing_probe`). zgx runs as an app does, without devtools. The probe posts the keys to the app's process alone (`CGEventPostToPid`), captures its window at the display's rate (ScreenCaptureKit) and counts the glyphs each frame shows. A key's latency is from its post to the first frame showing its glyph. `late` sums the refreshes each key took past the median, and `merged` counts keys first shown in the same frame as the key before though typed a refresh or more after it. CPU and instructions are the process's own (`proc_pid_rusage`), over the typing.

The tapes:
- `burst`: 200 keys at about 20 a second. Each gap is 50 ms plus up to a refresh more, the same in every run. At 50 ms exactly, every key landed at one phase of a 120 Hz refresh, and a run measured that phase alone: runs of one build differed by 3 ms.
- `repeat`: a key held 5 s, repeating every 30 ms after 225 ms (System Settings' fastest).
- The editor's tapes type a Return every 40 keys.
- Variants: `-words` adds a space before every 6th key, and `-long` types 1,200 keys or holds the key 30 s (as in `field-burst-words`, `editor-burst-long`).

```sh
python3 scripts/macos_typing_probe.py target/release --rounds 5
```

It refuses to run unless the input has been idle 20 minutes, since it brings its window to the front. Its own keys reset the system's idle time, and each run passes its last key's time on to the next (`ZGX_PROBE_OWN_INPUT_UNTIL`).

Measured on an M5 Max at 120 Hz, medians of 5 alternated rounds (December 2026, zgx at d62f69c5d). Every key showed and almost none merged.

| | tape | latency p50 / p99 (ms) | late | app CPU | instructions per key |
| --- | --- | --- | --- | --- | --- |
| AppKit | field burst | 10.9 / 21.9 | 12 | 6.4% | 10.0 M |
| AppKit | field repeat | 9.5 / 21.4 | 9 | 9.2% | 9.1 M |
| AppKit | editor burst | 9.3 / 22.0 | 5 | 4.6% | 8.0 M |
| AppKit | editor repeat | 9.5 / 22.8 | 6 | 7.6% | 7.4 M |
| zgx | field burst | 8.5 / 16.4 | 4 | 1.6% | 2.4 M |
| zgx | field repeat | 9.8 / 20.7 | 6 | 2.7% | 1.6 M |
| zgx | editor burst | 8.5 / 18.8 | 9 | 2.1% | 2.2 M |
| zgx | editor repeat | 9.5 / 20.9 | 11 | 3.0% | 1.5 M |

Most of a key's time on the main thread is AppKit's and Core Animation's: event dispatch, the paste telemetry AppKit records for every key event, and the transaction that hands the frame over. zgx's own code is 20–30% of it, and no one piece of it reaches 2% except the text work. One key draws one frame. It renders 0.7 ms after the key, then waits for the refresh grid's point (`Latch`). Handing it over at once instead gained nothing measurable once key phases varied.

A field shapes and measures its whole line on every key, so its cost per key grows with the line: 2.4 M instructions per key over 200 keys and 3.1 M over 1,200 with no spaces, where the word being typed is shaped afresh each time. With spaces it is 2.5 M per keystroke over 1,200, since cosmic-text keeps each finished word shaped. An editor shapes only the line edited: 2.0 M over 1,200 keys in lines of 40.

### NVIDIA on Windows: devices made and released concurrently

On an RTX 4090 with NVIDIA's driver 32.0.16.1742 (Windows 11), Direct3D 12 devices made and released on many threads at once can hang the process or crash it. This is the driver's, not zgx's:
- **The crash.** The pixels tests, four processes at a time, crashed once in eight runs: an access violation reading freed memory on one of the driver's own threads (`nvwgf2umx!OpenAdapter10+0xfe306`). No zgx, wgpu or Direct3D frame is on that stack.
- **The hang.** `independent_device_lifecycle_stress` (opt-in, 24 threads) sometimes hangs. Every blocked thread is in the driver, on its own locks, or in the kernel releasing an allocation (`NtGdiDdDDIDestroyAllocation2`); no zgx or wgpu lock is held.
- **Without zgx or wgpu.** `crates/zgx-gpu/examples/d3d12_device_churn.rs` uses Direct3D 12 alone: 24 threads each make a device, a queue, a target and a readback buffer, draw, wait and release, ten times. It hangs within a few runs, with the same stacks, and one driver thread waits in the routine the crash was in.

A process's windows share one context, but every `GpuRenderer::new` made one of its own, with a device of its own: zgx-video renders a video's chunks on threads, a stage each, and its render tests ran twenty at once beside their ffmpeg encoders. On WING-PC that hung half the runs of `zgx-video --test render` (11 of 22), every test blocked in the driver or the kernel making, using or releasing a device. So on Direct3D 12 every context in a process now draws with one device: a GPU's while a context holds it (held weakly, so it goes with the last context and nothing of it stays at rest), WARP's for the process. Vulkan and Metal, untested so, keep a device per context. With it, 0 of 22 runs hung, alternated with the device-per-context build in one binary.

`scripts/windows_device_churn_probe.py` runs both again on a Direct3D 12 GPU (it refuses WARP, which never hung): `independent_device_lifecycle_stress` (24 threads, each making, drawing with and dropping renderers) and zgx-video's render tests, each run in a Job Object of its own and timed out at 180 s, a hang counted:

```powershell
cargo test -p zgx-gpu --test pixels --locked --no-run
cargo test -p zgx-video --test render --locked --no-run   # with ffmpeg on PATH
python scripts/windows_device_churn_probe.py --runs 20
```

On Direct3D 12 the stress no longer churns devices; on Direct3D 12 alone (no zgx or wgpu) it still does. To check a newer driver:

```powershell
cargo run --release -p zgx-gpu --example d3d12_device_churn
```

It prints the GPU and driver, then each run's time; a run that hangs is reported and the process exits with 2.

## Windows audio (WASAPI)

`crates/zgx-audio/examples/device_probe.rs` runs on Windows as on macOS, at zero gain, through cpal's WASAPI in shared mode ("wakeups" are the context switches of the process's threads). On Windows 11 25H2, default output 48 kHz stereo with a 10 ms period, release build (2026-11-10):
- **Nothing opened before a sound.** Without audio, and with an engine made and a sound loaded, the process has 4 threads and 1 wakeup in 10 s.
- **The stream stops after its hold.** After one click, closed (`Stopping::Close`): 2 to 5 wakeups in 30 s. Eight threads outlive it, though (13 while it runs, 12 after): the engine's own and seven of the system's audio stack, which load as soon as the default output's format is asked. Paused instead (`Stopping::Pause`), all 13 stay and wake about 4 times a second. A cold start took 16 to 60 ms closed, 19 ms paused.
- **Load.** 64 looping voices, half resampled from 44.1 kHz, for 10 s: no underrun; a block's mix took 287 µs at the median, 858 µs at p99 and 1,337 µs at most, of blocks lasting 5,333 µs.
- **`latency` fails.** A cold start's first block reaches the mixer stamped 0 (cpal stamps WASAPI's pre-fill from a clock not yet running), so a play that starts the stream has no time and the mode gives up after 5 s.

Heard, through a loopback capture of the default output (WASAPI, shared mode) while the engine played at a master gain of 0.1 (-20 dBFS for a full-scale sound), about 15 s in all: 1 kHz clicks of 10 ms on the `ui` bus, three from a closed stream and ten into a running one; a 997 Hz sine looped for 5.6 s on the `music` bus, the bus muted for 0.4 s and unmuted, then the voice stopped; and the same click as a WAV through `PlaySound`. Nothing else was playing (the capture was silent before the first click); the capture was analysed in memory and discarded.
- **Play to heard.** From the call to the first captured frame: 47 to 68 ms from a closed stream (median 60), 61 to 69 ms into a running one (median 66), where the engine's own estimate (`Stats::play_heard`) was within 0.7 ms of the capture. `PlaySound` took 49 to 85 ms (median 58). Most of it is the shared-mode buffer: a block is heard 42 to 60 ms after the device asks for it.
- **What is mixed is heard.** Over 5 s the sine measured -23.01 dBFS (a -20 dBFS sine's RMS), 997.2 Hz by zero crossings, left and right equal, and no sample out of step with a sine's recurrence past 0.002 (none dropped or repeated), the loop's five seams included.
- **No clicks.** Muting, unmuting and stopping (5 ms fades) moved no frame further from the last than the sine itself does; muted and stopped are silent.

```powershell
cargo run --release -p zgx-audio --features device --example device_probe -- after 10 close
```

## A mouse wheel on Windows, against WinUI

`scripts/windows_scroll_feel.py` turns the wheel by SendInput (120 a notch) over zgx's `scroll_feel` list, WinUI 3's ScrollViewer over the same rows (`scripts/scroll_probe/winui_ref`, Windows App SDK 1.6) and a Win32 ListBox, five notches 600 ms apart and then ten 40 ms apart, and reads where each list is every frame it moves. On GitHub's `windows-latest` runner (`--sweep`: windows 500 and 800 tall, 1, 3 and 6 lines a notch by SPI_SETWHEELSCROLLLINES), WinUI's notch scrolls 5% of its view a line, rounded to a whole pixel (23, 69 and 138 px in a 461-pixel view; 37, 112 and 225 in a 749-pixel one), eased out as 1 - (1 - t)² over about 250 ms, and ten fast notches move ten steps exactly: no acceleration. The ListBox jumps 3 rows (120 px) at once.

zgx's notch on Windows now does WinUI's: the lines a notch (SPI_GETWHEELSCROLLLINES) times a twentieth of the height of the scroll view under the pointer, in whole device pixels, eased out quadratically over 250 ms, a notch that comes during the ease starting it again over everything left (`a_notch_eases_out_as_winuis_does`). A precision touchpad's fractions of a line keep Chromium's 100/3 px a line. Medians of 3 rounds on the runner at 3 lines (step, ten notches, settled, frames a notch): zgx 75 px (5% × 3 of its 500-pixel view), 750, 242 ms, 11; WinUI 69 (of its 461), 691, 232 ms, 10. Before, zgx stepped 100 px a notch, eased exponentially, settled in about 180 ms. CI's Windows job runs `--check`, zgx alone, which fails unless a notch steps 75 ± 1 px, ten 750 ± 2, each settles in 200–300 ms over 8 frames or more and never steps back.

```powershell
cargo build --release -p zgx-desktop --example scroll_feel
msbuild scripts\scroll_probe\winui_ref\WinUIRef.csproj -restore -p:Configuration=Release -p:Platform=x64
python scripts/windows_scroll_feel.py --zgx target/release/examples/scroll_feel.exe --winui <WinUIRef.exe>
```

## Linux native checks

Native examples run under Xvfb with Openbox, using llvmpipe Vulkan:

- The new declarative `components` example passes actual native +, =, and done clicks, yielding count `3`, title `stable` and done `999`; [screenshot](images/components.png). No application-side scene parent IDs are needed.
- The widget gallery passes pointer activation, Unicode model rendering, typed text, Ctrl+A selection, clipboard copy/paste between fields, Tab focus, native resizing and timed close. `scripts/desktop_smoke.py` verifies final model/semantic values rather than only checking that a window opened.
- The multi-window smoke verifies independent child/grandchild lifetime, a rejected first close request, an accepted second request, exactly-once close cleanup, and cancellation of a pending window before its builder executes.
- The workbench passes virtual-row selection, note editing/autosave across selection changes, menu opening/dismissal, modal confirmation and viewport resizing. See [workbench](images/workbench.png) and [dialog](images/workbench-dialog.png). Its draft storage is session-only memory.
- GPUI, QuickGUI and zgx render the same frozen deterministic workload using their actual pinned frameworks. Geometry/content/colors match; native text rasterization/baseline differences remain. See the [comparison protocol](benchmarking.md) and [raw results](results/README.md).

Further native Linux probes, each on a private Xvfb/Openbox desktop or a nested Sway or Weston compositor. `scripts/linux_smokes.py` runs them many at once; an Xvfb that exits before reporting a display (a number taken from a server still closing) is started again by `scripts/xvfb_retry/Xvfb`, and each probe waits up to 30 s for its display. A nested Sway starts once Openbox runs its `--startup` command (`sway_host.openbox_command`), not as it names itself: a window mapped between the two could stay unmapped, Openbox having read the request off its socket during its startup and then sleeping until another event (Sway's host window missing in 30 of 320 loaded starts, none after):

- A touchpad's scroll on Wayland coasts as GTK 4's does (`linux_scroll_feel.py --check`, `scroll-feel`): in a headless Sway, a virtual pointer's two-finger flick of 100 ms at 1,000 and 6,000 px/s, lifted moving (axis stop), coasts zgx's `scroll_feel` list as far as GTK 4.22's twin (`gtk4_scroll_ref.py`) went in the same rig, within a tenth, for at least three quarters as long, and its frames keep to the refresh (no three moves within 2 ms). GTK's model, read from its source: touchpad pixels count 2.5 times (`MAGIC_SCROLL_FACTOR`), the speed at lift is all the scroll of the last 150 ms, and the coast's speed falls as e^(-4t). Medians of 3 rounds against GTK (distance, last move): slow 868 px, 1.89 s against 874 px, 1.78 s; fast 5,210 px, 2.34 s against 5,249 px, 2.20 s. Before, zgx went 372 and 2,298 px and stopped in half the time. Neither overshoots a touchpad's scroll at the top.
- A mouse wheel's notch on a GTK desktop (`XDG_CURRENT_DESKTOP` GNOME, XFCE, MATE, Cinnamon, Budgie, Pantheon, Unity or LXDE) scrolls as GTK 4's does (`linux_scroll_feel.py --check`, `scroll-feel`): pow(page, 2/3) of the scroll view under the pointer, in whole device pixels, at once (`get_wheel_detent_scroll_step`). In the same rig GTK 4.22's twin moved 62 px a notch and 630 in a burst of ten; zgx moves 63 and 630, each notch settled within a frame, the whole gesture a whole number of pixels (945). Before, a browser's 40 px, eased over 130 ms, which other Linux desktops keep (`on_a_gtk_desktop_a_notch_is_its_views_page_to_the_two_thirds`, `a_wheels_page_is_the_scroll_view_under_the_pointer`).
- Frames on Wayland that draw nothing new: a frame the compositor granted that went unused leaves no frame callback pending, and the next is taken on the refresh timer. Before, its redraw came at once and an animation moving under a device pixel a frame spun: the flick's coast above stepped every 12 µs in its last second, until a step too small for the scroll offset stopped it early (`scroll-feel`'s 2 ms check fails without it).
- Wayland clipboard: copy and paste go through the compositor (`set_selection`, `receive`, `send` in the protocol trace) via one data device per seat, which Weston requires (`wayland_input_smoke.py`).
- The primary selection: an editor's double-clicked word and Ctrl+A reach other clients, and another client's selection lands where a middle click puts the caret, on X11 (`xclip`) and as a native Wayland client of Sway (`wl-paste`/`wl-copy --primary`) (`primary_selection_smoke.py`). Selected display text is the primary selection too (`selectable_text_smoke.py`).
- Find in page on X11, with real keys: Ctrl+F opens selectable_text's bar, "line 7777)" finds the one transcript row of 10,000 the list had not mounted, the list scrolls to it and its current mark (the `find.current` orange) shows; Escape closes it, the marks gone; "transcript line" counts all 10,000 matches in slices, and Return steps (`find_in_page_smoke.py`).
- A window's zoom on X11, with real keys: zoom_probe's Ctrl+= twice, Ctrl+- and Ctrl+0 step through 110%, 125%, 110% and 100%, and Control with a wheel notch up and one down steps to 110% and back; the logical viewport shrinks by the zoom while the window keeps its size, and text keeps its size in points (`zoom_smoke.py`).
- Copying display text reaches other clients: selectable_text's document, pressed on and selected whole with Ctrl+A, copied with Ctrl+C, is read back by xclip on X11 and by wl-paste through Sway as `text/html` and UTF-8 plain text, both with all 10,000 lines of its transcript's virtual list in order (the rows it never mounted included) and none of the part marked unselectable: 10,012 lines, 669 KB of HTML (`selection_copy_smoke.py`).
- An input method that goes with a focus queued for the app (ibus-x11 killed while the app is stopped and focus moves to it): the app takes the focus without a round trip to the gone server, keeps answering, and closes on Alt+F4; before, it waited in libX11's `_XimRead` forever (`native_ime_smoke.py --server-gone`).
- An input method that is there but answers nothing (ibus-x11 stopped) as the app closes its focused window: the app exits, its hidden window making no input context round trip and its exit destroying no context one by one; before, it waited in `XUnsetICFocus` or `XDestroyIC` forever (`native_ime_smoke.py --server-stopped`, #564).
- A password field takes no input method, as a browser's doesn't: pinyin typed into one types its letters (`nihao `), with no preedit and nothing composed (`native_ime_smoke.py --password`). On macOS the host also turns on secure keyboard entry while one has the keyboard (unit-tested; not probed: a probe would have to make its window key).
- Rich text through the clipboard, on X11 (`xclip`) and as a Wayland client of Sway (`wl-copy`, `wl-paste`). In clipboard_html, Paste reads HTML another client offered as `text/html` (markup, an entity, a non-ASCII letter) exactly as offered (`Platform::clipboard_html`). Its Copy offers HTML as `text/html` and its text as plain text, both read back exactly. An offer of plain text alone pastes no HTML (`clipboard_html_smoke.py`). On macOS (`public.html`), Windows (CF_HTML's fragment) and X11, CI's `html_and_its_text_round_trip_through_the_system_clipboard` writes HTML and text through the system clipboard and reads both back; it's ignored locally, because it replaces the runner's clipboard.
- Types of an app's own through the clipboard, as Chromium keeps a web page's (its web custom data), on X11 (`xclip`) and as a Wayland client of Sway (`wl-copy`, `wl-paste`). In clipboard_types, Paste reads a `chromium/x-web-custom-data` offer another client packed as Chromium's `WriteCustomDataToPickle` does (a page's copy that set two types: an emoji, a blank line, an empty value), and finds each type and value as the page set them (`Platform::clipboard_types`, `clipboard_typed`). Its Copy (`set_clipboard_typed`) offers the text, the HTML and the blob in one change. The other client reads all three back, and the blob is the bytes Chromium would write and reads back as Chromium reads it. Its Copy image (`set_clipboard_typed_image`) offers a PNG as `image/png` beside the text, the HTML and the blob in one selection, and the other client reads every one back from it, the PNG byte for byte. An offer of plain text alone pastes no types (`clipboard_types_smoke.py`, `clipboard-types`). On macOS (`org.chromium.web-custom-data`), Windows (`Chromium Web Custom MIME Data Format`) and X11, CI's `types_round_trip_through_the_system_clipboard` writes types, text and HTML through the system clipboard, then reads them and the raw blob back. It's ignored locally, because it replaces the runner's clipboard. `an_image_with_its_text_and_types_round_trips_through_the_system_clipboard` writes an image with them the same way (macOS `public.png`, Windows `PNG` and a CF_DIBV5 of it, X11 `image/png`; Linux as `clipboard-typed-image-x11`), then reads back the image's pixels, the PNG's bytes, the text, the HTML and the types. The blob's layout is checked byte for byte against Chromium's writer and its own unit test's cases (`types_encode_as_chromiums_pickle_does`, `chromiums_custom_data_cases_read_as_chromium_reads_them`). No copy captured from a real Chrome is checked in yet.
- A text area's atoms (chips) through the clipboard, on X11 (Xvfb/Openbox, xdotool keys, xclip): in clipboard_atoms, Ctrl+A and Ctrl+C in a text area with a mention puts its text on the clipboard and, in the web custom data beside it, `application/x-zgx-atoms` with the atom's range and name; Ctrl+V into another text area of the same window makes the atom again (the app's own copy), and into one of a second process's window makes it from the clipboard alone (its `AtomCodec`); a plain-text offer from another client makes none (`clipboard_atoms_smoke.py`, `clipboard-atoms`). The type crosses the clipboard as any app type does, so on Wayland, macOS and Windows it is the `clipboard-types` probe's and CI's `types_round_trip_through_the_system_clipboard`; the copy, paste, cut and undo of atoms themselves are unit-tested in zgx (`editor_atom_units`), zgx-script (`atom_clipboard`, a script's names, data and looks) and on the DOM in headless Chrome (`a_paste_of_a_copy_makes_its_atoms_chips_and_a_cut_takes_them`).
- IBus over D-Bus on X11, as GTK's IBus module talks to it (Xvfb/Openbox, ibus-daemon, the probe's own engine `ibus_probe_engine.py`; `x11_ibus_smoke.py`, `x11-ibus`). With native_ime's first field focused:
  - The field's content type goes to IBus before its focus, as GTK's IBus module sends it (`SetContentType`): an email address whose spelling is checked (`--input-modes --content-hints`) is GtkInputPurpose's email (6) with GtkInputHints' spellcheck hint, as a Wayland input method hears it (`ime-content-hints`). Without the editor's spelling passed on, IBus heard no-spellcheck (2).
  - The window's context takes the focus at the click, and tells IBus the caret's place in the root window's pixels (`SetCursorLocation`), inside the field: within a composition its caret, a converted clause's too, none wide, as GTK's IBus module tells it (before, the clause's box, a pixel wide).
  - The engine's background over "abc" draws one thick underline. Left draws thick then thin, the thin after. Return commits "abc".
  - F8 has the engine read "abc" with the caret at 3, delete the character before the caret and commit "Z": the field is "abZ".
  - The engine is then direct, and a burst of 49 keys (letters, Backspace, Ctrl+K) goes through IBus's answers. The field is what they type, and the shortcut fires once, after the text before it.
  - F7 has the engine compose "ka" in commit mode (`UpdatePreeditTextWithMode`, IBus's COMMIT), then a click on the second field: "ka" goes into the first field, which had it, and the second stays empty after 1.5 s, as in GtkEntry and GtkTextView. zgx sets the context's `ClientCommitPreedit`, as GTK4 does, and commits the composition itself (before, it reset the context and took its focus away, and IBus committed "ka" into the field focus went to).
  - With ibus-daemon stopped (SIGSTOP), "xyz" typed stays held for 22 s while the window keeps answering, then is typed by D-Bus's 25 s timeout.
  - The context's thread (`zgx-ibus`) wakes at most once in 3 idle seconds.
  - Before, zgx composed through XIM only, which carries no surrounding text and tells the caret as a spot with no height. Forced through ibus-x11 (`ZGX_IME=xim`), the probe fails at the caret check: IBus is told (226, 316, 0 × 0), the baseline's spot. On main it fails earlier, at the thick underline, because #3132's XIM marks aren't there. The client's mapping from attributes to clauses, its parsing of `IBusText`, the address file it finds and the keys IBus forwards (keysym and state to zgx keys, modifiers and the release bit) are unit-tested (`ibus::tests`).
- IBus/libpinyin's composition, commits and candidates (`native_ime_smoke.py`, `native-ime`, `native-ime-atom`) now run over D-Bus. `native-ime-xim` runs the same checks through ibus-x11 (`ZGX_IME=xim`), the fallback; `ime-server-gone` and `ime-server-stopped` stay on XIM, whose server's failures they are about.
- Fcitx 5 composing over XIM, on the spot, in a zgx window (Xvfb/Openbox, `x11_xim_fcitx_smoke.py`, `x11-xim-fcitx`): with the window focused, a click on native_ime's first field allows the input method there and makes the window's input context anew; it has the focus as the window has, so `fcitx5-remote -s pinyin -o` turns Pinyin on in it and "nihao" composes (underlined, the field still empty) and Space commits 你好. Before, the new context never had the focus until the window lost and regained it: Fcitx took the keys as for no context it knew focused, its input method off, and they typed "nihao".
- An X input method's marks on its composition (XIM feedback), with real keys: Fcitx5 Pinyin over XIM on the spot (`x11_xim_fcitx_smoke.py --styles`, `x11-xim-preedit-styles`), its cursor at the preedit's start, highlights (`XIMReverse`) what is before its cursor and underlines (`XIMUnderline`) the rest. "nihao" typed is drawn with one thick underline (the clause being converted, `ClauseStyle::Target`); Left draws the highlighted part thick and the letter after it thin, beside it, as GTK's XIM context and Chrome mark them; Escape ends the composition, nothing committed. Before, all of it was one thin line. The feedback's mapping to clauses is unit-tested (`xim_feedback_marks_clauses`).
- An input method composing beside a text area's atom, with real keys: IBus/libpinyin over XIM on X11 (`native_ime_smoke.py --atom`, `native-ime-atom`) and Fcitx5 Pinyin over text-input-v3 in Sway (`wayland_ime_smoke.py --atom`, `wayland-ime-atom`). In native_ime's field "see @file.pdf" (the mention an atom over 4..13), 你好 composed right after it gives "see @file.pdf你好", the atom 4..13, the caret at 19; then, the caret moved before it (Home, four Rights: it stops at the atom's start), 你好 composed there gives "see 你好@file.pdf你好", the atom moved whole to 10..19, the caret at 10; exactly two commits, nothing lost. macOS's marked text and Windows' TSF are covered by unit tests of the same editor paths (`a_composition_beside_an_atom_commits_and_leaves_it_whole`, and the text store's `a_composition_beside_an_atom_commits_without_splitting_it`, `a_reconversion_into_an_atom_never_splits_it`), not yet by a native probe.
- A text area's atoms to assistive technology: each atom is one character of its field's AccessKit text run (its bytes, no word start inside it), read as its `name` where it has one (`an_atom_is_one_unit_of_its_text_run`, `a_named_atom_reads_as_its_name`); on the DOM each chip is one `image` node in the textbox named by its name or text, as Chrome's own accessibility tree (`Accessibility.getFullAXTree`, headless Chrome 157) shows it. What VoiceOver and NVDA announce for them is not yet checked.
- Images through the clipboard, on X11 (`xclip`) and as a Wayland client of Sway (`wl-copy`, `wl-paste`): clipboard_image's Paste takes a 30 by 20 PNG another client offered as `image/png`, its half-transparent columns' alpha straight, at its size and pixels (their digest); its Copy offers its 64 by 48 gradient as `image/png`, read back pixel for pixel, its transparent column included (`clipboard_image_smoke.py`).
- `zgx inspect memory` from a real window on X11 (`inspect_memory_smoke.py`, on zgx-run): over its socket the app answers with the lines only its host knows (the process, its allocator, the glyph atlas) beside the script's and the scene's.
- A declared window's own state follows the real window on X11 (`window_state_smoke.py`, on zgx-run under Openbox): a `ui.windows` window's `win.active`, `win.shown` and `win.size`, copied into the app's states, read over the devtools socket as the window is activated, another activated, resized, minimized and restored.
- zgx-run loads an app's native modules from its zgx.json before its scripts (`native_modules_smoke.py`, on X11 under Xvfb): the typed fixture module called as `ui.module("typed")` and by name, read over the devtools socket; a library handed over with `--module` is the one loaded and `--notice` shows in the banner; a module zgx.json names with no library stops zgx-run before a window opens, naming it; one built for another interface is shown, `ui.module` saying why; and under `zgx run`, a module's crate is built into the cache and loaded, taken from the cache unchanged the next time, and as its source changes built again and the app restarted with "module `greet` changed: restarted" in its banner; and `zgx build`'s bundle of that app run by zgx-run (its bytecode and its module's library), a script changed after the build refused as it is read with the reason in the errors devtools lists, and refused before a window opens once its library changes. The same probe moves a standalone build, launches it from another directory, and checks its module result and launch arguments.
- A covered window on X11 (`covered_window_smoke.py`, on zgx-run): covered whole by another window it stops drawing, its state still changing; with `ZGX_RENDER_WHEN_COVERED=1` it goes on.
- A covered window on Windows (`windows_occlusion_smoke.py`, on zgx-run, on a real desktop, not in CI): opaque windows leaving none of it stop it, each confirmed above it; a pixel left, a framed window's corners, and layered, click-through, tool, acrylic, composed, shaped, cloaked and owned windows don't; it draws again however the cover goes, a change no event reports included. Snapped, maximized, minimized and on another virtual desktop too. Not run on more than one monitor: there it keeps drawing unless a window and its covers are whole on one monitor, all monitors of one scale at positive coordinates, by construction and unit tests on made-up layouts (`winit`'s `occlusion_area`).
- A Luau board and a measured list, on X11 and as a Wayland client of Sway (`scripts/luau_views/app.luau` under the luau_probe example, read from screen captures and from what it prints): the canvas's `bg_grid` shows its 2-pixel dots every 20 points and `each`'s shapes where `draw_item` drew them, once each; wheel buttons (X11) or two fingers (Wayland) pan its `view` and the shapes and grid move by the view's offset to the pixel, nothing drawn again; doubling the zoom shows the shapes twice the size at twice their place and the grid's marks 40 pixels apart, still 2 across, nothing drawn again; a press recolouring one shape (`set_key`) draws that item alone. `el:scroll_to_row(2000, { align = "center" })` on a `measured = true` list of 3,000 rows, guessed 30 points, centres row 2000 to the pixel at its measured 108 pixels, its neighbours at theirs. A chip dragged (`on_drag`) onto the board and resting springs it open (`on_drag_spring`) 0.5 s after it came onto it, not before, once however it then moves within, and drops there (`on_drop`) (`luau_views_smoke.py`).
- Pointer lock, on X11 and as a Wayland client of Sway (`scripts/pointer_lock/app.luau` under the luau_probe example, read from what it prints): a press locks the pointer (`el:lock_pointer()`, `on_pointer_lock(true)`); the mouse's motion arrives raw as `on_pointer_move`'s `dx`, `dy` with `locked` (X11's XInput2 raw motion, Wayland's relative pointer); on X11, which confines rather than locks, the pointer stays inside the window however far it moves; other keys still reach the focused element's `on_key`; Escape lets it go, reaches no `on_key`, and is no gesture to lock with (the unlock handler's own `lock_pointer` is refused); the pointer is back where it locked and motion stops; the next key reaches `on_key`. On Wayland (Sway nested on the Xvfb, with its keyboard and pointer) the lock is a `zwp_locked_pointer_v1` that holds, relative motion arrives as `dx`, `dy`, and Escape lets it go the same way, the locked pointer destroyed (`pointer_lock_smoke.py`).
- A terminal zgx draws, on X11 (`terminal_pane` with the `terminal` feature: the login shell on openpty, read from screen captures by the colours it prints): a command the app types into its session (`Terminal::input`) runs; X11 keys typed into the window reach the shell through the hidden editor at its cursor; Ctrl+C interrupts `sleep 30` and the shell takes the next command at once; pictures a program sizes by the cell the terminal reports (TIOCGWINSZ), as chafa does, a kitty graphics picture eight cells by two and a sixel image eight cells wide, each cover those cells on the screen, found by their colours, at a scale factor of 1 and of 2 (`terminal-2x`); a bar `tput cols` wide shrinks with the window, so the grid follows its size; an idle, focused terminal spends no CPU in 2 s (`terminal_smoke.py`). zgx-terminal's own tests run programs on real ptys on all three platforms (openpty, ConPTY): exact cells (wide characters, true colour, SGR), input and echo, Ctrl+C, resizes reaching the program, exit codes, the order of titles, directories, progress and command reports, and, headless, output reaching the rows, typing reaching the program, a session outliving its view and an app's resolver naming what is in front.
- Cursor styles as a native Wayland client: `wp_cursor_shape_v1` shapes for move, not-allowed, crosshair, a reactive wait and the default (`wayland_cursors_smoke.py`), beside the X11 cursor-image check.
- A window repaints only what changed, as a native Wayland client under an owned Sway and on X11: the frame_clock example's moving box renders nearly every frame unforced in its present log, damages under half the window a frame in its GPU stats (0.003 of 0.125 MP), and leaves no stale pixel under `ZGX_DAMAGE_CHECK` (`partial_repaint_smoke.py`). Before #1862, every Wayland frame repainted the whole window.
- A window drawn by the software raster, on X11 (`raster_window_smoke.py`, as `raster-window`). The scroll example is drawn on the GPU (lavapipe) and on the raster (`ZGX_RENDERER=raster`), and captured as it opens and after real wheel scrolls; the two differ by at most 4 of 255 in any channel. Each run's present log shows it drew on its own renderer alone. `ZGX_RENDERER=auto`, the default, takes the raster where there is no render node and the GPU where there is. The viewport example's GPU view, shown a second after its window opens, moves a raster window to the GPU mid-life (`raster to gpu`), and its frame is then the GPU run's to within 2. The scroll and form probes also run on the raster (`scroll-raster`, `form-raster`). CI pins every other test and probe to the GPU (`ZGX_RENDERER=gpu`), because its runners have no GPU.
- An undecorated window's title bar (`Titlebar::Inset`): no window manager frame, its drawn buttons maximize, restore, minimize and close it, a press on its corner resizes it through the window manager, and on its drag strip a double click maximizes and restores it and a drag moves it (`window_buttons_smoke.py`).
- The desktop's interface font: GNOME's `font-name` from a stand-in portal reaches the gallery's sans-serif text, and on X11 xsettingsd's `Gtk/FontName` comes before it (the window under the portal's "DejaVu Sans 11" and XSETTINGS' "DejaVu Serif 11" is pixel for pixel the serif one) (`desktop_font_smoke.py`).
- New windows fit the work area on X11: on a 1024 by 700 screen whose top 40 pixels a panel reserves, the gallery (900 by 760, decorated) and the kitchen sink (1120 by 740, undecorated) open below the panel and within the screen, frame and all (`work_area_smoke.py`).
- The text caret blinks at the desktop's rate (primary_selection's editor timed from screen captures): XSETTINGS' `Net/CursorBlinkTime` 600 over a stand-in portal's GNOME values shows it 400 ms and hides it 200 (GTK's two thirds and one), solid from `Gtk/CursorBlinkTimeout` 3 s after the click with the field still focused, and solid throughout once `Net/CursorBlink` is 0 and the window is activated again; without XSETTINGS' keys the portal's GNOME `cursor-blink-time` 900 and `cursor-blink-timeout` 2 give 600 and 300 ms and solid after 2 s; KDE's `CursorBlinkRate` 500 gives 250 ms each way, still blinking at 3 s (`caret_blink_smoke.py`).
- The double-click time follows the desktop's (GNOME's `double-click` from a stand-in portal): at 1000 ms two presses 700 ms apart select a word, at 300 ms two 450 ms apart do not (`double_click_time_smoke.py`).
- The drag threshold follows the desktop's (GNOME's `drag-threshold` from a stand-in portal): at 24 a press on drag_drop's card moved 12 pixels is no drag and one moved 40 is; with no setting GTK's 8 holds, 6 pixels no drag and 12 one (`drag_threshold_smoke.py`).
- A title bar's double click follows GNOME's `action-double-click-titlebar` (from a stand-in portal, changed live): glass_counter's drag strip minimizes its window under "minimize", does nothing under "none" and maximizes it under "toggle-maximize" (`titlebar_double_click_smoke.py`).
- A window's glass asks the compositor to blur behind it (`linux_glass_blur_smoke.py`, glass_counter with `WAYLAND_DEBUG=1` under a headless sway): the window is configured and drawn with no protocol error; where the compositor advertises `ext_background_effect_manager_v1` its surface asks for a background effect and a blur region, where only KWin's blur is advertised it asks KWin's, and where neither is (sway 1.9 here) nothing is asked; on X11 the window runs. A compositor with the protocol (Hyprland 0.57) was checked by hand: `get_background_effect` and `set_blur_region` sent, no error.
- Middle-click paste follows GNOME's `gtk-enable-primary-paste` (from a stand-in portal): off, a middle click in primary_selection's empty editor pastes nothing though another client owns the primary selection; on, it pastes that (`primary_paste_setting_smoke.py`).
- Overlay scrollbars follow GNOME's `overlay-scrolling` (from a stand-in portal): on, the scrollbars example's vertical scrollbar is hidden at rest, shows as its view is scrolled with the wheel and hides again 2.5 s after; off, it shows at rest (`overlay_scrolling_smoke.py`).
- XSETTINGS on X11 come ahead of the portal, as GTK takes them there: xsettingsd's `Net/DndDragThreshold` 30 and `Net/DoubleClickTime` 1000 hold over a stand-in portal's GNOME 8 and 300 (XFCE with the GTK portal installed): 20 pixels is no drag and 40 one, two presses 700 ms apart a double click; changed to 10 and reloaded, 20 pixels drags once the window is activated again. With the portal's `color-scheme` no preference, `Net/ThemeName` "Greybird" makes the primary_selection example light, and changed to "Greybird-dark", dark once its window is activated again (`xsettings_smoke.py`).
- A scroll view that pages rests on whole pages as a native Wayland client of a headless sway (`paging_smoke.py`, the `paging` example, a virtual pointer's two fingers): a slow small swipe goes back, a flick goes on, a slow swipe past half goes on, a flick back comes back, and a flick the app takes late (stopped 200 ms during it) still goes on, its speed read from the compositor's event times; views beside it that don't page move with the fingers and coast in both axes. A touchscreen and a mouse wheel's notches aren't injected here; on Windows `windows_touch_smoke.py` injects touch, with the same cases and the views that don't page against main's.
- A touchpad flick coasts on as a native Wayland client of a headless sway: a virtual pointer (`wayland_pointer.py`, `zwlr_virtual_pointer_v1` in plain Python) scrolls with two fingers at 120 Hz and lifts them; the rows still move between 80 and 500 ms after the lift and have stopped by 2 s (`touchpad_fling_smoke.py`).
- A wheel tape (devtools' `zgx inspect replay`) plays back through a real X11 window's input path: its pixel motion and wheel line, at their times, scroll the window's view by exactly what they hold (`wheel-tape`, a host test in `zgx-desktop`).
- A web page on Linux (`web_view_smoke.py`, the `web_view_probe` example with the `webkitgtk` feature), on X11 and as a Wayland client of Sway: WebKitGTK's page shows in its box, clipped to its rounded corners, with a zgx square drawn over it (read from screen captures); a click lands at its place on the page, typing reaches the page's field, a wheel scrolls it and its `<select>` popup (a zgx menu) chooses Beta from the keyboard; a `download` link saves nothing in the downloads folder (WebKit's own handling would), and once the app has a download handler (Ctrl+D) saves where it says and only there, its name and type told; Ctrl+F finds the heading's word in the page (`WebView::find`, WebKit's find controller), found with its matches counted, and Ctrl+G a word the page hasn't, not found; a right click on the page's link shows WebKit's menu for it as a zgx menu, whose Copy Link Location copies the link's address (read by xclip, or wl-paste); on X11 the app's `print` and the page's `window.print()` each open GTK's print dialog transient for the app's window, closed by Escape; on X11 the page's file input opens the window's own file dialog (zenity's, with no portal on the bus), and the file typed into it reaches the input; Ctrl+J, which the page takes, stays the page's, Ctrl+K, which it leaves alone, reaches the app's binding, and a reserved Ctrl+L reaches the app and never the page; what the page copies, xclip or wl-paste reads, and what xclip or wl-copy copies, Ctrl+V pastes into the page; on Wayland a selection the page copies reaches other apps with its HTML (`wl-paste --type text/html`), and an image it copies (the clipboard API, a canvas's PNG) as `image/png`; a script evaluates and the page's messages carry its origin; a server whose certificate isn't trusted (`trust_servers.py`) reaches the app's handler told it can't proceed, five loads of five, and no page loads from it (WebKit connects ahead of each load the app makes; a certificate refused on that connection cancelled the load with it, "Operation was cancelled" and no certificate error, in 11 of 120 loads on a loaded runner, and zgx loads such a load again, up to five times and further apart each time: the next is likelier cancelled too while the machine is as slow); a Basic credentials challenge loads the page with the app's answer and leaves the server's refusal when the responder is dropped. On X11 and on Wayland, with real input, the page's link dragged out drops on a zgx target beside it (its address, the page hearing `dragend`, GTK warning of no drag) and on a GTK window of another process (its address, as a URI list), and its image there as PNG, its bytes from WebKit. On X11 and on Wayland the page's own card dragged onto its drop zone drops there with the data its `dragstart` set (`text/x-card`), and on X11 a file dragged from a GTK window of another process drops on the zone as a `File`, its name, type and size the file's; a file dropped from another app on Wayland is untested. With `--ime`, Pinyin composes 你好 into the page's field through IBus (XIM, its candidates under the page's caret, also when WebKit reports the caret 800 ms late, after the candidates showed: `web-view-ime-slow-replies`; its first key is typed again until IBus composes it, which IBus starts a moment after it reports its engine running) and through Fcitx5 (text-input-v3), the page hearing one `compositionend`, with 你好, and its field never emptied on the way (zgx tells WebKit the commit before the preedit's end: winit sends the empty preedit first, in the same turn of its loop, and the UI thread holds it to the turn's end, so the commit goes to GTK's thread alone, also when the app's thread runs 100 ms behind each input method event in `web-view-ime-slow-replies`, where an end held on GTK's side instead ended the composition empty every time: the other order made WebKit end the composition with no text, clearing the field, then insert and end it again; the field still reads empty for an instant inside the one end, WebKit's own confirmation deleting the composition before inserting its text, Editor.cpp:2515-2521); a composition Escape cancels ends with no text and leaves 你好 as it was (on X11 an end not heard 1.5 s after Escape gets one F24, recorded as `nudged`: IBus 1.5.34 took the Escape, gave back only its release and sent no preedit update until its next key, in about one run in five on a loaded machine; a GtkEntry over XIM, zgx's native editor and this page driven alone never missed it in 2,560 Escapes), and one the focus leaves the page's field during ends once with what the input method committed on leaving (IBus its candidate, Fcitx5 the letters), as before the change (WKWebView and WebView2 take IME from the system themselves, as first responder and focused window, so zgx orders nothing for them); with `--transparent` a transparent page shows its box's colour through it; with `--unaccelerated` (`accelerated: false`, the page painted on the CPU) it passes the same checks, and two dots 260 points apart that F8 turns green show, uploaded as parts of a tenth of the page or less (`ZGX_WEB_DAMAGE`), not their box; with `--orca`, over a private AT-SPI bus, the page's document (its heading, field and select) sits under its box, an internal frame, with the box for its ancestor, and, once AT-SPI's registry has given Orca a click's button (else the run fails saying so), Orca reads the page's heading ("Probe heading heading level 1.") from browse mode, where its caret lands or by its previous-heading key, then says "Before page push button." for the app's own button and "Probe field entry." as Tab moves focus from it into the page, onto the page's first field (6 runs of 6 in the container, with no retry). With `--media`, a page served from localhost plays a VP8 WebM past half a second and, after a click, runs an `AudioContext` (WebKitGTK starts no media in a `GtkOffscreenWindow`; a page's window is zgx's own). With `--inspector`, on X11 and Wayland, on a page box large enough for WebKit to dock Web Inspector in (900 × 650), Ctrl+I opens the inspector in a window of its own, the page's viewport never shrinking for it and the page showing as before, and its console, typed into, reaches the page. `web-view-schemes` serves a page from an app scheme (its own origin, a secure context), runs a script before the page's, cancels a navigation by policy and fails a load whose responder was dropped. The Wayland runs (`web-view-wayland`, `-ime`, `-inspector`) use Sway's headless backend with its virtual pointer and keyboard (`wayland_pointer.py`, `wayland_keyboard.py`), as the clipboard probes do: on Sway's X11 backend over Xvfb with the pixman renderer, a runner under CPU load composed the window's correctly declared shm buffer (760 × 520, its stride and format as WAYLAND_DEBUG showed them, the same as on passing runs) sheared across the output, and the pixel checks failed although zgx drew the whole page; the shear is wlroots' X11 output under load, not zgx.
- A launcher's token reaches the first window: on X11 its startup notification ends (`_NET_STARTUP_INFO` on the root window), as a Wayland client of sway it activates its surface with the token (`launch_token_smoke.py`).
- A file dialog through the desktop portal (xdg-desktop-portal and its GTK backend, on a private session bus): the chooser is modal and transient for the app's window, the path typed into it reaches the app, Escape is no choice rather than an error, and a save starts in the folder and with the name given (`portal_dialog_smoke.py`).
- A file dialog with no portal on the session bus: zenity's chooser shows, the path typed into it reaches the app, and closing the app's window while it shows ends it (`zenity_dialog_smoke.py`). On a KDE session with no portal, kdialog is asked before zenity, for an open file titled and attached to the app's X11 window, its path reaches the app, and its cancel is no file with the app running (`kdialog_dialog_smoke.py`, with a kdialog of the probe's own: CI has no KDE).
- Text fields as Orca gets them, against GTK's (`atspi_text_smoke.py`, on the `atspi_text` example, over a private AT-SPI bus with Orca 50 running and its speech read from its debug log): the password field is AT-SPI's password text, as a `GtkPasswordEntry` or an invisible `GtkEntry` is; typed into, it tells AT-SPI a bullet per character inserted and Orca speaks bullets, never the keys typed (before, it was a plain entry and Orca echoed each key). The window says it is active (`window:activate`) when first read, as GTK's does, and Orca's own keys stay Orca's: its keypad Enter in the text view is its where-am-I, spoken, and types nothing (before, AccessKit never said a window focused before it was read was active, libatspi's X11 device moved Orca's key grabs onto the focused window only on that event, and the Enter typed a newline). AccessKit's `PasswordInput`, which each adapter makes its platform's secure field: macOS's secure text field subrole and UIA's IsPassword (`a_password_field_is_a_secure_text_field_to_every_platform`). Words, sentences and lines around an offset, by AT-SPI's older calls (`GetTextAtOffset`, `GetTextBeforeOffset`, `GetTextAfterOffset`, which Orca still makes) and by `GetStringAtOffset`'s sentence, are GTK3's answers for the same entry and text view (before, zgx had none of the older calls and refused sentences); the vendored adapter's tests hold GTK3's whole set of answers for both. The entry is AT-SPI's `EditableText`, as GTK's is: inserting, deleting, copying, cutting, pasting and setting its text through it change the app's own text (before, there was no `EditableText`); `an_editable_field_takes_editable_text_as_selections_and_edits` checks the actions each call asks of the app, and that a read-only field has none. The drop-down tells its choice as its `valuetext`, as GTK4's does, which Orca says on focus ("combo box, Apple", as for GTK3's), and opens by its one action, as GTK's press does (before, Orca said no choice and it had no action); `a_drop_down_tells_its_choice_and_opens_as_a_button_does` checks the same through the adapter, and that an editable combo box has neither. An editable combo box (a combobox's field, the command palette's) is a combo box with `Text` and `EditableText`, as GTK's combo box entry's text and Chrome's editable combobox are: its typed text is read and edited through them (before, it had neither); the same test checks it through the adapter. The entry's text tells its font family, size in points, weight and colour, as default attributes and as its run's, as GTK's does, and Orca's read-formatting (Orca+F) says them (before, both were empty); `text_tells_its_font_size_weight_style_and_colour` checks what AccessKit is told on every platform, and that a font changed alone goes out again. Rich text's spans each tell their look as attribute runs, as GTK's label with Pango markup and a browser's paragraph do: the bold span weight 700 over its characters, the struck one strikethrough (before, rich text told no attributes); `rich_text_tells_each_spans_look` checks the runs split where the look changes, each told its span's, the label the look most of it has, and a span recoloured alone going out again. The heading tells its level (`level`), as a browser's does, which Orca says as "heading level 1" (before, it had none), and has its text as AT-SPI's Text, as a browser's (before, its name alone; `a_heading_reads_as_text_to_every_platform`); `a_heading_tells_its_level` checks headings, and the tree test a tree item's level. Controls' states and relations are GTK's: the slider, progress bar and stepper are horizontal, the stepper is a field (Text and EditableText) moving by its step, a radio button is a member of its group, the window is active but not focusable or focused, and a focus moving says the old node lost it before the new one gained it; `controls_tell_their_orientation_step_text_and_group` and the vendored `focus_moves_old_first_and_a_window_is_never_focused` check the same. The entry's and the password field's one action is "activate", as a GtkEntry's is, doing what Return in it does (before, they had none; `a_field_shows_its_menu_and_confirms_by_assistive_technology` checks the AccessKit node, the probe's `activate` the action's name and what it does; run on dev's probe image 2026-12-11: 2 of 2, failing without the fix). A tab controls its page (`View::controls`, ARIA's `aria-controls`), as a GtkNotebook's tab does: the tab is `controller-for` the page and the page `controlled-by` the tab, which Orca follows (before, zgx had no such relation; the probe's `controls`, switching tabs through the tab's action). The same relation is macOS's `AXLinkedUIElements`, UIA's `ControllerFor` and zgx-dom's `aria-controls` (`a_tab_controls_the_panel_that_shows` checks the AccessKit node, `a_tab_controls_its_panel_by_id` the DOM's attribute). zgx points at the page that shows, as Chrome does; GTK4 points at the hidden page too, and calls a page a `panel` where zgx, as Chrome, says `scroll pane`. `atspi_text_survey.py` runs the same fields and keys on zgx, GTK4 (through ctypes) or GTK3, recording AT-SPI's answers, events and Orca's speech, and `--compare` prints, for each control (the heading, entry, text view, password, button, check box, slider, stepper, radio buttons, notebook tabs, drop-down, progress bar), where zgx's AT-SPI node differs from GTK4's. What differs on purpose: zgx's fields are `entry` (as GTK3's and browsers'), GTK4's `text`; zgx tells `enabled`, the radio buttons' group, the slider's and stepper's step and the stepper's text, which GTK4 leaves out; GTK4's tabs also label their pages (`label-for`, `labelled-by`); and GTK4 gives a label its clipboard actions, empty Action interfaces to its slider, stepper and progress bar, and `has-popup` to its entry alone. It compares the keys too: per field and key, the events told and where the caret and selection end, and the order Tab reaches the controls in. GTK4 on X11 gives no screen position (its screen extents are 0, 0), so the survey clicks GTK4's fields from their window extents and where the window is (before, its clicks landed on the root window, which took the window's focus: no key reached GTK4), and it leaves out AddSelection on GTK4's text view, which crashes GTK4 4.22 (SIGSEGV; before, GTK4 quit there). On the keys zgx and GTK4 end at the same caret and selection for every key but two, and differ in what they tell on purpose: zgx's Ctrl+A leaves the caret at the end, as Chrome's does, GTK4's at the start (so a Home after it lands elsewhere in the text view); zgx tells the caret moving with a selection extended and with text typed, where GTK4's entry tells only the selection and its text view a selection change with every caret move; and Tab leaves zgx's text view, as a browser's textarea, where a GtkTextView takes it as a character.
- A list's rows and a scrolled area as Orca gets them, against GTK4's GtkListView (single selection) and GtkScrolledWindow, on X11 and on Wayland (`atspi_text_survey.py --backend wayland`: Sway on Xvfb, started after Openbox as `sway_host` says, the app fullscreen and clicked through Sway's host window; `.github/workflows/atspi-survey-linux.yml`, workflow_dispatch, writes both comparisons). Through a click on the first row, Down, Down, End, Home, Page Down, Up, Ctrl+Down and Space it records the focused row's role, text and states, the rows chosen (AT-SPI's Selection) and every event, `children-changed` included. Fixed, each checked by the `atspi-text` smoke's `list` (real keys: Row 1 chosen on the click, Row 2 after Down, `selection-changed` from the list) and `a_list_tells_its_chosen_row_and_a_scroll_view_is_a_scroll_pane` (zgx-desktop, through the adapter): a virtual list with keyboard navigation is a `list`, as GTK4's is (before, a `panel` holding list items; `a_list_navigated_by_keys_is_a_list_and_one_without_a_scroll_view`), and keeps its focus and scroll actions; a list has AT-SPI's Selection and tells `selection-changed` as its chosen row changes, as GTK4's does (the vendored consumer counts `Role::List` among the containers of selectable children; before, none, and Orca heard of no row chosen); a scroll view is a `scroll pane`, as GTK3's and GTK4's GtkScrolledWindow are (the vendored adapter; before, `panel`, Chromium's mapping). The same on X11 and Wayland, but for the order of a row's `selected` events. Kept: zgx names a row from its text where GTK4's list item is unnamed with a label in it; GTK4's Ctrl+Down moves focus without choosing and Space chooses, where the example chooses the row focused; Page Down moves by a viewport of rows (GTK4's rows are taller); Tab stops once at zgx's list, at each of GTK4's rows. CI runs 49115994996 (before), 49118083715 and 49126152156 (fixed, the checks passing), 2026-12-13. The same list against Windows' and macOS's own, through AccessKit's adapters there (`windows_uia_survey.py` with a Win32 ListView and a WPF ListView beside zgx's, `macos_ax_survey.py` with an NSTableView, each list step recorded: the focused element, what the list says is chosen and every event; the surveys' list steps land with the list keyboard work). Windows: zgx's list has the Selection pattern naming the chosen row, its rows SelectionItem with IsSelected, and each arrow tells ElementSelected and IsSelected, as both natives do. Fixed: a list item's place reads from one, "1 of 30" (before, "2 of 30" on Windows and Linux: zgx gave AccessKit ARIA's count from one where it counts from zero; `list_items_say_where_they_are_in_their_list`, the AT-SPI test's `posinset`). macOS: AXSelectedRows and AXSelectedChildren name the chosen row and each arrow tells AXSelectedRowsChanged on the list, as the NSTableView's does. Kept: zgx's list is UIA's List and AX's AXList of AXGroup rows (Win32's ListView a DataGrid of DataItems, AppKit's an AXTable of AXRows: the list role accepted for #3428); focus goes to the row, as Win32's, WPF's and GTK4's does, where NSTableView keeps it on the table; rows recycled as the list scrolls tell their new text (TextChanged, AXValueChanged), as WPF's recycled items tell their new names. Found for the keyboard: Page Down goes to the last row showing in Win32's and WPF's lists, then a page on (zgx a viewport of rows from the focused one); Ctrl+Down moves focus alone in WPF and GTK4; Home, End and Page Down scroll an NSTableView without choosing. CI runs 49130195014 (Windows) and 49130195043 (macOS), 2026-12-13.
- A list's keys against each platform's own list: Win32's and WPF's ListViews (`windows_uia_survey.py`), AppKit's NSTableView (`macos_ax_survey.py`) and GTK4's GtkListView (`atspi_text_survey.py`), each with rows of 28 px in a view 168 px tall beside zgx's (the `Survey list`, `Survey fruits` and `Survey multi` lists of the `atspi_text` example), the first row clicked, then Page Down, Page Down, Page Up, End, Page Up and Home with the focused row and the rows chosen recorded after each; type-ahead (B, L, B, B, a pause, B); Delete on the chosen row (the reference removes it, as the example does); and, in a list choosing several (zgx's data grid), Shift+Down, Ctrl+Down, Ctrl+Space, Shift+Down, Shift+End, Down. Page keys: Win32 and GTK4 go first to the last row showing whole and from there a page on (the focused row to the view's top, then the last row it shows whole), WPF's first press too; zgx now does the same (before, a viewport of rows from the focused one, onto a row partly showing; `page_keys_go_to_the_last_row_showing_whole_then_a_page_on`, zgx Row 5, 9, 5, 30, 26, 22 as Win32's), and on macOS scrolls the list and leaves the row chosen, as NSTableView does (`page_keys_scroll_a_list_where_the_host_says`). Several chosen: Win32, WPF and GTK4 agree that Ctrl and an arrow moves the current row alone, Ctrl+Space adds or takes it away (and anchors), Shift extends from the anchor; zgx's data grid now does so off macOS (`ctrl_moves_the_current_row_alone_and_space_then_chooses_it_off_macos`; before, Ctrl+Down chose the row as Down does and Ctrl+Space did nothing), where ⌘ stays the modifier and ⌘+Down acts as Down, as AppKit's. The grid's chosen rows now reach UI Automation and AT-SPI, as a Win32 list view's and a GtkColumnView's do: its rows are SelectionItems and its Selection names them (the vendored `accesskit_windows`, `a_grids_chosen_rows_are_its_selection`), and AT-SPI's Selection lists them with `selection-changed` from the grid (the vendored `accesskit_atspi_common`, `a_grids_selection_is_its_rows_chosen`; before, both empty). Kept, the natives disagreeing or zgx's grid being a grid: type-ahead cycles one letter's rows, as Win32's and AppKit's (WPF's doesn't cycle, GTK4's list view has none); a row removed leaves focus on the list, as WPF's and AppKit's (Win32's goes to the next row, chosen none; GTK4's was not measured, its reference app exits on the removal); Home and End move along a grid's row (Shift+End extends Win32's, WPF's and GTK4's lists to the end); ⌘A in AppKit's reference chose nothing. CI runs 49142368871 and 49147134438 (Windows), 49147134421 and 49160319955 (Linux), 49147134460 (macOS), 2026-12-13.
- Controls' keys and what they tell, against each platform's own: a tree, a tab strip, a slider, a spin field, a drop-down and a menu bar, each walked key by key with focus, the focused element's state and the events told recorded after each (`CONTROL_KEYS` in `windows_uia_survey.py`, `atspi_text_survey.py` and `macos_ax_survey.py`): Win32's TreeView, tab control, trackbar, up-down, drop-down list and menu bar, WPF's, GTK4's and AppKit's NSOutlineView, NSTabView, NSSlider, NSStepper and NSPopUpButton. Menu bar: F10 from a text field goes to the first menu (on Linux opened at its first item, as GTK4's; the survey sends F10 by its keycode, since xdotool's "F10" in Xvfb's map sends Alt+F10), Down opens it, Left and Right move along the bar and into the next menu, Escape steps back, and each title and item says its place in the set, as Win32's and WPF's (`rendered_menu_bar_keys_as_a_menu_bar`; before, a row of buttons F10 never reached); a menu opened under a resting pointer opens none of its submenus until the pointer moves (`a_menu_opened_under_a_resting_pointer_waits_for_it_to_move`; the first run's Down landed on a submenu's item). Tree: an item's size of set is its own siblings' count, as a Win32 tree view's (`each_tree_item_counts_its_own_siblings`); assistive technology opens and closes a branch without choosing it (`assistive_technology_opens_and_closes_a_branch_without_choosing_it`; before, UIA's Expand and AXExpanded chose the row); on macOS a row has an NSOutlineView row's `AXDisclosing` and `AXDisclosureLevel` and opening or closing it posts `AXRowExpanded` or `AXRowCollapsed` and the outline's `AXRowCountChanged`, as AppKit's (`macos_ax_survey.py --check rows`, run by its workflow). Slider and spin field: Page Up and Page Down move ten steps and UIA's LargeChange says so. Drop-down on Windows: closed, Up, Down, Home and End choose, Alt+Down and F4 open, Space does nothing, and its open list is a List of ListItems, as Win32's and WPF's (`a_select_chooses_from_its_menu_and_by_typing_while_closed`). Kept, the natives disagreeing: Right on an open branch goes to its first child and Home and End move, as Win32's (AppKit's outline does neither); the tab strip is no Tab stop of its own and its arrows choose, as ARIA's (GTK4 groups its tabs differently); a radio group's container is the group; a slider's arrows move a step (AppKit's NSSlider a twentieth of its range, Page Up to its end); a spin field's Page, Home and End keys move it, as GTK's (AppKit's NSStepper ignores them; GTK's End goes to 0 where zgx's goes to the top); a drop-down's closed arrows choose on Windows alone. CI runs 49252806379, 49261502523 (Windows), 49252811521, 49264082109 and 49294495344 (Linux), 49252817450, 49270488295 and 49276419753 (macOS), 2026-12-14.
- The catalogue's components over a private AT-SPI bus with real X11 keys (`components_atspi_smoke.py`, on `components_probe`): each one's role and name (radio buttons, spin buttons, combo box, page tabs, trees, a table and its column headers); a field with an error `INVALID_ENTRY`, its `ERROR_MESSAGE` relation the label showing the error (not said again in its description), a valid one not flagged; the data grid as a table of 21 rows (its header's and those not built counted) and 2 columns, saying several rows can be selected, and which are; a tree opening with Right, and right to left with Left, its item saying it is expandable and then open and its child showing in the tree; grid rows selected by the arrows and Shift and copied with Ctrl+C as text and as an HTML table (`xclip`); Enter on a header sorting; and the segmented control, stepper, time field, date picker and tabs answering their keys.
- An X server without RandR (`Xvfb -extension RANDR`): the app starts, its root window the one monitor, and popup_probe's menu past the window opens in a window of its own inside that screen (`x11_no_randr_smoke.py`).
- Popups past the window on X11: popup_probe's menu shows in its own override-redirect window, typed a popup menu and transient for its parent, past the window's bottom edge, drawn and chosen there; a press on the bare desktop closes it; no popup window exists before one is near, none shows after, and the app is idle; at a scale of 2 its window is its size in the screen's pixels (400 × 404), where the scene put it, drawn to its far corner, and its last item is chosen there (`popup_windows_smoke.py`; a popup window is mapped parked off screen until its first frame, so the probe reads a menu's window once it has moved to its place: read as soon as it showed, a slow runner caught it parked at -10000, 1 × 1). The menus, submenus and overlays probes run through popup windows too: a submenu flips at the screen's edge, and a panel hangs past a short window's bottom edge. With no compositor (Openbox alone) a rounded menu with a wide shadow has a window its panel's size, its corners cut to the desktop, and the system reports reduced transparency; under picom with its shadows on, the window keeps its margin and picom draws no shadow round it.
- Drag previews on X11 (under picom): the drag_drop example's card preview shows in its own override-redirect window, drawn, the pointer passing through it (an empty input shape); it follows 30 pointer moves past the window's edge pixel for pixel with no frame drawn in it or the window; released on nothing, it slides back to its card and hides; dropped on the destination, it goes at once; and the app is idle after (`drag_preview_smoke.py`).
- Drags between windows on X11 (under picom): drag_probe's tab dropped on its other window's strip lands there; over an xmessage window covering that strip it does not, and released there it is torn off; tab_windows' tab torn off below its window opens with the tab's grabbed point under the pointer, to the pixel; that window's only tab moves the window, which follows the pointer to the pixel (each step too when it has caught up with the one before, the pointer at the same place in it) and stays where it is let go (judged where it comes to rest once tab_windows says the drag ended: the window manager carries out the last moves after the release, later on a loaded runner), and dropped on the other window's strip merges into it (`drag_windows_smoke.py`).
- Where windows open on Linux: on X11 (Openbox) a second window opens a title bar's height down and right of the first; a window with `frame_autosave` moved and resized is saved once the moves settle (the app then killed), and reopens there at its size; maximized and closed at once with Alt+F4 it reopens maximized, and restores to the frame before; at a saved frame no monitor shows it opens on the screen at its saved size. Under Weston it reopens at its saved size, or maximized from its first frame, no buffer drawn at the saved size (Weston's protocol trace) (`window_frames_smoke.py`).
- Drags out to other apps on X11: drag_probe's chip, exporting its text, dragged with real input onto a GTK window of the probe's own (`xdnd_target.py`) is taken over XDND as `UTF8_STRING`, and the source hears it accepted; out of the window the preview follows the pointer pixel for pixel, drawing nothing and the window nothing; back over its own window, with Escape, or over a GTK target that refuses it, nothing is dropped and the source hears it not taken; and a text field's selected words, pressed on and dragged out the same way, arrive at the target as text (`xdnd_source_smoke.py`).
- Text dragged in from other apps on X11: a GTK window of the probe's own (`text_drag_source.py`) drags text with real input onto drag_probe's Words field: hovering changes nothing, let go at the field's end the text lands there (asked for as `text/plain;charset=utf-8`) and the source hears it taken; let go over the chip it is refused, and Escape drops nothing; offered as `text/html` too, let go over a rich destination it gets the text and that HTML (`DraggedText::html`, asked for after the text) (`xdnd_text_drop_smoke.py`).
- Drags between windows on X11 (under picom): drag_probe's tab dropped on its other window's strip lands there; over an xmessage window covering that strip it does not, and released there it is torn off; tab_windows' tab torn off below its window opens with the tab's grabbed point under the pointer, to the pixel (`drag_windows_smoke.py`).
- No fonts at all: the gallery on Xvfb, its fontconfig listing only an empty directory, draws its window (every control, no text), says once on stderr why its text does not show, and does not panic (`no_fonts_smoke.py`).
- X screens of 16 and 30 bits: the gallery on Xvfb at each depth shows a window of a 32-bit visual, drawing exactly the pixels it draws on a 24-bit screen, with no panic (`x11_depths_smoke.py`).
- GL where no Vulkan driver is: the gallery on Xvfb with no Vulkan driver to find starts and draws the same pixels as through lavapipe, with Mesa's GL loaded; with Vulkan, no GL driver is mapped (`gl_fallback_smoke.py`).
- The GPU a window draws on, by hand (CI's llvmpipe is at no PCI address, so there the low-power adapter is still taken, as every probe draws): on a desktop with a Ryzen 7 9800X3D's integrated Radeon (RADV, 0000:0b:00.0) and an RTX 3080 (NVIDIA 620.70, 0000:01:00.0) driving its display, under Hyprland 0.57, a window's renderer took the Radeon before: its frames showed black on Wayland, as `vkcube --wsi wayland --gpu_number` on it does, and under Xwayland the surface failed to configure (`Invalid surface`, a panic). It takes the RTX 3080 on both now: Hyprland's main device (renderD129, linux-dmabuf version 5, both objects destroyed after, in `WAYLAND_DEBUG`'s trace) and Xwayland's DRI3 device are matched at 0000:01:00.0, in 0.12 to 0.19 ms (`display_gpu.rs`'s tests take sysfs as it is there).
- Popups past the window on Wayland: under sway, popup_probe's menu clicked open with a virtual pointer shows as an `xdg_popup` past the window's bottom edge, exactly where the scene placed it, drawn; its last item, below the window, clicked, is chosen and the popup goes; opened again, a press in the window closes it; the window moved near the output's bottom, the menu flips above its trigger, 4 points off it, and its first item takes a click there. The submenus example's submenu, a popup of its menu, opens beside that menu where the compositor flipped it (48 points down it, at its right edge). A menu of 60 items, taller than the 960-point output, is cut to it by the compositor, laid out 960 high, and scrolled to its last item, which takes a click. A popover with an arrow, flipped above its trigger by the compositor near the output's bottom, is placed there by the scene, its arrow's tip on its bottom edge, centred on the trigger. Under Weston (whose `xdg_wm_base` is v5; sway 1.9's v2 has no reposition, so there it shows anew), a popover grown and shrunk a step a frame (`POPUP_PROBE_GROW`, as an animated one is) stays one popup the whole time, moved and resized in place (`xdg_popup.reposition`, at least 60 times), never shown anew. On outputs scaled 2× and 1.5× (fractional, through the viewporter), the menu's buffer is its size in the output's pixels (400 × 404, 300 × 303), it shows where the scene put it in those pixels, within one, and its last item takes a click. Under Weston, the menu opened by the app sits the same on the content, below the title bar winit draws (`wayland_popups_smoke.py`). Under Weston, a menu opened between pixels has a buffer exactly the size its viewport shows it.
- Drags out to other apps on Wayland: under sway, drag_probe's chip dragged with a virtual pointer onto a GTK window of the probe's own (`GDK_BACKEND=wayland`) is taken as `UTF8_STRING`, under its icon, and the source hears it accepted; back over its own window, or over a GTK target that refuses it and hears it move, nothing is dropped and the source hears it not taken; a text field's selected words, pressed on and dragged out onto the GTK target, arrive there as text; drag_probe's tab, carrying nothing to other apps, drops on the Other window's strip (accepted) and, let go on the bare desktop, is torn off; a window's only tab moves its window with the pointer, by the compositor's move (`wayland_drag_out_smoke.py`).
- Text dragged in from other apps on Wayland: under sway, the same GTK source (`GDK_BACKEND=wayland`) dragged with a virtual pointer onto drag_probe's Words field drops its text at the field's end, hovering changing nothing, and the source hears it taken; let go over the chip it is refused; offered as `text/html` too, let go over a rich destination it gets the text and that HTML, read beside it (`wayland_text_drop_smoke.py`).
- A window manager's resize waits for zgx's frames on X11: window_probe's window names `_NET_WM_SYNC_REQUEST` and its counter, and through an Openbox Alt and right button resize of 12 steps the counter goes from 0 to Openbox's last request, the window takes the pointer's size and a frame is drawn for each step (`resize_sync_smoke.py`).
- A window's icon and class on X11: window_probe, with no application id, finds its executable's icon in a private icon theme (`XDG_DATA_HOME`, a 48 pixel PNG of one colour), and its window carries it as `_NET_WM_ICON`, 48 by 48 of that colour, classed by its executable; given a desktop file ID (`Application::desktop_id`, as zgx-run gives a script's `app_id`), its class is that ID and its icon the one of that name (`window_icon_smoke.py`).
- A window's last user input on X11: window_probe's First carries no `_NET_WM_USER_TIME` before any input, a click sets it and a later key moves it on, and Second, opened 3 s after First, carries the time of that key (`user_time_smoke.py`).
- Shortcuts on a Russian layout on X11: Ctrl and the A key (ф) select an editor's text, Ctrl and the C key (с) copy it, and the same keys without Ctrl type Russian (`keyboard_layout_smoke.py`).
- An application ID's D-Bus service (`org.freedesktop.Application`): a later launch's `Open` URLs and `Activate` reach the running app, which reopens a window after its last one closed, besides fullscreen, minimum size and a custom title bar's drag (`native_platform_smoke.py`). Its thread and the portal settings' sleep until a message arrives (`linux_dbus.rs`).
- Live Wayland scaling through 1×, 2×, 1.5× (fractional, `preferred_scale(180)`) and back: viewport, viewporter destination, editor geometry, typed input and pixel extents (`dpi_transition_smoke.py`).
- Fractional scaling beside Chrome and GTK 4 (where installed) (`fractional_scale_smoke.py`). Wayland, under sway with two outputs scaled 1.25 and 1.5: the fractional_scale example, fullscreen on the first, hears `preferred_scale(150)`, sets its viewport's destination to 800 by 600 and commits a 1000 by 750 buffer, never a buffer scale above 1; moved to the second, it hears 180 and commits 1200 by 900; in grim's shot of each output its lines of 1 and 2 logical pixels are black and white with no grey across them. X11, Xvfb and Openbox: zgx's scale is Chrome's under `Xft.dpi` 120 and 110 (1.25, 73/64), XSETTINGS' `Xft/DPI` 120, `GDK_SCALE=2` alone and with `Xft.dpi` 120 (2, 2.5), `Gdk/WindowScalingFactor` 2 (2), GNOME's settings at 2 (`Xft/DPI` 192 and `Gdk/UnscaledDPI` 96: 2; with Large Text, 240 and 120: 2.5), `GDK_SCALE=2` over them (4), and when XSETTINGS change under the open window (window scale 1 to 2, `Xft/DPI` 96 to 144). Chrome and GTK 4 are reported beside it; in the CI image Chrome 158 took every one of those scales.
  - Its shot waits for the client to commit after the typed key's release (its `WAYLAND_DEBUG` log), and shoots again for up to 5 s while the editor's fill is missing, keeping the first as `dpi-N-early.png`.
  - Once (Dec 2026, CI run 47846984870, Mesa 26 lavapipe) a shot was scrambled into streaks, black below row 655. Its bytes were zgx's correct frame laid out 1024 pixels a row: the image was a packed 1024×768, while lavapipe's software swap chain had declared its `wl_shm` buffers 1200×800 with stride 4800. Mesa's WSI thread fills, attaches and commits those buffers; zgx only copies into the `VkImage`. The same commit passed 84 runs on dev (Mesa 25 and 26, idle and loaded). A red with this look is that copy, not a draw change: read the shot at pitch 1024 to check.
- A window covering its display on Wayland, under sway with its output (1200 by 800) scaled 1, 2 and 1.5: agents_intro asks for the output's logical size as xdg-output says it (1200 by 800, 600 by 400, 800 by 533) as the first size it asks for, before its first commit, draws at it, and shows over the whole output; before, it first asked for the output's mode at every scale (`covers_display_smoke.py`). Under Hyprland 0.57, on a 3840 by 2160 output scaled 1.5, by hand: 2560 by 1440 at (0, 0), where it was 3840 by 2160 at (−1280, −720), its centre off the output's.

Every probe is listed in `scripts/linux_smokes.py`, which runs them side by side (each owns its display or compositor) and reports each one:

```sh
cargo build -p zgx-desktop --examples --locked
cargo test -p zgx-desktop --lib --no-run --locked
python3 scripts/linux_smokes.py --jobs 4              # all of them
python3 scripts/linux_smokes.py --only wayland --only primary
```

CI builds only the examples the probes run (`linux_smokes.py --fixtures` prints them as `cargo build` flags: every `{bin}/name` in a probe's command, and `FIXTURES`, those a probe runs by name from the examples directory). A probe that starts another example by name adds it to `FIXTURES`.

CI runs on every push to main and every pull request (`.github/workflows/ci.yml`; each job only when the change can affect it, `.github/ci/plan.py`): a Linux job (fmt, stylua, clippy, `zgx lint` and `zgx check` over every example script, unit and doc tests (zgx-script's included), Vulkan rendering tests on llvmpipe, zgx-3d's on llvmpipe too (`ZGX_REQUIRE_GPU`, or they'd pass without drawing where there's no GPU), then every native probe above, four at a time), a macOS job (clippy, tests, Metal rendering and readback, component window lifecycle) and a Windows job (check, core and bundle tests, Direct3D 12 border and transform pixel tests on WARP). Probes wait for what they drive (the window manager, IBus's XIM server and engine, a mapped window) rather than sleeping, so a loaded runner slows them without failing them.

## Linux desktops, headless

`scripts/linux_desktops_smoke.py` (`--only linux-desktops`) runs a window and a popup on each desktop a machine has, in software, with no GPU or screen. A desktop not installed is skipped and named, so CI covers only what its packages include. Everything is drawn by llvmpipe, so it says nothing about GPU speed.

| Desktop | How it runs | Checked |
| --- | --- | --- |
| KWin 5.27, Wayland | `kwin_wayland --virtual`, GL compositing on llvmpipe, blur effect loaded | popup_probe's menu is drawn; glass_counter's glass blurs hard stripes behind it (2.4% of their roughness kept) |
| GNOME Shell 46, Wayland | `gnome-shell --headless --unsafe-mode` | the menu is drawn |
| sway, Wayland | `WLR_BACKENDS=headless`, pixman | the menu is drawn; glass shows the stripes sharp (62.6% kept), as sway has no blur protocol |
| labwc 0.7, Wayland | `WLR_BACKENDS=headless`, pixman | the menu is drawn |
| Weston 13, Wayland | `--backend=headless` | the menu is drawn |
| Openbox, X11 | Xvfb, no compositor | the menu is drawn |
| Openbox and picom, X11 | Xvfb, `picom --backend xrender --shadow` | the menu is drawn |
| xfwm4, X11 | Xvfb, `--compositor=on` | the menu is drawn |
| KWin 5.27, X11 | Xvfb, `kwin_x11` | the menu is drawn |
| Mutter 46, X11 | Xvfb, `mutter --x11` | the menu is drawn |

On each, `WindowCapabilities::blur_behind` is true on KWin alone, and on each but sway, which doesn't maximize a window that asks, `WindowContext::maximized` follows the system. Those results are from an Ubuntu 24.04 arm64 container with no `/dev/dri`. `mutter --headless` also starts, but has no capture of its own, so it isn't in the script. fluxbox and i3 were looked at by hand on X11 and aren't either.

Not run: Wayfire stops without a DRM device, which a container doesn't have. Hyprland has no Ubuntu 24.04 package and wasn't built; it is expected to stop the same way.

Two things seen only with no GPU, neither of them in zgx as far as these runs show:

- With no DRM device, Mesa's Vulkan device-select layer can wait for ever under KWin as an app enumerates GPUs, so its window never shows. The script disables the layer (`VK_LOADER_LAYERS_DISABLE=*MESA_device_select*`) when there is no `/dev/dri`.
- KWin 5.27 shows a buffer with padded rows sheared. lavapipe pads an odd width (stride 816 for 201 pixels) and declares it, and the same buffers draw correctly on sway, Weston and GNOME. Real GPUs use dmabuf, which wasn't run here.

## Platform coverage

Recorded native runs use `scripts/platform_smoke.py`, which creates and cleans up its own Xvfb/Openbox and Weston instances. The [result inventory](platform-validation/results.json) and its adjacent screenshots/native Wayland logs are retained in the repository:

| Platform/backend | Evidence | Remaining limits |
| --- | --- | --- |
| Linux X11, forced scale 1.5 | 1350×1140 initial physical surface; pointer activation, text entry, selection, cross-field clipboard, Tab focus, resize to 1500×1200 with logical viewport 1000×800, timed close | Forced initial scale does not test moving between monitors |
| Linux X11, forced scale 2 | 1800×1520 initial physical surface; same input checks; resize to 2000×1600 with logical viewport 1000×800 | Same monitor-transition limit |
| Linux Wayland, headless Weston/pixman | Captured actual gallery surface, semantic snapshot, timed close, multi-window survival/close-policy/exactly-once cleanup | This historical headless run had no input seat; see the newer nested-seat input run below |
| macOS ARM64 target | `cargo check --workspace --all-targets --target aarch64-apple-darwin --locked` passes from Linux | Type checking only: no native linking, execution, Metal or AppKit interaction evidence |
| macOS 26, Apple silicon, two 2× displays: popups, drags and windows ([multi-window](multi-window.md)) | `popup_probe`, `drag_probe`, `window_probe` and `corners_probe` post AppKit events to their own windows: menus past the window, press-drag-release, close on deactivation and minimize, drags within and between windows, tear-off, a window moved by its only tab, the Window menu, cascading, saved frames; text another app drags in (a pasteboard of the probe's own handed to the window's dragging destination as AppKit hands it one: refused over the chip, a copy over the Words field, nothing changed by hovering, dropped there at its end, focused and selected, `TEXT_DROP`). By hand (2026-10-23): ⌘` cycles `tab_windows`' windows | Drops into other apps, fullscreen and Space switches, and displays of different scales are not probed (a synthetic drag-out would drop at the real pointer; fullscreen takes the screen) |
| macOS 26, Apple silicon: focus as Escape closes a popup | `escape_focus_probe` (`scripts/macos_escape_focus_probe.py`) posts AppKit key and mouse events to its own windows, its menu in a popup window of its own: opened with nothing focused, nothing is focused after Escape (not the window's first button); opened after a click on a button, that button has focus back without a ring; opened with Return and moved with an arrow, its trigger has focus with its ring | Run locally, as `popup_probe` and the other AppKit-event probes are (CI's macOS job runs none of them): all five checks passed on 2026-11-01. The ring is read from the input's modality (`focus_visible_now`), not a capture. The same rules on X11, Wayland and Windows come from the same scene code (popup windows keep their content's focus in the parent's scene): their own probes don't press Escape |
| macOS 26, Apple silicon: a double click on a `window_drag` region zooming the window | `double_click_zoom_probe` (`scripts/macos_double_click_zoom_probe.py`) posts an AppKit double click to its own window: each size the animation passes through reaches the app while the window has it (0 of 42 sizes stale, 41 of 42 before the fix, the first arriving 350 ms late) | Run locally |
| macOS 26, Apple silicon: sliders to VoiceOver | `scripts/macos_ax_slider.swift` reads the `atspi` example's two sliders through the accessibility API (as VoiceOver does) and moves them, 5 of 5 runs: a row of the app's own with `role = "slider"` and `ui.slider` are each an `AXSlider` whose `AXValue` is its value text ("Medium", "25 percent"), with its minimum and maximum (1–4, 0–100) and `AXIncrement`/`AXDecrement`; each action moves it by its step (2→3→2, 25→30→25), as the app's own log shows | Run locally (2026-11-01); it needs Accessibility permission for the process running it, so CI does not run it. It waits up to 5 s for `AXValue` to follow an action, which trails the app's tree update |
| macOS 26, Apple silicon: text fields and controls to VoiceOver, against AppKit's | `scripts/macos_ax_survey.py` opens AppKit's own controls (`scripts/macos_ax_survey/appkit_reference.swift`: NSTextField, NSTextView, NSSecureTextField, NSComboBox, NSPopUpButton, NSSlider, NSStepper, check box, radio buttons, NSProgressIndicator, a styled label) and the `atspi_text` example, named alike, and reads each through the AX API (`scripts/macos_ax_survey/ax_survey.swift`): every element's attributes, which are settable, its parameterized attributes and actions; each text's characters, lines, selection, style runs and bounds; and the notifications (with their userInfo) a focus, a selection, an edit, a press, an increment and a menu raise, done through accessibility as VoiceOver does them. It prints where zgx and AppKit differ. With `--check`, zgx alone against what AppKit gives: `stepper`, the stepper has `AXIncrement` and `AXDecrement` as an NSStepper has, and an increment moves it 3→4 with an `AXValueChanged` (before, it had no actions and VoiceOver's VO-Up did nothing; `a_stepper_steps_by_assistive_technology` checks the AccessKit node every platform reads, UIA stepping it by its RangeValue's SmallChange); `menu`, the drop-down's menu raises `AXMenuOpened` as it opens, its `AXCancel` closes it with an `AXMenuClosed`, and setting the combo box's `AXExpanded` opens and closes its list as an NSComboBox's does (before, no menu notification, no `AXCancel`, no `AXExpanded`; `a_drop_down_and_a_combobox_open_and_close_by_assistive_technology` checks the AccessKit nodes' expand and collapse actions, which UIA's ExpandCollapse pattern reads too); `font`, each style run names its face as an NSTextField's does, family `.AppleSystemUIFont` with `AXFontName` and `AXVisibleName` ("System Font Regular", "System Font Bold") from AppKit's font (before, family "Sans" and no names; `a_text_names_the_family_it_is_drawn_in` checks each platform's name: the family zgx draws a generic one in, Segoe UI Variable on Windows 11, the desktop's face on Linux); `secure`, the password field tells what an NSSecureTextField does and no more: its value as AppKit's mask (U+F79A a character), its selection (not settable), `AXBoundsForRange` inside its frame and `AXReplaceRangeWithText` (before, every text attribute, its bullets and a zero box at the screen's corner; `masked_text_lines_are_over_its_bullets` and `a_password_field_is_a_secure_text_field_to_every_platform` check the bullets' places every platform reads); `text`, the entry and text view tell and take what an NSTextField's and NSTextView's do: setting `AXSelectedText` types over the selection, the text view's `AXSelectedTextRanges` reads and sets, `AXVisibleCharacterRange` and `AXRTFForRange` answer, the entry has `AXConfirm` (Return in it, not `AXPress`) and `AXShowMenu`, its context menu, which `AXCancel` closes (before, none of them; `a_field_shows_its_menu_and_confirms_by_assistive_technology` checks the AccessKit nodes and what the host does); `heading`, the heading reads as text as WebKit's does, its characters, strings and style runs, its value still its level (before, its title alone); `attributes`, no element tells what AppKit's controls leave out: an unknown subrole or orientation, empty bounds, a requirement it lacks, empty selected children or linked elements, a placeholder off a text field or a stepper, a value it hasn't, text attributes off text, a settable value on a button, check box or radio button, a radio button's `AXSelected` (before, every element told them; AppKit lists a plain attribute from the first element it meets, so only what takes an argument is hidden through `respondsToSelector:`); `values`, a check box's, radio button's and tab's value is an integer (0, 1, 2 mixed) as NSButton's, and the stepper's its number as an NSStepper's (before, booleans and the stepper's text); `echo`, keys typed into the entry and the password field (posted to the app alone, so the idle check allows a run that follows its own typing) are told as AppKit's field editor tells them: one `AXValueChanged` a key, with an `AXSelectedTextChanged` in the entry and none in the password field, as an NSSecureTextField tells none (before, two `AXValueChanged` a key, and the password field's caret told); `names`, each control is named where AppKit's control of its kind is: a text field, text view, slider, stepper, pop-up, combo box and progress indicator by `AXDescription` with no `AXTitle`, a button, check box and radio button by `AXTitle` (before, `AXTitle` on all); `stepper` also: no text interface, as an NSStepper (before, every text attribute); `text` also: `AXVisibleCharacterRange` is settable and scrolls the range into view, as NSTextView's `scrollRangeToVisible:` (`a_range_of_a_text_scrolls_into_view`) | Run locally (2026-12-11): `stepper` 3 of 3, `menu` 6 of 6, `font` 3 of 3, `secure` 3 of 3, `text` 2 of 2, `heading` 3 of 3, `attributes` 3 of 3, `values` 3 of 3, `echo` 3 of 3, `names` 3 of 3, each failing without its fix. Two differences stay: a typed key's `AXValueChanged` comes before its `AXSelectedTextChanged`, as upstream AccessKit orders it for VoiceOver, where AppKit's field editor raises them the other way round (with VoiceOver off, which order it needs can't be heard); and `AXRangeForLine` past a text's last line gives [0,0] where AppKit gives none, since AppKit calls `accessibilityRangeForLine:`, whose range can't be none, and not the legacy `accessibilityAttributeValue:forParameter:`. VoiceOver stays off; the windows take focus, so it refuses to run unless the Mac has been idle 20 minutes, and it needs Accessibility permission, which CI's macOS runner grants (`--on-ci`, the row below) |
| macOS 26 (CI's macos-latest): real keys in text fields and the Tab order, against AppKit's | `scripts/macos_ax_survey.py --on-ci` (`.github/workflows/ax-survey-macos.yml`, workflow_dispatch) runs the survey above on the runner, whose windows may take focus, then launches each app again: in `keys` mode `ax_survey` focuses the entry, the password field and the text view by `AXFocused` and posts real keys to the app (Cmd+Up, Right, Option+Right, Shift and Shift+Option+Right, Left, Cmd+Right, a character typed and deleted; in the text view Down, Up, Shift+Down, Cmd+Down; then Cmd+A and Left), recording the notifications told and `AXFocusedUIElement` and `AXSelectedTextRange` after each; in `tabs` mode it presses Tab 14 times from the password field, once with `AppleKeyboardUIMode` 0 (keyboard navigation off, macOS's default) and once with 2 (on), written before each launch. The AppKit reference gains an NSTabView. It prints where zgx and AppKit differ. Checks: `select`, Tab or an assistive technology's focus into a single-line field selects its text, as an NSTextField's field editor does ([0,34] in the entry, [0,6] in the password field; a pointer press or a program's `focus()` doesn't, a text view never; UI Automation's SetFocus leaves the caret, as Win32's and WPF's do; before, the caret stayed where it was; `tab_into_a_single_line_field_selects_its_text`); `navigation`, with keyboard navigation off Tab reaches text fields and lists alone, as AppKit's key view loop does (password, spin, combo box, entry, text view), and every control with it on, read from `NSApplication.isFullKeyboardAccessEnabled` as a window opens and takes focus (before, every control either way; `tab_reaches_text_fields_alone_with_keyboard_navigation_off`). Keys: zgx's caret and selection after every key equal AppKit's in the entry and the text view, and so do their notifications but where kept below | CI run 48973638287 (2026-12-12), with both fixes; run 48967653244 before them, Tab reaching every control with keyboard navigation off and focus leaving the caret. Kept on purpose: in the password field Option+Right goes to the end, as Win32's password EDIT, WPF's `PasswordBox` and GTK's do (an NSSecureTextField moves a character, which tells a word's length), and its caret moves raise nothing where AppKit raises `AXValueChanged` on each (focus too); a typed key's `AXValueChanged` comes before its `AXSelectedTextChanged` (row above); Cmd+Down at the text view's end raises nothing where AppKit repeats `AXSelectedTextChanged` for an unchanged caret; zgx's text view doesn't take Tab, so Tab goes on round the window where AppKit's NSTextView types a tab; a radio group is one Tab stop and the spin field with its stepper one, where AppKit stops at each radio button and at the NSStepper beside its field (a browser's radio group and number input are one stop each too); Cmd+A posted to the reference isn't taken by AppKit, even with an Edit menu, so it isn't compared |
| macOS 26 (CI's macos-latest): a real input method composing in text fields, against AppKit's | `scripts/macos_ime_survey.py --on-ci` (`.github/workflows/ime-survey-macos.yml`, workflow_dispatch) opens the `atspi_text` example and AppKit's NSTextField and NSTextView (`scripts/macos_ime_survey/ime_reference.swift`, whose text views log as zgx's window does under `ZGX_PRESENT_LOG`), both started through LaunchServices as bundles, and in each single-line and multi-line field composes with the Japanese IME's romaji typing and Pinyin (both ship with macOS) from real keys at the HID tap (`scripts/macos_ime_survey/ime_survey.swift`): にほんご moved through, converted, its candidates listed and taken, Return, かな and Escape twice; nihao, 1 takes 你好, Escape twice. A warm up types a key and takes it back until the input method composes (it answers a process's keys only once the app has been left and come back to, Finder and back). After each key it records the field's AX value and selection, the selection's AX box, the input method's windows, every `firstRectForCharacterRange:` asked and answered, and every `setMarkedText:`/`unmarkText`/`insertText:` sent (`IMECALL`). Both apps are sent the same calls key for key. Fixed, each with a check: `composition in the value`, while an input method composes a field's AX value is its text as it shows, the composition in place of the selection, and its selected range the input method's in the composition, as both NSTextField's and NSTextView's are (VoiceOver reads the marked text from them; before, the committed text and caret until the commit), a reader's selection set meanwhile landing in the committed text (`editor_accessible_selection::a_composition_is_in_the_text_told_on_macos`); `asked range`, `firstRectForCharacterRange:` answers the box of the composition's characters asked for, as NSTextView does (before, the IME area for every range, which follows the caret: after a conversion Kotoeri asks for the clause it converts, and its predictions moved right a character a key, AppKit's 50 px from the start for k, か and かな, zgx's 50, 57, 73; now zgx's stay at 41, the input method's clause there being narrower; `services::tests::an_input_method_asking_where_composed_characters_are_gets_their_box`); `pinyin asks`, the view answers an input method from the field's text as NSTextView does (`selectedRange`, `markedRange` and `attributedSubstringForProposedRange:` in UTF-16 offsets of the committed text with the composition in place of the selection, `firstRectForCharacterRange:` over them, `insertText:`/`setMarkedText:` replacing or reconverting committed text): Pinyin asks where the character before the caret is after every key, its candidates following the typing, the same ranges at every key as AppKit's, and Kotoeri the same document ranges as in AppKit's (before, winit answered `{NSNotFound, 0}`, a `markedRange` from 0 and a nil substring, and after that nil Pinyin asked only at a composition's first key; the runtime log showed zgx's input context invalidated at every key already, as NSTextView's `setSelectedRanges:` does, so the answers were the difference; `services::tests::an_input_method_reads_the_fields_text_around_the_composition`, `services::tests::an_input_method_replaces_and_reconverts_committed_text`). Agreeing with both: the marked text and its selection at every key, Pinyin's spaces between syllables, 1 taking 你好, Escape cancelling Pinyin's composition. | CI runs 49015175704 (before: zgx's value without the composition), 49025172345 (value fixed), 49030209028 (asked range fixed), 2026-12-12; 49044942642 (every call an input method makes of each view, `CLIENT` lines), 49058610398 (Pinyin's asks fixed), 2026-12-13. Kept: an input method's candidate window could not be found on the runner in either app; an AppKit text view's empty range has its AX box a line above its character's. On the runner Return committed nothing and Escape cancelled no Japanese composition in either app, sent the same calls |
| Windows 11 25H2: sliders to UI Automation | The `atspi` example's two sliders through UI Automation (`System.Windows.Automation`, `scripts/windows_uia_dump.ps1`): each a `Slider`, its RangeValue 2 in 1–4 with SmallChange 1 and 25 in 0–100 with SmallChange 5, its Value pattern the value text ("Medium", "25 percent"); RangeValue's `SetValue` moves each, read back as 3 ("High") and 65 ("65 percent"), as the app's own log shows (`effort=3 amount=65`) | Run on WING-PC (2026-11-01). `SetValue` was called on the window in the background, a system notification holding the foreground throughout (UI Automation's patterns need none) |
| Windows Server 2025 (CI's windows-latest): text fields and controls to UI Automation, against Win32's and WPF's | `scripts/windows_uia_survey.py` opens Win32's own controls (WinForms over the common controls: EDIT, a multi-line EDIT, a password EDIT, button, check box, trackbar, up-down, radio buttons, tab control, drop-down list, progress bar, a label), WPF's (TextBox, PasswordBox, Slider, TabControl, ComboBox and the rest, a `TextBlock` heading; no spin control) and the `atspi_text` example, named alike, and reads each through UI Automation: the managed client (`scripts/windows_uia_survey.ps1`) for every element's properties and patterns, its events and the focused text's selection, UI Automation's COM client (comtypes) for what the managed one predates (`HeadingLevel`, `Level`, position and size in set, `ControllerFor`, `DescribedBy`). In each field it clicks and presses real keys (SendInput): Ctrl+Home, arrows, Ctrl+Right, Shift and Shift+Ctrl+Right, End, a character typed and deleted, the text view's lines, Ctrl+A, Home, recording the events told and the selection after each; then 14 Tabs from the password field. It prints where zgx and each reference differ. Run by hand (`.github/workflows/uia-survey-windows.yml`, workflow_dispatch), as the windows job's vendored adapter tests carry its checks: `heading`, a heading has no Value pattern, as neither a Win32 static nor a WPF `TextBlock` has (before, its text read as a read-only value; `a_heading_with_text_has_no_value_pattern`); `password`, a password field's value is refused with `UIA_E_INVALIDOPERATION` and its changes aren't raised, as a Win32 password EDIT's and a `PasswordBox`'s (before, its bullets as its value, raised on every key; `a_password_fields_value_is_refused`); `level`, UIA's `Level` is the level itself and a heading's level its `HeadingLevel` alone (before, every level one too deep, an h1 `Level` 2 beside `HeadingLevel1`; `levels_are_aria_levels`); `press`, a click lands where it is pressed, as a Win32 control takes a press's place from its message: in two runs of five a click on zgx's password field focused the text view clicked before it, Windows having delivered the press before its lazily made `WM_MOUSEMOVE`, and winit's `MouseInput` carrying no position (winit's `a_wheel_and_a_press_are_read_from_their_messages`, in the windows job, posts a press with no move before it; the survey records a click that misses its field, with the field's place, and clicks again). Keys: zgx's caret and selections after each key equal Win32 EDIT's (Ctrl+Right to 6 then 13, Home after Ctrl+A to the last line's start); WPF stops Ctrl+Right at punctuation and sends Home after Ctrl+A to 0, and zgx's Shift+Ctrl+Right in the text view matches WPF's; offsets past a line break differ by Win32's and WPF's `\r\n`. zgx raises TextSelectionChanged, TextChanged and Value changes as WPF does (Win32's proxy raises almost none). Tab order is Win32's, plus zgx's editable combo box | CI runs 48960973052 and 48963261292 (2026-12-12), with every fix: no click missed its field, and each check failed without its fix (a step running them on main's `node.rs` and without `send_button_position`'s calls). Kept on purpose: a collapsed drop-down's Selection is empty, as its menu's items exist only open, and its choice is its Value, as a browser's `<select>` gives it (both references list the selected ListItem and have no Value); the heading is a `Text` localized "heading" with a Text pattern, its level `HeadingLevel1` (WPF's has its level, Win32's none); a tab's `ControllerFor` is its panel, as Edge gives `aria-controls` (neither reference has one); a radio button's selection container is its group (neither reference names one); the spin button's localized type is "spin button" (Win32's "spinner"), and it is a text field too, with Text and Value; the progress bar's SmallChange and LargeChange are 0 (the references give none) and it isn't focusable (Win32's is); the scale's LargeChange is ten steps, what Page Up and Page Down move it by (Win32's 5, WPF's 1; before, 1 while the keys moved ten); Win32's multi-line EDIT is a Document with no Value, where WPF's TextBox is an Edit as zgx's text view is; WPF gives each radio button a Tab stop of its own. Win32's `LabeledBy` "Survey" on every control is WinForms', from the label before them. |
| Windows Server 2025 (CI's windows-latest): a real input method composing in text fields, against Win32's and WPF's | `scripts/windows_ime_survey.py` opens the `atspi_text` example (through the Text Services Framework, and through IMM32 with `ZGX_TSF=0`), Win32's EDIT and multi-line EDIT and WPF's TextBox, and in each single-line and multi-line field composes with the Microsoft Japanese IME (inbox) and Microsoft Pinyin (Chinese's basic typing feature, added in the job) from real keys (SendInput): にほんご, moved through, converted to 日本語, its candidates listed and taken, committed with Enter; かな cancelled with Escape twice; nihao, 1 takes 你好, cancelled likewise. After each key it records the field's text and selection, the thread's system caret (`GetGUIThreadInfo`), the IME's open state and conversion mode (`WM_IME_CONTROL`), the candidate windows and their place, the selection's boxes through UI Automation's COM client and the events told (UIA's managed client, and its COM client for the TextEdit events the managed one predates), with screenshots at the keys that matter. Run by hand (`.github/workflows/ime-survey-windows.yml`, workflow_dispatch), as the windows job's `--lib` tests carry its checks: `imm32`, while an editor has focus its window has IMM32's input context too, as a Win32 edit's and a WPF TextBox's window has, so `WM_IME_CONTROL` opens the input method in it (before, none under TSF: the IME didn't open that way; `tsf::tests::a_focused_editor_has_imm32s_context_too`); `caret`, the focused editor's window has a system caret where the editor's caret is, never shown, as both references' windows have one (before, none: `GetGUIThreadInfo` found no caret; `system_caret::tests::the_system_caret_is_where_the_editors_is`); `imm32 candidates`, on zgx's IMM32 path (`ZGX_TSF=0`, the opt-out) the candidate window stays where the composition began while it is typed, as both references keep it (Japanese 13 px left of it at every key, as Win32's; Pinyin 3), and goes to the clause once it converts (before, it followed the caret a character's width a key; `native_ime::tests::candidates_stay_at_the_compositions_start_until_a_clause_converts`; run 49006516956, where Pinyin's list once showed 16 px lower at the entry's first key, the place zgx gave it unchanged at the next). Agreeing with both: the Japanese prediction list opens 14 px left of the composition's start and its full list 43 px left (Win32 13 and 42, WPF 14 and 43), both just below the line; Pinyin's at the composition's start (3 to 4 px); Enter commits 日本語 and 1 commits 你好 in all; Escape twice leaves nothing of the composition; no app raises UI Automation's TextEdit events. | CI runs 48980968905 (before the fixes: zgx's IME stayed closed and it had no caret), 48990191491 and 48999293817 (2026-12-12, both checks passing on the runner). Kept, where the references disagree: WPF puts the composition in its text, raising Value, TextChanged and TextSelectionChanged on each key, and moves its selection with it; Win32's EDIT (its composition in an "MSCTFIME Composition" window) and zgx keep the composition out of the text and the selection at its start, raising nothing until the commit. zgx's system caret is after the composition it draws in place, as WPF's is (Win32's stays at its start). A collapsed range's UI Automation box is zgx's caret, zero wide; WPF gives none, Win32 has no Text pattern. zgx's screenshots are black on the runner: its swap chain is in neither the screen's copy nor `PrintWindow`'s |
| Windows Server 2025 (CI's windows-latest): the Text Services Framework's every call of a text store, zgx's against RichEdit's and WPF's | `scripts/windows_ime_survey.py --spy` loads `tsf_spy.dll` (`scripts/windows_ime_survey/tsf_spy.cpp`, built in the job) into each app (zgx's debug build through `ZGX_TSF_SPY`, the others through PowerShell), which patches the text store's, its sink's and the owner composition sink's vtables as the framework makes a context and logs each call and its answer: the lock requests and grants, `GetSelection`, `GetText`, `GetTextExt`, `GetScreenExt`, the attributes asked for, `SetText`/`InsertTextAtSelection`, `OnLayoutChange` and each composition's start, update and end. The survey of the row above runs it in zgx's field and text view, RichEdit 5's (msftedit, `SES_USECTF`) and WPF's TextBox, with Microsoft's Japanese IME and Microsoft Pinyin from real keys, plus a reconversion (the committed 日本語 selected and converted, its reading taken with → and Escape) and the field left mid-composition by a click in the other; each step also records both fields' UI Automation values, and the comparison flags each step where RichEdit and WPF make the same kinds of calls and zgx not. Fixed where both agree, each with a check in the windows job: `value`, UI Automation's value and selection have the composition in place (`editor_accessible_selection::a_composition_is_in_the_text_told_on_macos_and_through_windows_text_services`, IMM32's committed text alone); `ext`, an empty range's box is zero wide; `view`, `GetScreenExt` is the field's box, not the window's; `ase`, a caret's active end is its start; `attrs`, orientation (VT_I4 0) and vertical writing (false) answered (`tsf::tests::the_store_answers_as_richedit_and_wpfs_text_box`); `let through`, a key the input method lets through mid-composition commits it first (a reconversion's reading kept; `a_key_let_through_commits_the_composition_first`); `focus`, each editor is a document of its own, so Pinyin's late rewrite of the composition committed as focus left lands in the field it composed in (before, it overwrote two letters of the other field; `an_input_methods_late_edit_reaches_the_editor_it_composed_in`), and a reconversion ended unchanged puts the selection back, so its next edit keeps what it wrote (before, "ni" was deleted; `text_store::tests::a_composition_over_committed_text_reconverts_it`); `layout`, `OnLayoutChange` after each of an input method's edits, not on a caret move (`an_input_methods_edit_is_told_as_a_layout_change`, `a_caret_moved_is_a_selection_change_and_a_scroll_a_layout_change`). Agreeing with both: the candidate window 13 px left of `GetTextExt`'s box and just below it, the text and selection at every key, Enter's commit, Escape's cancel, focus loss committing the composition (zgx's fields as RichEdit's for both input methods; WPF's Japanese duplicates the reading). | CI runs 49089165289 (before the fixes), 49097135510 (store answers fixed; Pinyin overwrote the other field), 49104148545 (a document per editor; Pinyin's "ni" lost), 49108550201 (all fixed), 2026-12-13. Kept: the input methods' own reads differ in count between apps and between the two input methods (attributes asked at a caret move, one more `GetText` at Enter in zgx); at the switch to Pinyin, calls with lock flags zgx's store never passes (another context in the process) end a composition there is none of. No app raises UI Automation's TextEdit events but RichEdit |

All native rendering above uses llvmpipe, not a hardware GPU. Reproduce the isolated runs with:

```sh
cargo build -p zgx-desktop --examples --locked
python3 scripts/platform_smoke.py target/debug/examples/gallery \
  --windows target/debug/examples/windows --output /tmp/zgx-platform-validation
```

The script requires Xvfb, Openbox, xdotool, Weston, weston-screenshooter and Python Pillow. It writes screenshots, compositor logs and `results.json`; the Wayland screenshot check rejects an absent gallery surface. X11 checks assert actual native window dimensions and the model's final logical viewport, so merely issuing a resize command cannot pass validation.

## Chrome parity

`crates/zgx-gpu/examples/chrome_parity.rs` holds scenes drawn twice. zgx draws each one through its GPU renderer, offscreen on the machine's real GPU. Chrome draws hand-written HTML and CSS of the same scene, Geist embedded in both. The CSS is the reference. Each scene belongs to a category: shapes, corners, borders, gradients, shadows, blur, blending, colors, svg, scrollbars, text, layout, editing, apps. The svg scenes (`chrome_parity/svg.rs`) show one SVG document in both, through zgx's `svg` view and inline in Chrome's page, pane by pane: strokes, dashes, caps and joins, fill rules, gradients, patterns, opacity, transforms, `viewBox`, `currentColor` and thin strokes. Paint scenes place every box absolutely at a fixed size, so no layout difference reaches them. zgx draws them with the window's pixel scale set, as its desktop host does (`Scene::set_pixel_scale`), so boxes sit on whole device pixels, each edge rounded to its nearest pixel and a half pixel rounding right or down, as Blink snaps a box's painted rect. `scripts/parity/run.py` renders them at 1x and 2x, screenshots each page with Chrome's headless shell twice (GPU raster, the reference, and software raster), and prints two tables by scene and by category. The first compares zgx against Chrome. The second, the noise floor, compares Chrome's software raster against its GPU raster: a difference below the floor is Chrome's own. The table's columns:

- mean: the mean difference of an RGB channel, 0–255.
- >2/255: the share of pixels with any channel more than 2 apart.
- edges: the mean difference over pixels next to a change in Chrome's picture, where antialiasing, corners and the weight of text show.

A third table compares geometry: where zgx's layout puts things against where Chrome's does, in device pixels. Elements given an id in both are measured, with Chrome's from the page opened at `#geometry` and `--dump-dom`:

- boxes: each edge of an element's box (`Scene::bounds` against `getBoundingClientRect`).
- lines: each text line's baseline (`Scene::text_baseline` at the line's start against the line's characters' top plus the font's ascent, which an empty inline-block measures).
- glyphs: each character's left edge (the line's carets against a `Range` over the character).

Each gives the largest offset, the mean offset, and how many are more than half a pixel off out of how many were measured. A line missing on one side counts as off without bound. `report.json` holds all three tables by scene and category for each scale.

A scene can act on its views once they are mounted and laid out, before anything is drawn or measured (`Scene::after_mount`): in zgx, a function given the `Ui` and the views' handle, which finds them by id; in Chrome, a script at the end of the page's body. This is how a field is focused or its text selected. `field_caret` focuses a field with its caret after its text, `field_caret_start` with it before.

Scrollbar scenes compare overlay scrollbars as they show once their view scrolls. macOS hides both zgx's and Chrome's at rest, so they show only after a scroll. In zgx, a wheel scroll shows them; in Chrome, a script sets each view's offset. Chrome's fade out once their view stops, so the page scrolls at 1.9 s of the run's 2 s of virtual time, while they show in full. Chrome runs without `--hide-scrollbars`; the page itself never scrolls. zgx draws these scenes in its light theme, as the pages are in Chrome's light colour scheme.

Over a scroller's own background, Chrome picks the thumb from that colour's HSL lightness: white at half when the lightness is at most a half, otherwise black at half. zgx's own thumb does the same unless an app's theme sets the thumb's colour, and GNOME's and Windows' (the system's text at some alpha) take the ground's light or dark side at their own alpha. `scrollbars_on_dark` checks it.

On Linux, Chrome draws its classic scrollbar, always shown, 15 px across, with arrows on a grey track. zgx draws GNOME's overlay indicator, as GNOME's own apps do. `scrollbars_overlay` and `scrollbars_on_dark` show the difference there (2.55 and 21.06 at 1x), and it is kept on purpose.

`group_effect_order`'s `contrast(3)` cell differs on purpose too. zgx applies brightness, contrast and saturate to each child as it draws, with no layer, so a button's hover brightness costs none. A contrast past 1 then clamps each child's colours apart, where Chrome's clamps the group's: they differ only where translucent children overlap (there, (51, 34, 204) against Chrome's (0, 6, 255)).

The apps scenes (`chrome_parity/apps.rs`) are whole screens as apps build them: a chat (a transcript of markdown's parts scrolled to its end, a composer), a settings form, a dashboard (a grid of cards, bars, a table whose names truncate), a code editor (tabs, a gutter, coloured tokens scrolled three lines down, a status bar) and a mail client (a sidebar beside a list whose subjects truncate and previews clamp to two lines). Each element is built once as its view and its HTML at the same time, so the twins can't drift. Together they found what each look alone didn't: a scroll view mounted with an offset started at the top (its offset now waits for its first layout to be clamped). On macOS they are within half a level of Chrome at 1x and 2x, and their geometry within half a pixel, but for two differences. (A box with no width that wraps its text is as wide as its widest line in zgx, by design, tighter than CSS can make it, so `app_chat`'s question asks for CSS's width, `w_calc(fit-content)`.) Glyphs neither font has, taken from each side's fallback font (`▾`, `✓`), differ in width by a point or two on macOS. At 2x, a 22-point figure on a 28-point line sits a device pixel below Chrome's. On Linux their geometry is the same, and their pixels differ from Chrome's as much as the text scenes' do, from text drawn on whole pixels.

SVG edges differ from Chrome's by a step of coverage, on Linux 0.59 and 0.49 at 1x in `svg_icons` and `svg_shapes`; on macOS that is within Chrome's own noise. zgx rasterizes SVG with resvg and tiny-skia, whose anti-aliasing samples four sub-scanlines a pixel, so an edge's slightest coverage is lost. Chrome's Skia computes coverage analytically and keeps it. Matching it would take an analytic rasterizer.

The controls scenes compare zgx's controls with the same controls written in CSS (`chrome_parity/controls.rs`), not with Chrome's own: Chrome draws default checkboxes, radios, range inputs and selects in its own design, not the platform's, while zgx draws them from its theme. So `controls_toggles`, `controls_range` and `controls_select` give Chrome `appearance: none` controls drawn as zgx draws them, from the light theme's tokens: a 16 px box or circle with a 1 px border and the checkmark's path or the radio's dot, a square thumb over a rail on a filled panel, and the select's filled button with its `⌄` at the end. On macOS they are within Chrome's own noise at 1x and 2x, their geometry exact. At 1.25x the slider differs by 0.90: zgx adds its rail, fill and thumb's translations after snapping the slider's box, so each lands a device pixel from where Blink snaps the same edges. Fields and buttons have no look of their own in either, so `controls_fields` and `controls_buttons` style both alike and match.

`chrome_parity/coverage.rs` covers CSS that the other scenes leave out. In CI's Linux image, at 1x, 1.5x and 2x:

- `text_shadows_wrapped`: text shadows on wrapped, heavy and light-on-dark text, with several shadows each. 0.17, 0.97 and 0.11. At 1.5x every shadow is offset by a fraction of a device pixel, which #3315 leaves as its follow-up.
- `clip_rounded_nested`: rounded `overflow: hidden` inside rounded clips and inside a thick border, with uneven corners. 0.05, 0.17 and 0.01.
- `layout_rtl`: rows, spreads and columns laid out right to left, with a left-to-right box inside one. 0.02, 0.02 and 0.01.
- `layout_wrap`: wrapped flex rows of chips and of growing tiles, and `aspect-ratio`. 0.01 at each scale.
- `text_ellipsis`: ellipses in centred, right-aligned, right-to-left and clamped text. 3.1 to 3.4.

A line cut by its ellipsis is set from its start, as CSS sets an overflowing line. That took `text_ellipsis` down from 5.8. What remains is left-to-right text in a right-to-left box: Chrome cuts it at its visual end (the left) and shows its last words, while zgx keeps its first words.

```sh
cargo build -p zgx-gpu --example chrome_parity
python3 scripts/parity/run.py --chrome <chrome-headless-shell> [--out DIR]
```

The web target runs the same scenes. `crates/zgx-dom/bench/build.sh parity DIR` builds zgx-dom's `parity` example, the scenes' views as one wasm module, and `run.py --dom DIR` mounts each scene in its page in place of the HTML, screenshots it the same way and adds two tables. One compares zgx-dom against Chrome's HTML, the other against zgx: an app is to look the same on the web as natively. On macOS 26 (Chrome for Testing 157), every scene but three matched Chrome's HTML exactly (0.00), when those three controls' HTML still drew Chrome's own design. Those three matched zgx instead: `controls_toggles` 0.29, `controls_range` 1.03 and `controls_select` 2.61 at 1x, the select's being its text's antialiasing. Before, the web showed the browser's own checkbox, range and focus outline, nothing for a select, and an unsupported placeholder for SVG (`crates/zgx-dom/tests/native_look.rs`).

Compare zgx with Chrome on the same OS. Chrome draws text and edges differently on each OS, so one OS's Chrome is no reference for another. Chrome's GPU raster runs on ANGLE: Metal on macOS, GL on Linux, Chrome's default there. Headless Chrome on Linux falls back to software raster without those flags. On Ubuntu 23.10 and later, AppArmor leaves an unpacked Chrome without a sandbox, so the script passes `--no-sandbox` on Linux. It loads only the pages the script writes. On Linux, Chrome hints fonts as the machine's fontconfig says for sans-serif (`--font-render-hinting`), as a desktop Chrome follows it. The headless shell otherwise hints fully, and Blink puts glyphs on whole pixels only where hinting is full: with fontconfig's default, slight hinting, a desktop Chrome places them at fractions of a pixel, as zgx does. The report's first lines name the hinting. Chrome there also draws its text greyscale (`--disable-lcd-text`): where fontconfig names the screen's subpixel order, a desktop Chrome antialiases text in LCD subpixels, a rendering mode zgx doesn't have, so its text is compared with Chrome's greyscale text. The report names the adapter zgx drew on. On macOS, zgx draws text as heavy as AppKit's (font smoothing, `text::set_font_smoothing`): 17% more coverage than unsmoothed in black and 30% in white. Chrome draws without smoothing. That weight is a deliberate difference, the native look, not a gap, so the harness draws zgx's text unsmoothed to compare the rest. Smoothed, the text scenes' mean difference is 0.4 to 1.6 higher at 1x and 0.6 to 2.1 higher at 2x. Colour emoji are a known difference at 1x and 1.25x on macOS. Apple Color Emoji grows past its size at small sizes: Core Text gives it 15 px of advance at 12 px, 20 at 16, 22 at 20 and its own size from 25 px. Chrome asks Core Text at the device pixel size it lays text out in, so its emoji grow at 1x and not at 2x. zgx lays text out at its logical size at every scale, so it matches Chrome at 2x, every Retina Mac, and draws small emoji at their own size at 1x and 1.25x. `guard.py` neither checks nor blesses `text_emoji` and `text_emoji_sizes` at those scales on macOS (`KNOWN`). Repeated runs on one machine give identical numbers. On Windows the table runs on GitHub's `windows-latest` runner (`.github/workflows/chrome-parity-windows.yml`, dispatched by hand), at 1x, 1.5x and 2x: zgx draws on WARP (D3D12), Chrome's GPU raster on ANGLE's D3D11, its text greyscale (`--disable-lcd-text`; ClearType is Chrome's default there). zgx draws Windows glyphs through DirectWrite as Chrome's Skia does for greyscale text: ClearType coverage averaged over each pixel's subpixels, grid fitting on, then Skia's contrast table for the text colour's luminance class. Its text scenes then sit at Chrome's own noise (paragraph_wrap and line_height_normal 0.00% of pixels more than 2 apart at 1.5x and 2x); with swash's glyphs they were 4 to 12% apart. A character the text's families lack falls back as Blink's Windows table has it (`direct_write_fallback`), which takes text_scripts_mixed from 8.1 to 2.9. Chrome also first tries its standard font for the page's language: Times New Roman for Latin, which has Hebrew and Arabic. zgx doesn't, as on macOS, because a sans face's missing character would draw in a serif. With it, text_scripts_mixed would be 0.02 and text_bidi 0.05 to 0.20 (1.4 to 1.6 without). The table and its pictures are the run's artifact. Nothing the harness writes is committed: no pictures and no Chrome.

### The DOM target against the same pages

`scripts/parity/dom.py` measures zgx-dom against the same reference pages. Each scene's view is mounted as a page of its own by the `dom_parity` example (`crates/zgx-dom/examples/dom_parity.rs`, which takes the scenes from `chrome_parity.rs`), served over HTTP to the same headless shell and screenshotted the same way. There, Chrome draws both sides, so a gap is zgx-dom's CSS mapping or a difference zgx keeps on purpose. The report gives the table for the DOM and, beside it, the table for the GPU renderer, both against Chrome (`dom-report.txt` and `dom-report.json`).

```sh
cargo build -p zgx-gpu --example chrome_parity
cargo build -p zgx-dom --target wasm32-unknown-unknown --release --example dom_parity
WASM_BINDGEN=<wasm-bindgen 0.2.127> python3 scripts/parity/dom.py --chrome <chrome-headless-shell> [--out DIR] [--scales 1,1.25,2] [--only NAME]
```

On macOS 26 (M5), with Chrome 158 drawing both pages in desktop Chrome's generic families (as `run.py` does, through `cdp.py`), the mean over the 89 scenes is 0.19 at 1x, 0.22 at 1.25x and 0.20 at 2x, beside the GPU renderer's 0.86, 0.96 and 0.74. 82 scenes are under 0.05 at every scale. What is left is mostly text, in two kinds of difference:
- zgx breaks a word longer than its line, which Chrome lets overflow (`text_long_words`);
- zgx has no `text-align: justify` (`text_justify`).

zgx-dom ends a text's families in `sans-serif`, as zgx falls back from a family to sans faces, never to the browser's standard serif. Chrome's sans-serif on macOS is Helvetica, the face Core Text gives the GPU renderer for Greek a Geist line lacks (`text_scripts_mixed`).

### The parity guard in CI

CI's linux-gpu job runs the harness on lavapipe against Chrome's headless shell (the version in `scripts/parity/chrome-version`, fetched from Chrome for Testing), in GPU raster as Chrome draws on screen: ANGLE on SwiftShader, whose edges are within 4 levels of Chrome's on a real GPU. `run.py` stops if Chrome draws its probe in software raster instead, which it did silently when asked for ANGLE on GL without a GPU (`--raster cpu` compares with software raster). It runs when a change touches what the scenes draw through (`crates/zgx`, `crates/zgx-gpu`, `crates/zgx-text`, `vendor`, `Cargo.lock`, the harness, the Linux CI image or the workflow), and on every push to main (`parity` in `.github/ci/plan.py`). It runs without the software-raster pass (`run.py --skip-noise`). `scripts/parity/guard.py check` then compares every scene's numbers with `scripts/parity/baseline-linux.json`: the mean, >2/255 and edges of the pixels, and the largest and mean offset of boxes, lines and glyphs. The check fails when a number moves past its tolerance either way. A worse number is a regression. A better one is a gain to bless, so the next regression is measured from it. A scene that is new or gone also fails the check. The job summary and `::error` lines name each scene, its number and the baseline. The `parity-diff` artifact holds the report, each moved scene's zgx and Chrome pictures, and a picture of where they differ, four times as bright. While `ZGX_PARITY_ENFORCE` (linux-gpu's env in `.github/workflows/ci.yml`) is `"false"`, a moved scene doesn't fail the job: the guard reports it the same way, with warnings, and the artifact is uploaded. It stays off until the wave of look changes in flight has landed and the baseline is blessed again from main.

In the CI image, runs give byte-identical reports, and a run takes about 25 seconds after the build. A scene's tolerance is twice the spread of the runs it was blessed from, at least 0.02 for the mean, 0.05 for the others and Chrome's own noise floor for the mean. A change that moves a scene on purpose blesses the baseline in the same PR. Bless from several runs of the CI image: on dev's ubuntu:26.04 rig or from the artifacts of a CI run.

```sh
python3 scripts/parity/run.py --skip-noise --chrome <chrome-headless-shell> --out /tmp/p1   # and /tmp/p2, ...
python3 scripts/parity/guard.py bless scripts/parity/baseline-linux.json /tmp/p1 /tmp/p2 /tmp/p3
python3 scripts/parity/guard.py check scripts/parity/baseline-linux.json /tmp/p1
```

## Text in every script

Real text, shaped in each system's own fonts, as an editor shows, walks, selects and deletes it. [`text_scripts.rs`](../crates/zgx-gpu/tests/text_scripts.rs) runs in every platform's CI job, beside `editor_selection.rs`. The [probe](platform-validation/text-scripts/app.luau) is the same text in a real window (`zgx-run --inspect`), its marks row selected with `zgx inspect drag`. The captures are below.

| Check | macOS 26 (Apple silicon) | Linux (Xvfb, llvmpipe) | Windows 11 (WING-PC) |
| --- | --- | --- | --- |
| ZWJ, flag, tag-flag, keycap and skin-tone emoji: one glyph each | Pass (Apple Color Emoji) | Pass with Noto Color Emoji; a box per code point without an emoji font | Pass (Segoe UI Emoji); the keycap only since this change, as it drew in black from Segoe UI before (a control without the fix fails the test on that font). Country and England's flags draw as letters and a black flag, as in Windows' own apps: Segoe UI Emoji has no flags |
| The same emoji: a click never puts the caret inside one; the arrows, Shift+arrow, Backspace and Delete take each whole; side-by-side flags stay apart | Pass | Pass | Pass |
| A click in mixed-direction text (Hebrew, Arabic, numbers inside them, brackets) puts the caret at the nearest place a caret can be | Pass | Pass | Pass |
| The arrows walk that text in the order it shows, stopping at every place, including after a number that ends a right-to-left run (fixed in this change) | Pass | Pass | Pass |
| A selection in that text is one logical range; its pieces never overlap and are as wide as the characters they hold | Pass | Pass | Pass |
| Combining marks (decomposed Latin, Vietnamese, Hebrew points, Devanagari, Thai): the caret stops only between graphemes; a word selects in one rounded piece, its marks inside | Pass, in the window too | Pass, in the window too | Pass; the window's selection wasn't captured (a system notification held the foreground) |
| Backspace after a mark: the platform's rule (macOS: an accent with its letter, one mark at a time in Hebrew to Thai; elsewhere one code point, emoji whole); Delete takes the grapheme | Pass | Pass | Pass |
| Chinese and Japanese: no line starts with closing punctuation, small kana, `々` or `ー`, and none ends with opening punctuation, from 5 em wide | Pass, in the window too | Pass with Noto Sans CJK, in the window too | Pass, in the window too |
| A Japanese line's kanji come from its kana's font, not the system language's Chinese one (fixed in this change: macOS drew them in Arial Unicode MS, Windows in Microsoft YaHei UI); a Chinese line's stay Chinese | Pass | Pass with Noto Sans CJK | Pass; the window wasn't captured (a system notification held the foreground) |
| Chinese text takes the system's Chinese face in each Chinese (`chinese_text_on_macos_takes_the_systems_chinese_face_in_each_chinese`) | Pass: PingFang SC, TC and HK; on macOS 26.4 their shapes are only in Apple's `hvgl` table (FontServices' Reserved `PingFangUI.ttc`), which Core Text draws (`core_text_glyphs`); elsewhere such a face is passed by for Heiti SC or TC (Arial Unicode MS before 22fb994f7, PingFang drawn blank from it to 0.1.7) | Not run: macOS only (Noto Sans CJK SC, TC, HK by the locale) | Not run: macOS only (Microsoft YaHei UI, JhengHei UI, MingLiU_HKSCS) |
| Chinese text on macOS draws: simplified and traditional light more pixels than Latin of as many characters (`chinese_text_on_macos_draws`) | Pass on macOS 26.4 (it fails with PingFang's `hvgl`-only faces taken, as 0.1.7 took them) | Not run: macOS only | Not run: macOS only |
| A glyph drawn through Core Text (for faces swash can't draw) matches swash's of the same unhinted glyph: from 18 px coverage within 15% of its ink, ink within 3% and placed within 0.1 px, at subpixel offsets; at 13 px placed within half a pixel and ink within 12% (`core_text_glyphs`) | Pass on macOS 26.4 (fails with the subpixel offset dropped) | Not run: macOS only | Not run: macOS only |
| A text's `lang` decides its Han characters' fonts: a Chinese quote in a Japanese app takes a traditional Chinese face, over the app's language and a line's kana, and a span's over its paragraph's (`a_texts_lang_decides_its_han_fonts_over_its_kana_and_its_paragraphs`) | Pass (PingFang TC) | Pass with Noto Sans CJK; skipped on CI's runner, which has no traditional Chinese font | Pass on WING-PC (Microsoft JhengHei; without the Chinese lists, simplified Microsoft YaHei UI) |
| Simplified Chinese after Japanese (车, 见 after kana, which the Japanese faces lack) takes a Chinese face, and no search of every face (`simplified_han_after_kana_takes_a_chinese_face`) | Pass (PingFang SC); without the Chinese list after the Japanese, 车 and 见 drew in Arial Unicode MS | Not run: macOS only; the next row covers it | Not run: macOS only; the next row covers it |
| The same in three fonts of the test's own (`fonts/make_kana_han.py`), with a face holding everything first in line for a search (`a_kana_runs_han_takes_the_chinese_list_on_every_platform`) | Pass; without the Chinese list, 车 and 见 drew in that face | Runs in CI's job | Runs in CI's job |

The fonts are the systems' own (but for the last row's, made for it): Apple's on macOS, and Windows' on WING-PC. Linux has whatever its distribution installs: CI's runner has DejaVu and Droid Sans Fallback, with no color emoji font. The Linux window above used Ubuntu 24.04's Noto Color Emoji, Noto Sans CJK and Noto Sans (Hebrew, Arabic, Devanagari, Thai), loaded from a private `XDG_DATA_HOME`. The same tests also pass with DejaVu alone, where emoji and CJK draw as boxes.

Narrower than 5 em, a run that may not break (a closing mark, an opening quote and the characters held to them) can be wider than the line. The line then breaks inside it, as text that can't fit must, and a `“` can end it.

[macOS](platform-validation/text-scripts/macos.png) · [Linux](platform-validation/text-scripts/linux.png) · [Windows](platform-validation/text-scripts/windows.png) (WING-PC's `PrintWindow` capture, as `zgx inspect snapshot` captures only macOS windows; the marks row unselected).

Autocorrect and smart punctuation (`View::autocorrect`, `smart_punctuation`) go through macOS's `NSSpellChecker`. Windows' spelling service (`ISpellChecker`, en-US) has no corrections of its own, giving no replacement for "teh" on WING-PC, and no smart quotes or dashes, so both options change nothing on Windows and Linux.

## Unverified platform behavior

Real macOS windows, Metal presentation, the native clipboard (Unicode exchange with TextEdit), dead-key composition and the accessibility tree and actions are observed on an Apple M5 Max in the [Mac continuation packet](platform-validation/macos-continuation/README.md), and the macOS suite records hardware-GPU throughput and energy (`docs/results/suite-macos-*`: GPU Mcycles per second, GPU system watts). Still unvalidated: macOS candidate (Pinyin) input and a complete VoiceOver usability audit. Transparent-window composition is checked on X11, Wayland and macOS ([below](#native-macos-transparent-window-composition)). Native X11 alpha composition now passes under the owned picom setup recorded below. A private live Linux AT-SPI client now validates text, actions, state changes and accessibility reactivation. Orca end-user usability remains unvalidated; bus-client checks do not establish the complete screen-reader experience. Native IBus/libpinyin composition, cancellation, focus changes and candidate placement now pass on X11, and Wayland text-input-v3 composition passes a paced Sway/Fcitx5 smoke and a burst one ([below](#real-wayland-input-method-composition)). macOS candidate input is unvalidated.

zgx-audio's AAC (the `aac` feature) decodes through the platform's own decoder, and only macOS's (AudioToolbox) is implemented and tested, on an Apple M-series Mac. On Windows and Linux an AAC source returns an error saying AAC isn't supported on that platform. Windows' Media Foundation decoder is planned for the Windows lane to build and test; Linux has no platform AAC decoder. WAV, Ogg Vorbis, Ogg Opus and MP3 are decoded in Rust on every platform.

Use a real display and equivalent hardware renderer configurations for performance conclusions. In llvmpipe measurements, process CPU includes CPU execution of GPU shaders and driver allocations can dominate RSS. Keep these results distinct from hardware-backed measurements and from core microbenchmarks.

The surface/focus lifecycle changes also pass a fresh full native smoke run: X11 at 1.5× and 2× and Wayland presentation/multiwindow lifecycle. Its separate [result inventory](platform-validation/lifecycle/results.json) and screenshots preserve the earlier platform evidence. That historical Wayland run had no input seat; the newer nested-seat run below covers input separately.

The declarative [form example](../crates/zgx-desktop/examples/form.rs) passes native X11 pointer focus, selection replacement, cross-editor clipboard, Tab focus, multiline entry, disabled editing and reactive/native resize via `scripts/form_smoke.py`. Its [model report](platform-validation/form/form.log) and [screenshot](platform-validation/form/form.png) are retained. GPU editor tests compare incremental and full frames after font changes, selection, text replacement and shrink/grow cycles; they also check glyph/caret colors and scroll restoration.

The public component virtual list has bounded-work tests on 100,000 rows, keyed state/index retention, resize and count clamping, constructor failure cleanup, wheel chaining and zero-layout scrolling within the same range. Numeric tests cover extreme counts and finite output geometry; observer tests cover reentrant mounting and removal during size notification. GPU tests verify padded viewport clipping and incremental/full equality across large scroll offsets and allocation changes.

The component workload native debug smoke runs all four modes successfully and visually verifies +, = and done controls. [Reports](platform-validation/component-workload/results.json) and [screenshot](platform-validation/component-workload/idle-done.png) are preserved. Debug llvmpipe delivered 179 scroll ticks and 57–59 streaming ticks in three seconds; this is correctness evidence, not release performance evidence. Existing benchmark numbers still describe the earlier direct-scene adapter.

A fresh [normalized public-component release comparison](results/component-comparison/README.md) completed all 24 runs. Its 3,395 raw samples, 70-file source archive and frozen binary hashes were audited. Active runs delivered 594–599 updates per ten seconds; all zgx active runs delivered 599. The series shows lower sampled active CPU for zgx than both references on llvmpipe, while GPUI has lower RSS. Native screenshots of the same seeded workload were inspected. These are software-GPU measurements, not hardware or macOS performance evidence.

Dynamic native window controls pass title, client resize, minimization/restoration, maximization and visibility checks on X11/Openbox; [external state observations](platform-validation/window-controls-x11.json) supplement the example's viewport assertions. Pending/suspended request-state unit tests do not replace native OS suspension validation. Five allocation-feedback regressions cover oscillation, growth, reentrant preparation, panic cleanup and recovery; fallible native frame/input preparation reports errors rather than hanging.

A [same-binary backend-initialization ablation](results/component-memory/README.md) found approximately 22 MiB less idle RSS and 49 fewer threads with Vulkan-only than Vulkan-plus-GL initialization on llvmpipe. The default now enables primary backends and honors wgpu environment overrides. On Linux, GL is made only where Vulkan finds no driver, so that cost is never paid beside Vulkan: `gl_fallback_smoke.py` checks that a Vulkan process maps no GL driver, and that with none the gallery draws the same pixels through Mesa's GL. GL adds 643 KB to a stripped release gallery on Linux (19,058,776 against 18,415,184 bytes) and is not built elsewhere. This is separate from the earlier frozen comparison and does not update its active-workload CPU/RSS numbers.

The primary-backend build passes a fresh native X11 1.5×/2× input/resize smoke and Wayland presentation/multiwindow smoke; [artifacts](platform-validation/primary-backend/results.json) preserve those runs. That historical Wayland run used a headless compositor without an input seat.

Rendering now stops before layout preparation/scene flushing for native-confirmed hidden, minimized, occluded or zero-sized surfaces. Unit tests preserve queued damage, cancel retry deadlines and prevent redraw requests from overriding native occlusion. The [hidden-update native regression](platform-validation/hidden-updates/results.json) verifies unmapped X11 states, 40 model updates and 42,000 expected latest-state pixels after both show and restore. A 100,000-node-replacement core regression bounds stale dirty generations without any frame flush, preventing hidden virtual-list churn from growing the queue indefinitely. X11 minimized-property roundtrips are skipped for focused and already-hidden windows. A window made hidden (`WindowOptions::visible`) is checked by `hidden_window_x11_smoke.py`: not mapped before it shows, and from its mapping to its first frame its theme's background on screen, never black (without the background set, a run catches black); `hidden_window_probe.py` checks macOS, where it appears drawn.

Keyed constructor recovery regressions cover both public components and low-level scopes: a late failure after an earlier new child has mounted releases all staged subscriptions/resources, preserves the original child order/identity/local state and permits successful retry. The complete workspace passes 214 tests, 15 doctests, strict Clippy, formatting and macOS ARM64 all-target cross-check after this change.

Declarative checkboxes share fluent styles and inherited typography with other components, including indicators that expand for large fonts. Four component regressions cover input, model/semantics synchronization, disabled state styles, cleanup and sizing. An AccessKit consumer regression verifies checked-state updates, disabled activation rejection and unmount cleanup. The [native checkbox example](../crates/zgx-desktop/examples/checkbox.rs) passes label clicks, Space activation, disabled behavior and external writes under an owned Xvfb window; [results and screenshot](platform-validation/checkbox/result.json) accompany `scripts/checkbox_smoke.py`. Linux CI runs this smoke. Reusable `Styled::apply`, `when` and `when_some` transformations preserve sparse patches; dynamic signal styles continue to use `reactive_style`.

Declarative sliders use allocated content dimensions and padding for thumb/rail drawing and pointer mapping. Four component tests cover resize, capture, keyboard, extreme finite ranges, external normalization, initial/reactive disabled semantics, inherited colors and cleanup. An AccessKit consumer verifies range/value/action updates; GPU readback compares partial/full frames after value, width and color changes. The [native slider run](platform-validation/slider/result.json) validates drag, Home/End/arrows, reactive width, disabled suppression and external values via `scripts/slider_smoke.py`; Linux CI runs this check. Legacy slider and progress geometry also responds to allocation changes, with two regressions. The integrated run passes 228 tests, 17 doctests, formatting, strict Clippy and macOS ARM64 all-target cross-check.

Declarative `progress` uses a clipped translated fill: value-only updates and slider value changes perform zero layout work. Core tests cover normalization, idle equality, resize, disposal and semantics. GPU readback verifies exact fill area, padding exclusion, and partial/full repaint equality across endpoints and resizing. An AccessKit consumer checks the read-only numeric role and live values. Native [progress evidence](platform-validation/progress/result.json) covers seven states with exact pixel assertions; slider smoke is rerun after its fill optimization. The workspace passes 233 tests and 18 doctests, strict Clippy, formatting and macOS ARM64 cross-check.

Declarative `image` and `image_signal` retain decoded image sources under fluent decorated roots. Tests cover intrinsic growth/shrink, allocated sizing, constraints, padding, source identity, cleanup and invalid children. Same-dimension image replacement invalidates paint without layout; GPU readback verifies exact content pixels and damage reconstruction across source and size changes. An AccessKit consumer checks image descriptions/bounds/removal. The [native image run](platform-validation/images/result.json) verifies five stages with exact content/padding pixels and is wired into Linux CI. The full workspace passes 240 tests and 19 doctests, strict Clippy, formatting and macOS ARM64 cross-check.

Ordinary `scroll(offset)` components measure retained child extents, clamp on content/viewport changes, and translate without layout for offset-only changes. Four component regressions cover dynamic extents, nested wheel routing, state retention, disabled state and cleanup. Initial disabled virtual-list semantics now survive styling. Native accessibility exposes page-up/down actions routed through scrolling input, with page/clamp/disabled tests and an AccessKit consumer. GPU differential checks and [native scroll pixel evidence](platform-validation/scroll/result.json) validate padded clipping and resize/shrink updates. Linux CI includes the scroll smoke. The integrated suite passes 248 tests and 20 doctests, formatting, strict Clippy and macOS ARM64 cross-check.

Ordinary scroll focus reveal handles Tab/direct/native focus transitions, nested viewports, batched model transactions, oversized targets, redirected focus and cleanup. Manual scrolling does not continuously reveal the current focus. GPU damage comparison verifies actual newly visible control pixels without relayout; AccessKit consumer checks updated descendant bounds/focus. The [native focus-scroll smoke](platform-validation/focus-scroll/result.json) checks Tab, Shift-Tab and unchanged focus after manual wheel scrolling. Linux CI includes this smoke. Integrated validation passes 255 tests, 20 doctests, strict Clippy, formatting and macOS ARM64 cross-check.

Horizontal `scroll_x` shares retained scrolling and focus reveal with the vertical component, but uses row layout and horizontal wheel deltas. Mixed-axis nested tests cover wheel routing, batched focus, extents and resizing. `ScrollAxis` metadata exposes only applicable native page actions; tests reject wrong-axis requests and respect disabled input. GPU tests compare partial/full repaint and padded clipping. Native [horizontal-scroll evidence](platform-validation/horizontal-scroll/result.json) covers wheel buttons, Tab/Shift-Tab, manual-scroll persistence and resize clamping; Linux CI runs this smoke. Integrated validation passes 262 tests, 21 doctests, strict Clippy, formatting and macOS ARM64 cross-check.

Opt-in overlay scrollbars cover ordinary vertical/horizontal views and virtual lists. Four integration tests verify paging, captured drag/resize/cancel, keyboard/numeric actions, content click-through, hidden lifecycle and virtual extents. GPU readback checks exact thumb pixels, zero-layout offset changes and clearing on shrink. An AccessKit consumer verifies orientation, numeric actions, focus, hide/restore and disabled ancestors. Native [scrollbar evidence](platform-validation/scrollbars/result.json) exercises track clicks, captured drags, Home/End/PageUp/PageDown, horizontal drag and overflow removal; it exposed the now-fixed explicit pointer-focus requirement. Linux CI includes this smoke. Integrated validation passes 268 tests, 21 doctests, strict Clippy, formatting and macOS ARM64 cross-check.

Opt-in virtual-list keyboard navigation mounts and focuses endpoint/page/neighbor rows without scanning intervening keys. Four component regressions cover million-row bounds, batching, keyed focus, removal fallback, child control keys and cleanup. GPU tests verify focused opaque-row pixels and damage; an AccessKit consumer verifies one-based set position, total size and shrink fallback. Native [million-row evidence](platform-validation/virtual-keyboard/result.json) reports 6–7 live rows and 19 total builds over four navigation actions. Linux CI includes the smoke. Final integrated validation passes 275 tests, 22 doctests, formatting, strict Clippy and macOS ARM64 cross-check.

An earlier parallel GPU test process exited with SIGSEGV without a stack. Targeted 24-worker device-lifecycle stress subsequently reproduced a loader fault matching an upstream Vulkan-Loader race. The same binary passed three 240-lifecycle runs with patched loader 1.4.345, retaining debug and validation defaults. [Stacks, matched runs, source and build provenance](platform-validation/gpu-lifecycle-stress/README.md) are retained. This strongly supports the loader diagnosis for the reproduced crash; it cannot prove the earlier stackless failure identical. Ordinary fixtures serialize resource lifetimes and retain an explicit four-device concurrency test; the larger stress test is opt-in. Application and benchmark settings are unchanged.


Declarative modal and popover portals now use ordinary children, fluent panel styles,
lexical providers/slots and logical-owner disposal. Absolute layout excludes portals
from surrounding flow; world-bounds observation tracks anchor translations without
relayout. Tests cover nested/sibling focus scopes, non-LIFO removal, reentrant blur
unmounting, open-tree replacement, disabled logical ancestors, virtual-row disposal,
and constructor failures. GPU partial/full readback agrees through open/close and
clipped-anchor movement; native AccessKit consumers verify modal metadata and focus.
[Eleven native X11 stages](platform-validation/overlays/README.md) cover placement,
resize flipping, Tab containment, nested popups and dismissal. The final integrated
check logs are retained with that evidence. Closed panels keep their subscriptions;
this is not a claim that all hidden-subtree computation is suspended.


Standard Edit items (Copy, Cut, Paste, Select All, Undo, Redo) in zgx's menu
bar outside macOS do what their shortcut does to the focused editor and, with
nothing to take them, reach the app as their action: on X11, the
`standard_menu_items` example chooses Edit → Copy and an ordinary item through
`WindowHandle::dispatch_menu_action` and hears `[standard:copy, control]`
(`standard-menu-items` in `linux_smokes.py`). On macOS they stay AppKit's.

A menu shortcut acts before the input that came after it: on X11, the
`shortcut_order` example's Ctrl+G (a menu item's key, taken by the window's
keymap) moves the caret to the other field, and twenty times a letter sent to the
server with no gap after Ctrl+G lands in the field it moved to, not the one it
left (`shortcut-order` in `linux_smokes.py`). On macOS, a native menu item
chosen by its key is carried out before the next window event the same way;
no probe covers it.

Declarative menus now expose accessible menu/item roles, trigger popup/expanded
state, retained component/keyed items, disabled-item skipping, bounded Unicode
prefix search, arrow/Home/End navigation, Escape and Tab exit. Actions close the
menu chain before invoking application callbacks. Automatic overflow preserves
intrinsic sizing and shrinking; focus reveal and wheel scrolling translate retained
content without layout work. Reactive content spacing, partial/full GPU pixels,
AccessKit consumers and [ten native X11 stages](platform-validation/menus/README.md)
pass. Dedicated submenu triggers, side placement and Right/Left navigation are now
implemented and validated below. Native macOS/hardware GPU validation is still separate.


Cascading submenus now own full-width triggers with decorative chevrons, child
panels and focus scopes. Right/Left, Enter, Escape, sibling switching, disabled
ancestry, keyed removal and reentrant disposal have regression coverage. Pointer
handoff routes a single gesture only to an eligible ancestor menu; outside clicks
close the chain without activating background controls. Logical accessibility
parentage keeps portal menus in their parent menu's native tree while preserving
physical bounds/clipping and rejecting cyclic/stale parent overrides. A GPU
partial/full repaint regression and [twelve native X11 stages](platform-validation/submenus/README.md)
pass; compositor-only anchor movement flips the child without layout work.

Native Wayland input now passes through an owned nested Weston seat. The
[protocol/model evidence](platform-validation/wayland-input/README.md) verifies
pointer focus, keyboard selection, Tab, multiline input, disabled controls,
reactive width, actual output resize and clipboard transfer between editors.
The client has no `DISPLAY`, and clipboard assertions require standard Wayland
selection/send/receive traffic. Clipboard backend selection follows the actual
native display; the Wayland worker retains the connection for its lifetime.
This is software-compositor evidence, not physical-seat or real IME validation.

Public component `.on_event` and `.focusable` hooks pass ordering, disposal,
inherited-disabled and default-cancellation regressions across editing, sliders,
scrollbars, scrolling, menus and virtual navigation. The
[native keyboard regression](platform-validation/event-hooks/README.md) confirms
that prevented printable keys emit no editor text, prevented clipboard shortcuts
do not execute, and ordinary spaces/copy/cut/paste still work. The integrated
workspace passes 349 tests (one opt-in stress test ignored), 25 doctests,
formatting, strict Clippy and the macOS ARM64 cross-check. Native macOS runtime
validation remains outstanding.

Opt-in editor soft wrapping now passes core and actual shaped-text tests for
inherited/reactive styles, resize preservation, pointer placement, visual
Home/End, preferred-column navigation, scrolling, Unicode/bidi and trailing empty
lines. Equal wrapping values and idle preparation produce no layout work or
damage. GPU readback verifies multiple painted lines, selection, visible carets
through resize, IME preedit/commit, wrap toggling and exact incremental/full-frame
agreement. The [native wrapped-editor run](platform-validation/wrapped-editor/README.md)
covers five X11 input/resize stages with preserved model text and selection.
The integrated suite passes 362 tests, 25 doctests, formatting, strict workspace
Clippy and the macOS ARM64 cross-check. These remain software-GPU and X11 runtime
checks; native macOS and live input-method-service validation are separate.

Winit 0.30.13 documents formal application suspension for Android, iOS and Web;
it does not emit equivalent callbacks on Linux/macOS. See the
[upstream lifecycle contract](https://docs.rs/winit/0.30.13/winit/application/trait.ApplicationHandler.html#method.suspended),
also verified in the installed dependency source. zgx's callback teardown and
recreation path is defensive portability support. It does not constitute a native
desktop machine-sleep/wake or real driver-loss test; those remain separate gaps.

Real [IBus/libpinyin XIM input](platform-validation/native-ime/README.md) passes
eight native stages: Chinese preedit, committed text, Escape cancellation,
editor focus-switch cancellation and candidate placement beneath each caret.
The test drives native keys in an owned X11/D-Bus/IBus session and independently
checks model text, displayed preedit and candidate-window geometry. It exposed
and fixed X11's baseline-spot convention; other backends keep rectangle geometry.
Native IME routing now rejects late events while inactive or after the owning
editor changes, with two model-level regressions supplementing native evidence.

[Held-key focus transfer](platform-validation/held-keys/README.md) verifies that
synthetic X11 key presses/releases cannot type or activate controls, while actual
subsequent input works. The held-modifiers probe (`scripts/held_modifiers_smoke.py`)
presses Super and Shift alone with XTEST and checks that `Ui::modifiers` reports each
going down and up. It then holds Super while the window is minimized, and checks that
losing focus clears it. [Live Wayland scaling](platform-validation/dpi-transition/README.md)
checks 1×→2×→1× with native protocol events, fixed physical surface size, correct
logical viewports and caret coordinates, actual pointer edits, and exactly doubled
editor pixels at 2×. The application cannot fall back to X11 in that test.

The [live X11 DPI regression](platform-validation/live-dpi-pointer/README.md)
reproduced stale scale and stationary-pointer routing before the fix. The host
now uses the scale-change event as authoritative for viewport, pointer, wheel,
accessibility, window-size requests and IME conversions. It waits for the native
resize rather than applying a new scale to the old physical size. Only X11's
cached pointer is rescaled; Wayland/macOS surface-local logical coordinates stay
unchanged. Native normal and maximized-window runs pass, including when the
window manager keeps the physical size fixed. Machine sleep, physical monitor
hotplug, real driver loss and native macOS remain separate validation gaps.

This integrated platform revision passes 364 tests (one opt-in stress test
ignored), 25 doctests, formatting, strict workspace Clippy and the macOS ARM64
all-target cross-check. The native scripts are wired into Linux CI; remote CI
execution has not been claimed from these local runs.

Inherited/reactive `.line_height(px)` and `.line_height_normal()` now share a
normalized, hashable font metric across layout, GPU/software rendering and editor
geometry. Tests cover sparse style precedence, component ownership, normal reset,
Unicode wrapping, selection/hit testing, trailing empty lines and idle equality.
The measurement-only fallback uses constant auxiliary memory and the same
placement rules as geometry shaping; its normal pitch now matches the existing
editor convention rather than the former independent approximation.

GPU readback confirms line-height changes reuse rasterized glyphs, preserve model
and selection, and reconstruct the exact full frame after loose/tight/normal
changes. Existing text-box clipping applies to tight outer glyph ink. The
[native four-stage run](platform-validation/line-height/README.md) validates actual
pointer controls and keyboard selection through 24px→42px→12px→normal spacing.
The integrated workspace passes 378 tests (one opt-in stress test ignored),
26 doctests, formatting, strict Clippy and the macOS ARM64 all-target cross-check.


## Bounded editor geometry reuse

The focused editor now shares one bounded layout snapshot across refresh,
selection, scrolling and visual navigation. Six public regressions and ownership,
cache-weight and native GPU tests cover invalidation and disposal. Replacement
shapers refresh caret metrics even when editor bounds remain unchanged. The
[call-count evidence](performance/editor-shaping/README.md) records redundant
shaping removed from unchanged interaction; it is not a CPU-time benchmark.
[Native X11 evidence](platform-validation/editor-shaping/README.md) covers wrapped
resize/editing and inherited line-height changes on an archived 125-input source
snapshot, with both binary hashes retained.


## Percentage sizing and flex allocation

Fluent percentage dimensions now pass core and component regressions for padding,
min/max constraints, sparse pixel/percentage precedence, image sizing, wrapped
editors, indefinite axes and absolute children. Tests cover the definite flex
allocation case even when no size redistribution is needed. A GPU differential
test checks child resize and old-pixel removal. The [native percentage-sizing
record](platform-validation/percent-sizes/README.md) verifies real window resize,
retained text/selection, input placement and panel pixels from frozen sources.


## Inherited letter spacing

Letter spacing now shares normalized font attributes across component inheritance,
measurement, editor geometry, GPU drawing and software rasterization. Tests cover
pixel-to-em conversion, signed tracking, Unicode clusters, selection edges,
wrapping and cache invalidation. A GPU differential test verifies exact pixel
restoration and no new glyph bitmap uploads for integer tracking changes. The
[native X11 record](platform-validation/letter-spacing/README.md) verifies expected
caret/label changes while preserving model and selection on frozen sources.


## Reentrant lifecycle cleanup

A [lifecycle audit](platform-validation/lifecycle-cleanup/README.md) covers repeated
keyed/provider/slot teardown, task completion and destructor reentry, listener
capture disposal, timer/background waker cleanup and retained window factories.
It fixed stale-node and RefCell panics, lock-held waker destruction and clipboard
retention after manager shutdown. The native X11 clipboard regression uses the
archived source and binary, while core probes verify resource release and retained
live-task ownership without requiring a desktop.

A [live Linux AT-SPI run](platform-validation/atspi/README.md) validates ordinary
component controls over a private accessibility bus: readable text and status,
focus, caret and selection, where each character of a field's text shows
(`GetCharacterExtents`: one line, left to right, inside the field, and the
point at a box's middle naming its character, `GetOffsetAtPoint`), buttons,
numeric values, checkbox state, disabled input and fresh-state reactivation, and a canvas named from state (a chart) read as an
image whose name follows the state while a client reads, and is current after a
press made while none did (names from state wait for one, #396). Static labels now use the AccessKit text
value contract; editors publish cached Unicode TextRuns and route selection
actions through guarded core input. The evidence records the pinned bridge
limitations, source hashes, native trees/events and integrated checks. The
bridge is AccessKit's, patched (`vendor/accesskit_unix/ZGX_PATCH.md`) with
AT-SPI's Table and TableCell interfaces and the expandable, expanded and
collapsed states: a data grid reads as a table of all its rows, its cells
with their row, column and header, and a tree item as open or closed
(zgx-desktop's `atspi_tests`).

Sliders, `ui.slider` and an element of the app's own with `role = "slider"`,
reach AT-SPI in CI's `atspi_smoke.py` (the `atspi` example): each a slider
with its value, range and minimum increment (its step), and a value set
through AT-SPI moving it (`ui.slider` to 65, the app's own to 3). Where the
client's libatspi reads it, its value text (`Value.Text`, AT-SPI 2.46, added
in the vendored bridge) is checked too, and follows the set value ("High").
macOS and Windows read the same sliders (Platform coverage).

[Image fitting](platform-validation/image-fit/README.md) now supports local fluent
Fill/Contain/Cover/None/ScaleDown styles with centered padded clipping. Core
checks cover ownership, reactive precedence, intrinsic sizing and idle updates;
GPU differential tests verify crop pixels and zero texture uploads for fit-only
changes. Eight native resize/mode stages pass 6,608 pixel checks, and the
existing image example retains its original behavior.

A [retained rendering/IME audit](platform-validation/retained-audit/README.md)
removes layout work for fully allocated image-source replacements and prevents
transparent subtrees from uploading textures, rendering layers or applying
backdrop blur. Regressions cover hidden oversized resources and reveal/hide
damage. Accessibility cancellation of editor preedit now releases native
keyboard suppression and guards the queued IME restart interval. Delayed
Wayland compositor commits after local reset notifications remain an explicit
pinned-backend limitation.

[Hidden subtree traversal](platform-validation/hidden-traversal/README.md) now
prunes zero-opacity branches before retained-layer bounds and child traversal.
A hidden 8192×8192 descendant no longer makes a visible 24×24 parent fail the
GPU memory budget; its regression uses 2,704 cached layer bytes. Hidden backdrop
filters also stop expanding unrelated visible damage, while hide/reveal repair
and explicit layer-root opacity remain covered by core/GPU tests.

[Effect normalization](platform-validation/effect-normalization/README.md) keeps
NaN opacity and infinite filter lengths out of paint metadata. Normalization
precedes equality and blur tracking, so repeated invalid reactive values add no
scene damage or layout/compositor invalidation. Core/component/GPU checks cover
sparse override removal, fallback pixels and idle render counters.

[Translation normalization](platform-validation/translation-normalization/README.md)
resolves nonfinite coordinates to zero independently before equality, hit testing
and damage calculations. Direct and composed tests establish repeated-write
idleness and sparse override behavior; GPU tests verify restored pixels and
retained isolated-layer reuse without layout or repaint.

[Pointer chord validation](platform-validation/pointer-chords/README.md) fixes
unrelated mouse-button releases interrupting primary editor/slider/scrollbar
drags. Capture now follows its initiating button. Core tests cover cleanup and
activation; real X11 pointer sequences verify continued drag after secondary
release and stable selection/value after primary release.

[Keyboard chord validation](platform-validation/keyboard-chords/README.md)
preserves pending Space/Enter activation through unrelated releases, consumes
matching presses before reentrant callbacks, and aligns active styling with
key ownership. Native X11 checks cover counts, held/released colors, focus-loss
cancellation and prevented activation.

[Disabled interaction lifecycle](platform-validation/disabled-interaction/README.md)
now publishes disability and detaches interactions before callbacks, tolerates
reentrant removal/reenabling/refocus, and prevents stale releases from activating
uncaptured controls. Composed sliders explicitly focus on pointer presses. Core
regressions and native X11 held-key/button/slider checks cover cleanup and recovery.

[Text history limits](platform-validation/history-limits/README.md) remain enforced
when undo/redo transfers follow a limit reduction. Cached payload totals avoid
whole-history scans, and lowering limits trims/shrinks both stacks. Core tests
cover accounting and eviction; a native editor shortcut sequence verifies the
reduced one-entry limit across redo and undo. Budgets apply independently per
stack and exclude entry/container/allocator metadata.

[External-model IME cancellation](platform-validation/external-ime/README.md)
now synchronizes local preedit cancellation with the host, including model
replacement and selection/navigation edits. A real X11/IBus probe replaces the
model without refocusing or switching engines, rejects the old candidate, edits
the replacement normally and commits a fresh Unicode composition. Native empty
preedit followed by Commit remains valid; Wayland protocol-serial limitations
and the distinction from a complete native session epoch remain explicit.
On Wayland (`wayland-external-ime`, `wayland-readonly-ime`: Fcitx5 over
text-input-v3 in Sway on Xvfb) the probe activates Sway's X11 host window
before the app starts, and clicks into the field only once the window's
surface has entered Sway's output. Sway gives a window the keyboard as it
maps it, while its fullscreen transaction still waits for the app's first
frame at the new size; a click in that gap lands on the bare workspace,
which Sway focuses, and the keyboard never comes back (Sway's own trace: the
leave and the deactivating configure, then the surface entering the output
and the pointer's enter, with no client request between). A loaded runner's
slower first frame failed about one run in six so, the app, rightly,
disabling text input. Before typing the probe waits for the app's last
keyboard event to be an enter and its last text-input request an enable.

## Committed editor text normalization

Initial values and external model updates now follow the same CRLF/CR policy as
paste and accessibility replacements; typing and IME commits agree as well.
Canonical-equivalent updates preserve selection, preedit and history without
layout or damage. Construction batching prevents reentrant model observers from
unmounting partially registered editors or declarative trees. Native tests check
model/display agreement, retained nodes, continued input and multiline caret
placement; both IME suites also pass. [Sources, hashes and validation logs](platform-validation/model-text/README.md)
record 489 workspace tests, 29 doctests and the platform checks.

## Read-only editors

Static and reactive read-only policies keep editors focusable/selectable while
blocking user mutations. Core tests cover both editor forms, clipboard methods,
accessibility actions, history preservation, repeated-write idleness and owned
subscription cleanup. AccessKit projection retains selection/focus actions while
removing SetValue. Native X11 clipboard/input tests and isolated real IBus
composition cancellation pass, along with the existing two IME suites.
[Archived source, commands and results](platform-validation/read-only/README.md)
include 497 tests, 29 doctests, Clippy, formatting and the macOS cross-check.
Arbitrary delayed Wayland server commits remain outside this evidence.

On macOS, `scripts/macos_read_only_probe.py` (the `read_only_probe` example)
posts AppKit events to its own window and calls its own text input view: a
click focuses the read-only editor, a letter, Backspace and Return change
nothing, Command-A selects the whole text and an arrow then moves the caret,
and an input method's marked and committed text sent straight to the view
leave no composition and no text (a real input method never gets that far:
winit hands keys to input methods only while IME is allowed, and a read-only
editor disallows it). 10 of 10 pass on an Apple M5 Max (macOS 26.4); with the
editor made editable, 7 fail. Copying is not probed: it would write the
user's pasteboard.

## Initial binding ownership and disposal

Failed initial bindings now clean up their public mount even after an outer
batch or active effect deferred execution beyond the mount call. Regressions
cover exact sibling preservation, conditional/keyed initial children, retained
resources, effect counts and retry. Binding registration precedes callback
execution, and self-disposed effects cannot acquire orphan subscriptions.
Later update failures retain their mounted view; an already replaced document
is not restored after a deferred render failure. [Archived validation](platform-validation/initialization/README.md)
records 509 tests, 29 doctests, strict Clippy, formatting, the macOS cross-check
and successful native editor/model/virtual-list regressions.

## Streaming editor replacement deltas

External text replacements now retain only one changed UTF-8 span in history;
canonical model ingress borrows signal text. Unicode/history/selection/IME tests
pass, including small-byte-budget streaming and full undo/redo roundtrips.
[Integrated validation](platform-validation/editor-deltas/README.md) records
516 tests, 29 doctests, strict Clippy, formatting, the macOS cross-check and three
native editor suites. The [isolated editor benchmark](results/editor-streaming/README.md)
measures median 1,000-update time of 42.65→10.20 ms, live requested allocation
bytes of 4,775,648→1,060,788 and retained undo steps of 7→100 across five runs per
version. These are headless editor measurements, not whole-framework or GPU
performance results.

## Editor refresh text storage

Selection/read-only refreshes now retain paint text and semantic string storage.
Measured allocation regressions prove zero semantic-update allocations for
unchanged or same-sized text, and no document-sized allocation for warmed
selection/policy refreshes of a cache-eligible 32 KiB Unicode document.
AccessKit incremental consumer and live AT-SPI checks preserve full text and
selection; model normalization and native IME suites pass. [Archived validation](platform-validation/editor-refresh/README.md)
records 520 tests, 29 doctests, strict Clippy, formatting and the macOS cross-check.
Cold/over-budget shaping and native AccessKit owner-value copies remain separate
costs; these checks do not establish whole-framework timing or RSS improvements.

## Unchanged accessibility projection reuse

Per-node semantic revisions and cached geometry/children allow unchanged native
nodes to skip value construction. Allocation tests verify that unrelated updates
and idle projection do not copy a 128 KiB editor document. Invalidation coverage
includes ancestry, scaling, logical children, visibility, reconnects, store
replacement and partial semantic mutations on unwind. [Archived validation](platform-validation/accessibility-reuse/README.md)
records 526 tests, 29 doctests, strict Clippy, formatting, the macOS cross-check
and successful live AT-SPI, editor model and native IME suites. Projection still
traverses scene metadata; changed nodes still allocate owned AccessKit values.


## Bounded GPU backdrop reconstruction and declarative effects

GPU blur no longer forces every changed frame to reconstruct the whole target.
Damage expands through connected filter outputs and their integer physical
sampling halos, then replays those regions in paint order. Backdrop copies cover
only the required source region, and horizontal filtering covers only the output
width and vertical sampling halo. Two full-size scratch textures remain retained;
connected filters and conservative scene damage can still cover the full target.
The software reference backend retains its full-frame blur policy.

Six new GPU differential tests cover distant updates, sampled backdrop changes
outside the output clip, overlapping filters, offscreen clipping, fractional DPI,
tiny and capped sigma, and 64 deterministic mutation frames. A cached isolated
layer with root blur matches a fresh redraw after both backdrop mutation and
fractional translation, with one layer cache hit and no layer repaint; translation
also allocates no layer texture. A distant 4×4 update damages **16 pixels** in a
240×160 scene containing blur. This is a work-count assertion, not a GPU timing
or CPU/RSS measurement. Four helper tests include 4,445 sampling-support checks
across seven scales.

The native effects example now uses component children, fluent styles, reactive
effect properties and component-owned animation tasks without application scene
mutation. The owned X11 smoke drives its actual controls, checks visible changes
from blur/fade/opacity, animates with blur enabled, verifies pause stability and
waits for timed close. Model-text editing and image-fit/resize smokes also pass.
The consolidated run passes 536 ordinary tests, 29 documentation examples,
strict Clippy, formatting, and the macOS ARM64 cross-check. Native macOS and
hardware GPU execution remain unverified.

[Source manifest](platform-validation/blur-damage/source-manifest.json),
[run metadata](platform-validation/blur-damage/metadata.json), and
[native effects results](platform-validation/blur-damage/effects/results.json)
record this build. Archived inputs and their hashes were independently checked
against the workspace. The Linux renderer is Mesa llvmpipe using the private
patched Vulkan loader; historical framework CPU/RSS comparisons remain unchanged.


## Editor visual-page navigation

Multiline editors now handle Page Up/Down and Shift+Page Up/Down using the
padded viewport height with one visual line of overlap. Paging retains the
preferred horizontal position shared with Up/Down, moves scrolling by the
caret displacement, and clamps at document boundaries. Read-only fields retain
this navigation; single-line fields and Control/Alt/Meta-modified page keys
leave defaults unhandled. Paging cancels active preedit without changing the
committed model or undo/redo history.

Seven integration tests cover viewport resizing, reversed Shift selection,
short-line preferred-column recovery, empty/trailing lines, Unicode graphemes
and soft-wrap affinity, fractional line heights, read-only behavior, preedit
cancellation, event bubbling/default prevention, and existing undo/redo history.
Repeated paging through unchanged wrapped text performs no additional shaping
in the instrumented layout-cache test.

The native component example and owned X11 smoke exercise actual page keys,
Shift-selection, read-only input rejection, resized padded viewports, visible
carets, and document endpoints. Fresh wrapped-editor and native IBus IME
regressions also pass. The consolidated run passes 543 ordinary tests and 29
documentation examples, strict Clippy, formatting, and the macOS ARM64
cross-check. These Linux runs use llvmpipe and do not validate native macOS or
hardware GPU execution.

[Source manifest](platform-validation/editor-paging/source-manifest.json),
[run metadata](platform-validation/editor-paging/metadata.json), and
[native paging results](platform-validation/editor-paging/editor_paging/results.json)
record the validated build. All 163 archived input hashes were independently
checked against the workspace; full command logs are retained beside them.


## Editor pointer selection and native click metadata

Editors now support Shift-click anchor extension, Unicode word-boundary segment
selection on double-click, and paragraph selection on triple-click (its break
included, as NSTextView and browsers' text areas select one, not the wrapped
row it was clicked on). Dragging extends whole selected units and reverses
around the original opposite edge, and a Shift-click after a double or triple
click extends by those units too. Single-line triple-click selects all text. Selection remains available read-only, cancels preedit, and leaves
committed text and undo/redo history intact. Ordinary synthetic dispatch remains
unmodified single-click input; native/custom-host modifier dispatch supplies
per-event metadata and a target/button-specific 500 ms, four-logical-pixel
click chain. Counts cycle 1/2/3/1 and reset with the documented interaction
lifecycle. The system's double-click time and distance are queried (see the
platform services above).

Seven new editor integration tests exercise Shift and unit dragging, grapheme-safe
combining/emoji selection, punctuation/whitespace, right-half glyph hits,
wrapped-line boundaries, cancellation, read-only mode, composition and history.
Dispatcher regressions cover deterministic timing/distance, target/button changes,
legacy dispatch, lifecycle resets and nested-event metadata isolation. Native
shaping now exposes logical visual-row ranges separately from physical Home/End
edges: mixed-direction row edges can omit logical clusters. Shaping regressions
and a separate editor-level test cover this distinction, wrapped affinities,
line endings, empty rows and trailing whitespace.

The fresh owned X11 selection smoke passes nine stages, including real native
Shift-click, double/triple clicks, reversed word dragging, wrapped line selection,
a fourth click keeping the paragraph and read-only input rejection. Pointer-button chord/capture
and native IBus IME regressions also pass. The final integrated build passes
555 ordinary tests, 29 documentation examples, strict Clippy, formatting, and
macOS ARM64 cross-checking. Native macOS and hardware GPU execution remain
unverified; Linux rendering uses llvmpipe.

[Source manifest](platform-validation/editor-selection/source-manifest.json),
[run metadata](platform-validation/editor-selection/metadata.json), and
[native selection results](platform-validation/editor-selection/editor_selection/results.json)
record this build. All 166 archived inputs and binary hashes were independently
verified; full command logs accompany the record.


## Stationary editor drag autoscroll

Captured selection now scrolls while the pointer rests outside an editor.
Character, word and visual-line gestures retain their selection rules; single-line
fields scroll horizontally and multiline fields vertically and, when unwrapped,
horizontally. Edge-clamped hit testing prevents distant pointers from jumping to
the document end. Velocity is bounded at 1,200 logical pixels/second and stalled
ticks contribute at most 50 ms. One core interaction deadline runs at 16 ms
intervals while scrolling can advance; idle calls avoid layout preparation.

Ten deterministic tests cover stationary and reversed unit selection, bounded
motion, read-only behavior, unchanged text/history and shaping reuse, capture and
focus lifecycle, model replacement, resize rearming, prevented movement and
idle work. A dormant boundary gesture cannot overwrite another editor's active
deadline after capture transfer. The native host merges interaction and
presentation deadlines and cancels captured gestures when inactive or hidden.

The owned X11 smoke holds the pointer still without diagnostic polling timers.
Vertical and horizontal movement exceed 100 pixels between reports, beyond the
maximum single delayed tick, proving native deadline-driven progress. Returning
inside or releasing stops motion. Hiding while the button remains held cancels
capture; restoring leaves selection and scroll stable. Fresh selection and
hidden-window update regressions also pass.

The consolidated build passes 565 ordinary tests, 29 documentation examples,
strict Clippy, formatting and the macOS ARM64 cross-check. All 168 source inputs
and binary hashes were independently verified. See the
[source manifest](platform-validation/editor-autoscroll/source-manifest.json),
[run metadata](platform-validation/editor-autoscroll/metadata.json), and
[native results](platform-validation/editor-autoscroll/editor_autoscroll/results.json).
Linux native rendering uses llvmpipe; native macOS and hardware GPU evidence
remain outstanding.


## Automated accessibility audit

`zgx-desktop`'s `accessibility_audit` test projects the widget gallery and 11
Luau examples (catalog, dashboard, mail, chat, team, sketch, code editor,
notes, popups, selectable, composer states) into the AccessKit tree the
platform adapters receive, with labels made from state, and checks every
node: controls, images and dialogs named; controls pressable, focusable and
settable; check boxes, switches, radios and tabs saying their state, and
sliders and progress their value and range; alerts and statuses live, and
invalid fields saying why. It walks Tab from nothing focused: every
focusable node outside an arrow-key group must be reached, and focus must
come round (Control-Tab leaves a code field, Escape a modal scope). The
catalogue is audited again with each of its toasts, menu, popover and dialog
open, and the form fixture with its errors. Linux and macOS CI run it; any
finding fails.

It found and fixed: split dividers keeping every key, Tab included (a trap
in every split view); alerts not live unless they said so; unnamed icons
inside buttons read as bare images; and in the examples a focusable item
with no role, an icon-only button with no name and a popover its button
never opened. It needs no window and no permission, so it is no VoiceOver
usability audit: what a person hears and how it flows remains a manual check.

## Native X11 transparent-window composition

The transparent-window fixture uses the public component/fluent-style API and
`WindowOptions::transparent`. An owned Xvfb/Openbox/picom XRender session captures
the final composited desktop, rather than reading the application's framebuffer.
The harness publishes a live root pixmap with a known color; a plain root clear
was insufficient for this compositor and initially yielded a black backdrop.
No renderer correction was needed for the verified setup.

Six stages check 32 sample positions: transparent empty pixels, half-alpha and
quarter-alpha panels, their overlap, an opaque control, retained color updates,
hiding/restoring a panel, native window movement/resizing and a changed backdrop.
Expected colors are computed from source alpha and the known backdrop with a
two-channel-value rounding tolerance. Newly exposed resized areas retain alpha
zero. Desktop screenshots and exact sample values accompany the results.

The consolidated run passes 565 ordinary tests, 29 documentation examples,
strict Clippy, formatting and the macOS ARM64 cross-check. Fresh native
transparency, editor autoscroll and hidden-window-update suites pass. All 169
archived source inputs and binary hashes were independently verified. See the
[source manifest](platform-validation/transparency/source-manifest.json),
[run metadata](platform-validation/transparency/metadata.json), and
[compositor results](platform-validation/transparency/transparency/results.json).
This establishes alpha presentation on this X11/picom setup using llvmpipe;
it does not establish Wayland/macOS transparency, compositor backdrop blur,
hardware GPU performance, or OS-native blur materials.

## Native Wayland transparent-window composition

An owned Sway session now verifies the transparent-window fixture as a native
Wayland client, with Xwayland disabled and the client DISPLAY unset. A private
swaybg surface supplies the known background; grim captures the composited
output. Six stages cover alpha overlap, retained color changes, hide/restore,
movement/resize and a changed background. All 32 client sample colors matched
the source-over calculation exactly, within the allowed tolerance of two.
The background is also sampled independently at every stage.

[Native results](platform-validation/wayland-transparency/native/results.json),
protocol logs and screenshots preserve the evidence. The
[metadata](platform-validation/wayland-transparency/metadata.json) links the
unchanged executable to the earlier transparency build: all 159 compiled inputs
match that build, and 164 inputs are preserved in the new source archive.
No Rust source changed in this step; the previous 565-test/29-doctest validation
remains the Rust baseline. Six new Python sampler regression tests also pass
and preserve failed-trial evidence without emitting successful CSV rows.

This covers Sway's headless backend with pixman and a llvmpipe-rendered
client, its keys from a virtual keyboard (`wayland_keyboard.py`). Nested
over X11, as it first ran, a loaded runner's wlroots X11 output sheared the
composed frame across the output (the window's rows smeared over its whole
width), as it did the web view's Wayland probes.
Native macOS, hardware GPU composition, compositor backdrop blur and OS-native
blur materials remain unverified.

## Native macOS transparent-window composition

The same fixture, run with `--composition` on a Mac, checks what the window
server composites over the desktop, read in the process: no screen capture,
so no Screen Recording permission. `WindowHandle::debug_composition` reports
the native window's opacity and background, every layer of its tree (from
the frame view's down) and the premultiplied pixels of the IOSurface its
layer shows. Five stages (initial, colour change, hidden panel, restored,
resized from 320x240 to 400x300 points) check that:

- the window is not opaque and its background has alpha zero;
- exactly one visible layer shows the surface read, and neither it, its
  ancestors nor any layer of the content view is opaque or has a background;
- eight sample positions (nine after the resize) hold the panels' premultiplied colours, their
  source-over overlap, alpha zero where nothing is drawn (including the
  area a resize adds) and alpha 255 on the opaque control, within two.

It passes on an Apple M5 Max (macOS 26.4) at 2x. As a control, the same run
with the window made opaque fails every kind of check above.
`scripts/macos_native_validation.py` runs it on each macOS CI job. This
verifies everything the window server is given; its own blending onto the
desktop is not observed, which would need a capture.

## A web page under glass on macOS

`web_view --fixture` checks a WKWebView page in a zgx window from AppKit's
own state, with no screen capture. The checks cover:

- the page's frame, rounded cuts and CSS width following its node;
- the composer's frosted backdrop shaped to its node, between the page and
  the overlay plane;
- clicks reaching WebKit or zgx by where they land, and focus going both ways;
- the page hiding and showing again in place.

The frosted menu opens past the window's right edge, so it shows in a popup
window of its own (since 8b94376d1). Its backdrop is AppKit's material
behind the panel there, which the report lists as an `NSVisualEffectView`
at the menu's box with its 14-point radius; once the menu closes, it's
gone. Before popup materials were reported, the check failed on every
macOS run from that commit on, though the menu showed its glass; with
`ZGX_POPUP_WINDOWS=0` (the menu inside the window) it passed.

It passes 2 of 2 runs on an Apple M5 Max (macOS 26.4). It isn't in CI: the
macOS runners draw no backdrops at all, so all four backdrop checks report
none there (the composer's in-window one too), whatever zgx does. Run it
locally: `cargo run -p zgx-desktop --example web_view -- --fixture`.

## Linux input methods beside GTK4

`scripts/linux_ime_survey.py` (CI's manual `ime-survey-linux.yml`) types the
same keys into zgx's entry and text view (the `atspi_text` example) and into
GTK4's GtkEntry and GtkTextView, each placed at the same caret through
AT-SPI, and records per key both fields' text and caret and what went
between the app and the input method: on X11 under IBus, through an engine
of the survey's own that composes alike for every app and logs each call an
input context makes (`linux_ime_survey/survey_engine.py`: the caret, the
surrounding text, focus, reset; it deletes around the caret too); on
Wayland under Sway and Fcitx5's Pinyin, each app's text-input-v3 traffic.
It checks the caret told, the surrounding text and its deletion, the
composition's look (screenshots) and commit on focus loss, and prints the
comparison; nothing fails on a difference. Where both GTK widgets agreed
and zgx differed (run 49056323526), zgx now does as GTK does, each in a
smoke: the IBus caret within a composition and none wide (`x11-ibus`), a
Wayland caret none wide (`wayland-ime`), and a commit-mode composition
committed into the field losing focus (`x11-ibus`). Run 49079391200 shows
them alike. On Wayland zgx sent no surrounding text, where GTK sends it
with every state it commits and answers each update that changes the text
or its preedit: zgx now does both, the preedit left unanswered (`wayland-ime-state`), and run
49079460761 shows it told at all 15 steps GTK told it, in each field.

## Real Wayland input-method composition

An isolated Sway/Fcitx5/Pinyin session exercises actual text-input-v3 preedit and
Unicode commits. The basic two-editor test verifies Escape cancellation,
focus-switch cancellation and independent models. The client runs with DISPLAY
unset; protocol logs show native enable, cursor rectangle requests, preedit and
commits; every cursor rectangle is none wide, as GTK's GtkEntry and
GtkTextView send it (`scripts/linux_ime_survey.py`). Candidate popup
placement is not asserted. Private D-Bus disables
service activation to avoid unrelated portal processes and mounts. CI installs
the explicit input-method dependencies.

`wayland-ime-caret` (`wayland_ime_caret_smoke.py`) runs `native_ime` in Sway
at scale 1.5 with an input method of the probe's own
(`wayland_input_method.py`), and reads the caret rectangle the client
tells its text input (`set_cursor_rectangle`) against zgx's own caret area
(`ime area` in the present log): the whole logical pixels enclosing it,
as Chrome's `ToEnclosingRect` gives, a caret none wide as GTK sends it, where winit rounded its origin and
size and so put candidates over the caret's last half pixel. Typed into
before the input method starts, the field is told its caret as the input
method starts (the text input enters, enabled, which resets the
rectangle); after Left; and after the keyboard goes to another workspace
and back. Where the input method draws its candidates is not asserted.
`wayland-ime-caret-popup` (`--popup`) runs the window floating at scale 1
with a popover left of it (an `xdg_popup` of zgx's, keys still the
window's): typed into, the popover's field is told its caret in the
window's coordinates, left of its origin, enclosed the same way; winit's
physical position is whole pixels, so zgx gives it the area in logical
units, fractions kept.

`wayland-input-modes` (`wayland_ime_smoke.py --input-modes`) runs `native_ime
--input-modes` in the same session: focusing its email field, then its numeric
one, the client sends each field's content purpose with the input method's
enable (`set_content_type` with email, then digits), as HTML's `inputmode`
asks. What an input method or on-screen keyboard makes of it is not asserted.

`wayland-ime-content-hints` (`wayland_ime_smoke.py --content-hints`) runs
`native_ime --content-hints`: its first field's spelling is checked
(`View::spellcheck`), its second's isn't. Focusing each, the client sends
`set_content_type` with the spellcheck hint (2) on the first and no hint on
the second, both of normal purpose, as Chrome's text-input-v3 does for a
field checked or corrected as it is typed. A password field takes no input
method, so the hints its purpose carries (`hidden_text` and
`sensitive_data`, as Chrome and GTK send) are not probed.

`wayland-ime-state` (`wayland_ime_state_smoke.py`) runs `native_ime` in Sway
with an input method of the probe's own (`wayland_input_method.py`, on
`zwp_input_method_v2`) in place of Fcitx5, so it reads what the client tells
it. Focusing the field, it is told the text around the caret (empty, cause
other: `set_surrounding_text`, `set_text_change_cause`); committing "hello",
the text "hello" with the caret at 5, cause input method; Left, the caret at
4, cause other; a preedit shown, nothing told with cause input method and
nothing with the preedit in it (GTK answers each update that changes its
preedit, which moves the serial past the input method's next preedits:
wlroots dropped Fcitx5's "ni" to "ni hao" after zgx answered "n" so, in
`wayland-ime-burst`); then deleting one byte each side of the caret and committing "p"
in one update leaves "help", as GTK and Chrome apply `delete_surrounding_text`.

The [initial passing run](platform-validation/wayland-ime/native/result.json)
and [metadata](platform-validation/wayland-ime/metadata.json) preserve 162 inputs
and a freshly rebuilt native fixture. No Rust code changed. Later functional
coverage also checks external model replacement and read-only toggles during
preedit; the consolidated evidence below records the final harness.

A [failed initial burst](platform-validation/wayland-ime/failed-initial/README.md)
is retained: Fcitx sent the full preedit sequence, while the client only received
the first update around a cursor-state transaction. A second
[fresh-composition burst failure](platform-validation/wayland-cancellation/failed-burst/README.md)
is also preserved. Functional smoke tests now await client-visible preedit
between characters. Passing them does not resolve these burst failures or prove
rapid-input reliability. Transaction backlogs and delayed stale serials remain
open compatibility work.

The burst loss was zgx's. `wayland_ime_smoke.py --burst` (`wayland-ime-burst`)
types "nihao" three times at 30 ms a key with nothing awaited between, each
round's full preedit to show and its word to commit. Before the fix it failed
5 runs in 10 (3 exactly as recorded above, the editor stopping at `n`; 2 on
the harness's start). The trace showed why: Fcitx's first preedit
(`preedit_string("n", 0, 1)`) moved the caret, zgx committed a new cursor
rectangle right after its `done`, and the compositor's next input-method
`done` made every update Fcitx already had in flight stale (input-method-v2
drops a commit whose serial is behind), so they never reached the client. While
a composition shows, a Wayland window's input-method area now stays where it
began (the caret then), as candidates stay under a native field's marked text,
and moves again when the composition ends: text-input-v3 asks a client to hold
its pending state until a `done` with a matching serial. With it, 10 runs in 10
pass, 4 cursor rectangles a run where there were 17.

## Windows input methods with installed languages (manual review)

`windows_tsf_chinese_smoke.py` (Microsoft Pinyin) and
`windows_tsf_japanese_smoke.py` (the Microsoft Japanese IME), each through
the Text Services Framework and through IMM32 (`--imm32`), run on WING-PC
with Chinese (Simplified) and Japanese installed, a person watching. They
are manual-review checks, not CI checks: CI has no language packs, and the
probes print PENDING there.

Oct 28, 2026, WING-PC (main 810a9da1):
- **Pinyin:** passed through both paths. At b4e75f31, 4 of 4 (TSF ×2,
  IMM32 ×2), every run ending exactly `first="你好" second=""`; at f9b8c071
  again. No prompts appeared, and the cloud candidates stayed off.
- **Japanese through IMM32:** passed at f9b8c071: the selected candidate
  committed (日本語) and the target clause was underlined thick.
- **Japanese through the Text Services Framework:** failed at f9b8c071 on
  the probe, not zgx. `native_ime --open-ime` opens the IME through IMM32,
  which doesn't reach a TSF window, so it stayed in direct input and
  "nihongo" was typed as letters. `--open-tsf-ime` (the framework's
  open-close and conversion compartments) replaces it; its rerun is next.
- **Japanese reconversion (#886):** selecting 日本語 and pressing Convert
  opened the candidates below it; Enter kept 日本語.

What keeps them from accepting a prompt:
- the keys they send: Pinyin gets letters, digits and Escape only;
- a settings tripwire on the input methods' preferences, which stops a
  probe on the keystroke that changed them and puts them back.

Windows 11 draws its candidate UI in TextInputHost's "Windows Input
Experience" window (a `Windows.UI.Core.CoreWindow` under an
`ApplicationFrameWindow`), which `EnumWindows` doesn't list while the
candidates show, so a check of new windows never sees it. Hit-testing the
screen over the candidates (`WindowFromPoint`) finds it, and its UI
Automation tree is readable: Menu "Microsoft Candidate UI" > List
"Candidate Item Panel" > the candidates, and the toolbar buttons Previous
Page, Next Page, Emoji and Symbol and Search Suggestion (the Japanese IME
adds a "Pager" menu of "Page N" buttons, and both lay these out in unnamed
Panes). The guard
(014a4338) hit-tests just below the composition before every key and
stops on anything else in that tree. Its first runs found the live host
and stopped, sending nothing after the first key, on parts of ordinary
candidate lists it didn't yet allow (unnamed Panes, the Japanese pager),
and with "Next Page" taken off its list (`ZGX_GUARD_WITHOUT`) stopped on
that button: input is blocked where it should be. With those parts allowed,
its passing runs are next. The person's review of the screenshots
stays part of each run.

## Wayland model and read-only composition cancellation

The consolidated [native results](platform-validation/wayland-cancellation/metadata.json)
pass three fresh sessions: two-editor composition (eight stages), external model
replacement (six stages), and read-only cancellation/re-enabling (seven stages).
Both cancellation tests observe genuine preedit, keep logical/native focus
stable, reject the old candidate, resume ordinary Backspace/digit input without
switching engines, and accept exactly one fresh Unicode commit. The read-only
case changes editability without replacing the model.

All 163 archived inputs, source archive contents and two rebuilt binary hashes
were independently checked; see [audit](platform-validation/wayland-cancellation/audit.json).
The scripts await actual window mapping/focus and pace composition through
observed preedit. CI includes both cancellation modes. No Rust source change was
needed for these functional cases; the previous 565 ordinary tests and 29
doctests remain the Rust validation baseline, not a newly rerun test count.

The preserved burst failures above remain unresolved. These tests neither inject
delayed server commits nor establish serial-based cancellation guarantees.
Native macOS IME and candidate popup placement also remain unverified.

The [direct winit diagnostic](platform-validation/wayland-ime-burst/README.md)
delivered final preedit and Unicode commit for all 22 tested bursts across fixed,
moving and delayed candidate geometry. It narrows the investigation but does
not reproduce or resolve the original zgx burst failures.

## Refreshed comparison acceptance checks

The [first refresh](results/refined-framework/README.md) stopped after 17 trials
amid disk exhaustion; its failed process had no usable log and the old sampler
lost its raw samples. The sampler now preserves failure samples/status, covered
by six Python regression tests and CI.

The [retry](results/refined-framework-retry/README.md) completed all 36 GUI
processes and preserved 10,793 samples. Independent recomputation verified all
220 archived inputs and measured binary hashes, but the runner correctly rejected
update parity: zgx scrolling repeat 1 delivered 1,099 updates in 20 seconds,
below the 1,160 minimum. Unrelated builds restarted on the shared host during
sampling. The cause is not isolated, and no new performance ranking is accepted.
Fresh seeded captures were reviewed for all three applications. Both attempts
remain separate from the earlier accepted historical comparison.


## Variable-height component virtualization

The [source-frozen variable-list validation](platform-validation/variable-virtual-list/README.md)
adds heterogeneous allocated heights, logarithmic prefix lookup/updates,
incremental append, first-visible anchoring, pixel-based keyboard paging and
resizing focus markers. Eleven component tests cover retained keyed ownership,
duplicate/constructor rollback, reactive notification suppression, empty/shrunk
lists, disposal and explicit scroll requests made by callbacks. Fixed-height
lists receive the same callback request preservation fix. GPU damage/full-redraw
comparison and 13 native stages pass; at most 14 rows are mounted for 100,000
items. Heights here are application-supplied; `measured_virtual_list` (zgx-script's
`ui.list { measured = true }`) now measures mounted rows' natural content, covered
by `tests/composition_measured_list.rs`.
The recorded core microbenchmark is separate from GUI CPU/RSS comparisons.


Naturally measured virtual rows now share the retained keyed component path.
The [combined measured-list validation](platform-validation/measured-virtual-list/README.md)
passes 598 tests, 31 documentation examples, GPU wrapped-text damage comparisons,
seven measured-list native stages, and the existing explicit/fixed-list native
fixtures. Estimates can be severely inaccurate without unbounded discovery;
newer focus/scroll requests supersede measurement-time keyboard reveal. Unseen
rows retain approximate heights until remounted, and independently sized lists
need separate measurement caches. This does not add hardware-GPU or native macOS
evidence or convert rejected process benchmarks into valid comparisons.

## Wayland burst-input serial diagnosis

A standalone winit/softbuffer test with synchronous 80 ms blocking delivered all
12 final preedit/Unicode commit pairs. Four additional unsynchronized bursts in
the actual zgx editor also delivered final state. Compositor-side traces in
both tests show some intermediate preedits rejected with stale input-method
serials; these successes do not invalidate the earlier persistent failure.

A separate zero-delay condition reproduced the persistent final-preedit failure
in both zgx and the independent program: two warm failures, two cold successes.
In each failure the compositor advanced its input-method serial after the first
preedit, then rejected the final preedit carrying the previous serial. Space
subsequently committed the correct Unicode text with the current serial in all
four observations. This demonstrates the symptom outside zgx and its GPU
renderer on the tested Sway/wlroots/Fcitx stack; it does not establish failure
rates on other input stacks or lost committed text. No timing workaround or
text replay was added to the framework.

Exact sources, binary hashes, client/server/input-method traces and an **unsent**
upstream report are retained in the [zero-delay evidence](platform-validation/wayland-ime-zero-delay/README.md).
The [blocking matrix](platform-validation/wayland-ime-blocking/README.md) and
[original-rate native matrix](platform-validation/wayland-ime-native-burst/README.md)
remain separate evidence. This platform compatibility issue remains open.

## Bounded surface changes and native host recreation

Repeated recoverable Lost/Outdated surface changes now yield to the host retry
schedule instead of terminating the application after the second status.
Acquisition work remains bounded per call; the rendered target stays retained.
Fatal recreation and validation errors still propagate. Fault-injection tests
cover every Lost/Outdated pair, persistent changes and later successful frames.

An isolated native X11 test now invokes actual Host suspension/recreation with
real windows and GPU renderers. It verifies repeated suspension cleanup, native
window release, cleared preedit/capture/retry state, preserved editor node/model,
updates during suspension, restored focus and rendering with a replacement
renderer. This is integrated lifecycle coverage, not physical machine sleep or
real driver fault injection. CI runs it independently and preserves its log.
See the [source-frozen checks and native log](platform-validation/surface-recovery/README.md).

## Private upstream preedit recovery experiment

A private Fcitx5 5.1.19 frontend patch republishes only the current nonempty
preedit after an ordinary input-method serial change, excluding activation and
deactivation transitions. All four zero-delay observations delivered final
preedit and exactly one Unicode commit. In the zgx warm run, the trace still
shows the original final transaction rejected, followed by an accepted refresh
at the new serial: this directly demonstrates recovery rather than mere absence
of the race. The eight-stage Escape/focus-switch composition smoke also passes.

No installed plugin, global service or zgx production code was changed. This
is an upstream patch candidate, not a shipped fix: empty-preedit cancellation,
stale commit/deletion transactions and broader surrounding-text/lifecycle cases
need upstream testing. Exact patch/source/build provenance, private plugin
mapping, raw results and limits are in the [private experiment](platform-validation/wayland-ime-fcitx-private-refresh/README.md).

## Clean blur batching and final integrated checks

Distant streaming damage now uses one batched render pass even when a clean blur
panel exists elsewhere. Dependency-expanded damage touching the filter still
executes both blur passes. Full-repaint differential tests validate repeated
streaming, sampling halos and recursive isolated-layer accounting. The counters
measure encoded work, not elapsed GPU time; repainted isolated layers still
replay their complete targets.

The [integrated snapshot](platform-validation/retained-blur-batching/README.md)
passes all 600 workspace tests, 31 doctests, strict Clippy, formatting and macOS
ARM64 all-target checking. Native effects and isolated host recreation also pass.
All 175 archived source inputs and the tested native binary hashes are verified.

## macOS accessibility tree (VoiceOver)

`scripts/macos_accessibility_probe.py` opens the component catalog and the
dashboard example on a real macOS desktop and reads their windows through
the AX API, as VoiceOver does (attributes only: no input is sent). It checks
that the menu bar, made once the first frame shows, has the application and
Window menus and lists the open window (AppKit lists only windows that
change after the Window menu is set: zgx lists those open before), that data grids and the date picker's month give their rows (VoiceOver's
table navigation; AccessKit gave a grid none, fixed in
`vendor/accesskit_macos`), that the tree, segmented control, stepper,
slider, tabs and select have their roles and names, that charts drawn on
canvases are images named by what they show, that a group of chips is a
radio group saying which is chosen, that a list's options are named,
selectable and pressable, and that an invalid form field
(`scripts/macos_ax_form`) says so (`AXInvalid`) and gives its error
message in `AXHelp`, from the text showing it or its own, and that a text
area (`scripts/macos_ax_text`, read with `scripts/macos_ax_text.swift`)
reads its text, takes a selection set through `AXSelectedTextRange` as
VoiceOver sets one, and says where the selection and a caret on its second
line show (`AXBoundsForRange`, inside the field, the second line below the
first): what VoiceOver's cursor, Zoom and Hover Text follow. Without its
runs' geometry (before 2026-10-26) that box was empty, `[0, 1800, 0, 0]`.
Passed on macOS
26 (M5), 2026-10-24, and with the form checks (16), 2026-10-25; it fails
without the AccessKit patches (AXRows 0, no AXInvalid). The macOS bundle
(`macos_native_validation.py`) runs it. Speech itself (VoiceOver reading
aloud, its rotor) is not checked: the tree it reads is.

## macOS pasteboard (copying selected text)

`scripts/macos_pasteboard_probe.py` runs the selectable_text example with
`--pasteboard-probe`: it selects all of its document (headings, rich text,
a virtual transcript of 10,000 lines), copies it through the same writer as
⌘C and the context menu's Copy, and reads its own pasteboard back. It
checks that the copy offers `public.html` and `public.utf8-plain-text`,
that each holds what was copied, and that the transcript's rows the list
never mounted are in it (their text derived from how the rows are built).
The app reads only what it wrote, so macOS prompts no one; it is launched
as a direct child from a temporary directory and sends no input. Passed on
macOS 26 (M5), 2026-10-25: 10,012 lines, 670 KB of HTML.

## macOS find in page (⌘F)

`scripts/macos_find_probe.py` runs the selectable_text example with
`--find-probe`: it sends its own key window ⌘F, types "line 7777)" into the
bar, presses Return and Escape (`-[NSApplication sendEvent:]`, so the
keyboard and other apps hear nothing), and prints find's status as it
changes. It checks that ⌘F opens the bar, that the one match, in a
transcript row of 10,000 the list had not mounted, is found and counted,
that the transcript scrolls to it, and that Escape closes the bar. Passed
on macOS 26 (M5), 2026-10-26.

## macOS shortcuts while a page or a terminal has the keyboard

`scripts/macos_key_routing_probe.py` runs the key_routing_probe example
(`--ghostty`: with a terminal too) and posts keys to its own queue
(`-[NSApplication postEvent:atStart:]`, as the keyboard's arrive; the
keyboard and other apps hear nothing): a menu item's key nothing else uses
(⌘U), a menu item's key the page takes and Ghostty binds (⌘K), and a zgx key
binding in no menu (⌘⇧L). With zgx's own box focused all three fire. With
the page focused it hears all three, and ⌘U and ⌘⇧L, which it leaves alone,
still reach the app while ⌘K stays the page's; with the terminal focused ⌘U
and ⌘⇧L reach the app and ⌘K stays Ghostty's. AppKit's own menu keys act
with each focused: ⌘H hides the app, ⌘M minimizes the window and ⌘Q quits.
With `--reserved`, ⌘K (a menu item's key, `Application::reserved_shortcuts`)
and ⌘⇧L (`KeyBinding::reserved`) are the app's with the page or the terminal
focused, though the page takes ⌘K and Ghostty binds it, and the page never
hears them, while ⌘U, not reserved, is still the page's first and then the
app's. Passed on macOS 26 (M5), 2026-10-28.

`scripts/macos_web_view_keys_probe.py` (CI's macOS job) runs the
web_view_keys_probe example off-screen (`ZGX_OFFSCREEN=1`, no window shown)
with a text field focused in a page, and sends keys straight to the hidden
window as AppKit sends a key window's (its views' `performKeyEquivalent:`,
the main menu, then `sendEvent:`). A browser's keys, reserved menu items
(⌘T ⌘W ⌘L ⌘K ⌘1 ⌘/ ⌘, ⌃Tab), each fire the app's action and the page hears
none of them; ⌘U, not reserved, is the page's and then the app's; ⌘C and ⌘A
stay the field's, with no app action. Without a key window, a key the page
leaves alone that WebKit sends on reaches the main menu but not zgx's own
view, so a binding in no menu is the on-screen probe's to check. Passed on
macOS 26 (M5), 2026-11-26.

## macOS Ghostty colours following the theme

The ghostty_theme_probe example (`--features ghostty`) runs a program that
prints a row of full blocks in the default colour and one in ANSI red, once,
then sleeps. Three times over, it switches to a theme setting
`terminal.foreground` and `terminal.ansi.1`, scopes `terminal.foreground`
alone over the terminal, takes the scope away, and goes back to zgx's dark
theme, which sets no terminal colours. Each time it reads Ghostty's own last
frame (`Terminal::snapshot`). The printed blocks repaint in each step's
colours: the scope's text colour with the theme's red, and the user's own
Ghostty colours again at the end, as at first. The surface is the same
throughout (its backend kept). Ghostty draws in Display P3, so a colour
matches as given or converted to P3. It prints `GHOSTTY_THEME_DONE ok=true`,
or exits 1. Passed three times out of three on macOS 26.0.1 (M1 Max),
2026-11-03.

## macOS glass and appearance set while a window shows

`glass_counter --appearance-fixture` replaces the window's glass with
another material (`WindowHandle::set_glass`), takes it away and gives it
back, checking the effect views AppKit has under the content each time (one,
of the material asked for, then none, then one again); then it shows the
window light and dark (`set_theme`) and as the system does, checking
`NSWindow.appearance` (Aqua, DarkAqua, none) and the appearance zgx's themes
follow. Passed on macOS 26 (M5), 2026-10-28.

## macOS swipe between pages

`scripts/macos_swipe_probe.py` runs the swipe_probe example and sends
trackpad scrolls (CGEvent scrolls with their phases) to its own window
(`-[NSWindow sendEvent:]`; the trackpad and other apps hear nothing), over a
page that goes back and forward (`View::on_navigate`): a row scrolling
across takes what it can scroll (toward its end, back from the middle of its
content) and nothing navigates, and a three-finger swipe (`swipeWithEvent:`)
to the right goes back, to the left forward. With the system's "Swipe
between pages" set to two fingers, a two-finger swipe over the plain box, or
over the row at its start, goes back or forward instead of scrolling. Passed
on macOS 26 (M5), 2026-10-29, where the setting is not two fingers: the
two-finger swipes there scroll and navigate nothing, as they should. AppKit's
tracking of a two-finger swipe (`trackSwipeEventWithOptions`) needs a real
trackpad: `swipe_probe --manual` counts the steps.

## macOS window deactivation and return

`scripts/macos_deactivation_probe.py` (the `deactivation_probe` example, run
with `ZGX_NATIVE_CARET=0` so the editor paints the caret it reads) has a
helper window of its own take key status, as another app's window would, and
give it back; no other app is activated. With a field focused, Shift held and
the pointer over a button: away, the field keeps its focus but draws no caret
and nothing is hovered; back, its caret returns, a key types into it with no
Shift held. A press held on the button is let go as the window goes to the
back, and released after coming back it clicks nothing. 9 of 9 pass on an
Apple M5 Max (macOS 26.4); with the host's deactivation reset
(`cancel_interactions` and the pointer's leave) taken out, 4 fail. The app
itself stays active: AppKit tells the window it lost key status the same way
when another app takes it, but the application's own `resignActive` is not
exercised.

## macOS cursors, Insert, held drags, file drops and title bars

`scripts/macos_native_checks_probe.py` runs the native_checks_probe
example. It answers AppKit's pointer location and pressed buttons itself
(`+[NSEvent mouseLocation]`, `+pressedMouseButtons`), posts mouse events to
its own window and sends it keys (`-[NSWindow sendEvent:]`). The user's
pointer, keyboard and pasteboard hear nothing, and no drag leaves the
window. It checks:
- **Cursors:** over boxes asking for the pointer, text, move, not-allowed
  and column-resize cursors, AppKit's cursor (`+[NSCursor currentCursor]`)
  is each one's, and the arrow elsewhere.
- **Insert:** the Help key a PC keyboard's Insert sends a Mac (0x72,
  `NSHelpFunctionKey`) arrives as `Key::Insert`.
- **Held drags:** a drag let go over its destination drops there. Held
  there, Escape ends it, and letting go then drops nothing, the source told
  it was not taken.
- **Files:** two files, one name with a space, are handed to the window's
  dragging destination as Finder hands them (file URLs on a pasteboard of
  the probe's own), with the pointer last elsewhere. Dropped on a box
  taking files, they arrive in one batch, in order. Dragged over it and out,
  or let go beside it, nothing arrives.
- **Title bar:** a press on a custom title bar's `window_drag` strip asks
  AppKit to move the window from that press (`-performWindowDragWithEvent:`
  with the mouse-down, recorded, not run). A press on a button in the strip
  clicks it and asks for nothing.

The window following the real pointer once the window server moves it is
not checked: it would need the user's pointer. Passed on macOS 26 (M5),
2026-10-28. Its first run found file drops going to the pointer's last
place (fixed in winit's patch 12).

## macOS zoom (⌘=, ⌘-, ⌘0)

`scripts/macos_zoom_probe.py` runs the zoom_probe example with `--drive`:
it sends its own key window ⌘=, ⌘=, ⌘- and ⌘0
(`-[NSApplication sendEvent:]`) and prints its zoom, viewport and a text's
size as they change. It checks that the keys step through Chrome's levels,
that the viewport in points follows the zoom (480×360 at 100%, 384×288 at
125%), and that text keeps its size in points. Passed on macOS 26 (M5),
2026-10-26. Then again with `--inset` (an inset title bar, a mark beside the
traffic lights in its 40-point strip): the close button's centre, read from
AppKit, is 20 × the zoom points below the window's top at each step (22 at
110%, 25 at 125%, 20 again at 100%), the traffic lights moving with the
zoomed strip rather than staying where AppKit put them. A window opened
zoomed or resized while zoomed keeps them there (zoom_probe `--inset --zoom
2`, resized to 620×420: 40 points, read from screen captures). Passed on
macOS 27 (M4), 2026-10-26.

## macOS traffic lights placed by the app

`scripts/macos_traffic_lights_probe.py` runs the traffic_lights_probe
example with the close button asked at 18,22 and at 12,6
(`WindowOptions::traffic_lights`). Through a resize, a dark and a light
appearance, the app hidden and shown (focus lost and back), a zoom to 125%
and back, and into and out of full screen by `toggleFullScreen:`, it reads
the close button's top left from its own frame: there at every step, at
125% where the zoomed content has it (22.5,29.25 for 18,22), and back after
full screen rather than in AppKit's place. `WindowInfo::controls` says the
same in the content's points, and `titlebar_area` is as tall as centres the
lights (58 points for 18,22) or AppKit's 40. Screen captures of the window
(`screencapture -l`) after the resize and after full screen show the
lights 18 points in and 22 down, level with the mark in the probe's 60-point row.
Passed on macOS 27 (arm64), 2026-11-11.

## macOS baked loops

`scripts/macos_baked_loops_probe.py` runs a Luau app in `zgx-run` with a shader
ring and a pulsing dot, both `anime.animate` loops at 30 fps. While they play
the app presents no frame (`ZGX_PRESENT_LOG`), its CPU time stands nearly
still, and full-size captures over two seconds differ at the loops
(`scripts/window_pixels.swift`). Its footprint then falls past the driver's
hold (53 MB, M5 Max, macOS 26.4, 2026-10-30). `ZGX_PROBE_DIFFERENT=1` skips
that last check on a Mac without the hold. `crates/zgx-gpu/tests/baked_loops.rs`
covers what stays in the frames and what draws a sheet again, and
`crates/zgx-script/tests/anime.rs` (`baked`) what hands a loop back to the engine.

`scripts/macos_zoomed_loops_probe.py` zooms that window (100%, 110%, 90%): a
loop's layer lies in a row with a still box the frames draw, its top, height
and edge theirs, read from captures. `crates/zgx-gpu/tests/zoomed_layers.rs`
covers the frames of loops' and GPU views' layers, the caret as read back, and
what the frames draw themselves (moved, faded, turned, shaders', layers')
under partial repaints, at each of those zooms.

## macOS caret (Core Animation's)

`scripts/macos_caret_probe.py` runs the caret_idle example, a focused field
left alone, with the caret Core Animation draws and with the editor's own
(`ZGX_NATIVE_CARET=0`), and captures the window at its full pixel size
(`scripts/window_pixels.swift`, ScreenCaptureKit). With the system's blink
held shown, the two match pixel for pixel at the start, middle and end of
the text, in mixed and right-to-left text, and zoomed to 90%, 125% and
175%; held hidden, the two match again and differ from shown at the caret's
two columns alone, so the editor paints nothing under Core Animation's.
Blinking as the system does, captures over two seconds see it show and
hide while the app presents no frame, and 15 s on the app's footprint is
30 MB against the editor caret's 210 (the Metal driver holds about 176 MB
for a command queue some 8 s after it last ran). Needs Screen Recording
permission for the shell, which it only checks. Passed on macOS 26 (M5),
2026-10-27.

## macOS full-rate animation (the display's refresh)

`scripts/macos_full_rate_probe.py` runs the animation_workload example three
times for four seconds and fails when a run animates under 90% of the
display's maximum refresh (`NSScreen.maximumFramesPerSecond`). The host takes
the display's period from the spacing of its display link's output times
(`frame_source::refresh_period`), not from the mode the display reports: a
120 Hz panel whose mode read 60 Hz at launch paced full-rate content at half
rate, intermittently, as a window started. The app is launched as a direct
child from a temporary directory and sends no input. Passed on macOS 26 (M5,
120 Hz), 2026-10-25: 113.7, 117.2 and 116.7 fps.

## macOS scrolling on screen (against AppKit)

`scripts/macos_scroll_probe.py` measures scrolling by what the screen shows,
the same way for zgx and for AppKit. Each app shows 4,096 rows 40 points tall,
and each row's index is written as 12 black or white cells at its left: zgx's
`scripts/scroll_probe/stripes` and AppKit's `StripesRef.swift`, an
NSTableView in an NSScrollView. Each app plays the same wheel tapes:
`steady.tape` moves 8 points a refresh for 10 s, and `fling.tape` is three
flings that end in a coast. zgx plays them through its window's input path
(`zgx inspect replay`). AppKit gets them as continuous, phased scroll events
posted to its own process through the window server, from a thread of their
own, as a trackpad's events arrive. Posted in-process, AppKit's responsive
scrolling took only the first event of a gesture.

Two steady animations take no input, each moving the rows 9,600 points in
10 s, linearly (`--tapes anim-scroll,anim-move`). `anim-scroll` animates the
list's offset: zgx's `anime.animate` on its `offset` state
(`scroll_probe/anim_scroll`), AppKit's clip view animator. `anim-move` moves a
column of 260 rows by a transform: zgx's `anime.animate` on `y`
(`scroll_probe/anim_move`), and for AppKit a Core Animation animation of a
layer's position, which the render server plays without the app.

`scripts/macos_scroll_probe.swift` captures the window with ScreenCaptureKit
at 120 Hz in device pixels. In each frame it reads the row code at a quarter,
a half and three quarters of the height, and from those it counts:

- torn: the three heights disagree, so rows from two frames show at once;
- backward: a stale frame;
- missed refreshes: gaps over 1.5 refreshes within a gesture. A gap across
  a step of a point or less doesn't count: that is a slow coast's own pace,
  as zgx's and AppKit's coasts end a pixel or a point at a time;
- present-to-present p50 and p99;
- input to present: a frame's display time after the tape event that asked
  for its position. The tape's start comes on the host clock, from the
  replay's reply or the reference's output;
- judder p50 and p99: how far each new position stands from a steady
  motion's (a line fitted through them, the first and last half second left
  out), in ms of that motion. A frame drawn for the wrong time, or shown late,
  sits off the line.

The runner alternates the apps over rounds and prints medians, with each
run's CPU for the app and for the window server (`ps`, in % of a core). A
run whose window another app covers (an overlay ordered front) is tried
again 30 s later. The apps are `appkit`, `zgx` (as it ships), and
`zgx-drawables` (live scrolls through drawables, `ZGX_SCROLL_DRAWABLES=1`).

The probe takes the front, so it refuses to run unless the input has been idle
for 20 minutes, and it fails a run if someone touches the machine during it.
The system counts AppKit's posted events as input: they reset `HIDIdleTime`.
The probe therefore treats input up to the end of a tape it posted as its own
(`--own-input`, `ZGX_PROBE_OWN_INPUT_UNTIL`), so input during that tape goes
unseen; any input after it fails the run. It needs Screen Recording and the
right to post events, and it only checks for them.

Run on macOS 26 (M5, 120 Hz) on 2026-12-11, medians of 3 alternated rounds
(steady / fling, ms; misses counted as above, recounted from the same
captures):

| | missed | torn, stale | p2p p50 | p2p p99 | input to present p50 | p99 |
| --- | --- | --- | --- | --- | --- | --- |
| AppKit | 35 / 17 | 0 / 0 | 8.8 / 9.0 | 17.5 / 17.5 | 13.9 / 14.8 | 19.1 / 20.9 |
| zgx (drawables) | 1 / 2 | 0 / 0 | 8.7 / 8.8 | 12.0 / 12.0 | 25.8 / 25.7 | 28.2 / 40.8 |
| zgx, tiles | 40 / 11 | 0 / 0 | 8.8 / 8.9 | 14.4 / 14.4 | 13.5 / 17.4 | 17.2 / 22.8 |

zgx's drawables miss the fewest refreshes but show each frame about a
refresh and a half later. The present log (`ZGX_PRESENT_LOG=1`) shows why:
a drawable is handed over about 1.5 ms after its refresh starts, but shown
three refreshes after it. Two frames stand queued ahead of it in the
window server; the frame itself is short. Tiles, like AppKit, show a frame
sooner but miss more refreshes. Since then live scrolls take tiles by
default: input to present is what a user feels.

Tiles missed those refreshes on the window server's latch, not by being
late. Lined up with the present log (`ZGX_PRESENT_LOG=1`), zgx handed each
frame over within 0.4 ms of its point, 2 ms before the refresh. A frame that
made a composite showed 2 ms later, one that didn't 6.5 ms later, and each
switch between the two cost a refresh. A live scroll's frames above 60 Hz
now hand over 5 ms ahead (`Latch::FAST_LEAD`). Over 4 alternated rounds
(steady / fling, ms):

| | missed | input to present p50 | p99 | window server CPU |
| --- | --- | --- | --- | --- |
| AppKit | 167 / 18.5 | 10.6 / 14.4 | 20.4 / 18.1 | 33.5% |
| zgx, 2 ms | 112 / 18 | 18.1 / 14.6 | 22.5 / 18.1 | 26.1% |
| zgx, 5 ms | 7.5 / 1.5 | 12.8 / 7.9 | 16.6 / 13.0 | 29.2% |

That session was a noisy one (AppKit missed 167). In a sweep of the lead
(2, 3.5, 4, 5 ms) on a quieter one, 5 ms missed none, against 39.5 at 2 ms
and AppKit's 18.5.

Steady animations missed refreshes the same way. An animation's frames are
the display link's: each starts at the link's tick, about 4 ms before a
refresh, and was handed over as soon as ready, about 1.6 ms before it
(`align_wait`), on the window server's latch. Some runs missed few, others
over a hundred. Above 60 Hz they now keep to the refresh grid too
(`takes_grid`), 5 ms ahead (`Pace::Paced`), so each always shows on the
refresh after its tick. A sweep over 5 rounds (missed, animated offset /
moving column): 82 / 58 as they were, 77 / 77 on the grid at 2 ms, 13 / 8 at
3.5 ms, 6 / 4 at 5 ms. Confirmed over 5 more rounds against AppKit, the build
before (#3182) alternated with them (ms):

| | missed | p2p p99 | judder p50 | judder p99 | window server CPU |
| --- | --- | --- | --- | --- | --- |
| AppKit (animator / Core Animation) | 2 / 49 | 12.1 / 15.3 | 1.7 / 1.6 | 4.9 / 5.3 | 29.5 / 41.9% |
| zgx before | 43 / 57 | 14.5 / 14.5 | 2.6 / 2.7 | 4.7 / 4.9 | 31.0 / 32.0% |
| zgx | 2 / 0 | 11.9 / 11.8 | 1.7 / 1.7 | 5.2 / 5.1 | 30.7 / 27.1% |

The wheel tapes in the same rounds were unchanged: 0 / 0 missed (before 0 /
1, AppKit 138 / 8). Other steady frames keep 2 ms: started at a refresh, a
stream of 3.5 ms frames would show every other refresh at 5 ms. The 60 Hz
point stays as it was; this Mac's displays (two Studio Display XDRs) run
at 120 Hz, so it wasn't rechecked.

## Scroll feel against native

How a scroll moves over time, a gesture's whole curve, against the platform's
own scroll view at the same input.

### macOS, against NSScrollView

The on-screen probe above (`scripts/macos_scroll_probe.py`) plays five more
tapes (`--tapes coast-slow,coast-fast,rubber,bounce,wheel`), and
`scripts/macos_scroll_feel.py <out>` compares the frames it read:

- `coast-slow`, `coast-fast`: a 100 ms flick of 12 phased events, lifted
  moving: how far the momentum carries and when it stops;
- `rubber`: pulled 10 points an event past the top for 300 ms, then lifted:
  how far the rubber band stretches and how long it springs back;
- `bounce`: down slowly, then flung back up into the top;
- `wheel`: five notches 600 ms apart, then ten 40 ms apart, as line events
  without phases (`lines` in a tape): a notch's step, a burst's, and how long
  a notch takes to settle.

AppKit's reference (`StripesRef.swift`) gets the same events posted to its
own process with their phases; its rows are 40 points tall like zgx's (the
table's default 24 had made its notch 24 points). The system's acceleration
of a real wheel is applied before an event exists, so a posted notch has
none: acceleration is not compared.

zgx measures a flick's speed by its events' times (`coast::event_time`). A
replayed tape stamped its events when the window took them: a window that
stalled 80 ms took a slow flick's 12 events together and coasted 1,770
points. Each replayed event now carries its time on the tape
(`Tape::played_at`), as the system stamps a hand's.

Run on macOS 26 (M5, 120 Hz) on 2026-12-13, medians of 3 alternated rounds:

| | AppKit | zgx |
| --- | --- | --- |
| coast-slow, distance | 245 pt | 257.5 pt |
| coast-fast, distance | 2,385 pt | 2,317 pt |
| rubber, past the top / back in | 20 pt / 755 ms | 20 pt / 762 ms |
| bounce, past the top | 35 pt | 35.5 pt |
| wheel, a notch / a burst of ten | 40 / 400 pt | 40 / 400 pt |
| wheel, a notch settles in | 14 ms | 20 ms |

## A resting pointer over moving content

A pointer resting over content that moves under it (a transcript following its
end as a reply streams in) is looked for once a frame that moves geometry:
hover finds what is under it (`Ui::refresh_hover_moved`), and the window's
cursor after drawing (`sync_cursor`) answers from that walk rather than walk the
scene again. Where a driver has moved the pointer into the interface alone
(`zgx inspect`, an agent, a test), elsewhere than the real pointer rests, the
cursor follows it as hover does: one walk, and a cursor that is what is hovered.
`hover_walks_probe` (zgx-desktop's example) streams a reply into a following
list whose rows have cursors, the real pointer resting over it, and counts the
walks each frame (`Scene::hit_walks`, a debug build's count).

- Linux, in `scripts/linux_smokes.py` as `hover-walks`
  (`scripts/hover_walks_smoke.py`): X11 under Openbox, the real pointer moved
  with xdotool, then the same with a driver's move to another point. No frame
  walks the scene twice.

## Popups and a window at the back

A popup wanted while the app is at the back doesn't show, and showing one raises
no window. `popup_hover` (zgx-desktop's example) has a tooltip, a hover card, a
row whose hover state opens a menu and submenu, and a row showing a box in the
window; each probe hovers it with the real pointer, another app's window in
front. Hovering is heard, opens nothing, and focuses and raises nothing; what is
wanted shows as the app comes forward; what is open closes as it goes back. In a
window of the app that isn't active, with its other window in front, a tooltip
shows and raises nothing.

- Linux, in `scripts/linux_smokes.py` as `popup-hover`
  (`scripts/popup_hover_smoke.py`): X11 under Openbox, and sway. On Wayland winit
  hears focus through the seat's keyboard: a seat without one never says the app
  went to the back, and the compositor alone keeps popups behind what is in front.
- Windows, by hand on an unlocked console desktop:
  `python scripts/windows_popup_hover_probe.py PATH/TO/popup_hover.exe`.
- macOS, by hand: `scripts/macos_popup_hover` (`ref`, AppKit's own windows for
  the same cases, and `drive`). It moves the real pointer, so it wants nobody at
  the machine: `ZGX_HOVER_MIN_IDLE` minutes idle before it starts, and it stops
  if a person's input follows; before each posted event, what is frontmost at the
  point, of any layer, must be the target's. `drive <dir> <popup_hover> act` also
  moves, resizes, miniaturizes, full-screens and closes the window with a popup
  open, or changes its Space.
