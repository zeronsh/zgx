//! GPU views in a page (`webgpu`): a painter's frames drawn through the
//! browser's WebGPU into the view's `<canvas>` and read back, at its box's
//! size and named for assistive technology; drawn again when the view asks,
//! and not while nothing changes. Chrome runs it with
//! `--enable-unsafe-webgpu --use-angle=swiftshader`: with no GPU,
//! SwiftShader's adapter, and a canvas it can present to.
#![cfg(target_arch = "wasm32")]

use std::{cell::Cell, rc::Rc};
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;
use zgx::{compose::gpu_view, reactive::Runtime, style::Styled};
use zgx_gpu::viewport::{Viewport, ViewportFrame};

wasm_bindgen_test_configure!(run_in_browser);

/// Fills its frame with `color`, counting its frames, and reads its canvas
/// back once the frame is in it: in a microtask, which runs before the
/// page presents the canvas (after which a copy of it is empty).
struct Fill {
    color: Rc<Cell<wgpu::Color>>,
    /// Whether its frames came with an sRGB view.
    srgb: Rc<Cell<bool>>,
    drawn: Rc<Cell<u32>>,
    seen: Rc<Cell<[u8; 4]>>,
}

impl Viewport for Fill {
    fn render(&mut self, frame: &mut ViewportFrame<'_>) {
        self.drawn.set(self.drawn.get() + 1);
        self.srgb.set(frame.target_srgb.is_some());
        let seen = self.seen.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let canvas = web_sys::window()
                .unwrap()
                .document()
                .unwrap()
                .query_selector("canvas[aria-label=Fill]")
                .unwrap()
                .unwrap()
                .unchecked_into();
            seen.set(middle(&canvas));
        });
        frame
            .encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: frame.target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(self.color.get()),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
    }
}

async fn tick() {
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        web_sys::window()
            .unwrap()
            .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 16)
            .unwrap();
    });
    wasm_bindgen_futures::JsFuture::from(promise).await.unwrap();
    zgx_dom::flush();
}

/// The canvas's middle pixel, RGBA, as a 2D canvas copies it.
fn middle(canvas: &web_sys::HtmlCanvasElement) -> [u8; 4] {
    let document = web_sys::window().unwrap().document().unwrap();
    let copy: web_sys::HtmlCanvasElement =
        document.create_element("canvas").unwrap().unchecked_into();
    let (width, height) = (canvas.width(), canvas.height());
    copy.set_width(width.max(1));
    copy.set_height(height.max(1));
    let context: web_sys::CanvasRenderingContext2d =
        copy.get_context("2d").unwrap().unwrap().unchecked_into();
    context
        .draw_image_with_html_canvas_element(canvas, 0., 0.)
        .unwrap();
    let data = context
        .get_image_data(f64::from(width / 2), f64::from(height / 2), 1., 1.)
        .unwrap()
        .data();
    [data[0], data[1], data[2], data[3]]
}

/// Waits until `check` holds, a frame at a time, for up to five seconds.
async fn until(what: &str, mut check: impl FnMut() -> bool) -> Result<(), String> {
    for _ in 0..300 {
        if check() {
            return Ok(());
        }
        tick().await;
    }
    Err(format!("never: {what}"))
}

#[wasm_bindgen_test]
async fn a_gpu_view_draws_into_its_canvas_when_it_asks() {
    let runtime = Runtime::new();
    let color = Rc::new(Cell::new(wgpu::Color::RED));
    let drawn = Rc::new(Cell::new(0));
    let seen = Rc::new(Cell::new([0; 4]));
    let srgb = Rc::new(Cell::new(true));
    let view = zgx_gpu::viewport::view(Fill {
        color: color.clone(),
        srgb: srgb.clone(),
        drawn: drawn.clone(),
        seen: seen.clone(),
    });
    let document = web_sys::window().unwrap().document().unwrap();
    let host = document.create_element("div").unwrap();
    document.body().unwrap().append_child(&host).unwrap();
    let _mounted = zgx_dom::mount(&runtime, &host, gpu_view("Fill", &view).size(40., 30.));

    let canvas: web_sys::HtmlCanvasElement = host
        .query_selector("canvas")
        .unwrap()
        .expect("a canvas for the view")
        .unchecked_into();
    assert_eq!(canvas.get_attribute("role").as_deref(), Some("img"));
    assert_eq!(canvas.get_attribute("aria-label").as_deref(), Some("Fill"));
    until("its first frame is drawn", || drawn.get() > 0)
        .await
        .unwrap();
    let scale = web_sys::window().unwrap().device_pixel_ratio();
    assert_eq!(
        (canvas.width(), canvas.height()),
        ((40. * scale).round() as u32, (30. * scale).round() as u32),
        "its box's size in device pixels"
    );
    if let Err(why) = until("it shows red", || seen.get() == [255, 0, 0, 255]).await {
        panic!("{why}: it shows {:?}, {} frames", seen.get(), drawn.get());
    }

    // Nothing changed: nothing is drawn.
    let was = drawn.get();
    for _ in 0..10 {
        tick().await;
    }
    assert_eq!(drawn.get(), was, "drawn again with nothing changed");

    color.set(wgpu::Color::GREEN);
    view.invalidate();
    until("asked, it draws green", || seen.get() == [0, 255, 0, 255])
        .await
        .unwrap();
    assert_eq!(drawn.get(), was + 1, "one frame for one request");
    // No sRGB view, as on GL: a multisampled pass resolved into one comes
    // out unencoded (SwiftShader's), so painters encode themselves.
    assert!(!srgb.get(), "an sRGB view of a page's canvas");
}

/// Offscreen, on the page's device: a scene drawn by a renderer of its own
/// (a video's frames) and read back once the browser has mapped the read.
#[wasm_bindgen_test]
async fn a_scene_draws_offscreen_on_the_pages_device() {
    use zgx::scene::{Color, Layout, NodeKind, Rect, Scene, Style};
    fn at(pixels: &[u8], x: usize, y: usize) -> &[u8] {
        &pixels[(y * 8 + x) * 4..][..4]
    }
    let context = zgx_dom::webgpu::context().await.unwrap();
    assert!(
        zgx_gpu::GpuContext::new().is_ok_and(|again| again.same_as(&context)),
        "the page's context, handed out from then"
    );
    let mut gpu = zgx_gpu::GpuRenderer::new_with_context(8, 8, &context).unwrap();
    let mut scene = Scene::new(8., 8.);
    scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
    let size = |w: f32, h: f32| Style {
        width: Some(w),
        height: Some(h),
        ..Default::default()
    };
    scene.append(
        scene.root(),
        NodeKind::Rect(Color(0, 0, 255, 255)),
        size(8., 8.),
    );
    scene.append(
        scene.root(),
        NodeKind::Rect(Color(255, 0, 0, 255)),
        size(4., 8.),
    );
    let report = scene.flush();
    gpu.render(&scene, &report.damage).unwrap();
    let mut pixels = Vec::new();
    let mut staging = zgx_gpu::Readback::default();
    gpu.readback_into_async(&mut pixels, &mut staging)
        .await
        .unwrap();
    assert_eq!(pixels.len(), 8 * 8 * 4);
    assert_eq!(at(&pixels, 1, 4), [255, 0, 0, 255], "its left half red");
    assert_eq!(at(&pixels, 6, 4), [0, 0, 255, 255], "its right half blue");
    // Read again, through the same staging: a video's next frame.
    pixels.fill(0);
    gpu.render(&scene, &[Rect::new(0., 0., 8., 8.)]).unwrap();
    gpu.readback_into_async(&mut pixels, &mut staging)
        .await
        .unwrap();
    assert_eq!(at(&pixels, 6, 4), [0, 0, 255, 255], "read again");
}

#[wasm_bindgen_test]
async fn a_views_task_asks_for_the_pages_gpu() {
    use zgx::compose::{component, text_signal};
    // Asked for afresh, as a page's first render does.
    zgx_gpu::GpuContext::set_page(None);
    let runtime = Runtime::new();
    let got = runtime.signal(String::new());
    let (shown, set) = (got.clone(), got.clone());
    let document = web_sys::window().unwrap().document().unwrap();
    let host = document.create_element("div").unwrap();
    document.body().unwrap().append_child(&host).unwrap();
    let mounted = zgx_dom::mount(
        &runtime,
        &host,
        component(move |cx| {
            let set = set.clone();
            // Asked while the page's executor runs this task: making the
            // page's runner then borrowed that executor, and panicked
            // ("already mutably borrowed").
            cx.tasks().spawn(async move {
                let context = zgx_dom::webgpu::context().await;
                set.set(match context {
                    Ok(_) => "a context".to_owned(),
                    Err(why) => why,
                });
            });
            text_signal(move || shown.get())
        }),
    );
    until("the task has its answer", || {
        !got.with_untracked(String::is_empty)
    })
    .await
    .unwrap();
    assert_eq!(got.with_untracked(Clone::clone), "a context");
    assert!(zgx_gpu::GpuContext::new().is_ok(), "handed out from then");
    mounted.unmount();
    host.remove();
}
