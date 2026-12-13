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
    /// Each portable's root, and its keys: one held directly in another
    /// (nothing between) shares its root, and both keys name it.
    pub(crate) roots: NodeMap<smallvec::SmallVec<[Rc<str>; 1]>>,
    /// Each key's root, mounted or parked. Not std's `RandomState`: every
    /// `Ui` makes one of these, and each `RandomState` made moves the seed
    /// of every one the thread makes after it, so an app's own maps (an
    /// editor's line cache) collided otherwise than before portables.
    pub(crate) keys: HashMap<Rc<str>, NodeId, rustc_hash::FxBuildHasher>,
    /// The roots parked: out of the tree, waiting to be mounted again.
    pub(crate) parked: Vec<NodeId>,
    /// Roots moved from where they were mounted to a new mount of their key
    /// before their old region took them out, and the parent each left:
    /// that region's removal of one finds it gone (`Portables::moved_away`).
    pub(crate) moved: Vec<(NodeId, NodeId)>,
}
impl Portables {
    /// `root`, just mounted as `key`'s.
    pub(crate) fn mounted(&self, key: Rc<str>, root: NodeId) {
        let mut state = self.state.borrow_mut();
        let keys = state.roots.entry(root).or_default();
        if !keys.contains(&key) {
            keys.push(key.clone());
        }
        if state.keys.insert(key, root).is_none() {
            self.live.set(self.live.get() + 1);
        }
    }
    /// `key`'s root, if one is mounted or parked: taken out of the parked,
    /// or, still mounted (under `from`), noted as moved away from there.
    pub(crate) fn take(&self, key: &str, from: Option<NodeId>) -> Option<NodeId> {
        let mut state = self.state.borrow_mut();
        let root = *state.keys.get(key)?;
        state.parked.retain(|parked| *parked != root);
        if let Some(from) = from {
            state.moved.retain(|(moved, _)| *moved != root);
            state.moved.push((root, from));
            // Forgotten as the next frame is prepared.
            self.any_parked.set(true);
        }
        Some(root)
    }
    /// The parent `root` left as it moved to its key's new mount, if it did
    /// since the last frame: its old region, removing it, finds nothing of
    /// it to remove while that parent is there (gone, the region went whole
    /// and the removal is of where it is now).
    pub(crate) fn moved_away(&self, root: NodeId) -> Option<NodeId> {
        let mut state = self.state.borrow_mut();
        let at = state.moved.iter().position(|(moved, _)| *moved == root)?;
        Some(state.moved.swap_remove(at).1)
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
        if state.roots.contains_key(&root) && !state.parked.contains(&root) {
            state.parked.push(root);
            self.any_parked.set(true);
        }
    }
    /// `root`'s keys forgotten, as it goes.
    fn forget(&self, state: &mut State, root: NodeId) -> bool {
        let Some(keys) = state.roots.remove(&root) else {
            return false;
        };
        for key in keys {
            if state.keys.get(&key) == Some(&root) {
                state.keys.remove(&key);
                self.live.set(self.live.get() - 1);
            }
        }
        true
    }
    /// The portables among `ids` (a parked subtree going whole) forgotten:
    /// what is inside one goes with it, never parked in its turn.
    pub(crate) fn forget_in(&self, ids: &[NodeId]) {
        let mut state = self.state.borrow_mut();
        for &id in ids {
            if self.forget(&mut state, id) {
                state.parked.retain(|parked| *parked != id);
            }
        }
    }
    /// The roots parked, each forgotten: the caller removes them.
    pub(crate) fn take_parked(&self) -> Vec<NodeId> {
        self.any_parked.set(false);
        let mut state = self.state.borrow_mut();
        state.moved.clear();
        let parked = std::mem::take(&mut state.parked);
        parked
            .into_iter()
            .filter(|&root| self.forget(&mut state, root))
            .collect()
    }
}
