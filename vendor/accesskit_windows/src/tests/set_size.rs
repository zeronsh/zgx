// zgx patch: an item's size of set is its own, else its container's: a
// tree's items each count their own siblings, as a Win32 tree view's do.

use accesskit::{ActivationHandler, Node, NodeId, Role, Tree, TreeId, TreeUpdate};
use windows::Win32::System::Variant::VARIANT;

use super::{simple::NullActionHandler, *};

const WINDOW_ID: NodeId = NodeId(0);

struct TreeActivationHandler;

impl ActivationHandler for TreeActivationHandler {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        let mut root = Node::new(Role::Window);
        root.set_children(vec![NodeId(1)]);
        let mut tree = Node::new(Role::Tree);
        tree.set_label("Food");
        tree.set_children(vec![NodeId(2), NodeId(3), NodeId(4)]);
        let mut nodes = vec![(WINDOW_ID, root), (NodeId(1), tree)];
        // Fruits (open: Lychee, Persimmon), Vegetables, Grains.
        for (id, name, position, size, level, children) in [
            (2, "Fruits", 0, 3, 1, vec![NodeId(5), NodeId(6)]),
            (3, "Vegetables", 1, 3, 1, vec![]),
            (4, "Grains", 2, 3, 1, vec![]),
            (5, "Lychee", 0, 2, 2, vec![]),
            (6, "Persimmon", 1, 2, 2, vec![]),
        ] {
            let mut item = Node::new(Role::TreeItem);
            item.set_label(name);
            item.set_position_in_set(position);
            item.set_size_of_set(size);
            item.set_level(level);
            item.set_children(children);
            nodes.push((NodeId(id), item));
        }
        Some(TreeUpdate {
            nodes,
            tree: Some(Tree::new(WINDOW_ID)),
            tree_id: TreeId::ROOT,
            focus: WINDOW_ID,
        })
    }
}

fn find(s: &Scope, name: &str) -> Result<IUIAutomationElement> {
    let root = unsafe { s.uia.ElementFromHandle(s.window.0) }?;
    let condition = unsafe {
        s.uia
            .CreatePropertyCondition(UIA_NamePropertyId, &VARIANT::from(BSTR::from(name)))
    }?;
    unsafe { root.FindFirst(TreeScope_Descendants, &condition) }
}

#[test]
fn each_tree_item_counts_its_own_siblings() -> Result<()> {
    super::scope(
        "Set size test",
        TreeActivationHandler,
        NullActionHandler,
        |s| {
            for (name, position, size) in [("Fruits", 1, 3), ("Grains", 3, 3), ("Lychee", 1, 2), ("Persimmon", 2, 2)] {
                let element = find(s, name)?;
                let got = |property| -> Result<i32> {
                    let value = unsafe { element.GetCurrentPropertyValue(property) }?;
                    Ok(i32::try_from(&value)?)
                };
                assert_eq!(
                    (got(UIA_PositionInSetPropertyId)?, got(UIA_SizeOfSetPropertyId)?),
                    (position, size),
                    "{name}"
                );
            }
            Ok(())
        },
    )
}
