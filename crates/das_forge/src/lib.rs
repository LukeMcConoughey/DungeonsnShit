//! Sculpts everything in the game: heroes, monsters, weapons, masonry.
//!
//! Each model is a list of [`Piece`]s, which are distance fields ([`form`])
//! with a [`paint::Paint`]. The forge finds their surfaces, thins them out,
//! and works out dirt, wear and shadow from the shapes. The result is one
//! file, `assets/art.pack`. Nothing in it comes from anywhere else, apart
//! from the motion in `assets/motion.bin`.

pub mod arms;
pub mod fiends;
pub mod form;
pub mod heroes;
pub mod keep;
pub mod look;
pub mod mesh;
pub mod paint;
mod pomp;
pub mod rites;
pub mod rooms;
pub mod skeleton;
pub mod spoils;
pub mod stills;
pub mod things;

use das_art::{Figure, Matter, Pack, Packed, Prop, Shape};
use form::Form;
use glam::Vec3;
use paint::Paint;
use skeleton::SKELETON;
use std::sync::{
    Mutex,
    atomic::{AtomicUsize, Ordering},
};

/// Which bones a piece hangs from.
#[derive(Clone)]
pub enum Bind {
    None,
    To(Vec<usize>),
}

pub fn on(bones: &[&str]) -> Bind {
    Bind::To(bones.iter().map(|b| SKELETON.joint(b)).collect())
}

/// One lump of clay with one kind of surface.
#[derive(Clone)]
pub struct Piece {
    pub form: Form,
    pub paint: Paint,
    pub bind: Bind,
    /// Metres between samples.
    pub step: f32,
    /// Triangles allowed.
    pub faces: usize,
}

/// Separate scraps of cloth smaller than this many samples are swept up.
const CRUMB: usize = 420;

/// A model in progress.
#[derive(Clone, Default)]
pub struct Model {
    pub name: String,
    pub skinned: bool,
    pub pieces: Vec<Piece>,
}

impl Model {
    /// A figure, hung on the skeleton.
    /// Allows every piece only this share of its triangles.
    pub fn spare(mut self, share: f32) -> Self {
        for p in &mut self.pieces {
            p.faces = (p.faces as f32 * share) as usize;
        }
        self
    }

    pub fn figure(name: &str) -> Self {
        Self { name: name.to_owned(), skinned: true, pieces: Vec::new() }
    }

    pub fn prop(name: &str) -> Self {
        Self { name: name.to_owned(), ..Self::default() }
    }

    pub fn add(mut self, form: Form, paint: Paint, bind: Bind, step: f32, faces: usize) -> Self {
        self.pieces.push(Piece { form, paint, bind, step, faces });
        self
    }

    /// A piece of something without bones.
    pub fn with(self, form: Form, paint: Paint, step: f32, faces: usize) -> Self {
        self.add(form, paint, Bind::None, step, faces)
    }

    /// The same piece on both sides of the body.
    pub fn pair(self, form: &Form, paint: Paint, bones: &[&str], step: f32, faces: usize) -> Self {
        let swap = |s: &str| s.strip_suffix(".l").map_or(s.to_owned(), |b| format!("{b}.r"));
        let other: Vec<String> = bones.iter().map(|b| swap(b)).collect();
        let other: Vec<&str> = other.iter().map(String::as_str).collect();
        self.add(form.clone(), paint, on(bones), step, faces).add(
            form.flipped(),
            paint,
            on(&other),
            step,
            faces,
        )
    }

    pub fn cast(&self) -> Shape {
        let near = |p: Vec3| {
            let mut d = f32::MAX;
            for piece in &self.pieces {
                let f = &piece.form;
                if (p - p.clamp(f.lo, f.hi)).length() < d.min(0.4) {
                    d = d.min(f.at(p));
                }
            }
            d.min(0.4)
        };
        let mut out = Shape::default();
        for piece in &self.pieces {
            let mut skin = mesh::skin(&piece.form, piece.step);
            if piece.paint.matter == Matter::Cloth {
                skin = mesh::sweep(skin, CRUMB);
            }
            let skin = mesh::reduce(skin, piece.faces, piece.step * 9.0);
            let base = out.positions.len() as u32;
            for p in &skin.points {
                let n = piece.form.slope(*p, piece.step * 0.45);
                let (color, open) = paint::apply(&piece.paint, &piece.form, &near, *p, n, piece.step);
                out.positions.push(p.to_array());
                out.normals.push(n.to_array());
                out.colors.push(color);
                out.surface.push([piece.paint.matter as u8, (open * 255.0) as u8]);
                if let Bind::To(bones) = &piece.bind {
                    let (j, w) = SKELETON.hold(bones, *p);
                    out.joints.push(j);
                    out.weights.push(w);
                }
            }
            out.indices.extend(skin.faces.iter().flatten().map(|i| i + base));
        }
        assert!(
            out.joints.is_empty() || out.joints.len() == out.positions.len(),
            "{} has a piece that hangs from nothing",
            self.name
        );
        out
    }
}

/// Everything there is to make.
pub fn models() -> Vec<Model> {
    let mut all = heroes::all();
    // Monsters come in crowds, and nobody looks at one for long.
    all.extend(
        fiends::all().into_iter().map(|m| if m.name == "King" { m.spare(0.75) } else { m.spare(0.6) }),
    );
    all.extend(arms::all());
    all.extend(rooms::all());
    all.extend(rites::all());
    all.extend(things::all());
    all.extend(keep::all());
    all.extend(pomp::all());
    // One of the things in the pictures also hangs about in the Parish.
    all.extend(stills::subjects().into_iter().filter(|m| m.name == "bell"));
    all
}

/// Does something to each item on every core, and answers in the order given.
pub(crate) fn map<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let done = Mutex::new(Vec::with_capacity(items.len()));
    let cores = std::thread::available_parallelism().map_or(4, usize::from);
    std::thread::scope(|s| {
        for _ in 0..cores {
            s.spawn(|| {
                while let Some((i, item)) = {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    items.get(i).map(|item| (i, item))
                } {
                    let made = f(item);
                    if let Ok(mut d) = done.lock() {
                        d.push((i, made));
                    }
                }
            });
        }
    });
    let mut done = done.into_inner().unwrap_or_default();
    done.sort_by_key(|d| d.0);
    done.into_iter().map(|d| d.1).collect()
}

pub fn cast(models: Vec<Model>) -> Vec<(Model, Shape)> {
    let shapes = map(&models, Model::cast);
    models.into_iter().zip(shapes).collect()
}

pub fn forge() -> Pack {
    let mut pack = Pack { joints: SKELETON.joints.clone(), clips: SKELETON.clips.clone(), ..Pack::default() };
    for (model, shape) in cast(models()) {
        let packed = Packed::from(&shape);
        if model.skinned {
            let height = shape.positions.iter().map(|p| p[1]).fold(0.0, f32::max);
            pack.figures.push(Figure { name: model.name, height, shape: packed });
        } else {
            pack.props.push(Prop { name: model.name, shape: packed });
        }
    }
    pack.pictures = stills::all();
    pack
}
