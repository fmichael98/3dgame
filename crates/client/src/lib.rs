//! # game-client
//!
//! The driving adapter: the game as one sees, hears and plays it, on Bevy.
//!
//! Nothing here decides anything: views read the [`Session`](flow::Session)
//! and its events, only [`flow`] advances it. The city comes through the
//! port of `game-app`; this crate does not know where from.
//!
//! * [`loading`] — the title page, and the thread that prepares the city;
//! * [`city`] — meshes, materials and trees handed to the renderer;
//! * [`scene`] — camera, sky, sun;
//! * [`input`] — keys and mouse;
//! * [`gun`] — the gun in the hands; [`models`] — its shapes;
//! * [`targets`] — the silhouettes of the range;
//! * [`impact`] — marks, chips, dust, tracers and flashes;
//! * [`sound`] — every sound, made here from numbers;
//! * [`hud`] — what is written over the city; [`text`] — every word of it;
//! * [`look`] — fonts and colours;
//! * [`capture`] — pictures taken without a person.

// Bevy systems take their parameters by value and have many of them.
#![allow(
    clippy::needless_pass_by_value,
    clippy::too_many_arguments,
    clippy::type_complexity,
    reason = "the shape of Bevy systems"
)]

pub mod capture;
pub mod city;
pub mod config;
pub mod flow;
pub mod gun;
pub mod hud;
pub mod impact;
pub mod input;
pub mod loading;
pub mod look;
pub mod models;
pub mod night;
pub mod scene;
pub mod sound;
pub mod targets;
pub mod text;

use bevy::asset::AssetPlugin;
use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::window::{MonitorSelection, PresentMode, WindowMode, WindowResolution};
use game_app::ports::CitySource;

pub use config::{Capture, ClientConfig, Quality, Viewpoint, WindowChoice};

/// Opens the window, reads the city from `source` and starts the game.
/// Returns when the window is closed.
pub fn run(source: Box<dyn CitySource>, config: ClientConfig) -> AppExit {
    let window = Window {
        title: text::TITLE.to_owned(),
        mode: match config.window {
            WindowChoice::Fullscreen => WindowMode::BorderlessFullscreen(MonitorSelection::Current),
            WindowChoice::Windowed { .. } => WindowMode::Windowed,
        },
        resolution: match config.window {
            WindowChoice::Windowed { width, height } => WindowResolution::new(width, height),
            WindowChoice::Fullscreen => WindowResolution::default(),
        },
        // A shooter wants the freshest picture, not the smoothest.
        present_mode: if config.vsync {
            PresentMode::AutoVsync
        } else {
            PresentMode::AutoNoVsync
        },
        ..default()
    };
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(window),
                    ..default()
                })
                .set(AssetPlugin {
                    file_path: config.assets_dir.to_string_lossy().into_owned(),
                    ..default()
                })
                // Pictures must not be taken while shaders are still being built.
                .set(RenderPlugin {
                    synchronous_pipeline_compilation: config.capture.is_some(),
                    ..default()
                }),
        )
        .insert_resource(config)
        .insert_resource(loading::Loader::new(source))
        .add_systems(PreStartup, look::load_fonts)
        .add_plugins((
            flow::FlowPlugin,
            scene::ScenePlugin,
            night::NightPlugin,
            loading::LoadingPlugin,
            input::InputPlugin,
            gun::GunPlugin,
            targets::TargetsPlugin,
            impact::ImpactPlugin,
            sound::SoundPlugin,
            hud::HudPlugin,
            capture::CapturePlugin,
        ))
        .run()
}
