//! Release assets for standalone apps. Pin the runtime to the tool that
//! compiled the bytecode. A local build can supply its own executable.
use std::fs;
use std::path::{Path, PathBuf};
use zgx_script::module_build::{cache_dir, file_hash};

pub fn resolve(targets: &[String], local: Option<PathBuf>) -> Result<PathBuf, String> {
    let [target] = targets else {
        return Err("--standalone takes one target".into());
    };
    if let Some(path) = local {
        return Ok(path);
    }
    let version = env!("CARGO_PKG_VERSION");
    let asset = match target.as_str() {
        "x86_64-unknown-linux-gnu"
        | "aarch64-unknown-linux-gnu"
        | "x86_64-apple-darwin"
        | "aarch64-apple-darwin" => format!("zgx-app-{target}"),
        "x86_64-pc-windows-msvc" => format!("zgx-app-{target}.exe"),
        _ => {
            return Err(format!(
                "no published runtime for {target}; supply --runtime <path>"
            ));
        }
    };
    let cache = cache_dir().join("runtimes").join(version);
    cached(&cache, &asset, |name, path| {
        let url = format!("https://github.com/zeronsh/zgx/releases/download/v{version}/{name}");
        eprintln!("downloading {url}");
        let status = std::process::Command::new("curl")
            .args([
                "--disable",
                "--fail",
                "--silent",
                "--show-error",
                "--location",
                "--proto",
                "=https",
                "--connect-timeout",
                "15",
                "--max-time",
                "300",
                "--output",
            ])
            .arg(path)
            .arg(&url)
            .status()
            .map_err(|e| format!("curl: {e}"))?;
        if !status.success() {
            return Err(format!(
                "couldn't download {url}; supply --runtime <path> to use a local zgx-app"
            ));
        }
        Ok(())
    })
}

// Both files come from the same HTTPS release. The checksum catches
// corruption in transit and in the cache. Publish the pair together.
fn cached(
    cache: &Path,
    asset: &str,
    fetch: impl Fn(&str, &Path) -> Result<(), String>,
) -> Result<PathBuf, String> {
    let entry = cache.join(asset);
    if entry.exists() {
        return checked(&entry, asset);
    }
    fs::create_dir_all(cache).map_err(|e| format!("{}: {e}", cache.display()))?;
    let stage = tempfile::tempdir_in(cache).map_err(|e| e.to_string())?;
    let sum = format!("{asset}.sha256");
    fetch(&sum, &stage.path().join(&sum))?;
    fetch(asset, &stage.path().join(asset))?;
    checked(stage.path(), asset)?;
    if let Err(e) = fs::rename(stage.path(), &entry)
        && !entry.exists()
    {
        return Err(format!("{}: {e}", entry.display()));
    }
    // A concurrent build may have won the rename.
    checked(&entry, asset)
}

fn checked(dir: &Path, asset: &str) -> Result<PathBuf, String> {
    let path = dir.join(asset);
    let sum = fs::read_to_string(dir.join(format!("{asset}.sha256")))
        .map_err(|e| format!("{}: {e}", dir.display()))?;
    if file_hash(&path).map_err(|e| format!("{}: {e}", path.display()))? != sum.trim() {
        return Err(format!(
            "checksum mismatch for {} (remove the cache entry to retry)",
            path.display()
        ));
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use zgx_script::app_bundle::{Options, Ui, open, write_standalone};

    #[test]
    fn only_verified_runtimes_enter_and_leave_the_cache() {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path();
        let asset = "zgx-app-test";
        let binary = cache.join("binary");
        fs::write(&binary, "a runtime").unwrap();
        let hash = file_hash(&binary).unwrap();
        let download = |name: &str, dest: &Path| {
            let contents = if name == asset { "a runtime" } else { &hash };
            fs::write(dest, contents).map_err(|e| e.to_string())
        };
        let bad = cached(cache, asset, |_, dest| {
            fs::write(dest, "wrong").unwrap();
            Ok(())
        });
        assert!(bad.unwrap_err().contains("checksum mismatch"));
        assert!(!cache.join(asset).exists());
        let path = cached(cache, asset, download).unwrap();
        let offline = |_: &str, _: &Path| -> Result<(), String> { panic!("cache miss") };
        assert_eq!(cached(cache, asset, offline).unwrap(), path);
        fs::write(path, "damaged").unwrap();
        assert!(
            cached(cache, asset, offline)
                .unwrap_err()
                .contains("checksum mismatch")
        );
    }

    #[test]
    fn desktop_packages_travel_with_their_bundle() {
        let dir = tempfile::tempdir().unwrap();
        let app = dir.path().join("app");
        fs::create_dir(&app).unwrap();
        fs::write(app.join("app.luau"), "return ui.text 'hello'").unwrap();
        fs::write(
            app.join("zgx.json"),
            r#"{"app_id":"editor","application_id":"dev.example.editor","title":"A & B"}"#,
        )
        .unwrap();
        let runtime = dir.path().join("launcher");
        fs::write(&runtime, "launcher").unwrap();
        for (target, exe, bundle) in [
            (
                "aarch64-apple-darwin",
                "Contents/MacOS/editor",
                "Contents/Resources/zgx-bundle",
            ),
            ("x86_64-pc-windows-msvc", "editor.exe", "zgx-bundle"),
            ("x86_64-unknown-linux-gnu", "editor", "zgx-bundle"),
        ] {
            let out = app.join("dist/editor.app");
            let options = Options {
                out: Some(out.clone()),
                targets: vec![target.into()],
                ui: Ui::Source,
                ..Options::default()
            };
            for _ in 0..2 {
                let written = write_standalone(&app, &options, &runtime).unwrap();
                assert_eq!(
                    written.files, 2,
                    "included previous output or staging files"
                );
                assert_eq!(fs::read_to_string(out.join(exe)).unwrap(), "launcher");
                assert_eq!(open(&out.join(bundle)).unwrap().app_id, "editor");
            }
            if target.ends_with("darwin") {
                let info = fs::read_to_string(out.join("Contents/Info.plist")).unwrap();
                assert!(info.contains("A &amp; B"));
                assert!(info.contains("dev.example.editor"));
            }
            // A failed copy leaves the last working package in place.
            assert!(write_standalone(&app, &options, &dir.path().join("missing")).is_err());
            assert!(out.join(exe).is_file());
            fs::remove_dir_all(out).unwrap();
        }
    }

    #[test]
    fn switching_between_bundle_and_desktop_keeps_other_outputs_out_of_the_app() {
        let dir = tempfile::tempdir().unwrap();
        let app = dir.path();
        let runtime = app.join("launcher");
        fs::write(&runtime, "runtime").unwrap();
        fs::write(app.join("zgx.json"), r#"{"app_id":"editor"}"#).unwrap();
        fs::write(app.join("app.luau"), "return ui.text 'hello'").unwrap();
        fs::create_dir(app.join("dist")).unwrap();
        fs::write(app.join("dist/theme.json"), "{}").unwrap();
        let mut options = Options {
            out: Some(app.join("dist/plain")),
            ..Options::default()
        };
        zgx_script::app_bundle::write(app, &options).unwrap();
        options.targets.push("aarch64-apple-darwin".into());
        options.out = Some(app.join("dist/desktop.app"));
        let desktop = write_standalone(app, &options, &runtime).unwrap();
        assert_eq!(desktop.files, 3);
        options.out = Some(app.join("dist/plain"));
        assert_eq!(
            zgx_script::app_bundle::write(app, &options).unwrap().files,
            3
        );
    }

    #[test]
    fn standalone_requires_one_target_and_a_safe_executable_name() {
        let dir = tempfile::tempdir().unwrap();
        let app = dir.path();
        fs::write(app.join("app.luau"), "return ui.text 'hello'").unwrap();
        fs::write(app.join("zgx.json"), r#"{"app_id":"../elsewhere"}"#).unwrap();
        let options = Options {
            targets: vec![env!("ZGX_TARGET").into()],
            ..Options::default()
        };
        let error = write_standalone(app, &options, app).unwrap_err();
        assert!(error.contains("app_id"));
        assert!(resolve(&["one".into(), "two".into()], None).is_err());
    }
}
