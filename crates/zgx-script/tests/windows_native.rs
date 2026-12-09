//! The windows area's kinds in a native tree, as the bindings write them: a
//! view the host made in Rust by its name, and a CoreVideo frame shown as it
//! is, given at once or by a state the frame follows.
//!
//! Its own binary: it needs the `native` feature, which the area binaries
//! are built without.
use zgx::compose::prelude::*;
use zgx::scene::NodeKind;
use zgx::widgets::Ui;
use zgx_script::native::areas::windows::{extra as wextra, kind as wkind};
use zgx_script::native::{RawNode, RawProp, RawTree, kind, tag};

/// A flat tree as the bindings write one: nodes after their children.
#[derive(Default)]
struct Flat {
    nodes: Vec<RawNode>,
    props: Vec<RawProp>,
    kids: Vec<u32>,
}
impl Flat {
    fn add(&mut self, kind: u16, props: Vec<RawProp>, kids: &[u32]) -> u32 {
        self.nodes.push(RawNode {
            kind,
            flags: if kind >= wkind::HOST_VIEW {
                zgx_script::native::flag::AREA
            } else {
                0
            },
            props: self.props.len() as u32,
            props_len: props.len() as u32,
            kids: self.kids.len() as u32,
            kids_len: kids.len() as u32,
        });
        self.props.extend(props);
        self.kids.extend_from_slice(kids);
        self.nodes.len() as u32 - 1
    }
    fn raw(&self) -> RawTree {
        RawTree {
            nodes: self.nodes.as_ptr(),
            nodes_len: self.nodes.len(),
            props: self.props.as_ptr(),
            props_len: self.props.len(),
            kids: self.kids.as_ptr(),
            kids_len: self.kids.len(),
        }
    }
}
fn prop(prop: u16, tag: u8, a: u64, b: u64) -> RawProp {
    RawProp {
        prop,
        tag,
        slot: 0,
        word: 0,
        a,
        b,
        c: 0,
    }
}
fn str_prop(p: u16, s: &'static str) -> RawProp {
    prop(p, tag::STR, s.as_ptr() as u64, s.len() as u64)
}

/// The tree's nodes' kinds, as `pick` reads them.
fn found<T>(ui: &Ui, pick: impl Fn(&NodeKind) -> Option<T>) -> Vec<T> {
    let scene = ui.scene.borrow();
    let mut out = Vec::new();
    let mut stack = vec![scene.root()];
    while let Some(at) = stack.pop() {
        out.extend(pick(scene.kind(at)));
        stack.extend(scene.children(at).iter().copied());
    }
    out
}

#[test]
fn a_host_view_is_the_view_registered_by_its_name_and_none_is_empty() {
    zgx_script::host_view("windows probe", || {
        div().id("probe-view").child(text("from rust"))
    });
    let mut ui = Ui::new(400., 300.);
    let mut t = Flat::default();
    let probe = t.add(
        wkind::HOST_VIEW,
        vec![str_prop(wextra::HOST_VIEW_NAME, "windows probe")],
        &[],
    );
    let missing = t.add(
        wkind::HOST_VIEW,
        vec![str_prop(wextra::HOST_VIEW_NAME, "not registered")],
        &[],
    );
    t.add(kind::COLUMN, vec![], &[probe, missing]);
    // SAFETY: a whole tree, live through the call.
    ui.mount(unsafe { zgx_script::native::build(&t.raw()) });
    ui.prepare_frame();
    let texts = found(&ui, |k| match k {
        NodeKind::Text { text, .. } => Some(text.to_string()),
        _ => None,
    });
    assert_eq!(texts, ["from rust"]);
}

#[cfg(target_os = "macos")]
mod mac {
    use super::*;
    use objc2_core_foundation::{CFBoolean, CFDictionary, CFRetained, CFString, CFType};
    use objc2_core_video::*;
    use std::ptr::NonNull;
    use zgx::reactive::Signal;
    use zgx_script::native::extra;

    /// A `side` by `side` BGRA frame, IOSurface-backed, its pixels clear.
    fn buffer(side: usize) -> CFRetained<CVPixelBuffer> {
        let empty = CFDictionary::<CFType, CFType>::empty();
        // SAFETY: reads two CoreVideo constants, immutable CFStrings it
        // exports.
        let attributes = CFDictionary::<CFString, CFType>::from_slices(
            &[unsafe { kCVPixelBufferIOSurfacePropertiesKey }, unsafe {
                kCVPixelBufferMetalCompatibilityKey
            }],
            &[empty.as_ref(), CFBoolean::new(true).as_ref()],
        );
        let mut pointer = std::ptr::null_mut();
        // SAFETY: attribute keys and values of the types CoreVideo
        // documents, and an out-pointer to a local it writes.
        assert_eq!(
            unsafe {
                CVPixelBufferCreate(
                    None,
                    side,
                    side,
                    kCVPixelFormatType_32BGRA,
                    Some(attributes.as_opaque()),
                    NonNull::from(&mut pointer),
                )
            },
            0
        );
        // SAFETY: a successful Create returns a non-null +1 reference.
        let buffer = unsafe { CFRetained::from_raw(NonNull::new(pointer).unwrap()) };
        // SAFETY: written only while locked, `rows * stride` bytes within
        // the buffer: clear, premultiplied BGRA.
        unsafe {
            assert_eq!(
                CVPixelBufferLockBaseAddress(&buffer, CVPixelBufferLockFlags::empty()),
                0
            );
            let stride = CVPixelBufferGetBytesPerRow(&buffer);
            std::ptr::write_bytes(
                CVPixelBufferGetBaseAddress(&buffer).cast::<u8>(),
                0,
                side * stride,
            );
            CVPixelBufferUnlockBaseAddress(&buffer, CVPixelBufferLockFlags::empty());
        }
        buffer
    }
    fn raw(buffer: &CFRetained<CVPixelBuffer>) -> u64 {
        CFRetained::as_ptr(buffer).as_ptr() as usize as u64
    }
    fn widths(ui: &Ui) -> Vec<u32> {
        found(ui, |k| match k {
            NodeKind::NativeSurface(frame) => Some(frame.width()),
            _ => None,
        })
    }

    #[test]
    fn a_frame_shows_as_given_and_follows_its_state() {
        let (small, large) = (buffer(4), buffer(8));
        let mut ui = Ui::new(400., 300.);
        let state: Signal<i64> = ui.signal(raw(&small) as i64);
        let mut t = Flat::default();
        let given = t.add(
            wkind::NATIVE_SURFACE,
            vec![
                prop(wextra::SURFACE, tag::INDEX, raw(&large), 0),
                str_prop(extra::LABEL, "Given"),
            ],
            &[],
        );
        let followed = t.add(
            wkind::NATIVE_SURFACE,
            vec![prop(
                wextra::SURFACE,
                tag::STATE_INT,
                state.clone().into_raw() as u64,
                0,
            )],
            &[],
        );
        // Not a frame: empty.
        let none = t.add(
            wkind::NATIVE_SURFACE,
            vec![prop(wextra::SURFACE, tag::INDEX, 0, 0)],
            &[],
        );
        t.add(kind::COLUMN, vec![], &[given, followed, none]);
        // SAFETY: a whole tree, live through the call; the buffers live
        // through it, and the state's count is the view's.
        ui.mount(unsafe { zgx_script::native::build(&t.raw()) });
        ui.prepare_frame();
        let mut shown = widths(&ui);
        shown.sort();
        assert_eq!(shown, [4, 8]);
        // The frame retained: the given buffer's own reference can go.
        drop(large);
        let next = buffer(8);
        state.set(raw(&next) as i64);
        ui.prepare_frame();
        drop(next);
        assert_eq!(widths(&ui), [8, 8]);
        // Not a frame: the last one stays.
        state.set(0);
        ui.prepare_frame();
        assert_eq!(widths(&ui), [8, 8]);
        drop(small);
    }
}
