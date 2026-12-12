// Copyright 2022 The AccessKit Authors. All rights reserved.
// Licensed under the Apache License, Version 2.0 (found in
// the LICENSE-APACHE file) or the MIT license (found in
// the LICENSE-MIT file), at your option.

use accesskit::{ActionHandler, ActivationHandler, TreeUpdate};
use objc2::{
    ClassType, DeclaredClass,
    declare::ClassBuilder,
    declare_class,
    ffi::{
        OBJC_ASSOCIATION_RETAIN_NONATOMIC, objc_getAssociatedObject, objc_setAssociatedObject,
        object_setClass,
    },
    msg_send, msg_send_id,
    mutability::InteriorMutable,
    rc::Id,
    runtime::{AnyClass, AnyObject, Sel},
    sel,
};
use objc2_app_kit::{NSView, NSWindow};
use objc2_foundation::{NSArray, NSObject, NSPoint};
use std::{
    cell::{Cell, RefCell},
    ffi::c_void,
    sync::Mutex,
};

use crate::{Adapter, event::QueuedEvents};

struct BaseHook {
    class: &'static AnyClass,
    super_class: &'static AnyClass,
    complete: bool,
}

static SUBCLASSES: Mutex<Vec<(&'static AnyClass, &'static AnyClass)>> = Mutex::new(Vec::new());
static BASE_HOOKS: Mutex<Vec<BaseHook>> = Mutex::new(Vec::new());

static ASSOCIATED_OBJECT_KEY: u8 = 0;

fn associated_object_key() -> *const c_void {
    (&ASSOCIATED_OBJECT_KEY as *const u8).cast()
}

struct AssociatedObjectState {
    adapter: Adapter,
    activation_handler: Box<dyn ActivationHandler>,
}

struct AssociatedObjectIvars {
    state: RefCell<AssociatedObjectState>,
    prev_class: Cell<&'static AnyClass>,
}

declare_class!(
    struct AssociatedObject;

    unsafe impl ClassType for AssociatedObject {
        type Super = NSObject;
        type Mutability = InteriorMutable;
        const NAME: &'static str = "AccessKitSubclassAssociatedObject";
    }

    impl DeclaredClass for AssociatedObject {
        type Ivars = AssociatedObjectIvars;
    }
);

impl AssociatedObject {
    fn new(
        adapter: Adapter,
        activation_handler: impl 'static + ActivationHandler,
        prev_class: &'static AnyClass,
    ) -> Id<Self> {
        let state = RefCell::new(AssociatedObjectState {
            adapter,
            activation_handler: Box::new(activation_handler),
        });
        let this = Self::alloc().set_ivars(AssociatedObjectIvars {
            state,
            prev_class: Cell::new(prev_class),
        });

        unsafe { msg_send_id![super(this), init] }
    }
}

// zgx patch: take an owned retain across Objective-C callbacks so a
// synchronous `ActivationHandler` that drops the owning `SubclassingAdapter`
// cannot free `AssociatedObject` while its `RefMut` is still in use.
fn associated_object(view: &NSView) -> Option<Id<AssociatedObject>> {
    unsafe {
        let ptr =
            objc_getAssociatedObject(view as *const NSView as *const _, associated_object_key())
                as *mut AssociatedObject;
        Id::retain(ptr)
    }
}

// zgx patch (AccessKit #823): unlike `[view class]`, this reads the view's
// runtime `isa` class, seeing the dynamic `NSKVONotifying_...` subclass that
// key-value observing hides by overriding `class`.
fn runtime_class(view: &NSView) -> &'static AnyClass {
    let object: &AnyObject = view;
    object.class()
}

// Foundation's KVO wraps observed views in a dynamic `NSKVONotifying_...`
// subclass that masks itself via `-class`. Only defer attachment for KVO
// wrappers so unobserved custom `NSView` subclasses that override `-class`
// still receive AccessKit's accessibility methods immediately.
fn is_kvo_observed(view: &NSView) -> bool {
    let reported_class: &AnyClass = unsafe { msg_send![view, class] };
    let actual_class = runtime_class(view);
    !std::ptr::eq(reported_class, actual_class)
        && actual_class.name().starts_with("NSKVONotifying_")
}

// Key-value observing may have subclassed our subclass in turn.
fn installed_subclass(view: &NSView) -> Option<(&'static AnyClass, &'static AnyClass)> {
    let subclasses = SUBCLASSES.lock().unwrap();
    let mut class: Option<&AnyClass> = Some(runtime_class(view));
    while let Some(current) = class {
        if let Some(entry) = subclasses
            .iter()
            .find(|entry| std::ptr::eq(entry.1, current))
        {
            return Some(*entry);
        }
        class = current.superclass();
    }
    None
}

fn prev_class(view: &NSView) -> &'static AnyClass {
    installed_subclass(view).unwrap().0
}

fn defines_accessibility_selector(class: &AnyClass) -> bool {
    let Some(superclass) = class.superclass() else {
        return true;
    };
    [
        sel!(accessibilityChildren),
        sel!(accessibilityFocusedUIElement),
        sel!(accessibilityHitTest:),
    ]
    .into_iter()
    .any(
        |sel| match (class.instance_method(sel), superclass.instance_method(sel)) {
            (Some(own), Some(inherited)) => !std::ptr::eq(own, inherited),
            (Some(_), None) => true,
            (None, _) => false,
        },
    )
}

fn base_super_class(view: &NSView) -> &'static AnyClass {
    let hooks = BASE_HOOKS.lock().unwrap();
    let mut class: Option<&AnyClass> = Some(runtime_class(view));
    while let Some(current) = class {
        if let Some(entry) = hooks
            .iter()
            .find(|entry| std::ptr::eq(entry.class, current))
        {
            return entry.super_class;
        }
        class = current.superclass();
    }
    unreachable!("base accessibility hook called on unregistered class")
}

unsafe extern "C" fn base_children(this: &NSView, _cmd: Sel) -> *mut NSArray<NSObject> {
    let Some(associated) = associated_object(this) else {
        return unsafe { msg_send![super(this, base_super_class(this)), accessibilityChildren] };
    };
    let mut state = associated.ivars().state.borrow_mut();
    let state_mut = &mut *state;
    state_mut
        .adapter
        .view_children(&mut *state_mut.activation_handler)
}

unsafe extern "C" fn base_focus(this: &NSView, _cmd: Sel) -> *mut NSObject {
    let Some(associated) = associated_object(this) else {
        return unsafe {
            msg_send![
                super(this, base_super_class(this)),
                accessibilityFocusedUIElement
            ]
        };
    };
    let mut state = associated.ivars().state.borrow_mut();
    let state_mut = &mut *state;
    state_mut.adapter.focus(&mut *state_mut.activation_handler)
}

unsafe extern "C" fn base_hit_test(this: &NSView, _cmd: Sel, point: NSPoint) -> *mut NSObject {
    let Some(associated) = associated_object(this) else {
        return unsafe {
            msg_send![super(this, base_super_class(this)), accessibilityHitTest: point]
        };
    };
    let mut state = associated.ivars().state.borrow_mut();
    let state_mut = &mut *state;
    state_mut
        .adapter
        .hit_test(point, &mut *state_mut.activation_handler)
}

fn is_ancestor_of(ancestor: &AnyClass, mut descendant: Option<&AnyClass>) -> bool {
    while let Some(current) = descendant {
        if std::ptr::eq(current, ancestor) {
            return true;
        }
        descendant = current.superclass();
    }
    false
}

// zgx patch (AccessKit #823): when a view is already wrapped in a dynamic
// `NSKVONotifying_...` subclass, mutating its `isa` pointer crashes KVO on
// observer removal. Instead, install forwarding accessibility selectors on the
// underlying stable `NSView` subclass (e.g. `WinitView`) if it does not already
// override them. Because `NSKVONotifying_<Base>` inherits from `<Base>`,
// accessibility queries reach the associated adapter immediately both while KVO
// is active and after observer removal without requiring a redraw, focus event,
// or tree update.
fn try_install_base_hooks(base_class: &'static AnyClass) -> bool {
    let mut hooks = BASE_HOOKS.lock().unwrap();
    let mut target = base_class;
    loop {
        if let Some(entry) = hooks.iter().find(|entry| std::ptr::eq(entry.class, target)) {
            return entry.complete;
        }
        if std::ptr::eq(target, NSView::class()) || defines_accessibility_selector(target) {
            return false;
        }
        let Some(superclass) = target.superclass() else {
            return false;
        };
        if let Some(entry) = hooks
            .iter()
            .find(|entry| std::ptr::eq(entry.class, superclass))
        {
            return entry.complete;
        }
        if std::ptr::eq(superclass, NSView::class()) || defines_accessibility_selector(superclass) {
            // Enforce strictly at most one hooked class per inheritance chain
            // in both directions (ancestor already hooked past a partial
            // override, or descendant already hooked): otherwise a detached
            // hook could forward through an unoverridden selector into an
            // ancestor hook and recurse infinitely via `base_super_class`.
            if hooks.iter().any(|entry| {
                is_ancestor_of(entry.class, Some(target))
                    || is_ancestor_of(target, Some(entry.class))
            }) {
                return false;
            }
            let class_ptr = target as *const AnyClass as *mut AnyClass;
            let added_children = unsafe {
                crate::patch::try_add_method(
                    class_ptr,
                    sel!(accessibilityChildren),
                    base_children as unsafe extern "C" fn(_, _) -> _,
                )
            };
            let added_focus = unsafe {
                crate::patch::try_add_method(
                    class_ptr,
                    sel!(accessibilityFocusedUIElement),
                    base_focus as unsafe extern "C" fn(_, _) -> _,
                )
            };
            let added_hit_test = unsafe {
                crate::patch::try_add_method(
                    class_ptr,
                    sel!(accessibilityHitTest:),
                    base_hit_test as unsafe extern "C" fn(_, _, _) -> _,
                )
            };
            let complete = added_children && added_focus && added_hit_test;
            if added_children || added_focus || added_hit_test {
                hooks.push(BaseHook {
                    class: target,
                    super_class: superclass,
                    complete,
                });
            }
            return complete;
        }
        target = superclass;
    }
}

// Some view classes, like the one in winit 0.27, assume that they are the
// lowest subclass, and call [self superclass] to get their superclass.
// Give them the answer they need.
unsafe extern "C" fn superclass(this: &NSView, _cmd: Sel) -> Option<&AnyClass> {
    let prev_class = match associated_object(this) {
        Some(associated) => associated.ivars().prev_class.get(),
        None => prev_class(this),
    };
    prev_class.superclass()
}

unsafe extern "C" fn children(this: &NSView, _cmd: Sel) -> *mut NSArray<NSObject> {
    let Some(associated) = associated_object(this) else {
        return unsafe { msg_send![super(this, prev_class(this)), accessibilityChildren] };
    };
    let mut state = associated.ivars().state.borrow_mut();
    let state_mut = &mut *state;
    state_mut
        .adapter
        .view_children(&mut *state_mut.activation_handler)
}

unsafe extern "C" fn focus(this: &NSView, _cmd: Sel) -> *mut NSObject {
    let Some(associated) = associated_object(this) else {
        return unsafe { msg_send![super(this, prev_class(this)), accessibilityFocusedUIElement] };
    };
    let mut state = associated.ivars().state.borrow_mut();
    let state_mut = &mut *state;
    state_mut.adapter.focus(&mut *state_mut.activation_handler)
}

unsafe extern "C" fn hit_test(this: &NSView, _cmd: Sel, point: NSPoint) -> *mut NSObject {
    let Some(associated) = associated_object(this) else {
        return unsafe { msg_send![super(this, prev_class(this)), accessibilityHitTest: point] };
    };
    let mut state = associated.ivars().state.borrow_mut();
    let state_mut = &mut *state;
    state_mut
        .adapter
        .hit_test(point, &mut *state_mut.activation_handler)
}

fn subclass_of(prev_class: &'static AnyClass) -> &'static AnyClass {
    let mut subclasses = SUBCLASSES.lock().unwrap();
    match subclasses
        .iter()
        .find(|entry| std::ptr::eq(entry.0, prev_class))
    {
        Some(entry) => entry.1,
        None => {
            let name = format!("AccessKitSubclassOf{}", prev_class.name());
            let mut builder = ClassBuilder::new(&name, prev_class).unwrap();
            unsafe {
                builder.add_method(
                    sel!(superclass),
                    superclass as unsafe extern "C" fn(_, _) -> _,
                );
                builder.add_method(
                    sel!(accessibilityChildren),
                    children as unsafe extern "C" fn(_, _) -> _,
                );
                builder.add_method(
                    sel!(accessibilityFocusedUIElement),
                    focus as unsafe extern "C" fn(_, _) -> _,
                );
                builder.add_method(
                    sel!(accessibilityHitTest:),
                    hit_test as unsafe extern "C" fn(_, _, _) -> _,
                );
            }
            let class = builder.register();
            subclasses.push((prev_class, class));
            class
        }
    }
}

/// Uses dynamic Objective-C subclassing to implement the `NSView`
/// accessibility methods when normal subclassing isn't an option.
pub struct SubclassingAdapter {
    view: Id<NSView>,
    associated: Id<AssociatedObject>,
    subclass_installed: bool,
}

impl SubclassingAdapter {
    /// Create an adapter that dynamically subclasses the specified view.
    /// This must be done before the view is shown or focused for
    /// the first time.
    ///
    /// The action handler will always be called on the main thread.
    ///
    /// # Safety
    ///
    /// `view` must be a valid, unreleased pointer to an `NSView`.
    pub unsafe fn new(
        view: *mut c_void,
        activation_handler: impl 'static + ActivationHandler,
        action_handler: impl 'static + ActionHandler,
    ) -> Self {
        let view = view as *mut NSView;
        let retained_view = unsafe { Id::retain(view) }.unwrap();
        Self::new_internal(retained_view, activation_handler, action_handler)
    }

    fn new_internal(
        retained_view: Id<NSView>,
        activation_handler: impl 'static + ActivationHandler,
        action_handler: impl 'static + ActionHandler,
    ) -> Self {
        let view = Id::as_ptr(&retained_view) as *mut NSView;
        if !unsafe {
            objc_getAssociatedObject(view as *const NSView as *const _, associated_object_key())
        }
        .is_null()
        {
            panic!("subclassing adapter already instantiated on view {view:?}");
        }
        let view_ref = unsafe { &*view };
        let initial_prev =
            installed_subclass(view_ref).map_or_else(|| runtime_class(view_ref), |(prev, _)| prev);
        let adapter = unsafe { Adapter::new(view as *mut c_void, false, action_handler) };
        let associated = AssociatedObject::new(adapter, activation_handler, initial_prev);
        // zgx patch (AccessKit #823): reserve the associated-object key at
        // construction even when dynamic subclassing must wait for a
        // pre-existing KVO observer to leave, so a duplicate adapter on the
        // same view fails immediately at construction.
        unsafe {
            objc_setAssociatedObject(
                view as *mut _,
                associated_object_key(),
                Id::as_ptr(&associated) as *mut _,
                OBJC_ASSOCIATION_RETAIN_NONATOMIC,
            )
        };
        let mut this = Self {
            view: retained_view,
            associated,
            subclass_installed: false,
        };
        this.try_attach();
        this
    }

    // zgx patch (AccessKit #823): a previous adapter may have left its
    // subclass on the view if key-value observing had subclassed it in turn.
    // If KVO is already observing an un-subclassed view, avoid mutating `isa`
    // on top of `NSKVONotifying_...` (which crashes when KVO removes its
    // observers): first try installing forwarding accessibility selectors on
    // the stable base `NSView` subclass so queries reach the associated adapter
    // immediately both during and after KVO without needing a redraw or focus
    // event, and fall back to retrying dynamic subclassing on later lifecycle
    // updates only if the base class already defines its own selectors.
    fn try_attach(&mut self) {
        if self.subclass_installed {
            return;
        }
        let view = Id::as_ptr(&self.view) as *mut NSView;
        let view_ref = unsafe { &*view };
        let installed = installed_subclass(view_ref);
        if installed.is_none() && is_kvo_observed(view_ref) {
            let mut base = runtime_class(view_ref).superclass();
            while let Some(class) = base
                && class.name().starts_with("NSKVONotifying_")
            {
                base = class.superclass();
            }
            if let Some(base_class) = base
                && try_install_base_hooks(base_class)
            {
                self.subclass_installed = true;
            }
            return;
        }
        let (prev_class, subclass) = installed.unwrap_or_else(|| {
            let prev_class = runtime_class(view_ref);
            (prev_class, subclass_of(prev_class))
        });
        self.associated.ivars().prev_class.set(prev_class);
        // SAFETY: Changing the view's class is only safe because
        // the subclass doesn't add any instance variables;
        // it uses an associated object instead.
        if installed.is_none() {
            unsafe { object_setClass(view as *mut _, (subclass as *const AnyClass).cast()) };
        }
        self.subclass_installed = true;
    }

    /// Create an adapter that dynamically subclasses the content view
    /// of the specified window.
    ///
    /// The action handler will always be called on the main thread.
    ///
    /// # Safety
    ///
    /// `window` must be a valid, unreleased pointer to an `NSWindow`.
    ///
    /// # Panics
    ///
    /// This function panics if the specified window doesn't currently have
    /// a content view.
    pub unsafe fn for_window(
        window: *mut c_void,
        activation_handler: impl 'static + ActivationHandler,
        action_handler: impl 'static + ActionHandler,
    ) -> Self {
        let window = unsafe { &*(window as *const NSWindow) };
        let retained_view = window.contentView().unwrap();
        Self::new_internal(retained_view, activation_handler, action_handler)
    }

    /// If and only if the tree has been initialized, call the provided function
    /// and apply the resulting update. Note: If the caller's implementation of
    /// [`ActivationHandler::request_initial_tree`] initially returned `None`,
    /// the [`TreeUpdate`] returned by the provided function must contain
    /// a full tree.
    ///
    /// If a [`QueuedEvents`] instance is returned, the caller must call
    /// [`QueuedEvents::raise`] on it.
    pub fn update_if_active(
        &mut self,
        update_factory: impl FnOnce() -> TreeUpdate,
    ) -> Option<QueuedEvents> {
        self.try_attach();
        let mut state = self.associated.ivars().state.borrow_mut();
        state.adapter.update_if_active(update_factory)
    }

    /// Update the tree state based on whether the window is focused.
    ///
    /// If a [`QueuedEvents`] instance is returned, the caller must call
    /// [`QueuedEvents::raise`] on it.
    pub fn update_view_focus_state(&mut self, is_focused: bool) -> Option<QueuedEvents> {
        self.try_attach();
        let mut state = self.associated.ivars().state.borrow_mut();
        state.adapter.update_view_focus_state(is_focused)
    }
}

impl Drop for SubclassingAdapter {
    fn drop(&mut self) {
        let view = Id::as_ptr(&self.view) as *mut NSView;
        // Always release our associated-object reservation, even if dynamic
        // subclassing remained deferred while KVO was active.
        unsafe {
            objc_setAssociatedObject(
                view as *mut _,
                associated_object_key(),
                std::ptr::null_mut(),
                OBJC_ASSOCIATION_RETAIN_NONATOMIC,
            )
        };
        if !self.subclass_installed {
            return;
        }
        let prev_class = self.associated.ivars().prev_class.get();
        // zgx patch (AccessKit #823): key-value observing may have subclassed
        // our subclass in turn (AppKit's `_NSTouchBarFinderObservation`
        // observes the first responder), and resetting the class would then
        // break those observers when AppKit later removes them during
        // `NSDisplayCycleFlush`. Our subclass is harmless without the
        // associated object and forwards methods to `prev_class`.
        let view = unsafe { &*view };
        let is_our_subclass = SUBCLASSES
            .lock()
            .unwrap()
            .iter()
            .any(|entry| std::ptr::eq(entry.1, runtime_class(view)));
        if is_our_subclass {
            unsafe {
                object_setClass(
                    view as *const _ as *mut _,
                    (prev_class as *const AnyClass).cast(),
                )
            };
        }
    }
}
