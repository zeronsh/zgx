//! Bounded retained SVG pixels, shared by GPU and software renderers.
//!
//! Rasters are keyed by what they show (source, tint, `currentColor` and
//! pixel size), not by node: every copy of an icon shares one raster (and one atlas cell), and a
//! row a virtual list mounts again finds its icons already rasterized.
use crate::GpuError;
use std::{collections::HashMap, sync::Arc};
use zgx::{
    image::ImageData,
    scene::{NodeId, NodeKind, Scene},
    svg::SvgData,
};
const MAX_ENTRIES: usize = 1024;
/// Rasters no node shows any more, kept (least recently used first out) for
/// rows that scroll back into view.
const UNUSED_BUDGET: usize = 256 * 1024;
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Key {
    source_id: u64,
    tint: Option<[u8; 4]>,
    /// What `currentColor` paints.
    color: Option<[u8; 4]>,
    /// The scale its points are drawn at (`f32::to_bits`): its viewport is
    /// its pixels at that scale.
    scale: u32,
    width: u32,
    height: u32,
}
struct Entry {
    image: Arc<ImageData>,
    used: u64,
    /// Nodes showing this raster.
    users: u32,
}
struct Shown {
    key: Key,
    transformed: Arc<ImageData>,
}
/// Rasterized SVGs by source, size and tint, shared between the nodes
/// showing them; unused ones are kept within a byte budget.
#[derive(Default)]
pub struct SvgCache {
    entries: HashMap<Key, Entry>,
    nodes: HashMap<NodeId, Shown>,
    bytes: usize,
    clock: u64,
    rasterizations: u64,
}
impl SvgCache {
    /// Let go of nodes that are gone, and drop unused rasters past the budget.
    pub fn retain(&mut self, scene: &Scene) {
        let entries = &mut self.entries;
        self.nodes.retain(|node, shown| {
            let live = shows_svg(scene, *node);
            if !live && let Some(entry) = entries.get_mut(&shown.key) {
                entry.users -= 1;
            }
            live
        });
        self.trim();
    }
    /// `retain` for the nodes `changed` alone (`Scene::resource_changes`).
    pub fn retain_changed(&mut self, scene: &Scene, changed: &[NodeId]) {
        let mut gone = false;
        for &node in changed {
            if !self.nodes.contains_key(&node) || shows_svg(scene, node) {
                continue;
            }
            let shown = self.nodes.remove(&node).expect("looked up above");
            if let Some(entry) = self.entries.get_mut(&shown.key) {
                entry.users -= 1;
            }
            gone = true;
        }
        if gone {
            self.trim();
        }
    }
    /// Drop unused rasters past the budget, the least recently used first.
    fn trim(&mut self) {
        let mut unused: Vec<_> = self
            .entries
            .iter()
            .filter(|(_, e)| e.users == 0)
            .map(|(key, e)| (e.used, e.image.pixels().len(), *key))
            .collect();
        unused.sort_unstable_by_key(|&(used, ..)| std::cmp::Reverse(used));
        let mut kept = 0;
        for (_, bytes, key) in unused {
            if kept + bytes > UNUSED_BUDGET {
                self.entries.remove(&key);
                self.bytes -= bytes;
            } else {
                kept += bytes;
            }
        }
    }
    /// A window at rest: the rasters no node shows go. An icon shown again is
    /// rasterized again.
    pub fn rest(&mut self) {
        let bytes = &mut self.bytes;
        self.entries.retain(|_, entry| {
            if entry.users == 0 {
                *bytes -= entry.image.pixels().len();
            }
            entry.users > 0
        });
        self.entries.shrink_to_fit();
        self.nodes.shrink_to_fit();
    }
    /// The image ids of the rasters it holds.
    pub fn image_ids(&self) -> impl Iterator<Item = u64> + '_ {
        self.entries.values().map(|e| e.image.id())
    }
    /// The bytes its rasters take.
    pub fn bytes(&self) -> usize {
        self.bytes
    }
    /// How many rasterizations it has done.
    pub fn rasterizations(&self) -> u64 {
        self.rasterizations
    }
    /// `svg` rasterized for `node` at its size and scale, from the cache while
    /// unchanged.
    pub fn get(
        &mut self,
        node: NodeId,
        source: &Arc<SvgData>,
        width: f32,
        height: f32,
        scale: f32,
    ) -> Result<Arc<ImageData>, GpuError> {
        if ![width, height, scale]
            .iter()
            .all(|v| v.is_finite() && *v > 0.)
        {
            return Err(GpuError("invalid SVG size".into()));
        }
        // Whole pixels, a box snapped to them (24 points at 1.25x, 30
        // pixels, can come back 30.000002) taking no extra one: a raster a
        // pixel larger than its quad is drawn resampled, soft.
        let (width, height) = (
            (width * scale - 1e-3).ceil().max(1.) as u32,
            (height * scale - 1e-3).ceil().max(1.) as u32,
        );
        if (u64::from(width) * u64::from(height))
            .checked_mul(4)
            .is_none_or(|bytes| bytes > 32 * 1024 * 1024)
        {
            return Err(GpuError("SVG raster exceeds 32 MiB".into()));
        }
        self.clock = self.clock.wrapping_add(1);
        let key = Key {
            source_id: source.source_id(),
            tint: source.tint().map(|c| [c.0, c.1, c.2, c.3]),
            color: source.color().map(|c| [c.0, c.1, c.2, c.3]),
            scale: scale.to_bits(),
            width,
            height,
        };
        if let Some(shown) = self.nodes.get_mut(&node)
            && shown.key == key
            && let Some(entry) = self.entries.get_mut(&key)
        {
            entry.used = self.clock;
            if shown.transformed.transform() != source.transform() {
                shown.transformed = Arc::new(entry.image.transformed(source.transform()));
            }
            return Ok(shown.transformed.clone());
        }
        if !self.entries.contains_key(&key) {
            let image = self.rasterize(source, width, height, scale)?;
            let bytes = image.pixels().len();
            while (self.bytes + bytes > 32 * 1024 * 1024 || self.entries.len() >= MAX_ENTRIES)
                && !self.entries.is_empty()
            {
                let victim = *self.entries.iter().min_by_key(|(_, e)| e.used).unwrap().0;
                self.bytes -= self.entries.remove(&victim).unwrap().image.pixels().len();
                self.nodes.retain(|_, shown| shown.key != victim);
            }
            self.bytes += bytes;
            self.entries.insert(
                key,
                Entry {
                    image,
                    used: 0,
                    users: 0,
                },
            );
        }
        let entry = self.entries.get_mut(&key).expect("raster");
        entry.used = self.clock;
        entry.users += 1;
        let transformed = if source.transform() == entry.image.transform() {
            entry.image.clone()
        } else {
            Arc::new(entry.image.transformed(source.transform()))
        };
        let previous = self.nodes.insert(
            node,
            Shown {
                key,
                transformed: transformed.clone(),
            },
        );
        if let Some(previous) = previous
            && let Some(entry) = self.entries.get_mut(&previous.key)
        {
            entry.users -= 1;
        }
        Ok(transformed)
    }
    fn rasterize(
        &mut self,
        source: &SvgData,
        width: u32,
        height: u32,
        scale: f32,
    ) -> Result<Arc<ImageData>, GpuError> {
        // Its viewport: the box, in points, its pixels cover.
        let viewport = (width as f32 / scale, height as f32 / scale);
        let image = crate::assets::decode_svg_in(
            source.bytes(),
            width,
            height,
            source.color(),
            Some(viewport),
        )?;
        self.rasterizations += 1;
        let Some(color) = source.tint() else {
            return Ok(image);
        };
        let mut pixels = image.pixels().to_vec();
        for p in pixels.as_chunks_mut::<4>().0 {
            p[0] = color.0;
            p[1] = color.1;
            p[2] = color.2;
            p[3] = ((u16::from(p[3]) * u16::from(color.3) + 127) / 255) as u8;
        }
        Ok(Arc::new(
            ImageData::new(width, height, pixels).map_err(|e| GpuError(e.into()))?,
        ))
    }
}

// They rasterize SVG documents.
#[cfg(all(test, feature = "svg"))]
mod tests {
    use super::*;
    #[test]
    fn unchanged_svg_reuses_transformed_handle_without_rasterization() {
        let mut scene = Scene::new(100., 100.);
        let source=Arc::new(SvgData::new(&b"<svg xmlns='http://www.w3.org/2000/svg' width='10' height='10'><rect width='10' height='10' fill='red'/></svg>"[..]).unwrap());
        let node = scene.append(
            scene.root(),
            NodeKind::Svg(source.clone()),
            Default::default(),
        );
        let mut cache = SvgCache::default();
        let first = cache.get(node, &source, 20., 20., 1.).unwrap();
        let second = cache.get(node, &source, 20., 20., 1.).unwrap();
        assert!(Arc::ptr_eq(&first, &second));
        let rotated = Arc::new(source.transformed(zgx::affine::Affine::rotation(0.5)));
        let third = cache.get(node, &rotated, 20., 20., 1.).unwrap();
        assert!(!Arc::ptr_eq(&first, &third));
        let fourth = cache.get(node, &rotated, 20., 20., 1.).unwrap();
        assert!(Arc::ptr_eq(&third, &fourth));
        assert_eq!(cache.rasterizations(), 1);
    }
    /// An SVG's gradients dithered as Chrome's (Skia's 8×8 ordered dither),
    /// in phase with its raster's own pixels: halfway between two levels,
    /// its first pixel, where the pattern is lowest, rounds down, (7, 7),
    /// where it is highest, up, and the pattern repeats every 8.
    #[test]
    fn svg_gradients_dither_from_their_rasters_first_pixel() {
        let mut scene = Scene::new(100., 100.);
        // Across 200000 units, three levels apart: half a level over 200 here.
        let source = Arc::new(
            SvgData::new(
                &b"<svg xmlns='http://www.w3.org/2000/svg' width='16' height='16'>\
                <linearGradient id='g' gradientUnits='userSpaceOnUse' x1='0' y1='-100000' x2='0' y2='100000'>\
                <stop offset='0' stop-color='rgb(199,0,0)'/><stop offset='1' stop-color='rgb(202,0,0)'/>\
                </linearGradient><rect width='16' height='16' fill='url(#g)'/></svg>"[..],
            )
            .unwrap(),
        );
        let node = scene.append(
            scene.root(),
            NodeKind::Svg(source.clone()),
            Default::default(),
        );
        let image = SvgCache::default()
            .get(node, &source, 16., 16., 1.)
            .unwrap();
        let red = |x: usize, y: usize| image.pixels()[(y * 16 + x) * 4];
        assert_eq!((red(0, 0), red(7, 7)), (200, 201));
        let (mut low, mut high) = (0, 0);
        for y in 0..16 {
            for x in 0..16 {
                assert_eq!(red(x, y), red(x % 8, y % 8), "at ({x}, {y})");
                match red(x, y) {
                    200 => low += 1,
                    201 => high += 1,
                    other => panic!("{other} at ({x}, {y})"),
                }
            }
        }
        assert!(low >= 96 && high >= 96, "dithered: {low} and {high}");
    }
    /// A gradient of one colour, dithered, is tiny-skia's fill of that
    /// colour, pixel for pixel: covering what it covers and blended over
    /// what is there as it blends (the dither never moves a whole level).
    /// Filled, radial, a dashed stroke, a hairline, and translucent over the
    /// rest.
    #[test]
    fn svg_gradients_cover_and_blend_as_tiny_skias_fills() {
        let draw = |paint: [&str; 3]| {
            let doc = format!(
                "<svg xmlns='http://www.w3.org/2000/svg' width='32' height='32'>\
                <linearGradient id='a'><stop offset='0' stop-color='rgb(200,40,90)'/>\
                <stop offset='1' stop-color='rgb(200,40,90)'/></linearGradient>\
                <radialGradient id='b' fx='0.3'><stop offset='0' stop-color='rgb(200,40,90)'/>\
                <stop offset='1' stop-color='rgb(200,40,90)'/></radialGradient>\
                <linearGradient id='t' x2='0' y2='1'>\
                <stop offset='0' stop-color='rgb(200,40,90)' stop-opacity='0.6'/>\
                <stop offset='1' stop-color='rgb(200,40,90)' stop-opacity='0.6'/></linearGradient>\
                <rect x='1' y='1.3' width='10.5' height='7.3' fill='{0}'/>\
                <circle cx='20' cy='8' r='6.3' fill='{1}'/>\
                <path d='M2 14C8 24 16 10 28 20' fill='none' stroke='{0}' stroke-width='2.5' stroke-dasharray='3 2'/>\
                <path d='M2 26L28 30' stroke='{0}' stroke-width='0.5'/>\
                <rect x='4.5' y='4.2' width='20' height='20' fill='{2}'/></svg>",
                paint[0], paint[1], paint[2]
            );
            let mut scene = Scene::new(100., 100.);
            let source = Arc::new(SvgData::new(doc.as_bytes()).unwrap());
            let node = scene.append(
                scene.root(),
                NodeKind::Svg(source.clone()),
                Default::default(),
            );
            let image = SvgCache::default()
                .get(node, &source, 48., 48., 1.)
                .unwrap();
            image.pixels().to_vec()
        };
        let solid = draw([
            "rgb(200,40,90)",
            "rgb(200,40,90)",
            "rgb(200,40,90)' fill-opacity='0.6",
        ]);
        let dithered = draw(["url(#a)", "url(#b)", "url(#t)"]);
        let lit = solid.chunks(4).filter(|p| p[3] > 0).count();
        assert!(lit > 1000, "{lit}");
        let premultiplied = |p: &[u8]| -> [u32; 4] {
            std::array::from_fn(|k| match k {
                3 => p[3] as u32,
                _ => (p[k] as u32 * p[3] as u32 + 127) / 255,
            })
        };
        for (i, (s, d)) in solid.chunks(4).zip(dithered.chunks(4)).enumerate() {
            let (x, y) = (i % 48, i / 48);
            // The hairline (from row 38) a level apart at most: tiny-skia
            // scales its paint by its width before its coverage, rounding
            // twice, where its coverage drawn opaque holds both at once.
            // So is a pixel an edge covers in part: the host's coverage
            // (zgx-aaa) blends a solid paint by hand, and the dither blends
            // as tiny-skia's pipeline does.
            match y < 38 && (s[3] == 0 || s[3] == 255) {
                true => assert_eq!(s, d, "at ({x}, {y})"),
                false => {
                    let (s, d) = (premultiplied(s), premultiplied(d));
                    let apart = s.iter().zip(&d).map(|(s, d)| s.abs_diff(*d)).max();
                    assert!(apart <= Some(1), "at ({x}, {y}): {s:?}, dithered {d:?}");
                }
            }
        }
    }
    /// Dithered, a gradient is tiny-skia's undithered one but for its
    /// rounding (tiny-skia's integer pipeline a level off the exact colour
    /// itself in places): within two levels everywhere, and seldom past
    /// one, across stops (three, unevenly placed, one translucent), spread
    /// by reflecting and repeating, and radial from a focal point off its
    /// centre.
    #[test]
    fn svg_gradients_dithered_are_tiny_skias_within_a_level() {
        let doc = "<svg xmlns='http://www.w3.org/2000/svg' width='40' height='40'>\
            <linearGradient id='r' x2='0.3' spreadMethod='reflect'>\
            <stop offset='0.1' stop-color='#f59e0b'/><stop offset='0.35' stop-color='#10b981'/>\
            <stop offset='0.9' stop-color='#7c3aed' stop-opacity='0.5'/></linearGradient>\
            <radialGradient id='p' fx='0.3' fy='0.35' r='0.3' spreadMethod='repeat'>\
            <stop offset='0' stop-color='#fef3c7'/><stop offset='0.6' stop-color='#1e3a8a'/>\
            <stop offset='1' stop-color='#be185d'/></radialGradient>\
            <rect width='40' height='18' fill='url(#r)'/>\
            <rect y='20' width='40' height='20' fill='url(#p)'/></svg>";
        let tree =
            resvg::usvg::Tree::from_data(doc.as_bytes(), &Default::default(), &Default::default())
                .unwrap();
        let transform = tiny_skia::Transform::from_scale(2., 2.);
        let draw = |dithered: bool| {
            let mut pixmap = tiny_skia::Pixmap::new(80, 80).unwrap();
            match dithered {
                true => resvg::render_dithered(&tree, transform, &mut pixmap.as_mut(), (0, 0)),
                false => resvg::render(&tree, transform, &mut pixmap.as_mut()),
            }
            pixmap.take()
        };
        let (plain, dithered) = (draw(false), draw(true));
        let (mut apart, mut far) = (0, 0);
        for (i, (p, d)) in plain.chunks(4).zip(dithered.chunks(4)).enumerate() {
            let most = p.iter().zip(d).map(|(p, d)| p.abs_diff(*d)).max().unwrap();
            assert!(
                most <= 2,
                "at ({}, {}): {p:?}, dithered {d:?}",
                i % 80,
                i / 80
            );
            apart += usize::from(most > 0);
            far += usize::from(most > 1);
        }
        // Dithered: many a level off tiny-skia's rounding, few two.
        assert!(apart > 80 * 80 / 8, "{apart}");
        assert!(far < 80 * 80 / 50, "{far} two levels apart");
    }
    /// A root `<svg>`'s CSS background is painted over its whole box, as
    /// Chrome paints it: behind its content, and where its view box,
    /// fitted, leaves bands. From `background-color` or the `background`
    /// shorthand (its colour among other words); `none` paints nothing.
    #[test]
    fn a_root_svgs_background_fills_its_box_behind_its_content() {
        let draw = |style: &str| {
            let doc = format!(
                "<svg xmlns='http://www.w3.org/2000/svg' width='72' height='48' viewBox='0 0 40 20' \
                 preserveAspectRatio='xMidYMid meet' style='{style}'>\
                 <rect width='40' height='20' fill='#dc2626'/></svg>"
            );
            let mut scene = Scene::new(100., 100.);
            let source = Arc::new(SvgData::new(doc.as_bytes()).unwrap());
            let node = scene.append(
                scene.root(),
                NodeKind::Svg(source.clone()),
                Default::default(),
            );
            let image = SvgCache::default()
                .get(node, &source, 72., 48., 1.)
                .unwrap();
            let pixels = image.pixels().to_vec();
            // Fitted 1.8x: 72 by 36, a band of 6 above and below.
            move |x: usize, y: usize| -> [u8; 4] {
                std::array::from_fn(|k| pixels[(y * 72 + x) * 4 + k])
            }
        };
        let gray = [0xf4, 0xf4, 0xf5, 255];
        let red = [0xdc, 0x26, 0x26, 255];
        for style in [
            "background:#f4f4f5",
            "background-color: rgb(244, 244, 245)",
            "background: url(none.png) no-repeat rgb(244, 244, 245)",
        ] {
            let at = draw(style);
            for (x, y) in [(0, 0), (36, 2), (71, 47), (70, 44)] {
                assert_eq!(at(x, y), gray, "{style}: band at ({x}, {y})");
            }
            assert_eq!(at(36, 24), red, "{style}: its content on top");
        }
        let at = draw("background: none");
        assert_eq!((at(36, 2)[3], at(36, 24)), (0, red));
    }
    /// A box snapped to whole pixels (24 points at 1.25x: 30 pixels, in
    /// floats a hair over) is rasterized at those pixels, not one more.
    #[test]
    fn a_raster_on_whole_pixels_takes_no_extra_one() {
        let mut scene = Scene::new(100., 100.);
        let source=Arc::new(SvgData::new(&b"<svg xmlns='http://www.w3.org/2000/svg' width='10' height='10'><rect width='10' height='10' fill='red'/></svg>"[..]).unwrap());
        let node = scene.append(
            scene.root(),
            NodeKind::Svg(source.clone()),
            Default::default(),
        );
        let width = 43_f32 / 1.25 - 13. / 1.25;
        let image = SvgCache::default()
            .get(node, &source, width, 24.0002, 1.25)
            .unwrap();
        assert_eq!((image.width(), image.height()), (30, 30));
    }
    #[test]
    fn removed_svg_source_drops_before_next_paint_and_transform_keeps_pixels() {
        let mut scene = Scene::new(100., 100.);
        let bytes:Arc<[u8]>=Arc::from(&b"<svg xmlns='http://www.w3.org/2000/svg' width='10' height='10'><rect width='10' height='10'/></svg>"[..]);
        let source = Arc::new(SvgData::new(bytes.clone()).unwrap());
        let weak = Arc::downgrade(&source);
        let transformed = Arc::new(source.transformed(zgx::affine::Affine::rotation(0.3)));
        let node = scene.append(
            scene.root(),
            NodeKind::Svg(source.clone()),
            Default::default(),
        );
        let mut cache = SvgCache::default();
        let first = cache.get(node, &source, 20., 20., 1.).unwrap();
        scene.set_kind(node, NodeKind::Svg(transformed.clone()));
        drop(source);
        assert!(weak.upgrade().is_none());
        let second = cache.get(node, &transformed, 20., 20., 1.).unwrap();
        assert_eq!(first.id(), second.id());
        assert_eq!(cache.rasterizations(), 1);
        scene.remove(node);
        drop(transformed);
        assert_eq!(
            Arc::strong_count(&bytes),
            1,
            "cache must not keep SVG byte storage alive"
        );
        assert!(
            cache.bytes() > 0,
            "test runs before next render retention pass"
        );
    }
    #[test]
    fn current_color_paints_where_named_and_other_colours_stay() {
        // A green disc, its left half covered by a `currentColor` bar.
        let two_tone = SvgData::new(
            &b"<svg xmlns='http://www.w3.org/2000/svg' width='4' height='4'><rect width='4' height='4' fill='#00ff00'/><rect width='2' height='4' fill='currentColor'/></svg>"[..],
        )
        .unwrap()
        .current_color();
        let blue = zgx::scene::Color(0, 0, 255, 255);
        let mut scene = Scene::new(10., 10.);
        let mut cache = SvgCache::default();
        let mut raster = |data: SvgData| {
            let data = Arc::new(data);
            let node = scene.append(
                scene.root(),
                NodeKind::Svg(data.clone()),
                Default::default(),
            );
            cache.get(node, &data, 4., 4., 1.).unwrap()
        };
        let pixel = |image: &ImageData, x: usize| image.pixels()[x * 4..x * 4 + 4].to_vec();
        let resolved = raster(two_tone.in_text_color(blue));
        assert_eq!(
            pixel(&resolved, 0),
            [0, 0, 255, 255],
            "currentColor: the text colour"
        );
        assert_eq!(
            pixel(&resolved, 3),
            [0, 255, 0, 255],
            "its own colour stays"
        );
        // Another text colour is another raster.
        let red = raster(two_tone.in_text_color(zgx::scene::Color(255, 0, 0, 255)));
        assert_eq!(pixel(&red, 0), [255, 0, 0, 255]);
        // A source not naming it is tinted whole, as before.
        let plain = SvgData::new(
            &b"<svg xmlns='http://www.w3.org/2000/svg' width='4' height='4'><rect width='4' height='4' fill='#00ff00'/></svg>"[..],
        )
        .unwrap()
        .current_color();
        assert_eq!(
            pixel(&raster(plain.in_text_color(blue)), 3),
            [0, 0, 255, 255]
        );
    }
    #[test]
    fn an_svg_fits_its_box_by_its_preserve_aspect_ratio() {
        // A 2:1 document in a 4 by 4 box at 2x (8 by 8 pixels).
        let alpha = |attrs: &str| {
            let source = Arc::new(
                SvgData::new(
                    format!("<svg xmlns='http://www.w3.org/2000/svg' width='2' height='1' {attrs}><rect width='2' height='1'/></svg>")
                        .into_bytes(),
                )
                .unwrap(),
            );
            let mut scene = Scene::new(10., 10.);
            let node = scene.append(
                scene.root(),
                NodeKind::Svg(source.clone()),
                Default::default(),
            );
            let image = SvgCache::default().get(node, &source, 4., 4., 2.).unwrap();
            // Down the middle column: covered or not, row by row.
            (0..8)
                .map(|y| image.pixels()[(y * 8 + 4) * 4 + 3] > 127)
                .collect::<Vec<_>>()
        };
        let rows = |covered: [usize; 2]| {
            (0..8)
                .map(|y| (covered[0]..covered[1]).contains(&y))
                .collect::<Vec<_>>()
        };
        // Whole and centred (the default); stretched; to the top; filled.
        assert_eq!(alpha("viewBox='0 0 2 1'"), rows([2, 6]));
        assert_eq!(
            alpha("viewBox='0 0 2 1' preserveAspectRatio='none'"),
            rows([0, 8])
        );
        assert_eq!(
            alpha("viewBox='0 0 2 1' preserveAspectRatio='xMinYMin meet'"),
            rows([0, 4])
        );
        assert_eq!(
            alpha("viewBox='0 0 2 1' preserveAspectRatio='xMidYMid slice'"),
            rows([0, 8])
        );
        // A size without a viewBox: stretched, as Blink draws an SVG image.
        assert_eq!(alpha(""), rows([0, 8]));
    }
    #[test]
    fn tiny_svg_rasters_obey_entry_count_and_lru_limit() {
        let mut scene = Scene::new(100., 100.);
        let source = Arc::new(
            SvgData::new(&b"<svg xmlns='http://www.w3.org/2000/svg' width='1' height='1'/>"[..])
                .unwrap(),
        );
        let mut cache = SvgCache::default();
        let mut first = None;
        for _ in 0..=MAX_ENTRIES {
            // A distinct source each time: equal ones share a raster.
            let source = Arc::new(SvgData::new(source.bytes().to_vec()).unwrap());
            let node = scene.append(
                scene.root(),
                NodeKind::Svg(source.clone()),
                Default::default(),
            );
            first.get_or_insert(node);
            cache.get(node, &source, 1., 1., 1.).unwrap();
        }
        assert_eq!(cache.entries.len(), MAX_ENTRIES);
        assert_eq!(cache.bytes(), MAX_ENTRIES * 4);
        assert!(!cache.nodes.contains_key(&first.unwrap()));
    }
    #[test]
    fn equal_icons_share_a_raster_that_outlives_a_remount() {
        let mut scene = Scene::new(100., 100.);
        let source = Arc::new(
            SvgData::new(&b"<svg xmlns='http://www.w3.org/2000/svg' width='10' height='10'><rect width='10' height='10'/></svg>"[..])
                .unwrap(),
        );
        let red = Arc::new(source.tinted(zgx::scene::Color(255, 0, 0, 255)));
        let mut cache = SvgCache::default();
        let mount = |scene: &mut Scene, source: &Arc<SvgData>| {
            scene.append(
                scene.root(),
                NodeKind::Svg(source.clone()),
                Default::default(),
            )
        };
        let (a, b, c) = (
            mount(&mut scene, &red),
            mount(&mut scene, &red),
            mount(&mut scene, &source),
        );
        let first = cache.get(a, &red, 10., 10., 2.).unwrap();
        assert!(Arc::ptr_eq(
            &first,
            &cache.get(b, &red, 10., 10., 2.).unwrap()
        ));
        cache.get(c, &source, 10., 10., 2.).unwrap();
        cache.get(c, &source, 10., 10., 1.).unwrap();
        assert_eq!(cache.rasterizations(), 3, "tint and size are distinct");
        // A row scrolled out and back in: its icon is not rasterized again.
        scene.remove(a);
        scene.remove(b);
        cache.retain(&scene);
        assert_eq!(cache.entries.len(), 3, "a small unused raster is kept");
        let again = mount(&mut scene, &red);
        assert_eq!(
            cache.get(again, &red, 10., 10., 2.).unwrap().id(),
            first.id()
        );
        assert_eq!(cache.rasterizations(), 3);
        // Past the budget, rasters no node shows are released.
        scene.remove(again);
        cache.retain(&scene);
        let big = mount(&mut scene, &source);
        cache.get(big, &source, 400., 400., 1.).unwrap();
        scene.remove(big);
        cache.retain(&scene);
        assert_eq!(
            cache.entries.len(),
            3,
            "the large unused raster is released"
        );
        assert!(cache.bytes() < 4096);
        assert_eq!(
            cache.bytes(),
            cache
                .entries
                .values()
                .map(|e| e.image.pixels().len())
                .sum::<usize>()
        );
    }
}
/// Whether `node` is in the scene, showing an SVG.
fn shows_svg(scene: &Scene, node: NodeId) -> bool {
    scene.contains(node) && matches!(scene.kind(node), NodeKind::Svg(_))
}
