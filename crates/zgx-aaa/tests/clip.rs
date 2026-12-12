//! A clipped fill is the unclipped fill's window, byte for byte.
use zgx_aaa::{FillRule, Mask, Verb, fill};

/// A small deterministic generator (xorshift), for paths a test can name.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    /// In `lo..hi`, to a 64th of a pixel.
    fn coord(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (self.next() % ((hi - lo) as u64 * 64)) as f32 / 64.
    }
    fn int(&mut self, lo: i32, hi: i32) -> i32 {
        lo + (self.next() % (hi - lo) as u64) as i32
    }
}

/// A path of one to three contours of lines, quadratics and cubics.
fn path(rng: &mut Rng) -> (Vec<[f32; 2]>, Vec<Verb>) {
    let (mut points, mut verbs) = (Vec::new(), Vec::new());
    let point = |rng: &mut Rng| [rng.coord(-20., 120.), rng.coord(-20., 120.)];
    for _ in 0..1 + rng.next() % 3 {
        points.push(point(rng));
        verbs.push(Verb::Move);
        for _ in 0..2 + rng.next() % 5 {
            let (verb, n) = match rng.next() % 3 {
                0 => (Verb::Line, 1),
                1 => (Verb::Quad, 2),
                _ => (Verb::Cubic, 3),
            };
            for _ in 0..n {
                points.push(point(rng));
            }
            verbs.push(verb);
        }
        verbs.push(Verb::Close);
    }
    (points, verbs)
}

/// The coverage of `mask` at device pixel (`x`, `y`), 0 off it.
fn at(mask: &Mask, x: i32, y: i32) -> u8 {
    let (cx, cy) = (x - mask.left, y - mask.top);
    if cx < 0 || cy < 0 || cx >= mask.width as i32 || cy >= mask.height as i32 {
        return 0;
    }
    mask.data[(cy as u32 * mask.width + cx as u32) as usize]
}

#[test]
fn a_clipped_fill_is_the_unclipped_fills_window() {
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    // Wider than 32 pixels: filled by the run blitter, scanned clipped
    // (smaller ones are filled whole and cropped).
    let mut scanned = 0;
    for case in 0..400 {
        let (points, verbs) = path(&mut rng);
        let rule = match case % 2 {
            0 => FillRule::NonZero,
            _ => FillRule::EvenOdd,
        };
        let whole = fill(&points, &verbs, rule, None);
        scanned += usize::from(whole.width > 32);
        let (l, t) = (rng.int(-30, 100), rng.int(-30, 100));
        let clip = [l, t, l + rng.int(1, 80), t + rng.int(1, 80)];
        let cut = fill(&points, &verbs, rule, Some(clip));
        // Its bounds: the whole mask's, cut to the clip.
        if !cut.data.is_empty() {
            assert!(
                cut.left >= clip[0].max(whole.left)
                    && cut.top >= clip[1].max(whole.top)
                    && cut.left + cut.width as i32 <= clip[2]
                    && cut.top + cut.height as i32 <= clip[3],
                "case {case}: {:?} past {clip:?}",
                (cut.left, cut.top, cut.width, cut.height)
            );
        }
        for y in clip[1]..clip[3] {
            for x in clip[0]..clip[2] {
                assert_eq!(
                    at(&cut, x, y),
                    at(&whole, x, y),
                    "case {case} ({rule:?}), pixel ({x}, {y}), clip {clip:?}"
                );
            }
        }
    }
    assert!(scanned > 300, "only {scanned} scanned clipped");
}
