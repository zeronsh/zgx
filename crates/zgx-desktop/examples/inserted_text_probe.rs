//! What an input method inserts on macOS with nothing composed, by AppKit
//! events posted to this process's own window (the user's keyboard, input
//! sources and pasteboard are never used). In place of a real input method,
//! `-interpretKeyEvents:` makes the calls Pinyin makes of the view:
//!
//! - `PLAIN`: a key no input method touches types its own character.
//! - `STOP`, `DIGIT_STOP`, `ELLIPSIS`: the text inserted for a key ("。" and
//!   "." for the "." key, "……" for Shift-6) is what the key types.
//! - `REPLACED`: text over a replacement range corrects the text there.
//! - `COMPOSED`: a commit and the punctuation of the key that made it.
//! - `ENDED`: text inserted by the key that emptied a composition.
//! - `NO_KEY`: text inserted outside a key press (the Character Viewer).
//!
//! `scripts/macos_inserted_text_probe.py` runs it and checks the lines.
use zgx::compose::prelude::*;
use zgx_desktop::{Application, WindowOptions};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    Application::new()
        .window(WindowOptions {
            title: "InsertedText".into(),
            width: 420.,
            height: 220.,
            ..Default::default()
        })
        .run(|cx| {
            let value = cx.ui.signal(String::new());
            cx.render(
                column().p(20.).child(
                    text_area("Notes", value.clone())
                        .id("notes")
                        .w(360.)
                        .h(120.),
                ),
            );
            #[cfg(target_os = "macos")]
            {
                let ui = cx.ui.downgrade();
                cx.tasks.spawn(async move {
                    let ok = macos::run(ui, value).await;
                    std::process::exit(i32::from(!ok));
                });
            }
            #[cfg(not(target_os = "macos"))]
            let _ = value;
        })
}

#[cfg(target_os = "macos")]
mod macos {
    use objc2::{
        MainThreadMarker, msg_send,
        rc::Retained,
        runtime::{AnyObject, Imp, Sel},
        sel,
    };
    use objc2_app_kit::{
        NSApplication, NSEvent, NSEventModifierFlags, NSEventType, NSWindow, NSWindowDelegate,
    };
    use objc2_foundation::{NSNotification, NSPoint, NSRange, NSString};
    use std::{cell::RefCell, sync::OnceLock, time::Duration};
    use zgx::reactive::Signal;
    use zgx_gpu::present_log::now_ns;

    #[derive(Clone)]
    enum Call {
        Mark(&'static str),
        Insert(&'static str, NSRange),
    }
    const NOWHERE: NSRange = NSRange {
        location: isize::MAX as usize,
        length: 0,
    };
    type Interpret = unsafe extern "C-unwind" fn(&AnyObject, Sel, *mut AnyObject);

    thread_local! {
        /// The calls the next key press makes, in place of AppKit's.
        static NEXT: RefCell<Option<Vec<Call>>> = const { RefCell::new(None) };
    }
    static APPKIT: OnceLock<Interpret> = OnceLock::new();

    fn call(view: &AnyObject, call: Call) {
        // SAFETY: the view is winit's, an NSTextInputClient; the arguments
        // are the protocol methods' (an NSString, NSRanges).
        unsafe {
            match call {
                Call::Mark(text) => {
                    let text = NSString::from_str(text);
                    let selected = NSRange::new(text.length(), 0);
                    let _: () = msg_send![view, setMarkedText: &*text, selectedRange: selected, replacementRange: NOWHERE];
                }
                Call::Insert(text, range) => {
                    let text = NSString::from_str(text);
                    let _: () = msg_send![view, insertText: &*text, replacementRange: range];
                }
            }
        }
    }
    unsafe extern "C-unwind" fn interpret(view: &AnyObject, cmd: Sel, events: *mut AnyObject) {
        match NEXT.with(|next| next.borrow_mut().take()) {
            Some(calls) => calls.into_iter().for_each(|c| call(view, c)),
            // SAFETY: AppKit's own implementation, its own arguments.
            None => unsafe { APPKIT.get().unwrap()(view, cmd, events) },
        }
    }

    async fn sleep(ms: u64) {
        zgx::timer::sleep(Duration::from_millis(ms)).await;
    }
    fn view(window: &NSWindow) -> Retained<AnyObject> {
        window.firstResponder().unwrap().into()
    }
    fn mouse(window: &NSWindow, kind: NSEventType) {
        let height = window.contentView().unwrap().frame().size.height;
        let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            kind,
            NSPoint::new(60., height - 34.),
            NSEventModifierFlags::empty(),
            now_ns() as f64 / 1e9,
            window.windowNumber(),
            None,
            0,
            1,
            if kind == NSEventType::LeftMouseUp { 0. } else { 1. },
        )
        .unwrap();
        window.sendEvent(&event);
    }
    fn key(window: &NSWindow, code: u16, characters: &str) {
        for kind in [NSEventType::KeyDown, NSEventType::KeyUp] {
            let characters = NSString::from_str(characters);
            let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
                kind,
                NSPoint::new(0., 0.),
                NSEventModifierFlags::empty(),
                now_ns() as f64 / 1e9,
                window.windowNumber(),
                None,
                &characters,
                &characters,
                false,
                code,
            )
            .unwrap();
            window.sendEvent(&event);
        }
    }

    pub async fn run(ui: zgx::widgets::WeakUi, value: Signal<String>) -> bool {
        sleep(1500).await;
        let mtm = MainThreadMarker::new().unwrap();
        let window = NSApplication::sharedApplication(mtm)
            .windows()
            .iter()
            .find(|w| w.isVisible() && w.title().to_string() == "InsertedText")
            .unwrap();
        mouse(&window, NSEventType::LeftMouseDown);
        sleep(60).await;
        mouse(&window, NSEventType::LeftMouseUp);
        sleep(200).await;
        // An input method is asked only in a key window, which a locked
        // screen or an app behind another's has none of: the view's window
        // is told it is key, and no focus is taken from anyone.
        if !window.isKeyWindow() {
            let delegate = window.delegate().unwrap();
            // SAFETY: the notification's object is the window it is about.
            let told = unsafe {
                NSNotification::notificationWithName_object(
                    &NSString::from_str("NSWindowDidBecomeKeyNotification"),
                    Some(&window),
                )
            };
            delegate.windowDidBecomeKey(&told);
            sleep(200).await;
        }
        println!(
            "FOCUS {}",
            ui.upgrade().is_some_and(|ui| ui.focused_editor().is_some())
        );

        let method = view(&window)
            .class()
            .instance_method(sel!(interpretKeyEvents:))
            .unwrap();
        // SAFETY: `interpret` has the method's signature, and hands on what
        // it does not answer itself.
        unsafe {
            let new: Imp = std::mem::transmute::<Interpret, Imp>(interpret);
            let old = method.set_implementation(new);
            let _ = APPKIT.set(std::mem::transmute::<Imp, Interpret>(old));
        }

        let at = |a, n| NSRange::new(a, n);
        let insert = |text| Call::Insert(text, NOWHERE);
        // A name, the text before, the presses (key code, its character,
        // the input method's calls; none, AppKit's own), and the text after.
        type Press = (u16, &'static str, Option<Vec<Call>>);
        let cases: Vec<(&str, &str, Vec<Press>, &str)> = vec![
            ("PLAIN", "", vec![(7, "x", None)], "x"),
            ("STOP", "", vec![(47, ".", Some(vec![insert("。")]))], "。"),
            (
                "DIGIT_STOP",
                "1",
                vec![(47, ".", Some(vec![insert(".")]))],
                "1.",
            ),
            (
                "ELLIPSIS",
                "",
                vec![(22, "^", Some(vec![insert("……")]))],
                "……",
            ),
            (
                "REPLACED",
                "1.",
                vec![(47, ".", Some(vec![Call::Insert("。", at(1, 1))]))],
                "1。",
            ),
            (
                "COMPOSED",
                "",
                vec![
                    (45, "n", Some(vec![Call::Mark("n")])),
                    (47, ".", Some(vec![insert("你"), insert("。")])),
                ],
                "你。",
            ),
            (
                "ENDED",
                "",
                vec![
                    (45, "n", Some(vec![Call::Mark("n")])),
                    (47, ".", Some(vec![Call::Mark(""), insert("。")])),
                ],
                "。",
            ),
        ];
        let mut ok = true;
        let mut check = |name: &str, want: &str, got: String| {
            ok &= got == want;
            println!(
                "{} {name} want={want:?} got={got:?}",
                if got == want { "ok  " } else { "FAIL" }
            );
        };
        for (name, before, presses, want) in cases {
            let mut asked = true;
            value.set(before.to_owned());
            sleep(120).await;
            // The caret to the end of the text set.
            for _ in 0..before.encode_utf16().count() {
                key(&window, 124, "\u{F703}");
            }
            sleep(80).await;
            for (code, characters, calls) in presses {
                NEXT.with(|next| *next.borrow_mut() = calls);
                key(&window, code, characters);
                asked &= NEXT.with(|next| next.borrow_mut().take()).is_none();
                sleep(80).await;
            }
            if !asked {
                println!("     {name}: the input method was not asked");
            }
            check(name, want, value.get());
        }
        value.set(String::new());
        sleep(120).await;
        call(&view(&window), insert("😀"));
        sleep(120).await;
        check("NO_KEY", "😀", value.get());
        println!("{}", if ok { "PASSED" } else { "FAILED" });
        ok
    }
}
