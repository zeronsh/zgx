//! Mount points outside a script's tree: a native tree's named elements
//! (`native`, zgx-c's callers) and the spots a Rust view marks
//! ([`point`]). What native owners add at one applies at once, as it is
//! added and as it is taken back: before and after it, in its place, as
//! its first or last child, and its props through their filters. None of
//! it links the script engine: a script owner's entries are read by the
//! script side alone (`lower`).
use std::rc::Rc;

use zgx::compose::{View, prelude::*};

use crate::node::{Filtered, HookContribution, Piece, Place};
use crate::registry::{Applied, AppliedHere, Registry};

/// What selectors match of an element outside a script's tree, kept past
/// its build (a native tree's `extra::ID`, `CLASS`, `HOOK`, `ROLE`,
/// `LABEL`; a button's role, a literal text's name; a point's names).
#[derive(Default)]
pub(crate) struct Selectable {
    pub id: Option<String>,
    pub hook: Option<String>,
    pub role: Option<String>,
    pub name: Option<String>,
    pub classes: Vec<String>,
}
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
pub(crate) type Entries = Rc<dyn Fn() -> Vec<Rc<HookContribution>>>;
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

/// A native element's styles and click handler through what filters them
/// at it (`entries`), followed as they change. A style's first filter is
/// given nil: a native element's own style isn't read back. A click's
/// filters are called with no arguments (`on_click = function(original)`).
fn native_filtered(element: View, entries: &Entries) -> View {
    use crate::node::{Adds, FilterFn};
    let styles_of = entries.clone();
    let element = element.more_style(move |out| {
        let mut values: Vec<(crate::node::Prop, crate::Value)> = Vec::new();
        for hook in styles_of() {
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
                        values.push((prop, crate::Value::Nil));
                        values.len() - 1
                    }
                };
                let value = std::mem::replace(&mut values[at].1, crate::Value::Nil);
                values[at].1 = match f {
                    FilterFn::Rust(f) => f(value),
                    FilterFn::Lua(_) => crate::registry::script_filter(&hook, f, value),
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
    let clicks_of = entries.clone();
    element.filter_click(move |original, modifiers| {
        let original = original.clone();
        let mut call: crate::registry::Call = Rc::new(move |_| {
            original(modifiers);
            crate::Value::Nil
        });
        // Each wraps those before it: the last by order is called first.
        for hook in clicks_of() {
            let Adds::Filters(filters) = &hook.adds else {
                continue;
            };
            for (what, f) in filters {
                if *what != Filtered::On("on_click") {
                    continue;
                }
                let (inner, hook, f) = (call.clone(), hook.clone(), f.clone());
                call = Rc::new(move |args| match &f {
                    FilterFn::Rust(f) => match f(crate::Value::List(args.as_slice().into())) {
                        crate::Value::Nil => crate::Value::Nil,
                        crate::Value::List(args) => inner(args.to_vec()),
                        one => inner(vec![one]),
                    },
                    FilterFn::Lua(_) => {
                        crate::registry::script_handler(&hook, &f, inner.clone(), args)
                    }
                });
            }
        }
        call(Vec::new());
    })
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
pub(crate) fn mount_point(
    element: View,
    at: Rc<Selectable>,
    filtering: Option<Filtering>,
    inside: bool,
) -> View {
    component(move |cx| {
        // One signal per key its element has, and the one for the rest;
        // while the runtime has no registry, the one telling it was made
        // (a tree built before its first owner).
        let mut keys: Vec<String> = Vec::new();
        keys.extend(at.id.as_ref().map(|id| format!("#{id}")));
        keys.extend(at.hook.as_ref().map(|hook| format!("hook:{hook}")));
        keys.push(String::new());
        // The path it is built on: none in the app's own view.
        let applied = cx.try_service::<AppliedHere>().map(|here| here.0.clone());
        let runtime = cx.runtime().downgrade();
        let entries: Entries = {
            let (at, applied) = (at.clone(), applied.clone());
            Rc::new(move || -> Vec<Rc<HookContribution>> {
                let Some(runtime) = runtime.upgrade() else {
                    return Vec::new();
                };
                let Some(registry) = Registry::existing(&runtime) else {
                    crate::registry::made_signal(&runtime).get();
                    return Vec::new();
                };
                for key in &keys {
                    registry.native_signal(&runtime, key).get();
                }
                registry.native_at(&at, applied.as_deref())
            })
        };
        // Its text reads them as it mounts, after this.
        if let Some(filtering) = &filtering {
            *filtering.borrow_mut() = Some(entries.clone());
        }
        let element = native_filtered(element, &entries);
        let placed = |place: Place| {
            let (keys_of, built_of, applied) = (entries.clone(), entries.clone(), applied.clone());
            zgx::compose::keyed(
                move || {
                    let entries = keys_of();
                    // Of what goes in its place, the last in the registry's
                    // order: a removal shows nothing.
                    if place == Place::Replace {
                        return entries
                            .iter()
                            .rev()
                            .find(|hook| hook.in_place().is_some())
                            .filter(|hook| hook.placed(Place::Replace).is_some())
                            .map(Keyed::of)
                            .into_iter()
                            .collect();
                    }
                    entries
                        .iter()
                        .filter(|hook| hook.placed(place).is_some())
                        .map(Keyed::of)
                        .collect::<Vec<Keyed>>()
                },
                move |key, cx| {
                    let entries = built_of();
                    let hook = entries.iter().find(|hook| Keyed::of(hook) == key);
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
                },
            )
            .display_contents()
        };
        let element = match inside && element.holds_children() {
            true => element
                .first_child(placed(Place::Prepend))
                .child(placed(Place::Append)),
            false => element,
        };
        let replaced = entries.clone();
        // In its place while shown (`display_contents` set by the style,
        // which `hidden` would not override).
        let held_at: Rc<std::cell::Cell<Option<zgx::scene::NodeId>>> = Rc::default();
        let held = div().child(element).reactive_style(move || {
            let styles = zgx::style::Styles::new();
            let entries = replaced();
            let gone = entries.iter().any(|hook| hook.in_place().is_some())
                || filtered(&entries, Filtered::Hidden, crate::Value::Bool(false))
                    == crate::Value::Bool(true);
            match gone {
                true => styles.hidden(),
                false => styles.display_contents(),
            }
        });
        // What wraps it holds what is in its place too: the element (or
        // what replaces it), then the wraps, as in a script's tree.
        let base = {
            let at = held_at.clone();
            div()
                .display_contents()
                .child(held)
                .child(placed(Place::Replace))
                .on_mount(move |handle| at.set(Some(handle.node())))
        };
        div()
            .display_contents()
            .child(placed(Place::Before))
            .child(wrapped(base, held_at, entries.clone(), applied.clone()))
            .child(placed(Place::After))
    })
}

/// A native tree's element (`held`, made once, mounted at `held_at`) inside
/// what owners wrap it in at its mount point, the lowest priority
/// innermost: as wraps come and go they are built again and the element
/// moves into them, its state kept (`compose::portable_adopting`: portable
/// from its first move, nothing before).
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
            let element = std::cell::RefCell::new(Some(element));
            let mut made: crate::lower::Make =
                Rc::new(move || element.borrow_mut().take().unwrap_or_else(div));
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

/// A spot in a view Rust builds that native owners' targets reach, by
/// `names` (`"#sidebar"`, `"#save .primary"`, `"hook:toolbar.add"`,
/// `role:button "Save"`: one part, as a native tree's element is named):
/// what they add goes before and after `build`'s view, in its place, and
/// as its first or last child (its view an element, not a component), at
/// once wherever it is mounted, as on a native tree's named element.
/// Inside what an owner added, it takes no entry of that owner's, nor of
/// the hook that added it.
///
/// # Panics
/// If `names` is no one-part selector: they are the code's own.
#[doc(hidden)]
pub fn point(names: &str, build: impl FnOnce() -> View) -> View {
    let target = crate::driver::Static::parse(names)
        .ok()
        .filter(|target| target.ancestors.is_empty())
        .unwrap_or_else(|| panic!("`point` names one element: {names:?} is no one-part selector"));
    let at = Selectable {
        id: target.id.clone(),
        hook: target.hook.clone(),
        role: target.role.clone(),
        name: target.text.clone(),
        classes: target.classes.clone(),
    };
    // A text's content passes through what filters `text` there.
    let filtering: Filtering = Rc::default();
    let reads = filtering.clone();
    let view = build().filter_text(move |text| {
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
