//! Dungeons and Shit: the game client.
//!
//! The client renders and predicts; it never decides. Each module is a plugin
//! that reads [`session::Session`] and draws one aspect of it.

// No console window behind the game in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actors;
mod animate;
mod art;
mod camera;
mod eruptions;
mod film;
mod fx;
mod haunting;
mod haunts;
mod hud;
mod icons;
mod input;
mod keeper;
mod level;
mod library;
mod markers;
mod masonry;
mod materials;
mod menus;
mod options;
mod outfits;
mod palette;
mod plates;
mod relics;
mod session;
mod settings;
mod sound;
mod telemetry;
mod title;
mod voices;
mod widgets;

use bevy::{
    audio::{AudioPlugin, Volume},
    prelude::*,
    window::{PresentMode, WindowResolution},
};

/// What the player is looking at.
#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Screen {
    #[default]
    Menu,
    Game,
    /// Being the Keeper.
    Keep,
}

fn main() -> AppExit {
    let options = match options::parse() {
        Ok(Some(o)) => o,
        Ok(None) => return AppExit::Success,
        Err(e) => {
            eprintln!("{e}\n\n{}", options::USAGE);
            return AppExit::error();
        }
    };
    let content = match options::load_content(&options) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Could not load content: {e}");
            return AppExit::error();
        }
    };
    let settings = settings::Settings::load();
    let (w, h) = options.size.unwrap_or((1600, 900));
    let vsync = settings.vsync;
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Dungeons and Shit".into(),
                    resolution: WindowResolution::new(w, h),
                    present_mode: if vsync { PresentMode::AutoVsync } else { PresentMode::AutoNoVsync },
                    ..default()
                }),
                ..default()
            })
            // A film has all the time it needs.
            .set(bevy::render::RenderPlugin {
                synchronous_pipeline_compilation: options.film.is_some(),
                ..default()
            })
            .set(AudioPlugin { global_volume: Volume::Linear(settings.volume).into(), ..default() }),
    )
    .insert_resource(ClearColor(Color::BLACK))
    .insert_resource(Time::<Fixed>::from_hz(f64::from(das_rules::TICK_HZ)))
    .insert_resource(content)
    .insert_resource(settings)
    .insert_resource(options)
    .init_state::<Screen>()
    .add_plugins((
        art::plugin,
        materials::plugin,
        library::plugin,
        session::plugin,
        input::plugin,
        camera::plugin,
        level::plugin,
        actors::plugin,
        title::plugin,
        fx::plugin,
        eruptions::plugin,
        haunts::plugin,
        keeper::plugin,
    ))
    .add_plugins((
        hud::plugin,
        icons::plugin,
        widgets::plugin,
        plates::plugin,
        menus::plugin,
        settings::plugin,
        sound::plugin,
        haunting::plugin,
        telemetry::plugin,
        options::plugin,
        film::plugin,
    ));
    app.run()
}
