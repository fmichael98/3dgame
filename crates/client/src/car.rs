//! The car one drives, as it is seen: its body, wheels that turn, steer and
//! follow the ground, and its lights.

use bevy::gltf::GltfMaterialName;
use bevy::prelude::*;
use bevy::world_serialization::WorldInstanceReady;
use game_app::domain::car::{Pose, WHEEL_RADIUS, WHEELS};
use game_app::domain::math::to_world;

use crate::config::{Choices, Hour, Quality};
use crate::flow::{Paused, Screen, Seen, Session, Step};
use crate::pad;

/// The model; `scripts/auto.py` makes it.
const MODEL: &str = "veicoli/rav4.glb#Scene0";

/// Where the head lamps are, on the right side: aside, up, ahead.
const HEAD_LAMP: Vec3 = Vec3::new(0.57, 0.85, -1.86);
/// How strong they are, in lumens as the engine counts them.
const BEAM: f32 = 700_000.0;

/// The whole of the car; everything of it hangs from here.
#[derive(Component, Debug)]
pub struct Ride;

/// A wheel, by its number.
#[derive(Component, Debug)]
struct Turning(usize);

/// The beams, on or off with the lights.
#[derive(Component, Debug)]
struct Beam;

/// Whether the head lamps are on.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
struct HeadLamps(bool);

/// What shines on it, and how much.
#[derive(Resource, Debug, Default)]
struct Shining {
    heads: Option<Handle<StandardMaterial>>,
    tails: Option<Handle<StandardMaterial>>,
    /// Lamps on, brakes on: as they were last written.
    shown: Option<(bool, bool)>,
}

/// See the [module docs](self).
#[derive(Debug)]
pub struct CarPlugin;

impl Plugin for CarPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(HeadLamps(true))
            .init_resource::<Shining>()
            .add_systems(OnEnter(Screen::Playing), bring.run_if(is_driving))
            .add_systems(
                Update,
                (switch.in_set(Step::Input), (roll, shine).in_set(Step::View))
                    .run_if(in_state(Screen::Playing))
                    .run_if(is_driving),
            );
    }
}

/// Whether what is played is played in a car.
pub fn is_driving(session: Option<Res<Session>>) -> bool {
    session.is_some_and(|session| session.0.drive().is_some())
}

/// Where the car is drawn.
pub fn place_of(pose: &Pose) -> Transform {
    Transform {
        translation: to_world(pose.at, pose.height),
        rotation: Quat::from_rotation_y(pose.yaw)
            * Quat::from_rotation_x(pose.pitch)
            * Quat::from_rotation_z(-pose.roll),
        scale: Vec3::ONE,
    }
}

fn bring(
    mut commands: Commands,
    assets: Res<AssetServer>,
    choices: Res<Choices>,
    seen: Res<Seen>,
    mut shining: ResMut<Shining>,
    mut lamps: ResMut<HeadLamps>,
) {
    *shining = Shining::default();
    lamps.0 = choices.0.hour == Hour::Night;
    let place = seen.car(1.0).map(|pose| place_of(&pose));
    commands
        .spawn((
            Ride,
            DespawnOnExit(Screen::Playing),
            WorldAssetRoot(assets.load(MODEL)),
            place.unwrap_or_default(),
            Visibility::Inherited,
        ))
        .observe(fit)
        .with_children(|car| {
            for side in [-1.0, 1.0] {
                let from = HEAD_LAMP * Vec3::new(side, 1.0, 1.0) - Vec3::Z * 0.2;
                let towards = from + Vec3::new(side * 0.6, -0.75, -14.0);
                car.spawn((
                    Beam,
                    SpotLight {
                        color: Color::srgb(1.0, 0.93, 0.80),
                        intensity: BEAM,
                        range: 70.0,
                        radius: 0.05,
                        inner_angle: 0.16,
                        outer_angle: 0.62,
                        // One of the two is enough to have shadows.
                        shadow_maps_enabled: side > 0.0 && choices.0.quality == Quality::High,
                        ..default()
                    },
                    Transform::from_translation(from).looking_at(towards, Vec3::Y),
                    Visibility::Hidden,
                ));
            }
        });
}

/// The model is there: which of its parts move, which shine.
fn fit(
    ready: On<WorldInstanceReady>,
    children: Query<&Children>,
    names: Query<&Name>,
    paints: Query<(&GltfMaterialName, &MeshMaterial3d<StandardMaterial>)>,
    mut shining: ResMut<Shining>,
    mut commands: Commands,
) {
    let mut wheels = 0;
    for part in children.iter_descendants(ready.entity) {
        let wheel = names
            .get(part)
            .ok()
            .and_then(|name| name.strip_prefix("RUOTA_")?.parse::<usize>().ok());
        if let Some(number @ 1..=4) = wheel
            && children.contains(part)
        {
            commands.entity(part).insert(Turning(number - 1));
            wheels += 1;
        }
        if let Ok((name, paint)) = paints.get(part) {
            match name.0.as_str() {
                "FARI" => shining.heads = Some(paint.0.clone()),
                "STOP" => shining.tails = Some(paint.0.clone()),
                _ => {}
            }
        }
    }
    if wheels != 4 {
        error!("{MODEL} has {wheels} wheels");
    }
}

/// F, or X on the pad.
fn switch(
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
    paused: Res<Paused>,
    mut lamps: ResMut<HeadLamps>,
) {
    let asked = keys.just_pressed(KeyCode::KeyF) || pad::pressed(&pads, GamepadButton::West);
    if asked && !paused.0 {
        lamps.0 = !lamps.0;
    }
}

/// Puts the car, and each of its wheels, where they are now.
fn roll(
    seen: Res<Seen>,
    time: Res<Time<Fixed>>,
    mut car: Single<&mut Transform, With<Ride>>,
    mut wheels: Query<(&Turning, &mut Transform), Without<Ride>>,
) {
    let Some(pose) = seen.car(time.overstep_fraction()) else {
        return;
    };
    **car = place_of(&pose);
    for (Turning(index), mut place) in &mut wheels {
        let (wheel, rest) = (pose.wheels[*index], WHEELS[*index]);
        place.translation = Vec3::new(rest.y, WHEEL_RADIUS + wheel.pressed, -rest.x);
        let steer = if *index < 2 { pose.steer } else { 0.0 };
        place.rotation = Quat::from_rotation_y(-steer) * Quat::from_rotation_x(-wheel.turn);
    }
}

fn shine(
    session: Res<Session>,
    lamps: Res<HeadLamps>,
    choices: Res<Choices>,
    mut shining: ResMut<Shining>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut beams: Query<&mut Visibility, With<Beam>>,
) {
    let Some(drive) = session.0.drive() else {
        return;
    };
    let on = (lamps.0, drive.car().is_braking());
    for mut beam in &mut beams {
        // By day the sun is thousands of times stronger.
        beam.set_if_neq(if lamps.0 && choices.0.hour == Hour::Night {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    let (Some(heads), Some(tails)) = (&shining.heads, &shining.tails) else {
        return;
    };
    if shining.shown == Some(on) {
        return;
    }
    if let Some(mut head) = materials.get_mut(heads) {
        let light = if on.0 { 7.0 } else { 0.0 };
        head.emissive = LinearRgba::rgb(light, light * 0.93, light * 0.78);
    }
    if let Some(mut tail) = materials.get_mut(tails) {
        let light = match on {
            (_, true) => 5.0,
            (true, false) => 0.7,
            _ => 0.0,
        };
        tail.emissive = LinearRgba::rgb(light, light * 0.03, light * 0.02);
    }
    shining.shown = Some(on);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_model_goes_the_way_the_car_goes() {
        let pose = Pose {
            yaw: core::f32::consts::FRAC_PI_2,
            pitch: 0.1,
            roll: 0.1,
            ..Pose::default()
        };
        let place = place_of(&pose);
        // A yaw of a quarter turn looks to the west.
        assert!(place.forward().x < -0.99 && place.forward().y > 0.05);
        assert!(place.right().y < -0.05, "leaning to the right");
    }
}
