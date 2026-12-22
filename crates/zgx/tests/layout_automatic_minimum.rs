//! A flex item shrinks no further than its content's min-content size
//! (CSS's `min-width: auto`): a word it cannot break keeps its width while
//! a sibling gives way. One that clips (a scroll container) may shrink to
//! nothing, as text that ends in an ellipsis may across (CSS's needs
//! `overflow: hidden`), and a minimum the item sets, `min_w(0.)` say, is its own. An
//! icon or an image that sets its size keeps it, as CSS's replaced elements
//! (`<img>`, `<canvas>`) do: its box holds no content to measure. An image
//! sized by its pixels keeps that natural size, as `<img>` does, unless its
//! minimum is set.
use zgx::{compose::prelude::*, scene::Align, scene::NodeId, scene::Rect, widgets::Ui};

const WORD: &str = "Unbreakable";

/// Mount `view` in a 400 px window; the bounds of its children.
fn children(view: View) -> Vec<Rect> {
    let mut ui = Ui::new(400., 300.);
    let _view = ui.mount(view);
    ui.prepare_frame();
    let scene = ui.scene.borrow();
    let id: NodeId = scene.children(scene.root())[0];
    scene
        .children(id)
        .iter()
        .map(|c| scene.bounds(*c))
        .collect()
}
/// The word's own width.
fn word_width() -> f32 {
    children(row().child(text(WORD).text_wrap(false)))[0].width
}
/// A 200 px row: a 180 px box, then `item`, both free to shrink.
fn squeezed(item: View) -> Vec<Rect> {
    children(
        row()
            .w(200.)
            .child(div().w(180.).h(10.).flex_shrink(1.))
            .child(item.flex_shrink(1.)),
    )
}

#[test]
fn a_word_keeps_its_width_and_its_sibling_gives_way() {
    let word = word_width();
    assert!(word > 40. && word < 200., "{word}");
    let rects = squeezed(text(WORD).text_wrap(false));
    assert_eq!(rects[1].width, word, "{rects:?}");
    assert!((rects[0].width - (200. - word)).abs() < 0.01, "{rects:?}");
}

#[test]
fn wrapping_text_shrinks_to_its_longest_word() {
    let word = word_width();
    let rects = squeezed(text(format!("a {WORD} b")).text_wrap(true));
    assert_eq!(rects[1].width, word, "{rects:?}");
}

#[test]
fn a_box_needs_what_its_content_needs() {
    let word = word_width();
    let rects = squeezed(row().px(5.).child(text(WORD).text_wrap(false)));
    assert_eq!(rects[1].width, word + 10., "{rects:?}");
}

#[test]
fn a_clipping_box_and_an_explicit_minimum_shrink_past_the_content() {
    // Both shrink in proportion to their sizes: a 180 px box and the word.
    let word = word_width();
    let share = |rects: &[Rect]| rects[1].width;
    let proportional = word - (180. + word - 200.) * word / (180. + word);
    for rects in [
        squeezed(row().overflow_hidden().child(text(WORD).text_wrap(false))),
        // Clipping one axis makes it a scroll container on both.
        squeezed(row().overflow_y_hidden().child(text(WORD).text_wrap(false))),
        squeezed(text(WORD).text_wrap(false).min_w(0.)),
    ] {
        assert!((share(&rects) - proportional).abs() < 0.01, "{rects:?}");
    }
}

#[test]
fn a_truncated_label_shrinks_past_its_longest_word() {
    // It gives way in proportion, as one that clips does; a styled
    // paragraph too.
    let word = word_width();
    let proportional = word - (180. + word - 200.) * word / (180. + word);
    for rects in [
        squeezed(text(WORD).truncate()),
        squeezed(rich_text().child(text_span(WORD)).truncate().into()),
    ] {
        assert!((rects[1].width - proportional).abs() < 0.01, "{rects:?}");
    }
}

/// Two lines of `a b WORD`, the last ending in an ellipsis if cut.
fn clamp2() -> View {
    text(format!("a b {WORD}"))
        .text_wrap(true)
        .line_clamp(2)
        .text_overflow(zgx::text_layout::TextOverflow::Ellipsis)
}

#[test]
fn cut_text_needs_what_css_measures() {
    // An ellipsis is drawn, not measured: as on the web, a truncated
    // label too narrow for its line needs the whole line.
    let word = word_width();
    let line = children(row().child(text(WORD).text_wrap(false)))[0].height;
    let narrow = children(column().w(40.).items_start().child(text(WORD).truncate()));
    assert!((narrow[0].width - word).abs() < 0.01, "{narrow:?}");
    assert!((narrow[0].height - line).abs() < 0.01, "{narrow:?}");
    // A clamp's min-content is its longest word, one past its clamp too,
    // and its clamp's lines tall: what a box holding it needs, squeezed.
    let clamped = children(row().w(0.).child(div().child(clamp2())));
    assert!((clamped[0].width - word).abs() < 0.01, "{clamped:?}");
    assert!((clamped[0].height - 2. * line).abs() < 0.01, "{clamped:?}");
    // Squeezed in a row it clips, as CSS's `overflow: hidden`: it gives
    // way entirely, still its clamp's lines tall.
    let squeezed = children(row().w(0.).child(clamp2()));
    assert_eq!(squeezed[0].width, 0., "{squeezed:?}");
    assert!(
        (squeezed[0].height - 2. * line).abs() < 0.01,
        "{squeezed:?}"
    );
}

#[test]
fn a_truncated_label_shrinks_in_rows_and_grids_taffy_lays_out() {
    // A gap lays the row out with taffy: the label still gives way.
    let word = word_width();
    let gapped = |label: View| {
        children(
            row()
                .w(200.)
                .gap_x(8.)
                .child(div().w(180.).h(10.).flex_shrink(1.).min_w(0.))
                .child(label.flex_shrink(1.)),
        )
    };
    let proportional = word - (180. + word - 192.) * word / (180. + word);
    let rects = gapped(text(WORD).truncate());
    assert!((rects[1].width - proportional).abs() < 0.01, "{rects:?}");
    assert_eq!(gapped(text(WORD).text_wrap(false))[1].width, word);
    // A grid's `1fr` track (`minmax(auto, 1fr)`) takes its share, where
    // the word would widen it. (`grid_cols(2)`'s are `minmax(0, 1fr)`, as
    // Tailwind's, which no word widens.)
    let tracks = |label: View| {
        children(
            column()
                .w(60.)
                .grid()
                .grid_template_columns("1fr 1fr".parse().unwrap())
                .child(label)
                .child(div().h(10.)),
        )
    };
    let rects = tracks(text(WORD).truncate());
    assert!((rects[0].width - 30.).abs() < 0.01, "{rects:?}");
    assert!(
        tracks(text(WORD).text_wrap(false))[0].width > 30.,
        "the word widens it"
    );
}

#[test]
fn a_paragraph_truncated_and_untruncated_again_gives_way_and_holds() {
    // A paragraph's truncation is its own (its kind), not its style:
    // turned on and off in place, by `set_kind` or a streamed
    // `set_leaf_kind`, in a plain row and in the rows and grids taffy lays
    // out. Taffy measures an item's min-content at no width, where a
    // truncated paragraph, wrapping or not, ends in an ellipsis that fits.
    use zgx::rich_text::{RichText, TextRun};
    use zgx::scene::NodeKind;
    use zgx::text_layout::{TextOptions, TextOverflow};
    type Parent = fn(View) -> View;
    let rows: [(Parent, usize); 3] = [
        (
            |label| {
                row()
                    .w(60.)
                    .child(div().w(180.).h(10.).flex_shrink(1.))
                    .child(label.flex_shrink(1.))
            },
            1,
        ),
        (
            |label| {
                row()
                    .w(60.)
                    .gap_x(8.)
                    .child(div().w(180.).h(10.).flex_shrink(1.).min_w(0.))
                    .child(label.flex_shrink(1.))
            },
            1,
        ),
        (
            |label| {
                column()
                    .w(60.)
                    .grid()
                    .grid_template_columns("1fr 1fr".parse().unwrap())
                    .child(label)
                    .child(div().h(10.))
            },
            0,
        ),
    ];
    let words = format!("{WORD} {WORD}");
    let paragraph = |overflow| NodeKind::RichText {
        text: RichText::new(
            words.as_str(),
            vec![TextRun {
                range: 0..words.len(),
                ..TextRun::default()
            }],
        )
        .unwrap()
        .with_options(TextOptions {
            overflow,
            ..TextOptions::default()
        })
        .into(),
    };
    for leaf in [false, true] {
        for (parent, at) in rows {
            let mut ui = Ui::new(400., 300.);
            let _view = ui.mount(parent(text(words.as_str()).text_wrap(true)));
            ui.prepare_frame();
            // The row's own child a paragraph, as a streamed reply's are.
            let label = {
                let scene = ui.scene.borrow();
                let id = scene.children(scene.root())[0];
                scene.children(id)[at]
            };
            let set = |ui: &mut Ui, overflow| {
                let mut scene = ui.scene.borrow_mut();
                if leaf {
                    scene.set_leaf_kind(label, paragraph(overflow));
                } else {
                    scene.set_kind(label, paragraph(overflow));
                }
                drop(scene);
                ui.prepare_frame();
                ui.scene.borrow().bounds(label).width
            };
            // Untruncated, it holds its longest word, wider than the room.
            let held = set(&mut ui, TextOverflow::Clip);
            assert!(held > 60., "{leaf} {at}: {held}");
            // Its share of the room by its whole width (33.05 beside the
            // 180 px box), well short of its word.
            let width = set(&mut ui, TextOverflow::Ellipsis);
            assert!(width < 34., "{leaf} {at}: {width}");
            assert_eq!(set(&mut ui, TextOverflow::Clip), held, "{leaf} {at}");
        }
    }
}

#[test]
fn truncated_texts_shrink_in_proportion_to_their_whole_widths() {
    // CSS's flex base size is an item's max-content width, not its width at
    // the room: in a 50 px row two truncated labels (no automatic minimum)
    // give way in proportion to their whole widths, not to what each showed
    // capped at 50.
    let long = "Hello wide words";
    let whole = children(row().child(text(long)).child(text("Hi")));
    let (a, b) = (whole[0].width, whole[1].width);
    let rects = children(
        row()
            .w(50.)
            .child(text(long).truncate())
            .child(text("Hi").truncate()),
    );
    let share = 50. * a / (a + b);
    assert!((rects[0].width - share).abs() < 0.01, "{rects:?}");
    assert!((rects[1].width - (50. - share)).abs() < 0.01, "{rects:?}");
}

#[test]
fn a_set_size_is_a_ceiling_on_the_automatic_minimum() {
    // A 30 px item holding the wider word needs no more than its 30.
    let rects = squeezed(row().w(30.).child(text(WORD).text_wrap(false)));
    assert!(rects[1].width <= 30., "{rects:?}");
}

#[test]
fn taffy_laid_out_rows_keep_the_same_minimum() {
    // A child's own alignment lays the row out with taffy.
    let word = word_width();
    let rects = squeezed(text(WORD).text_wrap(false).align_self(Align::Center));
    assert!((rects[1].width - word).abs() < 0.01, "{rects:?}");
    let wrapping = text(format!("a {WORD} b")).text_wrap(true);
    let rects = squeezed(wrapping.align_self(Align::Center));
    assert!((rects[1].width - word).abs() < 0.01, "{rects:?}");
}

#[test]
fn taffy_laid_out_lines_let_a_sized_empty_box_shrink_past_its_size() {
    // CSS's automatic minimum is the smaller of a set size and the
    // content's need: an empty 50 px box beside an unshrinkable grid gives
    // way to nothing, as on zgx's own path. Chrome: 300 and 0.
    let grid = div()
        .grid()
        .grid_template_columns("150 150".parse::<zgx::grid_tracks::GridTracks>().unwrap())
        .child(div().h(10.))
        .child(div().h(10.));
    let rects = children(row().w(200.).child(grid).child(div().w(50.).h(10.)));
    assert_eq!(
        (rects[0].width, rects[1].x, rects[1].width),
        (300., 300., 0.),
        "{rects:?}"
    );
    // Down a column, a hidden child sending it to taffy. Chrome: 150 and 0.
    let rects = children(
        column()
            .w(50.)
            .h(100.)
            .child(div().h(150.).flex_shrink(0.))
            .child(div().h(50.))
            .child(div().hidden()),
    );
    assert_eq!((rects[0].height, rects[1].height), (150., 0.), "{rects:?}");
}

#[test]
fn percentages_inside_a_content_sized_row_resolve_against_its_final_width() {
    // A row sized by what it holds: a percentage basis or minimum of a
    // child is cyclic while that is measured (its content's, here 0), then
    // resolves against the row's final width, which the line then fits
    // into. Chrome: 13.33 and 26.67 (a 50% basis, 20 of 40, shrinks with a
    // 40 px sibling by their bases), and 20 and 20 (a 50% minimum).
    let nested = |item: View| {
        let mut ui = Ui::new(400., 300.);
        let _view = ui.mount(
            row()
                .w(300.)
                .items_start()
                .child(row().child(item).child(div().w(40.).h(10.))),
        );
        ui.prepare_frame();
        let scene = ui.scene.borrow();
        let outer = scene.children(scene.root())[0];
        let inner = scene.children(outer)[0];
        scene
            .children(inner)
            .iter()
            .map(|c| scene.bounds(*c))
            .collect::<Vec<Rect>>()
    };
    let near = |a: f32, b: f32| (a - b).abs() < 0.01;
    let basis = nested(div().flex_basis(zgx::layout::Length::Percent(0.5)).h(10.));
    assert!(
        near(basis[0].width, 13.33) && near(basis[1].x, 13.33) && near(basis[1].width, 26.67),
        "{basis:?}"
    );
    let minimum = nested(div().min_w_percent(50.).h(10.));
    assert!(
        near(minimum[0].width, 20.) && near(minimum[1].x, 20.) && near(minimum[1].width, 20.),
        "{minimum:?}"
    );
}

#[test]
fn taffy_laid_out_rows_size_a_squeezed_wrapping_text_to_its_wrapped_height() {
    // Squeezed down to its longest word in a taffy-laid-out row, wrapping text
    // takes the height of its lines wrapped at that width, not the
    // one-word-per-line height from the min-content probe.
    let prose = "supercalifragilistic a b c d e f g h i j k l m n o p";
    let plain = children(
        row()
            .w(200.)
            .child(div().w(180.).h(10.).shrink_0())
            .child(text(prose).text_wrap(true)),
    );
    let taffy = children(
        row()
            .w(200.)
            .gap_x(8.)
            .child(div().w(180.).h(10.).shrink_0())
            .child(text(prose).text_wrap(true)),
    );
    assert!(
        (taffy[1].width - plain[1].width).abs() < 0.01,
        "{taffy:?} vs {plain:?}"
    );
    assert!(
        (taffy[1].height - plain[1].height).abs() < 0.01,
        "taffy height {} != plain height {}",
        taffy[1].height,
        plain[1].height
    );
}

#[test]
fn a_wrapping_row_needs_only_its_widest_child() {
    // Three 60 px chips that wrap: the row gives way down to one chip.
    let chip = || div().w(60.).h(10.).shrink_0();
    let chips = row().flex_wrap().child(chip()).child(chip()).child(chip());
    let rects = squeezed(chips);
    assert!(rects[1].width < 180., "{rects:?}");
    assert!(rects[1].width >= 60., "{rects:?}");
}

/// A 15 px icon.
fn icon() -> View {
    let source = std::sync::Arc::new(SvgData::new(&b"<svg viewBox='0 0 24 24'/>"[..]).unwrap());
    svg("Icon", source).size(15., 15.)
}

#[test]
fn an_icon_keeps_its_size_and_its_sibling_gives_way() {
    // A 200 px row: a 190 px box and the icon, 5 px too many.
    let rects = children(
        row()
            .w(200.)
            .child(div().w(190.).h(10.).flex_shrink(1.))
            .child(icon().flex_shrink(1.)),
    );
    assert_eq!((rects[1].width, rects[1].height), (15., 15.), "{rects:?}");
    assert!((rects[0].width - 185.).abs() < 0.01, "{rects:?}");
    // Across a column too.
    let rects = children(
        column()
            .h(100.)
            .child(div().w(10.).h(95.).flex_shrink(1.))
            .child(icon().flex_shrink(1.)),
    );
    assert_eq!(rects[1].height, 15., "{rects:?}");
}

#[test]
fn an_icon_in_a_padded_button_overflows_the_padding_centred_not_squashed() {
    // A 28 px square button whose 12 px padding leaves 4 px for content: the
    // icon stays 15 px, centred over the padding.
    let mut ui = Ui::new(400., 300.);
    let view = ui.mount(
        row()
            .size(28., 28.)
            .px(12.)
            .items_center()
            .justify_center()
            .child(icon().id("icon")),
    );
    ui.prepare_frame();
    let bounds = ui.scene.borrow().bounds(view.find("icon").unwrap());
    assert_eq!((bounds.width, bounds.height), (15., 15.), "{bounds:?}");
    assert!((bounds.x - 6.5).abs() < 0.01, "centred: {bounds:?}");
}

/// A 120 × 60 image sized by its pixels, 20 px of padding around them.
fn photo() -> View {
    let pixels =
        std::sync::Arc::new(zgx::image::ImageData::new(120, 60, vec![255; 120 * 60 * 4]).unwrap());
    image("Photo", pixels).p(20.).flex_shrink(1.)
}

#[test]
fn an_image_keeps_its_natural_size_unless_its_minimum_is_set() {
    // CSS's `<img>` with no width: its natural size is its automatic
    // minimum, so the 180 px box gives way to its 160...
    let rects = squeezed(photo());
    assert_eq!(rects[1].width, 160., "{rects:?}");
    assert!((rects[0].width - 40.).abs() < 0.01, "{rects:?}");
    // ...and `min_w(0.)` (`min-width: 0`) lets it shrink with the box, in
    // proportion to their sizes, as `object-fit` then fits its pixels in.
    let rects = squeezed(photo().min_w(0.));
    let proportional = 160. - 140. * 160. / 340.;
    assert!((rects[1].width - proportional).abs() < 0.01, "{rects:?}");
}

#[test]
fn taffy_laid_out_rows_keep_an_icons_size() {
    // A child's own alignment lays the row out with taffy.
    let rects = children(
        row()
            .w(200.)
            .child(div().w(190.).h(10.).flex_shrink(1.))
            .child(icon().flex_shrink(1.).align_self(Align::Center)),
    );
    assert_eq!(rects[1].width, 15., "{rects:?}");
}

/// Down a column, an item's floor is the lesser of its height and its
/// content's at its own width (CSS's `min-height: auto`): a card 56 wide
/// whose text is four lines at that width keeps the 40 it sets, and one of
/// two lines its 36, past the 30 its column has room for, however the
/// column aligns it. Measured at the column's width, its text was one line,
/// and the column shrank it to the room it had.
#[test]
fn down_a_column_a_box_needs_its_content_at_its_own_width() {
    use zgx::scene::{Color, Layout, NodeKind, Scene, Style};
    // 7 points a character, 18 a line, wrapped at the room it is given.
    fn measure(text: &str, _: f32, limit: Option<f32>) -> (f32, f32) {
        let width = text.len() as f32 * 7.;
        let room = limit.unwrap_or(width).max(7.);
        (width.min(room), (width / room).ceil().max(1.) * 18.)
    }
    // 16 words: 224 wide on one line; at 56, 4 lines (72), or 5 (90) at the
    // 52 inside a padding of 2. 6 words: 84 wide; at 56, 2 lines (36).
    for (words, padding, height) in [(16, 0., 40.), (16, 2., 40.), (6, 0., 36.)] {
        let words = "w ".repeat(words);
        for align in [Align::Center, Align::Stretch, Align::Start] {
            let mut scene = Scene::new(300., 600.);
            scene.set_text_measurer(measure);
            let root = scene.root();
            let column = scene.append(
                root,
                NodeKind::Container(Layout::Column),
                Style {
                    height: Some(60.),
                    align,
                    ..Style::default()
                },
            );
            let card = scene.append(
                column,
                NodeKind::Container(Layout::Column),
                Style {
                    width: Some(56.),
                    height: Some(40.),
                    padding,
                    ..Style::default()
                },
            );
            scene.append(
                card,
                NodeKind::Text {
                    text: words.as_str().into(),
                    color: Color(0, 0, 0, 255),
                    font_size: 14.,
                },
                Style {
                    text_wrap: true,
                    ..Style::default()
                },
            );
            scene.append(
                column,
                NodeKind::Container(Layout::Column),
                Style {
                    height: Some(30.),
                    flex_shrink: 0.,
                    ..Style::default()
                },
            );
            scene.flush();
            let bounds = scene.bounds(card);
            assert_eq!(
                (bounds.width, bounds.height),
                (56., height),
                "{align:?}, padding {padding}, {} characters",
                words.len()
            );
        }
    }
}
