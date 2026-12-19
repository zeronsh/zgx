//! A plugin's edge (`src/plugins/imports.rs`) and its side of it
//! (`bindings/odin/zgx/guest_generated.odin`), written from zgx's headers
//! and zgx-script's function kinds: every function of the C interface as a
//! plugin's import, every kind of function zgx calls back (the headers'
//! typedefs, and the kinds a `tag::FN` property's function is read as)
//! called through the plugin's export for it. This writes them and fails if
//! the committed files differ (`ZGX_BLESS=1` writes them).
//!
//! Every pointer crossing says how it crosses, or this fails: a handle (what
//! zgx made), bytes or plain structs read in place, structs holding
//! pointers converted field by field, arrays as long as a count beside them
//! says, functions called back through the plugin.
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Ty {
    Prim(&'static str),
    Size,
    Void,
    /// Whether what it points at is const, and that.
    Ptr(bool, Box<Ty>),
    Arr(Box<Ty>, usize),
    Struct(String),
    Opaque(String),
    Fn(String),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Decl {
    name: String,
    ty: Ty,
    /// A parameter written as an array (`float out[3]`): a pointer to so many.
    fixed: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Sig {
    ret: Ty,
    params: Vec<Decl>,
}

struct Func {
    name: String,
    sig: Sig,
    feature: Option<String>,
}

#[derive(Default)]
struct Api {
    structs: BTreeMap<String, Vec<Decl>>,
    kinds: BTreeMap<String, Sig>,
    funcs: Vec<Func>,
    /// Kinds a `tag::FN` property's function is read as: the kind's name,
    /// and its Rust path.
    bridged: Vec<(String, String)>,
}

/// Structs whose words mean what a tag in them says: converted by
/// `src/plugins/special.rs`.
const SPECIAL: &[&str] = &["zgx_prop", "zgx_anime_value", "zgx_message_arg"];

/// What `src/plugins/special.rs` converts with: structs a property points at.
const SPECIAL_WANTS: &[&str] = &[
    "zgx_key_binding",
    "zgx_form_field",
    "zgx_grid_column",
    "zgx_palette_command",
    "rs_RawBackgroundLayer",
    "zgx_str",
];

/// How many a pointer points at, where no count beside it says: the
/// function or kind, the parameter, and a Rust expression of the
/// parameters' host values (or a number).
const COUNTS: &[(&str, &str, &str)] = &[
    ("zgx_keys", "out", "count as usize"),
    ("rs_native_KeysFn", "out", "count as usize"),
    ("rs_containers_HeightsFn", "out", "count as usize"),
    ("rs_containers_StickyFn", "out", "count as usize"),
    ("rs_media_ViewFn", "out", "16"),
    ("rs_media_ParamsFn", "out", "16"),
    ("rs_events_DragFn", "payload", "1"),
    ("zgx_anime_clean", "props", "count as usize"),
    ("zgx_bus_duck", "states", "4"),
    ("zgx_bus_add_binaural", "states", "2"),
    ("zgx_drag_fn", "payload", "1"),
    ("zgx_term_options", "env", "2 * v.env_len as usize"),
    ("zgx_session_options", "env", "2 * v.env_len as usize"),
    ("zgx_clipboard", "types", "2 * v.type_count as usize"),
    ("zgx_request", "headers", "2 * v.header_count as usize"),
    ("zgx_response", "headers", "2 * v.header_count as usize"),
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

fn prim(word: &str) -> Option<Ty> {
    Some(match word {
        "uint8_t" | "char" | "u8" => Ty::Prim("u8"),
        "int8_t" | "i8" => Ty::Prim("i8"),
        "uint16_t" | "u16" => Ty::Prim("u16"),
        "int16_t" | "i16" => Ty::Prim("i16"),
        "uint32_t" | "u32" => Ty::Prim("u32"),
        "int32_t" | "i32" => Ty::Prim("i32"),
        "uint64_t" | "u64" => Ty::Prim("u64"),
        "int64_t" | "i64" => Ty::Prim("i64"),
        "float" | "f32" => Ty::Prim("f32"),
        "double" | "f64" => Ty::Prim("f64"),
        "bool" => Ty::Prim("bool"),
        "size_t" | "usize" => Ty::Size,
        "void" | "c_void" => Ty::Void,
        _ => return None,
    })
}

/// `s` split at `sep` outside brackets.
fn split_top(s: &str, sep: char) -> Vec<String> {
    let (mut out, mut cur, mut depth) = (Vec::new(), String::new(), 0i32);
    for c in s.chars() {
        match c {
            '(' | '[' | '{' | '<' => depth += 1,
            ')' | ']' | '}' | '>' => depth -= 1,
            _ => {}
        }
        if c == sep && depth == 0 {
            out.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
    }
    out.push(cur);
    out.into_iter()
        .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|s| !s.is_empty())
        .collect()
}

// ---------------------------------------------------------------- C

struct CNames {
    opaque: BTreeSet<String>,
    structs: BTreeSet<String>,
    kinds: BTreeSet<String>,
    aliases: BTreeMap<String, String>,
}

impl CNames {
    fn base(&self, word: &str) -> Ty {
        if let Some(t) = prim(word) {
            return t;
        }
        if let Some(a) = self.aliases.get(word) {
            return self.base(a);
        }
        if self.opaque.contains(word) {
            return Ty::Opaque(word.into());
        }
        if self.structs.contains(word) {
            return Ty::Struct(word.into());
        }
        if self.kinds.contains(word) {
            return Ty::Fn(word.into());
        }
        panic!("a C type zgx's headers don't declare: {word}")
    }
}

fn strip_c(src: &str) -> String {
    let mut out = String::new();
    let mut rest = src;
    while let Some(i) = rest.find("/*") {
        out.push_str(&rest[..i]);
        rest = &rest[i + rest[i..].find("*/").expect("a closed comment") + 2..];
    }
    out.push_str(rest);
    out.lines()
        .map(|l| l.split("//").next().unwrap_or(""))
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
        .replace("extern \"C\" {", "")
}

fn statements(src: &str) -> Vec<String> {
    let (mut out, mut cur, mut depth) = (Vec::new(), String::new(), 0i32);
    for c in src.chars() {
        match c {
            '{' | '(' => depth += 1,
            '}' | ')' => {
                if depth == 0 {
                    continue;
                }
                depth -= 1
            }
            _ => {}
        }
        if c == ';' && depth == 0 {
            out.push(
                std::mem::take(&mut cur)
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" "),
            );
        } else {
            cur.push(c);
        }
    }
    out
}

/// `const float *const faces[6]`, `void (*f)(void *data, …)`,
/// `const float (*directions)[3]`: one declaration.
fn c_decl(
    n: &CNames,
    s: &str,
    owner: &str,
    kinds: &mut BTreeMap<String, Sig>,
    field: bool,
) -> Decl {
    let s = s.replace("struct ", "");
    if let Some(i) = s.find("(*") {
        let close = i + s[i..].find(')').expect("a declarator");
        let name = s[i + 2..close].trim().to_string();
        let after = s[close + 1..].trim();
        let before = s[..i].trim();
        if after.starts_with('(') {
            // A function's pointer, its kind named for where it is.
            let params = &after[1..after.rfind(')').expect("parameters")];
            let kind = format!("{owner}_{name}");
            let sig = c_sig(n, before, params, &kind, kinds);
            kinds.insert(kind.clone(), sig);
            return Decl {
                name,
                ty: Ty::Fn(kind),
                fixed: None,
            };
        }
        // A pointer to an array.
        let len: usize = after
            .trim_matches(|c| c == '[' || c == ']')
            .parse()
            .expect("an array's length");
        let konst = before.starts_with("const ");
        let base = n.base(before.trim_start_matches("const ").trim());
        return Decl {
            name,
            ty: Ty::Ptr(konst, Box::new(Ty::Arr(Box::new(base), len))),
            fixed: None,
        };
    }
    let s = s.replace('*', " * ");
    let mut words: Vec<&str> = s.split_whitespace().collect();
    let mut last = words.pop().expect("a name").to_string();
    let mut arr = None;
    if let Some(i) = last.find('[') {
        arr = Some(
            last[i + 1..last.len() - 1]
                .parse::<usize>()
                .expect("an array's length"),
        );
        last.truncate(i);
    }
    let mut konst = false;
    let mut ty: Option<Ty> = None;
    for w in words {
        match (w, &ty) {
            ("const", _) => konst = true,
            ("*", Some(t)) => {
                ty = Some(Ty::Ptr(konst, Box::new(t.clone())));
                konst = false;
            }
            (w, None) => ty = Some(n.base(w)),
            (w, Some(_)) => panic!("{owner}: unread `{w}` in `{s}`"),
        }
    }
    let ty = ty.expect("a type");
    match arr {
        Some(len) if field => Decl {
            name: last,
            ty: Ty::Arr(Box::new(ty), len),
            fixed: None,
        },
        Some(len) => Decl {
            name: last,
            ty: Ty::Ptr(konst, Box::new(ty)),
            fixed: Some(len),
        },
        None => Decl {
            name: last,
            ty,
            fixed: None,
        },
    }
}

fn c_sig(
    n: &CNames,
    ret: &str,
    params: &str,
    owner: &str,
    kinds: &mut BTreeMap<String, Sig>,
) -> Sig {
    let ret = c_decl(n, &format!("{ret} ret"), owner, kinds, false).ty;
    let params = split_top(params, ',')
        .into_iter()
        .filter(|p| p != "void")
        .map(|p| c_decl(n, &p, owner, kinds, false))
        .collect();
    Sig { ret, params }
}

fn c_fields(n: &CNames, body: &str, owner: &str, kinds: &mut BTreeMap<String, Sig>) -> Vec<Decl> {
    let mut out = Vec::new();
    for f in body.split(';').map(str::trim).filter(|f| !f.is_empty()) {
        let parts = split_top(f, ',');
        let first = &parts[0];
        // `float x, y`, `void *data, *user`: the rest share the first's type.
        let head = first.replace('*', " * ");
        let words: Vec<&str> = head.split_whitespace().collect();
        let base: Vec<&str> = words
            .iter()
            .take_while(|w| **w == "const" || **w == "struct")
            .copied()
            .collect();
        let base = format!("{} {}", base.join(" "), words[base.len()]);
        out.push(c_decl(n, first, owner, kinds, true));
        for p in &parts[1..] {
            out.push(c_decl(n, &format!("{base} {p}"), owner, kinds, true));
        }
    }
    out
}

fn c_api(api: &mut Api) {
    let dir = root().join("crates/zgx-c/include");
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    files.sort();
    let src: String = files
        .iter()
        .filter(|p| p.extension().is_some_and(|e| e == "h"))
        .map(|p| strip_c(&read(p)) + "\n")
        .collect();
    let stmts = statements(&src);
    let mut n = CNames {
        opaque: BTreeSet::new(),
        structs: BTreeSet::new(),
        kinds: BTreeSet::new(),
        aliases: BTreeMap::new(),
    };
    for s in &stmts {
        // `struct zgx_menu_entry { … };`, its typedef beside it.
        if let Some(t) = s.strip_prefix("struct ").filter(|t| t.contains('{')) {
            let name = t[..t.find('{').unwrap()].trim().to_string();
            n.structs.insert(name);
            continue;
        }
        let Some(t) = s.strip_prefix("typedef ") else {
            continue;
        };
        if t.starts_with("struct") && t.contains('{') {
            n.structs
                .insert(t[t.rfind('}').unwrap() + 1..].trim().into());
        } else if t.starts_with("struct ") {
            n.opaque.insert(t.split_whitespace().last().unwrap().into());
        } else if let Some(i) = t.find("(*") {
            n.kinds
                .insert(t[i + 2..i + t[i..].find(')').unwrap()].trim().into());
        } else {
            let w: Vec<&str> = t.split_whitespace().collect();
            n.aliases
                .insert(w[w.len() - 1].into(), w[..w.len() - 1].join(" "));
        }
    }
    let defined: Vec<String> = n.structs.iter().cloned().collect();
    for d in defined {
        n.opaque.remove(&d);
    }
    for s in &stmts {
        if let Some(t) = s.strip_prefix("typedef ") {
            if t.starts_with("struct") && t.contains('{') {
                let name = t[t.rfind('}').unwrap() + 1..].trim().to_string();
                let body = &t[t.find('{').unwrap() + 1..t.rfind('}').unwrap()];
                let fields = c_fields(&n, body, &name, &mut api.kinds);
                api.structs.insert(name, fields);
            } else if let Some(i) = t.find("(*") {
                let close = i + t[i..].find(')').unwrap();
                let name = t[i + 2..close].trim().to_string();
                let rest = t[close + 1..].trim();
                let sig = c_sig(&n, &t[..i], &rest[1..rest.len() - 1], &name, &mut api.kinds);
                api.kinds.insert(name, sig);
            }
            continue;
        }
        if let Some(t) = s.strip_prefix("struct ").filter(|t| t.contains('{')) {
            let name = t[..t.find('{').unwrap()].trim().to_string();
            let body = &t[t.find('{').unwrap() + 1..t.rfind('}').unwrap()];
            let fields = c_fields(&n, body, &name, &mut api.kinds);
            api.structs.insert(name, fields);
            continue;
        }
        if s.starts_with("enum") || s.is_empty() {
            continue;
        }
        let open = s
            .find('(')
            .unwrap_or_else(|| panic!("an unread declaration: {s}"));
        let head = &s[..open];
        let name_at = head
            .rfind(|c: char| !(c.is_alphanumeric() || c == '_'))
            .map_or(0, |i| i + 1);
        let name = head[name_at..].to_string();
        let params = &s[open + 1..s.rfind(')').unwrap()];
        let sig = c_sig(&n, &head[..name_at], params, &name, &mut api.kinds);
        api.funcs.push(Func {
            name,
            sig,
            feature: None,
        });
    }
}

/// The feature each exported function needs: its module's, as zgx-c's
/// sources gate it.
fn features(api: &mut Api) {
    let src = root().join("crates/zgx-c/src");
    let mut files = Vec::new();
    rust_files(&src, &mut files);
    let mut gated: BTreeMap<PathBuf, String> = BTreeMap::new();
    for f in &files {
        let text = read(f);
        let lines: Vec<&str> = text.lines().collect();
        for (i, l) in lines.iter().enumerate() {
            let Some(feature) = l
                .trim()
                .strip_prefix("#[cfg(feature = \"")
                .and_then(|r| r.strip_suffix("\")]"))
            else {
                continue;
            };
            let Some(next) = lines.get(i + 1) else {
                continue;
            };
            let next = next.trim();
            let Some(m) = next
                .strip_prefix("pub mod ")
                .or_else(|| next.strip_prefix("mod "))
                .and_then(|r| r.strip_suffix(';'))
            else {
                continue;
            };
            let dir = if f
                .file_name()
                .is_some_and(|n| n == "lib.rs" || n == "mod.rs")
            {
                f.parent().unwrap().to_path_buf()
            } else {
                f.with_extension("")
            };
            gated.insert(dir.join(m), feature.to_string());
        }
    }
    let mut defined: BTreeMap<String, Option<String>> = BTreeMap::new();
    for f in &files {
        let text = read(f);
        let feature = gated
            .iter()
            .find(|(m, _)| f.with_extension("").starts_with(m))
            .map(|(_, x)| x.clone());
        for l in text.lines() {
            if let Some(i) = l.find("extern \"C\" fn zgx_") {
                let name: String = l[i + 14..]
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                defined.insert(name, feature.clone());
            }
        }
    }
    for f in &mut api.funcs {
        f.feature = defined.get(&f.name).cloned().flatten();
    }
}

fn rust_files(dir: &Path, into: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            rust_files(&p, into);
        } else if p.extension().is_some_and(|e| e == "rs") {
            into.push(p);
        }
    }
}

// ---------------------------------------------------------------- Rust

fn strip_rust(src: &str) -> String {
    src.lines()
        .map(|l| {
            if l.trim_start().starts_with("//") {
                ""
            } else {
                l.split(" // ").next().unwrap()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn rs_ty(s: &str, structs: &BTreeSet<String>) -> Ty {
    let s = s.trim();
    if let Some(r) = s.strip_prefix("*const ") {
        return Ty::Ptr(true, Box::new(rs_ty(r, structs)));
    }
    if let Some(r) = s.strip_prefix("*mut ") {
        return Ty::Ptr(false, Box::new(rs_ty(r, structs)));
    }
    if let Some(r) = s.strip_prefix('[') {
        let r = r.strip_suffix(']').unwrap();
        let (t, len) = r.rsplit_once(';').unwrap();
        return Ty::Arr(Box::new(rs_ty(t, structs)), len.trim().parse().unwrap());
    }
    if let Some(inner) = s.strip_prefix("Option<").and_then(|r| r.strip_suffix('>')) {
        return rs_ty(inner, structs);
    }
    let last = s.rsplit("::").next().unwrap();
    if let Some(t) = prim(last) {
        return t;
    }
    if structs.contains(last) {
        Ty::Struct(format!("rs_{last}"))
    } else {
        Ty::Opaque(last.into())
    }
}

/// zgx-script's function kinds and the `#[repr(C)]` structs they take.
fn rust_api(api: &mut Api) {
    let dir = root().join("crates/zgx-script/src");
    let mut files = vec![dir.join("native.rs")];
    rust_files(&dir.join("native"), &mut files);
    let texts: Vec<(PathBuf, String)> = files
        .iter()
        .map(|f| (f.clone(), strip_rust(&read(f))))
        .collect();
    let mut names = BTreeSet::new();
    let mut bodies = Vec::new();
    for (_, t) in &texts {
        let mut rest = t.as_str();
        while let Some(i) = rest.find("#[repr(C)]") {
            rest = &rest[i + 10..];
            let Some(s) = rest.find("pub struct ") else {
                break;
            };
            // Attributes and derives only between.
            if rest[..s].lines().any(|l| {
                let l = l.trim();
                !l.is_empty() && !l.starts_with("#[")
            }) {
                continue;
            }
            let after = &rest[s + 11..];
            let name: String = after
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            let after = after[name.len()..].trim_start();
            if !after.starts_with('{') {
                continue;
            }
            let body = &after[1..after.find("\n}").or_else(|| after.find('}')).unwrap()];
            assert!(
                names.insert(name.clone()),
                "two zgx-script structs named {name}"
            );
            bodies.push((name, body.to_string()));
        }
    }
    for (name, body) in bodies {
        let fields = split_top(&body, ',')
            .into_iter()
            .filter(|f| !f.starts_with("#["))
            .map(|f| {
                let f = f.trim_start_matches("pub ");
                let (n, t) = f
                    .split_once(':')
                    .unwrap_or_else(|| panic!("{name}: a field `{f}`"));
                Decl {
                    name: n.trim().into(),
                    ty: rs_ty(t, &names),
                    fixed: None,
                }
            })
            .collect();
        api.structs.insert(format!("rs_{name}"), fields);
    }
    for (path, t) in &texts {
        let rel = path.strip_prefix(&dir).unwrap().with_extension("");
        let mut module: Vec<String> = rel
            .iter()
            .map(|s| s.to_string_lossy().into_owned())
            .collect();
        // A private module's are its parent's (`pub use drag::…`).
        if let Some(parent) = texts
            .iter()
            .find(|(p, _)| p.with_extension("") == path.parent().unwrap())
        {
            let m = module.last().unwrap().clone();
            if parent.1.contains(&format!("\nmod {m};")) {
                module.pop();
            }
        }
        let lines: Vec<&str> = t.lines().collect();
        let mut i = 0;
        while i < lines.len() {
            let l = lines[i];
            let Some(at) = l.find("pub type ") else {
                i += 1;
                continue;
            };
            let mut decl = l[at..].to_string();
            let mut j = i;
            while !(decl.trim_end().ends_with(';')
                && decl.matches('(').count() == decl.matches(')').count())
            {
                j += 1;
                decl.push(' ');
                decl.push_str(lines[j].trim());
            }
            i = j + 1;
            let Some(eq) = decl.find("= unsafe extern \"C\" fn") else {
                continue;
            };
            let name = decl[9..eq].trim().to_string();
            let rest = &decl[eq + 22..];
            let open = rest.find('(').unwrap();
            let close = open + {
                let mut d = 0;
                rest[open..]
                    .char_indices()
                    .find(|(_, c)| {
                        match c {
                            '(' => d += 1,
                            ')' => d -= 1,
                            _ => {}
                        }
                        d == 0
                    })
                    .unwrap()
                    .0
            };
            let params: Vec<Decl> = split_top(&rest[open + 1..close], ',')
                .into_iter()
                .map(|p| {
                    let (n, t) = p.split_once(':').unwrap();
                    Decl {
                        name: n.trim().into(),
                        ty: rs_ty(t, &names),
                        fixed: None,
                    }
                })
                .collect();
            let ret = rest[close + 1..].trim().trim_end_matches(';').trim();
            let ret = ret
                .strip_prefix("->")
                .map_or(Ty::Void, |r| rs_ty(r, &names));
            if !params.iter().any(|p| p.name == "data") {
                continue;
            }
            // An alias inside a module of the file (`pub mod extra {`).
            let mut inner = Vec::new();
            let indent = l.len() - l.trim_start().len();
            if indent > 0 {
                for k in (0..i).rev() {
                    let m = lines[k];
                    let mi = m.len() - m.trim_start().len();
                    if mi < indent && m.trim_start().starts_with("pub mod ") {
                        inner.push(
                            m.trim_start()[8..]
                                .trim_end_matches(" {")
                                .trim()
                                .to_string(),
                        );
                        break;
                    }
                }
            }
            let mut segs = vec!["zgx_script".to_string()];
            segs.extend(module.iter().cloned());
            segs.extend(inner);
            let short: Vec<&str> = module
                .iter()
                .map(String::as_str)
                .filter(|m| *m != "native" && *m != "areas")
                .collect();
            let kind = format!(
                "rs_{}_{name}",
                if short.is_empty() {
                    "native".to_string()
                } else {
                    short.join("_")
                }
            );
            let rust = format!("{}::{name}", segs.join("::"));
            api.kinds.insert(kind.clone(), Sig { ret, params });
            api.bridged.push((kind, rust));
        }
    }
    // A field that is a function of one of the kinds.
    let kinds: Vec<String> = api
        .kinds
        .keys()
        .filter(|k| k.starts_with("rs_"))
        .cloned()
        .collect();
    for (name, fields) in api.structs.iter_mut().filter(|(k, _)| k.starts_with("rs_")) {
        for d in fields {
            if let Ty::Opaque(n) = &d.ty {
                let found: Vec<&String> = kinds
                    .iter()
                    .filter(|k| k.ends_with(&format!("_{n}")))
                    .collect();
                match found.as_slice() {
                    [k] => d.ty = Ty::Fn((*k).clone()),
                    [] => {}
                    _ => panic!("{name}.{}: which {n}?", d.name),
                }
            }
        }
    }
    // A zgx-script struct that is one of the headers' (`RawStr`,
    // `RawTree`) is converted as that one.
    let mut same: BTreeMap<String, String> = BTreeMap::new();
    loop {
        let mut changed = false;
        for (r, rf) in api.structs.iter().filter(|(k, _)| k.starts_with("rs_")) {
            if same.contains_key(r) {
                continue;
            }
            let rf: Vec<Decl> = rf
                .iter()
                .map(|d| Decl {
                    ty: renamed(&d.ty, &same),
                    ..d.clone()
                })
                .collect();
            if let Some((c, _)) = api
                .structs
                .iter()
                .find(|(c, cf)| !c.starts_with("rs_") && loosely(cf) == loosely(&rf))
            {
                same.insert(r.clone(), c.clone());
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    for fields in api.structs.values_mut() {
        for d in fields {
            d.ty = renamed(&d.ty, &same);
        }
    }
    for sig in api.kinds.values_mut() {
        sig.ret = renamed(&sig.ret, &same);
        for d in &mut sig.params {
            d.ty = renamed(&d.ty, &same);
        }
    }
    for r in same.keys() {
        api.structs.remove(r);
    }
}

fn renamed(t: &Ty, same: &BTreeMap<String, String>) -> Ty {
    match t {
        Ty::Struct(s) => Ty::Struct(same.get(s).cloned().unwrap_or_else(|| s.clone())),
        Ty::Ptr(k, t) => Ty::Ptr(*k, Box::new(renamed(t, same))),
        Ty::Arr(t, n) => Ty::Arr(Box::new(renamed(t, same)), *n),
        t => t.clone(),
    }
}

/// Fields as their layout and names say, constness aside.
fn loosely(fields: &[Decl]) -> Vec<(String, Ty)> {
    fn bare(t: &Ty) -> Ty {
        match t {
            Ty::Ptr(_, t) => Ty::Ptr(false, Box::new(bare(t))),
            Ty::Arr(t, n) => Ty::Arr(Box::new(bare(t)), *n),
            Ty::Opaque(_) => Ty::Void,
            t => t.clone(),
        }
    }
    fields
        .iter()
        .map(|d| (d.name.clone(), bare(&d.ty)))
        .collect()
}

// ---------------------------------------------------------------- layout

impl Api {
    /// Size and alignment in a plugin's memory (`js_wasm64p32`: pointers
    /// of 32 bits, sizes of 64, as Odin's `int` and `uint` are).
    fn guest(&self, t: &Ty) -> (u32, u32) {
        match t {
            Ty::Prim("u8" | "i8" | "bool") => (1, 1),
            Ty::Prim("u16" | "i16") => (2, 2),
            Ty::Prim("u32" | "i32" | "f32") => (4, 4),
            Ty::Prim(_) | Ty::Size => (8, 8),
            Ty::Ptr(..) | Ty::Fn(_) => (4, 4),
            Ty::Arr(t, n) => {
                let (s, a) = self.guest(t);
                (s * *n as u32, a)
            }
            Ty::Struct(s) => {
                let (mut off, mut align) = (0u32, 1u32);
                for d in &self.structs[s] {
                    let (fs, fa) = self.guest(&d.ty);
                    off = off.next_multiple_of(fa) + fs;
                    align = align.max(fa);
                }
                (off.next_multiple_of(align), align)
            }
            Ty::Void | Ty::Opaque(_) => panic!("no size: {t:?}"),
        }
    }

    fn offsets(&self, s: &str) -> Vec<u32> {
        let mut off = 0u32;
        self.structs[s]
            .iter()
            .map(|d| {
                let (fs, fa) = self.guest(&d.ty);
                off = off.next_multiple_of(fa);
                let at = off;
                off += fs;
                at
            })
            .collect()
    }

    /// Laid out alike in a plugin and here, its words what they say.
    fn flat(&self, t: &Ty) -> bool {
        match t {
            Ty::Prim(_) => true,
            Ty::Arr(t, _) => self.flat(t),
            Ty::Struct(s) => {
                !SPECIAL.contains(&s.as_str()) && self.structs[s].iter().all(|d| self.flat(&d.ty))
            }
            _ => false,
        }
    }
}

fn host(t: &Ty) -> String {
    match t {
        Ty::Prim(p) => p.to_string(),
        Ty::Size => "usize".into(),
        Ty::Void => "()".into(),
        Ty::Ptr(..) | Ty::Fn(_) | Ty::Opaque(_) => "*mut c_void".into(),
        Ty::Arr(t, n) => format!("[{}; {n}]", host(t)),
        Ty::Struct(s) => format!("H_{s}"),
    }
}

fn field_name(n: &str) -> String {
    match n {
        "type" | "ref" | "loop" | "move" | "fn" | "mod" | "use" | "match" | "box" | "self"
        | "where" | "in" | "as" | "impl" | "struct" | "enum" | "const" | "static" | "let"
        | "mut" | "pub" | "crate" | "super" | "true" | "false" | "return" | "dyn" | "trait"
        | "unsafe" | "extern" | "while" | "for" | "if" | "else" | "break" | "continue"
        | "async" | "await" | "yield" | "macro" | "override" | "priv" | "virtual" | "final"
        | "abstract" | "become" | "do" | "typeof" | "unsized" | "try" | "gen" | "e" | "r" | "l"
        | "f" | "inside" | "caller" | "key" | "plugin" | "gd" | "gu" | "args" | "back" | "ret"
        | "sret" | "at" | "v" | "k" | "g" | "h" | "n" | "i" => format!("{n}_"),
        n => n.into(),
    }
}

/// A wasm value type: `i32`, `i64`, `f32`, `f64`.
fn wasm(t: &Ty) -> &'static str {
    match t {
        Ty::Prim("u64" | "i64") | Ty::Size => "i64",
        Ty::Prim("f32") => "f32",
        Ty::Prim("f64") => "f64",
        _ => "i32",
    }
}

fn wasm_rust(w: &str) -> &'static str {
    match w {
        "i32" => "u32",
        "i64" => "u64",
        "f32" => "f32",
        _ => "f64",
    }
}

fn singular(n: &str) -> String {
    n.strip_suffix("ies")
        .map(|s| format!("{s}y"))
        .or_else(|| n.strip_suffix('s').map(str::to_string))
        .unwrap_or_else(|| n.to_string())
}

fn is_count_name(n: &str) -> bool {
    matches!(n, "len" | "count" | "n" | "cap") || n.ends_with("_len") || n.ends_with("_count")
}

// ---------------------------------------------------------------- emit

#[derive(Default)]
struct Out {
    /// Converters wanted: (struct, to host?).
    wanted: BTreeSet<(String, bool)>,
    made: BTreeSet<(String, bool)>,
    converters: String,
    /// Mirrors the plugin side declares (`G_…`), for structs passed by value.
    mirrors: BTreeSet<String>,
    problems: Vec<String>,
}

/// One group of functions given zgx with what they're called with.
struct Group {
    fns: Vec<usize>,
    free: Option<usize>,
    data: usize,
    user: Option<usize>,
}

/// Functions given with their `data` (and `user`): a function belongs to
/// the first `data` after it (`error`'s `error_data`), `user` to the
/// `data` before it, and `free` to the `data` and `user` just before it
/// (`…, void *data, void *user, zgx_free free`), or else to the `data`
/// after it (`paint, retire, free, void *data, void *user`).
fn groups(params: &[Decl], owner: &str, problems: &mut Vec<String>) -> Vec<Group> {
    let mut out: Vec<Group> = Vec::new();
    let mut pending = Vec::new();
    let mut free = None;
    for (i, d) in params.iter().enumerate() {
        match &d.ty {
            Ty::Fn(_) if d.name == "free" => match out.last_mut() {
                Some(g) if g.free.is_none() && g.user.unwrap_or(g.data) + 1 == i => {
                    g.free = Some(i)
                }
                _ => free = Some(i),
            },
            Ty::Fn(_) => pending.push(i),
            Ty::Ptr(false, t)
                if **t == Ty::Void && (d.name == "data" || d.name.ends_with("_data")) =>
            {
                let user = params
                    .get(i + 1)
                    .filter(|u| u.name == "user")
                    .map(|_| i + 1);
                out.push(Group {
                    fns: std::mem::take(&mut pending),
                    free: free.take(),
                    data: i,
                    user,
                });
            }
            _ => {}
        }
    }
    if free.is_some() {
        problems.push(format!("{owner}: `free` with no data"));
    }
    if !pending.is_empty() {
        problems.push(format!(
            "{owner}: functions with no data: {:?}",
            pending.iter().map(|i| &params[*i].name).collect::<Vec<_>>()
        ));
    }
    for g in &out {
        if g.fns.len() > 8 {
            problems.push(format!("{owner}: more than eight functions with one data"));
        }
    }
    out
}

impl Api {
    fn counted(&self, owner: &str, params: &[Decl], i: usize) -> Option<String> {
        let d = &params[i];
        if let Some((_, _, e)) = COUNTS.iter().find(|(o, p, _)| *o == owner && *p == d.name) {
            return Some(e.to_string());
        }
        if let Some(n) = d.fixed {
            return Some(n.to_string());
        }
        let s = singular(&d.name);
        for (j, p) in params.iter().enumerate().skip(i + 1).take(4) {
            if p.ty != Ty::Size {
                continue;
            }
            let named = p.name == format!("{}_len", d.name)
                || p.name == format!("{}_count", d.name)
                || p.name == format!("{s}_count");
            if named || (j == i + 1 && is_count_name(&p.name)) {
                return Some(format!("{} as usize", field_name(&p.name)));
            }
        }
        None
    }

    fn field_count(&self, s: &str, i: usize) -> Option<String> {
        let fields = &self.structs[s];
        let d = &fields[i];
        if let Some((_, _, e)) = COUNTS.iter().find(|(o, p, _)| *o == s && *p == d.name) {
            return Some(e.to_string());
        }
        let sg = singular(&d.name);
        for (j, p) in fields.iter().enumerate() {
            if p.ty != Ty::Size {
                continue;
            }
            let named = p.name == format!("{}_len", d.name)
                || p.name == format!("{}_count", d.name)
                || p.name == format!("{sg}_count");
            if named || (j == i + 1 && matches!(p.name.as_str(), "len" | "count")) {
                return Some(format!("v.{} as usize", field_name(&p.name)));
            }
        }
        None
    }

    /// A host value of `t` from the plugin's pointer `g` (an expression of
    /// a `u32`), `n` (an expression) of them where it counts.
    fn ptr_in(&self, out: &mut Out, owner: &str, t: &Ty, g: &str, n: Option<&str>) -> String {
        match t {
            Ty::Void | Ty::Opaque(_) => format!("e.handle({g})"),
            t if self.flat(t) => format!("e.ptr({g})"),
            Ty::Struct(s) => {
                out.wanted.insert((s.clone(), true));
                let (size, _) = self.guest(t);
                let n = n.unwrap_or("1");
                format!("e.array({g}, {n}, {size}, |e, at| g_{s}(e, at))")
            }
            Ty::Size => {
                let Some(n) = n else {
                    out.problems.push(format!("{owner}: sizes uncounted"));
                    return "ptr::null_mut()".into();
                };
                format!("e.array({g}, {n}, 8, |e, at| e.rd::<u64>(at) as usize)")
            }
            Ty::Ptr(_, inner) => {
                let Some(n) = n else {
                    out.problems.push(format!("{owner}: pointers uncounted"));
                    return "ptr::null_mut()".into();
                };
                let each = self.ptr_in(out, owner, inner, "e.rd::<u32>(at)", None);
                format!("e.array({g}, {n}, 4, |e, at| {each})")
            }
            t => {
                out.problems
                    .push(format!("{owner}: a pointer to {t:?} from a plugin"));
                "ptr::null_mut()".into()
            }
        }
    }

    /// The plugin's pointer (a `u32` expression) to a copy of host `p`'s
    /// `n` of `t`.
    fn ptr_out(&self, out: &mut Out, owner: &str, t: &Ty, p: &str, n: Option<&str>) -> String {
        match t {
            Ty::Void | Ty::Opaque(_) => format!("e.hold({p})"),
            _ => {
                let Some(n) = n else {
                    out.problems.push(format!(
                        "{owner}: a pointer to {t:?} for a plugin, uncounted"
                    ));
                    return "0".into();
                };
                let (size, align) = self.guest(t);
                if self.flat(t) {
                    return format!("e.out({p}, ({n}) * {size}, {align})");
                }
                match t {
                    Ty::Struct(s) => {
                        out.wanted.insert((s.clone(), false));
                        format!(
                            "e.out_with({p}, {n}, {size}, {align}, |e, v: &H_{s}, at| h_{s}(e, v, at))"
                        )
                    }
                    Ty::Size => format!(
                        "e.out_with({p}, {n}, 8, 8, |e, v: &usize, at| e.wr(at, *v as u64))"
                    ),
                    Ty::Ptr(_, inner) if matches!(**inner, Ty::Void | Ty::Opaque(_)) => {
                        format!(
                            "e.out_with({p}, {n}, 4, 4, |e, v: &*mut c_void, at| {{ let h = e.hold(*v); e.wr(at, h) }})"
                        )
                    }
                    t => {
                        out.problems
                            .push(format!("{owner}: a pointer to {t:?} for a plugin"));
                        "0".into()
                    }
                }
            }
        }
    }

    fn converters(&self, out: &mut Out) {
        while let Some(w) = out.wanted.iter().find(|w| !out.made.contains(*w)).cloned() {
            out.made.insert(w.clone());
            let (s, to_host) = w;
            if SPECIAL.contains(&s.as_str()) {
                if !to_host && s == "zgx_message_arg" {
                    out.problems
                        .push(format!("{s} for a plugin: not converted"));
                }
                continue;
            }
            let fields = self.structs[&s].clone();
            let offs = self.offsets(&s);
            let mut code = String::new();
            if to_host {
                let gs = groups(&fields, &s, &mut out.problems);
                writeln!(
                    code,
                    "pub(super) unsafe fn g_{s}(e: &mut Edge, at: u32) -> H_{s} {{"
                )
                .unwrap();
                writeln!(
                    code,
                    "    let mut v: H_{s} = unsafe {{ std::mem::zeroed() }};"
                )
                .unwrap();
                writeln!(code, "    unsafe {{").unwrap();
                let mut later = String::new();
                for (i, d) in fields.iter().enumerate() {
                    let f = field_name(&d.name);
                    let at = format!("at + {}", offs[i]);
                    match &d.ty {
                        t if self.flat(t) => writeln!(code, "        v.{f} = e.rd({at});").unwrap(),
                        Ty::Size => {
                            writeln!(code, "        v.{f} = e.rd::<u64>({at}) as usize;").unwrap()
                        }
                        Ty::Struct(x) => {
                            out.wanted.insert((x.clone(), true));
                            writeln!(code, "        v.{f} = g_{x}(e, {at});").unwrap()
                        }
                        Ty::Arr(t, n) => {
                            let each = self.ptr_in(
                                out,
                                &format!("{s}.{}", d.name),
                                match &**t {
                                    Ty::Ptr(_, p) => p,
                                    t => t,
                                },
                                "e.rd::<u32>(at)",
                                None,
                            );
                            let (size, _) = self.guest(t);
                            writeln!(code, "        for i in 0..{n} {{ let at = {at} + i * {size}; v.{f}[i as usize] = {each}; }}").unwrap()
                        }
                        Ty::Fn(_) => {}
                        Ty::Ptr(false, t)
                            if **t == Ty::Void
                                && gs.iter().any(|g| g.data == i || g.user == Some(i)) => {}
                        Ty::Ptr(_, t) => {
                            let n = self.field_count(&s, i);
                            let conv = self.ptr_in(
                                out,
                                &format!("{s}.{}", d.name),
                                t,
                                &format!("e.rd::<u32>({at})"),
                                n.as_deref(),
                            );
                            writeln!(later, "        v.{f} = {conv};").unwrap()
                        }
                        t => out
                            .problems
                            .push(format!("{s}.{}: {t:?} from a plugin", d.name)),
                    }
                }
                code.push_str(&later);
                for g in &gs {
                    let fns: Vec<String> = g
                        .fns
                        .iter()
                        .map(|&i| format!("e.rd::<u32>(at + {})", offs[i]))
                        .collect();
                    let user = g
                        .user
                        .map_or("0".into(), |u| format!("e.rd::<u32>(at + {})", offs[u]));
                    let data = format!("e.rd::<u32>(at + {})", offs[g.data]);
                    let make = match g.free {
                        Some(fi) => format!(
                            "Calls::make(e.plugin(), [{}], {data}, {user}, e.rd::<u32>(at + {}))",
                            pad8(&fns),
                            offs[fi]
                        ),
                        None => format!(
                            "Calls::shared(e.plugin(), [{}], {data}, {user})",
                            pad8(&fns)
                        ),
                    };
                    writeln!(code, "        let calls = {make};").unwrap();
                    for (k, &i) in g.fns.iter().enumerate() {
                        let Ty::Fn(kind) = &fields[i].ty else {
                            unreachable!()
                        };
                        writeln!(code, "        v.{} = if e.rd::<u32>(at + {}) == 0 {{ ptr::null_mut() }} else {{ t_{kind}::<{k}> as *mut c_void }};", field_name(&fields[i].name), offs[i]).unwrap();
                    }
                    if let Some(fi) = g.free {
                        writeln!(
                            code,
                            "        v.{} = free_calls as *mut c_void;",
                            field_name(&fields[fi].name)
                        )
                        .unwrap();
                    }
                    writeln!(
                        code,
                        "        v.{} = calls;",
                        field_name(&fields[g.data].name)
                    )
                    .unwrap();
                }
                writeln!(code, "    }}\n    v\n}}\n").unwrap();
            } else {
                writeln!(
                    code,
                    "pub(super) unsafe fn h_{s}(e: &mut Edge, v: &H_{s}, at: u32) {{"
                )
                .unwrap();
                writeln!(code, "    unsafe {{").unwrap();
                for (i, d) in fields.iter().enumerate() {
                    let f = field_name(&d.name);
                    let at = format!("at + {}", offs[i]);
                    match &d.ty {
                        t if self.flat(t) => writeln!(code, "        e.wr({at}, v.{f});").unwrap(),
                        Ty::Size => writeln!(code, "        e.wr({at}, v.{f} as u64);").unwrap(),
                        Ty::Struct(x) => {
                            out.wanted.insert((x.clone(), false));
                            writeln!(code, "        h_{x}(e, &v.{f}, {at});").unwrap()
                        }
                        Ty::Arr(t, n) if matches!(&**t, Ty::Ptr(_, p) if matches!(**p, Ty::Void | Ty::Opaque(_))) => {
                            writeln!(code, "        for i in 0..{n} {{ let h = e.hold(v.{f}[i]); e.wr({at} + i as u32 * 4, h); }}").unwrap()
                        }
                        Ty::Ptr(_, t) => {
                            let n = self.field_count(&s, i);
                            let conv = self.ptr_out(out, &format!("{s}.{}", d.name), t, &format!("v.{f}"), n.as_deref());
                            writeln!(code, "        {{ let g = {conv}; e.wr({at}, g); }}").unwrap()
                        }
                        Ty::Fn(_) => writeln!(code, "        e.wr::<u32>({at}, 0);").unwrap(),
                        t => out.problems.push(format!("{s}.{}: {t:?} for a plugin", d.name)),
                    }
                }
                writeln!(code, "    }}\n}}\n").unwrap();
            }
            out.converters.push_str(&code);
        }
    }

    fn mirror(&self, out: &mut Out, s: &str) {
        if out.mirrors.insert(s.to_string()) {
            for d in &self.structs[s].clone() {
                let mut t = &d.ty;
                while let Ty::Arr(inner, _) = t {
                    t = inner;
                }
                if let Ty::Struct(x) = t {
                    self.mirror(out, x);
                }
            }
        }
    }
}

fn pad8(fns: &[String]) -> String {
    let mut v = fns.to_vec();
    v.resize(8, "0".into());
    v.join(", ")
}

/// A host value as a wasm `Val`.
fn val(t: &Ty, x: &str) -> String {
    match t {
        Ty::Prim("u64" | "i64") => format!("Val::I64({x} as i64)"),
        Ty::Prim("f32") => format!("Val::F32({x}.to_bits())"),
        Ty::Prim("f64") => format!("Val::F64({x}.to_bits())"),
        Ty::Prim("bool") => format!("Val::I32({x} as i32)"),
        Ty::Prim(_) => format!("Val::I32({x} as i32)"),
        _ => format!("Val::I32({x} as i32)"),
    }
}

fn odin(t: &Ty) -> String {
    match t {
        Ty::Prim(p) => p.to_string(),
        Ty::Size => "uint".into(),
        Ty::Ptr(..) | Ty::Fn(_) | Ty::Opaque(_) => "rawptr".into(),
        Ty::Arr(t, n) => format!("[{n}]{}", odin(t)),
        Ty::Struct(s) => format!("G_{s}"),
        Ty::Void => unreachable!(),
    }
}

struct Made {
    rust: String,
    odin: String,
}

fn generate() -> Made {
    let mut api = Api::default();
    c_api(&mut api);
    rust_api(&mut api);
    features(&mut api);
    let mut out = Out::default();

    // Imports.
    let mut ffi = String::new();
    let mut link = String::new();
    for f in &api.funcs {
        let cfg = f.feature.as_ref().map_or(String::new(), |x| {
            format!("    #[cfg(feature = \"{x}\")]\n")
        });
        let params: Vec<String> = f
            .sig
            .params
            .iter()
            .map(|d| format!("{}: {}", field_name(&d.name), host(&d.ty)))
            .collect();
        let ret = if f.sig.ret == Ty::Void {
            String::new()
        } else {
            format!(" -> {}", host(&f.sig.ret))
        };
        writeln!(
            ffi,
            "{cfg}        pub fn {}({}){ret};",
            f.name,
            params.join(", ")
        )
        .unwrap();
        link.push_str(&import(&api, &mut out, f));
    }

    for w in SPECIAL_WANTS {
        out.wanted.insert((w.to_string(), true));
    }

    // Trampolines and dispatchers.
    let mut tramps = String::new();
    let mut disp = String::new();
    let kinds: Vec<(String, Sig)> = api
        .kinds
        .iter()
        .map(|(k, s)| (k.clone(), s.clone()))
        .collect();
    for (kind, sig) in &kinds {
        let (t, d) = trampoline(&api, &mut out, kind, sig);
        tramps.push_str(&t);
        disp.push_str(&d);
    }
    api.converters(&mut out);
    assert!(
        out.problems.is_empty(),
        "the plugin edge can't be written:\n  {}",
        out.problems.join("\n  ")
    );

    let mut hs = String::new();
    for (s, fields) in &api.structs {
        writeln!(
            hs,
            "#[repr(C)]\n#[derive(Clone, Copy)]\npub(super) struct H_{s} {{"
        )
        .unwrap();
        for d in fields {
            writeln!(hs, "    pub {}: {},", field_name(&d.name), host(&d.ty)).unwrap();
        }
        writeln!(hs, "}}\n").unwrap();
        let (size, _) = api.guest(&Ty::Struct(s.clone()));
        writeln!(hs, "pub(super) const S_{s}: u32 = {size};\n").unwrap();
    }

    for s in SPECIAL {
        let offs: Vec<String> = api.offsets(s).iter().map(u32::to_string).collect();
        writeln!(hs, "/// Where `{s}`'s fields are in a plugin's memory.\npub(super) const O_{s}: [u32; {}] = [{}];\n", offs.len(), offs.join(", ")).unwrap();
    }

    let mut bridged = String::new();
    for (kind, path) in &api.bridged {
        writeln!(bridged, "    if id == TypeId::of::<{path}>() {{\n        return t_{kind}::<PACKED> as *const () as usize;\n    }}").unwrap();
    }

    let rust = format!(
        "// Written by `crates/zgx-c/tests/plugin_generated.rs` from zgx's headers\n\
         // and zgx-script's function kinds (`ZGX_BLESS=1`); not by hand.\n\
         #![allow(non_camel_case_types, non_snake_case, non_upper_case_globals, unused_mut, unused_variables, unused_unsafe, dead_code)]\n\
         #![allow(clippy::all)]\n\n\
         use std::{{any::TypeId, ffi::c_void, ptr}};\n\n\
         use wasmtime::{{AsContextMut, Caller, Linker, Val}};\n\n\
         use super::special::*;\n\
         use super::{{Calls, Edge, Guest, Inside, PACKED, enter, free_calls, store, target}};\n\n\
         {hs}\
         mod ffi {{\n    use super::*;\n    unsafe extern \"C\" {{\n{ffi}    }}\n}}\n\n\
         {conv}\
         {tramps}\
         /// Every function of zgx's C interface, as a plugin's import.\n\
         pub(super) fn link(l: &mut Linker<Guest>) -> wasmtime::Result<()> {{\n{link}    Ok(())\n}}\n\n\
         /// The function of `id`'s kind that calls a plugin's (`tag::FN`'s).\n\
         pub(super) fn bridged(id: TypeId) -> usize {{\n{bridged}    0\n}}\n",
        conv = out.converters,
    );

    let mut mirrors = String::new();
    for s in out.mirrors.clone() {
        let (size, _) = api.guest(&Ty::Struct(s.clone()));
        writeln!(mirrors, "@(private)\nG_{s} :: struct {{").unwrap();
        for (i, d) in api.structs[&s].iter().enumerate() {
            writeln!(mirrors, "\tf{i}: {},", odin(&d.ty)).unwrap();
        }
        writeln!(mirrors, "}}\n#assert(size_of(G_{s}) == {size})\n").unwrap();
    }
    let odin = format!(
        "#+build freestanding, js, wasi\n\
         // Written by `crates/zgx-c/tests/plugin_generated.rs` (`ZGX_BLESS=1`);\n\
         // not by hand. What zgx calls back in a plugin: each kind of function\n\
         // called through an export of its own, `f` the plugin's function.\n\
         package zgx\n\n\
         {mirrors}{disp}"
    );
    Made { rust, odin }
}

/// One import: the plugin's words to zgx's values, the call, and what it
/// gave back to the plugin.
fn import(api: &Api, out: &mut Out, f: &Func) -> String {
    let ps = &f.sig.params;
    let sret = matches!(f.sig.ret, Ty::Struct(_));
    let mut args: Vec<String> = Vec::new();
    if sret {
        args.push("sret: u32".into());
    }
    for (i, d) in ps.iter().enumerate() {
        args.push(format!("p{i}: {}", wasm_rust(wasm(&d.ty))));
    }
    let ret = match &f.sig.ret {
        Ty::Void | Ty::Struct(_) => String::new(),
        t => format!(" -> {}", wasm_rust(wasm(t))),
    };
    let gs = groups(ps, &f.name, &mut out.problems);
    let mut scalars = String::new();
    let mut pre = String::new();
    let mut post = String::new();
    let mut call = Vec::new();
    for (i, d) in ps.iter().enumerate() {
        let a = field_name(&d.name);
        let g = format!("p{i}");
        let owner = format!("{}.{}", f.name, d.name);
        let conv = match &d.ty {
            Ty::Prim("bool") => format!("{g} != 0"),
            Ty::Prim(p) => format!("{g} as {p}"),
            Ty::Size => format!("{g} as usize"),
            Ty::Fn(_) => String::new(),
            Ty::Ptr(false, t)
                if **t == Ty::Void && gs.iter().any(|x| x.data == i || x.user == Some(i)) =>
            {
                String::new()
            }
            Ty::Struct(s) if api.flat(&d.ty) => format!("e.rd::<H_{s}>({g})"),
            Ty::Struct(s) => {
                out.wanted.insert((s.clone(), true));
                format!("g_{s}(&mut e, {g})")
            }
            Ty::Ptr(false, t) if **t == Ty::Size => {
                writeln!(pre, "        let mut w{i}: usize = 0;").unwrap();
                writeln!(post, "        if {g} != 0 {{ e.wr({g}, w{i} as u64); }}").unwrap();
                format!(
                    "if {g} == 0 {{ ptr::null_mut() }} else {{ &mut w{i} as *mut usize as *mut c_void }}"
                )
            }
            Ty::Ptr(false, t)
                if !api.flat(t) && !matches!(**t, Ty::Void | Ty::Opaque(_) | Ty::Ptr(..)) =>
            {
                // What zgx writes for the plugin: here first, then converted
                // into the plugin's.
                let Ty::Struct(s) = &**t else {
                    out.problems
                        .push(format!("{owner}: {t:?} written for a plugin"));
                    continue;
                };
                let n = api.counted(&f.name, ps, i);
                let n = n.as_deref().unwrap_or("1");
                let (size, _) = api.guest(t);
                out.wanted.insert((s.clone(), false));
                writeln!(pre, "        let mut o{i}: Vec<H_{s}> = vec![std::mem::zeroed(); if {g} == 0 {{ 0 }} else {{ {n} }}];").unwrap();
                writeln!(post, "        for (k, v) in o{i}.iter().enumerate() {{ h_{s}(&mut e, v, {g} + k as u32 * {size}); }}").unwrap();
                format!(
                    "if {g} == 0 {{ ptr::null_mut() }} else {{ o{i}.as_mut_ptr() as *mut c_void }}"
                )
            }
            Ty::Ptr(_, t) => {
                let n = api.counted(&f.name, ps, i);
                let n = if matches!(**t, Ty::Struct(_)) && n.is_none() {
                    Some("1".to_string())
                } else {
                    n
                };
                api.ptr_in(out, &owner, t, &g, n.as_deref())
            }
            Ty::Opaque(_) | Ty::Void | Ty::Arr(..) => {
                out.problems.push(format!("{owner}: {:?}", d.ty));
                String::new()
            }
        };
        if !conv.is_empty() {
            let scalar = matches!(d.ty, Ty::Prim(_) | Ty::Size);
            writeln!(
                if scalar { &mut scalars } else { &mut pre },
                "        let {a} = {conv};"
            )
            .unwrap();
        }
        call.push(a);
    }
    for (gi, g) in gs.iter().enumerate() {
        let fns: Vec<String> = g.fns.iter().map(|&i| format!("p{i}")).collect();
        let user = g.user.map_or("0".into(), |u| format!("p{u}"));
        let make = match g.free {
            Some(fi) => format!(
                "Calls::make(e.plugin(), [{}], p{}, {user}, p{fi})",
                pad8(&fns),
                g.data
            ),
            None => format!(
                "Calls::shared(e.plugin(), [{}], p{}, {user})",
                pad8(&fns),
                g.data
            ),
        };
        writeln!(pre, "        let calls{gi} = {make};").unwrap();
        for (k, &i) in g.fns.iter().enumerate() {
            let Ty::Fn(kind) = &ps[i].ty else {
                unreachable!()
            };
            writeln!(pre, "        let {} = if p{i} == 0 {{ ptr::null_mut() }} else {{ t_{kind}::<{k}> as *mut c_void }};", field_name(&ps[i].name)).unwrap();
        }
        if let Some(fi) = g.free {
            writeln!(
                pre,
                "        let {} = free_calls as *mut c_void;",
                field_name(&ps[fi].name)
            )
            .unwrap();
        }
        writeln!(
            pre,
            "        let {} = calls{gi};",
            field_name(&ps[g.data].name)
        )
        .unwrap();
        if let Some(u) = g.user {
            writeln!(
                pre,
                "        let {}: *mut c_void = ptr::null_mut();",
                field_name(&ps[u].name)
            )
            .unwrap();
        }
    }
    let back = match &f.sig.ret {
        Ty::Void => String::new(),
        Ty::Prim("bool") => "r as u32".into(),
        Ty::Prim("u64" | "i64") => "r as u64".into(),
        Ty::Prim("f32" | "f64") => "r".into(),
        Ty::Prim(_) => "r as u32".into(),
        Ty::Size => "r as u64".into(),
        Ty::Opaque(_) => "e.hold(r as *const c_void)".into(),
        Ty::Ptr(_, t) if matches!(**t, Ty::Void | Ty::Opaque(_)) => {
            "e.hold(r as *const c_void)".into()
        }
        Ty::Ptr(_, t) => {
            // Bytes zgx lends, as long as its `len` says.
            let n = ps
                .iter()
                .position(|d| d.name == "len" && d.ty == Ty::Ptr(false, Box::new(Ty::Size)));
            match n {
                Some(i) => {
                    let len = format!("w{i}");
                    api.ptr_out(out, &f.name, t, "r as *const c_void", Some(&len))
                }
                None => {
                    out.problems
                        .push(format!("{}: returns {t:?} uncounted", f.name));
                    "0".into()
                }
            }
        }
        Ty::Struct(s) if api.flat(&f.sig.ret) => "e.wr(sret, r)".to_string(),
        Ty::Struct(s) => {
            out.wanted.insert((s.clone(), false));
            format!("h_{s}(&mut e, &r, sret)")
        }
        t => {
            out.problems.push(format!("{}: returns {t:?}", f.name));
            String::new()
        }
    };
    let lens = "";
    let cfg = f.feature.as_ref().map_or(String::new(), |x| {
        format!("    #[cfg(feature = \"{x}\")]\n")
    });
    let tail = if sret || f.sig.ret == Ty::Void {
        format!("        {back};\n")
    } else {
        format!("        {back}\n")
    };
    let tail = if back.is_empty() { String::new() } else { tail };
    format!(
        "{cfg}    l.func_wrap(\"zgx\", \"{name}\", |mut caller: Caller<'_, Guest>, {args}|{ret} {{\n\
         \x20       let inside = Inside::of(&mut caller);\n\
         \x20       let mut e = Edge::new(caller.as_context_mut());\n\
         \x20       unsafe {{\n{scalars}{pre}\
         \x20       let r = inside.run(|| ffi::{name}({call}));\n\
         \x20       e.kept = true;\n{lens}{post}{tail}\
         \x20       }}\n    }})?;\n",
        name = f.name,
        args = args.join(", "),
        call = call.join(", "),
    )
    .replace("        let r = inside.run", "        #[allow(clippy::let_unit_value)]\n        let r = inside.run")
}

/// A kind's trampoline: zgx's call of a plugin's function, its arguments
/// copied over, through the plugin's `zgx_guest_<kind>`; and that export.
fn trampoline(api: &Api, out: &mut Out, kind: &str, sig: &Sig) -> (String, String) {
    let ps = &sig.params;
    let Some(data) = ps.iter().position(|d| d.name == "data") else {
        out.problems.push(format!("{kind}: no data"));
        return (String::new(), String::new());
    };
    let user = ps.iter().position(|d| d.name == "user");
    let params: Vec<String> = ps
        .iter()
        .map(|d| format!("{}: {}", field_name(&d.name), host(&d.ty)))
        .collect();
    let ret_host = if sig.ret == Ty::Void {
        String::new()
    } else {
        format!(" -> {}", host(&sig.ret))
    };
    let mut pre = String::new();
    let mut post = String::new();
    let mut vals = vec!["Val::I32(f as i32)".to_string()];
    // The plugin side's parameters.
    let mut gparams = vec!["f: rawptr".to_string()];
    let mut gtypes = Vec::new();
    let mut gargs = Vec::new();
    let sret = matches!(sig.ret, Ty::Struct(_));
    if let Ty::Struct(s) = &sig.ret {
        let (size, align) = api.guest(&sig.ret);
        writeln!(
            pre,
            "        let ret = e.room(ptr::null(), {size}, {align});"
        )
        .unwrap();
        vals.push("Val::I32(ret as i32)".into());
        gparams.push(format!("out: ^G_{s}"));
        api.mirror(out, s);
    }
    for (i, d) in ps.iter().enumerate() {
        let a = field_name(&d.name);
        let owner = format!("{kind}.{}", d.name);
        let gp = format!("p{i}");
        let v = if i == data {
            "Val::I32(gd as i32)".to_string()
        } else if Some(i) == user {
            "Val::I32(gu as i32)".to_string()
        } else {
            match &d.ty {
                Ty::Prim(_) => val(&d.ty, &a),
                Ty::Size => format!("Val::I64({a} as i64)"),
                Ty::Struct(s) => {
                    let (size, align) = api.guest(&d.ty);
                    if api.flat(&d.ty) {
                        writeln!(pre, "        let g{i} = e.room(ptr::null(), {size}, {align});\n        e.wr(g{i}, {a});").unwrap();
                    } else {
                        out.wanted.insert((s.clone(), false));
                        writeln!(pre, "        let g{i} = e.room(ptr::null(), {size}, {align});\n        h_{s}(&mut e, &{a}, g{i});").unwrap();
                    }
                    api.mirror(out, s);
                    format!("Val::I32(g{i} as i32)")
                }
                Ty::Ptr(_, t) if matches!(**t, Ty::Void | Ty::Opaque(_)) => {
                    format!("Val::I32(e.hold({a}) as i32)")
                }
                Ty::Opaque(_) => format!("Val::I32(e.hold({a}) as i32)"),
                Ty::Ptr(true, t) => {
                    let n = api.counted(kind, ps, i);
                    let n = match (&**t, n) {
                        (_, Some(n)) => Some(n),
                        (Ty::Struct(_) | Ty::Arr(..), None) => Some("1".to_string()),
                        (_, None) => None,
                    };
                    let g = api.ptr_out(
                        out,
                        &owner,
                        t,
                        &format!("{a} as *const c_void"),
                        n.as_deref(),
                    );
                    format!("Val::I32({g} as i32)")
                }
                Ty::Ptr(false, t) => {
                    // What the plugin writes for zgx.
                    match &**t {
                        Ty::Ptr(_, inner) => {
                            // A pointer to its array, as long as `len` says.
                            let len = ps
                                .iter()
                                .position(|p| p.ty == Ty::Ptr(false, Box::new(Ty::Size)));
                            let Some(li) = len else {
                                out.problems
                                    .push(format!("{owner}: an array with no length"));
                                continue;
                            };
                            writeln!(pre, "        let g{i} = e.room(ptr::null(), 4, 4);").unwrap();
                            let conv = api.ptr_in(
                                out,
                                &owner,
                                inner,
                                &format!("e.rd::<u32>(g{i})"),
                                Some(&format!("e.rd::<u64>(g{li}) as usize")),
                            );
                            writeln!(post, "        if !{a}.is_null() {{ *({a} as *mut *mut c_void) = {conv}; }}").unwrap();
                            format!("Val::I32(g{i} as i32)")
                        }
                        Ty::Size => {
                            writeln!(pre, "        let g{i} = e.room(ptr::null(), 8, 8);").unwrap();
                            writeln!(post, "        if !{a}.is_null() {{ *({a} as *mut usize) = e.rd::<u64>(g{i}) as usize; }}").unwrap();
                            format!("Val::I32(g{i} as i32)")
                        }
                        t if api.flat(t) => {
                            let n = api.counted(kind, ps, i).or_else(|| {
                                matches!(t, Ty::Struct(_) | Ty::Arr(..)).then(|| "1".to_string())
                            });
                            let Some(n) = n else {
                                out.problems
                                    .push(format!("{owner}: {t:?} written uncounted"));
                                continue;
                            };
                            let (size, align) = api.guest(t);
                            writeln!(pre, "        let n{i} = if {a}.is_null() {{ 0 }} else {{ {n} }};\n        let g{i} = e.out({a}, n{i} * {size}, {align});").unwrap();
                            writeln!(post, "        e.copy_out(g{i}, {a}, n{i} * {size});")
                                .unwrap();
                            format!("Val::I32(g{i} as i32)")
                        }
                        Ty::Struct(s) => {
                            let n = api.counted(kind, ps, i).unwrap_or_else(|| "1".into());
                            let (size, align) = api.guest(t);
                            out.wanted.insert((s.clone(), true));
                            writeln!(pre, "        let n{i} = if {a}.is_null() {{ 0 }} else {{ {n} }};\n        let g{i} = e.room(ptr::null(), n{i} * {size}, {align});").unwrap();
                            writeln!(post, "        for k in 0..n{i} {{ *({a} as *mut H_{s}).add(k) = g_{s}(&mut e, g{i} + k as u32 * {size}); }}").unwrap();
                            format!("Val::I32(g{i} as i32)")
                        }
                        t => {
                            out.problems.push(format!("{owner}: {t:?} written"));
                            continue;
                        }
                    }
                }
                Ty::Fn(_) => {
                    out.problems
                        .push(format!("{owner}: a function for a plugin"));
                    continue;
                }
                t => {
                    out.problems.push(format!("{owner}: {t:?}"));
                    continue;
                }
            }
        };
        vals.push(v);
        match &d.ty {
            Ty::Struct(s) => {
                gparams.push(format!("{gp}: ^G_{s}"));
                gtypes.push(format!("G_{s}"));
                gargs.push(format!("{gp}^"));
            }
            t => {
                gparams.push(format!("{gp}: {}", odin(t)));
                gtypes.push(odin(t));
                gargs.push(gp);
            }
        }
    }
    let results = if sig.ret == Ty::Void || sret { 0 } else { 1 };
    let back = match &sig.ret {
        Ty::Void => String::new(),
        Ty::Prim("bool") => "r.map_or(false, |v| v.unwrap_i32() != 0)".into(),
        Ty::Prim("u64" | "i64") => format!("r.map_or(0, |v| v.unwrap_i64() as {})", host(&sig.ret)),
        Ty::Prim("f32") => "r.map_or(0., |v| v.unwrap_f32())".into(),
        Ty::Prim("f64") => "r.map_or(0., |v| v.unwrap_f64())".into(),
        Ty::Prim(_) => format!("r.map_or(0, |v| v.unwrap_i32() as {})", host(&sig.ret)),
        Ty::Size => "r.map_or(0, |v| v.unwrap_i64() as usize)".into(),
        Ty::Opaque(_) => "e.handle(r.map_or(0, |v| v.unwrap_i32() as u32))".into(),
        Ty::Ptr(_, t) if matches!(**t, Ty::Void | Ty::Opaque(_)) => {
            "e.handle(r.map_or(0, |v| v.unwrap_i32() as u32))".into()
        }
        Ty::Ptr(_, t) if api.flat(t) => "e.ptr(r.map_or(0, |v| v.unwrap_i32() as u32))".into(),
        Ty::Struct(s) => {
            if api.flat(&sig.ret) {
                "e.rd(ret)".into()
            } else {
                out.wanted.insert((s.clone(), true));
                format!("g_{s}(&mut e, ret)")
            }
        }
        t => {
            out.problems.push(format!("{kind}: returns {t:?}"));
            String::new()
        }
    };
    // What zgx was handed is the plugin's until the function is called
    // again, as zgx lends what it hands.
    let lend = "        e.lend(key);\n";
    let tail = if back.is_empty() {
        lend.to_string()
    } else {
        format!("        let back = {back};\n{lend}        back\n")
    };
    let user_arg = if user.is_some() {
        field_name("user")
    } else {
        "ptr::null_mut()".into()
    };
    // Called from another thread while the plugin runs on its own, a
    // function told only its words waits to be called there; any other
    // waits for the plugin to be free.
    let told = sig.ret == Ty::Void
        && ps
            .iter()
            .enumerate()
            .all(|(i, d)| i == data || Some(i) == user || matches!(d.ty, Ty::Prim(_) | Ty::Size));
    let gone = if sig.ret == Ty::Void {
        "return"
    } else {
        "return std::mem::zeroed()"
    };
    let (args, enter) = if told {
        (
            format!("        let args = [{}];\n", vals.join(", ")),
            format!(
                "        let Some(_entered) = enter(plugin, Some((\"zgx_guest_{kind}\", &args))) else {{ {gone} }};\n"
            ),
        )
    } else {
        (
            String::new(),
            format!("        let Some(_entered) = enter(plugin, None) else {{ {gone} }};\n"),
        )
    };
    let (args_before, args_after) = if told {
        (args, String::new())
    } else {
        (
            String::new(),
            format!("        let args = [{}];\n", vals.join(", ")),
        )
    };
    let rust = format!(
        "pub(super) unsafe extern \"C\" fn t_{kind}<const K: usize>({params}){ret_host} {{\n\
         \x20   unsafe {{\n\
         \x20       let (plugin, f, gd, gu, key) = target::<K>(data, {user_arg});\n{args_before}{enter}\
         \x20       let mut e = Edge::new(store(plugin));\n{pre}{args_after}\
         \x20       let r = e.call(\"zgx_guest_{kind}\", &args, {results});\n{post}{tail}\
         \x20   }}\n}}\n\n",
        params = params.join(", "),
    );
    let gret = match &sig.ret {
        Ty::Void => String::new(),
        Ty::Struct(s) => format!(" -> G_{s}"),
        t => format!(" -> {}", odin(t)),
    };
    let call = format!(
        "(cast(proc \"c\" ({}){gret})f)({})",
        gtypes.join(", "),
        gargs.join(", ")
    );
    let body = if sret {
        format!("out^ = {call}")
    } else if sig.ret == Ty::Void {
        call
    } else {
        format!("return {call}")
    };
    let dret = if sret || sig.ret == Ty::Void {
        String::new()
    } else {
        gret
    };
    let odin = format!(
        "@(export, link_name = \"zgx_guest_{kind}\")\nguest_{kind} :: proc \"c\" ({}){dret} {{\n\t{body}\n}}\n\n",
        gparams.join(", "),
    );
    (rust, odin)
}

#[test]
fn the_plugin_edge_is_zgxs_whole_interface() {
    let made = generate();
    let files = [
        (
            root().join("crates/zgx-c/src/plugins/imports.rs"),
            made.rust,
        ),
        (
            root().join("bindings/odin/zgx/guest_generated.odin"),
            made.odin,
        ),
    ];
    for (path, text) in files {
        if std::env::var_os("ZGX_BLESS").is_some() {
            std::fs::write(&path, &text).expect("write the plugin edge");
            continue;
        }
        let committed = std::fs::read_to_string(&path).unwrap_or_default();
        assert!(
            committed == text,
            "{} is stale: run `ZGX_BLESS=1 cargo test -p zgx-c --test plugin_generated`",
            path.display()
        );
    }
}

/// An array zgx reads as more than its count says (`env_len` name and value
/// pairs) crosses the edge as long, as `COUNTS` says.
#[test]
fn arrays_read_in_pairs_cross_whole() {
    let mut missing = Vec::new();
    for dir in [
        "crates/zgx-c/src",
        "crates/zgx-c/src/platform",
        "crates/zgx-c/src/embed",
    ] {
        for entry in std::fs::read_dir(root().join(dir)).expect("zgx-c's sources") {
            let path = entry.expect("a source").path();
            if path.extension().is_none_or(|x| x != "rs") {
                continue;
            }
            let text = read(&path);
            let mut rest = text.as_str();
            while let Some(at) = rest.find("from_raw_parts(") {
                rest = &rest[at + "from_raw_parts(".len()..];
                let Some(end) = rest.find(')') else { break };
                let args = &rest[..end];
                let Some((array, len)) = args.split_once(", ") else {
                    continue;
                };
                let Some(times) = len.rsplit_once(" * ").map(|(_, n)| n.trim()) else {
                    continue;
                };
                let Some((_, field)) = array.rsplit_once('.') else {
                    continue;
                };
                if times.parse::<usize>().is_err()
                    || !field.chars().all(|c| c.is_ascii_lowercase() || c == '_')
                {
                    continue;
                }
                let counted = COUNTS
                    .iter()
                    .any(|(_, p, e)| *p == field && e.starts_with(&format!("{times} * ")));
                if !counted {
                    missing.push(format!(
                        "{}: `{field}` read {times} to a count",
                        path.display()
                    ));
                }
            }
        }
    }
    assert!(
        missing.is_empty(),
        "say how many cross in `COUNTS`:\n  {}",
        missing.join("\n  ")
    );
}
