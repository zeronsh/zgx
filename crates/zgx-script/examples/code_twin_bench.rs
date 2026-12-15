//! The code editor example's interactions measured three ways: the Luau app
//! (examples/code_editor, `ARM=luau`), the Odin port
//! (bindings/odin/examples/code, run on its own with `BENCH` set) and this
//! file's Rust twin of the same window (`ARM=rust`, the default): a text
//! area of `LINES` lines of Rust (5,000) coloured by a tokenizer a line at
//! a time, with line numbers, the current line, Tab indenting and every
//! match of a search marked; the find bar counting them; the status bar
//! following the caret. Its search is zgx-script's, kept as the others'
//! (`find_text`): the three do the same work. Headless, 1100 by 760, each interaction to its
//! frame, `REPS` times (20):
//! - `BENCH=type`: a letter typed mid-file;
//! - `BENCH=scroll`: the editor a page (600 points) on, ten times, then back;
//! - `BENCH=find`: "w" typed into the find field after "Overflo", then
//!   Backspace: every match marked again, and counted;
//! - `BENCH=find-new`: a letter more each time, a query never searched;
//! - `BENCH=select`: the selection a line longer (Shift+Down), then shorter.
//!
//! Run: cargo run --release -p zgx-script --features native --example
//! code_twin_bench
//! (`ZGX_ASSISTIVE=0` for all three as a desktop starts, with no reader.)
use zgx::{
    compose::prelude::*,
    input::{InputEvent, Key, Modifiers},
    reactive::Signal,
    scene::Insets,
    text_layout::FontFamily,
    theme::ThemeScope,
    widgets::{LineSpans, SpanStyle, Ui},
};
use zgx_script::{driver, native::areas::reactive::find_text};

const APP: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/code_editor/app.luau");
/// At most this many matches: a query of one letter in a large file would
/// match a million times.
const LIMIT: usize = 10_000;

/// The Luau example's sample: a Rust file of `lines` lines, line for line.
fn sample_text(lines: usize) -> String {
    const BODY: [&str; 10] = [
        "/// A function, its docs and its body.",
        "pub fn compute_%d(input: &[u8], scale: f32) -> Result<Vec<u32>, Error> {",
        "    let name = \"item %d\"; // a comment",
        "    let total: u32 = input.iter().map(|b| *b as u32 * %d).sum();",
        "    /* a block comment",
        "       running on */",
        "    if total > 0x%x { return Err(Error::Overflow(total)); }",
        "    Ok(vec![total; scale as usize])",
        "}",
        "",
    ];
    (1..=lines)
        .map(|i| {
            let template = BODY[(i - 1) % BODY.len()];
            template
                .replace("%d", &i.to_string())
                .replace("%x", &format!("{i:x}"))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The Rust tokenizer of the Luau example's lib/highlight (and the Odin
/// port's), its colours the theme's: given a line and what the line before
/// left open (1 a block comment, 2 a string), the line's spans and what it
/// leaves the next.
fn rust_spans(line: &str, state: u32, theme: &ThemeScope) -> (LineSpans, u32) {
    const KEYWORDS: [&str; 38] = [
        "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum",
        "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move",
        "mut", "pub", "ref", "return", "self", "Self", "static", "struct", "super", "trait",
        "true", "type", "unsafe", "use", "where", "while",
    ];
    let b = line.as_bytes();
    let n = b.len();
    let at = |i: usize| b.get(i).copied().unwrap_or(0);
    let is_word = |c: u8| c.is_ascii_alphabetic() || c == b'_';
    let word_end = |i: usize, dots: bool| {
        let mut e = i;
        while e < n && (b[e].is_ascii_alphanumeric() || b[e] == b'_' || (dots && b[e] == b'.')) {
            e += 1;
        }
        e
    };
    // A quoted string's closing quote from `from` on, if on this line.
    let closing = |from: usize, quote: u8| {
        let mut i = from;
        while i < n {
            if b[i] == b'\\' {
                i += 1;
            } else if b[i] == quote {
                return Some(i);
            }
            i += 1;
        }
        None
    };
    let color = |token| SpanStyle::from(theme.color(token));
    let (keyword, string, number, comment, ty, mac) = (
        color(tok::ACCENT),
        color(tok::SUCCESS),
        color(tok::WARNING),
        color(tok::TEXT_TERTIARY),
        color(tok::INFO),
        color(tok::DANGER),
    );
    let mut spans = LineSpans::new();
    let mut i = 0;
    match state {
        1 => match line.find("*/") {
            None => return (vec![(0..n, comment)], 1),
            Some(e) => {
                spans.push((0..e + 2, comment));
                i = e + 2;
            }
        },
        2 => match closing(0, b'"') {
            None => return (vec![(0..n, string)], 2),
            Some(q) => {
                spans.push((0..q + 1, string));
                i = q + 1;
            }
        },
        _ => {}
    }
    while i < n {
        let c = b[i];
        if c == b'/' && at(i + 1) == b'/' {
            spans.push((i..n, comment));
            return (spans, 0);
        } else if c == b'/' && at(i + 1) == b'*' {
            let Some(e) = line[i + 2..].find("*/").map(|e| e + i + 2) else {
                spans.push((i..n, comment));
                return (spans, 1);
            };
            spans.push((i..e + 2, comment));
            i = e + 2;
        } else if c == b'"' {
            let Some(q) = closing(i + 1, b'"') else {
                spans.push((i..n, string));
                return (spans, 2);
            };
            spans.push((i..q + 1, string));
            i = q + 1;
        } else if c == b'\'' {
            // A character ('a', '\n'), or a lifetime ('a) left as it is.
            let escaped = if at(i + 1) == b'\\' { 2 } else { 0 };
            match closing(i + 1, b'\'') {
                Some(q) if q - i <= 3 + escaped => {
                    spans.push((i..q + 1, string));
                    i = q + 1;
                }
                _ => i += 1,
            }
        } else if c == b'#' && (at(i + 1) == b'[' || at(i + 2) == b'[') {
            let e = line[i..].find(']').map_or(n - 1, |e| e + i);
            spans.push((i..e + 1, mac));
            i = e + 1;
        } else if is_word(c) {
            let mut e = word_end(i, false);
            if KEYWORDS.contains(&&line[i..e]) {
                spans.push((i..e, keyword));
            } else if at(e) == b'!' {
                // A macro.
                spans.push((i..e + 1, mac));
                e += 1;
            } else if c.is_ascii_uppercase() {
                spans.push((i..e, ty));
            }
            i = e;
        } else if c.is_ascii_digit() {
            let e = word_end(i, true);
            spans.push((i..e, number));
            i = e;
        } else {
            i += 1;
        }
    }
    (spans, 0)
}

#[derive(Clone, Copy, PartialEq)]
enum Language {
    Text,
    Rust,
}

/// The editor's state, as the Luau example's state.luau: the text and its
/// language, soft wrap, the caret as the editor tells it, what last
/// happened, and the search.
#[derive(Clone)]
struct Code {
    text: Signal<String>,
    language: Signal<Language>,
    wrap: Signal<bool>,
    /// The caret's line and column, and how many characters are selected.
    caret: Signal<(usize, usize, usize)>,
    status: Signal<String>,
    find_open: Signal<bool>,
    query: Signal<String>,
    replacement: Signal<String>,
    case: Signal<bool>,
    /// The current match, from 1 (0: none).
    current: Signal<usize>,
}

/// An editor for `language`, coloured by its tokenizer (none for plain
/// text), every match of the open search marked behind the text.
fn editor(code: &Code, language: Language, cx: &mut Context) -> View {
    let theme = cx.theme();
    let (wrap, caret) = (code.wrap.clone(), code.caret.clone());
    let mut view = text_area("Code", code.text.clone())
        .id("editor")
        .line_numbers(true)
        .flex_grow(1.)
        .w_full()
        .h(0.)
        .rounded(0.)
        .bg(tok::BACKGROUND)
        .font_family(FontFamily::Monospace)
        .reactive_style(move || Styles::new().text_wrap(wrap.get()))
        .current_line({
            let theme = theme.clone();
            move || Some(theme.color(tok::HOVER))
        })
        .tab_indent("    ")
        .on_caret(move |c| {
            caret.set((c.line, c.column, c.focus.abs_diff(c.anchor)));
        });
    // The search's matches, marked behind the text (the current one
    // stronger): found where the text is.
    let found = code.clone();
    let marks = theme.clone();
    view = view.decorations(move || {
        let query = found.query.get();
        if query.is_empty() || !found.find_open.get() {
            return Vec::new();
        }
        let (case, current) = (found.case.get(), found.current.get());
        let (marked, strong) = (marks.color(tok::SELECTION), marks.color(tok::WARNING));
        let all = find_text(&found.text, query.as_bytes(), case, LIMIT);
        (all.0.iter().copied().enumerate())
            .map(|(i, (from, to))| (from..to, if i + 1 == current { strong } else { marked }))
            .collect()
    });
    if language == Language::Rust {
        view = view.span_highlighter(move |line, state| rust_spans(line, state, &theme));
    }
    view
}

/// Find and replace: the query and its matches (the current one of how
/// many), Previous and Next, Match Case, the replacement.
fn find_bar(code: &Code) -> View {
    let (count, keys) = (code.clone(), code.clone());
    row()
        .id("find-bar")
        .gap(8.)
        .px(12.)
        .py(6.)
        .items_center()
        .bg(tok::SURFACE_RAISED)
        .border_edges(Insets {
            bottom: 1.,
            ..Insets::default()
        })
        .border_color(tok::BORDER)
        .child(
            text_input("Find", code.query.clone())
                .id("find")
                .placeholder("Find")
                .w(220.)
                .select_on_focus(true)
                .on_event(move |cx| {
                    let InputEvent::KeyDown { key, .. } = &cx.event else {
                        return;
                    };
                    match key {
                        Key::Escape => {
                            keys.find_open.set(false);
                        }
                        Key::Enter => {
                            keys.current.update(|c| *c += 1);
                        }
                        _ => return,
                    }
                    cx.prevent_default();
                    cx.stop_propagation();
                })
                .on_mount(|node| {
                    node.focus();
                }),
        )
        .child(
            text_signal(move || {
                let q = count.query.get();
                if q.is_empty() {
                    return String::new();
                }
                let case = count.case.get();
                let found = find_text(&count.text, q.as_bytes(), case, LIMIT);
                let (n, more) = (found.0.len(), found.1);
                let plus = if more { "+" } else { "" };
                match (n, count.current.get()) {
                    (0, _) => "No results".into(),
                    (n, 0) => format!("{n}{plus} matches"),
                    (n, at) => format!("{at} of {n}{plus}"),
                }
            })
            .id("find-count")
            .text_color(tok::TEXT_SECONDARY)
            .min_w(90.),
        )
        .child(
            button()
                .id("find-previous")
                .child(text("↑"))
                .tooltip("Previous (Shift+Enter)"),
        )
        .child(
            button()
                .id("find-next")
                .child(text("↓"))
                .tooltip("Next (Enter)"),
        )
        .child(checkbox("Match Case", code.case.clone()).id("find-case"))
        .child(
            text_input("Replace", code.replacement.clone())
                .id("replace")
                .placeholder("Replace")
                .w(180.),
        )
        .child(button().id("replace-one").child(text("Replace")))
        .child(button().id("replace-all").child(text("Replace All")))
        .child(div().flex_grow(1.))
        .child({
            let close = code.clone();
            button()
                .id("find-close")
                .on_click(move || {
                    close.find_open.set(false);
                })
                .child(text("×"))
                .tooltip("Close (Escape)")
        })
}

/// The caret's line and column (and what is selected), what last happened,
/// the language and soft wrap.
fn status_bar(code: &Code) -> View {
    let (caret, status, language) = (
        code.caret.clone(),
        code.status.clone(),
        code.language.clone(),
    );
    row()
        .id("status-bar")
        .gap(16.)
        .px(12.)
        .py(4.)
        .items_center()
        .bg(tok::SURFACE_RAISED)
        .border_edges(Insets {
            top: 1.,
            ..Insets::default()
        })
        .border_color(tok::BORDER)
        .child(
            text_signal(move || {
                let (line, column, selected) = caret.get();
                match selected {
                    0 => format!("Ln {line}, Col {column}"),
                    n => format!("Ln {line}, Col {column} ({n} selected)"),
                }
            })
            .id("status-caret")
            .text_color(tok::TEXT_SECONDARY),
        )
        .child(
            text_signal(move || status.get())
                .id("status-message")
                .text_color(tok::TEXT_TERTIARY)
                .flex_grow(1.)
                .truncate(),
        )
        .child(
            text_signal(move || {
                match language.get() {
                    Language::Text => "Plain Text",
                    Language::Rust => "Rust",
                }
                .to_owned()
            })
            .id("status-language")
            .text_color(tok::TEXT_SECONDARY),
        )
        .child(checkbox("Wrap", code.wrap.clone()).id("status-wrap"))
}

fn rust(bench: &str, lines: usize, reps: usize) {
    let mut ui = Ui::new(1100., 760.);
    let services = zgx_gpu::TextServices::new();
    services.install(&mut ui.scene.borrow_mut());
    ui.scene.borrow_mut().fonts_replaced();
    // The system's appearance, as the app's settings start.
    zgx::theme::Themes::of(&ui.runtime).follow_system(Some(("zgx-dark", "zgx-light")));
    let code = Code {
        text: ui.signal(String::new()),
        language: ui.signal(Language::Text),
        wrap: ui.signal(false),
        caret: ui.signal((1, 1, 0)),
        status: ui.signal(String::new()),
        find_open: ui.signal(false),
        query: ui.signal(String::new()),
        replacement: ui.signal(String::new()),
        case: ui.signal(false),
        current: ui.signal(0),
    };
    let (open, shown, editors) = (code.find_open.clone(), code.clone(), code.clone());
    let language = code.language.clone();
    let app = column()
        .w_full()
        .h_full()
        .bg(tok::BACKGROUND)
        .text_color(tok::TEXT_PRIMARY)
        .child(
            switch_or_none(
                move || open.get(),
                move |open, _| open.then(|| find_bar(&shown)),
            )
            .contents(),
        )
        .child(
            switch_or_none(
                move || language.get(),
                move |language, cx| Some(editor(&editors, language, cx)),
            )
            .contents(),
        )
        .child(status_bar(&code));
    let handle = ui.mount(app);
    // A sample shown, as the app's command shows one.
    code.text.set(sample_text(lines));
    code.language.set(Language::Rust);
    code.status.set(format!("A sample of {lines} lines"));
    for _ in 0..3 {
        ui.prepare_frame();
    }
    let find = |ui: &Ui, target: &str| driver::find(ui, &handle, target).expect(target);
    let editor = find(&ui, "editor");
    ui.input.focus(&ui.scene, Some(editor));
    let middle = code.text.with_untracked(String::len) / 2;
    ui.editor(editor).unwrap().set_selection(middle, middle);
    for _ in 0..2 {
        ui.prepare_frame();
    }
    if bench == "find" || bench == "find-new" {
        code.find_open.set(true);
        ui.prepare_frame();
        let field = find(&ui, "find");
        let bounds = ui.scene.borrow().hit_bounds(field);
        ui.input.note_gesture();
        driver::click_at(&mut ui, bounds);
        ui.dispatch(InputEvent::Text("Overflo".into()));
        for _ in 0..2 {
            ui.prepare_frame();
        }
    }
    let middle_of = |ui: &Ui| {
        let r = ui.scene.borrow().hit_bounds(find(ui, "editor"));
        (r.x + r.width / 2., r.y + r.height / 2.)
    };
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    let start = instructions();
    for k in 0..reps + 2 {
        match bench {
            "type" => {
                ui.dispatch(InputEvent::Text(if k % 2 == 0 { "x" } else { "y" }.into()));
            }
            "scroll" => {
                let (x, y) = middle_of(&ui);
                ui.dispatch(InputEvent::Scroll {
                    x,
                    y,
                    delta_x: 0.,
                    delta_y: if (k / 10) % 2 == 0 { 600. } else { -600. },
                });
            }
            "find" if k % 2 == 0 => {
                ui.dispatch(InputEvent::Text("w".into()));
            }
            "find" => driver::press(&mut ui, Key::Backspace, Modifiers::default()),
            "find-new" => {
                ui.dispatch(InputEvent::Text(char::from(b'a' + (k % 26) as u8).into()));
            }
            "select" if k % 2 == 0 => driver::press(&mut ui, Key::ArrowDown, shift),
            "select" => driver::press(&mut ui, Key::ArrowUp, shift),
            _ => panic!("BENCH is type, scroll, find, find-new or select, not {bench}"),
        }
        ui.prepare_frame();
    }
    let each = (instructions() - start) / (reps as u64 + 2);
    // Each interaction did what it is there for.
    let n = reps + 2;
    match bench {
        "type" => {
            let len = code.text.with_untracked(String::len);
            assert!(len == middle * 2 + n || len == middle * 2 + 1 + n, "typed");
        }
        "scroll" => {
            let offset = ui.editor(editor).unwrap().scroll_offset().1;
            assert!(offset > 0., "the editor scrolled");
        }
        "find" | "find-new" => {
            assert!(code.query.with_untracked(|q| q.starts_with("Overflo")));
        }
        _ => {}
    }
    eprintln!(
        "code rust {bench}: {n} interactions, {} bytes, {each} instructions each",
        code.text.with_untracked(String::len)
    );
}

fn luau(bench: &str, lines: usize, reps: usize) {
    use zgx_script::{ScriptHost, testing::TestApp};
    let mut app = TestApp::with_desktop(|runtime| ScriptHost::new(runtime, APP));
    let services = zgx_gpu::TextServices::new();
    services.install(&mut app.ui.scene.borrow_mut());
    app.ui.scene.borrow_mut().fonts_replaced();
    app.ui.scene.borrow_mut().resize(1100., 760.);
    app.frames(3);
    assert_eq!(app.error(), None);
    // The sample, as a file the app opens: the same text as the others'.
    let dir = std::env::temp_dir().join(format!("zgx-code-twin-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("sample.rs");
    std::fs::write(&path, sample_text(lines)).unwrap();
    app.desktop.clone().unwrap().pick([&path]);
    assert!(app.host.run_command("open"));
    assert!(app.wait_until(|h| h.text("status-message").starts_with("Opened")));
    let _ = std::fs::remove_dir_all(&dir);
    app.frames(3);
    let editor = app.find("editor").expect("the editor");
    app.ui.input.focus(&app.ui.scene, Some(editor));
    let middle = app.ui.editor(editor).unwrap().editor.borrow().len() / 2;
    app.ui.editor(editor).unwrap().set_selection(middle, middle);
    app.frames(2);
    if bench == "find" || bench == "find-new" {
        assert!(app.host.run_command("find"));
        app.frame();
        app.type_text("find", "Overflo");
        app.frames(2);
    }
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    let start = instructions();
    for k in 0..reps + 2 {
        match bench {
            "type" => {
                app.ui
                    .dispatch(InputEvent::Text(if k % 2 == 0 { "x" } else { "y" }.into()));
            }
            "scroll" => {
                let r = app.bounds("editor");
                app.ui.dispatch(InputEvent::Scroll {
                    x: r.x + r.width / 2.,
                    y: r.y + r.height / 2.,
                    delta_x: 0.,
                    delta_y: if (k / 10) % 2 == 0 { 600. } else { -600. },
                });
            }
            "find" if k % 2 == 0 => {
                app.ui.dispatch(InputEvent::Text("w".into()));
            }
            "find" => driver::press(&mut app.ui, Key::Backspace, Modifiers::default()),
            "find-new" => {
                app.ui
                    .dispatch(InputEvent::Text(char::from(b'a' + (k % 26) as u8).into()));
            }
            "select" if k % 2 == 0 => driver::press(&mut app.ui, Key::ArrowDown, shift),
            "select" => driver::press(&mut app.ui, Key::ArrowUp, shift),
            _ => panic!("BENCH is type, scroll, find, find-new or select, not {bench}"),
        }
        app.frame();
    }
    let each = (instructions() - start) / (reps as u64 + 2);
    assert_eq!(app.error(), None);
    eprintln!(
        "code luau {bench}: {} interactions, {each} instructions each",
        reps + 2
    );
}

/// Instructions this process has retired (macOS; 0 elsewhere): what the
/// interactions cost, apart from starting up.
fn instructions() -> u64 {
    #[cfg(target_os = "macos")]
    {
        // SAFETY: an `rusage_info_v4` to write, of this process.
        let mut info: libc::rusage_info_v4 = unsafe { std::mem::zeroed() };
        let at = (&raw mut info).cast();
        // SAFETY: as above.
        if unsafe { libc::proc_pid_rusage(libc::getpid(), libc::RUSAGE_INFO_V4, at) } == 0 {
            return info.ri_instructions;
        }
    }
    0
}

fn main() {
    let env = |name: &str, default: usize| {
        std::env::var(name)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(default)
    };
    let bench = std::env::var("BENCH").unwrap_or_else(|_| "type".into());
    let (lines, reps) = (env("LINES", 5000), env("REPS", 20));
    match std::env::var("ARM").as_deref() {
        Ok("luau") => luau(&bench, lines, reps),
        _ => rust(&bench, lines, reps),
    }
}
