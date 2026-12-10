//! zgx's animation engine, one for every language: Luau's `anime` and
//! `ui.tween` (zgx-script), Odin's and C's (zgx-c), and Rust apps'.
//!
//! - [`ease`]: anime.js's easings and springs, and CSS's timing functions
//!   as Chrome has them (`ease`, `cubic-bezier()`, `steps()`, `linear()`).
//! - [`value`]: animated values (numbers in a unit, colours blended
//!   premultiplied as CSS blends them, numbers in text) and their parsing.
//! - [`stagger`]: a value that differs per target, in a line or a grid.
//! - [`svg`]: an SVG path sampled by length, for motion along it.
//!
//! Its hosts give it their own functions (an ease or a stagger's index
//! from a script, [`ease::Func`]) and their own jumping values
//! ([`value::Discrete`]): generic, so each host's build is its own, with no
//! dispatch.
#[doc(hidden)]
pub mod ease;
#[doc(hidden)]
pub mod stagger;
#[doc(hidden)]
pub mod svg;
#[doc(hidden)]
pub mod value;
