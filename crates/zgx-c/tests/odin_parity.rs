//! Odin has everything an app can do with zgx: every call, element,
//! property, event and method of Luau's API (`zgx.d.luau.in`), every style
//! (zgx-script's property table) and the public app-facing Rust API (zgx's
//! elements and `View`'s methods, and each app-facing crate's items).
//!
//! Each is a line of `bindings/odin/parity/<area>.txt`, saying what Odin has
//! for it:
//!
//! ```text
//! ui.checkbox        checkbox                 the Odin proc (any file of bindings/odin/zgx)
//! ui.tween           tween eased              Odin's procs for it, where it takes another shape too
//! ui.module          luau-only: <why>         an exception, with its reason
//! rust:zgx::...      not-for-apps: <why>      an exception, with its reason
//! ```
//!
//! This fails when anything has no line (a new call in Luau or Rust, with
//! nothing said for Odin), when a line names what no longer exists, when
//! its Odin proc doesn't exist, when an exception gives no reason, or when
//! a line says `missing`: Odin does everything, or says why not, so it
//! can't silently fall behind. `ZGX_PARITY_NEW=1` prints a line for each
//! unlisted item, `missing`, to paste into its area's file and map.
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// A field or method on a line of its own, one tab in: `\tname:` or
/// `\tfunction name(`.
fn member(line: &str) -> Option<&str> {
    let rest = line.strip_prefix('\t')?;
    if rest.starts_with(['\t', ' ', '-']) {
        return None;
    }
    let rest = rest.strip_prefix("function ").unwrap_or(rest);
    let end = rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))?;
    let name = &rest[..end];
    let after = &rest[end..];
    (!name.is_empty() && (after.starts_with(':') || after.starts_with('('))).then_some(name)
}

/// Every item of Luau's API, by its name: `ui.<member>`, `anime.<member>`,
/// `audio.<member>`, `<Type>.<member>` (an extern type's, `State`'s, or a
/// `*Props` type's own fields).
fn luau() -> BTreeSet<String> {
    let src = read("crates/zgx-script/types/zgx.d.luau.in");
    let mut items = BTreeSet::new();
    let mut within: Option<String> = None;
    for line in src.lines() {
        if let Some(owner) = &within {
            if line.starts_with('}') || line == "end" {
                within = None;
            } else if let Some(name) = member(line) {
                items.insert(format!("{owner}.{name}"));
            }
            continue;
        }
        let head = |prefix: &str| {
            line.strip_prefix(prefix).map(|rest| {
                rest.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                    .next()
                    .unwrap_or_default()
                    .to_string()
            })
        };
        if let Some(name) = head("declare extern type ") {
            within = Some(name);
        } else if let Some(name) = head("declare ")
            && line.ends_with('{')
        {
            within = Some(name);
        } else if let Some(name) = head("export type ")
            // `StyleProps` is the property table's, read from it (`styles`).
            && (name == "State"
                || COMPOSITION_TABLES.contains(&name.as_str())
                || (name.ends_with("Props") && name != "StyleProps"))
            && line.ends_with('{')
        {
            within = Some(name);
        }
    }
    items
}

/// What `ui.contribute` and `ui.filter` take: composition's tables, each
/// field an item (`HookFilter.text`).
const COMPOSITION_TABLES: &[&str] = &["HookContribution", "HookFilter"];

/// Names a Rust item list declares at its top level, not hidden:
/// `pub fn|struct|enum|trait|type|const|mod name` and what `pub use` brings.
fn rust_items(src: &str) -> BTreeSet<String> {
    rust_items_hidden_too(src)
        .into_iter()
        .filter(|(_, hidden)| !hidden)
        .map(|(name, _)| name)
        .collect()
}

/// [`rust_items`], each with whether it is hidden.
fn rust_items_hidden_too(src: &str) -> BTreeMap<String, bool> {
    let mut items = BTreeMap::new();
    let mut hidden = false;
    let mut lines = src.lines();
    while let Some(line) = lines.next() {
        if line.starts_with("#[doc(hidden)]") {
            hidden = true;
            continue;
        }
        if line.starts_with("#[") || line.starts_with("///") {
            continue;
        }
        let was_hidden = std::mem::take(&mut hidden);
        if let Some(rest) = line.strip_prefix("pub use ") {
            let mut whole = rest.to_string();
            while !whole.contains(';') {
                match lines.next() {
                    Some(more) => whole.push_str(more),
                    None => break,
                }
            }
            let whole = whole.trim_end_matches(';');
            let names = match (whole.find('{'), whole.rfind('}')) {
                (Some(open), Some(close)) => whole[open + 1..close].to_string(),
                _ => whole.rsplit("::").next().unwrap_or_default().to_string(),
            };
            for name in names.split(',') {
                let name = name.trim();
                let name = name.rsplit(" as ").next().unwrap_or(name);
                let name = name.rsplit("::").next().unwrap_or(name).trim();
                if !name.is_empty() && name != "self" {
                    items.insert(name.to_string(), was_hidden);
                }
            }
            continue;
        }
        for kind in [
            "pub fn ",
            "pub const fn ",
            "pub unsafe fn ",
            "pub struct ",
            "pub enum ",
            "pub trait ",
            "pub type ",
            "pub const ",
            "pub static ",
            "pub mod ",
        ] {
            if let Some(rest) = line.strip_prefix(kind) {
                let name: String = rest
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect();
                if !name.is_empty() {
                    items.insert(name, was_hidden);
                }
                break;
            }
        }
    }
    items
}

/// `impl View { pub fn … }`'s methods in `src`, not hidden.
fn view_methods(src: &str, into: &mut BTreeSet<String>) {
    let mut all = BTreeMap::new();
    methods(src, "View", &mut all);
    into.extend(all.into_iter().filter(|(_, h)| !h).map(|(m, _)| m));
}

/// `impl <ty> { pub fn … }`'s methods in `src` (`impl<…> <ty>` and
/// `impl <ty><'_>` too), each with whether it is hidden.
fn methods(src: &str, ty: &str, into: &mut BTreeMap<String, bool>) {
    let mut depth = 0usize;
    let mut in_view = false;
    let mut hidden = false;
    let (plain, lent) = (format!("impl {ty} {{"), format!("impl {ty}<'_> {{"));
    for line in src.lines() {
        if depth == 0 && line.starts_with("impl") && line.trim_end().ends_with(&format!(" {ty} {{"))
        {
            in_view = line.starts_with(&plain) || line.starts_with("impl<");
        }
        if depth == 0 && line.starts_with(&lent) {
            in_view = true;
        }
        if in_view && depth == 1 {
            let t = line.trim_start();
            if t.starts_with("#[doc(hidden)]") {
                hidden = true;
            } else if let Some(rest) = t.strip_prefix("pub fn ") {
                let name: String = rest
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect();
                into.insert(name, std::mem::take(&mut hidden));
            } else if !(t.starts_with("#[") || t.starts_with("///") || t.is_empty()) {
                hidden = false;
            }
        }
        for c in line.chars() {
            match c {
                '{' => depth += 1,
                '}' => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
        if depth == 0 {
            in_view = false;
        }
    }
}

/// The crates apps use beside zgx: each one's top-level items.
const APP_CRATES: &[&str] = &[
    "zgx-desktop",
    "zgx-components",
    "zgx-3d",
    "zgx-video",
    "zgx-terminal",
    "zgx-fx",
    "zgx-audio",
    "zgx-text",
    "zgx-gpu",
];

/// The public app-facing Rust API: `rust:zgx::compose::<element>`,
/// `rust:View::<method>`, `rust:<crate>::<item>`.
fn rust() -> BTreeSet<String> {
    let mut items = BTreeSet::new();
    let mut methods = BTreeSet::new();
    let src_dir = root().join("crates/zgx/src");
    let mut files: Vec<_> = std::fs::read_dir(&src_dir)
        .expect("zgx's sources")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "rs"))
        .collect();
    files.sort();
    for file in files {
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        let src = std::fs::read_to_string(&file).unwrap();
        if name == "compose.rs" || name.starts_with("compose_") {
            for item in rust_items(&src) {
                items.insert(format!("rust:zgx::compose::{item}"));
            }
        }
        view_methods(&src, &mut methods);
    }
    for m in methods {
        items.insert(format!("rust:View::{m}"));
    }
    for krate in APP_CRATES {
        let src = read(&format!("crates/{krate}/src/lib.rs"));
        for item in rust_items(&src) {
            items.insert(format!("rust:{}::{item}", krate.replace('-', "_")));
        }
    }
    items
}

/// zgx's composition items, hidden until it is published: held in step
/// all the same (`composition`).
const HIDDEN_COMPOSITION: &[&str] = &[
    "rust:zgx::compose::ViewTargets",
    "rust:zgx::compose::portable",
    "rust:zgx::compose::portable_adopting",
    "rust:View::class",
    "rust:View::hook",
    "rust:View::label",
    "rust:View::targets",
    "rust:View::untargeted",
];

/// Composition's Rust API, hidden or not until it is published: every item
/// of zgx-script's `composition.rs` (`rust:zgx_script::composition::Owner`), the
/// methods of its types (`rust:Owner::filter_text`), and zgx's
/// [`HIDDEN_COMPOSITION`], each of which must still be there.
fn composition(problems: &mut Vec<String>) -> BTreeSet<String> {
    let src = read("crates/zgx-script/src/composition.rs");
    let mut items: BTreeSet<String> = rust_items_hidden_too(&src)
        .into_keys()
        .map(|item| format!("rust:zgx_script::composition::{item}"))
        .collect();
    for ty in ["Owner", "Ranked", "Composition"] {
        let mut all = BTreeMap::new();
        methods(&src, ty, &mut all);
        items.extend(all.into_keys().map(|m| format!("rust:{ty}::{m}")));
    }
    let mut zgx = BTreeSet::new();
    let src_dir = root().join("crates/zgx/src");
    for entry in std::fs::read_dir(&src_dir).expect("zgx's sources") {
        let file = entry.unwrap().path();
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        if !(name == "compose.rs" || name.starts_with("compose_")) {
            continue;
        }
        let src = std::fs::read_to_string(&file).unwrap();
        for item in rust_items_hidden_too(&src).into_keys() {
            zgx.insert(format!("rust:zgx::compose::{item}"));
        }
        let mut all = BTreeMap::new();
        methods(&src, "View", &mut all);
        zgx.extend(all.into_keys().map(|m| format!("rust:View::{m}")));
    }
    for item in HIDDEN_COMPOSITION {
        if zgx.contains(*item) {
            items.insert(item.to_string());
        } else {
            problems.push(format!("HIDDEN_COMPOSITION's {item} is no longer in zgx"));
        }
    }
    items
}

/// Every style: `style.<name>` (zgx-script's property table).
/// How Luau gives a property's value, beyond the property: `type.Reactive`
/// (a literal, a state, or a function of states, followed), while
/// `zgx.d.luau.in` exports it.
fn value_types() -> BTreeSet<String> {
    let src = read("crates/zgx-script/types/zgx.d.luau.in");
    ["Reactive"]
        .into_iter()
        .filter(|name| src.contains(&format!("export type {name}<")))
        .map(|name| format!("type.{name}"))
        .collect()
}

fn styles() -> BTreeSet<String> {
    zgx_c::prop_names().map(|n| format!("style.{n}")).collect()
}

/// Every proc, type and constant the Odin package declares (`name ::`).
fn odin_names() -> BTreeSet<String> {
    let dir = root().join("bindings/odin/zgx");
    let mut names = BTreeSet::new();
    for entry in std::fs::read_dir(&dir).expect("the Odin package") {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|x| x != "odin") {
            continue;
        }
        for line in std::fs::read_to_string(&path).unwrap().lines() {
            let Some((name, _)) = line.split_once(" ::") else {
                continue;
            };
            if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                names.insert(name.to_string());
            }
        }
    }
    names
}

#[derive(Debug)]
enum Says {
    Odin(Vec<String>),
    Missing,
    Exception,
}

/// Every line of `bindings/odin/parity/*.txt`: item → (file, what it says).
fn manifest(problems: &mut Vec<String>) -> BTreeMap<String, (String, Says)> {
    let dir = root().join("bindings/odin/parity");
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .expect("bindings/odin/parity")
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "txt"))
        .collect();
    files.sort();
    let mut lines = BTreeMap::new();
    for path in files {
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        for (n, line) in std::fs::read_to_string(&path).unwrap().lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let at = format!("{file}:{}", n + 1);
            let Some((item, says)) = line.split_once(char::is_whitespace) else {
                problems.push(format!("{at}: `{line}` says nothing for Odin"));
                continue;
            };
            let says = says.trim();
            let says = if says == "missing" {
                Says::Missing
            } else if let Some(why) = says
                .strip_prefix("luau-only:")
                .or_else(|| says.strip_prefix("not-for-apps:"))
                .or_else(|| says.strip_prefix("odin-core:"))
            {
                if why.trim().len() < 12 {
                    problems.push(format!("{at}: {item}'s exception gives no reason"));
                }
                Says::Exception
            } else if says
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == ' ')
            {
                Says::Odin(says.split_whitespace().map(str::to_string).collect())
            } else {
                problems.push(format!(
                    "{at}: `{says}` is no Odin proc, `missing` or exception"
                ));
                continue;
            };
            if let Some((other, _)) = lines.insert(item.to_string(), (at.clone(), says)) {
                problems.push(format!("{at}: {item} is listed again (first at {other})"));
            }
        }
    }
    lines
}

#[test]
fn odin_has_everything_or_says_why_not() {
    let mut problems = Vec::new();
    let lines = manifest(&mut problems);
    let odin = odin_names();
    let mut items = luau();
    items.extend(styles());
    items.extend(value_types());
    items.extend(rust());
    items.extend(composition(&mut problems));

    let mut unlisted = Vec::new();
    for item in &items {
        if !lines.contains_key(item) {
            unlisted.push(item.clone());
        }
    }
    for (item, (at, says)) in &lines {
        if !items.contains(item) {
            problems.push(format!("{at}: {item} is no longer in Luau's or Rust's API"));
        }
        match says {
            Says::Odin(names) => {
                for name in names.iter().filter(|name| !odin.contains(*name)) {
                    problems.push(format!("{at}: {item}'s Odin `{name}` doesn't exist"));
                }
            }
            Says::Missing => problems.push(format!(
                "{at}: {item} is `missing`: give it its Odin proc, or an exception with its reason"
            )),
            _ => {}
        }
    }
    if !unlisted.is_empty() {
        if std::env::var_os("ZGX_PARITY_NEW").is_some() {
            for item in &unlisted {
                println!("{item}  missing");
            }
        }
        problems.push(format!(
            "{} items have no line in bindings/odin/parity/*.txt: add each to its area's \
             file with its Odin proc, `missing`, or a reasoned exception \
             (ZGX_PARITY_NEW=1 prints them):\n  {}",
            unlisted.len(),
            unlisted.join("\n  ")
        ));
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// How far Odin is: printed, for the parity report (`--nocapture`).
#[test]
fn odin_parity_counts() {
    let mut problems = Vec::new();
    let lines = manifest(&mut problems);
    let mut by_file: BTreeMap<String, [usize; 3]> = BTreeMap::new();
    for (at, says) in lines.values() {
        let file = at.split(':').next().unwrap_or_default().to_string();
        let counts = by_file.entry(file).or_default();
        match says {
            Says::Odin(_) => counts[0] += 1,
            Says::Missing => counts[1] += 1,
            Says::Exception => counts[2] += 1,
        }
    }
    for (file, [have, missing, exceptions]) in by_file {
        println!("{file}: {have} in Odin, {missing} missing, {exceptions} exceptions");
    }
}

/// The Odin package opm installs (`bindings/odin/zgx/odin.toml`) is the
/// workspace's version, whose release carries its library's archives
/// (`tag = "v{version}"`), and names an archive for each platform the
/// release builds one for (release.yml's `foreign` job), no more.
#[test]
fn the_odin_package_is_the_workspace_version_with_every_release_archive() {
    let version = |text: &str, path: &str| -> String {
        let line = (text.lines())
            .find(|l| l.starts_with("version = \""))
            .unwrap_or_else(|| panic!("{path}: no version"));
        line["version = \"".len()..line.len() - 1].to_owned()
    };
    let package = read("bindings/odin/zgx/odin.toml");
    assert_eq!(
        version(&package, "bindings/odin/zgx/odin.toml"),
        version(&read("Cargo.toml"), "Cargo.toml"),
        "bindings/odin/zgx/odin.toml's version is the workspace's: a release's tag names both"
    );
    let assets = (package.lines())
        .find(|l| l.starts_with("assets = {"))
        .expect("bindings/odin/zgx/odin.toml: [foreign.zgx] assets");
    let inside = assets["assets = {".len()..]
        .trim_end()
        .trim_end_matches('}');
    let named: BTreeSet<String> = (inside.split(','))
        .filter_map(|pair| pair.split_once('='))
        .map(|(platform, file)| {
            let (platform, file) = (platform.trim(), file.trim().trim_matches('"'));
            let ext = if platform.starts_with("windows") {
                "zip"
            } else {
                "tar.gz"
            };
            assert_eq!(
                file,
                format!("zgx-foreign-{platform}.{ext}"),
                "{platform}'s archive"
            );
            platform.to_owned()
        })
        .collect();
    let built: BTreeSet<String> = (read(".github/workflows/release.yml").lines())
        .filter_map(|l| {
            l.split_once("platform: ")
                .map(|(_, p)| p.trim_end_matches(" }").trim())
        })
        .map(str::to_owned)
        .collect();
    assert_eq!(
        named, built,
        "the package's archives are those release.yml builds"
    );
}
