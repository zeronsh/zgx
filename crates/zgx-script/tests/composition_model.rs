//! Composition against a model: random sequences of what owners do
//! (scripts' and native code's contributions at every place, wraps, filters, a
//! native owner taken back, a script reloaded with its rules changed or
//! not) and what the app does (a branch opening and closing, rows added,
//! dropped and reordered, counters clicked), the interface checked after
//! each step against a reference recomputed from scratch from the rules
//! live then: every text that shows, in order. Counters' texts carry their
//! state, so a check also says that state survived where the model says it
//! does (no change to what replaces, removes or filters the elements
//! above it), and that nothing else rebuilt. At the end, with every owner
//! taken back, the runtime is back where it began: as many effects, and
//! what native owners held let go of.
//!
//! A fixed seed and a bounded number of cases in CI (about a second);
//! `ZGX_MODEL_SEED`, `ZGX_MODEL_CASES` and `ZGX_MODEL_STEPS` explore
//! further (`ZGX_MODEL_TRACE` prints each step), a failure naming its
//! seed and step. To extend it: a new place or filter is an `Act` (its
//! Luau in `Rule::luau`, its native call in `apply_native`, what it does
//! in `Model::element`), a new app change a `Step` (`Case::step` and
//! `run`).
mod common;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use common::Harness;
use zgx::compose::prelude::*;
use zgx_script::{Composition, Owner, Placement, Script, ScriptHost, Slice, Value, point};

const APP: &str = r##"
local items = ui.shared("items", { "a", "b", "c" })
local open = ui.shared("open", false)
local Counter = ui.component(function(props)
    local n = ui.use_state(0)
    return ui.button { id = props.name, on_click = function() n:set(n:peek() + 1) end,
        ui.text { function() return props.name .. "=" .. tostring(n:get()) end } }
end)
return ui.column {
    ui.row { id = "bar", Counter { name = "ctr-bar" }, ui.text { id = "t-bar", "Bar" } },
    ui.each(items, function(item)
        return ui.row { id = "row-" .. item, class = "row", ui.text { id = "t-" .. item, "Row " .. item } }
    end),
    ui.show(open, ui.column { id = "panel", Counter { name = "ctr-panel" }, ui.text { id = "t-panel", "Panel" } }),
    ui.text { id = "title", "Title" },
}
"##;

/// A small, seeded generator (xorshift64*): the same seed draws the same
/// case on every machine.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn pick<T: Clone>(&mut self, of: &[T]) -> T {
        of[self.below(of.len())].clone()
    }
    fn chance(&mut self, percent: u64) -> bool {
        self.next() % 100 < percent
    }
}

/// Who a rule is: a script beside the root (by its name) or a native owner
/// (by its name; a name made again after its owner was taken back is a new
/// owner, ordered after none).
#[derive(Clone, Debug, PartialEq)]
enum Who {
    Script(&'static str),
    Native(&'static str),
}
impl Who {
    /// Its place in the registry's order: scripts first, by name, then
    /// native owners by name.
    fn rank(&self) -> (u8, &'static str) {
        match self {
            Who::Script(name) => (0, name),
            Who::Native(name) => (1, name),
        }
    }
}

/// What a rule adds: an element (`Made`), beside, inside or in place of its
/// target, or nothing in its place; or a filter.
#[derive(Clone, Debug)]
enum Act {
    Before(Made),
    After(Made),
    Prepend(Made),
    Append(Made),
    Replace(Made),
    Remove,
    /// Inside a column of `Made` and it (`wrap`).
    Wrap(Made),
    /// `text` passed through, the label added.
    Text(String),
    /// `hidden` passed through: true.
    Hidden,
    /// `on_click` passed through: a script's calls the element's twice, a
    /// native owner's not at all.
    Click,
}
/// An element a rule adds: a text `label` named `#label .class`.
#[derive(Clone, Debug)]
struct Made {
    label: String,
    class: &'static str,
}

#[derive(Clone, Debug)]
struct Rule {
    who: Who,
    target: String,
    act: Act,
    priority: i32,
    /// As added, across owners (its owner's order among its own).
    seq: usize,
}
impl Rule {
    fn order(&self) -> (i32, (u8, &'static str), usize) {
        (self.priority, self.who.rank(), self.seq)
    }
    /// The rule as a script writes it.
    fn luau(&self) -> String {
        let (target, priority) = (&self.target, self.priority);
        let made = |m: &Made| {
            format!(
                "ui.text {{ id = \"{}\", class = \"{}\", \"{}\" }}",
                m.label, m.class, m.label
            )
        };
        let contribute = |key: &str, m: &Made| {
            format!(
                "ui.contribute {{ target = \"{target}\", {key} = {}, priority = {priority} }}",
                made(m)
            )
        };
        match &self.act {
            Act::Before(m) => contribute("before", m),
            Act::After(m) => contribute("after", m),
            Act::Prepend(m) => contribute("prepend", m),
            Act::Append(m) => contribute("append", m),
            Act::Replace(m) => contribute("replace", m),
            Act::Remove => format!(
                "ui.contribute {{ target = \"{target}\", remove = true, priority = {priority} }}"
            ),
            Act::Wrap(m) => format!(
                "ui.contribute {{ target = \"{target}\", priority = {priority}, \
                 wrap = function(el) return ui.column {{ {}, el }} end }}",
                made(m)
            ),
            Act::Text(label) => format!(
                "ui.filter {{ target = \"{target}\", priority = {priority}, \
                 text = function(t) return t .. \"+{label}\" end }}"
            ),
            Act::Hidden => format!(
                "ui.filter {{ target = \"{target}\", priority = {priority}, \
                 hidden = function() return true end }}"
            ),
            Act::Click => format!(
                "ui.filter {{ target = \"{target}\", priority = {priority}, \
                 on_click = function(original) original() original() end }}"
            ),
        }
    }
}

/// An element of the model's tree.
#[derive(Clone, Debug, Default)]
struct El {
    id: Option<String>,
    classes: Vec<&'static str>,
    text: Option<String>,
    kids: Vec<El>,
    /// Children may be added to it (a row, a column, a button).
    container: bool,
    /// The counter it holds the state of, if it is one's button.
    counter: Option<&'static str>,
}
impl El {
    fn matches(&self, target: &str) -> bool {
        match target.strip_prefix('#') {
            Some(id) => self.id.as_deref() == Some(id),
            None => target
                .strip_prefix('.')
                .is_some_and(|class| self.classes.contains(&class)),
        }
    }
}

/// What the app holds: its rows, whether the panel is open, its counters.
#[derive(Clone)]
struct App {
    items: Vec<&'static str>,
    open: bool,
    counters: HashMap<&'static str, u32>,
}
impl App {
    fn tree(&self) -> El {
        let text = |id: &str, text: &str| El {
            id: Some(id.into()),
            text: Some(text.into()),
            ..El::default()
        };
        let counter = |name: &'static str| El {
            id: Some(name.into()),
            container: true,
            counter: Some(name),
            kids: vec![El {
                text: Some(format!("{name}={}", self.counters.get(name).unwrap_or(&0))),
                ..El::default()
            }],
            ..El::default()
        };
        let mut kids = vec![El {
            id: Some("bar".into()),
            container: true,
            kids: vec![counter("ctr-bar"), text("t-bar", "Bar")],
            ..El::default()
        }];
        for item in &self.items {
            kids.push(El {
                id: Some(format!("row-{item}")),
                classes: vec!["row"],
                container: true,
                kids: vec![text(&format!("t-{item}"), &format!("Row {item}"))],
                ..El::default()
            });
        }
        if self.open {
            kids.push(El {
                id: Some("panel".into()),
                container: true,
                kids: vec![counter("ctr-panel"), text("t-panel", "Panel")],
                ..El::default()
            });
        }
        kids.push(text("title", "Title"));
        El {
            container: true,
            kids,
            ..El::default()
        }
    }
}

/// The reference: the rules live now, applied to the app's tree from
/// scratch, by the rules composition keeps (a hook never at its own
/// owner's element, never inside what it made).
struct Model<'a> {
    rules: &'a [Rule],
}
/// What expanding finds: the texts that show, and for each counter
/// mounted (shown or hidden), the filters (by `Rule::seq`) at the
/// elements above it, which build it again as they change (and what
/// replaces or removes one of them unmounts it).
#[derive(Default)]
struct Expanded {
    texts: Vec<String>,
    counters: HashMap<&'static str, Vec<usize>>,
    /// What a click on each counter adds, through the click filters at it.
    clicks: HashMap<&'static str, u32>,
}
impl Model<'_> {
    fn expand(&self, app: &App) -> Expanded {
        let mut out = Expanded::default();
        let root = app.tree();
        // The root is no target (it has no siblings): its children are.
        for kid in &root.kids {
            self.element(kid, None, &[], &[], true, &mut out);
        }
        out
    }
    /// The rules applying at `el`, made by `origin` (none: the app's) on
    /// the path `path` (the rules applied above it), in order.
    fn at(&self, el: &El, origin: Option<&Who>, path: &[usize]) -> Vec<(usize, &Rule)> {
        let mut at: Vec<(usize, &Rule)> = self
            .rules
            .iter()
            .enumerate()
            .filter(|(n, rule)| {
                el.matches(&rule.target)
                    && origin != Some(&rule.who)
                    && !path.contains(n)
                    && match &rule.act {
                        Act::Prepend(_) | Act::Append(_) => el.container,
                        _ => true,
                    }
            })
            .collect();
        at.sort_by_key(|(_, rule)| rule.order());
        at
    }
    fn made(&self, n: usize, made: &Made, path: &[usize], shows: bool, out: &mut Expanded) {
        let rule = &self.rules[n];
        let el = El {
            id: Some(made.label.clone()),
            classes: vec![made.class],
            text: Some(made.label.clone()),
            ..El::default()
        };
        let mut path = path.to_vec();
        path.push(n);
        self.element(&el, Some(&rule.who), &path, &[], shows, out);
    }
    /// `el` expanded: `above`, the in-place rules of the elements above it
    /// (for counters); `shows`, whether no hidden filter above hides it.
    fn element(
        &self,
        el: &El,
        origin: Option<&Who>,
        path: &[usize],
        above: &[usize],
        shows: bool,
        out: &mut Expanded,
    ) {
        let at = self.at(el, origin, path);
        for (n, rule) in &at {
            if let Act::Before(made) = &rule.act {
                self.made(*n, made, path, shows, out);
            }
        }
        // Wraps, outermost first (the lowest priority innermost): each a
        // column of its text and what it wraps. A wrap coming or going
        // moves the element, its state kept.
        for (n, rule) in at.iter().rev() {
            if let Act::Wrap(made) = &rule.act {
                self.made(*n, made, path, shows, out);
            }
        }
        // What replaces, removes or filters a counter's own button lowers
        // it again inside the component holding its state: kept.
        if let Some(counter) = el.counter {
            out.counters.insert(counter, above.to_vec());
            let by = at
                .iter()
                .filter(|(_, rule)| matches!(rule.act, Act::Click))
                .map(|(_, rule)| match rule.who {
                    Who::Script(_) => 2,
                    Who::Native(_) => 0,
                })
                .product();
            out.clicks.insert(counter, by);
        }
        let in_place = at
            .iter()
            .rev()
            .find(|(_, rule)| matches!(rule.act, Act::Replace(_) | Act::Remove));
        match in_place {
            Some((
                n,
                Rule {
                    act: Act::Replace(made),
                    ..
                },
            )) => self.made(*n, made, path, shows, out),
            Some(_) => {}
            None => {
                let mut above = above.to_vec();
                above.extend(at.iter().filter_map(|(_, rule)| {
                    matches!(rule.act, Act::Text(_) | Act::Hidden | Act::Click).then_some(rule.seq)
                }));
                let shows = shows && !at.iter().any(|(_, rule)| matches!(rule.act, Act::Hidden));
                let filter = |text: &String| {
                    let mut text = text.clone();
                    for (_, rule) in &at {
                        if let Act::Text(label) = &rule.act {
                            text = format!("{text}+{label}");
                        }
                    }
                    text
                };
                if let Some(text) = &el.text
                    && shows
                {
                    out.texts.push(filter(text));
                }
                // Filtered in the first child, before that child's filters.
                let mut kids = el.kids.clone();
                if el.text.is_none()
                    && let Some(first) = kids.first_mut()
                    && let Some(text) = &first.text
                {
                    first.text = Some(filter(text));
                }
                for (n, rule) in &at {
                    if let Act::Prepend(made) = &rule.act {
                        self.made(*n, made, path, shows, out);
                    }
                }
                for kid in &kids {
                    self.element(kid, origin, path, &above, shows, out);
                }
                for (n, rule) in &at {
                    if let Act::Append(made) = &rule.act {
                        self.made(*n, made, path, shows, out);
                    }
                }
            }
        }
        for (n, rule) in &at {
            if let Act::After(made) = &rule.act {
                self.made(*n, made, path, shows, out);
            }
        }
    }
}

/// What a case does next.
#[derive(Debug)]
enum Step {
    /// A rule added: by a native owner at once, by a script as it reloads.
    Add(Rule),
    /// A native owner taken back, all its rules with it.
    Retract(&'static str),
    /// A script reloaded: without its rules (`clear`), or as it was.
    Reload { script: &'static str, clear: bool },
    /// The app's rows, as they are now.
    Rows(Vec<&'static str>),
    /// The panel opened or closed.
    Toggle,
    /// A counter clicked.
    Click(&'static str),
}

const SCRIPTS: [&str; 2] = ["s1.luau", "s2.luau"];
const NATIVES: [&str; 2] = ["n1", "n2"];
const LETTERS: [&str; 6] = ["a", "b", "c", "d", "e", "f"];
const CLASSES: [&str; 2] = ["m1", "m2"];

struct Case {
    rng: Rng,
    app: App,
    rules: Vec<Rule>,
    seq: usize,
}
impl Case {
    fn target(&mut self) -> String {
        let made: Vec<String> = self
            .rules
            .iter()
            .filter_map(|rule| match &rule.act {
                Act::Before(m)
                | Act::After(m)
                | Act::Prepend(m)
                | Act::Append(m)
                | Act::Wrap(m) => Some(format!("#{}", m.label)),
                Act::Replace(m) => Some(format!("#{}", m.label)),
                _ => None,
            })
            .collect();
        let mut app: Vec<String> = [
            "#bar",
            "#t-bar",
            "#ctr-bar",
            "#panel",
            "#t-panel",
            "#ctr-panel",
            "#title",
            ".row",
            ".m1",
            ".m2",
        ]
        .iter()
        .map(|t| t.to_string())
        .collect();
        for letter in LETTERS {
            app.push(format!("#row-{letter}"));
            app.push(format!("#t-{letter}"));
        }
        if !made.is_empty() && self.rng.chance(40) {
            return self.rng.pick(&made);
        }
        self.rng.pick(&app)
    }
    fn rule(&mut self) -> Rule {
        let who = match self.rng.chance(50) {
            true => Who::Script(self.rng.pick(&SCRIPTS)),
            false => Who::Native(self.rng.pick(&NATIVES)),
        };
        self.seq += 1;
        let short = match &who {
            Who::Script(name) => &name[..2],
            Who::Native(name) => name,
        };
        let made = Made {
            label: format!("{short}x{}", self.seq),
            class: self.rng.pick(&CLASSES),
        };
        let target = self.target();
        let act = match self.rng.below(10) {
            0 => Act::Before(made),
            1 => Act::After(made),
            2 => Act::Prepend(made),
            3 => Act::Append(made),
            4 => Act::Replace(made),
            5 => Act::Remove,
            6 => Act::Text(made.label),
            7 => Act::Wrap(made),
            8 => Act::Click,
            _ => Act::Hidden,
        };
        let priority = match self.rng.chance(20) {
            true => self.rng.pick(&[-1, 1]),
            false => 0,
        };
        Rule {
            who,
            target,
            act,
            priority,
            seq: self.seq,
        }
    }
    fn step(&mut self) -> Step {
        match self.rng.below(20) {
            0..=8 => Step::Add(self.rule()),
            9 => Step::Retract(self.rng.pick(&NATIVES)),
            10 => Step::Reload {
                script: self.rng.pick(&SCRIPTS),
                clear: self.rng.chance(50),
            },
            11 | 12 => {
                let mut rows = self.app.items.clone();
                match self.rng.below(4) {
                    0 if !rows.is_empty() => rows.rotate_left(1),
                    0 | 1 => rows.reverse(),
                    2 => {
                        let free: Vec<&str> = LETTERS
                            .iter()
                            .copied()
                            .filter(|l| !rows.contains(l))
                            .collect();
                        if !free.is_empty() {
                            let at = self.rng.below(rows.len() + 1);
                            rows.insert(at, self.rng.pick(&free));
                        }
                    }
                    _ => {
                        if !rows.is_empty() {
                            let at = self.rng.below(rows.len());
                            rows.remove(at);
                        }
                    }
                }
                Step::Rows(rows)
            }
            13 => Step::Toggle,
            _ => Step::Click(self.rng.pick(&["ctr-bar", "ctr-panel"])),
        }
    }
}

/// The texts that show, in tree order: laid out (a hidden element, or a
/// native tree's element an owner replaces, is kept with no size).
fn shown(h: &mut Harness) -> Vec<String> {
    h.frames(2);
    h.texts();
    let scene = h.ui.scene.borrow();
    let mut out = Vec::new();
    let mut stack = vec![scene.root()];
    while let Some(n) = stack.pop() {
        if let zgx::scene::NodeKind::Text { text, .. } = scene.kind(n)
            && scene.bounds(n).width > 0.
        {
            out.push(text.to_string());
        }
        stack.extend(scene.children(n).iter().rev());
    }
    out
}

/// A native owner's call for `rule`, its views and filters holding
/// `token` (let go of as it is taken back).
fn apply_native(composition: &Composition, owner: Owner, rule: &Rule, token: &Rc<()>) {
    let target = rule.target.as_str();
    let view = |m: &Made| {
        let (names, label, held) = (
            format!("#{} .{}", m.label, m.class),
            m.label.clone(),
            token.clone(),
        );
        move || {
            let _ = &held;
            let label = label.clone();
            point(&names, move || text(label))
        }
    };
    let place = |placement, m: &Made| {
        composition
            .contribute(owner, target, placement, rule.priority, view(m))
            .unwrap()
    };
    match &rule.act {
        Act::Before(m) => place(Placement::Before, m),
        Act::After(m) => place(Placement::After, m),
        Act::Prepend(m) => place(Placement::Prepend, m),
        Act::Append(m) => place(Placement::Append, m),
        Act::Replace(m) => place(Placement::Replace, m),
        Act::Remove => composition
            .contribute(owner, target, Placement::Remove, rule.priority, div)
            .unwrap(),
        Act::Wrap(m) => {
            let label = view(m);
            composition
                .contribute(
                    owner,
                    target,
                    Placement::Wrap,
                    rule.priority,
                    move |el: View| column().child(label()).child(el),
                )
                .unwrap()
        }
        Act::Text(label) => {
            let (label, held) = (label.clone(), token.clone());
            composition
                .filter(owner, target, "text", rule.priority, move |value| {
                    let _ = &held;
                    match value {
                        Value::Str(text) => Value::Str(format!("{text}+{label}").into()),
                        other => other,
                    }
                })
                .unwrap()
        }
        Act::Hidden => composition
            .filter(owner, target, "hidden", rule.priority, |_| {
                Value::Bool(true)
            })
            .unwrap(),
        Act::Click => composition
            .filter(owner, target, "on_click", rule.priority, |_| Value::Nil)
            .unwrap(),
    }
}

fn rows(items: &[&str]) -> Value {
    let items: Vec<Value> = items.iter().map(|item| Value::from(*item)).collect();
    Value::List(Slice::from(items.as_slice()))
}

fn scripts(rules: &[Rule]) -> Vec<Script> {
    SCRIPTS
        .iter()
        .map(|name| {
            let code: Vec<String> = rules
                .iter()
                .filter(|rule| rule.who == Who::Script(name))
                .map(Rule::luau)
                .collect();
            Script::code(*name, code.join("\n"))
        })
        .collect()
}

fn run(seed: u64, steps: usize) {
    let mut case = Case {
        rng: Rng(seed.max(1)),
        app: App {
            items: vec!["a", "b", "c"],
            open: false,
            counters: HashMap::new(),
        },
        rules: Vec::new(),
        seq: 0,
    };
    // Two scripts in one element's place is an error each reports, the
    // later by order showing: no banner over what is checked.
    let mut h = Harness::new(|runtime| ScriptHost::inline(runtime, "app", APP).error_banner(false));
    // Tall enough for every text a case adds: a counter clicked is on screen.
    h.ui.scene.borrow_mut().resize(400., 4000.);
    let composition = h.host.composition();
    // Always there, never matching: what classes and first and last
    // children need is built from the start (else the first such target
    // builds the interface again, and every counter with it).
    let base = composition.owner("base");
    composition
        .contribute(base, ".nothing", Placement::Prepend, 0, div)
        .unwrap();
    composition
        .contribute(base, ".nothing", Placement::Wrap, 0, |el: View| el)
        .unwrap();
    h.frames(2);
    let effects = h.ui.runtime.effect_count();
    let token = Rc::new(());
    let owners: RefCell<HashMap<&'static str, Owner>> = RefCell::default();
    let owner_of = |name: &'static str| {
        *owners
            .borrow_mut()
            .entry(name)
            .or_insert_with(|| composition.owner(name))
    };
    let mut was = Model { rules: &[] }.expand(&case.app);
    // Then each native owner still there taken back, in an order the seed
    // draws.
    let mut last: Option<Vec<Step>> = None;
    for at in 0.. {
        let step = if at < steps {
            case.step()
        } else {
            let tail = last.get_or_insert_with(|| {
                let mut names: Vec<&'static str> = owners.borrow().keys().copied().collect();
                names.sort();
                let mut order = Vec::new();
                while !names.is_empty() {
                    order.push(Step::Retract(
                        names.swap_remove(case.rng.below(names.len())),
                    ));
                }
                order
            });
            match tail.pop() {
                Some(step) => step,
                None => break,
            }
        };
        if std::env::var_os("ZGX_MODEL_TRACE").is_some() {
            eprintln!("step {at}: {step:?}");
        }
        // Each script loaded as its rules say, whenever a script reloads.
        let mut reload = false;
        match &step {
            Step::Add(rule) => {
                match rule.who {
                    Who::Native(name) => apply_native(&composition, owner_of(name), rule, &token),
                    Who::Script(_) => reload = true,
                }
                case.rules.push(rule.clone());
            }
            Step::Retract(name) => {
                if let Some(owner) = owners.borrow_mut().remove(name) {
                    composition.retract(owner).unwrap();
                }
                case.rules.retain(|rule| rule.who != Who::Native(name));
            }
            Step::Reload { script, clear } => {
                if *clear {
                    case.rules.retain(|rule| rule.who != Who::Script(script));
                }
                reload = true;
            }
            Step::Rows(rows_now) => {
                h.host.shared("items", rows(&[])).set(rows(rows_now));
                case.app.items = rows_now.clone();
            }
            Step::Toggle => {
                case.app.open = !case.app.open;
                h.host.shared("open", false).set(Value::Bool(case.app.open));
            }
            Step::Click(counter) => {
                // Only one that shows, and isn't hidden.
                let label = format!("{counter}={}", case.app.counters.get(counter).unwrap_or(&0));
                if was.texts.contains(&label) {
                    h.click(counter);
                    *case.app.counters.entry(counter).or_default() +=
                        was.clicks.get(counter).copied().unwrap_or(1);
                }
            }
        }
        if reload {
            h.host.set_scripts(scripts(&case.rules));
            h.host.reload().unwrap();
            // Every component's state starts again.
            case.app.counters.clear();
        }
        // Owners taken back at the end go together at times: in one frame,
        // what one left parked still there as the next changes.
        if last.as_ref().is_some_and(|tail| !tail.is_empty()) && case.rng.below(2) == 0 {
            continue;
        }
        // The counters' state: kept where nothing above them changed what
        // goes in their place, else built again.
        let model = Model { rules: &case.rules };
        let now = model.expand(&case.app);
        let kept: Vec<&'static str> = ["ctr-bar", "ctr-panel"]
            .into_iter()
            .filter(|c| was.counters.contains_key(c) && was.counters.get(c) == now.counters.get(c))
            .collect();
        case.app.counters.retain(|c, _| kept.contains(c));
        let now = model.expand(&case.app);
        let got = shown(&mut h);
        assert_eq!(
            got, now.texts,
            "seed {seed}, step {at}: {step:?}\nrules: {:#?}",
            case.rules
        );
        let error = h.error().filter(|error| {
            !error.contains("replaces this element too") && !error.contains("removes this element")
        });
        assert_eq!(error, None, "seed {seed}, step {at}: {step:?}");
        was = now;
    }
    // Every script gone too: back to the start.
    assert!(owners.borrow().is_empty());
    h.host.set_scripts(Vec::new());
    h.host.reload().unwrap();
    h.host
        .shared("items", rows(&[]))
        .set(rows(&["a", "b", "c"]));
    h.host.shared("open", false).set(Value::Bool(false));
    h.frames(2);
    h.host.collect_garbage();
    h.frames(1);
    assert_eq!(Rc::strong_count(&token), 1, "seed {seed}: what owners held");
    assert_eq!(
        h.ui.runtime.effect_count(),
        effects,
        "seed {seed}: effects as at the start"
    );
}

fn var(name: &str, default: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

#[test]
fn composition_follows_the_model_through_random_sequences() {
    let seed = var("ZGX_MODEL_SEED", 0x05ee_da3a);
    let cases = var("ZGX_MODEL_CASES", 24);
    let steps = var("ZGX_MODEL_STEPS", 60) as usize;
    for case in 0..cases {
        let seed = seed.wrapping_add(case.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        // A panic in the engine names its seed too.
        if let Err(panic) = std::panic::catch_unwind(|| run(seed, steps)) {
            eprintln!("seed {seed} (ZGX_MODEL_SEED={seed} ZGX_MODEL_CASES=1)");
            std::panic::resume_unwind(panic);
        }
    }
}
