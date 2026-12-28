//! Clay. Shapes are distance fields: functions that say how far a point is
//! from a surface. They blend, bend and wear away in ways that polygons never do.

use glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use std::sync::Arc;

type Field = Arc<dyn Fn(Vec3) -> f32 + Send + Sync>;

/// A solid, and a box it is certain to be inside.
#[derive(Clone)]
pub struct Form {
    field: Field,
    pub lo: Vec3,
    pub hi: Vec3,
}

pub fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn hash(p: glam::IVec3, seed: u32) -> f32 {
    let mut h = (p.x as u32).wrapping_mul(374_761_393)
        ^ (p.y as u32).wrapping_mul(668_265_263)
        ^ (p.z as u32).wrapping_mul(2_147_483_647)
        ^ seed.wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h = (h ^ (h >> 15)).wrapping_mul(2_654_435_761);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
}

/// Smooth noise, -1 to 1, about one bump to a unit.
pub fn noise(p: Vec3, seed: u32) -> f32 {
    let c = p.floor();
    let f = p - c;
    let s = f * f * (3.0 - 2.0 * f);
    let c = c.as_ivec3();
    let at = |x, y, z| hash(c + glam::IVec3::new(x, y, z), seed);
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let plane = |z| mix(mix(at(0, 0, z), at(1, 0, z), s.x), mix(at(0, 1, z), at(1, 1, z), s.x), s.y);
    mix(plane(0), plane(1), s.z) * 2.0 - 1.0
}

/// Several sizes of noise on top of each other.
pub fn rough(p: Vec3, seed: u32) -> f32 {
    noise(p, seed) * 0.55 + noise(p * 2.13, seed + 1) * 0.29 + noise(p * 4.41, seed + 2) * 0.16
}

/// Distance to the nearest scattered point, and which point it is. Cells look
/// like cracked mud, scales or cobbles.
pub fn cells(p: Vec3, seed: u32) -> (f32, f32, f32) {
    let c = p.floor().as_ivec3();
    let (mut first, mut second, mut id) = (9.0f32, 9.0f32, 0.0);
    for z in -1..=1 {
        for y in -1..=1 {
            for x in -1..=1 {
                let q = c + glam::IVec3::new(x, y, z);
                let at = q.as_vec3() + v(hash(q, seed), hash(q, seed + 1), hash(q, seed + 2));
                let d = at.distance(p);
                if d < first {
                    second = first;
                    first = d;
                    id = hash(q, seed + 3);
                } else if d < second {
                    second = d;
                }
            }
        }
    }
    (first, second, id)
}

fn smin(a: f32, b: f32, k: f32) -> f32 {
    if k <= 0.0 {
        return a.min(b);
    }
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

impl Form {
    pub fn new(lo: Vec3, hi: Vec3, field: impl Fn(Vec3) -> f32 + Send + Sync + 'static) -> Self {
        Self { field: Arc::new(field), lo, hi }
    }

    pub fn at(&self, p: Vec3) -> f32 {
        (self.field)(p)
    }

    /// The direction away from the surface.
    pub fn slope(&self, p: Vec3, e: f32) -> Vec3 {
        let d = |o: Vec3| self.at(p + o * e) * o;
        (d(v(1., -1., -1.)) + d(v(-1., -1., 1.)) + d(v(-1., 1., -1.)) + d(v(1., 1., 1.)))
            .normalize_or(Vec3::Y)
    }

    fn with(&self, grow: f32, field: impl Fn(Vec3) -> f32 + Send + Sync + 'static) -> Self {
        Self::new(self.lo - grow, self.hi + grow, field)
    }

    /// Joins two forms as if the seam had been smoothed with a thumb.
    pub fn and(&self, o: &Self, k: f32) -> Self {
        let (a, b) = (self.field.clone(), o.field.clone());
        // Far from one of them, the other's box answers cheaply.
        let (al, ah, bl, bh) = (self.lo, self.hi, o.lo, o.hi);
        Self::new(self.lo.min(o.lo) - k * 0.25, self.hi.max(o.hi) + k * 0.25, move |p| {
            let gap = |lo: Vec3, hi: Vec3| (p - p.clamp(lo, hi)).length();
            let (ga, gb) = (gap(al, ah), gap(bl, bh));
            if ga <= gb {
                let da = a(p);
                if gb > da.max(0.0) + k { da } else { smin(da, b(p), k) }
            } else {
                let db = b(p);
                if ga > db.max(0.0) + k { db } else { smin(a(p), db, k) }
            }
        })
    }

    pub fn cut(&self, o: &Self, k: f32) -> Self {
        let (a, b) = (self.field.clone(), o.field.clone());
        self.with(0.0, move |p| -smin(-a(p), b(p), k))
    }

    pub fn within(&self, o: &Self) -> Self {
        let (a, b) = (self.field.clone(), o.field.clone());
        Self::new(self.lo.max(o.lo), self.hi.min(o.hi), move |p| a(p).max(b(p)))
    }

    pub fn swell(&self, by: f32) -> Self {
        let a = self.field.clone();
        self.with(by.max(0.0), move |p| a(p) - by)
    }

    /// Only a skin of the given thickness, centred on the surface.
    pub fn shell(&self, thick: f32) -> Self {
        let a = self.field.clone();
        self.with(thick * 0.5, move |p| a(p).abs() - thick * 0.5)
    }

    /// Pushes the surface about. `f` answers in metres.
    pub fn worn(&self, most: f32, f: impl Fn(Vec3) -> f32 + Send + Sync + 'static) -> Self {
        let a = self.field.clone();
        self.with(most, move |p| {
            let d = a(p);
            if d.abs() > most * 6.0 + 0.05 { d } else { d - f(p) }
        })
    }

    /// Lumps and dents, `size` metres apart and `deep` metres high.
    pub fn lumpy(&self, size: f32, deep: f32, seed: u32) -> Self {
        self.worn(deep, move |p| rough(p / size, seed) * deep)
    }

    pub fn moved(&self, by: Vec3) -> Self {
        let a = self.field.clone();
        Self::new(self.lo + by, self.hi + by, move |p| a(p - by))
    }

    /// Turns about the origin.
    pub fn turned(&self, q: Quat) -> Self {
        let a = self.field.clone();
        let back = q.inverse();
        let (mut lo, mut hi) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for i in 0..8 {
            let c = v(
                if i & 1 == 0 { self.lo.x } else { self.hi.x },
                if i & 2 == 0 { self.lo.y } else { self.hi.y },
                if i & 4 == 0 { self.lo.z } else { self.hi.z },
            );
            lo = lo.min(q * c);
            hi = hi.max(q * c);
        }
        Self::new(lo, hi, move |p| a(back * p))
    }

    pub fn rx(&self, a: f32) -> Self {
        self.turned(Quat::from_rotation_x(a))
    }
    pub fn ry(&self, a: f32) -> Self {
        self.turned(Quat::from_rotation_y(a))
    }
    pub fn rz(&self, a: f32) -> Self {
        self.turned(Quat::from_rotation_z(a))
    }

    pub fn sized(&self, s: f32) -> Self {
        let a = self.field.clone();
        Self::new(self.lo * s, self.hi * s, move |p| a(p / s) * s)
    }

    /// Stretches. Distances are only roughly right afterwards, which is enough.
    pub fn stretched(&self, s: Vec3) -> Self {
        let a = self.field.clone();
        let least = s.min_element();
        Self::new(self.lo * s, self.hi * s, move |p| a(p / s) * least)
    }

    /// The same on the other side of the body.
    pub fn both(&self) -> Self {
        let a = self.field.clone();
        let wide = self.hi.x.abs().max(self.lo.x.abs());
        Self::new(v(-wide, self.lo.y, self.lo.z), v(wide, self.hi.y, self.hi.z), move |p| {
            a(v(p.x.abs(), p.y, p.z))
        })
    }

    pub fn flipped(&self) -> Self {
        let a = self.field.clone();
        Self::new(v(-self.hi.x, self.lo.y, self.lo.z), v(-self.lo.x, self.hi.y, self.hi.z), move |p| {
            a(v(-p.x, p.y, p.z))
        })
    }

    /// Bends space before the form is asked. `grow` is how far anything moves.
    pub fn bent(&self, grow: f32, f: impl Fn(Vec3) -> Vec3 + Send + Sync + 'static) -> Self {
        let a = self.field.clone();
        self.with(grow, move |p| a(f(p)) * 0.8)
    }
}

pub fn egg(c: Vec3, r: Vec3) -> Form {
    Form::new(c - r, c + r, move |p| {
        let q = (p - c) / r;
        let k = q.length();
        // Accurate near the surface and safe elsewhere.
        if k < 1e-4 { -r.min_element() } else { k * (k - 1.0) / (q / r).length() }
    })
}

pub fn ball(c: Vec3, r: f32) -> Form {
    Form::new(c - r, c + r, move |p| p.distance(c) - r)
}

/// A limb: round at both ends, thicker at one.
pub fn limb(a: Vec3, b: Vec3, ra: f32, rb: f32) -> Form {
    Form::new((a - ra).min(b - rb), (a + ra).max(b + rb), move |p| {
        let ab = b - a;
        let t = ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
        p.distance(a + ab * t) - (ra + (rb - ra) * t)
    })
}

/// A limb through several points, each with its own thickness.
pub fn chain(points: &[(Vec3, f32)], k: f32) -> Form {
    let mut all = limb(points[0].0, points[1].0, points[0].1, points[1].1);
    for w in points[1..].windows(2) {
        all = all.and(&limb(w[0].0, w[1].0, w[0].1, w[1].1), k);
    }
    all
}

/// A box with rounded edges. `half` includes the rounding.
pub fn block(c: Vec3, half: Vec3, round: f32) -> Form {
    Form::new(c - half, c + half, move |p| {
        let q = (p - c).abs() - half + round;
        q.max(Vec3::ZERO).length() + q.max_element().min(0.0) - round
    })
}

/// An upright cylinder or cone frustum, from `lo` to `hi`.
pub fn drum(c: Vec3, half: f32, below: f32, above: f32, round: f32) -> Form {
    let r = below.max(above);
    Form::new(c - v(r, half, r), c + v(r, half, r), move |p| {
        let q = p - c;
        let t = (q.y / half * 0.5 + 0.5).clamp(0.0, 1.0);
        let d = Vec2::new(q.xz().length() - (below + (above - below) * t), q.y.abs() - half) + round;
        d.max(Vec2::ZERO).length() + d.max_element().min(0.0) - round
    })
}

/// An upright ring.
pub fn hoop(c: Vec3, r: f32, thick: Vec2) -> Form {
    let o = r + thick.x;
    Form::new(c - v(o, thick.y, o), c + v(o, thick.y, o), move |p| {
        let q = p - c;
        let d = Vec2::new(q.xz().length() - r, q.y) / thick;
        (d.length() - 1.0) * thick.min_element()
    })
}

/// A flat outline given thickness. `outline` is a distance in the xy plane.
pub fn plate(
    lo: Vec2,
    hi: Vec2,
    z: f32,
    half: f32,
    round: f32,
    outline: impl Fn(Vec2) -> f32 + Send + Sync + 'static,
) -> Form {
    Form::new(lo.extend(z - half), hi.extend(z + half), move |p| {
        let d = Vec2::new(outline(p.xy()), (p.z - z).abs() - half) + round;
        d.max(Vec2::ZERO).length() + d.max_element().min(0.0) - round
    })
}

/// Distance to a polygon in the plane.
pub fn poly(points: Vec<Vec2>) -> impl Fn(Vec2) -> f32 + Send + Sync + Clone + 'static {
    move |p| {
        let n = points.len();
        let mut d = f32::MAX;
        let mut inside = false;
        for i in 0..n {
            let (a, b) = (points[i], points[(i + n - 1) % n]);
            let e = b - a;
            let w = p - a;
            d = d.min((w - e * (w.dot(e) / e.length_squared()).clamp(0.0, 1.0)).length_squared());
            let (c1, c2, c3) = (p.y >= a.y, p.y < b.y, e.x * w.y > e.y * w.x);
            if (c1 && c2 && c3) || (!c1 && !c2 && !c3) {
                inside = !inside;
            }
        }
        d.sqrt() * if inside { -1.0 } else { 1.0 }
    }
}

/// Everything given, joined.
pub fn all(forms: impl IntoIterator<Item = Form>, k: f32) -> Form {
    let mut it = forms.into_iter().collect::<Vec<_>>();
    assert!(!it.is_empty(), "nothing to join");
    // Joining in pairs keeps the tree shallow, so far parts are skipped sooner.
    while it.len() > 1 {
        it = it.chunks(2).map(|c| if c.len() == 2 { c[0].and(&c[1], k) } else { c[0].clone() }).collect();
    }
    it.remove(0)
}
