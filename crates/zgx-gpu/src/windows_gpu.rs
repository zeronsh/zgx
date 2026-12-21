//! Which of a Windows machine's GPUs an interface draws on
//! (`power_preference`): DXGI's first for low power, unless no display
//! hangs off it and one does off the first for high performance.
//!
//! The first keeps a laptop's discrete GPU asleep, and a laptop's panel
//! hangs off its integrated GPU. A desktop whose processor's graphics are on
//! beside the card its monitors are plugged into has none there: the
//! interface then drew on a GPU of two compute units (a Ryzen 7900X's beside
//! an RX 9070 XT), every frame copied across to the card that shows it. As
//! Linux's display server says which GPU it composites with
//! (display_gpu.rs), DXGI says which drive displays.
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory2, DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_CREATE_FACTORY_FLAGS, DXGI_GPU_PREFERENCE,
    DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE, DXGI_GPU_PREFERENCE_MINIMUM_POWER, IDXGIAdapter1,
    IDXGIFactory6,
};

/// The preference DXGI is asked with, for wgpu.
pub(crate) fn power_preference() -> wgpu::PowerPreference {
    match low_power_drives_no_display() {
        true => wgpu::PowerPreference::HighPerformance,
        false => wgpu::PowerPreference::LowPower,
    }
}
/// `power_preference`, as DXGI takes it.
#[cfg(d3d11)]
pub(crate) fn dxgi_preference() -> DXGI_GPU_PREFERENCE {
    match low_power_drives_no_display() {
        true => DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE,
        false => DXGI_GPU_PREFERENCE_MINIMUM_POWER,
    }
}

/// Whether the first GPU for low power has no display while the first for
/// high performance, another, has one. Opens no device.
fn low_power_drives_no_display() -> bool {
    // SAFETY: A plain DXGI call, its result checked.
    let Ok(factory) =
        (unsafe { CreateDXGIFactory2::<IDXGIFactory6>(DXGI_CREATE_FACTORY_FLAGS(0)) })
    else {
        return false;
    };
    let (Some(low), Some(high)) = (
        first(&factory, DXGI_GPU_PREFERENCE_MINIMUM_POWER),
        first(&factory, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE),
    ) else {
        return false;
    };
    low.luid != high.luid && !low.displays && high.displays
}

/// A GPU, as the choice sees it.
struct Gpu {
    luid: (u32, i32),
    displays: bool,
}
/// The first GPU for `preference`, never a software adapter.
fn first(factory: &IDXGIFactory6, preference: DXGI_GPU_PREFERENCE) -> Option<Gpu> {
    (0..)
        .map_while(|index| {
            // SAFETY: A call on a live factory, its result checked.
            unsafe { factory.EnumAdapterByGpuPreference::<IDXGIAdapter1>(index, preference) }.ok()
        })
        .find_map(|adapter| {
            // SAFETY: Reads a live adapter's description.
            let desc = unsafe { adapter.GetDesc1() }.ok()?;
            // Without a GPU, DXGI lists WARP twice, once claiming to be
            // hardware.
            let name = String::from_utf16_lossy(&desc.Description);
            let software = desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0
                || (desc.VendorId == 0x1414 && name.contains("Basic Render Driver"));
            (!software).then(|| Gpu {
                luid: (desc.AdapterLuid.LowPart, desc.AdapterLuid.HighPart),
                // SAFETY: A call on a live adapter, its result checked.
                displays: unsafe { adapter.EnumOutputs(0) }.is_ok(),
            })
        })
}
