//! The eyes: the camera, and the sun or moon it sees by (`night` says how).

use bevy::anti_alias::fxaa::Fxaa;
use bevy::anti_alias::smaa::Smaa;
use bevy::anti_alias::taa::TemporalAntiAliasing;
use bevy::camera::Hdr;
use bevy::core_pipeline::prepass::{DepthPrepass, MotionVectorPrepass, NormalPrepass};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::DirectionalLightShadowMap;
use bevy::pbr::{ContactShadows, ScreenSpaceAmbientOcclusion};
use bevy::prelude::*;
use bevy::render::occlusion_culling::OcclusionCulling;
use bevy::render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection};
use game_app::domain::body::PITCH_LIMIT;
use game_app::domain::math::lerp;

use crate::config::{Choices, ClientConfig, Quality};
use crate::flow::{Asked, Paused, Screen, Seen, Session, Step};
use crate::look::palette;

/// The camera one looks through.
#[derive(Component, Debug)]
pub struct Camera;

/// The sun, or the moon.
#[derive(Component, Debug)]
pub struct Sun;

/// The vertical field of view with 90 degrees from side to side, 16:9.
const FIELD_OF_VIEW: f32 = 1.02;
/// What is left of it with the sights at the eye.
const AIMED: f32 = 0.74;

/// The vertical field of view, from the one chosen from side to side.
pub fn field_of_view(choices: &Choices) -> f32 {
    ((choices.0.view.get().to_radians() / 2.0).tan() * 9.0 / 16.0).atan() * 2.0
}

/// See the [module docs](self).
#[derive(Debug)]
pub struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ClearColor(palette::SKY))
            .init_resource::<DirectionalLightShadowMap>()
            .add_systems(Startup, setup)
            .add_systems(Update, dress_the_lens)
            .add_systems(
                Update,
                look.in_set(Step::View).run_if(in_state(Screen::Playing)),
            );
    }
}

fn setup(mut commands: Commands, config: Res<ClientConfig>) {
    let mut camera = commands.spawn((
        Camera3d::default(),
        Camera,
        SpatialListener::new(0.2),
        Hdr,
        Msaa::Off,
        Projection::Perspective(PerspectiveProjection {
            fov: FIELD_OF_VIEW,
            // The gun is drawn small and close, so that it never enters walls.
            near: 0.02,
            far: 12_000.0,
            ..default()
        }),
        Tonemapping::TonyMcMapface,
        Transform::from_xyz(0.0, 40.0, 0.0),
    ));
    // Sky, exposure and fog are of the hour: see `night`.
    camera.insert((grading(), DepthPrepass));
    if config.skip_hidden {
        camera.insert(OcclusionCulling);
    }
    commands.spawn((DirectionalLight::default(), Sun));
    commands.init_resource::<GlobalAmbientLight>();
}

/// What cleans and shades the picture, by quality; again when it changes.
fn dress_the_lens(
    choices: Res<Choices>,
    camera: Single<Entity, With<Camera>>,
    mut sun: Single<&mut DirectionalLight, With<Sun>>,
    mut shadows: ResMut<DirectionalLightShadowMap>,
    mut commands: Commands,
    mut last: Local<Option<Quality>>,
) {
    let quality = choices.0.quality;
    if *last == Some(quality) {
        return;
    }
    *last = Some(quality);
    sun.shadow_maps_enabled = quality != Quality::Low;
    sun.contact_shadows_enabled = quality == Quality::High;
    shadows.size = match quality {
        Quality::Low => 1024,
        Quality::Medium => 2048,
        Quality::High => 4096,
    };
    let mut camera = commands.entity(*camera);
    camera.remove::<(
        Fxaa,
        Smaa,
        TemporalAntiAliasing,
        ScreenSpaceAmbientOcclusion,
        ContactShadows,
        NormalPrepass,
        MotionVectorPrepass,
    )>();
    match quality {
        Quality::Low => {
            camera.insert(Fxaa::default());
        }
        Quality::Medium => {
            camera.insert(Smaa::default());
        }
        Quality::High => {
            camera.insert((
                TemporalAntiAliasing::default(),
                ScreenSpaceAmbientOcclusion::default(),
                ContactShadows::default(),
            ));
        }
    }
}

/// A little more contrast and colour than the plain curve gives.
fn grading() -> ColorGrading {
    let section = ColorGradingSection {
        contrast: 1.025,
        saturation: 1.04,
        ..default()
    };
    ColorGrading {
        global: ColorGradingGlobal {
            post_saturation: 1.05,
            ..default()
        },
        shadows: section,
        midtones: section,
        highlights: section,
    }
}

/// Puts the camera where the eyes are.
pub fn look(
    session: Res<Session>,
    seen: Res<Seen>,
    asked: Res<Asked>,
    paused: Res<Paused>,
    time: Res<Time<Fixed>>,
    choices: Res<Choices>,
    camera: Single<(&mut Transform, &mut Projection), With<Camera>>,
    mut fallen: Local<f32>,
) {
    let body = session.0.body();
    let eyes = seen.between(time.overstep_fraction());
    // The mouse turns the view at once; the body follows at its next step.
    let waiting = if paused.0 {
        Vec2::ZERO
    } else {
        Vec2::new(asked.pressed.moves.turn, asked.pressed.moves.tilt)
    };
    let yaw = body.yaw() + waiting.x + eyes.recoil.x;
    let pitch = (body.pitch() + waiting.y).clamp(-PITCH_LIMIT, PITCH_LIMIT) + eyes.recoil.y;
    let (mut place, mut projection) = camera.into_inner();
    place.translation = eyes.at;
    place.rotation = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch);
    // Who goes down sees the street from the side.
    if session.0.player().is_up() {
        *fallen = 0.0;
    } else {
        *fallen += (1.0 - *fallen) * (time.delta_secs() * 5.0).min(1.0);
        place.translation.y -= *fallen * (body.tall() - 0.35);
        place.rotation *= Quat::from_rotation_z(*fallen * 1.1);
    }
    if let Projection::Perspective(lens) = &mut *projection {
        let part = eyes.aim * eyes.aim * (3.0 - 2.0 * eyes.aim);
        let wide = field_of_view(&choices);
        lens.fov = lerp(wide, wide * AIMED, part);
    }
}
