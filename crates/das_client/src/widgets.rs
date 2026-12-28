//! Shared look and behaviour for every button, panel and label.

use crate::{art::Art, menus::Act};
use bevy::{
    ecs::system::SystemParam,
    picking::{events::PointerClick, hover::Hovered, pointer::PointerButton},
    prelude::*,
};

pub const INK: Color = Color::srgba(0.032, 0.027, 0.025, 0.95);
pub const INK_LIGHT: Color = Color::srgba(0.078, 0.064, 0.056, 0.95);
pub const BRASS: Color = Color::srgb(0.33, 0.26, 0.19);
pub const GOLD: Color = Color::srgb(0.85, 0.66, 0.40);
pub const BONE: Color = Color::srgb(0.84, 0.79, 0.69);
pub const DIM: Color = Color::srgb(0.60, 0.55, 0.48);
pub const GOOD: Color = Color::srgb(0.58, 0.74, 0.44);
pub const BAD: Color = Color::srgb(0.86, 0.32, 0.25);

/// Does something when clicked.
#[derive(Component, Clone)]
pub struct Press(pub Act);

/// Stays highlighted, for the current choice in a group.
#[derive(Component)]
pub struct Chosen;

/// A click on a [`Press`].
#[derive(Message, Clone)]
pub struct Pressed {
    pub act: Act,
    /// Right button.
    pub alternate: bool,
}

pub fn plugin(app: &mut App) {
    app.add_message::<Pressed>().add_observer(click).add_systems(PostUpdate, highlight);
}

fn click(mut click: On<PointerClick>, buttons: Query<&Press>, mut pressed: MessageWriter<Pressed>) {
    if let Ok(p) = buttons.get(click.entity) {
        let alternate = click.button == PointerButton::Secondary;
        pressed.write(Pressed { act: p.0.clone(), alternate });
        click.propagate(false);
    }
}

fn highlight(
    mut buttons: Query<
        (&Hovered, Has<Chosen>, &mut BackgroundColor, &mut BorderColor),
        (With<Press>, Or<(Changed<Hovered>, Added<Press>)>),
    >,
) {
    for (hovered, chosen, mut fill, mut edge) in &mut buttons {
        fill.0 = match (hovered.get(), chosen) {
            (true, _) => Color::srgba(0.24, 0.075, 0.055, 0.97),
            (_, true) => Color::srgba(0.155, 0.055, 0.042, 0.97),
            _ => INK_LIGHT,
        };
        *edge = BorderColor::all(if hovered.get() || chosen { GOLD } else { BRASS.with_alpha(0.7) });
    }
}

pub fn label(font: &Handle<Font>, text: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(text),
        TextFont { font: font.clone().into(), font_size: FontSize::Px(size), ..default() },
        TextColor(color),
        TextShadow { offset: Vec2::splat(1.5), color: Color::BLACK.with_alpha(0.8) },
        Pickable::IGNORE,
    )
}

/// Column or row with a gap.
pub fn stack(direction: FlexDirection, gap: f32) -> Node {
    Node { flex_direction: direction, column_gap: px(gap), row_gap: px(gap), ..default() }
}

/// Framed dark box.
pub fn panel(node: Node) -> impl Bundle {
    (
        Node {
            border: px(2).into(),
            padding: px(20).into(),
            border_radius: BorderRadius::all(px(1)),
            ..node
        },
        BackgroundColor(INK),
        BorderColor::all(BRASS),
        BoxShadow::new(Color::BLACK.with_alpha(0.8), px(0), px(6), px(2), px(24)),
    )
}

/// The bare clickable box. Add children for the face.
pub fn pressable(act: Act, node: Node) -> impl Bundle {
    (
        Press(act),
        Hovered::default(),
        Node { border: px(1.5).into(), border_radius: BorderRadius::all(px(1)), ..node },
        BackgroundColor(INK_LIGHT),
        BorderColor::all(BRASS),
    )
}

pub fn button(parent: &mut ChildSpawnerCommands, art: &Art, text: impl Into<String>, act: Act, chosen: bool) {
    let node = Node {
        padding: UiRect::axes(px(16), px(8)),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    };
    let mut e = parent.spawn(pressable(act, node));
    if chosen {
        e.insert(Chosen);
    }
    e.with_child(label(&art.bold_font, text, 18.0, if chosen { GOLD } else { BONE }));
}

/// Writes to interface nodes, touching them only when something changed.
#[derive(SystemParam)]
pub struct Painter<'w, 's> {
    texts: Query<'w, 's, &'static mut Text>,
    colors: Query<'w, 's, &'static mut TextColor>,
    nodes: Query<'w, 's, &'static mut Node>,
    images: Query<'w, 's, &'static mut ImageNode>,
}

impl Painter<'_, '_> {
    pub fn text(&mut self, e: Entity, value: &str) {
        if let Ok(mut t) = self.texts.get_mut(e)
            && t.0 != value
        {
            value.clone_into(&mut t.0);
        }
    }

    pub fn color(&mut self, e: Entity, value: Color) {
        if let Ok(mut c) = self.colors.get_mut(e)
            && c.0 != value
        {
            c.0 = value;
        }
    }

    pub fn show(&mut self, e: Entity, visible: bool) {
        self.node(e, |n| n.display = if visible { Display::Flex } else { Display::None });
    }

    pub fn node(&mut self, e: Entity, change: impl FnOnce(&mut Node)) {
        if let Ok(mut n) = self.nodes.get_mut(e) {
            let mut next = n.clone();
            change(&mut next);
            n.set_if_neq(next);
        }
    }

    pub fn image(&mut self, e: Entity, change: impl FnOnce(&mut ImageNode)) {
        if let Ok(mut n) = self.images.get_mut(e) {
            change(&mut n);
        }
    }
}
