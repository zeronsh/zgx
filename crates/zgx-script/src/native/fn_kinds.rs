//! Property functions a host gives by kind as zgx calls them: for a host
//! whose functions aren't native pointers (a wasm module's, a VM's). A
//! [`tag::FN`](super::tag::FN) property whose `a` is [`RESOLVED`] is
//! called through the function the resolver gives for its kind, with its
//! `b` and `c` as that function's `data` and `user`.
use std::{
    any::TypeId,
    ffi::{CStr, c_char, c_void},
    sync::{
        OnceLock,
        atomic::{AtomicUsize, Ordering},
    },
};

/// The word a [`tag::FN`](super::tag::FN) property's `a` is when its
/// function is the resolver's: never a function's address, nor a wasm
/// module's function index (32 bits).
pub const RESOLVED: u64 = u64::MAX;

/// What gives the function of a kind, named as [`KINDS`] names it (null for
/// none).
pub type Resolve = unsafe extern "C" fn(kind: *const c_char) -> *const c_void;

static RESOLVE: OnceLock<Resolve> = OnceLock::new();

/// Sets the resolver: false if one was set before, which stays.
pub fn resolve_with(f: Resolve) -> bool {
    RESOLVE.set(f).is_ok()
}

macro_rules! kinds {
    ($($name:literal => $ty:ty,)*) => {
        /// Every kind of function a property gives, by name: its module
        /// under `native` (`areas` left out) and its type's.
        pub const KINDS: &[(fn() -> TypeId, &CStr)] = &[$((TypeId::of::<$ty>, $name),)*];
    };
}

kinds! {
                c"native_RowFn" => crate::native::RowFn,
                c"native_KeysFn" => crate::native::KeysFn,
                c"native_KeyedRowFn" => crate::native::KeyedRowFn,
                c"native_Callback" => crate::native::Callback,
                c"native_SubmitFn" => crate::native::SubmitFn,
                c"native_StyleFn" => crate::native::StyleFn,
                c"anim_anime_ClipFn" => crate::native::areas::anim::anime::ClipFn,
                c"anim_anime_NumFn" => crate::native::areas::anim::anime::NumFn,
                c"anim_anime_TargetFn" => crate::native::areas::anim::anime::TargetFn,
                c"anim_anime_ScopeFn" => crate::native::areas::anim::anime::ScopeFn,
                c"components_TreeChildrenFn" => crate::native::areas::components::TreeChildrenFn,
                c"components_CellFn" => crate::native::areas::components::CellFn,
                c"components_EditFn" => crate::native::areas::components::EditFn,
                c"components_RowFn" => crate::native::areas::components::RowFn,
                c"components_ColumnsFn" => crate::native::areas::components::ColumnsFn,
                c"components_DayFn" => crate::native::areas::components::DayFn,
                c"components_TextFn" => crate::native::areas::components::TextFn,
                c"containers_HeightsFn" => crate::native::areas::containers::HeightsFn,
                c"containers_StickyFn" => crate::native::areas::containers::StickyFn,
                c"containers_EstimateFn" => crate::native::areas::containers::EstimateFn,
                c"containers_ThemeFn" => crate::native::areas::containers::ThemeFn,
                c"containers_CaseTextFn" => crate::native::areas::containers::CaseTextFn,
                c"controls_SelectFn" => crate::native::areas::controls::SelectFn,
                c"controls_ChangedFn" => crate::native::areas::controls::ChangedFn,
                c"controls_TabLabelFn" => crate::native::areas::controls::TabLabelFn,
                c"controls_MovedFn" => crate::native::areas::controls::MovedFn,
                c"controls_ItemsFn" => crate::native::areas::controls::ItemsFn,
                c"editing_HighlightFn" => crate::native::areas::editing::HighlightFn,
                c"editing_RangesFn" => crate::native::areas::editing::RangesFn,
                c"editing_LineInsetFn" => crate::native::areas::editing::LineInsetFn,
                c"editing_LineMarksFn" => crate::native::areas::editing::LineMarksFn,
                c"editing_AtomsFn" => crate::native::areas::editing::AtomsFn,
                c"editing_AtomsToldFn" => crate::native::areas::editing::AtomsToldFn,
                c"editing_AtomPressFn" => crate::native::areas::editing::AtomPressFn,
                c"editing_AtomHoverFn" => crate::native::areas::editing::AtomHoverFn,
                c"editing_CaretFn" => crate::native::areas::editing::CaretFn,
                c"editing_TopLineFn" => crate::native::areas::editing::TopLineFn,
                c"embed_SceneVecFn" => crate::native::areas::embed::extra::SceneVecFn,
                c"embed_SceneHitFn" => crate::native::areas::embed::extra::SceneHitFn,
                c"embed_SceneHoverFn" => crate::native::areas::embed::extra::SceneHoverFn,
                c"events_DragFn" => crate::native::areas::events::DragFn,
                c"events_PayloadFn" => crate::native::areas::events::PayloadFn,
                c"events_FilesFn" => crate::native::areas::events::FilesFn,
                c"events_ExportFn" => crate::native::areas::events::ExportFn,
                c"events_ActionFn" => crate::native::areas::events::ActionFn,
                c"events_CopyFn" => crate::native::areas::events::CopyFn,
                c"events_PasteFn" => crate::native::areas::events::PasteFn,
                c"events_EventFn" => crate::native::areas::events::EventFn,
                c"media_FxFn" => crate::native::areas::media::FxFn,
                c"media_SizeFn" => crate::native::areas::media::SizeFn,
                c"media_BitmapFn" => crate::native::areas::media::BitmapFn,
                c"media_DrawFn" => crate::native::areas::media::DrawFn,
                c"media_ItemDrawFn" => crate::native::areas::media::ItemDrawFn,
                c"media_ViewFn" => crate::native::areas::media::ViewFn,
                c"media_ParamsFn" => crate::native::areas::media::ParamsFn,
                c"overlays_SpanMenuFn" => crate::native::areas::overlays::SpanMenuFn,
                c"reactive_FramesFn" => crate::native::areas::reactive::FramesFn,
                c"text_LinkOpenFn" => crate::native::areas::text::LinkOpenFn,
                c"text_SelectionCopyFn" => crate::native::areas::text::SelectionCopyFn,
                c"text_RowTextFn" => crate::native::areas::text::RowTextFn,
}

static FOUND: [AtomicUsize; KINDS.len()] = [const { AtomicUsize::new(0) }; KINDS.len()];

/// The resolver's function for kind `id`, asked once (0 for none).
pub(super) fn resolved(id: TypeId) -> usize {
    let Some(i) = KINDS.iter().position(|(of, _)| of() == id) else {
        return 0;
    };
    let found = FOUND[i].load(Ordering::Relaxed);
    if found != 0 {
        return found;
    }
    let Some(resolve) = RESOLVE.get() else {
        return 0;
    };
    // SAFETY: a kind's name, a C string; the resolver's to answer.
    let f = unsafe { resolve(KINDS[i].1.as_ptr()) } as usize;
    FOUND[i].store(f, Ordering::Relaxed);
    f
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::Callback;
    use std::collections::BTreeMap;

    fn sources(dir: &std::path::Path, out: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                sources(&p, out);
            } else if p.extension().is_some_and(|e| e == "rs") {
                out.push(std::fs::read_to_string(p).unwrap());
            }
        }
    }

    /// Every function type a property's function is read as (one taking
    /// `data`) is a kind, once, and every kind is one.
    #[test]
    fn every_function_type_of_a_property_is_a_kind() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut texts = vec![std::fs::read_to_string(src.join("native.rs")).unwrap()];
        sources(&src.join("native"), &mut texts);
        let mut declared = BTreeMap::<String, usize>::new();
        for t in &texts {
            for (i, _) in t.match_indices("pub type ") {
                let decl = t[i..i + t[i..].find(';').unwrap()]
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ");
                if decl.contains("= unsafe extern \"C\" fn") && decl.contains("data:") {
                    let name = decl[9..decl.find('=').unwrap()].trim().to_string();
                    *declared.entry(name).or_default() += 1;
                }
            }
        }
        let mut kinds = BTreeMap::<String, usize>::new();
        for (_, name) in KINDS {
            let name = name.to_str().unwrap();
            *kinds
                .entry(name.rsplit('_').next().unwrap().into())
                .or_default() += 1;
        }
        assert_eq!(declared, kinds);
        let mut names: Vec<&CStr> = KINDS.iter().map(|(_, n)| *n).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), KINDS.len(), "two kinds of one name");
    }

    unsafe extern "C" fn given(_: *mut c_void, user: *mut c_void) {
        // SAFETY: the test's counter.
        unsafe { *user.cast::<u32>() += 1 };
    }

    unsafe extern "C" fn resolve(kind: *const c_char) -> *const c_void {
        // SAFETY: zgx's, a C string.
        match unsafe { CStr::from_ptr(kind) }.to_bytes() {
            b"native_Callback" => given as *const c_void,
            _ => std::ptr::null(),
        }
    }

    /// A resolved property's function is the resolver's for its kind.
    #[test]
    fn a_resolved_function_is_the_resolvers_for_its_kind() {
        assert!(resolve_with(resolve));
        assert!(!resolve_with(resolve));
        // SAFETY: RESOLVED, which the resolver answers for Callback.
        let f: Callback = unsafe { crate::native::prop_fn::<Callback>(RESOLVED) };
        let mut count = 0u32;
        // SAFETY: `given`, with a counter.
        unsafe { f(std::ptr::null_mut(), (&raw mut count).cast()) };
        assert_eq!(count, 1);
        assert_eq!(resolved(TypeId::of::<crate::native::RowFn>()), 0);
    }
}
