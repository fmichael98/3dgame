//! Keys and mouse: from the player's hands to what the game is asked for.

use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use game_app::domain::math::lerp;
use game_app::domain::units::Axis;
use game_app::domain::weapon::Gun;

use crate::config::ClientConfig;
use crate::flow::{Asked, Paused, Screen, Session, Step};
use crate::night::Torch;

/// Radians turned per pixel the mouse moves.
const MOUSE_TURN: f32 = 0.0019;
/// What is left of it with the sights at the eye.
const AIMED_TURN: f32 = 0.62;

/// What is open over the game.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Panels {
    /// Sources and licences, while the game waits.
    pub credits: bool,
    /// Frames per second and position.
    pub numbers: bool,
}

/// See the [module docs](self).
#[derive(Debug)]
pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Panels>()
            .add_systems(OnEnter(Screen::Playing), hold_mouse)
            .add_systems(
                Update,
                (
                    (menus, play)
                        .chain()
                        .run_if(|config: Res<ClientConfig>| config.capture.is_none()),
                    hold_mouse.run_if(resource_changed::<Paused>),
                )
                    .chain()
                    .in_set(Step::Input)
                    .run_if(in_state(Screen::Playing)),
            )
            .add_systems(Update, leave.run_if(in_state(Screen::Failed)));
    }
}

fn menus(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut paused: ResMut<Paused>,
    mut panels: ResMut<Panels>,
    mut exit: MessageWriter<AppExit>,
) {
    let mut fresh = *panels;
    if keys.just_pressed(KeyCode::F3) {
        fresh.numbers = !fresh.numbers;
    }
    let escape = keys.just_pressed(KeyCode::Escape);
    if paused.0 {
        if escape || mouse.just_pressed(MouseButton::Left) {
            (paused.0, fresh.credits) = (false, false);
        } else if keys.just_pressed(KeyCode::KeyI) {
            fresh.credits = !fresh.credits;
        } else if keys.just_pressed(KeyCode::KeyQ) {
            exit.write(AppExit::Success);
        }
    } else if escape || !window.focused {
        paused.0 = true;
    }
    panels.set_if_neq(fresh);
}

fn play(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    paused: Res<Paused>,
    session: Res<Session>,
    mut asked: ResMut<Asked>,
    mut torch: ResMut<Torch>,
) {
    if paused.is_changed() || paused.0 {
        // The click that ends a pause is not a shot.
        *asked = Asked::default();
        return;
    }
    let push = |more: KeyCode, less: KeyCode| {
        let one = |key| f32::from(u8::from(keys.pressed(key)));
        Axis::clamped(one(more) - one(less))
    };
    let held = &mut asked.held;
    held.moves.forward = push(KeyCode::KeyW, KeyCode::KeyS);
    held.moves.strafe = push(KeyCode::KeyD, KeyCode::KeyA);
    held.moves.sprint = keys.pressed(KeyCode::ShiftLeft);
    held.moves.crouch = keys.any_pressed([KeyCode::ControlLeft, KeyCode::KeyC]);
    held.hands.trigger = mouse.pressed(MouseButton::Left);
    held.hands.aim = mouse.pressed(MouseButton::Right);

    let slower = lerp(1.0, AIMED_TURN, session.0.arms().aim());
    let pressed = &mut asked.pressed;
    pressed.moves.turn -= motion.delta.x * MOUSE_TURN * slower;
    pressed.moves.tilt -= motion.delta.y * MOUSE_TURN * slower;
    pressed.moves.jump |= keys.just_pressed(KeyCode::Space);
    pressed.hands.trigger |= mouse.just_pressed(MouseButton::Left);
    pressed.hands.reload |= keys.just_pressed(KeyCode::KeyR);
    pressed.start |= keys.just_pressed(KeyCode::KeyE);
    pressed.back |= keys.just_pressed(KeyCode::KeyT);
    if keys.just_pressed(KeyCode::KeyF) {
        torch.0 = !torch.0;
    }
    if keys.just_pressed(KeyCode::Digit1) {
        pressed.hands.take = Some(Gun::Corso);
    } else if keys.just_pressed(KeyCode::Digit2) {
        pressed.hands.take = Some(Gun::Pigna);
    } else if keys.just_pressed(KeyCode::KeyQ) {
        pressed.hands.take = Some(session.0.other_gun());
    }
}

/// Keeps the mouse in the window while playing, frees it while waiting.
fn hold_mouse(
    paused: Res<Paused>,
    config: Res<ClientConfig>,
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
) {
    let hold = !paused.0 && config.capture.is_none();
    cursor.grab_mode = if hold {
        CursorGrabMode::Locked
    } else {
        CursorGrabMode::None
    };
    cursor.visible = !hold;
}

fn leave(keys: Res<ButtonInput<KeyCode>>, mut exit: MessageWriter<AppExit>) {
    if keys.just_pressed(KeyCode::Escape) {
        exit.write(AppExit::Success);
    }
}
