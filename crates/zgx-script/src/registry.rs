//! What scripts add at the app: one registry the host keeps, every
//! script's additions held under its owner, not frozen into one load.
//!
//! A whole load holds what each script it runs added (`ui.contribute`,
//! `ui.filter`), so what a script no longer loaded had added is gone; a
//! partial reload replaces the root script's alone. The lowering reads a snapshot of
//! it, indexed as before (`lower::Hooks`, `node::Slots`), so an element
//! pays what it paid when contributions were collected per load: nothing
//! registered, one length compare.
//!
//! Order on a target never comes from when an owner registered (which is
//! load order): entries are ordered by their order number (0 unless
//! given), then by their owner's identity (a file script's path from the
//! app's folder, a code script's name), then as their owner added them.
//! Where several replace one element, the last in that order shows.

use std::collections::BTreeMap;
use std::rc::Rc;

use crate::node::{HookContribution, Node, Slots};

/// What one owner added: to named slots (each with the script's name,
/// which `ui.slot { from }` reads), and at the app's elements.
#[derive(Clone, Default)]
struct Owned {
    slots: Vec<(String, Rc<str>, Rc<Node>)>,
    hooks: Vec<Rc<HookContribution>>,
}

/// Every owner's additions, by its identity (`BTreeMap`: the order
/// identities give is the order entries apply in): a file's path from the
/// app's folder, unique where two scripts share a file name.
#[derive(Clone, Default)]
pub(crate) struct Registry {
    owners: BTreeMap<Rc<str>, Owned>,
}

impl Registry {
    /// What `owner` adds now, in place of what it added before: its slots'
    /// contributions and its hooks, in the order it added them.
    pub(crate) fn register(
        &mut self,
        owner: Rc<str>,
        slots: Vec<(String, Rc<str>, Rc<Node>)>,
        hooks: Vec<HookContribution>,
    ) {
        if slots.is_empty() && hooks.is_empty() {
            self.owners.remove(&owner);
            return;
        }
        let hooks = hooks
            .into_iter()
            .map(|mut hook| {
                hook.key = owner.clone();
                Rc::new(hook)
            })
            .collect();
        self.owners.insert(owner, Owned { slots, hooks });
    }
    /// The slots' contributions and the hooks, indexed for the lowering,
    /// each in the registry's order.
    pub(crate) fn snapshot(&self) -> (Slots, crate::lower::Hooks) {
        let mut slots = Slots::new();
        let mut hooks: Vec<(i32, Rc<HookContribution>)> = Vec::new();
        for owned in self.owners.values() {
            for (slot, name, node) in &owned.slots {
                slots.entry(slot.clone()).or_default().push((
                    name.clone(),
                    node.clone(),
                    Rc::default(),
                ));
            }
            hooks.extend(owned.hooks.iter().map(|hook| (hook.order, hook.clone())));
        }
        // Stable: within one order number, by owner, then as added.
        hooks.sort_by_key(|(order, _)| *order);
        let mut indexed = crate::lower::Hooks::default();
        indexed.extend(hooks.into_iter().map(|(_, hook)| hook));
        (slots, indexed)
    }
}
