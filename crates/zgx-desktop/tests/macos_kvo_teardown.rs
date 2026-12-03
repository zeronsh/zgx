//! macOS, on the main thread (`fn main`): dropping `accesskit_winit::Adapter`
//! while AppKit holds a KVO observer on `WinitView` (e.g.
//! `_NSTouchBarFinderObservation` on `nextResponder`) must keep KVO's
//! `NSKVONotifying_...` subclass intact, forward any detached accessibility
//! queries to `WinitView`, and allow `removeObserver:forKeyPath:` to complete
//! without throwing an `NSRangeException`.
#[cfg(not(all(target_os = "macos", zgx_accesskit_patched)))]
fn main() {}

#[cfg(all(target_os = "macos", zgx_accesskit_patched))]
fn main() {
    if std::env::args().any(|arg| arg == "--list") {
        return;
    }

    use objc2::{
        msg_send,
        runtime::{AnyClass, AnyObject, NSObject},
    };
    use objc2_app_kit::NSView;
    use objc2_foundation::{
        NSKeyValueObservingOptions, NSObjectNSKeyValueObserverRegistration, NSPoint, NSString,
    };
    use winit::{
        application::ApplicationHandler,
        event::WindowEvent,
        event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy},
        raw_window_handle::{HasWindowHandle, RawWindowHandle},
        window::{Window, WindowId},
    };

    fn runtime_class_name(view: &NSView) -> String {
        let object: &AnyObject = view;
        object.class().name().to_string_lossy().into_owned()
    }

    fn ns_view(window: &Window) -> &NSView {
        let handle = window.window_handle().expect("window handle");
        let RawWindowHandle::AppKit(appkit) = handle.as_raw() else {
            panic!("expected AppKit window handle");
        };
        // SAFETY: `window` stays alive for the duration of the borrow on the main thread.
        unsafe { appkit.ns_view.cast::<NSView>().as_ref() }
    }

    struct KvoCheck {
        proxy: EventLoopProxy<accesskit_winit::Event>,
        ran: bool,
    }

    impl ApplicationHandler<accesskit_winit::Event> for KvoCheck {
        fn resumed(&mut self, event_loop: &ActiveEventLoop) {
            if self.ran {
                return;
            }
            self.ran = true;

            // 1. Live KVO observer added after AccessKit subclasses the view
            //    (stand-in for AppKit's `_NSTouchBarFinderObservation`).
            let window = event_loop
                .create_window(Window::default_attributes().with_visible(false))
                .expect("hidden window");
            let view = ns_view(&window);
            let original_class = runtime_class_name(view);
            // SAFETY: `-superclass` on a live NSView on the main thread.
            let original_super: *const AnyClass = unsafe { msg_send![view, superclass] };
            assert!(!original_super.is_null());
            let subclass_name = format!("AccessKitSubclassOf{original_class}");
            let kvo_subclass_name = format!("NSKVONotifying_{subclass_name}");

            let adapter = accesskit_winit::Adapter::with_event_loop_proxy(
                event_loop,
                &window,
                self.proxy.clone(),
            );
            assert_eq!(runtime_class_name(view), subclass_name);

            let observer = NSObject::new();
            let key_path = NSString::from_str("nextResponder");
            // SAFETY: main-thread KVO registration on a live NSView, removed below.
            unsafe {
                view.addObserver_forKeyPath_options_context(
                    &observer,
                    &key_path,
                    NSKeyValueObservingOptions::empty(),
                    std::ptr::null_mut(),
                );
            }
            assert_eq!(runtime_class_name(view), kvo_subclass_name);

            // Dropping the adapter while observed must leave KVO's subclass intact.
            drop(adapter);
            assert_eq!(runtime_class_name(view), kvo_subclass_name);

            // Detached accessibility methods and `superclass` must forward cleanly.
            // SAFETY: standard NSView / NSAccessibility selectors on a live NSView.
            unsafe {
                let _children: *mut AnyObject = msg_send![view, accessibilityChildren];
                let _focus: *mut AnyObject = msg_send![view, accessibilityFocusedUIElement];
                let _hit: *mut AnyObject =
                    msg_send![view, accessibilityHitTest: NSPoint::new(10., 10.)];
                let detached_super: *const AnyClass = msg_send![view, superclass];
                assert_eq!(detached_super, original_super);
                // Without the KVO-safe drop patch, this throws NSRangeException.
                view.removeObserver_forKeyPath(&observer, &key_path);
            }
            assert_eq!(runtime_class_name(view), subclass_name);

            // Re-attaching an adapter reuses the left-behind subclass, and
            // dropping it while unobserved restores the original view class.
            let adapter = accesskit_winit::Adapter::with_event_loop_proxy(
                event_loop,
                &window,
                self.proxy.clone(),
            );
            assert_eq!(runtime_class_name(view), subclass_name);
            drop(adapter);
            assert_eq!(runtime_class_name(view), original_class);
            drop(window);

            // 2. View already KVO-observed before the adapter attaches:
            //    subclassing is skipped cleanly and observer removal still succeeds.
            let observed_window = event_loop
                .create_window(Window::default_attributes().with_visible(false))
                .expect("second hidden window");
            let observed_view = ns_view(&observed_window);
            let kvo_original = format!("NSKVONotifying_{original_class}");
            // SAFETY: main-thread KVO registration on a live NSView, removed below.
            unsafe {
                observed_view.addObserver_forKeyPath_options_context(
                    &observer,
                    &key_path,
                    NSKeyValueObservingOptions::empty(),
                    std::ptr::null_mut(),
                );
            }
            assert_eq!(runtime_class_name(observed_view), kvo_original);
            let adapter = accesskit_winit::Adapter::with_event_loop_proxy(
                event_loop,
                &observed_window,
                self.proxy.clone(),
            );
            assert_eq!(runtime_class_name(observed_view), kvo_original);
            drop(adapter);
            assert_eq!(runtime_class_name(observed_view), kvo_original);
            // SAFETY: removes the KVO observation added above.
            unsafe {
                observed_view.removeObserver_forKeyPath(&observer, &key_path);
            }
            assert_eq!(runtime_class_name(observed_view), original_class);

            println!("macos_kvo_teardown: KVO observer survives AccessKit teardown");
            event_loop.exit();
        }

        fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
    }

    let event_loop = EventLoop::<accesskit_winit::Event>::with_user_event()
        .build()
        .expect("event loop");
    let proxy = event_loop.create_proxy();
    let mut app = KvoCheck { proxy, ran: false };
    event_loop.run_app(&mut app).expect("run app");
    assert!(app.ran, "resumed never ran");
}
