//! Packs the KayKit art (public domain, by Kay Lousberg) into the game's own format.
//!
//! Expects the four repositories cloned side by side:
//! `https://github.com/KayKit-Game-Assets/` followed by each name in [`PACKS`].

use das_art::{Clip, Figure, Joint, Pack, Part, Prop, Shape, Texture, pose::SLIDE_UNIT};
use glam::{Mat4, Quat, Vec3};
use gltf::{Document, Node, animation::util::ReadOutputs};
use std::{
    collections::HashMap,
    error::Error,
    fs,
    path::{Path, PathBuf},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const PACKS: [&str; 4] = [
    "KayKit-Character-Pack-Adventures-1.0/addons/kaykit_character_pack_adventures",
    "KayKit-Character-Pack-Skeletons-1.0/addons/kaykit_character_pack_skeletons",
    "KayKit-Dungeon-Remastered-1.0/addons/kaykit_dungeon_remastered",
    "KayKit-Halloween-Bits-1.0/addons/kaykit_halloween_bits",
];

/// The controls that only the animator needed.
const SKIP_JOINTS: [&str; 2] = ["IK", "control"];
const FRAMES_PER_SECOND: f32 = 30.0;

/// Characters: pack and file.
const FIGURES: [(usize, &str); 9] = [
    (0, "Knight"),
    (0, "Barbarian"),
    (0, "Mage"),
    (0, "Rogue"),
    (0, "Rogue_Hooded"),
    (1, "Skeleton_Mage"),
    (1, "Skeleton_Minion"),
    (1, "Skeleton_Rogue"),
    (1, "Skeleton_Warrior"),
];

/// The file whose clips are a superset of all others.
const CLIPS_FROM: &str = "Skeleton_Minion";
/// Clips nobody in a dungeon needs.
const SKIP_CLIPS: [&str; 8] =
    ["Sit_Floor", "T-Pose", "Unarmed_Pose", "PickUp", "Spawn_Air", "Spawn_Ground", "Walking_B", "Walking_D"];

/// Substrings of dungeon and graveyard files that do not fit the game.
const SKIP_PROPS: [&str; 13] = [
    "tree_pine",
    "pumpkin",
    "_yellow",
    "_white",
    "_green",
    "_brown",
    "scaffold",
    "stairs_wood",
    "floor_wood",
    "extralarge",
    "bed_",
    "path_",
    "plate",
];

struct Source {
    document: Document,
    buffers: Vec<Vec<u8>>,
    folder: PathBuf,
}

pub fn bake(from: &Path, to: &Path) -> Result<()> {
    let mut pack = Pack::default();
    let mut textures = HashMap::new();
    let folder = |i: usize| from.join(PACKS[i]);

    let library = open(&folder(1).join(format!("Characters/gltf/{CLIPS_FROM}.glb")))?;
    let joints = skeleton(&library, &mut pack)?;
    clips(&library, &joints, &mut pack)?;
    for (i, name) in FIGURES {
        let source = open(&folder(i).join(format!("Characters/gltf/{name}.glb")))?;
        let texture = texture(&source, &mut pack, &mut textures)?;
        let figure = figure(&source, name, texture, &pack)?;
        pack.figures.push(figure);
    }
    for i in 0..PACKS.len() {
        let mut files: Vec<_> = fs::read_dir(folder(i).join("Assets/gltf"))?
            .filter_map(|f| Some(f.ok()?.path()))
            .filter(|p| p.extension().is_some_and(|e| e == "gltf" || e == "glb"))
            .collect();
        files.sort();
        for path in files {
            let stem = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            let stem = stem.split('.').next().unwrap_or_default().to_owned();
            if SKIP_PROPS.iter().any(|s| stem.contains(s)) {
                continue;
            }
            let source = open(&path)?;
            let texture = texture(&source, &mut pack, &mut textures)?;
            // Two packs share a few names; the graveyard's get a prefix.
            let prefix = if i == 3 { "grave_" } else { "" };
            props(&source, &format!("{prefix}{stem}"), texture, &mut pack)?;
        }
    }
    let summary = format!(
        "{} joints, {} clips, {} figures, {} props, {} textures",
        pack.joints.len(),
        pack.clips.len(),
        pack.figures.len(),
        pack.props.len(),
        pack.textures.len()
    );
    let bytes = pack.encode();
    fs::write(to, &bytes)?;
    println!("{summary}: {} KB in {}", bytes.len() / 1024, to.display());
    Ok(())
}

fn open(path: &Path) -> Result<Source> {
    let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let gltf::Gltf { document, mut blob } = gltf::Gltf::from_slice(&bytes)?;
    let mut buffers = Vec::new();
    for buffer in document.buffers() {
        buffers.push(match buffer.source() {
            gltf::buffer::Source::Bin => blob.take().ok_or("a binary chunk is missing")?,
            gltf::buffer::Source::Uri(uri) => {
                fs::read(path.with_file_name(uri)).map_err(|e| format!("{uri}: {e}"))?
            }
        });
    }
    let folder = path.parent().unwrap_or(Path::new("")).to_owned();
    Ok(Source { document, buffers, folder })
}

fn matrix(node: &Node) -> Mat4 {
    Mat4::from_cols_array_2d(&node.transform().matrix())
}

/// Takes the bones that move meshes. Returns glTF node index to joint.
fn skeleton(source: &Source, pack: &mut Pack) -> Result<HashMap<usize, u8>> {
    let skin = source.document.skins().next().ok_or("no skeleton")?;
    let reader = skin.reader(|b| source.buffers.get(b.index()).map(Vec::as_slice));
    let binds: Vec<Mat4> = reader
        .read_inverse_bind_matrices()
        .ok_or("no bind pose")?
        .map(|m| Mat4::from_cols_array_2d(&m))
        .collect();
    let mut parents = HashMap::new();
    for node in source.document.nodes() {
        for child in node.children() {
            parents.insert(child.index(), node.index());
        }
    }
    let mut known: HashMap<usize, u8> = HashMap::new();
    for (node, bind) in skin.joints().zip(binds) {
        let name = node.name().unwrap_or_default();
        if SKIP_JOINTS.iter().any(|s| name.contains(s)) {
            continue;
        }
        let (at, turn, _) = node.transform().decomposed();
        known.insert(node.index(), pack.joints.len() as u8);
        pack.joints.push(Joint {
            name: name.to_owned(),
            parent: parents.get(&node.index()).and_then(|p| known.get(p)).copied(),
            at,
            turn,
            inverse_bind: bind.to_cols_array(),
        });
    }
    Ok(known)
}

/// Resamples every clip to evenly spaced frames.
fn clips(source: &Source, joints: &HashMap<usize, u8>, pack: &mut Pack) -> Result<()> {
    for animation in source.document.animations() {
        let name = animation.name().unwrap_or_default();
        if SKIP_CLIPS.iter().any(|s| name.starts_with(s)) && name != "Walking_Backwards" {
            continue;
        }
        let mut turns: Vec<Option<(Vec<f32>, Vec<Quat>)>> = vec![None; pack.joints.len()];
        let mut slides: Vec<Option<(Vec<f32>, Vec<Vec3>)>> = vec![None; pack.joints.len()];
        let mut seconds = 0.0f32;
        for channel in animation.channels() {
            let Some(&joint) = joints.get(&channel.target().node().index()) else { continue };
            let reader = channel.reader(|b| source.buffers.get(b.index()).map(Vec::as_slice));
            let times: Vec<f32> = reader.read_inputs().ok_or("a clip has no times")?.collect();
            seconds = times.last().copied().unwrap_or(0.0).max(seconds);
            match reader.read_outputs().ok_or("a clip has no values")? {
                ReadOutputs::Rotations(r) => {
                    turns[joint as usize] = Some((times, r.into_f32().map(Quat::from_array).collect()));
                }
                ReadOutputs::Translations(t) => {
                    slides[joint as usize] = Some((times, t.map(Vec3::from).collect()));
                }
                _ => {}
            }
        }
        let frames = (seconds * FRAMES_PER_SECOND).round() as u16 + 1;
        let mut clip = Clip { name: name.to_owned(), seconds, frames, ..Clip::default() };
        for f in 0..frames {
            let t = if frames > 1 { seconds * f32::from(f) / f32::from(frames - 1) } else { 0.0 };
            for (j, joint) in pack.joints.iter().enumerate() {
                let turn = turns[j].as_ref().map_or(joint.turn(), |(at, v)| {
                    let (a, b, k) = bracket(at, t);
                    v[a].slerp(v[b], k)
                });
                let slide = slides[j].as_ref().map_or(joint.at(), |(at, v)| {
                    let (a, b, k) = bracket(at, t);
                    v[a].lerp(v[b], k)
                });
                clip.turns.push(turn.normalize().to_array().map(|c| (c * f32::from(i16::MAX)) as i16));
                clip.slides.push(slide.to_array().map(|c| (c / SLIDE_UNIT).round() as i16));
            }
        }
        pack.clips.push(clip);
    }
    Ok(())
}

/// The two keys around `t` and how far it is between them.
fn bracket(times: &[f32], t: f32) -> (usize, usize, f32) {
    let b = times.partition_point(|k| *k < t).min(times.len() - 1);
    let a = b.saturating_sub(1);
    let span = times[b] - times[a];
    (a, b, if span > 0.0 { ((t - times[a]) / span).clamp(0.0, 1.0) } else { 0.0 })
}

/// Splits a character into skinned parts. Hats and capes hang from a single bone,
/// so they become skinned geometry too.
fn figure(source: &Source, name: &str, texture: u8, pack: &Pack) -> Result<Figure> {
    let mut figure = Figure { name: name.to_owned(), texture, parts: Vec::new() };
    let skin = source.document.skins().next().ok_or("no skeleton")?;
    let order: Vec<Option<u8>> =
        skin.joints().map(|j| pack.joint(j.name().unwrap_or_default()).map(|i| i as u8)).collect();
    let mut owner = HashMap::new();
    for node in source.document.nodes() {
        for child in node.children() {
            owner.insert(child.index(), node.name().unwrap_or_default().to_owned());
        }
    }
    for node in source.document.nodes() {
        let Some(mesh) = node.mesh() else { continue };
        let holder = owner.get(&node.index()).cloned().unwrap_or_default();
        // Whatever is in the hands is chosen in the game.
        if holder.starts_with("handslot") {
            continue;
        }
        for primitive in mesh.primitives() {
            let mut shape = read(source, &primitive)?;
            if node.skin().is_some() {
                for (joints, weights) in shape.joints.iter_mut().zip(&mut shape.weights) {
                    for (j, w) in joints.iter_mut().zip(weights) {
                        match order.get(usize::from(*j)).copied().flatten() {
                            Some(known) => *j = known,
                            None if *w == 0 => *j = 0,
                            None => return Err(format!("{name} hangs from an unknown bone").into()),
                        }
                    }
                }
            } else {
                let joint = pack.joint(&holder).ok_or_else(|| format!("{name}: no bone {holder}"))?;
                shape.transform(pack.joints[joint].inverse_bind().inverse() * matrix(&node));
                shape.joints = vec![[joint as u8, 0, 0, 0]; shape.positions.len()];
                shape.weights = vec![[255, 0, 0, 0]; shape.positions.len()];
            }
            figure.parts.push(Part {
                name: node.name().unwrap_or_default().to_owned(),
                glows: primitive.material().name() == Some("Glow"),
                shape,
            });
        }
    }
    Ok(figure)
}

fn props(source: &Source, name: &str, texture: u8, pack: &mut Pack) -> Result<()> {
    for node in source.document.nodes() {
        let Some(mesh) = node.mesh() else { continue };
        let (at, turn, scale) = node.transform().decomposed();
        let mut shape = Shape::default();
        for primitive in mesh.primitives() {
            shape.append(&read(source, &primitive)?);
        }
        shape.transform(Mat4::from_scale_rotation_translation(
            Vec3::from(scale),
            Quat::from_array(turn),
            Vec3::ZERO,
        ));
        // The first mesh is the thing itself; the rest are its moving parts.
        let child = source.document.nodes().any(|n| n.children().any(|c| c.index() == node.index()));
        let name = if child { format!("{name}_part") } else { name.to_owned() };
        pack.props.push(Prop { name, texture, pivot: at, shape });
    }
    Ok(())
}

fn read(source: &Source, primitive: &gltf::Primitive) -> Result<Shape> {
    let reader = primitive.reader(|b| source.buffers.get(b.index()).map(Vec::as_slice));
    let positions: Vec<[f32; 3]> = reader.read_positions().ok_or("a mesh has no positions")?.collect();
    let count = positions.len();
    Ok(Shape {
        normals: reader.read_normals().ok_or("a mesh has no normals")?.collect(),
        uvs: reader.read_tex_coords(0).map_or_else(|| vec![[0.0; 2]; count], |t| t.into_f32().collect()),
        indices: reader.read_indices().ok_or("a mesh has no indices")?.into_u32().collect(),
        joints: reader
            .read_joints(0)
            .map(|j| j.into_u16().map(|j| j.map(|j| j.min(255) as u8)).collect())
            .unwrap_or_default(),
        weights: reader.read_weights(0).map(|w| w.into_u8().collect()).unwrap_or_default(),
        positions,
    })
}

/// Finds or stores the texture a file uses.
fn texture(source: &Source, pack: &mut Pack, known: &mut HashMap<String, u8>) -> Result<u8> {
    let image = source.document.images().next().ok_or("no texture")?;
    let name = match image.source() {
        gltf::image::Source::Uri { uri, .. } => uri.trim_end_matches(".png").to_owned(),
        gltf::image::Source::View { .. } => image.name().unwrap_or("texture").to_owned(),
    };
    if let Some(i) = known.get(&name) {
        return Ok(*i);
    }
    let png = match image.source() {
        gltf::image::Source::View { view, .. } => {
            let buffer = &source.buffers[view.buffer().index()];
            buffer[view.offset()..view.offset() + view.length()].to_vec()
        }
        gltf::image::Source::Uri { uri, .. } => fs::read(source.folder.join(uri))?,
    };
    let index = pack.textures.len() as u8;
    pack.textures.push(Texture { name: name.clone(), png });
    known.insert(name, index);
    Ok(index)
}
