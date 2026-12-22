//! Text fields and controls as a GTK window has them, for the Linux
//! accessibility probe that reads both through AT-SPI and Orca
//! (`scripts/atspi_text_smoke.py`). Each field's text prints as it changes
//! (`FIELD …`). Beside them a list of rows and a scrolled area, as a
//! GtkListView and a GtkScrolledWindow (`scripts/atspi_text_survey.py`),
//! a list to type into and remove rows from, and one choosing several rows.
//! In a third column a tree, a strip of tabs and, off macOS, the app's menu
//! bar above them all, as each platform's own (`windows_uia_survey.py`,
//! `macos_ax_survey.py`, `atspi_text_survey.py` walk their keys).
//! Run: cargo run -p zgx-desktop --example atspi_text
use std::time::Duration;
use zgx::{compose::prelude::*, rich_text::Decoration, semantics::Role};
use zgx_components::{
    ComboItem, ComboboxOptions, SelectOption, StepperOptions, Tab, TabsOptions, TreeChildren,
    TreeItem, combobox, prelude::*,
};
use zgx_desktop::{AppMenu, AppMenuEntry, Application, WindowOptions};

const ENTRY: &str = "Hello world. Second sentence here.";
/// The rows of the lists typed into and chosen from by several: names whose
/// first letters repeat, for type-ahead's search.
const FRUITS: [&str; 30] = [
    "Apple",
    "Apricot",
    "Avocado",
    "Banana",
    "Blackberry",
    "Blueberry",
    "Cherry",
    "Coconut",
    "Cranberry",
    "Date",
    "Dragonfruit",
    "Elderberry",
    "Fig",
    "Grape",
    "Guava",
    "Kiwi",
    "Lemon",
    "Lime",
    "Mango",
    "Melon",
    "Nectarine",
    "Orange",
    "Papaya",
    "Peach",
    "Pear",
    "Plum",
    "Quince",
    "Raspberry",
    "Strawberry",
    "Watermelon",
];
const TEXT_VIEW: &str =
    "First line of text.\nSecond line, which is a little longer than the first.\nThird.";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let smoke = std::env::args().any(|arg| arg == "--smoke-test");
    // The menus every survey's reference has: File (New, Open, Recent with
    // two) and Edit (Undo, Redo).
    let menus = vec![
        AppMenu::new(
            "File",
            [
                AppMenuEntry::item("New", "new"),
                AppMenuEntry::item("Open", "open"),
                AppMenuEntry::Submenu(AppMenu::new(
                    "Recent",
                    [
                        AppMenuEntry::item("First", "first"),
                        AppMenuEntry::item("Second", "second"),
                    ],
                )),
            ],
        ),
        AppMenu::new(
            "Edit",
            [
                AppMenuEntry::item("Undo", "undo"),
                AppMenuEntry::item("Redo", "redo"),
            ],
        ),
    ];
    Application::new()
        .menus(menus)?
        .window(WindowOptions {
            title: "zgx text survey".into(),
            width: 1000.,
            height: 760.,
            ..Default::default()
        })
        .run(move |cx| {
            let entry = cx.ui.signal(ENTRY.to_owned());
            let view = cx.ui.signal(TEXT_VIEW.to_owned());
            let password = cx.ui.signal("secret".to_owned());
            let checked = cx.ui.signal(false);
            let scale = cx.ui.signal(40_f32);
            let spin = cx.ui.signal(3_f64);
            let choice = cx.ui.signal(1_u8);
            let tab = cx.ui.signal(0_u8);
            let fruit = cx.ui.signal("apple".to_owned());
            let progress_value = cx.ui.signal(0.5_f32);
            let typed = cx.ui.signal("Os".to_owned());
            let city = cx.ui.signal(None);
            let cities = cx.ui.signal(vec![ComboItem::new("oslo", "Oslo")]);
            let printed = (entry.clone(), view.clone(), password.clone(), typed.clone());
            let (list_offset, scrolled_offset) = (cx.ui.signal(0_f32), cx.ui.signal(0_f32));
            let row_chosen = cx.ui.signal(0_usize);
            let fruits = cx.ui.signal(FRUITS.to_vec());
            let (fruit_offset, fruit_chosen) = (cx.ui.signal(0_f32), cx.ui.signal(""));
            let multi_selection = cx.ui.signal(zgx_components::GridSelection::default());
            let (tree_open, tree_chosen) = (cx.ui.signal(Vec::new()), cx.ui.signal(None));
            let strip = cx.ui.signal(vec![
                Tab::new("alpha", "Alpha"),
                Tab::new("beta", "Beta"),
                Tab::new("gamma", "Gamma"),
            ]);
            let strip_chosen = cx.ui.signal("alpha".to_owned());
            cx.on_menu_action(|action| println!("MENU {}", action.0));
            let controls = column()
                .w(460.)
                .h_full()
                .p(16.)
                .gap(8.)
                .text_size(16.)
                .child(text("Survey").heading(1))
                .child(
                    rich_text()
                        .child(text_span("Plain "))
                        .child(text_span("bold").font_bold())
                        .child(text_span(" and "))
                        .child(text_span("struck").strikethrough(Decoration::new(1.)))
                        .child(text_span(" end")),
                )
                .child(
                    text_input("Survey entry", entry)
                        .w(420.)
                        .h(36.)
                        .p(6.)
                        .on_event(|cx| entered(cx, "entry")),
                )
                .child(text_area("Survey text view", view).w(420.).h(96.).p(6.))
                .child(
                    text_input("Survey password", password)
                        .secure(true)
                        .w(420.)
                        .h(36.)
                        .p(6.)
                        .on_event(|cx| entered(cx, "password")),
                )
                .child(
                    button()
                        .h(32.)
                        .child("Survey button")
                        .on_click(|| println!("FIELD button clicked")),
                )
                .child(checkbox("Survey check", checked))
                .child(slider("Survey scale", scale, 0. ..=100.).w(300.))
                .child(stepper(
                    "Survey spin",
                    spin,
                    StepperOptions {
                        min: 0.,
                        max: 10.,
                        step: 1.,
                        decimals: 0,
                    },
                ))
                .child(
                    radio_group("Survey choice")
                        .child(radio("One", choice.clone(), 1))
                        .child(radio("Two", choice, 2)),
                )
                .child({
                    // Each tab controls its page (`aria-controls`), as
                    // a GtkNotebook's tab does: the page that shows.
                    let pages = [(0, "Tab one", "page-1"), (1, "Tab two", "page-2")];
                    let shown = tab.clone();
                    column()
                        .gap(4.)
                        .child(
                            row()
                                .gap(4.)
                                .role(Role::TabList)
                                .accessible_label("Survey tabs")
                                .children(pages.map(|(index, name, page)| {
                                    let (shown, chosen) = (tab.clone(), tab.clone());
                                    button()
                                        .h(28.)
                                        .role(Role::Tab)
                                        .selected_when(move || shown.get() == index)
                                        .controls([page])
                                        .on_click(move || {
                                            chosen.set(index);
                                        })
                                        .child(name)
                                })),
                        )
                        .child_when(
                            move || Some(shown.get()),
                            move |index, _| {
                                let (_, name, page) = pages[usize::from(index)];
                                column()
                                    .id(page)
                                    .role(Role::TabPanel)
                                    .accessible_label(format!("Page {}", index + 1))
                                    .child(format!("{name} page"))
                            },
                        )
                })
                .child(select(
                    "Survey drop down",
                    fruit,
                    vec![
                        SelectOption::new("apple", "Apple"),
                        SelectOption::new("pear", "Pear"),
                    ],
                    "Fruit",
                ))
                .child(combobox(
                    "Survey combo",
                    typed,
                    city,
                    cities,
                    ComboboxOptions::default(),
                ))
                .child(progress("Survey progress", progress_value).w(300.));
            // A list of rows as a GtkListView with a single selection has
            // them: the arrows move through the rows, the one reached chosen.
            let list = virtual_list(
                list_offset,
                28.,
                2,
                || 30,
                |index| index,
                move |index, _, _| {
                    let (shown, chosen) = (row_chosen.clone(), row_chosen.clone());
                    let at = index.get();
                    div()
                        .h(28.)
                        .px(8.)
                        .role(Role::ListItem)
                        .focusable(true)
                        .selected_when(move || shown.get() == at)
                        .on_event(move |cx| {
                            if matches!(cx.event, zgx::input::InputEvent::Focus) {
                                chosen.set(at);
                            }
                        })
                        .child(format!("Row {}", at + 1))
                },
            )
            .keyboard_navigation(true)
            .accessible_label("Survey list")
            .w(200.)
            .h(168.);
            let scrolled = scroll(scrolled_offset)
                .accessible_label("Survey scrolled")
                .w(200.)
                .h(120.)
                .children((1..=12).map(|line| text(format!("Line {line}"))));
            // A list of names to type into and take rows from: type-ahead
            // finds a row by its first letters, Delete removes the row.
            let (count, named) = (fruits.clone(), fruits.clone());
            let fruit_list = virtual_list(
                fruit_offset,
                28.,
                2,
                move || count.with(Vec::len),
                move |index| named.with(|f| f[index]),
                move |_, name, _| {
                    let (shown, chosen, fruits) =
                        (fruit_chosen.clone(), fruit_chosen.clone(), fruits.clone());
                    div()
                        .h(28.)
                        .px(8.)
                        .role(Role::ListItem)
                        .accessible_label(name)
                        .focusable(true)
                        .selected_when(move || shown.get() == name)
                        .on_event(move |cx| match &cx.event {
                            zgx::input::InputEvent::Focus => {
                                chosen.set(name);
                            }
                            zgx::input::InputEvent::KeyDown {
                                key: zgx::input::Key::Delete,
                                ..
                            } => {
                                fruits.update(|f| f.retain(|n| *n != name));
                                println!("REMOVED {name}");
                            }
                            _ => {}
                        })
                        .child(name)
                },
            )
            .keyboard_navigation(true)
            .accessible_label("Survey fruits")
            .w(200.)
            .h(168.);
            // Rows chosen several at a time: Shift extends, Control (Command)
            // adds.
            let multi = zgx_components::data_grid(
                "Survey multi",
                cx.ui.signal(vec![zgx_components::GridColumn::new(
                    "fruit", "Fruit", 180.,
                )]),
                cx.ui.signal(None),
                cx.ui.signal(None),
                zgx_components::GridSource::new(|| FRUITS.len(), |row, _| FRUITS[row].to_owned())
                    .selection(multi_selection),
            )
            .w(200.)
            .h(168.);
            // A tree as each platform's own shows one: two branches, closed,
            // and a leaf.
            let tree = zgx_components::tree(
                "Survey tree",
                |parent| {
                    TreeChildren::Ready(match parent {
                        None => vec![
                            TreeItem::parent("fruits", "Fruits"),
                            TreeItem::parent("vegetables", "Vegetables"),
                            TreeItem::leaf("grains", "Grains"),
                        ],
                        Some("fruits") => vec![
                            TreeItem::leaf("lychee", "Lychee"),
                            TreeItem::leaf("persimmon", "Persimmon"),
                        ],
                        Some("vegetables") => vec![
                            TreeItem::leaf("carrot", "Carrot"),
                            TreeItem::leaf("leek", "Leek"),
                        ],
                        Some(_) => Vec::new(),
                    })
                },
                tree_open,
                tree_chosen,
                |id| println!("TREE activated {id}"),
            )
            .w(200.)
            .h(168.);
            let tab_strip = zgx_components::tabs(
                "Survey tab strip",
                strip,
                strip_chosen,
                TabsOptions::default(),
                |id, _| column().child(format!("{id} page")),
            )
            .w(200.)
            .h(80.);
            let columns = row()
                .w_full()
                .grow()
                .child(controls)
                .child(
                    column()
                        .p(16.)
                        .gap(16.)
                        .child(list)
                        .child(scrolled)
                        .child(fruit_list)
                        .child(multi),
                )
                .child(column().p(16.).gap(16.).child(tree).child(tab_strip));
            let menu_bar = (!zgx_desktop::has_native_app_menu()).then(|| cx.app_menu_bar());
            let root = cx.render(column().w_full().h_full().children(menu_bar).child(columns));
            cx.ui.bind(root.node(), move || {
                println!(
                    "FIELD entry={:?} view={:?} password={:?} combo={:?}",
                    printed.0.get(),
                    printed.1.get(),
                    printed.2.get(),
                    printed.3.get()
                );
            });
            // Each key as the window has it, for the survey's log.
            let keys = cx.ui.input.listen(root.node(), |cx| {
                if cx.phase == zgx::input::EventPhase::Capture
                    && let zgx::input::InputEvent::KeyDown { key, modifiers, .. } = &cx.event
                {
                    println!("KEY {key:?} {modifiers:?}");
                }
            });
            std::mem::forget(keys);
            if smoke {
                let window = cx.window.clone();
                cx.tasks.spawn(async move {
                    zgx::timer::sleep(Duration::from_secs(240)).await;
                    window.close();
                });
            }
        })
}

/// Return in a one-line field, as its AT-SPI "activate" does.
fn entered(cx: &mut zgx::input::EventContext, field: &str) {
    if let zgx::input::InputEvent::KeyDown {
        key: zgx::input::Key::Enter,
        ..
    } = cx.event
    {
        println!("FIELD activated {field}");
    }
}
