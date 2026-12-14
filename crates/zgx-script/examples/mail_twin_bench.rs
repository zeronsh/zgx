//! The mail example's interactions measured three ways: the Luau app
//! (examples/mail, `ARM=luau`), the Odin port (bindings/odin/examples/mail,
//! run on its own with `BENCH` set) and this file's Rust twin of the same
//! panes (`ARM=rust`, the default): the mailboxes, the virtualized list of
//! 4,000 messages keyed by id with its search field, and the open message's
//! toolbar, header and body. Headless, 1180 by 760, each interaction to its
//! frame, `REPS` times (20):
//! - `BENCH=open`: a click on the list's first row, then its second, in turn;
//! - `BENCH=search`: "r" typed into the search field, then Backspace;
//! - `BENCH=read`: the open message marked read, then unread, from its toolbar;
//! - `BENCH=scroll`: the list ten rows (720 points) on: what a row costs to
//!   come into view.
//!
//! Run: cargo run --release -p zgx-script --example mail_twin_bench
//! (`ZGX_ASSISTIVE=0` for all three as a desktop starts, with no reader.)
use std::{cell::RefCell, rc::Rc};
use zgx::{
    compose::{NodeHandle, prelude::*},
    input::{InputEvent, Key, Modifiers},
    reactive::Signal,
    semantics::Role,
    widgets::Ui,
};
use zgx_script::driver;

const APP: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/mail/app.luau");
const BOXES: [&str; 6] = ["Inbox", "Starred", "Sent", "Drafts", "Archive", "Trash"];

/// A message as it arrives; what changes after is in its record's states.
struct Message {
    id: u64,
    mailbox: &'static str,
    from: &'static str,
    email: &'static str,
    subject: &'static str,
    preview: String,
    body: String,
    date: String,
    unread: bool,
    starred: bool,
}
/// A message, and what the app changes of it.
struct Record {
    m: Message,
    unread: Signal<bool>,
    starred: Signal<bool>,
    mailbox: Signal<&'static str>,
}

/// The Luau example's seeded messages, message for message.
fn sample(count: usize) -> Vec<Message> {
    const PEOPLE: [(&str, &str); 8] = [
        ("Ada Lovelace", "ada@analytical.engine"),
        ("Grace Hopper", "grace@navy.mil"),
        ("Alan Turing", "alan@bletchley.uk"),
        ("Katherine Johnson", "katherine@nasa.gov"),
        ("Edsger Dijkstra", "ewd@utexas.edu"),
        ("Barbara Liskov", "liskov@mit.edu"),
        ("Donald Knuth", "knuth@stanford.edu"),
        ("Margaret Hamilton", "margaret@apollo.org"),
    ];
    const TOPICS: [&str; 10] = [
        "Quarterly review notes",
        "Lunch on Thursday?",
        "Draft of the compiler paper",
        "Re: flaky test in CI",
        "Trip itinerary",
        "Your invoice is ready",
        "Design review: the sidebar",
        "Weekend hike photos",
        "Benchmarks from last night",
        "Question about the API",
    ];
    const SENTENCES: [&str; 8] = [
        "I went through the numbers again and they hold up.",
        "Let me know if Thursday works for you, or suggest another day.",
        "The second section still reads a little dense; maybe split it?",
        "We should talk about the release before the end of the week.",
        "Attached are the photos from the trail, the view was worth it.",
        "The flaky test turned out to be a race in the setup code.",
        "Thanks for the quick turnaround on the review.",
        "I think the sidebar should collapse below 800 points.",
    ];
    const MAILBOXES: [&str; 9] = [
        "Inbox", "Inbox", "Inbox", "Inbox", "Sent", "Archive", "Archive", "Drafts", "Trash",
    ];
    // Park and Miller's generator, from 1 to `n`.
    let mut state = 42_u64;
    let mut pick = |n: usize| {
        state = state * 48271 % 2147483647;
        (state % n as u64) as usize + 1
    };
    (1..=count)
        .map(|i| {
            let (from, email) = PEOPLE[pick(PEOPLE.len()) - 1];
            let mut body = String::new();
            let mut first = 0;
            for p in 0..pick(3) + 1 {
                if p > 0 {
                    body.push_str("\n\n");
                }
                for l in 0..pick(3) + 1 {
                    if l > 0 {
                        body.push(' ');
                    }
                    body.push_str(SENTENCES[pick(SENTENCES.len()) - 1]);
                }
                if p == 0 {
                    first = body.len();
                }
            }
            let mailbox = MAILBOXES[pick(MAILBOXES.len()) - 1];
            let subject = TOPICS[pick(TOPICS.len()) - 1];
            Message {
                id: i as u64,
                mailbox,
                from,
                email,
                subject,
                preview: body[..first.min(90)].to_owned(),
                date: format!("Oct {}", 28 - (i / 40) % 28),
                body,
                unread: pick(4) == 1,
                starred: pick(9) == 1,
            }
        })
        .collect()
}

/// The list's mounted rows, to give one focus: each as it mounts, gone as
/// it goes (the Luau and Odin rows' `ref`).
struct Rows {
    nodes: RefCell<Vec<NodeHandle>>,
    changed: Signal<u64>,
}
impl Rows {
    fn attach(self: &Rc<Self>, handle: NodeHandle) {
        self.nodes.borrow_mut().retain(NodeHandle::is_mounted);
        self.nodes.borrow_mut().push(handle.clone());
        handle.retain(Detach {
            rows: Rc::downgrade(self),
            node: handle.clone(),
        });
        self.changed.update(|n| *n += 1);
    }
}
struct Detach {
    rows: std::rc::Weak<Rows>,
    node: NodeHandle,
}
impl Drop for Detach {
    fn drop(&mut self) {
        let Some(rows) = self.rows.upgrade() else {
            return;
        };
        let gone = self.node.node();
        rows.nodes.borrow_mut().retain(|n| n.node() != gone);
        rows.changed.update(|n| *n += 1);
    }
}

/// The app's state, as the Odin port's: what every pane reads.
#[derive(Clone)]
struct Mail {
    records: Rc<Vec<Rc<Record>>>,
    /// The ids the list shows: the mailbox's, a search's among them.
    shown: Signal<Rc<[u64]>>,
    unread_counts: Rc<Vec<Signal<i64>>>,
    mailbox: Signal<&'static str>,
    /// The open message's id, 0 for none.
    selected: Signal<u64>,
    query: Signal<String>,
    status: Signal<String>,
    density: Signal<&'static str>,
    rows: Rc<Rows>,
    rt: zgx::reactive::Runtime,
}
impl Mail {
    fn record(&self, id: u64) -> &Rc<Record> {
        &self.records[id as usize - 1]
    }
    fn open_record(&self) -> Option<&Rc<Record>> {
        match self.selected.get() {
            0 => None,
            id => Some(self.record(id)),
        }
    }
    fn count_of(&self, mailbox: &str) -> &Signal<i64> {
        let at = BOXES.iter().position(|b| *b == mailbox).unwrap_or(0);
        &self.unread_counts[at]
    }
    fn set_read(&self, r: &Record, read: bool) {
        if r.unread.with_untracked(|u| *u) != read {
            return;
        }
        r.unread.set(!read);
        let count = self.count_of(r.mailbox.with_untracked(|m| *m));
        count.set(count.with_untracked(|c| *c) + if read { -1 } else { 1 });
    }
    fn open(&self, r: &Record) {
        self.rt.batch(|| {
            self.selected.set(r.m.id);
            self.set_read(r, true);
        });
    }
}
/// Whether `a`, `b` and `c` joined hold `needle`, in any case (ASCII),
/// with nothing joined or lowered: the Odin port's.
fn holds([a, b, c]: [&str; 3], needle: &str) -> bool {
    let (a, b, c, needle) = (a.as_bytes(), b.as_bytes(), c.as_bytes(), needle.as_bytes());
    let at = |i: usize| match i {
        i if i < a.len() => a[i],
        i if i < a.len() + b.len() => b[i - a.len()],
        i => c[i - a.len() - b.len()],
    };
    let n = a.len() + b.len() + c.len();
    (0..=n.saturating_sub(needle.len()))
        .any(|start| (0..needle.len()).all(|j| at(start + j).eq_ignore_ascii_case(&needle[j])))
}

fn divider() -> View {
    div().w(1.).h_full().flex_shrink(0.).bg(tok::BORDER_SUBTLE)
}

fn sidebar(mail: &Mail) -> View {
    let mut list = column().role(Role::ListBox).label("Mailboxes").gap(2.);
    for (at, name) in BOXES.into_iter().enumerate() {
        let (a, b, c, d) = (mail.clone(), mail.clone(), mail.clone(), mail.clone());
        list = list.child(
            row()
                .role(Role::ListBoxOption)
                .selected_when(move || a.mailbox.get() == name)
                .h(30.)
                .px(10.)
                .rounded(6.)
                .items_center()
                .gap(8.)
                .reactive_style(move || match b.mailbox.get() == name {
                    true => Styles::new().bg(tok::SELECTION_ITEM),
                    false => Styles::new().bg(rgba(0)),
                })
                .hover(|s| s.bg(tok::HOVER))
                .on_click(move || {
                    c.mailbox.set(name);
                    c.selected.set(0);
                })
                .on_event(move |cx| {
                    if matches!(cx.event, InputEvent::Focus)
                        && d.mailbox.with_untracked(|m| *m) != name
                    {
                        d.mailbox.set(name);
                        d.selected.set(0);
                    }
                })
                .child(text(name).flex_grow(1.))
                .child({
                    let count = mail.unread_counts[at].clone();
                    text_signal(move || match count.get() {
                        n if n > 0 => n.to_string(),
                        _ => String::new(),
                    })
                    .text_color(tok::TEXT_SECONDARY)
                    .text_size(tok::FONT_SIZE_SM)
                }),
        );
    }
    column()
        .w(210.)
        .h_full()
        .pt(44.)
        .px(10.)
        .gap(2.)
        .bg(tok::SURFACE_SUNKEN)
        .child(
            row().pb(10.).child(
                button()
                    .flex_grow(1.)
                    .on_click(|| {})
                    .child(text("New Message"))
                    .tooltip("Write a new message (⌘N)"),
            ),
        )
        .child(list)
}

/// A row's height for the density now, peeked as Luau's `row_height()`
/// peeks it.
fn row_height(mail: &Mail) -> f32 {
    match mail.density.with_untracked(|d| *d == "compact") {
        true => 52.,
        false => 72.,
    }
}

fn message_row(mail: &Mail, r: &Rc<Record>) -> View {
    let id = r.m.id;
    let (a, b, c, d, e) = (
        r.clone(),
        mail.clone(),
        mail.clone(),
        mail.clone(),
        mail.clone(),
    );
    let (dot, open) = (r.clone(), r.clone());
    let focused = r.clone();
    let rows = mail.rows.clone();
    row()
        .id(format!("message-{id}"))
        .on_mount(move |handle| rows.attach(handle))
        .role(Role::ListBoxOption)
        .accessible_label_when(move || {
            let m = &a.m;
            format!(
                "{}{}, {}, {}{}",
                if a.unread.get() { "Unread, " } else { "" },
                m.from,
                m.subject,
                m.date,
                if a.starred.get() { ", Starred" } else { "" }
            )
        })
        .selected_when(move || b.selected.get() == id)
        .w_full()
        .h(row_height(mail))
        .pl(6.)
        .pr(14.)
        .py(8.)
        .reactive_style(move || match c.selected.get() == id {
            true => Styles::new().bg(tok::SELECTION_ITEM),
            false => Styles::new().bg(rgba(0)),
        })
        .hover(|s| s.bg(tok::HOVER))
        .on_click(move || d.open(&open))
        .on_event(move |cx| {
            if matches!(cx.event, InputEvent::Focus) {
                e.open(&focused);
            }
        })
        .context_menu(|_| {
            vec![
                menu_item("Reply"),
                menu_item("Star"),
                menu_item("Mark as Unread"),
                menu_item("Archive"),
                menu_item("Move to Trash"),
            ]
        })
        .child(
            text_signal(move || if dot.unread.get() { "●" } else { "" }.to_owned())
                .text_color(tok::ACCENT)
                .text_size(8.)
                .accessible_hidden()
                .w(14.)
                .flex_shrink(0.)
                .pt(5.)
                .text_align(TextAlign::Center),
        )
        .child(
            column()
                .flex_grow(1.)
                .min_w(0.)
                .gap(2.)
                .child(
                    row()
                        .gap(6.)
                        .items_center()
                        .child(
                            text(r.m.from)
                                .font_weight(700)
                                .flex_grow(1.)
                                .min_w(0.)
                                .truncate(),
                        )
                        .child(
                            text(r.m.date.clone())
                                .text_color(tok::TEXT_TERTIARY)
                                .text_size(tok::FONT_SIZE_SM)
                                .flex_shrink(0.),
                        ),
                )
                .child(text(r.m.subject).min_w(0.).truncate())
                .child({
                    let (density, r) = (mail.density.clone(), r.clone());
                    switch_or_none(
                        move || density.get() == "comfortable",
                        move |shown, _| {
                            shown.then(|| {
                                text(r.m.preview.clone())
                                    .text_color(tok::TEXT_SECONDARY)
                                    .text_size(tok::FONT_SIZE_SM)
                                    .min_w(0.)
                                    .truncate()
                            })
                        },
                    )
                    .contents()
                }),
        )
}

fn list_pane(mail: &Mail, offset: Signal<f32>) -> View {
    let (count, keys, rows) = (mail.clone(), mail.clone(), mail.clone());
    let status = mail.status.clone();
    column()
        .w(360.)
        .h_full()
        .bg(tok::SURFACE_BASE)
        .child(
            row()
                .w_full()
                .pt(40.)
                .px(12.)
                .pb(8.)
                .gap(8.)
                .items_center()
                .child(
                    text_input("Search", mail.query.clone())
                        .id("search")
                        .placeholder("Search")
                        .flex_grow(1.),
                ),
        )
        .child(
            virtual_list(
                offset,
                72.,
                2,
                move || count.shown.with(|s| s.len()),
                move |i| {
                    keys.shown
                        .with_untracked(|s| s.get(i).copied().unwrap_or(0))
                },
                move |_, id, _| message_row(&rows, rows.record(id)),
            )
            .id("messages")
            .role(Role::ListBox)
            .label("Messages")
            .scrollbar(true)
            .keyboard_navigation(true)
            .w_full()
            .flex_grow(1.),
        )
        .child(
            text_signal(move || status.get())
                .id("status")
                .role(Role::Status)
                .px(14.)
                .py(6.)
                .text_color(tok::TEXT_SECONDARY)
                .text_size(tok::FONT_SIZE_SM)
                .truncate()
                .min_w(0.),
        )
}

/// A text of the open message, by `read`: "" while none is open.
fn field(mail: &Mail, read: fn(&Record) -> String) -> impl FnMut() -> String + 'static {
    let mail = mail.clone();
    move || mail.open_record().map_or_else(String::new, |r| read(r))
}
fn action(mail: &Mail, label: View, tip: &str, run: fn(&Mail, &Rc<Record>), id: &str) -> View {
    let mail = mail.clone();
    let mut button = button();
    if !id.is_empty() {
        button = button.id(id);
    }
    button
        .on_click(move || {
            let id = mail.selected.with_untracked(|s| *s);
            if id != 0 {
                run(&mail, &mail.record(id).clone());
            }
        })
        .child(label)
        // Last: what follows a tooltip styles its panel.
        .tooltip(tip.to_owned())
}
fn open_message(mail: &Mail, cx: &mut Context) -> View {
    // Another message reads from its top.
    let scrolled = cx.state(0_f32);
    let (top, selected) = (scrolled.clone(), mail.selected.clone());
    cx.retain(cx.runtime().effect(move || {
        selected.get();
        top.set(0.);
    }));
    let read_label = text_signal(field(mail, |r| {
        if r.unread.get() {
            "Mark as Read"
        } else {
            "Mark as Unread"
        }
        .to_owned()
    }));
    let star_label = text_signal(field(mail, |r| {
        if r.starred.get() { "Unstar" } else { "Star" }.to_owned()
    }));
    let spans = {
        let mail = mail.clone();
        rich_text_signal(move || {
            let Some(r) = mail.open_record() else {
                return vec![];
            };
            vec![
                text_span(r.m.from).font_weight(700),
                text_span(format!("  <{}>", r.m.email)).text_color(tok::TEXT_SECONDARY),
                text_span(format!("  ·  {}", r.m.date)).text_color(tok::TEXT_TERTIARY),
            ]
        })
        .text_wrap(true)
    };
    column()
        .flex_grow(1.)
        .pt(40.)
        .px(28.)
        .gap(12.)
        .child(
            row()
                .role(Role::Toolbar)
                .label("Message")
                .gap(8.)
                .flex_wrap()
                .child(action(
                    mail,
                    text("Reply"),
                    "Reply to the sender",
                    |_, _| {},
                    "",
                ))
                .child(action(
                    mail,
                    star_label,
                    "Flag it to find it again",
                    |_, r| {
                        r.starred.set(!r.starred.with_untracked(|s| *s));
                    },
                    "",
                ))
                .child(action(
                    mail,
                    read_label,
                    "Mark it read or unread",
                    |mail, r| mail.set_read(r, r.unread.with_untracked(|u| *u)),
                    "read",
                ))
                .child(action(
                    mail,
                    text("Archive"),
                    "Move it out of the inbox",
                    |_, _| {},
                    "",
                ))
                .child(action(
                    mail,
                    text("Delete"),
                    "Move it to the trash",
                    |_, _| {},
                    "",
                )),
        )
        .child(
            text_signal(field(mail, |r| r.m.subject.to_owned()))
                .id("subject")
                .heading(1)
                .text_size(20.)
                .font_weight(700)
                .text_wrap(true),
        )
        .child(spans)
        .child(div().h(1.).bg(tok::BORDER_SUBTLE))
        .child(
            scroll(scrolled)
                .flex_grow(1.)
                .flex_basis(0.)
                .w_full()
                .scrollbar(true)
                .child(
                    column()
                        .selectable(true)
                        .label("Message body")
                        .gap(12.)
                        .child(
                            text_signal(field(mail, |r| r.m.body.clone()))
                                .text_wrap(true)
                                .line_height(22.),
                        ),
                ),
        )
}
fn detail_pane(mail: &Mail) -> View {
    let (open, none) = (mail.clone(), mail.clone());
    let built = mail.clone();
    column()
        .label("Message")
        .flex_grow(1.)
        .h_full()
        .bg(tok::SURFACE_RAISED)
        // Built again only as whether a message is open changes, not which.
        .child(
            switch_or_none(
                move || open.selected.get() != 0,
                move |open, cx| {
                    Some(if open {
                        open_message(&built, cx)
                    } else {
                        div()
                    })
                },
            )
            .contents(),
        )
        .child(
            switch_or_none(
                move || none.selected.get() == 0,
                |empty, _| {
                    empty.then(|| {
                        column()
                            .flex_grow(1.)
                            .w_full()
                            .items_center()
                            .justify_center()
                            .child(text("No message selected").text_color(tok::TEXT_TERTIARY))
                    })
                },
            )
            .contents(),
        )
}

fn rust(bench: &str, count: usize, reps: usize) {
    let mut ui = Ui::new(1180., 760.);
    let services = zgx_gpu::TextServices::new();
    services.install(&mut ui.scene.borrow_mut());
    ui.scene.borrow_mut().fonts_replaced();
    // The system's appearance, as the app's settings start.
    zgx::theme::Themes::of(&ui.runtime).follow_system(Some(("zgx-dark", "zgx-light")));
    let records: Rc<Vec<Rc<Record>>> = Rc::new(
        sample(count)
            .into_iter()
            .map(|m| {
                Rc::new(Record {
                    unread: ui.signal(m.unread),
                    starred: ui.signal(m.starred),
                    mailbox: ui.signal(m.mailbox),
                    m,
                })
            })
            .collect(),
    );
    let counts: Vec<Signal<i64>> = BOXES
        .iter()
        .map(|b| {
            ui.signal(
                records
                    .iter()
                    .filter(|r| r.m.unread && r.m.mailbox == *b)
                    .count() as i64,
            )
        })
        .collect();
    let mail = Mail {
        records,
        shown: ui.signal(Rc::from([])),
        unread_counts: Rc::new(counts),
        mailbox: ui.signal("Inbox"),
        selected: ui.signal(0),
        query: ui.signal(String::new()),
        status: ui.signal(String::new()),
        density: ui.signal("comfortable"),
        rows: Rc::new(Rows {
            nodes: RefCell::default(),
            changed: ui.signal(0),
        }),
        rt: ui.runtime.clone(),
    };
    // The list's ids, again as the mailbox or the search changes.
    let filter = {
        let mail = mail.clone();
        ui.runtime.effect(move || {
            let (box_, query) = (mail.mailbox.get(), mail.query.get());
            let ids: Rc<[u64]> = mail
                .records
                .iter()
                .filter(|r| {
                    let here = match box_ {
                        "Starred" => r.starred.with_untracked(|s| *s),
                        _ => r.mailbox.with_untracked(|m| *m) == box_,
                    };
                    here && holds([r.m.subject, " ", r.m.from], &query)
                })
                .map(|r| r.m.id)
                .collect();
            mail.shown.set(ids);
        })
    };
    let offset = ui.signal(0_f32);
    let app = row()
        .w_full()
        .h_full()
        .text_color(tok::TEXT_PRIMARY)
        .child(
            row()
                .h_full()
                .flex_shrink(0.)
                .child(sidebar(&mail))
                .child(divider()),
        )
        .child(list_pane(&mail, offset.clone()))
        .child(divider())
        .child(detail_pane(&mail))
        .child(
            div()
                .absolute()
                .top(0.)
                .left(0.)
                .right(0.)
                .h(36.)
                .window_drag(),
        );
    let handle = ui.mount(app);
    for _ in 0..3 {
        ui.prepare_frame();
    }
    let find = |ui: &Ui, target: &str| driver::find(ui, &handle, target).expect(target);
    let click_row = |ui: &mut Ui, n: usize| {
        let list = find(ui, "messages");
        let row = driver::rows(&ui.scene.borrow(), list)[n - 1];
        let bounds = ui.scene.borrow().hit_bounds(row);
        ui.input.note_gesture();
        driver::click_at(ui, bounds);
    };
    let click = |ui: &mut Ui, target: &str| {
        let node = find(ui, target);
        let bounds = ui.scene.borrow().hit_bounds(node);
        ui.input.note_gesture();
        driver::click_at(ui, bounds);
    };
    if bench == "read" {
        click_row(&mut ui, 1);
        ui.prepare_frame();
        assert_ne!(
            mail.selected.with_untracked(|s| *s),
            0,
            "a click opens a message"
        );
    }
    let start = instructions();
    for k in 0..reps + 2 {
        match bench {
            "open" => click_row(&mut ui, k % 2 + 1),
            "search" if k % 2 == 0 => {
                click(&mut ui, "search");
                ui.dispatch(InputEvent::Text("r".into()));
            }
            "search" => driver::press(&mut ui, Key::Backspace, Modifiers::default()),
            "read" => click(&mut ui, "read"),
            "scroll" => {
                offset.set(offset.get() + 720.);
            }
            _ => panic!("BENCH is open, search, read or scroll, not {bench}"),
        }
        ui.prepare_frame();
    }
    let each = (instructions() - start) / (reps as u64 + 2);
    drop(filter);
    eprintln!(
        "mail rust {bench}: {} interactions, {} messages shown, {each} instructions each",
        reps + 2,
        mail.shown.with_untracked(|s| s.len())
    );
}

fn luau(bench: &str, reps: usize) {
    use zgx_script::{ScriptHost, testing::TestApp};
    let mut app = TestApp::with_desktop(|runtime| ScriptHost::new(runtime, APP));
    let services = zgx_gpu::TextServices::new();
    services.install(&mut app.ui.scene.borrow_mut());
    app.ui.scene.borrow_mut().fonts_replaced();
    app.ui.scene.borrow_mut().resize(1180., 760.);
    app.frames(3);
    assert_eq!(app.error(), None);
    if bench == "read" {
        app.click_row("messages", 1);
        app.frame();
    }
    let start = instructions();
    for k in 0..reps + 2 {
        match bench {
            "open" => app.click_row("messages", k % 2 + 1),
            "search" if k % 2 == 0 => app.type_text("search", "r"),
            "search" => app.key(Key::Backspace),
            "read" => app.click("read"),
            "scroll" => app.scroll("messages", 720.),
            _ => panic!("BENCH is open, search, read or scroll, not {bench}"),
        }
        app.frame();
    }
    let each = (instructions() - start) / (reps as u64 + 2);
    assert_eq!(app.error(), None);
    eprintln!(
        "mail luau {bench}: {} interactions, {each} instructions each",
        reps + 2
    );
}

/// Instructions this process has retired (macOS; 0 elsewhere): what the
/// interactions cost, apart from starting up.
fn instructions() -> u64 {
    #[cfg(target_os = "macos")]
    {
        // SAFETY: an `rusage_info_v4` to write, of this process.
        let mut info: libc::rusage_info_v4 = unsafe { std::mem::zeroed() };
        let at = (&raw mut info).cast();
        // SAFETY: as above.
        if unsafe { libc::proc_pid_rusage(libc::getpid(), libc::RUSAGE_INFO_V4, at) } == 0 {
            return info.ri_instructions;
        }
    }
    0
}

fn main() {
    let env = |name: &str, default: usize| {
        std::env::var(name)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(default)
    };
    let bench = std::env::var("BENCH").unwrap_or_else(|_| "open".into());
    let reps = env("REPS", 20);
    match std::env::var("ARM").as_deref() {
        Ok("luau") => luau(&bench, reps),
        _ => rust(&bench, env("MESSAGES", 4000), reps),
    }
}
