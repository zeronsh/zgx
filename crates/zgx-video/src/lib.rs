//! Videos written as zgx interfaces: an ordinary view or Luau script played on
//! a virtual clock ([`zgx::clock::VirtualClock`]), a frame at a time, as fast
//! as the machine draws, and the same way each time.
//!
//! Without the `render` feature (a page), nothing is drawn: compositions are
//! listed and previewed live ([`preview`]), and sounds and captions read.
pub mod analysis;
pub mod audio;
#[cfg(feature = "render")]
mod blend;
pub mod captions;
pub mod clip;
#[cfg(feature = "render")]
pub mod compose;
pub mod encode;
#[cfg(feature = "render")]
pub mod film;
#[doc(hidden)]
pub mod motion;
#[doc(hidden)]
pub mod mux;
#[cfg(target_os = "macos")]
mod native;
#[cfg(feature = "render")]
pub mod player;
#[doc(hidden)]
pub mod preview;
#[cfg(feature = "render")]
pub mod render;
pub mod script;
#[cfg(feature = "render")]
pub mod stage;
#[cfg(feature = "render")]
pub mod studio;
#[doc(hidden)]
pub mod timing;
pub use encode::Format;
#[cfg(feature = "render")]
pub use film::Film;
#[cfg(feature = "render")]
pub use player::{Event, Player};
#[doc(hidden)]
pub use preview::Preview;
#[cfg(feature = "render")]
pub use render::{Progress, RenderOptions, Report, Still, render, render_still};
#[cfg(feature = "render")]
pub use script::ScriptStage;
pub use script::{AudioClip, Composition, Track, compositions};
#[doc(hidden)]
pub use script::{Script, compositions_of};
#[cfg(feature = "render")]
pub use stage::{Stage, StageOptions};
pub use timing::{Ticks, Timing};
/// A font file a stage's text may name ([`StageOptions::fonts`]).
#[cfg(feature = "render")]
#[doc(hidden)]
pub use zgx_gpu::text::FontData;
