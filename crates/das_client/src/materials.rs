//! The two custom materials: one for the dungeon, one for everything in it.

use crate::art::{fractal, noise};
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

pub type StoneMaterial = ExtendedMaterial<StandardMaterial, Stone>;
pub type FigureMaterial = ExtendedMaterial<StandardMaterial, Figure>;

#[derive(Clone, Copy, Debug, ShaderType, Reflect)]
pub struct StoneLook {
    pub tint: LinearRgba,
    pub moss: LinearRgba,
    /// Detail strength, dampness, depth before darkness, saturation kept.
    pub look: Vec4,
}

/// Weathers architecture: grain, moss, puddles and darkness below.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Stone {
    #[uniform(100)]
    pub look: StoneLook,
    #[texture(101)]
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
}

/// Adds edge light, hit flashes, frost, fire and dissolving. Per-entity state
/// travels in `MeshTag`; see [`Condition`].
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Figure {
    #[uniform(100)]
    pub look: FigureLook,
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

/// Surface relief for the stone shader: slope in rg, height in b, grime in a.
pub fn detail_texture(size: u32) -> Image {
    let s = size as i32;
    let at = |x: i32, y: i32| (x.rem_euclid(s) as f32 / size as f32, y.rem_euclid(s) as f32 / size as f32);
    let relief: Vec<f32> = (0..s * s)
        .map(|i| {
            let (u, v) = at(i % s, i / s);
            let grain = fractal(u, v, 7, 91);
            let pits = noise(u * 46.0, v * 46.0, 46, 17) * noise(u * 23.0, v * 23.0, 23, 29);
            // Hairline cracks run where a smooth field crosses its middle.
            let vein = (fractal(u, v, 3, 57) - 0.485).abs();
            let crack = (1.0 - vein * 55.0).clamp(0.0, 1.0);
            // Chisel marks, all in roughly one direction.
            let chisel = noise(u * 64.0 + v * 12.0, v * 9.0, 64, 71);
            (grain * 0.8 + chisel * 0.16 + 0.16 - pits * 0.24 - crack * 0.42).clamp(0.0, 1.0)
        })
        .collect();
    let height = |x: i32, y: i32| relief[(y.rem_euclid(s) * s + x.rem_euclid(s)) as usize];
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..s {
        for x in 0..s {
            let (u, v) = at(x, y);
            let slope = 1.7 * size as f32 / 256.0;
            let dx = (height(x - 1, y) - height(x + 1, y)) * slope;
            let dy = (height(x, y - 1) - height(x, y + 1)) * slope;
            let grime = fractal(u, v, 4, 123) * 0.7 + fractal(u, v, 13, 5) * 0.3;
            data.extend(
                [dx * 0.5 + 0.5, dy * 0.5 + 0.5, height(x, y), grime]
                    .map(|c| (c.clamp(0.0, 1.0) * 255.0) as u8),
            );
        }
    }
    let mut image = Image::new(
        Extent3d { width: size, height: size, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..default()
    });
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn condition_packs_one_byte_each() {
        let c = Condition { struck: 1.0, dissolved: 0.0, chilled: 0.5, burning: 1.0 };
        assert_eq!(c.tag().value, 0xFF80_00FF);
    }
}
