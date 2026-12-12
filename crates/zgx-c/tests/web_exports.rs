//! A browser build (wasm32) defines some C functions again, for the page:
//! each one's parameters and answer are its desktop definition's, so an
//! app (Odin links them by name, unchecked) calls the same function on
//! both. A source scan, as the definitions are on different targets.
use std::collections::BTreeMap;
use std::path::Path;

/// Every `extern "C" fn zgx_*` under `dir`: its name, and its signature
/// with parameter names and spaces taken out and types unqualified.
fn definitions(dir: &Path, into: &mut BTreeMap<String, Vec<(String, String)>>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            definitions(&path, into);
            continue;
        }
        let src = std::fs::read_to_string(&path).unwrap();
        let mut rest = src.as_str();
        while let Some(at) = rest.find("extern \"C\" fn zgx_") {
            rest = &rest[at + "extern \"C\" fn ".len()..];
            let name = &rest[..rest.find('(').unwrap()];
            let body = rest.find('{').unwrap();
            let signature = signature(&rest[name.len()..body]);
            let file = path.strip_prefix(dir.parent().unwrap()).unwrap();
            into.entry(name.to_owned())
                .or_default()
                .push((file.display().to_string(), signature));
        }
    }
}

fn signature(raw: &str) -> String {
    let flat: String = raw.split_whitespace().collect();
    let (params, answer) = flat.rsplit_once(')').unwrap();
    let params = params.strip_prefix('(').unwrap();
    // Parameters split at top-level commas: `name: Type`, its name dropped.
    let mut depth = 0;
    let mut types = Vec::new();
    let mut start = 0;
    for (i, c) in params.char_indices() {
        match c {
            '(' | '<' | '[' => depth += 1,
            ')' | '>' | ']' if !params[..i].ends_with('-') => depth -= 1,
            ',' if depth == 0 => {
                types.push(&params[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    types.push(&params[start..]);
    let unqualified = |t: &str| {
        let mut t = t.to_owned();
        for path in ["crate::", "super::", "windows::", "std::ffi::"] {
            t = t.replace(path, "");
        }
        t
    };
    let types: Vec<String> = types
        .iter()
        .filter(|p| !p.is_empty())
        .map(|p| unqualified(p.split_once(':').map_or(p, |(_, t)| t)))
        .collect();
    format!("({}){}", types.join(","), unqualified(answer))
}

#[test]
fn a_function_defined_again_for_the_page_has_its_desktop_signature() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut all = BTreeMap::new();
    definitions(&src, &mut all);
    let again: Vec<_> = all.iter().filter(|(_, d)| d.len() > 1).collect();
    // The page's window, app, sessions, fonts, terminals and GPU views:
    // the scan finds them.
    assert!(again.len() >= 30, "only {} defined twice", again.len());
    let mut differ = Vec::new();
    for (name, defs) in &again {
        if defs.iter().any(|(_, s)| *s != defs[0].1) {
            differ.push(format!("{name}: {defs:?}"));
        }
    }
    assert!(
        differ.is_empty(),
        "signatures differ:\n{}",
        differ.join("\n")
    );
}
