//! GPU views drawn natively (`zgx_gpu::native_view`): a painter's own Metal,
//! Vulkan or Direct3D 12 commands, on the renderer's queue, show in its
//! frame; what it made with the device retires while the device lives, as
//! the view is let go of, as its renderer goes, and before it is drawn on
//! another device. Under Direct3D 11 (windows-d3d11 runs these with
//! `--features d3d11`) the painter draws on the views' Direct3D 12 device
//! (`view_host`), handed over to Direct3D 11.
use std::{cell::RefCell, rc::Rc};
use zgx::{compose::prelude::*, gpu_view::GpuView, widgets::Ui};
use zgx_gpu::{
    GpuRenderer,
    native_view::{self, NativeFrame, NativePainter, backend},
};

/// What a painter heard, in order.
#[derive(Clone, Debug, PartialEq)]
enum Heard {
    Paint { backend: u32, size: (u32, u32) },
    Retire,
    Free,
}

/// Clears its frames natively to `color`, keeping what it made until
/// retired.
struct Clear {
    color: Rc<RefCell<[f64; 4]>>,
    heard: Rc<RefCell<Vec<Heard>>>,
    kept: Option<platform::Kept>,
}
impl NativePainter for Clear {
    fn paint(&mut self, frame: &NativeFrame) {
        assert!(!frame.texture.is_null() && !frame.device.is_null() && !frame.queue.is_null());
        assert!(frame.format != 0, "a format: {frame:?}");
        self.heard.borrow_mut().push(Heard::Paint {
            backend: frame.backend,
            size: (frame.width, frame.height),
        });
        let kept = self.kept.get_or_insert_with(|| platform::Kept::new(frame));
        kept.clear(frame, *self.color.borrow());
    }
    fn retire(&mut self, frame: &NativeFrame) {
        assert!(frame.texture.is_null() && !frame.device.is_null());
        self.heard.borrow_mut().push(Heard::Retire);
        if let Some(kept) = self.kept.take() {
            kept.retire(frame);
        }
    }
}
impl Drop for Clear {
    fn drop(&mut self) {
        assert!(self.kept.is_none(), "dropped before it retired");
        self.heard.borrow_mut().push(Heard::Free);
    }
}

/// The backend this platform's renderer draws with.
fn expected() -> u32 {
    if cfg!(target_os = "macos") {
        backend::METAL
    } else if cfg!(windows) {
        backend::D3D12
    } else {
        backend::VULKAN
    }
}

struct Window {
    ui: Ui,
    gpu: GpuRenderer,
    shown: zgx::compose::ViewHandle,
}
impl Window {
    /// A 64 by 64 window showing `view` whole, at scale 1; `None` with no
    /// renderer a native painter could draw into.
    fn new(view: &GpuView) -> Option<Self> {
        // Direct3D 11 (`ZGX_D3D11`) draws frames itself, wgpu on its no-op
        // backend: no device for a painter, and a GPU view's image is left
        // out of the frame (`d3d11_left_out`).
        if cfg!(d3d11) && std::env::var_os("ZGX_D3D11").is_some_and(|value| value != "0") {
            eprintln!("skipped: Direct3D 11 draws no native view (d3d11_left_out)");
            return None;
        }
        let gpu = GpuRenderer::new(64, 64).ok()?;
        let mut ui = Ui::new(64., 64.);
        let shown = ui.mount(
            div()
                .size(64., 64.)
                .bg(zgx::scene::Color(0, 0, 0, 255))
                .child(gpu_view("native", view).size(64., 64.)),
        );
        Some(Self { ui, gpu, shown })
    }
    fn draw(&mut self) {
        self.ui.prepare_frame();
        let report = self.ui.scene.borrow_mut().flush();
        self.gpu
            .render(&self.ui.scene.borrow(), &report.damage)
            .unwrap();
    }
    fn middle(&self) -> [u8; 4] {
        let pixels = self.gpu.readback().unwrap();
        pixels[(32 * 64 + 32) * 4..][..4].try_into().unwrap()
    }
}

/// A painter's colour, and what it heard.
type Shared = (Rc<RefCell<[f64; 4]>>, Rc<RefCell<Vec<Heard>>>);

fn clear(color: [f64; 4]) -> (GpuView, Shared) {
    let color = Rc::new(RefCell::new(color));
    let heard = Rc::new(RefCell::new(Vec::new()));
    let view = native_view::view(Clear {
        color: color.clone(),
        heard: heard.clone(),
        kept: None,
    });
    (view, (color, heard))
}

fn paints(heard: &[Heard]) -> usize {
    heard
        .iter()
        .filter(|h| matches!(h, Heard::Paint { .. }))
        .count()
}

#[test]
fn a_native_painter_s_commands_show_in_the_frame() {
    let (view, (color, heard)) = clear([0., 1., 0., 1.]);
    let Some(mut window) = Window::new(&view) else {
        return;
    };
    window.draw();
    assert_eq!(
        heard.borrow().first(),
        Some(&Heard::Paint {
            backend: expected(),
            size: (64, 64)
        })
    );
    assert_eq!(window.middle(), [0, 255, 0, 255], "its clear shows");
    // Again, a new colour: its next frame.
    *color.borrow_mut() = [0., 0., 1., 1.];
    view.invalidate();
    window.draw();
    assert_eq!(paints(&heard.borrow()), 2);
    assert_eq!(window.middle(), [0, 0, 255, 255], "its second clear shows");
    assert!(!heard.borrow().contains(&Heard::Retire));
}

#[test]
fn a_native_view_let_go_of_retires_then_frees() {
    let (view, (_, heard)) = clear([1., 0., 0., 1.]);
    let Some(mut window) = Window::new(&view) else {
        return;
    };
    window.draw();
    drop(view);
    // Its box still shows it: nothing retires.
    window.draw();
    assert_eq!(
        *heard.borrow(),
        [Heard::Paint {
            backend: expected(),
            size: (64, 64)
        }]
    );
    window.shown.unmount();
    window.draw();
    assert_eq!(heard.borrow()[1..], [Heard::Retire, Heard::Free]);
    drop(window);
    assert_eq!(heard.borrow().len(), 3, "once each");
}

#[test]
fn a_native_view_retires_as_the_renderer_that_drew_it_goes() {
    let (view, (_, heard)) = clear([1., 0., 0., 1.]);
    let Some(mut window) = Window::new(&view) else {
        return;
    };
    window.draw();
    // Its window closes (or the app ends) while the app still holds it.
    drop(window);
    assert_eq!(heard.borrow()[1..], [Heard::Retire]);
    // Shown again, it paints afresh.
    let mut again = Window::new(&view).unwrap();
    again.draw();
    assert_eq!(again.middle(), [255, 0, 0, 255]);
    drop(again);
    drop(view);
    assert_eq!(heard.borrow()[3..], [Heard::Retire, Heard::Free]);
}

#[test]
fn a_native_view_never_painted_never_retires() {
    let (view, (_, heard)) = clear([1., 0., 0., 1.]);
    drop(view);
    assert_eq!(*heard.borrow(), [Heard::Free]);
}

#[test]
fn a_native_view_drawn_on_another_device_retires_from_the_first() {
    let (view, (_, heard)) = clear([0., 1., 0., 1.]);
    let (Some(mut a), Some(mut b)) = (Window::new(&view), Window::new(&view)) else {
        return;
    };
    if a.gpu.context().shares_device(&b.gpu.context()) {
        return;
    }
    a.draw();
    b.draw();
    assert_eq!(
        heard.borrow()[1],
        Heard::Retire,
        "from a's device, before b's paint"
    );
    assert!(matches!(heard.borrow()[2], Heard::Paint { .. }));
    assert_eq!(b.middle(), [0, 255, 0, 255]);
    drop(a);
    assert_eq!(
        heard.borrow().len(),
        3,
        "b drew it last: a's going retires nothing"
    );
    drop(b);
    assert_eq!(heard.borrow()[3], Heard::Retire);
}

/// Clearing a texture with the platform's own API, and what it keeps.
#[cfg(target_os = "macos")]
mod platform {
    use objc2::runtime::ProtocolObject;
    use objc2_metal::{
        MTLClearColor, MTLCommandBuffer, MTLCommandEncoder, MTLCommandQueue, MTLLoadAction,
        MTLRenderPassDescriptor, MTLStoreAction, MTLTexture,
    };
    use zgx_gpu::native_view::NativeFrame;

    /// Metal makes nothing kept: command buffers are the queue's.
    pub struct Kept;
    impl Kept {
        pub fn new(_: &NativeFrame) -> Self {
            Self
        }
        pub fn clear(&mut self, frame: &NativeFrame, [red, green, blue, alpha]: [f64; 4]) {
            // SAFETY: lent for the call.
            let queue = unsafe { &*frame.queue.cast::<ProtocolObject<dyn MTLCommandQueue>>() };
            let texture = unsafe { &*frame.texture.cast::<ProtocolObject<dyn MTLTexture>>() };
            let buffer = queue.commandBuffer().unwrap();
            let pass = MTLRenderPassDescriptor::new();
            // SAFETY: index 0 of a pass's colour attachments.
            let color = unsafe { pass.colorAttachments().objectAtIndexedSubscript(0) };
            color.setTexture(Some(texture));
            color.setLoadAction(MTLLoadAction::Clear);
            color.setClearColor(MTLClearColor {
                red,
                green,
                blue,
                alpha,
            });
            color.setStoreAction(MTLStoreAction::Store);
            buffer
                .renderCommandEncoderWithDescriptor(&pass)
                .unwrap()
                .endEncoding();
            buffer.commit();
        }
        pub fn retire(self, _: &NativeFrame) {}
    }
}

#[cfg(not(any(windows, target_vendor = "apple")))]
mod platform {
    use ash::vk::{self, Handle};
    use zgx_gpu::native_view::NativeFrame;

    /// A command pool and its one buffer, a render pass clearing to a
    /// colour, and the last frame's view and framebuffer, waited on before
    /// reuse.
    pub struct Kept {
        device: ash::Device,
        pool: vk::CommandPool,
        buffer: vk::CommandBuffer,
        fence: vk::Fence,
        pass: vk::RenderPass,
        target: Option<(vk::ImageView, vk::Framebuffer)>,
    }
    impl Kept {
        pub fn new(frame: &NativeFrame) -> Self {
            // SAFETY: the handles are the renderer's, lent for the call;
            // what is made here is destroyed in `retire`, the device alive.
            unsafe {
                let device = device(frame);
                let pool = device
                    .create_command_pool(
                        &vk::CommandPoolCreateInfo::default()
                            .queue_family_index(frame.queue_family)
                            .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER),
                        None,
                    )
                    .unwrap();
                let buffer = device
                    .allocate_command_buffers(
                        &vk::CommandBufferAllocateInfo::default()
                            .command_pool(pool)
                            .command_buffer_count(1),
                    )
                    .unwrap()[0];
                let fence = device
                    .create_fence(
                        &vk::FenceCreateInfo::default().flags(vk::FenceCreateFlags::SIGNALED),
                        None,
                    )
                    .unwrap();
                // In and out in the render-target layout, as the contract has it.
                let attachment = vk::AttachmentDescription::default()
                    .format(vk::Format::from_raw(frame.format as i32))
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .load_op(vk::AttachmentLoadOp::CLEAR)
                    .store_op(vk::AttachmentStoreOp::STORE)
                    .initial_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                    .final_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL);
                let reference = vk::AttachmentReference::default()
                    .attachment(0)
                    .layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL);
                let subpass = vk::SubpassDescription::default()
                    .pipeline_bind_point(vk::PipelineBindPoint::GRAPHICS)
                    .color_attachments(std::slice::from_ref(&reference));
                let pass = device
                    .create_render_pass(
                        &vk::RenderPassCreateInfo::default()
                            .attachments(std::slice::from_ref(&attachment))
                            .subpasses(std::slice::from_ref(&subpass)),
                        None,
                    )
                    .unwrap();
                Self {
                    device,
                    pool,
                    buffer,
                    fence,
                    pass,
                    target: None,
                }
            }
        }
        /// Wait for the last frame, and destroy its view and framebuffer.
        fn wait(&mut self) {
            let d = &self.device;
            // SAFETY: as in `new`.
            unsafe {
                d.wait_for_fences(&[self.fence], true, u64::MAX).unwrap();
                if let Some((view, framebuffer)) = self.target.take() {
                    d.destroy_framebuffer(framebuffer, None);
                    d.destroy_image_view(view, None);
                }
            }
        }
        pub fn clear(&mut self, frame: &NativeFrame, [r, g, b, a]: [f64; 4]) {
            self.wait();
            let (d, cb) = (&self.device, self.buffer);
            // SAFETY: as in `new`; the buffer's last use was waited on.
            unsafe {
                let view = d
                    .create_image_view(
                        &vk::ImageViewCreateInfo::default()
                            .image(vk::Image::from_raw(frame.texture as u64))
                            .view_type(vk::ImageViewType::TYPE_2D)
                            .format(vk::Format::from_raw(frame.format as i32))
                            .subresource_range(
                                vk::ImageSubresourceRange::default()
                                    .aspect_mask(vk::ImageAspectFlags::COLOR)
                                    .level_count(1)
                                    .layer_count(1),
                            ),
                        None,
                    )
                    .unwrap();
                let framebuffer = d
                    .create_framebuffer(
                        &vk::FramebufferCreateInfo::default()
                            .render_pass(self.pass)
                            .attachments(&[view])
                            .width(frame.width)
                            .height(frame.height)
                            .layers(1),
                        None,
                    )
                    .unwrap();
                self.target = Some((view, framebuffer));
                d.reset_fences(&[self.fence]).unwrap();
                d.reset_command_buffer(cb, vk::CommandBufferResetFlags::empty())
                    .unwrap();
                d.begin_command_buffer(cb, &vk::CommandBufferBeginInfo::default())
                    .unwrap();
                let clear = vk::ClearValue {
                    color: vk::ClearColorValue {
                        float32: [r as f32, g as f32, b as f32, a as f32],
                    },
                };
                d.cmd_begin_render_pass(
                    cb,
                    &vk::RenderPassBeginInfo::default()
                        .render_pass(self.pass)
                        .framebuffer(framebuffer)
                        .render_area(vk::Rect2D {
                            offset: vk::Offset2D::default(),
                            extent: vk::Extent2D {
                                width: frame.width,
                                height: frame.height,
                            },
                        })
                        .clear_values(std::slice::from_ref(&clear)),
                    vk::SubpassContents::INLINE,
                );
                d.cmd_end_render_pass(cb);
                d.end_command_buffer(cb).unwrap();
                let queue = vk::Queue::from_raw(frame.queue as u64);
                d.queue_submit(
                    queue,
                    &[vk::SubmitInfo::default().command_buffers(&[cb])],
                    self.fence,
                )
                .unwrap();
            }
        }
        pub fn retire(mut self, _: &NativeFrame) {
            self.wait();
            // SAFETY: as in `new`, nothing of these in flight.
            unsafe {
                self.device.destroy_render_pass(self.pass, None);
                self.device.destroy_fence(self.fence, None);
                self.device.destroy_command_pool(self.pool, None);
            }
        }
    }

    /// The renderer's device, its functions loaded through its instance.
    ///
    /// # Safety
    /// `frame`'s handles live.
    unsafe fn device(frame: &NativeFrame) -> ash::Device {
        let entry = ash::StaticFn {
            // SAFETY: the frame's `vkGetInstanceProcAddr`.
            get_instance_proc_addr: unsafe {
                std::mem::transmute::<*const std::ffi::c_void, vk::PFN_vkGetInstanceProcAddr>(
                    frame.get_instance_proc_addr,
                )
            },
        };
        unsafe {
            let instance =
                ash::Instance::load(&entry, vk::Instance::from_raw(frame.instance as u64));
            ash::Device::load(
                instance.fp_v1_0(),
                vk::Device::from_raw(frame.device as u64),
            )
        }
    }
}

#[cfg(windows)]
mod platform {
    use windows::Win32::Graphics::{Direct3D12::*, Dxgi::Common::DXGI_FORMAT};
    use windows::core::Interface;
    use zgx_gpu::native_view::NativeFrame;

    /// An allocator, a list and a descriptor heap for the target's view,
    /// and a fence to wait on before reuse.
    pub struct Kept {
        heap: ID3D12DescriptorHeap,
        allocator: ID3D12CommandAllocator,
        list: ID3D12GraphicsCommandList,
        fence: ID3D12Fence,
        value: u64,
    }
    fn borrowed<T: Interface>(raw: &*mut std::ffi::c_void) -> T {
        // SAFETY: a live interface lent for the call; cloned, it is counted.
        unsafe { T::from_raw_borrowed(raw) }.unwrap().clone()
    }
    impl Kept {
        pub fn new(frame: &NativeFrame) -> Self {
            let device: ID3D12Device = borrowed(&frame.device);
            // SAFETY: plain creation on a live device.
            unsafe {
                let heap = device
                    .CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                        Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV,
                        NumDescriptors: 1,
                        ..Default::default()
                    })
                    .unwrap();
                let allocator: ID3D12CommandAllocator = device
                    .CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)
                    .unwrap();
                let list: ID3D12GraphicsCommandList = device
                    .CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None)
                    .unwrap();
                list.Close().unwrap();
                let fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
                Self {
                    heap,
                    allocator,
                    list,
                    fence,
                    value: 0,
                }
            }
        }
        fn wait(&self) {
            // SAFETY: a null event blocks until the fence reaches the value.
            unsafe {
                if self.fence.GetCompletedValue() < self.value {
                    self.fence
                        .SetEventOnCompletion(
                            self.value,
                            windows::Win32::Foundation::HANDLE::default(),
                        )
                        .unwrap();
                }
            }
        }
        pub fn clear(&mut self, frame: &NativeFrame, color: [f64; 4]) {
            let device: ID3D12Device = borrowed(&frame.device);
            let queue: ID3D12CommandQueue = borrowed(&frame.queue);
            let target: ID3D12Resource = borrowed(&frame.texture);
            self.wait();
            // SAFETY: the target is in RENDER_TARGET, as the contract has it.
            unsafe {
                let view = self.heap.GetCPUDescriptorHandleForHeapStart();
                device.CreateRenderTargetView(
                    &target,
                    Some(&D3D12_RENDER_TARGET_VIEW_DESC {
                        Format: DXGI_FORMAT(frame.format as i32),
                        ViewDimension: D3D12_RTV_DIMENSION_TEXTURE2D,
                        ..Default::default()
                    }),
                    view,
                );
                self.allocator.Reset().unwrap();
                self.list.Reset(&self.allocator, None).unwrap();
                self.list
                    .ClearRenderTargetView(view, &color.map(|c| c as f32), None);
                self.list.Close().unwrap();
                queue.ExecuteCommandLists(&[Some(self.list.cast().unwrap())]);
                self.value += 1;
                queue.Signal(&self.fence, self.value).unwrap();
            }
        }
        pub fn retire(self, _: &NativeFrame) {
            self.wait();
        }
    }
}
