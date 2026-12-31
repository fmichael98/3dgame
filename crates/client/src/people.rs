//! The others: bodies that walk, aim, reload and fall as the game says.
//!
//! The figure is `assets/personaggi/combattente.glb` (made by
//! `scripts/personaggio.py`): some of its clips move only the legs, some
//! only what is above the belt, so they mix without masks. The chest is
//! turned here, after the clips, to where the eyes look: legs may go one way
//! and the gun another.

use core::f32::consts::{FRAC_PI_2, PI};

use bevy::app::AnimationSystems;
use bevy::asset::LoadState;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::gltf::{Gltf, GltfMaterialName};
use bevy::prelude::*;
use bevy::world_serialization::WorldInstanceReady;
use game_app::domain::body::Gait;
use game_app::domain::event::{MatchEvent, PLAYER, Who};
use game_app::domain::fighter::Fighter;
use game_app::domain::math::{wrap_angle, yaw_towards};
use game_app::domain::weapon::{Doing, Gun};
use game_app::session::Event;

use crate::flow::{Happened, Screen, Seen, Session, Step};
use crate::look::palette;
use crate::models::{self, Finish, Shape};

/// The figure, beside the other assets.
const FIGURE: &str = "personaggi/combattente.glb";
/// Metres a second at which each clip of the legs does not slide.
const STROLL: f32 = 1.45;
const JOG: f32 = 3.7;
const RUN: f32 = 6.6;
const CREEP: f32 = 1.15;
/// How long the clip of a reload is, in seconds.
const RELOAD: f32 = 2.1;
/// How far from the hips the legs may turn, in radians.
const TWIST: f32 = 1.3;

/// The clips of the figure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Clip {
    Still,
    Stroll,
    Jog,
    Run,
    Kneel,
    Creep,
    Jump,
    Aim,
    Pistol,
    Carry,
    Reload,
    Death,
}

impl Clip {
    const ALL: [(Self, &str); 12] = [
        (Self::Still, "gambe_fermo"),
        (Self::Stroll, "gambe_passo"),
        (Self::Jog, "gambe_corsetta"),
        (Self::Run, "gambe_corsa"),
        (Self::Kneel, "gambe_chino"),
        (Self::Creep, "gambe_chino_passo"),
        (Self::Jump, "gambe_salto"),
        (Self::Aim, "braccia_mira"),
        (Self::Pistol, "braccia_pistola"),
        (Self::Carry, "braccia_corsa"),
        (Self::Reload, "braccia_ricarica"),
        (Self::Death, "morte"),
    ];
}

/// The figure while it is read.
#[derive(Resource, Debug)]
struct Figure(Handle<Gltf>);

/// The clips, ready to be played: a graph for everybody.
#[derive(Resource, Debug)]
struct Clips {
    graph: Handle<AnimationGraph>,
    /// In the order of [`Clip::ALL`].
    nodes: Vec<AnimationNodeIndex>,
}

/// Cloth, and the bands that tell friend from foe.
#[derive(Resource, Debug)]
struct Wardrobe {
    cloth: Handle<StandardMaterial>,
    joints: Handle<StandardMaterial>,
    gear: Handle<StandardMaterial>,
    foe: Handle<StandardMaterial>,
    mate: Handle<StandardMaterial>,
    vest: Handle<Mesh>,
    bands: Handle<Mesh>,
    helmet: Handle<Mesh>,
    visor: Handle<Mesh>,
    guns: [Vec<(Handle<Mesh>, Handle<StandardMaterial>)>; Gun::ALL.len()],
}

/// Somebody else in the game.
#[derive(Component, Debug)]
pub struct Person(pub Who);

/// The parts of a figure that this module moves, once it has them.
#[derive(Component, Debug)]
struct Rig {
    player: Entity,
    /// From the root to the last bone below the chest.
    below: [Entity; 3],
    chest: Entity,
    /// How the chest is turned while aiming straight, with rifle and pistol.
    straight: [Quat; 2],
    guns: [Entity; Gun::ALL.len()],
    /// How much of each clip is seen.
    weights: [f32; Clip::ALL.len()],
    /// How far the legs are turned from the eyes.
    twist: f32,
    /// How much the chest obeys the eyes: less while running or falling.
    steady: f32,
    /// How far back the last shots have pushed.
    kick: f32,
}

/// See the [module docs](self).
#[derive(Debug)]
pub struct PeoplePlugin;

impl Plugin for PeoplePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, (fetch, sew))
            .add_systems(
                Update,
                (
                    name_the_clips.run_if(not(resource_exists::<Clips>)),
                    enter.run_if(resource_exists::<Clips>),
                    (stand, act).chain(),
                )
                    .chain()
                    .in_set(Step::View)
                    .run_if(in_state(Screen::Playing)),
            )
            .add_systems(
                PostUpdate,
                aim.after(AnimationSystems)
                    .before(TransformSystems::Propagate)
                    .run_if(in_state(Screen::Playing)),
            );
    }
}

fn fetch(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(Figure(assets.load(FIGURE)));
}

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// What is worn over the figure, in the measures of the bone it hangs from:
/// Y up along the back, Z ahead.
fn gear() -> [Shape; 4] {
    let [mut vest, mut bands, mut helmet, mut visor] =
        core::array::from_fn::<_, 4, _>(|_| Shape::default());
    // Plates, shoulders, pouches, a small pack.
    vest.block(v(0.0, 0.015, 0.125), v(0.30, 0.30, 0.055), 0.018);
    vest.block(v(0.0, 0.03, -0.115), v(0.31, 0.32, 0.06), 0.018);
    for side in [-1.0, 1.0] {
        vest.block(v(side * 0.115, 0.185, 0.005), v(0.055, 0.03, 0.25), 0.01);
        vest.block(v(side * 0.165, -0.04, 0.005), v(0.03, 0.17, 0.24), 0.01);
    }
    for at in [-0.092, 0.0, 0.092] {
        vest.block(v(at, -0.075, 0.168), v(0.074, 0.115, 0.036), 0.008);
    }
    vest.block(v(0.0, 0.04, -0.175), v(0.21, 0.24, 0.08), 0.02);
    // Bands that glow, seen from every side.
    bands.block(v(0.0, 0.095, 0.155), v(0.21, 0.018, 0.006), 0.002);
    bands.block(v(0.0, 0.115, -0.217), v(0.15, 0.018, 0.006), 0.002);
    for side in [-1.0, 1.0] {
        bands.block(v(side * 0.182, 0.0, 0.005), v(0.006, 0.018, 0.17), 0.002);
    }
    // A helmet of three rings, and what is in front of the eyes.
    helmet.tube(
        v(0.0, 0.085, 0.018),
        v(0.0, 0.15, 0.012),
        (0.128, 0.124),
        18,
    );
    helmet.tube(v(0.0, 0.15, 0.012), v(0.0, 0.2, 0.008), (0.124, 0.098), 18);
    helmet.tube(v(0.0, 0.2, 0.008), v(0.0, 0.224, 0.006), (0.098, 0.05), 18);
    helmet.block(v(0.0, 0.1, 0.132), v(0.16, 0.022, 0.05), 0.006);
    for side in [-1.0, 1.0] {
        helmet.block(v(side * 0.115, 0.055, 0.0), v(0.032, 0.085, 0.075), 0.01);
    }
    visor.block(v(0.0, 0.066, 0.108), v(0.145, 0.042, 0.035), 0.01);
    [vest, bands, helmet, visor]
}

fn sew(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let plain = |colour: Color, roughness: f32| StandardMaterial {
        base_color: colour,
        perceptual_roughness: roughness,
        ..default()
    };
    let glowing = |colour: Color| StandardMaterial {
        base_color: colour,
        emissive: colour.to_linear() * 5.0,
        ..default()
    };
    let guns = Gun::ALL.map(|gun| {
        let model = models::model(gun);
        model
            .body
            .into_iter()
            .chain(model.magazine)
            // Hands and sleeves are those of the figure.
            .filter(|(finish, _)| {
                !matches!(
                    finish,
                    Finish::Glove | Finish::Sleeve | Finish::Dot | Finish::Lens
                )
            })
            .map(|(finish, shape)| (meshes.add(shape.mesh()), materials.add(finish.material())))
            .collect()
    });
    let [vest, bands, helmet, visor] = gear().map(|shape| meshes.add(shape.mesh()));
    commands.insert_resource(Wardrobe {
        cloth: materials.add(plain(Color::srgb(0.37, 0.375, 0.36), 0.92)),
        joints: materials.add(plain(Color::srgb(0.17, 0.17, 0.175), 0.8)),
        gear: materials.add(plain(Color::srgb(0.235, 0.24, 0.215), 0.75)),
        foe: materials.add(glowing(palette::FOE)),
        mate: materials.add(glowing(palette::MATE)),
        vest,
        bands,
        helmet,
        visor,
        guns,
    });
}

/// Once the figure is read: a graph with all its clips side by side.
fn name_the_clips(
    figure: Res<Figure>,
    assets: Res<AssetServer>,
    figures: Res<Assets<Gltf>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut commands: Commands,
    mut told: Local<bool>,
) {
    let Some(read) = figures.get(&figure.0) else {
        if let LoadState::Failed(problem) = assets.load_state(&figure.0)
            && !*told
        {
            *told = true;
            error!("nobody will be seen: {problem}");
        }
        return;
    };
    let mut graph = AnimationGraph::new();
    let root = graph.root;
    let nodes = Clip::ALL
        .iter()
        .map(|(_, name)| {
            let clip = read.named_animations.get(*name).cloned();
            if clip.is_none() {
                error!("{FIGURE} has no «{name}»");
            }
            graph.add_clip(clip.unwrap_or_default(), 1.0, root)
        })
        .collect();
    commands.insert_resource(Clips {
        graph: graphs.add(graph),
        nodes,
    });
}

/// Brings in a figure for everybody but the player.
fn enter(
    session: Res<Session>,
    figure: Res<Figure>,
    figures: Res<Assets<Gltf>>,
    people: Query<(), With<Person>>,
    mut commands: Commands,
) {
    let others = session.0.fighters().len() - 1;
    if others == 0 || !people.is_empty() {
        return;
    }
    let Some(scene) = figures
        .get(&figure.0)
        .and_then(|read| read.scenes.first().cloned())
    else {
        return;
    };
    for who in 1..=others {
        commands
            .spawn((
                Person(who),
                DespawnOnExit(Screen::Playing),
                WorldAssetRoot(scene.clone()),
                Transform::default(),
                Visibility::Hidden,
            ))
            .observe(dress);
    }
}

/// A figure has all its bones: it is dressed, armed and set in motion.
fn dress(
    ready: On<WorldInstanceReady>,
    session: Option<Res<Session>>,
    wardrobe: Res<Wardrobe>,
    clips: Res<Clips>,
    people: Query<&Person>,
    children: Query<&Children>,
    names: Query<(&Name, &Transform)>,
    skins: Query<&GltfMaterialName>,
    mut players: Query<&mut AnimationPlayer>,
    mut commands: Commands,
) {
    let (Some(session), Ok(Person(who))) = (session, people.get(ready.entity)) else {
        return;
    };
    let mate = session
        .0
        .skirmish()
        .is_some_and(|game| game.are_mates(PLAYER, *who));
    let glow = if mate { &wardrobe.mate } else { &wardrobe.foe };
    let mut player = None;
    let mut bones: Vec<(&str, Entity, Quat)> = Vec::new();
    for part in children.iter_descendants(ready.entity) {
        if let Ok(skin) = skins.get(part) {
            let look = if skin.0 == "M_Joints" {
                &wardrobe.joints
            } else {
                &wardrobe.cloth
            };
            commands
                .entity(part)
                .insert((MeshMaterial3d(look.clone()), NoFrustumCulling));
        }
        if let Ok(mut found) = players.get_mut(part) {
            for node in &clips.nodes {
                found.play(*node).repeat().set_weight(0.0);
            }
            if let Some(node) = clips.nodes.last() {
                found
                    .play(*node)
                    .set_repeat(bevy::animation::RepeatAnimation::Never);
            }
            commands
                .entity(part)
                .insert(AnimationGraphHandle(clips.graph.clone()));
            player = Some(part);
        }
        if let Ok((name, place)) = names.get(part) {
            bones.push((name.as_str(), part, place.rotation));
        }
    }
    let bone = |wanted: &str| bones.iter().find(|(name, ..)| *name == wanted);
    let parts = (
        player,
        bone("root"),
        bone("DEF-hips"),
        bone("DEF-spine.001"),
        bone("DEF-spine.002"),
        bone("DEF-spine.003"),
        bone("DEF-head"),
        bone("ARMA"),
    );
    let (
        Some(player),
        Some(root),
        Some(hips),
        Some(waist),
        Some(chest),
        Some(back),
        Some(head),
        Some(hand),
    ) = parts
    else {
        error!("{FIGURE} lacks some of its bones");
        return;
    };
    wear(&mut commands, &wardrobe, glow, (back.1, head.1));
    let guns = arm(&mut commands, &wardrobe, hand.1);
    let rest = |name: &str| bone(name).map_or(Quat::IDENTITY, |(_, _, turn)| *turn);
    commands.entity(ready.entity).insert(Rig {
        player,
        below: [root.1, hips.1, waist.1],
        chest: chest.1,
        straight: [rest("PETTO"), rest("PETTO_PISTOLA")],
        guns,
        weights: [0.0; Clip::ALL.len()],
        twist: 0.0,
        steady: 1.0,
        kick: 0.0,
    });
}

/// Vest and helmet, on the bones of back and head.
fn wear(
    commands: &mut Commands,
    wardrobe: &Wardrobe,
    glow: &Handle<StandardMaterial>,
    (back, head): (Entity, Entity),
) {
    let worn = [
        (back, &wardrobe.vest, &wardrobe.gear),
        (back, &wardrobe.bands, glow),
        (head, &wardrobe.helmet, &wardrobe.gear),
        (head, &wardrobe.visor, glow),
    ];
    for (on, mesh, look) in worn {
        commands.entity(on).with_child((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(look.clone()),
            NoFrustumCulling,
        ));
    }
}

/// Every gun in a hand, hidden.
fn arm(commands: &mut Commands, wardrobe: &Wardrobe, hand: Entity) -> [Entity; Gun::ALL.len()] {
    Gun::ALL.map(|gun| {
        // The hand was closed around the grip of the rifle.
        let place = match gun {
            Gun::Corso => Vec3::ZERO,
            Gun::Pigna => v(0.0, -0.015, 0.053),
        };
        let held = commands
            .spawn((
                Transform::from_translation(place),
                Visibility::Hidden,
                ChildOf(hand),
            ))
            .id();
        for (mesh, look) in &wardrobe.guns[gun as usize] {
            commands.entity(held).with_child((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(look.clone()),
                NoFrustumCulling,
            ));
        }
        held
    })
}

/// Puts everybody where they are.
fn stand(
    session: Res<Session>,
    seen: Res<Seen>,
    time: Res<Time<Fixed>>,
    mut people: Query<(&Person, &Rig, &mut Transform, &mut Visibility)>,
    mut guns: Query<&mut Visibility, Without<Person>>,
) {
    for (Person(who), rig, mut place, mut visibility) in &mut people {
        let Some(fighter) = session.0.fighters().get(*who) else {
            continue;
        };
        let stand = seen.stand(*who, time.overstep_fraction());
        place.translation = stand.feet;
        // The figure looks to +Z.
        place.rotation = Quat::from_rotation_y(stand.yaw + PI + rig.twist);
        visibility.set_if_neq(Visibility::Visible);
        for gun in Gun::ALL {
            if let Ok(mut shown) = guns.get_mut(rig.guns[gun as usize]) {
                shown.set_if_neq(if fighter.arms().held() == gun {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                });
            }
        }
    }
}

/// How much of each clip somebody shows, and how fast the legs go.
fn wanted(fighter: &Fighter, back: bool) -> ([f32; Clip::ALL.len()], f32) {
    let mut weights = [0.0; Clip::ALL.len()];
    let mut show = |clip: Clip, part: f32| weights[clip as usize] = part;
    if !fighter.is_up() {
        show(Clip::Death, 1.0);
        return (weights, 1.0);
    }
    let body = fighter.body();
    let speed = body.speed();
    let crouched = matches!(body.gait(), Gait::Crouched | Gait::Sliding(_));
    let pace = if body.is_airborne() {
        show(Clip::Jump, 1.0);
        1.0
    } else if crouched {
        let moving = (speed / 0.7).min(1.0);
        show(Clip::Kneel, 1.0 - moving);
        show(Clip::Creep, moving);
        speed / CREEP
    } else {
        // From one gait to the next: two at a time.
        let steps = [
            (0.0, Clip::Still),
            (STROLL, Clip::Stroll),
            (JOG, Clip::Jog),
            (RUN, Clip::Run),
        ];
        let mut natural = speed.max(RUN);
        for pair in steps.windows(2) {
            let ((low, slow), (high, fast)) = (pair[0], pair[1]);
            if speed <= high {
                let part = (speed - low) / (high - low);
                show(slow, 1.0 - part);
                show(fast, part);
                natural = (low + (high - low) * part).max(STROLL);
                break;
            }
        }
        if speed > RUN {
            show(Clip::Run, 1.0);
            natural = RUN;
        }
        speed / natural
    };
    let arms = fighter.arms();
    if matches!(arms.doing(), Doing::Reloading(_)) {
        show(Clip::Reload, 1.0);
    } else if arms.held() == Gun::Pigna {
        show(Clip::Pistol, 1.0);
    } else if body.gait() == Gait::Sprinting {
        show(Clip::Carry, 1.0);
    } else {
        show(Clip::Aim, 1.0);
    }
    (weights, if back { -pace } else { pace })
}

/// Which way the legs turn from the eyes, and whether they step backwards.
fn stride(fighter: &Fighter) -> (f32, bool) {
    let velocity = fighter.body().velocity();
    if velocity.length_squared() < 0.09 {
        return (0.0, false);
    }
    let aside = wrap_angle(yaw_towards(velocity) - fighter.body().yaw());
    if aside.abs() <= FRAC_PI_2 + 0.15 {
        (aside.clamp(-TWIST, TWIST), false)
    } else {
        let aside = wrap_angle(aside + PI);
        (aside.clamp(-TWIST, TWIST), true)
    }
}

/// Mixes the clips.
fn act(
    session: Res<Session>,
    clips: Option<Res<Clips>>,
    time: Res<Time>,
    mut happened: MessageReader<Happened>,
    mut people: Query<(&Person, &mut Rig)>,
    mut players: Query<&mut AnimationPlayer>,
) {
    let Some(clips) = clips else { return };
    let events: Vec<Event> = happened.read().map(|one| one.0).collect();
    let soon = |pace: f32| (time.delta_secs() * pace).min(1.0);
    for (Person(who), mut rig) in &mut people {
        let (Some(fighter), Ok(mut player)) =
            (session.0.fighters().get(*who), players.get_mut(rig.player))
        else {
            continue;
        };
        let (twist, back) = stride(fighter);
        let (weights, pace) = wanted(fighter, back);
        rig.twist += (twist - rig.twist) * soon(10.0);
        let steady = if fighter.is_up() { 1.0 } else { 0.0 };
        rig.steady += (steady - rig.steady) * soon(14.0);
        rig.kick -= rig.kick * soon(12.0);
        for event in &events {
            match event {
                Event::Shot { who: shooter, .. } if shooter == who => {
                    rig.kick = (rig.kick + 0.6).min(1.0);
                }
                Event::Match(MatchEvent::Back(back)) if back == who => {
                    // Up again somewhere else: nothing to smooth out.
                    rig.weights = weights;
                    rig.steady = 1.0;
                }
                Event::Match(MatchEvent::Down { who: down, .. }) if down == who => {
                    if let Some(death) = player.animation_mut(clips.nodes[Clip::Death as usize]) {
                        death.replay();
                    }
                }
                _ => {}
            }
        }
        for (at, (clip, _)) in Clip::ALL.iter().enumerate() {
            rig.weights[at] += (weights[at] - rig.weights[at]) * soon(12.0);
            let Some(playing) = player.animation_mut(clips.nodes[at]) else {
                continue;
            };
            playing.set_weight(rig.weights[at]);
            match clip {
                Clip::Stroll | Clip::Jog | Clip::Run | Clip::Creep => {
                    playing.set_speed(pace);
                }
                Clip::Reload => {
                    if let Doing::Reloading(left) = fighter.arms().doing() {
                        let whole = fighter.arms().held().spec().reload;
                        let done = 1.0 - left.0 as f32 / whole.0 as f32;
                        playing.set_seek_time(done * RELOAD * 0.999);
                    }
                }
                _ => {}
            }
        }
    }
}

/// Turns the chest to where the eyes look, whatever the legs do.
fn aim(
    session: Res<Session>,
    seen: Res<Seen>,
    time: Res<Time<Fixed>>,
    people: Query<(&Person, &Rig)>,
    mut bones: Query<&mut Transform>,
) {
    for (Person(who), rig) in &people {
        let Some(fighter) = session.0.fighters().get(*who) else {
            continue;
        };
        let below = rig
            .below
            .iter()
            .filter_map(|bone| bones.get(*bone).ok())
            .fold(Quat::IDENTITY, |turn, bone| turn * bone.rotation);
        let pistol = fighter.arms().held() == Gun::Pigna;
        let pitch = seen.stand(*who, time.overstep_fraction()).pitch + rig.kick * 0.05;
        let chest = Quat::from_rotation_y(-rig.twist)
            * Quat::from_rotation_x(-pitch)
            * rig.straight[usize::from(pistol)];
        if let Ok(mut bone) = bones.get_mut(rig.chest) {
            bone.rotation = bone.rotation.slerp(below.inverse() * chest, rig.steady);
        }
    }
}

/// Where the muzzle of somebody's gun is drawn.
#[derive(Debug, bevy::ecs::system::SystemParam)]
pub struct Muzzles<'w, 's> {
    people: Query<'w, 's, (&'static Person, &'static Rig)>,
    places: Query<'w, 's, &'static GlobalTransform>,
}

impl Muzzles<'_, '_> {
    /// In the world; `None` for who is not drawn.
    pub fn of(&self, who: Who, gun: Gun) -> Option<Vec3> {
        let (_, rig) = self.people.iter().find(|(person, _)| person.0 == who)?;
        let held = self.places.get(rig.guns[gun as usize]).ok()?;
        Some(held.transform_point(models::muzzle(gun)))
    }
}

#[cfg(test)]
mod tests {
    use game_app::domain::body::{Moves, SPRINT, WALK};
    use game_app::domain::fixtures;
    use game_app::domain::units::{Axis, Ticks};
    use game_app::domain::weapon::Hands;

    use super::*;

    fn walking(forward: f32, strafe: f32, sprint: bool) -> Fighter {
        let world = fixtures::world();
        let mut one = Fighter::new(&world, Vec2::new(0.0, -5.0), 0.7, 1);
        let moves = Moves {
            forward: Axis::clamped(forward),
            strafe: Axis::clamped(strafe),
            sprint,
            ..Moves::default()
        };
        for _ in 0..40 {
            one.act(
                &world,
                &moves,
                Hands::default(),
                &mut Vec::new(),
                &mut Vec::new(),
            );
        }
        one
    }

    #[test]
    fn legs_go_where_the_body_goes() {
        assert_eq!(stride(&walking(0.0, 0.0, false)), (0.0, false));
        let (twist, back) = stride(&walking(1.0, 0.0, false));
        assert!(twist.abs() < 1e-3 && !back);
        let (twist, back) = stride(&walking(-1.0, 0.0, false));
        assert!(twist.abs() < 1e-3 && back);
        let (twist, _) = stride(&walking(0.0, 1.0, false));
        assert!(twist < -1.0, "to the right is a smaller yaw: {twist}");
    }

    #[test]
    fn half_the_clips_are_for_the_legs_and_their_parts_make_one() {
        for (one, natural) in [
            (walking(1.0, 0.0, false), WALK),
            (walking(1.0, 0.0, true), SPRINT),
            (walking(0.0, 0.0, false), 0.0),
        ] {
            let (weights, pace) = wanted(&one, false);
            let legs: f32 = weights[..Clip::Aim as usize].iter().sum();
            let arms: f32 = weights[Clip::Aim as usize..Clip::Death as usize]
                .iter()
                .sum();
            assert!((legs - 1.0).abs() < 1e-5 && (arms - 1.0).abs() < 1e-5);
            assert!((one.body().speed() - natural).abs() < 0.01 && pace < 1.3);
        }
        let mut down = walking(0.0, 0.0, false);
        down.hurt(200.0, Ticks(9));
        assert_eq!(wanted(&down, false).0[Clip::Death as usize], 1.0);
    }
}
