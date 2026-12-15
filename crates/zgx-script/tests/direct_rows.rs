//! A list's rows built through an arena (`direct`) make what their nodes
//! lowered made: every example app, and rows of each feature an arena
//! element holds or hands back to a node, built both ways and compared by
//! what they paint (boxes, kinds, text styles, effects, clips) and by the
//! inspector's tree, then again after a hover and a click.
mod common;

use common::Harness;
use zgx_script::ScriptHost;

/// What the scene paints, an item a line (node ids left out: what
/// compares is what shows).
fn painted(h: &mut Harness) -> String {
    h.frame();
    let scene = h.ui.scene.borrow();
    scene
        .layer_items(None)
        .iter()
        .map(|item| {
            format!(
                "{:?} {} {:?} {:?} {:?} {:?} {}\n",
                item.bounds,
                unnumbered(&format!("{:?}", item.kind)),
                item.font,
                item.text_options,
                item.effects,
                item.clip,
                item.border_pass
            )
        })
        .collect()
}
/// A kind as it prints, its icon's source number left out: a count the
/// process keeps, so the second build's icons are numbered on from the
/// first's.
fn unnumbered(kind: &str) -> String {
    const ID: &str = "source_id: ";
    let mut out = String::new();
    let mut rest = kind;
    while let Some(at) = rest.find(ID) {
        out.push_str(&rest[..at + ID.len()]);
        rest = rest[at + ID.len()..].trim_start_matches(|c: char| c.is_ascii_digit());
    }
    out + rest
}

/// `make`'s app, run `frames` frames with rows built through an arena
/// (`direct`) or not: what it paints, its tree and its error, or why it
/// didn't load.
fn run(
    direct: bool,
    frames: usize,
    make: &dyn Fn() -> Result<Harness, String>,
) -> Result<(String, String, Option<String>), String> {
    zgx_script::set_direct_rows(direct);
    let made = make();
    zgx_script::set_direct_rows(true);
    let mut h = made?;
    zgx_script::set_direct_rows(direct);
    for _ in 0..frames {
        h.frame();
    }
    let out = (painted(&mut h), h.tree(), h.host.error().get());
    zgx_script::set_direct_rows(true);
    Ok(out)
}

fn same_both_ways(name: &str, frames: usize, make: &dyn Fn() -> Result<Harness, String>) {
    let (nodes, direct) = match (run(false, frames, make), run(true, frames, make)) {
        (Ok(nodes), Ok(direct)) => (nodes, direct),
        // An app this build can't load (its feature is off): alike.
        (nodes, direct) => {
            assert_eq!(nodes.err(), direct.err(), "{name}: why it didn't load");
            return;
        }
    };
    assert_eq!(nodes.2, direct.2, "{name}: the error");
    assert_eq!(nodes.1, direct.1, "{name}: the tree");
    assert!(
        nodes.0 == direct.0,
        "{name}: what it paints\n{}",
        diff(&nodes.0, &direct.0)
    );
}

/// The first lines that differ, for a failure to show.
fn diff(a: &str, b: &str) -> String {
    a.lines()
        .zip(b.lines())
        .enumerate()
        .filter(|(_, (a, b))| a != b)
        .take(3)
        .map(|(n, (a, b))| format!("line {n}:\n  nodes:  {a}\n  direct: {b}\n"))
        .collect::<String>()
        + &format!("lines: {} and {}", a.lines().count(), b.lines().count())
}

#[test]
fn every_example_app_builds_its_rows_the_same_both_ways() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
    let mut apps: Vec<_> = std::fs::read_dir(&dir)
        .expect("the examples")
        .filter_map(|entry| {
            let dir = entry.ok()?.path();
            // Its elements are the `scene3d` feature's.
            if cfg!(not(feature = "scene3d")) && dir.ends_with("scene3d") {
                return None;
            }
            let app = dir.join("app.luau");
            app.exists().then_some(app)
        })
        .collect();
    apps.sort();
    assert!(apps.len() > 20, "found {} apps", apps.len());
    for app in apps {
        let name = app
            .parent()
            .unwrap()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        same_both_ways(&name, 6, &|| {
            let app = app.clone();
            let h = zgx_script::testing::TestApp::try_new(move |runtime| {
                let kit = app.parent().unwrap().with_file_name("plugins_kit");
                let host = ScriptHost::new(runtime, app);
                // What hot_reload.rs publishes for its scripts.
                host.shared("window", "400 × 300");
                host.action("quit", |_| {});
                // What plugins.rs gives its app.
                host.package("kit", kit)
            })?;
            h.ui.scene.borrow_mut().resize(900., 700.);
            Ok(Harness(h))
        });
    }
}

/// Rows of every feature an arena element holds (literal and token styles,
/// interaction styles, `on_click`, texts as children, a template) and of
/// what it hands to nodes (a show, a switch, an input, an icon, a tooltip,
/// an element given twice, a nested list, a component).
const ROWS: &str = r##"
local picked = ui.state("picked", 0)
local open = ui.state("open", true)
local ICON = [[<svg viewBox="0 0 16 16"><path d="M2 3h5l2 2h5v8H2z" fill="currentColor"/></svg>]]
local Badge = ui.component(function(props)
    return ui.row { px = 4, bg = "$accent", rounded = 4, ui.text { props.label, text_size = 10 } }
end)
-- Named, a row is a node (its elements an arena's); unnamed, an element.
local function row(r, i, named)
    local label = ui.text { r.name, text_size = 12, lines = 1, color = "#999999" }
    return ui.row {
        id = named and "row" .. i or nil,
        w_full = true,
        h = 40,
        gap = 6,
        px = 8,
        align = "center",
        hover = { bg = "#ffffff20" },
        active = { bg = "#ffffff40" },
        ui.svg { code = ICON, w = 14, h = 14, shrink = 0 },
        ui.column {
            grow = 1,
            gap = 2,
            label,
            ui.text { "Picked: {picked}", text_size = 11 },
            function()
                return "row " .. i
            end,
        },
        "a string",
        ui.show(r.flag, ui.row { gap = 3, ui.text { "flagged" } }, ui.text { "plain" }),
        ui.show(function()
            return open:get()
        end, ui.div { w = 6, h = 6, rounded = 3, bg = "#ff0000" }),
        ui.switch(r.kind, {
            a = ui.text { "kind a", weight = 600 },
            b = ui.button { ui.text { "kind b" }, on_click = function() end },
        }),
        ui.switch(function()
            return picked:get() % 2 == 0 and "even" or "odd"
        end, { even = ui.text { "even" }, odd = ui.div { w = 8, h = 8, bg = "#0000ff" } }, ui.text { "none" }),
        ui.div { w = 30, h = 10, tooltip = ui.text { "tip" }, bg = "#00ff00", border = 1, border_color = "#000000" },
        ui.div { p = 2, px = 6, label },
        Badge { label = r.name },
        ui.button {
            id = not named and "pick" .. i or nil,
            px = 6,
            on_click = function()
                picked:set(i)
            end,
            ui.text { "Pick" },
        },
        ui.button { px = 6, rounded = 6, on_click = function()
            picked:set(i * 10)
        end, ui.text { "Pick ten" } },
    }
end
local rows = {}
for i = 1, 30 do
    rows[i] = { name = "item " .. i, flag = i % 3 == 0, kind = i % 2 == 0 and "a" or "b" }
end
return ui.column {
    w_full = true,
    h_full = true,
    ui.text { id = "picked", "{picked}" },
    ui.button { id = "toggle", on_click = function()
        open:set(not open:get())
    end, ui.text { "Toggle" } },
    ui.list {
        id = "named",
        count = #rows,
        height = 40,
        h = 250,
        row = function(i)
            return row(rows[i], i, true)
        end,
    },
    ui.list {
        id = "plain",
        count = #rows,
        height = 40,
        h = 250,
        row = function(i)
            return row(rows[i], i, false)
        end,
    },
}
"##;

#[test]
fn rows_of_every_feature_build_the_same_both_ways() {
    same_both_ways("rows", 3, &|| {
        let h = Harness::inline(ROWS);
        h.ui.scene.borrow_mut().resize(1200., 600.);
        Ok(h)
    });
}

#[test]
fn a_hover_and_a_click_on_a_row_do_the_same_both_ways() {
    let mut out = Vec::new();
    for direct in [false, true] {
        zgx_script::set_direct_rows(direct);
        let mut h = Harness::inline(ROWS);
        h.ui.scene.borrow_mut().resize(1200., 600.);
        h.frames(2);
        assert_eq!(h.host.error().get(), None);
        h.hover("pick2");
        let hovered = painted(&mut h);
        h.click("pick3");
        h.frames(2);
        let picked = h.text("picked");
        h.click("toggle");
        h.frames(2);
        out.push((hovered, picked, painted(&mut h)));
    }
    zgx_script::set_direct_rows(true);
    assert_eq!(out[0].1, "3");
    assert_eq!(out[0].1, out[1].1, "the click");
    assert!(
        out[0].0 == out[1].0,
        "hovered\n{}",
        diff(&out[0].0, &out[1].0)
    );
    assert!(
        out[0].2 == out[1].2,
        "clicked\n{}",
        diff(&out[0].2, &out[1].2)
    );
}

/// An element a row made, kept and given to a later row: an error that
/// says so, never another row's element.
#[test]
fn an_element_kept_from_an_earlier_row_is_an_error() {
    let h = Harness::inline(
        r#"
local kept = nil
return ui.list {
    id = "list",
    count = 20,
    height = 30,
    h = 300,
    row = function(i)
        local text = ui.text { "row " .. i }
        if kept == nil then
            kept = text
            return ui.row { text }
        end
        return ui.row { kept }
    end,
}
"#,
    );
    h.frames(2);
    let error = h.host.error().get().expect("an error");
    assert!(error.contains("earlier row of a ui.list"), "{error}");
}

/// One element given twice in a row shows twice, as a node did.
#[test]
fn an_element_given_twice_shows_twice() {
    let mut h = Harness::inline(
        r#"
return ui.list {
    id = "list",
    count = 3,
    height = 30,
    h = 300,
    row = function(i)
        local text = ui.text { "twice " .. i }
        return ui.row { text, text }
    end,
}
"#,
    );
    h.frames(2);
    assert_eq!(h.host.error().get(), None);
    let twice = h.texts().iter().filter(|t| t.as_str() == "twice 1").count();
    assert_eq!(twice, 2);
}

/// What a node refused, an arena element refuses alike: a text given
/// children.
#[test]
fn a_text_given_children_is_the_same_error_both_ways() {
    let script = r#"
return ui.list {
    count = 3,
    height = 30,
    h = 300,
    row = function(i)
        return ui.row { ui.text { "row", ui.div {} } }
    end,
}
"#;
    let mut errors = Vec::new();
    for direct in [false, true] {
        zgx_script::set_direct_rows(direct);
        let h = Harness::inline(script);
        h.frames(2);
        errors.push(h.host.error().get());
    }
    zgx_script::set_direct_rows(true);
    assert!(
        errors[0]
            .as_deref()
            .is_some_and(|e| e.contains("does not take children")),
        "{errors:?}"
    );
    assert_eq!(errors[0], errors[1]);
}
