//! What native code adds at the app's elements while it shows: owners of
//! its own, beside the scripts' (`registry`), each adding views before,
//! after or in place of the elements a selector names, or passing their
//! props through functions, and taking all of it back at once.
//!
//! Each change shows where it applies alone: the elements its target names
//! build again, what is beside them and their state kept (a mount point
//! keys what it shows). The first contribution, and one whose target
//! names neither an id nor a hook (or a `>>` part none had) where the
//! interface was built without, build the interface again, once.

use std::rc::{Rc, Weak};

use crate::registry::Registry;

use zgx::compose::View;

use crate::Value;
use crate::node::{Adds, FilterFn, Filtered, HookContribution, Piece, Place as At};

/// Where a contribution goes against the element its target names:
/// beside it, in its place, as its first or last child, or nothing in its
/// place (`Remove`: a script's element isn't built, and taken back it is
/// built fresh; a native tree's or a Rust view's, made once, is
/// hidden as if it weren't there, with no room, accessible node, focus,
/// hits, paint or work a frame, and taken back it shows again, its state
/// kept), or around it (`Wrap`: the builder is given the element).
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Before,
    After,
    Replace,
    Prepend,
    Append,
    Remove,
    Wrap,
}

/// What [`Owner::contribute`] builds from: `|| View` for a view of
/// its own (every place but `Wrap`), `|el: View| View` for what it makes
/// of the element (`Wrap`). Given the other kind, nothing is added
/// (`ComposeError::BadProp`).
#[doc(hidden)]
pub trait Builds<Kind> {
    #[doc(hidden)]
    fn into_adds(self, place: Place) -> Option<Adding>;
}
/// What a builder adds at its place ([`Builds`]), opaque.
#[doc(hidden)]
pub struct Adding(Adds);
#[doc(hidden)]
pub enum Own {}
#[doc(hidden)]
pub enum Around {}
impl<F: Fn() -> View + 'static> Builds<Own> for F {
    fn into_adds(self, place: Place) -> Option<Adding> {
        let place = match place {
            Place::Before => At::Before,
            Place::After => At::After,
            Place::Replace => At::Replace,
            Place::Prepend => At::Prepend,
            Place::Append => At::Append,
            Place::Remove => return Some(Adding(Adds::Remove)),
            Place::Wrap => return None,
        };
        Some(Adding(Adds::Node(place, Piece::Built(Rc::new(self)))))
    }
}
impl<F: Fn(View) -> View + 'static> Builds<Around> for F {
    fn into_adds(self, place: Place) -> Option<Adding> {
        (place == Place::Wrap).then(|| Adding(Adds::Wrap(crate::node::WrapFn::Rust(Rc::new(self)))))
    }
}

/// An owner native code made ([`Composition::owner`]): what it adds is
/// its own, and all of it is taken back at once as the owner drops (or
/// [`Owner::retract`]). Neither `Copy` nor `Clone`: one handle, one
/// taking back.
#[doc(hidden)]
#[derive(Debug)]
pub struct Owner {
    number: u64,
    /// Not kept alive by its owners: with the runtime gone, nothing is
    /// left to take back.
    registry: Weak<Registry>,
}
impl Owner {
    /// `build`'s view `place`d at each element `target` names (a selector,
    /// `#id`, `.class`, `hook:name`, `role:button "Save"`, `a >> b`), built
    /// each time one mounts (never for `Place::Remove`). For `Place::Wrap`,
    /// `build` is `|el: View| View`: the element, as the layers beneath
    /// leave it, inside what it makes; wraps stack by priority, the lowest
    /// innermost, and the element keeps its state as they come and go.
    /// Among other owners' at one element it goes by priority (0 here;
    /// another by [`Owner::priority`]), lower first, then by owner, then
    /// as this owner added. It applies at any owner's elements but its
    /// own, and never inside what it built.
    pub fn contribute<Kind>(
        &self,
        target: &str,
        place: Place,
        build: impl Builds<Kind>,
    ) -> Result<(), ComposeError> {
        self.priority(0).contribute(target, place, build)
    }
    /// The `prop` (text, label, hidden, disabled, tooltip, items, order,
    /// class, any style, or a handler) of each element `target` names
    /// passed through `f`, after the filters before it (by priority, owner,
    /// as added). The general form: `f` is given the prop's [`Value`] as a
    /// script sees it, and returns one. A style's value is as a script
    /// writes it (a number, `"50%"`, `"#rrggbbaa"`); a handler's
    /// (`on_click`) is what it is called with, as a list, and what `f`
    /// returns is what the element's is called with (nil: it isn't); the
    /// typed forms (`filter_text`, `filter_bool`, `filter_number`,
    /// `filter_handler`, `filter_style`) take one kind of prop each, as
    /// C's and Odin's do.
    /// What `f` reads of the app's state (a signal, a script's state) runs
    /// it again as it changes, as a script's filter is.
    pub fn filter(
        &self,
        target: &str,
        prop: &str,
        f: impl Fn(Value) -> Value + 'static,
    ) -> Result<(), ComposeError> {
        self.priority(0).filter(target, prop, f)
    }
    /// Text prop `prop` (`text`, `label`, `tooltip`, `class`, a style as
    /// text: a colour's `"#rrggbbaa"`, `"50%"`; or `order`: the children's
    /// keys, each its id or else its place from 1, apart by spaces, given
    /// back in the order they go) as `f` gives it; where the element has
    /// none, `f` is given `""`, and `""` back leaves it none. Another prop
    /// is `ComposeError::BadProp`.
    pub fn filter_text(
        &self,
        target: &str,
        prop: &str,
        f: impl Fn(&str) -> String + 'static,
    ) -> Result<(), ComposeError> {
        self.priority(0).filter_text(target, prop, f)
    }
    /// Yes-or-no prop `prop` (`hidden` or `disabled`) as `f` gives it.
    pub fn filter_bool(
        &self,
        target: &str,
        prop: &str,
        f: impl Fn(bool) -> bool + 'static,
    ) -> Result<(), ComposeError> {
        self.priority(0).filter_bool(target, prop, f)
    }
    /// A style's number (`w`, `opacity`, `p`…) as `f` gives it: given the
    /// element's own, NaN where it sets none.
    pub fn filter_number(
        &self,
        target: &str,
        prop: &str,
        f: impl Fn(f64) -> f64 + 'static,
    ) -> Result<(), ComposeError> {
        self.priority(0).filter_number(target, prop, f)
    }
    /// Handler `prop` (`on_click`, `on_press`, `on_key`…): as it is
    /// called, the element's runs, with what it was called with, if `f`
    /// says so.
    pub fn filter_handler(
        &self,
        target: &str,
        prop: &str,
        f: impl Fn() -> bool + 'static,
    ) -> Result<(), ComposeError> {
        self.priority(0).filter_handler(target, prop, f)
    }
    /// Style `prop` (`bg`, `w`, `opacity`…, by its script name) as `f`
    /// gives it ([`StyleValue`]): a number, text, yes or no, or none. A
    /// style written as a table (a shadow, a transition) passes by as it
    /// is: [`Owner::filter`] takes it. Another prop is
    /// `ComposeError::BadProp`.
    pub fn filter_style(
        &self,
        target: &str,
        prop: &str,
        f: impl Fn(StyleValue) -> StyleValue + 'static,
    ) -> Result<(), ComposeError> {
        self.priority(0).filter_style(target, prop, f)
    }
    /// This owner adding at `priority` instead of 0: among other owners'
    /// at one element, lower goes first (and a wrap innermost).
    ///
    /// ```ignore
    /// me.priority(10).contribute("#save", Place::After, || text("Last"))?;
    /// ```
    pub fn priority(&self, priority: i32) -> Ranked<'_> {
        Ranked {
            owner: self,
            priority,
        }
    }
    fn add(&self, target: &str, priority: i32, adds: Adds) -> Result<(), ComposeError> {
        let target = crate::driver::Static::parse(target).map_err(ComposeError::BadTarget)?;
        // With the runtime gone, nothing shows what it adds.
        let Some(registry) = self.registry.upgrade() else {
            return Ok(());
        };
        let Some(name) = registry.name(self.number) else {
            return Ok(());
        };
        let hook = HookContribution {
            target,
            adds,
            owner: name.clone(),
            key: name,
            by: None,
            vm: Weak::new(),
            stats: Rc::default(),
            priority,
            site: None,
        };
        if registry.add(self.number, hook) {
            registry.changed();
        }
        Ok(())
    }
    /// Everything it added, taken back now, as dropping it does.
    pub fn retract(self) {}
    /// Its number, for a caller in another language (zgx-c), which then
    /// holds it: nothing is taken back until [`Owner::from_raw`] makes the
    /// handle again and it drops.
    pub fn raw(self) -> u64 {
        std::mem::ManuallyDrop::new(self).number
    }
    /// The owner numbered `raw` ([`Owner::raw`]) of `composition`, or none
    /// where it has no such owner (taken back, another runtime's, never
    /// made): any number is safe to give.
    pub fn from_raw(composition: &Composition, raw: u64) -> Option<Self> {
        composition.registry.name(raw)?;
        Some(Owner {
            number: raw,
            registry: Rc::downgrade(&composition.registry),
        })
    }
}
impl Drop for Owner {
    fn drop(&mut self) {
        if let Some(registry) = self.registry.upgrade()
            && registry.retract(self.number)
        {
            registry.changed();
        }
    }
}

/// An owner adding at a priority of its own ([`Owner::priority`]): the
/// owner's ways to add, each at that priority.
#[doc(hidden)]
pub struct Ranked<'a> {
    owner: &'a Owner,
    priority: i32,
}
impl Ranked<'_> {
    /// [`Owner::contribute`], at this priority.
    pub fn contribute<Kind>(
        &self,
        target: &str,
        place: Place,
        build: impl Builds<Kind>,
    ) -> Result<(), ComposeError> {
        let Adding(adds) = build
            .into_adds(place)
            .ok_or_else(|| ComposeError::BadProp(format!("{place:?}")))?;
        self.owner.add(target, self.priority, adds)
    }
    /// [`Owner::filter`], at this priority.
    pub fn filter(
        &self,
        target: &str,
        prop: &str,
        f: impl Fn(Value) -> Value + 'static,
    ) -> Result<(), ComposeError> {
        let filtered =
            Filtered::parse(prop).ok_or_else(|| ComposeError::BadProp(prop.to_owned()))?;
        self.filtered(target, filtered, f)
    }
    /// [`Owner::filter_text`], at this priority.
    pub fn filter_text(
        &self,
        target: &str,
        prop: &str,
        f: impl Fn(&str) -> String + 'static,
    ) -> Result<(), ComposeError> {
        let filtered = taken(prop, |filtered| {
            matches!(
                filtered,
                Filtered::Text
                    | Filtered::Label
                    | Filtered::Tooltip
                    | Filtered::Class
                    | Filtered::Order
                    | Filtered::Style(_)
            )
        })?;
        self.filtered(target, filtered, move |value| match &value {
            Value::List(keys) => order_through(keys, &f),
            Value::Str(text) => Value::Str(f(text).into()),
            Value::Nil => match f("") {
                text if text.is_empty() => Value::Nil,
                text => Value::Str(text.into()),
            },
            _ => value,
        })
    }
    /// [`Owner::filter_bool`], at this priority.
    pub fn filter_bool(
        &self,
        target: &str,
        prop: &str,
        f: impl Fn(bool) -> bool + 'static,
    ) -> Result<(), ComposeError> {
        let filtered = taken(prop, |filtered| {
            matches!(filtered, Filtered::Hidden | Filtered::Disabled)
        })?;
        self.filtered(target, filtered, move |value| match value {
            Value::Bool(on) => Value::Bool(f(on)),
            other => other,
        })
    }
    /// [`Owner::filter_number`], at this priority.
    pub fn filter_number(
        &self,
        target: &str,
        prop: &str,
        f: impl Fn(f64) -> f64 + 'static,
    ) -> Result<(), ComposeError> {
        let filtered = taken(prop, |filtered| matches!(filtered, Filtered::Style(_)))?;
        self.filtered(target, filtered, move |value| match value {
            Value::Num(n) => Value::Num(f(n)),
            Value::Nil => Value::Num(f(f64::NAN)),
            other => other,
        })
    }
    /// [`Owner::filter_handler`], at this priority.
    pub fn filter_handler(
        &self,
        target: &str,
        prop: &str,
        f: impl Fn() -> bool + 'static,
    ) -> Result<(), ComposeError> {
        let filtered = taken(prop, |filtered| matches!(filtered, Filtered::On(_)))?;
        self.filtered(target, filtered, move |args| match f() {
            true => args,
            false => Value::Nil,
        })
    }
    /// [`Owner::filter_style`], at this priority.
    pub fn filter_style(
        &self,
        target: &str,
        prop: &str,
        f: impl Fn(StyleValue) -> StyleValue + 'static,
    ) -> Result<(), ComposeError> {
        let filtered = taken(prop, |filtered| matches!(filtered, Filtered::Style(_)))?;
        self.filtered(target, filtered, move |value| {
            let given = match value {
                Value::Nil => StyleValue::None,
                Value::Bool(on) => StyleValue::Bool(on),
                Value::Num(n) => StyleValue::Number(n),
                Value::Str(text) => StyleValue::Text(text.to_string()),
                other => return other,
            };
            match f(given) {
                StyleValue::None => Value::Nil,
                StyleValue::Bool(on) => Value::Bool(on),
                StyleValue::Number(n) => Value::Num(n),
                StyleValue::Text(text) => Value::Str(text.into()),
            }
        })
    }
    fn filtered(
        &self,
        target: &str,
        filtered: Filtered,
        f: impl Fn(Value) -> Value + 'static,
    ) -> Result<(), ComposeError> {
        self.owner.add(
            target,
            self.priority,
            Adds::Filters(vec![(filtered, FilterFn::Rust(Rc::new(f)))]),
        )
    }
}

/// The prop `prop` names, if a typed filter takes it (`takes`).
fn taken(prop: &str, takes: impl Fn(&Filtered) -> bool) -> Result<Filtered, ComposeError> {
    Filtered::parse(prop)
        .filter(takes)
        .ok_or_else(|| ComposeError::BadProp(prop.to_owned()))
}

/// `order`'s keys (ids, or places from 1) as text apart by spaces, through
/// `f`; what comes back, each word the key it names (an id before a place).
fn order_through(keys: &crate::List, f: impl Fn(&str) -> String) -> Value {
    let key = |key: &Value| match key {
        Value::Str(id) => id.to_string(),
        Value::Num(at) => format!("{at}"),
        other => other.to_string(),
    };
    let text: Vec<String> = keys.iter().map(key).collect();
    let back = f(&text.join(" "));
    let picked: Vec<Value> = back
        .split_whitespace()
        .filter_map(|word| {
            let at = text.iter().position(|k| k == word)?;
            Some(keys.get(at)?.clone())
        })
        .collect();
    Value::List(picked.as_slice().into())
}

/// A style's value as [`Owner::filter_style`] gives and takes it, as a
/// script writes it: a number (`8`, an opacity's `0.5`), text (`"50%"`,
/// `"#rrggbbaa"`, `"$accent"`, `"auto"`), yes or no, or none set.
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq)]
pub enum StyleValue {
    None,
    Bool(bool),
    Number(f64),
    Text(String),
}

/// Why a change to the composition was refused: nothing changed.
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ComposeError {
    /// The target is no selector: why.
    BadTarget(String),
    /// What is filtered is not one of text, label, hidden, disabled,
    /// tooltip, items, order, class, a style or a handler (`on_click`…);
    /// or a contribution's builder is not its place's (`|el| View` for
    /// `Wrap`, `|| View` for the others).
    BadProp(String),
}
impl std::fmt::Display for ComposeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ComposeError::BadTarget(why) => write!(f, "the target is no selector: {why}"),
            ComposeError::BadProp(prop) => write!(
                f,
                "`{prop}` is not taken: a filter takes text, label, hidden, disabled, tooltip, \
                 items, order, class, a style or a handler (`on_click`…), and `Wrap` an \
                 `|el| View`, the other places an `|| View`"
            ),
        }
    }
}
impl std::error::Error for ComposeError {}

/// The runtime's composition ([`crate::ScriptHost::composition`]): what
/// native code adds at the apps of the hosts that read it, by owner.
/// Changes made while an interface builds (in a contribution's builder, a
/// filter, a function a script calls) apply as the build ends, as one
/// change.
#[doc(hidden)]
#[derive(Clone)]
pub struct Composition {
    registry: Rc<Registry>,
}

impl Composition {
    pub(crate) fn new(registry: Rc<Registry>) -> Self {
        Composition { registry }
    }
    /// `runtime`'s composition, made now if no owner made it: what it
    /// adds applies at every host on the runtime that has loaded or loads,
    /// as a host's own ([`crate::ScriptHost::composition`]) does.
    ///
    /// Make it before mounting the Rust views it should find: a view named
    /// by `id`, `class`, `hook` or `label` is a mount point only if it
    /// mounts after the thread has a composition, and one mounted before
    /// stays plain (a script's interface and a native tree build again as
    /// it comes; a Rust view doesn't). A debug build says so, once per
    /// runtime, when its first composition comes after named views mounted.
    pub fn of(runtime: &zgx::reactive::Runtime) -> Self {
        Composition {
            registry: Registry::of(runtime),
        }
    }
    /// A new owner, named `name`: what owners add at one element goes by
    /// priority, then by owner (scripts', then native owners' by name).
    /// What it adds is taken back as it drops.
    pub fn owner(&self, name: &str) -> Owner {
        Owner {
            number: self.registry.owner(name),
            registry: Rc::downgrade(&self.registry),
        }
    }
}
