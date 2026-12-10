//! A row aligning its children by their baselines (`items_baseline`) lines
//! up their first lines' baselines where Chrome does (the parity harness's
//! `geo_text_flex`): each text's baseline where the renderer draws it, a
//! box's its first child's, an empty box's its bottom edge. Taffy was told
//! no child's baseline and aligned each by its bottom edge, as `items_end`.

use zgx::scene::*;
use zgx::text_layout::{FontFamily, FontStyle, LineHeight};
use zgx_gpu::{GpuRenderer, text::FontData};

const GEIST: &[u8] = include_bytes!("fonts/GeistVariable-subset.ttf");

#[test]
fn a_baseline_row_lines_up_first_baselines_as_chrome_does() {
    let gpu = GpuRenderer::new(16, 16).expect("a GPU adapter");
    FontData::new(GEIST.to_vec())
        .unwrap()
        .install(&mut gpu.text_system().borrow_mut());
    // At 2x Body's baseline is 13.5 down (13 px Geist in an 18 px line,
    // rounded in device pixels), 20.5 with its padding: the others sit half
    // a pixel lower to meet it, as in Chrome.
    for (scale, expected, height) in [
        (1., [8., 0., 0., 10.], 26.),
        (2., [8.5, 0.5, 0., 10.5], 26.5),
    ] {
        let mut scene = Scene::new(400., 200.);
        scene.set_pixel_scale(scale);
        gpu.install_text(&mut scene);
        let row = scene.append(
            scene.root(),
            NodeKind::Container(Layout::Row),
            Style {
                width: Some(300.),
                align: Align::Baseline,
                gap: 6.,
                ..Style::default()
            },
        );
        let label = |scene: &mut Scene, parent, text: &str, size: f32, line: f32| {
            let id = scene.append(
                parent,
                NodeKind::Text {
                    text: text.into(),
                    color: Color(0, 0, 0, 255),
                    font_size: size,
                },
                Style::default(),
            );
            scene.set_font(
                id,
                FontStyle {
                    family: FontFamily::Named("Geist".into()),
                    line_height: LineHeight::px(line),
                    ..Default::default()
                },
            );
            id
        };
        let small = label(&mut scene, row, "Small", 11., 16.);
        let larger = label(&mut scene, row, "Larger", 20., 26.);
        // A box's baseline is its first child's: 7 down, then the text's.
        let padded = scene.append(
            row,
            NodeKind::Container(Layout::Column),
            Style {
                padding_edges: Some(Insets {
                    top: 7.,
                    ..Insets::default()
                }),
                ..Style::default()
            },
        );
        label(&mut scene, padded, "Body", 13., 18.);
        // Nothing in it: its bottom edge.
        let empty = scene.append(
            row,
            NodeKind::Container(Layout::Column),
            Style {
                width: Some(20.),
                height: Some(10.),
                ..Style::default()
            },
        );
        scene.flush();
        // Chrome's tops at 1x: the baseline 20 down (Larger's, 20 px Geist
        // in a 26 px line); Small's 12 down, Body's 13 below its padding.
        let tops = [small, larger, padded, empty].map(|id| scene.bounds(id).y);
        assert_eq!(tops, expected, "at {scale}x");
        assert_eq!(scene.bounds(row).height, height, "at {scale}x");
    }
}
