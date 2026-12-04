//! Acquisition policy, target sizing, and configure error-scope isolation
//! shared by the native renderer and fault-injection tests.
use crate::{GpuError, LostCell, report_uncaptured_gpu_error};

/// Result of presenting the retained target to a native window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresentationStatus {
    /// Presented.
    Presented,
    /// Retry on a later event-loop turn; the rendered target remains valid.
    /// Also returned when surface changes exhaust this turn's recovery budget.
    Timeout,
    /// Wait for visibility before retrying to avoid spinning a hidden window.
    Occluded,
    /// This renderer has no native surface.
    Offscreen,
}

pub(crate) enum Acquisition<T> {
    Frame(T),
    Timeout,
    Occluded,
    Lost,
    Outdated,
    /// The surface is not configured (a previous configure failed or wgpu
    /// reported `CurrentSurfaceTexture::Validation`). Reconfigure, or
    /// recreate and reconfigure, before acquiring again.
    Unconfigured,
}
pub(crate) enum Acquired<T> {
    Frame(T),
    Skipped(PresentationStatus),
}
pub(crate) trait SurfaceSource {
    type Frame;
    fn acquire(&mut self) -> Result<Acquisition<Self::Frame>, GpuError>;
    fn recreate(&mut self) -> Result<(), GpuError>;
    /// Configure the surface for presentation. Returns `Ok(true)` when the
    /// surface is ready to acquire, `Ok(false)` when configuration failed
    /// transiently (surface stays unconfigured, do not call `acquire`), or
    /// `Err` on fatal/device-lost failure.
    fn configure(&mut self) -> Result<bool, GpuError>;
}

pub(crate) fn acquire<S: SurfaceSource>(source: &mut S) -> Result<Acquired<S::Frame>, GpuError> {
    let mut recreated = false;
    let mut reconfigured_in_place = false;
    loop {
        match source.acquire()? {
            Acquisition::Frame(frame) => return Ok(Acquired::Frame(frame)),
            Acquisition::Timeout => return Ok(Acquired::Skipped(PresentationStatus::Timeout)),
            Acquisition::Occluded => return Ok(Acquired::Skipped(PresentationStatus::Occluded)),
            Acquisition::Lost => {
                if recreated {
                    break;
                }
                source.recreate()?;
                recreated = true;
                if !source.configure()? {
                    break;
                }
            }
            Acquisition::Outdated | Acquisition::Unconfigured => {
                if recreated {
                    break;
                }
                if !reconfigured_in_place && source.configure()? {
                    reconfigured_in_place = true;
                } else {
                    // Either in-place configure failed or acquisition still
                    // reported `Outdated`/`Unconfigured` after an in-place
                    // reconfigure: try one replacement surface before yielding.
                    source.recreate()?;
                    recreated = true;
                    if !source.configure()? {
                        break;
                    }
                }
            }
        }
    }
    // Another resize or surface change can race the recovery above, or surface
    // configuration may fail transiently while the native surface settles. Keep
    // the retained frame and yield to the host's bounded retry scheduler instead
    // of calling `get_current_texture` on an unconfigured surface or turning a
    // recoverable acquisition result into an application error.
    // Recreation/device-lost errors still propagate through the `?` paths above.
    Ok(Acquired::Skipped(PresentationStatus::Timeout))
}

/// Run `f` under innermost `OutOfMemory` and `Validation` scopes (pushed and
/// popped in LIFO order) so `Surface::get_current_texture` errors are captured
/// locally even when a caller holds an outer wgpu error scope on the shared
/// device. (`get_current_texture` never dispatches user completion callbacks.)
pub(crate) fn run_with_acquire_scopes<T>(
    device: &wgpu::Device,
    f: impl FnOnce() -> T,
) -> (T, Option<wgpu::Error>, Option<wgpu::Error>) {
    let oom_scope = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
    let validation_scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let result = f();
    let validation = pollster::block_on(validation_scope.pop());
    let oom = pollster::block_on(oom_scope.pop());
    (result, validation, oom)
}

/// Resolve `Surface::get_current_texture` together with the device's lost
/// state and our innermost acquisition error scopes. Device loss and OOM are
/// fatal even when `wgpu` reports `CurrentSurfaceTexture::Validation` under a
/// caller's outer `ErrorFilter::OutOfMemory` scope; recoverable validation
/// failures map to `Acquisition::Unconfigured`.
pub(crate) fn classify_acquire_outcome(
    lost: &LostCell,
    acquired: wgpu::CurrentSurfaceTexture,
    acquire_validation: Option<wgpu::Error>,
    acquire_oom: Option<wgpu::Error>,
) -> Result<(Acquisition<wgpu::SurfaceTexture>, bool), GpuError> {
    if let Some(reason) = lost.lock().unwrap_or_else(|p| p.into_inner()).clone() {
        return Err(GpuError::device_lost(&reason));
    }
    if let Some(error) = acquire_oom {
        return Err(GpuError(format!(
            "surface acquisition out of memory: {error}"
        )));
    }
    if let Some(error) = acquire_validation
        && !matches!(acquired, wgpu::CurrentSurfaceTexture::Validation)
    {
        report_uncaptured_gpu_error(lost, error);
    }
    Ok(match acquired {
        wgpu::CurrentSurfaceTexture::Success(frame) => (Acquisition::Frame(frame), false),
        wgpu::CurrentSurfaceTexture::Suboptimal(frame) => (Acquisition::Frame(frame), true),
        wgpu::CurrentSurfaceTexture::Timeout => (Acquisition::Timeout, false),
        wgpu::CurrentSurfaceTexture::Occluded => (Acquisition::Occluded, false),
        wgpu::CurrentSurfaceTexture::Lost => (Acquisition::Lost, false),
        wgpu::CurrentSurfaceTexture::Outdated => (Acquisition::Outdated, false),
        wgpu::CurrentSurfaceTexture::Validation => (Acquisition::Unconfigured, false),
    })
}

/// Minimum non-zero GPU render scale used when downscaling an extreme
/// oversized stretched target into `1..=max_gpu_dim`.
pub(crate) const MIN_GPU_SCALE: f64 = 1e-4;

/// Synchronized layout, GPU target, and pointer sizing plan for a native
/// window of `width` × `height` physical pixels at `content_scale` on a device
/// capped at `max_gpu_dim`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NativeTargetPlan {
    /// Physical dimensions to pair with `viewport_scale` for logical layout.
    /// On stretched paths this remains the exact native window size so layout
    /// is independent of integer GPU target rounding and any render-scale
    /// floor; on 1:1 paths it clamps to `gpu_size`.
    pub viewport_size: (u32, u32),
    /// Scale factor paired with `viewport_size` for logical layout.
    pub viewport_scale: f64,
    /// Fitted GPU swapchain / render-target physical pixel dimensions.
    pub gpu_size: (u32, u32),
    /// Effective GPU render scale (pixels in `gpu_size` per logical point).
    pub gpu_scale: f64,
    /// Per-axis native physical pixels per logical point for pointer/touch/IME
    /// hit-testing against the presented frame.
    pub pointer_scale: (f64, f64),
}

/// Shared native-surface target sizing plan used by both [`crate::GpuRenderer`]
/// (constructors, `set_scale_factor`, `try_resize`) and `zgx-desktop`:
/// - Within `max_gpu_dim`, all dimensions and scales pass through unchanged.
/// - On stretched presentation paths ([`crate::GpuRenderer::stretches_swapchain`]),
///   keeps `viewport_size`/`viewport_scale` at the exact native window size
///   and content scale while fitting `gpu_size` proportionally into
///   `1..=max_gpu_dim`, deriving `gpu_scale` from the limiting axis, and
///   computing per-axis `pointer_scale` so native input aligns with the
///   stretched presentation with zero drift.
/// - On 1:1 physical-pixel paths, clamps both `viewport_size` and `gpu_size`
///   independently to `1..=max_gpu_dim` at `content_scale`.
pub fn plan_native_target(
    width: u32,
    height: u32,
    content_scale: f64,
    max_gpu_dim: u32,
    stretches_swapchain: bool,
) -> NativeTargetPlan {
    let max_dim = max_gpu_dim.max(1);
    if width == 0
        || height == 0
        || !content_scale.is_finite()
        || content_scale <= 0.
        || (width <= max_dim && height <= max_dim)
    {
        return NativeTargetPlan {
            viewport_size: (width, height),
            viewport_scale: content_scale,
            gpu_size: (width, height),
            gpu_scale: content_scale,
            pointer_scale: (content_scale, content_scale),
        };
    }
    if stretches_swapchain {
        let ratio = (max_dim as f64 / width as f64).min(max_dim as f64 / height as f64);
        let (gpu_w, gpu_h) = fit_native_target_size(width, height, max_dim, true);
        let gpu_scale = (content_scale * ratio).max(MIN_GPU_SCALE);
        let pointer_scale = (
            gpu_scale * (width as f64 / gpu_w as f64),
            gpu_scale * (height as f64 / gpu_h as f64),
        );
        NativeTargetPlan {
            viewport_size: (width, height),
            viewport_scale: content_scale,
            gpu_size: (gpu_w, gpu_h),
            gpu_scale,
            pointer_scale,
        }
    } else {
        let (gpu_w, gpu_h) = fit_native_target_size(width, height, max_dim, false);
        NativeTargetPlan {
            viewport_size: (gpu_w, gpu_h),
            viewport_scale: content_scale,
            gpu_size: (gpu_w, gpu_h),
            gpu_scale: content_scale,
            pointer_scale: (content_scale, content_scale),
        }
    }
}

/// Compute the physical target size for a native surface of `width` × `height`
/// on a device whose maximum 2D texture dimension is `max_dim`. When
/// `preserve_aspect` is true (stretched presentation paths where
/// [`crate::GpuRenderer::stretches_swapchain`] is true), oversized dimensions
/// downscale proportionally into `1..=max_dim` (rounding the non-limiting axis
/// up) so initial swapchain configuration and desktop planning allocate the
/// exact same target size; otherwise each axis clamps independently to
/// `1..=max_dim`.
pub fn fit_native_target_size(
    width: u32,
    height: u32,
    max_dim: u32,
    preserve_aspect: bool,
) -> (u32, u32) {
    let max_dim = max_dim.max(1);
    if preserve_aspect && (width > max_dim || height > max_dim) {
        let ratio =
            (max_dim as f64 / width.max(1) as f64).min(max_dim as f64 / height.max(1) as f64);
        let w = ((width as f64 * ratio).ceil() as u32).clamp(1, max_dim);
        let h = ((height as f64 * ratio).ceil() as u32).clamp(1, max_dim);
        return (w, h);
    }
    (width.clamp(1, max_dim), height.clamp(1, max_dim))
}

/// On Windows, only a wgpu DX12 HWND swap chain (`DxgiFromHwnd`, without a
/// renderer-owned DirectComposition chain or caller visual) stretches to the
/// window bounds via `DXGI_SCALING_STRETCH`. `dxgi_present::Chain` (Direct3D
/// 12/11), wgpu's default `DxgiFromVisual`, caller visuals
/// (`for_window_visual`/`for_overlay_visual`), and Vulkan all present 1:1 in
/// physical pixels without a visual scale transform.
pub(crate) fn windows_stretches_swapchain(
    own: bool,
    has_own_chain: bool,
    backend: wgpu::Backend,
    dx12_presentation: wgpu::Dx12SwapchainKind,
) -> bool {
    own && !has_own_chain
        && backend == wgpu::Backend::Dx12
        && dx12_presentation == wgpu::Dx12SwapchainKind::DxgiFromHwnd
}

pub(crate) fn renderer_stretches_swapchain(
    offscreen: bool,
    own: bool,
    has_own_chain: bool,
    backend: wgpu::Backend,
    dx12_presentation: wgpu::Dx12SwapchainKind,
) -> bool {
    if offscreen {
        return false;
    }
    if cfg!(target_os = "macos") {
        true
    } else if cfg!(windows) {
        windows_stretches_swapchain(own, has_own_chain, backend, dx12_presentation)
    } else {
        false
    }
}

/// Native surface-backed targets fit oversized requests within the device's
/// maximum 2D texture dimension according to the renderer's active presentation
/// mode; exact-size offscreen targets reject oversized requests so callers
/// never silently receive a smaller readback buffer.
pub(crate) fn effective_resize_size(
    width: u32,
    height: u32,
    max_dim: u32,
    offscreen: bool,
    stretches_swapchain: bool,
) -> Option<(u32, u32)> {
    let max_dim = max_dim.max(1);
    if offscreen && (width > max_dim || height > max_dim) {
        return None;
    }
    Some(fit_native_target_size(
        width,
        height,
        max_dim,
        stretches_swapchain,
    ))
}

pub(crate) fn is_surface_configure_error(error: &wgpu::Error) -> bool {
    let source: &(dyn std::error::Error + 'static) = match error {
        wgpu::Error::OutOfMemory { source }
        | wgpu::Error::Validation { source, .. }
        | wgpu::Error::Internal { source, .. } => source.as_ref(),
    };
    source.to_string().starts_with("In Surface::configure")
}

pub(crate) enum ConfigureFailure {
    DeviceLost(String),
    /// Only constructed when wgpu reports an error attributed to this surface's
    /// `Surface::configure` call—never for unrelated callback errors.
    SurfaceConfigure(wgpu::Error),
}

/// Device loss and OOM during initial surface configuration are fatal; other
/// rejections are deferred for all native surface targets (owned windows,
/// raw-handle popups, and composition visuals) so presentation recovery
/// retries cleanly once the native surface settles.
pub(crate) fn handle_initial_configure_failure(failure: ConfigureFailure) -> Result<(), GpuError> {
    match failure {
        ConfigureFailure::DeviceLost(reason) => Err(GpuError::device_lost(&reason)),
        ConfigureFailure::SurfaceConfigure(error) => {
            if matches!(error, wgpu::Error::OutOfMemory { .. }) {
                return Err(GpuError(format!("surface configuration: {error}")));
            }
            eprintln!("zgx: initial surface configuration deferred: {error}");
            Ok(())
        }
    }
}

/// Drain pending device callbacks outside our internal `Surface::configure`
/// error scope. Wait at most once for GPU work already in flight so live
/// resizes cannot be stalled across multiple newly submitted GPU batches on a
/// shared device, then run bounded nonblocking polls to flush ready follow-up
/// callbacks (such as a work-done callback scheduling another work-done
/// callback) before opening the configure scope.
pub(crate) fn drain_device_callbacks(device: &wgpu::Device) {
    const FOLLOW_UP_POLLS: usize = 7;
    if device.poll(wgpu::PollType::wait_indefinitely()).is_err() {
        return;
    }
    for _ in 0..FOLLOW_UP_POLLS {
        if device.poll(wgpu::PollType::Poll).is_err() {
            break;
        }
    }
}

/// Re-emit a non-surface validation error on `device` after our internal
/// `ErrorFilter::Validation` scope has popped so a caller's outer
/// `ErrorFilter::Validation` scope still receives the validation signal
/// (without panicking in debug builds), while an unguarded caller still hits
/// the normal `on_uncaptured_error` handler.
fn forward_unrelated_validation_error(device: &wgpu::Device, error: &wgpu::Error) {
    let label = format!("zgx: device callback validation error during Surface::configure: {error}");
    let _ = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(&label),
        size: wgpu::Extent3d {
            width: 0,
            height: 0,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ConfigureObservation {
    /// Patched `wgpu-hal` (or the unpatched work-done sentinel firing on the
    /// configuring thread inside `Surface::configure`) proved this surface's
    /// configure succeeded before post-configure callbacks ran.
    Succeeded,
    /// Patched `wgpu-hal` observed this surface's HAL `configure()` return `Err`.
    HalFailed,
    /// Neither HAL success nor another thread's poll was observed (pre-HAL
    /// `wgpu-core` rejection, or unpatched sentinel remained pending—proving
    /// `user_callbacks.fire()` did not run during `Surface::configure`).
    Pending,
    /// Unpatched fallback only: another polling thread consumed the work-done
    /// sentinel before `Surface::configure` ran, so an `"In Surface::configure"`
    /// validation error captured in our inner scope could belong either to this
    /// surface or to a callback configuring another surface.
    Ambiguous,
}

pub(crate) enum ConfigureAttempt {
    Ok,
    Failed(ConfigureFailure),
    /// Unpatched first-configure only: another thread polled away the marker
    /// and a `"In Surface::configure"` validation error arrived; run one
    /// bounded disambiguation pass so a valid surface is never falsely left
    /// unconfigured and another surface's validation error still reaches the
    /// caller's outer scope.
    NeedsDisambiguation(wgpu::Error),
}

pub(crate) fn classify_configure_scope_error(
    device: &wgpu::Device,
    lost: &LostCell,
    observation: ConfigureObservation,
    surface_ever_configured: bool,
    validation_error: Option<wgpu::Error>,
) -> ConfigureAttempt {
    if let Some(reason) = lost.lock().unwrap_or_else(|p| p.into_inner()).clone() {
        return ConfigureAttempt::Failed(ConfigureFailure::DeviceLost(reason));
    }
    if let Some(error) = validation_error {
        if !is_surface_configure_error(&error) {
            forward_unrelated_validation_error(device, &error);
        } else {
            match observation {
                // Proved this surface succeeded before `user_callbacks.fire()`
                // ran: even an `"In Surface::configure"` error came from a
                // callback configuring a different surface.
                ConfigureObservation::Succeeded => {
                    forward_unrelated_validation_error(device, &error);
                }
                // Proved `user_callbacks.fire()` did not run (or HAL failed):
                // `"In Surface::configure"` belongs strictly to this surface.
                ConfigureObservation::HalFailed | ConfigureObservation::Pending => {
                    return ConfigureAttempt::Failed(ConfigureFailure::SurfaceConfigure(error));
                }
                // Unpatched fallback with another polling thread consuming the
                // marker: for an already-configured surface, forward the
                // validation error and keep `surface_configured = true` so
                // `get_current_texture()` safely verifies usability without
                // panic or unnecessary swapchain recreation (`CoreSurface.error_sink`
                // is permanently populated once configured once). For a
                // brand-new surface (`!surface_ever_configured`), disambiguate
                // with one bounded pass before deciding.
                ConfigureObservation::Ambiguous => {
                    if surface_ever_configured {
                        forward_unrelated_validation_error(device, &error);
                    } else {
                        return ConfigureAttempt::NeedsDisambiguation(error);
                    }
                }
            }
        }
    }
    if observation == ConfigureObservation::HalFailed {
        return ConfigureAttempt::Failed(ConfigureFailure::SurfaceConfigure(
            wgpu::Error::Validation {
                source: Box::new(std::io::Error::other(
                    "In Surface::configure: HAL surface configuration failed",
                )),
                description: "HAL surface configuration failed".into(),
            },
        ));
    }
    ConfigureAttempt::Ok
}

pub(crate) fn run_configure_attempts(
    device: &wgpu::Device,
    lost: &LostCell,
    surface_ever_configured: bool,
    mut run_once: impl FnMut() -> (ConfigureObservation, Option<wgpu::Error>),
) -> Result<(), ConfigureFailure> {
    let mut step = || {
        let (observation, validation) = run_once();
        classify_configure_scope_error(
            device,
            lost,
            observation,
            surface_ever_configured,
            validation,
        )
    };
    match step() {
        ConfigureAttempt::Ok => Ok(()),
        ConfigureAttempt::Failed(failure) => Err(failure),
        ConfigureAttempt::NeedsDisambiguation(first_error) => match step() {
            ConfigureAttempt::Ok => {
                // Disambiguation confirmed this surface configures cleanly;
                // `first_error` belonged to another surface's callback, so
                // deliver it to any caller outer Validation scope.
                forward_unrelated_validation_error(device, &first_error);
                Ok(())
            }
            ConfigureAttempt::Failed(failure) => Err(failure),
            ConfigureAttempt::NeedsDisambiguation(second_error) => {
                forward_unrelated_validation_error(device, &first_error);
                forward_unrelated_validation_error(device, &second_error);
                Err(ConfigureFailure::SurfaceConfigure(second_error))
            }
        },
    }
}

/// Run `attempt` under an innermost `ErrorFilter::Validation` scope ONLY (never
/// an inner `OutOfMemory` scope):
/// - In `wgpu-core 29.0.4`, every `OutOfMemory` inside `Device::configure_surface`
///   calls `handle_hal_error` -> `self.lose(...)`, synchronously firing
///   `device_lost_closure` (setting `lost`, returned as `DeviceLost`) while
///   still allowing any caller outer `OutOfMemory` scope to observe it.
/// - Any non-fatal `OutOfMemory` raised by a post-configure completion callback
///   (`handle_hal_error_with_nonfatal_oom`) flows directly to the caller's
///   outer `OutOfMemory` scope (or `on_uncaptured_error`) via wgpu's native
///   routing without ever being captured or suppressed by `zgx-gpu`.
pub(crate) fn run_configure_with_scopes(
    device: &wgpu::Device,
    lost: &LostCell,
    surface_ever_configured: bool,
    mut attempt: impl FnMut() -> ConfigureObservation,
) -> Result<(), ConfigureFailure> {
    run_configure_attempts(device, lost, surface_ever_configured, || {
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let observation = attempt();
        let validation = pollster::block_on(validation.pop());
        (observation, validation)
    })
}

/// Fallback configure-outcome observer used when building against unpatched
/// crates.io `wgpu-hal` (`not(zgx_wgpu_hal_patched)`).
///
/// In `wgpu-core 29.0.4` (`Device::configure_surface`), `user_callbacks.fire()`
/// runs on the configuring thread ONLY on the success path after
/// `surface_raw.configure` returns `Ok(())` and `surface.presentation` is
/// installed—never on any error path. The 3-state sentinel distinguishes:
/// - `Succeeded`: marker fired on this thread while `Surface::configure` ran.
/// - `Pending`: marker was not consumed at all, proving `user_callbacks.fire()`
///   did not run during `Surface::configure`.
/// - `Ambiguous`: another thread polled the shared device and consumed the
///   marker before `Surface::configure` ran.
#[cfg_attr(all(zgx_wgpu_hal_patched, not(test)), allow(dead_code))]
pub(crate) fn observe_configure_via_work_done(
    queue: &wgpu::Queue,
    f: impl FnOnce(),
) -> ConfigureObservation {
    use std::sync::{
        Arc,
        atomic::{AtomicBool, AtomicU8, Ordering},
    };
    const PENDING: u8 = 0;
    const FIRED_IN_CONFIGURE: u8 = 1;
    const CONSUMED_OUTSIDE: u8 = 2;
    struct ClearOnDrop(Arc<AtomicBool>);
    impl Drop for ClearOnDrop {
        fn drop(&mut self) {
            self.0.store(false, Ordering::Release);
        }
    }
    let caller_thread = std::thread::current().id();
    let in_configure = Arc::new(AtomicBool::new(true));
    let state = Arc::new(AtomicU8::new(PENDING));
    let in_flag = Arc::clone(&in_configure);
    let state_flag = Arc::clone(&state);
    queue.on_submitted_work_done(move || {
        let outcome =
            if std::thread::current().id() == caller_thread && in_flag.load(Ordering::Acquire) {
                FIRED_IN_CONFIGURE
            } else {
                CONSUMED_OUTSIDE
            };
        let _ = state_flag.compare_exchange(PENDING, outcome, Ordering::AcqRel, Ordering::Acquire);
    });
    let _guard = ClearOnDrop(in_configure);
    f();
    match state.load(Ordering::Acquire) {
        FIRED_IN_CONFIGURE => ConfigureObservation::Succeeded,
        CONSUMED_OUTSIDE => ConfigureObservation::Ambiguous,
        _ => ConfigureObservation::Pending,
    }
}

/// Configure `surface` under an innermost validation error scope so a rejected
/// configuration is always observed (even if the caller holds an outer wgpu
/// error scope on the same device) instead of silently leaving a
/// never-configured surface marked ready to acquire, while leaving caller outer
/// `OutOfMemory` scopes unobstructed for callback allocations.
pub(crate) fn configure_surface(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    lost: &LostCell,
    surface: &wgpu::Surface<'_>,
    config: &wgpu::SurfaceConfiguration,
    surface_ever_configured: bool,
) -> Result<(), ConfigureFailure> {
    drain_device_callbacks(device);
    run_configure_with_scopes(device, lost, surface_ever_configured, || {
        #[cfg(zgx_wgpu_hal_patched)]
        {
            let _ = queue;
            let ((), hal_outcome) =
                wgpu::hal::observe_surface_configure(|| surface.configure(device, config));
            match hal_outcome {
                Some(true) => ConfigureObservation::Succeeded,
                Some(false) => ConfigureObservation::HalFailed,
                None => ConfigureObservation::Pending,
            }
        }
        #[cfg(not(zgx_wgpu_hal_patched))]
        {
            observe_configure_via_work_done(queue, || {
                surface.configure(device, config);
            })
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    struct Fake {
        outcomes: VecDeque<Result<Acquisition<u32>, GpuError>>,
        configure_outcomes: VecDeque<Result<bool, GpuError>>,
        calls: Vec<&'static str>,
        recreate_fails: bool,
    }
    impl Fake {
        fn new(outcomes: impl IntoIterator<Item = Acquisition<u32>>) -> Self {
            Self {
                outcomes: outcomes.into_iter().map(Ok).collect(),
                configure_outcomes: VecDeque::new(),
                calls: vec![],
                recreate_fails: false,
            }
        }
    }
    impl SurfaceSource for Fake {
        type Frame = u32;
        fn acquire(&mut self) -> Result<Acquisition<u32>, GpuError> {
            self.calls.push("acquire");
            self.outcomes
                .pop_front()
                .expect("unbounded acquisition retry")
        }
        fn recreate(&mut self) -> Result<(), GpuError> {
            self.calls.push("recreate");
            if self.recreate_fails {
                Err(GpuError("recreate failed".into()))
            } else {
                Ok(())
            }
        }
        fn configure(&mut self) -> Result<bool, GpuError> {
            self.calls.push("configure");
            self.configure_outcomes.pop_front().unwrap_or(Ok(true))
        }
    }
    #[test]
    fn lost_recreates_before_configuring_and_acquires_replacement() {
        let mut source = Fake::new([Acquisition::Lost, Acquisition::Frame(17)]);
        assert!(matches!(acquire(&mut source).unwrap(), Acquired::Frame(17)));
        assert_eq!(
            source.calls,
            ["acquire", "recreate", "configure", "acquire"]
        );
    }
    #[test]
    fn outdated_preserves_surface_and_reconfigures() {
        let mut source = Fake::new([Acquisition::Outdated, Acquisition::Frame(19)]);
        assert!(matches!(acquire(&mut source).unwrap(), Acquired::Frame(19)));
        assert_eq!(source.calls, ["acquire", "configure", "acquire"]);
    }
    #[test]
    fn skipped_frames_are_distinct_and_do_not_retry_or_configure() {
        for (outcome, expected) in [
            (Acquisition::Timeout, PresentationStatus::Timeout),
            (Acquisition::Occluded, PresentationStatus::Occluded),
        ] {
            let mut source = Fake::new([outcome]);
            assert!(
                matches!(acquire(&mut source).unwrap(), Acquired::Skipped(status) if status == expected)
            );
            assert_eq!(source.calls, ["acquire"]);
        }
    }
    #[test]
    fn recovered_surface_can_skip_then_succeed_on_a_later_call() {
        let mut source = Fake::new([
            Acquisition::Lost,
            Acquisition::Timeout,
            Acquisition::Frame(23),
        ]);
        assert!(matches!(
            acquire(&mut source).unwrap(),
            Acquired::Skipped(PresentationStatus::Timeout)
        ));
        assert!(matches!(acquire(&mut source).unwrap(), Acquired::Frame(23)));
        assert_eq!(
            source.calls,
            ["acquire", "recreate", "configure", "acquire", "acquire"]
        );
    }
    #[test]
    fn repeated_surface_changes_yield_and_can_recover_on_a_later_turn() {
        for second in [
            Acquisition::Lost,
            Acquisition::Outdated,
            Acquisition::Unconfigured,
        ] {
            // Once a replacement surface was already created, a second surface
            // change yields `Timeout` and lets the next host turn recover.
            let mut source = Fake::new([Acquisition::Lost, second, Acquisition::Frame(29)]);
            assert!(matches!(
                acquire(&mut source).unwrap(),
                Acquired::Skipped(PresentationStatus::Timeout)
            ));
            let expected = vec!["acquire", "recreate", "configure", "acquire"];
            assert_eq!(source.calls, expected);
            assert!(matches!(acquire(&mut source).unwrap(), Acquired::Frame(29)));
            assert_eq!(source.calls.len(), expected.len() + 1);
        }
        for first_unconfigured in [false, true] {
            for second in [
                Acquisition::Lost,
                Acquisition::Outdated,
                Acquisition::Unconfigured,
            ] {
                let first = if first_unconfigured {
                    Acquisition::Unconfigured
                } else {
                    Acquisition::Outdated
                };
                // An in-place reconfigure followed by another surface change
                // tries one replacement surface before yielding; if that
                // replacement also changes, yield `Timeout` and recover next turn.
                let mut source =
                    Fake::new([first, second, Acquisition::Outdated, Acquisition::Frame(29)]);
                assert!(matches!(
                    acquire(&mut source).unwrap(),
                    Acquired::Skipped(PresentationStatus::Timeout)
                ));
                let expected = vec![
                    "acquire",
                    "configure",
                    "acquire",
                    "recreate",
                    "configure",
                    "acquire",
                ];
                assert_eq!(source.calls, expected);
                assert!(matches!(acquire(&mut source).unwrap(), Acquired::Frame(29)));
                assert_eq!(source.calls.len(), expected.len() + 1);
            }
        }
    }
    #[test]
    fn persistent_surface_changes_remain_bounded_on_each_host_retry() {
        let mut source = Fake::new((0..8).map(|_| Acquisition::Lost));
        for attempt in 1..=4 {
            assert!(matches!(
                acquire(&mut source).unwrap(),
                Acquired::Skipped(PresentationStatus::Timeout)
            ));
            assert_eq!(source.calls.len(), attempt * 4);
        }
        assert!(source.outcomes.is_empty());
    }
    #[test]
    fn recreation_and_acquisition_errors_propagate_without_retry() {
        let mut source = Fake::new([Acquisition::Lost]);
        source.recreate_fails = true;
        assert!(acquire(&mut source).is_err());
        assert_eq!(source.calls, ["acquire", "recreate"]);
        let mut source = Fake::new([]);
        source
            .outcomes
            .push_back(Err(GpuError("validation failed".into())));
        assert!(acquire(&mut source).is_err());
        assert_eq!(source.calls, ["acquire"]);
    }
    #[test]
    fn unconfigured_surface_reconfigures_and_acquires() {
        let mut source = Fake::new([Acquisition::Unconfigured, Acquisition::Frame(31)]);
        assert!(matches!(acquire(&mut source).unwrap(), Acquired::Frame(31)));
        assert_eq!(source.calls, ["acquire", "configure", "acquire"]);
    }
    #[test]
    fn failed_configure_after_lost_skips_without_reacquiring() {
        let mut source = Fake::new([Acquisition::Lost]);
        source.configure_outcomes.push_back(Ok(false));
        assert!(matches!(
            acquire(&mut source).unwrap(),
            Acquired::Skipped(PresentationStatus::Timeout)
        ));
        assert_eq!(source.calls, ["acquire", "recreate", "configure"]);
    }
    #[test]
    fn failed_configure_on_outdated_or_unconfigured_recreates_before_yielding() {
        for first in [Acquisition::Outdated, Acquisition::Unconfigured] {
            // Reconfigure fails -> recreate + reconfigure succeeds -> acquires frame.
            let mut source = Fake::new([first, Acquisition::Frame(37)]);
            source.configure_outcomes.extend([Ok(false), Ok(true)]);
            assert!(matches!(acquire(&mut source).unwrap(), Acquired::Frame(37)));
            assert_eq!(
                source.calls,
                ["acquire", "configure", "recreate", "configure", "acquire"]
            );
        }
        for first in [Acquisition::Outdated, Acquisition::Unconfigured] {
            // Both configure attempts fail -> skip without calling acquire on an unconfigured surface.
            let mut source = Fake::new([first]);
            source.configure_outcomes.extend([Ok(false), Ok(false)]);
            assert!(matches!(
                acquire(&mut source).unwrap(),
                Acquired::Skipped(PresentationStatus::Timeout)
            ));
            assert_eq!(
                source.calls,
                ["acquire", "configure", "recreate", "configure"]
            );
        }
    }
    #[test]
    fn fatal_configure_error_propagates_without_retry() {
        for err in [
            GpuError::device_lost("lost"),
            GpuError("surface configuration out of memory: oom".into()),
        ] {
            let mut source = Fake::new([Acquisition::Unconfigured]);
            source.configure_outcomes.push_back(Err(err));
            assert!(acquire(&mut source).is_err());
            assert_eq!(source.calls, ["acquire", "configure"]);
        }
    }
    #[test]
    fn in_place_reconfigure_followed_by_surface_change_recreates_once_before_yielding() {
        // Acquisition reports Outdated or Unconfigured, in-place configure
        // succeeds, retry still reports Lost/Outdated/Unconfigured -> recreate
        // + configure once -> acquires replacement frame.
        for first_unconfigured in [false, true] {
            for second in [
                Acquisition::Lost,
                Acquisition::Outdated,
                Acquisition::Unconfigured,
            ] {
                let first = if first_unconfigured {
                    Acquisition::Unconfigured
                } else {
                    Acquisition::Outdated
                };
                let mut source = Fake::new([first, second, Acquisition::Frame(41)]);
                assert!(matches!(acquire(&mut source).unwrap(), Acquired::Frame(41)));
                assert_eq!(
                    source.calls,
                    [
                        "acquire",
                        "configure",
                        "acquire",
                        "recreate",
                        "configure",
                        "acquire"
                    ]
                );
            }
        }

        // If the replacement surface also reports Unconfigured, yield Timeout
        // instead of looping indefinitely.
        let mut source = Fake::new([
            Acquisition::Unconfigured,
            Acquisition::Unconfigured,
            Acquisition::Unconfigured,
        ]);
        assert!(matches!(
            acquire(&mut source).unwrap(),
            Acquired::Skipped(PresentationStatus::Timeout)
        ));
        assert_eq!(
            source.calls,
            [
                "acquire",
                "configure",
                "acquire",
                "recreate",
                "configure",
                "acquire"
            ]
        );

        // If configuring the replacement fails transiently, skip without
        // acquiring from an unconfigured surface.
        let mut source = Fake::new([Acquisition::Unconfigured, Acquisition::Unconfigured]);
        source.configure_outcomes.extend([Ok(true), Ok(false)]);
        assert!(matches!(
            acquire(&mut source).unwrap(),
            Acquired::Skipped(PresentationStatus::Timeout)
        ));
        assert_eq!(
            source.calls,
            ["acquire", "configure", "acquire", "recreate", "configure"]
        );

        // Fatal configure error on the replacement propagates immediately.
        let mut source = Fake::new([Acquisition::Unconfigured, Acquisition::Unconfigured]);
        source.configure_outcomes.extend([
            Ok(true),
            Err(GpuError("surface configuration out of memory: oom".into())),
        ]);
        assert!(acquire(&mut source).is_err());
        assert_eq!(
            source.calls,
            ["acquire", "configure", "acquire", "recreate", "configure"]
        );
    }
}
