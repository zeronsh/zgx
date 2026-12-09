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
/// built fresh; a native tree's or a Rust view's, made once, is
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

/// What [`Owner::contribute`] builds from: `|| View` for a view of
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
    /// each time one mounts (never for `Placement::Remove`). For
    /// `Placement::Wrap`, `build` is `|el: View| View`: the element, as
    /// the layers beneath leave it, inside what it makes; wraps stack by
    /// `priority`, the lowest innermost, and the element keeps its state
    /// as they come and go. Among other owners' at one element it goes by
    /// `priority` (lower first), then by owner, then as this owner added.
    /// It applies at any owner's elements but its own, and never inside
    /// what it built.
    pub fn contribute<Kind>(
        &self,
        target: &str,
        place: Placement,
        priority: i32,
        build: impl Builds<Kind>,
    ) -> Result<(), ComposeError> {
        let Adding(adds) = build
            .into_adds(place)
            .ok_or_else(|| ComposeError::BadProp(format!("{place:?}")))?;
        self.add(target, priority, adds)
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
        target: &str,
        prop: &str,
        priority: i32,
        f: impl Fn(Value) -> Value + 'static,
    ) -> Result<(), ComposeError> {
        let filtered =
            Filtered::parse(prop).ok_or_else(|| ComposeError::BadProp(prop.to_owned()))?;
        self.add(
            target,
            priority,
            Adds::Filters(vec![(filtered, FilterFn::Rust(Rc::new(f)))]),
        )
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
