package code

import "core:fmt"
import ui "lib:zgx"

// The window: the find bar while it is open, the editor (one per language:
// its highlighter is its own) and the status bar.
app :: proc() -> ui.Node {
	return ui.column({
		ui.w_full(),
		ui.h_full(),
		ui.bg(.Background),
		ui.show(find_open, find_bar),
		ui.switch_view(language, proc(value: int) -> ui.Node {return editor(Language(value))}),
		status_bar(),
	})
}

// An editor for `lang`, coloured by its tokenizer (none for plain text).
editor :: proc(lang: Language) -> ui.Node {
	args := make([dynamic]ui.Arg, context.temp_allocator)
	append(
		&args,
		ui.id("editor"),
		ui.ref(editor_ref),
		ui.label("Code"),
		text,
		ui.line_numbers(),
		ui.wrap(wrap),
		ui.font(.Mono),
		ui.grow(1),
		ui.w_full(),
		ui.h(0),
		ui.rounded(0),
		ui.bg(.Background),
		// The search's matches, marked behind the text (the current one
		// stronger): found by the editor, place the text is.
		ui.find_matches(searched, match_case, current, LIMIT),
		ui.current_line(.Hover),
		ui.tab_indent("    "),
		ui.on_caret(proc(c: ui.Caret) {
			caret = c
			ui.set(caret_moved, ui.peek(caret_moved) + 1)
		}),
	)
	if f := HIGHLIGHTERS[lang]; f != nil {append(&args, ui.highlight(f))}
	return ui.textarea(args[:])
}

// What the editor marks: the query while the find bar is open.
searched: ui.Str

// Find and replace: the query and its matches (the current one of how
// many), Previous and Next, the replacement, Replace and Replace All.
find_bar :: proc() -> ui.Node {
	return ui.row({
		ui.id("find-bar"),
		ui.gap(8),
		ui.px(12),
		ui.py(6),
		ui.items(.Center),
		ui.bg(.Surface_Raised),
		ui.border_sides(0, 0, 1, 0),
		ui.border_color(.Border),
		ui.input({
			ui.id("find"),
			ui.label("Find"),
			ui.placeholder("Find"),
			query,
			ui.w(220),
			ui.select_on_focus(),
			ui.on_key(proc(e: ui.Event) -> bool {
				switch e.key {
				case "Enter":
					if .Shift in e.held {find_previous()} else {find_next()}
					return true
				case "Escape":
					close_find()
					return true
				}
				return false
			}),
			ui.ref(find_ref),
			ui.on_mount(proc(_: ui.Event) -> bool {
				ui.focus(find_ref)
				return false
			}),
		}),
		ui.text({ui.id("find-count"), ui.reactive_text(count_text), ui.color(.Text_Secondary), ui.min_w(90)}),
		ui.button({ui.id("find-previous"), ui.tooltip("Previous (Shift+Enter)"), ui.on_click(find_previous), "↑"}),
		ui.button({ui.id("find-next"), ui.tooltip("Next (Enter)"), ui.on_click(find_next), "↓"}),
		ui.checkbox({ui.id("find-case"), ui.label("Match Case"), ui.value(match_case)}),
		ui.input({
			ui.id("replace"),
			ui.label("Replace"),
			ui.placeholder("Replace"),
			replacement,
			ui.w(180),
			ui.on_key(proc(e: ui.Event) -> bool {
				switch e.key {
				case "Enter":
					replace()
					return true
				case "Escape":
					close_find()
					return true
				}
				return false
			}),
		}),
		ui.button({ui.id("replace-one"), ui.on_click(replace), "Replace"}),
		ui.button({ui.id("replace-all"), ui.on_click(replace_all), "Replace All"}),
		ui.div({ui.grow(1)}),
		ui.button({ui.id("find-close"), ui.tooltip("Close (Escape)"), ui.on_click(close_find), "×"}),
	})
}

// How many matches there are (at most the limit), "+" if there were more.
count_text :: proc() -> string {
	q := ui.get(query)
	if q == "" {return ""}
	n, more := ui.count_matches(text, q, ui.get(match_case), LIMIT)
	if n == 0 {return "No results"}
	plus := "+" if more else ""
	if at := ui.get(current); at > 0 {return fmt.tprintf("%d of %d%s", at, n, plus)}
	return fmt.tprintf("%d%s matches", n, plus)
}

// The caret's line and column (and what is selected), what last happened,
// the language and soft wrap.
status_bar :: proc() -> ui.Node {
	return ui.row({
		ui.id("status-bar"),
		ui.gap(16),
		ui.px(12),
		ui.py(4),
		ui.items(.Center),
		ui.bg(.Surface_Raised),
		ui.border_sides(1, 0, 0, 0),
		ui.border_color(.Border),
		ui.text({ui.id("status-caret"), ui.reactive_text(proc() -> string {
				_ = ui.get(caret_moved)
				place := fmt.tprintf("Ln %d, Col %d", caret.line, caret.column)
				selected := abs(caret.focus - caret.anchor)
				return fmt.tprintf("%s (%d selected)", place, selected) if selected > 0 else place
			}), ui.color(.Text_Secondary)}),
		ui.text({ui.id("status-message"), status, ui.color(.Text_Tertiary), ui.grow(1), ui.truncate()}),
		ui.text({ui.id("status-language"), ui.reactive_text(proc() -> string {
				return LANGUAGE_NAMES[Language(ui.get(language))]
			}), ui.color(.Text_Secondary)}),
		ui.checkbox({ui.id("status-wrap"), ui.label("Wrap"), ui.value(wrap)}),
	})
}
