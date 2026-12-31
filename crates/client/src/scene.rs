//! The eyes: the camera, and the sun or moon it sees by (`night` says how).

use bevy::anti_alias::fxaa::Fxaa;
use bevy::anti_alias::smaa::Smaa;
use bevy::anti_alias::taa::TemporalAntiAliasing;
use bevy::camera::Hdr;
use bevy::core_pipeline::prepass::DepthPrepass;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::DirectionalLightShadowMap;
use bevy::pbr::{ContactShadows, ScreenSpaceAmbientOcclusion};
use bevy::prelude::*;
use bevy::render::occlusion_culling::OcclusionCulling;
use bevy::render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection};
use game_app::domain::body::PITCH_LIMIT;
use game_app::domain::math::lerp;

use crate::config::{ClientConfig, Quality};
use crate::flow::{Asked, Paused, Screen, Seen, Session, Step};
use crate::look::palette;

/// The camera one looks through.
#[derive(Component, Debug)]
pub struct Camera;

/// The sun, or the moon.
#[derive(Component, Debug)]
pub struct Sun;

/// Vertical field of view at the hip and with the sights at the eye.
pub const FIELD_OF_VIEW: f32 = 1.02;
const AIMED_VIEW: f32 = 0.74;

/// See the [module docs](self).
#[derive(Debug)]
pub struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        let quality = app
            .world()
            .get_resource::<ClientConfig>()
            .map_or(Quality::High, |config| config.quality);
        app.insert_resource(ClearColor(palette::SKY))
            .insert_resource(DirectionalLightShadowMap {
                size: match quality {
                    Quality::Low => 1024,
                    Quality::Medium => 2048,
                    Quality::High => 4096,
                },
            })
            .add_systems(Startup, setup)
            .add_systems(
                Update,
                look.in_set(Step::View).run_if(in_state(Screen::Playing)),
            );
    }
}

fn setup(mut commands: Commands, config: Res<ClientConfig>) {
    let quality = config.quality;
    let real_sky = quality != Quality::Low;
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
    if real_sky {
        camera.insert((grading(), DepthPrepass));
        if config.skip_hidden {
            camera.insert(OcclusionCulling);
        }
    }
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

    commands.spawn((
        DirectionalLight {
            shadow_maps_enabled: real_sky,
            contact_shadows_enabled: quality == Quality::High,
            ..default()
        },
        Sun,
    ));
    commands.init_resource::<GlobalAmbientLight>();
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
    camera: Single<(&mut Transform, &mut Projection), With<Camera>>,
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
    if let Projection::Perspective(lens) = &mut *projection {
        let part = eyes.aim * eyes.aim * (3.0 - 2.0 * eyes.aim);
        lens.fov = lerp(FIELD_OF_VIEW, AIMED_VIEW, part);
    }
}
