//! Text under a turned or unevenly scaled transform, drawn as Chrome draws
//! it: each glyph's outline taken through the transform and rasterized on
//! the window's pixels, where its origin lands (Skia's direct masks), not
//! drawn upright into the layer and resampled with it. The layer keeps the
//! rest (boxes, borders), which resample as Chrome's analytic edges within
//! its noise; its plain texts come out of it and draw over its composite.
//! Only while it holds still, and only where nothing in it paints over them.
use super::*;

/// A layer's texts drawn in device space (`GpuRenderer::device_texts`).
#[derive(Default)]
pub(crate) struct DeviceTexts {
    /// By layer: its texts, in the order it paints them.
    layers: FxHashMap<NodeId, Box<[DeviceText]>>,
    /// The matrices glyphs were drawn through, their bits, by slot: an
    /// atlas key holds its slot plus one (`device_glyph`).
    matrices: Vec<[u32; 4]>,
    /// Layers moving when last prepared, their texts in them, and where in
    /// the window they show: one a frame's damage doesn't reach is still
    /// (a transform damages where it moves), and is drawn again there
    /// (`rest_device_texts`), its texts out of it, as a whole frame draws it.
    moving: FxHashMap<NodeId, Rect>,
}
/// A plain text of a layer drawn in device space, as its layer was last
/// drawn: what laying it out takes, and where its glyphs start from the
/// layer's box's corner.
#[derive(Clone, PartialEq)]
pub(crate) struct DeviceText {
    id: NodeId,
    text: zgx::TextStr,
    color: Color,
    size: f32,
    font: zgx::text_layout::FontStyle,
    wrap: f32,
    height: f32,
    at: (f32, f32),
    /// A canvas's line (`Scene::is_canvas_line`).
    canvas: bool,
}
/// The most matrices kept at once; past it the glyphs drawn through them go.
const MATRICES: usize = 1024;

/// Whether `local` turns, skews or scales unevenly, flat (no tilt about an
/// axis in the plane, no perspective): what device-space text is for. A
/// mirror is even, however it is made (a scale of -1, or a half turn and
/// the other axis's): Skia hints its glyphs at their scale and flips them,
/// as the upright path draws them, not their outlines through the flip.
pub(crate) fn askew(local: &zgx::scene::LocalTransform) -> bool {
    local.rotate_x == 0.
        && local.rotate_y == 0.
        && local.perspective == 0.
        && match local.rotate.rem_euclid(std::f32::consts::TAU) == 0. && local.skew == (0., 0.) {
            true => local.scale.0.abs() != local.scale.1.abs(),
            false => !mirrored(local),
        }
}
/// Whether `local`'s map, turned or skewed, is a scale even in both axes
/// but for their signs: a mirror, or a half turn.
#[cold]
#[inline(never)]
fn mirrored(local: &zgx::scene::LocalTransform) -> bool {
    let m = local.matrix(zgx::scene::Rect::new(0., 0., 0., 0.));
    let near = 1e-5 * m.a.abs().max(m.d.abs());
    m.b.abs() <= near && m.c.abs() <= near && (m.a.abs() - m.d.abs()).abs() <= near
}

impl GpuRenderer {
    /// `id`'s texts to draw in device space, if it draws any so: a layer of
    /// the window's own, holding still, flat and turned, skewed or scaled
    /// unevenly, with nothing of a layer's own (opacity, a shader, a blend,
    /// a blur, a mask, a shadow) and no layer in it; each text plain (one
    /// colour, no shadow, mark, selection, underline or display options),
    /// unclipped and with nothing in the layer painting over it.
    #[cold]
    #[inline(never)]
    pub(crate) fn device_texts_of(
        &self,
        scene: &Scene,
        id: NodeId,
        items: &[zgx::scene::PaintItem<'_>],
        moving: bool,
    ) -> Option<Box<[DeviceText]>> {
        let local = scene.local_transform(id);
        if moving
            || !askew(&local)
            || scene.zoom(id) != 1.
            || scene.layer_shader(id).is_some()
            || scene.blend(id) != zgx::scene::BlendMode::Normal
            || scene.filter_blur(id) > 0.
            || scene.mask(id).is_some()
            || scene.drop_shadow(id).is_some()
        {
            return None;
        }
        let root = items.first().filter(|item| item.id == id)?;
        let effects = root.effects;
        if effects.opacity != 1. || effects.edge_fade != 0. || effects.blur_radius > 0. {
            return None;
        }
        let origin = (root.bounds.x, root.bounds.y);
        let mut texts = Vec::new();
        for (index, item) in items.iter().enumerate() {
            if index > 0 && item.isolated {
                return None;
            }
            let zgx::scene::NodeKind::Text {
                text,
                color,
                font_size,
            } = item.kind
            else {
                continue;
            };
            let bounds = item.bounds;
            let plain = item.effects.opacity == 1.
                && item.effects.edge_fade == 0.
                && item.effects.blur_radius <= 0.
                && item.text_options == Default::default()
                && item.font.underline.is_none()
                && *font_size > 0.
                && font_size.is_finite()
                && prepared::TextCache::handles_plain(text, *font_size)
                && scene.text_shadows(item.id).is_empty()
                && scene.text_marks(item.id).is_empty()
                && scene.text_highlight(item.id).is_none()
                && !(scene.has_text_gradients() && index == 0)
                && item.clip.is_none_or(|clip| within(clip, bounds));
            // Nothing after it reaching its box, nor its ink a little past.
            let ink = bounds.expand(*font_size);
            let under = items[index + 1..]
                .iter()
                .all(|later| later.bounds.intersection(ink).is_none());
            if !(plain && under) {
                return None;
            }
            let (wrap, inset) = scene.text_wrap(item.id, bounds.width);
            texts.push(DeviceText {
                id: item.id,
                text: text.clone(),
                color: *color,
                size: *font_size,
                font: item.font.clone(),
                wrap,
                height: bounds.height,
                at: (bounds.x + inset - origin.0, bounds.y - origin.1),
                canvas: scene.is_canvas_line(item.id),
            });
        }
        (!texts.is_empty()).then(|| texts.into_boxed_slice())
    }
    /// Work out whether layer `id` draws its texts in device space, and
    /// keep that: whether it changed what it drew before.
    #[cold]
    #[inline(never)]
    pub(crate) fn choose_device_texts(
        &mut self,
        scene: &Scene,
        item: &zgx::scene::PaintItem<'_>,
        moving: bool,
    ) -> bool {
        let id = item.id;
        let texts = match moving {
            true => None,
            false => self.device_texts_of(scene, id, &scene.layer_items(Some(id)), moving),
        };
        let changed = self.set_device_texts(id, texts);
        let held = self.device_texts.get_or_insert_with(Default::default);
        // Only a moving layer holding text draws once more on coming to
        // rest; one without keeps its texture (and a scroll its copies).
        let texted = || {
            scene
                .layer_items(Some(id))
                .iter()
                .any(|item| matches!(item.kind, zgx::scene::NodeKind::Text { .. }))
        };
        match moving && texted() {
            true => {
                let content = scene.layer_bounds(id);
                let shows = item.projective().map_or(content, |map| map.bounds(content));
                held.moving.insert(id, shows.expand(1.));
            }
            false => {
                held.moving.remove(&id);
            }
        }
        changed
    }
    /// Layers that moved when last prepared and weren't this frame (still,
    /// out of its damage): where they show, damaged, so the frame draws
    /// again and takes their texts out of them.
    #[cold]
    #[inline(never)]
    pub(crate) fn rest_device_texts(&mut self, shifted: &mut Vec<Rect>) {
        let (layers, frame) = (&self.layers, self.layer_frame);
        let Some(held) = &mut self.device_texts else {
            return;
        };
        held.moving.retain(|id, shows| {
            let prepared = layers.get(id).is_some_and(|cache| cache.used == frame);
            if !prepared && layers.contains_key(id) {
                shifted.push(*shows);
            }
            prepared
        });
    }
    /// Layer `id`'s items but its texts drawn in device space.
    #[cold]
    #[inline(never)]
    pub(crate) fn leave_device_texts(
        &self,
        id: NodeId,
        items: &mut Vec<zgx::scene::PaintItem<'_>>,
    ) {
        let Some(texts) = (self.device_texts.as_ref()).and_then(|held| held.layers.get(&id)) else {
            return;
        };
        items.retain(|item| !texts.iter().any(|text| text.id == item.id));
    }
    /// Keep `texts` as `id`'s (none: it draws its texts in its layer).
    /// Whether that changed what it drew before.
    #[cold]
    #[inline(never)]
    pub(crate) fn set_device_texts(
        &mut self,
        id: NodeId,
        texts: Option<Box<[DeviceText]>>,
    ) -> bool {
        let kept = self.device_texts.as_ref().and_then(|d| d.layers.get(&id));
        let same = match (kept, &texts) {
            (Some(kept), Some(texts)) => kept == texts,
            (None, None) => true,
            _ => false,
        };
        match texts {
            Some(texts) => {
                let held = self.device_texts.get_or_insert_with(Default::default);
                held.layers.insert(id, texts);
            }
            None => {
                if let Some(held) = &mut self.device_texts {
                    held.layers.remove(&id);
                }
            }
        }
        !same
    }
    /// Layers gone from the scene let their texts go, and all of it once
    /// none is left.
    #[cold]
    #[inline(never)]
    pub(crate) fn prune_device_texts(&mut self, scene: &Scene) {
        let layers = &self.layers;
        if let Some(held) = &mut self.device_texts {
            held.layers
                .retain(|id, _| scene.contains(*id) && layers.contains_key(id));
            held.moving
                .retain(|id, _| scene.contains(*id) && layers.contains_key(id));
            if held.layers.is_empty() && held.moving.is_empty() {
                self.device_texts = None;
            }
        }
    }
    /// The glyphs of layer `id`'s device-space texts, over its composite:
    /// `map` takes its points to this target's (its corner at `root`), each
    /// glyph's outline through it, on this target's pixels, under `clip`.
    #[cold]
    #[inline(never)]
    pub(crate) fn push_device_texts(
        &mut self,
        id: NodeId,
        root: Rect,
        map: zgx::affine::Projective,
        clip: Rect,
        (quads, draws): (&mut Vec<Quad>, &mut Vec<Draw>),
        stats: &mut GpuStats,
    ) -> Result<(), GpuError> {
        let Some(map) = map.affine() else {
            return Ok(());
        };
        let Some(texts) = (self.device_texts.as_ref())
            .and_then(|held| held.layers.get(&id))
            .cloned()
        else {
            return Ok(());
        };
        let scale = self.scale;
        let linear = [map.a, map.b, map.c, map.d];
        // Lines kept level (a mirror, an uneven scale, a shear across): its
        // rows on whole pixels, as Skia's subpixel glyphs step across alone.
        let aligned = map.b == 0.;
        let start = quads.len() as u32;
        let (fonts, cache) = (self.fonts.clone(), self.text_cache.clone());
        for text in texts.iter() {
            let color = rgba(text.color, 1.);
            // On macOS thickened for its colour, as its text is there.
            let smoothing = text::smoothing(text.color);
            let ox = root.x + text.at.0;
            let mut places = Vec::new();
            {
                let mut fonts = fonts.borrow_mut();
                let mut cache = cache.borrow_mut();
                let laid = cache.layout_plain(
                    &mut fonts,
                    &text.text,
                    text.size,
                    &text.font,
                    Some(text.wrap),
                );
                let mut runs = laid.runs(Some(text.height));
                while let Some(run) = runs.next() {
                    // Laid out at the window's scale, as Blink lays it out,
                    // its row on a whole pixel of the layer's own space (from
                    // its corner, which the map puts on one), as Chrome puts
                    // it; then taken through the map.
                    let normal = text.font.line_height.is_normal();
                    let below =
                        text::turned_baseline(&run, runs.last_strut(), scale, normal, text.canvas);
                    let row = root.y + (text.at.1 * scale + below).round() / scale;
                    for glyph in run.glyphs {
                        let x = ox + glyph.x + glyph.font_size * glyph.x_offset;
                        let y = row + glyph.y - glyph.font_size * glyph.y_offset;
                        let key = glyph.physical((0., 0.), scale).cache_key;
                        places.push((key, map.point(x, y)));
                    }
                }
            }
            for (key, (x, y)) in places {
                if key.flags.contains(cosmic_text::CacheKeyFlags::INLINE_BOX) {
                    continue;
                }
                // On a quarter pixel, as Skia's subpixel glyphs: across
                // alone where the map keeps lines level, its rows on whole
                // pixels as an upright text's baseline.
                let (ix, x_bin) = cosmic_text::SubpixelBin::new(x * scale);
                let (iy, y_bin) = match aligned {
                    true => ((y * scale).round() as i32, cosmic_text::SubpixelBin::Zero),
                    false => cosmic_text::SubpixelBin::new(y * scale),
                };
                let key = text::smoothed(
                    CacheKey {
                        x_bin,
                        y_bin,
                        ..key
                    },
                    smoothing,
                );
                let Some(entry) = self.device_glyph(key, linear, stats)? else {
                    continue;
                };
                let placed = Glyph {
                    key,
                    run: 0,
                    x: ix as f32,
                    y: iy as f32,
                    // On a whole device pixel (`ix`).
                    local: 0.,
                };
                let cached = glyph_quad(&placed, entry, scale, self.atlas_size, color);
                // (A colour glyph's own colours, as `COLOR_GLYPH` says.)
                place_text_quads(quads, &[cached], 0., 0., cached.rect, 0., |cached| {
                    match cached.paint[2] > 0. {
                        true => [1., 1., 1., color[3]],
                        false => color,
                    }
                });
            }
        }
        if quads.len() as u32 > start {
            draws.push(Draw {
                shading: Shading::Full,
                start,
                end: quads.len() as u32,
                clip,
                bounds: quad_bounds(&quads[start as usize..]),
                source: TextureSource::Atlas,
                blur: None,
            });
        }
        Ok(())
    }
    /// `key`'s glyph through `linear` (the map's, this target's scale in the
    /// key's size) in the atlas, rasterized on a miss.
    fn device_glyph(
        &mut self,
        key: CacheKey,
        linear: [f32; 4],
        stats: &mut GpuStats,
    ) -> Result<Option<AtlasEntry>, GpuError> {
        let bits = linear.map(f32::to_bits);
        let held = self.device_texts.as_mut().expect("asked for its texts");
        let slot = match held.matrices.iter().position(|m| *m == bits) {
            Some(slot) => slot,
            None => {
                if held.matrices.len() >= MATRICES {
                    held.matrices.clear();
                    self.entries.retain(|key, _| key.words[1] >> 16 == 0);
                }
                let held = self.device_texts.as_mut().expect("kept above");
                held.matrices.push(bits);
                held.matrices.len() - 1
            }
        };
        let mut atlas_key = AtlasKey::from(key);
        atlas_key.words[1] |= (slot as u32 + 1) << 16;
        if let Some(entry) = self.entries.get(&atlas_key) {
            return Ok(*entry);
        }
        if self.entries.len() >= 8192 {
            return Ok(None);
        }
        let offset = (key.x_bin.as_float(), key.y_bin.as_float());
        let image = text::glyph_image_transformed(
            &mut self.swash,
            &mut self.fonts.borrow_mut(),
            key,
            linear,
            offset,
        );
        let Some(image) = image.filter(|i| i.placement.width > 0 && i.placement.height > 0) else {
            self.entries.insert(atlas_key, None);
            return Ok(None);
        };
        let p = image.placement;
        let cell_width = p.width + 2;
        let (x, y) = self.atlas_cell(p.width, p.height, |rgba| {
            let row_start = |row: u32| ((row + 1) * cell_width + 1) as usize * 4;
            match image.content {
                SwashContent::Color => {
                    let bytes = p.width as usize * 4;
                    for (row, texels) in image.data.chunks_exact(bytes).enumerate() {
                        let start = row_start(row as u32);
                        rgba[start..start + bytes].copy_from_slice(texels);
                    }
                }
                _ => {
                    for (row, alphas) in image.data.chunks_exact(p.width as usize).enumerate() {
                        let start = row_start(row as u32);
                        for (texel, alpha) in
                            rgba[start..].as_chunks_mut::<4>().0.iter_mut().zip(alphas)
                        {
                            texel.copy_from_slice(&[255, 255, 255, *alpha]);
                        }
                    }
                }
            }
        })?;
        let entry = AtlasEntry {
            x,
            y,
            width: p.width,
            height: p.height,
            left: p.left,
            top: p.top,
            color: matches!(image.content, SwashContent::Color),
        };
        self.entries.insert(atlas_key, Some(entry));
        stats.glyph_uploads += 1;
        Ok(Some(entry))
    }
}
