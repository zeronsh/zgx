//! Subtrees moved rather than built again (`compose::portable`): one
//! mounted under a key that its region takes out is parked, kept whole
//! (its nodes, its state, its effects), and the next mount of that key takes
//! it back under its new parent. What is still parked as the next frame is
//! prepared goes as any removal does. An app that mounts no portable pays
//! one test of a counter per removal, and nothing per frame.
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use crate::scene::{NodeId, NodeMap};

/// A `Ui`'s portables (`UiStorage::portables`).
#[derive(Default)]
pub(crate) struct Portables {
    /// How many are mounted or parked: zero, removals look no further.
    pub(crate) live: Cell<u32>,
    /// Whether any is parked (the next frame's preparation disposes it).
    pub(crate) any_parked: Cell<bool>,
    pub(crate) state: RefCell<State>,
}
#[derive(Default)]
pub(crate) struct State {
    /// Each portable's root, and its key.
    pub(crate) roots: NodeMap<Rc<str>>,
    /// Each key's root, mounted or parked.
    pub(crate) keys: HashMap<Rc<str>, NodeId>,
    /// The keys parked: out of the tree, waiting to be mounted again.
    pub(crate) parked: Vec<Rc<str>>,
    /// Roots moved from where they were mounted to a new mount of their key
    /// before their old region took them out: that region's removal of one
    /// finds it gone (`Portables::moved_away`).
    pub(crate) moved: Vec<NodeId>,
}
impl Portables {
    /// `root`, just mounted as `key`'s.
    pub(crate) fn mounted(&self, key: Rc<str>, root: NodeId) {
        let mut state = self.state.borrow_mut();
        state.roots.insert(root, key.clone());
        if state.keys.insert(key, root).is_none() {
            self.live.set(self.live.get() + 1);
        }
    }
    /// `key`'s root, if one is mounted or parked: taken out of the parked,
    /// or, still mounted (`attached`), noted as moved away from there.
    pub(crate) fn take(&self, key: &str, attached: bool) -> Option<NodeId> {
        let mut state = self.state.borrow_mut();
        let root = *state.keys.get(key)?;
        state.parked.retain(|parked| &**parked != key);
        if attached {
            state.moved.push(root);
            // Forgotten as the next frame is prepared.
            self.any_parked.set(true);
        }
        Some(root)
    }
    /// Whether `root`, about to be removed by the region it was mounted in,
    /// moved to its key's new mount: nothing of it to remove.
    pub(crate) fn moved_away(&self, root: NodeId) -> bool {
        let mut state = self.state.borrow_mut();
        let at = state.moved.iter().position(|moved| *moved == root);
        at.map(|at| state.moved.swap_remove(at)).is_some()
    }
    /// The portable roots among `ids` (a subtree about to go), in its order.
    pub(crate) fn roots_in(&self, ids: &[NodeId]) -> Vec<NodeId> {
        let state = self.state.borrow();
        ids.iter()
            .copied()
            .filter(|id| state.roots.contains_key(id))
            .collect()
    }
    /// `root`, taken out of the tree, waiting.
    pub(crate) fn park(&self, root: NodeId) {
        let mut state = self.state.borrow_mut();
        if let Some(key) = state.roots.get(&root).cloned()
            && !state.parked.contains(&key)
        {
            state.parked.push(key);
            self.any_parked.set(true);
        }
    }
    /// The portables among `ids` (a parked subtree going whole) forgotten:
    /// what is inside one goes with it, never parked in its turn.
    pub(crate) fn forget_in(&self, ids: &[NodeId]) {
        let mut state = self.state.borrow_mut();
        for id in ids {
            let Some(key) = state.roots.remove(id) else {
                continue;
            };
            if state.keys.get(&key) == Some(id) {
                state.keys.remove(&key);
                state.parked.retain(|parked| *parked != key);
                self.live.set(self.live.get() - 1);
            }
        }
    }
    /// The roots parked, each forgotten: the caller removes them.
    pub(crate) fn take_parked(&self) -> Vec<NodeId> {
        self.any_parked.set(false);
        let mut state = self.state.borrow_mut();
        state.moved.clear();
        let parked = std::mem::take(&mut state.parked);
        let mut roots = Vec::with_capacity(parked.len());
        for key in parked {
            if let Some(root) = state.keys.remove(&key) {
                state.roots.remove(&root);
                self.live.set(self.live.get() - 1);
                roots.push(root);
            }
        }
        roots
    }
}
