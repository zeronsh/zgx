//! Native accessibility tree translation. Stable IDs survive incremental updates.
pub mod audit;
use accesskit::{Action, Node, NodeId as AccessibleId, Tree, TreeId, TreeUpdate};
use rustc_hash::{FxHashMap as HashMap, FxHashSet as HashSet};
use unicode_segmentation::UnicodeSegmentation;
use zgx::{
    scene::{NodeId, Scene},
    semantics::{Live, Role, ScrollAxis, SemanticNode, SemanticRevision, Semantics},
};

/// How often assistive technology hears of geometry alone changing (things
/// moving, scrolling, fading) while nothing it reads by name, value,
/// selection or focus did: an animation otherwise rebuilt the tree every
/// frame. AccessKit answers bounds and hit tests from the tree it was last
/// given, so those are at most this stale while content moves, and exact
/// once it stops.
pub(crate) const GEOMETRY_EVERY: std::time::Duration = std::time::Duration::from_millis(100);

/// Whether a change goes to assistive technology at once rather than paced
/// (`GeometryPacer`): focus moving always, and a node a reader asked to
/// scroll in (`revealed`: its new place, before the reader reads it);
/// names, values and selection changing while a screen reader runs
/// (`screen_reader`, asked only then), as it speaks them. Other clients
/// (the touch keyboard's host, voice access) read names as they need them.
pub(crate) fn urgent(
    focused: bool,
    revealed: bool,
    semantics: bool,
    screen_reader: impl FnOnce() -> bool,
) -> bool {
    focused || revealed || (semantics && screen_reader())
}

/// Whether a screen reader runs (Narrator, NVDA, JAWS set the system's flag,
/// `SPI_GETSCREENREADER`; on macOS VoiceOver or Switch Control, which
/// `NSWorkspace` says live): what it speaks goes out at once. A launcher or
/// window manager reading the tree isn't one. Elsewhere, where no such flag
/// is read, as if one always ran.
pub(crate) fn screen_reader() -> bool {
    #[cfg(windows)]
    {
        use windows::{
            Win32::UI::WindowsAndMessaging::{
                SPI_GETSCREENREADER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
            },
            core::BOOL,
        };
        let mut on = BOOL(0);
        // SAFETY: reads one system setting into a local.
        let read = unsafe {
            SystemParametersInfoW(
                SPI_GETSCREENREADER,
                0,
                Some((&raw mut on).cast()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        };
        read.is_err() || on.as_bool()
    }
    #[cfg(target_os = "macos")]
    {
        let workspace = objc2_app_kit::NSWorkspace::sharedWorkspace();
        workspace.isVoiceOverEnabled() || workspace.isSwitchControlEnabled()
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        true
    }
}

/// When a window's accessibility tree is updated: at once for a change a
/// reader hears (`changed`: names, values, selection, focus, the first
/// tree), and for geometry alone at most every `GEOMETRY_EVERY`, a change
/// held meanwhile going out at its `deadline`.
#[derive(Default)]
pub(crate) struct GeometryPacer {
    last: Option<std::time::Instant>,
    held: Option<std::time::Instant>,
}
/// What an update of the tree at a given moment does (`GeometryPacer`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TreeUpdateKind {
    /// Everything that changed, geometry included.
    Full,
    /// Only what a reader hears changed (names, values, focus), while a
    /// geometry change waits its turn: nodes that only moved keep what was
    /// sent (`AccessibilityTree::update_names`).
    Names,
}
impl GeometryPacer {
    /// Whether to update the tree at `now` (`update_kind`, either kind).
    #[cfg(test)]
    pub(crate) fn update_now(
        &mut self,
        now: std::time::Instant,
        changed: bool,
        geometry: bool,
    ) -> bool {
        self.update_kind(now, changed, geometry).is_some()
    }
    /// How to update the tree at `now`, if at all: a change a reader hears
    /// goes at once, but while geometry isn't due it goes alone (`Names`),
    /// so a name changing every frame (a timer, a status) doesn't send
    /// every frame's geometry too, nor put geometry off.
    pub(crate) fn update_kind(
        &mut self,
        now: std::time::Instant,
        changed: bool,
        geometry: bool,
    ) -> Option<TreeUpdateKind> {
        let due = self.last.is_none_or(|last| now >= last + GEOMETRY_EVERY);
        let pending = geometry || self.held.is_some();
        if (changed && !pending) || (pending && due) {
            self.last = Some(now);
            self.held = None;
            return Some(TreeUpdateKind::Full);
        }
        if geometry && let Some(last) = self.last {
            self.held.get_or_insert(last + GEOMETRY_EVERY);
        }
        changed.then_some(TreeUpdateKind::Names)
    }
    /// A full update at `now`, whatever is held (a reveal, which moves what
    /// it shows).
    pub(crate) fn full(&mut self, now: std::time::Instant) -> TreeUpdateKind {
        self.last = Some(now);
        self.held = None;
        TreeUpdateKind::Full
    }
    /// Defer any pending geometry update until at least `until` (e.g. while an
    /// active scroll gesture is running), so the update flushes cleanly as soon
    /// as scrolling settles without stalling mid-scroll frames.
    pub(crate) fn defer(&mut self, until: std::time::Instant) {
        self.held = Some(match self.held {
            Some(existing) if existing > until => existing,
            _ => until,
        });
    }
    /// When a held geometry change goes out, if one is held.
    pub(crate) fn deadline(&self) -> Option<std::time::Instant> {
        self.held
    }
}

/// Projects a scene's semantics into AccessKit tree updates, keeping each
/// node's accessible ID for as long as the node lives.
#[derive(Default)]
#[cfg_attr(debug_assertions, derive(Clone))]
pub struct AccessibilityTree {
    ids: HashMap<NodeId, AccessibleId>,
    next: u64,
    cache: HashMap<AccessibleId, Node>,
    projection_revisions: HashMap<NodeId, SemanticRevision>,
    text_runs: HashMap<NodeId, Vec<AccessibleId>>,
    text_positions: HashMap<AccessibleId, (NodeId, Vec<usize>)>,
    /// Labels projected as blocks of a selectable region's text: their runs
    /// end with a break.
    blocks: HashSet<NodeId>,
    /// Long fields' runs, by line: the lines in their window (`long_lines`).
    long_runs: HashMap<NodeId, HashMap<usize, LineRuns>>,
    /// Where the text node showing a node's runs was when they were placed
    /// (`Scene::text_lines`): moved (scrolled in its field), they are again.
    run_boxes: HashMap<NodeId, zgx::scene::Rect>,
    /// The atoms a field's runs took as one character each (`fold_units`),
    /// for the fields that have any.
    run_units: HashMap<NodeId, std::sync::Arc<[zgx::semantics::TextUnit]>>,
    /// The rich text whose spans' looks a label's runs were told
    /// (`TextLook::spans`), for the labels showing one.
    rich_looks: HashMap<NodeId, std::sync::Arc<zgx::rich_text::RichText>>,
    /// The scene's `language_revision` at the last update: changed, every
    /// node is projected again, its language perhaps an ancestor's.
    language_revision: u64,
    /// The generic families' faces the last update named (`drawn_families`):
    /// known once the process's first fonts load, which may be after a
    /// window's first update, every text's face is told again.
    families: Option<&'static [Option<String>; 3]>,
    /// What the last whole walk found: an update that changes none of it
    /// looks only at the nodes that changed (`dirty_nodes`).
    walk: Option<Walk>,
    /// What the scene's flushes changed since (`note_flush`).
    changes: FlushChanges,
    /// The semantics' `revision` at the last update.
    seen_revision: u64,
    /// The node focused at the last update.
    last_focused: Option<NodeId>,
    /// The last update looked only at what changed: checked in debug builds.
    #[cfg(debug_assertions)]
    looked_at_changes: bool,
}
/// What a whole walk of the scene found: which nodes are in the accessible
/// tree and how they hang together. Nothing here changes unless a flush says
/// children changed or something composites differently, or a node's
/// [`Shape`] does.
#[cfg_attr(debug_assertions, derive(Clone))]
struct Walk {
    /// Each node in the tree: its place in paint order and its shape.
    nodes: HashMap<NodeId, (u32, Shape)>,
    /// Those nodes and the root.
    visible: HashSet<NodeId>,
    children: HashMap<NodeId, Vec<AccessibleId>>,
    /// The controls inline in a paragraph's text (`SemanticNode::inline_range`),
    /// by paragraph: most trees have none.
    inline: HashMap<NodeId, Vec<(NodeId, AccessibleId)>>,
    list_items: HashMap<NodeId, (usize, usize)>,
    /// A select's open menu and its options, as the platform's own list
    /// (`select_list_role`): most trees have none.
    select_lists: HashMap<NodeId, accesskit::Role>,
    /// Nodes painted at no opacity: shown again, the tree has more in it.
    faded_out: HashSet<NodeId>,
    scale: f64,
    /// Scroll content whose offset is a node's AccessKit transform: the
    /// nearest accessible node around it (`holders`, holder to content),
    /// holding no other. A scroll moves that one node, as a client places
    /// what it holds by it; none under a scaled, turned or zoomed node.
    holders: HashMap<NodeId, NodeId>,
    contents: HashMap<NodeId, NodeId>,
    /// The holders over each node in the accessible tree, its own included:
    /// its box as sent is where it shows less their offsets.
    frames: HashMap<NodeId, Vec<NodeId>>,
    /// For each scroll content: what a scroll of it changes as sent (its
    /// holder, and what is under the holder but not in the content, or the
    /// reverse), and what goes with it (in it and under its holder), which
    /// changes only coming near the window or going from it.
    moving: HashMap<NodeId, Vec<NodeId>>,
    riding: HashMap<NodeId, Vec<NodeId>>,
}
/// What of a node's information decides the tree around it: changed, the
/// update walks the whole scene.
#[derive(Clone, Copy, PartialEq)]
struct Shape {
    role: Role,
    hidden: bool,
    disabled: bool,
    logical_parent: Option<NodeId>,
    /// A label saying nothing is left out.
    empty: bool,
}
impl Shape {
    fn of(semantic: &SemanticNode) -> Self {
        Self {
            role: semantic.role,
            hidden: semantic.hidden,
            disabled: semantic.disabled,
            logical_parent: semantic.logical_parent,
            empty: semantic
                .value
                .as_deref()
                .unwrap_or(&semantic.label)
                .is_empty(),
        }
    }
}
/// What flushes changed since the last update looked (`note_flush`).
#[derive(Clone, Default)]
struct FlushChanges {
    /// The last flush heard of; none yet: nothing is known of what came before.
    flush: Option<u64>,
    /// Children changed, something composites differently, or a flush went
    /// unheard: a walk is due.
    structure: bool,
    /// As `structure`, for where nodes are: a whole update is due (an update
    /// of names alone leaves it due).
    geometry: bool,
    /// Nodes placed elsewhere.
    moved: Vec<NodeId>,
    /// Nodes painted differently, which may be shown or hidden now.
    painted: Vec<NodeId>,
    /// Scroll content that scrolled (a holder's, `Walk::contents`), still
    /// showing: its holder's transform changes, not the tree.
    scrolled: Vec<NodeId>,
}
/// More changes than this since the last update: a walk is as quick.
const CHANGES_KEPT: usize = 4096;
/// A line of a long field, as text runs: kept while its text is, so an edit
/// sends the runs of the lines it changed, and a scroll those it shows.
#[cfg_attr(debug_assertions, derive(Clone))]
struct LineRuns {
    /// The line, with its break.
    text: String,
    /// Where it starts in the field's text, as its runs' positions say.
    start: usize,
    ids: Vec<AccessibleId>,
    /// Each run's characters' offsets, from the line's start.
    offsets: Vec<Vec<usize>>,
}
impl AccessibilityTree {
    /// Its line of a memory report: the nodes projected for assistive
    /// technology and the tables mapping them to the scene's (each node's
    /// own properties, and the platform's copy of the tree a client reads,
    /// are not counted). Worked out only as a report asks.
    #[cold]
    pub(crate) fn memory(&self, report: &mut zgx::memory::Report) {
        use zgx::memory::{map_bytes, set_bytes, vec_bytes};
        let long: usize = self
            .long_runs
            .values()
            .map(|lines| {
                map_bytes(lines)
                    + lines
                        .values()
                        .map(|line| line.text.capacity() + vec_bytes(&line.ids))
                        .sum::<usize>()
            })
            .sum();
        let bytes = map_bytes(&self.ids)
            + map_bytes(&self.cache)
            + map_bytes(&self.projection_revisions)
            + map_bytes(&self.text_runs)
            + self.text_runs.values().map(vec_bytes).sum::<usize>()
            + map_bytes(&self.text_positions)
            + self
                .text_positions
                .values()
                .map(|(_, at)| vec_bytes(at))
                .sum::<usize>()
            + set_bytes(&self.blocks)
            + map_bytes(&self.long_runs)
            + long
            + map_bytes(&self.run_boxes);
        report.add(
            "accessibility",
            "nodes projected (their properties uncounted)",
            Some(self.cache.len()),
            Some(bytes),
        );
    }
    /// An empty tree: the first update is a complete snapshot.
    pub fn new() -> Self {
        Self::default()
    }
    /// Force a complete snapshot when a native accessibility client reconnects.
    pub fn reset(&mut self) {
        self.cache.clear();
        self.projection_revisions.clear();
        self.walk = None;
        self.changes = FlushChanges::default();
    }
    /// Hear what the flush just done changed, which an update can then look
    /// at alone. Until the first call every update walks the whole scene.
    pub fn note_flush(&mut self, scene: &Scene) {
        use zgx::scene::repaint;
        let (flushes, repainted) = scene.repaints();
        let changes = &mut self.changes;
        if changes
            .flush
            .is_none_or(|last| last + 1 != *flushes.start())
        {
            changes.structure = true;
            changes.geometry = true;
        }
        changes.flush = Some(*flushes.end());
        for (id, flags) in repainted {
            // Scroll content its holder places (`Walk::contents`), still
            // showing: it scrolled, which changes no node in the tree but the
            // holder's transform. Hidden or faded out, the tree changes.
            let scrolled = flags & repaint::CHILDREN == 0
                && flags & repaint::COMPOSITE != 0
                && self.walk.as_ref().is_some_and(|walk| {
                    walk.contents.contains_key(id) && !walk.faded_out.contains(id)
                })
                && scene.contains(*id)
                && scene.effects(*id).opacity > 0.
                && scene.layout_visible(*id);
            if scrolled {
                if !changes.scrolled.contains(id) {
                    changes.scrolled.push(*id);
                }
            } else if flags & (repaint::CHILDREN | repaint::COMPOSITE) != 0 {
                changes.structure = true;
                changes.geometry = true;
            }
            if flags & repaint::MOVED != 0 {
                changes.moved.push(*id);
            }
            if flags & repaint::PAINT != 0 {
                changes.painted.push(*id);
            }
        }
        if changes.moved.len() + changes.painted.len() + changes.scrolled.len() > CHANGES_KEPT {
            changes.structure = true;
            changes.geometry = true;
            changes.moved = Vec::new();
            changes.painted = Vec::new();
            changes.scrolled = Vec::new();
        }
    }
    /// The nodes to look at, in paint order, if an update need look at no
    /// others: nothing has changed which nodes are in the tree or how they
    /// hang together, and each of the rest reads nothing that changed. `None`:
    /// the whole scene.
    fn dirty_nodes(
        &mut self,
        scene: &Scene,
        semantics: &Semantics,
        focused: Option<NodeId>,
        scale: f64,
        geometry: bool,
    ) -> Option<Vec<NodeId>> {
        let walk = self.walk.as_ref()?;
        let changes = &self.changes;
        if changes.flush.is_none()
            || changes.structure
            || (geometry && changes.geometry)
            || walk.scale != scale
            || scene.has_inert()
            || semantics.has_errors()
            // Between flushes (a held update falling due after a handler
            // unmounted something): no flush has said so yet, and what they
            // said moved may be gone.
            || scene.restructured_since_flush()
            // Placed by holders as translations, but something now scales
            // or turns: placed otherwise.
            || (!walk.holders.is_empty() && scene.any_transformed())
        {
            return None;
        }
        // Painted differently, it may have been hidden or shown.
        for id in &changes.painted {
            if walk.faded_out.contains(id) || (scene.contains(*id) && !scene.layout_visible(*id)) {
                return None;
            }
        }
        let mut dirty = Vec::new();
        if semantics.revision() != self.seen_revision {
            for (id, semantic) in semantics.changed_since(self.seen_revision) {
                if walk.nodes.get(&id)?.1 != Shape::of(semantic) {
                    return None;
                }
                dirty.push(id);
            }
            // Something changed no node's own information says.
            if dirty.is_empty() {
                return None;
            }
        }
        if geometry {
            for id in &changes.moved {
                // A node without its own is its nearest around it, which may
                // read where it is (the text showing its name).
                let shown = std::iter::once(*id)
                    .chain(scene.ancestors(*id))
                    .find(|node| walk.nodes.contains_key(node));
                dirty.extend(shown);
            }
            // Scrolled: its holder's transform, what doesn't go with it, and
            // what comes near the window or goes from it (shaped or let go
            // there), or near and as sent elsewhere.
            if !changes.scrolled.is_empty() {
                let window = scene.bounds(scene.root());
                let window = accesskit::Rect::new(
                    0.,
                    0.,
                    window.width as f64 * scale,
                    window.height as f64 * scale,
                );
                for content in &changes.scrolled {
                    dirty.extend(walk.moving.get(content)?);
                    for id in walk.riding.get(content)? {
                        let r = scene.hit_bounds(*id);
                        let shown = accesskit::Rect::new(
                            r.x as f64 * scale,
                            r.y as f64 * scale,
                            (r.x + r.width) as f64 * scale,
                            (r.y + r.height) as f64 * scale,
                        );
                        let (fx, fy) = frame(walk, scene, *id, scale);
                        let cached = self.ids.get(id).and_then(|native| self.cache.get(native));
                        let (sx, sy) = self.sent_frame(walk, *id);
                        let was = shown + accesskit::Vec2::new(sx - fx, sy - fy);
                        let near = far_side(shown, window).is_none();
                        let as_sent = cached.and_then(Node::bounds)
                            == Some(shown + accesskit::Vec2::new(-fx, -fy));
                        if far_side(was, window) != far_side(shown, window) || (near && !as_sent) {
                            dirty.push(*id);
                        }
                    }
                }
            }
        }
        for node in [focused, self.last_focused].into_iter().flatten() {
            if walk.nodes.contains_key(&node) {
                dirty.push(node);
            }
        }
        dirty.sort_unstable_by_key(|id| walk.nodes[id].0);
        dirty.dedup();
        // Most of the tree: as quick to walk it.
        (dirty.len() * 2 <= walk.nodes.len()).then_some(dirty)
    }
    /// The offsets of the holders over `id` as last sent (their transforms
    /// in the cache): where a scroll since moved it from.
    fn sent_frame(&self, walk: &Walk, id: NodeId) -> (f64, f64) {
        let Some(over) = walk.frames.get(&id) else {
            return (0., 0.);
        };
        over.iter().fold((0., 0.), |(x, y), holder| {
            let sent = self
                .ids
                .get(holder)
                .and_then(|native| self.cache.get(native))
                .and_then(Node::transform)
                .map_or([0.; 6], |t| t.as_coeffs());
            (x + sent[4], y + sent[5])
        })
    }
    /// A window at rest: the room its tables took for what has gone.
    pub fn rest(&mut self) {
        self.ids.shrink_to_fit();
        self.cache.shrink_to_fit();
        self.projection_revisions.shrink_to_fit();
        self.text_runs.shrink_to_fit();
        self.text_positions.shrink_to_fit();
        self.blocks.shrink_to_fit();
        self.long_runs.shrink_to_fit();
        self.run_boxes.shrink_to_fit();
    }
    fn id(&mut self, node: NodeId) -> AccessibleId {
        *self.ids.entry(node).or_insert_with(|| {
            self.next += 1;
            AccessibleId(self.next)
        })
    }
    /// The scene node an accessible ID stands for, if it is still mounted.
    pub fn scene_node(&self, id: AccessibleId) -> Option<NodeId> {
        self.ids
            .iter()
            .find_map(|(node, a)| (*a == id).then_some(*node))
    }
    /// Convert native grapheme positions to committed UTF-8 byte offsets.
    /// Removed runs and selections spanning different editors are rejected.
    pub fn resolve_selection(
        &self,
        selection: &accesskit::TextSelection,
    ) -> Option<(NodeId, usize, usize)> {
        let (anchor_owner, anchor) = self.text_positions.get(&selection.anchor.node)?;
        let (focus_owner, focus) = self.text_positions.get(&selection.focus.node)?;
        if anchor_owner != focus_owner {
            return None;
        }
        Some((
            *anchor_owner,
            anchor[selection.anchor.character_index.min(anchor.len() - 1)],
            focus[selection.focus.character_index.min(focus.len() - 1)],
        ))
    }
    /// Convert a native selection across labels (a selectable region's) to
    /// each end's label and UTF-8 offset into its value.
    pub fn resolve_document_selection(
        &self,
        selection: &accesskit::TextSelection,
    ) -> Option<((NodeId, usize), (NodeId, usize))> {
        let end = |position: &accesskit::TextPosition| {
            let (owner, offsets) = self.text_positions.get(&position.node)?;
            Some((
                *owner,
                offsets[position.character_index.min(offsets.len() - 1)],
            ))
        };
        Some((end(&selection.anchor)?, end(&selection.focus)?))
    }
    /// A long field's runs, for `lines` of its `text`: a line's runs kept
    /// while its text is (moved, if it moved), made for the lines that
    /// changed or came into the window, and the rest let go.
    fn long_runs(
        &mut self,
        owner: NodeId,
        text: &zgx::text::Text,
        lines: std::ops::Range<usize>,
        nodes: &mut Vec<(AccessibleId, Node)>,
    ) {
        let mut was = self.long_runs.remove(&owner).unwrap_or_default();
        let mut kept = HashMap::with_capacity_and_hasher(lines.len(), Default::default());
        let mut ids = Vec::new();
        let count = text.line_count();
        for line in lines.start.min(count)..lines.end.min(count) {
            let range = text.line_range(line);
            let end = if line + 1 < count {
                range.end + 1
            } else {
                range.end
            };
            let value = text.slice(range.start..end);
            let mut entry = match was.remove(&line) {
                Some(entry)
                    if entry.text == *value
                        && entry.ids.iter().all(|id| self.cache.contains_key(id)) =>
                {
                    entry
                }
                old => {
                    // A grapheme too long for AccessKit: the line has no runs.
                    let Some(runs) = text_run_data(&value, false) else {
                        continue;
                    };
                    let mut run_ids = old.map(|old| old.ids).unwrap_or_default();
                    run_ids.truncate(runs.len());
                    while run_ids.len() < runs.len() {
                        self.next += 1;
                        run_ids.push(AccessibleId(self.next));
                    }
                    let count = runs.len();
                    let mut offsets = Vec::with_capacity(count);
                    for (index, run) in runs.into_iter().enumerate() {
                        offsets.push(run.offsets);
                        let mut node = Node::new(accesskit::Role::TextRun);
                        node.set_value(run.value);
                        node.set_character_lengths(run.lengths);
                        node.set_word_starts(run.words);
                        // A line's runs (cut at 255 characters) are one line.
                        if index > 0 {
                            node.set_previous_on_line(run_ids[index - 1]);
                        }
                        if index + 1 < count {
                            node.set_next_on_line(run_ids[index + 1]);
                        }
                        nodes.push((run_ids[index], node));
                    }
                    LineRuns {
                        text: value.into_owned(),
                        start: usize::MAX,
                        ids: run_ids,
                        offsets,
                    }
                }
            };
            if entry.start != range.start {
                entry.start = range.start;
                for (id, offsets) in entry.ids.iter().zip(&entry.offsets) {
                    let at = offsets.iter().map(|offset| offset + range.start).collect();
                    self.text_positions.insert(*id, (owner, at));
                }
            }
            ids.extend_from_slice(&entry.ids);
            kept.insert(line, entry);
        }
        self.long_runs.insert(owner, kept);
        if ids.is_empty() {
            self.text_runs.remove(&owner);
        } else {
            self.text_runs.insert(owner, ids);
        }
    }
    /// The native position of UTF-8 offset `byte` into label `owner`'s runs.
    fn text_position(&self, owner: NodeId, byte: usize) -> Option<accesskit::TextPosition> {
        let ids = self.text_runs.get(&owner)?;
        Some(run_position(ids, &self.text_positions, byte))
    }
    /// `runs` with each of `units` (a field's atoms) one character, kept as
    /// the runs' atoms for `id`.
    fn fold_units(
        &mut self,
        id: NodeId,
        runs: Vec<TextRunData>,
        units: Option<&std::sync::Arc<[zgx::semantics::TextUnit]>>,
    ) -> Vec<TextRunData> {
        match units {
            Some(units) => {
                self.run_units.insert(id, units.clone());
                fold_units(runs, units)
            }
            None => {
                self.run_units.remove(&id);
                runs
            }
        }
    }
    /// Label `id`'s text runs as AccessKit's `TextRun` nodes, given ids
    /// kept across updates, into `nodes`.
    /// A rich text's runs are split where its `spans` change look, each
    /// told its span's.
    fn push_runs(
        &mut self,
        id: NodeId,
        runs: Vec<TextRunData>,
        spans: &[(std::ops::Range<usize>, TextLook<'_>)],
        (fx, fy): (f64, f64),
        nodes: &mut Vec<(AccessibleId, Node)>,
    ) {
        let runs = split_runs(runs, spans);
        let mut span = 0;
        let ids = self.text_runs.entry(id).or_default();
        ids.truncate(runs.len());
        while ids.len() < runs.len() {
            self.next += 1;
            ids.push(AccessibleId(self.next));
        }
        // Whether each run's line goes on into the next.
        let joined: Vec<bool> = runs
            .iter()
            .map(|run| !run.wraps && !run.value.ends_with(['\n', '\r']))
            .collect();
        let count = runs.len();
        for (index, run) in runs.into_iter().enumerate() {
            let mut text = Node::new(accesskit::Role::TextRun);
            while spans
                .get(span)
                .is_some_and(|(range, _)| range.end <= run.offsets[0])
            {
                span += 1;
            }
            if let Some((_, look)) = spans.get(span) {
                look.set_on(&mut text);
            }
            text.set_value(run.value);
            text.set_character_lengths(run.lengths);
            text.set_word_starts(run.words);
            if let Some(geometry) = run.geometry {
                // Less the offsets of the holders over its label.
                text.set_bounds(geometry.bounds + accesskit::Vec2::new(-fx, -fy));
                text.set_character_positions(geometry.positions);
                text.set_character_widths(geometry.widths);
                text.set_text_direction(if geometry.rtl {
                    accesskit::TextDirection::RightToLeft
                } else {
                    accesskit::TextDirection::LeftToRight
                });
            }
            if index > 0 && joined[index - 1] {
                text.set_previous_on_line(ids[index - 1]);
            }
            if index + 1 < count && joined[index] {
                text.set_next_on_line(ids[index + 1]);
            }
            self.text_positions.insert(ids[index], (id, run.offsets));
            nodes.push((ids[index], text));
        }
    }
    /// Keep `rich`, the rich text `id`'s runs were just told the looks of,
    /// or forget the last if it shows none.
    fn note_rich(&mut self, id: NodeId, rich: Option<&std::sync::Arc<zgx::rich_text::RichText>>) {
        match rich {
            Some(rich) => {
                self.rich_looks.insert(id, rich.clone());
            }
            None => {
                self.rich_looks.remove(&id);
            }
        }
    }
    /// What changed in the accessible tree since the last update: nodes whose
    /// semantics changed, and the focus. `title` names the window and `scale`
    /// converts its logical bounds to physical pixels.
    pub fn update(
        &mut self,
        scene: &Scene,
        semantics: &Semantics,
        focused: Option<NodeId>,
        title: &str,
        scale: f64,
    ) -> TreeUpdate {
        self.project(scene, semantics, focused, title, scale, true)
    }
    /// `update` for what a reader hears alone (names, values, focus, nodes
    /// added and gone), while geometry waits its turn: a node whose
    /// semantics are as sent, its children and state too, keeps what was
    /// sent though it moved, its box and runs coming with the next `update`.
    pub fn update_names(
        &mut self,
        scene: &Scene,
        semantics: &Semantics,
        focused: Option<NodeId>,
        title: &str,
        scale: f64,
    ) -> TreeUpdate {
        self.project(scene, semantics, focused, title, scale, false)
    }
    fn project(
        &mut self,
        scene: &Scene,
        semantics: &Semantics,
        focused: Option<NodeId>,
        title: &str,
        scale: f64,
        geometry: bool,
    ) -> TreeUpdate {
        #[cfg(debug_assertions)]
        let before = (self.walk.is_some() && self.changes.flush.is_some()).then(|| self.clone());
        let update = self.project_nodes(scene, semantics, focused, title, scale, geometry);
        #[cfg(debug_assertions)]
        if self.looked_at_changes
            && let Some(mut whole) = before
        {
            whole.walk = None;
            let sent = whole.project_nodes(scene, semantics, focused, title, scale, geometry);
            self.assert_same_as(&whole, &update, &sent);
        }
        update
    }
    /// What looking at the nodes that changed made is what walking them all
    /// makes: what a client would be told, and what's kept to tell it next.
    #[cfg(debug_assertions)]
    fn assert_same_as(&self, whole: &Self, update: &TreeUpdate, sent: &TreeUpdate) {
        let sorted = |update: &TreeUpdate| {
            let mut nodes: Vec<_> = update.nodes.iter().map(|(id, node)| (id.0, node)).collect();
            nodes.sort_by_key(|(id, _)| *id);
            format!("{nodes:#?} focus {:?}", update.focus)
        };
        assert_eq!(
            sorted(update),
            sorted(sent),
            "an update of what changed told a client what a whole walk wouldn't"
        );
        assert!(
            self.cache == whole.cache,
            "the nodes as sent differ from a whole walk's"
        );
        assert!(
            self.text_runs == whole.text_runs,
            "text runs differ from a whole walk's"
        );
        assert!(self.ids == whole.ids, "ids differ from a whole walk's");
        assert!(
            self.blocks == whole.blocks,
            "blocks differ from a whole walk's"
        );
        assert!(
            self.run_boxes == whole.run_boxes,
            "run boxes differ from a whole walk's"
        );
        assert!(
            self.projection_revisions == whole.projection_revisions,
            "revisions differ from a whole walk's"
        );
    }
    fn project_nodes(
        &mut self,
        scene: &Scene,
        semantics: &Semantics,
        focused: Option<NodeId>,
        title: &str,
        scale: f64,
        geometry: bool,
    ) -> TreeUpdate {
        let root = self.id(scene.root());
        if scene.language_revision() != self.language_revision {
            self.language_revision = scene.language_revision();
            self.projection_revisions.clear();
            self.walk = None;
        }
        let families = drawn_families();
        if !self
            .families
            .is_some_and(|told| std::ptr::eq(told, families))
        {
            self.families = Some(families);
            self.projection_revisions.clear();
            self.walk = None;
        }
        let dirty = self.dirty_nodes(scene, semantics, focused, scale, geometry);
        #[cfg(debug_assertions)]
        {
            self.looked_at_changes = dirty.is_some();
        }
        // Before anything is projected: its runs may go, for this update alone
        // to clear up (`ids`, `cache`, `text_positions` are whole walks' to).
        let runs_before: Vec<AccessibleId> = dirty
            .iter()
            .flatten()
            .flat_map(|id| self.text_runs.get(id).into_iter().flatten().copied())
            .collect();
        let (ordered, walk) = match dirty.as_deref() {
            Some(dirty) => {
                let ordered: Vec<_> = dirty
                    .iter()
                    .filter_map(|id| semantics.get(*id).map(|s| (*id, s)))
                    .collect();
                (ordered, self.walk.take().expect("dirty_nodes found one"))
            }
            None => self.walk_scene(scene, semantics, scale),
        };
        let (visible, children, list_items) = (&walk.visible, &walk.children, &walk.list_items);
        let select_lists = &walk.select_lists;
        let inline = &walk.inline;
        // Fields saying what is wrong with them, and the text that shows it
        // (most trees have none: no node is looked up for one).
        let any_errors = semantics.has_errors();
        let error_shown = if any_errors {
            error_texts(scene, semantics, &ordered)
        } else {
            HashMap::default()
        };
        let mut nodes = Vec::with_capacity(ordered.len() + 1);
        // Selectable regions projected now, and their selections: set once
        // their labels' runs are.
        let mut documents = Vec::new();
        let mut window = Node::new(accesskit::Role::Window);
        window.set_label(title);
        window.set_children(children.get(&scene.root()).cloned().unwrap_or_default());
        let bounds = scene.bounds(scene.root());
        window.set_bounds(accesskit::Rect::new(
            0.,
            0.,
            bounds.width as f64 * scale,
            bounds.height as f64 * scale,
        ));
        nodes.push((root, window));
        let window_box = accesskit::Rect::new(
            0.,
            0.,
            bounds.width as f64 * scale,
            bounds.height as f64 * scale,
        );
        for (id, semantic) in ordered {
            if id == scene.root() {
                continue;
            }
            let native = self.id(id);
            let disabled = semantic.disabled
                || scene
                    .ancestors(id)
                    .any(|ancestor| semantics.get(ancestor).is_some_and(|s| s.disabled));
            let revision = semantics
                .node_revision(id)
                .expect("projected semantic node");
            let role = (select_lists.get(&id).copied()).unwrap_or_else(|| semantic_role(semantic));
            // The controls inline in its text, where each stands in it:
            // none but in a paragraph with a citation or the like.
            let cuts: Vec<(std::ops::Range<usize>, AccessibleId)> = match inline.get(&id) {
                None => Vec::new(),
                Some(controls) => {
                    let mut cuts: Vec<_> = (controls.iter())
                        .filter_map(|(node, control)| {
                            Some((semantics.get(*node)?.inline_range.clone()?, *control))
                        })
                        .collect();
                    cuts.sort_by_key(|(range, _)| range.start);
                    cuts
                }
            };
            // What it controls (`View::controls`, a tab its panel) that
            // shows: a panel shown or hidden projects its tab again.
            let controls: Vec<AccessibleId> = (semantics.controls(id).into_iter())
                .filter(|node| visible.contains(node))
                .map(|node| self.id(node))
                .collect();
            // Names alone: a node as sent keeps what was sent, before its
            // geometry or text is looked at (moved, it goes with the next
            // full update, as geometry does for any client).
            if !geometry
                && focused != Some(id)
                && self.projection_revisions.get(&id) == Some(&revision)
                && self.cache.get(&native).is_some_and(|cached| {
                    let runs = self.text_runs.get(&id).map_or(&[][..], Vec::as_slice);
                    (select_lists.is_empty() || cached.role() == role)
                        && cached.is_disabled() == disabled
                        && cached.controls() == controls.as_slice()
                        && if cuts.is_empty() {
                            cached.children().iter().eq(children
                                .get(&id)
                                .into_iter()
                                .flatten()
                                .chain(runs))
                        } else {
                            {
                                let kids = children.get(&id).map_or(&[][..], Vec::as_slice);
                                cached.children()
                                    == in_reading_order(kids, runs, &cuts, &self.text_positions)
                            }
                        }
                })
            {
                continue;
            }
            // Assistive bounds: the box around where it shows, or where an
            // animation is taking it with `hit = "target"` (as Core
            // Animation's model layer): a reader's highlight goes ahead.
            let r = scene.hit_bounds(id);
            let shown = accesskit::Rect::new(
                r.x as f64 * scale,
                r.y as f64 * scale,
                (r.x + r.width) as f64 * scale,
                (r.y + r.height) as f64 * scale,
            );
            // As sent: where it shows less the offsets of the holders over it
            // (`Walk::holders`), which a client adds back; a holder's own
            // transform, its content's offset.
            let (fx, fy) = frame(&walk, scene, id, scale);
            let bounds = shown + accesskit::Vec2::new(-fx, -fy);
            let transform = walk.holders.get(&id).map(|content| {
                let t = scene.transform(*content);
                accesskit::Affine::translate((t.x as f64 * scale, t.y as f64 * scale))
            });
            let local = |r: zgx::scene::Rect| {
                zgx::scene::Rect::new(
                    r.x - (fx / scale) as f32,
                    r.y - (fy / scale) as f32,
                    r.width,
                    r.height,
                )
            };
            let kids = children.get(&id).map_or(&[][..], Vec::as_slice);
            let runs = self.text_runs.get(&id).map_or(&[][..], Vec::as_slice);
            // Text read as text: a label, or a text node that is a heading
            // (a label with a level). A heading holding text is named by
            // it, and its text reads as its own.
            let text = semantic.role == Role::Label
                || (semantic.role == Role::Heading
                    && matches!(
                        scene.kind(id),
                        zgx::scene::NodeKind::Text { .. } | zgx::scene::NodeKind::RichText { .. }
                    ));
            // A label in a selectable region is one of its blocks, which
            // break its text as a browser's paragraphs do.
            let block = text && scene.is_selectable(id);
            // How its text looks, a field's or a label's: a change (a theme)
            // projects it again.
            // A field's text: a text input's, and a spin button's or a combo
            // box's that is an editor (a stepper's, a combobox's), which
            // tells its selection, as GTK's have their entry's.
            let field = matches!(semantic.role, Role::TextInput | Role::MultilineTextInput)
                || (matches!(semantic.role, Role::SpinButton | Role::ComboBox)
                    && semantic.text_selection.is_some());
            let look_node = (text || field)
                .then(|| semantics.text_node(id).or(text.then_some(id)))
                .flatten()
                .filter(|node| scene.contains(*node));
            let look = look_node.and_then(|node| TextLook::of(scene, node));
            // A rich text's spans, each its own look, told by its runs: a
            // change to any (a span recoloured) projects them again.
            let rich = look_node.and_then(|node| match scene.kind(node) {
                zgx::scene::NodeKind::RichText { text } => Some(text),
                _ => None,
            });
            let rich_unchanged = match (rich, self.rich_looks.get(&id)) {
                (None, None) => true,
                (Some(now), Some(was)) => same_spans(now, was),
                _ => false,
            };
            // Reuse the existing cached node's geometry/children instead of
            // retaining another copy in the revision cache. Text runs must still
            // have live cached nodes/positions before omitting this projection.
            let runs_at = first_line(semantics, id)
                .or_else(|| semantics.text_node(id))
                .or(text.then_some(id))
                .filter(|node| scene.contains(*node))
                // Where it shows: a zoom or transform moves its runs too.
                .map(|node| local(scene.transformed_bounds(node)));
            // More than a window away, and on the side of it it was last
            // sent on: its box as sent stays (a reflow sends no node a
            // screen away, as it shapes none), and comes up to date as it
            // comes near. Above stays above, below below: a reader's order
            // and the way it scrolls to it are the same as the box's.
            let far = focused != Some(id)
                && far_side(shown, window_box).is_some_and(|now| {
                    self.cache
                        .get(&native)
                        .and_then(Node::bounds)
                        .and_then(|was| far_side(was + accesskit::Vec2::new(fx, fy), window_box))
                        == Some(now)
                });
            if self.projection_revisions.get(&id) == Some(&revision)
                && (far || self.run_boxes.get(&id).copied() == runs_at.filter(|_| !runs.is_empty()))
                && self.blocks.contains(&id) == block
                && rich_unchanged
                && self.cache.get(&native).is_some_and(|cached| {
                    let counted = list_items.get(&id);
                    (far || cached.bounds() == Some(bounds))
                        && (select_lists.is_empty() || cached.role() == role)
                        && cached.transform() == transform.as_ref()
                        && cached.is_disabled() == disabled
                        && cached.controls() == controls.as_slice()
                        && cached.position_in_set()
                            == set_position(semantic.position_in_set.or(counted.map(|c| c.0)))
                        && cached.size_of_set() == semantic.size_of_set.or(counted.map(|c| c.1))
                        && look.as_ref().is_none_or(|look| look.is_on(cached))
                        && if cuts.is_empty() {
                            cached.children().iter().eq(kids.iter().chain(runs))
                        } else {
                            cached.children()
                                == in_reading_order(kids, runs, &cuts, &self.text_positions)
                        }
                })
                && runs.iter().all(|run| {
                    self.cache.contains_key(run) && self.text_positions.contains_key(run)
                })
            {
                continue;
            }
            let mut native_children = kids.to_vec();
            let mut n = Node::new(role);
            if !controls.is_empty() {
                n.set_controls(controls);
            }
            if let Some(look) = &look {
                look.set_on(&mut n);
            }
            // A page drawn as an image embeds its own accessible tree
            // (another process's) as its last child: a frame holding a
            // document, as a browser's iframe is.
            // From the first projection: a role changed later stays as a
            // reader first cached it.
            #[cfg(all(target_os = "linux", feature = "webkitgtk"))]
            if let Some(embedding) = crate::native_host::webkitgtk::embedding(id) {
                n.set_role(accesskit::Role::Iframe);
                if let Some(embedding) = embedding {
                    n.set_author_id(embedding);
                }
            }
            // AccessKit Label content belongs in value; AT-SPI derives its
            // accessible name from value, rather than the control-label field.
            // A long field has none: its text is its runs, a page of it.
            let value = semantic.value.as_deref();
            let long = semantics.long_value(id).zip(semantics.long_lines(id));
            let text_value = if text {
                // A heading is also named by its text, as a browser's is.
                if semantic.role == Role::Heading {
                    n.set_label(semantic.label.clone());
                }
                Some(value.unwrap_or(&semantic.label))
            } else if semantic.role == Role::Heading {
                n.set_label(semantic.label.clone());
                None
            } else {
                // Named by another node (an unnamed popover by its trigger):
                // no label of its own, which would hide the other's.
                match semantics
                    .labelled_by(id)
                    .filter(|by| semantic.label.is_empty() && visible.contains(by))
                {
                    Some(by) => n.push_labelled_by(self.id(by)),
                    None => n.set_label(semantic.label.clone()),
                }
                value
            };
            // What it reads as: without the text of the controls inline in
            // it, which read as themselves where they stand.
            let read_value: Option<std::borrow::Cow<str>> = match text_value {
                Some(value) if !cuts.is_empty() => {
                    Some(zgx::semantics::heard_value(value, &cuts).into())
                }
                value => value.map(Into::into),
            };
            if let Some(active) = semantic.active_descendant.filter(|a| visible.contains(a)) {
                n.set_active_descendant(self.id(active));
            }
            if let Some(shortcut) = &semantic.shortcut {
                n.set_keyboard_shortcut(shortcut.clone());
            }
            if let Some(expanded) = semantic.expanded {
                n.set_expanded(expanded);
                // Opened or closed by assistive technology (`expand_action`):
                // UIA's ExpandCollapse, macOS's AXExpanded and AXShowMenu.
                if !disabled {
                    n.add_action(if expanded {
                        Action::Collapse
                    } else {
                        Action::Expand
                    });
                }
            }
            // An open menu closes by assistive technology as by Escape
            // (macOS's AXCancel).
            if semantic.role == Role::Menu {
                n.add_action(Action::Collapse);
            }
            if let Some(popup) = semantic.has_popup {
                n.set_has_popup(match popup {
                    zgx::semantics::PopupKind::Menu => accesskit::HasPopup::Menu,
                    zgx::semantics::PopupKind::Dialog => accesskit::HasPopup::Dialog,
                });
            }
            if semantic.modal {
                n.set_modal();
            }
            if let Some(level) = semantic.level {
                n.set_level(level);
            }
            if let Some(selected) = semantic.selected {
                n.set_selected(selected);
            }
            // A select's option is chosen, not checked.
            let option = role == accesskit::Role::ListBoxOption && semantic.role == Role::MenuItem;
            if let Some(chosen) = semantic.checked.filter(|_| option) {
                n.set_selected(chosen);
            }
            // A status is politely live unless it says otherwise, and an
            // alert assertively, as ARIA's are.
            let implicit = match semantic.role {
                Role::Status => Some(Live::Polite),
                Role::Alert => Some(Live::Assertive),
                _ => None,
            };
            match semantic.live.or(implicit) {
                Some(Live::Polite) => n.set_live(accesskit::Live::Polite),
                Some(Live::Assertive) => n.set_live(accesskit::Live::Assertive),
                None => {}
            }
            // An invalid field's error: flagged, and pointing at the text
            // that shows it (`aria-errormessage`), which the repository's
            // adapters give the platform as the field's. Otherwise (no such
            // text, or crates.io's adapters, which read neither) it is said
            // after the description, so it is heard as the field is reached.
            let error = if any_errors {
                semantics.error(id)
            } else {
                None
            };
            let shown = error.and_then(|_| error_shown.get(&id).copied());
            if error.is_some() {
                n.set_invalid(accesskit::Invalid::True);
                if let Some(target) = shown {
                    let target = self.id(target);
                    n.set_error_message(target);
                    n.push_described_by(target);
                }
            }
            let error = error.filter(|_| !cfg!(zgx_accesskit_patched) || shown.is_none());
            match (&semantic.description, error) {
                (Some(description), Some(error)) => {
                    n.set_description(format!("{description}. {error}"))
                }
                (Some(description), None) => n.set_description(description.clone()),
                (None, Some(error)) => n.set_description(error.to_owned()),
                (None, None) => {}
            }

            // A heading's text is its name and its runs; its value is left
            // to the platform (its level, on macOS), or the document would
            // read it twice.
            let heading = semantic.role == Role::Heading;
            if let Some(v) = read_value.as_deref().filter(|_| !heading) {
                n.set_value(v);
            }
            if let Some(placeholder) = &semantic.placeholder {
                n.set_placeholder(placeholder.clone());
            }
            if let Some(v) = semantic.checked.filter(|_| !option) {
                n.set_toggled(if semantic.mixed {
                    accesskit::Toggled::Mixed
                } else if v {
                    accesskit::Toggled::True
                } else {
                    accesskit::Toggled::False
                });
            }
            // A toggle button (`aria-pressed`): a button with its state,
            // which each platform reads as one (ATK's toggle button and
            // pressed, macOS's toggle, UIA's Toggle pattern).
            if let Some(pressed) = semantic.pressed.filter(|_| semantic.checked.is_none()) {
                n.set_toggled(if pressed {
                    accesskit::Toggled::True
                } else {
                    accesskit::Toggled::False
                });
            }

            if disabled {
                n.set_disabled();
            }
            // The language its text is in (`lang`), its own or what holds
            // it says: AccessKit gives what it holds the same.
            if let Some(language) = scene.language(id) {
                n.set_language(language.to_string());
            }
            if semantic.read_only {
                n.set_read_only();
            }
            if let Some(v) = semantic.numeric_value {
                n.set_numeric_value(v);
            }
            if let Some(v) = semantic.min {
                n.set_min_numeric_value(v);
            }
            if let Some(v) = semantic.max {
                n.set_max_numeric_value(v);
            }
            // What it moves by: UIA's RangeValue SmallChange, AT-SPI's
            // minimum increment. A slider's and a spin button's Page Up and
            // Down move ten steps: UIA's LargeChange says so, as Win32's
            // trackbar and WPF's slider say what theirs move.
            if let Some(step) = scene.numeric_step(id) {
                n.set_numeric_value_step(step);
                if matches!(semantic.role, Role::Slider | Role::SpinButton) {
                    n.set_numeric_value_jump(step * 10.);
                }
            }
            if matches!(
                semantic.role,
                Role::Button
                    | Role::Link
                    | Role::CheckBox
                    | Role::MenuItem
                    | Role::ListBoxOption
                    | Role::Tab
                    | Role::RadioButton
                    | Role::Switch
                    | Role::TreeItem
                    | Role::ColumnHeader
            ) {
                n.add_action(Action::Click);
            }
            if matches!(
                semantic.role,
                Role::TextInput
                    | Role::MultilineTextInput
                    | Role::Slider
                    | Role::ScrollBar
                    | Role::SpinButton
                    | Role::ComboBox
                    | Role::Splitter
            ) && !semantic.read_only
            {
                n.add_action(Action::SetValue);
            }
            // A field shows its context menu as the Menu key does
            // (VoiceOver's AXShowMenu, as an NSTextField's). On macOS a
            // one-line one confirms as Return in it does (AXConfirm, as an
            // NSTextField sends its action); on AT-SPI a one-line entry
            // (not a combo box's) does as its one action, "activate", as a
            // GtkEntry's. UIA's edits have no such action, and a Windows
            // edit no menu action.
            if field && !cfg!(windows) {
                n.add_action(Action::ShowContextMenu);
            }
            let confirms = match cfg!(target_os = "macos") {
                true => one_line_field(semantic),
                false => !cfg!(windows) && semantic.role == Role::TextInput,
            };
            if field && confirms && !semantic.read_only {
                n.add_action(Action::Click);
            }
            if matches!(
                semantic.role,
                Role::Button
                    | Role::Link
                    | Role::CheckBox
                    | Role::MenuItem
                    | Role::TextInput
                    | Role::MultilineTextInput
                    | Role::Slider
                    | Role::ScrollBar
                    | Role::Splitter
                    | Role::RadioButton
                    | Role::Switch
                    | Role::SpinButton
                    | Role::ComboBox
                    | Role::TreeItem
                    | Role::Cell
                    | Role::ColumnHeader
                    | Role::ListItem
                    | Role::ListBoxOption
                    | Role::Tab
                    | Role::Dialog
                    | Role::Menu
                    | Role::Tree
                    | Role::Grid
            ) {
                n.add_action(Action::Focus);
            }
            let counted = list_items.get(&id);
            if let Some(position) = set_position(semantic.position_in_set.or(counted.map(|c| c.0)))
            {
                n.set_position_in_set(position);
            }
            if let Some(size) = semantic.size_of_set.or(counted.map(|c| c.1)) {
                n.set_size_of_set(size);
            }
            if let Some(table) = &semantic.table {
                if let Some(row) = table.row {
                    n.set_row_index(row);
                }
                if let Some(column) = table.column {
                    n.set_column_index(column);
                }
                if let Some(rows) = table.rows {
                    n.set_row_count(rows);
                }
                if let Some(columns) = table.columns {
                    n.set_column_count(columns);
                }
                if table.multiselectable {
                    n.set_multiselectable();
                }
                match table.sort {
                    Some(zgx::semantics::SortOrder::Ascending) => {
                        n.set_sort_direction(accesskit::SortDirection::Ascending)
                    }
                    Some(zgx::semantics::SortOrder::Descending) => {
                        n.set_sort_direction(accesskit::SortDirection::Descending)
                    }
                    None => {}
                }
            }
            if scrolls(semantic) && semantic.size_of_set.is_some() {
                n.add_action(Action::Focus);
            }
            if scrolls(semantic) {
                match semantic.scroll_axis.unwrap_or(ScrollAxis::Vertical) {
                    ScrollAxis::Vertical => {
                        n.add_action(Action::ScrollUp);
                        n.add_action(Action::ScrollDown);
                    }
                    ScrollAxis::Horizontal => {
                        n.add_action(Action::ScrollLeft);
                        n.add_action(Action::ScrollRight);
                    }
                }
            }
            // A spin button steps as a slider does: macOS's AXIncrement and
            // AXDecrement (VoiceOver's VO-Up and VO-Down), as an NSStepper
            // has them; UIA steps it by its RangeValue's SmallChange.
            if matches!(
                semantic.role,
                Role::Slider | Role::ScrollBar | Role::Splitter
            ) || (semantic.role == Role::SpinButton && !semantic.read_only)
            {
                n.add_action(Action::Increment);
                n.add_action(Action::Decrement);
            }
            if semantic.role == Role::ScrollBar {
                n.set_orientation(match semantic.scroll_axis.unwrap_or(ScrollAxis::Vertical) {
                    ScrollAxis::Horizontal => accesskit::Orientation::Horizontal,
                    ScrollAxis::Vertical => accesskit::Orientation::Vertical,
                });
            }
            // A slider, a progress bar and a spin button go across, as
            // GTK's say (AT-SPI's `horizontal`).
            if matches!(
                semantic.role,
                Role::Slider | Role::Progress | Role::SpinButton
            ) {
                n.set_orientation(accesskit::Orientation::Horizontal);
            }
            // In a scroll view: a reader moving to it scrolls it in
            // (`AXScrollToVisible`, UIA's and AT-SPI's scroll-into-view).
            if scene.ancestors(id).any(|a| scene.is_scroll_content(a)) {
                n.add_action(Action::ScrollIntoView);
            }
            n.set_bounds(bounds);
            if let Some(transform) = transform {
                n.set_transform(transform);
            }
            if text || field {
                // The node its text shows in, while it shows that text (a
                // field composing shows other): its lines' geometry.
                // A text shown a line at a time: where its first shown line
                // is (its lines' geometry, `field_lines`).
                let apart = semantics.text_lines(id).filter(|_| text_value.is_some());
                let shown_in = match apart {
                    Some(_) => first_line(semantics, id).filter(|node| scene.contains(*node)),
                    None => semantics
                        .text_node(id)
                        .or(text.then_some(id))
                        .filter(|node| {
                            scene.contains(*node)
                                && match scene.kind(*node) {
                                    zgx::scene::NodeKind::Text { text, .. } => {
                                        // A secure field's text is told as
                                        // bullets, one a character.
                                        Some(&**text) == text_value
                                            || scene.font(*node).masked
                                                && text_value.is_some_and(|value| {
                                                    value.chars().all(|c| c == '\u{2022}')
                                                        && value.chars().count()
                                                            == text.chars().count()
                                                })
                                    }
                                    zgx::scene::NodeKind::RichText { .. } => text,
                                    _ => false,
                                }
                        }),
                };
                // Where it shows, and as its runs are sent (less its holders'
                // offsets: a scroll moves none of them).
                let shown_box = shown_in.map(|node| scene.transformed_bounds(node));
                let sent_box = shown_box.map(local);
                let was = self.run_boxes.get(&id).copied();
                let moved = was != sent_box;
                let unchanged = self
                    .ids
                    .get(&id)
                    .and_then(|native| self.cache.get(native))
                    .is_some_and(|cached| {
                        cached.role() == semantic_role(semantic)
                            && cached.value() == read_value.as_deref().filter(|_| !heading)
                    })
                    && self.blocks.contains(&id) == block
                    && self.run_units.get(&id) == semantic.text_units.as_ref()
                    && rich_unchanged
                    && self.text_runs.get(&id).is_none_or(|ids| {
                        ids.iter().all(|run| {
                            self.cache.contains_key(run) && self.text_positions.contains_key(run)
                        })
                    });
                let reusable = !moved && unchanged;
                // Only moved, its box the same size (scrolled): its runs keep
                // their shape, their boxes going with it, nothing shaped again.
                let shifted = match (was, sent_box) {
                    (Some(was), Some(now))
                        if moved
                            && unchanged
                            && long.is_none()
                            && apart.is_none()
                            && was.width == now.width
                            && was.height == now.height
                            && self.text_runs.contains_key(&id) =>
                    {
                        Some((
                            (now.x - was.x) as f64 * scale,
                            (now.y - was.y) as f64 * scale,
                            now,
                        ))
                    }
                    _ => None,
                };
                // Out of reach of the window (beyond a screen of it either
                // way), and not where the reader is: its runs keep the text,
                // shaped again once it comes near. A reader still gets every
                // character of it (`AXStringForRange`); only where they show
                // waits, as off-screen text isn't shown. Shaping every label
                // of a long list cost a reflow ~30 ms of a frame.
                let off_screen = shown_box.is_some_and(|shown| {
                    let window = scene.bounds(scene.root());
                    let (top, bottom) = (-window.height, window.height * 2.);
                    let (left, right) = (-window.width, window.width * 2.);
                    shown.y + shown.height < top
                        || shown.y > bottom
                        || shown.x + shown.width < left
                        || shown.x > right
                }) && focused != Some(id)
                    && text
                    && apart.is_none()
                    && long.is_none();
                if shifted.is_none()
                    && !reusable
                    && off_screen
                    && unchanged
                    && self.text_runs.contains_key(&id)
                {
                    // Kept as they are: their text is the label's.
                } else if shifted.is_none()
                    && !reusable
                    && off_screen
                    && self.text_runs.get(&id).is_none_or(Vec::is_empty)
                {
                    // First seen off-screen, or its text changed there: its
                    // text as runs, unshaped (no positions), and its box
                    // forgotten so that coming near shapes it.
                    self.run_boxes.remove(&id);
                    if block {
                        self.blocks.insert(id);
                    } else {
                        self.blocks.remove(&id);
                    }
                    // Approximate places, unshaped: its box, its graphemes
                    // spread across it, so a range's bounds come out near
                    // where it is (`AXBoundsForRange`) until it is shaped.
                    let value = text_value.unwrap_or("");
                    let lines = shown_box.map(|rect| vec![estimated_line(value, rect)]);
                    if let Some(runs) = text_run_data_on(value, block, lines.as_deref(), scale) {
                        let runs = self.fold_units(id, runs, semantic.text_units.as_ref());
                        let spans = TextLook::spans(scene, look_node, text_value);
                        self.push_runs(id, cut_runs(runs, &cuts), &spans, (fx, fy), &mut nodes);
                        self.note_rich(id, rich);
                    }
                } else if let Some((dx, dy, now)) = shifted {
                    self.run_boxes.insert(id, now);
                    for run in &self.text_runs[&id] {
                        let Some(cached) = self.cache.get(run) else {
                            continue;
                        };
                        let mut moved_run = cached.clone();
                        if let Some(b) = moved_run.bounds() {
                            moved_run.set_bounds(accesskit::Rect::new(
                                b.x0 + dx,
                                b.y0 + dy,
                                b.x1 + dx,
                                b.y1 + dy,
                            ));
                        }
                        nodes.push((*run, moved_run));
                    }
                } else if let Some((long, lines)) = &long {
                    self.blocks.remove(&id);
                    self.long_runs(id, long, lines.clone(), &mut nodes);
                } else if !reusable {
                    if block {
                        self.blocks.insert(id);
                    } else {
                        self.blocks.remove(&id);
                    }
                    match sent_box {
                        Some(sent) => self.run_boxes.insert(id, sent),
                        None => self.run_boxes.remove(&id),
                    };
                    #[cfg(test)]
                    SHAPED.with(|shaped| shaped.set(shaped.get() + 1));
                    let lines = match apart {
                        Some(apart) => field_lines(scene, apart, text_value.unwrap_or("")),
                        None => shown_in.and_then(|node| shown_lines(scene, node)),
                    };
                    if let Some(runs) =
                        text_run_data_on(text_value.unwrap_or(""), block, lines.as_deref(), scale)
                    {
                        let runs = self.fold_units(id, runs, semantic.text_units.as_ref());
                        let spans = TextLook::spans(scene, look_node, text_value);
                        self.push_runs(id, cut_runs(runs, &cuts), &spans, (fx, fy), &mut nodes);
                        self.note_rich(id, rich);
                    } else {
                        self.text_runs.remove(&id);
                        self.run_units.remove(&id);
                        self.rich_looks.remove(&id);
                    }
                }
                if let Some(ids) = self.text_runs.get(&id) {
                    let selection_position =
                        |byte: usize| run_position(ids, &self.text_positions, byte);
                    if !text && let Some((anchor, focus)) = semantic.text_selection {
                        n.set_text_selection(accesskit::TextSelection {
                            anchor: selection_position(anchor),
                            focus: selection_position(focus),
                        });
                    }
                    if !text {
                        n.add_action(Action::SetTextSelection);
                    }
                    if cuts.is_empty() {
                        native_children.extend(ids.iter().copied());
                    } else {
                        native_children = in_reading_order(kids, ids, &cuts, &self.text_positions);
                    }
                }
            } else {
                self.text_runs.remove(&id);
                self.run_units.remove(&id);
                self.rich_looks.remove(&id);
                self.blocks.remove(&id);
            }
            if let Some(selection) = semantic.document_selection {
                documents.push((nodes.len(), selection));
            }
            // A drop-down opens as a button does, as GTK's and a browser's
            // `<select>` do; an editable combo box (an editor, which always
            // tells its selection) doesn't.
            if semantic.role == Role::ComboBox && semantic.text_selection.is_none() {
                n.add_action(Action::Click);
            }
            n.set_children(native_children);
            nodes.push((native, n));
            self.projection_revisions.insert(id, revision);
        }
        for (index, (anchor, focus)) in documents {
            if let (Some(anchor), Some(focus)) = (
                self.text_position(anchor.0, anchor.1),
                self.text_position(focus.0, focus.1),
            ) {
                let node = &mut nodes[index].1;
                node.set_text_selection(accesskit::TextSelection { anchor, focus });
                node.add_action(Action::SetTextSelection);
            }
        }
        if dirty.is_some() {
            // Only the nodes looked at can have let runs go.
            for run in runs_before {
                let kept = dirty.iter().flatten().any(|id| {
                    self.text_runs
                        .get(id)
                        .is_some_and(|runs| runs.contains(&run))
                });
                if !kept {
                    self.text_positions.remove(&run);
                    self.cache.remove(&run);
                }
            }
        } else {
            let live: HashSet<_> = self
                .ids
                .values()
                .copied()
                .chain(self.text_runs.values().flatten().copied())
                .collect();
            self.text_positions.retain(|run, _| live.contains(run));
            self.cache.retain(|id, _| live.contains(id));
        }
        nodes.retain(|(id, node)| {
            if self.cache.get(id) == Some(node) {
                false
            } else {
                self.cache.insert(*id, node.clone());
                true
            }
        });
        self.walk = Some(walk);
        self.seen_revision = semantics.revision();
        self.last_focused = focused;
        self.changes.structure = false;
        self.changes.painted.clear();
        if geometry {
            self.changes.geometry = false;
            self.changes.moved.clear();
            self.changes.scrolled.clear();
        }
        let mut tree = Tree::new(root);
        tree.toolkit_name = Some("zgx".into());
        tree.toolkit_version = Some(env!("CARGO_PKG_VERSION").into());
        TreeUpdate {
            nodes,
            tree: Some(tree),
            tree_id: TreeId::ROOT,
            focus: focused
                .and_then(|n| self.ids.get(&n).copied())
                .unwrap_or(root),
        }
    }
    /// The whole scene: which nodes are in the accessible tree, in paint order,
    /// and how they hang together.
    fn walk_scene<'a>(
        &mut self,
        scene: &Scene,
        semantics: &'a Semantics,
        scale: f64,
    ) -> (Vec<(NodeId, &'a SemanticNode)>, Walk) {
        let mut faded_out = HashSet::default();
        let mut children: HashMap<NodeId, Vec<AccessibleId>> = HashMap::default();
        // Scene order, not hash-map iteration order, determines accessible traversal.
        let mut ordered: Vec<_> = scene
            .paint_items()
            .filter(|p| {
                let shown = p.effects.opacity > 0.0;
                if !shown {
                    faded_out.insert(p.id);
                }
                shown
            })
            .filter_map(|p| semantics.get(p.id).map(|s| (p.id, s)))
            // Text with nothing in it (a count at zero) says nothing: it
            // joins the tree when it has something to say.
            .filter(|(_, s)| {
                s.role != Role::Label || !s.value.as_deref().unwrap_or(&s.label).is_empty()
            })
            .collect();
        // What is hidden from assistive technology (`aria-hidden`) goes with
        // its subtree, and a control's unnamed images are its own (ARIA's
        // presentational children: its name says what it is, and a reader
        // hears no bare "image" inside a button). Only a tree with either
        // looks.
        let mut hidden = Vec::new();
        let mut bare_image = false;
        for (id, s) in &ordered {
            if s.hidden {
                hidden.push(*id);
            }
            bare_image |= s.role == Role::Image && s.label.is_empty();
        }
        if !hidden.is_empty() {
            ordered.retain(|(id, _)| !hidden.iter().any(|h| scene.is_within(*id, *h)));
        }
        // Inert content (a row playing its exit, gone from its data) is not
        // there to act on: a reader doesn't offer it.
        if scene.has_inert() {
            ordered.retain(|(id, _)| scene.inert_around(*id).is_none());
        }
        if bare_image {
            ordered.retain(|(id, s)| {
                !(s.role == Role::Image
                    && s.label.is_empty()
                    && within_control(scene, semantics, *id))
            });
        }
        let visible: HashSet<_> = ordered
            .iter()
            .map(|(id, _)| *id)
            .chain(std::iter::once(scene.root()))
            .collect();
        self.ids.retain(|id, _| visible.contains(id));
        self.projection_revisions
            .retain(|id, _| visible.contains(id));
        let mut parents = HashMap::default();
        for (id, _) in &ordered {
            if *id == scene.root() {
                continue;
            }
            let mut parent = scene.parent(*id);
            while let Some(p) = parent {
                if visible.contains(&p) {
                    break;
                }
                parent = scene.parent(p);
            }
            parents.insert(*id, parent.unwrap_or(scene.root()));
        }
        // Apply logical ownership without changing physical clipping or bounds.
        // Each accepted edge keeps the graph acyclic; invalid overrides retain
        // their physical parent and never introduce duplicate native children.
        for (id, semantic) in &ordered {
            if *id == scene.root() {
                continue;
            }
            let Some(parent) = semantic.logical_parent.filter(|p| visible.contains(p)) else {
                continue;
            };
            let mut ancestor = parent;
            let valid = loop {
                if ancestor == *id {
                    break false;
                }
                if ancestor == scene.root() {
                    break true;
                }
                let Some(next) = parents.get(&ancestor) else {
                    break false;
                };
                ancestor = *next;
            };
            if valid {
                parents.insert(*id, parent);
            }
        }
        let mut inline: HashMap<NodeId, Vec<(NodeId, AccessibleId)>> = HashMap::default();
        for (id, semantic) in &ordered {
            if *id == scene.root() {
                continue;
            }
            let child = self.id(*id);
            let parent = parents[id];
            children.entry(parent).or_default().push(child);
            if semantic.inline_range.is_some() && semantic.logical_parent == Some(parent) {
                inline.entry(parent).or_default().push((*id, child));
            }
        }
        // Where each list's items are in it ("3 of 5", as a browser's
        // `<li>` reads), and each menu's or menu bar's items (as Win32's
        // menus say, separators uncounted), for items the app doesn't say it
        // of: only a tree with a list or a menu counts.
        let mut list_items: HashMap<NodeId, (usize, usize)> = HashMap::default();
        let counts_items = |role: Role| matches!(role, Role::List | Role::Menu | Role::MenuBar);
        if ordered.iter().any(|(_, s)| counts_items(s.role)) {
            let mut counts: HashMap<NodeId, usize> = HashMap::default();
            let mut lists: Vec<(NodeId, NodeId, usize)> = Vec::new();
            for (id, semantic) in &ordered {
                let Some(&list) = parents.get(id) else {
                    continue;
                };
                let in_set = |parent: Role| match semantic.role {
                    Role::ListItem => parent == Role::List,
                    Role::MenuItem => matches!(parent, Role::Menu | Role::MenuBar),
                    _ => false,
                };
                if semantics.get(list).is_some_and(|s| in_set(s.role)) {
                    let count = counts.entry(list).or_default();
                    *count += 1;
                    lists.push((*id, list, *count));
                }
            }
            for (item, list, position) in lists {
                list_items.insert(item, (position, counts[&list]));
            }
        }
        // A select's open menu: off macOS, the platform's own list of its
        // options, as a Win32 and a WPF combo box's drop-down list is
        // (`select_list_role`).
        let mut select_lists: HashMap<NodeId, accesskit::Role> = HashMap::default();
        if select_list_role(Role::Menu).is_some()
            && ordered.iter().any(|(_, s)| s.role == Role::ComboBox)
        {
            let parent_role = |id: &NodeId| {
                let parent = parents.get(id)?;
                Some(semantics.get(*parent)?.role)
            };
            for (id, semantic) in &ordered {
                if semantic.role == Role::Menu && parent_role(id) == Some(Role::ComboBox) {
                    select_lists.insert(*id, select_list_role(Role::Menu).expect("checked"));
                }
            }
            if !select_lists.is_empty() {
                for (id, semantic) in &ordered {
                    if let Some(role) = select_list_role(semantic.role)
                        && semantic.role == Role::MenuItem
                        && parents
                            .get(id)
                            .is_some_and(|p| select_lists.contains_key(p))
                    {
                        select_lists.insert(*id, role);
                    }
                }
            }
        }
        self.text_runs.retain(|owner, _| visible.contains(owner));
        self.run_boxes.retain(|owner, _| visible.contains(owner));
        self.run_units.retain(|owner, _| visible.contains(owner));
        self.rich_looks.retain(|owner, _| visible.contains(owner));
        self.blocks.retain(|owner| visible.contains(owner));
        self.long_runs.retain(|owner, _| visible.contains(owner));
        let (holders, contents, frames, moving, riding) =
            scroll_holders(scene, &ordered, &visible, &parents);
        let nodes = ordered
            .iter()
            .enumerate()
            .map(|(at, (id, semantic))| (*id, (at as u32, Shape::of(semantic))))
            .collect();
        (
            ordered,
            Walk {
                nodes,
                visible,
                children,
                inline,
                list_items,
                select_lists,
                faded_out,
                scale,
                holders,
                contents,
                frames,
                moving,
                riding,
            },
        )
    }
}
/// What `Walk` keeps of scroll content placed by a transform: holders and
/// contents both ways, each node's holders, and per content what a scroll
/// of it changes and what goes with it. Nothing under a scaled, turned or
/// zoomed node: a box's place isn't translations added up there.
#[allow(clippy::type_complexity)]
fn scroll_holders(
    scene: &Scene,
    ordered: &[(NodeId, &SemanticNode)],
    visible: &HashSet<NodeId>,
    parents: &HashMap<NodeId, NodeId>,
) -> (
    HashMap<NodeId, NodeId>,
    HashMap<NodeId, NodeId>,
    HashMap<NodeId, Vec<NodeId>>,
    HashMap<NodeId, Vec<NodeId>>,
    HashMap<NodeId, Vec<NodeId>>,
) {
    if scene.any_transformed() {
        return Default::default();
    }
    // The scroll content around accessible nodes.
    let mut found: HashSet<NodeId> = HashSet::default();
    for (id, _) in ordered {
        for at in std::iter::once(*id).chain(scene.ancestors(*id)) {
            if scene.is_scroll_content(at) && !found.insert(at) {
                break;
            }
        }
    }
    if found.is_empty() {
        return Default::default();
    }
    // Each one's nearest accessible node, holding it alone (not the window).
    let mut held: HashMap<NodeId, Vec<NodeId>> = HashMap::default();
    for content in &found {
        let holder = std::iter::once(*content)
            .chain(scene.ancestors(*content))
            .find(|at| visible.contains(at));
        if let Some(holder) = holder.filter(|h| *h != scene.root()) {
            held.entry(holder).or_default().push(*content);
        }
    }
    let holders: HashMap<NodeId, NodeId> = held
        .into_iter()
        .filter_map(|(holder, contents)| match contents[..] {
            [content] => Some((holder, content)),
            _ => None,
        })
        .collect();
    let contents: HashMap<NodeId, NodeId> = holders.iter().map(|(h, c)| (*c, *h)).collect();
    // Each node's holders, up the accessible tree, its own included.
    let mut frames: HashMap<NodeId, Vec<NodeId>> = HashMap::default();
    for (id, _) in ordered {
        let mut over = Vec::new();
        let mut at = *id;
        loop {
            if holders.contains_key(&at) {
                over.push(at);
            }
            match parents.get(&at) {
                Some(parent) if *parent != at => at = *parent,
                _ => break,
            }
        }
        if !over.is_empty() {
            frames.insert(*id, over);
        }
    }
    let mut moving: HashMap<NodeId, Vec<NodeId>> = HashMap::default();
    let mut riding: HashMap<NodeId, Vec<NodeId>> = HashMap::default();
    for (holder, content) in &holders {
        let (moves, rides) = (
            moving.entry(*content).or_default(),
            riding.entry(*content).or_default(),
        );
        moves.push(*holder);
        for (id, _) in ordered {
            let under = frames.get(id).is_some_and(|over| over.contains(holder));
            let inside = scene.is_within(*id, *content);
            match (under, inside) {
                (true, true) if id != holder => rides.push(*id),
                (true, false) | (false, true) if id != holder => moves.push(*id),
                _ => {}
            }
        }
    }
    (holders, contents, frames, moving, riding)
}
/// How far `id`'s box as sent is from where it shows, in physical pixels:
/// the offsets of the holders over it (`Walk::frames`), each its content's.
fn frame(walk: &Walk, scene: &Scene, id: NodeId, scale: f64) -> (f64, f64) {
    let Some(over) = walk.frames.get(&id) else {
        return (0., 0.);
    };
    over.iter().fold((0., 0.), |(x, y), holder| {
        let t = scene.transform(walk.holders[holder]);
        (x + t.x as f64 * scale, y + t.y as f64 * scale)
    })
}
// AccessKit character lengths and word indices are u8. Bound each run to
// 255 selectable graphemes, preserving line linkage across split runs. A single
// grapheme exceeding 255 UTF-8 bytes has no faithful representation in this
// AccessKit version; keep the editor value but omit its Text interface.
struct TextRunData {
    value: String,
    lengths: Vec<u8>,
    offsets: Vec<usize>,
    words: Vec<u8>,
    /// Where it shows (`text_run_data_on`): its box, and each character's
    /// place and width across it, in its direction; in physical pixels.
    geometry: Option<RunGeometry>,
    /// It ends where its line wraps: the next run is on the next line.
    wraps: bool,
}
impl TextRunData {
    /// Where character `index` starts in `value`: by the characters'
    /// lengths, not their `offsets` into the text, as a block's break is
    /// in `value` but not in the text.
    fn byte(&self, index: usize) -> usize {
        (self.lengths[..index].iter())
            .map(|length| *length as usize)
            .sum()
    }
}
#[cfg(test)]
thread_local! {
    /// Texts whose runs were placed from their shaping: none for a text
    /// that only moved.
    static SHAPED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
struct RunGeometry {
    bounds: accesskit::Rect,
    positions: Vec<f32>,
    widths: Vec<f32>,
    rtl: bool,
}
/// The native position of UTF-8 offset `byte` into the label whose runs are
/// `ids`: before the character starting there, so a block's end is before
/// its break.
fn run_position(
    ids: &[AccessibleId],
    positions: &HashMap<AccessibleId, (NodeId, Vec<usize>)>,
    byte: usize,
) -> accesskit::TextPosition {
    let index = ids
        .iter()
        .rposition(|run| positions[run].1[0] <= byte)
        .unwrap_or(0);
    let offsets = &positions[&ids[index]].1;
    let after = offsets.partition_point(|offset| *offset < byte);
    accesskit::TextPosition {
        node: ids[index],
        character_index: if offsets.get(after) == Some(&byte) {
            after
        } else {
            after.saturating_sub(1)
        },
    }
}
/// `runs` with each of a field's atoms (`units`) one character: a reader
/// steps over it and reads it whole, by its label where it has one (the
/// run's text says the label there; its places stay the field's bytes). An
/// atom whose text, or label, is longer than a character can be (255 bytes)
/// stays as it is.
fn fold_units(runs: Vec<TextRunData>, units: &[zgx::semantics::TextUnit]) -> Vec<TextRunData> {
    // (One a character can't hold is left as its characters.)
    let unit_of = |start: usize| {
        units.iter().find(|unit| {
            unit.range.start <= start
                && start < unit.range.end
                && unit.range.len() <= 255
                && unit
                    .label
                    .as_ref()
                    .is_none_or(|l| !l.is_empty() && l.len() <= 255)
        })
    };
    runs.into_iter()
        .map(|run| {
            let count = run.lengths.len();
            if !(0..count).any(|i| unit_of(run.offsets[i]).is_some()) {
                return run;
            }
            let mut out = TextRunData {
                value: String::with_capacity(run.value.len()),
                lengths: Vec::with_capacity(count),
                offsets: vec![run.offsets[0]],
                words: Vec::new(),
                geometry: None,
                wraps: run.wraps,
            };
            let mut places: Vec<(f32, f32)> = Vec::with_capacity(count);
            let bytes: Vec<usize> = (0..=count).map(|i| run.byte(i)).collect();
            let mut i = 0;
            while i < count {
                let start = run.offsets[i];
                let text = &run.value[bytes[i]..bytes[i + 1]];
                // The rest of an atom this character begins (or is in),
                // within this run.
                let mut end = i + 1;
                let unit = unit_of(start);
                if let Some(unit) = unit {
                    while end < count && run.offsets[end] < unit.range.end {
                        end += 1;
                    }
                }
                let whole = &run.value[bytes[i]..bytes[end]];
                let first = unit.is_none_or(|unit| unit.range.start == start);
                let said = match (unit, first) {
                    (Some(unit), true) => unit.label.as_deref().unwrap_or(whole),
                    _ => whole,
                };
                if end == i + 1 {
                    // One character: an atom's says its label.
                    let said = if unit.is_some() && first { said } else { text };
                    if run.words.contains(&(i as u8)) {
                        out.words.push(out.lengths.len() as u8);
                    }
                    out.value.push_str(said);
                    out.lengths.push(said.len() as u8);
                    out.offsets.push(run.offsets[i + 1]);
                    if let Some(g) = &run.geometry {
                        places.push((g.positions[i], g.widths[i]));
                    }
                    i += 1;
                    continue;
                }
                if (i..end).any(|at| run.words.contains(&(at as u8))) {
                    out.words.push(out.lengths.len() as u8);
                }
                out.value.push_str(said);
                out.lengths.push(said.len() as u8);
                out.offsets.push(run.offsets[end]);
                if let Some(g) = &run.geometry {
                    let (a, b) = (g.positions[i], g.positions[end - 1] + g.widths[end - 1]);
                    places.push((a.min(b), (b - a).abs()));
                }
                i = end;
            }
            out.geometry = run.geometry.map(|g| RunGeometry {
                bounds: g.bounds,
                positions: places.iter().map(|(p, _)| *p).collect(),
                widths: places.iter().map(|(_, w)| *w).collect(),
                rtl: g.rtl,
            });
            out
        })
        .collect()
}
/// `runs` without the characters of the controls inline in their text
/// (`cuts`): a run is split where one stands, its places kept, so the
/// control's node goes between the halves (`in_reading_order`).
fn cut_runs(
    runs: Vec<TextRunData>,
    cuts: &[(std::ops::Range<usize>, AccessibleId)],
) -> Vec<TextRunData> {
    if cuts.is_empty() {
        return runs;
    }
    let cut = |offset: usize| cuts.iter().any(|(range, _)| range.contains(&offset));
    let mut out = Vec::with_capacity(runs.len() + cuts.len());
    for run in runs {
        let count = run.lengths.len();
        if !(0..count).any(|i| cut(run.offsets[i])) {
            out.push(run);
            continue;
        }
        // Each stretch of characters kept, as a run of its own.
        let mut i = 0;
        while i < count {
            if cut(run.offsets[i]) {
                i += 1;
                continue;
            }
            let start = i;
            while i < count && !cut(run.offsets[i]) {
                i += 1;
            }
            out.push(run_piece(&run, start..i));
        }
    }
    out
}
/// `run`'s characters `chars`, as a run of their own: its places kept, and
/// its wrap if they end it.
fn run_piece(run: &TextRunData, chars: std::ops::Range<usize>) -> TextRunData {
    let (start, i) = (chars.start, chars.end);
    let (from, to) = (run.byte(start), run.byte(i));
    let geometry = run.geometry.as_ref().map(|g| {
        let (first, last) = (g.positions[start], g.positions[i - 1] + g.widths[i - 1]);
        let (x0, x1) = if g.rtl {
            (g.bounds.x1 - last as f64, g.bounds.x1 - first as f64)
        } else {
            (g.bounds.x0 + first as f64, g.bounds.x0 + last as f64)
        };
        RunGeometry {
            bounds: accesskit::Rect::new(x0, g.bounds.y0, x1, g.bounds.y1),
            positions: g.positions[start..i].iter().map(|p| p - first).collect(),
            widths: g.widths[start..i].to_vec(),
            rtl: g.rtl,
        }
    });
    TextRunData {
        value: run.value[from..to].to_owned(),
        lengths: run.lengths[start..i].to_vec(),
        offsets: run.offsets[start..=i].to_vec(),
        words: (run.words.iter())
            .filter(|w| (start..i).contains(&(**w as usize)))
            .map(|w| w - start as u8)
            .collect(),
        geometry,
        wraps: run.wraps && i == run.lengths.len(),
    }
}
/// `runs` split where a rich text's `spans` change look (an offset into
/// its text), so each run has one look, as a browser's inline text boxes
/// do.
fn split_runs(
    runs: Vec<TextRunData>,
    spans: &[(std::ops::Range<usize>, TextLook<'_>)],
) -> Vec<TextRunData> {
    if spans.len() < 2 {
        return runs;
    }
    let starts = |offset: &usize| {
        spans[1..]
            .binary_search_by_key(offset, |(range, _)| range.start)
            .is_ok()
    };
    let mut out = Vec::with_capacity(runs.len() + spans.len());
    for run in runs {
        let count = run.lengths.len();
        let mut start = 0;
        for i in 1..count {
            if starts(&run.offsets[i]) {
                out.push(run_piece(&run, start..i));
                start = i;
            }
        }
        if start == 0 {
            out.push(run);
        } else {
            out.push(run_piece(&run, start..count));
        }
    }
    out
}
/// Whether rich texts `now` and `was` style the same: the one kept, or
/// equal runs.
fn same_spans(
    now: &std::sync::Arc<zgx::rich_text::RichText>,
    was: &std::sync::Arc<zgx::rich_text::RichText>,
) -> bool {
    std::sync::Arc::ptr_eq(now, was) || now.runs() == was.runs()
}
/// A text node's children as a reader goes through them: `kids`, then its
/// `runs` with each control inline in its text (`cuts`) before the first
/// run past where it stands.
fn in_reading_order(
    kids: &[AccessibleId],
    runs: &[AccessibleId],
    cuts: &[(std::ops::Range<usize>, AccessibleId)],
    positions: &HashMap<AccessibleId, (NodeId, Vec<usize>)>,
) -> Vec<AccessibleId> {
    let mut out: Vec<AccessibleId> = (kids.iter().copied())
        .filter(|kid| !cuts.iter().any(|(_, control)| control == kid))
        .collect();
    let mut cuts = cuts.iter().peekable();
    for run in runs {
        let at = positions
            .get(run)
            .and_then(|(_, offsets)| offsets.first().copied());
        while let Some((_, control)) =
            cuts.next_if(|(range, _)| at.is_some_and(|at| range.start <= at))
        {
            out.push(*control);
        }
        out.push(*run);
    }
    out.extend(cuts.map(|(_, control)| *control));
    out
}
/// `value`'s runs; a `block`'s end with a line break (zero-width in
/// `value`, at its end) unless its text already does.
fn text_run_data(value: &str, block: bool) -> Option<Vec<TextRunData>> {
    text_run_data_on(value, block, None, 1.)
}
/// `text_run_data`, cut also where `lines` (how `value` shows,
/// `Scene::text_lines`) wrap, each run given its box and its characters'
/// places at `scale`: what lets a screen reader's cursor and a magnifier
/// follow the caret and the selection.
/// The first node a field's text shows a line at a time in, if it does
/// (`Semantics::text_lines`).
fn first_line(semantics: &Semantics, id: NodeId) -> Option<NodeId> {
    semantics.text_lines(id)?.first().map(|(_, node)| *node)
}
/// The lines of a field's text shown a line at a time, `apart`: each shown
/// line node's, at its place in the text. None, if one no longer shows
/// what the text holds there (it is drawn again before it is read).
fn field_lines(
    scene: &Scene,
    apart: &[(usize, NodeId)],
    value: &str,
) -> Option<Vec<zgx::scene::TextLine>> {
    let mut lines = Vec::new();
    for (start, node) in apart {
        if !scene.contains(*node) {
            return None;
        }
        let zgx::scene::NodeKind::Text { text, .. } = scene.kind(*node) else {
            return None;
        };
        if value.get(*start..start + text.len())? != &**text {
            return None;
        }
        for mut line in scene.text_lines(*node)? {
            line.range = line.range.start + start..line.range.end + start;
            lines.push(line);
        }
    }
    Some(lines)
}
/// The lines `node` shows its text on, over the text a reader is told: a
/// secure field's bullets (`masked_text_lines`).
fn shown_lines(scene: &Scene, node: NodeId) -> Option<Vec<zgx::scene::TextLine>> {
    if scene.font(node).masked {
        scene.masked_text_lines(node)
    } else {
        scene.text_lines(node)
    }
}
fn text_run_data_on(
    value: &str,
    block: bool,
    lines: Option<&[zgx::scene::TextLine]>,
    scale: f64,
) -> Option<Vec<TextRunData>> {
    if let Some(lines) = lines {
        for line in lines {
            value.get(line.range.clone())?;
        }
    }
    // Lines follow the text's order, as its graphemes do: one walk gives
    // each its line and edges.
    let mut walk = lines.map(|lines| LineWalk {
        lines,
        index: 0,
        grapheme: 0,
    });
    let mut words = value
        .unicode_word_indices()
        .map(|(offset, _)| offset)
        .peekable();
    let finish = |mut run: TextRunData, chars: &[Option<Edge>], wraps: bool| {
        run.geometry = lines.and_then(|lines| place(lines, chars, scale));
        run.wraps = wraps;
        run
    };
    let fresh = |offset: usize| TextRunData {
        value: String::new(),
        lengths: Vec::new(),
        offsets: vec![offset],
        words: Vec::new(),
        geometry: None,
        wraps: false,
    };
    let mut runs = Vec::new();
    let mut run = fresh(0);
    let mut chars: Vec<Option<Edge>> = Vec::new();
    for range in zgx::text_layout::grapheme_ranges(value) {
        let (offset, grapheme) = (range.start, &value[range]);
        let length = u8::try_from(grapheme.len()).ok()?;
        let (edge, wrap_start) = match &mut walk {
            Some(walk) => walk.edge(value, offset)?,
            None => (None, false),
        };
        let wrap = !run.lengths.is_empty() && wrap_start;
        if run.lengths.len() == 255 || wrap {
            runs.push(finish(
                std::mem::replace(&mut run, fresh(offset)),
                &chars,
                wrap,
            ));
            chars.clear();
        }
        while words.next_if(|start| *start < offset).is_some() {}
        if words.next_if_eq(&offset).is_some() {
            run.words.push(run.lengths.len() as u8);
        }
        run.value.push_str(grapheme);
        run.lengths.push(length);
        run.offsets.push(offset + grapheme.len());
        chars.push(edge);
        if grapheme.ends_with(['\n', '\r']) {
            let next = fresh(offset + grapheme.len());
            runs.push(finish(std::mem::replace(&mut run, next), &chars, false));
            chars.clear();
        }
    }
    // The block's break, zero-wide at the end of the last line.
    let end = match &mut walk {
        Some(walk) => walk.edge(value, value.len())?.0,
        None => None,
    };
    if block && !value.is_empty() && !value.ends_with(['\n', '\r']) {
        if run.lengths.len() == 255 {
            runs.push(finish(
                std::mem::replace(&mut run, fresh(value.len())),
                &chars,
                false,
            ));
            chars.clear();
        }
        run.value.push('\n');
        run.lengths.push(1);
        run.offsets.push(value.len());
        chars.push(end);
    }
    runs.push(finish(run, &chars, false));
    Some(runs)
}
/// A grapheme's line and its left and right edges.
type Edge = (usize, f32, f32);
/// Which way a box more than a window away from `window` is from it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum FarSide {
    Above,
    Below,
    Left,
    Right,
}
/// The side of `window` `rect` is on, when it is more than a window's height
/// (or width) away; `None` near it.
fn far_side(rect: accesskit::Rect, window: accesskit::Rect) -> Option<FarSide> {
    let (width, height) = (window.width(), window.height());
    if rect.y1 < window.y0 - height {
        Some(FarSide::Above)
    } else if rect.y0 > window.y1 + height {
        Some(FarSide::Below)
    } else if rect.x1 < window.x0 - width {
        Some(FarSide::Left)
    } else if rect.x0 > window.x1 + width {
        Some(FarSide::Right)
    } else {
        None
    }
}
/// `value` as one line across `rect`, its graphemes spread evenly: where
/// text far from the window is, near enough, without shaping it.
fn estimated_line(value: &str, rect: zgx::scene::Rect) -> zgx::scene::TextLine {
    let text = value.trim_end_matches(['\n', '\r']);
    let count = zgx::text_layout::grapheme_ranges(text).count().max(1);
    let step = rect.width / count as f32;
    zgx::scene::TextLine {
        range: 0..text.len(),
        rect,
        carets: (0..=count).map(|i| rect.x + step * i as f32).collect(),
        ends: Vec::new(),
        rtl: false,
    }
}
/// Where `text_run_data_on`'s walk is in a text's lines.
struct LineWalk<'a> {
    lines: &'a [zgx::scene::TextLine],
    /// The first line not ended before the grapheme walked to.
    index: usize,
    /// How many of its graphemes were walked.
    grapheme: usize,
}
impl LineWalk<'_> {
    /// The grapheme at `offset` (each in turn): its edges, if it shows
    /// (a break, in no line, sits zero-wide at the end of the line before
    /// it), and whether it starts a line that wraps. None if its line has
    /// no carets for it.
    fn edge(&mut self, value: &str, offset: usize) -> Option<(Option<Edge>, bool)> {
        while let Some(line) = self.lines.get(self.index)
            && line.range.end <= offset
        {
            self.index += 1;
            self.grapheme = 0;
        }
        match self.lines.get(self.index) {
            Some(line) if line.range.start <= offset => {
                let wraps = self.grapheme == 0
                    && self.index > 0
                    && offset == line.range.start
                    && !value[..offset].ends_with(['\n', '\r']);
                let i = self.grapheme;
                self.grapheme += 1;
                let edge = (self.index, *line.carets.get(i)?, grapheme_end(line, i)?);
                Some((Some(edge), wraps))
            }
            _ => {
                let before = self.index.checked_sub(1).and_then(|index| {
                    let x = *self.lines[index].carets.last()?;
                    Some((index, x, x))
                });
                Some((before, false))
            }
        }
    }
}
/// Grapheme `i`'s trailing edge on `line`: the next caret, but where the
/// direction changes after it (`TextLine::ends`), its own.
fn grapheme_end(line: &zgx::scene::TextLine, i: usize) -> Option<f32> {
    line.ends.get(i).or(line.carets.get(i + 1)).copied()
}
/// A run's box and its characters' places, from their edges (`chars`).
fn place(
    lines: &[zgx::scene::TextLine],
    chars: &[Option<Edge>],
    scale: f64,
) -> Option<RunGeometry> {
    let line = &lines[(*chars.first()?)?.0];
    let rtl = line.rtl;
    let mut left = f32::MAX;
    let mut right = f32::MIN;
    for edge in chars {
        let (_, a, b) = (*edge)?;
        left = left.min(a.min(b));
        right = right.max(a.max(b));
    }
    let scale_f = scale as f32;
    let mut positions = Vec::with_capacity(chars.len());
    let mut widths = Vec::with_capacity(chars.len());
    for (_, a, b) in chars.iter().flatten() {
        let start = if rtl {
            right - a.max(*b)
        } else {
            a.min(*b) - left
        };
        positions.push(start * scale_f);
        widths.push((b - a).abs() * scale_f);
    }
    Some(RunGeometry {
        bounds: accesskit::Rect::new(
            left as f64 * scale,
            line.rect.y as f64 * scale,
            right as f64 * scale,
            (line.rect.y + line.rect.height) as f64 * scale,
        ),
        positions,
        widths,
        rtl,
    })
}

/// Whether `id` is inside a control whose children are presentational.
fn within_control(scene: &Scene, semantics: &Semantics, id: NodeId) -> bool {
    let mut parent = scene.parent(id);
    while let Some(p) = parent {
        if semantics.get(p).is_some_and(|s| {
            matches!(
                s.role,
                Role::Button
                    | Role::CheckBox
                    | Role::Switch
                    | Role::RadioButton
                    | Role::Tab
                    | Role::MenuItem
                    | Role::ListBoxOption
                    | Role::Slider
                    | Role::Progress
            )
        }) {
            return true;
        }
        parent = scene.parent(p);
    }
    false
}
/// What a select's open menu (`Role::Menu` under a `ComboBox`) and its
/// items are: off macOS a list of options, as a Win32 and a WPF combo box's
/// drop-down list of ListItems is; on macOS a menu, as an NSPopUpButton's.
fn select_list_role(role: Role) -> Option<accesskit::Role> {
    match role {
        _ if cfg!(target_os = "macos") => None,
        Role::Menu => Some(accesskit::Role::ListBox),
        Role::MenuItem => Some(accesskit::Role::ListBoxOption),
        _ => None,
    }
}
fn semantic_role(semantic: &zgx::semantics::SemanticNode) -> accesskit::Role {
    if semantic.role == Role::MenuItem && semantic.checked.is_some() && semantic.radio {
        accesskit::Role::MenuItemRadio
    } else if semantic.role == Role::MenuItem && semantic.checked.is_some() {
        accesskit::Role::MenuItemCheckBox
    } else if semantic.pressed.is_some() && semantic.checked.is_none() {
        // A toggle button: a button with its state (`toggled`).
        accesskit::Role::Button
    } else if semantic.secure && semantic.role == Role::TextInput {
        // A password field: a secure text field on macOS, UIA's IsPassword
        // on Windows, AT-SPI's password text on Linux. Screen readers echo
        // a bullet, not the key typed.
        accesskit::Role::PasswordInput
    } else if semantic.role == Role::ComboBox && semantic.text_selection.is_some() {
        // A combo box typed into (an editor, which tells its selection: a
        // combobox's field, the command palette's): its text a reader
        // reads and edits, as GTK's combo box entry's and macOS's
        // NSComboBox's are.
        accesskit::Role::EditableComboBox
    } else {
        role(semantic.role)
    }
}
fn role(r: Role) -> accesskit::Role {
    match r {
        Role::Window => accesskit::Role::Window,
        Role::Group => accesskit::Role::GenericContainer,
        Role::Label => accesskit::Role::Label,
        Role::Button => accesskit::Role::Button,
        Role::Link => accesskit::Role::Link,
        Role::CheckBox => accesskit::Role::CheckBox,
        Role::Slider => accesskit::Role::Slider,
        Role::TextInput => accesskit::Role::TextInput,
        Role::MultilineTextInput => accesskit::Role::MultilineTextInput,
        Role::Progress => accesskit::Role::ProgressIndicator,
        Role::ScrollView => accesskit::Role::ScrollView,
        Role::ScrollBar => accesskit::Role::ScrollBar,
        Role::Splitter => accesskit::Role::Splitter,
        Role::ListItem => accesskit::Role::ListItem,
        Role::Dialog => accesskit::Role::Dialog,
        Role::Menu => accesskit::Role::Menu,
        Role::MenuItem => accesskit::Role::MenuItem,
        Role::Image => accesskit::Role::Image,
        Role::Document => accesskit::Role::Document,
        Role::Article => accesskit::Role::Article,
        Role::Heading => accesskit::Role::Heading,
        Role::List => accesskit::Role::List,
        Role::ListBox => accesskit::Role::ListBox,
        Role::ListBoxOption => accesskit::Role::ListBoxOption,
        Role::Toolbar => accesskit::Role::Toolbar,
        Role::MenuBar => accesskit::Role::MenuBar,
        Role::Status => accesskit::Role::Status,
        Role::TabList => accesskit::Role::TabList,
        Role::Tab => accesskit::Role::Tab,
        Role::TabPanel => accesskit::Role::TabPanel,
        Role::RadioGroup => accesskit::Role::RadioGroup,
        Role::RadioButton => accesskit::Role::RadioButton,
        Role::Switch => accesskit::Role::Switch,
        Role::SpinButton => accesskit::Role::SpinButton,
        Role::ComboBox => accesskit::Role::ComboBox,
        Role::Tree => accesskit::Role::Tree,
        Role::TreeItem => accesskit::Role::TreeItem,
        Role::Grid => accesskit::Role::Grid,
        Role::Row => accesskit::Role::Row,
        Role::Cell => accesskit::Role::Cell,
        Role::ColumnHeader => accesskit::Role::ColumnHeader,
        Role::Alert => accesskit::Role::Alert,
    }
}

/// The family the platform's own text names for `family`'s: a named one
/// itself; a generic one the family zgx draws it in (`drawn`: sans-serif,
/// serif, monospace), or where the system has none and fallback finds the
/// faces, the platform's interface family, as AppKit's, Windows' and GTK's
/// text tell theirs (macOS's system font; Segoe UI; fontconfig's aliases).
fn family_name<'a>(
    family: &'a zgx::text_layout::FontFamily,
    drawn: &'a [Option<String>; 3],
) -> &'a str {
    use zgx::text_layout::FontFamily;
    let (index, fallback) = match family {
        FontFamily::Named(name) => return name,
        FontFamily::SansSerif => (0, "Sans"),
        FontFamily::Serif => (1, "Serif"),
        FontFamily::Monospace => (2, "Monospace"),
    };
    let fallback = if cfg!(target_os = "macos") {
        // Core Text's fallback, which draws it, takes the system font.
        ".AppleSystemUIFont"
    } else if cfg!(windows) {
        "Segoe UI"
    } else {
        fallback
    };
    drawn[index].as_deref().unwrap_or(fallback)
}

/// The faces sans-serif, serif and monospace text is drawn in
/// (`zgx_gpu::generic_families`), none known before the process's first
/// fonts load. A test reads its thread's, unknown unless it sets them: the
/// process's are set by whichever test loads fonts first, at any moment of
/// another's.
fn drawn_families() -> &'static [Option<String>; 3] {
    #[cfg(test)]
    {
        DRAWN_FAMILIES.with(std::cell::Cell::get)
    }
    #[cfg(not(test))]
    zgx_gpu::generic_families()
}
#[cfg(test)]
static UNKNOWN_FAMILIES: [Option<String>; 3] = [None, None, None];
#[cfg(test)]
thread_local! {
    /// The families this thread's test draws generic text in.
    static DRAWN_FAMILIES: std::cell::Cell<&'static [Option<String>; 3]> =
        const { std::cell::Cell::new(&UNKNOWN_FAMILIES) };
}

/// Translate native page-scroll actions through the same routing as wheel input.
/// How a text looks, as AccessKit tells it (AT-SPI's text attributes,
/// macOS's and UIA's): set on the field or label that holds it, which its
/// runs inherit. GTK tells the same of its entries and labels. A rich
/// text's runs each tell their span's (`spans`).
#[derive(Debug, PartialEq)]
struct TextLook<'a> {
    family: &'a str,
    size: f32,
    weight: f32,
    italic: bool,
    color: accesskit::Color,
    underline: bool,
    strikethrough: bool,
    background: Option<accesskit::Color>,
    align: accesskit::TextAlign,
}

impl<'a> TextLook<'a> {
    /// Of `node`, the scene's text a field or label shows. For rich text,
    /// the look most of it has, less what a run cannot take back (italics,
    /// lines, a background: AccessKit's runs inherit those but cannot
    /// clear them), which its runs tell (`spans`).
    fn of(scene: &'a zgx::scene::Scene, node: NodeId) -> Option<Self> {
        if !scene.contains(node) {
            return None;
        }
        let font = scene.font(node);
        match scene.kind(node) {
            zgx::scene::NodeKind::Text {
                color, font_size, ..
            } => Some(Self::new(font, *font_size, *color, font.align)),
            zgx::scene::NodeKind::RichText { text } => {
                // The first of the longest.
                let run = (text.runs().iter().rev()).max_by_key(|run| run.range.len())?;
                Some(Self {
                    italic: false,
                    underline: false,
                    ..Self::new(&run.font, run.font_size, run.color, font.align)
                })
            }
            _ => None,
        }
    }

    /// Each span's look of the rich text `node` shows, where it shows
    /// `value` (a label's text), spans that look alike as one; none for
    /// other text.
    fn spans(
        scene: &'a zgx::scene::Scene,
        node: Option<NodeId>,
        value: Option<&str>,
    ) -> Vec<(std::ops::Range<usize>, Self)> {
        let Some(node) = node else {
            return Vec::new();
        };
        let zgx::scene::NodeKind::RichText { text } = scene.kind(node) else {
            return Vec::new();
        };
        if value != Some(text.text()) {
            return Vec::new();
        }
        let align = scene.font(node).align;
        let mut spans: Vec<(std::ops::Range<usize>, Self)> = Vec::new();
        for run in text.runs() {
            let look = Self {
                strikethrough: run.strikethrough.is_some(),
                background: run.background.map(color),
                underline: run.underline.is_some() || run.font.underline.is_some(),
                ..Self::new(&run.font, run.font_size, run.color, align)
            };
            match spans.last_mut() {
                Some((range, last)) if *last == look => range.end = run.range.end,
                _ => spans.push((run.range.clone(), look)),
            }
        }
        spans
    }

    fn new(
        font: &'a zgx::text_layout::FontStyle,
        size: f32,
        text_color: zgx::scene::Color,
        align: zgx::text_layout::TextAlign,
    ) -> Self {
        use zgx::text_layout::TextAlign;
        Self {
            family: family_name(&font.family, drawn_families()),
            size,
            weight: f32::from(font.weight),
            italic: font.italic,
            color: color(text_color),
            underline: font.underline.is_some(),
            strikethrough: false,
            background: None,
            align: match align {
                TextAlign::Start | TextAlign::Left => accesskit::TextAlign::Left,
                TextAlign::Center => accesskit::TextAlign::Center,
                TextAlign::Right | TextAlign::End => accesskit::TextAlign::Right,
                TextAlign::Justify => accesskit::TextAlign::Justify,
            },
        }
    }

    fn set_on(&self, n: &mut Node) {
        n.set_font_family(self.family);
        n.set_font_size(self.size);
        n.set_font_weight(self.weight);
        if self.italic {
            n.set_italic();
        }
        n.set_foreground_color(self.color);
        let line = accesskit::TextDecoration {
            style: accesskit::TextDecorationStyle::Solid,
            color: self.color,
        };
        if self.underline {
            n.set_underline(line);
        }
        if self.strikethrough {
            n.set_strikethrough(line);
        }
        if let Some(background) = self.background {
            n.set_background_color(background);
        }
        n.set_text_align(self.align);
    }

    /// Whether `n` was told it.
    fn is_on(&self, n: &Node) -> bool {
        n.font_family() == Some(self.family)
            && n.font_size() == Some(self.size)
            && n.font_weight() == Some(self.weight)
            && n.is_italic() == self.italic
            && n.foreground_color() == Some(self.color)
            && n.underline().is_some() == self.underline
            && n.strikethrough().is_some() == self.strikethrough
            && n.background_color() == self.background
            && n.text_align() == Some(self.align)
    }
}

fn color(color: zgx::scene::Color) -> accesskit::Color {
    accesskit::Color {
        red: color.0,
        green: color.1,
        blue: color.2,
        alpha: color.3,
    }
}

/// The custom actions the vendored AT-SPI adapter asks of an editor for
/// `EditableText`'s copy, cut and paste (`accesskit_atspi_common`'s
/// `COPY_TEXT`, `CUT_TEXT`, `PASTE_TEXT`), on the range it selected first:
/// the clipboard command for each, as its key (`c`, `x`, `v`).
/// Whether `semantic` is a one-line field typed into, whose click (macOS's
/// AXConfirm) is Return in it: a text input or a combobox's field. A spin
/// button steps (an NSStepper has no AXConfirm, nor AXPress).
pub(crate) fn one_line_field(semantic: &SemanticNode) -> bool {
    semantic.role == Role::TextInput
        || (semantic.role == Role::ComboBox && semantic.text_selection.is_some())
}

/// What assistive technology clicking `node` is: Return in a one-line
/// field (`one_line_field`), else its activation.
pub(crate) fn click_event(ui: &zgx::widgets::Ui, node: NodeId) -> zgx::input::InputEvent {
    let field = ui.semantics.borrow().get(node).is_some_and(one_line_field);
    if field {
        zgx::input::InputEvent::KeyDown {
            key: zgx::input::Key::Enter,
            modifiers: Default::default(),
            repeat: false,
        }
    } else {
        zgx::input::InputEvent::Activate
    }
}

/// Assistive technology showing `node`'s context menu: the Menu key on it,
/// focused, as a reader's own key would.
pub(crate) fn show_context_menu(ui: &zgx::widgets::Ui, node: NodeId) {
    if ui.input.focused() != Some(node) {
        ui.input.focus(&ui.scene, Some(node));
    }
    let key = zgx::input::InputEvent::KeyDown {
        key: zgx::input::Key::ContextMenu,
        modifiers: Default::default(),
        repeat: false,
    };
    ui.input.dispatch_to(&ui.scene, node, key);
}

pub(crate) fn clipboard_action(action: i32) -> Option<&'static str> {
    match action {
        -0x7a67_0001 => Some("c"),
        -0x7a67_0002 => Some("x"),
        -0x7a67_0003 => Some("v"),
        _ => None,
    }
}

/// Assistive technology expanding (`expand`) or collapsing `node`: asked of
/// it first (`SetExpanded`, which an open menu and a combobox's field
/// take); a trigger collapsed while what it opened has the focus (a
/// select's menu, past which the window is inert) asks that, as Escape
/// there would close it; else the trigger's activation, where that
/// changes it (a select's or a disclosure's opens as it is clicked).
pub(crate) fn expand_action(ui: &zgx::widgets::Ui, node: NodeId, expand: bool) {
    let ask = |target| {
        let asked = zgx::input::InputEvent::Action(zgx::actions::Action::new(
            zgx::actions::SetExpanded(expand),
        ));
        ui.input
            .dispatch_to(&ui.scene, target, asked)
            .default_prevented
    };
    if ask(node) {
        return;
    }
    let expanded = ui.semantics.borrow().get(node).and_then(|n| n.expanded);
    if expanded != Some(!expand) {
        return;
    }
    if !expand
        && let Some(focused) = ui.input.focused().filter(|focused| *focused != node)
        && ask(focused)
    {
        return;
    }
    ui.input
        .dispatch_to(&ui.scene, node, zgx::input::InputEvent::Activate);
}

/// An item's place in its set as AccessKit counts it, from zero (its
/// adapters add one for UI Automation and AT-SPI), from zgx's, ARIA's
/// `aria-posinset`, which counts from one: the first row read "1 of 30".
fn set_position(position: Option<usize>) -> Option<usize> {
    position.map(|p| p.saturating_sub(1))
}

/// Whether `node` scrolls what it holds: a scroll view, or a virtual list
/// navigated by its rows, which is their list (counted: `size_of_set`).
fn scrolls(node: &zgx::semantics::SemanticNode) -> bool {
    node.role == Role::ScrollView || (node.role == Role::List && node.size_of_set.is_some())
}

pub(crate) fn scroll_action(ui: &zgx::widgets::Ui, node: NodeId, action: Action) -> bool {
    let (axis, direction) = match action {
        Action::ScrollUp => (ScrollAxis::Vertical, -1.),
        Action::ScrollDown => (ScrollAxis::Vertical, 1.),
        Action::ScrollLeft => (ScrollAxis::Horizontal, -1.),
        Action::ScrollRight => (ScrollAxis::Horizontal, 1.),
        _ => return false,
    };
    if !ui.scene.borrow().contains(node)
        || !ui
            .semantics
            .borrow()
            .get(node)
            .is_some_and(|n| scrolls(n) && n.scroll_axis.unwrap_or(ScrollAxis::Vertical) == axis)
    {
        return false;
    }
    // A page is the content box: inside the padding and border.
    let (bounds, padding) = {
        let scene = ui.scene.borrow();
        (scene.bounds(node), scene.content_insets(node))
    };
    let (delta_x, delta_y) = match axis {
        ScrollAxis::Horizontal => (
            direction * (bounds.width - padding.left - padding.right).max(0.),
            0.,
        ),
        ScrollAxis::Vertical => (
            0.,
            direction * (bounds.height - padding.top - padding.bottom).max(0.),
        ),
    };
    ui.input.dispatch_to(
        &ui.scene,
        node,
        zgx::input::InputEvent::Scroll {
            x: bounds.x + bounds.width / 2.,
            y: bounds.y + bounds.height / 2.,
            delta_x,
            delta_y,
        },
    );
    true
}

/// Each invalid field's error text as shown: the first label after it, in
/// the nearest of its three closest ancestors holding one, that says what
/// its error says.
fn error_texts(
    scene: &Scene,
    semantics: &Semantics,
    ordered: &[(NodeId, &SemanticNode)],
) -> HashMap<NodeId, NodeId> {
    let mut out = HashMap::default();
    for (i, (field, _)) in ordered.iter().enumerate() {
        let Some(error) = semantics.error(*field) else {
            continue;
        };
        let after = &ordered[i + 1..];
        let found = scene.ancestors(*field).take(3).find_map(|holder| {
            after.iter().find_map(|(id, s)| {
                (s.role == Role::Label
                    && s.value.as_deref().unwrap_or(&s.label) == error
                    && scene.is_within(*id, holder))
                .then_some(*id)
            })
        });
        if let Some(text) = found {
            out.insert(*field, text);
        }
    }
    out
}

#[cfg(test)]
mod scroll_tests {
    use super::*;
    use zgx::{compose::prelude::*, widgets::Ui};
    #[test]
    fn horizontal_native_actions_use_width_and_reject_vertical_requests() {
        let mut ui = Ui::new(200., 200.);
        let offset = ui.signal(0.);
        let view = ui.mount(
            scroll_x(offset.clone())
                .size(100., 80.)
                .p(8.)
                .child(div().w(300.)),
        );
        ui.prepare_frame();
        let node = view.node();
        assert!(!scroll_action(&ui, node, Action::ScrollDown));
        assert_eq!(offset.get(), 0.);
        // A page is the view's width: its padding scrolls with what it
        // holds (CSS's scrollport is its padding box), to 300 + 16 - 100.
        assert!(scroll_action(&ui, node, Action::ScrollRight));
        assert_eq!(offset.get(), 100.);
        scroll_action(&ui, node, Action::ScrollRight);
        assert_eq!(offset.get(), 200.);
        scroll_action(&ui, node, Action::ScrollRight);
        assert_eq!(offset.get(), 216.);
        scroll_action(&ui, node, Action::ScrollLeft);
        assert_eq!(offset.get(), 116.);
        ui.set_disabled(node, true);
        scroll_action(&ui, node, Action::ScrollLeft);
        assert_eq!(offset.get(), 116.);
    }
    #[test]
    fn native_scroll_actions_page_clamp_and_respect_disabled() {
        let mut ui = Ui::new(200., 200.);
        let offset = ui.signal(0.);
        let view = ui.mount(
            scroll(offset.clone())
                .size(100., 80.)
                .p(8.)
                .child(div().h(200.)),
        );
        ui.prepare_frame();
        let node = view.node();
        // A page is the view's height (its padding scrolls with what it
        // holds), to 200 + 16 - 80.
        assert!(scroll_action(&ui, node, Action::ScrollDown));
        assert_eq!(offset.get(), 80.);
        scroll_action(&ui, node, Action::ScrollDown);
        assert_eq!(offset.get(), 136.);
        scroll_action(&ui, node, Action::ScrollUp);
        assert_eq!(offset.get(), 56.);
        ui.set_disabled(node, true);
        scroll_action(&ui, node, Action::ScrollUp);
        assert_eq!(offset.get(), 56.);
        view.unmount();
        assert!(!scroll_action(&ui, node, Action::ScrollDown));
    }
}

#[cfg(test)]
mod controls_tests {
    use super::*;
    use zgx::{compose::prelude::*, widgets::Ui};

    /// A tab controls its panel (`View::controls`, `aria-controls`): its
    /// node says so (AT-SPI's CONTROLLER_FOR, macOS's AXLinkedUIElements,
    /// UIA's ControllerFor), for the panel that shows. A panel mounted after
    /// its tab is found, and one gone is left out.
    #[test]
    fn a_tab_controls_the_panel_that_shows() {
        let mut ui = Ui::new(400., 200.);
        let chosen = ui.signal(0_u8);
        let tabs =
            [(0_u8, "One", "panel-one"), (1, "Two", "panel-two")].map(|(index, name, panel)| {
                let chosen = chosen.clone();
                button()
                    .h(28.)
                    .role(Role::Tab)
                    .selected_when(move || chosen.get() == index)
                    .controls([panel])
                    .child(name)
            });
        let shown = chosen.clone();
        let view = ui.mount(
            column()
                .size(300., 160.)
                .child(row().role(Role::TabList).children(tabs))
                .child_when(
                    move || Some(shown.get()),
                    |index, _| {
                        let (id, text) = match index {
                            0 => ("panel-one", "First page"),
                            _ => ("panel-two", "Second page"),
                        };
                        column().id(id).role(Role::TabPanel).h(40.).child(text)
                    },
                ),
        );
        let mut adapter = AccessibilityTree::new();
        let mut controlled = || {
            ui.prepare_frame();
            let (scene, semantics) = (ui.scene.borrow(), ui.semantics.borrow());
            adapter.update(&scene, &semantics, None, "Test", 1.);
            let id = |name: &str| view.find(name).map(|node| adapter.ids[&node]);
            let tab = |n: usize| {
                let node = scene.children(scene.children(view.node())[0])[n];
                adapter.cache[&adapter.ids[&node]].controls().to_vec()
            };
            (tab(0), tab(1), id("panel-one"), id("panel-two"))
        };
        let (one, two, panel_one, panel_two) = controlled();
        assert_eq!(one, vec![panel_one.unwrap()]);
        assert!(two.is_empty(), "panel two isn't mounted: {two:?}");
        assert_eq!(panel_two, None);
        chosen.set(1);
        let (one, two, panel_one, panel_two) = controlled();
        assert_eq!(panel_one, None);
        assert!(one.is_empty(), "panel one has gone: {one:?}");
        assert_eq!(two, vec![panel_two.unwrap()]);
    }

    /// A scroll view's children go in its content, under its viewport;
    /// what it controls is still the view's own.
    #[test]
    fn a_scroll_view_controls_as_itself() {
        let mut ui = Ui::new(400., 200.);
        let offset = ui.signal(0.);
        let view = ui.mount(
            column()
                .size(300., 160.)
                .child(
                    scroll(offset)
                        .id("list")
                        .role(Role::List)
                        .h(60.)
                        .controls(["detail"])
                        .child(text("Row")),
                )
                .child(
                    column()
                        .id("detail")
                        .role(Role::Group)
                        .h(40.)
                        .child("Detail"),
                ),
        );
        ui.prepare_frame();
        let (list, detail) = (view.find("list").unwrap(), view.find("detail").unwrap());
        assert_eq!(ui.semantics.borrow().controls(list), vec![detail]);
        let content = ui
            .scene
            .borrow()
            .children(ui.scene.borrow().children(list)[0])[0];
        assert!(ui.scene.borrow().is_scroll_content(content));
        assert!(ui.semantics.borrow().controls(content).is_empty());
    }
}

#[cfg(test)]
mod editor_text_tests {
    use super::*;
    use zgx::{compose::prelude::*, widgets::Ui};

    #[test]
    fn read_only_projection_preserves_text_selection_and_focus_actions() {
        let mut ui = Ui::new(400., 200.);
        let value = ui.signal(String::from("Read me"));
        let view = ui.mount(text_input("Document", value).size(300., 40.));
        ui.input.focus(&ui.scene, Some(view.node()));
        let editor = ui.focused_editor().unwrap();
        let mut adapter = AccessibilityTree::new();
        for read_only in [false, true, false] {
            editor.set_read_only(read_only);
            ui.prepare_frame();
            let update = adapter.update(
                &ui.scene.borrow(),
                &ui.semantics.borrow(),
                Some(view.node()),
                "Test",
                1.,
            );
            let node = &update
                .nodes
                .iter()
                .find(|(id, _)| *id == update.focus)
                .unwrap()
                .1;
            assert_eq!(node.is_read_only(), read_only);
            assert_eq!(node.supports_action(Action::SetValue), !read_only);
            assert!(node.supports_action(Action::SetTextSelection));
            assert!(node.supports_action(Action::Focus));
            assert!(!node.is_disabled());
        }
    }

    /// A password field is AccessKit's `PasswordInput`, which each adapter
    /// makes its platform's secure field: AT-SPI's password text (Orca
    /// echoes a bullet, not the key), macOS's secure text field subrole and
    /// UIA's IsPassword. Its text is bullets, and it is a text field again
    /// once it isn't secure.
    /// A field's and a label's text tell how they look (AT-SPI's text
    /// attributes, macOS's and UIA's), which their runs inherit, as GTK's
    /// do; a font changed alone goes out again.
    #[test]
    fn text_tells_its_font_size_weight_style_and_colour() {
        let mut ui = Ui::new(400., 200.);
        let value = ui.signal(String::from("Hello"));
        let view = ui.mount(text_input("Notes", value).size(300., 40.));
        ui.input.focus(&ui.scene, Some(view.node()));
        ui.prepare_frame();
        let mut adapter = AccessibilityTree::new();
        let update = adapter.update(
            &ui.scene.borrow(),
            &ui.semantics.borrow(),
            Some(view.node()),
            "Test",
            1.,
        );
        let field = &update
            .nodes
            .iter()
            .find(|(id, _)| *id == update.focus)
            .unwrap()
            .1;
        let sans = family_name(&zgx::text_layout::FontFamily::SansSerif, drawn_families());
        assert_eq!(field.font_family(), Some(sans));
        assert!(field.font_size().is_some_and(|size| size > 8.));
        assert_eq!(field.font_weight(), Some(400.));
        assert!(!field.is_italic());
        assert!(field.foreground_color().is_some());
        assert_eq!(field.text_align(), Some(accesskit::TextAlign::Left));

        let mut ui = Ui::new(400., 200.);
        let label = ui.mount(text("Note").text_color(zgx::scene::Color(10, 20, 30, 255)));
        ui.prepare_frame();
        let mut adapter = AccessibilityTree::new();
        let label_of = |update: &TreeUpdate| {
            update
                .nodes
                .iter()
                .find(|(_, n)| n.role() == accesskit::Role::Label)
                .map(|(_, n)| n.clone())
        };
        let update = adapter.update(&ui.scene.borrow(), &ui.semantics.borrow(), None, "Test", 1.);
        let first = label_of(&update).unwrap();
        assert_eq!(
            first.foreground_color(),
            Some(accesskit::Color {
                red: 10,
                green: 20,
                blue: 30,
                alpha: 255
            })
        );
        assert_eq!(first.font_weight(), Some(400.));
        let mut bold = ui.scene.borrow().font(label.node()).clone();
        bold.weight = 700;
        bold.italic = true;
        ui.scene.borrow_mut().set_font(label.node(), bold);
        ui.prepare_frame();
        let update = adapter.update(&ui.scene.borrow(), &ui.semantics.borrow(), None, "Test", 1.);
        let again = label_of(&update).expect("the label sent again, its font changed");
        assert_eq!(again.font_weight(), Some(700.));
        assert!(again.is_italic());
    }

    /// A text's family is the one the platform's own text names: a named
    /// family itself; a generic one the family it is drawn in, or the
    /// platform's interface family where fallback finds its faces (macOS's
    /// system font, as an NSTextField tells; Segoe UI; fontconfig's alias),
    /// not fontconfig's alias on every platform.
    #[test]
    fn a_text_names_the_family_it_is_drawn_in() {
        use zgx::text_layout::FontFamily;
        let none = [None, None, None];
        let drawn = [
            Some("Segoe UI Variable".to_owned()),
            None,
            Some("Menlo".to_owned()),
        ];
        let named = FontFamily::Named("Inter".into());
        assert_eq!(family_name(&named, &drawn), "Inter");
        assert_eq!(
            family_name(&FontFamily::SansSerif, &drawn),
            "Segoe UI Variable"
        );
        assert_eq!(family_name(&FontFamily::Monospace, &drawn), "Menlo");
        let interface = if cfg!(target_os = "macos") {
            ".AppleSystemUIFont"
        } else if cfg!(windows) {
            "Segoe UI"
        } else {
            "Sans"
        };
        assert_eq!(family_name(&FontFamily::SansSerif, &none), interface);
        if cfg!(target_os = "macos") {
            assert_eq!(
                family_name(&FontFamily::Serif, &drawn),
                ".AppleSystemUIFont"
            );
        }
    }

    /// Rich text's runs each tell their span's look, split where it
    /// changes, as a browser's inline text boxes do; its label the look
    /// most of it has, less what a run cannot take back (italics, lines).
    #[test]
    fn rich_text_tells_each_spans_look() {
        let mut ui = Ui::new(400., 200.);
        let red = zgx::scene::Color(200, 0, 0, 255);
        let struck = ui.signal(red);
        let spans = struck.clone();
        ui.mount(rich_text_signal(move || {
            vec![
                text_span("Plain "),
                text_span("bold").font_bold(),
                text_span(" and "),
                text_span("struck")
                    .strikethrough(Decoration::new(1.))
                    .text_color(spans.get()),
                text_span(" end").italic(true),
            ]
        }));
        ui.prepare_frame();
        let mut adapter = AccessibilityTree::new();
        let update = adapter.update(&ui.scene.borrow(), &ui.semantics.borrow(), None, "Test", 1.);
        let runs = |update: &TreeUpdate| {
            update
                .nodes
                .iter()
                .filter(|(_, n)| n.role() == accesskit::Role::TextRun)
                .map(|(_, n)| (n.value().unwrap().to_owned(), n.clone()))
                .collect::<Vec<_>>()
        };
        let label = &update
            .nodes
            .iter()
            .find(|(_, n)| n.role() == accesskit::Role::Label)
            .unwrap()
            .1;
        assert_eq!(label.font_weight(), Some(400.));
        assert!(!label.is_italic() && label.strikethrough().is_none());
        let sent = runs(&update);
        let values: Vec<&str> = sent.iter().map(|(v, _)| v.as_str()).collect();
        assert_eq!(values, ["Plain ", "bold", " and ", "struck", " end"]);
        let run = |value: &str| &sent.iter().find(|(v, _)| v == value).unwrap().1;
        assert_eq!(run("bold").font_weight(), Some(700.));
        assert_eq!(run("Plain ").font_weight(), Some(400.));
        assert!(run("struck").strikethrough().is_some());
        assert_eq!(run("struck").foreground_color().map(|c| c.red), Some(200));
        assert!(run(" end").is_italic() && !run("bold").is_italic());
        // A span recoloured alone, its text the same: its runs go out again.
        struck.set(zgx::scene::Color(0, 0, 200, 255));
        ui.prepare_frame();
        let update = adapter.update(&ui.scene.borrow(), &ui.semantics.borrow(), None, "Test", 1.);
        let again = runs(&update);
        let recoloured = &again
            .iter()
            .find(|(v, _)| v == "struck")
            .expect("sent again")
            .1;
        assert_eq!(recoloured.foreground_color().map(|c| c.blue), Some(200));
    }

    /// Selectable rich text is a block, its runs ending in its break; split
    /// where its looks change, each run's characters are still its text, so
    /// a reader counting them (macOS's `AXNumberOfCharacters`) reads to its
    /// end rather than past it.
    #[test]
    fn selectable_rich_text_split_by_its_looks_keeps_each_runs_text() {
        let mut ui = Ui::new(400., 200.);
        ui.mount(column().selectable(true).child(rich_text_signal(|| {
            vec![
                text_span("Plain "),
                text_span("bold").font_bold(),
                text_span(" end"),
            ]
        })));
        ui.prepare_frame();
        let mut adapter = AccessibilityTree::new();
        let update = adapter.update(&ui.scene.borrow(), &ui.semantics.borrow(), None, "Test", 1.);
        let runs: Vec<_> = (update.nodes.iter())
            .filter(|(_, n)| n.role() == accesskit::Role::TextRun)
            .map(|(_, n)| n.clone())
            .collect();
        let values: Vec<&str> = runs.iter().map(|n| n.value().unwrap()).collect();
        assert_eq!(values, ["Plain ", "bold", " end\n"]);
        for run in &runs {
            let lengths: usize = run.character_lengths().iter().map(|l| *l as usize).sum();
            assert_eq!(lengths, run.value().unwrap().len(), "{run:?}");
        }
        let tree = accesskit_consumer::Tree::new(update, true);
        fn label(node: accesskit_consumer::Node<'_>) -> Option<accesskit_consumer::Node<'_>> {
            if node.supports_text_ranges() {
                return Some(node);
            }
            node.children().find_map(label)
        }
        let label = label(tree.state().root()).expect("a text");
        let range = label.document_range();
        assert_eq!(range.text(), "Plain bold end\n");
        assert_eq!(
            range.end().to_global_utf16_index(),
            "Plain bold end\n".len()
        );
    }

    /// A field shows its context menu by assistive technology, as the Menu
    /// key does (macOS's AXShowMenu); a one-line one confirms as Return in
    /// it does (AXConfirm, AT-SPI's activate), a text area not.
    #[test]
    fn a_field_shows_its_menu_and_confirms_by_assistive_technology() {
        let mut ui = Ui::new(400., 300.);
        ui.set_assistive_technology(true);
        let (name, notes) = (ui.signal("Ada".to_owned()), ui.signal("Hi".to_owned()));
        let entered = std::rc::Rc::new(std::cell::Cell::new(false));
        let heard = entered.clone();
        ui.mount(
            column()
                .w(300.)
                .child(
                    text_input("Name", name)
                        .size(200., 30.)
                        .on_event(move |cx| {
                            if let zgx::input::InputEvent::KeyDown {
                                key: zgx::input::Key::Enter,
                                ..
                            } = cx.event
                            {
                                heard.set(true);
                            }
                        }),
                )
                .child(text_area("Notes", notes).size(200., 60.)),
        );
        let mut adapter = AccessibilityTree::new();
        ui.prepare_frame();
        let update = adapter.update(&ui.scene.borrow(), &ui.semantics.borrow(), None, "T", 1.);
        let of = |role| {
            let (native, node) = update.nodes.iter().find(|(_, n)| n.role() == role).unwrap();
            let id = *adapter.ids.iter().find(|(_, id)| *id == native).unwrap().0;
            (id, node.clone())
        };
        let (field, entry) = of(accesskit::Role::TextInput);
        let (area, view) = of(accesskit::Role::MultilineTextInput);
        let menus = !cfg!(windows);
        assert_eq!(entry.supports_action(Action::ShowContextMenu), menus);
        assert_eq!(view.supports_action(Action::ShowContextMenu), menus);
        let confirms = !cfg!(windows);
        assert_eq!(entry.supports_action(Action::Click), confirms, "confirms");
        assert!(!view.supports_action(Action::Click), "Return is a new line");
        assert!(matches!(
            click_event(&ui, area),
            zgx::input::InputEvent::Activate
        ));
        ui.input
            .dispatch_to(&ui.scene, field, click_event(&ui, field));
        assert!(entered.get(), "Return in the field");
        show_context_menu(&ui, field);
        ui.prepare_frame();
        let update = adapter.update(&ui.scene.borrow(), &ui.semantics.borrow(), None, "T", 1.);
        assert!(
            (update.nodes.iter()).any(|(_, n)| n.role() == accesskit::Role::Menu),
            "its context menu shows"
        );
    }

    #[test]
    fn a_password_field_is_a_secure_text_field_to_every_platform() {
        let mut ui = Ui::new(400., 200.);
        let value = ui.signal(String::from("hunter2"));
        let view = ui.mount(text_input("Password", value).size(300., 40.));
        ui.input.focus(&ui.scene, Some(view.node()));
        let editor = ui.focused_editor().unwrap();
        let mut adapter = AccessibilityTree::new();
        for (secure, role) in [
            (true, accesskit::Role::PasswordInput),
            (false, accesskit::Role::TextInput),
            (true, accesskit::Role::PasswordInput),
        ] {
            editor.set_secure(secure);
            ui.prepare_frame();
            let update = adapter.update(
                &ui.scene.borrow(),
                &ui.semantics.borrow(),
                Some(view.node()),
                "Test",
                1.,
            );
            let field = &update
                .nodes
                .iter()
                .find(|(id, _)| *id == update.focus)
                .unwrap()
                .1;
            assert_eq!(field.role(), role);
            let runs: String = (update.nodes.iter())
                .filter(|(_, node)| node.role() == accesskit::Role::TextRun)
                .filter_map(|(_, node)| node.value())
                .collect();
            let shown = if secure {
                "•••••••"
            } else {
                "hunter2"
            };
            assert_eq!(runs, shown, "secure: {secure}");
            // Each bullet where it shows, as each character is.
            let run = (update.nodes.iter())
                .find(|(_, node)| node.role() == accesskit::Role::TextRun)
                .unwrap();
            assert_eq!(
                run.1.character_widths().map(<[f32]>::len),
                Some(7),
                "secure: {secure}"
            );
            assert!(
                run.1.bounds().is_some_and(|b| b.width() > 0.),
                "secure: {secure}"
            );
        }
    }

    /// A zoomed field's runs are where it shows them: twice as large,
    /// through its zoom, as a magnifier following the caret needs.
    #[test]
    fn a_zoomed_fields_text_runs_are_where_it_shows_them() {
        let run = |zoom: f32| {
            let mut ui = Ui::new(600., 400.);
            let value = ui.signal("one two".to_owned());
            let view = ui.mount(
                column()
                    .zoom(zoom)
                    .child(text_area("Notes", value).size(200., 100.)),
            );
            ui.prepare_frame();
            let mut adapter = AccessibilityTree::new();
            let update = adapter.update(
                &ui.scene.borrow(),
                &ui.semantics.borrow(),
                Some(view.node()),
                "Test",
                1.,
            );
            update
                .nodes
                .into_iter()
                .find(|(_, node)| node.role() == accesskit::Role::TextRun)
                .and_then(|(_, node)| node.bounds())
                .expect("a run")
        };
        let (plain, zoomed) = (run(1.), run(2.));
        assert!(
            (zoomed.width() - plain.width() * 2.).abs() < 0.5,
            "{plain:?} {zoomed:?}"
        );
        assert!(
            (zoomed.height() - plain.height() * 2.).abs() < 0.5,
            "{plain:?} {zoomed:?}"
        );
    }

    /// A text area with an atom over "@file.pdf" (4..13), named `name`,
    /// and its first text run as AccessKit has it.
    fn atom_run(name: Option<&str>) -> accesskit::Node {
        let mut ui = Ui::new(400., 300.);
        let value = ui.signal("see  now".to_owned());
        let view = ui.mount(text_area("Notes", value.clone()).size(300., 200.));
        ui.prepare_frame();
        ui.input.focus(&ui.scene, Some(view.node()));
        let editor = ui.focused_editor().unwrap();
        editor.set_selection(4, 4);
        let id = editor.insert_atom("@file.pdf", None, None, None).unwrap();
        editor.set_atom_name(id, name.map(std::sync::Arc::from));
        ui.prepare_frame();
        let mut adapter = AccessibilityTree::new();
        let update = adapter.update(
            &ui.scene.borrow(),
            &ui.semantics.borrow(),
            Some(view.node()),
            "Test",
            1.,
        );
        update
            .nodes
            .into_iter()
            .find(|(_, node)| node.role() == accesskit::Role::TextRun)
            .map(|(_, node)| node)
            .expect("a run")
    }

    /// An atom (a mention's chip) is one character of its text run: a
    /// screen reader steps over it, and reads it, as one unit.
    #[test]
    fn an_atom_is_one_unit_of_its_text_run() {
        let run = atom_run(None);
        assert_eq!(run.value(), Some("see @file.pdf now"));
        let lengths = run.character_lengths();
        assert_eq!(
            lengths.len(),
            "see ".len() + 1 + " now".len(),
            "{lengths:?}"
        );
        assert_eq!(lengths[4], 9, "\"@file.pdf\" is one character of 9 bytes");
        let words = run.word_starts();
        assert!(!words.contains(&5), "no word starts inside it: {words:?}");
    }

    /// A named atom reads as its name, still one character standing for
    /// the field's bytes of it.
    #[test]
    fn a_named_atom_reads_as_its_name() {
        let run = atom_run(Some("Quarterly report"));
        assert_eq!(run.value(), Some("see Quarterly report now"));
        let lengths = run.character_lengths();
        assert_eq!(lengths.len(), 9);
        assert_eq!(lengths[4] as usize, "Quarterly report".len());
    }

    #[test]
    fn a_fields_text_runs_say_where_each_character_shows() {
        // What a screen reader's cursor and a magnifier follow: each run's
        // box and its characters' places, so the selection's box (macOS's
        // AXBoundsForRange, AT-SPI's range extents) lands on its text.
        let mut ui = Ui::new(400., 300.);
        let value = ui.signal("one two\nthree four".to_owned());
        let view = ui.mount(text_area("Notes", value.clone()).size(300., 200.));
        ui.prepare_frame();
        ui.input.focus(&ui.scene, Some(view.node()));
        let editor = ui.focused_editor().unwrap();
        editor.editor.borrow_mut().set_selection(4, 7);
        editor.refresh();
        ui.prepare_frame();
        let scale = 2.;
        let mut adapter = AccessibilityTree::new();
        let update = adapter.update(
            &ui.scene.borrow(),
            &ui.semantics.borrow(),
            Some(view.node()),
            "Test",
            scale,
        );
        let runs: Vec<_> = update
            .nodes
            .iter()
            .filter(|(_, node)| node.role() == accesskit::Role::TextRun)
            .collect();
        assert_eq!(runs.len(), 2, "a run a line");
        for (_, run) in &runs {
            let positions = run.character_positions().expect("places");
            assert_eq!(positions.len(), run.character_lengths().len());
            assert_eq!(run.character_widths().unwrap().len(), positions.len());
            assert!(positions.windows(2).all(|w| w[1] >= w[0]), "{positions:?}");
            assert!(run.bounds().is_some());
        }
        let tree = accesskit_consumer::Tree::new(update, true);
        let focus = tree.state().focus().unwrap();
        let boxes = focus.text_selection().unwrap().bounding_boxes();
        assert_eq!(boxes.len(), 1, "{boxes:?}");
        // Where "two" shows, at twice the points (on the first line's node:
        // a text area's lines show apart).
        let text_node = ui.semantics.borrow().text_lines(view.node()).unwrap()[0].1;
        let lines = ui.scene.borrow().text_lines(text_node).unwrap();
        let (left, right) = (lines[0].carets[4] as f64, lines[0].carets[7] as f64);
        let shown = boxes[0];
        assert!(
            (shown.x0 - left * scale).abs() < 0.5,
            "{shown:?} from {left}"
        );
        assert!(
            (shown.x1 - right * scale).abs() < 0.5,
            "{shown:?} to {right}"
        );
        assert!((shown.y0 - lines[0].rect.y as f64 * scale).abs() < 0.5);
        // A wrapped paragraph's rows are runs of their own, not linked as
        // one line.
        let mut ui = Ui::new(400., 300.);
        let view = ui.mount(
            text_area("Notes", ui.signal("one two three four five".to_owned()))
                .size(80., 200.)
                .text_wrap(true),
        );
        ui.prepare_frame();
        ui.input.focus(&ui.scene, Some(view.node()));
        ui.prepare_frame();
        eprintln!("rev {}", ui.scene.borrow().language_revision());
        let mut adapter = AccessibilityTree::new();
        let update = adapter.update(
            &ui.scene.borrow(),
            &ui.semantics.borrow(),
            Some(view.node()),
            "Test",
            scale,
        );
        let runs: Vec<_> = update
            .nodes
            .iter()
            .filter(|(_, node)| node.role() == accesskit::Role::TextRun)
            .map(|(_, node)| node)
            .collect();
        assert!(runs.len() > 1, "{} runs once wrapped", runs.len());
        assert!(runs.iter().all(|run| run.next_on_line().is_none()));
        let tops: Vec<f64> = runs.iter().map(|run| run.bounds().unwrap().y0).collect();
        assert!(
            tops.windows(2).all(|w| w[1] > w[0]),
            "a row below the last: {tops:?}"
        );
    }

    #[test]
    fn native_text_reads_unicode_lines_and_maps_selection_without_byte_truncation() {
        struct Changes;
        impl accesskit_consumer::TreeChangeHandler for Changes {
            fn node_added(&mut self, _: &accesskit_consumer::Node) {}
            fn node_updated(&mut self, _: &accesskit_consumer::Node, _: &accesskit_consumer::Node) {
            }
            fn focus_moved(
                &mut self,
                _: Option<&accesskit_consumer::Node>,
                _: Option<&accesskit_consumer::Node>,
            ) {
            }
            fn node_removed(&mut self, _: &accesskit_consumer::Node) {}
        }
        let mut ui = Ui::new(400., 300.);
        let value = ui.signal("a👩‍💻e\u{301}\n你好\n".to_owned());
        let view = ui.mount(text_area("Document", value.clone()).size(300., 200.));
        ui.prepare_frame();
        ui.input.focus(&ui.scene, Some(view.node()));
        let editor = ui.focused_editor().unwrap();
        editor
            .editor
            .borrow_mut()
            .set_selection(1, value.get().len());
        editor.refresh();
        ui.prepare_frame();
        eprintln!("rev {}", ui.scene.borrow().language_revision());
        let mut adapter = AccessibilityTree::new();
        let update = adapter.update(
            &ui.scene.borrow(),
            &ui.semantics.borrow(),
            Some(view.node()),
            "Test",
            1.,
        );
        let selection = *update
            .nodes
            .iter()
            .find(|(id, _)| *id == update.focus)
            .unwrap()
            .1
            .text_selection()
            .unwrap();
        assert_eq!(
            adapter.resolve_selection(&selection),
            Some((view.node(), 1, value.get().len()))
        );
        let mut tree = accesskit_consumer::Tree::new(update, true);
        let node = tree.state().focus().unwrap();
        assert!(node.supports_text_ranges());
        assert_eq!(node.document_range().text(), value.get());
        assert_eq!(node.text_selection().unwrap().text(), value.get()[1..]);
        let run_ids = adapter.text_runs[&view.node()].clone();
        editor.editor.borrow_mut().set_selection(0, 1);
        editor.refresh();
        ui.prepare_frame();
        let moved = adapter.update(
            &ui.scene.borrow(),
            &ui.semantics.borrow(),
            Some(view.node()),
            "Test",
            1.,
        );
        assert_eq!(
            moved.nodes.len(),
            1,
            "selection-only updates emit only the editor"
        );
        assert_eq!(moved.nodes[0].0, moved.focus);
        assert_eq!(adapter.text_runs[&view.node()], run_ids);
        tree.update_and_process_changes(moved, &mut Changes);
        assert_eq!(
            tree.state().focus().unwrap().document_range().text(),
            value.get()
        );
        assert_eq!(
            tree.state()
                .focus()
                .unwrap()
                .text_selection()
                .unwrap()
                .text(),
            "a"
        );
        for read_only in [true, false] {
            editor.set_read_only(read_only);
            ui.prepare_frame();
            let changed = adapter.update(
                &ui.scene.borrow(),
                &ui.semantics.borrow(),
                Some(view.node()),
                "Test",
                1.,
            );
            assert_eq!(
                changed.nodes.len(),
                1,
                "read-only metadata must reuse text runs"
            );
            assert_eq!(adapter.text_runs[&view.node()], run_ids);
            tree.update_and_process_changes(changed, &mut Changes);
            let node = tree.state().focus().unwrap();
            assert_eq!(node.document_range().text(), value.get());
            assert_eq!(node.text_selection().unwrap().text(), "a");
            assert_eq!(node.data().value(), Some(value.get().as_str()));
            assert_eq!(node.data().is_read_only(), read_only);
            assert!(node.data().supports_action(Action::SetTextSelection));
            assert_eq!(node.data().supports_action(Action::SetValue), !read_only);
        }
        let idle = adapter.update(
            &ui.scene.borrow(),
            &ui.semantics.borrow(),
            Some(view.node()),
            "Test",
            1.,
        );
        assert!(idle.nodes.is_empty());
        let mut malformed = selection;
        malformed.focus.character_index = usize::MAX;
        assert_eq!(
            adapter.resolve_selection(&malformed).unwrap().2,
            value.get().len()
        );
        view.unmount();
        adapter.update(&ui.scene.borrow(), &ui.semantics.borrow(), None, "Test", 1.);
        assert!(adapter.resolve_selection(&selection).is_none());
    }

    /// A long document reads as a page of its lines around the view, a run
    /// a line, with no value copied whole: an edit sends its line's runs
    /// alone (the lines after it only move), the caret far away brings its
    /// own page, and selections map to the document's offsets.
    /// `text_run_data_on` as it was, a map of every grapheme's edges.
    #[allow(clippy::type_complexity)]
    fn reference_runs(
        value: &str,
        block: bool,
        lines: Option<&[zgx::scene::TextLine]>,
        scale: f64,
    ) -> Option<Vec<TextRunData>> {
        // Each shown grapheme's line and edges; a break (not in a line) sits
        // zero-wide at the end of the line before it.
        let mut edges: HashMap<usize, (usize, f32, f32)> = HashMap::default();
        let mut wrap_starts: HashSet<usize> = HashSet::default();
        if let Some(lines) = lines {
            for (index, line) in lines.iter().enumerate() {
                let shown = value.get(line.range.clone())?;
                for (i, (offset, _)) in shown.grapheme_indices(true).enumerate() {
                    let (a, b) = (*line.carets.get(i)?, grapheme_end(line, i)?);
                    edges.insert(line.range.start + offset, (index, a, b));
                }
                if index > 0 && !value[..line.range.start].ends_with(['\n', '\r']) {
                    wrap_starts.insert(line.range.start);
                }
            }
        }
        let line_of_break = |offset: usize| {
            let lines = lines?;
            let index = lines.iter().rposition(|line| line.range.end <= offset)?;
            let x = *lines[index].carets.last()?;
            Some((index, x, x))
        };
        // A run's box and places, from its characters' edges.
        let place = |run: &TextRunData| -> Option<RunGeometry> {
            let lines = lines?;
            let chars: Vec<(usize, f32, f32)> = run.offsets[..run.offsets.len() - 1]
                .iter()
                .map(|offset| {
                    edges
                        .get(offset)
                        .copied()
                        .or_else(|| line_of_break(*offset))
                })
                .collect::<Option<_>>()?;
            let line = &lines[chars.first()?.0];
            let rtl = line.rtl;
            let (left, right) = chars
                .iter()
                .fold((f32::MAX, f32::MIN), |(l, r), (_, a, b)| {
                    (l.min(a.min(*b)), r.max(a.max(*b)))
                });
            let scale_f = scale as f32;
            Some(RunGeometry {
                bounds: accesskit::Rect::new(
                    left as f64 * scale,
                    line.rect.y as f64 * scale,
                    right as f64 * scale,
                    (line.rect.y + line.rect.height) as f64 * scale,
                ),
                positions: chars
                    .iter()
                    .map(|(_, a, b)| {
                        let start = if rtl {
                            right - a.max(*b)
                        } else {
                            a.min(*b) - left
                        };
                        start * scale_f
                    })
                    .collect(),
                widths: chars
                    .iter()
                    .map(|(_, a, b)| (b - a).abs() * scale_f)
                    .collect(),
                rtl,
            })
        };
        let finish = |mut run: TextRunData, wraps: bool| {
            run.geometry = place(&run);
            run.wraps = wraps;
            run
        };
        let word_starts: HashSet<_> = value
            .unicode_word_indices()
            .map(|(offset, _)| offset)
            .collect();
        let mut runs = Vec::new();
        let mut run = TextRunData {
            value: String::new(),
            lengths: Vec::new(),
            offsets: vec![0],
            words: Vec::new(),
            geometry: None,
            wraps: false,
        };
        for (offset, grapheme) in value.grapheme_indices(true) {
            let length = u8::try_from(grapheme.len()).ok()?;
            let wrap = !run.lengths.is_empty() && wrap_starts.contains(&offset);
            if run.lengths.len() == 255 || wrap {
                runs.push(finish(run, wrap));
                run = TextRunData {
                    value: String::new(),
                    lengths: Vec::new(),
                    offsets: vec![offset],
                    words: Vec::new(),
                    geometry: None,
                    wraps: false,
                };
            }
            if word_starts.contains(&offset) {
                run.words.push(run.lengths.len() as u8);
            }
            run.value.push_str(grapheme);
            run.lengths.push(length);
            run.offsets.push(offset + grapheme.len());
            if grapheme.ends_with(['\n', '\r']) {
                runs.push(finish(run, false));
                run = TextRunData {
                    value: String::new(),
                    lengths: Vec::new(),
                    offsets: vec![offset + grapheme.len()],
                    words: Vec::new(),
                    geometry: None,
                    wraps: false,
                };
            }
        }
        if block && !value.is_empty() && !value.ends_with(['\n', '\r']) {
            if run.lengths.len() == 255 {
                runs.push(finish(run, false));
                run = TextRunData {
                    value: String::new(),
                    lengths: Vec::new(),
                    offsets: vec![value.len()],
                    words: Vec::new(),
                    geometry: None,
                    wraps: false,
                };
            }
            run.value.push('\n');
            run.lengths.push(1);
            run.offsets.push(value.len());
        }
        runs.push(finish(run, false));
        Some(runs)
    }

    #[test]
    fn a_character_where_the_direction_changes_is_as_wide_as_it_shows() {
        use zgx::scene::{Rect, TextLine};
        // Right to left, `ABC` a run left to right in it: the space before
        // it ends at its own left (75), not at the caret before `A` (45),
        // across the other run.
        let value = "אב ABC";
        let line = TextLine {
            range: 0..value.len(),
            rect: Rect::new(45., 0., 55., 18.),
            carets: vec![100., 90., 80., 45., 55., 65., 75.],
            ends: vec![90., 80., 75., 55., 65., 75.],
            rtl: true,
        };
        let runs = text_run_data_on(value, false, Some(std::slice::from_ref(&line)), 2.).unwrap();
        let geometry = runs[0].geometry.as_ref().unwrap();
        assert_eq!(geometry.widths, [20., 20., 10., 20., 20., 20.]);
        // From the right: each character's right edge.
        assert_eq!(geometry.positions, [0., 20., 40., 90., 70., 50.]);
        // A shaper without the ends: each character to the next caret.
        let line = TextLine {
            ends: Vec::new(),
            ..line
        };
        let runs = text_run_data_on(value, false, Some(&[line]), 2.).unwrap();
        assert_eq!(runs[0].geometry.as_ref().unwrap().widths[2], 70.);
    }

    #[test]
    fn text_runs_from_one_walk_match_a_map_of_every_graphemes_edges() {
        use zgx::scene::{Rect, TextLine};
        // Lines as `Scene::text_lines` gives them: each grapheme's caret.
        fn lines_of(value: &str, wraps: &[usize], rtl: bool) -> Vec<TextLine> {
            let mut lines = Vec::new();
            let mut start = 0;
            let mut ends: Vec<(usize, usize)> = Vec::new();
            for (offset, grapheme) in value.grapheme_indices(true) {
                if grapheme.ends_with(['\n', '\r']) {
                    ends.push((offset, offset + grapheme.len()));
                } else if wraps.contains(&offset) {
                    ends.push((offset, offset));
                }
            }
            ends.push((value.len(), value.len()));
            for (index, (end, next)) in ends.into_iter().enumerate() {
                let shown = &value[start..end];
                let mut x = 4.;
                let mut carets = vec![x];
                for (i, _) in shown.grapheme_indices(true).enumerate() {
                    x += 7. + (i % 3) as f32;
                    carets.push(x);
                }
                if rtl {
                    carets = carets.iter().map(|x| 300. - x).collect();
                }
                lines.push(TextLine {
                    range: start..end,
                    rect: Rect::new(0., index as f32 * 18., 300., 18.),
                    carets,
                    ends: Vec::new(),
                    rtl,
                });
                start = next;
            }
            lines
        }
        let long = "word ".repeat(80);
        let cases: Vec<(&str, Vec<usize>)> = vec![
            ("", vec![]),
            ("Hello, world", vec![]),
            ("Hello, world", vec![7]),
            ("one\ntwo\n\nthree", vec![]),
            ("wrapped words here\nand after a break", vec![8, 26]),
            (
                "cafe\u{301} \u{1F469}\u{200D}\u{1F4BB} e\u{301}e\u{301}",
                vec![6],
            ),
            ("line\r\nwindows\r\n", vec![]),
            (&long, vec![100, 250]),
        ];
        let rendered = |runs: Option<Vec<TextRunData>>| {
            runs.map(|runs| {
                runs.into_iter()
                    .map(|run| {
                        let geometry = run.geometry.map(|g| {
                            (
                                (g.bounds.x0, g.bounds.y0, g.bounds.x1, g.bounds.y1),
                                g.positions,
                                g.widths,
                                g.rtl,
                            )
                        });
                        (
                            run.value,
                            run.lengths,
                            run.offsets,
                            run.words,
                            run.wraps,
                            geometry,
                        )
                    })
                    .collect::<Vec<_>>()
            })
        };
        for (value, wraps) in &cases {
            for rtl in [false, true] {
                for block in [false, true] {
                    let lines = lines_of(value, wraps, rtl);
                    for lines in [None, Some(&lines[..])] {
                        assert_eq!(
                            rendered(text_run_data_on(value, block, lines, 2.)),
                            rendered(reference_runs(value, block, lines, 2.)),
                            "{value:?} wraps {wraps:?} rtl {rtl} block {block} lines {}",
                            lines.is_some()
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_long_document_reads_as_runs_for_a_page_of_its_lines() {
        struct Changes;
        impl accesskit_consumer::TreeChangeHandler for Changes {
            fn node_added(&mut self, _: &accesskit_consumer::Node) {}
            fn node_updated(&mut self, _: &accesskit_consumer::Node, _: &accesskit_consumer::Node) {
            }
            fn focus_moved(
                &mut self,
                _: Option<&accesskit_consumer::Node>,
                _: Option<&accesskit_consumer::Node>,
            ) {
            }
            fn node_removed(&mut self, _: &accesskit_consumer::Node) {}
        }
        let mut ui = Ui::new(400., 300.);
        let lines: Vec<String> = (0..20_000).map(|i| format!("line {i}")).collect();
        let value = ui.signal(zgx::text::TextValue::from(lines.join("\n").as_str()));
        let view = ui.mount(text_area_value("Document", value.clone()).size(300., 200.));
        ui.prepare_frame();
        ui.input.focus(&ui.scene, Some(view.node()));
        let editor = ui.focused_editor().unwrap();
        editor.editor.borrow_mut().set_selection(0, 0);
        editor.refresh();
        ui.prepare_frame();
        eprintln!("rev {}", ui.scene.borrow().language_revision());
        let mut adapter = AccessibilityTree::new();
        let update = |adapter: &mut AccessibilityTree| {
            adapter.update(
                &ui.scene.borrow(),
                &ui.semantics.borrow(),
                Some(view.node()),
                "Test",
                1.,
            )
        };
        let runs = |update: &TreeUpdate| {
            update
                .nodes
                .iter()
                .filter(|(_, n)| n.role() == accesskit::Role::TextRun)
                .count()
        };
        let first = update(&mut adapter);
        let mut tree = accesskit_consumer::Tree::new(first, true);
        let page = tree.state().focus().unwrap().document_range().text();
        assert!(page.starts_with("line 0\nline 1\n"), "{page}");
        let shown = page.lines().count();
        assert!((20..400).contains(&shown), "a page of lines, not {shown}");
        assert!(tree.state().focus().unwrap().data().value().is_none());
        // Typed into line 3: its run goes again, and the editor's selection.
        let start: usize = lines[..3].iter().map(|l| l.len() + 1).sum();
        editor
            .editor
            .borrow_mut()
            .set_selection(start + 4, start + 4);
        editor.paste("X");
        ui.prepare_frame();
        let edited = update(&mut adapter);
        assert_eq!(runs(&edited), 1, "only the edited line's run is sent");
        let selection = *edited
            .nodes
            .iter()
            .find(|(id, _)| *id == edited.focus)
            .unwrap()
            .1
            .text_selection()
            .unwrap();
        tree.update_and_process_changes(edited, &mut Changes);
        let page = tree.state().focus().unwrap().document_range().text();
        assert!(
            page.starts_with("line 0\nline 1\nline 2\nlineX 3\nline 4\n"),
            "{page}"
        );
        let caret = start + 5;
        assert_eq!(
            adapter.resolve_selection(&selection),
            Some((view.node(), caret, caret))
        );
        // The caret ten thousand lines on: the page around it.
        let far: usize = lines[..10_000].iter().map(|l| l.len() + 1).sum::<usize>() + 1;
        editor.editor.borrow_mut().set_selection(far, far);
        editor.refresh();
        ui.prepare_frame();
        let moved = update(&mut adapter);
        let selection = *moved
            .nodes
            .iter()
            .find(|(id, _)| *id == moved.focus)
            .unwrap()
            .1
            .text_selection()
            .unwrap();
        tree.update_and_process_changes(moved, &mut Changes);
        let page = tree.state().focus().unwrap().document_range().text();
        assert!(
            page.contains("\nline 10000\n") && !page.contains("lineX 3"),
            "{page}"
        );
        assert_eq!(
            adapter.resolve_selection(&selection),
            Some((view.node(), far, far))
        );
        assert!(update(&mut adapter).nodes.is_empty(), "idle sends nothing");
    }

    #[test]
    fn static_label_value_and_text_content_update_for_native_names() {
        let mut ui = Ui::new(400., 300.);
        let count = ui.signal(0);
        let read = count.clone();
        let view = ui.mount(text_signal(move || format!("Count: {}", read.get())));
        ui.prepare_frame();
        eprintln!("rev {}", ui.scene.borrow().language_revision());
        let mut adapter = AccessibilityTree::new();
        let update = adapter.update(
            &ui.scene.borrow(),
            &ui.semantics.borrow(),
            Some(view.node()),
            "Test",
            1.,
        );
        let native_id = adapter.ids[&view.node()];
        let tree = accesskit_consumer::Tree::new(update, true);
        let node = tree.state().focus().unwrap();
        assert!(node.label_comes_from_value());
        assert_eq!(node.value().as_deref(), Some("Count: 0"));
        assert!(node.supports_text_ranges());
        assert_eq!(node.document_range().text(), "Count: 0");
        assert!(!node.data().supports_action(Action::SetTextSelection));
        let run_ids = adapter.text_runs[&view.node()].clone();
        count.set(1);
        ui.prepare_frame();
        let update = adapter.update(
            &ui.scene.borrow(),
            &ui.semantics.borrow(),
            Some(view.node()),
            "Test",
            1.,
        );
        assert_eq!(
            update
                .nodes
                .iter()
                .find(|(id, _)| *id == native_id)
                .unwrap()
                .1
                .value(),
            Some("Count: 1")
        );
        adapter.reset();
        let tree = accesskit_consumer::Tree::new(
            adapter.update(
                &ui.scene.borrow(),
                &ui.semantics.borrow(),
                Some(view.node()),
                "Test",
                1.,
            ),
            true,
        );
        let node = tree.state().focus().unwrap();
        assert_eq!(node.value().as_deref(), Some("Count: 1"));
        assert_eq!(node.document_range().text(), "Count: 1");
        assert_eq!(adapter.text_runs[&view.node()], run_ids);
    }

    #[test]
    fn equal_value_role_change_from_nontext_creates_text_runs() {
        let mut ui = Ui::new(400., 300.);
        let view = ui.mount(text("same"));
        ui.prepare_frame();
        let mut semantic = zgx::semantics::SemanticNode::new(Role::Image, "same");
        semantic.value = Some("same".into());
        ui.semantics.borrow_mut().set(view.node(), semantic.clone());
        let mut adapter = AccessibilityTree::new();
        adapter.update(&ui.scene.borrow(), &ui.semantics.borrow(), None, "Test", 1.);
        assert!(!adapter.text_runs.contains_key(&view.node()));
        semantic.role = Role::Label;
        ui.semantics.borrow_mut().set(view.node(), semantic);
        adapter.update(&ui.scene.borrow(), &ui.semantics.borrow(), None, "Test", 1.);
        assert!(!adapter.text_runs[&view.node()].is_empty());
        adapter.reset();
        let tree = accesskit_consumer::Tree::new(
            adapter.update(
                &ui.scene.borrow(),
                &ui.semantics.borrow(),
                Some(view.node()),
                "Test",
                1.,
            ),
            true,
        );
        let node = tree.state().focus().unwrap();
        assert!(node.supports_text_ranges());
        assert_eq!(node.document_range().text(), "same");
    }

    /// A block's runs, cut or split or with its atoms folded, keep its
    /// break: each run's characters are its text, to the byte.
    #[test]
    fn a_blocks_break_stays_in_its_runs_cut_split_or_folded() {
        let value = "see @file.pdf now";
        let whole = |runs: &[TextRunData]| {
            for run in runs {
                let lengths: usize = run.lengths.iter().map(|n| *n as usize).sum();
                assert_eq!(lengths, run.value.len(), "{:?}", run.value);
            }
            runs.iter().map(|r| r.value.as_str()).collect::<String>()
        };
        let runs = || text_run_data(value, true).unwrap();
        assert_eq!(whole(&runs()), "see @file.pdf now\n");
        let piece = run_piece(&runs()[0], 14..18);
        assert_eq!(whole(&[piece]), "now\n");
        let cut = cut_runs(runs(), &[(4..13, AccessibleId(1))]);
        assert_eq!(whole(&cut), "see  now\n");
        let units = [zgx::semantics::TextUnit {
            range: 4..13,
            label: Some("file.pdf".into()),
        }];
        let folded = fold_units(runs(), &units);
        assert_eq!(whole(&folded), "see file.pdf now\n");
        assert_eq!(folded[0].lengths.last(), Some(&1));
    }

    #[test]
    fn long_lines_split_bounded_metadata_without_changing_text_or_line_linkage() {
        let value = format!("{}\r\n", "word ".repeat(140));
        let runs = text_run_data(&value, false).unwrap();
        assert_eq!(
            runs.iter().map(|r| r.value.as_str()).collect::<String>(),
            value
        );
        assert!(runs.len() > 2);
        for run in &runs {
            assert!(run.lengths.len() <= 255);
            assert_eq!(
                run.lengths.iter().map(|n| *n as usize).sum::<usize>(),
                run.value.len()
            );
            assert!(
                run.words
                    .iter()
                    .all(|word| (*word as usize) < run.lengths.len())
            );
        }
        assert_eq!(runs[runs.len() - 2].lengths.last(), Some(&2));
        assert!(runs.last().unwrap().value.is_empty());
        let unrepresentable = format!("a{}", "\u{301}".repeat(200));
        assert!(text_run_data(&unrepresentable, false).is_none());
        assert_eq!(text_run_data("", false).unwrap().len(), 1);
    }

    #[test]
    fn mixed_owner_selections_are_rejected_and_oversized_graphemes_keep_value() {
        let mut ui = Ui::new(400., 300.);
        let one = ui.mount(text_area("One", ui.signal("one".to_owned())));
        let two = ui.mount(text_area("Two", ui.signal("two".to_owned())));
        ui.prepare_frame();
        eprintln!("rev {}", ui.scene.borrow().language_revision());
        let mut adapter = AccessibilityTree::new();
        adapter.update(&ui.scene.borrow(), &ui.semantics.borrow(), None, "Test", 1.);
        let selection = accesskit::TextSelection {
            anchor: accesskit::TextPosition {
                node: adapter.text_runs[&one.node()][0],
                character_index: 0,
            },
            focus: accesskit::TextPosition {
                node: adapter.text_runs[&two.node()][0],
                character_index: 1,
            },
        };
        assert!(adapter.resolve_selection(&selection).is_none());
        let value = format!("a{}", "\u{301}".repeat(200));
        ui.set_accessible_value(one.node(), &value);
        ui.prepare_frame();
        let update = adapter.update(
            &ui.scene.borrow(),
            &ui.semantics.borrow(),
            Some(one.node()),
            "Test",
            1.,
        );
        let editor = &update
            .nodes
            .iter()
            .find(|(id, _)| *id == update.focus)
            .unwrap()
            .1;
        assert_eq!(editor.value(), Some(value.as_str()));
        assert!(!editor.supports_action(Action::SetTextSelection));
        assert!(!adapter.text_runs.contains_key(&one.node()));
    }
}

#[cfg(test)]
mod projection_key_tests {
    use super::*;
    use zgx::scene::{Color, Effects, Layout, NodeKind, Style, Transform};

    fn fixed(width: f32, height: f32) -> Style {
        Style {
            width: Some(width),
            height: Some(height),
            ..Style::default()
        }
    }

    #[test]
    fn unchanged_editor_skips_unrelated_updates_but_tracks_ancestor_and_geometry() {
        let mut scene = Scene::new(400., 300.);
        let parent = scene.append(
            scene.root(),
            NodeKind::Container(Layout::Column),
            fixed(300., 200.),
        );
        let editor = scene.append(
            parent,
            NodeKind::Rect(Color(0, 0, 0, 255)),
            fixed(200., 40.),
        );
        let label = scene.append(
            parent,
            NodeKind::Rect(Color(0, 0, 0, 255)),
            fixed(100., 20.),
        );
        scene.prepare_layout();
        let mut semantics = Semantics::new();
        semantics.set(
            parent,
            zgx::semantics::SemanticNode::new(Role::Group, "Group"),
        );
        let mut field = zgx::semantics::SemanticNode::new(Role::TextInput, "Editor");
        field.value = Some("a👩‍💻你好".repeat(100));
        field.text_selection = Some((0, 1));
        semantics.set(editor, field);
        semantics.set(
            label,
            zgx::semantics::SemanticNode::new(Role::Label, "Before"),
        );
        let mut adapter = AccessibilityTree::new();
        adapter.update(&scene, &semantics, Some(editor), "Test", 1.);
        let editor_id = adapter.ids[&editor];
        let run_ids = adapter.text_runs[&editor].clone();
        semantics.update(label, |node| node.label = "After".into());
        let changed = adapter.update(&scene, &semantics, Some(editor), "Test", 1.);
        assert!(
            changed
                .nodes
                .iter()
                .all(|(id, _)| *id != editor_id && !run_ids.contains(id))
        );
        assert_eq!(adapter.text_runs[&editor], run_ids);
        let focused = adapter.update(&scene, &semantics, Some(label), "Test", 1.);
        assert!(focused.nodes.is_empty());
        assert_eq!(focused.focus, adapter.ids[&label]);

        semantics.update(parent, |node| node.disabled = true);
        let changed = adapter.update(&scene, &semantics, None, "Test", 1.);
        assert!(
            changed
                .nodes
                .iter()
                .find(|(id, _)| *id == editor_id)
                .unwrap()
                .1
                .is_disabled()
        );
        scene.set_transform(editor, Transform { x: 12., y: 9. });
        let changed = adapter.update(&scene, &semantics, None, "Test", 2.);
        let native = &changed
            .nodes
            .iter()
            .find(|(id, _)| *id == editor_id)
            .unwrap()
            .1;
        assert_eq!(native.bounds().unwrap().x0, 24.);
        assert_eq!(native.bounds().unwrap().y0, 18.);
        assert_eq!(native.bounds().unwrap().width(), 400.);
    }

    #[test]
    fn children_visibility_and_reconnect_invalidate_projection_revisions() {
        let mut scene = Scene::new(400., 300.);
        let parent = scene.append(
            scene.root(),
            NodeKind::Container(Layout::Column),
            fixed(300., 200.),
        );
        let child = scene.append(
            scene.root(),
            NodeKind::Rect(Color(0, 0, 0, 255)),
            fixed(100., 20.),
        );
        scene.prepare_layout();
        let mut semantics = Semantics::new();
        semantics.set(
            parent,
            zgx::semantics::SemanticNode::new(Role::Group, "Parent"),
        );
        let mut label = zgx::semantics::SemanticNode::new(Role::Label, "Unicode 你好");
        semantics.set(child, label.clone());
        let mut adapter = AccessibilityTree::new();
        adapter.update(&scene, &semantics, None, "Test", 1.);
        let parent_id = adapter.ids[&parent];
        let child_id = adapter.ids[&child];
        label.logical_parent = Some(parent);
        semantics.set(child, label);
        let changed = adapter.update(&scene, &semantics, None, "Test", 1.);
        assert_eq!(
            changed
                .nodes
                .iter()
                .find(|(id, _)| *id == parent_id)
                .unwrap()
                .1
                .children(),
            &[child_id]
        );
        scene.set_effects(
            child,
            Effects {
                opacity: 0.,
                ..Effects::default()
            },
        );
        let hidden = adapter.update(&scene, &semantics, None, "Test", 1.);
        assert!(
            hidden
                .nodes
                .iter()
                .find(|(id, _)| *id == parent_id)
                .unwrap()
                .1
                .children()
                .is_empty()
        );
        assert!(!adapter.projection_revisions.contains_key(&child));
        assert!(!adapter.text_runs.contains_key(&child));
        scene.set_effects(child, Effects::default());
        adapter.update(&scene, &semantics, None, "Test", 1.);
        let visible_id = adapter.ids[&child];
        let runs = adapter.text_runs[&child].clone();
        adapter.reset();
        let reset = adapter.update(&scene, &semantics, None, "Test", 1.);
        assert!(
            reset
                .nodes
                .iter()
                .any(|(id, node)| *id == visible_id && node.value() == Some("Unicode 你好"))
        );
        assert!(
            runs.iter()
                .all(|run| reset.nodes.iter().any(|(id, _)| id == run))
        );
        assert!(
            adapter
                .update(&scene, &semantics, None, "Test", 1.)
                .nodes
                .is_empty()
        );
    }

    /// An update between flushes (a held geometry change falling due after a
    /// handler unmounted something) tells what went and looks at nothing
    /// gone, though the last flush moved it.
    #[test]
    fn an_update_between_flushes_drops_what_moved_and_then_went() {
        let mut scene = Scene::new(400., 300.);
        let mut semantics = Semantics::new();
        let rows: Vec<NodeId> = (0..8)
            .map(|i| {
                let row = scene.append(
                    scene.root(),
                    NodeKind::Container(Layout::Column),
                    fixed(100., 20.),
                );
                semantics.set(
                    row,
                    zgx::semantics::SemanticNode::new(Role::Group, format!("Row {i}")),
                );
                row
            })
            .collect();
        // What moves says nothing of its own: the row around it is looked at.
        let inside = scene.append(
            rows[0],
            NodeKind::Rect(Color(0, 0, 0, 255)),
            fixed(10., 10.),
        );
        let mut tree = AccessibilityTree::new();
        for _ in 0..2 {
            scene.flush();
            tree.note_flush(&scene);
            tree.update(&scene, &semantics, None, "Test", 1.);
        }
        let gone = tree.ids[&rows[0]];
        scene.set_style(inside, fixed(30., 10.));
        scene.flush();
        tree.note_flush(&scene);
        assert!(
            !tree.changes.structure && tree.changes.moved.contains(&inside),
            "the flush moved it and changed nothing else"
        );
        // A row goes, and what stays says so (a toggle's state, a count).
        scene.remove(rows[0]);
        semantics.remove(rows[0]);
        semantics.set(
            rows[5],
            zgx::semantics::SemanticNode::new(Role::Group, "Seven rows"),
        );
        let update = tree.update(&scene, &semantics, None, "Test", 1.);
        assert!(!tree.ids.contains_key(&rows[0]));
        let root = tree.ids[&scene.root()];
        let window = update.nodes.iter().find(|(id, _)| *id == root);
        assert!(
            window.is_some_and(|(_, node)| !node.children().contains(&gone)),
            "the window no longer holds it"
        );
    }

    /// A row playing its exit (inert, gone from its data) is no control a
    /// reader offers; the one staying is.
    #[test]
    fn inert_content_is_not_offered() {
        let mut scene = Scene::new(400., 300.);
        let list = scene.append(
            scene.root(),
            NodeKind::Container(Layout::Column),
            fixed(300., 200.),
        );
        let [leaving, staying] = ["Remove 1", "Remove 2"]
            .map(|_| scene.append(list, NodeKind::Rect(Color(0, 0, 0, 255)), fixed(100., 20.)));
        scene.prepare_layout();
        let mut semantics = Semantics::new();
        semantics.set(
            list,
            zgx::semantics::SemanticNode::new(Role::Group, "Photos"),
        );
        semantics.set(
            leaving,
            zgx::semantics::SemanticNode::new(Role::Button, "Remove 1"),
        );
        semantics.set(
            staying,
            zgx::semantics::SemanticNode::new(Role::Button, "Remove 2"),
        );
        let mut adapter = AccessibilityTree::new();
        adapter.update(&scene, &semantics, None, "Test", 1.);
        let (list_id, staying_id) = (adapter.ids[&list], adapter.ids[&staying]);
        scene.set_inert(leaving, true);
        let update = adapter.update(&scene, &semantics, None, "Test", 1.);
        let children = update
            .nodes
            .iter()
            .find(|(id, _)| *id == list_id)
            .expect("the list changed")
            .1
            .children()
            .to_vec();
        assert_eq!(children, [staying_id]);
    }

    /// A group laid out in its parent's place (`set_display_contents`)
    /// keeps its role and name, its children under it.
    #[test]
    fn a_group_laid_out_in_its_parents_place_keeps_its_children() {
        let mut scene = Scene::new(400., 300.);
        let grid = scene.append(
            scene.root(),
            NodeKind::Container(Layout::Row),
            fixed(300., 200.),
        );
        let group = scene.append(grid, NodeKind::Container(Layout::Column), Style::default());
        let buttons = ["One", "Two"]
            .map(|_| scene.append(group, NodeKind::Rect(Color(0, 0, 0, 255)), fixed(100., 20.)));
        scene.set_display_contents(group, true);
        scene.prepare_layout();
        let mut semantics = Semantics::new();
        semantics.set(
            group,
            zgx::semantics::SemanticNode::new(Role::Group, "Photos"),
        );
        for (button, name) in buttons.iter().zip(["One", "Two"]) {
            semantics.set(
                *button,
                zgx::semantics::SemanticNode::new(Role::Button, name),
            );
        }
        let mut adapter = AccessibilityTree::new();
        let update = adapter.update(&scene, &semantics, None, "Test", 1.);
        let group_id = adapter.ids[&group];
        let held = update
            .nodes
            .iter()
            .find(|(id, _)| *id == group_id)
            .map(|(_, node)| node)
            .expect("the group is there");
        assert_eq!(held.label(), Some("Photos"));
        assert_eq!(held.children(), &buttons.map(|button| adapter.ids[&button]));
    }

    #[test]
    fn replacing_semantics_instance_cannot_reuse_coincident_node_revisions() {
        let mut scene = Scene::new(100., 100.);
        let node = scene.append(
            scene.root(),
            NodeKind::Rect(Color(0, 0, 0, 255)),
            fixed(80., 20.),
        );
        scene.prepare_layout();
        let mut adapter = AccessibilityTree::new();
        for label in ["first", "second"] {
            let mut semantics = Semantics::new();
            semantics.set(node, zgx::semantics::SemanticNode::new(Role::Label, label));
            let update = adapter.update(&scene, &semantics, None, "Test", 1.);
            let id = adapter.ids[&node];
            assert_eq!(
                update
                    .nodes
                    .iter()
                    .find(|(native, _)| *native == id)
                    .unwrap()
                    .1
                    .value(),
                Some(label)
            );
        }
    }
}

#[cfg(test)]
mod document_selection_tests {
    use super::*;
    use zgx::{compose::prelude::*, selection::TextPoint, widgets::Ui};

    /// A reflow of a long list shapes only the labels near the window (a
    /// screen of it either way), and every label, near or not, keeps runs
    /// holding its whole text, so a reader gets every character of it; one
    /// scrolled near is shaped, its runs placed where it shows.
    #[test]
    fn a_reflow_shapes_only_the_text_near_the_window_and_every_label_keeps_its_text() {
        let mut ui = Ui::new(400., 200.);
        let offset = ui.signal(0_f32);
        let lines: Vec<String> = (0..300)
            .map(|i| format!("line {i}: a few words that wrap as the window narrows"))
            .collect();
        let view = ui.mount(
            scroll(offset.clone()).w_full().h_full().child(
                column()
                    .w_full()
                    .children(lines.iter().map(|line| text(line.as_str()).text_wrap(true))),
            ),
        );
        ui.prepare_frame();
        let mut adapter = AccessibilityTree::new();
        let mut tree: HashMap<accesskit::NodeId, accesskit::Node> = HashMap::default();
        let mut update = |adapter: &mut AccessibilityTree, ui: &Ui| {
            let update = adapter.update(
                &ui.scene.borrow(),
                &ui.semantics.borrow(),
                Some(view.node()),
                "Test",
                1.,
            );
            for (id, node) in update.nodes {
                tree.insert(id, node);
            }
            // Each label's text, as its runs hold it, and whether they say
            // where it shows.
            let mut labels: Vec<(String, String, bool)> = tree
                .values()
                .filter(|node| node.role() == accesskit::Role::Label)
                .map(|node| {
                    let runs: Vec<&accesskit::Node> = node
                        .children()
                        .iter()
                        .filter_map(|run| tree.get(run))
                        .collect();
                    (
                        node.value().unwrap_or_default().to_string(),
                        runs.iter()
                            .filter_map(|run| run.value())
                            .collect::<String>(),
                        runs.iter().all(|run| run.character_positions().is_some()),
                    )
                })
                .collect();
            labels.sort();
            labels
        };
        let before = SHAPED.with(|s| s.get());
        let first = update(&mut adapter, &ui);
        assert_eq!(first.len(), 300);
        let shaped = SHAPED.with(|s| s.get()) - before;
        assert!(
            shaped < 40,
            "only the text near the window shaped: {shaped}"
        );
        for (label, runs, _) in &first {
            assert_eq!(label, runs, "every label's runs hold its text");
        }
        // Narrower: everything reflows; again only what is near is shaped.
        ui.scene.borrow_mut().resize(250., 200.);
        ui.prepare_frame();
        let before = SHAPED.with(|s| s.get());
        let narrowed = update(&mut adapter, &ui);
        let shaped = SHAPED.with(|s| s.get()) - before;
        assert!(
            shaped < 40,
            "a reflow shapes only the text near the window: {shaped}"
        );
        for (label, runs, _) in &narrowed {
            assert_eq!(label, runs, "still every label's text");
        }
        // Scrolled to the end: the last lines are shaped, their runs placed.
        offset.set(1.0e6);
        ui.prepare_frame();
        let scrolled = update(&mut adapter, &ui);
        let last = scrolled
            .iter()
            .find(|(label, ..)| label.starts_with("line 299:"))
            .unwrap();
        assert!(last.2, "the text scrolled near says where it shows");
    }

    /// A reflow of a long list sends the nodes near the window, not those a
    /// window away, whose boxes as sent stay on the side they are on (above
    /// stays above, below below); one scrolled in, as a reader moving to it
    /// asks, is sent where it now shows.
    /// Where a client places `id`: its bounds as sent, moved by its own
    /// transform and its ancestors' (accesskit_consumer's `bounding_box`;
    /// zgx sends translations alone).
    fn resolved(
        tree: &HashMap<accesskit::NodeId, accesskit::Node>,
        id: accesskit::NodeId,
    ) -> Option<accesskit::Rect> {
        let mut bounds = tree.get(&id)?.bounds()?;
        let mut at = Some(id);
        while let Some(node) = at {
            if let Some(t) = tree.get(&node).and_then(accesskit::Node::transform) {
                let [.., x, y] = t.as_coeffs();
                bounds = bounds + accesskit::Vec2::new(x, y);
            }
            at = tree
                .iter()
                .find(|(_, parent)| parent.children().contains(&node))
                .map(|(parent, _)| *parent);
        }
        Some(bounds)
    }

    #[test]
    fn a_reflow_sends_only_what_is_near_the_window_and_far_boxes_keep_their_side() {
        let mut ui = Ui::new(400., 200.);
        let offset = ui.signal(0_f32);
        let lines: Vec<String> = (0..300)
            .map(|i| format!("line {i}: a few words that wrap as the window narrows"))
            .collect();
        ui.mount(
            scroll(offset.clone()).w_full().h_full().child(
                column()
                    .w_full()
                    .children(lines.iter().map(|line| text(line.as_str()).text_wrap(true))),
            ),
        );
        ui.prepare_frame();
        let mut adapter = AccessibilityTree::new();
        let mut tree: HashMap<accesskit::NodeId, accesskit::Node> = HashMap::default();
        let mut update = |adapter: &mut AccessibilityTree, ui: &Ui| {
            let update =
                adapter.update(&ui.scene.borrow(), &ui.semantics.borrow(), None, "Test", 1.);
            let sent = update.nodes.len();
            for (id, node) in update.nodes {
                tree.insert(id, node);
            }
            // Each label's box as sent, and where it is.
            let scene = ui.scene.borrow();
            let boxes: Vec<(NodeId, accesskit::Rect, accesskit::Rect)> = adapter
                .ids
                .iter()
                .filter(|(node, _)| **node != scene.root())
                .map(|(node, native)| {
                    let r = scene.hit_bounds(*node);
                    let now = accesskit::Rect::new(
                        r.x as f64,
                        r.y as f64,
                        (r.x + r.width) as f64,
                        (r.y + r.height) as f64,
                    );
                    (*node, resolved(&tree, *native).unwrap(), now)
                })
                .collect();
            (sent, boxes)
        };
        let window = accesskit::Rect::new(0., 0., 250., 200.);
        let (sent, _) = update(&mut adapter, &ui);
        assert!(sent > 300, "the first tree has every label: {sent}");
        // Scrolled to the middle, then narrower: everything reflows, and
        // what is far stays as sent, on its side.
        offset.set(4000.);
        ui.prepare_frame();
        update(&mut adapter, &ui);
        ui.scene.borrow_mut().resize(250., 200.);
        ui.prepare_frame();
        let (sent, boxes) = update(&mut adapter, &ui);
        assert!(sent < 100, "a reflow sends what is near the window: {sent}");
        let mut stale = (0, 0);
        for (_, as_sent, now) in &boxes {
            if as_sent != now {
                let side = far_side(*now, window);
                assert!(side.is_some(), "only far boxes stay as sent: {now:?}");
                assert_eq!(far_side(*as_sent, window), side, "on the side they are");
                match side {
                    Some(FarSide::Above) => stale.0 += 1,
                    _ => stale.1 += 1,
                }
            }
        }
        assert!(
            stale.0 > 0 && stale.1 > 0,
            "far boxes above and below kept: {stale:?}"
        );
        // A reader moving to the last line, a window below: scrolled in,
        // it is sent where it shows.
        let last = {
            let scene = ui.scene.borrow();
            let semantics = ui.semantics.borrow();
            *adapter
                .ids
                .keys()
                .find(|node| {
                    semantics
                        .get(**node)
                        .is_some_and(|s| s.label.starts_with("line 299:"))
                })
                .filter(|node| scene.contains(**node))
                .unwrap()
        };
        let as_sent = |boxes: &[(NodeId, accesskit::Rect, accesskit::Rect)]| {
            boxes.iter().find(|(node, ..)| *node == last).unwrap().1
        };
        assert_eq!(far_side(as_sent(&boxes), window), Some(FarSide::Below));
        ui.scroll_into_view(last);
        ui.prepare_frame();
        let (_, boxes) = update(&mut adapter, &ui);
        let shown = as_sent(&boxes);
        assert!(
            shown.y0 >= 0. && shown.y1 <= 200.,
            "scrolled in, sent where it shows: {shown:?}"
        );
        let r = ui.scene.borrow().hit_bounds(last);
        assert_eq!((shown.y0, shown.y1), (r.y as f64, (r.y + r.height) as f64));
    }

    #[test]
    fn scrolled_text_moves_its_runs_without_shaping_them_again() {
        let mut ui = Ui::new(400., 200.);
        let offset = ui.signal(0_f32);
        let long = "a word ".repeat(400);
        let view = ui.mount(
            scroll(offset.clone()).h(100.).child(
                column()
                    .w(300.)
                    .children([text(long.as_str()).text_wrap(true), text("Second line")]),
            ),
        );
        ui.prepare_frame();
        let scale = 2.;
        let mut adapter = AccessibilityTree::new();
        let mut tree: HashMap<accesskit::NodeId, accesskit::Node> = HashMap::default();
        // Each update into the tree a client holds; how many nodes it sent.
        // As a host does: the frame flushed, the tree told what it changed.
        let update = |adapter: &mut AccessibilityTree,
                      ui: &Ui,
                      tree: &mut HashMap<accesskit::NodeId, accesskit::Node>| {
            ui.scene.borrow_mut().flush();
            adapter.note_flush(&ui.scene.borrow());
            let update = adapter.update(
                &ui.scene.borrow(),
                &ui.semantics.borrow(),
                Some(view.node()),
                "Test",
                scale,
            );
            let sent = update.nodes.len();
            tree.extend(update.nodes);
            sent
        };
        // The paragraph's runs, where a client places them: "Second line"
        // lies a screen below the window, its runs kept as they are.
        let runs = |tree: &HashMap<accesskit::NodeId, accesskit::Node>| {
            let mut runs: Vec<(accesskit::NodeId, accesskit::Rect)> = tree
                .iter()
                .filter(|(_, node)| node.role() == accesskit::Role::TextRun)
                .filter(|(_, node)| node.value() != Some("Second line"))
                .filter_map(|(id, _)| Some((*id, resolved(tree, *id)?)))
                .collect();
            runs.sort_by_key(|(id, _)| id.0);
            runs
        };
        update(&mut adapter, &ui, &mut tree);
        let first = runs(&tree);
        assert!(first.len() > 2, "a wrapped paragraph's runs");
        let shaped = SHAPED.with(|s| s.get());
        offset.set(30.);
        ui.prepare_frame();
        // (A geometry update: the pacer's, as `update` always is.)
        let sent = update(&mut adapter, &ui, &mut tree);
        assert_eq!(SHAPED.with(|s| s.get()), shaped, "nothing shaped again");
        assert!(
            sent <= 2,
            "a scroll sends its view's place, not its runs: {sent}"
        );
        #[cfg(debug_assertions)]
        assert!(
            adapter.looked_at_changes,
            "a scroll looks only at what it moved"
        );
        let second = runs(&tree);
        assert_eq!(second.len(), first.len(), "every run went with its text");
        for ((id, was), (moved, now)) in first.iter().zip(&second) {
            assert_eq!(id, moved);
            assert!(
                (was.y0 - now.y0 - 30. * scale).abs() < 0.01,
                "{was:?} to {now:?}"
            );
            assert!((was.x0 - now.x0).abs() < 0.01);
        }
        // Unchanged and unmoved: nothing sent.
        assert_eq!(update(&mut adapter, &ui, &mut tree), 0);
    }

    #[test]
    fn a_selection_across_labels_is_the_regions_and_assistive_technology_can_set_it() {
        let mut ui = Ui::new(400., 200.);
        let view = ui.mount(
            column()
                .w(300.)
                .selectable(true)
                .children([text("Hello world"), text("Second line")]),
        );
        ui.prepare_frame();
        let root = view.node();
        let labels: Vec<_> = ui.scene.borrow().children(root).to_vec();
        let at = |node, offset| TextPoint { node, offset };
        assert!(ui.select_text(at(labels[0], 6), at(labels[1], 3)));
        let mut adapter = AccessibilityTree::new();
        let update = adapter.update(
            &ui.scene.borrow(),
            &ui.semantics.borrow(),
            Some(root),
            "Test",
            1.,
        );
        let native = adapter.ids[&root];
        let node = &update.nodes.iter().find(|(id, _)| *id == native).unwrap().1;
        assert!(node.supports_action(Action::SetTextSelection));
        let selection = *node
            .text_selection()
            .expect("the region carries the selection");
        assert_eq!(
            adapter.resolve_document_selection(&selection),
            Some(((labels[0], 6), (labels[1], 3)))
        );
        let tree = accesskit_consumer::Tree::new(update, true);
        let region = tree.state().focus().unwrap();
        // What the platform adapters key their text interfaces on (UIA's
        // TextPattern, NSAccessibility's text ranges): a document's.
        assert_eq!(region.role(), accesskit::Role::Document);
        assert!(region.supports_text_ranges(), "platform text APIs see it");
        assert_eq!(
            region.document_range().text(),
            "Hello world\nSecond line\n",
            "each label a block"
        );
        let text = region.text_selection().unwrap().text();
        assert!(
            text.starts_with("world") && text.ends_with("Sec"),
            "{text:?}"
        );
        // Backwards, as assistive technology asks.
        let reversed = accesskit::TextSelection {
            anchor: selection.focus,
            focus: selection.anchor,
        };
        let (anchor, focus) = adapter.resolve_document_selection(&reversed).unwrap();
        assert!(ui.select_accessible_text(anchor, focus));
        assert_eq!(
            ui.text_selection(),
            Some((at(labels[1], 3), at(labels[0], 6)))
        );
        assert_eq!(ui.selected_text(), "world\nSec");
        ui.clear_text_selection();
        assert_eq!(
            ui.semantics.borrow().get(root).unwrap().document_selection,
            None
        );
    }
}

#[cfg(test)]
mod block_break_tests {
    use super::*;
    use zgx::{compose::prelude::*, selection::TextPoint, widgets::Ui};

    #[test]
    fn a_selectable_regions_labels_are_paragraphs_to_assistive_technology() {
        let mut ui = Ui::new(400., 200.);
        let view = ui.mount(
            column().w(300.).children([
                column()
                    .selectable(true)
                    .children([text("Hello world"), text("Second line")]),
                text("Plain"),
            ]),
        );
        ui.prepare_frame();
        let region = ui.scene.borrow().children(view.node())[0];
        let labels: Vec<_> = ui.scene.borrow().children(region).to_vec();
        let at = |node, offset| TextPoint { node, offset };
        // To the first label's end: its text, not its break.
        assert!(ui.select_text(at(labels[0], 6), at(labels[0], 11)));
        let mut adapter = AccessibilityTree::new();
        let update = adapter.update(
            &ui.scene.borrow(),
            &ui.semantics.borrow(),
            Some(region),
            "Test",
            1.,
        );
        let tree = accesskit_consumer::Tree::new(update, true);
        let document = tree.state().focus().unwrap();
        let line = |index| document.line_range_from_index(index).unwrap().text();
        assert_eq!(line(0), "Hello world\n");
        assert_eq!(line(1), "Second line\n");
        assert_eq!(document.text_selection().unwrap().text(), "world");
        // And where it shows: one box, on the first label's line, right of
        // its start.
        let boxes = document.text_selection().unwrap().bounding_boxes();
        let first = ui.scene.borrow().bounds(labels[0]);
        assert_eq!(boxes.len(), 1, "{boxes:?}");
        assert!(
            boxes[0].x0 > first.x as f64 && boxes[0].x1 > boxes[0].x0,
            "{boxes:?}"
        );
        assert!(
            boxes[0].y0 >= first.y as f64 - 0.5,
            "{boxes:?} in {first:?}"
        );
        let selection = document.text_selection().unwrap().to_text_selection();
        assert_eq!(
            adapter.resolve_document_selection(&selection),
            Some(((labels[0], 6), (labels[0], 11)))
        );
        // A word's move crosses the break to the next paragraph's first.
        let mut word = document.text_selection().unwrap();
        let next = word.end().forward_to_word_start();
        word.set_start(next);
        word.set_end(next.forward_to_word_end());
        assert_eq!(word.text().trim_end(), "Second");
        // After a block's break is its end, as assistive technology sets it.
        let after_break = accesskit::TextSelection {
            anchor: selection.anchor,
            focus: accesskit::TextPosition {
                node: adapter.text_runs[&labels[0]][0],
                character_index: 12,
            },
        };
        assert_eq!(
            adapter.resolve_document_selection(&after_break),
            Some(((labels[0], 6), (labels[0], 11)))
        );
        // A label outside one stays as it was.
        let plain = ui.scene.borrow().children(view.node())[1];
        let run = adapter.text_runs[&plain][0];
        assert_eq!(adapter.cache[&run].value(), Some("Plain"));
    }
}

#[cfg(test)]
mod document_role_tests {
    use super::*;
    use zgx::{compose::prelude::*, semantics::Role, widgets::Ui};

    #[test]
    fn a_selectable_region_is_a_document_unless_it_has_a_role_of_its_own() {
        let mut ui = Ui::new(400., 300.);
        let offset = ui.signal(0.);
        let view = ui.mount(
            column()
                .id("page")
                .selectable(true)
                .child(text("Page"))
                .child(
                    scroll(offset)
                        .id("pane")
                        .w(200.)
                        .h(60.)
                        .selectable(true)
                        .child(text("Pane")),
                ),
        );
        ui.prepare_frame();
        let role = |id: &str| {
            let node = view.find(id).unwrap();
            ui.semantics.borrow().get(node).map(|n| n.role)
        };
        assert_eq!(role("page"), Some(Role::Document));
        assert_eq!(
            role("pane"),
            Some(Role::ScrollView),
            "a scroll view stays one"
        );
        // The window stays the tree's root, the document inside it.
        let mut adapter = AccessibilityTree::new();
        let update = adapter.update(&ui.scene.borrow(), &ui.semantics.borrow(), None, "Test", 1.);
        let tree = accesskit_consumer::Tree::new(update, true);
        let root = tree.state().root();
        assert_eq!(root.role(), accesskit::Role::Window);
        assert!(
            root.children()
                .any(|child| child.role() == accesskit::Role::Document)
        );
    }
}

/// AT-SPI's bus connection (zbus) runs blocking calls on `blocking`'s pool.
#[cfg(all(test, target_os = "linux"))]
mod idle_pool_tests {
    /// Threads of this process whose name starts with `prefix`.
    fn threads(prefix: &str) -> usize {
        std::fs::read_dir("/proc/self/task")
            .unwrap()
            .filter_map(|task| std::fs::read_to_string(task.ok()?.path().join("comm")).ok())
            .filter(|name| name.starts_with(prefix))
            .count()
    }

    #[test]
    fn the_bus_pool_thread_ends_when_idle() {
        // An idle window has no thread waking to look for work.
        block_on(blocking::unblock(|| ()));
        let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while threads("blocking-") > 0 {
            assert!(
                std::time::Instant::now() < until,
                "an idle pool thread stayed, waking twice a second"
            );
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }

    fn block_on<T>(future: impl std::future::Future<Output = T>) -> T {
        let waker = std::task::Waker::noop();
        let mut cx = std::task::Context::from_waker(waker);
        let mut future = std::pin::pin!(future);
        loop {
            if let std::task::Poll::Ready(value) = future.as_mut().poll(&mut cx) {
                return value;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }
}

#[cfg(test)]
mod vocabulary_tests {
    use super::*;
    use zgx::{compose::prelude::*, semantics::Live, widgets::Ui};

    /// Every projected node, after a frame.
    /// A frame and an update, as a window's host does them. In a debug build
    /// each update of what changed is checked against a whole walk
    /// (`assert_same_as`), so every step here says a client hears the same.
    fn frame(ui: &mut Ui, tree: &mut AccessibilityTree, focused: Option<NodeId>) -> TreeUpdate {
        ui.prepare_frame();
        ui.scene.borrow_mut().flush();
        tree.note_flush(&ui.scene.borrow());
        tree.update(
            &ui.scene.borrow(),
            &ui.semantics.borrow(),
            focused,
            "Test",
            1.,
        )
    }
    fn frame_names(ui: &mut Ui, tree: &mut AccessibilityTree, focused: Option<NodeId>) {
        ui.prepare_frame();
        ui.scene.borrow_mut().flush();
        tree.note_flush(&ui.scene.borrow());
        tree.update_names(
            &ui.scene.borrow(),
            &ui.semantics.borrow(),
            focused,
            "Test",
            1.,
        );
    }
    /// Where a client places `id` (`accesskit_consumer::Node::bounding_box`):
    /// its bounds as sent, moved by its own and its ancestors' transforms.
    fn placed(tree: &accesskit_consumer::Tree, id: AccessibleId) -> Option<accesskit::Rect> {
        tree.state()
            .node_by_tree_local_id(id, TreeId::ROOT)?
            .bounding_box()
    }

    /// The faces generic text is drawn in become known as the process's
    /// first fonts load, perhaps after a window's first update (another
    /// window's renderer, a test on another thread): each label is told its
    /// face's name again, though nothing in its scene changed.
    #[test]
    fn a_label_is_told_its_face_again_once_fonts_load() {
        let mut ui = Ui::new(400., 300.);
        ui.mount(column().child(text("Hello")));
        let mut adapter = AccessibilityTree::new();
        // The label's: its runs inherit it.
        let family = |update: &TreeUpdate| {
            update
                .nodes
                .iter()
                .find(|(_, node)| node.role() == accesskit::Role::Label)
                .and_then(|(_, node)| node.font_family().map(str::to_owned))
        };
        let sans =
            |families| family_name(&zgx::text_layout::FontFamily::SansSerif, families).to_owned();
        let first = frame(&mut ui, &mut adapter, None);
        assert_eq!(family(&first), Some(sans(drawn_families())));
        let loaded: &'static [Option<String>; 3] =
            Box::leak(Box::new([Some("Loaded Sans".into()), None, None]));
        DRAWN_FAMILIES.with(|families| families.set(loaded));
        let update = frame(&mut ui, &mut adapter, None);
        DRAWN_FAMILIES.with(|families| families.set(&UNKNOWN_FAMILIES));
        assert_eq!(family(&update).as_deref(), Some("Loaded Sans"));
    }

    /// A long list scrolled, and a list scrolled inside it: each scroll sends
    /// its view (its offset as the view's transform) and what comes near,
    /// looking at no node but what it moved, and a client places every node
    /// in reach where it shows, as a whole walk would have it.
    #[test]
    fn a_scroll_sends_its_view_alone_and_a_client_places_every_node_where_it_shows() {
        let mut ui = Ui::new(400., 300.);
        let outer = ui.signal(0_f32);
        let inner = ui.signal(0_f32);
        let rows: Vec<String> = (0..200).map(|i| format!("row {i}")).collect();
        let nested: Vec<String> = (0..60).map(|i| format!("nested {i}")).collect();
        ui.mount(
            scroll(outer.clone()).w_full().h_full().child(
                column()
                    .w_full()
                    .children(rows.iter().take(20).map(|row| text(row.as_str())))
                    .child(
                        scroll(inner.clone()).w(300.).h(120.).child(
                            column()
                                .w_full()
                                .children(nested.iter().map(|row| text(row.as_str()))),
                        ),
                    )
                    .children(rows.iter().skip(20).map(|row| text(row.as_str()))),
            ),
        );
        let mut adapter = AccessibilityTree::new();
        let first = frame(&mut ui, &mut adapter, None);
        let mut client = accesskit_consumer::Tree::new(first, true);
        let check = |ui: &mut Ui,
                     adapter: &mut AccessibilityTree,
                     client: &mut accesskit_consumer::Tree,
                     what: &str| {
            let update = frame(ui, adapter, None);
            let sent = update.nodes.len();
            client.update_and_process_changes(update, &mut NoChanges);
            let scene = ui.scene.borrow();
            let window = scene.bounds(scene.root());
            let mut near = 0;
            for (node, native) in &adapter.ids {
                if *node == scene.root() {
                    continue;
                }
                let r = scene.hit_bounds(*node);
                // In reach of the window (a screen either way): placed where
                // it shows. Further, its box may be as last sent.
                if r.y + r.height < -window.height || r.y > window.height * 2. {
                    continue;
                }
                let at = placed(client, *native).expect("bounds");
                assert!(
                    (at.x0 - r.x as f64).abs() < 0.01
                        && (at.y0 - r.y as f64).abs() < 0.01
                        && (at.x1 - (r.x + r.width) as f64).abs() < 0.01
                        && (at.y1 - (r.y + r.height) as f64).abs() < 0.01,
                    "{what}: {node:?} placed at {at:?}, shows at {r:?}"
                );
                near += 1;
            }
            assert!(near > 5, "{what}: rows in reach");
            sent
        };
        // A frame's step sends the view and a row or two coming near; a jump,
        // the rows it brings near (a label and its run each), never the tree
        // (over 500 nodes here).
        for (what, by, step, most) in [
            ("outer down", &outer, 37., 12),
            ("outer further", &outer, 410., 60),
            ("inner down", &inner, 23., 12),
            ("inner further", &inner, 300., 60),
            ("outer back", &outer, -300., 60),
            ("inner back", &inner, -250., 60),
        ] {
            by.update(|o| *o += step);
            let sent = check(&mut ui, &mut adapter, &mut client, what);
            #[cfg(debug_assertions)]
            assert!(
                adapter.looked_at_changes,
                "{what}: looked only at what moved"
            );
            assert!(sent <= most, "{what}: sent {sent} nodes, at most {most}");
        }
        // Resting: nothing sent.
        assert_eq!(check(&mut ui, &mut adapter, &mut client, "at rest"), 0);
    }

    struct NoChanges;
    impl accesskit_consumer::TreeChangeHandler for NoChanges {
        fn node_added(&mut self, _: &accesskit_consumer::Node) {}
        fn node_updated(&mut self, _: &accesskit_consumer::Node, _: &accesskit_consumer::Node) {}
        fn focus_moved(
            &mut self,
            _: Option<&accesskit_consumer::Node>,
            _: Option<&accesskit_consumer::Node>,
        ) {
        }
        fn node_removed(&mut self, _: &accesskit_consumer::Node) {}
    }

    /// An update looks only at what changed, and a client hears just what a
    /// whole walk would tell it, whatever changes: text, places, rows, what's
    /// shown, what a node is, the focus.
    #[test]
    fn an_update_of_what_changed_says_what_a_whole_walk_says() {
        let mut ui = Ui::new(400., 600.);
        ui.set_assistive_technology(true);
        let words = ui.signal(String::from("Words"));
        let count = ui.signal(3_usize);
        let shown = ui.signal(true);
        let opacity = ui.signal(1_f32);
        let height = ui.signal(20_f32);
        let (read_words, read_count, read_shown, read_opacity, read_height) = (
            words.clone(),
            count.clone(),
            shown.clone(),
            opacity.clone(),
            height.clone(),
        );
        ui.mount(
            column()
                .child(div().reactive_style(move || Styles::new().h(read_height.get())))
                .child(text_signal(move || read_words.get()))
                .child(button().child(text("Go")))
                .child(column().role(Role::List).child(keyed(
                    move || (0..read_count.get()).collect(),
                    |i: usize, _| row().role(Role::ListItem).child(text(format!("Item {i}"))),
                )))
                .child(
                    column()
                        .reactive_style(move || Styles::new().opacity(read_opacity.get()))
                        .child(text("Faded")),
                )
                .child(zgx::compose::switch(
                    move || read_shown.get(),
                    |shown, _| match shown {
                        true => text("Shown"),
                        false => div(),
                    },
                )),
        );
        let mut tree = AccessibilityTree::new();
        let first = frame(&mut ui, &mut tree, None);
        assert!(first.nodes.len() > 5, "a first update says all of it");
        frame(&mut ui, &mut tree, None);
        // Text alone: that node, and the walk isn't made.
        words.set("Words and more".into());
        let update = frame(&mut ui, &mut tree, None);
        #[cfg(debug_assertions)]
        assert!(tree.looked_at_changes, "text alone needs no walk");
        assert!(
            update.nodes.len() < first.nodes.len() / 2,
            "{} of {} nodes for one text",
            update.nodes.len(),
            first.nodes.len()
        );
        // Text saying nothing leaves the tree, and comes back.
        words.set(String::new());
        frame(&mut ui, &mut tree, None);
        words.set("Back".into());
        frame(&mut ui, &mut tree, None);
        // Everything below moves.
        height.set(60.);
        frame(&mut ui, &mut tree, None);
        // Names alone leave the move due, then a whole update sends it.
        height.set(90.);
        words.set("Again".into());
        frame_names(&mut ui, &mut tree, None);
        frame(&mut ui, &mut tree, None);
        // Rows come and go, and those left are counted again.
        count.set(5);
        frame(&mut ui, &mut tree, None);
        count.set(2);
        frame(&mut ui, &mut tree, None);
        // Fading out and in, and what's shown changing.
        opacity.set(0.);
        frame(&mut ui, &mut tree, None);
        opacity.set(1.);
        frame(&mut ui, &mut tree, None);
        shown.set(false);
        frame(&mut ui, &mut tree, None);
        shown.set(true);
        frame(&mut ui, &mut tree, None);
        // What a node is, and being disabled, which its subtree reads.
        let some = {
            let semantics = ui.semantics.borrow();
            semantics
                .iter()
                .map(|(id, _)| id)
                .max_by_key(|id| id.number())
                .expect("nodes")
        };
        ui.semantics
            .borrow_mut()
            .update(some, |node| node.disabled = true);
        frame(&mut ui, &mut tree, None);
        ui.semantics
            .borrow_mut()
            .update(some, |node| node.disabled = false);
        frame(&mut ui, &mut tree, None);
        // The focus coming and going, the node changing as it has it.
        frame(&mut ui, &mut tree, Some(some));
        ui.semantics
            .borrow_mut()
            .update(some, |node| node.label = "Named".into());
        frame(&mut ui, &mut tree, Some(some));
        frame(&mut ui, &mut tree, None);
        // Focused, it goes with names alone though it moved, where others wait.
        height.set(120.);
        frame_names(&mut ui, &mut tree, Some(some));
        frame(&mut ui, &mut tree, Some(some));
        frame(&mut ui, &mut tree, None);
        // A window at a new scale.
        ui.prepare_frame();
        ui.scene.borrow_mut().flush();
        tree.note_flush(&ui.scene.borrow());
        tree.update(&ui.scene.borrow(), &ui.semantics.borrow(), None, "Test", 2.);
        // Nothing changed: nothing to look at or say but the window.
        frame(&mut ui, &mut tree, None);
    }
    /// Without flushes heard (a caller that hears none), every update walks.
    #[test]
    #[cfg(debug_assertions)]
    fn with_no_flush_heard_an_update_walks_the_scene() {
        let mut ui = Ui::new(400., 300.);
        let words = ui.signal(String::from("Words"));
        let read = words.clone();
        ui.mount(column().child(text_signal(move || read.get())));
        ui.prepare_frame();
        let mut tree = AccessibilityTree::new();
        tree.update(&ui.scene.borrow(), &ui.semantics.borrow(), None, "Test", 1.);
        words.set("More".into());
        ui.prepare_frame();
        tree.update(&ui.scene.borrow(), &ui.semantics.borrow(), None, "Test", 1.);
        assert!(!tree.looked_at_changes);
    }
    fn project(ui: &mut Ui) -> Vec<Node> {
        ui.prepare_frame();
        eprintln!("rev {}", ui.scene.borrow().language_revision());
        let mut adapter = AccessibilityTree::new();
        adapter
            .update(&ui.scene.borrow(), &ui.semantics.borrow(), None, "Test", 1.)
            .nodes
            .into_iter()
            .map(|(_, node)| node)
            .collect()
    }
    fn find(nodes: &[Node], role: accesskit::Role) -> Vec<&Node> {
        nodes.iter().filter(|n| n.role() == role).collect()
    }

    /// A list's items say where they are in it ("2 of 3"), as a browser's
    /// `<li>` does, where the app doesn't say so itself; and again when an
    /// item joins. Markers hidden from assistive technology say nothing.
    #[test]
    fn list_items_say_where_they_are_in_their_list() {
        let mut ui = Ui::new(400., 300.);
        let count = ui.signal(3_usize);
        let read = count.clone();
        ui.mount(column().role(Role::List).child(keyed(
            move || (0..read.get()).collect(),
            |i: usize, _| {
                row()
                    .role(Role::ListItem)
                    .child(text("•").accessible_hidden())
                    .child(text(format!("Item {i}")))
            },
        )));
        let mut adapter = AccessibilityTree::new();
        let mut items = |ui: &mut Ui| {
            ui.prepare_frame();
            let nodes: Vec<Node> = adapter
                .update(&ui.scene.borrow(), &ui.semantics.borrow(), None, "Test", 1.)
                .nodes
                .into_iter()
                .map(|(_, node)| node)
                .collect();
            nodes
                .iter()
                .filter(|n| n.role() == accesskit::Role::ListItem)
                .map(|n| (n.position_in_set(), n.size_of_set()))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            items(&mut ui),
            [(Some(0), Some(3)), (Some(1), Some(3)), (Some(2), Some(3))]
        );
        count.set(4);
        let after = items(&mut ui);
        assert!(after.contains(&(Some(0), Some(4))), "{after:?}");
        assert!(after.contains(&(Some(3), Some(4))), "{after:?}");
    }

    /// A select's open menu is the platform's own list of options off macOS,
    /// as a Win32 and a WPF combo box's drop-down list of ListItems is, its
    /// chosen option selected rather than checked; on macOS a menu, as an
    /// NSPopUpButton's.
    #[test]
    fn a_selects_open_menu_is_a_list_of_options_off_macos() {
        use zgx_components::{SelectOption, select};
        let mut ui = Ui::new(400., 300.);
        let value = ui.signal("b".to_owned());
        let options = vec![
            SelectOption::new("a", "Apple"),
            SelectOption::new("b", "Banana"),
        ];
        ui.mount(column().child(select("Fruit", value, options, "Choose")));
        ui.prepare_frame();
        let trigger = {
            let scene = ui.scene.borrow();
            let semantics = ui.semantics.borrow();
            let mut pending = vec![scene.root()];
            let mut found = None;
            while let Some(node) = pending.pop() {
                if semantics
                    .get(node)
                    .is_some_and(|s| s.role == Role::ComboBox)
                {
                    found = Some(node);
                }
                pending.extend(scene.children(node).iter().copied());
            }
            found.expect("the select")
        };
        ui.input
            .dispatch_to(&ui.scene, trigger, zgx::input::InputEvent::Activate);
        let nodes = project(&mut ui);
        let options: Vec<_> = nodes
            .iter()
            .filter(|n| {
                matches!(
                    n.role(),
                    accesskit::Role::ListBoxOption | accesskit::Role::MenuItemRadio
                )
            })
            .map(|n| {
                (
                    n.role(),
                    n.label().map(str::to_owned),
                    n.is_selected(),
                    n.toggled(),
                )
            })
            .collect();
        let banana = options
            .iter()
            .find(|(_, label, ..)| label.as_deref() == Some("Banana"))
            .unwrap_or_else(|| panic!("open: {options:?}"));
        if cfg!(target_os = "macos") {
            assert_eq!(banana.0, accesskit::Role::MenuItemRadio);
            assert_eq!(banana.3, Some(accesskit::Toggled::True));
            assert!(find(&nodes, accesskit::Role::ListBox).is_empty());
        } else {
            assert_eq!(options.len(), 2, "{options:?}");
            assert_eq!(banana.0, accesskit::Role::ListBoxOption);
            assert_eq!((banana.2, banana.3), (Some(true), None));
            assert_eq!(options.iter().filter(|o| o.2 == Some(false)).count(), 1);
            assert_eq!(find(&nodes, accesskit::Role::ListBox).len(), 1);
        }
    }

    /// A menu bar's items and a menu's say where they are in it ("1 of 2"),
    /// as Win32's menus do; a separator isn't one of them.
    #[test]
    fn menu_items_say_where_they_are_in_their_menu() {
        let mut ui = Ui::new(400., 300.);
        ui.mount(
            column()
                .child(
                    row()
                        .role(Role::MenuBar)
                        .child(button().role(Role::MenuItem).child("File"))
                        .child(button().role(Role::MenuItem).child("Edit")),
                )
                .child(
                    column()
                        .role(Role::Menu)
                        .child(button().role(Role::MenuItem).child("Undo"))
                        .child(row().h(1.))
                        .child(button().role(Role::MenuItem).child("Redo")),
                ),
        );
        let nodes = project(&mut ui);
        assert_eq!(find(&nodes, accesskit::Role::MenuBar).len(), 1);
        let places: Vec<_> = find(&nodes, accesskit::Role::MenuItem)
            .iter()
            .map(|n| {
                (
                    n.label().map(str::to_owned),
                    n.position_in_set(),
                    n.size_of_set(),
                )
            })
            .collect();
        let at = |label: &str| {
            places
                .iter()
                .find(|(l, ..)| l.as_deref() == Some(label))
                .map(|(_, position, size)| (*position, *size))
        };
        assert_eq!(at("File"), Some((Some(0), Some(2))), "{places:?}");
        assert_eq!(at("Edit"), Some((Some(1), Some(2))), "{places:?}");
        assert_eq!(at("Undo"), Some((Some(0), Some(2))), "{places:?}");
        assert_eq!(at("Redo"), Some((Some(1), Some(2))), "{places:?}");
    }

    #[test]
    fn headings_say_their_level_and_are_named_by_their_text() {
        let mut ui = Ui::new(400., 300.);
        ui.mount(
            column()
                .child(text("Inbox").heading(1))
                .child(text("Today").heading(2))
                .child(text("A paragraph")),
        );
        let nodes = project(&mut ui);
        let headings = find(&nodes, accesskit::Role::Heading);
        assert_eq!(headings.len(), 2);
        assert_eq!(headings[0].level(), Some(1));
        assert_eq!(headings[0].label(), Some("Inbox"));
        assert_eq!(headings[1].level(), Some(2));
        assert_eq!(find(&nodes, accesskit::Role::Label).len(), 1);
    }

    /// A heading reads as text, as a browser's does: AccessKit's text
    /// ranges over its runs, which every adapter reads (AT-SPI's Text,
    /// macOS's characters and strings, UIA's TextPattern), not its name
    /// alone.
    #[test]
    fn a_heading_reads_as_text_to_every_platform() {
        let mut ui = Ui::new(400., 300.);
        ui.mount(column().child(text("Inbox").heading(1)));
        ui.prepare_frame();
        let mut adapter = AccessibilityTree::new();
        let update = adapter.update(&ui.scene.borrow(), &ui.semantics.borrow(), None, "T", 1.);
        let tree = accesskit_consumer::Tree::new(update, true);
        fn heading<'a>(node: accesskit_consumer::Node<'a>) -> Option<accesskit_consumer::Node<'a>> {
            if node.role() == accesskit::Role::Heading {
                return Some(node);
            }
            node.children().find_map(heading)
        }
        let heading = heading(tree.state().root()).expect("a heading");
        assert!(heading.supports_text_ranges());
        assert_eq!(heading.document_range().text(), "Inbox");
    }

    #[test]
    fn a_heading_holding_text_is_named_by_it_and_reads_it_once() {
        // As markdown's headings are built: a box of styled runs.
        let mut ui = Ui::new(400., 300.);
        ui.mount(
            column()
                .selectable(true)
                .child(row().heading(2).child(text("Notes")))
                .child(text("Body")),
        );
        let nodes = project(&mut ui);
        let heading = find(&nodes, accesskit::Role::Heading)[0];
        assert_eq!(heading.label(), Some("Notes"));
        assert_eq!(heading.value(), None);
        assert_eq!(heading.level(), Some(2));
        // Its text is its child's, once: one run says "Notes".
        let runs = nodes
            .iter()
            .filter(|n| n.role() == accesskit::Role::TextRun && n.value() == Some("Notes\n"))
            .count();
        assert_eq!(runs, 1);
    }

    #[test]
    fn options_follow_their_selection_and_click() {
        let mut ui = Ui::new(400., 300.);
        let chosen = ui.signal(0_usize);
        let option = |i: usize| {
            let read = chosen.clone();
            let write = chosen.clone();
            row()
                .role(Role::ListBoxOption)
                .selected_when(move || read.get() == i)
                .on_click(move || {
                    write.set(i);
                })
                .child(text(format!("Mailbox {i}")))
        };
        ui.mount(
            column()
                .role(Role::ListBox)
                .accessible_label("Mailboxes")
                .child(option(0))
                .child(option(1)),
        );
        let nodes = project(&mut ui);
        let options = find(&nodes, accesskit::Role::ListBoxOption);
        assert_eq!(options.len(), 2);
        assert_eq!(options[0].is_selected(), Some(true));
        assert_eq!(options[1].is_selected(), Some(false));
        assert_eq!(options[1].label(), Some("Mailbox 1"));
        assert!(options[1].supports_action(Action::Click));
        assert_eq!(
            find(&nodes, accesskit::Role::ListBox)[0].label(),
            Some("Mailboxes")
        );
        chosen.set(1);
        let nodes = project(&mut ui);
        let options = find(&nodes, accesskit::Role::ListBoxOption);
        assert_eq!(options[0].is_selected(), Some(false));
        assert_eq!(options[1].is_selected(), Some(true));
    }

    #[test]
    fn live_regions_descriptions_and_hidden_decoration() {
        let mut ui = Ui::new(400., 300.);
        ui.mount(
            column()
                .child(text("3 new messages").live(Live::Polite))
                .child(text("Saved").role(Role::Status))
                .child(
                    button()
                        .accessible_description("Moves it out of the inbox")
                        .child(text("Archive")),
                )
                .child(
                    row()
                        .accessible_hidden()
                        .child(text("●"))
                        .child(text("decor")),
                )
                .child(
                    button()
                        .child(text("●").accessible_hidden())
                        .child(text(""))
                        .child(text("Unread")),
                ),
        );
        let nodes = project(&mut ui);
        let live: Vec<_> = nodes.iter().filter_map(|n| n.live()).collect();
        assert_eq!(live, [accesskit::Live::Polite, accesskit::Live::Polite]);
        let button = find(&nodes, accesskit::Role::Button)[0];
        assert_eq!(button.description(), Some("Moves it out of the inbox"));
        let texts: Vec<_> = find(&nodes, accesskit::Role::Label)
            .iter()
            .filter_map(|n| n.value())
            .collect();
        assert!(!texts.contains(&"●"), "{texts:?}");
        assert!(!texts.contains(&"decor"), "{texts:?}");
        // A name made from text leaves out what is hidden, and empty text.
        let names: Vec<_> = find(&nodes, accesskit::Role::Button)
            .iter()
            .filter_map(|n| n.label())
            .collect();
        assert_eq!(names, ["Archive", "Unread"]);
    }

    #[test]
    fn a_label_gone_from_the_scene_takes_its_runs_place_with_it() {
        let mut ui = Ui::new(400., 300.);
        ui.set_assistive_technology(true);
        let count = ui.signal(2_usize);
        let read = count.clone();
        ui.mount(column().child(keyed(
            move || (0..read.get()).collect(),
            |i: usize, _| text(format!("Row {i}")),
        )));
        let mut tree = AccessibilityTree::new();
        let project = |ui: &mut Ui, tree: &mut AccessibilityTree| {
            ui.prepare_frame();
            tree.update(&ui.scene.borrow(), &ui.semantics.borrow(), None, "Test", 1.);
        };
        project(&mut ui, &mut tree);
        assert!(!tree.run_boxes.is_empty(), "their runs' place is kept");
        count.set(0);
        project(&mut ui, &mut tree);
        assert!(tree.run_boxes.is_empty(), "and goes with it");
    }

    /// A names-only update (`update_names`) sends the node whose name
    /// changed and leaves one that only moved as it was sent; the next full
    /// update (`update`) sends where it went.
    #[test]
    fn a_names_only_update_sends_the_renamed_and_leaves_the_moved_for_later() {
        let mut ui = Ui::new(400., 300.);
        ui.set_assistive_technology(true);
        let name = ui.signal("One".to_string());
        let gap = ui.signal(0_f32);
        let (read_name, read_gap) = (name.clone(), gap.clone());
        ui.mount(
            column()
                .child(
                    button()
                        .accessible_label_when(move || read_name.get())
                        .child(text("x")),
                )
                .child(div().reactive_style(move || Styles::new().h(read_gap.get())))
                .child(button().accessible_label("Still").child(text("y"))),
        );
        let mut tree = AccessibilityTree::new();
        let frame = |ui: &mut Ui| ui.prepare_frame();
        frame(&mut ui);
        let first = tree.update(&ui.scene.borrow(), &ui.semantics.borrow(), None, "Test", 1.);
        let still_box = |nodes: &[(accesskit::NodeId, Node)]| {
            nodes
                .iter()
                .find(|(_, n)| n.label() == Some("Still"))
                .and_then(|(_, n)| n.bounds())
        };
        let was = still_box(&first.nodes).expect("sent first");
        // The first renamed, the second moved down.
        name.set("Two".to_string());
        gap.set(40.);
        frame(&mut ui);
        let names = tree.update_names(&ui.scene.borrow(), &ui.semantics.borrow(), None, "Test", 1.);
        assert!(
            names.nodes.iter().any(|(_, n)| n.label() == Some("Two")),
            "the new name goes"
        );
        assert_eq!(still_box(&names.nodes), None, "the moved node waits");
        let full = tree.update(&ui.scene.borrow(), &ui.semantics.borrow(), None, "Test", 1.);
        let now = still_box(&full.nodes).expect("then it goes");
        assert!(now.y0 > was.y0, "where it went: {was:?} then {now:?}");
    }

    /// With a screen reader (`screen_reader()` true: VoiceOver or Switch
    /// Control on macOS, Narrator, NVDA or JAWS on Windows), a name changing
    /// frame after frame goes out on each frame it changes, never held for
    /// the pacer: what it speaks is never late.
    #[test]
    fn a_screen_reader_hears_each_name_on_the_frame_it_changes() {
        use super::{GEOMETRY_EVERY, GeometryPacer, urgent};
        let mut ui = Ui::new(400., 300.);
        ui.set_assistive_technology(true);
        let name = ui.signal("Name 0".to_string());
        let read = name.clone();
        ui.mount(
            column().child(
                button()
                    .accessible_label_when(move || read.get())
                    .child(text("x")),
            ),
        );
        let label = |nodes: &[Node]| {
            find(nodes, accesskit::Role::Button)[0]
                .label()
                .map(str::to_owned)
        };
        let start = std::time::Instant::now();
        let mut pacer = GeometryPacer::default();
        assert!(pacer.update_now(start, true, true), "the first tree");
        assert_eq!(label(&project(&mut ui)).as_deref(), Some("Name 0"));
        // A frame apart, well inside the pacer's interval each time.
        let frame = GEOMETRY_EVERY / 12;
        for n in 1..=6 {
            name.set(format!("Name {n}"));
            let at = start + frame * n;
            let now = urgent(false, false, true, || true);
            assert!(now, "a name change is urgent to a screen reader");
            assert!(pacer.update_now(at, now, true), "sent on frame {n}");
            assert_eq!(
                label(&project(&mut ui)).as_deref(),
                Some(format!("Name {n}").as_str()),
                "the tree on frame {n}"
            );
        }
    }

    #[test]
    fn at_rest_the_tables_give_back_what_a_big_page_took_and_nothing_else() {
        let mut ui = Ui::new(400., 300.);
        ui.set_assistive_technology(true);
        let count = ui.signal(4_000_usize);
        let read = count.clone();
        ui.mount(column().child(keyed(
            move || (0..read.get()).collect(),
            |i: usize, _| text(format!("Row {i}")),
        )));
        let mut tree = AccessibilityTree::new();
        let project = |ui: &mut Ui, tree: &mut AccessibilityTree| {
            ui.prepare_frame();
            tree.update(&ui.scene.borrow(), &ui.semantics.borrow(), None, "Test", 1.)
        };
        project(&mut ui, &mut tree);
        let big = tree.cache.capacity();
        count.set(2);
        project(&mut ui, &mut tree);
        assert!(tree.cache.capacity() >= big, "a table only grows by itself");
        tree.rest();
        assert!(tree.cache.capacity() < big / 8);
        // What it knows stays: nothing has changed, so nothing goes out again.
        let same = project(&mut ui, &mut tree);
        assert!(same.nodes.is_empty(), "{:?}", same.nodes.len());
    }

    #[test]
    fn a_client_that_is_no_screen_reader_hears_a_name_late_but_right() {
        use super::{GEOMETRY_EVERY, GeometryPacer, urgent};
        let mut ui = Ui::new(400., 300.);
        ui.set_assistive_technology(true);
        let name = ui.signal("One".to_string());
        let read = name.clone();
        ui.mount(
            column().child(
                button()
                    .accessible_label_when(move || read.get())
                    .child(text("x")),
            ),
        );
        let label = |nodes: &[Node]| {
            find(nodes, accesskit::Role::Button)[0]
                .label()
                .map(str::to_owned)
        };
        let start = std::time::Instant::now();
        let mut pacer = GeometryPacer::default();
        assert!(pacer.update_now(start, true, true), "the first tree");
        assert_eq!(label(&project(&mut ui)).as_deref(), Some("One"));
        // With no screen reader, the new name waits its turn; with one, it
        // would go at once.
        name.set("Two".to_string());
        let soon = start + GEOMETRY_EVERY / 2;
        assert!(urgent(false, false, true, || true));
        let now = urgent(false, false, true, || false);
        assert!(!pacer.update_now(soon, now, true));
        let due = pacer.deadline().expect("held for its deadline");
        assert!(due <= start + GEOMETRY_EVERY);
        // Nothing more comes but the wake at the deadline, and it's the
        // tree as it is then.
        assert!(pacer.update_now(due, false, false));
        assert_eq!(label(&project(&mut ui)).as_deref(), Some("Two"));
    }

    #[test]
    fn an_invalid_field_is_flagged_and_says_why() {
        let mut ui = Ui::new(400., 300.);
        ui.set_assistive_technology(true);
        let error = ui.signal(Some("An email is required".to_string()));
        let read = error.clone();
        ui.mount(
            column()
                .child(
                    button()
                        .accessible_description("Your work address")
                        .error_when(move || read.get())
                        .child(text("Email")),
                )
                .child(button().error_when(|| None).child(text("Name"))),
        );
        let nodes = project(&mut ui);
        let buttons = find(&nodes, accesskit::Role::Button);
        assert_eq!(buttons[0].invalid(), Some(accesskit::Invalid::True));
        // The platforms' adapters read no error message: it is said after
        // the description.
        assert_eq!(
            buttons[0].description(),
            Some("Your work address. An email is required")
        );
        assert_eq!(buttons[1].invalid(), None);
        assert_eq!(buttons[1].description(), None);
        error.set(None);
        let nodes = project(&mut ui);
        let buttons = find(&nodes, accesskit::Role::Button);
        assert_eq!(buttons[0].invalid(), None);
        assert_eq!(buttons[0].description(), Some("Your work address"));
    }

    #[test]
    fn a_field_points_at_the_text_showing_its_error() {
        let mut ui = Ui::new(400., 300.);
        ui.set_assistive_technology(true);
        ui.mount(
            column().child(text("Wrong")).child(
                column()
                    .child(
                        button()
                            .error_when(|| Some("Wrong".into()))
                            .child(text("Email")),
                    )
                    .child(text("Wrong")),
            ),
        );
        ui.prepare_frame();
        let nodes = AccessibilityTree::new()
            .update(&ui.scene.borrow(), &ui.semantics.borrow(), None, "Test", 1.)
            .nodes;
        let (_, button) = nodes
            .iter()
            .find(|(_, n)| n.role() == accesskit::Role::Button)
            .unwrap();
        assert_eq!(button.invalid(), Some(accesskit::Invalid::True));
        // The text after it, in what holds it: not the one before.
        let wrong: Vec<_> = nodes
            .iter()
            .filter(|(_, n)| n.role() == accesskit::Role::Label && n.value() == Some("Wrong"))
            .map(|(id, _)| *id)
            .collect();
        assert_eq!(wrong.len(), 2);
        let shown = button.error_message().expect("its error message");
        assert_eq!(shown, wrong[1]);
        assert_eq!(button.described_by(), [shown]);
        // With the repository's adapters, which read the message, it is not
        // said again in the description.
        let said = if cfg!(zgx_accesskit_patched) {
            None
        } else {
            Some("Wrong")
        };
        assert_eq!(button.description(), said);
    }

    #[test]
    fn empty_text_leaves_the_tree_until_it_says_something() {
        let mut ui = Ui::new(400., 300.);
        let count = ui.signal(String::new());
        let read = count.clone();
        ui.mount(
            row()
                .child(text("Inbox"))
                .child(text_signal(move || read.get())),
        );
        let labels = |ui: &mut Ui| -> Vec<String> {
            project(ui)
                .iter()
                .filter(|n| n.role() == accesskit::Role::Label)
                .filter_map(|n| n.value().map(str::to_owned))
                .collect()
        };
        assert_eq!(labels(&mut ui), ["Inbox"]);
        count.set("3".into());
        assert_eq!(labels(&mut ui), ["Inbox", "3"]);
        count.set(String::new());
        assert_eq!(labels(&mut ui), ["Inbox"]);
    }

    #[test]
    fn trees_and_grids_say_they_take_focus() {
        use zgx_components::{GridColumn, GridSource, TreeChildren, TreeItem, data_grid, tree};
        let mut ui = Ui::new(600., 400.);
        let files = |parent: Option<&str>| {
            TreeChildren::Ready(match parent {
                None => vec![TreeItem::leaf("a", "Alpha")],
                Some(_) => Vec::new(),
            })
        };
        let (open, chosen) = (ui.signal(Vec::new()), ui.signal(None));
        let columns = ui.signal(vec![GridColumn::new("name", "Name", 100.)]);
        let (sort, current) = (ui.signal(None), ui.signal(None));
        let source = GridSource::new(|| 3, |r, _| format!("Item {r}"));
        ui.mount(
            row()
                .w(600.)
                .h(300.)
                .child(
                    column()
                        .w(200.)
                        .h_full()
                        .child(tree("Files", files, open, chosen, |_| {})),
                )
                .child(
                    column()
                        .w(200.)
                        .h_full()
                        .child(data_grid("Items", columns, sort, current, source)),
                ),
        );
        let nodes = project(&mut ui);
        // An assistive technology focuses them (AT-SPI's Focusable): their
        // focus then shows on their current item.
        for role in [accesskit::Role::Tree, accesskit::Role::Grid] {
            let found = find(&nodes, role);
            assert_eq!(found.len(), 1, "{role:?}");
            assert!(found[0].supports_action(Action::Focus), "{role:?}");
        }
    }
    /// A tree item's depth (`aria-level`), as a number and followed: a row
    /// whose depth changes in place is told at its new depth, the same node,
    /// in the update of what changed.
    #[test]
    fn a_tree_items_level_follows_its_depth_without_a_rebuild() {
        let mut ui = Ui::new(400., 300.);
        ui.set_assistive_technology(true);
        let depth = ui.signal(1_usize);
        let read = depth.clone();
        ui.mount(
            column()
                .child(
                    row()
                        .role(Role::TreeItem)
                        .accessible_label("Fixed")
                        .level(2)
                        .child(text("Fixed")),
                )
                .child(
                    row()
                        .role(Role::TreeItem)
                        .accessible_label("Moved")
                        .level_when(move || read.get())
                        .child(text("Moved")),
                ),
        );
        let mut tree = AccessibilityTree::new();
        let first = frame(&mut ui, &mut tree, None);
        let level_of = |update: &TreeUpdate, label: &str| {
            update
                .nodes
                .iter()
                .find(|(_, n)| n.role() == accesskit::Role::TreeItem && n.label() == Some(label))
                .map(|(id, n)| (*id, n.level()))
        };
        assert_eq!(level_of(&first, "Fixed").unwrap().1, Some(2));
        let (moved, level) = level_of(&first, "Moved").unwrap();
        assert_eq!(level, Some(1));
        depth.set(3);
        let next = frame(&mut ui, &mut tree, None);
        assert_eq!(
            level_of(&next, "Moved"),
            Some((moved, Some(3))),
            "the same node, told at its new depth"
        );
    }
}

/// What AT-SPI reads of zgx's tree, through the adapter AccessKit's Linux
/// host serves it from (vendor/accesskit_unix/ZGX_PATCH.md).
#[cfg(all(test, target_os = "linux"))]
mod atspi_tests {
    use super::*;
    use accesskit_atspi_common::{
        Adapter, AdapterCallback, AppContext, Event, InterfaceSet, PlatformNode, Role as AtspiRole,
        State, WindowBounds,
    };
    use zgx::{compose::prelude::*, widgets::Ui};
    use zgx_components::{GridColumn, GridSource, TreeChildren, TreeItem, data_grid, tree};

    struct Quiet;
    impl AdapterCallback for Quiet {
        fn register_interfaces(
            &self,
            _: &Adapter,
            _: accesskit_atspi_common::NodeId,
            _: InterfaceSet,
        ) {
        }
        fn unregister_interfaces(
            &self,
            _: &Adapter,
            _: accesskit_atspi_common::NodeId,
            _: InterfaceSet,
        ) {
        }
        fn emit_event(&self, _: &Adapter, _: Event) {}
    }
    struct Ignore;
    impl accesskit::ActionHandler for Ignore {
        fn do_action(&mut self, _: accesskit::ActionRequest) {}
    }

    /// Every node under `node`, depth first.
    fn walk(adapter: &Adapter, node: PlatformNode, out: &mut Vec<PlatformNode>) {
        for index in 0..node.child_count().unwrap() as usize {
            if let Some(child) = node.child_at_index(index).unwrap() {
                walk(adapter, adapter.platform_node(child), out);
            }
        }
        out.push(node);
    }

    #[test]
    fn a_grid_reads_as_a_table_and_a_tree_item_as_open_or_closed() {
        let mut ui = Ui::new(600., 400.);
        let files = |parent: Option<&str>| {
            TreeChildren::Ready(match parent {
                None => vec![
                    TreeItem::parent("a", "Alpha"),
                    TreeItem::parent("b", "Beta"),
                ],
                Some("a") => vec![TreeItem::leaf("a1", "Apple")],
                Some(_) => Vec::new(),
            })
        };
        let (open, chosen) = (ui.signal(vec!["a".to_owned()]), ui.signal(None));
        let columns = ui.signal(vec![
            GridColumn::new("name", "Name", 100.),
            GridColumn::new("size", "Size", 80.),
        ]);
        let (sort, current) = (ui.signal(None), ui.signal(None));
        let source = GridSource::new(|| 500, |r, c| format!("{c} {r}"));
        ui.mount(
            row()
                .w(600.)
                .h(300.)
                .child(
                    column()
                        .w(200.)
                        .h_full()
                        .child(tree("Files", files, open, chosen, |_| {})),
                )
                .child(
                    column()
                        .w(300.)
                        .h_full()
                        .child(data_grid("Items", columns, sort, current, source)),
                ),
        );
        ui.prepare_frame();
        let update = AccessibilityTree::new().update(
            &ui.scene.borrow(),
            &ui.semantics.borrow(),
            None,
            "Test",
            1.,
        );
        let adapter = Adapter::new(
            &AppContext::new(None),
            Quiet,
            update,
            true,
            WindowBounds::default(),
            Ignore,
        );
        let mut nodes = Vec::new();
        walk(
            &adapter,
            adapter.platform_node(adapter.root_id()),
            &mut nodes,
        );
        let named = |role: AtspiRole, name: &str| {
            nodes
                .iter()
                .find(|n| n.role().unwrap() == role && n.name().unwrap() == name)
                .unwrap_or_else(|| panic!("no {role:?} {name}"))
        };
        // The grid: its rows counted though few are built, the header's too.
        let grid = named(AtspiRole::Table, "Items");
        assert_eq!(grid.table_size().unwrap(), (501, 2));
        let header = grid.table_header(1, true).unwrap().unwrap();
        assert_eq!(adapter.platform_node(header).name().unwrap(), "Size");
        assert_eq!(grid.table_description(0, true).unwrap(), "Name");
        // Row 3 (the header is row 0), column 1: its cell, which says where
        // it is and which header is over it.
        let cell = adapter.platform_node(grid.table_cell_at(3, 1).unwrap().unwrap());
        assert_eq!(cell.table_cell_position().unwrap(), (3, 1));
        let table = adapter.platform_node(cell.table_cell_table().unwrap());
        assert_eq!(table.name().unwrap(), "Items");
        assert_eq!(cell.table_cell_headers(true).unwrap(), vec![header]);
        assert_eq!(grid.table_cell_at(400, 0).unwrap(), None, "not built");
        // The tree: Alpha open, Beta closed, Apple a leaf.
        let state = |name| named(AtspiRole::TreeItem, name).state();
        assert!(state("Alpha").contains(State::Expandable | State::Expanded));
        assert!(state("Beta").contains(State::Expandable | State::Collapsed));
        assert!(!state("Apple").contains(State::Expandable));
        // Each one's level, as a browser tells a tree item's.
        let level = |name| {
            named(AtspiRole::TreeItem, name)
                .attributes()
                .unwrap()
                .get("level")
                .cloned()
        };
        assert_eq!(level("Alpha").as_deref(), Some("1"));
        assert_eq!(level("Apple").as_deref(), Some("2"));
        // And where among its own siblings, as a GTK tree's rows: the two
        // roots, Alpha's one leaf (before, the roots had no size and Apple
        // took its parent's 2).
        let place = |name| {
            let attributes = named(AtspiRole::TreeItem, name).attributes().unwrap();
            (
                attributes.get("posinset").cloned(),
                attributes.get("setsize").cloned(),
            )
        };
        assert_eq!(place("Alpha"), (Some("1".into()), Some("2".into())));
        assert_eq!(place("Beta"), (Some("2".into()), Some("2".into())));
        assert_eq!(place("Apple"), (Some("1".into()), Some("1".into())));
    }

    /// A data grid's Selection is its rows chosen, as a GtkColumnView's is
    /// (AccessKit counted item-like children alone, which a grid's rows are
    /// not: Orca heard nothing chosen), and a row chosen tells its grid's
    /// `selection-changed`.
    #[test]
    fn a_grids_selection_is_its_rows_chosen() {
        use accesskit_atspi_common::{Interface, ObjectEvent};
        use std::sync::{Arc, Mutex};
        use zgx_components::GridSelection;
        struct Log(Arc<Mutex<usize>>);
        impl AdapterCallback for Log {
            fn register_interfaces(
                &self,
                _: &Adapter,
                _: accesskit_atspi_common::NodeId,
                _: InterfaceSet,
            ) {
            }
            fn unregister_interfaces(
                &self,
                _: &Adapter,
                _: accesskit_atspi_common::NodeId,
                _: InterfaceSet,
            ) {
            }
            fn emit_event(&self, _: &Adapter, event: Event) {
                if let Event::Object {
                    event: ObjectEvent::SelectionChanged,
                    ..
                } = event
                {
                    *self.0.lock().unwrap() += 1;
                }
            }
        }
        let mut ui = Ui::new(600., 400.);
        let columns = ui.signal(vec![GridColumn::new("name", "Name", 160.)]);
        let (sort, current) = (ui.signal(None), ui.signal(None));
        let selection = ui.signal(GridSelection::from_rows([1, 3]));
        let source =
            GridSource::new(|| 20, |r, _| format!("Fruit {r}")).selection(selection.clone());
        ui.mount(
            column()
                .w(300.)
                .h(300.)
                .child(data_grid("Fruits", columns, sort, current, source)),
        );
        ui.prepare_frame();
        let mut tree = AccessibilityTree::new();
        let update = tree.update(&ui.scene.borrow(), &ui.semantics.borrow(), None, "Test", 1.);
        let changes = Arc::new(Mutex::new(0));
        let mut adapter = Adapter::new(
            &AppContext::new(None),
            Log(changes.clone()),
            update,
            true,
            WindowBounds::default(),
            Ignore,
        );
        let chosen = |adapter: &Adapter| {
            let mut nodes = Vec::new();
            walk(
                adapter,
                adapter.platform_node(adapter.root_id()),
                &mut nodes,
            );
            let grid = nodes
                .into_iter()
                .find(|n| n.role().unwrap() == AtspiRole::Table && n.name().unwrap() == "Fruits")
                .expect("the grid");
            assert!(grid.interfaces().unwrap().contains(Interface::Selection));
            (0..grid.n_selected_children().unwrap() as usize)
                .map(|i| {
                    let row = adapter.platform_node(grid.selected_child(i).unwrap().unwrap());
                    assert_eq!(row.role().unwrap(), AtspiRole::TableRow);
                    // Its cell's row in the table, the header's 0.
                    let cell =
                        adapter.platform_node(row.child_at_index(0).unwrap().expect("its cell"));
                    cell.table_cell_position().unwrap().0 - 1
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(chosen(&adapter), [1, 3]);
        selection.set(GridSelection::from_rows([2]));
        ui.prepare_frame();
        adapter.update(tree.update(&ui.scene.borrow(), &ui.semantics.borrow(), None, "Test", 1.));
        assert_eq!(chosen(&adapter), [2]);
        assert!(*changes.lock().unwrap() > 0, "selection-changed told");
    }

    /// A list a person moves through by its rows is a list to AT-SPI, as a
    /// GtkListView is: its Selection says which row is chosen, and a row
    /// chosen anew tells `selection-changed`. A scroll view is a scroll
    /// pane, as a GtkScrolledWindow is.
    #[test]
    fn a_list_tells_its_chosen_row_and_a_scroll_view_is_a_scroll_pane() {
        use accesskit_atspi_common::{Interface, ObjectEvent};
        use std::sync::{Arc, Mutex};
        struct Log(Arc<Mutex<Vec<String>>>);
        impl AdapterCallback for Log {
            fn register_interfaces(
                &self,
                _: &Adapter,
                _: accesskit_atspi_common::NodeId,
                _: InterfaceSet,
            ) {
            }
            fn unregister_interfaces(
                &self,
                _: &Adapter,
                _: accesskit_atspi_common::NodeId,
                _: InterfaceSet,
            ) {
            }
            fn emit_event(&self, _: &Adapter, event: Event) {
                if let Event::Object {
                    event: ObjectEvent::SelectionChanged,
                    ..
                } = event
                {
                    self.0.lock().unwrap().push("selection-changed".into());
                }
            }
        }
        let mut ui = Ui::new(600., 400.);
        let (offset, lines) = (ui.signal(0.), ui.signal(0.));
        let chosen = ui.signal(0_usize);
        let shown = chosen.clone();
        ui.mount(
            row()
                .child(
                    virtual_list(
                        offset,
                        28.,
                        1,
                        || 10,
                        |n| n,
                        move |index, _, _| {
                            let (shown, at) = (shown.clone(), index.get());
                            div()
                                .h(28.)
                                .role(zgx::semantics::Role::ListItem)
                                .focusable(true)
                                .selected_when(move || shown.get() == at)
                                .child(format!("Row {}", at + 1))
                        },
                    )
                    .keyboard_navigation(true)
                    .accessible_label("Rows")
                    .w(200.)
                    .h(168.),
                )
                .child(
                    scroll(lines)
                        .accessible_label("Lines")
                        .w(200.)
                        .h(120.)
                        .children((1..=12).map(|n| text(format!("Line {n}")))),
                ),
        );
        ui.prepare_frame();
        let mut tree = AccessibilityTree::new();
        let update = tree.update(&ui.scene.borrow(), &ui.semantics.borrow(), None, "Test", 1.);
        let events = Arc::new(Mutex::new(Vec::new()));
        let mut adapter = Adapter::new(
            &AppContext::new(None),
            Log(events.clone()),
            update,
            true,
            WindowBounds::default(),
            Ignore,
        );
        let find = |adapter: &Adapter, name: &str| {
            let mut nodes = Vec::new();
            walk(
                adapter,
                adapter.platform_node(adapter.root_id()),
                &mut nodes,
            );
            nodes
                .into_iter()
                .find(|n| n.name().unwrap() == name)
                .unwrap_or_else(|| panic!("no {name}"))
        };
        let rows = find(&adapter, "Rows");
        assert_eq!(rows.role().unwrap(), AtspiRole::List);
        assert!(
            rows.state().contains(State::Focusable),
            "focused as its rows are"
        );
        assert!(rows.interfaces().unwrap().contains(Interface::Selection));
        let selected = |adapter: &Adapter| {
            let rows = find(adapter, "Rows");
            (0..rows.n_selected_children().unwrap() as usize)
                .map(|i| {
                    let child = rows.selected_child(i).unwrap().unwrap();
                    adapter.platform_node(child).name().unwrap()
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(selected(&adapter), ["Row 1"]);
        // The first row reads "1 of 10" (before, "2 of 10": AccessKit counts
        // from zero, and was given ARIA's count from one).
        let mut nodes = Vec::new();
        walk(
            &adapter,
            adapter.platform_node(adapter.root_id()),
            &mut nodes,
        );
        let first = nodes
            .iter()
            .find(|n| n.role().unwrap() == AtspiRole::ListItem && n.name().unwrap() == "Row 1")
            .expect("the first row")
            .attributes()
            .unwrap();
        assert_eq!(
            (first["posinset"].as_str(), first["setsize"].as_str()),
            ("1", "10")
        );
        assert_eq!(
            find(&adapter, "Lines").role().unwrap(),
            AtspiRole::ScrollPane
        );
        chosen.set(1);
        ui.prepare_frame();
        adapter.update(tree.update(&ui.scene.borrow(), &ui.semantics.borrow(), None, "Test", 1.));
        assert_eq!(selected(&adapter), ["Row 2"]);
        assert!(
            events
                .lock()
                .unwrap()
                .contains(&"selection-changed".to_owned())
        );
    }

    /// Controls' states and relations as GTK's: a slider, a progress bar
    /// and a stepper go across; a stepper is a field (its text, editable)
    /// that moves by its step; a radio button is a member of its group.
    #[test]
    fn controls_tell_their_orientation_step_text_and_group() {
        use accesskit_atspi_common::{Interface, RelationType};
        use zgx_components::{StepperOptions, stepper};
        let mut ui = Ui::new(500., 400.);
        let (scale, spin) = (ui.signal(40_f32), ui.signal(3_f64));
        let (choice, done) = (ui.signal(1_u8), ui.signal(0.5_f32));
        let options = StepperOptions {
            min: 0.,
            max: 10.,
            step: 2.,
            decimals: 0,
        };
        ui.mount(
            column()
                .w(400.)
                .child(slider("Scale", scale, 0. ..=100.).w(300.))
                .child(stepper("Spin", spin, options))
                .child(
                    radio_group("Choice")
                        .child(radio("One", choice.clone(), 1))
                        .child(radio("Two", choice, 2)),
                )
                .child(progress("Done", done).w(300.)),
        );
        ui.prepare_frame();
        let update = AccessibilityTree::new().update(
            &ui.scene.borrow(),
            &ui.semantics.borrow(),
            None,
            "Test",
            1.,
        );
        let adapter = Adapter::new(
            &AppContext::new(None),
            Quiet,
            update,
            true,
            WindowBounds::default(),
            Ignore,
        );
        let mut nodes = Vec::new();
        walk(
            &adapter,
            adapter.platform_node(adapter.root_id()),
            &mut nodes,
        );
        let named = |role: AtspiRole, name: &str| {
            nodes
                .iter()
                .find(|n| n.role().unwrap() == role && n.name().unwrap() == name)
                .unwrap_or_else(|| panic!("no {role:?} {name}"))
        };
        for (role, name) in [
            (AtspiRole::Slider, "Scale"),
            (AtspiRole::ProgressBar, "Done"),
            (AtspiRole::SpinButton, "Spin"),
        ] {
            assert!(
                named(role, name).state().contains(State::Horizontal),
                "{name}"
            );
        }
        let spin = named(AtspiRole::SpinButton, "Spin");
        let interfaces = spin.interfaces().unwrap();
        assert!(interfaces.contains(Interface::Text));
        assert!(interfaces.contains(Interface::EditableText));
        assert_eq!(spin.text(0, -1).unwrap(), "3");
        assert_eq!(spin.minimum_increment().unwrap(), 2.);
        let one = named(AtspiRole::RadioButton, "One");
        let group = one.relation_set(|id| id).unwrap()[&RelationType::MemberOf].clone();
        let names: Vec<_> = group
            .iter()
            .map(|id| adapter.platform_node(*id).name().unwrap())
            .collect();
        assert_eq!(names, ["One", "Two"]);
    }

    /// A heading tells its level (`level`), which Orca says ("heading level
    /// 2"), as a browser's does.
    #[test]
    fn a_heading_tells_its_level() {
        let mut ui = Ui::new(400., 300.);
        ui.mount(
            column()
                .child(text("Title").heading(1))
                .child(text("Section").heading(2))
                .child(text("Body")),
        );
        ui.prepare_frame();
        let update = AccessibilityTree::new().update(
            &ui.scene.borrow(),
            &ui.semantics.borrow(),
            None,
            "Test",
            1.,
        );
        let adapter = Adapter::new(
            &AppContext::new(None),
            Quiet,
            update,
            true,
            WindowBounds::default(),
            Ignore,
        );
        let mut nodes = Vec::new();
        walk(
            &adapter,
            adapter.platform_node(adapter.root_id()),
            &mut nodes,
        );
        let level = |name: &str| {
            let node = nodes
                .iter()
                .find(|n| n.name().unwrap() == name || n.text(0, -1).is_ok_and(|t| t == name))
                .unwrap_or_else(|| panic!("no {name}"));
            node.attributes().unwrap().get("level").cloned()
        };
        assert_eq!(level("Title").as_deref(), Some("1"));
        assert_eq!(level("Section").as_deref(), Some("2"));
        assert_eq!(level("Body"), None);
    }

    #[test]
    fn an_invalid_field_has_its_error_message_as_a_relation() {
        use accesskit_atspi_common::RelationType;
        let mut ui = Ui::new(400., 300.);
        ui.set_assistive_technology(true);
        let error = || Some("An email is required".to_string());
        ui.mount(
            column()
                .child(button().error_when(error).child(text("Email")))
                .child(text("An email is required"))
                .child(
                    button()
                        .error_when(|| Some("Too long".into()))
                        .child(text("Name")),
                ),
        );
        ui.prepare_frame();
        let update = AccessibilityTree::new().update(
            &ui.scene.borrow(),
            &ui.semantics.borrow(),
            None,
            "Test",
            1.,
        );
        let adapter = Adapter::new(
            &AppContext::new(None),
            Quiet,
            update,
            true,
            WindowBounds::default(),
            Ignore,
        );
        let mut nodes = Vec::new();
        walk(
            &adapter,
            adapter.platform_node(adapter.root_id()),
            &mut nodes,
        );
        // The buttons (each holds a label of the same name).
        let named = |name: &str| {
            nodes
                .iter()
                .find(|n| n.role().unwrap() == AtspiRole::Button && n.name().unwrap() == name)
                .unwrap_or_else(|| panic!("no {name}"))
        };
        let email = named("Email");
        assert!(email.state().contains(State::InvalidEntry));
        let relations = email.relation_set(|id| id).unwrap();
        let message = relations[&RelationType::ErrorMessage][0];
        assert_eq!(
            adapter.platform_node(message).role().unwrap(),
            AtspiRole::Label
        );
        assert_eq!(relations[&RelationType::DescribedBy], vec![message]);
        // Shown as its own text: not said again in the description.
        assert_eq!(email.description().unwrap(), "");
        // Not shown anywhere: said in the description, with no relation.
        let name = named("Name");
        assert!(name.state().contains(State::InvalidEntry));
        assert!(name.relation_set(|id| id).unwrap().is_empty());
        assert_eq!(name.description().unwrap(), "Too long");
    }

    /// A drop-down tells its choice as GTK 4's does (`valuetext`, which
    /// Orca reads as a combo box's value) and opens as a button does (its
    /// one action); an editable combo box is a field, its text read and
    /// edited, with no such action.
    #[test]
    fn a_drop_down_tells_its_choice_and_opens_as_a_button_does() {
        use accesskit_atspi_common::Interface;
        use zgx_components::{ComboItem, ComboboxOptions, SelectOption, combobox, select};
        let mut ui = Ui::new(400., 300.);
        let fruit = ui.signal("pear".to_owned());
        let (typed, chosen) = (ui.signal("Os".to_owned()), ui.signal(None));
        let cities = ui.signal(vec![ComboItem::new("oslo", "Oslo")]);
        let options = vec![
            SelectOption::new("apple", "Apple"),
            SelectOption::new("pear", "Pear"),
        ];
        ui.mount(
            column()
                .w(300.)
                .child(select("Fruit", fruit, options, "Pick one"))
                .child(combobox(
                    "City",
                    typed,
                    chosen,
                    cities,
                    ComboboxOptions::default(),
                )),
        );
        ui.prepare_frame();
        let update = AccessibilityTree::new().update(
            &ui.scene.borrow(),
            &ui.semantics.borrow(),
            None,
            "Test",
            1.,
        );
        let adapter = Adapter::new(
            &AppContext::new(None),
            Quiet,
            update,
            true,
            WindowBounds::default(),
            Ignore,
        );
        let mut nodes = Vec::new();
        walk(
            &adapter,
            adapter.platform_node(adapter.root_id()),
            &mut nodes,
        );
        let named = |name: &str| {
            nodes
                .iter()
                .find(|n| n.name().unwrap() == name && n.role().unwrap() != AtspiRole::Label)
                .unwrap_or_else(|| panic!("no {name}"))
        };
        let drop_down = named("Fruit");
        assert_eq!(drop_down.role().unwrap(), AtspiRole::ComboBox);
        let attributes = drop_down.attributes().unwrap();
        assert_eq!(
            attributes.get("valuetext").map(String::as_str),
            Some("Pear")
        );
        assert!(drop_down.interfaces().unwrap().contains(Interface::Action));
        assert_eq!(drop_down.n_actions().unwrap(), 1);
        // An editable combo box is a field: its text read and edited, as
        // GTK's combo box entry's is.
        let city = named("City");
        assert_eq!(city.role().unwrap(), AtspiRole::ComboBox);
        assert!(!city.attributes().unwrap().contains_key("valuetext"));
        let interfaces = city.interfaces().unwrap();
        assert!(!interfaces.contains(Interface::Action));
        assert!(interfaces.contains(Interface::Text));
        assert!(interfaces.contains(Interface::EditableText));
        assert_eq!(city.text(0, -1).unwrap(), "Os");
        assert!(city.state().contains(State::Editable));
    }

    /// AT-SPI's `EditableText` on an editable field, not a read-only one:
    /// each call the app's actions on the range it selects first, copy,
    /// cut and paste the custom actions zgx takes as its clipboard's.
    #[test]
    fn an_editable_field_takes_editable_text_as_selections_and_edits() {
        use accesskit::{ActionData, ActionRequest};
        use accesskit_atspi_common::{COPY_TEXT, CUT_TEXT, Interface, PASTE_TEXT};
        use std::sync::{Arc, Mutex};
        struct Record(Arc<Mutex<Vec<ActionRequest>>>);
        impl accesskit::ActionHandler for Record {
            fn do_action(&mut self, request: ActionRequest) {
                self.0.lock().unwrap().push(request);
            }
        }
        for (action, key) in [(COPY_TEXT, "c"), (CUT_TEXT, "x"), (PASTE_TEXT, "v")] {
            assert_eq!(clipboard_action(action), Some(key));
        }
        let mut ui = Ui::new(400., 300.);
        let (notes, fixed) = (
            ui.signal("Hello world".to_owned()),
            ui.signal("Fixed".to_owned()),
        );
        ui.mount(
            column()
                .child(text_input("Notes", notes).size(300., 40.))
                .child(text_input("Fixed", fixed).size(300., 40.).read_only(true)),
        );
        ui.prepare_frame();
        let update = AccessibilityTree::new().update(
            &ui.scene.borrow(),
            &ui.semantics.borrow(),
            None,
            "Test",
            1.,
        );
        let requests = Arc::new(Mutex::new(Vec::new()));
        let adapter = Adapter::new(
            &AppContext::new(None),
            Quiet,
            update,
            true,
            WindowBounds::default(),
            Record(requests.clone()),
        );
        let mut nodes = Vec::new();
        walk(
            &adapter,
            adapter.platform_node(adapter.root_id()),
            &mut nodes,
        );
        let named = |name: &str| {
            nodes
                .iter()
                .find(|n| n.role().unwrap() == AtspiRole::Entry && n.name().unwrap() == name)
                .unwrap_or_else(|| panic!("no {name}"))
        };
        let (field, fixed) = (named("Notes"), named("Fixed"));
        assert!(
            field
                .interfaces()
                .unwrap()
                .contains(Interface::EditableText)
        );
        assert!(
            !fixed
                .interfaces()
                .unwrap()
                .contains(Interface::EditableText)
        );
        assert!(fixed.insert_text(0, "x", -1).is_err());
        // What each call asked of the app: actions, and their data.
        let asked = |call: &dyn Fn() -> bool| {
            assert!(call());
            let taken = std::mem::take(&mut *requests.lock().unwrap());
            taken
                .into_iter()
                .map(|request| match request.data {
                    Some(ActionData::SetTextSelection(selection)) => format!(
                        "select {}..{}",
                        selection.anchor.character_index, selection.focus.character_index
                    ),
                    Some(ActionData::Value(value)) => format!("{:?} {value:?}", request.action),
                    Some(ActionData::CustomAction(action)) => match clipboard_action(action) {
                        Some(key) => format!("clipboard {key}"),
                        None => format!("custom {action}"),
                    },
                    data => format!("{:?} {data:?}", request.action),
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(
            asked(&|| field.insert_text(5, ", big", -1).unwrap()),
            ["select 5..5", "ReplaceSelectedText \", big\""]
        );
        assert_eq!(
            asked(&|| field.insert_text(5, "\u{e9}t\u{e9}", 3).unwrap()),
            ["select 5..5", "ReplaceSelectedText \"\u{e9}t\""],
            "a length in bytes, cut at a character"
        );
        assert_eq!(
            asked(&|| field.delete_text(0, 6).unwrap()),
            ["select 0..6", "ReplaceSelectedText \"\""]
        );
        assert_eq!(
            asked(&|| field.set_text_contents("New").unwrap()),
            ["SetValue \"New\""]
        );
        assert_eq!(
            asked(&|| field.cut_text(0, 5).unwrap()),
            ["select 0..5", "clipboard x"]
        );
        assert_eq!(
            asked(&|| field.paste_text(11).unwrap()),
            ["select 11..11", "clipboard v"]
        );
        assert_eq!(
            asked(&|| field.copy_text(0, 5).unwrap())[..2],
            ["select 0..5", "clipboard c"]
        );
    }
}

#[cfg(test)]
mod pacing_tests {
    use super::{GEOMETRY_EVERY, GeometryPacer};
    use std::time::{Duration, Instant};

    /// An animation's frames move things every 16 ms: geometry goes out at
    /// most every `GEOMETRY_EVERY`, the last held change at its deadline
    /// once the frames stop; a name or focus change goes out at once,
    /// whenever it comes.
    /// A dashboard's live values rebuild the tree at once for a screen
    /// reader, paced for other clients; focus goes out at once for both.
    #[test]
    fn names_and_values_go_out_at_once_only_while_a_screen_reader_runs() {
        use super::urgent;
        assert!(urgent(true, false, false, || false));
        assert!(urgent(true, false, true, || false));
        assert!(urgent(false, false, true, || true));
        assert!(!urgent(false, false, true, || false));
        assert!(!urgent(false, false, false, || true));
        // The system is asked only when names or values changed.
        assert!(urgent(true, false, false, || unreachable!()));
        assert!(!urgent(false, false, false, || unreachable!()));
        // A node a reader asked to scroll in: its new place at once, for
        // any client.
        assert!(urgent(false, true, false, || unreachable!()));
    }

    #[test]
    fn geometry_alone_goes_out_at_most_every_100_ms_and_changes_at_once() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut pacer = GeometryPacer::default();
        // The first tree.
        assert!(pacer.update_now(at(0), true, true));
        // Frames moving things: held until 100 ms on.
        assert!(!pacer.update_now(at(16), false, true));
        assert_eq!(pacer.deadline(), Some(at(0) + GEOMETRY_EVERY));
        assert!(!pacer.update_now(at(32), false, true));
        assert!(!pacer.update_now(at(96), false, true));
        assert!(pacer.update_now(at(112), false, true));
        assert_eq!(pacer.deadline(), None);
        // A name changing mid-animation: at once, alone (the geometry not
        // due yet keeps its own time, not put off by the name).
        assert_eq!(
            pacer.update_kind(at(128), true, true),
            Some(super::TreeUpdateKind::Names)
        );
        // The frames stop after one more move; nothing else comes but the
        // wake at its deadline, 100 ms after the last full update, which
        // sends it.
        assert!(!pacer.update_now(at(144), false, true));
        assert_eq!(pacer.deadline(), Some(at(212)));
        assert!(!pacer.update_now(at(200), false, false));
        assert_eq!(
            pacer.update_kind(at(212), false, false),
            Some(super::TreeUpdateKind::Full)
        );
        // Then quiet: nothing to send, nothing held.
        assert!(!pacer.update_now(at(400), false, false));
        assert_eq!(pacer.deadline(), None);
        // Geometry after a quiet spell goes out at once.
        assert!(pacer.update_now(at(500), false, true));
        // Focus moving goes out at once, even right after.
        assert!(pacer.update_now(at(501), true, false));
    }
}

#[cfg(test)]
mod slider_tests {
    use super::*;
    use zgx::{compose::prelude::*, widgets::Ui};

    /// A drop-down and a combobox open and close by assistive technology,
    /// and an open menu closes, as AppKit's and UIA's do: each says which it
    /// can (Expand while closed, Collapse while open, an open menu's
    /// Collapse), which macOS gives as AXExpanded, AXShowMenu and AXCancel
    /// and UIA as ExpandCollapse; each asked (`expand_action`) does it.
    #[test]
    fn a_drop_down_and_a_combobox_open_and_close_by_assistive_technology() {
        use zgx_components::{ComboItem, ComboboxOptions, SelectOption, combobox, select};
        let mut ui = Ui::new(400., 300.);
        ui.set_assistive_technology(true);
        let fruit = ui.signal("pear".to_owned());
        let (typed, chosen) = (ui.signal("Os".to_owned()), ui.signal(None));
        let cities = ui.signal(vec![ComboItem::new("oslo", "Oslo")]);
        let options = vec![
            SelectOption::new("apple", "Apple"),
            SelectOption::new("pear", "Pear"),
        ];
        ui.mount(
            column()
                .w(300.)
                .child(select("Fruit", fruit, options, "Pick one"))
                .child(combobox(
                    "City",
                    typed,
                    chosen,
                    cities,
                    ComboboxOptions::default(),
                )),
        );
        let mut adapter = AccessibilityTree::new();
        let mut sent = |ui: &mut Ui| {
            ui.prepare_frame();
            adapter
                .update(&ui.scene.borrow(), &ui.semantics.borrow(), None, "T", 1.)
                .nodes
                .into_iter()
                .filter_map(|(native, n)| {
                    let node = *adapter.ids.iter().find(|(_, id)| **id == native)?.0;
                    Some((node, n))
                })
                .collect::<Vec<_>>()
        };
        let find = |nodes: &[(NodeId, Node)], role: accesskit::Role| {
            nodes
                .iter()
                .find(|(_, n)| n.role() == role)
                .map(|(id, n)| (*id, n.clone()))
        };
        let nodes = sent(&mut ui);
        let (trigger, drop_down) = find(&nodes, accesskit::Role::ComboBox).unwrap();
        let (field, city) = find(&nodes, accesskit::Role::EditableComboBox).unwrap();
        for node in [&drop_down, &city] {
            assert_eq!(node.is_expanded(), Some(false));
            assert!(node.supports_action(Action::Expand));
            assert!(!node.supports_action(Action::Collapse));
        }

        expand_action(&ui, trigger, true);
        let nodes = sent(&mut ui);
        let (_, drop_down) = find(&nodes, accesskit::Role::ComboBox).unwrap();
        assert_eq!(drop_down.is_expanded(), Some(true));
        assert!(drop_down.supports_action(Action::Collapse));
        // Its menu: a list off macOS (`select_list_role`).
        let menu_role = select_list_role(Role::Menu).unwrap_or(accesskit::Role::Menu);
        let (menu, list) = find(&nodes, menu_role).expect("its menu, open");
        assert!(list.supports_action(Action::Collapse));
        // The open menu closed, as Escape closes it.
        expand_action(&ui, menu, false);
        let nodes = sent(&mut ui);
        assert!(find(&nodes, menu_role).is_none());
        let expanded = |ui: &Ui, node| ui.semantics.borrow().get(node).and_then(|n| n.expanded);
        assert_eq!(expanded(&ui, trigger), Some(false));
        // The drop-down opened and closed by its own expand and collapse.
        expand_action(&ui, trigger, true);
        ui.prepare_frame();
        assert_eq!(expanded(&ui, trigger), Some(true));
        expand_action(&ui, trigger, false);
        ui.prepare_frame();
        assert_eq!(expanded(&ui, trigger), Some(false));

        // The combobox's field opens its list and closes it.
        expand_action(&ui, field, true);
        ui.prepare_frame();
        assert_eq!(expanded(&ui, field), Some(true));
        expand_action(&ui, field, false);
        ui.prepare_frame();
        assert_eq!(expanded(&ui, field), Some(false));
    }

    /// A stepper steps by assistive technology as a slider does: macOS's
    /// AXIncrement and AXDecrement (an NSStepper's), UIA's RangeValue with
    /// its SmallChange; each step moves its value by its step.
    #[test]
    fn a_stepper_steps_by_assistive_technology() {
        use zgx_components::{StepperOptions, stepper};
        let mut ui = Ui::new(400., 200.);
        ui.set_assistive_technology(true);
        let value = ui.signal(3_f64);
        let options = StepperOptions {
            min: 0.,
            max: 10.,
            step: 1.,
            decimals: 0,
        };
        ui.mount(stepper("Spin", value.clone(), options));
        ui.prepare_frame();
        let mut adapter = AccessibilityTree::new();
        let update = adapter.update(&ui.scene.borrow(), &ui.semantics.borrow(), None, "T", 1.);
        let (native, spin) = update
            .nodes
            .iter()
            .find(|(_, n)| n.role() == accesskit::Role::SpinButton)
            .expect("a spin button");
        for action in [Action::Increment, Action::Decrement, Action::SetValue] {
            assert!(spin.supports_action(action), "{action:?}");
        }
        // It steps; it is not pressed or confirmed, as an NSStepper isn't.
        assert!(!spin.supports_action(Action::Click));
        assert_eq!(spin.numeric_value(), Some(3.));
        assert_eq!(spin.numeric_value_step(), Some(1.));
        // Page Up and Down move ten steps: UIA's LargeChange.
        assert_eq!(spin.numeric_value_jump(), Some(10.));
        assert_eq!(
            (spin.min_numeric_value(), spin.max_numeric_value()),
            (Some(0.), Some(10.))
        );
        // The action reaches the node it names, as the host routes it.
        let node = *adapter
            .ids
            .iter()
            .find(|(_, id)| *id == native)
            .expect("its scene node")
            .0;
        ui.input
            .dispatch_to(&ui.scene, node, zgx::input::InputEvent::Increment);
        assert_eq!(value.get(), 4.);
        ui.input
            .dispatch_to(&ui.scene, node, zgx::input::InputEvent::Decrement);
        ui.input
            .dispatch_to(&ui.scene, node, zgx::input::InputEvent::Decrement);
        assert_eq!(value.get(), 2.);
    }

    #[test]
    fn a_custom_slider_reaches_assistive_technology_with_its_step_text_and_actions() {
        let mut ui = Ui::new(400., 200.);
        ui.set_assistive_technology(true);
        let effort = ui.signal(3.0_f64);
        let (read, write) = (effort.clone(), effort.clone());
        let view = ui.mount(
            column().children([
                row()
                    .size(200., 30.)
                    .role(Role::Slider)
                    .accessible_label("Effort")
                    .numeric_when(1., 4., move || read.get())
                    .value_when(|| "High".into())
                    .adjustable(1., move |next| {
                        write.set(next);
                    })
                    .id("effort"),
                slider("Volume", ui.signal(20.), 0. ..=100.)
                    .step(5.)
                    .id("volume"),
            ]),
        );
        ui.prepare_frame();
        let mut adapter = AccessibilityTree::new();
        let update = adapter.update(&ui.scene.borrow(), &ui.semantics.borrow(), None, "T", 1.);
        let sent = |id: &str| {
            let node = adapter.ids[&view.find(id).unwrap()];
            update
                .nodes
                .iter()
                .find(|(n, _)| *n == node)
                .unwrap()
                .1
                .clone()
        };
        let effort = sent("effort");
        assert_eq!(effort.role(), accesskit::Role::Slider);
        assert_eq!(effort.label(), Some("Effort"));
        assert_eq!(
            (effort.min_numeric_value(), effort.max_numeric_value()),
            (Some(1.), Some(4.))
        );
        assert_eq!(effort.numeric_value(), Some(3.));
        assert_eq!(effort.numeric_value_step(), Some(1.));
        assert_eq!(effort.value(), Some("High"));
        for action in [Action::Increment, Action::Decrement, Action::SetValue] {
            assert!(effort.supports_action(action), "{action:?}");
        }
        // A slider's own step, told as well.
        let volume = sent("volume");
        assert_eq!(volume.numeric_value_step(), Some(5.));
        // Page Up and Down move ten (UIA's LargeChange), as Win32's
        // trackbar and WPF's slider tell what theirs move.
        assert_eq!(volume.numeric_value_jump(), Some(50.));
        assert_eq!(volume.numeric_value(), Some(20.));
    }
}

#[cfg(test)]
mod language_tests {
    use super::*;
    use zgx::{compose::prelude::*, widgets::Ui};

    #[test]
    fn a_texts_language_reaches_assistive_technology_its_own_or_what_holds_its() {
        let mut ui = Ui::new(400., 200.);
        let language = ui.signal(String::from("zh-TW"));
        let read = language.clone();
        let view = ui.mount(
            column().children([
                column()
                    .reactive_style(move || zgx::style::Styles::new().lang(read.get()))
                    .children([
                        text("中文").id("inherited"),
                        text("日本語").lang("ja").id("own"),
                    ]),
                text("plain").id("plain"),
            ]),
        );
        ui.prepare_frame();
        let mut adapter = AccessibilityTree::new();
        // The language each node is sent with; none for one not sent again.
        let sent = |adapter: &mut AccessibilityTree, ui: &Ui| {
            let update = adapter.update(&ui.scene.borrow(), &ui.semantics.borrow(), None, "T", 1.);
            ["inherited", "own", "plain"].map(|id| {
                let node = adapter.ids[&view.find(id).unwrap()];
                let (_, sent) = update.nodes.iter().find(|(n, _)| *n == node)?;
                Some(sent.language().map(str::to_owned))
            })
        };
        let some = |language: &str| Some(Some(language.to_owned()));
        assert_eq!(
            sent(&mut adapter, &ui),
            [some("zh-TW"), some("ja"), Some(None)]
        );
        // What holds it says another: its text is read in that one, and
        // what says its own, or is outside, is as it was.
        language.set("zh-HK".into());
        ui.prepare_frame();
        assert_eq!(sent(&mut adapter, &ui), [some("zh-HK"), None, None]);
    }

    #[test]
    fn field_lines_returns_none_for_a_removed_line_node() {
        let mut scene = Scene::new(200., 100.);
        let line = scene.append(
            scene.root(),
            zgx::scene::NodeKind::Text {
                text: "hello".into(),
                color: zgx::scene::Color(255, 255, 255, 255),
                font_size: 14.,
            },
            zgx::scene::Style::default(),
        );
        scene.flush();
        scene.remove(line);
        assert!(field_lines(&scene, &[(0, line)], "hello").is_none());
    }

    #[test]
    fn geometry_pacer_defer_pushes_deadline_forward_without_dropping_pending_sync() {
        let mut pacer = GeometryPacer::default();
        let t0 = std::time::Instant::now();
        assert_eq!(
            pacer.update_kind(t0, false, true),
            Some(TreeUpdateKind::Full)
        );
        let later = t0 + GEOMETRY_EVERY;
        pacer.defer(later);
        assert_eq!(pacer.deadline(), Some(later));
        // Deferring to an earlier deadline never moves the held deadline backward.
        pacer.defer(t0 + std::time::Duration::from_millis(20));
        assert_eq!(pacer.deadline(), Some(later));
        // Once past the deferred deadline, a full sync runs and clears held.
        assert_eq!(
            pacer.update_kind(later, false, false),
            Some(TreeUpdateKind::Full)
        );
        assert_eq!(pacer.deadline(), None);
    }
}
