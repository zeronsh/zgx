// zgx patch: a text's words read as Win32's EDIT and WPF's TextBox read
// theirs, a line break a word of its own, and a text with no line through
// or under it says so, as theirs and WinUI's TextBox do.

use accesskit::{ActivationHandler, Node, NodeId, Role, Tree, TreeId, TreeUpdate};
use windows::Win32::System::Variant::VARIANT;

use super::{simple::NullActionHandler, *};

const WINDOW_ID: NodeId = NodeId(0);
const FIELD_ID: NodeId = NodeId(1);
const FIRST_ID: NodeId = NodeId(2);
const SECOND_ID: NodeId = NodeId(3);
const FIRST: &str = "One two.\n";
const SECOND: &str = "Three";

struct UnitsActivationHandler;

fn run(text: &str, words: Vec<u8>, y: f64) -> Node {
    let mut run = Node::new(Role::TextRun);
    run.set_value(text);
    let count = text.chars().count();
    run.set_character_lengths(vec![1u8; count]);
    run.set_character_positions((0..count).map(|i| i as f32 * 8.).collect::<Vec<_>>());
    run.set_character_widths(vec![8.; count]);
    run.set_word_starts(words);
    run.set_bounds(accesskit::Rect::new(0., y, count as f64 * 8., y + 16.));
    run
}

impl ActivationHandler for UnitsActivationHandler {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        let mut root = Node::new(Role::Window);
        root.set_children(vec![FIELD_ID]);
        let mut field = Node::new(Role::MultilineTextInput);
        field.set_children(vec![FIRST_ID, SECOND_ID]);
        field.set_value(format!("{FIRST}{SECOND}"));
        // The break ends the word before it, as zgx's runs tell it.
        let first = run(FIRST, vec![0, 4], 0.);
        let second = run(SECOND, vec![0], 16.);
        Some(TreeUpdate {
            nodes: vec![
                (WINDOW_ID, root),
                (FIELD_ID, field),
                (FIRST_ID, first),
                (SECOND_ID, second),
            ],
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

fn text(range: &IUIAutomationTextRange) -> String {
    unsafe { range.GetText(-1) }.map(|t| t.to_string()).unwrap_or_default()
}

/// A degenerate range `offset` characters into `document`.
fn caret(document: &IUIAutomationTextRange, offset: i32) -> Result<IUIAutomationTextRange> {
    let range = unsafe { document.Clone() }?;
    unsafe { range.MoveEndpointByRange(TextPatternRangeEndpoint_End, &range, TextPatternRangeEndpoint_Start) }?;
    if offset > 0 {
        assert_eq!(unsafe { range.Move(TextUnit_Character, offset) }?, offset);
    }
    Ok(range)
}

/// The `unit` around `offset`, as a screen reader reads it there.
fn unit_at(document: &IUIAutomationTextRange, offset: i32, unit: TextUnit) -> Result<String> {
    let range = caret(document, offset)?;
    unsafe { range.ExpandToEnclosingUnit(unit) }?;
    Ok(text(&range))
}

#[test]
fn a_line_break_is_a_word_of_its_own() -> Result<()> {
    super::scope("Text units test", UnitsActivationHandler, NullActionHandler, |s| {
        let document = document(s)?;
        assert_eq!(unit_at(&document, 4, TextUnit_Word)?, "two.");
        assert_eq!(unit_at(&document, 8, TextUnit_Word)?, "\n");
        assert_eq!(unit_at(&document, 9, TextUnit_Word)?, "Three");
        // At the end, the last word, as WinUI's TextBox reads it (Win32's
        // EDIT and WPF's read none).
        assert_eq!(unit_at(&document, 14, TextUnit_Word)?, "Three");
        // Word by word from the start: the break between "two." and "Three".
        let range = caret(&document, 0)?;
        let mut words = Vec::new();
        while unsafe { range.Move(TextUnit_Word, 1) }? == 1 {
            let word = unsafe { range.Clone() }?;
            unsafe { word.ExpandToEnclosingUnit(TextUnit_Word) }?;
            words.push(text(&word));
        }
        assert_eq!(words, ["two.", "\n", "Three", "Three"]);
        // And back.
        let mut back = Vec::new();
        while unsafe { range.Move(TextUnit_Word, -1) }? == -1 {
            let word = unsafe { range.Clone() }?;
            unsafe { word.ExpandToEnclosingUnit(TextUnit_Word) }?;
            back.push(text(&word));
        }
        assert_eq!(back, ["Three", "\n", "two.", "One "]);
        Ok(())
    })
}

#[test]
fn no_line_through_or_under_is_none() -> Result<()> {
    super::scope("Text decorations test", UnitsActivationHandler, NullActionHandler, |s| {
        let document = document(s)?;
        for attribute in [UIA_UnderlineStyleAttributeId, UIA_StrikethroughStyleAttributeId] {
            let value: VARIANT = unsafe { document.GetAttributeValue(attribute) }?;
            assert_eq!(i32::try_from(&value)?, TextDecorationLineStyle_None.0);
        }
        Ok(())
    })
}
