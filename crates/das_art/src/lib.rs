//! The baked art pack: every model, animation and texture in one small file.
//!
//! `das_tools bake-art` writes it from the original glTF files and the client
//! reads it at start-up. Keeping our own format lets one skeleton and one set
//! of clips serve every figure, and keeps glTF parsing out of the game.

pub mod pose;

use bitcode::{Decode, Encode};
use glam::{Mat4, Quat, Vec3};

/// Bumped whenever the layout changes, so a stale pack fails loudly.
const VERSION: u16 = 1;

#[derive(Debug, thiserror::Error)]
pub enum PackError {
    #[error("the art pack is damaged: {0}")]
    Damaged(#[from] bitcode::Error),
    #[error("the art pack is version {found}, this build reads {VERSION}; run `das_tools bake-art`")]
    Version { found: u16 },
}

#[derive(Debug, Default, Encode, Decode)]
pub struct Pack {
    pub version: u16,
    pub joints: Vec<Joint>,
    pub clips: Vec<Clip>,
    pub figures: Vec<Figure>,
    pub props: Vec<Prop>,
    pub textures: Vec<Texture>,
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

/// A character in pieces, so that a helmet or a head can be left out or swapped.
#[derive(Debug, Clone, Encode, Decode)]
pub struct Figure {
    pub name: String,
    pub texture: u8,
    pub parts: Vec<Part>,
}

/// A skinned piece of a character.
#[derive(Debug, Clone, Encode, Decode)]
pub struct Part {
    pub name: String,
    pub glows: bool,
    pub shape: Shape,
}

/// Furniture, architecture and things held in the hand.
#[derive(Debug, Clone, Encode, Decode)]
pub struct Prop {
    pub name: String,
    pub texture: u8,
    /// Where a moving part, such as a lid, hinges on its owner.
    pub pivot: [f32; 3],
    pub shape: Shape,
}

#[derive(Debug, Clone, Default, Encode, Decode)]
pub struct Shape {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    /// Empty unless skinned.
    pub joints: Vec<[u8; 4]>,
    pub weights: Vec<[u8; 4]>,
}

/// A PNG file.
#[derive(Debug, Clone, Encode, Decode)]
pub struct Texture {
    pub name: String,
    pub png: Vec<u8>,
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
        self.uvs.extend(&other.uvs);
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
