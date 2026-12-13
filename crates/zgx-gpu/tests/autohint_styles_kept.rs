//! On Linux a TrueType face is autohinted, and the autohinter's glyph styles
//! (a walk of the face's whole character map) are worked out once on a
//! machine: zgx-text keeps them in the cache directory, and the next process
//! reads them back instead, and draws the same glyphs. Styles damaged on
//! disk are worked out again. Each draw runs in a process of its own (this
//! test run again, `CHILD`), with a cache directory of the test's.
#![cfg(target_os = "linux")]

use std::{
    hash::{Hash, Hasher},
    os::unix::fs::MetadataExt,
    path::Path,
    process::Command,
    sync::Arc,
};
use zgx_gpu::{GpuRenderer, text::FontData};

/// A face with instructions, which the interpreter hinted before.
const DEJAVU: &[u8] = include_bytes!("../../zgx-desktop/assets/DejaVuSans.ttf");

/// Set in a child, which draws (`draw_in_a_child`).
const CHILD: &str = "ZGX_AUTOHINT_STYLES_CHILD";

/// In a child: draws "Hamburgefonts" in DejaVu Sans at 13 px, hinted, and
/// prints a hash of its glyph images.
#[test]
fn draw_in_a_child() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    let gpu = GpuRenderer::new(16, 16).expect("a GPU adapter");
    let (fonts, cache) = (gpu.text_system(), gpu.text_cache());
    let (mut fonts, mut cache) = (fonts.borrow_mut(), cache.borrow_mut());
    FontData::new(DEJAVU.to_vec()).unwrap().install(&mut fonts);
    let font = zgx::text_layout::FontStyle {
        family: "DejaVu Sans".into(),
        ..Default::default()
    };
    let text: Arc<str> = "Hamburgefonts".into();
    let (places, ..) = zgx_gpu::plain_glyph_places(
        &mut fonts, &mut cache, &text, 13., &font, 10_000., 100., 1., 0.,
    )
    .expect("plain text");
    assert_eq!(places.len(), text.chars().count());
    let mut swash = cosmic_text::SwashCache::new();
    let images: Vec<_> = (places.iter())
        .map(|(key, ..)| {
            zgx_gpu::glyph_image(&mut swash, &mut fonts, *key)
                .expect("an image")
                .data
        })
        .collect();
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    images.hash(&mut hash);
    println!("IMAGES {:x}", hash.finish());
}

/// Runs `draw_in_a_child` with `cache` as its cache directory: the hash of
/// what it drew.
fn draw(cache: &Path) -> String {
    let out = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "draw_in_a_child",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CHILD, "1")
        .env("XDG_CACHE_HOME", cache)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{stdout}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    // After libtest's "test draw_in_a_child ... ".
    let hash = stdout
        .split_once("IMAGES ")
        .and_then(|(_, rest)| rest.split_whitespace().next());
    hash.unwrap_or_else(|| panic!("the child drew nothing: {stdout}"))
        .to_string()
}

#[test]
fn the_next_process_reads_a_faces_styles_back() {
    if std::env::var_os(CHILD).is_some() {
        return;
    }
    let cache = std::env::temp_dir().join(format!("zgx-autohint-kept-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&cache);
    let first = draw(&cache);
    let kept: Vec<_> = std::fs::read_dir(cache.join("zgx/autohint-styles-v1"))
        .expect("the styles are kept")
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(kept.len(), 1, "one face drawn, its styles kept: {kept:?}");
    let file = &kept[0];
    let (inode, len) = (
        std::fs::metadata(file).unwrap().ino(),
        std::fs::metadata(file).unwrap().len(),
    );

    assert_eq!(
        draw(&cache),
        first,
        "glyphs hinted with styles read back differ"
    );
    let meta = std::fs::metadata(file).unwrap();
    assert_eq!(
        meta.ino(),
        inode,
        "the next process worked the styles out again (it wrote them)"
    );

    // Cut short, they can't be the face's: worked out again, and kept again.
    std::fs::write(file, &std::fs::read(file).unwrap()[..100]).unwrap();
    assert_eq!(draw(&cache), first);
    assert_eq!(std::fs::metadata(file).unwrap().len(), len);
    let _ = std::fs::remove_dir_all(&cache);
}
