use zgx::{
    compose::prelude::*,
    scene::{Color, NodeKind},
    widgets::Ui,
};
#[test]
fn inline_children_inherit_and_reactive_updates_keep_one_paragraph() {
    let mut ui = Ui::new(400., 200.);
    let value = ui.signal(String::from(" 世界"));
    let source = value.clone();
    let handle = ui.mount(
        column()
            .text_size(20.)
            .text_color(Color(20, 40, 60, 255))
            .font_weight(600)
            .child(
                rich_text_signal(move || {
                    vec![
                        text_span("Hello").text_color(Color(255, 0, 0, 255)),
                        text_span(source.get()).italic(true),
                    ]
                })
                .id("rich")
                .w(110.)
                .text_wrap(true),
            ),
    );
    ui.prepare_frame();
    let owner = handle.find("rich").unwrap();
    let node = ui.scene.borrow().children(owner)[0];
    let read = || {
        let scene = ui.scene.borrow();
        let NodeKind::RichText { text } = scene.kind(node) else {
            panic!()
        };
        text.clone()
    };
    let initial = read();
    assert_eq!(initial.text(), "Hello 世界");
    assert_eq!(initial.runs().len(), 2);
    assert_eq!(initial.runs()[0].font.weight, 600);
    assert_eq!(initial.runs()[1].color, Color(20, 40, 60, 255));
    assert!(initial.runs()[1].font.italic);
    ui.scene.borrow_mut().flush();
    value.set(" 世界".into());
    assert!(ui.scene.borrow_mut().flush().is_idle());
    value.set(" streaming longer words".into());
    ui.prepare_frame();
    assert_eq!(handle.find("rich"), Some(owner));
    assert!(read().text().ends_with("words"));
    assert!(ui.scene.borrow().bounds(node).height > 28.);
    ui.remove(handle.node());
    value.set("removed".into());
    assert!(!ui.scene.borrow().contains(node));
}
#[test]
fn rich_builder_owns_inline_children_and_empty_spans_are_ignored() {
    let mut ui = Ui::new(200., 100.);
    let handle = ui.mount(
        rich_text()
            .child(text_span(""))
            .child(text_span("mixed").text_size(24.))
            .child(text_span(" style").font_weight(700))
            .into(),
    );
    ui.prepare_frame();
    let scene = ui.scene.borrow();
    let NodeKind::RichText { text } = scene.kind(scene.children(handle.node())[0]) else {
        panic!()
    };
    assert_eq!(text.text(), "mixed style");
    assert_eq!(text.runs().len(), 2);
    assert_eq!(scene.children(handle.node()).len(), 1);
}

#[test]
fn inherited_color_changes_only_paint_and_font_size_reflows() {
    let mut ui = Ui::new(300., 150.);
    let color = ui.signal(Color(220, 30, 30, 255));
    let size = ui.signal(16.);
    let read_color = color.clone();
    let read_size = size.clone();
    let view = ui.mount(
        column()
            .reactive_style(move || {
                Styles::new()
                    .text_color(read_color.get())
                    .text_size(read_size.get())
            })
            .child(
                rich_text()
                    .id("text")
                    .child(text_span("inherited"))
                    .child(text_span(" reset").text_size(12.)),
            ),
    );
    ui.prepare_frame();
    ui.scene.borrow_mut().flush();
    color.set(Color(30, 220, 30, 255));
    ui.prepare_frame();
    let frame = ui.scene.borrow_mut().flush();
    assert_eq!(frame.layout_nodes, 0);
    assert!(!frame.damage.is_empty());
    let node = ui.scene.borrow().children(view.find("text").unwrap())[0];
    let before = ui.scene.borrow().bounds(node);
    size.set(28.);
    ui.prepare_frame();
    assert!(ui.scene.borrow().bounds(node).width > before.width);
    let scene = ui.scene.borrow();
    let NodeKind::RichText { text } = scene.kind(node) else {
        panic!()
    };
    assert_eq!(text.runs()[1].font_size, 12.);
}

/// A chip's padding takes room in its line: padding that changes measures
/// its paragraph again (it was kept as measured, only colours changing).
#[test]
fn a_spans_padding_that_changes_measures_its_paragraph_again() {
    let mut ui = Ui::new(300., 150.);
    let padding = ui.signal(4_f32);
    let read = padding.clone();
    let view =
        ui.mount(row().text_size(10.).child(
            rich_text_signal(move || vec![text_span("ab").padding(read.get(), 0.)]).id("chip"),
        ));
    ui.prepare_frame();
    let width = |ui: &Ui| ui.scene.borrow().bounds(view.find("chip").unwrap()).width;
    // Two cells of 6, and the padding either side.
    assert_eq!(width(&ui), 20.);
    padding.set(14.);
    ui.prepare_frame();
    assert_eq!(width(&ui), 40.);
}
#[test]
fn styled_inline_button_label_is_accessible_and_updates() {
    let mut ui = Ui::new(200., 100.);
    let value = ui.signal(String::from("Save"));
    let read = value.clone();
    let view = ui.mount(button().child(rich_text_signal(move || {
        vec![text_span(read.get()).font_bold(), text_span(" file")]
    })));
    ui.prepare_frame();
    assert_eq!(
        ui.semantics.borrow().get(view.node()).unwrap().label,
        "Save file"
    );
    value.set("Open".into());
    assert_eq!(
        ui.semantics.borrow().get(view.node()).unwrap().label,
        "Open file"
    );
}

#[test]
fn wrapped_links_use_real_fragments_one_tab_stop_and_owned_callbacks() {
    use std::{cell::Cell, rc::Rc};
    use zgx::{
        input::{InputEvent, Key, Modifiers, PointerButton},
        semantics::Role,
    };
    let mut ui = Ui::new(200., 200.);
    let clicks = Rc::new(Cell::new(0));
    let clicked = clicks.clone();
    let view = ui.mount(
        rich_text()
            .w(90.)
            .p(7.)
            .text_size(16.)
            .text_wrap(true)
            .child(text_span("plain "))
            .child(text_span("many link words").on_click(move || clicked.set(clicked.get() + 1)))
            .child(text_span(" tail"))
            .into(),
    );
    ui.prepare_frame();
    let links: Vec<_> = ui
        .semantics
        .borrow()
        .iter()
        .filter(|(_, s)| matches!(s.role, Role::Link | Role::Button))
        .map(|(id, _)| id)
        .collect();
    assert_eq!(links.len(), 1);
    let link = links[0];
    let fragments = ui.scene.borrow().children(link).to_vec();
    assert!(!fragments.is_empty());
    let r = ui.scene.borrow().bounds(*fragments.last().unwrap());
    ui.dispatch(InputEvent::PointerDown {
        x: r.x + r.width / 2.,
        y: r.y + r.height / 2.,
        button: PointerButton::Primary,
    });
    ui.dispatch(InputEvent::PointerUp {
        x: r.x + r.width / 2.,
        y: r.y + r.height / 2.,
        button: PointerButton::Primary,
    });
    assert_eq!(clicks.get(), 1);
    assert_eq!(ui.input.focused(), Some(link));
    ui.dispatch(InputEvent::KeyDown {
        key: Key::Enter,
        modifiers: Modifiers::default(),
        repeat: false,
    });
    ui.dispatch(InputEvent::KeyUp {
        key: Key::Enter,
        modifiers: Modifiers::default(),
    });
    assert_eq!(clicks.get(), 2);
    ui.set_disabled(view.node(), true);
    ui.input.dispatch_to(&ui.scene, link, InputEvent::Activate);
    assert_eq!(clicks.get(), 2);
    ui.remove(view.node());
    assert!(!ui.scene.borrow().contains(link));
    assert!(ui.input.focused().is_none());
}

#[test]
fn link_geometry_reuses_shape_until_text_width_or_backend_changes() {
    use std::{cell::Cell, rc::Rc};
    use zgx::{semantics::Role, text_layout::FallbackTextLayout};
    let mut ui = Ui::new(400., 200.);
    let calls = Rc::new(Cell::new(0));
    let count = calls.clone();
    ui.scene
        .borrow_mut()
        .set_rich_text_shaper(move |rich, width| {
            count.set(count.get() + 1);
            Box::new(FallbackTextLayout::with_rich(rich, width))
        });
    let view = ui.mount(
        rich_text()
            .w(200.)
            .child(text_span("link words").on_click(|| {}))
            .into(),
    );
    ui.prepare_frame();
    let initial = calls.get();
    assert!(initial > 0);
    ui.prepare_frame();
    assert_eq!(calls.get(), initial);
    let link = ui
        .semantics
        .borrow()
        .iter()
        .find(|(_, s)| matches!(s.role, Role::Link | Role::Button))
        .unwrap()
        .0;
    ui.input.focus(&ui.scene, Some(link));
    ui.prepare_frame();
    assert_eq!(calls.get(), initial);
    ui.refresh_text_geometry();
    ui.prepare_frame();
    assert!(calls.get() > initial);
    ui.remove(view.node());
    let after = calls.get();
    ui.refresh_text_geometry();
    assert_eq!(calls.get(), after);
}

#[test]
fn font_features_and_ordered_fallbacks_inherit_reset_and_normalize() {
    use zgx::text_layout::{FontFamily, FontFeatures};
    let mut ui = Ui::new(400., 200.);
    let settings = ui.signal(FontFeatures::new([(*b"liga", 0), (*b"kern", 1)]));
    let source = settings.clone();
    let view = ui.mount(
        column()
            .reactive_style(move || Styles::new().font_features(source.get()))
            .font_fallbacks(vec![FontFamily::Serif, FontFamily::Monospace])
            .child(
                rich_text().id("rich").child(text_span("inherit")).child(
                    text_span("reset")
                        .font_features(FontFeatures::default())
                        .font_fallbacks(Vec::new()),
                ),
            ),
    );
    ui.prepare_frame();
    let node = ui.scene.borrow().children(view.find("rich").unwrap())[0];
    {
        let scene = ui.scene.borrow();
        let NodeKind::RichText { text } = scene.kind(node) else {
            panic!()
        };
        assert_eq!(text.runs()[0].font.features, settings.get());
        assert_eq!(
            text.runs()[0].font.fallbacks.as_ref(),
            &[FontFamily::Serif, FontFamily::Monospace]
        );
        assert!(text.runs()[1].font.features.settings().is_empty());
        assert!(text.runs()[1].font.fallbacks.is_empty());
    }
    ui.scene.borrow_mut().flush();
    settings.set(FontFeatures::new([
        (*b"kern", 1),
        (*b"liga", 1),
        (*b"liga", 0),
    ]));
    ui.prepare_frame();
    assert!(ui.scene.borrow_mut().flush().is_idle());
    settings.set(FontFeatures::new([(*b"liga", 1)]));
    ui.prepare_frame();
    assert!(ui.scene.borrow_mut().flush().layout_nodes > 0);
}

#[test]
fn display_clamping_reflows_retained_text_but_never_editor_documents() {
    let mut ui = Ui::new(220., 400.);
    let lines = ui.signal(2_u32);
    let source = lines.clone();
    let value = ui.signal("one two three four five six seven eight nine ten".to_string());
    let text = value.get();
    let view = ui.mount(
        column()
            .w(90.)
            .reactive_style(move || {
                Styles::new()
                    .line_clamp(source.get())
                    .text_overflow(if source.get() == 0 {
                        TextOverflow::Clip
                    } else {
                        TextOverflow::Ellipsis
                    })
            })
            .child(
                rich_text()
                    .id("rich")
                    .text_wrap(true)
                    .child(text_span(text.clone())),
            )
            .child(zgx::compose::text(text.clone()).id("plain").text_wrap(true))
            .child(text_area("Editor", value.clone()).id("editor").h(100.)),
    );
    ui.prepare_frame();
    let rich = ui.scene.borrow().children(view.find("rich").unwrap())[0];
    let plain = view.find("plain").unwrap();
    let initial = ui.scene.borrow().bounds(rich).height;
    assert!(initial <= 46., "two fallback lines");
    assert_eq!(
        ui.semantics.borrow().get(plain).unwrap().label.as_str(),
        text.as_str()
    );
    lines.set(0);
    ui.prepare_frame();
    assert!(ui.scene.borrow().bounds(rich).height > initial);
    assert_eq!(value.get(), text);
    assert_eq!(
        ui.scene
            .borrow()
            .style(view.find("editor").unwrap())
            .text_options,
        Default::default()
    );
}

#[test]
fn immutable_rich_options_are_authoritative_over_plain_text_style_options() {
    use zgx::{
        rich_text::{RichText, TextRun},
        scene::{Scene, Style},
    };
    let mut scene = Scene::new(200., 200.);
    let value = "one two three four five six seven eight";
    let one = TextOptions {
        overflow: TextOverflow::Clip,
        line_clamp: std::num::NonZeroU32::new(1),
    };
    let two = TextOptions {
        line_clamp: std::num::NonZeroU32::new(2),
        ..one
    };
    let rich = RichText::new(
        value,
        vec![TextRun {
            range: 0..value.len(),
            ..Default::default()
        }],
    )
    .unwrap()
    .with_options(two);
    let style = Style {
        width: Some(60.),
        text_options: one,
        ..Default::default()
    };
    let rich = scene.append(
        scene.root(),
        NodeKind::RichText {
            text: std::sync::Arc::new(rich),
        },
        style.clone(),
    );
    let plain = scene.append(
        scene.root(),
        NodeKind::Text {
            text: value.into(),
            font_size: 16.,
            color: Color(255, 255, 255, 255),
        },
        style,
    );
    scene.flush();
    assert_eq!(scene.bounds(rich).height, 46.);
    assert_eq!(scene.bounds(plain).height, 23.);
}

/// A clicked span is underlined at rest, as a link is, unless it says not
/// (`no_underline`, Luau's `underline = false`): a chip that is clicked.
#[test]
fn a_clicked_span_is_underlined_unless_it_says_not() {
    let underlined = |span: TextSpan| {
        let mut ui = Ui::new(400., 100.);
        let handle = ui.mount(column().child(rich_text().child(span).id("rich")));
        ui.prepare_frame();
        let owner = handle.find("rich").unwrap();
        let scene = ui.scene.borrow();
        let NodeKind::RichText { text } = scene.kind(scene.children(owner)[0]) else {
            panic!()
        };
        text.runs()[0].underline.is_some()
    };
    assert!(underlined(text_span("chat.rs").on_click(|| {})));
    assert!(!underlined(
        text_span("chat.rs").on_click(|| {}).no_underline()
    ));
    assert!(!underlined(text_span("chat.rs")));
}

/// A span's colour read on its own (`text_color_live`, a script's colour
/// function): as it changes, the paragraph shows recoloured, shaped as it was.
/// Its spans aren't made again and nothing lays out; made again for its text,
/// it goes on following the colour.
#[test]
fn a_live_colour_recolours_the_paragraph_without_making_its_spans_again() {
    use std::{cell::Cell, rc::Rc};
    let mut ui = Ui::new(400., 100.);
    let tint = ui.signal(Color(200, 0, 0, 255));
    let words = ui.signal(String::from("tinted"));
    let made = Rc::new(Cell::new(0));
    let (live, text, count) = (tint.clone(), words.clone(), made.clone());
    let handle = ui.mount(
        column().text_color(Color(10, 10, 10, 255)).child(
            rich_text_signal(move || {
                count.set(count.get() + 1);
                let live = live.clone();
                vec![
                    text_span("Plain "),
                    text_span(text.get()).text_color_live(move || Some(live.get().into())),
                ]
            })
            .id("rich"),
        ),
    );
    ui.prepare_frame();
    let node = ui.scene.borrow().children(handle.find("rich").unwrap())[0];
    let colours = || {
        let scene = ui.scene.borrow();
        let NodeKind::RichText { text } = scene.kind(node) else {
            panic!()
        };
        text.runs().iter().map(|run| run.color).collect::<Vec<_>>()
    };
    assert_eq!(colours(), [Color(10, 10, 10, 255), Color(200, 0, 0, 255)]);
    let (made_before, bounds) = (made.get(), ui.scene.borrow().bounds(node));
    ui.scene.borrow_mut().flush();
    tint.set(Color(0, 0, 200, 255));
    ui.prepare_frame();
    assert_eq!(colours(), [Color(10, 10, 10, 255), Color(0, 0, 200, 255)]);
    assert_eq!(made.get(), made_before, "its spans weren't made again");
    let report = ui.scene.borrow_mut().flush();
    assert_eq!(report.layout_nodes, 0, "nothing laid out");
    assert!(!report.damage.is_empty(), "the recoloured run repaints");
    assert_eq!(ui.scene.borrow().bounds(node), bounds);
    // Only the recoloured run's box is damaged (a point wider each way, for
    // its glyphs' overhang, then out to whole points), not the paragraph's.
    let run = ui
        .scene
        .borrow()
        .text_range_area(node, "Plain ".len().."Plain tinted".len())
        .unwrap();
    for rect in &report.damage {
        assert!(
            rect.x >= run.x - 2.
                && rect.y >= run.y - 2.
                && rect.x + rect.width <= run.x + run.width + 2.
                && rect.y + rect.height <= run.y + run.height + 2.,
            "{rect:?} reaches past the run's box {run:?}"
        );
    }
    let damaged: f32 = report.damage.iter().map(|r| r.width * r.height).sum();
    assert!(
        damaged < bounds.width * bounds.height,
        "damaged {damaged} pt², the paragraph's box {bounds:?}"
    );
    // Made again for its text: the colour as it is, and followed still.
    words.set("tinted, longer".into());
    ui.prepare_frame();
    assert_eq!(made.get(), made_before + 1);
    assert_eq!(colours()[1], Color(0, 0, 200, 255));
    tint.set(Color(0, 160, 0, 255));
    ui.prepare_frame();
    assert_eq!(colours()[1], Color(0, 160, 0, 255));
    assert_eq!(made.get(), made_before + 1);
    // Gone with the paragraph: a change after reaches nothing.
    ui.remove(handle.node());
    tint.set(Color(1, 2, 3, 255));
    ui.prepare_frame();
}

/// The runs of the paragraph `node` shows, by colour.
fn run_colours(ui: &Ui, node: zgx::scene::NodeId) -> Vec<Color> {
    let scene = ui.scene.borrow();
    let NodeKind::RichText { text } = scene.kind(node) else {
        panic!("not a paragraph")
    };
    text.runs().iter().map(|run| run.color).collect()
}

/// A live colour on a line with text both ways (`ABC אבג` live, `דהו DEF`
/// not): the Hebrew of the live span lies right of the caret at its end,
/// so the line's damage reaches across it all, not between the carets.
#[test]
fn a_live_colour_on_a_line_both_ways_damages_the_whole_line() {
    let mut ui = Ui::new(400., 100.);
    let tint = ui.signal(Color(200, 0, 0, 255));
    let live = tint.clone();
    let handle = ui.mount(
        column().child(
            rich_text_signal(move || {
                let live = live.clone();
                vec![
                    text_span("ABC אבג").text_color_live(move || Some(live.get().into())),
                    text_span("דהו DEF"),
                ]
            })
            .id("rich"),
        ),
    );
    ui.prepare_frame();
    let node = ui.scene.borrow().children(handle.find("rich").unwrap())[0];
    let line = ui
        .scene
        .borrow()
        .text_range_area(node, 0.."ABC אבגדהו DEF".len())
        .unwrap();
    ui.scene.borrow_mut().flush();
    tint.set(Color(0, 0, 200, 255));
    ui.prepare_frame();
    assert_eq!(run_colours(&ui, node)[0], Color(0, 0, 200, 255));
    let report = ui.scene.borrow_mut().flush();
    let left = report.damage.iter().map(|r| r.x).fold(f32::MAX, f32::min);
    let right = report
        .damage
        .iter()
        .map(|r| r.x + r.width)
        .fold(f32::MIN, f32::max);
    assert!(
        left <= line.x && right >= line.x + line.width,
        "damage {:?} short of the line {line:?}",
        report.damage
    );
}

/// A live colour on a span whose icon is drawn in its text's colour
/// (`currentColor`): read by the paragraph, which is made again as it
/// changes, so the icon is made in it too, not left in the colour before.
#[test]
fn a_live_colour_with_an_icon_in_its_colour_makes_the_paragraph_again() {
    use std::{cell::Cell, rc::Rc};
    let mut ui = Ui::new(400., 100.);
    let tint = ui.signal(Color(200, 0, 0, 255));
    let made = Rc::new(Cell::new(0));
    let (live, count) = (tint.clone(), made.clone());
    let svg = std::sync::Arc::new(
        zgx::svg::SvgData::new(
            &br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1 1"><rect width="1" height="1" fill="currentColor"/></svg>"#[..],
        )
        .unwrap()
        .current_color(),
    );
    let handle = ui.mount(
        column().child(
            rich_text_signal(move || {
                count.set(count.get() + 1);
                let live = live.clone();
                let icon = zgx::compose::SpanIcon {
                    svg: svg.clone(),
                    size: 10.,
                    gap: 2.,
                    tint: None,
                    bg: None,
                    radius: 0.,
                    pad: 0.,
                };
                vec![
                    text_span("file")
                        .icon(icon)
                        .text_color_live(move || Some(live.get().into())),
                ]
            })
            .id("rich"),
        ),
    );
    ui.prepare_frame();
    let node = ui.scene.borrow().children(handle.find("rich").unwrap())[0];
    assert!(run_colours(&ui, node).contains(&Color(200, 0, 0, 255)));
    let before = made.get();
    tint.set(Color(0, 0, 200, 255));
    ui.prepare_frame();
    assert_eq!(made.get(), before + 1, "made again, its icon with it");
    assert!(run_colours(&ui, node).contains(&Color(0, 0, 200, 255)));
}

/// A link whose live colour and hover colour are both red, recoloured blue
/// and then hovered: it shows its hover's red, though the paragraph made
/// for the hover equals the one last written (red), as the scene doesn't.
#[test]
fn a_hovered_link_shows_its_hover_colour_after_a_live_recolour() {
    let mut ui = Ui::new(400., 100.);
    let red = Color(200, 0, 0, 255);
    let tint = ui.signal(red);
    let live = tint.clone();
    let handle = ui.mount(
        column().child(
            rich_text_signal(move || {
                let live = live.clone();
                vec![
                    text_span("link")
                        .on_click(|| {})
                        .hover(zgx::compose::SpanHover {
                            underline: None,
                            text_color: Some(red.into()),
                        })
                        .text_color_live(move || Some(live.get().into())),
                ]
            })
            .id("rich"),
        ),
    );
    ui.prepare_frame();
    let node = ui.scene.borrow().children(handle.find("rich").unwrap())[0];
    let shown = |ui: &Ui| {
        run_colours(ui, node)
            .into_iter()
            .find(|c| c.0 > 0 || c.2 > 0)
    };
    assert_eq!(shown(&ui), Some(red));
    tint.set(Color(0, 0, 200, 255));
    ui.prepare_frame();
    assert_eq!(shown(&ui), Some(Color(0, 0, 200, 255)));
    let area = ui
        .scene
        .borrow()
        .text_range_area(node, 0.."link".len())
        .unwrap();
    ui.dispatch(zgx::input::InputEvent::PointerMove {
        x: area.x + area.width / 2.,
        y: area.y + area.height / 2.,
    });
    ui.prepare_frame();
    assert_eq!(shown(&ui), Some(red), "the hover's colour shows");
}

/// A rebuild that makes a second live span non-empty, in the flush that
/// changes the first one's colour: the first's function runs once, for the
/// effect made for the two, not first for the one let go.
#[test]
fn a_live_span_appearing_reads_the_others_colours_once() {
    use std::{cell::Cell, rc::Rc};
    let mut ui = Ui::new(400., 100.);
    let on = ui.signal(false);
    let reads = Rc::new(Cell::new(0));
    let (first, counted) = (on.clone(), reads.clone());
    let colour: Rc<dyn Fn() -> Option<zgx::theme::Themed<Color>>> = Rc::new(move || {
        counted.set(counted.get() + 1);
        Some(
            if first.get() {
                Color(0, 0, 200, 255)
            } else {
                Color(200, 0, 0, 255)
            }
            .into(),
        )
    });
    let second: Rc<dyn Fn() -> Option<zgx::theme::Themed<Color>>> =
        Rc::new(|| Some(Color(0, 160, 0, 255).into()));
    let shown = on.clone();
    let handle = ui.mount(
        column().child(
            rich_text_signal(move || {
                let more = if shown.get() { "more" } else { "" };
                vec![
                    text_span("Row "),
                    text_span("coloured").text_color_live_shared(colour.clone()),
                    text_span(more).text_color_live_shared(second.clone()),
                ]
            })
            .id("rich"),
        ),
    );
    ui.prepare_frame();
    let node = ui.scene.borrow().children(handle.find("rich").unwrap())[0];
    assert_eq!(run_colours(&ui, node)[1], Color(200, 0, 0, 255));
    let before = reads.get();
    on.set(true);
    ui.prepare_frame();
    assert_eq!(
        run_colours(&ui, node)[1..],
        [Color(0, 0, 200, 255), Color(0, 160, 0, 255)]
    );
    assert_eq!(reads.get(), before + 1, "read once for the change");
}
