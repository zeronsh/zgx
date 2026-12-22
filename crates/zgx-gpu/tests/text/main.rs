//! Text shaping, glyph atlases, editors and font fallback. One test binary for
//! the area (see AGENTS.md): a test file goes in the group for its area,
//! listed here.
#[path = "../aat_caches_lazy.rs"]
mod aat_caches_lazy;
#[path = "../bidi_run_snap.rs"]
mod bidi_run_snap;
#[path = "../caret_place.rs"]
mod caret_place;
#[cfg(target_os = "macos")]
#[path = "../cjk_cascade.rs"]
mod cjk_cascade;
#[path = "../color_glyphs.rs"]
mod color_glyphs;
#[cfg(target_os = "macos")]
#[path = "../core_text_glyphs.rs"]
mod core_text_glyphs;
#[path = "../decoration_lines.rs"]
mod decoration_lines;
#[cfg(target_os = "macos")]
#[path = "../device_scale_faces.rs"]
mod device_scale_faces;
#[cfg(windows)]
#[path = "../direct_write_glyphs.rs"]
mod direct_write_glyphs;
#[path = "../editor_mark_turn.rs"]
mod editor_mark_turn;
#[path = "../editor_selection.rs"]
mod editor_selection;
#[cfg(target_os = "macos")]
#[path = "../emoji_core_text.rs"]
mod emoji_core_text;
#[cfg(target_os = "macos")]
#[path = "../emoji_device_size.rs"]
mod emoji_device_size;
#[cfg(target_os = "macos")]
#[path = "../emoji_face.rs"]
mod emoji_face;
#[path = "../emoji_presentation.rs"]
mod emoji_presentation;
#[path = "../fallback_baseline.rs"]
mod fallback_baseline;
#[path = "../fallback_per_character.rs"]
mod fallback_per_character;
#[path = "../fallback_span_strut.rs"]
mod fallback_span_strut;
#[path = "../field_normal_line.rs"]
mod field_normal_line;
#[path = "../first_font.rs"]
mod first_font;
#[cfg(target_os = "macos")]
#[path = "../flex_wrap_text.rs"]
mod flex_wrap_text;
#[path = "../font_replace.rs"]
mod font_replace;
#[path = "../generic_first_family.rs"]
mod generic_first_family;
#[cfg(not(windows))]
#[path = "../glyph_phase.rs"]
mod glyph_phase;
#[path = "../gradient_text.rs"]
mod gradient_text;
#[cfg(target_os = "macos")]
#[path = "../hinting_scale.rs"]
mod hinting_scale;
#[path = "../inline_box_glyph.rs"]
mod inline_box_glyph;
#[path = "../justify.rs"]
mod justify;
#[path = "../letter_spacing_fallback.rs"]
mod letter_spacing_fallback;
#[path = "../line_mark_selection.rs"]
mod line_mark_selection;
#[path = "../low_density_text.rs"]
mod low_density_text;
#[path = "../nearest_weight.rs"]
mod nearest_weight;
#[path = "../no_area_text.rs"]
mod no_area_text;
#[path = "../physical_at.rs"]
mod physical_at;
#[path = "../rtl_editors.rs"]
mod rtl_editors;
#[path = "../rtl_fallback_runs.rs"]
mod rtl_fallback_runs;
#[path = "../rtl_word_runs.rs"]
mod rtl_word_runs;
#[path = "../span_box.rs"]
mod span_box;
#[path = "../span_corners.rs"]
mod span_corners;
#[path = "../strike_mip_level.rs"]
mod strike_mip_level;
#[path = "../strike_scaled.rs"]
mod strike_scaled;
#[cfg(target_os = "macos")]
#[path = "../synthetic_bold.rs"]
mod synthetic_bold;
#[path = "../synthetic_bold_key.rs"]
mod synthetic_bold_key;
#[path = "../tab_stops.rs"]
mod tab_stops;
#[path = "../text_scripts.rs"]
mod text_scripts;
#[path = "../text_selection.rs"]
mod text_selection;
#[path = "../text_services.rs"]
mod text_services;
#[path = "../text_shadow_place.rs"]
mod text_shadow_place;
#[path = "../undrawable_fonts.rs"]
mod undrawable_fonts;
#[path = "../variable_advances.rs"]
mod variable_advances;
#[path = "../variable_fonts.rs"]
mod variable_fonts;
#[path = "../word_cache.rs"]
mod word_cache;
