//! What scripts add at the app: one registry the host keeps, every
//! script's additions held under its owner, not frozen into one load.
//!
//! A load registers what each script it runs added (`ui.contribute`,
//! `ui.filter`) in place of what that script had added, and takes back
//! what a script no longer loaded had. The lowering reads a snapshot of
//! it, indexed as before (`lower::Hooks`, `node::Slots`), so an element
//! pays what it paid when contributions were collected per load: nothing
//! registered, one length compare.
//!
//! Order on a target never comes from when an owner registered (which is
//! load order): entries are ordered by their order number (0 unless
//! given), then by their owner's name, then as their owner added them.
//! Where several replace one element, the last in that order shows.

use std::collections::BTreeMap;
use std::rc::Rc;

use crate::node::{HookContribution, Node, Slots};

/// What one owner added: to named slots, and at the app's elements.
#[derive(Clone, Default)]
struct Owned {
    slots: Vec<(String, Rc<Node>)>,
    hooks: Vec<Rc<HookContribution>>,
}

/// Every owner's additions, by owner name (`BTreeMap`: the order names
/// give is the order entries apply in).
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
        slots: Vec<(String, Rc<Node>)>,
        hooks: Vec<HookContribution>,
    ) {
        if slots.is_empty() && hooks.is_empty() {
            self.owners.remove(&owner);
            return;
        }
        let hooks = hooks.into_iter().map(Rc::new).collect();
        self.owners.insert(owner, Owned { slots, hooks });
    }
    /// Takes back what every owner `keep` refuses added.
    pub(crate) fn retain(&mut self, mut keep: impl FnMut(&str) -> bool) {
        self.owners.retain(|owner, _| keep(owner));
    }
    /// The slots' contributions and the hooks, indexed for the lowering,
    /// each in the registry's order.
    pub(crate) fn snapshot(&self) -> (Slots, crate::lower::Hooks) {
        let mut slots = Slots::new();
        let mut hooks: Vec<(i32, Rc<HookContribution>)> = Vec::new();
        for (owner, owned) in &self.owners {
            for (slot, node) in &owned.slots {
                slots.entry(slot.clone()).or_default().push((
                    owner.clone(),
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
