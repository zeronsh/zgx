//! Controls past `ui.button`: checkbox, slider, progress, radio buttons,
//! and (with zgx-components) separator, segmented, stepper and disclosure,
//! made as lower.rs and library.rs make a script's. A control's name for
//! assistive technology is its `extra::LABEL` (`ui.label`), its value a
//! state of the control's own type, both ways (`extra::VALUE`).
//!
//! Kinds `3 * kind::AREA..`, properties `0xF000 + 3 * 0x100..`: this
//! area's own, so it grows without touching another's.
use super::{Area, Made, first_extra, first_kind};
use crate::native::{Called, RawNode, RawProp, RowFn, Tree, called, held, str_of, tag};
use zgx::{
    compose::{View, checkbox, progress, radio, radio_group, slider},
    reactive::Signal,
};

/// This area's number.
pub const AREA_NUMBER: u16 = 3;

pub(super) const AREA: Area = Area {
    name: "controls",
    number: AREA_NUMBER,
    kinds: &[
        ("CHECKBOX", kind::CHECKBOX),
        ("SLIDER", kind::SLIDER),
        ("PROGRESS", kind::PROGRESS),
        ("RADIO", kind::RADIO),
        ("RADIO_GROUP", kind::RADIO_GROUP),
        ("SEPARATOR", kind::SEPARATOR),
        ("SEGMENTED", kind::SEGMENTED),
        ("STEPPER", kind::STEPPER),
        ("DISCLOSURE", kind::DISCLOSURE),
    ],
    extras: &[
        ("VALUE", extra::VALUE),
        ("MIXED", extra::MIXED),
        ("VALUE_MIN", extra::VALUE_MIN),
        ("VALUE_MAX", extra::VALUE_MAX),
        ("STEP", extra::STEP),
        ("OPTION", extra::OPTION),
        ("DECIMALS", extra::DECIMALS),
        ("CONTENT", extra::CONTENT),
    ],
};

/// This area's kinds.
pub mod kind {
    use super::{AREA_NUMBER, first_kind};
    const AT: u16 = first_kind(AREA_NUMBER);
    /// On or off: `VALUE` a boolean state, `MIXED` one that shows it
    /// neither while true.
    pub const CHECKBOX: u16 = AT;
    /// A number in `VALUE_MIN..=VALUE_MAX` (0 to 1 if not given), by `STEP`
    /// if given: `VALUE` a 32-bit number state.
    pub const SLIDER: u16 = AT + 1;
    /// How far along, 0 to 1 (NaN: under way, how far unknown): `VALUE` a
    /// 32-bit number state.
    pub const PROGRESS: u16 = AT + 2;
    /// One of a group's choices: on while `VALUE` (a whole-number state)
    /// holds its `OPTION` (a number), setting it as it is picked.
    pub const RADIO: u16 = AT + 3;
    /// The radio buttons it holds, named as one group.
    pub const RADIO_GROUP: u16 = AT + 4;
    /// A line between groups, across (`containers::extra::SPLIT_VERTICAL`:
    /// down a toolbar).
    pub const SEPARATOR: u16 = AT + 5;
    /// Its `OPTION`s (text) side by side, one chosen: `VALUE` a
    /// whole-number state, its place (from 0).
    pub const SEGMENTED: u16 = AT + 6;
    /// A number typed or stepped: `VALUE` a number state, in
    /// `VALUE_MIN..=VALUE_MAX`, by `STEP`, shown with `DECIMALS`.
    pub const STEPPER: u16 = AT + 7;
    /// Its child (a summary) as a button opening and closing `CONTENT`
    /// below it: `VALUE` a boolean state, whether open.
    pub const DISCLOSURE: u16 = AT + 8;
}
/// This area's properties.
pub mod extra {
    use super::{AREA_NUMBER, first_extra};
    const AT: u16 = first_extra(AREA_NUMBER);
    /// A control's value, both ways: a state of its kind's type
    /// (`tag::STATE_BOOL`, `STATE_INT`, `STATE_NUM` or `STATE_F32`).
    pub const VALUE: u16 = AT;
    /// A checkbox neither on nor off while true: a boolean state.
    pub const MIXED: u16 = AT + 1;
    pub const VALUE_MIN: u16 = AT + 2;
    pub const VALUE_MAX: u16 = AT + 3;
    pub const STEP: u16 = AT + 4;
    /// A choice: a radio button's number, or a segmented control's text.
    pub const OPTION: u16 = AT + 5;
    pub const DECIMALS: u16 = AT + 6;
    /// What a disclosure opens: a [`crate::native::RowFn`], made as it opens.
    pub const CONTENT: u16 = AT + 7;
}

/// What a control reads of its node.
#[derive(Default)]
struct Read {
    label: String,
    value: Option<RawProp>,
    mixed: Option<RawProp>,
    min: Option<f64>,
    max: Option<f64>,
    step: Option<f64>,
    decimals: Option<f64>,
    numbers: Vec<f64>,
    texts: Vec<String>,
    content: Option<Called<RowFn>>,
    vertical: bool,
}

/// # Safety
/// As [`crate::native::build`]'s.
unsafe fn read(own: &[RawProp]) -> Read {
    let mut r = Read::default();
    let number = |p: &RawProp| (p.tag == tag::NUM).then(|| f64::from_bits(p.a));
    for p in own {
        match p.prop {
            // SAFETY: the caller's.
            crate::native::extra::LABEL if p.tag == tag::STR => {
                r.label = unsafe { str_of(p) }.to_string();
            }
            extra::VALUE => r.value = Some(*p),
            extra::MIXED if p.tag == tag::STATE_BOOL => r.mixed = Some(*p),
            extra::VALUE_MIN => r.min = number(p),
            extra::VALUE_MAX => r.max = number(p),
            extra::STEP => r.step = number(p),
            extra::DECIMALS => r.decimals = number(p),
            extra::OPTION => match p.tag {
                tag::NUM => r.numbers.push(f64::from_bits(p.a)),
                // SAFETY: the caller's.
                tag::STR => r.texts.push(unsafe { str_of(p) }.to_string()),
                _ => {}
            },
            extra::CONTENT if p.tag == tag::FN && p.a != 0 => {
                // SAFETY: a function of this type, the caller's.
                let f: RowFn = unsafe { std::mem::transmute::<usize, RowFn>(p.a as usize) };
                r.content = Some(called(f, p));
            }
            super::containers::extra::SPLIT_VERTICAL => {
                r.vertical = p.tag == tag::BOOL && p.word != 0
            }
            _ => {}
        }
    }
    r
}

/// `p`'s state, if it is one of `want`'s tag.
///
/// # Safety
/// As [`crate::native::build`]'s.
unsafe fn state<T: 'static>(p: Option<RawProp>, want: u8) -> Option<Signal<T>> {
    // SAFETY: the caller's: a state of the type its tag says.
    p.filter(|p| p.tag == want && p.a != 0)
        .map(|p| unsafe { held::<T>(p.a) })
}

/// A state of `B` kept equal to `a` both ways, as long as the context.
#[cfg(feature = "components")]
pub(super) fn bridged<A, B>(
    cx: &mut zgx::compose::Context,
    a: Signal<A>,
    to: impl Fn(&A) -> B + 'static,
    back: impl Fn(&B) -> A + 'static,
) -> Signal<B>
where
    A: PartialEq + Clone + 'static,
    B: PartialEq + Clone + 'static,
{
    let b = cx.runtime().signal(a.with_untracked(|v| to(v)));
    let (from, into) = (a.clone(), b.clone());
    cx.retain(cx.runtime().effect(move || {
        let now = from.with(|v| to(v));
        if into.with_untracked(|v| *v != now) {
            into.set(now);
        }
    }));
    let (from, into) = (b.clone(), a);
    cx.retain(cx.runtime().effect(move || {
        let now = from.with(|v| back(v));
        if into.with_untracked(|v| *v != now) {
            into.set(now);
        }
    }));
    b
}

/// The view of a node of one of this area's kinds.
///
/// # Safety
/// As [`crate::native::build`]'s.
pub(super) unsafe fn made<const COMPOSED: bool>(
    tree: &Tree,
    at: usize,
    raw: &RawNode,
    own: &[RawProp],
) -> Option<Made> {
    // SAFETY: the caller's.
    let r = unsafe { read(own) };
    let mut kids_made = false;
    let view = match raw.kind {
        // SAFETY (each `state`): the caller's.
        kind::CHECKBOX => {
            let value = unsafe { state::<bool>(r.value, tag::STATE_BOOL) }?;
            let view = checkbox(r.label, value);
            match unsafe { state::<bool>(r.mixed, tag::STATE_BOOL) } {
                Some(mixed) => view.mixed(mixed),
                None => view,
            }
        }
        kind::SLIDER => {
            let value = unsafe { state::<f32>(r.value, tag::STATE_F32) }?;
            let (min, max) = (r.min.unwrap_or(0.) as f32, r.max.unwrap_or(1.) as f32);
            if !(min.is_finite() && max.is_finite() && min < max) {
                return None;
            }
            let view = slider(r.label, value, min..=max);
            match r.step.map(|s| s as f32) {
                Some(step) if step.is_finite() && step > 0. => view.step(step),
                _ => view,
            }
        }
        kind::PROGRESS => progress(r.label, unsafe { state::<f32>(r.value, tag::STATE_F32) }?),
        kind::RADIO => {
            let selected = unsafe { state::<i64>(r.value, tag::STATE_INT) }?;
            radio(
                r.label,
                selected,
                r.numbers.first().copied().unwrap_or(0.) as i64,
            )
        }
        kind::RADIO_GROUP => radio_group(r.label),
        // SAFETY: the caller's.
        _ => {
            let made = unsafe { library::<COMPOSED>(tree, at, raw, r) }?;
            kids_made = made.kids_made;
            made.view
        }
    };
    Some(Made { view, kids_made })
}

/// What zgx-components makes, with the `components` feature.
///
/// # Safety
/// As [`crate::native::build`]'s.
#[cfg(feature = "components")]
unsafe fn library<const COMPOSED: bool>(
    tree: &Tree,
    at: usize,
    raw: &RawNode,
    r: Read,
) -> Option<Made> {
    use crate::native::{RawTree, build_row};
    use zgx::compose::component;
    use zgx_components::{StepperOptions, disclosure, segmented, separator, stepper};
    let view = match raw.kind {
        kind::SEPARATOR => separator(r.vertical),
        kind::SEGMENTED => {
            // SAFETY: the caller's.
            let value = unsafe { state::<i64>(r.value, tag::STATE_INT) }?;
            let (label, options) = (r.label, r.texts);
            component(move |cx| {
                let selected = bridged(cx, value, |v| (*v).max(0) as usize, |i| *i as i64);
                segmented(label, selected, options)
            })
        }
        kind::STEPPER => {
            // SAFETY: the caller's.
            let value = unsafe { state::<f64>(r.value, tag::STATE_NUM) }?;
            let defaults = StepperOptions::default();
            stepper(
                r.label,
                value,
                StepperOptions {
                    min: r.min.unwrap_or(defaults.min),
                    max: r.max.unwrap_or(defaults.max),
                    step: r.step.unwrap_or(defaults.step),
                    decimals: r.decimals.map_or(defaults.decimals, |d| d.max(0.) as usize),
                },
            )
        }
        kind::DISCLOSURE => {
            // SAFETY: the caller's.
            let open = unsafe { state::<bool>(r.value, tag::STATE_BOOL) }?;
            let range =
                raw.kids as usize..(raw.kids as usize).saturating_add(raw.kids_len as usize);
            let summary = tree
                .kids
                .get(range)
                .unwrap_or(&[])
                .iter()
                .find(|&&kid| (kid as usize) < at)
                // SAFETY: the caller's.
                .map(|&kid| unsafe { crate::native::made::<COMPOSED>(tree, kid as usize) })
                .unwrap_or_else(zgx::compose::div);
            let content = r.content;
            let view = disclosure(open, summary, move || match content {
                Some((f, data, user)) => {
                    let mut out = RawTree::EMPTY;
                    // SAFETY: the caller's: a whole tree written, or none;
                    // the function lives as long as the view.
                    unsafe {
                        f(data, user, 0, &mut out);
                        build_row(&out)
                    }
                }
                None => zgx::compose::div(),
            });
            return Some(Made {
                view,
                kids_made: true,
            });
        }
        _ => return None,
    };
    Some(Made {
        view,
        kids_made: false,
    })
}
/// Without zgx-components, its controls are plain columns.
///
/// # Safety
/// As [`crate::native::build`]'s.
#[cfg(not(feature = "components"))]
unsafe fn library<const COMPOSED: bool>(
    _tree: &Tree,
    _at: usize,
    _raw: &RawNode,
    _r: Read,
) -> Option<Made> {
    None
}

/// `view` given this area's properties among its node's (`own`): each is
/// read by its kind.
///
/// # Safety
/// As [`crate::native::build`]'s.
pub(super) unsafe fn apply(view: View, _own: &[RawProp]) -> View {
    view
}
