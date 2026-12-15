//! zgx: an absolute box's shrink-to-fit width, for flexbox and grid containers
use crate::geometry::{AbsoluteAxis, Line, Size};
use crate::style::AvailableSpace;
use crate::tree::{LayoutOutput, LayoutPartialTree, LayoutPartialTreeExt, NodeId, SizingMode};

/// zgx: an absolute box of no set width laid out at CSS's shrink-to-fit
/// width: its max-content width, no wider than the `room` its insets and
/// margins leave in its containing block (or its grid area), no narrower
/// than its min-content width. Laid out in the room, a box whose content
/// wraps there answers with its longest line; Chrome's box fills the room
/// (80 for "Absolute, its text's width" pinned 80 from its block's end, not
/// its 72.9 line). Its height is its content's in the `height` left, so down
/// the block it has the block's, and a box that moves (a picture in a
/// scrolling terminal) keeps the space taffy cached it in. Out of line:
/// sized boxes, the common case, take the block's.
#[cold]
#[inline(never)]
pub(crate) fn shrink_to_fit_layout(
    tree: &mut impl LayoutPartialTree,
    child: NodeId,
    known: Size<Option<f32>>,
    parent: Size<Option<f32>>,
    room: f32,
    height: AvailableSpace,
) -> LayoutOutput {
    let space = Size { width: AvailableSpace::Definite(room), height };
    let output = tree.perform_child_layout(child, known, parent, space, SizingMode::InherentSize, Line::FALSE);
    let widest = tree.measure_child_size(
        child,
        known,
        parent,
        Size { width: AvailableSpace::MaxContent, height },
        SizingMode::InherentSize,
        AbsoluteAxis::Horizontal,
        Line::FALSE,
    );
    let width = widest.min(room);
    match width > output.size.width {
        true => tree.perform_child_layout(
            child,
            Size { width: Some(width), ..known },
            parent,
            space,
            SizingMode::InherentSize,
            Line::FALSE,
        ),
        false => output,
    }
}
