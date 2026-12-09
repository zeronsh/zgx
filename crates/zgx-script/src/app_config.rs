//! What an app's `zgx.json` gives its script host beyond the window: optional
//! limits for the app's own root VM, the packages it requires, what it lets
//! plugins reach, and its plugins with what each may do. One reading for every
//! host that runs a Luau app on its own (`zgx run`, `zgx test`'s `mount()`,
//! `zgx audit`), so an app behaves the same under each.
//!
//! ```json
//! {
//!   "limits": { "load_ms": 500, "call_ms": 50 },
//!   "packages": { "kit": "../shared/kit" },
//!   "expose": {
//!     "shared": { "tasks": "read", "focus": "write" },
//!     "actions": ["complete"],
//!     "hooks": { "#tasks": "override", "hook:toolbar.add": "open" }
//!   },
//!   "plugins": {
//!     "focus": { "path": "plugins/focus", "allow": ["shared:focus", "override:#tasks"] }
//!   }
//! }
//! ```
//!
//! The app's side, `expose`, is its whole plugin surface: shared state read
//! only or written, actions (a Rust host's, or the script's `ui.actions`),
//! and targets a plugin may replace or filter (`"override"`; adding before
//! and after is open, `"open"`). Each plugin's side, `allow`, is what it is
//! granted, never more than `expose` offers: `shared:<key>`,
//! `action:<name>`, `override:<target or @app/module>` (`override:*` is every
//! element), `override-module:*` (every module: trusts it with the app), and the sandbox's
//! `fetch`, `clipboard`, `files`, `folders`, `fonts`, `terminals`, `web` and `windows`, and
//! with their features `audio` and `scene3d`. A grant
//! beyond what is exposed is an error as the app loads, naming the plugin
//! and the grant. Top-level `limits` configures the app's root VM (`memory_mb`,
//! `load_ms`, `call_ms`).
use crate::{Capability, Limits, Plugin, ScriptHost};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The keys this reads from `zgx.json`; a host reading the rest (the
/// window's) accepts these.
pub const KEYS: &[&str] = &["limits", "packages", "expose", "plugins"];

/// What `zgx.json` says of an app's host (`read`), to give it (`apply`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AppHost {
    /// Optional limits for the app's root script VM (and module overrides
    /// evaluated in it): `None` leaves a host's existing limits untouched,
    /// while `Some(limits)` applies them (including an explicit `{}` for
    /// unbounded execution).
    pub limits: Option<Limits>,
    /// Module folders outside the app it may require, by name.
    pub packages: Vec<(String, PathBuf)>,
    /// Shared state plugins reach, and whether they may write it.
    shared: Vec<(String, bool)>,
    /// Actions plugins may call.
    actions: Vec<String>,
    /// The plugins, each with its grants.
    plugins: Vec<Plugin>,
}

/// `dir`'s `zgx.json` (nothing if it has none), or what is wrong with it.
pub fn read(dir: &Path) -> Result<AppHost, String> {
    let path = dir.join("zgx.json");
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Ok(AppHost::default());
    };
    let fail = |e: String| format!("{}: {e}", path.display());
    let json: Value = serde_json::from_str(&text).map_err(|e| fail(e.to_string()))?;
    let object = json
        .as_object()
        .ok_or_else(|| fail("not an object".into()))?;
    from_object(dir, object).map_err(fail)
}

/// The app's host as `zgx.json`'s `object` (already read, from `dir`) says,
/// its other keys left to the caller: for a host reading the rest.
pub fn from_object(dir: &Path, object: &Map<String, Value>) -> Result<AppHost, String> {
    let mut app = AppHost::default();
    if let Some(limits) = object.get("limits") {
        app.limits = Some(read_limits("limits", limits)?);
    }
    if let Some(listed) = object.get("packages") {
        let listed = listed
            .as_object()
            .ok_or("`packages` is not an object of names and folders")?;
        for (name, folder) in listed {
            let folder = folder
                .as_str()
                .ok_or_else(|| format!("package `{name}` is not a folder's path"))?;
            let folder = dir.join(folder);
            if name.is_empty() || name.contains('/') {
                return Err(format!("package `{name}`: a name, without a `/`"));
            }
            if !folder.is_dir() {
                return Err(format!(
                    "package `{name}`: {} is not a folder",
                    folder.display()
                ));
            }
            app.packages.push((name.clone(), folder));
        }
    }
    // The app's side.
    let mut overridable: Vec<String> = Vec::new();
    if let Some(expose) = object.get("expose") {
        let expose = expose
            .as_object()
            .ok_or("`expose` is not an object of shared, actions and hooks")?;
        for key in expose.keys() {
            if !["shared", "actions", "hooks"].contains(&key.as_str()) {
                return Err(format!(
                    "unknown key `expose.{key}` (shared, actions or hooks)"
                ));
            }
        }
        if let Some(shared) = expose.get("shared") {
            let shared = shared
                .as_object()
                .ok_or("`expose.shared` is not an object of keys and \"read\" or \"write\"")?;
            for (key, access) in shared {
                let write = match access.as_str() {
                    Some("read") => false,
                    Some("write") => true,
                    _ => {
                        return Err(format!(
                            "`expose.shared.{key}` is {access}: \"read\" or \"write\""
                        ));
                    }
                };
                app.shared.push((key.clone(), write));
            }
        }
        if let Some(actions) = expose.get("actions") {
            let actions = actions
                .as_array()
                .ok_or("`expose.actions` is not a list of names")?;
            for action in actions {
                let name = action
                    .as_str()
                    .ok_or("`expose.actions` is not a list of names")?;
                app.actions.push(name.to_owned());
            }
        }
        if let Some(hooks) = expose.get("hooks") {
            let hooks = hooks
                .as_object()
                .ok_or("`expose.hooks` is not an object of targets and \"open\" or \"override\"")?;
            for (target, how) in hooks {
                match how.as_str() {
                    Some("open") => {}
                    Some("override") => overridable.push(target.clone()),
                    _ => {
                        return Err(format!(
                            "`expose.hooks.{target}` is {how}: \"open\" or \"override\""
                        ));
                    }
                }
            }
        }
    }
    // Each plugin's side.
    if let Some(plugins) = object.get("plugins") {
        let plugins = plugins
            .as_object()
            .ok_or("`plugins` is not an object of names and { path, allow }")?;
        for (name, plugin) in plugins {
            let plugin = plugin
                .as_object()
                .ok_or_else(|| format!("plugin `{name}` is not {{ path, allow }}"))?;
            for key in plugin.keys() {
                if !["path", "allow"].contains(&key.as_str()) {
                    return Err(format!(
                        "unknown key `plugins.{name}.{key}` (path or allow)"
                    ));
                }
            }
            let path = plugin
                .get("path")
                .and_then(Value::as_str)
                .ok_or_else(|| format!("plugin `{name}` has no `path`"))?;
            let path = dir.join(path);
            let entry = if path.is_dir() {
                path.join("init.luau")
            } else {
                path.clone()
            };
            if !entry.is_file() {
                return Err(format!(
                    "plugin `{name}`: {} is neither a script nor a folder with an init.luau",
                    path.display()
                ));
            }
            let mut grants = Vec::new();
            let allow = match plugin.get("allow") {
                None => Vec::new(),
                Some(allow) => allow
                    .as_array()
                    .ok_or_else(|| format!("`plugins.{name}.allow` is not a list"))?
                    .clone(),
            };
            for grant in allow {
                let grant = grant
                    .as_str()
                    .ok_or_else(|| format!("`plugins.{name}.allow` is not a list of names"))?;
                let beyond = |what: &str, add: &str| {
                    Err(format!(
                        "plugin `{name}` is allowed `{grant}`, which the app doesn't expose \
                         (add {what} to {add})"
                    ))
                };
                grants.push(match grant.split_once(':') {
                    Some(("shared", key)) => {
                        if !app.shared.iter().any(|(k, _)| k == key) {
                            return beyond(&format!("\"{key}\""), "expose.shared");
                        }
                        shared_capability(key)
                    }
                    Some(("action", action)) => {
                        if !app.actions.iter().any(|a| a == action) {
                            return beyond(&format!("\"{action}\""), "expose.actions");
                        }
                        action_capability(action)
                    }
                    Some(("package", package)) => {
                        if !app.packages.iter().any(|(p, _)| p == package) {
                            return beyond(&format!("\"{package}\""), "packages");
                        }
                        Capability::Package(package.to_owned())
                    }
                    Some(("override", target)) => {
                        if !overridable.iter().any(|t| t == target || t == "*") {
                            return beyond(&format!("\"{target}\": \"override\""), "expose.hooks");
                        }
                        // `*` is every element: a module is always named,
                        // here or by `override-module:*`.
                        match target.starts_with("@app/") {
                            true => Capability::OverrideModule(target.to_owned()),
                            false => Capability::OverrideElement(target.to_owned()),
                        }
                    }
                    Some(("override-module", target)) => {
                        if !overridable.iter().any(|t| t == target || t == "*") {
                            return beyond(&format!("\"{target}\": \"override\""), "expose.hooks");
                        }
                        Capability::OverrideModule(target.to_owned())
                    }
                    _ => match grant {
                        "fetch" => Capability::Fetch,
                        "clipboard" => Capability::Clipboard,
                        "files" => Capability::Files,
                        "folders" => Capability::Folders,
                        "fonts" => Capability::Fonts,
                        "terminals" => Capability::Terminals,
                        "web" => Capability::Web,
                        "windows" => Capability::Windows,
                        #[cfg(feature = "audio")]
                        "audio" => Capability::Audio,
                        #[cfg(feature = "scene3d")]
                        "scene3d" => Capability::Scene3d,
                        _ => {
                            return Err(format!(
                                "plugin `{name}`: unknown grant `{grant}` (shared:<key>, \
                                 action:<name>, override:<target>, override-module:<@app/module \
                                 or *>, package:<name>, fetch, \
                                 clipboard, files, fonts, terminals, web or windows)"
                            ));
                        }
                    },
                });
            }
            app.plugins.push(Plugin {
                name: name.clone(),
                entry,
                grants,
            });
        }
    }
    Ok(app)
}

/// What a plugin needs to reach exposed shared state `key`.
fn shared_capability(key: &str) -> Capability {
    Capability::Named(format!("shared:{key}"))
}
/// What a plugin needs to call exposed action `name`.
fn action_capability(name: &str) -> Capability {
    Capability::Named(format!("action:{name}"))
}

/// Top-level `limits`: `memory_mb`, `load_ms`, and `call_ms`, each a number.
fn read_limits(path: &str, limits: &Value) -> Result<Limits, String> {
    let limits = limits
        .as_object()
        .ok_or_else(|| format!("`{path}` is not an object of memory_mb, load_ms, call_ms"))?;
    let mut out = Limits::default();
    for (key, value) in limits {
        let number = value
            .as_f64()
            .filter(|n| n.is_finite() && *n >= 0.)
            .ok_or_else(|| format!("`{path}.{key}` is not a number"))?;
        match key.as_str() {
            "memory_mb" => {
                let bytes = (number * 1_048_576.) as usize;
                if bytes == 0 {
                    return Err(format!(
                        "`{path}.memory_mb` must be at least 1 byte (omit `memory_mb` for no heap limit)"
                    ));
                }
                out.memory = bytes;
            }
            "load_ms" => {
                out.load = Duration::try_from_secs_f64(number / 1000.)
                    .map_err(|_| format!("`{path}.{key}` is out of range"))?;
            }
            "call_ms" => {
                out.call = Duration::try_from_secs_f64(number / 1000.)
                    .map_err(|_| format!("`{path}.{key}` is out of range"))?;
            }
            _ => {
                return Err(format!(
                    "unknown key `{path}.{key}` (memory_mb, load_ms or call_ms)"
                ));
            }
        }
    }
    Ok(out)
}

/// The package aliases `file` may require, from the `zgx.json` nearest
/// above it: a plugin's file, those lent to it (`package:<name>`); the
/// app's, every package. For tooling (`zgx check`, `zgx types`) to resolve
/// `@name/…` as zgx does. Empty with no `zgx.json`, or one that doesn't
/// read.
pub fn aliases_for(file: &Path) -> Vec<(String, PathBuf)> {
    let Some(dir) = file
        .ancestors()
        .skip(1)
        .find(|dir| dir.join("zgx.json").is_file())
    else {
        return Vec::new();
    };
    let Ok(app) = read(dir) else {
        return Vec::new();
    };
    let file = file.canonicalize().unwrap_or_else(|_| file.to_path_buf());
    // A plugin's files: its folder's (an `init.luau`), or the file alone.
    let owner = app.plugins.iter().find(|plugin| {
        let entry = plugin
            .entry
            .canonicalize()
            .unwrap_or_else(|_| plugin.entry.clone());
        match entry.file_stem().is_some_and(|stem| stem == "init") {
            true => entry.parent().is_some_and(|dir| file.starts_with(dir)),
            false => entry == file,
        }
    });
    app.packages
        .iter()
        .filter(|(name, _)| {
            owner.is_none_or(|plugin| plugin.grants.contains(&Capability::Package(name.clone())))
        })
        .map(|(name, folder)| {
            (
                name.clone(),
                folder.canonicalize().unwrap_or_else(|_| folder.clone()),
            )
        })
        .collect()
}

/// The packages lent to the plugin whose folder is `dir` (one with an
/// `init.luau`), by the `zgx.json` nearest above it: none if `dir` is no
/// plugin's folder there.
pub fn lent_to_folder(dir: &Path) -> Option<Vec<(String, PathBuf)>> {
    let dir = dir.canonicalize().ok()?;
    let config = dir
        .ancestors()
        .skip(1)
        .find(|d| d.join("zgx.json").is_file())?;
    let app = read(config).ok()?;
    let entry = dir.join("init.luau");
    let plugin = app
        .plugins
        .iter()
        .find(|p| p.entry.canonicalize().is_ok_and(|e| e == entry))?;
    Some(
        app.packages
            .iter()
            .filter(|(name, _)| plugin.grants.contains(&Capability::Package(name.clone())))
            .map(|(name, folder)| {
                (
                    name.clone(),
                    folder.canonicalize().unwrap_or_else(|_| folder.clone()),
                )
            })
            .collect(),
    )
}

impl AppHost {
    /// Whether it has plugins.
    pub fn has_plugins(&self) -> bool {
        !self.plugins.is_empty()
    }
    /// `host` given its root limits (when present in `zgx.json`), its packages,
    /// what the app exposes and its plugins: call it before the host first loads.
    pub fn apply(&self, host: ScriptHost) -> ScriptHost {
        let host = match self.limits {
            Some(limits) => host.limits(limits),
            None => host,
        };
        let host = self
            .packages
            .iter()
            .fold(host, |host, (name, dir)| host.package(name.clone(), dir));
        for (key, write) in &self.shared {
            match write {
                true => host.expose_shared(key, Some(shared_capability(key))),
                false => host.expose_shared_read(key, Some(shared_capability(key))),
            }
        }
        for action in &self.actions {
            host.expose_action(action, Some(action_capability(action)));
        }
        if !self.plugins.is_empty() {
            host.set_plugins(self.plugins.clone());
        }
        host
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `zgx.json`'s grants, as each reads: `override:*` is every element, a
    /// module is named or `override-module:*`.
    #[test]
    fn grants_override_elements_and_modules_apart() {
        let dir = std::env::temp_dir().join(format!("zgx-config-grants-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("init.luau"), "").unwrap();
        for (allow, grant) in [
            ("override:*", Capability::OverrideElement("*".into())),
            (
                "override:#tasks",
                Capability::OverrideElement("#tasks".into()),
            ),
            (
                "override:@app/row",
                Capability::OverrideModule("@app/row".into()),
            ),
            ("override-module:*", Capability::OverrideModule("*".into())),
        ] {
            let config = format!(
                r#"{{ "expose": {{ "hooks": {{ "*": "override" }} }},
                    "plugins": {{ "p": {{ "path": ".", "allow": ["{allow}"] }} }} }}"#
            );
            let object: Value = serde_json::from_str(&config).unwrap();
            let app = from_object(&dir, object.as_object().unwrap()).unwrap();
            assert_eq!(app.plugins[0].grants, [grant], "{allow}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Top-level `limits` opts the root script VM (and module overrides
    /// evaluated in it) back into hard bounds while keeping omitted configs
    /// unbounded by default.
    #[test]
    fn root_limits_read_and_apply_to_root_vm_and_overrides() {
        let dir =
            std::env::temp_dir().join(format!("zgx-config-root-limits-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("ext")).unwrap();
        std::fs::write(
            dir.join("app.luau"),
            r#"local mod = require("@app/mod")
            return ui.text { mod.label }"#,
        )
        .unwrap();
        std::fs::write(dir.join("mod.luau"), r#"return { label = "ok" }"#).unwrap();
        std::fs::write(
            dir.join("ext/init.luau"),
            r#"ui.override { module = "@app/mod", with = "./bad.luau" }"#,
        )
        .unwrap();
        std::fs::write(dir.join("ext/bad.luau"), "while true do end").unwrap();

        // Missing `limits` is `None` and leaves a preconfigured host untouched.
        std::fs::write(dir.join("zgx.json"), r#"{}"#).unwrap();
        let default_app = read(&dir).unwrap();
        assert_eq!(default_app.limits, None);
        let runtime = zgx::reactive::Runtime::new();
        let preconfigured = Limits {
            load: Duration::from_millis(25),
            call: Duration::from_millis(15),
            ..Limits::default()
        };
        let kept = default_app
            .apply(ScriptHost::new(&runtime, dir.join("app.luau")).limits(preconfigured));
        assert_eq!(kept.0.limits, preconfigured);

        // An explicit empty `"limits": {}` parses as `Some(Limits::default())`
        // and overrides a preconfigured host back to unbounded.
        std::fs::write(dir.join("zgx.json"), r#"{ "limits": {} }"#).unwrap();
        let empty_limits_app = read(&dir).unwrap();
        assert_eq!(empty_limits_app.limits, Some(Limits::default()));
        let cleared = empty_limits_app
            .apply(ScriptHost::new(&runtime, dir.join("app.luau")).limits(preconfigured));
        assert_eq!(cleared.0.limits, Limits::default());

        // Invalid root `limits` and sub-byte `memory_mb` report path-scoped errors.
        std::fs::write(dir.join("zgx.json"), r#"{ "limits": { "bogus": 1 } }"#).unwrap();
        let err = read(&dir).unwrap_err();
        assert!(err.contains("unknown key `limits.bogus`"), "{err}");

        for bad_memory in ["0", "0.0000001"] {
            std::fs::write(
                dir.join("zgx.json"),
                format!(r#"{{ "limits": {{ "memory_mb": {bad_memory} }} }}"#),
            )
            .unwrap();
            let err = read(&dir).unwrap_err();
            assert!(
                err.contains("`limits.memory_mb` must be at least 1 byte"),
                "{bad_memory}: {err}"
            );
        }

        // Exact 1-byte boundary (`2^-20` MiB) is accepted as 1 byte.
        std::fs::write(
            dir.join("zgx.json"),
            r#"{ "limits": { "memory_mb": 0.00000095367431640625 } }"#,
        )
        .unwrap();
        let one_byte = read(&dir).unwrap();
        assert_eq!(one_byte.limits.unwrap().memory, 1);

        // Valid root `limits` parses all fields and stops a runaway module
        // override evaluated in the root VM.
        std::fs::write(
            dir.join("zgx.json"),
            r#"{
                "limits": { "memory_mb": 32, "load_ms": 25, "call_ms": 15 },
                "expose": { "hooks": { "*": "override" } },
                "plugins": { "ext": { "path": "ext", "allow": ["override-module:*"] } }
            }"#,
        )
        .unwrap();
        let app = read(&dir).unwrap();
        assert_eq!(
            app.limits,
            Some(Limits {
                memory: 32 << 20,
                load: Duration::from_millis(25),
                call: Duration::from_millis(15),
                ..Limits::default()
            })
        );

        let host = app.apply(ScriptHost::new(&runtime, dir.join("app.luau")));
        let err = host
            .reload()
            .expect_err("root load_ms limit must stop runaway module override");
        assert!(err.to_string().contains("time budget"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
