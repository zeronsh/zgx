//! Mount points outside a script's tree: a native tree's named elements
//! (`native`, zgx-c's callers) and the views Rust names (`View::id`,
//! `class`, `hook`: [`targeted`]). What native owners add at one applies at once, as it is
//! added and as it is taken back: before and after it, in its place, as
//! its first or last child, and its props through their filters. None of
//! it links the script engine: a script owner's entries are read by the
//! script side alone (`lower`).
use std::rc::Rc;

use zgx::compose::{View, prelude::*};

use crate::node::{Adds, FilterFn, Filtered, HookContribution, Piece, Place};
use crate::registry::{Applied, AppliedHere, Registry};

/// What selectors match of an element outside a script's tree, kept past
/// its build (a native tree's `extra::ID`, `CLASS`, `HOOK`, `ROLE`,
/// `LABEL`; a button's role, a literal text's name; a Rust view's names).
#[derive(Default, Clone)]
pub(crate) struct Selectable {
    pub id: Option<String>,
    pub hook: Option<String>,
    pub role: Option<String>,
    pub name: Option<String>,
    pub classes: Vec<String>,
    /// Its handlers are a native tree's, one listener hearing them all:
    /// each is filtered on its own (`events::gated`).
    pub gated: bool,
    /// Its children's ids, a native tree's (whose views carry none), for
    /// what orders them.
    pub kids: KidIds,
}
/// A native element's children's ids, in order (`None`: one without).
pub(crate) type KidIds = Vec<Option<String>>;
impl Selectable {
    /// Whether `target` (one part) names it.
    pub(crate) fn matches(&self, target: &crate::driver::Static) -> bool {
        let is = |want: &Option<String>, have: &Option<String>| {
            want.as_deref()
                .is_none_or(|want| have.as_deref() == Some(want))
        };
        is(&target.id, &self.id)
            && is(&target.hook, &self.hook)
            && is(&target.role, &self.role)
            && is(&target.text, &self.name)
            && target
                .classes
                .iter()
                .all(|class| self.classes.iter().any(|own| own == class))
    }
}

/// What a mount point gives its element's text to read: the entries at it
/// now, followed (`mount_point`).
pub(crate) type Entries = Rc<dyn Fn() -> Rc<[Rc<HookContribution>]>>;
pub(crate) type Filtering = Rc<std::cell::RefCell<Option<Entries>>>;

/// `value` through the filters of `what` among `entries`, in order: a
/// native owner's called here, a script owner's in its own VM
/// (`registry::script_filter`).
pub(crate) fn filtered(
    entries: &[Rc<HookContribution>],
    what: Filtered,
    mut value: crate::Value,
) -> crate::Value {
    use crate::node::{Adds, FilterFn};
    for hook in entries {
        if let Adds::Filters(filters) = &hook.adds {
            for (filtered, f) in filters {
                if *filtered == what {
                    value = match f {
                        FilterFn::Rust(f) => f(value),
                        FilterFn::Lua(_) => crate::registry::script_filter(hook, f, value),
                    };
                }
            }
        }
    }
    value
}

/// A native element's props through what filters them at it (`entries`),
/// followed as they change: its styles (each chain given the element's
/// own, read back where a view holds it: `Styles::read`), whether it is
/// disabled, its label, its tooltip's text (one of text), its children's
/// order (moved, not made again) and its handlers. A handler's filters
/// are given what the event says as a table (`on_click`'s, nothing), and
/// the element's own handler runs once after them, with the event it
/// got, if the innermost was called. Its label's are given the name its
/// selectors match where it has no accessible label of its own. With a
/// tooltip, they change the element under it, not what shows the tooltip.
fn native_filtered(
    element: View,
    entries: &Entries,
    at: &Selectable,
    runtime: zgx::reactive::WeakRuntime,
) -> View {
    use crate::Value;
    let own = Own {
        name: at.name.clone(),
        gated: at.gated,
        kids: at.kids.clone(),
        runtime,
    };
    if !element.has_tooltip() {
        return props_filtered(element, entries, own);
    }
    let (tooltip_of, under) = (entries.clone(), entries.clone());
    element
        .map_tooltip_anchor(move |anchor| props_filtered(anchor, &under, own))
        .filter_tooltip(move |tip| {
            match filtered(
                &tooltip_of(),
                Filtered::Tooltip,
                Value::Str(tip.as_str().into()),
            ) {
                Value::Str(tip) => tip.to_string(),
                Value::Nil => String::new(),
                other => other.to_string(),
            }
        })
}
/// What a native element's filters need of its selectors' names
/// (`Selectable`).
struct Own {
    name: Option<String>,
    gated: bool,
    kids: KidIds,
    runtime: zgx::reactive::WeakRuntime,
}
/// A native element's props but its tooltip through what filters them
/// (`native_filtered`).
fn props_filtered(element: View, entries: &Entries, own: Own) -> View {
    use crate::Value;
    let Own {
        name,
        gated,
        kids,
        runtime,
    } = own;
    let styles_of = entries.clone();
    let element = element.more_style(move |written, out| {
        let mut values: Vec<(crate::node::Prop, Value)> = Vec::new();
        for hook in styles_of().iter() {
            let Adds::Filters(filters) = &hook.adds else {
                continue;
            };
            for (what, f) in filters {
                let Filtered::Style(prop) = *what else {
                    continue;
                };
                let at = match values.iter().position(|(of, _)| *of == prop) {
                    Some(at) => at,
                    None => {
                        let own = out
                            .as_ref()
                            .and_then(|out| out.read(prop.name()))
                            .or_else(|| written.read(prop.name()));
                        values.push((prop, own.map_or(Value::Nil, read_value)));
                        values.len() - 1
                    }
                };
                let value = std::mem::replace(&mut values[at].1, Value::Nil);
                values[at].1 = match f {
                    FilterFn::Rust(f) => f(value),
                    FilterFn::Lua(_) => crate::registry::script_filter(hook, f, value),
                };
            }
        }
        let lits: Vec<_> = values
            .iter()
            .filter_map(|(prop, value)| Some((*prop, crate::node::lit(value, prop.ty())?)))
            .collect();
        if !lits.is_empty() {
            crate::lower::apply_in(out.get_or_insert_with(zgx::style::Styles::new), &lits);
        }
    });
    let disabled_of = entries.clone();
    let element = element.filter_disabled(move |own| {
        match filtered(&disabled_of(), Filtered::Disabled, Value::Bool(own)) {
            Value::Bool(disabled) => disabled,
            Value::Nil => false,
            _ => own,
        }
    });
    let label_of = entries.clone();
    let element = element.filter_label(move |own| {
        let entries = label_of();
        if !filters(&entries, Filtered::Label) {
            return own;
        }
        let own = own
            .or_else(|| name.clone())
            .map_or(Value::Nil, |label| Value::Str(label.as_str().into()));
        match filtered(&entries, Filtered::Label, own) {
            Value::Nil => None,
            Value::Str(label) => Some(label.to_string()),
            other => Some(other.to_string()),
        }
    });
    let order_of = entries.clone();
    let element = element.order_children_when(move |ids| {
        let entries = order_of();
        if !filters(&entries, Filtered::Order) {
            return None;
        }
        let ids: Vec<Value> = ids
            .iter()
            .enumerate()
            .map(
                |(at, id)| match id.as_ref().or(kids.get(at).and_then(Option::as_ref)) {
                    Some(id) => Value::Str(id.as_str().into()),
                    None => Value::Num((at + 1) as f64),
                },
            )
            .collect();
        let value = filtered(
            &entries,
            Filtered::Order,
            Value::List(ids.as_slice().into()),
        );
        Some(crate::lower::reordered(&ids, &value))
    });
    let events_of = entries.clone();
    let mut heard = Heard::default();
    // What filters it here, and which handlers they filter, kept from its
    // first event on as the registry changes: an event looks nothing up,
    // and one none of whose handlers is filtered runs at once.
    let here: Rc<std::cell::RefCell<Here>> = Rc::new(std::cell::RefCell::new((0, Rc::from([]))));
    let mut watching: Option<zgx::reactive::Effect> = None;
    let element = element.filter_events(move |cx, run| {
        let names = heard.names(cx);
        if names.is_empty() {
            return run(cx);
        }
        if watching.is_none()
            && let Some(runtime) = runtime.upgrade()
        {
            let (here, of) = (here.clone(), events_of.clone());
            watching = Some(runtime.effect(move || {
                let entries = of();
                *here.borrow_mut() = (handler_bits(&entries), entries);
            }));
        }
        let entries = {
            let here = here.borrow();
            if here.0 & names.iter().fold(0, |bits, name| bits | handler_bit(name)) == 0 {
                drop(here);
                return run(cx);
            }
            here.1.clone()
        };
        let args = vec![event_value(cx)];
        if !gated {
            if handled(&entries, names, args) {
                run(cx);
            }
            return;
        }
        // One listener hears a native tree's handlers: each is filtered on
        // its own, and the listener skips those stopped (a press stopped
        // still arms a double click). One with a listener of its own is
        // stopped as the event is.
        let mut denied = 0;
        for name in names {
            if !handled(&entries, std::slice::from_ref(name), args.clone()) {
                match handler_kind(name) {
                    Some(kind) => denied |= 1 << kind,
                    None => return,
                }
            }
        }
        run_gated(denied, || run(cx));
    });
    let clicks_of = entries.clone();
    element.filter_click(move |original, modifiers| {
        let original = original.clone();
        let call: crate::registry::Call = Rc::new(move |_| {
            original(modifiers);
            Value::Nil
        });
        through(&clicks_of(), &["on_click"], call)(Vec::new());
    })
}
/// `at` with its classes through what filters them, read once as it is
/// built (as a script's element's are): what selectors find of it after.
fn classed(
    at: Rc<Selectable>,
    applied: Option<&Applied>,
    runtime: &zgx::reactive::Runtime,
) -> Rc<Selectable> {
    let Some(registry) = Registry::existing(runtime) else {
        return at;
    };
    let entries = registry.native_at(&at, applied);
    if !filters(&entries, Filtered::Class) {
        return at;
    }
    let now = at.classes.join(" ");
    let classes = match filtered(
        &entries,
        Filtered::Class,
        crate::Value::Str(now.as_str().into()),
    ) {
        crate::Value::Str(classes) => classes.split_whitespace().map(String::from).collect(),
        _ => Vec::new(),
    };
    Rc::new(Selectable {
        classes,
        ..(*at).clone()
    })
}
/// A native tree's handler's kind (`events::kind_of`); with no native
/// trees (`gated` never set), none.
#[cfg(feature = "native")]
fn handler_kind(name: &str) -> Option<u32> {
    crate::native::areas::events::kind_of(name)
}
#[cfg(not(feature = "native"))]
fn handler_kind(_: &str) -> Option<u32> {
    None
}
/// `run`, a native tree's listener, without the handlers of `denied`
/// (`events::gated`).
#[cfg(feature = "native")]
fn run_gated(denied: u32, run: impl FnOnce()) {
    crate::native::areas::events::gated(denied, run)
}
#[cfg(not(feature = "native"))]
fn run_gated(_: u32, run: impl FnOnce()) {
    run()
}
/// What filters a native element, and which handlers they filter
/// (`handler_bits`), kept as the registry changes.
type Here = (u32, Rc<[Rc<HookContribution>]>);
/// Which of the handlers `ui.filter` takes (`node::HANDLERS`) `entries`
/// filter, a bit each.
fn handler_bits(entries: &[Rc<HookContribution>]) -> u32 {
    let mut bits = 0;
    for hook in entries {
        if let Adds::Filters(filters) = &hook.adds {
            for (what, _) in filters {
                if let Filtered::On(name) = what {
                    bits |= handler_bit(name);
                }
            }
        }
    }
    bits
}
/// The bit of handler `name` (`handler_bits`).
fn handler_bit(name: &str) -> u32 {
    crate::node::HANDLERS
        .iter()
        .position(|handler| *handler == name)
        .map_or(0, |at| 1 << at)
}
/// Whether a filter of `what` is among `entries`.
pub(crate) fn filters(entries: &[Rc<HookContribution>], what: Filtered) -> bool {
    entries.iter().any(|hook| match &hook.adds {
        crate::node::Adds::Filters(filters) => filters.iter().any(|(of, _)| *of == what),
        _ => false,
    })
}
/// `original` called through the handler filters of `names` among
/// `entries`: each wraps those before it, the last by order called first.
fn through(
    entries: &[Rc<HookContribution>],
    names: &[&'static str],
    original: crate::registry::Call,
) -> crate::registry::Call {
    let mut call = original;
    for hook in entries {
        let Adds::Filters(filters) = &hook.adds else {
            continue;
        };
        for (what, f) in filters {
            let Filtered::On(name) = *what else {
                continue;
            };
            if !names.contains(&name) {
                continue;
            }
            let (inner, hook, f) = (call.clone(), hook.clone(), f.clone());
            call = Rc::new(move |args| match &f {
                FilterFn::Rust(f) => match f(crate::Value::List(args.as_slice().into())) {
                    crate::Value::Nil => crate::Value::Nil,
                    crate::Value::List(args) => inner(args.to_vec()),
                    one => inner(vec![one]),
                },
                FilterFn::Lua(_) => crate::registry::script_handler(&hook, &f, inner.clone(), args),
            });
        }
    }
    call
}
/// Whether the handler filters of `names` at an element, called with
/// `args`, call the element's own (once, if any does): true where none
/// filters them.
fn handled(
    entries: &[Rc<HookContribution>],
    names: &[&'static str],
    args: Vec<crate::Value>,
) -> bool {
    let called = Rc::new(std::cell::Cell::new(false));
    let original: crate::registry::Call = {
        let called = called.clone();
        Rc::new(move |_| {
            called.set(true);
            crate::Value::Nil
        })
    };
    through(entries, names, original)(args);
    called.get()
}
/// What a native element's listeners hear, by the handler names scripts
/// give it, as a native tree's handlers hear them (`native::areas::events`):
/// a press, then a release (and a double click after a second press), an
/// aux click, a move, hovering, keys, focus, the wheel, a pinch, files,
/// pointer lock and a step back or forward. Its capture phase is the listeners' alone.
#[derive(Default)]
struct Heard {
    double_armed: bool,
    aux_pressed: Option<zgx::input::PointerButton>,
}
impl Heard {
    fn names(&mut self, cx: &zgx::input::EventContext) -> &'static [&'static str] {
        use zgx::input::{EventPhase, InputEvent, PointerButton};
        if cx.phase == EventPhase::Capture {
            return &[];
        }
        match &cx.event {
            InputEvent::PointerDown {
                button: PointerButton::Primary,
                ..
            } => {
                self.double_armed = cx.click_count() == 2;
                &["on_press"]
            }
            InputEvent::PointerUp {
                button: PointerButton::Primary,
                ..
            } => match std::mem::take(&mut self.double_armed) {
                true => &["on_release", "on_double_click"],
                false => &["on_release"],
            },
            InputEvent::PointerDown { button, .. } => {
                self.aux_pressed = Some(*button);
                &[]
            }
            InputEvent::PointerUp { button, .. } => {
                match self.aux_pressed.take() == Some(*button) {
                    true => &["on_aux_click"],
                    false => &[],
                }
            }
            InputEvent::PointerMove { .. } | InputEvent::PointerMotion { .. } => {
                &["on_pointer_move"]
            }
            InputEvent::PointerEnter => &["on_hover"],
            InputEvent::PointerLeave => {
                (self.double_armed, self.aux_pressed) = (false, None);
                &["on_hover"]
            }
            InputEvent::KeyDown { .. } => &["on_key"],
            InputEvent::KeyUp { .. } => &["on_key_up"],
            InputEvent::Focus => &["on_focus"],
            InputEvent::Blur => &["on_blur"],
            InputEvent::Scroll { .. } => &["on_wheel"],
            InputEvent::Pinch { .. } => &["on_pinch"],
            InputEvent::FileDrop { .. } | InputEvent::FilesDrop { .. } => &["on_file_drop"],
            InputEvent::FileHover { .. } | InputEvent::FileHoverCancelled => &["on_file_hover"],
            InputEvent::PointerLockChange(_) => &["on_pointer_lock"],
            InputEvent::Action(action)
                if action.downcast_ref::<zgx::input::Navigation>().is_some() =>
            {
                &["on_navigate"]
            }
            _ => &[],
        }
    }
}
/// What an event says, as a handler filter's table: where (`x`, `y`), how
/// far (`dx`, `dy`), which key or button, the pinch's scale, whether the
/// pointer came in, whether it is locked, which way a step goes.
fn event_value(cx: &zgx::input::EventContext) -> crate::Value {
    use crate::Value;
    use zgx::input::{InputEvent, PointerButton};
    let num = |n: f32| Value::Num(f64::from(n));
    let fields: Vec<(&str, Value)> = match &cx.event {
        InputEvent::PointerDown { x, y, button } | InputEvent::PointerUp { x, y, button } => vec![
            ("x", num(*x)),
            ("y", num(*y)),
            (
                "button",
                Value::Num(match button {
                    PointerButton::Primary => 0.,
                    PointerButton::Middle => 1.,
                    PointerButton::Secondary => 2.,
                    PointerButton::Other(n) => f64::from(*n),
                }),
            ),
            ("clicks", Value::Num(f64::from(cx.click_count()))),
        ],
        InputEvent::PointerMove { x, y } => vec![("x", num(*x)), ("y", num(*y))],
        InputEvent::PointerMotion { dx, dy } => vec![("dx", num(*dx)), ("dy", num(*dy))],
        InputEvent::PointerEnter => vec![("hovered", Value::Bool(true))],
        InputEvent::PointerLeave => vec![("hovered", Value::Bool(false))],
        InputEvent::KeyDown { key, repeat, .. } => vec![
            ("key", Value::Str(format!("{key:?}").as_str().into())),
            ("repeat", Value::Bool(*repeat)),
        ],
        InputEvent::KeyUp { key, .. } => {
            vec![("key", Value::Str(format!("{key:?}").as_str().into()))]
        }
        InputEvent::Scroll {
            x,
            y,
            delta_x,
            delta_y,
        } => vec![
            ("x", num(*x)),
            ("y", num(*y)),
            ("dx", num(*delta_x)),
            ("dy", num(*delta_y)),
        ],
        InputEvent::Pinch { x, y, delta } => {
            vec![("x", num(*x)), ("y", num(*y)), ("scale", num(*delta))]
        }
        InputEvent::PointerLockChange(locked) => vec![("locked", Value::Bool(*locked))],
        InputEvent::Action(action) => match action.downcast_ref::<zgx::input::Navigation>() {
            Some(zgx::input::Navigation::Back) => vec![("direction", Value::Str("back".into()))],
            Some(zgx::input::Navigation::Forward) => {
                vec![("direction", Value::Str("forward".into()))]
            }
            None => Vec::new(),
        },
        _ => Vec::new(),
    };
    Value::record(fields)
}
/// A style a view holds, as a script writes it: a number, `"50%"`, a
/// colour's `"#rrggbbaa"`, a boolean.
fn read_value(read: zgx::style::StyleRead) -> crate::Value {
    use crate::Value;
    use zgx::style::StyleRead;
    match read {
        StyleRead::Num(n) => Value::Num(f64::from(n)),
        StyleRead::Percent(p) => Value::Str(format!("{}%", p * 100.).as_str().into()),
        StyleRead::Color(c) => Value::Str(
            format!("#{:02x}{:02x}{:02x}{:02x}", c.0, c.1, c.2, c.3)
                .as_str()
                .into(),
        ),
        StyleRead::Bool(b) => Value::Bool(b),
    }
}
/// What native code builds for a contribution, while the registry holds
/// what that code changes in it (`registry::Hold`), given the path it is
/// built on (`applied`: its hook's, after those above): the mount points
/// in it take neither its owner's entries nor its own.
#[cold]
#[inline(never)]
pub(crate) fn host_built(build: &Rc<dyn Fn() -> View>, applied: Rc<Applied>) -> View {
    let _hold = crate::registry::Hold::new();
    zgx::compose::provide(AppliedHere(applied), build())
}

/// An element what native owners add at may change while it shows: what
/// they add before and after it, each kept by key; it, hidden while one
/// replaces or removes it (kept, with its state: a native tree's element
/// is made once), and the replacement; and if it takes children
/// (`inside`, and an element that holds them), what they add as its first
/// and last child, its own children kept as they come and go.
///
/// One keyed region holds what goes before and after it (`Slot`), and
/// the element (in a box that hides it) and what is in its place a box in
/// a region of its own (`wrapped`): a point adds seven nodes (the three
/// regions, the two boxes, and the first and last child's regions), and
/// reads its entries once as they change (`followed`).
pub(crate) fn mount_point(
    element: View,
    at: Rc<Selectable>,
    filtering: Option<Filtering>,
    inside: bool,
) -> View {
    component(move |cx| {
        // The path it is built on: none in the app's own view.
        let applied = cx.try_service::<AppliedHere>().map(|here| here.0.clone());
        let at = classed(at.clone(), applied.as_deref(), &cx.runtime());
        let entries = followed(cx, at.clone(), applied.clone());
        // Its text reads them as it mounts, after this.
        if let Some(filtering) = &filtering {
            *filtering.borrow_mut() = Some(entries.clone());
        }
        let element = native_filtered(element, &entries, &at, cx.runtime().downgrade());
        let element = match inside && element.holds_children() {
            true => element
                .first_child(placed(Place::Prepend, &entries, &applied))
                .child(placed(Place::Append, &entries, &applied)),
            false => element,
        };
        // Where the element mounted, for it to move into wraps as they
        // come (`compose::portable_adopting`: portable from its first
        // move, nothing before).
        let held_at: Rc<std::cell::Cell<Option<zgx::scene::NodeId>>> = Rc::default();
        // What wraps it holds what is in its place too: the element (or
        // what replaces it), then the wraps, as in a script's tree.
        // In its place while shown, hidden while one replaces or removes
        // it, or filters it hidden (`display_contents` set by the style,
        // which `hidden` would not override).
        let gone_of = entries.clone();
        let held = div().child(element).reactive_style(move || {
            let styles = zgx::style::Styles::new();
            let entries = gone_of();
            let gone = entries.iter().any(|hook| hook.in_place().is_some())
                || filtered(&entries, Filtered::Hidden, crate::Value::Bool(false))
                    == crate::Value::Bool(true);
            match gone {
                true => styles.hidden(),
                false => styles.display_contents(),
            }
        });
        let element = {
            let at = held_at.clone();
            div()
                .display_contents()
                .child(held)
                .child(placed(Place::Replace, &entries, &applied))
                .on_mount(move |handle| at.set(Some(handle.node())))
        };
        let mut core = Some(wrapped(element, held_at, entries.clone(), applied.clone()));
        // Before and after it, each entry's view by key; it, built once.
        let (keys_of, built_of) = (entries.clone(), entries);
        zgx::compose::keyed(
            move || {
                let entries = keys_of();
                let at = |place: Place| {
                    entries
                        .iter()
                        .filter(move |hook| hook.placed(place).is_some())
                        .map(Keyed::of)
                };
                let mut slots: Vec<Slot> = at(Place::Before).map(Slot::Before).collect();
                slots.push(Slot::Element);
                slots.extend(at(Place::After).map(Slot::After));
                slots
            },
            move |slot, cx| {
                let (key, place) = match slot {
                    Slot::Before(hook) => (hook, Place::Before),
                    Slot::After(hook) => (hook, Place::After),
                    // Built once: its key never changes.
                    Slot::Element => return core.take().unwrap_or_else(div),
                };
                piece(&built_of(), &key, place, &applied, cx)
            },
        )
        .display_contents()
    })
}

/// What a mount point's outer region shows, in order: what each entry adds
/// before it; the element, in what wraps it (`wrapped`), built once; what
/// each entry adds after it.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Slot {
    Before(Keyed),
    Element,
    After(Keyed),
}

/// Of what goes in an element's place, the last in the registry's order:
/// a removal shows nothing.
fn replacing(entries: &[Rc<HookContribution>]) -> Option<Keyed> {
    entries
        .iter()
        .rev()
        .find(|hook| hook.in_place().is_some())
        .filter(|hook| hook.placed(Place::Replace).is_some())
        .map(Keyed::of)
}

/// What entry `key` adds at `place`, built on the path `applied`.
fn piece(
    entries: &[Rc<HookContribution>],
    key: &Keyed,
    place: Place,
    applied: &Option<Rc<Applied>>,
    cx: &mut zgx::compose::Context,
) -> View {
    let hook = entries.iter().find(|hook| Keyed::of(hook) == *key);
    match hook.and_then(|hook| Some((hook, hook.placed(place)?))) {
        Some((hook, Piece::Built(build))) => {
            host_built(build, Applied::inside(applied.as_ref(), hook))
        }
        // A script owner's node, built in its own host.
        Some((hook, Piece::Node(_))) => crate::registry::script_piece(
            &cx.runtime(),
            hook,
            Applied::inside(applied.as_ref(), hook),
        )
        .unwrap_or_else(|| div().hidden()),
        _ => div().hidden(),
    }
}

/// What entries add at `place` of a mount point (its first or last child,
/// or in its place inside wraps), each kept by key.
fn placed(place: Place, entries: &Entries, applied: &Option<Rc<Applied>>) -> View {
    let (keys_of, built_of, applied) = (entries.clone(), entries.clone(), applied.clone());
    zgx::compose::keyed(
        move || {
            let entries = keys_of();
            if place == Place::Replace {
                return replacing(&entries).into_iter().collect();
            }
            entries
                .iter()
                .filter(|hook| hook.placed(place).is_some())
                .map(Keyed::of)
                .collect::<Vec<Keyed>>()
        },
        move |key, cx| piece(&built_of(), &key, place, &applied, cx),
    )
    .display_contents()
}

/// The entries at a mount point (`at`, built on `applied`), looked up once
/// as it mounts and again only as the registry tells one of its keys
/// changed, kept while it is mounted: what reads them (its places, its
/// props' filters, its wraps) reads that one list and follows it, changed
/// only when its entries are, where each read looked them up again.
fn followed(
    cx: &mut zgx::compose::Context,
    at: Rc<Selectable>,
    applied: Option<Rc<Applied>>,
) -> Entries {
    // One signal per key its element has, and the one for the rest;
    // while the runtime has no registry, the one telling it was made
    // (a tree built before its first owner).
    let mut keys: Vec<String> = Vec::new();
    keys.extend(at.id.as_ref().map(|id| format!("#{id}")));
    keys.extend(at.hook.as_ref().map(|hook| format!("hook:{hook}")));
    keys.push(String::new());
    let runtime = cx.runtime();
    let here = runtime.signal(Same(Rc::from([])));
    let weak = runtime.downgrade();
    // The keys' signals, found once the registry is there (each is kept
    // by it as it is made: never another for one key).
    let mut told: Vec<zgx::reactive::Signal<u32>> = Vec::new();
    let writes = here.clone();
    let follows = runtime.effect_now(move || {
        let Some(runtime) = weak.upgrade() else {
            return;
        };
        let Some(registry) = Registry::existing(&runtime) else {
            crate::registry::made_signal(&runtime).get();
            return;
        };
        if told.is_empty() {
            told.extend(keys.iter().map(|key| registry.native_signal(&runtime, key)));
        }
        for signal in &told {
            signal.get();
        }
        let now = registry.native_at(&at, applied.as_deref());
        writes.set(Same(now.into()));
    });
    cx.retain(follows);
    Rc::new(move || here.with(|here| here.0.clone()))
}
/// A mount point's entries as it follows them: the same while each is the
/// same entry, in the same order.
struct Same(Rc<[Rc<HookContribution>]>);
impl PartialEq for Same {
    fn eq(&self, other: &Self) -> bool {
        self.0.len() == other.0.len()
            && self
                .0
                .iter()
                .zip(other.0.iter())
                .all(|(a, b)| Rc::ptr_eq(a, b))
    }
}

/// A mount point's element and what is in its place (`held`, a box made
/// once, mounted at `held_at`) inside what owners wrap it in, the lowest
/// priority innermost: as wraps come and go they are built again and the
/// box moves into them, its state kept (`compose::portable_adopting`:
/// portable from its first move, nothing before). In a region of its own,
/// the box its one child: what moves it out moves nothing else.
fn wrapped(
    held: View,
    held_at: Rc<std::cell::Cell<Option<zgx::scene::NodeId>>>,
    entries: Entries,
    applied: Option<Rc<Applied>>,
) -> View {
    thread_local!(static NEXT: std::cell::Cell<u64> = const { std::cell::Cell::new(0) });
    let key: Rc<str> = NEXT
        .with(|next| {
            next.set(next.get() + 1);
            format!("\0point:{}", next.get())
        })
        .into();
    let (keys_of, mut held) = (entries.clone(), Some(held));
    zgx::compose::keyed(
        move || {
            vec![
                keys_of()
                    .iter()
                    .filter(|hook| hook.wraps().is_some())
                    .map(Keyed::of)
                    .collect::<Vec<Keyed>>(),
            ]
        },
        move |wraps, cx| {
            let element = match held.take() {
                // As it is, the first time.
                Some(held) => held,
                None => zgx::compose::portable_adopting(key.clone(), held_at.get(), div()),
            };
            if wraps.is_empty() {
                return element;
            }
            let base = std::cell::RefCell::new(Some(element));
            let mut made: crate::lower::Make =
                Rc::new(move || base.borrow_mut().take().unwrap_or_else(div));
            let now = entries();
            for hook in wraps
                .iter()
                .filter_map(|key| now.iter().find(|hook| Keyed::of(hook) == *key))
            {
                let (hook, inner) = (hook.clone(), made);
                let (applied, runtime) = (applied.clone(), cx.runtime());
                made = Rc::new(move || {
                    let path = Applied::inside(applied.as_ref(), &hook);
                    match hook.wraps() {
                        Some(crate::node::WrapFn::Rust(f)) => {
                            let (f, inside) = (f.clone(), inner.clone());
                            let build: Rc<dyn Fn() -> View> = Rc::new(move || f(inside()));
                            host_built(&build, path)
                        }
                        // A script owner's, built in its own host.
                        _ => crate::registry::script_wrap(&runtime, &hook, path, inner.clone())
                            .unwrap_or_else(|| inner()),
                    }
                });
            }
            made()
        },
    )
    .display_contents()
}

/// A native owner's entry as a mount point keys it: by itself, weak.
#[derive(Clone)]
struct Keyed(std::rc::Weak<HookContribution>);
impl Keyed {
    fn of(hook: &Rc<HookContribution>) -> Self {
        Keyed(Rc::downgrade(hook))
    }
}
impl PartialEq for Keyed {
    fn eq(&self, other: &Self) -> bool {
        self.0.ptr_eq(&other.0)
    }
}
impl Eq for Keyed {}
impl std::hash::Hash for Keyed {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        (self.0.as_ptr() as usize).hash(state);
    }
}

/// A view Rust built that selectors find (`View::id`, `class`, `hook`,
/// with its `role` and accessible label): a mount point, as a native
/// tree's named element is, while the thread has a registry (made as its
/// first registry is: `zgx::compose::set_targeting`). What native owners
/// add goes before and after it, in its place, as its first or last child
/// (an element, not a component), and its props through their filters, at
/// once wherever it is mounted. Inside what an owner added, it takes no
/// entry of that owner's, nor of the hook that added it.
pub(crate) fn targeted(view: View) -> View {
    if !crate::registry::any() {
        return view;
    }
    let found = view.targets();
    let at = Selectable {
        id: found.id.map(str::to_owned),
        hook: found.hook.map(str::to_owned),
        role: found
            .role
            .map(|role| crate::driver::role_name(role).to_owned()),
        name: found.label.map(str::to_owned),
        classes: found
            .classes
            .split_whitespace()
            .map(str::to_owned)
            .collect(),
        gated: false,
        kids: Vec::new(),
    };
    // A text's content passes through what filters `text` there.
    let filtering: Filtering = Rc::default();
    let reads = filtering.clone();
    let view = view.filter_text(move |text| {
        let entries = reads.borrow().clone();
        match entries {
            Some(entries) => {
                match filtered(&entries(), Filtered::Text, crate::Value::Str(text.into())) {
                    crate::Value::Str(text) => text.to_string(),
                    crate::Value::Nil => String::new(),
                    other => other.to_string(),
                }
            }
            None => text,
        }
    });
    mount_point(view, Rc::new(at), Some(filtering), true)
}
