//! The art pack, unpacked: meshes and materials by name, and the animations.

use crate::materials::{self, Figure, FigureLook, FigureMaterial, Stone, StoneLook, StoneMaterial};
use bevy::{
    asset::RenderAssetUsages,
    image::{CompressedImageFormats, ImageSampler, ImageType},
    mesh::{Indices, PrimitiveTopology, VertexAttributeValues, skinning::SkinnedMeshInverseBindposes},
    prelude::*,
};
use das_art::{Pack, Shape, pose::Pose};
use std::collections::HashMap;

static PACK: &[u8] = include_bytes!("../../../assets/art.pack");

/// Recolours a painted texture, so one model can serve several roles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grade {
    pub saturation: f32,
    pub brightness: f32,
    pub tint: [f32; 3],
    /// Moves one band of hues: from, half-width, to (degrees), saturation, value.
    pub swap: Option<(f32, f32, f32, f32, f32)>,
}

impl Grade {
    pub const PLAIN: Self = Self { saturation: 0.9, brightness: 0.9, tint: [1.0; 3], swap: None };
}

/// Stretches the skeleton. The original figures are cute; these are heroes.
/// Each value is (thickness, length).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Build {
    pub leg: (f32, f32),
    pub arm: (f32, f32),
    pub torso: (f32, f32),
    pub head: f32,
    pub hand: f32,
}

impl Build {
    pub const HERO: Self =
        Self { leg: (1.0, 1.5), arm: (1.0, 1.16), torso: (1.0, 1.06), head: 0.7, hand: 0.95 };

    /// Scale of one joint's own geometry.
    fn stretch(&self, joint: &str) -> Vec3 {
        let (w, l) = match joint.split('.').next().unwrap_or_default() {
            "upperleg" | "lowerleg" => self.leg,
            "foot" | "toes" => (self.leg.0, self.leg.0),
            "upperarm" | "lowerarm" => self.arm,
            "wrist" | "hand" => (self.hand, self.hand),
            "hips" | "spine" | "chest" => self.torso,
            "head" => (self.head, self.head),
            _ => (1.0, 1.0),
        };
        Vec3::new(w, l, w)
    }
}

/// A skeleton with its proportions applied.
#[derive(Clone)]
pub struct Frame {
    pub binds: Handle<SkinnedMeshInverseBindposes>,
    /// Multiplies each joint's offset from its parent.
    pub reach: Vec<Vec3>,
}

#[derive(Resource)]
pub struct Library {
    pub pack: Pack,
    pub rest: Pose,
    /// Material for architecture and furniture that never moves, per texture.
    pub stone: Vec<Handle<StoneMaterial>>,
    /// Raw rock behind the walls.
    pub earth: Handle<StoneMaterial>,
    /// For furniture that moves, breaks or burns, per texture.
    pub thing: Vec<Handle<FigureMaterial>>,
    props: HashMap<&'static str, (Handle<Mesh>, u8)>,
    clips: HashMap<&'static str, usize>,
    pub hand_r: usize,
    pub hand_l: usize,
}

pub fn plugin(app: &mut App) {
    app.add_systems(PreStartup, unpack);
}

fn unpack(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut stones: ResMut<Assets<StoneMaterial>>,
    mut figures: ResMut<Assets<FigureMaterial>>,
) {
    let pack = match Pack::decode(PACK) {
        Ok(p) => p,
        // Embedded at build time, so this is a broken build rather than a broken install.
        Err(e) => panic!("{e}"),
    };
    let detail = images.add(materials::detail_texture(512));
    let mut stone = Vec::new();
    let mut thing = Vec::new();
    for i in 0..pack.textures.len() {
        let image = images.add(paint(&pack, i, Grade { saturation: 0.86, brightness: 0.92, ..Grade::PLAIN }));
        stone.push(stones.add(StoneMaterial {
            base: StandardMaterial { base_color_texture: Some(image.clone()), ..default() },
            extension: Stone {
                look: StoneLook {
                    tint: LinearRgba::rgb(1.02, 0.97, 0.98),
                    moss: LinearRgba::new(0.045, 0.085, 0.03, 0.85),
                    look: Vec4::new(0.9, 0.35, 2.2, 0.62),
                },
                detail: detail.clone(),
            },
        }));
        thing.push(figures.add(figure_material(image, LinearRgba::new(0.4, 0.5, 0.8, 0.15), 0.7)));
    }
    let earth = stones.add(StoneMaterial {
        base: StandardMaterial { base_color: Color::srgb(0.24, 0.215, 0.21), ..default() },
        extension: Stone {
            look: StoneLook {
                tint: LinearRgba::WHITE,
                moss: LinearRgba::new(0.03, 0.05, 0.02, 0.6),
                look: Vec4::new(1.0, -1.0, 6.0, 0.8),
            },
            detail,
        },
    });
    let hand = |n: &str| pack.joint(n).unwrap_or_default();
    commands.insert_resource(Library {
        rest: Pose::rest(&pack),
        stone,
        earth,
        thing,
        props: HashMap::new(),
        clips: HashMap::new(),
        hand_r: hand("handslot.r"),
        hand_l: hand("handslot.l"),
        pack,
    });
}

pub fn figure_material(image: Handle<Image>, rim: LinearRgba, roughness: f32) -> FigureMaterial {
    FigureMaterial {
        base: StandardMaterial {
            base_color_texture: Some(image),
            perceptual_roughness: roughness,
            reflectance: 0.4,
            // Lets the shader cut holes in the dying. Nothing else is see-through.
            alpha_mode: AlphaMode::Mask(0.01),
            double_sided: true,
            cull_mode: None,
            ..default()
        },
        extension: Figure { look: FigureLook { rim, ash: LinearRgba::new(3.2, 0.8, 0.12, 1.0) } },
    }
}

/// Decodes a texture and recolours it.
pub fn paint(pack: &Pack, index: usize, grade: Grade) -> Image {
    let texture = &pack.textures[index];
    let mut image = Image::from_buffer(
        &texture.png,
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::linear(),
        RenderAssetUsages::RENDER_WORLD,
    )
    .unwrap_or_else(|e| {
        error!("texture {} is unreadable: {e}", texture.name);
        Image::default()
    });
    let Some(data) = image.data.as_mut() else { return image };
    for px in data.as_chunks_mut::<4>().0 {
        let mut c = Hsva::from(Srgba::rgb_u8(px[0], px[1], px[2]));
        if let Some((from, width, to, saturation, value)) = grade.swap {
            let gap = ((c.hue - from + 180.0).rem_euclid(360.0) - 180.0).abs();
            if gap < width && c.saturation > 0.12 {
                c.hue = to;
                c.saturation = (c.saturation * saturation).min(1.0);
                c.value = (c.value * value).min(1.0);
            }
        }
        c.saturation = (c.saturation * grade.saturation).min(1.0);
        c.value = (c.value * grade.brightness).min(1.0);
        let rgb = Srgba::from(c);
        for (i, v) in [rgb.red, rgb.green, rgb.blue].into_iter().enumerate() {
            px[i] = ((v * grade.tint[i]).clamp(0.0, 1.0) * 255.0) as u8;
        }
    }
    image
}

/// Turns a packed shape into a mesh. Skinned if the shape is.
pub fn mesh(shape: &Shape) -> Mesh {
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, shape.positions.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, shape.normals.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, shape.uvs.clone())
        .with_inserted_indices(Indices::U32(shape.indices.clone()));
    if !shape.joints.is_empty() {
        let joints: Vec<[u16; 4]> = shape.joints.iter().map(|j| j.map(u16::from)).collect();
        let weights: Vec<[f32; 4]> = shape
            .weights
            .iter()
            .map(|w| {
                let sum = w.iter().map(|w| f32::from(*w)).sum::<f32>().max(1.0);
                w.map(|w| f32::from(w) / sum)
            })
            .collect();
        mesh.insert_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(joints));
        mesh.insert_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, weights);
    }
    mesh
}

impl Library {
    /// A named prop's mesh and texture. Missing names draw nothing and say so.
    pub fn prop(&mut self, meshes: &mut Assets<Mesh>, name: &'static str) -> (Handle<Mesh>, u8) {
        let pack = &self.pack;
        self.props
            .entry(name)
            .or_insert_with(|| match pack.prop(name) {
                Some(p) => (meshes.add(mesh(&p.shape)), p.texture),
                None => {
                    error!("no prop called {name} in the art pack");
                    (Handle::default(), 0)
                }
            })
            .clone()
    }

    pub fn clip(&mut self, name: &'static str) -> usize {
        let pack = &self.pack;
        *self.clips.entry(name).or_insert_with(|| {
            pack.clip(name).unwrap_or_else(|| {
                error!("no animation called {name} in the art pack");
                0
            })
        })
    }

    pub fn frame(&self, build: &Build, binds: &mut Assets<SkinnedMeshInverseBindposes>) -> Frame {
        let stretch: Vec<Vec3> = self.pack.joints.iter().map(|j| build.stretch(&j.name)).collect();
        let bound: Vec<Mat4> = self
            .pack
            .joints
            .iter()
            .zip(&stretch)
            .map(|(j, s)| Mat4::from_scale(*s) * j.inverse_bind())
            .collect();
        // Longer legs lift the hips by as much as they grew.
        let lift = |name: &str| {
            let legs: f32 = ["lowerleg.l", "foot.l"]
                .iter()
                .filter_map(|n| self.pack.joint(n))
                .map(|i| self.pack.joints[i].at().y)
                .sum();
            let hips = self.pack.joint(name).map_or(1.0, |i| self.pack.joints[i].at().y).max(0.01);
            (hips + legs * (build.leg.1 - 1.0) - 0.11 * (build.torso.1 - 1.0)) / hips
        };
        let reach = self
            .pack
            .joints
            .iter()
            .map(|j| match j.parent {
                _ if j.name == "hips" => Vec3::new(1.0, lift("hips"), 1.0),
                Some(p) => stretch[usize::from(p)],
                None => Vec3::ONE,
            })
            .collect();
        Frame { binds: binds.add(SkinnedMeshInverseBindposes::from(bound)), reach }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_embedded_pack_is_current() {
        let pack = Pack::decode(PACK).expect("run `das-tools bake-art`");
        assert_eq!(pack.joints.len(), 23);
        assert!(pack.figure("Knight").is_some() && pack.prop("wall").is_some());
        for c in &pack.clips {
            assert_eq!(c.turns.len(), usize::from(c.frames) * pack.joints.len(), "{}", c.name);
        }
    }
}
