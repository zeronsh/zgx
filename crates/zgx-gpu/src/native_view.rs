//! GPU views an app draws natively: its own Metal, Vulkan or Direct3D 12
//! commands, given the renderer's device, queue and the frame's texture as
//! handles (`zgx-c`'s `zgx_gpu_view_new`, Odin's `ui.gpu_view`).
//!
//! The contract, as a [`Viewport`]'s, with what native commands need:
//!
//! - `paint` runs on the UI thread while a renderer prepares a frame that
//!   shows the view (new, resized, invalidated or animating), once for
//!   each box showing it, before that frame's own commands. It submits its
//!   commands on the queue it is given before it returns; the frame
//!   sampling the texture is submitted after, on the same queue. Queue
//!   order and the renderer's barrier make its writes visible: no fence or
//!   semaphore is the painter's.
//! - The texture is in the render-target state as `paint` starts (Vulkan:
//!   `COLOR_ATTACHMENT_OPTIMAL`; Direct3D 12: `RENDER_TARGET`; Metal:
//!   tracked), and is left in it.
//! - The device, queue and texture are the renderer's, lent for the call.
//!   What the painter makes with the device is its own, kept across calls
//!   until `retire`, which runs, on the UI thread and never during a
//!   `paint`, while the device still lives: before a frame is painted on
//!   another device, when the view is let go of, and when the renderer
//!   that last painted it goes (its window closed, the app ended).
//! - It draws every pixel: premultiplied alpha, `width` by `height` device
//!   pixels.
//! - Under GL (and wherever the device has no native handles) `paint`
//!   isn't called: its box shows nothing, and `unsupported` says so.
use crate::viewport::{Viewport, ViewportFrame};
use std::ffi::c_void;
use zgx::gpu_view::GpuView;

/// What a native frame's handles are: `NativeFrame::backend`.
pub mod backend {
    /// No frame painted yet.
    pub const NONE: u32 = 0;
    /// `MTLDevice`, `MTLCommandQueue`, `MTLTexture` (objects, unretained).
    pub const METAL: u32 = 1;
    /// `VkDevice`, `VkQueue`, `VkImage`, with the instance, physical
    /// device, queue family and `vkGetInstanceProcAddr`.
    pub const VULKAN: u32 = 2;
    /// `ID3D12Device`, `ID3D12CommandQueue`, `ID3D12Resource` (unreferenced).
    pub const D3D12: u32 = 3;
    /// A device with no native handles (GL): nothing is painted.
    pub const UNSUPPORTED: u32 = 4;
}

/// What a native painter draws a frame with, or retires (`texture` null,
/// `width` and `height` 0). Handles are lent for the call.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct NativeFrame {
    /// `backend::METAL`, `VULKAN` or `D3D12`.
    pub backend: u32,
    /// Vulkan: the queue's family.
    pub queue_family: u32,
    pub device: *mut c_void,
    pub queue: *mut c_void,
    /// The frame's texture; null in `retire`.
    pub texture: *mut c_void,
    /// Vulkan: `VkInstance`, `VkPhysicalDevice` and `vkGetInstanceProcAddr`.
    pub instance: *mut c_void,
    pub physical_device: *mut c_void,
    pub get_instance_proc_addr: *const c_void,
    /// The texture's format, the backend's own number (`MTLPixelFormat`,
    /// `VkFormat`, `DXGI_FORMAT`).
    pub format: u32,
    /// The format to view it as to shade in linear light, the texture
    /// encoding what is written (sRGB); 0 where it can't be viewed so.
    pub srgb_format: u32,
    /// Its size in device pixels.
    pub width: u32,
    pub height: u32,
    /// Device pixels a point.
    pub scale: f32,
    /// When it is drawn: seconds since the view was made, on the
    /// interface's time (a video's virtual clock's while one runs).
    pub time: f64,
}
impl NativeFrame {
    const EMPTY: Self = Self {
        backend: backend::NONE,
        queue_family: 0,
        device: std::ptr::null_mut(),
        queue: std::ptr::null_mut(),
        texture: std::ptr::null_mut(),
        instance: std::ptr::null_mut(),
        physical_device: std::ptr::null_mut(),
        get_instance_proc_addr: std::ptr::null(),
        format: 0,
        srgb_format: 0,
        width: 0,
        height: 0,
        scale: 1.,
        time: 0.,
    };
}

/// Draws a native GPU view's frames (see the module's contract).
pub trait NativePainter: 'static {
    /// Draw a frame: commands submitted on `frame.queue` before returning.
    fn paint(&mut self, frame: &NativeFrame);
    /// Free what was made with `frame.device`, which still lives.
    fn retire(&mut self, frame: &NativeFrame) {
        let _ = frame;
    }
    /// A frame was asked of it on a device with no native handles (GL):
    /// its box shows nothing.
    fn unsupported(&mut self) {}
}

/// A GPU view drawn by a native `painter`: show it with
/// `zgx::compose::gpu_view`.
pub fn view(painter: impl NativePainter) -> GpuView {
    crate::viewport::view(Native {
        painter,
        made: zgx::clock::now(),
        written: Vec::new(),
    })
}

/// Textures a painter draws into at once (a plane's drawables): those it
/// remembers having had wgpu write.
const WRITTEN: usize = 3;

struct Native<P> {
    painter: P,
    made: zgx::clock::Instant,
    /// The last few textures wgpu has written for it (`render`).
    written: Vec<wgpu::Texture>,
}
impl<P: NativePainter> Viewport for Native<P> {
    fn render(&mut self, frame: &mut ViewportFrame<'_>) {
        let texture = frame.target.texture();
        // SAFETY: the handles are lent to the painter for this call alone.
        let Some(mut native) = (unsafe { handles(frame.device, frame.queue) }) else {
            // Nothing stale: the box shows nothing.
            frame
                .encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("native GPU view, unsupported"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: frame.target,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                });
            self.painter.unsupported();
            return;
        };
        // SAFETY: as above.
        let Some(raw) = (unsafe { texture_handle(native.backend, texture) }) else {
            self.painter.unsupported();
            return;
        };
        // In the render-target state ahead of the painter's commands, and
        // so tracked: the frame sampling it moves it from there.
        let mut encoder = frame
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("native GPU view"),
            });
        if self.written.contains(texture) {
            encoder.transition_resources(
                std::iter::empty(),
                std::iter::once(wgpu::TextureTransition {
                    texture,
                    selector: None,
                    state: wgpu::TextureUses::COLOR_TARGET,
                }),
            );
        } else {
            // A texture wgpu never wrote it fills with zeros before it is
            // first read, over the painter's frame: cleared here first, it
            // is written, and in the render-target state too.
            encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("native GPU view, first frame"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: frame.target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            if self.written.len() == WRITTEN {
                self.written.remove(0);
            }
            self.written.push(texture.clone());
        }
        frame.queue.submit([encoder.finish()]);
        native.texture = raw;
        native.format = native_format(native.backend, frame.format);
        native.srgb_format = if frame.target_srgb.is_some() {
            native_format(native.backend, frame.format.add_srgb_suffix())
        } else {
            0
        };
        (native.width, native.height) = frame.size;
        native.scale = frame.scale;
        native.time = frame
            .time
            .saturating_duration_since(self.made)
            .as_secs_f64();
        self.painter.paint(&native);
    }
    fn retires(&self) -> bool {
        true
    }
    fn retire(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        self.written.clear();
        // SAFETY: as in `render`.
        if let Some(native) = unsafe { handles(device, queue) } {
            self.painter.retire(&native);
        }
    }
}

/// `device` and `queue` as native handles, or `None` (GL).
///
/// # Safety
/// The handles are used only while `device` and `queue` live.
#[allow(unused_variables, unused_mut)]
unsafe fn handles(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<NativeFrame> {
    let mut frame = NativeFrame::EMPTY;
    #[cfg(target_os = "macos")]
    // SAFETY (each): the caller's.
    if let Some(hal) = unsafe { device.as_hal::<wgpu::hal::api::Metal>() } {
        use objc2::rc::Retained;
        frame.backend = backend::METAL;
        frame.device = Retained::as_ptr(hal.raw_device()).cast_mut().cast();
        let queue = unsafe { queue.as_hal::<wgpu::hal::api::Metal>() }?;
        // The queue's own count holds it past this one. The repository's
        // wgpu-hal gives a `Retained`, crates.io's a reference: either is
        // the queue's protocol object.
        let raw = queue.as_raw();
        let raw: &objc2::runtime::ProtocolObject<dyn objc2_metal::MTLCommandQueue> = &raw;
        frame.queue = std::ptr::from_ref(raw).cast_mut().cast();
        return Some(frame);
    }
    #[cfg(not(any(windows, target_vendor = "apple", target_arch = "wasm32")))]
    if let Some(hal) = unsafe { device.as_hal::<wgpu::hal::api::Vulkan>() } {
        use ash::vk::Handle;
        let instance = hal.shared_instance();
        frame.backend = backend::VULKAN;
        frame.device = hal.raw_device().handle().as_raw() as *mut c_void;
        frame.queue = hal.raw_queue().as_raw() as *mut c_void;
        frame.queue_family = hal.queue_family_index();
        frame.physical_device = hal.raw_physical_device().as_raw() as *mut c_void;
        frame.instance = instance.raw_instance().handle().as_raw() as *mut c_void;
        frame.get_instance_proc_addr =
            instance.entry().static_fn().get_instance_proc_addr as *const c_void;
        return Some(frame);
    }
    #[cfg(windows)]
    if let Some(hal) = unsafe { device.as_hal::<wgpu::hal::api::Dx12>() } {
        use windows::core::Interface;
        frame.backend = backend::D3D12;
        frame.device = hal.raw_device().as_raw();
        frame.queue = hal.raw_queue().as_raw();
        return Some(frame);
    }
    None
}

/// The native handle of `texture`, on `backend`'s device.
///
/// # Safety
/// As `handles`.
#[allow(unused_variables)]
unsafe fn texture_handle(backend: u32, texture: &wgpu::Texture) -> Option<*mut c_void> {
    match backend {
        #[cfg(target_os = "macos")]
        // SAFETY (each): the caller's.
        backend::METAL => unsafe { texture.as_hal::<wgpu::hal::api::Metal>() }
            .map(|hal| std::ptr::from_ref(hal.raw_handle()).cast_mut().cast()),
        #[cfg(not(any(windows, target_vendor = "apple", target_arch = "wasm32")))]
        backend::VULKAN => unsafe { texture.as_hal::<wgpu::hal::api::Vulkan>() }.map(|hal| {
            use ash::vk::Handle;
            unsafe { hal.raw_handle() }.as_raw() as *mut c_void
        }),
        #[cfg(windows)]
        backend::D3D12 => unsafe { texture.as_hal::<wgpu::hal::api::Dx12>() }.map(|hal| {
            use windows::core::Interface;
            unsafe { hal.raw_resource() }.as_raw()
        }),
        _ => None,
    }
}

/// `format` as `backend` numbers it (`MTLPixelFormat`, `VkFormat`,
/// `DXGI_FORMAT`), or 0.
pub fn native_format(backend: u32, format: wgpu::TextureFormat) -> u32 {
    use wgpu::TextureFormat as F;
    // Metal, Vulkan, Direct3D 12.
    let (metal, vulkan, d3d12) = match format {
        F::Rgba8Unorm => (70, 37, 28),
        F::Rgba8UnormSrgb => (71, 43, 29),
        F::Bgra8Unorm => (80, 44, 87),
        F::Bgra8UnormSrgb => (81, 50, 91),
        F::Rgb10a2Unorm => (90, 64, 24),
        F::Rgba16Float => (115, 97, 10),
        _ => return 0,
    };
    match backend {
        backend::METAL => metal,
        backend::VULKAN => vulkan,
        backend::D3D12 => d3d12,
        _ => 0,
    }
}
