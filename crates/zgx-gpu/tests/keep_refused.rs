//! A window scrolling over an item drawn in a layer of its own (a badge at
//! half opacity) can't keep its frame to patch: walking it whole to keep it
//! each frame, then drawing it as usual, did the frame's walk for nothing.
//! Once refused, its scroll frames walk only their damage, while the items
//! that refused it are there as they were; once the layer is gone, the
//! window keeps again within as many frames as it would have.
use zgx::{compose::prelude::*, reactive::Signal, scene::Color, widgets::Ui};
use zgx_gpu::{GpuRenderer, text::FontData};

const GEIST: &[u8] = include_bytes!("fonts/GeistVariable-subset.ttf");
const SIZE: (f32, f32) = (320., 240.);

/// Rows of text in a scroll at `offset`, a badge over them at `opacity`
/// (below 1, in a layer of its own) and a status bar along the foot whose
/// colour `blink` sets (a leaf, a sixth of the window).
fn view(offset: Signal<f32>, opacity: Signal<f32>, blink: Signal<u32>) -> View {
    let rows = column().w_full().children((0..80).map(|i| {
        row()
            .w_full()
            .h(24.)
            .px(8.)
            .items_center()
            .bg(if i % 2 == 0 {
                Color(25, 34, 48, 255)
            } else {
                Color(33, 44, 60, 255)
            })
            .child(text(format!("Row {i}: a line of the list")).text_size(13.))
    }));
    let badge = div()
        .absolute()
        .ml(200.)
        .mt(12.)
        .px(8.)
        .py(4.)
        .rounded(8.)
        .bg(Color(200, 80, 40, 255))
        .reactive_style(move || Styles::new().opacity(opacity.get()))
        .child(text("New").text_size(12.));
    let status = div()
        .absolute()
        .mt(SIZE.1 - 40.)
        .size(SIZE.0, 40.)
        .reactive_style(move || {
            let on = blink.get().is_multiple_of(2);
            Styles::new().bg(Color(40, if on { 160 } else { 90 }, 120, 255))
        });
    div()
        .size(SIZE.0, SIZE.1)
        .bg(Color(16, 20, 28, 255))
        .text_color(Color(232, 236, 242, 255))
        .font_family("Geist")
        .child(scroll(offset).size(SIZE.0, SIZE.1).child(rows))
        .child(badge)
        .child(status)
}

struct Window {
    ui: Ui,
    gpu: GpuRenderer,
    offset: Signal<f32>,
    opacity: Signal<f32>,
    blink: Signal<u32>,
}
impl Window {
    fn new(offset: f32, opacity: f32, blink: u32) -> Self {
        let mut gpu = GpuRenderer::new((SIZE.0 * 2.) as u32, (SIZE.1 * 2.) as u32).unwrap();
        gpu.set_scale_factor(2.);
        FontData::new(GEIST.to_vec())
            .unwrap()
            .install(&mut gpu.text_system().borrow_mut());
        let mut ui = Ui::new(SIZE.0, SIZE.1);
        gpu.install_text(&mut ui.scene.borrow_mut());
        let (offset, opacity, blink) = (ui.signal(offset), ui.signal(opacity), ui.signal(blink));
        ui.mount(view(offset.clone(), opacity.clone(), blink.clone()));
        let mut window = Window {
            ui,
            gpu,
            offset,
            opacity,
            blink,
        };
        window.draw();
        window
    }
    fn draw(&mut self) {
        self.ui.prepare_frame();
        let report = self.ui.scene.borrow_mut().flush();
        self.gpu
            .render(&self.ui.scene.borrow(), &report.damage)
            .unwrap();
    }
    fn matches_afresh(&mut self, what: &str) {
        // Under Direct3D 11 on WARP a scrolled frame's glyphs differ from a
        // fresh one's by a step (#2154, #2390): its keeping is still counted.
        if std::env::var_os("ZGX_D3D11").is_some() {
            return;
        }
        let mut fresh = Window::new(self.offset.get(), self.opacity.get(), self.blink.get());
        fresh.draw();
        assert!(
            self.gpu.readback().unwrap() == fresh.gpu.readback().unwrap(),
            "{what}: the frame differs from the scene drawn afresh"
        );
    }
}

#[test]
fn a_window_that_cant_be_kept_stops_walking_whole_to_keep_it() {
    let mut window = Window::new(0., 0.5, 0);
    let before = window.gpu.debug_keep_walks();
    for step in 1..=30 {
        window.offset.set(step as f32 * 6.);
        window.draw();
    }
    let walks = window.gpu.debug_keep_walks() - before;
    assert!(
        walks <= 2,
        "30 scroll frames walked the window whole to keep it {walks} times, kept none"
    );
    assert_eq!(window.gpu.debug_kept_items(), None);
    window.matches_afresh("scrolled over the badge");
    // The badge drawn as any other box: the window keeps again at once, as
    // it would have had the badge never been layered, and the status bar's
    // changes patch it.
    window.opacity.set(1.);
    window.draw();
    let kept = (1..=3).position(|blink| {
        window.blink.set(blink);
        window.draw();
        window.gpu.debug_kept_items().is_some()
    });
    assert!(
        kept.is_some(),
        "the window keeps no frame 3 frames after nothing in it is layered"
    );
    for blink in 4..=6 {
        window.blink.set(blink);
        window.draw();
    }
    window.matches_afresh("blinking with the badge opaque");
}
