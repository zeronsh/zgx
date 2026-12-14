//! Text fields and controls as a GTK window has them, for the Linux
//! accessibility probe that reads both through AT-SPI and Orca
//! (`scripts/atspi_text_smoke.py`). Each field's text prints as it changes
//! (`FIELD …`). Beside them a list of rows and a scrolled area, as a
//! GtkListView and a GtkScrolledWindow (`scripts/atspi_text_survey.py`).
//! Run: cargo run -p zgx-desktop --example atspi_text
use std::time::Duration;
use zgx::{compose::prelude::*, rich_text::Decoration, semantics::Role};
use zgx_components::{
    ComboItem, ComboboxOptions, SelectOption, StepperOptions, combobox, prelude::*,
};
use zgx_desktop::{Application, WindowOptions};

const ENTRY: &str = "Hello world. Second sentence here.";
const TEXT_VIEW: &str =
    "First line of text.\nSecond line, which is a little longer than the first.\nThird.";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let smoke = std::env::args().any(|arg| arg == "--smoke-test");
    Application::new()
        .window(WindowOptions {
            title: "zgx text survey".into(),
            width: 900.,
            height: 720.,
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
            let root = cx.render(
                row()
                    .w_full()
                    .h_full()
                    .child(controls)
                    .child(column().p(16.).gap(16.).child(list).child(scrolled)),
            );
            cx.ui.bind(root.node(), move || {
                println!(
                    "FIELD entry={:?} view={:?} password={:?} combo={:?}",
                    printed.0.get(),
                    printed.1.get(),
                    printed.2.get(),
                    printed.3.get()
                );
            });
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
