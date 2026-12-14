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

/// This area's entry points, reached once it is enabled.
static ENTRY: super::Entry = super::Entry::new(made::<false>, made::<true>, apply);

/// Makes this area's kinds and properties work (zgx-c's `zgx_area_controls`):
/// an app that never enables it doesn't link it.
#[doc(hidden)]
pub fn enable() {
    super::enable(AREA_NUMBER, &ENTRY);
}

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
        ("ACCORDION", kind::ACCORDION),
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
        ("ON_CHANGE", extra::ON_CHANGE),
        ("FIELD", extra::FIELD),
        ("ARIA_ROLE", extra::ARIA_ROLE),
        ("HEADING", extra::HEADING),
        ("LEVEL", extra::LEVEL),
        ("SELECTED", extra::SELECTED),
        ("EXPANDED", extra::EXPANDED),
        ("PRESSED", extra::PRESSED),
        ("RADIO_ITEM", extra::RADIO_ITEM),
        ("LIVE", extra::LIVE),
        ("DESCRIPTION", extra::DESCRIPTION),
        ("ERROR", extra::ERROR),
        ("HIDDEN", extra::HIDDEN),
        ("MODAL", extra::MODAL),
        ("VALUE_TEXT", extra::VALUE_TEXT),
        ("ARIA_LABEL", extra::ARIA_LABEL),
        ("ACTIVE_DESCENDANT", extra::ACTIVE_DESCENDANT),
        ("NUMERIC", extra::NUMERIC),
        ("ADJUST", extra::ADJUST),
        ("ADJUST_KEYS", extra::ADJUST_KEYS),
        ("SELECT_OPTIONS", extra::SELECT_OPTIONS),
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
    /// Sections, one open at most, each an `OPTION` (its title) and the
    /// `CONTENT` after it (made as it opens): `VALUE` a whole-number state,
    /// the open one's place (from 0), or -1.
    pub const ACCORDION: u16 = AT + 12;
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
    /// Controlled, as React's controls are: a change the person makes goes
    /// to this [`ChangedFn`](crate::native::areas::controls::ChangedFn)
    /// instead of `VALUE`, which the control shows again until the app
    /// changes it (`VALUE` then a computed one, or a state the app sets).
    /// On a checkbox, slider, radio button, segmented control, stepper or
    /// select.
    pub const ON_CHANGE: u16 = AT + 22;
    /// A form's field (`tag::INDEX`, `a` a
    /// [`RawFormField`](crate::native::areas::controls::RawFormField)):
    /// its value bound unless one is given, its `touched` set as the
    /// control loses focus, its error said, its ref held, and Enter in a
    /// one-line input submitting, after the node's own key handler (one
    /// that takes the key stops it). On an input, a checkbox, slider,
    /// segmented control, stepper, select or combobox.
    pub const FIELD: u16 = AT + 23;

    // What assistive technology hears of any node (a script's `role`,
    // `heading`, `selected` ...; its `checked` is overlays' `CHECKED`): a
    // boolean (`tag::BOOL`) or a boolean state; text or a text state; a
    // number or a whole-number state.
    /// Its role, by ARIA's name (text: "button", "tab", "listbox" ...):
    /// what assistive technology takes it for (`crate::native::extra::ROLE`
    /// is what selectors match).
    pub const ARIA_ROLE: u16 = AT + 24;
    /// A section title of this level, 1 to 6 (a number).
    pub const HEADING: u16 = AT + 25;
    /// Its level in a tree or outline (a number or a whole-number state).
    pub const LEVEL: u16 = AT + 26;
    pub const SELECTED: u16 = AT + 27;
    pub const EXPANDED: u16 = AT + 28;
    pub const PRESSED: u16 = AT + 29;
    /// A checked item is one of a group (a boolean).
    pub const RADIO_ITEM: u16 = AT + 30;
    /// Changes to its text are announced: 1 politely, 2 at once (a number).
    pub const LIVE: u16 = AT + 31;
    /// Read after its name, as a hint.
    pub const DESCRIPTION: u16 = AT + 32;
    /// What is wrong with its value; empty while fine.
    pub const ERROR: u16 = AT + 33;
    /// Left out of the accessibility tree, with what it holds (a boolean).
    pub const HIDDEN: u16 = AT + 34;
    /// Read alone while it shows (a boolean).
    pub const MODAL: u16 = AT + 35;
    /// What its value reads as ("High", "40%").
    pub const VALUE_TEXT: u16 = AT + 36;
    /// Its name to assistive technology: text, or a text state, followed
    /// (`extra::LABEL` names a control, an input, and what selectors match).
    pub const ARIA_LABEL: u16 = AT + 37;
    /// The id of the descendant that has the focus in its place (a text
    /// state, empty for none): a list's highlighted row.
    pub const ACTIVE_DESCENDANT: u16 = AT + 38;
    /// A value in `VALUE_MIN..=VALUE_MAX`: a number state.
    pub const NUMERIC: u16 = AT + 39;
    /// What moves its value by `STEP` (a
    /// [`ChangedFn`](crate::native::areas::controls::ChangedFn), given
    /// the value asked for): assistive technology's increment and decrement.
    pub const ADJUST: u16 = AT + 40;
    /// The arrow keys, Page Up and Down, Home and End move it too (a
    /// boolean).
    pub const ADJUST_KEYS: u16 = AT + 41;
    /// A select's options, as they change (relabelled, added, removed): a
    /// [`SelectFn`](crate::native::areas::controls::SelectFn), run again as
    /// the states it reads change. In place of its `OPTION`s.
    pub const SELECT_OPTIONS: u16 = AT + 42;
}

/// What a select lists now: `out` given each option (`zgx-c`'s
/// `zgx_select_option`), the function run in an effect.
#[doc(hidden)]
pub type SelectFn = unsafe extern "C" fn(
    data: *mut std::ffi::c_void,
    user: *mut std::ffi::c_void,
    out: *mut SelectItems,
);
/// The options a [`SelectFn`] lists.
#[doc(hidden)]
#[derive(Default)]
pub struct SelectItems(#[cfg(feature = "components")] Vec<zgx_components::SelectOption>);
impl SelectItems {
    /// Lists an option: its value, what it shows, and whether it is shown
    /// but not chosen.
    pub fn push(&mut self, value: &str, label: &str, disabled: bool) {
        #[cfg(feature = "components")]
        {
            let option = zgx_components::SelectOption::new(value, label);
            self.0
                .push(if disabled { option.disabled() } else { option });
        }
        #[cfg(not(feature = "components"))]
        let _ = (value, label, disabled);
    }
}

/// A form's field, as the form keeps it (as long as the form, so through
/// every build that shows it): its value (a state of `value_tag`'s type),
/// whether it has been left (a boolean state), its error (a text state,
/// empty for none), its ref (`reactive`'s, or null), and what submits the
/// form (with `data` and `user`).
#[doc(hidden)]
#[repr(C)]
pub struct RawFormField {
    pub value_tag: u8,
    pub value: *const std::ffi::c_void,
    pub touched: *const std::ffi::c_void,
    pub error: *const std::ffi::c_void,
    pub r#ref: *const std::ffi::c_void,
    pub submit: Option<crate::native::Callback>,
    pub data: *mut std::ffi::c_void,
    pub user: *mut std::ffi::c_void,
}

/// A controlled control's change (`extra::ON_CHANGE`): a number (a
/// checkbox's 1 or 0, a slider's, a stepper's, a radio button's or a
/// segmented control's choice), or text (a select's), lent for the call.
#[doc(hidden)]
pub type ChangedFn = unsafe extern "C" fn(
    data: *mut std::ffi::c_void,
    user: *mut std::ffi::c_void,
    number: f64,
    text: crate::native::RawStr,
);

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
    /// Each option's label (its text or number, unless given) and whether
    /// it is shown but not chosen: a control's options are all texts or all
    /// numbers.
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
    on_change: Option<Called<ChangedFn>>,
    /// What a controlled control shows in place of `value`'s state: a
    /// `Signal` of its type (`controlled`).
    shown: Option<Box<dyn std::any::Any>>,
    content: Option<Called<RowFn>>,
    /// Each `CONTENT` in order: an accordion's sections', its `texts`
    /// their titles.
    contents: Vec<Called<RowFn>>,
    select_options: Option<Called<SelectFn>>,
    vertical: bool,
}

/// # Safety
/// As [`crate::native::build`]'s.
unsafe fn read(own: &[RawProp]) -> Read {
    let mut r = Read::default();
    let mut field_value = None;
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
                tag::NUM => {
                    r.numbers.push(f64::from_bits(p.a));
                    r.labels.push((None, false));
                }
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
            extra::FIELD if p.tag == tag::INDEX && p.a != 0 => {
                // SAFETY: the caller's: a field, live as long as the view.
                let field = unsafe { &*(p.a as usize as *const RawFormField) };
                field_value = Some(RawProp {
                    prop: extra::VALUE,
                    tag: field.value_tag,
                    slot: 0,
                    word: 0,
                    a: field.value as usize as u64,
                    b: 0,
                    c: 0,
                });
            }
            extra::SELECT_OPTIONS if p.tag == tag::FN && p.a != 0 => {
                r.select_options = Some(called(
                    unsafe { std::mem::transmute::<usize, SelectFn>(p.a as usize) },
                    p,
                ));
            }
            extra::ON_CHANGE if p.tag == tag::FN && p.a != 0 => {
                r.on_change = Some(called(
                    unsafe { std::mem::transmute::<usize, ChangedFn>(p.a as usize) },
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
                r.contents.push(called(f, p));
            }
            super::containers::extra::SPLIT_VERTICAL => {
                r.vertical = p.tag == tag::BOOL && p.word != 0
            }
            _ => {}
        }
    }
    // A value given wins over the field's.
    r.value = r.value.or(field_value);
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

impl Read {
    /// The state a control shows: what it controls (`shown`), or `value`'s
    /// if it is one of `want`'s tag.
    ///
    /// # Safety
    /// As [`crate::native::build`]'s.
    unsafe fn value_of<T: 'static>(&self, want: u8) -> Option<Signal<T>> {
        match &self.shown {
            Some(shown) => shown.downcast_ref::<Signal<T>>().cloned(),
            // SAFETY: the caller's.
            None => unsafe { state(self.value, want) },
        }
    }
}

/// The kinds `extra::ON_CHANGE` controls.
const CONTROLLED: [u16; 6] = [
    kind::CHECKBOX,
    kind::SLIDER,
    kind::RADIO,
    kind::SEGMENTED,
    kind::STEPPER,
    kind::SELECT,
];

/// What a controlled control shows (`p`'s state, a `Signal` of its type):
/// the state's value, kept as it changes; a change the control writes goes
/// to `change`, and the control shows the state's value again.
///
/// # Safety
/// `p` is a state of the type its tag says, and `change` a function, each
/// live as long as the view.
unsafe fn controlled(
    cx: &mut zgx::compose::Context,
    p: RawProp,
    (f, data, user): Called<ChangedFn>,
) -> Option<Box<dyn std::any::Any>> {
    let tell = move |number: f64, text: &str| {
        let text = crate::native::RawStr {
            at: text.as_ptr(),
            len: text.len(),
        };
        // SAFETY: the caller's.
        unsafe { f(data, user, number, text) }
    };
    // SAFETY (each `held`): the caller's.
    Some(match p.tag {
        tag::STATE_BOOL => Box::new(mirror(cx, unsafe { held::<bool>(p.a) }, move |v| {
            tell(f64::from(u8::from(*v)), "")
        })),
        tag::STATE_INT => Box::new(mirror(cx, unsafe { held::<i64>(p.a) }, move |v| {
            tell(*v as f64, "")
        })),
        tag::STATE_NUM => Box::new(mirror(cx, unsafe { held::<f64>(p.a) }, move |v| {
            tell(*v, "")
        })),
        tag::STATE_F32 => Box::new(mirror(cx, unsafe { held::<f32>(p.a) }, move |v| {
            tell(f64::from(*v), "")
        })),
        tag::STATE_STR => Box::new(mirror(cx, unsafe { held::<String>(p.a) }, move |v| {
            tell(0., v)
        })),
        _ => return None,
    })
}

/// A state showing `value`, kept as it changes: one the control writes is
/// told to `tell`, and `value`'s shown again (the app's change, once it
/// makes one, shows through `value`), as node.rs's `controlled` does a
/// script's.
fn mirror<T: Clone + PartialEq + 'static>(
    cx: &mut zgx::compose::Context,
    value: Signal<T>,
    tell: impl Fn(&T) + 'static,
) -> Signal<T> {
    use std::{cell::RefCell, rc::Rc};
    let runtime = cx.runtime();
    let shown = runtime.signal(value.with_untracked(T::clone));
    let last = Rc::new(RefCell::new(value.with_untracked(T::clone)));
    let showing = {
        let (shown, last) = (shown.clone(), last.clone());
        runtime.effect_now(move || {
            let now = value.with(T::clone);
            *last.borrow_mut() = now.clone();
            shown.set(now);
        })
    };
    let changing = {
        let (shown, untracked) = (shown.clone(), runtime.clone());
        runtime.effect_now(move || {
            let now = shown.with(T::clone);
            let was = last.borrow().clone();
            if now == was {
                return;
            }
            untracked.untracked(|| {
                tell(&now);
                shown.set(was);
            });
        })
    };
    cx.retain((showing, changing));
    shown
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
    let mut r = unsafe { read(own) };
    if let Some(change) = r.on_change.take()
        && let Some(value) = r.value
        && CONTROLLED.contains(&raw.kind)
    {
        let kind = raw.kind;
        let view = zgx::compose::component(move |cx| {
            let mut r = r;
            // SAFETY: the caller's: the state and function live as long
            // as the view.
            r.shown = unsafe { controlled(cx, value, change) };
            // SAFETY: the caller's.
            unsafe { kind_made::<COMPOSED>(None, kind, r) }
                .map_or_else(zgx::compose::div, |made| made.view)
        });
        return Some(Made {
            view,
            kids_made: false,
        });
    }
    // SAFETY: the caller's.
    unsafe { kind_made::<COMPOSED>(Some((tree, at, raw)), raw.kind, r) }
}

/// The view of a node of `kind`, from what it reads (`node`: where it is,
/// for a kind that makes its children; none made here).
///
/// # Safety
/// As [`crate::native::build`]'s.
unsafe fn kind_made<const COMPOSED: bool>(
    node: Option<(&Tree, usize, &RawNode)>,
    kind: u16,
    r: Read,
) -> Option<Made> {
    let mut kids_made = false;
    let view = match kind {
        // SAFETY (each `state`): the caller's.
        kind::CHECKBOX => {
            let value = unsafe { r.value_of::<bool>(tag::STATE_BOOL) }?;
            let view = checkbox(r.label, value);
            match unsafe { state::<bool>(r.mixed, tag::STATE_BOOL) } {
                Some(mixed) => view.mixed(mixed),
                None => view,
            }
        }
        kind::SLIDER => {
            // An `F32`, or a number state (a form's number field).
            let value = match unsafe { r.value_of::<f32>(tag::STATE_F32) } {
                Some(value) => Ok(value),
                None => Err(unsafe { r.value_of::<f64>(tag::STATE_NUM) }?),
            };
            let (min, max) = (r.min.unwrap_or(0.) as f32, r.max.unwrap_or(1.) as f32);
            if !(min.is_finite() && max.is_finite() && min < max) {
                return None;
            }
            let (label, step) = (r.label, r.step.map(|s| s as f32));
            let made = move |value: Signal<f32>| {
                let view = slider(label, value, min..=max);
                match step {
                    Some(step) if step.is_finite() && step > 0. => view.step(step),
                    _ => view,
                }
            };
            match value {
                Ok(value) => made(value),
                Err(number) => zgx::compose::component(move |cx| {
                    made(bridged(cx, number, |v| *v as f32, |v| f64::from(*v)))
                }),
            }
        }
        kind::PROGRESS => {
            let value = unsafe { r.value_of::<f32>(tag::STATE_F32) }?;
            progress(r.label, value)
        }
        kind::RADIO => {
            let selected = unsafe { r.value_of::<i64>(tag::STATE_INT) }?;
            radio(
                r.label,
                selected,
                r.numbers.first().copied().unwrap_or(0.) as i64,
            )
        }
        kind::RADIO_GROUP => radio_group(r.label),
        // SAFETY: the caller's.
        _ => {
            let made = unsafe { library::<COMPOSED>(node, kind, r) }?;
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
    node: Option<(&Tree, usize, &RawNode)>,
    kind: u16,
    r: Read,
) -> Option<Made> {
    use crate::native::{RawTree, build_row};
    use zgx::compose::component;
    use zgx_components::{
        ComboboxOptions, SelectOption, StepperOptions, accordion, combobox, disclosure, segmented,
        select, select_live, separator, stepper,
    };
    if kind == kind::TABS {
        // SAFETY: the caller's.
        return unsafe { tabs(r) }.map(|view| Made {
            view,
            kids_made: false,
        });
    }
    let view = match kind {
        kind::SEPARATOR => separator(r.vertical),
        kind::SEGMENTED => {
            // SAFETY (each): the caller's.
            if let Some(value) = unsafe { r.value_of::<String>(tag::STATE_STR) } {
                // Chosen by value, as Luau's: each option's text its value,
                // its label (the value, if none) what it shows. A text none
                // of them is (an app's, a form field's): none chosen, the
                // text kept.
                let shown: Vec<String> = (r.texts.iter().zip(r.labels))
                    .map(|(value, (label, _))| label.unwrap_or_else(|| value.clone()))
                    .collect();
                let (label, values) = (r.label, std::rc::Rc::new(r.texts));
                return Some(Made {
                    view: component(move |cx| {
                        let (back, kept) = (values.clone(), value.clone());
                        let selected = bridged(
                            cx,
                            value,
                            move |v| values.iter().position(|o| o == v).unwrap_or(usize::MAX),
                            move |i| {
                                back.get(*i)
                                    .cloned()
                                    .unwrap_or_else(|| kept.with_untracked(Clone::clone))
                            },
                        );
                        segmented(label, selected, shown)
                    }),
                    kids_made: false,
                });
            }
            let value = unsafe { r.value_of::<i64>(tag::STATE_INT) }?;
            let (label, options) = (r.label, r.texts);
            component(move |cx| {
                let selected = bridged(cx, value, |v| (*v).max(0) as usize, |i| *i as i64);
                segmented(label, selected, options)
            })
        }
        kind::SELECT => {
            // SAFETY (each): the caller's.
            let Some(value) = (unsafe { r.value_of::<String>(tag::STATE_STR) }) else {
                // Chosen by number, as Luau's by any value: each option's
                // number its value, its label (the number, if none) what it
                // shows.
                let value = unsafe { r.value_of::<i64>(tag::STATE_INT) }?;
                let options: Vec<SelectOption> = (r.numbers.iter().zip(r.labels))
                    .map(|(n, (label, disabled))| {
                        let value = (*n as i64).to_string();
                        let label = label.unwrap_or_else(|| value.clone());
                        let option = SelectOption::new(value, label);
                        if disabled { option.disabled() } else { option }
                    })
                    .collect();
                let (label, placeholder) = (r.label, r.placeholder);
                return Some(Made {
                    view: component(move |cx| {
                        let value = bridged(cx, value, i64::to_string, |v: &String| {
                            v.parse().unwrap_or(0)
                        });
                        select(label, value, options, placeholder)
                    }),
                    kids_made: false,
                });
            };
            if let Some((f, data, user)) = r.select_options {
                let (label, placeholder) = (r.label, r.placeholder);
                return Some(Made {
                    view: component(move |cx| {
                        // The app's options, followed: never written here.
                        let options = cx.runtime().signal(Vec::new());
                        let into = options.clone();
                        cx.retain(cx.runtime().effect(move || {
                            let mut out = SelectItems::default();
                            // SAFETY: the caller's: the function lives as
                            // long as the view.
                            unsafe { f(data, user, &mut out) };
                            if into.with_untracked(|now| *now != out.0) {
                                into.set(out.0);
                            }
                        }));
                        select_live(label, value, options, placeholder)
                    }),
                    kids_made: false,
                });
            }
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
            let value = unsafe { r.value_of::<String>(tag::STATE_STR) }?;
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
        kind::ACCORDION => {
            // SAFETY: the caller's.
            let open = unsafe { r.value_of::<i64>(tag::STATE_INT) }?;
            let sections: Vec<(String, std::rc::Rc<dyn Fn() -> View>)> = r
                .texts
                .into_iter()
                .zip(r.contents)
                .map(|(title, (f, data, user))| {
                    let content = move || {
                        let mut out = RawTree::EMPTY;
                        // SAFETY: the caller's: a whole tree written, or
                        // none; the function lives as long as the view.
                        unsafe {
                            f(data, user, 0, &mut out);
                            build_row(&out)
                        }
                    };
                    (
                        title,
                        std::rc::Rc::new(content) as std::rc::Rc<dyn Fn() -> View>,
                    )
                })
                .collect();
            component(move |cx| {
                let open = bridged(
                    cx,
                    open,
                    |i| usize::try_from(*i).ok(),
                    |i| i.map_or(-1, |i| i as i64),
                );
                accordion(open, sections)
            })
        }
        kind::STEPPER => {
            // SAFETY: the caller's.
            let value = unsafe { r.value_of::<f64>(tag::STATE_NUM) }?;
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
            let open = unsafe { r.value_of::<bool>(tag::STATE_BOOL) }?;
            let (tree, at, raw) = node?;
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
    let chosen = unsafe { r.value_of::<i64>(tag::STATE_INT) }?;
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
    _node: Option<(&Tree, usize, &RawNode)>,
    _kind: u16,
    _r: Read,
) -> Option<Made> {
    None
}

/// `view` given this area's properties among its node's (`own`): each is
/// read by its kind.
///
/// # Safety
/// As [`crate::native::build`]'s.
pub(super) unsafe fn apply(mut view: View, own: &[RawProp], kind: u16) -> View {
    if own
        .iter()
        .any(|p| (extra::ARIA_ROLE..=extra::ADJUST_KEYS).contains(&p.prop))
    {
        // SAFETY: the caller's.
        view = unsafe { accessible(view, own) };
    }
    match own
        .iter()
        .find(|p| p.prop == extra::FIELD && p.tag == tag::INDEX && p.a != 0)
    {
        // SAFETY: the caller's.
        Some(p) => unsafe { field(view, own, kind, &*(p.a as usize as *const RawFormField)) },
        None => view,
    }
}

/// A boolean property's value, followed: fixed, or a boolean state's.
///
/// # Safety
/// As [`crate::native::build`]'s.
unsafe fn flag_of(p: &RawProp) -> Option<Box<dyn FnMut() -> bool>> {
    match p.tag {
        tag::BOOL => {
            let on = p.word != 0;
            Some(Box::new(move || on))
        }
        // SAFETY: the caller's.
        tag::STATE_BOOL if p.a != 0 => {
            let on = unsafe { held::<bool>(p.a) };
            Some(Box::new(move || on.get()))
        }
        _ => None,
    }
}
/// A text property's value, followed: fixed, or a text state's.
///
/// # Safety
/// As [`crate::native::build`]'s.
unsafe fn text_of(p: &RawProp) -> Option<Box<dyn FnMut() -> String>> {
    match p.tag {
        tag::STR => {
            // SAFETY: the caller's.
            let text = unsafe { str_of(p) }.to_owned();
            Some(Box::new(move || text.clone()))
        }
        // SAFETY: the caller's.
        tag::STATE_STR if p.a != 0 => {
            let text = unsafe { held::<String>(p.a) };
            Some(Box::new(move || text.get()))
        }
        _ => None,
    }
}

/// What assistive technology hears of `view` (`extra::ARIA_ROLE..`), as
/// lower.rs gives a script's node its `role`, `heading`, `selected` ...
///
/// # Safety
/// As [`crate::native::build`]'s.
#[cold]
#[inline(never)]
unsafe fn accessible(mut view: View, own: &[RawProp]) -> View {
    use zgx::semantics::Live;
    let number = |p: &RawProp| (p.tag == tag::NUM).then(|| f64::from_bits(p.a));
    let (mut min, mut max, mut step) = (None, None, None);
    let (mut numeric, mut adjust, mut keys) = (None, None, false);
    // SAFETY (each `flag_of`, `text_of`, `held`): the caller's.
    for p in own {
        match p.prop {
            extra::ARIA_ROLE if p.tag == tag::STR => {
                if let Some(role) = crate::node::a11y_role(unsafe { str_of(p) }) {
                    view = view.role(role);
                }
            }
            extra::HEADING => {
                if let Some(level) = number(p).filter(|l| *l >= 1.) {
                    view = view.heading(level.min(6.) as usize);
                }
            }
            extra::LEVEL => match p.tag {
                tag::NUM => view = view.level(f64::from_bits(p.a).clamp(1., 255.) as usize),
                tag::STATE_INT if p.a != 0 => {
                    let level = unsafe { held::<i64>(p.a) };
                    view = view.level_when(move || level.get().clamp(1, 255) as usize);
                }
                _ => {}
            },
            extra::SELECTED => {
                if let Some(f) = unsafe { flag_of(p) } {
                    view = view.selected_when(f);
                }
            }
            extra::EXPANDED => {
                if let Some(f) = unsafe { flag_of(p) } {
                    view = view.expanded_when(f);
                }
            }
            extra::PRESSED => {
                if let Some(f) = unsafe { flag_of(p) } {
                    view = view.pressed_when(f);
                }
            }
            extra::RADIO_ITEM if p.tag == tag::BOOL && p.word != 0 => view = view.radio_item(),
            extra::LIVE => match number(p) {
                Some(1.) => view = view.live(Live::Polite),
                Some(2.) => view = view.live(Live::Assertive),
                _ => {}
            },
            extra::DESCRIPTION => match p.tag {
                tag::STR => view = view.accessible_description(unsafe { str_of(p) }),
                _ => {
                    if let Some(f) = unsafe { text_of(p) } {
                        view = view.description_when(f);
                    }
                }
            },
            extra::ERROR => {
                if let Some(mut f) = unsafe { text_of(p) } {
                    view = view.error_when(move || Some(f()).filter(|e| !e.is_empty()));
                }
            }
            extra::HIDDEN if p.tag == tag::BOOL && p.word != 0 => view = view.accessible_hidden(),
            extra::MODAL if p.tag == tag::BOOL && p.word != 0 => view = view.accessible_modal(),
            extra::VALUE_TEXT => {
                if let Some(f) = unsafe { text_of(p) } {
                    view = view.value_when(f);
                }
            }
            extra::ARIA_LABEL => {
                if let Some(f) = unsafe { text_of(p) } {
                    view = view.accessible_label_when(f);
                }
            }
            extra::ACTIVE_DESCENDANT if p.tag == tag::STATE_STR && p.a != 0 => {
                let id = unsafe { held::<String>(p.a) };
                view = view
                    .active_descendant(move || id.with(|id| (!id.is_empty()).then(|| id.clone())));
            }
            extra::NUMERIC if p.tag == tag::STATE_NUM && p.a != 0 => {
                numeric = Some(unsafe { held::<f64>(p.a) });
            }
            extra::ADJUST if p.tag == tag::FN && p.a != 0 => {
                let f = unsafe { std::mem::transmute::<usize, ChangedFn>(p.a as usize) };
                adjust = Some(called(f, p));
            }
            extra::ADJUST_KEYS => keys = p.tag == tag::BOOL && p.word != 0,
            extra::VALUE_MIN => min = number(p),
            extra::VALUE_MAX => max = number(p),
            extra::STEP => step = number(p),
            _ => {}
        }
    }
    let (Some(min), Some(max)) = (min, max) else {
        return view;
    };
    if let Some(value) = numeric {
        view = view.numeric_when(min, max, move || value.get());
    }
    if let Some((f, data, user)) = adjust {
        let empty = crate::native::RawStr {
            at: std::ptr::null(),
            len: 0,
        };
        view = view.adjustable(step.unwrap_or((max - min) / 100.), move |next| {
            // SAFETY: the caller's.
            unsafe { f(data, user, next, empty) }
        });
        if keys {
            view = view.adjustable_keys();
        }
    }
    view
}

/// `view` bound to a form's `field` (`extra::FIELD`): left, it is
/// touched; its error said; its ref held; Enter in a one-line input
/// (`kind`) submits, unless the node's own key handler took it.
///
/// # Safety
/// As [`crate::native::build`]'s: `field` lives as long as the view.
#[cold]
#[inline(never)]
unsafe fn field(mut view: View, own: &[RawProp], kind: u16, field: &RawFormField) -> View {
    use zgx::input::{EventPhase, InputEvent, Key};
    let given = |prop: u16| own.iter().any(|p| p.prop == prop);
    // SAFETY (each `held`): the caller's.
    let touched =
        (!field.touched.is_null()).then(|| unsafe { held::<bool>(field.touched as usize as u64) });
    if !field.error.is_null() && !given(extra::ERROR) {
        let error = unsafe { held::<String>(field.error as usize as u64) };
        view = view.error_when(move || error.with(|e| (!e.is_empty()).then(|| e.clone())));
    }
    if !field.r#ref.is_null() && !given(super::reactive::extra::REF) {
        let held_ref = RawProp {
            prop: super::reactive::extra::REF,
            tag: 0,
            slot: 0,
            word: 0,
            a: field.r#ref as usize as u64,
            b: 0,
            c: 0,
        };
        // SAFETY: the caller's: a ref, live as long as the view.
        view = unsafe { super::reactive::apply(view, &[held_ref]) };
    }
    let one_line = kind == crate::native::kind::INPUT
        && !own
            .iter()
            .any(|p| p.prop == crate::native::extra::MULTILINE && p.word != 0);
    let submit = field
        .submit
        .filter(|_| one_line)
        .map(|f| (f, field.data, field.user));
    if touched.is_none() && submit.is_none() {
        return view;
    }
    // After the node's own handlers (the events area's, applied first).
    view.on_event(move |cx| {
        if cx.phase != EventPhase::Target {
            return;
        }
        match &cx.event {
            InputEvent::Blur => {
                if let Some(touched) = &touched {
                    touched.set(true);
                }
            }
            InputEvent::KeyDown { key, modifiers, .. }
                if matches!(key, Key::Enter)
                    && !(modifiers.shift
                        || modifiers.alt
                        || modifiers.control
                        || modifiers.meta)
                    && !cx.default_prevented() =>
            {
                if let Some((f, data, user)) = submit {
                    // SAFETY: the caller's.
                    unsafe { f(data, user) };
                    cx.prevent_default();
                    cx.stop_propagation();
                }
            }
            _ => {}
        }
    })
}
