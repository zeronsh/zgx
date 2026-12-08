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
        ClassType, msg_send,
        runtime::{AnyClass, AnyObject, ClassBuilder, NSObject, Sel},
        sel,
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
            //    subclassing is deferred cleanly while observed, and dropping
            //    the adapter leaves KVO intact so observer removal succeeds.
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
            // Even while subclassing is deferred, the view is reserved so a
            // second adapter fails immediately at construction.
            let duplicate = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let _second = accesskit_winit::Adapter::with_event_loop_proxy(
                    event_loop,
                    &observed_window,
                    self.proxy.clone(),
                );
            }));
            assert!(
                duplicate.is_err(),
                "constructing a second adapter while deferred must panic immediately"
            );
            drop(adapter);
            assert_eq!(runtime_class_name(observed_view), kvo_original);
            // SAFETY: removes the KVO observation added above.
            unsafe {
                observed_view.removeObserver_forKeyPath(&observer, &key_path);
            }
            assert_eq!(runtime_class_name(observed_view), original_class);

            // 3. Pre-existing KVO on a view: AccessKit installs base-class
            //    accessibility hooks without mutating the KVO `isa`, so
            //    accessibility queries reach `ActivationHandler` immediately
            //    both after observer removal on a completely idle window (no
            //    redraw, focus event, or tree update) and while KVO is active.
            struct FlagActivation(std::sync::Arc<std::sync::atomic::AtomicBool>);
            impl accesskit::ActivationHandler for FlagActivation {
                fn request_initial_tree(&mut self) -> Option<accesskit::TreeUpdate> {
                    self.0.store(true, std::sync::atomic::Ordering::SeqCst);
                    None
                }
            }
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
            let activated_after_kvo =
                std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let adapter = accesskit_winit::Adapter::with_mixed_handlers(
                event_loop,
                &observed_window,
                FlagActivation(std::sync::Arc::clone(&activated_after_kvo)),
                self.proxy.clone(),
            );
            assert_eq!(runtime_class_name(observed_view), kvo_original);
            // Remove the temporary observer and query accessibility immediately
            // on the idle window without injecting any focus or tree update.
            // SAFETY: removes the KVO observation added above.
            unsafe {
                observed_view.removeObserver_forKeyPath(&observer, &key_path);
            }
            assert_eq!(runtime_class_name(observed_view), original_class);
            // SAFETY: standard NSAccessibility selectors on a live NSView.
            let _children: *mut AnyObject =
                unsafe { msg_send![observed_view, accessibilityChildren] };
            let _focused: *mut AnyObject =
                unsafe { msg_send![observed_view, accessibilityFocusedUIElement] };
            let _hit: *mut AnyObject =
                unsafe { msg_send![observed_view, accessibilityHitTest: NSPoint::new(1.0, 1.0)] };
            assert!(
                activated_after_kvo.load(std::sync::atomic::Ordering::SeqCst),
                "idle window must answer accessibility queries immediately after KVO removal"
            );
            drop(adapter);
            assert_eq!(runtime_class_name(observed_view), original_class);
            // Detached base-class hooks must forward cleanly to NSView.
            // SAFETY: standard NSAccessibility selector on a live NSView.
            let _detached_base_children: *mut AnyObject =
                unsafe { msg_send![observed_view, accessibilityChildren] };

            // Also verify queries work while KVO is still actively observing
            // without changing the observed view's runtime class.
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
            let activated_during_kvo =
                std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let mut active_kvo_adapter = accesskit_winit::Adapter::with_mixed_handlers(
                event_loop,
                &observed_window,
                FlagActivation(std::sync::Arc::clone(&activated_during_kvo)),
                self.proxy.clone(),
            );
            active_kvo_adapter.process_event(&observed_window, &WindowEvent::Focused(true));
            assert_eq!(runtime_class_name(observed_view), kvo_original);
            // SAFETY: standard NSAccessibility selector on a live NSView.
            let _kvo_children: *mut AnyObject =
                unsafe { msg_send![observed_view, accessibilityChildren] };
            assert!(
                activated_during_kvo.load(std::sync::atomic::Ordering::SeqCst),
                "KVO-observed view must answer accessibility queries via base-class hooks"
            );
            drop(active_kvo_adapter);
            assert_eq!(runtime_class_name(observed_view), kvo_original);
            // SAFETY: removes the KVO observation added above.
            unsafe {
                observed_view.removeObserver_forKeyPath(&observer, &key_path);
            }
            assert_eq!(runtime_class_name(observed_view), original_class);

            // 4. Synchronous adapter teardown inside an ActivationHandler:
            //    retaining the associated object keeps callback state valid
            //    until the Objective-C method returns.
            thread_local! {
                static REENTRANT_ADAPTER: std::cell::RefCell<Option<accesskit_winit::Adapter>> =
                    const { std::cell::RefCell::new(None) };
            }
            struct DropOnActivate(std::sync::Arc<std::sync::atomic::AtomicBool>);
            impl accesskit::ActivationHandler for DropOnActivate {
                fn request_initial_tree(&mut self) -> Option<accesskit::TreeUpdate> {
                    self.0.store(true, std::sync::atomic::Ordering::SeqCst);
                    let dropped = REENTRANT_ADAPTER.with(|slot| slot.borrow_mut().take());
                    assert!(dropped.is_some(), "adapter should be live on activation");
                    None
                }
            }
            let reentrant_window = event_loop
                .create_window(Window::default_attributes().with_visible(false))
                .expect("third hidden window");
            let reentrant_view = ns_view(&reentrant_window);
            let dropped_during_callback =
                std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let reentrant_adapter = accesskit_winit::Adapter::with_mixed_handlers(
                event_loop,
                &reentrant_window,
                DropOnActivate(std::sync::Arc::clone(&dropped_during_callback)),
                self.proxy.clone(),
            );
            REENTRANT_ADAPTER.with(|slot| *slot.borrow_mut() = Some(reentrant_adapter));
            // SAFETY: standard NSAccessibility selector on a live NSView.
            let _children: *mut AnyObject =
                unsafe { msg_send![reentrant_view, accessibilityChildren] };
            assert!(
                dropped_during_callback.load(std::sync::atomic::Ordering::SeqCst),
                "activation handler should have run and dropped the adapter"
            );
            assert_eq!(runtime_class_name(reentrant_view), original_class);

            // 5. Unobserved non-KVO view whose `-class` overrides its reported
            //    class: AccessKit must NOT misclassify it as KVO-observed and
            //    must attach to its actual runtime class immediately.
            let masking_window = event_loop
                .create_window(Window::default_attributes().with_visible(false))
                .expect("fourth hidden window");
            let masking_view = ns_view(&masking_window);
            let masking_obj: &AnyObject = masking_view;
            let original_any_class = masking_obj.class();
            unsafe extern "C-unwind" fn masked_class(
                _this: &AnyObject,
                _cmd: Sel,
            ) -> *const AnyClass {
                NSView::class() as *const AnyClass
            }
            let masking_class = AnyClass::get(c"ZgxClassMaskingWinitView").unwrap_or_else(|| {
                let mut builder =
                    ClassBuilder::new(c"ZgxClassMaskingWinitView", original_any_class)
                        .expect("register class-masking test subclass");
                // SAFETY: `-(Class)class` takes `(self, _cmd)` and returns `Class`.
                unsafe {
                    builder.add_method(
                        sel!(class),
                        masked_class as unsafe extern "C-unwind" fn(_, _) -> _,
                    );
                }
                builder.register()
            });
            // SAFETY: `ZgxClassMaskingWinitView` is a zero-ivar subclass of `WinitView`.
            unsafe {
                AnyObject::set_class(masking_obj, masking_class);
            }
            assert_eq!(runtime_class_name(masking_view), "ZgxClassMaskingWinitView");
            // SAFETY: standard `-class` selector on a live NSView.
            let reported: *const AnyClass = unsafe { msg_send![masking_view, class] };
            assert_eq!(reported, NSView::class() as *const AnyClass);
            let masking_activated = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let masking_adapter = accesskit_winit::Adapter::with_mixed_handlers(
                event_loop,
                &masking_window,
                FlagActivation(std::sync::Arc::clone(&masking_activated)),
                self.proxy.clone(),
            );
            assert_eq!(
                runtime_class_name(masking_view),
                "AccessKitSubclassOfZgxClassMaskingWinitView"
            );
            // SAFETY: standard NSAccessibility selector on a live NSView.
            let _children: *mut AnyObject =
                unsafe { msg_send![masking_view, accessibilityChildren] };
            assert!(
                masking_activated.load(std::sync::atomic::Ordering::SeqCst),
                "unobserved class-masking view must attach and activate immediately"
            );
            drop(masking_adapter);
            assert_eq!(runtime_class_name(masking_view), "ZgxClassMaskingWinitView");
            // SAFETY: restore `WinitView` before dropping `masking_window`.
            unsafe {
                AnyObject::set_class(masking_obj, original_any_class);
            }

            // 6. Subclass chain `A` (already in `BASE_HOOKS`, here `WinitView`)
            //    -> `B` (overrides only `accessibilityChildren`) -> `C`
            //    (KVO-observed): must NOT install a second base-class hook on
            //    `C` (which would recurse infinitely through `B` -> `A` -> `C`
            //    when detached `accessibilityFocusedUIElement` forwards).
            let partial_window = event_loop
                .create_window(Window::default_attributes().with_visible(false))
                .expect("fifth hidden window");
            let partial_view = ns_view(&partial_window);
            let partial_obj: &AnyObject = partial_view;
            unsafe extern "C-unwind" fn custom_children(
                _this: &AnyObject,
                _cmd: Sel,
            ) -> *mut AnyObject {
                std::ptr::null_mut()
            }
            let partial_mid_class =
                AnyClass::get(c"ZgxPartialA11yOverrideView").unwrap_or_else(|| {
                    let mut builder =
                        ClassBuilder::new(c"ZgxPartialA11yOverrideView", original_any_class)
                            .expect("register partial accessibility override subclass");
                    // SAFETY: `-(NSArray *)accessibilityChildren` takes `(self, _cmd)`.
                    unsafe {
                        builder.add_method(
                            sel!(accessibilityChildren),
                            custom_children as unsafe extern "C-unwind" fn(_, _) -> _,
                        );
                    }
                    builder.register()
                });
            let partial_leaf_class =
                AnyClass::get(c"ZgxPartialA11yLeafView").unwrap_or_else(|| {
                    ClassBuilder::new(c"ZgxPartialA11yLeafView", partial_mid_class)
                        .expect("register partial accessibility leaf subclass")
                        .register()
                });
            // SAFETY: `ZgxPartialA11yLeafView` is a zero-ivar subclass of `WinitView`.
            unsafe {
                AnyObject::set_class(partial_obj, partial_leaf_class);
                partial_view.addObserver_forKeyPath_options_context(
                    &observer,
                    &key_path,
                    NSKeyValueObservingOptions::empty(),
                    std::ptr::null_mut(),
                );
            }
            assert_eq!(
                runtime_class_name(partial_view),
                "NSKVONotifying_ZgxPartialA11yLeafView"
            );
            let partial_activated = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let mut partial_adapter = accesskit_winit::Adapter::with_mixed_handlers(
                event_loop,
                &partial_window,
                FlagActivation(std::sync::Arc::clone(&partial_activated)),
                self.proxy.clone(),
            );
            assert_eq!(
                runtime_class_name(partial_view),
                "NSKVONotifying_ZgxPartialA11yLeafView"
            );
            // Once KVO leaves, the deferred adapter attaches its dynamic
            // subclass cleanly and activates on accessibility queries.
            // SAFETY: removes the KVO observation added above.
            unsafe {
                partial_view.removeObserver_forKeyPath(&observer, &key_path);
            }
            assert_eq!(runtime_class_name(partial_view), "ZgxPartialA11yLeafView");
            partial_adapter.process_event(&partial_window, &WindowEvent::Focused(true));
            assert_eq!(
                runtime_class_name(partial_view),
                "AccessKitSubclassOfZgxPartialA11yLeafView"
            );
            // SAFETY: standard NSAccessibility selector on a live NSView.
            let _partial_children: *mut AnyObject =
                unsafe { msg_send![partial_view, accessibilityChildren] };
            assert!(
                partial_activated.load(std::sync::atomic::Ordering::SeqCst),
                "deferred adapter below partial override must activate once attached"
            );
            drop(partial_adapter);
            assert_eq!(runtime_class_name(partial_view), "ZgxPartialA11yLeafView");
            // Detached queries on unoverridden selectors (`accessibilityFocusedUIElement`,
            // `accessibilityHitTest:`) must forward cleanly through `B` -> `A` -> `NSView`
            // without infinite recursion.
            // SAFETY: standard NSAccessibility selectors on a live NSView.
            unsafe {
                let _focused: *mut AnyObject =
                    msg_send![partial_view, accessibilityFocusedUIElement];
                let _hit: *mut AnyObject =
                    msg_send![partial_view, accessibilityHitTest: NSPoint::new(2.0, 2.0)];
                let _children: *mut AnyObject = msg_send![partial_view, accessibilityChildren];
                AnyObject::set_class(partial_obj, original_any_class);
            }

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
