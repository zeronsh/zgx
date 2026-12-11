// zgx patch: a text's font size is in points, as UIA's is, from AccessKit's
// pixels, to the half point.

use accesskit::{ActivationHandler, Node, NodeId, Role, Tree, TreeId, TreeUpdate};
use windows::Win32::System::Variant::VARIANT;

use super::{simple::NullActionHandler, *};

const WINDOW_ID: NodeId = NodeId(0);
const FIELD_ID: NodeId = NodeId(1);
const RUN_ID: NodeId = NodeId(2);
const TEXT: &str = "Twelve points";

struct FontActivationHandler;

impl ActivationHandler for FontActivationHandler {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        let mut root = Node::new(Role::Window);
        root.set_children(vec![FIELD_ID]);
        let mut field = Node::new(Role::TextInput);
        field.set_children(vec![RUN_ID]);
        field.set_value(TEXT);
        // 16 pixels, Word's and Chromium's 12 points.
        field.set_font_size(16.);
        let mut run = Node::new(Role::TextRun);
        run.set_value(TEXT);
        let count = TEXT.chars().count();
        run.set_character_lengths(vec![1u8; count]);
        run.set_character_positions((0..count).map(|i| i as f32 * 8.).collect::<Vec<_>>());
        run.set_character_widths(vec![8.; count]);
        run.set_bounds(accesskit::Rect::new(0., 0., count as f64 * 8., 16.));
        Some(TreeUpdate {
            nodes: vec![(WINDOW_ID, root), (FIELD_ID, field), (RUN_ID, run)],
            tree: Some(Tree::new(WINDOW_ID)),
            tree_id: TreeId::ROOT,
            focus: FIELD_ID,
        })
    }
}

fn document(s: &Scope) -> Result<IUIAutomationTextRange> {
    let root = unsafe { s.uia.ElementFromHandle(s.window.0) }?;
    let condition = unsafe { s.uia.CreateTrueCondition() }?;
    let elements = unsafe { root.FindAll(TreeScope_Subtree, &condition) }?;
    for i in 0..unsafe { elements.Length() }? {
        let element = unsafe { elements.GetElement(i) }?;
        if let Ok(pattern) = unsafe { element.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId) } {
            return unsafe { pattern.DocumentRange() };
        }
    }
    Err(Error::empty())
}

#[test]
fn a_font_size_is_in_points() -> Result<()> {
    super::scope("Font size test", FontActivationHandler, NullActionHandler, |s| {
        let value: VARIANT = unsafe { document(s)?.GetAttributeValue(UIA_FontSizeAttributeId) }?;
        assert_eq!(f64::try_from(&value)?, 12.);
        Ok(())
    })
}

#[test]
fn points_round_to_the_half_point() {
    assert_eq!(crate::text::points(16.), 12.);
    assert_eq!(crate::text::points(13.), 10.);
    assert_eq!(crate::text::points(14.), 10.5);
    assert_eq!(crate::text::points(20.), 15.);
}
