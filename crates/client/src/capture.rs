//! Pictures without a person: how the game is looked at by who cannot sit
//! at it. See [`Capture`](crate::config::Capture).

use std::time::Duration;

use bevy::prelude::*;
use bevy::render::view::screenshot::{Capturing, Screenshot, save_to_disk};
use bevy::time::TimeUpdateStrategy;
use game_app::domain::range::Phase;
use game_app::domain::weapon::Gun;

use crate::config::{ClientConfig, Script};
use crate::flow::{Asked, Screen, Session, Step};

/// Frames to wait after the last picture so that it is written.
const FRAMES_AFTER_LAST: u32 = 30;

#[derive(Resource, Debug, Default)]
struct Progress {
    /// When the city appeared, in seconds of game time.
    appeared: Option<f32>,
    taken: usize,
    frames_since_last: u32,
}

/// See the [module docs](self).
#[derive(Debug)]
pub struct CapturePlugin;

impl Plugin for CapturePlugin {
    fn build(&self, app: &mut App) {
        let frames_per_second = app
            .world()
            .get_resource::<ClientConfig>()
            .and_then(|config| config.capture.as_ref())
            .map(|capture| capture.frames_per_second.max(1));
        if let Some(frames_per_second) = frames_per_second {
            let frame = Duration::from_secs_f64(1.0 / f64::from(frames_per_second));
            app.insert_resource(TimeUpdateStrategy::ManualDuration(frame))
                .init_resource::<Progress>()
                .add_systems(
                    Update,
                    act.in_set(Step::Input).run_if(in_state(Screen::Playing)),
                )
                .add_systems(Last, capture.run_if(in_state(Screen::Playing)));
        }
    }
}

/// Plays the script.
fn act(config: Res<ClientConfig>, session: Res<Session>, mut asked: ResMut<Asked>) {
    let Some(plan) = &config.capture else { return };
    let held = &mut asked.held.hands;
    match plan.script {
        Script::Look => {}
        Script::Fire => held.trigger = true,
        Script::Aim => {
            held.aim = true;
            held.trigger = session.0.arms().aim() >= 1.0;
        }
        Script::Burst => held.trigger = session.0.arms().rounds() > 18,
        Script::Pistol => {
            held.aim = true;
            asked.pressed.hands.take = Some(Gun::Pigna);
        }
        Script::Reload => {
            let full = session.0.arms().rounds() == Gun::Corso.spec().magazine;
            held.trigger = full;
            asked.pressed.hands.reload = !full;
        }
        Script::Run => {
            asked.pressed.start = session.0.range().phase() == Phase::Practice;
        }
    }
}

fn capture(
    config: Res<ClientConfig>,
    time: Res<Time<Virtual>>,
    writing: Query<(), With<Capturing>>,
    mut progress: ResMut<Progress>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(plan) = &config.capture else { return };
    let now = time.elapsed_secs();
    let appeared = *progress.appeared.get_or_insert(now);
    let Some(&at) = plan.at_seconds.get(progress.taken) else {
        progress.frames_since_last += 1;
        if progress.frames_since_last >= FRAMES_AFTER_LAST && writing.is_empty() {
            exit.write(AppExit::Success);
        }
        return;
    };
    if now - appeared < at {
        return;
    }
    if let Err(problem) = std::fs::create_dir_all(&plan.folder) {
        error!("cannot create {}: {problem}", plan.folder.display());
        exit.write(AppExit::error());
        return;
    }
    let path = plan
        .folder
        .join(format!("{:02}-{at:05.2}s.png", progress.taken + 1));
    info!("picture {}", path.display());
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(path));
    progress.taken += 1;
    progress.frames_since_last = 0;
}
