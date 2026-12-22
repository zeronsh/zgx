//! Rendering: geometry, borders, shaders, images and transforms. One test
//! binary for the area (see AGENTS.md): a test file goes in the group for its
//! area, listed here.
#[path = "../affine_images.rs"]
mod affine_images;
#[path = "../backdrop_blur_edges.rs"]
mod backdrop_blur_edges;
#[path = "../backdrop_blur_shape.rs"]
mod backdrop_blur_shape;
#[path = "../background_image.rs"]
mod background_image;
#[path = "../baseline_chrome.rs"]
mod baseline_chrome;
#[path = "../blend_modes.rs"]
mod blend_modes;
#[path = "../blur_batch_exact.rs"]
mod blur_batch_exact;
#[path = "../border_seam.rs"]
mod border_seam;
#[path = "../borders.rs"]
mod borders;
#[path = "../box_model.rs"]
mod box_model;
#[path = "../buffer_writes.rs"]
mod buffer_writes;
#[path = "../canvas_text.rs"]
mod canvas_text;
#[path = "../canvas_text_transform.rs"]
mod canvas_text_transform;
#[path = "../clip_inset.rs"]
mod clip_inset;
#[path = "../color_filters.rs"]
mod color_filters;
#[path = "../continuous_corners.rs"]
mod continuous_corners;
#[path = "../corners_past_middle.rs"]
mod corners_past_middle;
#[path = "../decorations.rs"]
mod decorations;
#[path = "../device_text.rs"]
mod device_text;
#[path = "../dither.rs"]
mod dither;
#[path = "../edge_aa_device_pixel.rs"]
mod edge_aa_device_pixel;
#[path = "../edge_fade.rs"]
mod edge_fade;
#[path = "../effects.rs"]
mod effects;
#[path = "../every_shader.rs"]
mod every_shader;
#[path = "../fractional_edges.rs"]
mod fractional_edges;
#[path = "../gpu_views.rs"]
mod gpu_views;
#[path = "../growing_columns.rs"]
mod growing_columns;
#[path = "../icon_snap.rs"]
mod icon_snap;
#[path = "../incremental_render_equivalence.rs"]
mod incremental_render_equivalence;
#[path = "../media_limits.rs"]
mod media_limits;
#[path = "../min_content.rs"]
mod min_content;
#[path = "../nine_slice.rs"]
mod nine_slice;
#[path = "../outlines.rs"]
mod outlines;
#[path = "../paint_order.rs"]
mod paint_order;
#[path = "../rounded_clip.rs"]
mod rounded_clip;
#[path = "../rounded_corner_edge.rs"]
mod rounded_corner_edge;
#[path = "../shader_fill.rs"]
mod shader_fill;
#[path = "../shadow_tiles.rs"]
mod shadow_tiles;
#[path = "../slider_pixels.rs"]
mod slider_pixels;
#[path = "../snapped_boxes.rs"]
mod snapped_boxes;
#[path = "../stale_paint.rs"]
mod stale_paint;
#[path = "../theme_switch.rs"]
mod theme_switch;
#[path = "../transforms.rs"]
mod transforms;
#[path = "../truncated_sizes.rs"]
mod truncated_sizes;
#[path = "../turned_layers.rs"]
mod turned_layers;
#[path = "../unblurred_shadow.rs"]
mod unblurred_shadow;
#[allow(clippy::module_inception)]
#[path = "../view_painters.rs"]
mod view_painters;
#[cfg(feature = "webp")]
#[path = "../webp.rs"]
mod webp;
#[path = "../zoom.rs"]
mod zoom;
