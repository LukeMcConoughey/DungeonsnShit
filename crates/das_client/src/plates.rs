//! Names over the heads of monsters that have earned one.

use crate::{
    Screen,
    art::Art,
    camera::MainCamera,
    session::{Content, Session},
};
use bevy::{platform::collections::HashMap, prelude::*};
use das_sim::{EntityKind, Pose};

#[derive(Component)]
struct Plate(u32);

pub fn plugin(app: &mut App) {
    app.add_systems(
        PostUpdate,
        follow
            .before(bevy::ui::UiSystems::Layout)
            .run_if(in_state(Screen::Game).and_then(resource_exists::<Session>)),
    )
    .add_systems(OnExit(Screen::Game), clear);
}

fn follow(
    mut commands: Commands,
    session: Res<Session>,
    content: Res<Content>,
    art: Res<Art>,
    scale: Res<UiScale>,
    camera: Single<(&Camera, &GlobalTransform), With<MainCamera>>,
    mut plates: Query<(Entity, &Plate, &mut Node, &mut Visibility, &ComputedNode)>,
) {
    let mut named = HashMap::new();
    session.client.interpolated(|e, pos, _| {
        if let EntityKind::Monster(kind) = e.kind
            && e.title > 0
            && e.health > 0
            && e.pose != Pose::Asleep
        {
            let def = &content.monsters[kind as usize];
            let head = 2.15 * def.scale * 1.25 + 0.55;
            named.insert(e.id, (Vec3::new(pos.x, head, pos.y), kind, e.title));
        }
    });
    for (entity, plate, mut node, mut visible, computed) in &mut plates {
        let Some((at, ..)) = named.remove(&plate.0) else {
            commands.entity(entity).despawn();
            continue;
        };
        if let Ok(p) = camera.0.world_to_viewport(camera.1, at) {
            let half = computed.size() * computed.inverse_scale_factor() * 0.5;
            node.left = px((p.x / scale.0 - half.x).round());
            node.top = px((p.y / scale.0 - half.y * 2.0).round());
            visible.set_if_neq(if half.x > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
        } else {
            visible.set_if_neq(Visibility::Hidden);
        }
    }
    for (id, (_, kind, title)) in named {
        let elite = &content.elites[usize::from(title) - 1];
        let [r, g, b] = elite.color;
        commands.spawn((
            Plate(id),
            Text::new(format!("{} {}", elite.name, content.monsters[kind as usize].name)),
            TextFont { font: art.bold_font.clone().into(), font_size: FontSize::Px(17.0), ..default() },
            TextColor(Color::srgb(0.45 + r * 0.55, 0.45 + g * 0.55, 0.45 + b * 0.55)),
            TextShadow { offset: Vec2::splat(1.5), color: Color::BLACK.with_alpha(0.95) },
            Node { position_type: PositionType::Absolute, ..default() },
            GlobalZIndex(4),
            Visibility::Hidden,
        ));
    }
}

fn clear(mut commands: Commands, plates: Query<Entity, With<Plate>>) {
    for e in &plates {
        commands.entity(e).despawn();
    }
}
