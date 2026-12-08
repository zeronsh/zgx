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
use crate::node::{Adds, FilterFn, Filtered, HookContribution, Piece, Place};

/// Where a contribution goes against the element its target names:
/// beside it, in its place, as its first or last child, or nothing in its
/// place (`Remove`: a script's element isn't built, and taken back it is
/// built fresh; a native tree's or a [`crate::point`]'s, made once, is
/// hidden as if it weren't there, with no room, accessible node, focus,
/// hits, paint or work a frame, and taken back it shows again, its state
/// kept), or around it (`Wrap`: the builder is given the element).
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    Before,
    After,
    Replace,
    Prepend,
    Append,
    Remove,
    Wrap,
}

/// What [`Composition::contribute`] builds from: `|| View` for a view of
/// its own (every place but `Wrap`), `|el: View| View` for what it makes
/// of the element (`Wrap`). Given the other kind, nothing is added
/// (`ComposeError::BadProp`).
#[doc(hidden)]
pub trait Builds<Kind> {
    #[doc(hidden)]
    fn into_adds(self, place: Placement) -> Option<Adding>;
}
/// What a builder adds at its place ([`Builds`]), opaque.
#[doc(hidden)]
pub struct Adding(Adds);
#[doc(hidden)]
pub enum Own {}
#[doc(hidden)]
pub enum Around {}
impl<F: Fn() -> View + 'static> Builds<Own> for F {
    fn into_adds(self, place: Placement) -> Option<Adding> {
        let place = match place {
            Placement::Before => Place::Before,
            Placement::After => Place::After,
            Placement::Replace => Place::Replace,
            Placement::Prepend => Place::Prepend,
            Placement::Append => Place::Append,
            Placement::Remove => return Some(Adding(Adds::Remove)),
            Placement::Wrap => return None,
        };
        Some(Adding(Adds::Node(place, Piece::Built(Rc::new(self)))))
    }
}
impl<F: Fn(View) -> View + 'static> Builds<Around> for F {
    fn into_adds(self, place: Placement) -> Option<Adding> {
        (place == Placement::Wrap)
            .then(|| Adding(Adds::Wrap(crate::node::WrapFn::Rust(Rc::new(self)))))
    }
}

/// An owner native code made ([`Composition::owner`]): what it adds is
/// its own, taken back together ([`Composition::retract`]). Its number is
/// never given again, so an owner taken back stays taken back.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Owner(u64);
impl Owner {
    /// Its number, for a caller in another language (zgx-c).
    pub fn raw(self) -> u64 {
        self.0
    }
    /// The owner numbered `raw` ([`Owner::raw`]); any number is safe to
    /// give: one no owner has is refused (`ComposeError::StaleOwner`).
    pub fn from_raw(raw: u64) -> Self {
        Owner(raw)
    }
}

/// Why a change to the composition was refused: nothing changed.
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ComposeError {
    /// The owner was taken back ([`Composition::retract`]), or is another
    /// runtime's.
    StaleOwner,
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
            ComposeError::StaleOwner => write!(f, "the owner was taken back"),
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
    pub fn of(runtime: &zgx::reactive::Runtime) -> Self {
        Composition {
            registry: Registry::of(runtime),
        }
    }
    /// A new owner, named `name`: what owners add at one element goes by
    /// priority, then by owner (scripts', then native owners' by name).
    pub fn owner(&self, name: &str) -> Owner {
        Owner(self.registry.owner(name))
    }
    /// `build`'s view `place`d at each element `target` names (a selector,
    /// `#id`, `hook:name`, `role:button "Save"`, `a >> b`), built each
    /// time one mounts (never for `Placement::Remove`). For
    /// `Placement::Wrap`, `build` is `|el: View| View`: the element, as
    /// the layers beneath leave it, inside what it makes; wraps stack by
    /// `priority`, the lowest innermost, and the element keeps its state
    /// as they come and go. Among other owners' at one element it goes by
    /// `priority` (lower first), then by owner, then as `owner` added. It
    /// applies at any owner's elements but its own, and never inside what
    /// it built.
    pub fn contribute<Kind>(
        &self,
        owner: Owner,
        target: &str,
        place: Placement,
        priority: i32,
        build: impl Builds<Kind>,
    ) -> Result<(), ComposeError> {
        let Adding(adds) = build
            .into_adds(place)
            .ok_or_else(|| ComposeError::BadProp(format!("{place:?}")))?;
        self.add(owner, target, priority, adds)
    }
    /// The `prop` (text, label, hidden, disabled, tooltip, items, order,
    /// class, any style, or a handler) of each element `target` names
    /// passed through `f`, after the filters before it (by `priority`,
    /// owner, as added). A style's value is as a script writes it (a
    /// number, `"50%"`, `"#rrggbbaa"`); a handler's (`on_click`) is what it
    /// is called with, as a list, and what `f` returns is what the
    /// element's is called with (nil: it isn't).
    /// What `f` reads of the app's state (a signal, a script's state) runs
    /// it again as it changes, as a script's filter is.
    pub fn filter(
        &self,
        owner: Owner,
        target: &str,
        prop: &str,
        priority: i32,
        f: impl Fn(Value) -> Value + 'static,
    ) -> Result<(), ComposeError> {
        let filtered =
            Filtered::parse(prop).ok_or_else(|| ComposeError::BadProp(prop.to_owned()))?;
        self.add(
            owner,
            target,
            priority,
            Adds::Filters(vec![(filtered, FilterFn::Rust(Rc::new(f)))]),
        )
    }
    fn add(
        &self,
        owner: Owner,
        target: &str,
        priority: i32,
        adds: Adds,
    ) -> Result<(), ComposeError> {
        let registry = &self.registry;
        let name = registry.name(owner.0).ok_or(ComposeError::StaleOwner)?;
        let target = crate::driver::Static::parse(target).map_err(ComposeError::BadTarget)?;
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
        if registry.add(owner.0, hook) {
            registry.changed();
        }
        Ok(())
    }
    /// Everything `owner` added, taken back, and the owner ended: what it
    /// added drops (the views' builders, the filters, what they hold).
    pub fn retract(&self, owner: Owner) -> Result<(), ComposeError> {
        if self.registry.name(owner.0).is_none() {
            return Err(ComposeError::StaleOwner);
        }
        if self.registry.retract(owner.0) {
            self.registry.changed();
        }
        Ok(())
    }
}
