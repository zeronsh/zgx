//! On macOS a text's glyphs keep its place within the pixel, by quarters,
//! as Chrome's there do (Skia's subpixel glyphs): a label a quarter pixel
//! along (a flex item after others of fractional widths) is drawn a
//! quarter pixel along, not rounded to the nearest whole pixel with every
//! glyph in it.
use zgx::scene::*;
use zgx_gpu::{GpuRenderer, text::FontData};

const GEIST: &[u8] = include_bytes!("fonts/GeistVariable-subset.ttf");

/// The middle of the ink of "l" drawn from `x`, at 1x: its columns'
/// coverage weighed by where they are.
fn ink_middle(x: f32) -> f32 {
    let (w, h) = (60, 30);
    let mut gpu = GpuRenderer::new(w, h).expect("a GPU adapter");
    gpu.set_scale_factor(1.);
    FontData::new(GEIST.to_vec())
        .unwrap()
        .install(&mut gpu.text_system().borrow_mut());
    let mut scene = Scene::new(w as f32, h as f32);
    gpu.install_text(&mut scene);
    scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
    let node = scene.append(
        scene.root(),
        NodeKind::Text {
            text: "l".into(),
            font_size: 13.,
            color: Color(255, 255, 255, 255),
        },
        Style {
            width: Some(20.),
            height: Some(20.),
            ..Default::default()
        },
    );
    scene.set_font(
        node,
        zgx::text_layout::FontStyle {
            family: "Geist".into(),
            ..Default::default()
        },
    );
    scene.set_transform(node, Transform { x, y: 4. });
    let damage = scene.flush().damage;
    gpu.render(&scene, &damage).unwrap();
    let pixels = gpu.readback().unwrap();
    let (mut sum, mut weighed) = (0., 0.);
    for row in 0..h as usize {
        for column in 0..w as usize {
            let ink = pixels[(row * w as usize + column) * 4 + 1] as f32;
            sum += ink;
            weighed += ink * (column as f32 + 0.5);
        }
    }
    assert!(sum > 0., "ink drawn");
    weighed / sum
}

#[test]
fn a_text_a_quarter_pixel_along_is_drawn_a_quarter_pixel_along() {
    let whole = ink_middle(10.);
    for along in [0.25, 0.5, 0.75, 1.25] {
        let moved = ink_middle(10. + along) - whole;
        assert!(
            (moved - along).abs() < 0.1,
            "drawn {moved} px along for {along}"
        );
    }
}

/// "minimum" drawn from each of `places` in turn by one renderer: its last
/// frame, and a fresh renderer's of the last place.
fn moved_through(places: &[f32]) -> (Vec<u8>, Vec<u8>) {
    let (w, h) = (90, 30);
    let font = || FontData::new(GEIST.to_vec()).unwrap();
    let scene_at = |gpu: &mut GpuRenderer, x: f32| {
        let mut scene = Scene::new(w as f32, h as f32);
        gpu.install_text(&mut scene);
        scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
        let node = scene.append(
            scene.root(),
            NodeKind::Text {
                text: "minimum".into(),
                font_size: 13.,
                color: Color(255, 255, 255, 255),
            },
            Style {
                width: Some(70.),
                height: Some(20.),
                ..Default::default()
            },
        );
        scene.set_font(
            node,
            zgx::text_layout::FontStyle {
                family: "Geist".into(),
                ..Default::default()
            },
        );
        scene.set_transform(node, Transform { x, y: 4. });
        scene.flush();
        scene
    };
    let whole = [Rect::new(0., 0., w as f32, h as f32)];
    let mut gpu = GpuRenderer::new(w, h).expect("a GPU adapter");
    font().install(&mut gpu.text_system().borrow_mut());
    for &x in places {
        let scene = scene_at(&mut gpu, x);
        gpu.render(&scene, &whole).unwrap();
    }
    let mut fresh = GpuRenderer::new(w, h).expect("a GPU adapter");
    font().install(&mut fresh.text_system().borrow_mut());
    let scene = scene_at(&mut fresh, *places.last().unwrap());
    fresh.render(&scene, &whole).unwrap();
    (gpu.readback().unwrap(), fresh.readback().unwrap())
}

#[test]
fn a_text_moved_back_within_the_pixel_is_drawn_where_a_fresh_one_is() {
    for places in [[5.75, 5.25], [5.5, 5.], [5.25, 5.75], [5., 6.75]] {
        let (moved, fresh) = moved_through(&places);
        assert!(moved == fresh, "moved through {places:?}");
    }
}
