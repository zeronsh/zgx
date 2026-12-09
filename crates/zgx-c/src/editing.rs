//! The C functions of zgx's `editing` area (`zgx_script::native::areas::editing`):
//! declared in `include/zgx_editing.h`, called from `bindings/odin/zgx/editing.odin`.

/// Makes the `editing` area's properties work: called before an app first
/// gives an input one (the Odin bindings' editing.odin does). An app that
/// never calls it doesn't link the area.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_area_editing() {
    zgx_script::native::areas::editing::enable();
}
