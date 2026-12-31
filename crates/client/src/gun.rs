//! The gun in the hands: where it is held, how it follows the body, kicks,
//! and is reloaded. It only shows what the game says.
//!
//! It hangs from the camera, drawn [`SMALL`] times its size and as much
//! closer: it looks the same and does not enter the walls.

use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use game_app::domain::body::Gait;
use game_app::domain::event::PLAYER;
use game_app::domain::solid::Ray;
use game_app::domain::weapon::{Doing, Gun};
use game_app::session::Event;

use crate::city::TowardsSun;
use crate::config::{Choices, Hour};
use crate::flow::{Asked, Happened, Screen, Seen, Session, Step};
use crate::models::{self, Finish};
use crate::scene;
use crate::spyglass::Spyglass;

/// See the [module docs](self).
pub const SMALL: f32 = 0.25;
/// How dark the gun gets where the sun does not reach.
const SHADE: f32 = 0.3;
/// Its colours at night, when it would be a black hole in the picture.
const NIGHT: f32 = 1.9;

/// What holds the gun.
#[derive(Component, Debug)]
struct Held(Gun);

/// The magazine of a gun.
#[derive(Component, Debug)]
struct Magazine(Gun);

/// The measures of the guns, for who must know where things are.
#[derive(Resource, Debug, Clone, Copy)]
pub struct Measures([Measure; Gun::ALL.len()]);

#[derive(Debug, Clone, Copy)]
struct Measure {
    sight: f32,
    muzzle: Vec3,
    hip: Vec3,
    aimed: f32,
}

/// Movements that are only seen: they come and go by themselves.
#[derive(Resource, Debug, Default)]
struct Liveliness {
    /// The gun lags behind the view when it turns.
    sway: Vec2,
    /// How far back the last shots have pushed it.
    kick: f32,
    /// 0 with the gun ready, 1 sprinting.
    lowered: f32,
    /// Where the steps are in their swing.
    swing: f32,
    /// How much of the swing is seen.
    pace: f32,
}

/// How the parts look, in the sun; and how much sun there is, from 0 to 1.
///
/// The gun is too small for the shadows of the city: they would be drawn on
/// it as stripes. It asks the city whether the sun reaches the eyes instead.
#[derive(Resource, Debug)]
struct Looks {
    parts: Vec<(Handle<StandardMaterial>, LinearRgba)>,
    dot: Handle<StandardMaterial>,
    /// What its colours are multiplied by.
    light: f32,
}

/// Where the muzzle was drawn in the last frame, in the world.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct Muzzle(pub Vec3);

/// See the [module docs](self).
#[derive(Debug)]
pub struct GunPlugin;

impl Plugin for GunPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Liveliness>()
            .init_resource::<Muzzle>()
            .add_systems(OnEnter(Screen::Playing), hang)
            .add_systems(
                Update,
                (feel, hold_the_gun, change, light_up)
                    .chain()
                    .in_set(Step::View)
                    .after(scene::look)
                    .run_if(in_state(Screen::Playing)),
            );
    }
}

fn hang(
    mut commands: Commands,
    camera: Single<Entity, With<scene::Camera>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let looks = Finish::ALL.map(|finish| (finish, materials.add(finish.material())));
    let look = |finish: Finish| {
        looks
            .iter()
            .find(|(of, _)| *of == finish)
            .map(|(_, look)| look.clone())
            .unwrap_or_default()
    };
    let measures = Gun::ALL.map(|gun| {
        let model = models::model(gun);
        let measure = Measure {
            sight: model.sight,
            muzzle: model.muzzle,
            hip: model.hip,
            aimed: model.aimed,
        };
        let mut dress = |shape: models::Shape, finish: Finish| {
            (
                Mesh3d(meshes.add(shape.mesh())),
                MeshMaterial3d(look(finish)),
                NotShadowCaster,
                NotShadowReceiver,
            )
        };
        let body: Vec<_> = model
            .body
            .into_iter()
            .map(|(finish, shape)| dress(shape, finish))
            .collect();
        let magazine: Vec<_> = model
            .magazine
            .into_iter()
            .map(|(finish, shape)| dress(shape, finish))
            .collect();
        commands.entity(*camera).with_children(|camera| {
            camera
                .spawn((
                    Held(gun),
                    DespawnOnExit(Screen::Playing),
                    Transform::from_scale(Vec3::splat(SMALL)),
                    Visibility::Hidden,
                ))
                .with_children(|held| {
                    for part in body {
                        held.spawn(part);
                    }
                    held.spawn((Magazine(gun), Transform::default(), Visibility::Inherited))
                        .with_children(|holder| {
                            for part in magazine {
                                holder.spawn(part);
                            }
                        });
                });
        });
        measure
    });
    commands.insert_resource(Measures(measures));
    let lit = looks.iter().filter_map(|(finish, look)| {
        let colour = materials.get(look)?.base_color.to_linear();
        (!matches!(finish, Finish::Dot | Finish::Lens)).then(|| (look.clone(), colour))
    });
    commands.insert_resource(Looks {
        parts: lit.collect(),
        dot: look(Finish::Dot),
        light: 1.0,
    });
}

/// In the shade the gun is dark; the red dot is seen only behind the sight.
fn light_up(
    session: Res<Session>,
    choices: Res<Choices>,
    sun: Res<TowardsSun>,
    time: Res<Time>,
    mut looks: ResMut<Looks>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut dot_on: Local<Option<bool>>,
) {
    let eye = session.0.body().eye();
    let reached = Ray::new(eye, sun.0)
        .is_none_or(|ray| session.0.world().solid().first_hit(&ray, 250.0).is_none());
    let wanted = match choices.0.hour {
        Hour::Night => NIGHT,
        Hour::Day if reached => 1.0,
        Hour::Day => SHADE,
    };
    let before = looks.light;
    looks.light += (wanted - before) * (10.0 * time.delta_secs()).min(1.0);
    if (looks.light - wanted).abs() < 0.005 {
        looks.light = wanted;
    }
    if (looks.light - before).abs() > f32::EPSILON {
        let light = looks.light;
        for (part, colour) in &looks.parts {
            if let Some(mut material) = materials.get_mut(part) {
                let LinearRgba {
                    red,
                    green,
                    blue,
                    alpha,
                } = *colour;
                material.base_color =
                    Color::linear_rgba(red * light, green * light, blue * light, alpha);
            }
        }
    }
    let aiming = session.0.arms().aim() > 0.6;
    if *dot_on != Some(aiming)
        && let Some(mut dot) = materials.get_mut(&looks.dot)
    {
        *dot_on = Some(aiming);
        let light = Finish::Dot.material().emissive;
        dot.emissive = if aiming { light } else { LinearRgba::BLACK };
    }
}

/// Moves what is only seen.
fn feel(
    session: Res<Session>,
    asked: Res<Asked>,
    time: Res<Time>,
    mut happened: MessageReader<Happened>,
    mut alive: ResMut<Liveliness>,
) {
    let seconds = time.delta_secs();
    let towards =
        |now: f32, wanted: f32, pace: f32| now + (wanted - now) * (pace * seconds).min(1.0);
    let turned = Vec2::new(asked.pressed.moves.turn, asked.pressed.moves.tilt);
    let wanted = (turned * 0.9).clamp_length_max(0.06);
    alive.sway.x = towards(alive.sway.x, wanted.x, 9.0);
    alive.sway.y = towards(alive.sway.y, wanted.y, 9.0);
    for Happened(event) in happened.read() {
        if matches!(event, Event::Shot { who: PLAYER, .. }) {
            alive.kick = (alive.kick + 0.6).min(1.0);
        }
    }
    alive.kick = towards(alive.kick, 0.0, 14.0);
    let body = session.0.body();
    let sprinting = body.gait() == Gait::Sprinting;
    alive.lowered = towards(alive.lowered, f32::from(u8::from(sprinting)), 9.0);
    let walking = !body.is_airborne() && !matches!(body.gait(), Gait::Sliding(_));
    let pace = if walking {
        (body.speed() / 5.0).min(1.3)
    } else {
        0.0
    };
    alive.pace = towards(alive.pace, pace, 8.0);
    // By the metres walked: a step every two and a half, longer when running.
    let step = 2.0 + body.speed() * 0.1;
    alive.swing += seconds * body.speed() / step * core::f32::consts::PI;
}

/// How far a change of magazine has come, from 0 to 1; 0 when there is none.
fn reloading(session: &Session) -> f32 {
    match session.0.arms().doing() {
        Doing::Reloading(left) => {
            1.0 - left.0 as f32 / session.0.arms().held().spec().reload.0 as f32
        }
        _ => 0.0,
    }
}

/// A hump: 0 outside `from..to`, 1 in its middle part, soft at both ends.
fn hump(at: f32, from: f32, to: f32, soft: f32) -> f32 {
    let rise = ((at - from) / soft).clamp(0.0, 1.0);
    let fall = ((to - at) / soft).clamp(0.0, 1.0);
    let part = rise.min(fall);
    part * part * (3.0 - 2.0 * part)
}

/// Puts the gun where the hands have it now.
fn hold_the_gun(
    session: Res<Session>,
    seen: Res<Seen>,
    alive: Res<Liveliness>,
    measures: Res<Measures>,
    time: Res<Time<Fixed>>,
    camera: Single<&Transform, (With<scene::Camera>, Without<Held>, Without<Magazine>)>,
    mut held: Query<(&Held, &mut Transform), Without<Magazine>>,
    mut magazines: Query<(&Magazine, &mut Transform), Without<Held>>,
    mut muzzle: ResMut<Muzzle>,
) {
    let arms = session.0.arms();
    let gun = arms.held();
    let measure = measures.0[gun as usize];
    let aim = seen.between(time.overstep_fraction()).aim;
    let aim = aim * aim * (3.0 - 2.0 * aim);
    let loose = 1.0 - aim * 0.92;

    let hip = measure.hip;
    let eye = Vec3::new(0.0, -measure.sight, measure.aimed);
    let mut place = hip.lerp(eye, aim);
    // A side to side for every two steps, an up and down for each: round,
    // without the jolt of a bounce.
    let swing = Vec2::new(alive.swing.sin(), -(alive.swing * 2.0).cos() * 0.5) * alive.pace;
    place += Vec3::new(swing.x * 0.009, swing.y * 0.006, 0.0) * loose;
    place += Vec3::new(alive.sway.x * 0.35, -alive.sway.y * 0.35, 0.0) * loose;
    place.z += alive.kick * if aim > 0.5 { 0.022 } else { 0.035 };

    let mut turn = Quat::from_rotation_y(alive.sway.x * 1.2 * loose)
        * Quat::from_rotation_x(alive.sway.y * loose + alive.kick * 0.035 * loose);

    // Running, the gun crosses the chest.
    let low = alive.lowered;
    place += Vec3::new(-0.05, -0.04, 0.02) * low;
    turn *= Quat::from_rotation_y(0.75 * low) * Quat::from_rotation_x(-0.42 * low);

    // Changing the magazine, it comes up and leans to show its side.
    let changed = reloading(&session);
    let shown = hump(changed, 0.0, 1.0, 0.22);
    place += Vec3::new(-0.035, 0.03, 0.03) * shown;
    turn *= Quat::from_rotation_z(-0.55 * shown) * Quat::from_rotation_x(0.32 * shown);

    // Coming up after a change of gun.
    if let Doing::Raising(left) = arms.doing() {
        let part = left.0 as f32 / gun.spec().raise.0 as f32;
        place.y -= part * part * 0.3;
        turn *= Quat::from_rotation_x(-0.9 * part * part);
    }

    for (Held(of), mut transform) in &mut held {
        if *of == gun {
            transform.translation = place * SMALL;
            transform.rotation = turn;
        }
    }
    let out = hump(changed, 0.14, 0.78, 0.2);
    for (Magazine(of), mut transform) in &mut magazines {
        transform.translation = if *of == gun {
            Vec3::new(-0.02, -0.42, 0.06) * out
        } else {
            Vec3::ZERO
        };
    }
    let drawn = (place + turn * measure.muzzle) * SMALL;
    muzzle.0 = camera.transform_point(drawn);
}

/// Shows only the gun in the hands, and none to who is down.
fn change(
    session: Res<Session>,
    spyglass: Res<Spyglass>,
    mut held: Query<(&Held, &mut Visibility)>,
) {
    let me = session.0.player();
    for (Held(of), mut visibility) in &mut held {
        let shown = me.is_up() && !spyglass.is_up() && *of == me.arms().held();
        visibility.set_if_neq(if shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hump_is_flat_outside_and_full_inside() {
        assert_eq!(hump(0.0, 0.0, 1.0, 0.2), 0.0);
        assert_eq!(hump(0.5, 0.0, 1.0, 0.2), 1.0);
        assert_eq!(hump(1.0, 0.0, 1.0, 0.2), 0.0);
        assert!((hump(0.1, 0.0, 1.0, 0.2) - 0.5).abs() < 1e-5);
    }
}
