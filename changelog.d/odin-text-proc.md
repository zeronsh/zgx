---
section: added
---
- **Odin texts worked out by a proc: `ui.reactive_text(f)` and `ui.computed` returning a string** (Odin; C's `zgx_computed_str_new`, and a `FN` part on a text's `TEXT`): what one state can't carry, a record's field, a number written as the app writes it or several states joined, is a text's part (`ui.text({ui.reactive_text(subject_of, mail)})`, a span's too) asked again as the states it reads change, as Luau's `ui.text { function() … end }` and Rust's `text_signal(move || …)` are. It lives with its text, so a list row's goes as the row does, with nothing to release. `ui.computed(proc() -> string {…})` is a `Str` state of the same, telling what reads it only when the text changed. What the proc puts in `context.temp_allocator` is let go as it returns.
