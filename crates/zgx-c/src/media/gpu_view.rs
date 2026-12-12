//! GPU views an app draws natively (`zgx_gpu_view_*`, zgx_media.h): its
//! own Metal, Vulkan or Direct3D 12 commands into a texture zgx composites
//! as an image, zgx-gpu's `native_view` with the app's functions as its
//! painter. The contract (when each function runs, what it may keep) is
//! the header's. In a browser there is no GPU device to draw with: a view
//! shows nothing, its backend says so, and its functions are never called
//! (`free` is, as it goes).
use std::{cell::Cell, ffi::c_void, rc::Rc};
use zgx::gpu_view::GpuView;
#[cfg(not(target_arch = "wasm32"))]
use zgx_gpu::native_view::{self, NativeFrame, NativePainter, backend};

/// A frame to draw (zgx_media.h's `zgx_gpu_frame`): none in a browser.
#[cfg(target_arch = "wasm32")]
pub enum NativeFrame {}
#[cfg(target_arch = "wasm32")]
mod backend {
    /// zgx-gpu's `native_view::backend::UNSUPPORTED`.
    pub const UNSUPPORTED: u32 = 4;
}

/// Draws a frame, or retires what was made with the device
/// (`zgx_gpu_frame`, lent for the call).
pub type GpuFrameFn =
    unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, frame: *const NativeFrame);
/// Frees `user`, after the view's last paint or retire.
pub type GpuFreeFn = unsafe extern "C" fn(data: *mut c_void, user: *mut c_void);

/// A native GPU view: the caller's until released, boxes showing it
/// holding their own.
pub struct NativeView {
    view: GpuView,
    backend: Rc<Cell<u32>>,
}
impl NativeView {
    /// What a layer shader's inputs name it by (`ShaderInputs::views`).
    pub(crate) fn id(&self) -> u64 {
        self.view.id()
    }
}

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
struct Painter {
    paint: GpuFrameFn,
    retire: Option<GpuFrameFn>,
    free: Option<GpuFreeFn>,
    data: *mut c_void,
    user: *mut c_void,
    backend: Rc<Cell<u32>>,
}
#[cfg(not(target_arch = "wasm32"))]
impl NativePainter for Painter {
    fn paint(&mut self, frame: &NativeFrame) {
        self.backend.set(frame.backend);
        // SAFETY: the caller of `zgx_gpu_view_new` gave a function taking
        // its `data` and `user`.
        unsafe { (self.paint)(self.data, self.user, frame) }
    }
    fn retire(&mut self, frame: &NativeFrame) {
        if let Some(retire) = self.retire {
            // SAFETY: as `paint`.
            unsafe { retire(self.data, self.user, frame) }
        }
    }
    fn unsupported(&mut self) {
        self.backend.set(backend::UNSUPPORTED);
    }
}
impl Drop for Painter {
    fn drop(&mut self) {
        if let Some(free) = self.free {
            // SAFETY: as `paint`; once, as the painter goes.
            unsafe { free(self.data, self.user) }
        }
    }
}

/// A GPU view `paint` draws (`ui.gpu_view`): see zgx_media.h. Null, and
/// `free` never called, without `paint`.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_gpu_view_new(
    paint: Option<GpuFrameFn>,
    retire: Option<GpuFrameFn>,
    free: Option<GpuFreeFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> *mut NativeView {
    let Some(paint) = paint else {
        return std::ptr::null_mut();
    };
    #[cfg(not(target_arch = "wasm32"))]
    let backend = Rc::new(Cell::new(backend::NONE));
    #[cfg(target_arch = "wasm32")]
    let backend = Rc::new(Cell::new(backend::UNSUPPORTED));
    let painter = Painter {
        paint,
        retire,
        free,
        data,
        user,
        backend: backend.clone(),
    };
    #[cfg(not(target_arch = "wasm32"))]
    let view = native_view::view(painter);
    #[cfg(target_arch = "wasm32")]
    let view = GpuView::new(painter);
    Box::into_raw(Box::new(NativeView { view, backend }))
}

/// Let go of `view`: it goes (retired, then freed) once no box shows it.
///
/// # Safety
/// `view` is `zgx_gpu_view_new`'s, released once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_gpu_view_release(view: *mut NativeView) {
    if !view.is_null() {
        // SAFETY: the caller's.
        drop(unsafe { Box::from_raw(view) });
    }
}

/// Paint a new frame for every box showing `view`, before they are next
/// drawn.
///
/// # Safety
/// `view` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_gpu_view_invalidate(view: *const NativeView) {
    // SAFETY: the caller's.
    unsafe { &*view }.view.invalidate();
}

/// Paint `view` every display refresh while a box shows it, or (false)
/// only when invalidated or resized.
///
/// # Safety
/// `view` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_gpu_view_animate(view: *const NativeView, animating: bool) {
    // SAFETY: the caller's.
    unsafe { &*view }.view.animate(animating);
}

/// Promise `view`'s frames cover every pixel opaquely: shown whole, it may
/// go on a plane of its own.
///
/// # Safety
/// `view` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_gpu_view_set_opaque(view: *const NativeView, opaque: bool) {
    // SAFETY: the caller's.
    unsafe { &*view }.view.set_opaque(opaque);
}

/// What `view`'s frames are painted with: `ZGX_GPU_METAL`, `_VULKAN` or
/// `_D3D12` once one is; `ZGX_GPU_UNSUPPORTED` where a frame was asked of
/// it on a device with no native handles (GL: nothing shows); `ZGX_GPU_NONE`
/// before either.
///
/// # Safety
/// `view` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_gpu_view_backend(view: *const NativeView) -> u32 {
    // SAFETY: the caller's.
    unsafe { &*view }.backend.get()
}

/// The view itself, for a tree: what `ZGX_EXTRA_GPU_VIEW` takes.
///
/// # Safety
/// `view` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_gpu_view_of(view: *const NativeView) -> *const c_void {
    // SAFETY: the caller's.
    std::ptr::from_ref(&unsafe { &*view }.view).cast()
}
