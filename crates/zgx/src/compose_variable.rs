//! Reactive variable-height virtualization, sharing retained component ownership.
use super::*;
use crate::virtual_list::{HeightError, HeightIndex, THINNEST_ROW};
use std::cell::Cell;

/// Cloneable indexed heights with logarithmic point updates and no whole-index clones.
///
/// Heights belong to positions; callers must reorder them with their data. A point
/// update preserves the viewport's first visible index and intra-row offset.
/// Count changes preserve/clamp the pixel offset, unless the list's keys find its
/// anchor row moved (`variable_virtual_list`). `variable_virtual_list` uses
/// supplied allocations; `measured_virtual_list` updates this cache from mounted
/// natural content and permanently applies a one-pixel allocation floor.
#[derive(Clone)]
pub struct VariableHeights {
    index: Rc<RefCell<HeightIndex>>,
    revision: Signal<u64>,
    end: Rc<Cell<bool>>,
    /// Bumped as rows may have become other rows (not as they resize): a
    /// list's rows kept out of view find their places again.
    structure: Rc<Cell<u64>>,
    /// A list over it keeps rows (`crate::spare`).
    keeps: Rc<Cell<bool>>,
}
impl VariableHeights {
    /// `count` rows, each `estimate` tall until measured. Panics if `estimate`
    /// isn't finite and positive.
    pub fn new(runtime: &Runtime, count: usize, estimate: f32) -> Self {
        Self::try_new(runtime, count, estimate).expect("valid variable row heights")
    }
    /// `count` rows, each `estimate` tall until measured, or an error if
    /// `estimate` isn't finite and positive.
    pub fn try_new(runtime: &Runtime, count: usize, estimate: f32) -> Result<Self, HeightError> {
        Ok(Self {
            index: Rc::new(RefCell::new(HeightIndex::try_new(count, estimate)?)),
            revision: runtime.signal(0),
            end: Default::default(),
            structure: Default::default(),
            keeps: Default::default(),
        })
    }
    /// Keep a viewport resting at the end there through height and count
    /// changes, instead of anchoring its first visible row: a chat
    /// transcript that follows new messages and stays put while offscreen
    /// estimates above it are measured.
    pub fn anchor_end(self) -> Self {
        self.end.set(true);
        self
    }
    /// Update many heights, passing once.
    pub fn set_heights(&self, rows: &[(usize, f32)]) {
        let mut changed = false;
        {
            let mut index = self.index.borrow_mut();
            for (row, height) in rows {
                changed |= index.set_height(*row, *height).unwrap_or(false);
            }
        }
        if changed {
            self.changed();
        }
    }
    fn changed(&self) {
        self.revision
            .update(|revision| *revision = revision.wrapping_add(1));
    }
    /// Update one finite positive height. Once mounted in measured mode, values
    /// below one logical pixel clamp to one, including offscreen estimates.
    pub fn set_height(&self, index: usize, height: f32) -> Result<bool, HeightError> {
        let changed = self.index.borrow_mut().set_height(index, height)?;
        if changed {
            self.changed();
        }
        Ok(changed)
    }
    /// Change the number of rows: existing heights stay, added rows take the
    /// estimate. Returns whether the count changed.
    pub fn resize(&self, count: usize) -> Result<bool, HeightError> {
        let changed = self.index.borrow_mut().resize(count)?;
        if changed {
            self.structure.set(self.structure.get().wrapping_add(1));
            self.changed();
        }
        Ok(changed)
    }
    /// Replace every height at once, in linear time: for data replaced or
    /// reordered wholesale.
    pub fn replace(&self, heights: impl IntoIterator<Item = f32>) -> Result<(), HeightError> {
        self.index.borrow_mut().replace(heights)?;
        self.structure.set(self.structure.get().wrapping_add(1));
        self.changed();
        Ok(())
    }
    /// The number of rows, read reactively.
    pub fn len(&self) -> usize {
        self.revision.get();
        self.index.borrow().count()
    }
    /// Whether there are no rows.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// Row `index`'s height, if it exists.
    pub fn row_height(&self, index: usize) -> Option<f32> {
        self.revision.get();
        self.index.borrow().row_height(index)
    }
    /// How far down the list row `index` starts.
    pub fn row_offset(&self, index: usize) -> f32 {
        self.revision.get();
        self.index.borrow().row_offset(index)
    }
    /// The height of all the rows together.
    pub fn content_height(&self) -> f32 {
        self.revision.get();
        self.index.borrow().content_height()
    }
    /// The row at `offset` down the list (see [`HeightIndex::row_at`]).
    pub fn row_at(&self, offset: f32) -> Option<usize> {
        self.revision.get();
        self.index.borrow().row_at(offset)
    }
}
#[cfg(feature = "dom")]
impl VariableHeights {
    /// Measured rows' one-pixel floor, as a measured list applies it.
    pub(crate) fn floor_measured(&self) {
        if self.index.borrow_mut().enforce_minimum(1.) {
            self.changed();
        }
    }
    /// Whether a viewport resting at its end stays there (`anchor_end`).
    pub(crate) fn anchors_end(&self) -> bool {
        self.end.get()
    }
}
/// How many times since a scroll rows may measure short of filling the view
/// and have only those then missing built, before more are built each time
/// than that. A scroll takes one or two, so it builds what it shows; a
/// jump among rows far smaller than their estimates would take hundreds, past
/// what a preparation allows.
const SHORT_PASSES: usize = 3;

struct Anchor {
    revision: u64,
    length: usize,
    position: f32,
    index: usize,
    /// How far the view's top is below the anchor row's (negative when
    /// the row starts lower, in view).
    within: f32,
    at_end: bool,
}

/// Mount only visible variable-height keyed rows and an overscan margin.
///
/// Rows take their allocated height from `heights`; child constructors run once
/// per mounted key. Point height updates keep the first visible index anchored,
/// unless the caller also changes `offset`. Repeated keys among mounted rows
/// are disambiguated deterministically by occurrence index.
/// Reordering data must also reorder its indexed heights. Rows added or removed
/// above the first visible row keep it where it shows when its key is found as
/// many rows on (CSS's scroll anchoring); resting at the top, nothing anchors.
/// Persistent offscreen row state belongs in the model.
pub fn variable_virtual_list<K: Eq + std::hash::Hash + Clone + 'static>(
    offset: Signal<f32>,
    heights: VariableHeights,
    overscan: usize,
    key: impl FnMut(usize) -> K + 'static,
    build: impl FnMut(Signal<usize>, K, &mut Context) -> View + 'static,
) -> View {
    variable_list(NoWatch, offset, heights, overscan, key, build, false)
}

/// Virtualize naturally sized rows, updating a positional height estimate cache.
///
/// Mounted rows measure at the allocated viewport width, including their child
/// margins and padding, with a minimum allocation of one logical pixel. Cached
/// offscreen heights remain estimates until their rows are mounted again; the
/// total extent is therefore approximate. Mounting applies the one-pixel floor
/// to this shared cache, including future height writes and added estimates.
/// Reorder cached heights with the data, as for `variable_virtual_list`.
/// Use a separate cache for independently sized lists. The same anchor and
/// ownership rules apply.
pub fn measured_virtual_list<K: Eq + std::hash::Hash + Clone + 'static>(
    offset: Signal<f32>,
    heights: VariableHeights,
    overscan: usize,
    key: impl FnMut(usize) -> K + 'static,
    build: impl FnMut(Signal<usize>, K, &mut Context) -> View + 'static,
) -> View {
    variable_list(NoWatch, offset, heights, overscan, key, build, true)
}
/// Virtualize keyed rows of natural height, keeping each row's height by key.
///
/// `rows` lists the keys in order (reactively); a key's row is built with
/// `build` when it nears the viewport and measured once mounted. Rows not yet
/// mounted take `estimate(rows, index)`, which apps compute from what they
/// know (text measured with [`Context::text_measure`], image sizes): it runs
/// off the critical path, a few milliseconds at a time between frames, and
/// rows use `heights`' estimate until then. Heights survive reordering,
/// insertion and removal by key. Configure end anchoring and the default
/// height on `heights`; mounted rows follow the `measured_virtual_list` rules.
pub fn measured_rows<K: Eq + std::hash::Hash + Clone + 'static>(
    offset: Signal<f32>,
    heights: VariableHeights,
    overscan: usize,
    rows: impl FnMut() -> Vec<K> + 'static,
    estimate: impl FnMut(&[K], usize) -> f32 + 'static,
    build: impl FnMut(Signal<usize>, K, &mut Context) -> View + 'static,
) -> View {
    rows_of(NoWatch, offset, heights, overscan, rows, estimate, build)
}
/// `measured_rows`, with `watch` told of each pass of the list.
pub fn measured_rows_watched<K: Eq + std::hash::Hash + Clone + 'static>(
    watch: Rc<dyn RowsWatch>,
    offset: Signal<f32>,
    heights: VariableHeights,
    overscan: usize,
    rows: impl FnMut() -> Vec<K> + 'static,
    estimate: impl FnMut(&[K], usize) -> f32 + 'static,
    build: impl FnMut(Signal<usize>, K, &mut Context) -> View + 'static,
) -> View {
    rows_of(
        Watched(watch),
        offset,
        heights,
        overscan,
        rows,
        estimate,
        build,
    )
}
type KeyCounts<'a, K> = HashMap<&'a K, u32, rustc_hash::FxBuildHasher>;

fn rows_of<K: Eq + std::hash::Hash + Clone + 'static, W: WatchKind>(
    watch: W,
    offset: Signal<f32>,
    heights: VariableHeights,
    overscan: usize,
    mut rows: impl FnMut() -> Vec<K> + 'static,
    estimate: impl FnMut(&[K], usize) -> f32 + 'static,
    mut build: impl FnMut(Signal<usize>, K, &mut Context) -> View + 'static,
) -> View {
    component(move |cx| {
        // The keys `heights` describes, in order, and where each is: kept
        // with them, as a slice of estimates can't afford to index them all.
        let described: Rc<RefCell<Vec<K>>> = Rc::default();
        let positions: Rc<RefCell<crate::compose::RowEntries<K, usize>>> = Rc::default();
        // Keys still at the default height, awaiting their estimate, in a
        // single LIFO stack so newest work is always estimated first.
        let pending: Rc<RefCell<Vec<(K, u32)>>> = Rc::default();
        let estimate = Rc::new(RefCell::new(estimate));
        // Estimate pending rows, newest first, while `slice` allows.
        let refine = {
            let (heights, described, positions, pending, estimate) = (
                heights.clone(),
                described.clone(),
                positions.clone(),
                pending.clone(),
                estimate.clone(),
            );
            let runtime = cx.runtime();
            move |slice: Option<std::time::Duration>| {
                let started = crate::time::Instant::now();
                let default = heights.index.borrow().estimate();
                let mut exact = Vec::new();
                {
                    let described = described.borrow();
                    let index = positions.borrow();
                    let mut pending = pending.borrow_mut();
                    let mut estimate = estimate.borrow_mut();
                    while slice.is_none_or(|slice| started.elapsed() < slice)
                        && let Some((key, occ)) = pending.pop()
                    {
                        // Rows mounted since were measured.
                        if let Some(&i) = index.get(&key, occ)
                            && heights.index.borrow().row_height(i) == Some(default)
                        {
                            let height = estimate(&described, i);
                            if height.is_finite() && height > 0. {
                                exact.push((i, height));
                            }
                        }
                    }
                    if pending.is_empty() && pending.capacity() > 0 {
                        *pending = Vec::new();
                    }
                }
                runtime.batch(|| {
                    for (i, height) in exact {
                        let _ = heights.set_height(i, height);
                    }
                });
                !pending.borrow().is_empty()
            }
        };
        let runner = cx.try_service::<TaskRunner>().is_some().then(|| cx.tasks());
        let refining = Rc::new(Cell::new(false));
        let refine = Rc::new(refine);
        let schedule = {
            let (refine, refining) = (refine.clone(), refining.clone());
            move || match &runner {
                Some(tasks) if !refining.replace(true) => {
                    let (refine, refining) = (refine.clone(), refining.clone());
                    tasks.spawn(async move {
                        loop {
                            crate::timer::sleep(std::time::Duration::from_millis(1)).await;
                            if !refine(Some(std::time::Duration::from_millis(4))) {
                                break;
                            }
                        }
                        refining.set(false);
                    });
                }
                Some(_) => {}
                // Without a task runner (headless), estimate at once.
                None => {
                    refine(None);
                }
            }
        };
        {
            let (heights, described, positions, pending) = (
                heights.clone(),
                described.clone(),
                positions.clone(),
                pending.clone(),
            );
            let runtime = cx.runtime();
            let effect = cx.runtime().effect(move || {
                let current = rows();
                runtime.untracked(|| {
                    let default = heights.index.borrow().estimate();
                    let old = described.replace(current.clone());
                    // The same rows (a keyed list's data written in place):
                    // those kept out of view are where they were.
                    let same =
                        (heights.keeps.get() && old == current).then(|| heights.structure.get());
                    let mut known: crate::compose::RowEntries<&K, f32> = Default::default();
                    known.reserve_primary(old.len());
                    {
                        let index = heights.index.borrow();
                        let mut known_counts: Option<KeyCounts<'_, K>> = None;
                        for (i, key) in old.iter().enumerate() {
                            let Some(height) = index.row_height(i) else {
                                continue;
                            };
                            if !known.try_insert_primary(key, height) {
                                let occ = known_counts
                                    .get_or_insert_default()
                                    .entry(key)
                                    .and_modify(|n| *n += 1)
                                    .or_insert(1);
                                known.insert(key, *occ, height);
                            }
                        }
                    }
                    let mut added_any = false;
                    let rows: Vec<f32> = {
                        let mut positions = positions.borrow_mut();
                        positions.clear();
                        positions.reserve_primary(current.len());
                        let mut pending = pending.borrow_mut();
                        let mut current_counts: Option<KeyCounts<'_, K>> = None;
                        current
                            .iter()
                            .enumerate()
                            .map(|(i, key)| {
                                let occ = if positions.try_insert_primary(key.clone(), i) {
                                    0
                                } else {
                                    let occ = current_counts
                                        .get_or_insert_default()
                                        .entry(key)
                                        .and_modify(|n| *n += 1)
                                        .or_insert(1);
                                    let at = *occ;
                                    positions.insert(key.clone(), at, i);
                                    at
                                };
                                known.get(&key, occ).copied().unwrap_or_else(|| {
                                    pending.push((key.clone(), occ));
                                    added_any = true;
                                    default
                                })
                            })
                            .collect()
                    };
                    heights.replace(rows).expect("finite heights");
                    if let Some(structure) = same {
                        heights.structure.set(structure);
                    }
                    if added_any {
                        schedule();
                    }
                });
            });
            cx.retain(effect);
        }
        let key = move |index: usize| described.borrow()[index].clone();
        variable_list(
            watch,
            offset,
            heights,
            overscan,
            key,
            move |index, key, cx| build(index, key, cx),
            true,
        )
    })
}
/// Rows added or removed above a list's anchor row (`previous`), `length`
/// rows now: where the row it showed is, as many rows on, if its key is
/// there. A list that keeps its place (`on_start`) knows the row's key
/// (`kept`); any other finds it among the rows its last pass showed, as
/// CSS's scroll anchoring does. At the top nothing anchors, and what comes
/// in above shows (a feed's newest). Rows by place have their index as key,
/// which a change of count moves. Out of the pass's way: only a change of
/// count gets here, and a list nothing is added to pays the comparison
/// alone.
#[cold]
#[inline(never)]
fn anchor_moved<K: Eq + Clone>(
    previous: &Anchor,
    length: usize,
    kept: Option<&Option<K>>,
    entries: &crate::compose::RowEntries<K, Entry>,
    key: &mut impl FnMut(usize) -> K,
) -> Option<usize> {
    // An anchor with no position (a list scrolled by the view around it)
    // never moves its list: nothing asked for equals NaN.
    debug_assert!(
        previous.position.is_finite(),
        "an anchor with no position moved"
    );
    let shifted = previous.index as i64 + length as i64 - previous.length as i64;
    if !(0..length as i64).contains(&shifted) {
        return None;
    }
    let shown = match kept {
        Some(kept) => kept.clone(),
        None if previous.position > 0. => entries
            .iter()
            .find(|(_, entry)| entry.index.with_untracked(|index| *index) == previous.index)
            .map(|(key, _)| key.clone()),
        None => None,
    };
    shown
        .is_some_and(|shown| shown == key(shifted as usize))
        .then_some(shifted as usize)
}
struct Entry {
    node: NodeId,
    index: Signal<usize>,
    measurement: Option<Signal<(f32, f32)>>,
    /// The run that last showed it.
    run: u64,
    /// Where and how wide it was last placed: top, height and width.
    at: Option<(u32, u32, u32)>,
}
fn row_style(width: f32, height: f32, measured: bool) -> crate::scene::Style {
    // A row's root fills its width, as a block does.
    if measured {
        crate::scene::Style {
            width: Some(width),
            min_height: Some(1.),
            align: crate::scene::Align::Stretch,
            ..Default::default()
        }
    } else {
        crate::scene::Style {
            align: crate::scene::Align::Stretch,
            ..crate::widgets::fixed(width, height)
        }
    }
}
/// Told of each pass of a measured list: its width, and which rows are
/// mounted. It may give rows out of view heights (`VariableHeights::set_heights`).
pub trait RowsWatch {
    /// A pass of the list at `width`.
    fn pass(&self, width: f32, mounted: &mut dyn Iterator<Item = usize>);
}
/// A list's watch, as a type: one with none has none of this in its code.
trait WatchKind: 'static {
    const ON: bool;
    fn pass<K>(&self, width: f32, entries: &crate::compose::RowEntries<K, Entry>);
}
struct NoWatch;
impl WatchKind for NoWatch {
    const ON: bool = false;
    fn pass<K>(&self, _: f32, _: &crate::compose::RowEntries<K, Entry>) {}
}
struct Watched(Rc<dyn RowsWatch>);
impl WatchKind for Watched {
    const ON: bool = true;
    fn pass<K>(&self, width: f32, entries: &crate::compose::RowEntries<K, Entry>) {
        let mut mounted = entries
            .values()
            .map(|entry| entry.index.with_untracked(|i| *i));
        self.0.pass(width, &mut mounted);
    }
}
/// What a measured list's pass read of its own inputs (`variable_list`):
/// the same as its last full run's, and no row of its own resized, a run
/// woken by sizes published elsewhere does nothing.
#[derive(Clone, Copy, PartialEq)]
struct PassInputs {
    revision: u64,
    mounted: u64,
    size: (u32, u32),
    requested: u32,
    request: Option<(u64, usize)>,
    reveal: u64,
}
/// Where a list scrolled by the view around it (`virtualize_in_ancestor`)
/// shows, and the rows that shows, which its pass follows in place of the
/// boxes around it: those move on every frame of a scroll or an animation,
/// the rows shown only as one comes or goes. Rows sit at their places in
/// the list, wherever the view around it has it.
struct AncestorView {
    window: Rc<crate::compose::AncestorWindow>,
    /// The first row shown and the one past the last.
    rows: Signal<(usize, usize)>,
}
impl AncestorView {
    fn new(ui: &mut Ui, root: NodeId, viewport: NodeId, heights: &VariableHeights) -> Self {
        let window = Rc::new(crate::compose::AncestorWindow::new(ui, root, viewport));
        let rows = ui.signal((0, 0));
        let (followed, shown, heights, weak) = (
            window.clone(),
            rows.clone(),
            heights.clone(),
            ui.downgrade(),
        );
        ui.bind(root, move || {
            heights.revision.get();
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let range = {
                let model = heights.index.borrow();
                let (top, height) = followed.window(&ui, model.content_height());
                model.visible_range_and_row(top, height, 0).0
            };
            shown.set((range.start, range.end));
        });
        Self { window, rows }
    }
    /// The part of the list's `total` points shown (`AncestorWindow::window`),
    /// its pass run again as the rows shown change. Out of the pass's line.
    #[inline(never)]
    fn shown(&self, ui: &crate::widgets::WeakUi, total: f32) -> Option<(f32, f32)> {
        self.rows.get();
        let ui = ui.upgrade()?;
        let shown = ui.runtime.untracked(|| self.window.window(&ui, total));
        Some(shown)
    }
    /// `AncestorWindow::reveal`, for its pass: out of its line.
    #[inline(never)]
    fn reveal_from(&self, ui: &crate::widgets::WeakUi, top: f32, height: f32) {
        self.window.reveal_from(ui, top, height);
    }
}
struct PendingVariableDrags<'a, K> {
    dragged: Vec<&'a [crate::compose::DraggedRow<K>]>,
    cleanups: Vec<&'a crate::compose::DragCleanup<K>>,
}
#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn prepare_variable_drags<'a, K: Eq + std::hash::Hash + Clone>(
    entries: &mut crate::compose::DragReconcile<'_, K, Entry>,
    drag_memory: &mut crate::compose::DragMemory,
    length: usize,
    length_changed: bool,
    dragged: &'a [crate::compose::DraggedRow<K>],
    ended_folded: &'a [crate::compose::DragCleanup<K>],
    keys: &[(K, usize, f32, f32)],
    has_kept: bool,
    key: &mut dyn FnMut(usize) -> K,
) -> Option<Box<PendingVariableDrags<'a, K>>> {
    let mut pass = crate::compose::DragPass {
        memory: drag_memory,
        length,
        length_changed,
    };
    let mut pending_dragged = Vec::new();
    for (i, d) in dragged.iter().enumerate() {
        if dragged[..i].iter().any(|prev| prev.key == d.key) {
            continue;
        }
        let group = &dragged[i..];
        let in_shown = entries.prepare(
            &mut pass,
            group,
            keys,
            |(key, index, ..)| (key, *index),
            |entry| entry.index.with_untracked(|i| *i),
            key,
        );
        if !in_shown && has_kept {
            pending_dragged.push(group);
        }
    }
    let mut reconciled_cleanup_keys: Vec<&K> = Vec::new();
    let mut pending_cleanups = Vec::new();
    for cleanup in ended_folded {
        if dragged.iter().any(|d| d.key == cleanup.row.key)
            || reconciled_cleanup_keys.contains(&&cleanup.row.key)
        {
            continue;
        }
        reconciled_cleanup_keys.push(&cleanup.row.key);
        let in_shown = entries.prepare_cleanup(
            &mut pass,
            cleanup,
            keys,
            |(key, index, ..)| (key, *index),
            |entry| entry.index.with_untracked(|i| *i),
            key,
        );
        if !in_shown && has_kept {
            pending_cleanups.push(cleanup);
        }
    }
    if pending_dragged.is_empty() && pending_cleanups.is_empty() {
        None
    } else {
        Some(Box::new(PendingVariableDrags {
            dragged: pending_dragged,
            cleanups: pending_cleanups,
        }))
    }
}
#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn prepare_pending_variable_drags<K: Eq + std::hash::Hash + Clone>(
    entries: &mut crate::compose::DragReconcile<'_, K, Entry>,
    drag_memory: &mut crate::compose::DragMemory,
    length: usize,
    length_changed: bool,
    pending_dragged: &[&[crate::compose::DraggedRow<K>]],
    pending_cleanups: &[&crate::compose::DragCleanup<K>],
    keys: &[(K, usize, f32, f32)],
    key: &mut dyn FnMut(usize) -> K,
) {
    let mut pass = crate::compose::DragPass {
        memory: drag_memory,
        length,
        length_changed,
    };
    for &group in pending_dragged {
        entries.prepare(
            &mut pass,
            group,
            keys,
            |(key, index, ..)| (key, *index),
            |entry| entry.index.with_untracked(|i| *i),
            key,
        );
    }
    for &cleanup in pending_cleanups {
        entries.prepare_cleanup(
            &mut pass,
            cleanup,
            keys,
            |(key, index, ..)| (key, *index),
            |entry| entry.index.with_untracked(|i| *i),
            key,
        );
    }
}
#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn build_duplicate_variable_rows<K: Eq + std::hash::Hash + Clone>(
    ui: &mut Ui,
    runtime: &Runtime,
    environment: &Environment,
    content: NodeId,
    navigation: &Option<crate::compose_virtual_keyboard::Navigation>,
    width: f32,
    measured: bool,
    run: u64,
    fresh: usize,
    entries: &mut crate::compose::RowEntries<K, Entry>,
    keys: &[(K, usize, f32, f32)],
    occ: &[u32],
    build: &mut dyn FnMut(Signal<usize>, K, &mut Context) -> View,
) -> bool {
    let mut added = Vec::with_capacity(fresh);
    for (i, (key, index, _, row_height)) in keys.iter().enumerate() {
        let at = occ[i];
        if entries.contains(key, at) {
            continue;
        }
        let index_signal = ui.signal(*index);
        let mut cx = Context::new(runtime.clone(), environment.clone());
        let view = build(index_signal.clone(), key.clone(), &mut cx);
        let row = ui.container(
            content,
            Layout::Overlay,
            row_style(width, *row_height, measured),
        );
        crate::selection::mount_row(ui, row, &index_signal);
        let node = mount(ui, row, view, environment.clone());
        cx.finish(ui, node);
        if let Some(navigation) = navigation {
            navigation.mount_row(ui, row, *row_height);
        }
        let measurement = measured.then(|| ui.observe_content_size_deferred(row));
        added.push((
            key.clone(),
            at,
            Entry {
                node: row,
                index: index_signal,
                measurement,
                run,
                at: None,
            },
        ));
    }
    let added_measurements = measured && !added.is_empty();
    entries.insert_added_duplicates(added);
    added_measurements
}
#[cold]
#[inline(never)]
fn remove_retired_variable_rows(
    ui: &mut Ui,
    navigation: &Option<crate::compose_virtual_keyboard::Navigation>,
    retired: Vec<Entry>,
    removed_focus: &mut bool,
) {
    for entry in retired {
        if navigation.is_some()
            && let Some(focused) = ui.input.focused()
        {
            let scene = ui.scene.borrow();
            *removed_focus |= focused == entry.node
                || (scene.contains(focused)
                    && scene
                        .ancestors(focused)
                        .any(|ancestor| ancestor == entry.node));
        }
        ui.remove_in_effect(entry.node);
    }
}
#[cold]
#[inline(never)]
fn reindex_duplicate_variable_rows<K: Eq + std::hash::Hash + Clone>(
    entries: &crate::compose::RowEntries<K, Entry>,
    keys: &[(K, usize, f32, f32)],
    occ: &[u32],
) -> bool {
    let mut reindexed = false;
    for (i, (key, index, ..)) in keys.iter().enumerate() {
        let entry = entries.get(key, occ[i]).expect("a row");
        if entry.index.with_untracked(|was| was != index) {
            entry.index.set(*index);
            reindexed = true;
        }
    }
    reindexed
}
#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn place_duplicate_variable_rows<K: Eq + std::hash::Hash + Clone>(
    scene: &mut crate::scene::Scene,
    entries: &mut crate::compose::RowEntries<K, Entry>,
    keys: &[(K, usize, f32, f32)],
    occ: &[u32],
    width: f32,
    measured: bool,
    order: &mut Vec<NodeId>,
) {
    for (i, (key, _, top, row_height)) in keys.iter().enumerate() {
        let entry = entries.get_mut(key, occ[i]).expect("a row");
        let at = Some((top.to_bits(), row_height.to_bits(), width.to_bits()));
        if entry.at != at {
            entry.at = at;
            let node = entry.node;
            scene.set_style(node, row_style(width, *row_height, measured));
            scene.set_transform(node, crate::scene::Transform { x: 0.0, y: *top });
        }
        order.push(entry.node);
    }
}
/// `keys`, with what spare time adds (`crate::spare`).
#[allow(clippy::too_many_arguments)]
#[inline(never)]
fn merge_kept<K: Eq + std::hash::Hash + Clone>(
    kept: &mut crate::spare::Kept<K>,
    keys: &mut Vec<(K, usize, f32, f32)>,
    weak: &crate::widgets::WeakUi,
    heights: &VariableHeights,
    entries: &crate::compose::RowEntries<K, Entry>,
    key: &mut dyn FnMut(usize) -> K,
    view: crate::spare::KeptView,
    measured: bool,
    runtime: &Runtime,
) {
    let Some(ui) = weak.upgrade() else {
        return;
    };
    kept.pass();
    let shown = keys.iter().map(|(key, index, ..)| (key.clone(), *index));
    let shown = shown.collect();
    let index = &heights.index;
    let rows = runtime.untracked(|| {
        kept.merge(
            &ui,
            view,
            shown,
            key,
            &|y| index.borrow().row_at(y),
            &|row| {
                measured
                    || index
                        .borrow()
                        .row_height(row)
                        .is_some_and(|height| height >= THINNEST_ROW)
            },
            &|key| entries.mounted(key, |entry| entry.node),
            &|key, occ| entries.node_at(key, occ, |entry| entry.node),
        )
    });
    let model = index.borrow();
    keys.clear();
    keys.extend(rows.into_iter().map(|(key, row)| {
        let height = model.row_height(row).unwrap_or(1.);
        (key, row, model.row_offset(row), height)
    }));
}
fn variable_list<K: Eq + std::hash::Hash + Clone + 'static, W: WatchKind>(
    watch: W,
    offset: Signal<f32>,
    heights: VariableHeights,
    overscan: usize,
    key: impl FnMut(usize) -> K + 'static,
    build: impl FnMut(Signal<usize>, K, &mut Context) -> View + 'static,
    measured: bool,
) -> View {
    #[cfg(feature = "dom")]
    if __dom::DOM_ONLY {
        return __dom::region_only(__dom::variable_region(
            offset, heights, measured, overscan, key, build,
        ));
    }
    let rows = RowSource::new(key, build);
    let source = rows.rows({
        let heights = heights.clone();
        move || heights.index.try_borrow().ok().map(|index| index.count())
    });
    let (mut key, mut build, mounted_in) = (rows.key(), rows.build(), rows.mounted_in.clone());
    View::new(Kind::VirtualList(Box::new(
        move |ui, root, environment, options: crate::compose::ListOptions| {
            let ahead = options.ahead();
            let crate::compose::ListOptions {
                scrollbar,
                keyboard_navigation,
                contain,
                edges,
            } = options;
            *mounted_in.borrow_mut() = Some((ui.runtime.clone(), environment.clone()));
            if measured {
                let changed = heights.index.borrow_mut().enforce_minimum(1.);
                if changed {
                    heights.changed();
                }
            }
            let size = ui.observe_content_size(root);
            let extent = ui.signal(0.0_f32);
            // A list that loads earlier pages (`on_start`) keeps its rows
            // in view where they are as they come in above: it alone tracks
            // its anchor row's key.
            let keeps_place = edges.as_ref().is_some_and(|edges| edges.watches_start());
            // Scrolled with the view around it (`virtualize_in_ancestor`):
            // that view's wheel, scrollbar and edges are its own. Not for
            // rows measured: their anchoring moves the list's own offset.
            let ancestor = !measured && edges.as_ref().is_some_and(|edges| edges.ancestor);
            if let Some(edges) = edges.filter(|edges| !edges.ancestor) {
                crate::compose::watch_edges(
                    ui,
                    root,
                    offset.clone(),
                    size.clone(),
                    extent.clone(),
                    *edges,
                );
            }
            // Clip rows to the allocated content box, keeping root padding clear.
            let viewport = ui.container(root, Layout::Overlay, Default::default());
            let content = ui.container(viewport, Layout::Overlay, Default::default());
            if !ancestor {
                ui.scene.borrow_mut().set_scroll_copy(content, true);
            }
            let window = ancestor.then(|| AncestorView::new(ui, root, viewport, &heights));
            let stretch = crate::compose::ListStretch::new(
                ui,
                root,
                content,
                offset.clone(),
                size.clone(),
                extent.clone(),
            );
            let navigation = keyboard_navigation.then(|| {
                crate::compose_virtual_keyboard::Navigation::new_variable(
                    ui,
                    root,
                    offset.clone(),
                    size.clone(),
                    heights.clone(),
                )
            });
            let wheel_offset = offset.clone();
            let wheel_size = size.clone();
            let wheel_extent = extent.clone();
            // A wheel down at the end, with nowhere further to go: a list
            // anchored to its end stays there from here on.
            let repin = Rc::new(Cell::new(false));
            let wheel_repin = repin.clone();
            let weak = ui.downgrade();
            ui.on_event(root, false, move |cx| {
                if cx.phase == EventPhase::Capture || cx.default_prevented() || ancestor {
                    return;
                }
                // Focus moving to a row's control (Tab past the rows in
                // view, onto one built ahead of them): scrolled to it.
                // A list with keyboard navigation places its focused row
                // itself (`Navigation`).
                if matches!(cx.event, InputEvent::Focus)
                    && cx.target != root
                    && !keyboard_navigation
                {
                    crate::compose::reveal_in_list(
                        &weak,
                        cx.target,
                        viewport,
                        &wheel_offset,
                        &wheel_extent,
                        &wheel_size,
                    );
                    return;
                }
                if let InputEvent::Scroll { delta_y, .. } = cx.event {
                    // A Control-wheel zooms the window instead.
                    if !delta_y.is_finite() || crate::zoom::wheel_zooms() {
                        return;
                    }
                    let before = wheel_offset.get();
                    let limit = (wheel_extent.get() - wheel_size.get().1).max(0.0);
                    let after = (before + delta_y).max(0.0).min(limit);
                    if delta_y > 0. && limit - after <= 0.5 {
                        wheel_repin.set(true);
                    }
                    if before != after {
                        wheel_offset.set(after);
                        cx.scrolled(false);
                    } else if contain && delta_y != 0. {
                        // At its edge, contained: taken all the same.
                        cx.scrolled(false);
                    }
                }
            });
            if scrollbar && !ancestor {
                crate::compose_scrollbar::mount(
                    ui,
                    root,
                    offset.clone(),
                    size.clone(),
                    extent.clone(),
                    false,
                );
            }
            let weak = ui.downgrade();
            let runtime = ui.runtime.clone();
            let mut entries: crate::compose::RowEntries<K, Entry> = Default::default();
            let mut drag_memory = crate::compose::DragMemory::default();
            let mut last_length = 0usize;
            // Folded drag sources kept mounted during drags: remembered once
            // committed so suspended sessions stay mounted across nested
            // starts and ended sessions reconcile their key by row index to
            // preserve any surviving duplicate. Empty (`Vec::new()`) when idle.
            let mut folded_drags: Vec<(u64, NodeId, bool)> = Vec::new();
            // Each run's number, which the rows it shows are stamped with.
            let mut run = 0_u64;
            let mut last_structure = heights.structure.get();
            let mut order = Vec::new();
            let mut occ = Vec::new();
            let mounted_revision = ui.signal(0_u64);
            // With spare time its overscan is spare time's too: the frame
            // builds what shows alone. (Its turn wakes the pass by this.)
            let mut kept = ui
                .list_ahead(ahead, mounted_revision.clone())
                .map(|ahead| crate::spare::Kept::new(ahead, overscan));
            heights.keeps.set(kept.is_some());
            let overscan = if kept.is_some() { 0 } else { overscan };
            let published = measured.then(|| ui.content_size_revision());
            let mut discovery: Option<(usize, usize, usize)> = None;
            // How many times since the last scroll rows have measured short
            // (`SHORT_PASSES`).
            let mut short = 0_usize;
            let mut handled_request = 0;
            // Scroll-to-row requests (`NodeHandle::scroll_to_row`).
            let rows = heights.clone();
            let reveal = crate::compose::list_reveal(
                ui,
                root,
                std::rc::Rc::new(move |y: f32| rows.index.borrow().row_at(y + 0.5)),
                // Rows of their own heights: a line is the one rows are
                // taken to have until measured.
                heights.index.borrow().estimate(),
            );
            let mut handled_reveal = 0;
            // The pass's inputs as its last full run read them: a run woken
            // by rows' sizes published elsewhere, with these the same and no
            // row of its own resized, has nothing to do (`Ui::content_size_revision`).
            let mut last_inputs: Option<PassInputs> = None;
            // A destination followed through measurement: the row, where it
            // shows, the position it was put at, the focus then, and whether
            // focus goes with it (the keyboard's, not a scroll's).
            let mut pending_reveal: Option<(usize, RowAlign, f32, Option<NodeId>, bool)> = None;
            let mut anchor: Option<Anchor> = None;
            // The view's height last pass.
            let mut placed: Option<f32> = None;
            // The anchor row's key, for a list that keeps its place: rows
            // added or removed above it move it by as many, and it is found
            // there by its key. Beside the anchor, not in it, so that other
            // lists' passes neither move nor drop a key.
            let mut anchor_key: Option<K> = None;
            ui.bind(root, move || {
                heights.revision.get();
                let mounted = mounted_revision.get();
                // Rows' sizes, as any is published resized: one read, not one
                // a row (`Ui::content_size_revision`).
                if let Some(published) = &published {
                    published.get();
                }
                let (width, mut height) = size.get();
                let requested = offset.get();
                // Read here, before any return, so that the pass stays
                // subscribed to them.
                let request = navigation
                    .as_ref()
                    .map(|navigation| navigation.request.get());
                let (serial, row, align) = reveal.get();
                // Out of layout (hidden, or a box with no room yet): the rows
                // it has stay as they are, so a list kept built while hidden
                // shows again at once. With rows added or removed meanwhile
                // it goes on: those it has may be gone.
                if measured
                    && (width <= 0. || height <= 0.)
                    && entries.iter().next().is_some()
                    && heights.index.borrow().count() == last_length
                {
                    return;
                }
                let mut pending_measurement = false;
                let mut measurement_changed = false;
                let mut deferred_measurement = false;
                let structure = heights.structure.get();
                let structure_changed = structure != last_structure;
                last_structure = structure;
                if measured {
                    // Read every mounted observation in this effect so one
                    // batched layout publication produces one measurement pass.
                    let mut updates = Vec::new();
                    for (entry_key, entry) in entries.iter() {
                        // (This pass alone writes it, and goes round again when
                        // it does: `reindexed`.)
                        let index = entry.index.with_untracked(|index| *index);
                        let (observed_width, observed_height) = entry
                            .measurement
                            .as_ref()
                            .unwrap()
                            .with_untracked(|size| *size);
                        if !crate::widgets::same_length(observed_width, width)
                            || width <= 0.
                            || !observed_height.is_finite()
                        {
                            pending_measurement = true;
                            continue;
                        }
                        let observed_height = observed_height.max(1.);
                        let previous = heights.index.borrow().row_height(index);
                        if previous.is_some_and(|old| !crate::widgets::same_length(old, observed_height))
                            // Do not assign an old keyed row's observation to a
                            // newly reordered item at its former position.
                            && key(index) == *entry_key
                        {
                            // Wait until reconciliation updates or unmounts
                            // entries after a structural height update before
                            // accepting differing mounted observations.
                            if structure_changed {
                                deferred_measurement = true;
                                continue;
                            }
                            updates.push((index, observed_height));
                        }
                    }
                    {
                        let mut model = heights.index.borrow_mut();
                        for (index, height) in updates {
                            measurement_changed |= model.set_height(index, height).unwrap_or(false);
                        }
                    }
                    if measurement_changed {
                        heights.changed();
                    }
                }
                if W::ON {
                    runtime.untracked(|| watch.pass(width, &entries));
                }
                let revision = heights.revision.get();
                let inputs = PassInputs {
                    revision,
                    mounted,
                    size: (width.to_bits(), height.to_bits()),
                    requested: requested.to_bits(),
                    request,
                    reveal: serial,
                };
                if measured
                    && !W::ON
                    && window.is_none()
                    && pending_reveal.is_none()
                    && !pending_measurement
                    && !measurement_changed
                    && last_inputs == Some(inputs)
                {
                    return;
                }
                last_inputs = Some(inputs);
                // Rows added or removed above the anchor row: it is as many
                // rows on, and the view stays on it if its key is there
                // (asked before the index is borrowed: `key` is the app's).
                let moved = match &anchor {
                    Some(previous)
                        if previous.revision != revision && requested == previous.position =>
                    {
                        let length = heights.index.borrow().count();
                        if length == previous.length {
                            None
                        } else {
                            anchor_moved(
                                previous,
                                length,
                                keeps_place.then_some(&anchor_key),
                                &entries,
                                &mut key,
                            )
                        }
                    }
                    _ => None,
                };
                let pending_target = pending_reveal
                    .filter(|(_, _, expected, focus, _)| {
                        expected.to_bits() == requested.to_bits()
                            && weak
                                .upgrade()
                                .is_some_and(|ui| ui.input.focused() == *focus)
                    })
                    .map(|(index, align, _, _, keys)| (index, align, keys));
                let asked = (serial != handled_reveal).then_some((row, align, false));
                handled_reveal = serial;
                let (
                    length,
                    total,
                    position,
                    target,
                    geometry,
                    thin,
                    dragged,
                    ended_folded,
                    next_anchor,
                ) = {
                    let model = heights.index.borrow();
                    let length = model.count();
                    let total = model.content_height();
                    let limit = (total - height).max(0.);
                    // As a scroll view takes it: past the end (`math.huge`)
                    // is the end; NaN, the top.
                    let mut position = if requested.is_nan() {
                        0.
                    } else {
                        requested.clamp(0., limit)
                    };
                    // Whether it was left at its end, which a move alone says:
                    // rows shrinking up to a view left elsewhere clamp it
                    // there, and that isn't asking to follow them. With
                    // nowhere to scroll, it is at its end.
                    let repinned = repin.replace(false);
                    let stays = anchor
                        .as_ref()
                        .filter(|previous| requested == previous.position && limit > 0.)
                        .map(|previous| previous.at_end || repinned);
                    if let Some(previous) = &anchor
                        && previous.revision != revision
                        && stays == Some(true)
                        && heights.end.get()
                    {
                        position = limit;
                    } else if let Some(previous) = &anchor
                        && previous.revision != revision
                        && requested == previous.position
                        && let Some(index) =
                            moved.or((previous.length == length).then_some(previous.index))
                        && let Some(row_height) = model.row_height(index)
                    {
                        let top = model.row_offset(index);
                        let bottom = (top as f64 + row_height as f64).min(f32::MAX as f64) as f32;
                        // Clamp the final coordinate, too: adding a sub-height
                        // intra-row offset can round up to the following row.
                        let last = bottom.next_down().max(top);
                        position =
                            ((top as f64 + previous.within as f64).clamp(0., f32::MAX as f64)
                                as f32)
                                .min(last)
                                .min(limit);
                    }
                    // The part the view around it shows.
                    if let Some(window) = &window
                        && let Some(shown) = window.shown(&weak, total)
                    {
                        (position, height) = shown;
                    }
                    // A row asked for, else the keyboard's, else one followed.
                    let target = asked
                        .or(request
                            .filter(|(serial, _)| *serial != handled_request)
                            .map(|(_, index)| (index, RowAlign::Nearest, true)))
                        .or(pending_target)
                        .and_then(|(index, align, keys)| {
                            (length > 0).then_some((
                                index.min(length.saturating_sub(1)),
                                align,
                                keys,
                            ))
                        });
                    if let Some((index, align, _)) = target {
                        let top = model.row_offset(index);
                        let row_height = model.row_height(index).unwrap();
                        match &window {
                            // The view around it scrolls to it; built as it
                            // shows.
                            Some(window) => window.reveal_from(&weak, top, row_height),
                            None => {
                                position = align
                                    .position(top, row_height, height, position)
                                    .max(0.)
                                    .min(limit)
                            }
                        }
                    }
                    let (mut range, first) =
                        model.visible_range_and_row(position, height, overscan);
                    if measured && !range.is_empty() {
                        let first = first.unwrap();
                        // More rows than it had, with no scroll asking for
                        // them: those it has measured short of the view.
                        let scrolled = anchor
                            .as_ref()
                            .is_none_or(|previous| requested != previous.position);
                        let more = !scrolled
                            && discovery.is_some_and(|(row, _, end)| {
                                (row == first && range.end > end)
                                    || (first < row && range.end == end)
                            });
                        short = match (scrolled, more) {
                            (true, _) => 0,
                            (_, more) => short + usize::from(more),
                        };
                        let hurry = more && short > SHORT_PASSES;
                        if let Some((previous_first, previous_start, previous_end)) = discovery
                            && previous_first == first
                        {
                            if hurry {
                                // Large overestimates otherwise discover only
                                // one tiny row per layout feedback pass.
                                range.end = range
                                    .end
                                    .max(first.saturating_add(
                                        previous_end.saturating_sub(first).max(1).saturating_mul(2),
                                    ))
                                    .min(length);
                            } else if pending_measurement {
                                // Keep speculative rows until layout has
                                // measured them; pruning early defeats doubling.
                                range.end = range.end.max(previous_end).min(length);
                            }
                            if pending_measurement {
                                range.start = range.start.min(previous_start);
                            }
                        } else if let Some((previous_first, previous_start, _)) = discovery
                            && hurry
                            && first < previous_first
                        {
                            // Resting at the end (End, a jump): the rows
                            // measured smaller than estimated pull the view
                            // up a screen of estimates per pass; discover
                            // upward as fast as downward.
                            range.start = range
                                .start
                                .min(
                                    range.end.saturating_sub(
                                        range
                                            .end
                                            .saturating_sub(previous_first)
                                            .max(1)
                                            .saturating_mul(2),
                                    ),
                                )
                                .min(previous_start);
                        }
                        discovery = Some((first, range.start, range.end));
                    } else {
                        discovery = None;
                    }
                    // Measured, a row must be built to know its height. Given
                    // it, one too thin to show isn't: rows folded away would
                    // otherwise all fit in the view, and all be built.
                    let mut geometry: Vec<_> = model.rows(range).collect();
                    // (During a drag, the thin rows wait for their keys,
                    // below: the dragged row's is kept.)
                    let thin = !measured && model.may_have_thin_rows();
                    // Track an active drag source (returns `None` immediately
                    // without scanning when no drag is under way): a dragged
                    // row stays built even when folded thin, keeps its node if
                    // an earlier duplicate folds/unfolds, and is retired rather
                    // than rebound if it scrolls out while a duplicate enters.
                    let dragged = weak
                        .upgrade()
                        .map_or(crate::compose::DraggedRows::Empty, |ui| {
                            crate::compose::dragged_rows(
                                &ui,
                                &entries,
                                &mut drag_memory,
                                |entry| entry.node,
                                |entry| entry.index.with_untracked(|i| *i),
                            )
                        });
                    let mut ended_folded = Vec::new();
                    if !folded_drags.is_empty() {
                        for &(old_session, old_node, old_ambiguous) in &folded_drags {
                            if dragged.as_slice().iter().any(|d| d.session == old_session) {
                                continue;
                            }
                            if let Some(cleanup) = entries
                                .iter_with_occ()
                                .find(|(_, _, entry)| entry.node == old_node)
                                .map(|(key, occ, entry)| crate::compose::DragCleanup {
                                    row: crate::compose::DraggedRow {
                                        session: old_session,
                                        node: old_node,
                                        key: key.clone(),
                                        occ,
                                        index: entry.index.with_untracked(|i| *i),
                                    },
                                    ambiguous: old_ambiguous,
                                })
                            {
                                ended_folded.push(cleanup);
                            }
                        }
                    }
                    if thin && dragged.is_empty() {
                        geometry.retain(|(_, _, row_height)| *row_height >= THINNEST_ROW);
                    }
                    // An empty list keeps whether it is at its end (it is):
                    // its first rows then follow the end as later ones do.
                    let next_anchor = match first {
                        Some(index) => Some(Anchor {
                            revision,
                            length,
                            position,
                            index,
                            within: (position - model.row_offset(index)).max(0.),
                            at_end: stays
                                .filter(|_| target.is_none())
                                .unwrap_or(limit - position <= 0.5),
                        }),
                        None if length == 0 => Some(Anchor {
                            revision,
                            length,
                            position,
                            index: 0,
                            within: 0.,
                            at_end: true,
                        }),
                        None => None,
                    };
                    (
                        length,
                        total,
                        position,
                        target,
                        geometry,
                        thin,
                        dragged,
                        ended_folded,
                        next_anchor,
                    )
                };
                // Release the index borrow before application key/build callbacks.
                let mut keys: Vec<_> = geometry
                    .into_iter()
                    .map(|(index, top, row_height)| (key(index), index, top, row_height))
                    .collect();
                let length_changed = length != last_length;
                let mut kept_thin: Vec<u64> = Vec::new();
                if thin && !dragged.is_empty() {
                    let dragged_slice = dragged.as_slice();
                    let mut compute_allow_moved = |dragged: &crate::compose::DraggedRow<K>| {
                        if !drag_memory.is_ambiguous(dragged.session)
                            && keys
                                .iter()
                                .filter(|(k, ..)| k == &dragged.key)
                                .take(2)
                                .count()
                                > 1
                        {
                            drag_memory.mark_ambiguous(dragged.session);
                        }
                        // Only check whether the dragged row moved when `keys`
                        // contains another folded candidate with the same key;
                        // if multiple occurrences were seen during this drag or
                        // the dragged row still lives at its prior index, mark
                        // the drag ambiguous and never retarget onto a folded
                        // duplicate.
                        let has_other_thin_match =
                            keys.iter().any(|(key, index, _, row_height)| {
                                *row_height < THINNEST_ROW
                                    && key == &dragged.key
                                    && *index != dragged.index
                            });
                        has_other_thin_match && !drag_memory.is_ambiguous(dragged.session) && {
                            let still_at_index = match keys
                                .iter()
                                .find(|(_, index, ..)| *index == dragged.index)
                            {
                                Some((k, ..)) => k == &dragged.key,
                                None => dragged.index < length && key(dragged.index) == dragged.key,
                            };
                            if still_at_index {
                                drag_memory.mark_ambiguous(dragged.session);
                            }
                            !still_at_index
                        }
                    };
                    if dragged_slice.len() == 1 {
                        let d = &dragged_slice[0];
                        let allow_moved = compute_allow_moved(d);
                        let allow_thin = !(length_changed && drag_memory.is_ambiguous(d.session));
                        let mut kept_single = false;
                        keys.retain(|(key, index, _, row_height)| {
                            if *row_height >= THINNEST_ROW {
                                true
                            } else if allow_thin
                                && key == &d.key
                                && (allow_moved || *index == d.index)
                            {
                                kept_single = true;
                                true
                            } else {
                                false
                            }
                        });
                        if kept_single {
                            kept_thin.push(d.session);
                        }
                    } else {
                        let allow_moved: Vec<bool> =
                            dragged_slice.iter().map(&mut compute_allow_moved).collect();
                        keys.retain(|(key, index, _, row_height)| {
                            if *row_height >= THINNEST_ROW {
                                return true;
                            }
                            let mut keep = false;
                            for (i, d) in dragged_slice.iter().enumerate() {
                                if !(length_changed && drag_memory.is_ambiguous(d.session))
                                    && key == &d.key
                                    && (allow_moved[i] || *index == d.index)
                                {
                                    keep = true;
                                    if !kept_thin.contains(&d.session) {
                                        kept_thin.push(d.session);
                                    }
                                }
                            }
                            keep
                        });
                    }
                }
                // Reconcile dragged and folded-cleanup keys before spare-row
                // budgeting so `merge_kept` charges the exact retained subtree
                // for moved, promoted, or retired rows.
                let mut entries = crate::compose::DragReconcile::new(&mut entries);
                let mut pending_drags = if !dragged.is_empty() || !ended_folded.is_empty() {
                    prepare_variable_drags(
                        &mut entries,
                        &mut drag_memory,
                        length,
                        length_changed,
                        dragged.as_slice(),
                        &ended_folded,
                        &keys,
                        kept.is_some(),
                        &mut key,
                    )
                } else {
                    None
                };
                if let Some(kept) = &mut kept {
                    let settled = anchor
                        .as_ref()
                        .is_none_or(|anchor| anchor.revision != revision);
                    merge_kept(
                        kept,
                        &mut keys,
                        &weak,
                        &heights,
                        &entries,
                        &mut key,
                        crate::spare::KeptView {
                            top: position,
                            height,
                            count: length,
                            width,
                            structure: heights.structure.get(),
                            settled,
                            revision,
                            focus_goes: keyboard_navigation,
                        },
                        measured,
                        &runtime,
                    );
                    if let Some(pending) = pending_drags.take() {
                        prepare_pending_variable_drags(
                            &mut entries,
                            &mut drag_memory,
                            length,
                            length_changed,
                            &pending.dragged,
                            &pending.cleanups,
                            &keys,
                            &mut key,
                        );
                    }
                }
                // Rows kept are stamped with this run; repeated keys are
                // disambiguated by occurrence index so every row keeps a
                // distinct entry without panicking.
                let fresh = crate::compose::stamp_rows(
                    &mut entries,
                    &keys,
                    |(key, ..)| key,
                    &mut run,
                    |entry| &mut entry.run,
                    &mut occ,
                );
                // Measured, anchor on the first row in view measured at this
                // width: rows coming into view above it, estimates until
                // measured, grow above it rather than push it down. Resting
                // at the top, nothing anchors: a row come in above (a feed's
                // newest) shows from the top as it is measured.
                let next_anchor = next_anchor.map(|mut anchor| {
                    let measured_row = |i: usize, key: &K| {
                        entries
                            .get(key, occ.get(i).copied().unwrap_or(0))
                            .and_then(|entry| entry.measurement.as_ref())
                            .is_some_and(|m| {
                                m.with_untracked(|(w, h)| {
                                    crate::widgets::same_length(*w, width)
                                        && width > 0.
                                        && h.is_finite()
                                })
                            })
                    };
                    if measured
                        && anchor.position > 0.
                        && let Some((_, (_, index, top, _))) =
                            keys.iter()
                                .enumerate()
                                .find(|(i, (key, _, top, row_height))| {
                                    top + row_height > anchor.position && measured_row(*i, key)
                                })
                    {
                        anchor.index = *index;
                        anchor.within = anchor.position - top;
                    }
                    anchor
                });
                // Its row's key, kept by a list that keeps its place: the
                // last pass's while the row is the same (most passes), else
                // the row's among those shown, which run in order from the
                // first. (A key left from an anchor since dropped is never
                // read: `moved` asks for an anchor, and the next anchor
                // gets its own.)
                if keeps_place && let Some(next) = &next_anchor {
                    let same = anchor.as_ref().is_some_and(|previous| {
                        previous.index == next.index && previous.length == next.length
                    });
                    if !(same && anchor_key.is_some()) {
                        anchor_key = (|| {
                            let first = keys.first()?.1;
                            let (key, index, ..) = keys.get(next.index.checked_sub(first)?)?;
                            if *index == next.index {
                                return Some(key.clone());
                            }
                            // Rows too thin to build are missing from among them.
                            let at = keys.binary_search_by_key(&next.index, |row| row.1).ok()?;
                            Some(keys[at].0.clone())
                        })();
                    }
                }
                let Some(mut ui) = weak.upgrade() else {
                    return;
                };
                if !ui.scene.borrow().contains(root) {
                    return;
                }
                runtime.untracked(|| {
                    let mut transaction = MountTransaction::new(&ui, content);
                    // Construct first: a failed row constructor leaves old rows intact.
                    let mut added_measurements = false;
                    if fresh != 0 {
                        if occ.is_empty() {
                            let mut added = Vec::with_capacity(fresh);
                            for (key, index, _, row_height) in &keys {
                                if entries.primary().contains_key(key) {
                                    continue;
                                }
                                let index_signal = ui.signal(*index);
                                let mut cx = Context::new(runtime.clone(), environment.clone());
                                let view = build(index_signal.clone(), key.clone(), &mut cx);
                                let row = ui.container(
                                    content,
                                    Layout::Overlay,
                                    row_style(width, *row_height, measured),
                                );
                                crate::selection::mount_row(&mut ui, row, &index_signal);
                                let node = mount(&mut ui, row, view, environment.clone());
                                cx.finish(&mut ui, node);
                                if let Some(navigation) = &navigation {
                                    navigation.mount_row(&mut ui, row, *row_height);
                                }
                                let measurement =
                                    measured.then(|| ui.observe_content_size_deferred(row));
                                added.push((
                                    key.clone(),
                                    Entry {
                                        node: row,
                                        index: index_signal,
                                        measurement,
                                        run,
                                        at: None,
                                    },
                                ));
                            }
                            added_measurements = measured && !added.is_empty();
                            entries.insert_added_primary(added, &keys, |(key, ..)| key, &mut occ);
                        } else {
                            added_measurements = build_duplicate_variable_rows(
                                &mut ui,
                                &runtime,
                                &environment,
                                content,
                                &navigation,
                                width,
                                measured,
                                run,
                                fresh,
                                &mut entries,
                                &keys,
                                &occ,
                                &mut build,
                            );
                        }
                    }
                    let mut removed_focus = false;
                    if let Some(retired) = entries.take_retired() {
                        remove_retired_variable_rows(
                            &mut ui,
                            &navigation,
                            retired,
                            &mut removed_focus,
                        );
                    }
                    entries.primary_mut().retain(|_, entry| {
                        let node = &entry.node;
                        if entry.run == run {
                            true
                        } else {
                            if navigation.is_some()
                                && let Some(focused) = ui.input.focused()
                            {
                                let scene = ui.scene.borrow();
                                removed_focus |= focused == *node
                                    || (scene.contains(focused)
                                        && scene
                                            .ancestors(focused)
                                            .any(|ancestor| ancestor == *node));
                            }
                            ui.remove_in_effect(*node);
                            false
                        }
                    });
                    if entries.has_overflow() {
                        entries.retain_overflow(|_, entry| {
                            let node = &entry.node;
                            if entry.run == run {
                                true
                            } else {
                                if navigation.is_some()
                                    && let Some(focused) = ui.input.focused()
                                {
                                    let scene = ui.scene.borrow();
                                    removed_focus |= focused == *node
                                        || (scene.contains(focused)
                                            && scene
                                                .ancestors(focused)
                                                .any(|ancestor| ancestor == *node));
                                }
                                ui.remove_in_effect(*node);
                                false
                            }
                        });
                    }
                    let reindexed = if occ.is_empty() {
                        let mut reindexed = false;
                        let main = entries.primary();
                        for (key, index, ..) in &keys {
                            let entry = &main[key];
                            if entry.index.with_untracked(|was| was != index) {
                                entry.index.set(*index);
                                reindexed = true;
                            }
                        }
                        reindexed
                    } else {
                        reindex_duplicate_variable_rows(&entries, &keys, &occ)
                    };
                    if (reindexed || deferred_measurement) && measured {
                        mounted_revision.update(|value| *value = value.wrapping_add(1));
                    }
                    {
                        let mut scene = ui.scene.borrow_mut();
                        // Held at its end as its view changes height (a
                        // composer growing under a chat), its rows move with
                        // it, perhaps a pass before the view does. What they
                        // painted where the view was, and isn't now, nothing
                        // repaints where nothing opaque lies under it: the view
                        // as it was. (Its clip is the new one by now, laid out
                        // with the box around it: its old height is ours.)
                        if !ancestor
                            && heights.end.get()
                            && let Some(was) = placed.filter(|was| *was != height)
                        {
                            scene.damage_left(root, was);
                        }
                        placed = Some(height);
                        // Scrolled with the view around it: as tall as its
                        // rows, unclipped, in place.
                        match ancestor {
                            true => scene.set_style(viewport, crate::widgets::fixed(width, total)),
                            false => scene.set_style_within(
                                viewport,
                                crate::scene::Style {
                                    clip: true,
                                    absolute: true,
                                    // In an overlay, nothing shrinks it: a boundary
                                    // for its rows, growing or not.
                                    flex_shrink: 0.,
                                    ..crate::widgets::fixed(width, height)
                                },
                                root,
                            ),
                        }
                        scene.set_style(content, crate::widgets::fixed(width, total));
                        stretch.place(&mut scene, if ancestor { 0. } else { position });
                        order.clear();
                        if occ.is_empty() {
                            let main = entries.primary_mut();
                            for (key, _, top, row_height) in &keys {
                                let entry = main.get_mut(key).expect("a row");
                                // A row placed as it was, at the same width, stays.
                                let at =
                                    Some((top.to_bits(), row_height.to_bits(), width.to_bits()));
                                if entry.at != at {
                                    entry.at = at;
                                    let node = entry.node;
                                    scene.set_style(node, row_style(width, *row_height, measured));
                                    scene.set_transform(
                                        node,
                                        crate::scene::Transform { x: 0.0, y: *top },
                                    );
                                }
                                order.push(entry.node);
                            }
                        } else {
                            place_duplicate_variable_rows(
                                &mut scene,
                                &mut entries,
                                &keys,
                                &occ,
                                width,
                                measured,
                                &mut order,
                            );
                        }
                        assert!(scene.reorder_children(content, &order));
                    }
                    transaction.commit();
                    last_length = length;
                    if !kept_thin.is_empty() || !folded_drags.is_empty() {
                        folded_drags.clear();
                        if !kept_thin.is_empty() {
                            let scene = ui.scene.borrow();
                            for d in dragged.as_slice() {
                                if kept_thin.contains(&d.session) && scene.contains(d.node) {
                                    folded_drags.push((
                                        d.session,
                                        d.node,
                                        drag_memory.is_ambiguous(d.session),
                                    ));
                                    if drag_memory.arm_end_notify(d.session) {
                                        ui.input.notify_on_drag_session_end(
                                            d.session,
                                            mounted_revision.clone(),
                                        );
                                    }
                                }
                            }
                        }
                        if folded_drags.is_empty() {
                            folded_drags = Vec::new();
                        }
                    }
                    if added_measurements {
                        // Subscribe to observations registered during this
                        // untracked mount transaction on the next effect pass.
                        mounted_revision.update(|value| *value = value.wrapping_add(1));
                    }
                    extent.set(total);
                    // Application key/build callbacks may request a new scroll
                    // position. Let the queued pass handle it instead of
                    // replacing that request with this pass's old geometry.
                    let request_unchanged = offset.get().to_bits() == requested.to_bits();
                    if request_unchanged && !ancestor {
                        anchor = next_anchor;
                        offset.set(position);
                    } else {
                        // One scrolled by the view around it keeps the
                        // heights its last pass saw, so that a move with the
                        // same is the view scrolling, not its rows settling
                        // (spare time builds ahead of a scroll); never where
                        // it is, which that view says (with no position, no
                        // pass moves it to its anchor row).
                        anchor = next_anchor.filter(|_| ancestor).map(|anchor| Anchor {
                            position: f32::NAN,
                            ..anchor
                        });
                    }
                    let keep_reveal = measured
                        && request_unchanged
                        && (added_measurements
                            || pending_measurement
                            || measurement_changed
                            || asked.is_some()
                            || request.is_some_and(|(serial, _)| serial != handled_request));
                    let mut requested_focus = None;
                    if let Some(navigation) = &navigation {
                        let nav_rows = if occ.is_empty() {
                            let main = entries.primary();
                            keys.iter()
                                .map(|(key, index, ..)| (*index, main[key].node))
                                .collect()
                        } else {
                            keys.iter()
                                .enumerate()
                                .map(|(i, (key, index, ..))| {
                                    (*index, entries.get(key, occ[i]).expect("a row").node)
                                })
                                .collect()
                        };
                        navigation.update(&ui, root, length, nav_rows);
                        if let Some((serial, _)) = request {
                            handled_request = serial;
                        }
                        if let Some((index, _, true)) = target.filter(|_| request_unchanged) {
                            if let Some((i, (key, ..))) = keys
                                .iter()
                                .enumerate()
                                .find(|(_, (_, candidate, ..))| *candidate == index)
                            {
                                requested_focus = Some(
                                    entries
                                        .get(key, occ.get(i).copied().unwrap_or(0))
                                        .expect("a row")
                                        .node,
                                );
                                ui.input.focus(&ui.scene, requested_focus);
                            }
                        } else if removed_focus && ui.input.focused().is_none() {
                            ui.input.focus(&ui.scene, Some(root));
                        }
                    }
                    // Follow a destination through measurement, but never
                    // override a newer pixel request or focus owner.
                    pending_reveal = target
                        .filter(|_| {
                            keep_reveal
                                && requested_focus
                                    .is_none_or(|node| ui.input.focused() == Some(node))
                        })
                        .map(|(index, align, keys)| {
                            (index, align, position, ui.input.focused(), keys)
                        });
                });
            });
        },
    )))
    .list_rows(source)
}
