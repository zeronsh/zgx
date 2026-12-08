//! The C functions of zgx's `containers` area (`zgx_script::native::areas::containers`):
//! declared in `include/zgx_containers.h`, called from `bindings/odin/zgx/containers.odin`.

/// Makes the `containers` area's kinds and properties work: called before an app
/// first builds one (the Odin bindings' containers.odin does). An app that
/// never calls it doesn't link the area.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_area_containers() {
    zgx_script::native::areas::containers::enable();
}
