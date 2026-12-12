// zgx patch: a password field's value is refused, as a Win32 password
// edit's and WPF's PasswordBox's are; another field's is read.

use accesskit::{ActivationHandler, Node, NodeId, Role, Tree, TreeId, TreeUpdate};
use windows::Win32::System::Variant::VARIANT;

use super::{simple::NullActionHandler, *};

const WINDOW_ID: NodeId = NodeId(0);

fn field(role: Role, label: &str, value: &str) -> Node {
    let mut node = Node::new(role);
    node.set_label(label);
    node.set_value(value);
    node
}

struct FieldsActivationHandler;

impl ActivationHandler for FieldsActivationHandler {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        let mut root = Node::new(Role::Window);
        root.set_children(vec![NodeId(1), NodeId(2)]);
        Some(TreeUpdate {
            nodes: vec![
                (WINDOW_ID, root),
                (NodeId(1), field(Role::PasswordInput, "Password", "\u{2022}\u{2022}\u{2022}")),
                (NodeId(2), field(Role::TextInput, "Name", "Ada")),
            ],
            tree: Some(Tree::new(WINDOW_ID)),
            tree_id: TreeId::ROOT,
            focus: WINDOW_ID,
        })
    }
}

fn element(s: &Scope, name: &str) -> Result<IUIAutomationElement> {
    let root = unsafe { s.uia.ElementFromHandle(s.window.0) }?;
    let condition = unsafe {
        s.uia
            .CreatePropertyCondition(UIA_NamePropertyId, &VARIANT::from(BSTR::from(name)))
    }?;
    unsafe { root.FindFirst(TreeScope_Descendants, &condition) }
}

#[test]
fn a_password_fields_value_is_refused() -> Result<()> {
    super::scope(
        "Password test",
        FieldsActivationHandler,
        NullActionHandler,
        |s| {
            let password = element(s, "Password")?;
            assert!(bool::try_from(&unsafe {
                password.GetCurrentPropertyValue(UIA_IsPasswordPropertyId)
            }?)?);
            let value = unsafe {
                password.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
            }?;
            let refused = unsafe { value.CurrentValue() }.expect_err("a password's value was read");
            assert_eq!(refused.code(), HRESULT(UIA_E_INVALIDOPERATION as _));
            let name = element(s, "Name")?;
            let value =
                unsafe { name.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId) }?;
            assert_eq!(unsafe { value.CurrentValue() }?.to_string(), "Ada");
            Ok(())
        },
    )
}
