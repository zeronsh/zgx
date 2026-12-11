//! zgx-components' controls: tree, data grid, calendar, date and time fields, command palette, editor, form, router.
//!
//! Kinds `11 * kind::AREA..`, properties `0xF000 + 11 * 0x100..`: this
//! area's own, so it grows without touching another's.
//!
//! Made as library.rs makes a script's, from what Rust's take: a control's
//! name is its `crate::native::extra::LABEL`, its value a state, both ways
//! (`extra::VALUE`): a date as "2026-10-23", a time as "09:30", an id as
//! itself, each none while empty. A list a state holds (a tree's open ids,
//! a grid's selected rows) is one item a line. Text the app gives back (a
//! cell's, a date's) is read as its function returns it, so it lives as
//! long as the app's next call.
use super::{Area, Made, first_extra, first_kind};
use crate::native::{RawNode, RawProp, SubmitFn, Tree};
use std::ffi::c_void;
use zgx::compose::View;

/// This area's number.
pub const AREA_NUMBER: u16 = 11;

pub(super) const AREA: Area = Area {
    name: "components",
    number: AREA_NUMBER,
    kinds: &[
        ("TREE", kind::TREE),
        ("DATA_GRID", kind::DATA_GRID),
        ("CALENDAR", kind::CALENDAR),
        ("DATE_PICKER", kind::DATE_PICKER),
        ("TIME_FIELD", kind::TIME_FIELD),
        ("COMMAND_PALETTE", kind::COMMAND_PALETTE),
    ],
    extras: &[
        ("COMPONENT_VALUE", extra::VALUE),
        ("TREE_OPEN", extra::OPEN),
        ("TREE_CHILDREN", extra::CHILDREN),
        ("ON_ACTIVATE", extra::ON_ACTIVATE),
        ("ON_OPEN", extra::ON_OPEN),
        ("GRID_COLUMNS", extra::COLUMNS),
        ("GRID_ROWS", extra::ROWS),
        ("GRID_CELL", extra::CELL),
        ("GRID_SORT", extra::SORT),
        ("GRID_SORT_DESCENDING", extra::SORT_DESCENDING),
        ("GRID_COLUMN", extra::COLUMN),
        ("GRID_SELECTION", extra::SELECTION),
        ("ON_EDIT", extra::ON_EDIT),
        ("ON_COLUMNS", extra::ON_COLUMNS),
        ("DATE_MIN", extra::MIN),
        ("DATE_MAX", extra::MAX),
        ("FIRST_WEEKDAY", extra::FIRST_WEEKDAY),
        ("UNAVAILABLE", extra::UNAVAILABLE),
        ("DATE_FORMAT", extra::FORMAT),
        ("HOUR12", extra::HOUR12),
        ("MINUTE_STEP", extra::MINUTE_STEP),
        ("COMMANDS", extra::COMMANDS),
        ("ON_RUN", extra::ON_RUN),
        ("COMPONENT_ON_CHANGE", extra::ON_CHANGE),
    ],
};

/// This area's kinds.
pub mod kind {
    use super::{AREA_NUMBER, first_kind};
    const AT: u16 = first_kind(AREA_NUMBER);
    /// Items as `CHILDREN` gives them, `OPEN` and `VALUE` (the chosen id)
    /// both ways; `ON_ACTIVATE` on Enter or a double click, `ON_OPEN` as an
    /// item first opens.
    pub const TREE: u16 = AT;
    /// `ROWS` rows (a whole-number state) under `COLUMNS`, each cell's text
    /// `CELL`'s; sorted as `SORT` and `SORT_DESCENDING` say (a header sets
    /// them; the app gives its rows in that order), the current cell `VALUE`
    /// (its row, from 0, -1 none) and `COLUMN`, the selected rows
    /// `SELECTION`.
    pub const DATA_GRID: u16 = AT + 1;
    /// A month of days to choose `VALUE` from.
    pub const CALENDAR: u16 = AT + 2;
    /// A button showing `VALUE` that opens a calendar to choose it from.
    pub const DATE_PICKER: u16 = AT + 3;
    /// A time of day in `VALUE`, in hour and minute segments.
    pub const TIME_FIELD: u16 = AT + 4;
    /// `COMMANDS` to search, shown while `VALUE` (a boolean state); Enter
    /// runs `ON_RUN` with the highlighted one's id, after it closes.
    pub const COMMAND_PALETTE: u16 = AT + 5;
}
/// This area's properties.
pub mod extra {
    use super::{AREA_NUMBER, first_extra};
    const AT: u16 = first_extra(AREA_NUMBER);
    /// A component's value, both ways: a text state (a whole-number one for
    /// a grid's current row, a boolean one for a palette's open).
    pub const VALUE: u16 = AT;
    /// A tree's open items' ids, one a line: a text state, both ways.
    pub const OPEN: u16 = AT + 1;
    /// A tree's items: a [`super::TreeChildrenFn`], followed.
    pub const CHILDREN: u16 = AT + 2;
    /// A tree's item (`SubmitFn`, its id) or a grid's row
    /// ([`super::RowFn`]) activated.
    pub const ON_ACTIVATE: u16 = AT + 3;
    /// A tree's item opened the first time: `SubmitFn`, its id.
    pub const ON_OPEN: u16 = AT + 4;
    /// A grid's columns: `tag::INDEX`, `a` [`super::RawGridColumn`]s, `b`
    /// how many, read as it is built.
    pub const COLUMNS: u16 = AT + 5;
    /// How many rows: a whole-number state.
    pub const ROWS: u16 = AT + 6;
    /// A cell's text: a [`super::CellFn`], followed.
    pub const CELL: u16 = AT + 7;
    /// The column sorted by (its id; empty: none): a text state.
    pub const SORT: u16 = AT + 8;
    /// Whether it sorts descending: a boolean state.
    pub const SORT_DESCENDING: u16 = AT + 9;
    /// The current cell's column: a text state.
    pub const COLUMN: u16 = AT + 10;
    /// The selected rows (from 0), one a line: a text state, both ways.
    pub const SELECTION: u16 = AT + 11;
    /// A cell edited: an [`super::EditFn`]. Without one nothing edits.
    pub const ON_EDIT: u16 = AT + 12;
    /// The columns resized or moved: a [`super::ColumnsFn`].
    pub const ON_COLUMNS: u16 = AT + 13;
    /// The first and last day that can be chosen (text, "2026-10-23").
    pub const MIN: u16 = AT + 14;
    pub const MAX: u16 = AT + 15;
    /// The week's first day: 0 Sunday to 6 Saturday.
    pub const FIRST_WEEKDAY: u16 = AT + 16;
    /// A day that can't be chosen: a [`super::DayFn`].
    pub const UNAVAILABLE: u16 = AT + 17;
    /// A date as the picker shows it: a [`super::TextFn`].
    pub const FORMAT: u16 = AT + 18;
    /// A twelve-hour clock (with AM and PM): a flag.
    pub const HOUR12: u16 = AT + 19;
    /// The minutes' step (1 to 30): a number.
    pub const MINUTE_STEP: u16 = AT + 20;
    /// A palette's commands: `tag::INDEX`, `a` [`super::RawPaletteCommand`]s, `b`
    /// how many, read as it is built.
    pub const COMMANDS: u16 = AT + 21;
    /// A command run: `SubmitFn`, its id.
    pub const ON_RUN: u16 = AT + 22;
    /// A date's or time's value changed (by the person or the app):
    /// `SubmitFn`, the new one.
    pub const ON_CHANGE: u16 = AT + 23;
}

/// Text by place and length; for the app's, live as its function returns.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawText {
    pub at: *const u8,
    pub len: usize,
}
impl RawText {
    /// # Safety
    /// `len` bytes at `at`, or none.
    unsafe fn text(&self) -> String {
        if self.at.is_null() || self.len == 0 {
            return String::new();
        }
        // SAFETY: the caller's.
        String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(self.at, self.len) })
            .into_owned()
    }
    fn of(s: &str) -> Self {
        Self {
            at: s.as_ptr(),
            len: s.len(),
        }
    }
}
/// A tree's item: its id (unique in the tree), what it shows (empty: its
/// id), and whether it has children.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawTreeItem {
    pub id: RawText,
    pub label: RawText,
    pub parent: bool,
}
/// The children of the item `parent` (`len` 0: the roots), written at `out`
/// as far as `cap` allows: how many there are (more than `cap`: called
/// again with room), or -1 while they load.
pub type TreeChildrenFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    parent: *const u8,
    len: usize,
    out: *mut RawTreeItem,
    cap: usize,
) -> i64;
/// A grid's column: its id, title (empty: its id), width and least width
/// (points; 0: 120 and the grid's), and flags: 1 sortable, 2 editable, 4
/// aligned to the end.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawGridColumn {
    pub id: RawText,
    pub title: RawText,
    pub width: f32,
    pub min_width: f32,
    pub flags: u32,
}
/// A cell's text: row `row`'s (from 0, as it shows) in column `column`.
pub type CellFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    row: u64,
    column: *const u8,
    column_len: usize,
) -> RawText;
/// A cell's text edited.
pub type EditFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    row: u64,
    column: *const u8,
    column_len: usize,
    text: *const u8,
    len: usize,
);
/// A row (from 0, as it shows).
pub type RowFn = unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, row: u64);
/// The columns as they are now: their order and widths.
pub type ColumnsFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    columns: *const RawGridColumn,
    len: usize,
);
/// Whether a day (text, "2026-10-23", and its weekday, 0 Sunday) holds.
pub type DayFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    day: *const u8,
    len: usize,
    weekday: u32,
) -> bool;
/// Text made from text (a date as it shows).
pub type TextFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    text: *const u8,
    len: usize,
) -> RawText;
/// A palette's command: its id, title, and detail and keys (empty: none).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawPaletteCommand {
    pub id: RawText,
    pub title: RawText,
    pub detail: RawText,
    pub keys: RawText,
}

/// The view of a node of one of this area's kinds.
///
/// # Safety
/// As [`crate::native::build`]'s.
#[cfg(feature = "components")]
pub(super) unsafe fn made<const COMPOSED: bool>(
    _tree: &Tree,
    _at: usize,
    raw: &RawNode,
    own: &[RawProp],
) -> Option<Made> {
    // SAFETY: the caller's.
    let r = unsafe { read(own) };
    // SAFETY: the caller's.
    let view = unsafe { library::made(raw.kind, r) }?;
    Some(Made {
        view,
        kids_made: false,
    })
}
/// Without zgx-components: none.
///
/// # Safety
/// As [`crate::native::build`]'s.
#[cfg(not(feature = "components"))]
pub(super) unsafe fn made<const COMPOSED: bool>(
    _tree: &Tree,
    _at: usize,
    _raw: &RawNode,
    _own: &[RawProp],
) -> Option<Made> {
    None
}

/// `view` given this area's properties among its node's (`own`).
///
/// # Safety
/// As [`crate::native::build`]'s.
pub(super) unsafe fn apply(view: View, _own: &[RawProp]) -> View {
    view
}

/// A function the interface calls, and the words it calls it with.
type Called<F> = (F, *mut c_void, *mut c_void);

/// What a component reads of its node.
#[derive(Default)]
#[cfg_attr(not(feature = "components"), allow(dead_code))]
struct Read {
    label: String,
    value: Option<RawProp>,
    open: Option<RawProp>,
    rows: Option<RawProp>,
    sort: Option<RawProp>,
    descending: Option<RawProp>,
    column: Option<RawProp>,
    selection: Option<RawProp>,
    children: Option<Called<TreeChildrenFn>>,
    on_activate: Option<(u64, *mut c_void, *mut c_void)>,
    on_open: Option<Called<SubmitFn>>,
    on_run: Option<Called<SubmitFn>>,
    on_change: Option<Called<SubmitFn>>,
    cell: Option<Called<CellFn>>,
    on_edit: Option<Called<EditFn>>,
    on_columns: Option<Called<ColumnsFn>>,
    unavailable: Option<Called<DayFn>>,
    format: Option<Called<TextFn>>,
    columns: Vec<(String, String, f32, f32, u32)>,
    commands: Vec<[String; 4]>,
    commands_given: bool,
    min: Option<String>,
    max: Option<String>,
    first_weekday: u8,
    hour12: bool,
    minute_step: Option<f64>,
}

/// # Safety
/// As [`crate::native::build`]'s.
#[cfg_attr(not(feature = "components"), allow(dead_code))]
unsafe fn read(own: &[RawProp]) -> Read {
    use crate::native::{str_of, tag};
    /// `p`'s function, as type `F`.
    ///
    /// # Safety
    /// A function of type `F` in `a`.
    unsafe fn f<F: Copy>(p: &RawProp) -> Option<Called<F>> {
        (p.tag == tag::FN && p.a != 0).then(|| {
            // SAFETY: the caller's: a function pointer, as wide as `usize`.
            let f = unsafe { std::mem::transmute_copy::<usize, F>(&(p.a as usize)) };
            (f, p.b as usize as *mut c_void, p.c as usize as *mut c_void)
        })
    }
    let mut r = Read::default();
    for p in own {
        // SAFETY (each): the caller's: each property as its tag says.
        unsafe {
            match p.prop {
                crate::native::extra::LABEL if p.tag == tag::STR => r.label = str_of(p).to_string(),
                extra::VALUE => r.value = Some(*p),
                extra::OPEN => r.open = Some(*p),
                extra::ROWS => r.rows = Some(*p),
                extra::SORT => r.sort = Some(*p),
                extra::SORT_DESCENDING => r.descending = Some(*p),
                extra::COLUMN => r.column = Some(*p),
                extra::SELECTION => r.selection = Some(*p),
                extra::CHILDREN => r.children = f(p),
                extra::ON_ACTIVATE if p.tag == tag::FN && p.a != 0 => {
                    r.on_activate = Some((p.a, p.b as usize as _, p.c as usize as _))
                }
                extra::ON_OPEN => r.on_open = f(p),
                extra::ON_RUN => r.on_run = f(p),
                extra::ON_CHANGE => r.on_change = f(p),
                extra::CELL => r.cell = f(p),
                extra::ON_EDIT => r.on_edit = f(p),
                extra::ON_COLUMNS => r.on_columns = f(p),
                extra::UNAVAILABLE => r.unavailable = f(p),
                extra::FORMAT => r.format = f(p),
                extra::COLUMNS if p.tag == tag::INDEX && p.a != 0 => {
                    let at = p.a as usize as *const RawGridColumn;
                    for c in std::slice::from_raw_parts(at, p.b as usize) {
                        r.columns.push((
                            c.id.text(),
                            c.title.text(),
                            c.width,
                            c.min_width,
                            c.flags,
                        ));
                    }
                }
                extra::COMMANDS if p.tag == tag::INDEX => {
                    r.commands_given = true;
                    let at = p.a as usize as *const RawPaletteCommand;
                    let all = if at.is_null() {
                        &[][..]
                    } else {
                        std::slice::from_raw_parts(at, p.b as usize)
                    };
                    for c in all {
                        r.commands.push([
                            c.id.text(),
                            c.title.text(),
                            c.detail.text(),
                            c.keys.text(),
                        ]);
                    }
                }
                extra::MIN if p.tag == tag::STR => r.min = Some(str_of(p).to_string()),
                extra::MAX if p.tag == tag::STR => r.max = Some(str_of(p).to_string()),
                extra::FIRST_WEEKDAY if p.tag == tag::NUM => {
                    r.first_weekday = (f64::from_bits(p.a).max(0.) as u8) % 7
                }
                extra::HOUR12 => r.hour12 = p.tag == tag::BOOL && p.word != 0,
                extra::MINUTE_STEP if p.tag == tag::NUM => {
                    r.minute_step = Some(f64::from_bits(p.a))
                }
                _ => {}
            }
        }
    }
    r
}

#[cfg(feature = "components")]
mod library {
    use super::*;
    use crate::native::{held, tag};
    use std::rc::Rc;
    use zgx::compose::component;
    use zgx::reactive::Signal;
    use zgx_components::*;

    /// `p`'s state, if it is one of `want`'s tag.
    ///
    /// # Safety
    /// As [`crate::native::build`]'s.
    unsafe fn state<T: 'static>(p: Option<RawProp>, want: u8) -> Option<Signal<T>> {
        // SAFETY: the caller's: a state of the type its tag says.
        p.filter(|p| p.tag == want && p.a != 0)
            .map(|p| unsafe { held::<T>(p.a) })
    }
    /// Lines of text, empty ones left out.
    fn lines(text: &str) -> impl Iterator<Item = &str> {
        text.lines().filter(|l| !l.is_empty())
    }
    /// Text the app gave back, copied.
    ///
    /// # Safety
    /// As [`RawText::text`]'s.
    unsafe fn owned(t: RawText) -> String {
        // SAFETY: the caller's.
        unsafe { t.text() }
    }
    fn some(text: &str) -> Option<String> {
        (!text.is_empty()).then(|| text.to_string())
    }

    /// # Safety
    /// As [`crate::native::build`]'s: each function and state live as long
    /// as the view.
    pub(super) unsafe fn made(kind: u16, r: Read) -> Option<View> {
        // SAFETY (each): the caller's.
        Some(match kind {
            kind::TREE => unsafe { tree_of(r) }?,
            kind::DATA_GRID => unsafe { grid_of(r) }?,
            kind::CALENDAR | kind::DATE_PICKER => {
                let value = unsafe { state::<String>(r.value, tag::STATE_STR) }?;
                let mut options = CalendarOptions {
                    min: r.min.as_deref().and_then(CalendarDate::parse),
                    max: r.max.as_deref().and_then(CalendarDate::parse),
                    first_weekday: r.first_weekday,
                    ..Default::default()
                };
                if let Some((f, data, user)) = r.unavailable {
                    options.disabled = Some(Rc::new(move |d: CalendarDate| {
                        let day = d.to_string();
                        // SAFETY: the caller's: live as long as the view.
                        unsafe { f(data, user, day.as_ptr(), day.len(), d.weekday() as u32) }
                    }));
                }
                if let Some((f, data, user)) = r.format {
                    options.format = Some(Rc::new(move |d: CalendarDate| {
                        let day = d.to_string();
                        // SAFETY: the caller's: text live as it returns.
                        unsafe { owned(f(data, user, day.as_ptr(), day.len())) }
                    }));
                }
                let (label, picker, changed) = (r.label, kind == kind::DATE_PICKER, r.on_change);
                component(move |cx| {
                    told(cx, &value, changed);
                    let date = super::super::controls::bridged(
                        cx,
                        value,
                        |s: &String| CalendarDate::parse(s),
                        |d: &Option<CalendarDate>| d.map(|d| d.to_string()).unwrap_or_default(),
                    );
                    if picker {
                        date_picker(label, date, options)
                    } else {
                        calendar(label, date, options)
                    }
                })
            }
            kind::TIME_FIELD => {
                let value = unsafe { state::<String>(r.value, tag::STATE_STR) }?;
                let options = TimeOptions {
                    minute_step: r.minute_step.unwrap_or(1.).clamp(1., 30.) as u8,
                    hour12: r.hour12,
                };
                let (label, changed) = (r.label, r.on_change);
                component(move |cx| {
                    told(cx, &value, changed);
                    let time = super::super::controls::bridged(
                        cx,
                        value,
                        |s: &String| TimeOfDay::parse(s),
                        |t: &Option<TimeOfDay>| t.map(|t| t.to_string()).unwrap_or_default(),
                    );
                    time_field(label, time, options)
                })
            }
            kind::COMMAND_PALETTE => {
                let open = unsafe { state::<bool>(r.value, tag::STATE_BOOL) }?;
                let given: Option<Vec<PaletteCommand>> = r.commands_given.then(|| {
                    r.commands
                        .into_iter()
                        .map(|[id, title, detail, keys]| {
                            // As a script's: its id for a title it lacks,
                            // its keys as this platform writes them.
                            let title = if title.is_empty() { id.clone() } else { title };
                            let mut c = PaletteCommand::new(id, title);
                            c.detail = some(&detail);
                            c.shortcut = some(&keys).map(crate::lower::shown_shortcut);
                            c
                        })
                        .collect()
                });
                // None given: the app's own (`ui.command`), with their menus
                // and keys, each run as its menu item would be.
                let run = r.on_run;
                component(move |cx| {
                    let app = given
                        .is_none()
                        .then(|| super::commands::list(&cx.runtime()));
                    command_palette(
                        open,
                        move || match (&given, &app) {
                            (Some(given), _) => given.clone(),
                            (None, Some(app)) => app.with(|all| {
                                all.iter()
                                    .filter(|c| !c.separator && !c.id.is_empty())
                                    .map(|c| {
                                        let mut command =
                                            PaletteCommand::new(c.id.clone(), c.title.clone())
                                                .detail(c.menu.clone());
                                        command.shortcut =
                                            c.key.as_deref().map(crate::lower::shortcut_label);
                                        command
                                    })
                                    .collect()
                            }),
                            (None, None) => Vec::new(),
                        },
                        move |id| match run {
                            // SAFETY: the caller's: live as long as the view.
                            Some((f, data, user)) => unsafe {
                                f(data, user, id.as_ptr(), id.len())
                            },
                            None => {
                                super::commands::run(id);
                            }
                        },
                    )
                })
            }
            _ => return None,
        })
    }

    /// `changed` told each new value of `value` after the first.
    fn told(
        cx: &mut zgx::compose::Context,
        value: &Signal<String>,
        changed: Option<Called<SubmitFn>>,
    ) {
        let Some((f, data, user)) = changed else {
            return;
        };
        let (value, mut first) = (value.clone(), true);
        cx.retain(cx.runtime().effect(move || {
            let now = value.get();
            if !std::mem::take(&mut first) {
                // SAFETY: the caller's: live as long as the view.
                unsafe { f(data, user, now.as_ptr(), now.len()) }
            }
        }));
    }

    /// # Safety
    /// As [`made`]'s.
    unsafe fn tree_of(r: Read) -> Option<View> {
        // SAFETY (each): the caller's.
        let value = unsafe { state::<String>(r.value, tag::STATE_STR) }?;
        let open = unsafe { state::<String>(r.open, tag::STATE_STR) }?;
        let (f, data, user) = r.children?;
        let children = move |parent: Option<&str>| {
            let parent = parent.unwrap_or("");
            let mut room = [RawTreeItem {
                id: RawText::of(""),
                label: RawText::of(""),
                parent: false,
            }; 32];
            // SAFETY: the caller's: room for `cap` items written.
            let mut n = unsafe {
                f(
                    data,
                    user,
                    parent.as_ptr(),
                    parent.len(),
                    room.as_mut_ptr(),
                    room.len(),
                )
            };
            if n < 0 {
                return TreeChildren::Loading;
            }
            let mut more;
            let items: &[RawTreeItem] = if n as usize <= room.len() {
                &room[..n as usize]
            } else {
                more = vec![room[0]; n as usize];
                // SAFETY: as above, with room for all.
                n = unsafe {
                    f(
                        data,
                        user,
                        parent.as_ptr(),
                        parent.len(),
                        more.as_mut_ptr(),
                        more.len(),
                    )
                };
                &more[..(n.max(0) as usize).min(more.len())]
            };
            TreeChildren::Ready(
                items
                    .iter()
                    .map(|i| {
                        // SAFETY: the app's text, live as it returned.
                        let (id, label) = unsafe { (i.id.text(), i.label.text()) };
                        TreeItem {
                            label: if label.is_empty() { id.clone() } else { label },
                            id,
                            parent: i.parent,
                        }
                    })
                    .collect(),
            )
        };
        let (label, on_open) = (r.label, r.on_open);
        let activate = r.on_activate.map(|(a, data, user)| {
            // SAFETY: a `SubmitFn` given for a tree.
            let f = unsafe { std::mem::transmute::<usize, SubmitFn>(a as usize) };
            (f, data, user)
        });
        Some(component(move |cx| {
            let opened = super::super::controls::bridged(
                cx,
                open,
                |s: &String| lines(s).map(str::to_string).collect::<Vec<_>>(),
                |ids: &Vec<String>| ids.join("\n"),
            );
            let selected = super::super::controls::bridged(
                cx,
                value,
                |s: &String| some(s),
                |s: &Option<String>| s.clone().unwrap_or_default(),
            );
            // An item opened the first time: the app is told (to load its
            // children, say).
            if let Some((f, data, user)) = on_open {
                let (open, runtime) = (opened.clone(), cx.runtime());
                let mut asked: std::collections::HashSet<String> = Default::default();
                let quiet = runtime.clone();
                cx.retain(runtime.effect(move || {
                    let now = open.get();
                    for id in now
                        .iter()
                        .filter(|id| !asked.contains(*id))
                        .cloned()
                        .collect::<Vec<_>>()
                    {
                        // SAFETY: the caller's: live as long as the view.
                        quiet.untracked(|| unsafe { f(data, user, id.as_ptr(), id.len()) });
                        asked.insert(id);
                    }
                    asked.retain(|id| now.contains(id));
                }));
            }
            tree(label, children, opened, selected, move |id| {
                if let Some((f, data, user)) = activate {
                    // SAFETY: the caller's: live as long as the view.
                    unsafe { f(data, user, id.as_ptr(), id.len()) }
                }
            })
        }))
    }

    /// # Safety
    /// As [`made`]'s.
    unsafe fn grid_of(r: Read) -> Option<View> {
        // SAFETY (each): the caller's.
        let rows = unsafe { state::<i64>(r.rows, tag::STATE_INT) }?;
        let current_row = unsafe { state::<i64>(r.value, tag::STATE_INT) };
        let current_column = unsafe { state::<String>(r.column, tag::STATE_STR) };
        let sort_column = unsafe { state::<String>(r.sort, tag::STATE_STR) };
        let sort_descending = unsafe { state::<bool>(r.descending, tag::STATE_BOOL) };
        let selection = unsafe { state::<String>(r.selection, tag::STATE_STR) };
        let columns: Vec<GridColumn> = r
            .columns
            .into_iter()
            .map(|(id, title, width, min, flags)| {
                let title = if title.is_empty() { id.clone() } else { title };
                let mut c = GridColumn::new(id, title, if width > 0. { width } else { 120. });
                if min > 0. {
                    c.min_width = min;
                }
                c.sortable = flags & 1 != 0;
                c.editable = flags & 2 != 0;
                c.align_end = flags & 4 != 0;
                c
            })
            .collect();
        let (cell, on_edit) = (r.cell, r.on_edit);
        let on_activate = r.on_activate.map(|(a, data, user)| {
            // SAFETY: a `RowFn` given for a grid.
            let f = unsafe { std::mem::transmute::<usize, RowFn>(a as usize) };
            (f, data, user)
        });
        let on_columns = r.on_columns;
        let label = r.label;
        Some(component(move |cx| {
            let runtime = cx.runtime();
            let columns_signal = runtime.signal(columns);
            if let Some((f, data, user)) = on_columns {
                let shown = columns_signal.clone();
                let mut first = true;
                cx.retain(runtime.effect(move || {
                    let now = shown.get();
                    if std::mem::take(&mut first) {
                        return;
                    }
                    let raw: Vec<RawGridColumn> = now
                        .iter()
                        .map(|c| RawGridColumn {
                            id: RawText::of(&c.id),
                            title: RawText::of(&c.title),
                            width: c.width,
                            min_width: c.min_width,
                            flags: u32::from(c.sortable)
                                | u32::from(c.editable) << 1
                                | u32::from(c.align_end) << 2,
                        })
                        .collect();
                    // SAFETY: the caller's: live as long as the view; the
                    // columns live through the call.
                    unsafe { f(data, user, raw.as_ptr(), raw.len()) };
                }));
            }
            // The sort: its column and direction, two states both ways.
            let sort = runtime.signal(None::<GridSort>);
            if let Some(column) = sort_column {
                let descending = sort_descending.clone();
                let read = {
                    let (column, descending) = (column.clone(), descending.clone());
                    move || {
                        some(&column.get()).map(|column| GridSort {
                            column,
                            descending: descending.as_ref().is_some_and(Signal::get),
                        })
                    }
                };
                sort.set(runtime.untracked(&read));
                let into = sort.clone();
                cx.retain(runtime.effect(move || {
                    let now = read();
                    if into.with_untracked(|s| *s != now) {
                        into.set(now);
                    }
                }));
                let from = sort.clone();
                cx.retain(runtime.effect(move || {
                    let now = from.get();
                    let name = now.as_ref().map(|s| s.column.clone()).unwrap_or_default();
                    if column.with_untracked(|c| *c != name) {
                        column.set(name);
                    }
                    if let Some(d) = &descending {
                        let down = now.is_some_and(|s| s.descending);
                        if d.with_untracked(|v| *v != down) {
                            d.set(down);
                        }
                    }
                }));
            }
            // The current cell: its row and column, two states both ways.
            let current = runtime.signal(None::<GridCell>);
            if let (Some(row), Some(column)) = (current_row, current_column) {
                let read = {
                    let (row, column) = (row.clone(), column.clone());
                    move || {
                        let r = row.get();
                        (r >= 0).then(|| GridCell::new(r as usize, column.get()))
                    }
                };
                current.set(runtime.untracked(&read));
                let into = current.clone();
                cx.retain(runtime.effect(move || {
                    let now = read();
                    if into.with_untracked(|c| *c != now) {
                        into.set(now);
                    }
                }));
                let from = current.clone();
                cx.retain(runtime.effect(move || {
                    let now = from.get();
                    let r = now.as_ref().map_or(-1, |c| c.row as i64);
                    if row.with_untracked(|v| *v != r) {
                        row.set(r);
                    }
                    if let Some(c) = now
                        && column.with_untracked(|old| *old != c.column)
                    {
                        column.set(c.column);
                    }
                }));
            }
            let count = rows.clone();
            let mut source = GridSource::new(
                move || count.get().max(0) as usize,
                move |row, column| match cell {
                    // SAFETY: the caller's: live as long as the view; the
                    // text live as it returns.
                    Some((f, data, user)) => unsafe {
                        owned(f(data, user, row as u64, column.as_ptr(), column.len()))
                    },
                    None => String::new(),
                },
            );
            if let Some((f, data, user)) = on_edit {
                source = source.on_edit(move |row, column, text| {
                    // SAFETY: the caller's: live as long as the view.
                    unsafe {
                        f(
                            data,
                            user,
                            row as u64,
                            column.as_ptr(),
                            column.len(),
                            text.as_ptr(),
                            text.len(),
                        )
                    }
                });
            }
            if let Some((f, data, user)) = on_activate {
                // SAFETY: the caller's: live as long as the view.
                source = source.on_activate(move |row| unsafe { f(data, user, row as u64) });
            }
            if let Some(selection) = selection {
                let chosen = super::super::controls::bridged(
                    cx,
                    selection,
                    |s: &String| {
                        GridSelection::from_rows(lines(s).filter_map(|l| l.trim().parse().ok()))
                    },
                    |c: &GridSelection| {
                        c.rows()
                            .map(|r| r.to_string())
                            .collect::<Vec<_>>()
                            .join("\n")
                    },
                );
                source = source.selection(chosen);
            }
            data_grid(label, columns_signal, sort, current, source)
        }))
    }
}

/// An editor's atoms as a script makes them, for the bindings
/// (`ui.editor.insert_atom` and `ui.editor.atoms`): each named by a key,
/// carrying its data as JSON and the `bg` it was given, so an atom an app
/// in another language makes copies, pastes and reads back as a script's.
#[doc(hidden)]
pub mod atoms {
    use std::sync::Arc;
    use zgx::{
        scene::Color,
        text_edit::{Atom, AtomPayload},
    };

    /// What an atom keyed `key` carries (an empty key: a fresh one), and
    /// its key.
    pub fn payload(
        key: &str,
        data_json: Option<String>,
        bg: Option<String>,
    ) -> (String, Arc<dyn AtomPayload>) {
        let key = if key.is_empty() {
            crate::atoms::fresh_key()
        } else {
            key.to_string()
        };
        let made = Arc::new(crate::atoms::ScriptAtom {
            key: key.clone(),
            data: data_json,
            bg,
            style: None,
        });
        (key, made)
    }
    /// A color as a script's `bg` names one ("#3b82f6", "$accent").
    pub fn wash(bg: &str) -> Option<Color> {
        crate::node::parse_color(bg)
    }
    /// An atom's key, data (JSON) and `bg`, as made: a key of its id where
    /// no script or binding made it.
    pub fn read(atom: &Atom) -> (String, Option<&str>, Option<&str>) {
        match crate::atoms::script_atom(atom) {
            Some(made) => (made.key.clone(), made.data.as_deref(), made.bg.as_deref()),
            None => (format!("atom-{}", atom.id), None, None),
        }
    }
}

/// The app's commands as the bindings declare them (`ui.command`): its menu
/// bar's items with their keys, what a command palette lists without
/// commands of its own, each run by its id. One list a thread, as an app's.
#[doc(hidden)]
pub mod commands {
    use std::{cell::RefCell, collections::HashMap, rc::Rc};
    use zgx::reactive::{Runtime, Signal};

    /// A command: its id (unique; empty for a separator), title, menu
    /// ("File" unless given), shortcut, and whether its key comes to the app
    /// before a focused page or terminal.
    #[derive(Clone, Debug, PartialEq)]
    pub struct AppCommand {
        pub id: String,
        pub title: String,
        pub menu: String,
        pub key: Option<String>,
        pub separator: bool,
        pub reserved: bool,
    }

    thread_local! {
        static LIST: RefCell<Option<Signal<Vec<AppCommand>>>> = const { RefCell::new(None) };
        static RUN: RefCell<HashMap<String, Rc<dyn Fn()>>> = RefCell::default();
    }

    /// The list, made on `runtime` as it is first asked for.
    pub fn list(runtime: &Runtime) -> Signal<Vec<AppCommand>> {
        LIST.with(|l| {
            l.borrow_mut()
                .get_or_insert_with(|| runtime.signal(Vec::new()))
                .clone()
        })
    }
    /// The list if one has been made.
    pub fn made() -> Option<Signal<Vec<AppCommand>>> {
        LIST.with(|l| l.borrow().clone())
    }
    /// Adds `command`, in place of one with its id; `run` runs it.
    pub fn add(runtime: &Runtime, command: AppCommand, run: Option<Rc<dyn Fn()>>) {
        if let Some(run) = run.filter(|_| !command.id.is_empty()) {
            RUN.with(|r| r.borrow_mut().insert(command.id.clone(), run));
        }
        list(runtime).update(|all| {
            match all
                .iter()
                .position(|c| !command.id.is_empty() && c.id == command.id)
            {
                Some(at) => all[at] = command,
                None => all.push(command),
            }
        });
    }
    /// Removes the command `id`; whether there was one.
    pub fn remove(id: &str) -> bool {
        RUN.with(|r| r.borrow_mut().remove(id));
        let Some(list) = made() else {
            return false;
        };
        let had = list.with_untracked(|all| all.iter().any(|c| c.id == id));
        if had {
            list.update(|all| all.retain(|c| c.id != id));
        }
        had
    }
    /// Runs the command `id`; whether there is one that runs.
    pub fn run(id: &str) -> bool {
        let Some(run) = RUN.with(|r| r.borrow().get(id).cloned()) else {
            return false;
        };
        run();
        true
    }
    /// The id of the command holding the shortcut `keys` now (its parts in
    /// any order), for a rebinding to show a conflict.
    pub fn owner(keys: &str) -> Option<String> {
        let wanted = crate::command::shortcut(keys);
        made()?.with_untracked(|all| {
            all.iter()
                .find(|c| {
                    c.key
                        .as_deref()
                        .is_some_and(|k| crate::command::shortcut(k) == wanted)
                })
                .map(|c| c.id.clone())
        })
    }
    /// Every command gone, as the app ends.
    pub fn clear() {
        RUN.with(|r| r.borrow_mut().clear());
        LIST.with(|l| l.borrow_mut().take());
    }
}
