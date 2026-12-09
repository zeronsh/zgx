//! Text shaping, glyph atlases, editors and font fallback. One test binary for
//! the area (see AGENTS.md): a test file goes in the group for its area,
//! listed here.
#[cfg(target_os = "macos")]
#[path = "../cjk_cascade.rs"]
mod cjk_cascade;
#[path = "../color_glyphs.rs"]
mod color_glyphs;
#[cfg(target_os = "macos")]
#[path = "../core_text_glyphs.rs"]
mod core_text_glyphs;
#[path = "../editor_mark_turn.rs"]
mod editor_mark_turn;
#[path = "../editor_selection.rs"]
mod editor_selection;
#[cfg(target_os = "macos")]
#[path = "../emoji_face.rs"]
mod emoji_face;
#[path = "../fallback_per_character.rs"]
mod fallback_per_character;
#[path = "../first_font.rs"]
mod first_font;
#[cfg(target_os = "macos")]
#[path = "../flex_wrap_text.rs"]
mod flex_wrap_text;
#[path = "../font_replace.rs"]
mod font_replace;
#[path = "../gradient_text.rs"]
mod gradient_text;
#[cfg(target_os = "macos")]
#[path = "../hinting_scale.rs"]
mod hinting_scale;
#[path = "../inline_box_glyph.rs"]
mod inline_box_glyph;
#[path = "../letter_spacing_fallback.rs"]
mod letter_spacing_fallback;
#[path = "../line_mark_selection.rs"]
mod line_mark_selection;
#[path = "../low_density_text.rs"]
mod low_density_text;
#[path = "../rtl_editors.rs"]
mod rtl_editors;
#[path = "../span_box.rs"]
mod span_box;
#[path = "../span_corners.rs"]
mod span_corners;
#[cfg(target_os = "macos")]
#[path = "../synthetic_bold.rs"]
mod synthetic_bold;
#[path = "../text_scripts.rs"]
mod text_scripts;
#[path = "../text_selection.rs"]
mod text_selection;
#[path = "../text_services.rs"]
mod text_services;
#[path = "../undrawable_fonts.rs"]
mod undrawable_fonts;
#[path = "../variable_advances.rs"]
mod variable_advances;
#[path = "../variable_fonts.rs"]
mod variable_fonts;
#[path = "../word_cache.rs"]
mod word_cache;
