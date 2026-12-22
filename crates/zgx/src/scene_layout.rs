//! Advanced layout is entered only for containers with opted-in properties.
//! Ordinary rows/columns retain the existing allocation/cache path.
use super::*;
use crate::layout::{ContentAlign, Display as ViewDisplay, FlexWrap as ViewWrap, Length};
use taffy::{
    prelude as t,
    style_helpers::{line, span},
};
impl AdvancedLayoutCache {
    /// About what it holds, for a memory report: its maps, and each taffy
    /// node's style and layouts (taffy's own tables, estimated).
    pub(super) fn heap_bytes(&self) -> usize {
        let per_node = size_of::<t::Style>() + 3 * size_of::<t::Layout>();
        crate::memory::map_bytes(&self.nodes)
            + crate::memory::vec_bytes(&self.order)
            + self.tree.total_node_count() * per_node
    }
}
pub(super) struct AdvancedLayoutCache {
    tree: t::TaffyTree<NodeId>,
    root: t::NodeId,
    /// Each child's leaf, and what its style was mapped from (`Mapped`).
    nodes: crate::scene::NodeMap<(t::NodeId, Mapped)>,
    /// The children it was last laid out with, each with its leaf.
    order: Vec<(NodeId, t::NodeId)>,
    /// The percentage bases children were last measured under: taffy keys
    /// a leaf's cached size by its known and available sizes alone.
    bases: (Option<f32>, Option<f32>),
    /// Whether a child was mapped with a size from what it holds
    /// (`min-content` and the like): what the container measures first.
    content_sized: bool,
    /// Whether a child may be placed absolutely as tall as what it holds
    /// (`content_height_absolute`): set as one is mapped, cleared as
    /// placing finds none. Without one, placing reads no child's position.
    absolute_content: bool,
}
/// What a child's leaf style was mapped from: its style and the style of
/// the node it lays out as (`laid_out_as`), each by node and count of
/// writes (`Node::style_writes`), and whether its parent stacks it. The same
/// again, the mapping is too.
#[derive(Clone, Copy, PartialEq)]
struct Mapped {
    writes: u32,
    laid: NodeId,
    laid_writes: u32,
    stacked: bool,
}
impl AdvancedLayoutCache {
    /// For a container of `children`: its root and them. Taffy's own default
    /// (16 slots in each of its maps) would give every small flex container
    /// a tree of its own at about 10 KB, what a page of them peaks on.
    fn new(children: usize) -> Self {
        let mut tree = t::TaffyTree::with_capacity(children + 1);
        tree.disable_rounding();
        let root = tree
            .new_leaf(t::Style::default())
            .expect("empty retained layout root");
        Self {
            tree,
            root,
            nodes: Default::default(),
            order: Vec::new(),
            bases: (None, None),
            content_sized: false,
            absolute_content: false,
        }
    }
}
fn finite(value: f32) -> f32 {
    if value.is_finite() { value } else { 0. }
}
fn dim(value: Length) -> t::Dimension {
    match value {
        Length::Auto => t::Dimension::auto(),
        Length::Px(v) => t::Dimension::length(finite(v).max(0.)),
        Length::Percent(v) => t::Dimension::percent(finite(v).max(0.)),
    }
}
fn length(value: Length) -> t::LengthPercentage {
    match value {
        Length::Auto => t::LengthPercentage::length(0.),
        Length::Px(v) => t::LengthPercentage::length(finite(v)),
        Length::Percent(v) => t::LengthPercentage::percent(finite(v)),
    }
}
fn offset(value: Length) -> t::LengthPercentageAuto {
    match value {
        Length::Auto => t::LengthPercentageAuto::auto(),
        Length::Px(v) => t::LengthPercentageAuto::length(finite(v)),
        Length::Percent(v) => t::LengthPercentageAuto::percent(finite(v)),
    }
}
// `start` and `end` are flexbox's `flex-start` and `flex-end`, the line's own
// ends, which a reversed direction or `wrap-reverse` swaps; in a grid both are
// `start` and `end`.
fn align(value: Align) -> t::AlignItems {
    match value {
        Align::Start => t::AlignItems::FlexStart,
        Align::Baseline => t::AlignItems::Baseline,
        Align::Center => t::AlignItems::Center,
        Align::End => t::AlignItems::FlexEnd,
        Align::Stretch => t::AlignItems::Stretch,
    }
}
fn content(value: ContentAlign) -> t::AlignContent {
    match value {
        ContentAlign::Start => t::AlignContent::FlexStart,
        ContentAlign::End => t::AlignContent::FlexEnd,
        ContentAlign::Center => t::AlignContent::Center,
        ContentAlign::Stretch => t::AlignContent::Stretch,
        ContentAlign::SpaceBetween => t::AlignContent::SpaceBetween,
        ContentAlign::SpaceAround => t::AlignContent::SpaceAround,
        ContentAlign::SpaceEvenly => t::AlignContent::SpaceEvenly,
    }
}
fn placement(start: Option<i16>, count: Option<u16>, full: bool) -> t::Line<t::GridPlacement> {
    if full {
        return t::Line {
            start: line(1),
            end: line(-1),
        };
    }
    t::Line {
        start: start
            .filter(|v| *v != 0)
            .map_or(t::GridPlacement::Auto, line),
        end: count.map_or(t::GridPlacement::Auto, |v| span(v.max(1))),
    }
}
/// `tracks` as taffy's list.
#[cold]
fn tracks(tracks: &crate::grid_tracks::GridTracks) -> Vec<t::GridTemplateComponent<String>> {
    use crate::grid_tracks::{Track, TrackBreadth as B, TrackRepeat, TrackSize};
    fn min(size: B) -> t::MinTrackSizingFunction {
        match size {
            B::Points(v) => t::MinTrackSizingFunction::length(v),
            B::Percent(v) => t::MinTrackSizingFunction::percent(v),
            B::Fr(_) | B::Auto => t::MinTrackSizingFunction::auto(),
            B::MinContent => t::MinTrackSizingFunction::min_content(),
            B::MaxContent => t::MinTrackSizingFunction::max_content(),
        }
    }
    fn max(size: B) -> t::MaxTrackSizingFunction {
        match size {
            B::Points(v) => t::MaxTrackSizingFunction::length(v),
            B::Percent(v) => t::MaxTrackSizingFunction::percent(v),
            B::Fr(v) => t::MaxTrackSizingFunction::fr(v),
            B::Auto => t::MaxTrackSizingFunction::auto(),
            B::MinContent => t::MaxTrackSizingFunction::min_content(),
            B::MaxContent => t::MaxTrackSizingFunction::max_content(),
        }
    }
    fn size(size: TrackSize) -> t::TrackSizingFunction {
        let (lower, upper) = match size {
            TrackSize::Is(size) => (min(size), max(size)),
            TrackSize::MinMax(lower, upper) => (min(lower), max(upper)),
            TrackSize::FitContent(limit) => (
                t::MinTrackSizingFunction::auto(),
                match limit {
                    B::Percent(v) => t::MaxTrackSizingFunction::fit_content_percent(v),
                    B::Points(v) => t::MaxTrackSizingFunction::fit_content_px(v),
                    _ => t::MaxTrackSizingFunction::auto(),
                },
            ),
        };
        taffy::style_helpers::minmax(lower, upper)
    }
    tracks
        .0
        .iter()
        .filter_map(|track| match track {
            Track::Names(_) => None,
            Track::Size(track) => Some(t::GridTemplateComponent::Single(size(*track))),
            Track::Repeat(times, sizes) => {
                let count = match times {
                    TrackRepeat::Times(times) => t::RepetitionCount::Count(*times),
                    TrackRepeat::AutoFill => t::RepetitionCount::AutoFill,
                    TrackRepeat::AutoFit => t::RepetitionCount::AutoFit,
                };
                Some(taffy::style_helpers::repeat(
                    count,
                    sizes.iter().copied().map(size).collect(),
                ))
            }
        })
        .collect()
}
/// A track list's line names, as taffy takes them: those of each line,
/// before each track and after the last.
fn line_names(tracks: &crate::grid_tracks::GridTracks) -> Vec<Vec<String>> {
    use crate::grid_tracks::Track;
    let mut lines = vec![Vec::new()];
    for track in &tracks.0 {
        match track {
            Track::Names(names) => lines
                .last_mut()
                .expect("a line")
                .extend(names.iter().cloned()),
            _ => lines.push(Vec::new()),
        }
    }
    lines
}
/// `output` with `template`'s track lists, over its equal ones.
#[cold]
fn grid_template(output: &mut t::Style, template: &crate::grid_tracks::GridTemplate) {
    use crate::grid_tracks::{GridFlow, Track};
    let named = |tracks: &crate::grid_tracks::GridTracks| {
        tracks
            .0
            .iter()
            .any(|track| matches!(track, Track::Names(_)))
    };
    if let Some(columns) = &template.columns {
        output.grid_template_columns = tracks(columns);
        if named(columns) {
            output.grid_template_column_names = line_names(columns);
        }
    }
    if let Some(rows) = &template.rows {
        output.grid_template_rows = tracks(rows);
        if named(rows) {
            output.grid_template_row_names = line_names(rows);
        }
    }
    if let Some(areas) = &template.areas {
        output.grid_template_areas = areas
            .areas
            .iter()
            .map(|(name, [row_start, row_end, column_start, column_end])| {
                taffy::style::GridTemplateArea {
                    name: name.clone(),
                    row_start: *row_start,
                    row_end: *row_end,
                    column_start: *column_start,
                    column_end: *column_end,
                }
            })
            .collect();
    }
    if let Some(flow) = template.flow {
        output.grid_auto_flow = match flow {
            GridFlow::Row => t::GridAutoFlow::Row,
            GridFlow::Column => t::GridAutoFlow::Column,
            GridFlow::RowDense => t::GridAutoFlow::RowDense,
            GridFlow::ColumnDense => t::GridAutoFlow::ColumnDense,
        };
    }
}
/// An item's place in its grid by name or line (`Scene::set_grid_place`),
/// over its numbered one.
fn grid_lines(lines: &crate::grid_tracks::GridLines) -> t::Line<t::GridPlacement<String>> {
    use crate::grid_tracks::GridEdge as E;
    let edge = |edge: &E| match edge {
        E::Auto => t::GridPlacement::Auto,
        E::Line(n) => line(*n),
        E::Span(n) => span(*n),
        E::Name(name, n) => t::GridPlacement::NamedLine(name.clone(), *n),
        E::NameSpan(name, n) => t::GridPlacement::NamedSpan(name.clone(), *n),
    };
    t::Line {
        start: edge(&lines.start),
        end: edge(&lines.end),
    }
}
fn style(style: &Style, layout: Layout, leaf: bool) -> t::Style {
    let options = style.layout_options.as_deref().copied().unwrap_or_default();
    style_with(style, options, layout, leaf)
}
/// `style`, with `options` in place of `style`'s own.
fn style_with(
    style: &Style,
    options: crate::layout::LayoutOptions,
    layout: Layout,
    leaf: bool,
) -> t::Style {
    let pad = style.padding_edges.unwrap_or(Insets::all(style.padding));
    let mut output = t::Style {
        display: match options.display.unwrap_or_default() {
            ViewDisplay::Grid => t::Display::Grid,
            ViewDisplay::None => t::Display::None,
            ViewDisplay::Flex => t::Display::Flex,
        },
        position: if style.absolute {
            t::Position::Absolute
        } else {
            t::Position::Relative
        },
        // An intrinsic size is the child's measured content size to taffy,
        // which a stretching parent then overrides.
        size: t::Size {
            width: style
                .width
                .filter(|_| !(leaf && style.intrinsic_width))
                .map(Length::Px)
                .or_else(|| style.width_percent.map(Length::Percent))
                .map_or(t::Dimension::auto(), dim),
            height: style
                .height
                .filter(|_| !(leaf && style.intrinsic_height))
                .map(Length::Px)
                .or_else(|| style.height_percent.map(Length::Percent))
                .map_or(t::Dimension::auto(), dim),
        },
        // Unset, CSS's automatic minimum (`auto`): a flex item shrinks no
        // further than its min-content size, and one that clips (a scroll
        // container, `overflow` below) to 0.
        min_size: t::Size {
            width: options
                .min_width
                .or_else(|| style.min_width.map(Length::Px))
                .map_or(t::Dimension::auto(), dim),
            height: options
                .min_height
                .or_else(|| style.min_height.map(Length::Px))
                .map_or(t::Dimension::auto(), dim),
        },
        overflow: overflow(super::clips(style)),
        max_size: t::Size {
            width: options
                .max_width
                .or_else(|| style.max_width.map(Length::Px))
                .map_or(t::Dimension::auto(), dim),
            height: options
                .max_height
                .or_else(|| style.max_height.map(Length::Px))
                .map_or(t::Dimension::auto(), dim),
        },
        aspect_ratio: options.aspect_ratio.filter(|v| v.is_finite() && *v > 0.),
        margin: t::Rect {
            left: offset(options.margin.left.unwrap_or(Length::Px(style.margin.left))),
            right: offset(
                options
                    .margin
                    .right
                    .unwrap_or(Length::Px(style.margin.right)),
            ),
            top: offset(options.margin.top.unwrap_or(Length::Px(style.margin.top))),
            bottom: offset(
                options
                    .margin
                    .bottom
                    .unwrap_or(Length::Px(style.margin.bottom)),
            ),
        },
        inset: t::Rect {
            left: offset(options.inset.left.unwrap_or_default()),
            right: offset(options.inset.right.unwrap_or_default()),
            top: offset(options.inset.top.unwrap_or_default()),
            bottom: offset(options.inset.bottom.unwrap_or_default()),
        },
        padding: if leaf {
            taffy::style_helpers::zero()
        } else {
            t::Rect {
                left: length(options.padding.left.unwrap_or(Length::Px(pad.left))),
                right: length(options.padding.right.unwrap_or(Length::Px(pad.right))),
                top: length(options.padding.top.unwrap_or(Length::Px(pad.top))),
                bottom: length(options.padding.bottom.unwrap_or(Length::Px(pad.bottom))),
            }
        },
        gap: t::Size {
            width: length(options.gap_x.unwrap_or(Length::Px(style.gap))),
            height: length(options.gap_y.unwrap_or(Length::Px(style.gap))),
        },
        flex_direction: match (layout, options.reverse.unwrap_or(false)) {
            (Layout::Row, false) => t::FlexDirection::Row,
            (Layout::Row, true) => t::FlexDirection::RowReverse,
            (_, false) => t::FlexDirection::Column,
            (_, true) => t::FlexDirection::ColumnReverse,
        },
        flex_wrap: match options.wrap.unwrap_or_default() {
            ViewWrap::NoWrap => t::FlexWrap::NoWrap,
            ViewWrap::Wrap => t::FlexWrap::Wrap,
            ViewWrap::Reverse => t::FlexWrap::WrapReverse,
        },
        flex_grow: finite(style.flex_grow).max(0.),
        flex_shrink: finite(style.flex_shrink).max(0.),
        flex_basis: options.basis.map_or(t::Dimension::auto(), dim),
        align_items: Some(align(style.align)),
        align_self: options.align_self.map(align),
        align_content: options.align_content.map(content),
        justify_content: Some(match style.justify {
            // In a grid `stretch` is CSS's own: free width goes to the `auto`
            // tracks. Not an explicit grid made from an overlay, where it is
            // only the default `overlay()` sets, nor the leaf a child is in
            // its parent's tree.
            Justify::Stretch
                if !leaf
                    && layout != Layout::Overlay
                    && options.display == Some(ViewDisplay::Grid) =>
            {
                t::JustifyContent::Stretch
            }
            // As CSS's `justify-content: stretch` acts in flexbox.
            Justify::Start | Justify::Stretch => t::JustifyContent::FlexStart,
            Justify::End => t::JustifyContent::FlexEnd,
            Justify::Center => t::JustifyContent::Center,
            Justify::SpaceBetween => t::JustifyContent::SpaceBetween,
            Justify::SpaceAround => t::JustifyContent::SpaceAround,
            Justify::SpaceEvenly => t::JustifyContent::SpaceEvenly,
        }),
        grid_template_columns: options.columns.map_or_else(Vec::new, |count| {
            taffy::style_helpers::evenly_sized_tracks(count.max(1))
        }),
        grid_template_rows: options.rows.map_or_else(Vec::new, |count| {
            taffy::style_helpers::evenly_sized_tracks(count.max(1))
        }),
        grid_column: placement(
            options.column_start,
            options.column_span,
            options.column_full.unwrap_or(false),
        ),
        grid_row: placement(
            options.row_start,
            options.row_span,
            options.row_full.unwrap_or(false),
        ),
        ..Default::default()
    };
    // A leaf's natural padding and border are included by the retained child
    // measurement. An overlay stacks its children as CSS grid stacks items
    // in one area: a single track each way, its children aligned there on
    // their own, `align` across (`justify-items`) and `justify` down
    // (`align-items`). Explicit Grid overrides this policy. Its one track
    // each way is set where it is laid out (`stacked_tracks`).
    if !leaf && layout == Layout::Overlay && options.display != Some(ViewDisplay::Grid) {
        output.display = t::Display::Grid;
        output.justify_items = Some(match style.align {
            Align::Baseline => t::AlignItems::Start,
            other => align(other),
        });
        output.align_items = Some(overlay_down(style.justify));
        output.justify_content = None;
    }
    output
}
thread_local! {
    /// A stacking overlay's one track each way, made once.
    static ONE_TRACK: Vec<taffy::style::GridTemplateComponent<String>> =
        taffy::style_helpers::evenly_sized_tracks(1);
}
/// Whether `held` is `mapped` (a stacking overlay's style, made without its
/// one track each way) with those tracks. If not, `mapped` gets them:
/// `held`'s own when it has them, so that laying an overlay out again makes
/// no lists.
fn stacked_tracks(held: &mut t::Style, mapped: &mut t::Style) -> bool {
    let has_them =
        ONE_TRACK.with(|one| held.grid_template_columns == *one && held.grid_template_rows == *one);
    if !has_them {
        (mapped.grid_template_columns, mapped.grid_template_rows) = one_track_each_way();
        return false;
    }
    let columns = std::mem::take(&mut held.grid_template_columns);
    let rows = std::mem::take(&mut held.grid_template_rows);
    let same = held == mapped;
    let target = if same { held } else { mapped };
    target.grid_template_columns = columns;
    target.grid_template_rows = rows;
    same
}
/// A stacking overlay's tracks, made anew.
#[cold]
fn one_track_each_way() -> (
    Vec<taffy::style::GridTemplateComponent<String>>,
    Vec<taffy::style::GridTemplateComponent<String>>,
) {
    ONE_TRACK.with(|one| (one.clone(), one.clone()))
}
/// An overlay's vertical alignment of each child (see `Justify`).
fn overlay_down(value: Justify) -> t::AlignItems {
    match value {
        Justify::Start | Justify::SpaceBetween => t::AlignItems::Start,
        Justify::Center | Justify::SpaceAround | Justify::SpaceEvenly => t::AlignItems::Center,
        Justify::End => t::AlignItems::End,
        Justify::Stretch => t::AlignItems::Stretch,
    }
}
/// A child's style in its overlay parent: in the one grid area, its own
/// `align_self` across. Inlined: the overlay's layout had it inlined as its
/// one caller, and `inset_move_laid` calls it too.
#[inline(always)]
fn stacked_style(mut mapped: t::Style) -> t::Style {
    if mapped.position != t::Position::Absolute {
        mapped.grid_row = t::Line {
            start: line(1),
            end: span(1),
        };
        mapped.grid_column = t::Line {
            start: line(1),
            end: span(1),
        };
    }
    mapped.justify_self = mapped.align_self.take();
    mapped
}
/// What of a containing block `basis` wide an absolute box's horizontal
/// insets and margins leave it (an `auto` one takes nothing).
fn absolute_room(mapped: &t::Style, basis: f32) -> f32 {
    let taken =
        |side: t::LengthPercentageAuto| side.resolve_to_option(basis, |_, _| 0.).unwrap_or(0.);
    let sides = [
        mapped.inset.left,
        mapped.inset.right,
        mapped.margin.left,
        mapped.margin.right,
    ];
    (basis - sides.into_iter().map(taken).sum::<f32>()).max(0.)
}
/// Taffy's overflow for a node that clips, or not: clipping on either axis
/// makes it a scroll container, whose automatic minimum is 0.
fn overflow(clips: bool) -> taffy::geometry::Point<taffy::style::Overflow> {
    let overflow = if clips {
        taffy::style::Overflow::Hidden
    } else {
        taffy::style::Overflow::Visible
    };
    taffy::geometry::Point {
        x: overflow,
        y: overflow,
    }
}
fn available(value: Option<f32>) -> t::AvailableSpace {
    value.map_or(t::AvailableSpace::MaxContent, |v| {
        t::AvailableSpace::Definite(finite(v).max(0.))
    })
}
/// The width or height a child is laid out within for a probe: a min-content
/// probe lays it out with no room at all, so text and wrapping rows break at
/// every opportunity and report their widest unbreakable piece. Treating it
/// as unbounded (max-content) made a shrink-to-fit box as wide as its
/// unwrapped content: a wrapping row inside a narrower column overflowed it.
fn bound(value: t::AvailableSpace) -> Option<f32> {
    match value {
        t::AvailableSpace::Definite(v) => Some(v),
        t::AvailableSpace::MinContent => Some(0.),
        t::AvailableSpace::MaxContent => None,
    }
}
impl Scene {
    /// Lay `cache`'s tree out within `space`, each child (of `children`,
    /// with its leaf) measured through `Scene::measure` with percentages
    /// against `bases`.
    fn compute_retained(
        &mut self,
        cache: &mut AdvancedLayoutCache,
        children: &[(NodeId, t::NodeId)],
        space: t::Size<t::AvailableSpace>,
        bases: (Option<f32>, Option<f32>),
    ) {
        if cache.content_sized {
            self.measure_content_widths(cache, children, bases);
        }
        self.rebase(cache, children, bases);
        let root = cache.root;
        cache
            .tree
            .compute_layout_with_measure(root, space, |known, space, _, context, style| {
                let Some(child) = context.copied() else {
                    return t::Size::ZERO;
                };
                let constraints = Constraints {
                    width: known.width.or_else(|| bound(space.width)),
                    height: known.height.or_else(|| bound(space.height)),
                    percent_width: bases.0,
                    percent_height: bases.1,
                    force_width: known.width,
                    force_height: known.height,
                };
                // Taffy's content-size probe (a flex or grid item's automatic
                // minimum) is at min-content (`content_minimum`).
                if (matches!(space.width, t::AvailableSpace::MinContent)
                    || matches!(space.height, t::AvailableSpace::MinContent))
                    && (style.size.width.tag() == taffy::style::CompactLength::LENGTH_TAG
                        || style.size.height.tag() == taffy::style::CompactLength::LENGTH_TAG)
                {
                    return self.content_minimum(child, constraints, known, space, style);
                }
                let size = self.measure(child, constraints);
                t::Size {
                    width: size.0,
                    height: size.1,
                }
            })
            .expect("retained tree is structurally valid");
    }
    /// `child` measured under `constraints` at min-content, with its
    /// automatic minimum in place of its own size along each axis taffy
    /// probes there with that size in points, which taffy left unknown,
    /// set aside: the smaller of that
    /// size and what its content needs (CSS's content size suggestion), as
    /// zgx's own flex lines weigh it (`automatic_minimum`). A percentage
    /// (`w_full`) is answered with the size as before: in a grid's sizing
    /// it is cyclic, and a wrapper filling its parent would lay out all it
    /// holds again at min-content on every change.
    #[cold]
    #[inline(never)]
    fn content_minimum(
        &mut self,
        child: NodeId,
        constraints: Constraints,
        known: t::Size<Option<f32>>,
        space: t::Size<t::AvailableSpace>,
        style: &t::Style,
    ) -> t::Size<f32> {
        let size = self.measure(child, constraints);
        let set = style.size;
        let probed = |known: Option<f32>, space: t::AvailableSpace, set: t::Dimension| {
            known.is_none()
                && matches!(space, t::AvailableSpace::MinContent)
                && set.tag() == taffy::style::CompactLength::LENGTH_TAG
        };
        let across = probed(known.width, space.width, set.width);
        let down = probed(known.height, space.height, set.height);
        let width = match across {
            true => self.automatic_minimum::<true>(child, constraints, true, size.0),
            false => size.0,
        };
        let height = match down {
            true => self.automatic_minimum::<true>(child, constraints, false, size.1),
            false => size.1,
        };
        t::Size { width, height }
    }
    /// Where the root's in-flow children end along its main axis (`down`:
    /// a column's), with their margins and its padding: its size when
    /// sized by its content.
    fn main_extent(
        &self,
        cache: &AdvancedLayoutCache,
        children: &[(NodeId, t::NodeId)],
        down: bool,
    ) -> f32 {
        let root = cache.tree.layout(cache.root).expect("computed root");
        let mut end = 0_f32;
        for &(child, key) in children {
            if self.node(child).style.absolute {
                continue;
            }
            let layout = cache.tree.layout(key).expect("computed child");
            end = end.max(match down {
                true => layout.location.y + layout.size.height + layout.margin.bottom,
                false => layout.location.x + layout.size.width + layout.margin.right,
            });
        }
        end + match down {
            true => root.padding.bottom + root.border.bottom,
            false => root.padding.right + root.border.right,
        }
    }
    /// Children resolve percentages against `bases` now: drop taffy's cached
    /// sizes of those that do, if the bases changed.
    #[inline(always)]
    fn rebase(
        &self,
        cache: &mut AdvancedLayoutCache,
        children: &[(NodeId, t::NodeId)],
        bases: (Option<f32>, Option<f32>),
    ) {
        if cache.bases == bases {
            return;
        }
        let (width, height) = (cache.bases.0 != bases.0, cache.bases.1 != bases.1);
        cache.bases = bases;
        for &(child, key) in children {
            // Its own percentages, as `percent_bases` says, cached with
            // what it reads (`reads_bits`): a load, not a look through
            // its styles, each time a parent's bases change.
            let (widths, heights) = self.own_percent_bases(child);
            if (width && widths) || (height && heights) {
                cache
                    .tree
                    .mark_dirty(key)
                    .expect("retained child invalidation");
            }
        }
        if self.any_size_calcs() {
            self.rebase_size_calcs(cache, children, bases);
        }
    }
    /// Whether any of `ids` takes a width from what it holds.
    #[cold]
    #[inline(never)]
    pub(super) fn any_content_sized(&self, ids: &[NodeId]) -> bool {
        ids.iter().any(|id| self.content_sized(*id))
    }
    /// Keep `parent`'s layout cache knowing whether a child takes a width
    /// from what it holds, as its child `id`'s sizes change.
    pub(super) fn content_sizes_changed(&mut self, parent: NodeId) {
        let ids = self.children_raw(self.node(parent)).clone();
        let sized = self.any_content_sized(&ids);
        if let Some(cache) = self.node_mut(parent).advanced_layout.as_deref_mut() {
            cache.content_sized = sized;
        }
    }
    /// Whether `id` takes a width from what it holds (`min-content` and the
    /// like), which its parent measures first.
    fn content_sized(&self, id: NodeId) -> bool {
        self.size_calcs(id).is_some_and(|sizes| {
            [&sizes.width, &sizes.min_width, &sizes.max_width]
                .into_iter()
                .flatten()
                .any(|size| size.intrinsic())
        })
    }
    /// Measure what those of `ids` sized by what they hold (`min-content`
    /// and the like) hold, and size them by it if that changed.
    #[cold]
    #[inline(never)]
    fn measure_content_widths(
        &mut self,
        cache: &mut AdvancedLayoutCache,
        children: &[(NodeId, t::NodeId)],
        bases: (Option<f32>, Option<f32>),
    ) {
        let probe = Constraints {
            percent_width: bases.0,
            percent_height: bases.1,
            ..Constraints::default()
        };
        for &(child, key) in children {
            if !self.content_sized(child) {
                continue;
            }
            let least = self.min_content(child, probe, true);
            let most = self.max_content_width(child, probe).max(least);
            if self.keep_content_widths(child, (least, most)) {
                let mut mapped = cache.tree.style(key).expect("retained style").clone();
                self.map_size_calcs(child, &mut mapped, bases);
                cache
                    .tree
                    .set_style(key, mapped)
                    .expect("retained style update");
            }
        }
    }
    /// `id`'s width laid out on one line. A size of its own from size math
    /// is set aside by its style, which has none (`w_calc`); one from points
    /// with a content limit is set aside here, its kept results with it,
    /// as `measure_unsized` does for `min_content`: a copy, so that
    /// `min_content` keeps it to itself, inlined. Its own largest width is
    /// set aside too: CSS's max-content is what it holds on one line, which
    /// a `max_w` then caps (`fit-content`'s min of it and the room), not a
    /// width its text wraps in first.
    fn max_content_width(&mut self, id: NodeId, probe: Constraints) -> f32 {
        let node = self.node_mut(id);
        let saved = (node.style.width.take(), node.style.width_percent.take());
        let saved_max = (
            node.style.max_width.take(),
            node.style.layout_options.clone(),
        );
        if let Some(options) = node.style.layout_options.as_mut()
            && options.max_width.is_some()
        {
            std::sync::Arc::make_mut(options).max_width = None;
        }
        let kept = (
            node.measurement.take(),
            std::mem::take(&mut node.alternates),
            std::mem::take(&mut node.sizes),
        );
        let width = self.measure(id, probe).0;
        let node = self.node_mut(id);
        (node.style.width, node.style.width_percent) = saved;
        (node.style.max_width, node.style.layout_options) = saved_max;
        (node.measurement, node.alternates, node.sizes) = kept;
        width
    }
    /// The sizes `ids` work out from the containing block, for new `bases`.
    #[cold]
    #[inline(never)]
    fn rebase_size_calcs(
        &self,
        cache: &mut AdvancedLayoutCache,
        children: &[(NodeId, t::NodeId)],
        bases: (Option<f32>, Option<f32>),
    ) {
        for &(child, key) in children {
            let mut mapped = cache.tree.style(key).expect("retained style").clone();
            if self.map_size_calcs(child, &mut mapped, bases) {
                cache
                    .tree
                    .set_style(key, mapped)
                    .expect("retained style update");
            }
        }
    }
    /// Resolved padding from the most recent layout, including percentages.
    pub fn padding(&self, id: NodeId) -> Insets {
        let constraints = self
            .node(id)
            .measurement
            .as_ref()
            .map_or(Constraints::default(), |m| m.constraints);
        self.resolved_padding(id, constraints)
    }
    fn resolved_padding(&self, id: NodeId, constraints: Constraints) -> Insets {
        let node = self.node(id);
        let mut padding = node
            .style
            .padding_edges
            .unwrap_or(Insets::all(node.style.padding));
        let Some(options) = node.style.layout_options.as_deref() else {
            return padding;
        };
        let basis = if node.parent.is_none() {
            Some(self.viewport.width)
        } else {
            constraints.percent_width
        };
        for (target, value) in [
            (&mut padding.left, options.padding.left),
            (&mut padding.right, options.padding.right),
            (&mut padding.top, options.padding.top),
            (&mut padding.bottom, options.padding.bottom),
        ] {
            if let Some(value) = value {
                *target = match value {
                    Length::Auto => 0.,
                    Length::Px(v) => finite(v),
                    Length::Percent(v) => percentage(Some(v), basis).unwrap_or(0.),
                }
                .max(0.);
            }
        }
        padding
    }
    pub(super) fn resolved_leaf_style(&self, id: NodeId, constraints: Constraints) -> Style {
        self.leaf_style_from(id, self.node(id).style.clone(), constraints)
    }
    /// `resolved_leaf_style` for a `FITS` node (`measure_fitting`): scroll
    /// content that fits its viewport (`SCROLL_FITS`) takes its style
    /// within the viewport's room first.
    #[cold]
    #[inline(never)]
    pub(super) fn fitting_leaf_style(&self, id: NodeId, constraints: Constraints) -> Style {
        let node = self.node(id);
        let mut style = node.style.clone();
        if node.scroll_copy && node.boxed & SCROLL_FITS != 0 {
            scroll_content_style(&mut style, &node.kind, constraints);
        }
        self.leaf_style_from(id, style, constraints)
    }
    /// `style`, `id`'s, with its limits and padding worked out against
    /// `constraints`' bases (`resolved_leaf_style`).
    #[inline(always)]
    fn leaf_style_from(&self, id: NodeId, mut style: Style, constraints: Constraints) -> Style {
        let Some(options) = style.layout_options.as_deref() else {
            return style;
        };
        let resolve = |value: Length, basis: Option<f32>| match value {
            Length::Auto => None,
            Length::Px(value) => Some(finite(value)),
            Length::Percent(value) => percentage(Some(value), basis),
        };
        for (target, value, basis) in [
            (
                &mut style.min_width,
                options.min_width,
                constraints.percent_width,
            ),
            (
                &mut style.max_width,
                options.max_width,
                constraints.percent_width,
            ),
            (
                &mut style.min_height,
                options.min_height,
                constraints.percent_height,
            ),
            (
                &mut style.max_height,
                options.max_height,
                constraints.percent_height,
            ),
        ] {
            if let Some(value) = value {
                *target = resolve(value, basis);
            }
        }
        style.padding_edges = Some(self.resolved_padding(id, constraints));
        style
    }
    /// Work the sizes `id` takes from its containing block out against
    /// `bases`, in its mapped style. With no base, one with a percentage is
    /// `auto`, as CSS has it. Whether it has any.
    #[cold]
    #[inline(never)]
    fn map_size_calcs(
        &self,
        id: NodeId,
        mapped: &mut t::Style,
        bases: (Option<f32>, Option<f32>),
    ) -> bool {
        let Some(sizes) = self.size_calcs(id) else {
            return false;
        };
        // Heights by what the box holds are its height at its width:
        // `auto`, as CSS lays most boxes out.
        let widths = self.content_widths(id);
        // `fit-content` fits an absolute box in the room its insets and
        // margins leave in its containing block (CSS 2 §10.3.7), not in
        // all of it.
        let room = match mapped.position {
            t::Position::Absolute => bases.0.map(|basis| absolute_room(mapped, basis)),
            t::Position::Relative => bases.0,
        };
        let set = |dimension: &mut t::Dimension,
                   size: &Option<std::sync::Arc<crate::size_calc::SizeCalc>>,
                   (basis, room),
                   content| {
            if let Some(size) = size {
                *dimension = size
                    .resolve_in(basis, room, content)
                    .map_or(t::Dimension::auto(), t::Dimension::length);
            }
        };
        let across = (bases.0, room);
        let down = (bases.1, bases.1);
        set(&mut mapped.size.width, &sizes.width, across, widths);
        set(&mut mapped.size.height, &sizes.height, down, None);
        set(&mut mapped.min_size.width, &sizes.min_width, across, widths);
        set(&mut mapped.max_size.width, &sizes.max_width, across, widths);
        set(&mut mapped.min_size.height, &sizes.min_height, down, None);
        set(&mut mapped.max_size.height, &sizes.max_height, down, None);
        true
    }
    /// Place `id` in its grid by name or line, if it has such a place.
    #[cold]
    #[inline(never)]
    fn map_grid_place(&self, id: NodeId, mapped: &mut t::Style) {
        let Some(place) = self.grid_place(id) else {
            return;
        };
        if let Some(column) = &place.column {
            mapped.grid_column = grid_lines(column);
        }
        if let Some(row) = &place.row {
            mapped.grid_row = grid_lines(row);
        }
    }
    /// Whether `node`'s own options have it laid out by taffy.
    #[inline(always)]
    pub(super) fn own_options_take_advanced_layout(node: &Node) -> bool {
        node.style.layout_options.as_deref().is_some_and(|options| {
            matches!(options.display, Some(ViewDisplay::Grid | ViewDisplay::None))
                || options.wrap.is_some()
                || options.reverse == Some(true)
                || options.gap_x.is_some()
                || options.gap_y.is_some()
                || options.align_content.is_some()
        })
    }
    /// Whether `child`'s options have its parent laid out by taffy.
    #[inline(always)]
    pub(super) fn child_takes_advanced_layout(&self, child: NodeId) -> bool {
        // A live node's child.
        self.tree_node(child)
            .style
            .layout_options
            .as_deref()
            .is_some_and(|options| {
                let mut options = *options;
                options.visible = None;
                options.clip_x = None;
                options.clip_y = None;
                // Its own alignment across: laid out here too, but
                // for a baseline.
                if options.align_self != Some(Align::Baseline) {
                    options.align_self = None;
                }
                !options.is_empty()
            })
    }
    pub(super) fn uses_advanced_layout(&self, id: NodeId) -> bool {
        // By reference: most nodes have no options, and a copy is ~170 bytes.
        let node = self.node(id);
        Self::own_options_take_advanced_layout(node)
            || node.style.align == Align::Baseline
            || self
                .children_raw(node)
                .iter()
                .any(|child| self.child_takes_advanced_layout(*child))
    }
    /// Whether `id` lays its children out in its place, its special bit
    /// asked first: most children have none.
    #[inline(always)]
    fn lays_out_in_place(&self, id: NodeId) -> bool {
        self.node(id).special.has(COLD) && self.is_display_contents(id)
    }
    pub(super) fn measure_hidden(&mut self, id: NodeId, constraints: Constraints) -> (f32, f32) {
        self.node_mut(id).advanced_layout = None;
        let ids = self.children_raw(self.node(id)).clone();
        // A width no laid out box is forced to, and equal to itself (a NaN
        // was not: no result measured with it was found again, and each
        // arranging of the parent measured the subtree afresh, to its
        // content's size at no width rather than this one's 0x0).
        let hidden = Constraints {
            force_width: Some(f32::INFINITY),
            ..Constraints::default()
        };
        let children = ids
            .into_iter()
            .map(|child| {
                // Unchanged since it was measured hidden, it measures the same.
                let node = self.node(child);
                let kept = node.dirty & LAYOUT == 0
                    && node
                        .measurement
                        .as_ref()
                        .is_some_and(|m| m.constraints == self.relevant(child, hidden));
                if !kept {
                    crate::deep(0, || self.measure_hidden(child, hidden));
                }
                (child, Rect::default(), hidden)
            })
            .collect::<Vec<_>>();
        let constraints = self.relevant(id, constraints);
        self.store_measurement(id, constraints, (0., 0.), children);
        (0., 0.)
    }
    pub(super) fn measure_advanced(
        &mut self,
        id: NodeId,
        layout: Layout,
        constraints: Constraints,
    ) -> (f32, f32) {
        let root_style = self.resolved_leaf_style(id, constraints);
        let root_options = root_style
            .layout_options
            .as_deref()
            .copied()
            .unwrap_or_default();
        if root_options.display == Some(ViewDisplay::None) {
            return self.measure_hidden(id, constraints);
        }
        let mut cache = self.node_mut(id).advanced_layout.take().unwrap_or_else(|| {
            let children = self.children_raw(self.node(id)).len();
            Box::new(AdvancedLayoutCache::new(children))
        });
        // The children it was laid out with last time, as most often: their
        // list is taken, not made again (and put back at the end).
        let raw = self.children_raw(self.node(id));
        let same = |order: &[(NodeId, t::NodeId)], ids: &[NodeId]| {
            order.len() == ids.len() && order.iter().zip(ids).all(|(o, id)| o.0 == *id)
        };
        let mut ids = Vec::new();
        let changed = if self.relative_count == 0 && same(&cache.order, raw) {
            false
        } else {
            ids = raw.clone();
            // Those whose containing block is further up are placed by it.
            self.relative_count == 0 || {
                ids.retain(|child| !self.escapes(*child));
                !same(&cache.order, &ids)
            }
        };
        // The tree holds the children it was last laid out with (`order`):
        // the same ones, none of its leaves has gone.
        if changed {
            let live: std::collections::HashSet<_> = ids.iter().copied().collect();
            let removed: Vec<_> = cache
                .nodes
                .keys()
                .filter(|id| !live.contains(id))
                .copied()
                .collect();
            for removed in removed {
                let (key, _) = cache.nodes.remove(&removed).unwrap();
                cache.tree.remove(key).expect("owned retained layout child");
            }
        }
        // A new list for new children: growing the old one in place would
        // copy what it held.
        let mut children = match changed {
            true => ids
                .iter()
                .map(|child| (*child, t::NodeId::from(0_u64)))
                .collect(),
            false => std::mem::take(&mut cache.order),
        };
        children.iter_mut().for_each(|(child, leaf)| {
            let child = &*child;
            *leaf = {
                let laid = self.laid_out_as(*child);
                let stacked =
                    layout == Layout::Overlay && root_options.display != Some(ViewDisplay::Grid);
                let stamp = Mapped {
                    writes: self.node(*child).style_writes,
                    laid,
                    laid_writes: self.node(laid).style_writes,
                    stacked,
                };
                let bases = cache.bases;
                let map = |scene: &Self| {
                    let mut mapped = style(&scene.node(*child).style, Layout::Column, true);
                    if scene.node(*child).style.layout_options.is_some() {
                        scene.map_size_calcs(*child, &mut mapped, bases);
                        scene.map_grid_place(*child, &mut mapped);
                    }
                    // A replaced box's own unsized drawing fills it, as
                    // where zgx lays it out (`drawing_fill`).
                    if scene.node(*child).boxed & super::DRAWING != 0
                        && mapped.size == t::Size::auto()
                    {
                        mapped.size = t::Size::from_percent(1., 1.);
                    }
                    // A `contents` child clips as the child it lays out as.
                    mapped.overflow =
                        overflow(super::clips(&scene.node(laid).style) || scene.cuts_text(laid));
                    if stacked {
                        mapped = stacked_style(mapped);
                    }
                    mapped
                };
                if let Some((key, last)) = cache.nodes.get_mut(child) {
                    let key = *key;
                    // Mapped from the same styles: the leaf's style as it is.
                    if *last != stamp {
                        *last = stamp;
                        let mapped = map(self);
                        // Read from the style just mapped: most children
                        // are in flow, and pay no look-up for it.
                        if mapped.position == t::Position::Absolute {
                            cache.absolute_content |= self.content_height_absolute(*child);
                        }
                        if cache.tree.style(key).expect("retained style") != &mapped {
                            cache
                                .tree
                                .set_style(key, mapped)
                                .expect("retained style update");
                        }
                    }
                    if self.node(*child).dirty & LAYOUT != 0 {
                        cache
                            .tree
                            .mark_dirty(key)
                            .expect("retained child invalidation");
                    }
                    key
                } else {
                    let mapped = map(self);
                    if mapped.position == t::Position::Absolute {
                        cache.absolute_content |= self.content_height_absolute(*child);
                    }
                    let key = cache
                        .tree
                        .new_leaf_with_context(mapped, *child)
                        .expect("retained leaf");
                    cache.nodes.insert(*child, (key, stamp));
                    key
                }
            };
        });
        let root = cache.root;
        if changed {
            // A child's sizes change it too (`Scene::set_size_calcs`).
            cache.content_sized = self.any_size_calcs() && self.any_content_sized(&ids);
            let keys: Vec<_> = children.iter().map(|(_, key)| *key).collect();
            cache
                .tree
                .set_children(root, &keys)
                .expect("retained children");
        }
        let mut mapping_options = root_options;
        mapping_options.padding = Default::default();
        mapping_options.min_width = None;
        mapping_options.max_width = None;
        mapping_options.min_height = None;
        mapping_options.max_height = None;
        let mut mapped = style_with(&root_style, mapping_options, layout, false);
        // A stacking overlay's one track each way (`stacked_tracks`), or a
        // template's in their place.
        let mut stacked_root =
            layout == Layout::Overlay && root_options.display != Some(ViewDisplay::Grid);
        if let Some(template) = self.grid_template(id) {
            if stacked_root {
                stacked_root = false;
                (mapped.grid_template_columns, mapped.grid_template_rows) = one_track_each_way();
            }
            grid_template(&mut mapped, template);
        }
        mapped.position = t::Position::Relative;
        mapped.margin = taffy::style_helpers::zero();
        mapped.inset = t::Rect::auto();
        // Inside its size, around its padding (border-box); its absolute
        // children's insets count from inside it.
        let border = self.layout_border(id);
        mapped.border = t::Rect {
            left: t::LengthPercentage::length(border.left),
            right: t::LengthPercentage::length(border.right),
            top: t::LengthPercentage::length(border.top),
            bottom: t::LengthPercentage::length(border.bottom),
        };
        mapped.size.width = constraints
            .force_width
            .or(root_style.width)
            .or_else(|| percentage(root_style.width_percent, constraints.percent_width))
            .map_or(t::Dimension::auto(), |v| dim(Length::Px(v)));
        mapped.size.height = constraints
            .force_height
            .or(root_style.height)
            .or_else(|| percentage(root_style.height_percent, constraints.percent_height))
            .map_or(t::Dimension::auto(), |v| dim(Length::Px(v)));
        // An overlay sized by its content is as large as its largest in-flow
        // child, measured within its content box (as the ordinary path
        // does); its one grid area is then definite, and its children align
        // and stretch in it.
        if layout == Layout::Overlay
            && root_options.display != Some(ViewDisplay::Grid)
            && (mapped.size.width.is_auto() || mapped.size.height.is_auto())
        {
            let padding = self.resolved_padding(id, constraints);
            let inset_w = padding.left + padding.right + border.left + border.right;
            let inset_h = padding.top + padding.bottom + border.top + border.bottom;
            let (known_w, known_h) = (
                mapped.size.width.into_option(),
                mapped.size.height.into_option(),
            );
            let room = |known: Option<f32>, available: Option<f32>, inset: f32| {
                known.or(available).map(|v| (v - inset).max(0.))
            };
            let natural_constraints = Constraints {
                width: room(known_w, constraints.width, inset_w),
                height: room(known_h, constraints.height, inset_h),
                percent_width: known_w.map(|v| (v - inset_w).max(0.)),
                percent_height: known_h.map(|v| (v - inset_h).max(0.)),
                ..Default::default()
            };
            let mut natural = (0_f32, 0_f32);
            for &(child, _) in &children {
                let (absolute, margin) = {
                    let style = &self.node(child).style;
                    (style.absolute, style.margin)
                };
                if absolute {
                    continue;
                }
                let size = self.measure(child, natural_constraints);
                natural.0 = natural.0.max(size.0 + margin.left + margin.right);
                natural.1 = natural.1.max(size.1 + margin.top + margin.bottom);
            }
            if mapped.size.width.is_auto() {
                mapped.size.width = dim(Length::Px(natural.0 + inset_w));
            }
            if mapped.size.height.is_auto() {
                mapped.size.height = dim(Length::Px(natural.1 + inset_h));
            }
        }
        let auto_width = mapped.size.width.is_auto();
        let held = cache.tree.style_mut(root).expect("retained root style");
        let same = match stacked_root {
            true => stacked_tracks(held, &mut mapped),
            false => held == &mapped,
        };
        if !same {
            cache
                .tree
                .set_style(root, mapped)
                .expect("retained root style update");
        }
        // Percentages count from the content box: inside padding and border.
        let padding = {
            let p = self.resolved_padding(id, constraints);
            Insets {
                top: p.top.max(0.) + border.top,
                right: p.right.max(0.) + border.right,
                bottom: p.bottom.max(0.) + border.bottom,
                left: p.left.max(0.) + border.left,
            }
        };
        let mut child_percent_width = constraints
            .force_width
            .or(root_style.width)
            .or_else(|| percentage(root_style.width_percent, constraints.percent_width))
            .map(|width| (width - padding.left - padding.right).max(0.));
        let child_percent_height = constraints
            .force_height
            .or(root_style.height)
            .or_else(|| percentage(root_style.height_percent, constraints.percent_height))
            .map(|height| (height - padding.top - padding.bottom).max(0.));
        // A root of auto width learns it from its children, measured before
        // it is known: their percentage widths resolve to nothing and their
        // text lays out unwrapped, so the heights it keeps are one-line
        // heights. A second pass at the width found gives them their basis:
        // a capped bubble is as tall as the text it wraps.
        let column = !matches!(
            cache
                .tree
                .style(root)
                .expect("retained root style")
                .flex_direction,
            t::FlexDirection::Row | t::FlexDirection::RowReverse
        );
        let grid = root_options.display == Some(ViewDisplay::Grid);
        let flex = root_options.display.unwrap_or_default() == ViewDisplay::Flex
            && root_options.wrap.is_none();
        for pass in 0..2 {
            let available_space = t::Size {
                width: available(constraints.width),
                height: available(constraints.height),
            };
            let bases = (child_percent_width, child_percent_height);
            self.compute_retained(&mut cache, &children, available_space, bases);
            if pass == 1 || !auto_width {
                break;
            }
            let mut found = cache.tree.layout(root).expect("computed root").size.width;
            if !column && flex {
                found = found.max(self.main_extent(&cache, &children, false));
            }
            // Taffy lays an auto-width root out at its longest line's length,
            // as a parent that sizes it would first; shrunk to fit here, it
            // is no wider than the room given unless its content cannot
            // shrink (CSS fit-content: max-content, at most the room, at
            // least min-content). A wrapping row in a narrower column wraps.
            if let Some(room) = constraints.width
                && found > room + 0.01
            {
                let least_space = t::Size {
                    width: t::AvailableSpace::MinContent,
                    ..available_space
                };
                let bases = (None, child_percent_height);
                self.compute_retained(&mut cache, &children, least_space, bases);
                let least = cache.tree.layout(root).expect("computed root").size.width;
                found = found.min(least.max(room));
            }
            let mut fixed = cache.tree.style(root).expect("retained root style").clone();
            fixed.size.width = t::Dimension::length(found);
            cache
                .tree
                .set_style(root, fixed)
                .expect("retained root style update");
            child_percent_width = Some((found - padding.left - padding.right).max(0.));
        }
        // An auto height probed at max-content: taffy sizes it from each
        // item's contribution, which a negative margin (a layout animation
        // growing a box open) turns into a vast shrink, collapsing the
        // column while placing its items right. It is as tall as where they
        // end, as a definite probe finds.
        if column
            && flex
            && constraints.height.is_none()
            && cache
                .tree
                .style(root)
                .expect("retained root style")
                .size
                .height
                .is_auto()
        {
            let extent = self.main_extent(&cache, &children, true);
            if extent > cache.tree.layout(root).expect("computed root").size.height + 0.01 {
                let mut fixed = cache.tree.style(root).expect("retained root style").clone();
                fixed.size.height = t::Dimension::length(extent);
                cache
                    .tree
                    .set_style(root, fixed)
                    .expect("retained root style update");
                let available_space = t::Size {
                    width: available(constraints.width),
                    height: available(constraints.height),
                };
                let bases = (child_percent_width, child_percent_height);
                self.compute_retained(&mut cache, &children, available_space, bases);
            }
        }
        let root_layout = *cache.tree.layout(root).expect("computed root");
        let inner_width = (root_layout.size.width
            - root_layout.padding.left
            - root_layout.padding.right
            - root_layout.border.left
            - root_layout.border.right)
            .max(0.);
        let inner_height = (root_layout.size.height
            - root_layout.padding.top
            - root_layout.padding.bottom
            - root_layout.border.top
            - root_layout.border.bottom)
            .max(0.);
        let mut place = |child: NodeId, child_layout: t::Layout, percent: (f32, f32)| {
            let child_constraints = Constraints {
                width: Some(child_layout.size.width),
                height: Some(child_layout.size.height),
                percent_width: Some(percent.0),
                percent_height: Some(percent.1),
                force_width: Some(child_layout.size.width),
                force_height: Some(child_layout.size.height),
            };
            if self
                .node(child)
                .style
                .layout_options
                .as_deref()
                .is_some_and(|options| options.display == Some(ViewDisplay::None))
            {
                self.measure_hidden(child, child_constraints);
            } else {
                self.measure(child, child_constraints);
            }
            (
                child,
                Rect::new(
                    child_layout.location.x,
                    child_layout.location.y,
                    child_layout.size.width,
                    child_layout.size.height,
                ),
                child_constraints,
            )
        };
        let positions = match grid {
            _ if cache.absolute_content => {
                let inner = (inner_width, inner_height);
                self.place_absolute_content(&mut cache, grid, ids, &children, inner)
            }
            // A grid item's percentages count from its area, as taffy
            // placed it in it.
            true => children
                .iter()
                .map(|&(child, key)| {
                    let (child_layout, area) = cache.tree.layout_in_grid(key);
                    place(child, *child_layout, (area.width, area.height))
                })
                .collect(),
            false => children
                .iter()
                .map(|&(child, key)| {
                    let child_layout = *cache.tree.layout(key).expect("computed child");
                    place(child, child_layout, (inner_width, inner_height))
                })
                .collect(),
        };
        cache.order = children;
        let size = (root_layout.size.width, root_layout.size.height);
        self.store_measurement(id, constraints, size, positions);
        self.node_mut(id).advanced_layout = Some(cache);
        size
    }
    /// The children `ids` (taffy's `children`) measured where taffy placed
    /// them, as `measure_advanced` places them, but an absolute box as tall
    /// as what it holds is not forced to that height
    /// (`content_height_absolute`). That height, which taffy gives back as
    /// its size, is no definite height (CSS): a percentage height in it is
    /// its content's, as Chrome lays it out. Apart, out of line: placing
    /// every other container's children reads no child's position.
    #[cold]
    #[inline(never)]
    fn place_absolute_content(
        &mut self,
        cache: &mut AdvancedLayoutCache,
        grid: bool,
        ids: Vec<NodeId>,
        children: &[t::NodeId],
        inner: (f32, f32),
    ) -> Vec<(NodeId, Rect, Constraints)> {
        let mut any = false;
        let positions = ids
            .into_iter()
            .zip(children)
            .map(|(child, &key)| {
                let (child_layout, percent) = match grid {
                    true => {
                        let (layout, area) = cache.tree.layout_in_grid(key);
                        (*layout, (area.width, area.height))
                    }
                    false => (*cache.tree.layout(key).expect("computed child"), inner),
                };
                let content = self.content_height_absolute(child);
                any |= content;
                let child_constraints = Constraints {
                    width: Some(child_layout.size.width),
                    height: Some(child_layout.size.height),
                    percent_width: Some(percent.0),
                    percent_height: Some(percent.1),
                    force_width: Some(child_layout.size.width),
                    force_height: (!content).then_some(child_layout.size.height),
                };
                if self
                    .node(child)
                    .style
                    .layout_options
                    .as_deref()
                    .is_some_and(|options| options.display == Some(ViewDisplay::None))
                {
                    self.measure_hidden(child, child_constraints);
                } else {
                    self.measure(child, child_constraints);
                }
                (
                    child,
                    Rect::new(
                        child_layout.location.x,
                        child_layout.location.y,
                        child_layout.size.width,
                        child_layout.size.height,
                    ),
                    child_constraints,
                )
            })
            .collect();
        cache.absolute_content = any;
        positions
    }
    /// Whether `id` is placed absolutely with the height of what it holds:
    /// none of its own, from an aspect ratio, or between a top and a bottom
    /// inset (`place_absolute_content`).
    #[cold]
    #[inline(never)]
    fn content_height_absolute(&self, id: NodeId) -> bool {
        let style = &self.node(id).style;
        style.absolute
            && style.height.is_none()
            && style.height_percent.is_none()
            && style.layout_options.as_deref().is_none_or(|o| {
                o.aspect_ratio.is_none() && (o.inset.top.is_none() || o.inset.bottom.is_none())
            })
            && self.size_calcs(id).is_none_or(|c| c.height.is_none())
    }
    /// `ids` with each laid out in its place (`set_display_contents`)
    /// replaced by its children, theirs too, in document order.
    #[cold]
    #[inline(never)]
    pub(super) fn flatten(&self, ids: &[NodeId]) -> Vec<NodeId> {
        let mut out = Vec::with_capacity(ids.len());
        for child in ids {
            if self.lays_out_in_place(*child) {
                let inner = self.children_raw(self.node(*child)).clone();
                out.extend(self.flatten(&inner));
            } else if self.flat_item(*child) {
                // A contents node over one that is: the parent's flow takes
                // that one's; what lies over it is placed in `fold_level`.
                let lead = *self.children_raw(self.node(*child)).last().unwrap();
                out.extend(self.flatten(&[lead]));
            } else {
                out.push(*child);
            }
        }
        out
    }
    /// The places `positions` gives the children laid out in their
    /// parents' place (`flatten`'s order), back under those parents: each
    /// such parent placed around its own, which it holds measured relative
    /// to it, as `arrange` walks the tree. Children placed by an ancestor
    /// further up (`escapes`) aren't among them.
    #[cold]
    #[inline(never)]
    pub(super) fn fold_flat(
        &mut self,
        id: NodeId,
        mut positions: Vec<ChildPlacement>,
        split: usize,
        inner: (f32, f32),
    ) -> Vec<ChildPlacement> {
        // Each part in document order: a column or row places its absolute
        // children, from `split`, after the rest.
        let last = positions.split_off(split);
        let mut placed = [
            positions.into_iter().peekable(),
            last.into_iter().peekable(),
        ];
        let ids = self.children_raw(self.node(id)).clone();
        self.fold_level(&ids, &mut placed, inner)
    }
    fn fold_level(
        &mut self,
        ids: &[NodeId],
        placed: &mut [std::iter::Peekable<std::vec::IntoIter<ChildPlacement>>; 2],
        inner: (f32, f32),
    ) -> Vec<ChildPlacement> {
        let mut out = Vec::with_capacity(ids.len());
        for child in ids {
            if self.lays_out_in_place(*child) {
                let own = self.children_raw(self.node(*child)).clone();
                let held = self.fold_level(&own, placed, inner);
                // Its box spans what it holds.
                let span = held
                    .iter()
                    .map(|(_, rect, _)| *rect)
                    .reduce(|a, b| a.union(b))
                    .unwrap_or_default();
                let held = held
                    .into_iter()
                    .map(|(node, rect, c)| {
                        (
                            node,
                            Rect::new(rect.x - span.x, rect.y - span.y, rect.width, rect.height),
                            c,
                        )
                    })
                    .collect();
                let constraints = Constraints {
                    width: Some(span.width),
                    height: Some(span.height),
                    percent_width: Some(inner.0),
                    percent_height: Some(inner.1),
                    force_width: Some(span.width),
                    force_height: Some(span.height),
                };
                let constraints = self.relevant(*child, constraints);
                self.store_measurement(*child, constraints, (span.width, span.height), held);
                out.push((*child, span, constraints));
            } else if self.flat_item(*child) {
                // A contents node over one laid out in its place: its box is
                // that one's, and what it holds before it lies over it, at
                // its margins, sized within it (`measure_contents`).
                let own = self.children_raw(self.node(*child)).clone();
                let lead = *own.last().unwrap();
                let held = self.fold_level(&[lead], placed, inner);
                let (span, lead_constraints) = held
                    .first()
                    .map_or((Rect::default(), Constraints::default()), |(_, r, c)| {
                        (*r, *c)
                    });
                let mut children = Vec::with_capacity(own.len());
                for node in own {
                    if node == lead {
                        children.push((
                            lead,
                            Rect::new(0., 0., span.width, span.height),
                            lead_constraints,
                        ));
                        continue;
                    }
                    let margin = self.node(node).style.margin;
                    let within = Constraints {
                        width: Some((span.width - margin.left - margin.right).max(0.)),
                        height: Some((span.height - margin.top - margin.bottom).max(0.)),
                        percent_width: Some(span.width),
                        percent_height: Some(span.height),
                        ..Constraints::default()
                    };
                    let (w, h) = self.measure(node, within);
                    children.push((node, Rect::new(margin.left, margin.top, w, h), within));
                }
                let constraints = Constraints {
                    width: Some(span.width),
                    height: Some(span.height),
                    percent_width: Some(inner.0),
                    percent_height: Some(inner.1),
                    force_width: Some(span.width),
                    force_height: Some(span.height),
                };
                let constraints = self.relevant(*child, constraints);
                self.store_measurement(*child, constraints, (span.width, span.height), children);
                out.push((*child, span, constraints));
            } else {
                for part in placed.iter_mut() {
                    if part.peek().is_some_and(|(node, ..)| node == child) {
                        out.extend(part.next());
                        break;
                    }
                }
            }
        }
        out
    }
}

impl Scene {
    /// Where absolute node `id`'s new style puts it in its parent, if that
    /// only moves it (`invalidate_absolute_restyled`): of a fixed size, placed
    /// by its parent's layout, it maps as that layout last mapped it (its
    /// leaf's style in its parent's tree) but for its insets, which place it
    /// in points (a thumb's `top` as its list scrolls). Worked out as that
    /// layout places it, from the inset that does (its start's if set, else
    /// its end's), and only if the insets it had give where it is now.
    #[cold]
    #[inline(never)]
    pub(super) fn inset_move_laid(&self, id: NodeId) -> Option<((f32, f32), t::Style)> {
        use taffy::style::CompactLength;
        let node = self.node(id);
        let given = &node.style;
        let fixed = given.absolute
            && given.width.is_some()
            && given.height.is_some()
            && !given.intrinsic_width
            && !given.intrinsic_height
            && given.width_percent.is_none()
            && given.height_percent.is_none();
        if !fixed
            || node.special.any()
            || node.dirty & LAYOUT != 0
            // `way`'s answer, written out: one more caller of it changes
            // how it compiles, and with it `set_style_within`.
            || !laid_out_as_given(
                given,
                Way {
                    own: node.rtl,
                    parent: node.parent.is_some_and(|parent| self.tree_node(parent).rtl),
                },
            )
            || self.given_styles.contains_key(&id)
            || self.containing_block(id).is_some()
        {
            return None;
        }
        let parent = node.parent?;
        let held = self.node(parent);
        if held.special.any() || held.dirty & LAYOUT != 0 {
            return None;
        }
        let layout = match held.kind {
            NodeKind::Container(layout) | NodeKind::Panel { layout, .. } => layout,
            _ => return None,
        };
        let cache = held.advanced_layout.as_deref()?;
        let (key, _) = cache.nodes.get(&id)?;
        let was = cache.tree.style(*key).ok()?;
        // Its new style, mapped as its parent's layout maps it.
        let mut now = style(given, Layout::Column, true);
        if given.layout_options.is_some() {
            self.map_size_calcs(id, &mut now, cache.bases);
            self.map_grid_place(id, &mut now);
        }
        let laid = self.laid_out_as(id);
        now.overflow = overflow(super::clips(&self.node(laid).style) || self.cuts_text(laid));
        let display = held.style.layout_options.as_deref().and_then(|o| o.display);
        if layout == Layout::Overlay && display != Some(ViewDisplay::Grid) {
            now = stacked_style(now);
        }
        if was.inset == now.inset {
            return None;
        }
        // The same but for its insets.
        let mut same = now.clone();
        same.inset = was.inset;
        if same != *was {
            return None;
        }
        let size = node.measurement.as_ref()?.size;
        let room = held.measurement.as_ref()?.size;
        let &(_, rect, _) = held
            .measurement
            .as_ref()?
            .children
            .iter()
            .find(|(child, ..)| *child == id)?;
        let border = self.layout_border(parent);
        // An inset or margin in points: unset, a length, or not this.
        let points = |value: t::LengthPercentageAuto| -> Option<Option<f32>> {
            if value.is_auto() {
                return Some(None);
            }
            let raw = value.into_raw();
            (raw.tag() == CompactLength::LENGTH_TAG).then_some(Some(raw.value()))
        };
        // Along one axis: from its start, or from its end, as its parent's
        // layout places it (`perform_absolute_layout_on_absolute_children`).
        let along =
            |inset: [Option<f32>; 2], edges: [f32; 2], margins: [f32; 2], room: f32, size: f32| {
                match inset {
                    [Some(start), _] => Some(start + edges[0] + margins[0]),
                    [None, Some(end)] => Some(room - edges[1] - size - end - margins[1]),
                    [None, None] => None,
                }
            };
        let axis = |was: [t::LengthPercentageAuto; 2],
                    now: [t::LengthPercentageAuto; 2],
                    edges: [f32; 2],
                    margins: [t::LengthPercentageAuto; 2],
                    room: f32,
                    size: f32,
                    at: f32|
         -> Option<f32> {
            if was == now {
                return Some(at);
            }
            let margins = [
                points(margins[0])?.unwrap_or(0.),
                points(margins[1])?.unwrap_or(0.),
            ];
            let (was, now) = (
                [points(was[0])?, points(was[1])?],
                [points(now[0])?, points(now[1])?],
            );
            // Placed so now, or not by its insets alone.
            (along(was, edges, margins, room, size)? == at).then_some(())?;
            along(now, edges, margins, room, size)
        };
        let (a, b, m) = (was.inset, now.inset, now.margin);
        let now = now.clone();
        // An automatic margin centres it: not by its insets alone.
        if [m.left, m.right, m.top, m.bottom]
            .into_iter()
            .any(|m| m.is_auto())
        {
            return None;
        }
        let x = axis(
            [a.left, a.right],
            [b.left, b.right],
            [border.left, border.right],
            [m.left, m.right],
            room.0,
            size.0,
            rect.x,
        )?;
        let y = axis(
            [a.top, a.bottom],
            [b.top, b.bottom],
            [border.top, border.bottom],
            [m.top, m.bottom],
            room.1,
            size.1,
            rect.y,
        )?;
        Some(((x, y), now))
    }
    /// After `move_by_insets`: `id`'s leaf in its parent's tree takes its new
    /// style, as mapped (`inset_move_laid`), so that the next move compares
    /// with where it now is, and the parent's next layout places it there.
    #[cold]
    #[inline(never)]
    pub(super) fn moved_leaf_style(&mut self, parent: NodeId, id: NodeId, now: t::Style) {
        let writes = self.node(id).style_writes;
        let Some(cache) = self.node_mut(parent).advanced_layout.as_deref_mut() else {
            return;
        };
        if let Some((key, last)) = cache.nodes.get_mut(&id) {
            let key = *key;
            last.writes = writes;
            let _ = cache.tree.set_style(key, now);
        }
    }
}

/// Scroll content's `style` within its viewport's room (`constraints`'
/// bases, `relevant_to_in_place`): across, it fills the viewport unless
/// it sizes itself; along the way it scrolls, it is at least as long as the
/// viewport, as a CSS scroll container lays its content out in all of its
/// box (what grows, an auto margin or `justify` fills a view its content
/// doesn't). With no room given (`scroll_natural`), its content's size.
#[cold]
#[inline(never)]
pub(super) fn scroll_content_style(style: &mut Style, kind: &NodeKind, constraints: Constraints) {
    let horizontal = matches!(kind, NodeKind::Container(Layout::Row));
    let (along, across) = match horizontal {
        true => (constraints.percent_width, constraints.percent_height),
        false => (constraints.percent_height, constraints.percent_width),
    };
    let (min, size, size_percent) = match horizontal {
        true => (
            &mut style.min_width,
            &mut style.height,
            style.height_percent,
        ),
        false => (&mut style.min_height, &mut style.width, style.width_percent),
    };
    if let Some(room) = along {
        *min = Some(min.map_or(room, |own| own.max(room)));
    }
    if size.is_none() && size_percent.is_none() {
        *size = across;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_retained_child_restyled_either_way_lays_out_as_a_fresh_one() {
        // A row with a gap (laid out by taffy) of three boxes; the middle
        // one's width given as `widths` says, and its box (`set_box`) or its
        // style (`set_style`) changed after the first layout.
        let build = |width: f32| {
            let mut scene = Scene::new(500., 300.);
            let row = scene.append(
                scene.root(),
                NodeKind::Container(Layout::Row),
                Style {
                    layout_options: Some(Arc::new(crate::layout::LayoutOptions {
                        gap_x: Some(Length::Px(6.)),
                        ..Default::default()
                    })),
                    ..Default::default()
                },
            );
            let boxes: Vec<_> = [20., width, 30.]
                .into_iter()
                .map(|width| {
                    scene.append(
                        row,
                        NodeKind::Container(Layout::Column),
                        Style {
                            width: Some(width),
                            height: Some(10.),
                            ..Default::default()
                        },
                    )
                })
                .collect();
            scene.flush();
            (scene, row, boxes)
        };
        let (mut scene, row, boxes) = build(40.);
        let mut kept = None;
        for (i, width) in [55., 12., 80., 33.].into_iter().enumerate() {
            let mut style = scene.style(boxes[1]);
            style.width = Some(width);
            match i % 2 {
                0 => scene.set_box(boxes[1], &style, &mut kept),
                _ => scene.set_style(boxes[1], style),
            }
            scene.flush();
            let (fresh, fresh_row, fresh_boxes) = build(width);
            assert_eq!(scene.bounds(row), fresh.bounds(fresh_row), "at {width}");
            for (id, fresh_id) in boxes.iter().zip(&fresh_boxes) {
                assert_eq!(scene.bounds(*id), fresh.bounds(*fresh_id), "at {width}");
            }
        }
    }
    #[test]
    fn advanced_cache_survives_changes_and_removes_stale_children() {
        let mut scene = Scene::new(500., 300.);
        let root = scene.root();
        let grid = scene.append(
            root,
            NodeKind::Container(Layout::Column),
            Style {
                width: Some(300.),
                height: Some(200.),
                layout_options: Some(Arc::new(crate::layout::LayoutOptions {
                    display: Some(ViewDisplay::Grid),
                    columns: Some(2),
                    ..Default::default()
                })),
                ..Default::default()
            },
        );
        let first = scene.append(
            grid,
            NodeKind::Container(Layout::Column),
            Style {
                height: Some(20.),
                ..Default::default()
            },
        );
        let second = scene.append(
            grid,
            NodeKind::Container(Layout::Column),
            Style {
                height: Some(30.),
                ..Default::default()
            },
        );
        scene.flush();
        let cache = scene.node(grid).advanced_layout.as_ref().unwrap();
        let pointer = (&**cache) as *const AdvancedLayoutCache;
        let second_key = cache.nodes[&second].0;
        assert!(scene.node(first).advanced_layout.is_none());
        assert_eq!(scene.flush().layout_nodes, 0);
        let mut style = scene.style(first);
        style.height = Some(40.);
        scene.set_style(first, style);
        scene.flush();
        assert_eq!(
            (&**scene.node(grid).advanced_layout.as_ref().unwrap()) as *const AdvancedLayoutCache,
            pointer
        );
        assert_eq!(
            scene.node(grid).advanced_layout.as_ref().unwrap().nodes[&second].0,
            second_key
        );
        scene.remove(first);
        scene.flush();
        let cache = scene.node(grid).advanced_layout.as_ref().unwrap();
        assert!(!cache.nodes.contains_key(&first));
        assert_eq!(cache.nodes.len(), 1);
        assert_eq!(cache.nodes[&second].0, second_key);
    }
}
