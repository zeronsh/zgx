// zgx patch: a grid's rows chosen are UIA's selection: each row a
// SelectionItem, and the grid's Selection names them, as a Win32 list
// view's items and selection do.

use accesskit::{ActivationHandler, Node, NodeId, Role, Tree, TreeId, TreeUpdate};
use windows::Win32::System::Variant::VARIANT;

use super::{simple::NullActionHandler, *};

const WINDOW_ID: NodeId = NodeId(0);

struct GridActivationHandler;

impl ActivationHandler for GridActivationHandler {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        let mut root = Node::new(Role::Window);
        root.set_children(vec![NodeId(1)]);
        let mut grid = Node::new(Role::Grid);
        grid.set_label("Fruits");
        grid.set_multiselectable();
        grid.set_children(vec![NodeId(2), NodeId(3), NodeId(4)]);
        let mut nodes = vec![(WINDOW_ID, root), (NodeId(1), grid)];
        for (id, name, chosen) in [(2, "Apple", true), (3, "Pear", false), (4, "Plum", true)] {
            let mut row = Node::new(Role::Row);
            row.set_label(name);
            row.set_selected(chosen);
            nodes.push((NodeId(id), row));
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
fn a_grids_chosen_rows_are_its_selection() -> Result<()> {
    super::scope(
        "Grid selection test",
        GridActivationHandler,
        NullActionHandler,
        |s| {
            for name in ["Apple", "Pear"] {
                let available = unsafe {
                    find(s, name)?.GetCurrentPropertyValue(UIA_IsSelectionItemPatternAvailablePropertyId)
                }?;
                assert!(bool::try_from(&available)?, "{name} is a selection item");
            }
            let selection: IUIAutomationSelectionPattern =
                unsafe { find(s, "Fruits")?.GetCurrentPatternAs(UIA_SelectionPatternId) }?;
            let chosen = unsafe { selection.GetCurrentSelection() }?;
            let mut names = Vec::new();
            for index in 0..unsafe { chosen.Length() }? {
                names.push(unsafe { chosen.GetElement(index)?.CurrentName() }?.to_string());
            }
            assert_eq!(names, ["Apple", "Plum"]);
            Ok(())
        },
    )
}
