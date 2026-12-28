//! The art pack, unpacked: meshes by name, materials, and the animations.

use crate::materials::{self, Figure, FigureLook, FigureMaterial, Stone, StoneLook, StoneMaterial};
use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology, VertexAttributeValues, skinning::SkinnedMeshInverseBindposes},
    prelude::*,
};
use das_art::{Pack, Shape, pose::Pose};
use std::collections::HashMap;

pub static PACK: &[u8] = include_bytes!("../../../assets/art.pack");

#[derive(Resource)]
pub struct Library {
    pub pack: Pack,
    pub rest: Pose,
    pub binds: Handle<SkinnedMeshInverseBindposes>,
    /// For architecture and furniture that never moves.
    pub stone: Handle<StoneMaterial>,
    /// The Keeper's ground: drier, cleaner and brighter. And the same, marked.
    pub yard: Handle<StoneMaterial>,
    pub marked: Handle<StoneMaterial>,
    /// Ground nobody has claimed: cold, and hardly there.
    pub wild: Handle<StoneMaterial>,
    slabs: HashMap<&'static str, Handle<Mesh>>,
    /// For furniture that moves, breaks or burns.
    pub thing: Handle<FigureMaterial>,
    /// Relief of every kind of surface, one layer each.
    detail: Handle<Image>,
    props: HashMap<&'static str, Handle<Mesh>>,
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
    mut binds: ResMut<Assets<SkinnedMeshInverseBindposes>>,
) {
    let pack = match Pack::decode(PACK) {
        Ok(p) => p,
        // Embedded at build time, so this is a broken build rather than a broken install.
        Err(e) => panic!("{e}"),
    };
    let detail = images.add(materials::detail_textures(512));
    let mut weathered = |moss: LinearRgba, look: Vec4, tint: Vec4, cast: Vec4| {
        stones.add(StoneMaterial {
            base: StandardMaterial::default(),
            extension: Stone { look: StoneLook { moss, look, tint, cast }, detail: detail.clone() },
        })
    };
    let stone = weathered(
        LinearRgba::new(0.040, 0.052, 0.022, 0.38),
        Vec4::new(1.0, 0.18, 2.6, 5.0),
        Vec4::ZERO,
        Vec4::ONE,
    );
    let dry = Vec4::new(1.0, -1.4, 3.5, 4.0);
    let bare = LinearRgba::new(0.05, 0.06, 0.02, 0.22);
    let yard = weathered(bare, dry, Vec4::ZERO, Vec4::new(0.84, 0.78, 0.74, 0.55));
    let wild = weathered(bare, dry, Vec4::ZERO, Vec4::new(0.40, 0.46, 0.56, 0.62));
    let marked = weathered(bare, dry, Vec4::new(0.16, 0.42, 0.95, 0.55), Vec4::new(1.0, 1.0, 1.0, 0.8));
    let bound: Vec<Mat4> = pack.joints.iter().map(das_art::Joint::inverse_bind).collect();
    let hand = |n: &str| pack.joint(n).unwrap_or_default();
    commands.insert_resource(Library {
        rest: Pose::rest(&pack),
        binds: binds.add(SkinnedMeshInverseBindposes::from(bound)),
        stone,
        yard,
        marked,
        wild,
        slabs: HashMap::new(),
        thing: figures.add(figure_material(&detail, LinearRgba::new(0.35, 0.45, 0.55, 0.10), 2.4)),
        detail,
        props: HashMap::new(),
        clips: HashMap::new(),
        hand_r: hand("handslot.r"),
        hand_l: hand("handslot.l"),
        pack,
    });
}

fn figure_material(detail: &Handle<Image>, rim: LinearRgba, glow: f32) -> FigureMaterial {
    FigureMaterial {
        base: StandardMaterial {
            reflectance: 0.4,
            // Lets the shader cut holes in the dying. Nothing else is see-through.
            alpha_mode: AlphaMode::Mask(0.01),
            double_sided: true,
            cull_mode: None,
            ..default()
        },
        extension: Figure {
            look: FigureLook {
                rim,
                ash: LinearRgba::new(3.2, 0.8, 0.12, 1.0),
                look: Vec4::new(1.0, glow, 0.0, 0.0),
            },
            detail: detail.clone(),
        },
    }
}

/// Linear paint, with roughness in alpha.
pub fn paint(c: [u8; 4]) -> [f32; 4] {
    let l = LinearRgba::from(Srgba::rgb_u8(c[0], c[1], c[2]));
    [l.red, l.green, l.blue, f32::from(c[3]) / 255.0]
}

/// Kind of surface before the point, openness to light after it.
pub fn surface(s: [u8; 2], light: f32) -> f32 {
    f32::from(s[0]) + (f32::from(s[1]) / 255.0 * light).clamp(0.0, 1.0) * 0.96 + 0.02
}

/// Turns a packed shape into a mesh. Skinned if the shape is. It remembers its
/// own unposed positions, so the detail on a sleeve stays on the sleeve.
pub fn mesh(shape: &Shape) -> Mesh {
    let rest: Vec<[f32; 2]> = shape.positions.iter().map(|p| [p[0], p[1]]).collect();
    let more: Vec<[f32; 2]> =
        shape.positions.iter().zip(&shape.surface).map(|(p, s)| [p[2], surface(*s, 1.0)]).collect();
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, shape.positions.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, shape.normals.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, rest)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, more)
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_COLOR,
            shape.colors.iter().map(|c| paint(*c)).collect::<Vec<_>>(),
        )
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

/// A packed shape as the stone material wants it.
fn slab(shape: &Shape) -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, shape.positions.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, shape.normals.clone())
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_UV_0,
            shape.surface.iter().map(|s| [surface(*s, 1.0), 1.0]).collect::<Vec<_>>(),
        )
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_COLOR,
            shape.colors.iter().map(|c| paint(*c)).collect::<Vec<_>>(),
        )
        .with_inserted_indices(Indices::U32(shape.indices.clone()))
}

impl Library {
    /// A figure's material: how its edges catch light, and how hard it glows.
    pub fn skin(&self, rim: LinearRgba, glow: f32) -> FigureMaterial {
        figure_material(&self.detail, rim, glow)
    }

    /// A named prop's mesh. Missing names draw nothing and say so.
    pub fn prop(&mut self, meshes: &mut Assets<Mesh>, name: &'static str) -> Handle<Mesh> {
        let pack = &self.pack;
        self.props
            .entry(name)
            .or_insert_with(|| {
                pack.prop(name).map_or_else(
                    || {
                        error!("no prop called {name} in the art pack");
                        Handle::default()
                    },
                    |p| meshes.add(mesh(&p.shape.open())),
                )
            })
            .clone()
    }

    /// The same shape for the stone material, which wants other coordinates.
    pub fn slab(&mut self, meshes: &mut Assets<Mesh>, name: &'static str) -> Handle<Mesh> {
        let pack = &self.pack;
        self.slabs
            .entry(name)
            .or_insert_with(|| {
                pack.prop(name).map_or_else(
                    || {
                        error!("no prop called {name} in the art pack");
                        Handle::default()
                    },
                    |p| meshes.add(slab(&p.shape.open())),
                )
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_embedded_pack_is_current() {
        let pack = Pack::decode(PACK).expect("run `das-tools forge-art assets/art.pack`");
        assert_eq!(pack.joints.len(), 30);
        assert!(pack.figure("Warden").is_some() && pack.prop("wall_a").is_some());
        for c in &pack.clips {
            assert_eq!(c.turns.len(), usize::from(c.frames) * pack.joints.len(), "{}", c.name);
        }
    }

    #[test]
    fn surface_keeps_kind_and_light_apart() {
        for kind in 0..8u8 {
            for light in [0u8, 128, 255] {
                let s = surface([kind, light], 1.0);
                assert_eq!(s.floor() as u8, kind);
                assert!((s.fract() - 0.02 - f32::from(light) / 255.0 * 0.96).abs() < 1e-3);
            }
        }
    }
}
