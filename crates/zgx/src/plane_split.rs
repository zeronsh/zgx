//! The planes of a 3D context (`Scene::set_preserve_3d`) in the order
//! Chrome paints them, its `cc::BspTree`: the first plane splits the others
//! into those on its near side and those on its far side, each side
//! ordered so in turn, and a plane crossing it is cut in two, a part on
//! each side, so a card standing out of a floor shows above it and hides
//! below it.
//!
//! Planes are cut only along a line level or upright in their own box,
//! where their parts are boxes (a picture's part is a part of its quad): a
//! card turned about one axis, crossing a plane square to it, is. One cut
//! slantwise, or that can't be cut (not a layer of its own), lies whole on
//! the side its centre is on, as every plane did before.

use crate::affine::Solid;

/// A child of a 3D context to order (`order`).
pub(crate) struct Plane {
    /// Its box's points (its top left at 0, 0) to the screen, undivided.
    pub(crate) map: Solid,
    /// Its box's width and height.
    pub(crate) size: (f64, f64),
    /// Whether it may paint in parts (`PaintExtras::piece`).
    pub(crate) cuttable: bool,
}

/// A plane's part to paint, from the farthest: the plane's index and the
/// part of its box (x0, y0, x1, y1, from its top left), open (infinite) on
/// a side not cut.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Part {
    pub(crate) index: usize,
    pub(crate) crop: [f32; 4],
}

/// A side's distance under which a point lies on a plane, in pixels.
const ON: f64 = 1e-3;

/// `planes` from the farthest, crossing ones cut (see the module).
pub(crate) fn order(planes: &[Plane]) -> Vec<Part> {
    let whole = |index: usize| {
        let (w, h) = planes[index].size;
        Piece {
            index,
            rect: [0., 0., w, h],
        }
    };
    let mut out = Vec::with_capacity(planes.len() + 2);
    build(planes, (0..planes.len()).map(whole).collect(), &mut out);
    out.into_iter()
        .map(|piece| {
            let (w, h) = planes[piece.index].size;
            let [x0, y0, x1, y1] = piece.rect;
            let open = |value: f64, edge: f64, past: f32| match value == edge {
                true => past,
                false => value as f32,
            };
            Part {
                index: piece.index,
                crop: [
                    open(x0, 0., f32::NEG_INFINITY),
                    open(y0, 0., f32::NEG_INFINITY),
                    open(x1, w, f32::INFINITY),
                    open(y1, h, f32::INFINITY),
                ],
            }
        })
        .collect()
}

#[derive(Clone, Copy, Debug)]
struct Piece {
    index: usize,
    rect: [f64; 4],
}

enum Side {
    Near,
    Far,
    On,
    /// Cut in two: its near part and its far part.
    Cut(Piece, Piece),
}

impl Piece {
    /// Its corners on the screen, divided (x, y, depth); none where one
    /// lies at or behind the eye.
    fn corners(self, planes: &[Plane]) -> Option<[[f64; 3]; 4]> {
        let map = planes[self.index].map;
        let [x0, y0, x1, y1] = self.rect;
        let mut out = [[0.; 3]; 4];
        for (corner, (x, y)) in out.iter_mut().zip([(x0, y0), (x1, y0), (x1, y1), (x0, y1)]) {
            let [px, py, pz, pw] = map.apply(x, y);
            if pw.is_nan() || pw <= 1e-6 {
                return None;
            }
            *corner = [px / pw, py / pw, pz / pw];
        }
        Some(out)
    }
    /// Its plane on the screen: a unit normal and its distance from the
    /// origin; none edge on to nothing (no area) or behind the eye.
    fn plane(self, planes: &[Plane]) -> Option<([f64; 3], f64)> {
        let c = self.corners(planes)?;
        let (u, v) = (sub(c[1], c[0]), sub(c[3], c[0]));
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let length = dot(n, n).sqrt();
        if length.is_nan() || length <= 1e-9 {
            return None;
        }
        let n = n.map(|value| value / length);
        Some((n, dot(n, c[0])))
    }
    /// Which side of plane (`n`, `k`) it lies on.
    fn side(self, planes: &[Plane], (n, k): ([f64; 3], f64)) -> Side {
        let by_centre = |planes: &[Plane]| {
            let [x0, y0, x1, y1] = self.rect;
            let [px, py, pz, pw] = planes[self.index].map.apply((x0 + x1) / 2., (y0 + y1) / 2.);
            match n[0] * px + n[1] * py + n[2] * pz - k * pw >= 0. {
                true => Side::Near,
                false => Side::Far,
            }
        };
        let Some(corners) = self.corners(planes) else {
            return by_centre(planes);
        };
        let distances = corners.map(|c| dot(n, c) - k);
        let near = distances.iter().any(|d| *d > ON);
        let far = distances.iter().any(|d| *d < -ON);
        match (near, far) {
            (false, false) => Side::On,
            (true, false) => Side::Near,
            (false, true) => Side::Far,
            (true, true) => match planes[self.index].cuttable {
                true => self
                    .cut(planes, (n, k))
                    .unwrap_or_else(|| by_centre(planes)),
                false => by_centre(planes),
            },
        }
    }
    /// Cut by plane (`n`, `k`) along a line level or upright in its box.
    /// Its signed distance times w is linear in its box's points, so the
    /// line is where that is 0.
    fn cut(self, planes: &[Plane], (n, k): ([f64; 3], f64)) -> Option<Side> {
        let map = planes[self.index].map;
        let f = |x: f64, y: f64| {
            let [px, py, pz, pw] = map.apply(x, y);
            n[0] * px + n[1] * py + n[2] * pz - k * pw
        };
        let [x0, y0, x1, y1] = self.rect;
        let at = f(x0, y0);
        let (a, b) = ((f(x1, y0) - at) / (x1 - x0), (f(x0, y1) - at) / (y1 - y0));
        let part = |rect| Piece {
            index: self.index,
            rect,
        };
        // Upright: x where it is 0; level: y.
        let (low, high, low_near) = if b.abs() <= a.abs() * 1e-4 {
            let x = x0 - at / a;
            if !(x > x0 + ON && x < x1 - ON) {
                return None;
            }
            (part([x0, y0, x, y1]), part([x, y0, x1, y1]), a < 0.)
        } else if a.abs() <= b.abs() * 1e-4 {
            let y = y0 - at / b;
            if !(y > y0 + ON && y < y1 - ON) {
                return None;
            }
            (part([x0, y0, x1, y]), part([x0, y, x1, y1]), b < 0.)
        } else {
            return None;
        };
        Some(match low_near {
            true => Side::Cut(low, high),
            false => Side::Cut(high, low),
        })
    }
}

/// `pieces` from the farthest into `out`: the first's plane splits the
/// rest, its far side painted first (the eye is on the side its normal's
/// depth points to).
fn build(planes: &[Plane], pieces: Vec<Piece>, out: &mut Vec<Piece>) {
    let mut pieces = pieces.into_iter();
    let Some(root) = pieces.next() else { return };
    let Some(plane) = root.plane(planes) else {
        // Edge on, or behind the eye: it shows nothing to split by.
        out.push(root);
        build(planes, pieces.collect(), out);
        return;
    };
    let (mut near, mut far, mut on) = (Vec::new(), Vec::new(), Vec::new());
    for piece in pieces {
        match piece.side(planes, plane) {
            Side::Near => near.push(piece),
            Side::Far => far.push(piece),
            Side::On => on.push(piece),
            Side::Cut(near_part, far_part) => {
                near.push(near_part);
                far.push(far_part);
            }
        }
    }
    let (first, last) = match plane.0[2] >= 0. {
        true => (far, near),
        false => (near, far),
    };
    build(planes, first, out);
    out.push(root);
    out.extend(on);
    build(planes, last, out);
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(size: (f64, f64)) -> Plane {
        Plane {
            map: Solid::IDENTITY,
            size,
            cuttable: true,
        }
    }

    /// A 100-wide card turned about its upright middle: its right side
    /// toward the eye (CSS's `rotateY(-60deg)`), crossing the floor at 0.
    fn turned(radians: f32) -> Plane {
        Plane {
            map: Solid::translation(-50., 0.)
                .then(Solid::rotate_y(radians))
                .then(Solid::translation(50., 0.)),
            size: (100., 40.),
            cuttable: true,
        }
    }

    #[test]
    fn a_card_crossing_a_floor_paints_its_far_half_under_it() {
        let parts = order(&[flat((200., 100.)), turned(-60f32.to_radians())]);
        let inf = f32::INFINITY;
        // Its left half is behind the floor: under it; its right over it.
        assert_eq!(parts.len(), 3, "{parts:?}");
        assert_eq!(parts[0].index, 1);
        assert_eq!(parts[1].index, 0);
        assert_eq!(parts[2].index, 1);
        let ((far, near), cut) = ((parts[0].crop, parts[2].crop), 50.);
        assert_eq!([far[0], far[1], far[3]], [-inf, -inf, inf]);
        assert!((far[2] - cut).abs() < 1e-3, "{far:?}");
        assert!((near[0] - cut).abs() < 1e-3, "{near:?}");
        assert_eq!([near[1], near[2], near[3]], [-inf, inf, inf]);
        assert_eq!(parts[1].crop, [-inf, -inf, inf, inf]);
    }

    #[test]
    fn planes_apart_paint_far_to_near_uncut() {
        let lifted = |z: f64| Plane {
            map: Solid::translation_3d(0., 0., z),
            ..flat((50., 50.))
        };
        let parts = order(&[lifted(10.), lifted(-10.), lifted(5.)]);
        let indices: Vec<usize> = parts.iter().map(|part| part.index).collect();
        assert_eq!(indices, [1, 2, 0]);
        assert!(parts.iter().all(|part| part.crop[0] == f32::NEG_INFINITY));
    }

    #[test]
    fn a_card_that_cant_be_cut_lies_whole_by_its_centre() {
        let card = Plane {
            cuttable: false,
            ..turned(-60f32.to_radians())
        };
        let parts = order(&[flat((200., 100.)), card]);
        assert_eq!(parts.len(), 2);
    }
}
