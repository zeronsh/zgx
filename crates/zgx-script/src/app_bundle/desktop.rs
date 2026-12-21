//! The runtime sits beside its bundle. Its name and (on macOS) the
//! application's metadata are the only app-specific parts of the launcher.
use std::fs;
use std::path::{Path, PathBuf};

const MAC_BUNDLE: &str = "Contents/Resources/zgx-bundle";
const BUNDLE: &str = "zgx-bundle";

pub(super) fn is_package(root: &Path) -> bool {
    super::is_bundle(&root.join(BUNDLE)) || super::is_bundle(&root.join(MAC_BUNDLE))
}

pub(super) struct Package<'a> {
    pub name: String,
    runtime: &'a Path,
    mac: bool,
    windows: bool,
}

impl<'a> Package<'a> {
    pub fn new(runtime: &'a Path, targets: &[String], id: &str) -> Result<Self, String> {
        let [target] = targets else {
            return Err("--standalone takes one target".into());
        };
        if !id.starts_with(|c: char| c.is_ascii_alphanumeric())
            || !id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
            || id.ends_with('.')
        {
            return Err(format!(
                "choose an app_id usable as an executable name (got {id:?})"
            ));
        }
        let mac = target.ends_with("-apple-darwin");
        let windows = target.contains("-windows-");
        if !(mac || windows || target.contains("-linux-"))
            || !target
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"_-.".contains(&c))
        {
            return Err(format!("unsupported desktop target: {target}"));
        }
        let name = if mac {
            format!("{id}.app")
        } else {
            format!("{id}-{}", super::platform_of(target))
        };
        Ok(Self {
            name,
            runtime,
            mac,
            windows,
        })
    }

    pub fn bundle(&self, root: &Path) -> PathBuf {
        if self.mac {
            root.join(MAC_BUNDLE)
        } else {
            root.join(BUNDLE)
        }
    }

    pub fn install(
        &self,
        root: &Path,
        id: &str,
        version: &str,
        config: &serde_json::Map<String, serde_json::Value>,
    ) -> Result<(), String> {
        let exe = if self.mac {
            let contents = root.join("Contents");
            fs::create_dir(contents.join("MacOS")).map_err(|e| e.to_string())?;
            let identifier = config
                .get("application_id")
                .and_then(|s| s.as_str())
                .unwrap_or(id)
                .replace('_', "-");
            let title = config.get("title").and_then(|s| s.as_str()).unwrap_or(id);
            let plist = format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleExecutable</key><string>{id}</string>
<key>CFBundleIdentifier</key><string>{}</string>
<key>CFBundleName</key><string>{}</string>
<key>CFBundleShortVersionString</key><string>{}</string>
<key>CFBundleVersion</key><string>{}</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
"#,
                xml(&identifier),
                xml(title),
                xml(version),
                xml(version)
            );
            fs::write(contents.join("Info.plist"), plist).map_err(|e| e.to_string())?;
            contents.join("MacOS").join(id)
        } else if self.windows {
            root.join(format!("{id}.exe"))
        } else {
            root.join(id)
        };
        fs::copy(self.runtime, &exe)
            .map_err(|e| format!("copy {} to {}: {e}", self.runtime.display(), exe.display()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&exe, fs::Permissions::from_mode(0o755))
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

fn xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
