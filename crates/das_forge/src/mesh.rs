//! From clay to triangles: finds the surface of a form, then removes the
//! triangles nobody would miss.

use crate::form::Form;
use glam::{IVec3, UVec3, Vec3};
use std::collections::{BinaryHeap, HashMap};

#[derive(Default, Clone)]
pub struct Skin {
    pub points: Vec<Vec3>,
    pub faces: Vec<[u32; 3]>,
}

const BLOCK: i32 = 8;

/// Surface nets: one point in each cell the surface passes through, joined
/// across every edge it crosses.
pub fn skin(form: &Form, step: f32) -> Skin {
    let lo = form.lo - step * 1.5;
    let size = ((form.hi + step * 1.5 - lo) / step).ceil().as_ivec3() + 1;
    let blocks = (size + BLOCK - 1) / BLOCK;
    let mut cells: HashMap<IVec3, u32> = HashMap::new();
    let mut out = Skin::default();
    let mut edges: Vec<(IVec3, usize, bool)> = Vec::new();
    let place = |c: IVec3| lo + c.as_vec3() * step;
    let reach = BLOCK as f32 * step * 0.87 * 1.5 + step;
    let n = (BLOCK + 1) as usize;
    let mut field = vec![0.0f32; n * n * n];
    for bz in 0..blocks.z {
        for by in 0..blocks.y {
            for bx in 0..blocks.x {
                let base = IVec3::new(bx, by, bz) * BLOCK;
                if form.at(place(base) + BLOCK as f32 * step * 0.5).abs() > reach * 1.4 {
                    continue;
                }
                for z in 0..n {
                    for y in 0..n {
                        for x in 0..n {
                            field[(z * n + y) * n + x] =
                                form.at(place(base + IVec3::new(x as i32, y as i32, z as i32)));
                        }
                    }
                }
                let get = |c: IVec3| field[((c.z as usize * n) + c.y as usize) * n + c.x as usize];
                for z in 0..BLOCK {
                    for y in 0..BLOCK {
                        for x in 0..BLOCK {
                            let c = IVec3::new(x, y, z);
                            let mut sum = Vec3::ZERO;
                            let mut count = 0.0;
                            for (axis, (u, w)) in [(1, 2), (2, 0), (0, 1)].into_iter().enumerate() {
                                for k in 0..4 {
                                    let mut a = c;
                                    a[u] += k & 1;
                                    a[w] += k >> 1;
                                    let mut b = a;
                                    b[axis] += 1;
                                    let (da, db) = (get(a), get(b));
                                    if (da < 0.0) != (db < 0.0) {
                                        let t = da / (da - db);
                                        sum += a.as_vec3() + (b - a).as_vec3() * t;
                                        count += 1.0;
                                        if k == 0 {
                                            edges.push((base + c, axis, da < 0.0));
                                        }
                                    }
                                }
                            }
                            if count > 0.0 {
                                cells.insert(base + c, out.points.len() as u32);
                                out.points.push(place(base) + sum / count * step);
                            }
                        }
                    }
                }
            }
        }
    }
    for (c, axis, inside) in edges {
        let (u, w) = [(1, 2), (2, 0), (0, 1)][axis];
        let mut eu = IVec3::ZERO;
        eu[u] = 1;
        let mut ew = IVec3::ZERO;
        ew[w] = 1;
        let ring = [c - eu - ew, c - ew, c, c - eu].map(|q| cells.get(&q).copied());
        let [Some(a), Some(b), Some(d), Some(e)] = ring else { continue };
        let quad = if inside { [a, b, d, e] } else { [a, e, d, b] };
        out.faces.push([quad[0], quad[1], quad[2]]);
        out.faces.push([quad[0], quad[2], quad[3]]);
    }
    // Pull points onto the true surface, which sharpens what the grid blurred.
    for p in &mut out.points {
        for _ in 0..2 {
            let d = form.at(*p);
            *p -= form.slope(*p, step * 0.3) * d.clamp(-step * 0.5, step * 0.5);
        }
    }
    out
}

/// Drops crumbs: pieces joined to nothing and too small to matter.
pub fn sweep(s: Skin, least: usize) -> Skin {
    fn root(up: &mut [u32], mut i: u32) -> u32 {
        while up[i as usize] != i {
            up[i as usize] = up[up[i as usize] as usize];
            i = up[i as usize];
        }
        i
    }
    let mut up: Vec<u32> = (0..s.points.len() as u32).collect();
    for [a, b, c] in &s.faces {
        let a = root(&mut up, *a);
        for o in [*b, *c] {
            let o = root(&mut up, o);
            up[o as usize] = a;
        }
    }
    let mut count = vec![0usize; s.points.len()];
    for f in &s.faces {
        count[root(&mut up, f[0]) as usize] += 1;
    }
    let faces = s.faces.into_iter().filter(|f| count[root(&mut up, f[0]) as usize] >= least).collect();
    Skin { points: s.points, faces }
}

/// Sum of squared distances to planes, as a symmetric matrix.
#[derive(Clone, Copy, Default)]
struct Quadric([f64; 10]);

impl Quadric {
    fn plane(n: Vec3, at: Vec3, weight: f32) -> Self {
        let n = n.as_dvec3();
        let d = -n.dot(at.as_dvec3());
        let w = f64::from(weight);
        Self(
            [
                n.x * n.x,
                n.x * n.y,
                n.x * n.z,
                n.x * d,
                n.y * n.y,
                n.y * n.z,
                n.y * d,
                n.z * n.z,
                n.z * d,
                d * d,
            ]
            .map(|c| c * w),
        )
    }

    fn plus(self, o: Self) -> Self {
        let mut r = self;
        for (a, b) in r.0.iter_mut().zip(o.0) {
            *a += b;
        }
        r
    }

    fn cost(&self, p: Vec3) -> f64 {
        let (x, y, z) = (f64::from(p.x), f64::from(p.y), f64::from(p.z));
        let q = &self.0;
        q[0] * x * x
            + 2.0 * (q[1] * x * y + q[2] * x * z + q[3] * x)
            + q[4] * y * y
            + 2.0 * (q[5] * y * z + q[6] * y)
            + q[7] * z * z
            + 2.0 * q[8] * z
            + q[9]
    }
}

struct Fold {
    cost: f64,
    a: u32,
    b: u32,
    stamp: (u32, u32),
    to: Vec3,
}

impl PartialEq for Fold {
    fn eq(&self, o: &Self) -> bool {
        self.cmp(o).is_eq()
    }
}
impl Eq for Fold {}
impl PartialOrd for Fold {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Fold {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        o.cost.total_cmp(&self.cost)
    }
}

/// Folds edges away until `faces` are left, cheapest first. No edge grows past
/// `longest`, because colour and shadow are kept in the corners.
pub fn reduce(s: Skin, faces: usize, longest: f32) -> Skin {
    let mut points = s.points;
    let mut tris = s.faces;
    let mut around: Vec<Vec<u32>> = vec![Vec::new(); points.len()];
    let mut quadric = vec![Quadric::default(); points.len()];
    for (i, t) in tris.iter().enumerate() {
        let [a, b, c] = t.map(|i| points[i as usize]);
        let n = (b - a).cross(c - a);
        let area = n.length();
        let q = Quadric::plane(n.normalize_or_zero(), a, area);
        for v in t {
            quadric[*v as usize] = quadric[*v as usize].plus(q);
            around[*v as usize].push(i as u32);
        }
    }
    let mut stamp = vec![0u32; points.len()];
    let mut alive = tris.len();
    let mut dead = vec![false; tris.len()];
    let mut heap = BinaryHeap::new();
    let fold = |a: u32, b: u32, points: &[Vec3], quadric: &[Quadric], stamp: &[u32]| {
        let (pa, pb) = (points[a as usize], points[b as usize]);
        let q = quadric[a as usize].plus(quadric[b as usize]);
        let len = pa.distance(pb);
        if len > longest {
            return None;
        }
        let (cost, to) = [pa, pb, (pa + pb) * 0.5]
            .map(|p| (q.cost(p), p))
            .into_iter()
            .min_by(|x, y| x.0.total_cmp(&y.0))?;
        // A little weight on length, so flat ground folds evenly.
        let cost = cost + f64::from(len * len * len * len) * 0.02;
        Some(Fold { cost, a, b, stamp: (stamp[a as usize], stamp[b as usize]), to })
    };
    for t in &tris {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            if a < b {
                heap.extend(fold(a, b, &points, &quadric, &stamp));
            }
        }
    }
    while alive > faces {
        let Some(f) = heap.pop() else { break };
        let (a, b) = (f.a as usize, f.b as usize);
        if stamp[a] != f.stamp.0 || stamp[b] != f.stamp.1 {
            continue;
        }
        // Refuse if any face would flip over or vanish to a line.
        let flips = |v: usize, other: u32| {
            around[v].iter().filter(|t| !dead[**t as usize]).any(|t| {
                let t = tris[*t as usize];
                if t.contains(&other) {
                    return false;
                }
                let old = t.map(|i| points[i as usize]);
                let new = t.map(|i| if i as usize == v { f.to } else { points[i as usize] });
                let n = |p: [Vec3; 3]| (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
                n(old).dot(n(new)) < 0.35
            })
        };
        if flips(a, f.b) || flips(b, f.a) {
            continue;
        }
        points[a] = f.to;
        quadric[a] = quadric[a].plus(quadric[b]);
        stamp[a] += 1;
        stamp[b] = u32::MAX;
        let moved = std::mem::take(&mut around[b]);
        for t in moved {
            if dead[t as usize] {
                continue;
            }
            let tri = &mut tris[t as usize];
            if tri.contains(&f.a) {
                dead[t as usize] = true;
                alive -= 1;
            } else {
                for i in tri.iter_mut() {
                    if *i == f.b {
                        *i = f.a;
                    }
                }
                around[a].push(t);
            }
        }
        around[a].retain(|t| !dead[*t as usize]);
        let mut near: Vec<u32> =
            around[a].iter().flat_map(|t| tris[*t as usize]).filter(|i| *i != f.a).collect();
        near.sort_unstable();
        near.dedup();
        for n in near {
            heap.extend(fold(f.a, n, &points, &quadric, &stamp));
        }
    }
    let mut to = vec![u32::MAX; points.len()];
    let mut out = Skin::default();
    for (t, gone) in tris.iter().zip(dead) {
        if gone {
            continue;
        }
        out.faces.push(t.map(|i| {
            if to[i as usize] == u32::MAX {
                to[i as usize] = out.points.len() as u32;
                out.points.push(points[i as usize]);
            }
            to[i as usize]
        }));
    }
    out.faces.retain(|t| {
        let u = UVec3::from_array(*t);
        u.x != u.y && u.y != u.z && u.x != u.z
    });
    out
}
