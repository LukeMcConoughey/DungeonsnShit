//! Procedural art: a mesh builder, stone textures and shared materials.
//!
//! Everything is generated at start-up, so the repository carries no binary
//! art and the whole look can be tuned in code. Actor meshes carry colour in
//! their vertices and share one material, which lets the GPU batch them.

use crate::session::Content;
use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use das_rules::Pcg32;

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
        let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalize_or(Vec3::Y);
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
    /// Struck actors blink to this.
    pub flash: Handle<StandardMaterial>,
    pub ice: Handle<StandardMaterial>,
    pub floor: Handle<StandardMaterial>,
    pub wall: Handle<StandardMaterial>,
    pub cap: Handle<StandardMaterial>,
    pub water: Handle<StandardMaterial>,
    pub soft_dot: Handle<Image>,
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
    content: Res<Content>,
) {
    let palette = &content.biomes[0].palette;
    let flags = stone_texture(256, 1, &paving);
    let bricks = stone_texture(256, 2, &masonry);
    let rgb = |c: [f32; 3]| Color::srgb(c[0], c[1], c[2]);
    let mut stone = |tex: (Image, Image), tint: Color, roughness: f32| {
        materials.add(StandardMaterial {
            base_color: tint,
            base_color_texture: Some(images.add(tex.0)),
            normal_map_texture: Some(images.add(tex.1)),
            perceptual_roughness: roughness,
            reflectance: 0.35,
            ..default()
        })
    };
    let floor = stone(flags, rgb(palette.floor).lighter(0.12), 0.72);
    let wall = stone(bricks, rgb(palette.wall).lighter(0.12), 0.85);
    let ripples = images.add(stone_texture(256, 3, &ripple).1);
    let soft_dot = images.add(soft_dot());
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
        flash: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.92, 0.85),
            emissive: LinearRgba::rgb(0.5, 0.36, 0.28),
            ..default()
        }),
        ice: materials.add(StandardMaterial {
            base_color: Color::srgb(0.55, 0.8, 1.0),
            emissive: LinearRgba::rgb(0.05, 0.25, 0.5),
            perceptual_roughness: 0.12,
            reflectance: 0.9,
            ..default()
        }),
        floor,
        wall,
        cap: materials.add(StandardMaterial {
            base_color: Color::srgb(0.028, 0.03, 0.042),
            perceptual_roughness: 1.0,
            reflectance: 0.05,
            ..default()
        }),
        water: materials.add(StandardMaterial {
            base_color: Color::srgba(0.02, 0.07, 0.09, 0.80),
            normal_map_texture: Some(ripples),
            perceptual_roughness: 0.08,
            reflectance: 0.7,
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
        soft_dot,
        display_font,
        text_font,
        bold_font,
    });
}

/// Height and tint for a point on a unit tile.
type Pattern = dyn Fn(f32, f32) -> (f32, f32);

/// Tileable value noise.
fn noise(x: f32, y: f32, period: i32, seed: u32) -> f32 {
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

fn fractal(u: f32, v: f32, base: i32, seed: u32) -> f32 {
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

/// Slabs laid in staggered rows, `rows` by `columns` to the tile.
fn slabs(u: f32, v: f32, rows: i32, columns: i32, seed: u32) -> (f32, f32) {
    // Wobble the grid so no joint is ruler-straight.
    let u = u + (fractal(u, v, 6, seed + 40) - 0.5) * 0.018;
    let v = v + (fractal(u, v, 6, seed + 50) - 0.5) * 0.018;
    let row = (v * rows as f32).floor();
    let shift = if (row as i32).rem_euclid(2) == 0 { 0.0 } else { 0.5 };
    let x = u * columns as f32 + shift;
    let column = x.floor();
    let (fx, fy) = (x - column, v * rows as f32 - row);
    let id = noise(
        column.rem_euclid(columns as f32) * 7.3 + 0.5,
        row.rem_euclid(rows as f32) * 3.1 + 0.5,
        1024,
        seed + 9,
    );
    // Distance to the nearest joint, in the same units both ways.
    let edge = (fx.min(1.0 - fx) / columns as f32).min(fy.min(1.0 - fy) / rows as f32);
    let joint = (edge * 55.0).clamp(0.0, 1.0);
    let bevel = joint * joint * (3.0 - 2.0 * joint);
    let grain = fractal(u, v, 8, seed);
    let crack = (1.0 - (fractal(u, v, 4, seed + 20) - 0.5).abs() * 26.0).clamp(0.0, 1.0)
        * f32::from(u8::from(id > 0.55));
    let height = bevel * (0.55 + id * 0.3) + grain * 0.28 - crack * 0.25;
    let tint = (0.5 + id * 0.35 + grain * 0.45) * (0.32 + 0.68 * bevel) * (1.0 - crack * 0.45);
    (height, tint)
}

fn paving(u: f32, v: f32) -> (f32, f32) {
    slabs(u, v, 4, 3, 11)
}

fn masonry(u: f32, v: f32) -> (f32, f32) {
    slabs(u, v, 6, 3, 77)
}

fn ripple(u: f32, v: f32) -> (f32, f32) {
    (fractal(u, v, 5, 5) * 0.5 + fractal(v, u, 9, 8) * 0.3, 1.0)
}

/// Samples a pattern into matching colour and normal maps.
fn stone_texture(size: u32, seed: u64, pattern: &Pattern) -> (Image, Image) {
    let mut rng = Pcg32::new(seed, 5);
    let at = |x: i32, y: i32| {
        let s = size as i32;
        pattern(x.rem_euclid(s) as f32 / size as f32, y.rem_euclid(s) as f32 / size as f32)
    };
    let samples: Vec<(f32, f32)> =
        (0..size * size).map(|i| at((i % size) as i32, (i / size) as i32)).collect();
    let height = |x: i32, y: i32| {
        let s = size as i32;
        samples[(y.rem_euclid(s) * s + x.rem_euclid(s)) as usize].0
    };
    let mut color = Vec::with_capacity((size * size * 4) as usize);
    let mut normal = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size as i32 {
        for x in 0..size as i32 {
            let tint = samples[(y * size as i32 + x) as usize].1 + rng.range_f32(-0.025, 0.025);
            let t = (tint.clamp(0.0, 1.0) * 255.0) as u8;
            // Slightly warm highlights, cool grooves.
            color.extend([
                t,
                (f32::from(t) * 0.985) as u8,
                (f32::from(t) * 0.96 + 6.0).min(255.0) as u8,
                255,
            ]);
            let slope = 3.2;
            let n = Vec3::new(
                (height(x - 1, y) - height(x + 1, y)) * slope,
                (height(x, y - 1) - height(x, y + 1)) * slope,
                1.0,
            )
            .normalize();
            normal.extend([n.x, n.y, n.z].map(|c| ((c * 0.5 + 0.5) * 255.0) as u8));
            normal.push(255);
        }
    }
    let make = |data, format| {
        let mut image = Image::new(
            Extent3d { width: size, height: size, depth_or_array_layers: 1 },
            TextureDimension::D2,
            data,
            format,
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
    };
    (make(color, TextureFormat::Rgba8UnormSrgb), make(normal, TextureFormat::Rgba8Unorm))
}

/// Round falloff used by particles and glows.
fn soft_dot() -> Image {
    const SIZE: u32 = 64;
    let mut data = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let p = (Vec2::new(x as f32, y as f32) + 0.5) / SIZE as f32 * 2.0 - 1.0;
            let a = (1.0 - p.length()).clamp(0.0, 1.0).powf(1.9);
            data.extend([255, 255, 255, (a * 255.0) as u8]);
        }
    }
    Image::new(
        Extent3d { width: SIZE, height: SIZE, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}
