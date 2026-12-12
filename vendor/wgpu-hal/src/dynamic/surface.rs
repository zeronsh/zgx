use alloc::boxed::Box;
#[cfg(any(dx12, gles_with_std, metal, vulkan))]
use core::cell::Cell;
use core::time::Duration;

use crate::{
    DynDevice, DynFence, DynResource, DynSurfaceTexture, Surface, SurfaceConfiguration,
    SurfaceError,
};

use super::DynResourceExt as _;

// zgx patch: thread-local observer recording the first (outermost) HAL
// `DynSurface::configure` result on this thread before `wgpu-core` dispatches
// post-configure completion callbacks (`user_callbacks.fire()`).
#[cfg(any(dx12, gles_with_std, metal, vulkan))]
std::thread_local! {
    static CONFIGURE_OBSERVER: Cell<Option<Option<bool>>> = const { Cell::new(None) };
}

/// zgx patch: execute `f` while observing the result of the outermost HAL
/// `DynSurface::configure` call on the current thread:
/// - `Some(true)`: the outermost HAL configure returned `Ok(())`.
/// - `Some(false)`: the outermost HAL configure returned `Err(_)`.
/// - `None`: no HAL configure ran (e.g. `wgpu-core` rejected before HAL).
///
/// Subsequent `DynSurface::configure` calls inside post-configure completion
/// callbacks leave the outer call's recorded result untouched, while nested
/// `observe_surface_configure` calls save and restore the outer slot via RAII.
pub fn observe_surface_configure<R>(f: impl FnOnce() -> R) -> (R, Option<bool>) {
    #[cfg(any(dx12, gles_with_std, metal, vulkan))]
    {
        struct Guard {
            previous: Option<Option<bool>>,
        }
        impl Drop for Guard {
            fn drop(&mut self) {
                CONFIGURE_OBSERVER.with(|slot| slot.set(self.previous));
            }
        }
        let previous = CONFIGURE_OBSERVER.with(|slot| slot.replace(Some(None)));
        let _guard = Guard { previous };
        let value = f();
        let outcome = CONFIGURE_OBSERVER.with(|slot| slot.get()).flatten();
        (value, outcome)
    }
    #[cfg(not(any(dx12, gles_with_std, metal, vulkan)))]
    {
        (f(), None)
    }
}

#[cfg(any(dx12, gles_with_std, metal, vulkan))]
fn record_surface_configure_result(succeeded: bool) {
    CONFIGURE_OBSERVER.with(|slot| {
        if let Some(None) = slot.get() {
            slot.set(Some(Some(succeeded)));
        }
    });
}

#[derive(Debug)]
pub struct DynAcquiredSurfaceTexture {
    pub texture: Box<dyn DynSurfaceTexture>,
    /// The presentation configuration no longer matches
    /// the surface properties exactly, but can still be used to present
    /// to the surface successfully.
    pub suboptimal: bool,
}

pub trait DynSurface: DynResource {
    unsafe fn configure(
        &self,
        device: &dyn DynDevice,
        config: &SurfaceConfiguration,
    ) -> Result<(), SurfaceError>;

    unsafe fn unconfigure(&self, device: &dyn DynDevice);

    unsafe fn acquire_texture(
        &self,
        timeout: Option<Duration>,
        fence: &dyn DynFence,
    ) -> Result<DynAcquiredSurfaceTexture, SurfaceError>;

    unsafe fn discard_texture(&self, texture: Box<dyn DynSurfaceTexture>);
}

impl<S: Surface + DynResource> DynSurface for S {
    unsafe fn configure(
        &self,
        device: &dyn DynDevice,
        config: &SurfaceConfiguration,
    ) -> Result<(), SurfaceError> {
        let device = device.expect_downcast_ref();
        let result = unsafe { S::configure(self, device, config) };
        // zgx patch: report outermost HAL configure result before wgpu-core
        // dispatches post-configure completion callbacks.
        #[cfg(any(dx12, gles_with_std, metal, vulkan))]
        record_surface_configure_result(result.is_ok());
        result
    }

    unsafe fn unconfigure(&self, device: &dyn DynDevice) {
        let device = device.expect_downcast_ref();
        unsafe { S::unconfigure(self, device) }
    }

    unsafe fn acquire_texture(
        &self,
        timeout: Option<Duration>,
        fence: &dyn DynFence,
    ) -> Result<DynAcquiredSurfaceTexture, SurfaceError> {
        let fence = fence.expect_downcast_ref();
        unsafe { S::acquire_texture(self, timeout, fence) }.map(|ast| {
            let texture = Box::new(ast.texture);
            let suboptimal = ast.suboptimal;
            DynAcquiredSurfaceTexture {
                texture,
                suboptimal,
            }
        })
    }

    unsafe fn discard_texture(&self, texture: Box<dyn DynSurfaceTexture>) {
        unsafe { S::discard_texture(self, texture.unbox()) }
    }
}
