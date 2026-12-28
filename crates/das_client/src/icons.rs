//! Pictures for skills, boons and items. The forge took them; see `das_forge::stills`.

use crate::{library::Library, session::Content};
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use das_art::Pack;
use das_rules::items::Item;
use std::collections::HashMap;

/// Pictures ready to show: one for each boon, in the order of the content, and
/// one for each skill that has any, and one for each kind of item.
#[derive(Resource)]
pub struct Emblems {
    pub boons: Vec<Handle<Image>>,
    pub skills: HashMap<u16, Handle<Image>>,
    bases: Vec<Handle<Image>>,
    legendaries: Vec<Handle<Image>>,
}

impl Emblems {
    pub fn item(&self, item: &Item) -> Handle<Image> {
        match item.legendary {
            Some(l) => self.legendaries[l as usize].clone(),
            None => self.bases[item.base as usize].clone(),
        }
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(PostStartup, engrave);
}

fn engrave(
    mut commands: Commands,
    content: Res<Content>,
    library: Res<Library>,
    mut images: ResMut<Assets<Image>>,
) {
    let pack = &library.pack;
    let boons = content.boons.iter().map(|b| images.add(picture(pack, &b.id))).collect();
    let skills = (0u16..)
        .zip(&content.abilities)
        .filter(|(_, a)| pack.picture(&a.id).is_some())
        .map(|(i, a)| (i, images.add(picture(pack, &a.id))))
        .collect();
    let mut goods = |id: &str| images.add(picture(pack, &format!("item/{id}")));
    let bases = content.bases.iter().map(|b| goods(&b.id)).collect();
    let legendaries = content.legendaries.iter().map(|l| goods(&l.id)).collect();
    commands.insert_resource(Emblems { boons, skills, bases, legendaries });
}

/// The picture of a skill or boon. One without a picture shows as plain soot.
pub fn picture(pack: &Pack, id: &str) -> Image {
    let Some(p) = pack.picture(id) else {
        error!("no picture of {id} in the art pack");
        return image(1, vec![12, 11, 10, 255]);
    };
    let data = p.rgb.as_chunks::<3>().0.iter().flat_map(|[r, g, b]| [*r, *g, *b, 255]).collect();
    image(u32::from(p.size), data)
}

pub fn image(size: u32, data: Vec<u8>) -> Image {
    Image::new(
        Extent3d { width: size, height: size, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use das_rules::{ContentDb, effects::Effect};

    #[test]
    fn every_skill_and_boon_has_a_picture() {
        let pack = Pack::decode(include_bytes!("../../../assets/art.pack")).expect("a readable pack");
        let db = ContentDb::embedded().expect("valid content");
        let skills = db.archetypes.iter().flat_map(|a| &a.abilities).map(|a| a.id);
        let swaps = db.boons.iter().flat_map(|b| &b.effects).filter_map(|e| match e {
            Effect::Swap(_, to) => Some(to.id),
            _ => None,
        });
        let skills = skills.chain(swaps).map(|a| db.ability(a).id.as_str());
        for id in skills.chain(db.boons.iter().map(|b| b.id.as_str())).chain(["dodge", "flask"]) {
            assert!(pack.picture(id).is_some(), "no picture of {id}");
        }
    }

    #[test]
    fn every_item_has_a_picture() {
        let pack = Pack::decode(include_bytes!("../../../assets/art.pack")).expect("a readable pack");
        let db = ContentDb::embedded().expect("valid content");
        for id in db.bases.iter().map(|b| &b.id).chain(db.legendaries.iter().map(|l| &l.id)) {
            assert!(pack.picture(&format!("item/{id}")).is_some(), "no picture of {id}");
        }
    }
}
