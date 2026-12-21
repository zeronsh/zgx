//! A standalone app. Even arguments that look like zgx-run flags belong
//! to the app. Launching from Finder or Explorer need not set its cwd.
#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let exe = std::env::current_exe()?;
    let dir = exe.parent().ok_or("no executable directory")?;
    #[cfg(target_os = "macos")]
    let bundle = dir.join("../Resources/zgx-bundle");
    #[cfg(not(target_os = "macos"))]
    let bundle = dir.join("zgx-bundle");
    if !zgx_script::app_bundle::is_bundle(&bundle) {
        return Err(format!("missing app bundle at {}", bundle.display()).into());
    }
    zgx_run::run_with(&bundle, std::env::args().skip(1).collect())
}
