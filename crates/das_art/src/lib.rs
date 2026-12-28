//! The baked art pack: every model and animation in one small file.
//!
//! `das-tools forge-art` sculpts it and the client reads it at start-up.
//! Keeping our own format lets one skeleton and one set of clips serve every
//! figure, and keeps the sculpting tools out of the game.

pub mod pose;

use bitcode::{Decode, Encode};
use glam::{Mat4, Quat, Vec3};

/// Bumped whenever the layout changes, so a stale pack fails loudly.
const VERSION: u16 = 3;

#[derive(Debug, thiserror::Error)]
pub enum PackError {
    #[error("the art pack is damaged: {0}")]
    Damaged(#[from] bitcode::Error),
    #[error("the art pack is version {found}, this build reads {VERSION}; run `das_tools forge-art`")]
    Version { found: u16 },
}

#[derive(Debug, Default, Encode, Decode)]
pub struct Pack {
    pub version: u16,
    pub joints: Vec<Joint>,
    pub clips: Vec<Clip>,
    pub figures: Vec<Figure>,
    pub props: Vec<Prop>,
    pub pictures: Vec<Picture>,
}

/// One bone. Parents always come before children.
#[derive(Debug, Clone, Encode, Decode)]
pub struct Joint {
    pub name: String,
    pub parent: Option<u8>,
    pub at: [f32; 3],
    pub turn: [f32; 4],
    /// Where the bone sits, in model space, in the pose the meshes were made in.
    pub inverse_bind: [f32; 16],
}

/// Evenly spaced frames, quantized. All joints of frame 0, then frame 1...
#[derive(Debug, Clone, Default, Encode, Decode)]
pub struct Clip {
    pub name: String,
    pub seconds: f32,
    pub frames: u16,
    pub turns: Vec<[i16; 4]>,
    /// In ten-thousandths of a metre.
    pub slides: Vec<[i16; 3]>,
}

/// A character. Skinned.
#[derive(Debug, Clone, Encode, Decode)]
pub struct Figure {
    pub name: String,
    /// Metres from floor to crown.
    pub height: f32,
    pub shape: Packed,
}

/// Furniture, architecture and things held in the hand.
#[derive(Debug, Clone, Encode, Decode)]
pub struct Prop {
    pub name: String,
    pub shape: Packed,
}

/// A square picture of a skill or a boon, named after it. Rows of sRGB.
#[derive(Debug, Clone, Default, Encode, Decode)]
pub struct Picture {
    pub name: String,
    pub size: u16,
    pub rgb: Vec<u8>,
}

/// What a surface is made of. The shaders know how each one takes light,
/// and what it looks like up close.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Matter {
    Stone,
    Bone,
    Cloth,
    Iron,
    Flesh,
    Wood,
    /// Gives off light in its own colour.
    Ember,
    Earth,
}

#[derive(Debug, Clone, Default)]
pub struct Shape {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    /// Paint in rgb (sRGB), roughness in alpha.
    pub colors: Vec<[u8; 4]>,
    /// [`Matter`], openness to light, and spare.
    pub surface: Vec<[u8; 2]>,
    pub indices: Vec<u32>,
    /// Empty unless skinned.
    pub joints: Vec<[u8; 4]>,
    pub weights: Vec<[u8; 4]>,
}

/// A [`Shape`] at rest: a third of the size, and accurate to a hair.
#[derive(Debug, Clone, Default, Encode, Decode)]
pub struct Packed {
    lo: [f32; 3],
    unit: f32,
    positions: Vec<[u16; 3]>,
    normals: Vec<[i8; 3]>,
    colors: Vec<[u8; 4]>,
    surface: Vec<[u8; 2]>,
    indices: Vec<u32>,
    joints: Vec<[u8; 4]>,
    weights: Vec<[u8; 4]>,
}

impl From<&Shape> for Packed {
    fn from(s: &Shape) -> Self {
        let points = || s.positions.iter().map(|p| Vec3::from(*p));
        let lo = points().fold(Vec3::INFINITY, Vec3::min);
        let hi = points().fold(Vec3::NEG_INFINITY, Vec3::max);
        let unit = ((hi - lo).max_element() / 65535.0).max(1.0e-7);
        Self {
            lo: lo.to_array(),
            unit,
            positions: points().map(|p| ((p - lo) / unit).round().to_array().map(|c| c as u16)).collect(),
            normals: s.normals.iter().map(|n| n.map(|c| (c * 127.0).round() as i8)).collect(),
            colors: s.colors.clone(),
            surface: s.surface.clone(),
            indices: s.indices.clone(),
            joints: s.joints.clone(),
            weights: s.weights.clone(),
        }
    }
}

impl Packed {
    pub fn open(&self) -> Shape {
        let lo = Vec3::from(self.lo);
        Shape {
            positions: self
                .positions
                .iter()
                .map(|p| (lo + Vec3::from(p.map(f32::from)) * self.unit).to_array())
                .collect(),
            normals: self
                .normals
                .iter()
                .map(|n| Vec3::from(n.map(f32::from)).normalize_or(Vec3::Y).to_array())
                .collect(),
            colors: self.colors.clone(),
            surface: self.surface.clone(),
            indices: self.indices.clone(),
            joints: self.joints.clone(),
            weights: self.weights.clone(),
        }
    }

    pub fn faces(&self) -> usize {
        self.indices.len() / 3
    }
}

impl Pack {
    pub fn encode(mut self) -> Vec<u8> {
        self.version = VERSION;
        bitcode::encode(&self)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, PackError> {
        let pack: Self = bitcode::decode(bytes)?;
        if pack.version != VERSION {
            return Err(PackError::Version { found: pack.version });
        }
        Ok(pack)
    }

    pub fn joint(&self, name: &str) -> Option<usize> {
        self.joints.iter().position(|j| j.name == name)
    }

    pub fn clip(&self, name: &str) -> Option<usize> {
        self.clips.iter().position(|c| c.name == name)
    }

    pub fn figure(&self, name: &str) -> Option<&Figure> {
        self.figures.iter().find(|f| f.name == name)
    }

    pub fn picture(&self, name: &str) -> Option<&Picture> {
        self.pictures.iter().find(|p| p.name == name)
    }

    pub fn prop(&self, name: &str) -> Option<&Prop> {
        self.props.iter().find(|p| p.name == name)
    }
}

impl Joint {
    pub fn inverse_bind(&self) -> Mat4 {
        Mat4::from_cols_array(&self.inverse_bind)
    }

    pub fn at(&self) -> Vec3 {
        Vec3::from(self.at)
    }

    pub fn turn(&self) -> Quat {
        Quat::from_array(self.turn)
    }
}

impl Shape {
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// Adds another shape's triangles.
    pub fn append(&mut self, other: &Self) {
        let base = self.positions.len() as u32;
        self.positions.extend(&other.positions);
        self.normals.extend(&other.normals);
        self.colors.extend(&other.colors);
        self.surface.extend(&other.surface);
        self.joints.extend(&other.joints);
        self.weights.extend(&other.weights);
        self.indices.extend(other.indices.iter().map(|i| i + base));
    }

    pub fn transform(&mut self, by: Mat4) {
        let normal = by.inverse().transpose();
        for p in &mut self.positions {
            *p = by.transform_point3(Vec3::from(*p)).to_array();
        }
        for n in &mut self.normals {
            *n = normal.transform_vector3(Vec3::from(*n)).normalize_or(Vec3::Y).to_array();
        }
    }
}
