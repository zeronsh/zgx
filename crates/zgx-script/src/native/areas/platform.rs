//! The system's services: clipboard, files and folders, notifications, badges, fetch and sockets, opening URLs.
//!
//! Kinds `6 * kind::AREA..`, properties `0xF000 + 6 * 0x100..`: this
//! area's own, so it grows without touching another's.
#![allow(unused_imports, unused_variables)]
use super::{Area, Made};
use crate::native::{RawNode, RawProp, Tree};
use zgx::compose::View;

/// This area's number.
pub const AREA_NUMBER: u16 = 6;

pub(super) const AREA: Area = Area {
    name: "platform",
    number: AREA_NUMBER,
    kinds: &[],
    extras: &[],
};

/// This area's kinds.
pub mod kind {}
/// This area's properties.
pub mod extra {}

/// The view of a node of one of this area's kinds.
///
/// # Safety
/// As [`crate::native::build`]'s.
pub(super) unsafe fn made<const COMPOSED: bool>(
    tree: &Tree,
    at: usize,
    raw: &RawNode,
    own: &[RawProp],
) -> Option<Made> {
    None
}

/// `view` given this area's properties among its node's (`own`).
///
/// # Safety
/// As [`crate::native::build`]'s.
pub(super) unsafe fn apply(view: View, own: &[RawProp]) -> View {
    view
}

/// A file as a script's `File` is (`{ path, name, size, type }`): its path,
/// its name, its size in bytes (0 for a folder or one gone) and its media
/// type by extension (empty for one not known). Its texts are lent.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawFile {
    pub path: crate::native::RawStr,
    pub name: crate::native::RawStr,
    pub size: u64,
    pub media_type: crate::native::RawStr,
}

/// `paths` as [`RawFile`]s, lent to `f` for the call.
pub fn lend_files<R>(paths: &[std::path::PathBuf], f: impl FnOnce(&[RawFile]) -> R) -> R {
    use crate::native::RawStr;
    let held: Vec<(String, String, u64, &str)> = paths
        .iter()
        .map(|path| {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
            let size = std::fs::metadata(path).ok().filter(|m| m.is_file());
            (
                path.to_string_lossy().into_owned(),
                name.unwrap_or_default(),
                size.map_or(0, |m| m.len()),
                crate::io::media_type(path),
            )
        })
        .collect();
    let raw: Vec<RawFile> = held
        .iter()
        .map(|(path, name, size, media_type)| RawFile {
            path: RawStr::of(path),
            name: RawStr::of(name),
            size: *size,
            media_type: RawStr::of(media_type),
        })
        .collect();
    f(&raw)
}
