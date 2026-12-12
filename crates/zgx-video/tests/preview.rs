//! A composition previewed live (`Preview`), as a page shows one: its
//! script and sounds held in memory, its frame the view's own, no frame
//! drawn.
use serde_json::json;
use std::rc::Rc;
use zgx::scene::NodeKind;
use zgx::widgets::Ui;
use zgx_video::preview::Event;
use zgx_video::{Preview, Script, compositions_of};

const SCRIPT: &str = r##"
local video = require("@video")
return video.compositions { video.composition {
    id = "Bar", w = 100, h = 50, fps = 30, duration = 60,
    render = function()
        local f = video.frame()
        local tone = video.audio_data("sounds/tone.wav")
        return ui.div { w_full = true, h_full = true, bg = "#000000",
            ui.div { h = 20, w = function() return f:get() end, bg = "#00ff00" },
            ui.text { function() return string.format("at %d, %.2f s", f:get(), tone.seconds) end } }
    end,
} }
"##;

/// Half a second of silence, as a 16-bit mono WAV at 8 kHz.
fn tone() -> Vec<u8> {
    let samples = 4000u32;
    let mut wav = b"RIFF".to_vec();
    wav.extend((36 + samples * 2).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend(1u16.to_le_bytes());
    wav.extend(1u16.to_le_bytes());
    wav.extend(8000u32.to_le_bytes());
    wav.extend(16000u32.to_le_bytes());
    wav.extend(2u16.to_le_bytes());
    wav.extend(16u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend((samples * 2).to_le_bytes());
    wav.extend(vec![0; samples as usize * 2]);
    wav
}

fn script() -> Script {
    Script::Files {
        root: "/app/video".into(),
        files: Rc::from(vec![
            ("video.luau".to_owned(), SCRIPT.as_bytes().to_vec()),
            ("sounds/tone.wav".to_owned(), tone()),
        ]),
        entry: String::new(),
    }
}

fn texts(ui: &Ui) -> Vec<String> {
    let scene = ui.scene.borrow();
    let mut out = Vec::new();
    let mut stack = vec![scene.root()];
    while let Some(at) = stack.pop() {
        if let NodeKind::Text { text, .. } = scene.kind(at) {
            out.push(text.to_string());
        }
        stack.extend(scene.children(at).iter().rev().copied());
    }
    out
}

/// The bar's width (the one box 20 points high), as laid out: the frame's,
/// in the composition's points.
fn bar(ui: &Ui) -> Option<f32> {
    let scene = ui.scene.borrow();
    let mut stack = vec![scene.root()];
    while let Some(at) = stack.pop() {
        let bounds = scene.bounds(at);
        if !matches!(scene.kind(at), NodeKind::Text { .. }) && bounds.height == 20. {
            return Some(bounds.width);
        }
        stack.extend(scene.children(at).iter().rev().copied());
    }
    None
}
/// Whether a box `width` by `height` is laid out: what holds the preview.
fn boxed(ui: &Ui, width: f32, height: f32) -> bool {
    let scene = ui.scene.borrow();
    let mut stack = vec![scene.root()];
    while let Some(at) = stack.pop() {
        let bounds = scene.bounds(at);
        if bounds.width == width && bounds.height == height {
            return true;
        }
        stack.extend(scene.children(at).iter().copied());
    }
    false
}

#[test]
fn a_scripts_files_in_memory_list_its_compositions() {
    let list = compositions_of(&script(), None, &json!({})).unwrap();
    let ids: Vec<_> = list
        .iter()
        .map(|c| (c.id.as_str(), c.width, c.duration))
        .collect();
    assert_eq!(ids, [("Bar", 100., 60)]);
    let none = Script::Files {
        root: "/app".into(),
        files: Rc::from(vec![]),
        entry: String::new(),
    };
    let why = compositions_of(&none, None, &json!({})).unwrap_err();
    assert!(why.contains("no video.luau"), "{why}");
}

/// A file a script names is found among its files however its path is
/// joined: with `\` on Windows, the files named with `/`.
#[test]
fn a_scripts_file_in_memory_is_found_by_either_separator() {
    let named = |src: &str| {
        Script::Files {
        root: "/app/video".into(),
        files: Rc::from(vec![
            (
                "video.luau".to_owned(),
                SCRIPT
                    .replacen(
                        "local video = require(\"@video\")",
                        &format!(
                            "local video = require(\"@video\")\nlocal seconds = video.audio_data({src:?}).seconds"
                        ),
                        1,
                    )
                    .into_bytes(),
            ),
            ("sounds/tone.wav".to_owned(), tone()),
        ]),
        entry: String::new(),
    }
    };
    for src in ["sounds/tone.wav", "sounds\\tone.wav"] {
        compositions_of(&named(src), None, &json!({})).unwrap();
    }
    let why = compositions_of(&named("sounds/none.wav"), None, &json!({})).unwrap_err();
    assert!(why.contains("not among the script's files"), "{why}");
}

#[test]
fn a_preview_shows_its_compositions_frame_as_its_own_view() {
    let mut ui = Ui::new(400., 300.);
    let preview = Rc::new(Preview::new(&ui.runtime, script(), 2.));
    let heard = Rc::new(std::cell::RefCell::new(Vec::new()));
    let told = heard.clone();
    preview.listen(move |event| {
        told.borrow_mut().push(match event {
            Event::Frame(n) => format!("frame {n}"),
            Event::Opened(c) => format!("opened {}", c.id),
            Event::Tracks(_) => "tracks".into(),
            Event::Stopped => "stopped".into(),
            Event::Error(why) => format!("error {why}"),
        })
    });
    let _shown = ui.mount(preview.view());
    ui.prepare_frame();
    assert!(texts(&ui).is_empty(), "nothing before it opens");

    preview.open("Bar", json!({}), 12);
    ui.prepare_frame();
    assert_eq!(*heard.borrow(), ["opened Bar", "frame 12"]);
    assert_eq!(preview.frame.get(), 12);
    assert_eq!(
        texts(&ui),
        ["at 12, 0.50 s"],
        "its sound read from its files"
    );
    assert_eq!(bar(&ui), Some(12.), "a bar as wide as the frame");
    assert!(boxed(&ui, 200., 100.), "held in a box twice its size");

    preview.seek(70);
    ui.prepare_frame();
    assert_eq!(preview.frame.get(), 59, "held to its last frame");
    assert_eq!(texts(&ui), ["at 59, 0.50 s"]);
    assert_eq!(bar(&ui), Some(59.));

    preview.reload();
    ui.prepare_frame();
    assert_eq!(preview.frame.get(), 59, "a reload stays at its frame");
    assert_eq!(texts(&ui), ["at 59, 0.50 s"]);

    preview.open("Nope", json!({}), 0);
    let why = preview.error.get().unwrap();
    assert!(
        why.contains("no composition `Nope`; there are: Bar"),
        "{why}"
    );
}
