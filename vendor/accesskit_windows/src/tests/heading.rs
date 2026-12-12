// zgx patch: UIA's HeadingLevel follows a heading's level.

use accesskit::{ActivationHandler, Node, NodeId, Role, Tree, TreeId, TreeUpdate};
use windows::Win32::System::Variant::VARIANT;

use super::{simple::NullActionHandler, *};

const WINDOW_ID: NodeId = NodeId(0);

fn heading(label: &str, level: usize) -> Node {
    let mut node = Node::new(Role::Heading);
    node.set_label(label);
    node.set_level(level);
    node
}

struct HeadingActivationHandler;

impl ActivationHandler for HeadingActivationHandler {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        let mut root = Node::new(Role::Window);
        root.set_children(vec![NodeId(1), NodeId(2), NodeId(3), NodeId(4)]);
        let mut label = Node::new(Role::Label);
        label.set_value("Body");
        let mut row = Node::new(Role::TreeItem);
        row.set_label("Top");
        row.set_level(1);
        Some(TreeUpdate {
            nodes: vec![
                (WINDOW_ID, root),
                (NodeId(1), heading("Inbox", 2)),
                (NodeId(2), heading("Deep", 12)),
                (NodeId(3), label),
                (NodeId(4), row),
            ],
            tree: Some(Tree::new(WINDOW_ID)),
            tree_id: TreeId::ROOT,
            focus: WINDOW_ID,
        })
    }
}

fn property(s: &Scope, name: &str, id: UIA_PROPERTY_ID) -> Result<i32> {
    let root = unsafe { s.uia.ElementFromHandle(s.window.0) }?;
    let condition = unsafe {
        s.uia
            .CreatePropertyCondition(UIA_NamePropertyId, &VARIANT::from(BSTR::from(name)))
    }?;
    let element = unsafe { root.FindFirst(TreeScope_Descendants, &condition) }?;
    let value = unsafe { element.GetCurrentPropertyValue(id) }?;
    i32::try_from(&value)
}

fn heading_level(s: &Scope, name: &str) -> Result<i32> {
    property(s, name, UIA_HeadingLevelPropertyId)
}

#[test]
fn headings_have_their_level_as_heading_level() -> Result<()> {
    super::scope(
        "Heading test",
        HeadingActivationHandler,
        NullActionHandler,
        |s| {
            assert_eq!(heading_level(s, "Inbox")?, HeadingLevel2.0);
            // Past HeadingLevel9, and anything not a heading, have none.
            assert_eq!(heading_level(s, "Deep")?, HeadingLevel_None.0);
            assert_eq!(heading_level(s, "Body")?, HeadingLevel_None.0);
            Ok(())
        },
    )
}

// zgx patch: zgx's levels are ARIA's, 1 for the top (not AccessKit's
// zero-based ones), so UIA's Level is the level itself, as Core-AAM maps
// `aria-level` on a tree item. A heading's level is its HeadingLevel alone,
// as Core-AAM maps it there: Win32's and WPF's text has no Level either.
#[test]
fn levels_are_aria_levels() -> Result<()> {
    super::scope(
        "Level test",
        HeadingActivationHandler,
        NullActionHandler,
        |s| {
            assert_eq!(property(s, "Top", UIA_LevelPropertyId)?, 1);
            assert_eq!(property(s, "Inbox", UIA_LevelPropertyId)?, 0);
            Ok(())
        },
    )
}

// zgx patch: a heading's text (its value, which zgx sets as a browser's
// heading has its text) is its name and its Text, not a Value pattern.
struct TextHeadingActivationHandler;

impl ActivationHandler for TextHeadingActivationHandler {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        let mut root = Node::new(Role::Window);
        root.set_children(vec![NodeId(1)]);
        let mut node = heading("Survey", 1);
        node.set_value("Survey");
        Some(TreeUpdate {
            nodes: vec![(WINDOW_ID, root), (NodeId(1), node)],
            tree: Some(Tree::new(WINDOW_ID)),
            tree_id: TreeId::ROOT,
            focus: WINDOW_ID,
        })
    }
}

#[test]
fn a_heading_with_text_has_no_value_pattern() -> Result<()> {
    super::scope(
        "Heading value test",
        TextHeadingActivationHandler,
        NullActionHandler,
        |s| {
            let root = unsafe { s.uia.ElementFromHandle(s.window.0) }?;
            let condition = unsafe {
                s.uia.CreatePropertyCondition(
                    UIA_NamePropertyId,
                    &VARIANT::from(BSTR::from("Survey")),
                )
            }?;
            let element = unsafe { root.FindFirst(TreeScope_Descendants, &condition) }?;
            let available =
                unsafe { element.GetCurrentPropertyValue(UIA_IsValuePatternAvailablePropertyId) }?;
            assert!(!bool::try_from(&available)?);
            assert_eq!(heading_level(s, "Survey")?, HeadingLevel1.0);
            Ok(())
        },
    )
}
