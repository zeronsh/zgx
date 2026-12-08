//! The composed example in Rust alone: a view of three empty points, and
//! two Rust owners that fill them, add to each other's parts, wrap and
//! filter them. The example (`examples/composed_rust.rs`) and its test
//! (`tests/composed_rust.rs`) build it here.
use zgx::{compose::prelude::*, reactive::Signal};
use zgx_script::{Composition, Owner, Placement, Value, point};

/// The regions: what the owners agree on, and all the app makes.
pub fn shell() -> View {
    column()
        .child(point("#toolbar", || row().gap(8.).p(12.)))
        .child(point("#main", || column().gap(8.).p(16.)))
        .child(point("#status", || row().p(6.)))
}

/// The counter's owner: a title, a button counting into `count`, and what
/// it counted.
pub fn counter(composition: &Composition, count: Signal<i64>) -> Owner {
    let owner = composition.owner("counter");
    composition
        .contribute(owner, "#toolbar", Placement::Prepend, 0, || {
            point("#title", || text("Composed"))
        })
        .expect("a selector");
    let clicks = count.clone();
    composition
        .contribute(owner, "#main", Placement::Append, 0, move || {
            let clicks = clicks.clone();
            point("#more", move || {
                button()
                    .on_click(move || {
                        clicks.set(clicks.get() + 1);
                    })
                    .child(text("More"))
            })
        })
        .expect("a selector");
    composition
        .contribute(owner, "#main", Placement::Append, 0, move || {
            let count = count.clone();
            text_signal(move || format!("Clicked {} times", count.get()))
        })
        .expect("a selector");
    owner
}

/// The guard's owner: the main region in a card, the title's text, and the
/// counter's clicks let through only while `counting` holds.
pub fn guard(composition: &Composition, counting: Signal<bool>) -> Owner {
    let owner = composition.owner("guard");
    composition
        .contribute(owner, "#main", Placement::Wrap, 0, |el: View| {
            column()
                .p(8.)
                .rounded(8.)
                .border(1.)
                .child(text("Card"))
                .child(el)
        })
        .expect("a selector");
    composition
        .filter(owner, "#title", "text", 0, |text| match text {
            Value::Str(text) => Value::Str(format!("{text} app").into()),
            other => other,
        })
        .expect("text is filtered");
    composition
        .filter(owner, "#more", "on_click", 0, move |args| {
            match counting.get() {
                true => args,
                false => Value::Nil,
            }
        })
        .expect("a handler is filtered");
    owner
}
