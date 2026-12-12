//! GPU views (`zgx::compose::gpu_view`: a 3D scene, a painter's own wgpu
//! drawing) in a page: each a `<canvas>` filling its box, drawn through the
//! browser's WebGPU at the box's size and the screen's pixel ratio, when
//! the view asks for a frame, its box resizes, or while it animates.
//!
//! One device serves the page, asked for at the first view shown. Where
//! the browser has no WebGPU, views stay empty and the console says why.

use crate::{js, ops, sheet, tasks};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use wasm_bindgen::JsCast;
use zgx::{
    gpu_view::GpuView,
    reactive::{Runtime, Signal},
};

/// The page's device, once it has one.
struct Gpu {
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
}

enum Asked {
    No,
    Asking,
    Ready(Rc<Gpu>),
    Failed,
}

thread_local! {
    static GPU: RefCell<Asked> = const { RefCell::new(Asked::No) };
}

/// The page's device: asked for by the first view, the rest waiting a
/// frame at a time until it has answered. `None` without WebGPU.
async fn gpu(frames: &zgx::frame::FrameClock) -> Option<Rc<Gpu>> {
    loop {
        // Whether this view asks: the first to find it unasked does.
        let asks = GPU.with(|gpu| {
            let mut gpu = gpu.borrow_mut();
            match &*gpu {
                Asked::Ready(ready) => Err(Some(ready.clone())),
                Asked::Failed => Err(None),
                Asked::Asking => Ok(false),
                Asked::No => {
                    *gpu = Asked::Asking;
                    Ok(true)
                }
            }
        });
        match asks {
            Err(answer) => return answer,
            Ok(false) => {
                frames.next().await;
            }
            Ok(true) => {
                let _unasked_if_dropped = Unasked;
                let answer = match ask().await {
                    Ok(gpu) => Asked::Ready(Rc::new(gpu)),
                    Err(why) => {
                        let why = format!("zgx: GPU views stay empty: {why}");
                        web_sys::console::warn_1(&why.into());
                        Asked::Failed
                    }
                };
                GPU.with(|gpu| *gpu.borrow_mut() = answer);
            }
        }
    }
}

/// The page's GPU context, for drawing offscreen (a video's frames): on the
/// device its GPU views share, asked for now if no view has, and from then
/// what `zgx_gpu::GpuContext::new` hands out. Why not, without WebGPU.
#[doc(hidden)]
pub async fn context() -> Result<zgx_gpu::GpuContext, String> {
    if let Ok(context) = zgx_gpu::GpuContext::new() {
        return Ok(context);
    }
    let (_, frames) = tasks::services();
    let gpu = gpu(&frames)
        .await
        .ok_or("the page has no WebGPU device (the console says why)")?;
    let context = zgx_gpu::GpuContext::on_device(
        gpu.instance.clone(),
        gpu.adapter.clone(),
        gpu.device.clone(),
        gpu.queue.clone(),
    );
    // Said in the console: a page's stderr goes nowhere.
    gpu.device
        .on_uncaptured_error(std::sync::Arc::new(|error: wgpu::Error| {
            web_sys::console::warn_1(&format!("zgx: GPU error: {error}").into());
        }));
    zgx_gpu::GpuContext::set_page(Some(context.clone()));
    Ok(context)
}

/// The asking view gone before the answer, the next view asks again.
struct Unasked;
impl Drop for Unasked {
    fn drop(&mut self) {
        GPU.with(|gpu| {
            if let Ok(mut gpu) = gpu.try_borrow_mut()
                && matches!(*gpu, Asked::Asking)
            {
                *gpu = Asked::No;
            }
        });
    }
}

async fn ask() -> Result<Gpu, String> {
    if !wgpu::util::is_browser_webgpu_supported().await {
        return Err("this browser has no WebGPU".into());
    }
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    descriptor.backends = wgpu::Backends::BROWSER_WEBGPU;
    let instance = wgpu::Instance::new(descriptor);
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions::default())
        .await
        .map_err(|e| e.to_string())?;
    // All the adapter has: a fallback adapter's (SwiftShader's) are lower
    // than wgpu's defaults, a real one's higher.
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor {
            label: Some("zgx page"),
            required_limits: adapter.limits(),
            ..Default::default()
        })
        .await
        .map_err(|e| e.to_string())?;
    Ok(Gpu {
        instance,
        adapter,
        device,
        queue,
    })
}

/// A view's canvas, once the page has a device: its surface, configured
/// at `size` device pixels.
struct Surface {
    canvas: web_sys::HtmlCanvasElement,
    surface: wgpu::Surface<'static>,
    format: wgpu::TextureFormat,
    size: (u32, u32),
}

/// A shown view's drawing: a task drawing at the next frame, while one is
/// wanted (`dirty`, or animating).
struct Shown {
    canvas: u32,
    view: GpuView,
    size: Signal<(f32, f32)>,
    animating: Signal<bool>,
    dirty: Cell<bool>,
    task: RefCell<Option<zgx::compose::TaskToken>>,
    running: Cell<bool>,
    surface: RefCell<Option<Surface>>,
}

/// Show `view` in `node`'s box: a `<canvas>` filling it, named `label` to
/// assistive technology. Returns what keeps it drawn.
pub(crate) fn show(
    node: u32,
    label: &str,
    view: &GpuView,
    size: Signal<(f32, f32)>,
    runtime: &Runtime,
) -> Box<dyn std::any::Any> {
    let canvas = ops::with(|ops| {
        let canvas = ops.id();
        ops.op(&[ops::CREATE, canvas, ops::Tag::Canvas as u32]);
        let class = sheet::plain(ops, "zcv");
        ops.op(&[ops::CLASS, canvas, class]);
        if !label.is_empty() {
            ops.op_str(ops::ATTR, canvas, "role");
            ops.str("img");
            ops.op_str(ops::ATTR, canvas, "aria-label");
            ops.str(label);
        }
        ops.op(&[ops::APPEND, node, canvas]);
        // It holds the canvas, positioned over it.
        let class = sheet::plain(ops, "zr");
        ops.op(&[ops::CLASS_ADD, node, class]);
        // Reached by its id when drawn: a template's clone keeps it.
        ops.mark(canvas);
        canvas
    });
    let requests = runtime.signal(0_u64);
    let animating = runtime.signal(false);
    let mounted = view.shown_in(requests.clone(), animating.clone());
    let shown = Rc::new(Shown {
        canvas,
        view: view.clone(),
        size: size.clone(),
        animating: animating.clone(),
        dirty: Cell::new(true),
        task: RefCell::new(None),
        running: Cell::new(false),
        surface: RefCell::new(None),
    });
    let wants = Rc::downgrade(&shown);
    let effect = runtime.effect(move || {
        requests.get();
        size.get();
        animating.get();
        if let Some(shown) = wants.upgrade() {
            shown.dirty.set(true);
            start(&shown);
        }
    });
    Box::new(Showing {
        shown,
        _effect: effect,
        _mounted: mounted,
    })
}

/// A drawing task for `shown`, unless one runs.
fn start(shown: &Rc<Shown>) {
    if shown.running.replace(true) {
        return;
    }
    let (runner, frames) = tasks::services();
    let weak = Rc::downgrade(shown);
    let task = runner.spawn(Box::pin(async move {
        let Some(gpu) = gpu(&frames).await else {
            return;
        };
        loop {
            frames.next().await;
            let Some(shown) = weak.upgrade() else {
                return;
            };
            if !shown.dirty.replace(false) && !shown.animating.with_untracked(|a| *a) {
                shown.running.set(false);
                return;
            }
            draw(&gpu, &shown);
        }
    }));
    // The last task finished: it is let go as the next starts.
    *shown.task.borrow_mut() = Some(task);
}

/// A frame of `shown` into its canvas, at its box's size.
fn draw(gpu: &Gpu, shown: &Shown) {
    let (width, height) = shown.size.with_untracked(|s| *s);
    let scale = web_sys::window().map_or(1., |w| w.device_pixel_ratio()) as f32;
    let most = gpu.device.limits().max_texture_dimension_2d;
    let pixels = |points: f32| ((points * scale).round() as u32).min(most);
    let size = (pixels(width), pixels(height));
    if size.0 == 0 || size.1 == 0 {
        return;
    }
    let mut surface = shown.surface.borrow_mut();
    if surface.is_none() {
        *surface = made(gpu, shown.canvas);
    }
    let Some(surface) = surface.as_mut() else {
        return;
    };
    if surface.size != size {
        surface.canvas.set_width(size.0);
        surface.canvas.set_height(size.1);
        configure(gpu, surface, size);
    }
    let texture = match surface.surface.get_current_texture() {
        wgpu::CurrentSurfaceTexture::Success(texture)
        | wgpu::CurrentSurfaceTexture::Suboptimal(texture) => texture,
        wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
            // Drawn again at the next frame, configured anew.
            surface.size = (0, 0);
            shown.dirty.set(true);
            return;
        }
        _ => {
            shown.dirty.set(true);
            return;
        }
    };
    let target = texture.texture.create_view(&Default::default());
    let mut encoder = gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("zgx gpu view"),
        });
    let mut frame = zgx_gpu::viewport::ViewportFrame::new(
        &gpu.device,
        &gpu.queue,
        &mut encoder,
        &target,
        surface.format,
        size,
        scale,
    );
    zgx_gpu::viewport::draw(&shown.view, &mut frame);
    gpu.queue.submit([encoder.finish()]);
    texture.present();
}

/// `canvas`'s surface, once its element is in the page.
fn made(gpu: &Gpu, canvas: u32) -> Option<Surface> {
    let canvas = js::zgx_element(canvas)
        .dyn_into::<web_sys::HtmlCanvasElement>()
        .ok()?;
    let surface = gpu
        .instance
        .create_surface(wgpu::SurfaceTarget::Canvas(canvas.clone()))
        .ok()?;
    let formats = surface.get_capabilities(&gpu.adapter).formats;
    // Unorm: what the painter writes is what shows. No sRGB view of it, as
    // on GL: a multisampled pass resolved into one comes out unencoded
    // (SwiftShader's Dawn), so painters encode themselves.
    let format = formats
        .iter()
        .copied()
        .find(|f| !f.is_srgb())
        .or(formats.first().copied())?
        .remove_srgb_suffix();
    Some(Surface {
        canvas,
        surface,
        format,
        size: (0, 0),
    })
}

fn configure(gpu: &Gpu, surface: &mut Surface, size: (u32, u32)) {
    surface.surface.configure(
        &gpu.device,
        &wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface.format,
            width: size.0,
            height: size.1,
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            // Premultiplied, as painters draw: the page shows through
            // what they leave clear.
            alpha_mode: wgpu::CompositeAlphaMode::PreMultiplied,
            view_formats: Vec::new(),
        },
    );
    surface.size = size;
}

/// Keeps a view drawn while its node is mounted; its canvas let go after.
struct Showing {
    shown: Rc<Shown>,
    _effect: zgx::reactive::Effect,
    _mounted: Box<dyn std::any::Any>,
}

impl Drop for Showing {
    fn drop(&mut self) {
        self.shown.task.borrow_mut().take();
        let canvas = self.shown.canvas;
        ops::with(|ops| ops.free(&[canvas]));
    }
}
