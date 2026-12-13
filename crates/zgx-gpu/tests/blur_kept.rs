//! A search field of frosted glass over a page: typing changes only the text
//! on the glass, nothing beneath it, so its frames keep the blur they made
//! (no blur passes) and are still pixel for pixel the scene drawn afresh.
//! A change beneath the glass blurs it again, wherever it lies among what
//! is drawn beneath: one stripe of eight changing its colour too.
use zgx::{compose::prelude::*, reactive::Signal, scene::Color, widgets::Ui};
use zgx_gpu::{GpuRenderer, text::FontData};

const GEIST: &[u8] = include_bytes!("fonts/GeistVariable-subset.ttf");
const SIZE: (f32, f32) = (360., 200.);
const TYPED: &str = "frosted glass";

/// The stripe whose colour is `lone` (the rest's is `under`): the second
/// of eight, neither the first, the middle nor the last of what lies
/// beneath the glass.
const LONE: usize = 1;

/// Stripes under the glass (their colour is `under`, but one's `lone`) and
/// a field of glass over them holding the text typed so far.
fn view(typed: Signal<usize>, under: Signal<u8>, lone: Signal<u8>) -> View {
    let stripes = (0..8).map(move |index| {
        let under = match index {
            LONE => lone.clone(),
            _ => under.clone(),
        };
        div()
            .absolute()
            .ml(index as f32 * 45.)
            .size(22., SIZE.1)
            .reactive_style(move || {
                let shade = under.get();
                Styles::new().bg(Color(200, shade, 255 - shade, 255))
            })
    });
    let field = div()
        .absolute()
        .ml(30.)
        .mt(60.)
        .size(SIZE.0 - 60., 64.)
        .rounded(14.)
        .bg(Color(240, 240, 245, 120))
        .backdrop_blur(10.)
        .px(16.)
        .py(18.)
        .child(text_signal(move || TYPED[..typed.get()].to_owned()).text_size(18.));
    div()
        .size(SIZE.0, SIZE.1)
        .bg(Color(20, 24, 32, 255))
        .text_color(Color(16, 18, 24, 255))
        .font_family("Geist")
        .children(stripes)
        .child(field)
}

struct Window {
    ui: Ui,
    gpu: GpuRenderer,
    typed: Signal<usize>,
    under: Signal<u8>,
    lone: Signal<u8>,
}
impl Window {
    fn new(typed: usize, under: u8, lone: u8) -> Self {
        let mut gpu = GpuRenderer::new((SIZE.0 * 2.) as u32, (SIZE.1 * 2.) as u32).unwrap();
        gpu.set_scale_factor(2.);
        FontData::new(GEIST.to_vec())
            .unwrap()
            .install(&mut gpu.text_system().borrow_mut());
        let mut ui = Ui::new(SIZE.0, SIZE.1);
        gpu.install_text(&mut ui.scene.borrow_mut());
        let (typed, under, lone) = (ui.signal(typed), ui.signal(under), ui.signal(lone));
        ui.mount(view(typed.clone(), under.clone(), lone.clone()));
        let mut window = Window {
            ui,
            gpu,
            typed,
            under,
            lone,
        };
        window.draw();
        window
    }
    fn draw(&mut self) -> zgx_gpu::GpuStats {
        self.ui.prepare_frame();
        let report = self.ui.scene.borrow_mut().flush();
        self.gpu
            .render(&self.ui.scene.borrow(), &report.damage)
            .unwrap()
    }
    /// The frame matches the scene drawn afresh in the same state.
    fn matches_afresh(&mut self, what: &str) {
        let fresh = Window::new(self.typed.get(), self.under.get(), self.lone.get());
        assert!(
            self.gpu.readback().unwrap() == fresh.gpu.readback().unwrap(),
            "{what}: the frame differs from the scene drawn afresh"
        );
    }
}

#[test]
fn typing_on_the_glass_keeps_its_blur() {
    let mut window = Window::new(1, 40, 40);
    let mut blurred = 0;
    for typed in 2..=TYPED.len() {
        window.typed.set(typed);
        let stats = window.draw();
        // The first keystroke may still blur: the frame before it was the
        // first, and its kept state is made by this one.
        if typed > 2 {
            blurred += stats.blur_passes;
        }
        window.matches_afresh(&format!("{typed} letters typed"));
    }
    assert_eq!(blurred, 0, "typing on the glass blurred it again");
    // A change beneath the glass blurs it again, and the frame after it,
    // typing once more, keeps that new blur.
    window.under.set(160);
    window.lone.set(160);
    let stats = window.draw();
    assert!(
        stats.blur_passes > 0,
        "the stripes beneath changed unblurred"
    );
    window.matches_afresh("the stripes beneath changed");
    window.typed.set(4);
    window.draw();
    window.matches_afresh("typing after the stripes changed");
}

/// What decides is everything drawn beneath the glass, not a sample of it:
/// one stripe changing colour, all else as it was, blurs the glass again.
#[test]
fn one_stripe_changed_beneath_the_glass_blurs_it_again() {
    let mut window = Window::new(1, 40, 40);
    for typed in 2..=4 {
        window.typed.set(typed);
        window.draw();
    }
    window.lone.set(160);
    let stats = window.draw();
    assert!(
        stats.blur_passes > 0,
        "one stripe changed beneath, unblurred"
    );
    window.matches_afresh("one stripe changed beneath");
    window.typed.set(5);
    let stats = window.draw();
    assert_eq!(stats.blur_passes, 0, "typing after it blurred again");
    window.matches_afresh("typing after one stripe changed");
}
