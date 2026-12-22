//! Layers, kept frames, blurs and partial-damage passes. One test binary for
//! the area (see AGENTS.md): a test file goes in the group for its area,
//! listed here.
#[path = "../blur_kept.rs"]
mod blur_kept;
#[path = "../colour_layers.rs"]
mod colour_layers;
#[path = "../keep_refused.rs"]
mod keep_refused;
#[path = "../kept_frames.rs"]
mod kept_frames;
#[path = "../kept_lists.rs"]
mod kept_lists;
#[path = "../kept_under_blur.rs"]
mod kept_under_blur;
#[path = "../layer_on_pixels.rs"]
mod layer_on_pixels;
#[path = "../layer_pixel_grid.rs"]
mod layer_pixel_grid;
#[path = "../layer_redraw.rs"]
mod layer_redraw;
#[path = "../layer_shader.rs"]
mod layer_shader;
#[path = "../layer_snap.rs"]
mod layer_snap;
#[path = "../popup_backdrop.rs"]
mod popup_backdrop;
#[path = "../scroll_jump.rs"]
mod scroll_jump;
#[path = "../searched_children.rs"]
mod searched_children;
#[path = "../single_pass.rs"]
mod single_pass;
