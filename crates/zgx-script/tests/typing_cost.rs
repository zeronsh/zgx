//! What a key costs in a long highlighted draft: as many script calls as in
//! a short one. What each line leaves the next (its highlighter's state)
//! depends on the text alone, so a new wrap width (a resize, or layout's
//! rounding landing a width on a neighbouring float, which the editor no
//! longer redraws for) keeps it: the next draw asks the highlighter for the
//! lines it shows, not for every line above them again.
mod common;
use common::Harness;
use zgx::input::InputEvent;

const CODE: &str = r##"
    local text = ui.state("text", TEXT)
    local w = ui.state("w", 300)
    ui.command { id = "creep", run = function() w:set(300.0002) end }
    ui.command { id = "narrow", run = function() w:set(240) end }
    return ui.column {
        w = 400, h = 400,
        ui.textarea { id = "draft", value = text, w = w, h = 120, p = 0,
            text_size = 10, line_height = 20, wrap = true,
            highlight = function(line, state)
                if line == "```" then
                    return {}, if state == "code" then 0 else "code"
                end
                return {}, state
            end },
    }
"##;

/// Script calls of each step, in a draft of `lines` lines typed into at its
/// end: a key; a width changed by less than rounding, then a key; a width
/// changed for real, then a key.
fn costs(lines: usize) -> [u64; 3] {
    let mut text: Vec<String> = (0..lines)
        .map(|i| format!("line {i} with some words that go on for a while here"))
        .collect();
    text.insert(lines / 2, "```".into());
    let text = text.join("\n");
    let mut h = Harness::inline(&CODE.replace("TEXT", &format!("{text:?}")));
    h.frames(4);
    assert_eq!(h.error(), None);
    let node = h.find("draft").expect("the draft");
    let editor = h.ui.editor(node).unwrap();
    editor.set_selection(text.len(), text.len());
    h.ui.input.focus(&h.ui.scene, Some(node));
    h.frames(4);
    let step = |h: &mut Harness, command: Option<&str>| {
        let before = h.calls();
        if let Some(command) = command {
            assert!(h.host.run_command(command));
            h.frames(4);
        }
        h.ui.dispatch(InputEvent::Text("x".into()));
        h.frames(2);
        h.calls() - before
    };
    let typed = step(&mut h, None);
    let crept = step(&mut h, Some("creep"));
    let narrowed = step(&mut h, Some("narrow"));
    assert!(editor.editor.borrow().text().ends_with("xxx"));
    [typed, crept, narrowed]
}

#[test]
fn a_key_in_a_long_highlighted_draft_costs_what_it_does_in_a_short_one() {
    let (short, long) = (costs(20), costs(5000));
    println!(
        "script calls (a key; rounding, a key; a resize, a key): 20 lines {short:?}, 5000 lines {long:?}"
    );
    assert_eq!(long, short, "5,000 lines against 20");
    assert!(short.iter().all(|&calls| calls <= 8), "{short:?}");
}
