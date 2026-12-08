//! Controls past `ui.button`: checkbox, slider, progress, radio buttons,
//! and (with zgx-components) separator, segmented, stepper, disclosure, select and combobox,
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
        ("SELECT", kind::SELECT),
        ("COMBOBOX", kind::COMBOBOX),
        ("TABS", kind::TABS),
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
        ("OPTION_LABEL", extra::OPTION_LABEL),
        ("COMBO_TEXT", extra::COMBO_TEXT),
        ("COMBO_ITEMS", extra::COMBO_ITEMS),
        ("COMBO_LOADING", extra::COMBO_LOADING),
        ("COMBO_EMPTY", extra::COMBO_EMPTY),
        ("TABS_ITEMS", extra::TABS_ITEMS),
        ("TABS_LABEL", extra::TABS_LABEL),
        ("TABS_PANEL", extra::TABS_PANEL),
        ("TABS_REORDERABLE", extra::TABS_REORDERABLE),
        ("TABS_KEEP", extra::TABS_KEEP),
        ("TABS_GROUP", extra::TABS_GROUP),
        ("TABS_ON_CLOSE", extra::TABS_ON_CLOSE),
        ("TABS_ON_MOVE", extra::TABS_ON_MOVE),
        ("TABS_ON_TEAR_OFF", extra::TABS_ON_TEAR_OFF),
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
    /// A button showing the chosen `OPTION` (`OPTION_LABEL`s shown in
    /// their place, as given; `PLACEHOLDER` when none is chosen) that opens
    /// a menu of them: `VALUE` a text state, the chosen option's.
    pub const SELECT: u16 = AT + 9;
    /// A field editing `COMBO_TEXT` with `COMBO_ITEMS` listed under it as
    /// it is typed in: choosing one sets `VALUE` (a text state, "" for
    /// none) to its value and the field to its label.
    pub const COMBOBOX: u16 = AT + 10;
    /// A strip of tabs, one a word of `TABS_ITEMS` (closing one removes
    /// it, reordering moves it), and `TABS_PANEL`'s panel for the chosen
    /// one: `VALUE` a whole-number state, the chosen tab's word.
    pub const TABS: u16 = AT + 11;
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
    /// What the `OPTION` before it shows (a select's), in its place: its
    /// text if none. A `c` of 1 shows it, not chosen.
    pub const OPTION_LABEL: u16 = AT + 8;
    /// A combobox's field text, both ways: a text state.
    pub const COMBO_TEXT: u16 = AT + 9;
    /// What a combobox lists: an
    /// [`ItemsFn`](crate::native::areas::controls::ItemsFn), run again as
    /// the states it reads change (its text, the app's results).
    pub const COMBO_ITEMS: u16 = AT + 10;
    /// While true (a boolean state), a combobox's list says it is searching.
    pub const COMBO_LOADING: u16 = AT + 11;
    /// What a combobox's list says when it lists nothing (text).
    pub const COMBO_EMPTY: u16 = AT + 12;
    /// A strip's tabs, both ways: a list state of words (`reactive`'s).
    pub const TABS_ITEMS: u16 = AT + 13;
    /// What each tab shows and whether it closes: a
    /// [`TabLabelFn`](crate::native::areas::controls::TabLabelFn), run
    /// again as the states it reads change.
    pub const TABS_LABEL: u16 = AT + 14;
    /// The chosen tab's panel: a [`crate::native::RowFn`], given its word.
    pub const TABS_PANEL: u16 = AT + 15;
    /// Tabs drag along the strip (a boolean).
    pub const TABS_REORDERABLE: u16 = AT + 16;
    /// Each tab's panel stays mounted once chosen, hidden while another
    /// is, until its tab closes (a boolean).
    pub const TABS_KEEP: u16 = AT + 17;
    /// Strips of one group (text) take each other's tabs.
    pub const TABS_GROUP: u16 = AT + 18;
    /// Asked before a tab closes, given its word: false keeps it (a
    /// [`PayloadFn`](crate::native::areas::events::PayloadFn), its place zero).
    pub const TABS_ON_CLOSE: u16 = AT + 19;
    /// Told a tab went to another strip of its group: a
    /// [`MovedFn`](crate::native::areas::controls::MovedFn).
    pub const TABS_ON_MOVE: u16 = AT + 20;
    /// Told a tab was released outside every window, and where: true
    /// takes it off the strip (a [`PayloadFn`](crate::native::areas::events::PayloadFn)).
    pub const TABS_ON_TEAR_OFF: u16 = AT + 21;
}

/// What a tab shows and whether it closes, given its word: written to
/// `out` (`zgx-c`'s `zgx_tab_label`), the function run in an effect.
#[doc(hidden)]
pub type TabLabelFn = unsafe extern "C" fn(
    data: *mut std::ffi::c_void,
    user: *mut std::ffi::c_void,
    word: u64,
    out: *mut TabLabel,
);
/// Told a tab (its word) went to the strip labelled `strip`, lent for the
/// call.
#[doc(hidden)]
pub type MovedFn = unsafe extern "C" fn(
    data: *mut std::ffi::c_void,
    user: *mut std::ffi::c_void,
    word: u64,
    strip: crate::native::RawStr,
);

/// What a [`TabLabelFn`] wrote.
#[doc(hidden)]
#[derive(Default)]
pub struct TabLabel {
    pub label: String,
    pub closable: bool,
}

/// What a combobox lists: `out` given each item (`zgx-c`'s `zgx_combo_item`),
/// the function run in an effect, so the states it reads are followed.
#[doc(hidden)]
pub type ItemsFn = unsafe extern "C" fn(
    data: *mut std::ffi::c_void,
    user: *mut std::ffi::c_void,
    out: *mut ComboItems,
);

/// The items an [`ItemsFn`] lists.
#[doc(hidden)]
#[derive(Default)]
pub struct ComboItems(#[cfg(feature = "components")] Vec<zgx_components::ComboItem>);
impl ComboItems {
    /// Lists an item: what choosing it sets, what it shows, and a detail
    /// after it.
    pub fn push(&mut self, value: &str, label: &str, detail: Option<&str>) {
        #[cfg(feature = "components")]
        {
            let mut item = zgx_components::ComboItem::new(value, label);
            item.detail = detail.map(str::to_owned);
            self.0.push(item);
        }
        #[cfg(not(feature = "components"))]
        let _ = (value, label, detail);
    }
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
    /// Each text option's label (its text, unless given) and whether it is
    /// shown but not chosen.
    labels: Vec<(Option<String>, bool)>,
    placeholder: String,
    text: Option<RawProp>,
    items: Option<Called<ItemsFn>>,
    loading: Option<RawProp>,
    empty: Option<String>,
    list: Option<Signal<Vec<u64>>>,
    tab_label: Option<Called<TabLabelFn>>,
    panel: Option<Called<RowFn>>,
    reorderable: bool,
    keep: bool,
    group: Option<String>,
    on_close: Option<Called<super::events::PayloadFn>>,
    on_move: Option<Called<MovedFn>>,
    on_tear_off: Option<Called<super::events::PayloadFn>>,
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
            // A text state given as an input's (`ui.value(s)` of a `Str`).
            crate::native::extra::INPUT_VALUE if p.tag == tag::STATE_STR => r.value = Some(*p),
            extra::MIXED if p.tag == tag::STATE_BOOL => r.mixed = Some(*p),
            extra::VALUE_MIN => r.min = number(p),
            extra::VALUE_MAX => r.max = number(p),
            extra::STEP => r.step = number(p),
            extra::DECIMALS => r.decimals = number(p),
            extra::OPTION => match p.tag {
                tag::NUM => r.numbers.push(f64::from_bits(p.a)),
                // SAFETY: the caller's.
                tag::STR => {
                    r.texts.push(unsafe { str_of(p) }.to_string());
                    r.labels.push((None, false));
                }
                _ => {}
            },
            // SAFETY (each): the caller's: a list state, or a function of
            // the type its property says.
            extra::TABS_ITEMS if p.a != 0 => r.list = Some(unsafe { held::<Vec<u64>>(p.a) }),
            extra::TABS_LABEL if p.tag == tag::FN && p.a != 0 => {
                r.tab_label = Some(called(
                    unsafe { std::mem::transmute::<usize, TabLabelFn>(p.a as usize) },
                    p,
                ));
            }
            extra::TABS_PANEL if p.tag == tag::FN && p.a != 0 => {
                r.panel = Some(called(
                    unsafe { std::mem::transmute::<usize, RowFn>(p.a as usize) },
                    p,
                ));
            }
            extra::TABS_ON_CLOSE if p.tag == tag::FN && p.a != 0 => {
                r.on_close = Some(called(
                    unsafe { std::mem::transmute::<usize, super::events::PayloadFn>(p.a as usize) },
                    p,
                ));
            }
            extra::TABS_ON_MOVE if p.tag == tag::FN && p.a != 0 => {
                r.on_move = Some(called(
                    unsafe { std::mem::transmute::<usize, MovedFn>(p.a as usize) },
                    p,
                ));
            }
            extra::TABS_ON_TEAR_OFF if p.tag == tag::FN && p.a != 0 => {
                r.on_tear_off = Some(called(
                    unsafe { std::mem::transmute::<usize, super::events::PayloadFn>(p.a as usize) },
                    p,
                ));
            }
            extra::TABS_REORDERABLE => r.reorderable = p.tag == tag::BOOL && p.word != 0,
            extra::TABS_KEEP => r.keep = p.tag == tag::BOOL && p.word != 0,
            extra::TABS_GROUP if p.tag == tag::STR => r.group = Some(unsafe { str_of(p) }.into()),
            extra::COMBO_TEXT => r.text = Some(*p),
            extra::COMBO_LOADING => r.loading = Some(*p),
            // SAFETY: the caller's.
            extra::COMBO_EMPTY if p.tag == tag::STR => r.empty = Some(unsafe { str_of(p) }.into()),
            extra::COMBO_ITEMS if p.tag == tag::FN && p.a != 0 => {
                // SAFETY: a function of this type, the caller's.
                let f = unsafe { std::mem::transmute::<usize, ItemsFn>(p.a as usize) };
                r.items = Some(called(f, p));
            }
            extra::OPTION_LABEL if p.tag == tag::STR => {
                if let Some(last) = r.labels.last_mut() {
                    // SAFETY: the caller's.
                    *last = (Some(unsafe { str_of(p) }.to_string()), p.c & 1 != 0);
                }
            }
            // SAFETY: the caller's.
            crate::native::extra::PLACEHOLDER if p.tag == tag::STR => {
                r.placeholder = unsafe { str_of(p) }.to_string();
            }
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
    use zgx_components::{
        ComboboxOptions, SelectOption, StepperOptions, combobox, disclosure, segmented, select,
        separator, stepper,
    };
    if raw.kind == kind::TABS {
        // SAFETY: the caller's.
        return unsafe { tabs(r) }.map(|view| Made {
            view,
            kids_made: false,
        });
    }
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
        kind::SELECT => {
            // SAFETY: the caller's.
            let value = unsafe { state::<String>(r.value, tag::STATE_STR) }?;
            let options = r
                .texts
                .into_iter()
                .zip(r.labels)
                .map(|(value, (label, disabled))| {
                    let label = label.unwrap_or_else(|| value.clone());
                    let option = SelectOption::new(value, label);
                    if disabled { option.disabled() } else { option }
                })
                .collect();
            select(r.label, value, options, r.placeholder)
        }
        kind::COMBOBOX => {
            // SAFETY (each): the caller's.
            let text = unsafe { state::<String>(r.text, tag::STATE_STR) }?;
            let value = unsafe { state::<String>(r.value, tag::STATE_STR) }?;
            let loading = unsafe { state::<bool>(r.loading, tag::STATE_BOOL) };
            let (f, data, user) = r.items?;
            let (label, empty) = (r.label, r.empty);
            component(move |cx| {
                let value = bridged(
                    cx,
                    value,
                    |v| (!v.is_empty()).then(|| v.clone()),
                    |v| v.clone().unwrap_or_default(),
                );
                // The app's list, followed: never written here.
                let items = cx.runtime().signal(Vec::new());
                let into = items.clone();
                cx.retain(cx.runtime().effect(move || {
                    let mut out = ComboItems::default();
                    // SAFETY: the caller's: the function lives as long as
                    // the view.
                    unsafe { f(data, user, &mut out) };
                    if into.with_untracked(|now| *now != out.0) {
                        into.set(out.0);
                    }
                }));
                let mut options = ComboboxOptions {
                    loading,
                    ..ComboboxOptions::default()
                };
                if let Some(empty) = empty {
                    options.empty = empty;
                }
                combobox(label, text, value, items, options)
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
/// A strip of tabs and its chosen panel (`kind::TABS`).
///
/// # Safety
/// As [`crate::native::build`]'s: each function lives as long as the view.
#[cfg(feature = "components")]
unsafe fn tabs(r: Read) -> Option<View> {
    use crate::native::{RawTree, build_row};
    use std::rc::Rc;
    use zgx::compose::component;
    use zgx_components::{Tab, TabsMore, TabsOptions, tabs_with};
    // SAFETY: the caller's.
    let chosen = unsafe { state::<i64>(r.value, tag::STATE_INT) }?;
    let list = r.list?;
    let (label_of, data, user) = r.tab_label?;
    let (panel_of, panel_data, panel_user) = r.panel?;
    let at = super::events::RawDrag::default();
    let options = TabsOptions {
        reorderable: r.reorderable,
        on_close: r.on_close.map(|(f, data, user)| {
            // SAFETY: the caller's.
            Rc::new(move |id: &str| unsafe { f(data, user, word(id), &at) })
                as zgx_components::CloseTab
        }),
    };
    let mut more = TabsMore::default();
    more.keep = r.keep;
    more.group = r.group;
    more.on_move = r.on_move.map(|(f, data, user)| {
        Rc::new(move |id: &str, strip: &str| {
            let strip = crate::native::RawStr {
                at: strip.as_ptr(),
                len: strip.len(),
            };
            // SAFETY: the caller's.
            unsafe { f(data, user, word(id), strip) }
        }) as zgx_components::MoveTab
    });
    more.on_tear_off = r.on_tear_off.map(|(f, data, user)| {
        Rc::new(move |id: &str, e: &zgx::input::DragEvent| {
            let at = super::events::RawDrag {
                x: e.x,
                y: e.y,
                grab_x: e.grab_x,
                grab_y: e.grab_y,
                ..super::events::RawDrag::default()
            };
            // SAFETY: the caller's.
            unsafe { f(data, user, word(id), &at) }
        }) as zgx_components::TearOffTab
    });
    let label = r.label;
    Some(component(move |cx| {
        // The strip's tabs, followed as the words and their labels change,
        // and written back as tabs close and move.
        let items = bridged(
            cx,
            list,
            move |words: &Vec<u64>| {
                words
                    .iter()
                    .map(|&w| {
                        let mut out = TabLabel::default();
                        // SAFETY: the caller's.
                        unsafe { label_of(data, user, w, &mut out) };
                        let tab = Tab::new(w.to_string(), out.label);
                        if out.closable { tab.closable() } else { tab }
                    })
                    .collect::<Vec<_>>()
            },
            |tabs: &Vec<Tab>| tabs.iter().map(|t| word(&t.id)).collect(),
        );
        let selected = bridged(
            cx,
            chosen,
            |w| (*w as u64).to_string(),
            |id| word(id) as i64,
        );
        tabs_with(label, items, selected, options, more, move |id, _| {
            let mut out = RawTree::EMPTY;
            // SAFETY: the caller's: a whole tree written, or none.
            unsafe {
                panel_of(panel_data, panel_user, word(&id), &mut out);
                build_row(&out)
            }
        })
    }))
}
/// A tab's word, from its id.
#[cfg(feature = "components")]
fn word(id: &str) -> u64 {
    id.parse().unwrap_or(0)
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
