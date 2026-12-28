//! Shapes made in code, shared materials and fonts. Figures, furniture and
//! architecture come from the art pack instead; see [`crate::library`].

use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

/// Collects coloured primitives into one mesh.
#[derive(Default)]
pub struct Sculpt {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl Sculpt {
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    pub fn quad(&mut self, corners: [Vec3; 4], uvs: [Vec2; 4], color: [f32; 4]) {
        self.quad_shaded(corners, uvs, [color; 4]);
    }

    pub fn quad_shaded(&mut self, corners: [Vec3; 4], uvs: [Vec2; 4], colors: [[f32; 4]; 4]) {
        let base = self.positions.len() as u32;
        let normal = (corners[1] - corners[3]).cross(corners[2] - corners[0]).normalize_or(Vec3::Y);
        for i in 0..4 {
            self.positions.push(corners[i].to_array());
            self.normals.push(normal.to_array());
            self.uvs.push(uvs[i].to_array());
            self.colors.push(colors[i]);
        }
        self.indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    /// Adds any Bevy primitive.
    pub fn add(mut self, shape: impl Into<Mesh>, at: Transform, color: Color) -> Self {
        let mesh: Mesh = shape.into();
        let base = self.positions.len() as u32;
        let c = color.to_linear().to_f32_array();
        let read = |a| mesh.attribute(a).and_then(|v| v.as_float3());
        let (Some(p), Some(n)) = (read(Mesh::ATTRIBUTE_POSITION), read(Mesh::ATTRIBUTE_NORMAL)) else {
            return self;
        };
        for (p, n) in p.iter().zip(n) {
            self.positions.push(at.transform_point(Vec3::from(*p)).to_array());
            // Dividing by scale keeps normals right on stretched shapes.
            let n = at.rotation * (Vec3::from(*n) / at.scale);
            self.normals.push(n.normalize_or(Vec3::Y).to_array());
            self.uvs.push([0.5, 0.5]);
            self.colors.push(c);
        }
        match mesh.indices() {
            Some(i) => self.indices.extend(i.iter().map(|i| base + i as u32)),
            None => self.indices.extend(base..self.positions.len() as u32),
        }
        self
    }

    pub fn build(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
            .with_inserted_indices(Indices::U32(self.indices))
    }
}

/// Handles used everywhere.
#[derive(Resource, Clone)]
pub struct Art {
    /// Vertex-coloured actors and props.
    pub painted: Handle<StandardMaterial>,
    pub metal: Handle<StandardMaterial>,
    /// Unlit, for eyes and embers. Vertex colours above 1 bloom.
    pub glow: Handle<StandardMaterial>,
    pub water: Handle<StandardMaterial>,
    pub display_font: Handle<Font>,
    pub text_font: Handle<Font>,
    pub bold_font: Handle<Font>,
}

pub fn plugin(app: &mut App) {
    app.add_systems(PreStartup, create);
}

fn create(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut fonts: ResMut<Assets<Font>>,
) {
    let ripples = images.add(ripples(256));
    let fonts = [
        &include_bytes!("../../../assets/fonts/Cinzel.ttf")[..],
        &include_bytes!("../../../assets/fonts/AlegreyaSans-Medium.ttf")[..],
        &include_bytes!("../../../assets/fonts/AlegreyaSans-Bold.ttf")[..],
    ]
    .map(|bytes| fonts.add(Font::from_bytes(bytes.to_vec())));
    let [display_font, text_font, bold_font] = fonts;
    commands.insert_resource(Art {
        painted: materials.add(StandardMaterial {
            perceptual_roughness: 0.75,
            reflectance: 0.3,
            ..default()
        }),
        metal: materials.add(StandardMaterial {
            perceptual_roughness: 0.42,
            metallic: 0.35,
            reflectance: 0.7,
            ..default()
        }),
        glow: materials.add(StandardMaterial { unlit: true, fog_enabled: false, ..default() }),
        water: materials.add(StandardMaterial {
            base_color: Color::srgba(0.02, 0.07, 0.09, 0.80),
            normal_map_texture: Some(ripples),
            perceptual_roughness: 0.08,
            reflectance: 0.7,
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
        display_font,
        text_font,
        bold_font,
    });
}

/// Tileable value noise.
pub fn noise(x: f32, y: f32, period: i32, seed: u32) -> f32 {
    let hash = |ix: i32, iy: i32| {
        let (ix, iy) = (ix.rem_euclid(period) as u32, iy.rem_euclid(period) as u32);
        let mut h =
            ix.wrapping_mul(374_761_393) ^ iy.wrapping_mul(668_265_263) ^ seed.wrapping_mul(2_246_822_519);
        h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
        ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
    };
    let (fx, fy) = (x.floor(), y.floor());
    let (tx, ty) = (x - fx, y - fy);
    let (sx, sy) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
    let (ix, iy) = (fx as i32, fy as i32);
    let top = hash(ix, iy).lerp(hash(ix + 1, iy), sx);
    let bottom = hash(ix, iy + 1).lerp(hash(ix + 1, iy + 1), sx);
    top.lerp(bottom, sy)
}

pub fn fractal(u: f32, v: f32, base: i32, seed: u32) -> f32 {
    let mut sum = 0.0;
    let mut weight = 0.5;
    let mut period = base;
    for octave in 0..5 {
        sum += noise(u * period as f32, v * period as f32, period, seed + octave) * weight;
        weight *= 0.5;
        period *= 2;
    }
    sum
}

/// Normal map for still water.
fn ripples(size: u32) -> Image {
    let s = size as i32;
    let height = |x: i32, y: i32| {
        let (u, v) = (x.rem_euclid(s) as f32 / size as f32, y.rem_euclid(s) as f32 / size as f32);
        fractal(u, v, 5, 5) * 0.5 + fractal(v, u, 9, 8) * 0.3
    };
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..s {
        for x in 0..s {
            let slope = 3.2;
            let n = Vec3::new(
                (height(x - 1, y) - height(x + 1, y)) * slope,
                (height(x, y - 1) - height(x, y + 1)) * slope,
                1.0,
            )
            .normalize();
            data.extend([n.x, n.y, n.z].map(|c| ((c * 0.5 + 0.5) * 255.0) as u8));
            data.push(255);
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
