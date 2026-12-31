//! The eyes of who drives: behind the car, farther behind, on the bonnet, at
//! the wheel. They follow softly, and never from inside a wall.

use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use game_app::domain::car::{Car, Pose};
use game_app::domain::math::wrap_angle;
use game_app::domain::solid::Ray;
use game_app::settings::next_of;

use crate::car::{self, is_driving};
use crate::config::Choices;
use crate::flow::{Paused, Screen, Seen, Session, Step};
use crate::pad;
use crate::scene::{self, field_of_view};

/// Radians for a pixel of the mouse, and for a second of a stick at its end.
const MOUSE: f32 = 0.0026;
const STICK: f32 = 2.6;
/// How long one looks aside before the eyes go back ahead, in seconds.
const PATIENCE: f32 = 1.4;
/// At this speed one sees the widest, in metres per second, and how much wider.
const FAST: f32 = 42.0;
const WIDER: f32 = 0.22;

/// From where one looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum View {
    #[default]
    Behind,
    Far,
    Bonnet,
    Wheel,
}

impl View {
    const ALL: [Self; 4] = [Self::Behind, Self::Far, Self::Bonnet, Self::Wheel];

    /// How far behind and how high over the ground, for the first two.
    fn behind(self) -> Option<(f32, f32)> {
        match self {
            Self::Behind => Some((5.2, 1.0)),
            Self::Far => Some((8.4, 2.3)),
            Self::Bonnet | Self::Wheel => None,
        }
    }
}

/// How the eyes are now.
#[derive(Resource, Debug, Default)]
struct Eyes {
    view: View,
    /// Where one looks besides ahead: to the left and down.
    aside: Vec2,
    /// Seconds since that was last changed by hand.
    still: f32,
    /// Which way the eyes behind the car look: it comes after the car.
    yaw: Option<f32>,
    /// How far they are from the car: near a wall, less.
    far: f32,
}

/// See the [module docs](self).
#[derive(Debug)]
pub struct ChasePlugin;

impl Plugin for ChasePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Eyes>()
            .add_systems(OnEnter(Screen::Playing), settle)
            .add_systems(
                Update,
                (
                    look_around.in_set(Step::Input),
                    follow.in_set(Step::View).after(scene::look),
                )
                    .run_if(in_state(Screen::Playing))
                    .run_if(is_driving),
            );
    }
}

fn settle(mut eyes: ResMut<Eyes>) {
    // The view one likes stays from a game to the next.
    *eyes = Eyes {
        view: eyes.view,
        still: PATIENCE,
        ..default()
    };
}

/// Mouse and right stick turn the eyes; C, or Y on the pad, moves them.
fn look_around(
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
    motion: Res<AccumulatedMouseMotion>,
    choices: Res<Choices>,
    paused: Res<Paused>,
    time: Res<Time>,
    mut eyes: ResMut<Eyes>,
) {
    if paused.0 {
        return;
    }
    if keys.just_pressed(KeyCode::KeyC) || pad::pressed(&pads, GamepadButton::North) {
        eyes.view = next_of(&View::ALL, eyes.view, 1);
        eyes.aside = Vec2::ZERO;
    }
    let seconds = time.delta_secs();
    let stick = pad::driving(&pads).look * STICK * seconds;
    let turned = motion.delta * MOUSE * choices.0.mouse.get() + Vec2::new(stick.x, -stick.y);
    if turned == Vec2::ZERO {
        eyes.still += seconds;
    } else {
        eyes.still = 0.0;
        eyes.aside.x = wrap_angle(eyes.aside.x - turned.x);
        eyes.aside.y = (eyes.aside.y + turned.y).clamp(-0.35, 0.9);
    }
}

fn follow(
    session: Res<Session>,
    seen: Res<Seen>,
    choices: Res<Choices>,
    fixed: Res<Time<Fixed>>,
    time: Res<Time>,
    mut eyes: ResMut<Eyes>,
    camera: Single<(&mut Transform, &mut Projection), With<scene::Camera>>,
) {
    let (Some(drive), Some(pose)) = (session.0.drive(), seen.car(fixed.overstep_fraction())) else {
        return;
    };
    let speed = drive.car().speed();
    let soft = |pace: f32| 1.0 - (-pace * time.delta_secs()).exp();
    if eyes.still > PATIENCE && speed.abs() > 1.5 {
        let back = 1.0 - soft(3.5);
        eyes.aside *= back;
    }
    let body = car::place_of(&pose);
    let (mut place, mut lens) = camera.into_inner();
    *place = if let Some((far, high)) = eyes.view.behind() {
        let wanted = heading(&pose, drive.car());
        let before = eyes.yaw.unwrap_or(wanted);
        let yaw = wrap_angle(before + wrap_angle(wanted - before) * soft(5.0));
        eyes.yaw = Some(yaw);
        let turn = Quat::from_rotation_y(yaw + eyes.aside.x)
            * Quat::from_rotation_x(-(eyes.aside.y + (high / far).atan() * 0.8));
        let focus = body.translation + Vec3::Y * 1.25;
        let back = turn * Vec3::Z;
        let far = far + speed.max(0.0) * 0.025;
        let wall = Ray::new(focus, back)
            .and_then(|ray| session.0.world().solid().first_hit(&ray, far + 0.4))
            .map_or(far, |hit| (hit.distance - 0.4).max(0.9));
        // In at once, out softly: a pillar that goes by does not make it jump.
        eyes.far = if eyes.far == 0.0 || wall < eyes.far {
            wall
        } else {
            eyes.far + (wall - eyes.far) * soft(3.0)
        };
        Transform::from_translation(focus + back * eyes.far)
            .looking_at(focus + turn * Vec3::NEG_Z * 4.0 + Vec3::Y * 0.25, Vec3::Y)
    } else {
        eyes.yaw = None;
        let (ahead, aside, up) = if eyes.view == View::Wheel {
            Car::EYES
        } else {
            (0.75, 0.0, 1.22)
        };
        let from = body.transform_point(Vec3::new(aside, up, -ahead));
        let turn = Quat::from_rotation_y(eyes.aside.x) * Quat::from_rotation_x(-eyes.aside.y);
        Transform {
            translation: from,
            rotation: body.rotation * turn,
            scale: Vec3::ONE,
        }
    };
    if let Projection::Perspective(lens) = &mut *lens {
        let fast = (speed.abs() / FAST).min(1.0);
        lens.fov = field_of_view(&choices) * (1.0 + WIDER * fast * fast);
    }
}

/// Behind the car one looks where it goes more than where it points: in a
/// slide the street stays in the picture. Backwards, where it points.
fn heading(pose: &Pose, car: &Car) -> f32 {
    let speed = car.velocity().length();
    if car.speed() < 3.0 {
        return pose.yaw;
    }
    let going = game_app::domain::math::yaw_towards(car.velocity());
    let part = ((speed - 3.0) / 8.0).clamp(0.0, 1.0) * 0.6;
    wrap_angle(pose.yaw + wrap_angle(going - pose.yaw) * part)
}
