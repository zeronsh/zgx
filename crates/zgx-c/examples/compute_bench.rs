//! A handler that computes, clicked over and over: what a click costs when
//! its handler is real work, written in Rust or in Luau here, and in Odin by
//! `bindings/odin/examples/compute_bench` (the same algorithm, interface and
//! clicks). Each click counts the primes below 20,000 (by trial division) and
//! sets a state to that plus the clicks so far, then lays out the text
//! showing it.
//!
//!   ARM=rust|luau CLICKS=200 [BELOW=20000] cargo run --release -p zgx-c --example compute_bench
//!
//! Instructions a click: counted at two CLICKS, the difference over theirs.
//! `BELOW=2` leaves the click's own path: the event, the handler's call, the
//! state set and the text laid out again.
use std::cell::Cell;
use std::rc::Rc;
use zgx::compose::{button, column, text, text_signal};
use zgx_c::*;

fn primes(below: i64) -> i64 {
    let mut found = 0;
    for n in 2..below {
        let mut d = 2;
        let mut prime = true;
        while d * d <= n {
            if n % d == 0 {
                prime = false;
                break;
            }
            d += 1;
        }
        found += i64::from(prime);
    }
    found
}

const LUAU: &str = r#"local found = ui.state("found", 0)
local clicks = 0
local start = BELOW
local function primes(below)
    local n = 0
    for i = 2, below - 1 do
        local d = 2
        local prime = true
        while d * d <= i do
            if i % d == 0 then
                prime = false
                break
            end
            d += 1
        end
        if prime then
            n += 1
        end
    end
    return n
end
return ui.column {
    ui.text { "Primes: {found}" },
    ui.button {
        on_click = function()
            clicks += 1
            found:set(primes(start) + clicks)
        end,
        "Run",
    },
}"#;

fn main() {
    let arm = std::env::var("ARM").unwrap_or_else(|_| "rust".into());
    let clicks: usize = std::env::var("CLICKS")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(200);
    let h = zgx_headless_new(400., 300.);
    // SAFETY: live until freed below.
    let runtime = unsafe { &*zgx_headless_runtime(h) };
    let below: i64 = std::env::var("BELOW")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(20_000);
    let mut host = None;
    let view = match arm.as_str() {
        "rust" => {
            let found = runtime.signal(0i64);
            let shown = found.clone();
            let count = Rc::new(Cell::new(0));
            column()
                .child(text_signal(move || format!("Primes: {}", shown.get())))
                .child(button().child(text("Run")).on_click(move || {
                    count.set(count.get() + 1);
                    found.set(primes(below) + count.get());
                }))
        }
        "luau" => {
            let script = zgx_script::ScriptHost::inline(
                runtime,
                "compute",
                LUAU.replace("BELOW", &below.to_string()),
            );
            script.reload().expect("the script loads");
            let view = script.view();
            host = Some(script);
            view
        }
        other => panic!("ARM {other}: rust or luau"),
    };
    // SAFETY: live; a view boxed as `zgx_view_build` boxes it.
    unsafe { zgx_headless_mount(h, Box::into_raw(Box::new(view))) };
    let run = "Run";
    for _ in 0..clicks {
        // SAFETY: live.
        assert!(unsafe { zgx_headless_click_text(h, run.as_ptr(), run.len()) });
    }
    let expect = format!("Primes: {}", primes(below) + clicks as i64);
    // SAFETY: live.
    assert!(
        unsafe { zgx_headless_has_text(h, expect.as_ptr(), expect.len()) },
        "{expect}"
    );
    println!("{arm} {clicks} clicks: {expect}");
    drop(host);
    // SAFETY: made above, freed once.
    unsafe { zgx_headless_free(h) };
}
