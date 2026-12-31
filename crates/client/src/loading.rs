//! While the city is prepared: a title page, and the thread that does the
//! work so that the window stays alive.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use bevy::prelude::*;
use game_app::ports::{CitySource, Origin};
use game_app::session;

use crate::city::{self, Prepared};
use crate::config::ClientConfig;
use crate::flow::{self, Screen};
use crate::look::{Fonts, palette, written};
use crate::text;

/// What the working thread tells the window.
enum Note {
    /// What it is doing now.
    Doing(&'static str),
    /// It could not go on.
    Failed(String),
    /// Everything is ready.
    Ready(Box<(session::Session, Prepared, Origin)>),
}

/// Where the city comes from, until the thread takes it, and what the
/// thread says. (Behind locks only because resources are shared.)
#[derive(Resource)]
pub struct Loader {
    source: Mutex<Option<Box<dyn CitySource>>>,
    notes: Mutex<Option<Receiver<Note>>>,
}

impl core::fmt::Debug for Loader {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Loader").finish_non_exhaustive()
    }
}

impl Loader {
    /// A loader that will read the city from `source`.
    pub fn new(source: Box<dyn CitySource>) -> Self {
        Self {
            source: Mutex::new(Some(source)),
            notes: Mutex::new(None),
        }
    }
}

/// Why the city could not be shown.
#[derive(Resource, Debug)]
struct Failure(String);

/// The line that says what is being done.
#[derive(Component, Debug)]
struct Status;

/// See the [module docs](self).
#[derive(Debug)]
pub struct LoadingPlugin;

impl Plugin for LoadingPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, (begin, title_page))
            .add_systems(Update, follow.run_if(in_state(Screen::Loading)))
            .add_systems(OnEnter(Screen::Failed), failure_page);
    }
}

/// The work of the thread, from the files to a game with its city.
fn prepare(
    source: &dyn CitySource,
    config: &ClientConfig,
    notes: &Sender<Note>,
) -> Result<Note, String> {
    // A closed channel means the window is gone: nothing to tell anybody.
    let say = |what| drop(notes.send(Note::Doing(what)));
    let city = source
        .load(&mut |stage| say(text::stage(stage)))
        .map_err(|e| e.to_string())?;
    say(text::LAYING);
    let mut game = session::Session::at_the_range(Arc::new(city.world), &config.place, config.seed)
        .map_err(|problem| problem.to_string())?;
    if let Some(view) = config.viewpoint {
        let yaw = game_app::domain::math::yaw_of_bearing(view.bearing);
        game.stand_at(
            Vec2::new(view.east, view.north),
            yaw,
            view.pitch.to_radians(),
        );
    }
    say(text::DRESSING);
    let prepared = city::prepare(city.scenery);
    Ok(Note::Ready(Box::new((game, prepared, city.origin))))
}

fn begin(
    loader: Res<Loader>,
    config: Res<ClientConfig>,
    mut commands: Commands,
    mut screen: ResMut<NextState<Screen>>,
) {
    let Some(source) = loader.source.lock().ok().and_then(|mut slot| slot.take()) else {
        return;
    };
    let (sender, receiver) = channel();
    let config = config.clone();
    let work = move || {
        let note = prepare(&*source, &config, &sender).unwrap_or_else(Note::Failed);
        drop(sender.send(note));
    };
    match std::thread::Builder::new()
        .name("city".to_owned())
        .spawn(work)
    {
        Ok(_) => {
            if let Ok(mut slot) = loader.notes.lock() {
                *slot = Some(receiver);
            }
        }
        Err(problem) => {
            commands.insert_resource(Failure(problem.to_string()));
            screen.set(Screen::Failed);
        }
    }
}

fn page() -> impl Bundle {
    (
        Node {
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: px(14),
            ..default()
        },
        BackgroundColor(palette::NIGHT),
        GlobalZIndex(10),
    )
}

fn title_page(mut commands: Commands, fonts: Res<Fonts>) {
    commands.spawn((
        page(),
        DespawnOnExit(Screen::Loading),
        children![
            written(&fonts.bold, 96.0, palette::CHALK, text::TITLE),
            written(&fonts.body, 30.0, palette::AMBER, text::SUBTITLE),
            Node {
                height: px(70),
                ..default()
            },
            (
                written(&fonts.body, 24.0, palette::DUST, text::STARTING),
                Status
            ),
            Node {
                height: px(90),
                ..default()
            },
            written(&fonts.body, 16.0, palette::DUST, text::CREDIT),
        ],
    ));
}

fn failure_page(mut commands: Commands, fonts: Res<Fonts>, failure: Option<Res<Failure>>) {
    let why = failure.map_or_else(String::new, |failure| failure.0.clone());
    commands.spawn((
        page(),
        children![
            written(&fonts.bold, 48.0, palette::AMBER, text::FAILED),
            (
                written(&fonts.body, 24.0, palette::CHALK, &why),
                Node {
                    max_width: percent(80),
                    ..default()
                }
            ),
            written(&fonts.body, 20.0, palette::DUST, text::FAILED_HINT),
        ],
    ));
}

fn follow(
    loader: Res<Loader>,
    mut status: Single<&mut Text, With<Status>>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut screen: ResMut<NextState<Screen>>,
) {
    let Ok(notes) = loader.notes.lock() else {
        return;
    };
    let Some(notes) = notes.as_ref() else { return };
    for note in notes.try_iter() {
        match note {
            Note::Doing(what) => what.clone_into(&mut status.0),
            Note::Failed(problem) => {
                error!("the game cannot begin: {problem}");
                commands.insert_resource(Failure(problem));
                screen.set(Screen::Failed);
            }
            Note::Ready(ready) => {
                let (game, prepared, origin) = *ready;
                info!(
                    "map {} of {}: {} triangles, {} pieces, {} trees",
                    origin.commit,
                    origin.date,
                    prepared.triangles,
                    prepared.pieces.len(),
                    prepared.trees.len()
                );
                city::spawn(
                    &mut commands,
                    prepared,
                    &mut meshes,
                    &mut images,
                    &mut materials,
                );
                flow::begin(&mut commands, game, origin);
                screen.set(Screen::Playing);
            }
        }
    }
}
