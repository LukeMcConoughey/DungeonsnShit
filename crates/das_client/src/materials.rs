//! The two custom materials: one for the dungeon, one for everything in it.

use crate::art::{fractal, noise, stretched_noise};
use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    mesh::{MeshTag, MeshVertexBufferLayoutRef},
    pbr::{ExtendedMaterial, MaterialExtension, MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{
        AsBindGroup, Extent3d, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
        TextureDimension, TextureFormat,
    },
    shader::{ShaderRef, load_shader_library},
};
use std::f32::consts::PI;

pub type StoneMaterial = ExtendedMaterial<StandardMaterial, Stone>;
pub type FigureMaterial = ExtendedMaterial<StandardMaterial, Figure>;

#[derive(Clone, Copy, Debug, ShaderType, Reflect)]
pub struct StoneLook {
    pub moss: LinearRgba,
    /// Relief strength, dampness, depth before darkness, brightness of embers.
    pub look: Vec4,
    /// Light it gives off by itself, and how much.
    pub tint: Vec4,
    /// What its paint is multiplied by, and how much of that is left on top of walls.
    pub cast: Vec4,
}

/// Weathers architecture: grain, moss, puddles and darkness below.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Stone {
    #[uniform(100)]
    pub look: StoneLook,
    #[texture(101, dimension = "2d_array")]
    #[sampler(102)]
    pub detail: Handle<Image>,
}

impl MaterialExtension for Stone {
    fn fragment_shader() -> ShaderRef {
        "embedded://dungeons/shaders/stone.wesl".into()
    }
}

#[derive(Clone, Copy, Debug, ShaderType, Reflect)]
pub struct FigureLook {
    pub rim: LinearRgba,
    pub ash: LinearRgba,
    /// Relief strength, brightness of embers, and spare.
    pub look: Vec4,
}

/// Adds edge light, hit flashes, frost, fire and dissolving. Per-entity state
/// travels in `MeshTag`; see [`Condition`].
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Figure {
    #[uniform(100)]
    pub look: FigureLook,
    #[texture(101, dimension = "2d_array")]
    #[sampler(102)]
    pub detail: Handle<Image>,
}

impl MaterialExtension for Figure {
    fn fragment_shader() -> ShaderRef {
        "embedded://dungeons/shaders/figure.wesl".into()
    }

    fn prepass_fragment_shader() -> ShaderRef {
        "embedded://dungeons/shaders/figure.wesl".into()
    }
}

/// Globes, skill plates and the boss bar. See `gauge.wesl` for what each number means.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct GaugeMaterial {
    #[uniform(0)]
    pub gauge: Gauge,
    #[texture(1)]
    #[sampler(2)]
    pub icon: Option<Handle<Image>>,
}

#[derive(Clone, Copy, Debug, PartialEq, ShaderType)]
pub struct Gauge {
    pub color: LinearRgba,
    pub state: Vec4,
    pub kind: Vec4,
}

impl GaugeMaterial {
    fn new(kind: f32, color: LinearRgba, pips: f32) -> Self {
        Self { gauge: Gauge { color, state: Vec4::ZERO, kind: Vec4::new(kind, pips, 0.0, 0.0) }, icon: None }
    }

    pub fn globe(color: LinearRgba) -> Self {
        Self::new(0.0, color, 0.0)
    }

    pub fn skill() -> Self {
        Self::new(1.0, LinearRgba::WHITE, 0.0)
    }

    pub fn bar(color: LinearRgba) -> Self {
        Self::new(2.0, color, 0.0)
    }
}

impl UiMaterial for GaugeMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://dungeons/shaders/gauge.wesl".into()
    }
}

/// Paints everything in [`crate::fx`]. Styles are chosen per vertex.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct SpellMaterial {
    /// x is 1 to add light, 0 to cover.
    #[uniform(0)]
    pub mode: Vec4,
    /// Later layers draw over earlier ones.
    pub bias: f32,
}

impl Material for SpellMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://dungeons/shaders/spell.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    fn depth_bias(&self) -> f32 {
        self.bias
    }

    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// What has happened to a figure, 0 to 1 each.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Condition {
    pub struck: f32,
    pub dissolved: f32,
    pub chilled: f32,
    pub burning: f32,
}

impl Condition {
    pub fn tag(self) -> MeshTag {
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
        MeshTag::new(
            byte(self.struck)
                | byte(self.dissolved) << 8
                | byte(self.chilled) << 16
                | byte(self.burning) << 24,
        )
    }
}

pub fn plugin(app: &mut App) {
    load_shader_library!(app, "shaders/noise.wesl");
    load_shader_library!(app, "shaders/matter.wesl");
    embedded_asset!(app, "shaders/stone.wesl");
    embedded_asset!(app, "shaders/figure.wesl");
    embedded_asset!(app, "shaders/spell.wesl");
    embedded_asset!(app, "shaders/gauge.wesl");
    app.add_plugins((
        MaterialPlugin::<StoneMaterial>::default(),
        MaterialPlugin::<FigureMaterial>::default(),
        MaterialPlugin::<SpellMaterial>::default(),
        UiMaterialPlugin::<GaugeMaterial>::default(),
    ));
}

/// Distance to the nearest of `cells` squared scattered points, and to the edge
/// between it and the next. Repeats every unit.
fn scatter(u: f32, v: f32, cells: i32, seed: u32) -> (f32, f32) {
    let p = Vec2::new(u, v) * cells as f32;
    let home = p.floor().as_ivec2();
    let (mut first, mut second) = (9.0f32, 9.0f32);
    for y in -1..=1 {
        for x in -1..=1 {
            let c = home + IVec2::new(x, y);
            let w = c.rem_euclid(IVec2::splat(cells)).as_vec2();
            let off = Vec2::new(noise(w.x, w.y, cells, seed), noise(w.x, w.y, cells, seed + 1));
            let d = p.distance(c.as_vec2() + off);
            if d < first {
                second = first;
                first = d;
            } else {
                second = second.min(d);
            }
        }
    }
    (first, second - first)
}

/// What each [`das_art::Matter`] looks like close up, as height from 0 to 1.
fn relief(matter: usize, u: f32, v: f32) -> f32 {
    // Noise drawn out along v.
    let grain = |x: i32, y: i32, shift: f32, seed: u32| {
        stretched_noise(u * x as f32 + shift, v * y as f32, IVec2::new(x, y), seed)
    };
    let line = |n: f32, sharp: f32| (1.0 - (n - 0.485).abs() * sharp).clamp(0.0, 1.0);
    match matter {
        // Stone: grain, pits and hairline cracks.
        0 => {
            let pits = noise(u * 46.0, v * 46.0, 46, 17) * noise(u * 23.0, v * 23.0, 23, 29);
            let chisel = grain(64, 9, 0.0, 71);
            fractal(u, v, 7, 91) * 0.8 + chisel * 0.14 + 0.16
                - pits * 0.26
                - line(fractal(u, v, 3, 57), 55.0) * 0.42
        }
        // Bone: porous, split along its length.
        1 => {
            let (hole, _) = scatter(u, v, 22, 3);
            let split = line(grain(9, 2, 0.0, 5) * 0.6 + grain(24, 4, 0.0, 6) * 0.4, 30.0);
            0.72 + fractal(u, v, 6, 7) * 0.3 - (0.34 - hole).max(0.0) * 1.3 - split * 0.4
        }
        // Cloth: a coarse weave gone threadbare.
        2 => {
            let (a, b) = (u * 40.0, v * 40.0);
            let over = (a.floor() + b.floor()) as i32 % 2 == 0;
            let round = |x: f32| (x.fract() * PI).sin();
            let weave =
                if over { round(a) * (0.6 + 0.4 * round(b)) } else { round(b) * (0.6 + 0.4 * round(a)) };
            weave * 0.42 * (0.4 + fractal(u, v, 5, 23)) + fractal(u, v, 4, 21) * 0.62
        }
        // Iron: hammered, pitted and scored.
        3 => {
            let (dent, _) = scatter(u, v, 9, 41);
            let pock = noise(u * 38.0, v * 38.0, 38, 43) * fractal(u, v, 6, 47);
            let score = line(grain(6, 5, v * 30.0, 45), 42.0) * noise(u * 5.0, v * 5.0, 5, 46);
            0.52 + dent.min(0.8) * 0.34 - (pock - 0.26).max(0.0) * 1.7 - score * 0.22
        }
        // Flesh: pores, creases and what runs beneath.
        4 => {
            let (_, crease) = scatter(u, v, 13, 51);
            let vein = line(fractal(u, v, 4, 53), 16.0);
            0.45 + crease.min(0.3) * 0.7 + fractal(u, v, 9, 52) * 0.3 + vein * 0.16
        }
        // Wood and hide: long grain, cracks, knots.
        5 => {
            let wave = grain(5, 3, 0.0, 61) * 1.4;
            let gap = line(grain(13, 2, wave, 63), 26.0);
            0.35 + grain(44, 4, wave * 3.0, 62) * 0.42 + fractal(u, v, 8, 64) * 0.3 - gap * 0.42
        }
        // Embers: crusted.
        6 => fractal(u, v, 8, 67),
        // Earth: clods and grit.
        _ => {
            let (clod, _) = scatter(u, v, 11, 81);
            let (grit, _) = scatter(u, v, 31, 83);
            (0.75 - clod).max(0.0) * 0.6 + (0.6 - grit).max(0.0) * 0.35 + fractal(u, v, 6, 85) * 0.45
        }
    }
    .clamp(0.0, 1.0)
}

/// How many kinds of surface there are.
const KINDS: usize = 8;

/// One kind of surface with all its smaller copies: slope in rg, height in b,
/// and slow variation in a.
fn detail_layer(kind: usize, size: u32) -> Vec<u8> {
    let s = size as i32;
    let at = |x: i32, y: i32| (x.rem_euclid(s) as f32 / size as f32, y.rem_euclid(s) as f32 / size as f32);
    let high: Vec<f32> = (0..s * s)
        .map(|i| {
            let (u, v) = at(i % s, i / s);
            relief(kind, u, v)
        })
        .collect();
    let height = |x: i32, y: i32| high[(y.rem_euclid(s) * s + x.rem_euclid(s)) as usize];
    let mut level: Vec<[f32; 4]> = Vec::with_capacity((size * size) as usize);
    for y in 0..s {
        for x in 0..s {
            let (u, v) = at(x, y);
            let slope = 1.7 * size as f32 / 256.0;
            let dx = (height(x + 1, y) - height(x - 1, y)) * slope;
            let dy = (height(x, y + 1) - height(x, y - 1)) * slope;
            let slow = fractal(u, v, 4, 123 + kind as u32) * 0.7 + fractal(u, v, 13, 5) * 0.3;
            level.push([dx * 0.5 + 0.5, dy * 0.5 + 0.5, height(x, y), slow]);
        }
    }
    let mut data = Vec::new();
    let mut wide = size as usize;
    loop {
        data.extend(level.iter().flatten().map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8));
        if wide == 1 {
            return data;
        }
        let half = wide / 2;
        level = (0..half * half)
            .map(|i| {
                let (x, y) = (i % half * 2, i / half * 2);
                let sum = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(a, b)| level[(y + b) * wide + x + a]);
                std::array::from_fn(|c| sum.iter().map(|s| s[c]).sum::<f32>() * 0.25)
            })
            .collect();
        wide = half;
    }
}

/// Every kind of surface, synthesised at start-up. Nothing is loaded.
pub fn detail_textures(size: u32) -> Image {
    let layers: Vec<Vec<u8>> = std::thread::scope(|s| {
        let work: Vec<_> = (0..KINDS).map(|k| s.spawn(move || detail_layer(k, size))).collect();
        work.into_iter().map(|w| w.join().unwrap_or_default()).collect()
    });
    let mut image = Image::new_uninit(
        Extent3d { width: size, height: size, depth_or_array_layers: KINDS as u32 },
        TextureDimension::D2,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.data = Some(layers.concat());
    image.texture_descriptor.mip_level_count = size.ilog2() + 1;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 4,
        ..default()
    });
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detail_has_every_mip_of_every_kind() {
        let image = detail_textures(32);
        let texels: usize = (0..6).map(|m| (32usize >> m).pow(2)).sum();
        assert_eq!(image.data.map(|d| d.len()), Some(texels * 4 * KINDS));
        assert_eq!(das_art::Matter::Earth as usize, KINDS - 1);
    }

    #[test]
    fn condition_packs_one_byte_each() {
        let c = Condition { struck: 1.0, dissolved: 0.0, chilled: 0.5, burning: 1.0 };
        assert_eq!(c.tag().value, 0xFF80_00FF);
    }
}
