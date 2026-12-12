//! Odin has everything an app can do with zgx: every call, element,
//! property, event and method of Luau's API (`zgx.d.luau.in`), every field
//! of its option tables (`FetchOptions.on_chunk`), every style (zgx-script's
//! property table) and the public app-facing Rust API (zgx's elements and
//! `View`'s methods, and each app-facing crate's items).
//!
//! Each is a line of `bindings/odin/parity/<area>.txt`, saying what Odin has
//! for it: a proc, type or constant, a struct's field (`Fetch_Options.body`)
//! or a proc's parameter (`tween.ease`):
//!
//! ```text
//! ui.checkbox        checkbox                 the Odin proc (any file of bindings/odin/zgx)
//! ui.module          luau-only: <why>         an exception, with its reason
//! rust:zgx::...      not-for-apps: <why>      an exception, with its reason
//! ```
//!
//! This fails when anything has no line (a new call in Luau or Rust, with
//! nothing said for Odin), when a line names what no longer exists, when
//! its Odin proc doesn't exist, when an exception gives no reason, or when
//! a line says `missing`: Odin does everything, or says why not, so it
//! can't silently fall behind. An app crate's modules and types hold their
//! items and methods, each listed too (`rust:zgx_fx::Fx::fire`), unless
//! what holds it is an exception, which covers them. `ZGX_PARITY_NEW=1`
//! prints a line for each unlisted item, `missing`, to paste into its
//! area's file and map.
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// A field or method on a line of its own, `tabs` tabs in: `\tname:`,
/// `\tread name:` or `\tfunction name(`.
fn member(line: &str, tabs: usize) -> Option<&str> {
    let rest = line.strip_prefix(&"\t".repeat(tabs)[..])?;
    if rest.starts_with(['\t', ' ', '-']) {
        return None;
    }
    let rest = rest.strip_prefix("read ").unwrap_or(rest);
    let rest = rest.strip_prefix("function ").unwrap_or(rest);
    let end = rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))?;
    let name = &rest[..end];
    let after = &rest[end..];
    (!name.is_empty() && (after.starts_with(':') || after.starts_with('('))).then_some(name)
}

/// Every item of Luau's API, by its name: `ui.<member>`, `anime.<member>`,
/// `audio.<member>`, `<Type>.<member>` (an extern type's, or an exported
/// table type's own fields: `State`'s, a `*Props` type's, and every option
/// table's, as `FetchOptions.on_chunk`), and the members of a table within
/// `ui`, `anime` or `audio` (`ui.clipboard.read_html`, `anime.utils.snap`).
/// The tables listing styles are the property table's, each style read from
/// it (`styles`).
fn luau() -> BTreeSet<String> {
    let src = read("crates/zgx-script/types/zgx.d.luau.in");
    let mut items = BTreeSet::new();
    let mut within: Option<String> = None;
    // A `declare`'s, whose `\tname: {` tables hold members of their own.
    let mut declared = false;
    let mut table: Option<String> = None;
    for line in src.lines() {
        if let Some(owner) = &within {
            if line.starts_with('}') || line == "end" {
                within = None;
                table = None;
            } else if let Some(inner) = &table {
                if line == "\t}" || line == "\t}," {
                    table = None;
                } else if let Some(name) = member(line, 2) {
                    items.insert(format!("{owner}.{inner}.{name}"));
                }
            } else if let Some(name) = member(line, 1) {
                items.insert(format!("{owner}.{name}"));
                if declared && line.ends_with(&format!("{name}: {{")) {
                    table = Some(name.to_string());
                }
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
        declared = false;
        if let Some(name) = head("declare extern type ") {
            within = Some(name);
        } else if let Some(name) = head("declare ")
            && line.ends_with('{')
        {
            within = Some(name);
            declared = true;
        } else if let Some(name) = head("export type ")
            && !STYLE_TABLES.contains(&name.as_str())
            && !ODIN_LACKS.iter().any(|(lacking, _)| *lacking == name)
            && line.ends_with('{')
        {
            within = Some(name);
        }
    }
    items
}

/// Luau's tables of styles: each style is the property table's
/// (`style.<name>`), so their fields are not items again.
const STYLE_TABLES: &[&str] = &["StyleProps", "Styles", "ElementParams", "ElementKeys"];

/// Option tables Odin can't yet give every field of, each with what it
/// lacks: their fields are not checked until it can. Each goes as the
/// change giving Odin what it lacks lists its fields; a new table is
/// checked from the start.
const ODIN_LACKS: &[(&str, &str)] = &[];

/// Names a Rust item list declares at its top level, not hidden:
/// `pub fn|struct|enum|trait|type|const|mod name` and what `pub use` brings.
fn rust_items(src: &str) -> BTreeSet<String> {
    rust_decls(src).into_iter().map(|(name, _)| name).collect()
}

/// [`rust_items`], each with how it's declared: `use`, `fn`, `struct`…, and
/// `mod;` for a module in a file of its own.
fn rust_decls(src: &str) -> Vec<(String, &'static str)> {
    rust_decls_hidden_too(src)
        .into_iter()
        .filter(|(_, _, hidden)| !hidden)
        .map(|(name, kind, _)| (name, kind))
        .collect()
}

/// [`rust_items`], each with whether it is hidden.
fn rust_items_hidden_too(src: &str) -> BTreeMap<String, bool> {
    rust_decls_hidden_too(src)
        .into_iter()
        .map(|(name, _, hidden)| (name, hidden))
        .collect()
}

/// [`rust_decls`], hidden ones too, each with whether it is.
fn rust_decls_hidden_too(src: &str) -> Vec<(String, &'static str, bool)> {
    let mut items = Vec::new();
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
                    items.push((name.to_string(), "use", was_hidden));
                }
            }
            continue;
        }
        for (prefix, kind) in [
            ("pub fn ", "fn"),
            ("pub const fn ", "fn"),
            ("pub unsafe fn ", "fn"),
            ("pub struct ", "struct"),
            ("pub enum ", "enum"),
            ("pub trait ", "trait"),
            ("pub type ", "type"),
            ("pub const ", "const"),
            ("pub static ", "static"),
            ("pub mod ", "mod"),
        ] {
            if let Some(rest) = line.strip_prefix(prefix) {
                let name: String = rest
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect();
                if !name.is_empty() {
                    let file = kind == "mod" && line.trim_end().ends_with(';');
                    items.push((name, if file { "mod;" } else { kind }, was_hidden));
                }
                break;
            }
        }
    }
    items
}

/// `impl View { pub fn … }`'s methods in `src`, not hidden.
fn view_methods(src: &str, into: &mut BTreeSet<String>) {
    impl_methods(
        src,
        |line| {
            line.trim_end().ends_with(" View {")
                && (line.starts_with("impl View {") || line.starts_with("impl<"))
        },
        into,
    );
}

/// What an app holds beside its views, whose methods it calls: each
/// type's file and `impl` line.
const CORE_TYPES: &[(&str, &str, &str)] = &[
    ("Runtime", "reactive.rs", "impl Runtime {"),
    ("Effect", "reactive.rs", "impl Effect {"),
    ("Signal", "reactive.rs", "impl<T: 'static> Signal<T> {"),
    ("Tasks", "compose.rs", "impl Tasks {"),
    ("Context", "compose.rs", "impl Context {"),
    ("NodeHandle", "compose.rs", "impl NodeHandle {"),
];

/// The methods, not hidden, of the `impl` blocks in `src` whose first line
/// `head` accepts.
fn impl_methods(src: &str, head: impl Fn(&str) -> bool, into: &mut BTreeSet<String>) {
    let mut all = BTreeMap::new();
    impl_methods_hidden_too(src, head, &mut all);
    into.extend(
        all.into_iter()
            .filter(|(_, hidden)| !hidden)
            .map(|(m, _)| m),
    );
}

/// [`impl_methods`], hidden ones too, each with whether it is.
fn impl_methods_hidden_too(
    src: &str,
    head: impl Fn(&str) -> bool,
    into: &mut BTreeMap<String, bool>,
) {
    let mut depth = 0usize;
    let mut inside = false;
    let mut hidden = false;
    for line in src.lines() {
        if depth == 0 && line.starts_with("impl") {
            inside = head(line);
        }
        if inside && depth == 1 {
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
            inside = false;
        }
    }
}

/// The methods, not hidden, of the trait `src` declares on the line `head`
/// (`pub trait Styled: Sized {`): its provided and required methods alike.
fn trait_methods(src: &str, head: &str) -> BTreeSet<String> {
    let mut methods = BTreeSet::new();
    let mut lines = src.lines().skip_while(|line| line.trim_end() != head);
    assert!(lines.next().is_some(), "{head}");
    let mut hidden = false;
    for line in lines.take_while(|line| *line != "}") {
        // Its own items, four spaces in; a body's lines are further in.
        let Some(t) = line.strip_prefix("    ").filter(|t| !t.starts_with(' ')) else {
            continue;
        };
        if t.starts_with("#[doc(hidden)]") {
            hidden = true;
        } else if let Some(rest) = t.strip_prefix("fn ") {
            let name: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            if !std::mem::take(&mut hidden) {
                methods.insert(name);
            }
        } else if !(t.starts_with("#[") || t.starts_with("///") || t.starts_with("//")) {
            hidden = false;
        }
    }
    methods
}

/// The types `impl Type {` or `impl<…> Type<…> {` blocks in `src` give
/// methods to (not a trait's impls).
fn impl_types(src: &str) -> BTreeSet<String> {
    let mut types = BTreeSet::new();
    for line in src.lines() {
        let Some(rest) = line.strip_prefix("impl") else {
            continue;
        };
        if line.contains(" for ") || !line.trim_end().ends_with('{') {
            continue;
        }
        let mut rest = rest;
        if rest.starts_with('<') {
            let mut depth = 0usize;
            let end = rest.char_indices().find_map(|(i, c)| {
                match c {
                    '<' => depth += 1,
                    '>' => depth -= 1,
                    _ => {}
                }
                (depth == 0).then_some(i + 1)
            });
            rest = &rest[end.unwrap_or(rest.len())..];
        }
        let name: String = rest
            .trim_start()
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        if name.starts_with(|c: char| c.is_ascii_uppercase()) {
            types.insert(name);
        }
    }
    types
}

/// The file of `pub mod name;` declared in `file`: `name.rs` or
/// `name/mod.rs` beside it (in its own directory for a `foo.rs`).
fn module_file(file: &Path, name: &str) -> Option<PathBuf> {
    let stem = file.file_stem()?.to_str()?;
    let dir = match stem {
        "lib" | "mod" => file.parent()?.to_path_buf(),
        _ => file.with_extension(""),
    };
    [
        dir.join(format!("{name}.rs")),
        dir.join(name).join("mod.rs"),
    ]
    .into_iter()
    .find(|p| p.exists())
}

/// Every `.rs` file under `dir`.
fn rust_files(dir: &Path, into: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, into);
        } else if path.extension().is_some_and(|x| x == "rs") {
            into.push(path);
        }
    }
}

/// An app crate's whole API, each item with what holds it: its top-level
/// items (`rust:zgx_audio::Bus`), those of its public modules
/// (`rust:zgx_video::player::PlayerOptions`, held by
/// `rust:zgx_video::player`; one re-exported at the top is listed there
/// alone) and its types' methods (`rust:zgx_audio::Bus::fade_to`, held by
/// `rust:zgx_audio::Bus`).
fn app_api(krate: &str, into: &mut BTreeMap<String, Option<String>>) {
    let name = krate.replace('-', "_");
    let lib = root().join(format!("crates/{krate}/src/lib.rs"));
    let top = rust_items(&std::fs::read_to_string(&lib).unwrap());
    // Each type's items with the file declaring them: a top-level one
    // before a module's. Two modules may each have their own (`Decoration`).
    let mut types: BTreeMap<String, Vec<(std::path::PathBuf, String)>> = BTreeMap::new();
    let mut sources = Vec::new();
    rust_files(&root().join(format!("crates/{krate}/src")), &mut sources);
    sources.sort();
    // What a `pub use` brings that is hidden where it is declared (each
    // declaration of its name hidden: `#[doc(hidden)] pub struct LineMark`
    // in a private module) is hidden still.
    let mut declared: BTreeMap<String, bool> = BTreeMap::new();
    for file in &sources {
        for (name, hidden) in top_level_hidden(&std::fs::read_to_string(file).unwrap()) {
            *declared.entry(name).or_insert(true) &= hidden;
        }
    }
    let mut files = vec![(lib, String::new(), None::<String>)];
    while let Some((file, path, holder)) = files.pop() {
        for (item, kind) in rust_decls(&std::fs::read_to_string(&file).unwrap()) {
            if holder.is_some() && top.contains(&item) {
                continue;
            }
            if kind == "use" && declared.get(&item) == Some(&true) {
                continue;
            }
            let key = format!("rust:{name}::{path}{item}");
            if matches!(kind, "struct" | "enum" | "type" | "use")
                && item.starts_with(|c: char| c.is_ascii_uppercase())
            {
                types
                    .entry(item.clone())
                    .or_default()
                    .push((file.clone(), key.clone()));
            }
            if kind == "mod;"
                && let Some(inner) = module_file(&file, &item)
            {
                files.push((inner, format!("{path}{item}::"), Some(key.clone())));
            }
            into.insert(key, holder.clone());
        }
    }
    for file in sources {
        let src = std::fs::read_to_string(&file).unwrap();
        for ty in impl_types(&src) {
            // The type this file declares, if it does; else the first,
            // unless this file has one of its own apps don't see (a
            // `pub(crate) struct Navigation` beside input's).
            let Some(key) = types.get(&ty).and_then(|found| {
                let here = found.iter().find(|(at, _)| *at == file);
                if here.is_none() && declares_unseen(&src, &ty) {
                    return None;
                }
                here.or(found.first()).map(|(_, key)| key)
            }) else {
                continue;
            };
            let mut methods = BTreeSet::new();
            impl_methods(&src, |line| impl_types(line).contains(&ty), &mut methods);
            for m in methods {
                into.insert(format!("{key}::{m}"), Some(key.clone()));
            }
        }
    }
}

/// Each struct, enum, trait, type alias and function `src` declares
/// public at its top level, and whether it is hidden (`#[doc(hidden)]`).
fn top_level_hidden(src: &str) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    let mut hidden = false;
    for line in src.lines() {
        if line.starts_with("#[doc(hidden)]") {
            hidden = true;
            continue;
        }
        if line.starts_with("#[") || line.starts_with("///") {
            continue;
        }
        let was_hidden = std::mem::take(&mut hidden);
        for prefix in [
            "pub struct ",
            "pub enum ",
            "pub trait ",
            "pub type ",
            "pub fn ",
        ] {
            if let Some(rest) = line.strip_prefix(prefix) {
                let name: String = rest
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                out.push((name, was_hidden));
            }
        }
    }
    out
}

/// Whether `src` declares a struct, enum or type alias named `ty` that
/// isn't public (`struct Rows`, `pub(crate) struct Navigation`).
fn declares_unseen(src: &str, ty: &str) -> bool {
    src.lines().any(|line| {
        let line = line.trim_start();
        let rest = line
            .strip_prefix("pub(crate) ")
            .or_else(|| line.strip_prefix("pub(super) "))
            .unwrap_or(line);
        ["struct ", "enum ", "type "].iter().any(|kind| {
            rest.strip_prefix(kind).is_some_and(|after| {
                after.strip_prefix(ty).is_some_and(|tail| {
                    !tail.starts_with(|c: char| c.is_alphanumeric() || c == '_')
                })
            })
        }) && !line.starts_with("pub ")
    })
}

/// The crates apps use beside zgx, each listed whole (`app_api`): its
/// top-level items, its modules' items and its types' methods. zgx-dom's
/// are the page's: an Odin app runs in one (`bindings/odin/web`), so each
/// says what Odin has there, as zgx-desktop's say what it has on the
/// desktop.
const APP_CRATES: &[&str] = &[
    "zgx-desktop",
    "zgx-dom",
    "zgx-components",
    "zgx-3d",
    "zgx-video",
    "zgx-terminal",
    "zgx-fx",
    "zgx-audio",
    "zgx-text",
    "zgx-gpu",
    "zgx-module",
];

/// The public app-facing Rust API: `rust:zgx::compose::<element>`,
/// `rust:View::<method>`, `rust:<crate>::<item>`, each with what holds it
/// (an app crate's module or type, whose exception covers it).
fn rust() -> BTreeMap<String, Option<String>> {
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
    // Every style a Rust view takes (`Styled`, which views and style
    // patches share): each a style's proc in Odin, or what does as it does.
    let style = std::fs::read_to_string(src_dir.join("style.rs")).unwrap();
    for m in trait_methods(&style, "pub trait Styled: Sized {") {
        items.insert(format!("rust:Styled::{m}"));
    }
    for (ty, file, head) in CORE_TYPES {
        let src = std::fs::read_to_string(src_dir.join(file)).unwrap();
        let mut methods = BTreeSet::new();
        impl_methods(&src, |line| line.trim_end() == *head, &mut methods);
        assert!(!methods.is_empty(), "{ty}'s methods in {file}");
        for m in methods {
            items.insert(format!("rust:{ty}::{m}"));
        }
    }
    let mut held: BTreeMap<String, Option<String>> =
        items.into_iter().map(|item| (item, None)).collect();
    for krate in APP_CRATES {
        app_api(krate, &mut held);
    }
    let mut core = BTreeMap::new();
    app_api("zgx", &mut core);
    for (key, holder) in core {
        let rest = key.strip_prefix("rust:zgx::").unwrap_or(&key);
        // A core type's method, listed as `rust:<Type>::<method>` already.
        let mut tail = rest.rsplit("::");
        if let (Some(m), Some(ty), Some(_)) = (tail.next(), tail.next(), tail.next())
            && held.contains_key(&format!("rust:{ty}::{m}"))
        {
            continue;
        }
        held.entry(key).or_insert(holder);
    }
    held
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

/// `impl <ty> {`, `impl<…> <ty> {` and `impl <ty><'_> {`: the first line of
/// one of `ty`'s own `impl` blocks.
fn impl_of(ty: &str) -> impl Fn(&str) -> bool {
    let (plain, lent, generic) = (
        format!("impl {ty} {{"),
        format!("impl {ty}<'_> {{"),
        format!(" {ty} {{"),
    );
    move |line: &str| {
        line.starts_with(&plain)
            || line.starts_with(&lent)
            || line.starts_with("impl<") && line.trim_end().ends_with(&generic)
    }
}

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
        impl_methods_hidden_too(&src, impl_of(ty), &mut all);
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
        impl_methods_hidden_too(&src, impl_of("View"), &mut all);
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

/// Every proc, type and constant the Odin package declares (`name ::`),
/// each struct's fields (`Type.field`) and each proc's parameters
/// (`proc.param`): what a Luau option table's field is in Odin.
fn odin_names() -> BTreeSet<String> {
    let dir = root().join("bindings/odin/zgx");
    let mut names = BTreeSet::new();
    let word = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    for entry in std::fs::read_dir(&dir).expect("the Odin package") {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|x| x != "odin") {
            continue;
        }
        let src = std::fs::read_to_string(&path).unwrap();
        let mut lines = src.lines();
        while let Some(line) = lines.next() {
            let Some((name, rest)) = line.split_once(" ::") else {
                continue;
            };
            if !word(name) {
                continue;
            }
            names.insert(name.to_string());
            let rest = rest.trim_start();
            if rest.starts_with("struct") && rest.trim_end().ends_with('{') {
                // A field a line, one tab in: `\tname: type,` (or
                // `\ta, b: type,`), up to the closing brace.
                for field in lines.by_ref() {
                    if field.starts_with('}') {
                        break;
                    }
                    let Some(field) = field.strip_prefix('\t') else {
                        continue;
                    };
                    if field.starts_with(['\t', '/']) {
                        continue;
                    }
                    if let Some((these, _)) = field.split_once(':') {
                        for f in these.split(',').map(str::trim).filter(|f| word(f)) {
                            names.insert(format!("{name}.{f}"));
                        }
                    }
                }
            } else if let Some(sig) = rest.strip_prefix("proc(") {
                // Its parameters, up to the parenthesis closing the list.
                let (mut sig, mut depth) = (sig.to_string(), 1usize);
                let mut params = String::new();
                loop {
                    for c in sig.chars() {
                        match c {
                            '(' => depth += 1,
                            ')' => depth -= 1,
                            _ => {}
                        }
                        if depth == 0 {
                            break;
                        }
                        params.push(c);
                    }
                    if depth == 0 {
                        break;
                    }
                    match lines.next() {
                        Some(more) => sig = more.to_string(),
                        None => break,
                    }
                }
                // Split at the commas between parameters, not inside a
                // type's brackets or a default's braces.
                let (mut part, mut nest) = (String::new(), 0i32);
                let mut parts = Vec::new();
                for c in params.chars() {
                    match c {
                        '(' | '[' | '{' => nest += 1,
                        ')' | ']' | '}' => nest -= 1,
                        ',' if nest == 0 => {
                            parts.push(std::mem::take(&mut part));
                            continue;
                        }
                        _ => {}
                    }
                    part.push(c);
                }
                parts.push(part);
                for part in parts {
                    let part = part.trim().trim_start_matches("#any_int ");
                    let head = part.split([':', '=']).next().unwrap_or_default().trim();
                    let head = head.trim_start_matches('$').trim_start_matches("..");
                    if word(head) {
                        names.insert(format!("{name}.{head}"));
                    }
                }
            }
        }
    }
    names
}

#[derive(Debug)]
enum Says {
    Odin(String),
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
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
                && !says.starts_with('.')
                && !says.ends_with('.')
            {
                Says::Odin(says.to_string())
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
    let held = rust();
    items.extend(held.keys().cloned());
    items.extend(composition(&mut problems));

    // An item's exception covers what it holds: a module's items, a type's
    // methods.
    let excused = |item: &str| {
        let mut at = held.get(item).cloned().flatten();
        while let Some(holder) = at {
            if matches!(lines.get(&holder), Some((_, Says::Exception))) {
                return true;
            }
            at = held.get(&holder).cloned().flatten();
        }
        false
    };
    let mut unlisted = Vec::new();
    for item in &items {
        if !lines.contains_key(item) && !excused(item) {
            unlisted.push(item.clone());
        }
    }
    for (item, (at, says)) in &lines {
        if !items.contains(item) {
            problems.push(format!("{at}: {item} is no longer in Luau's or Rust's API"));
        }
        match says {
            Says::Odin(name) if !odin.contains(name) => {
                problems.push(format!("{at}: {item}'s Odin `{name}` doesn't exist"));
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
