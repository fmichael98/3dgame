//! The eyes and the light: the camera, the sky and the sun.

use bevy::anti_alias::fxaa::Fxaa;
use bevy::anti_alias::smaa::Smaa;
use bevy::anti_alias::taa::TemporalAntiAliasing;
use bevy::camera::{Exposure, Hdr};
use bevy::core_pipeline::prepass::DepthPrepass;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::atmosphere::ScatteringMedium;
use bevy::light::light_consts::lux;
use bevy::light::{
    Atmosphere, AtmosphereEnvironmentMapLight, CascadeShadowConfigBuilder,
    DirectionalLightShadowMap, SunDisk,
};
use bevy::pbr::{
    AtmosphereSettings, ContactShadows, DistanceFog, FogFalloff, ScreenSpaceAmbientOcclusion,
};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::render::occlusion_culling::OcclusionCulling;
use bevy::render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection};
use game_app::domain::body::PITCH_LIMIT;
use game_app::domain::math::lerp;

use crate::city::TowardsSun;
use crate::config::{ClientConfig, Quality};
use crate::flow::{Asked, Paused, Screen, Seen, Session, Step};
use crate::look::palette;

/// The camera one looks through.
#[derive(Component, Debug)]
pub struct Camera;

/// The sun.
#[derive(Component, Debug)]
struct Sun;

/// Vertical field of view at the hip and with the sights at the eye.
pub const FIELD_OF_VIEW: f32 = 1.02;
const AIMED_VIEW: f32 = 0.74;
/// Light of the sun without an atmosphere to filter it, in lux.
const PLAIN_SUNLIGHT: f32 = 11_000.0;
/// Light thrown back into the shade by sunlit walls, under a real sky.
const BOUNCED_LIGHT: f32 = 1_700.0;
/// Light of the sky without an atmosphere to give it.
const PLAIN_SKYLIGHT: f32 = 1_600.0;
/// The exposure of a sunny day.
const EXPOSURE: f32 = 13.55;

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
            .add_systems(OnEnter(Screen::Playing), turn_the_sun)
            .add_systems(
                Update,
                look.in_set(Step::View).run_if(in_state(Screen::Playing)),
            );
    }
}

fn setup(
    mut commands: Commands,
    config: Res<ClientConfig>,
    mut mediums: ResMut<Assets<ScatteringMedium>>,
) {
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
    if real_sky {
        camera.insert((
            AtmosphereSettings::default(),
            AtmosphereEnvironmentMapLight::default(),
            Exposure { ev100: EXPOSURE },
            grading(),
            Bloom::NATURAL,
            DepthPrepass,
        ));
        if config.skip_hidden {
            camera.insert(OcclusionCulling);
        }
    } else {
        camera.insert(DistanceFog {
            color: Color::srgb(0.72, 0.8, 0.9),
            falloff: FogFalloff::from_visibility_squared(2600.0),
            ..default()
        });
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

    let mut sun = commands.spawn((
        DirectionalLight {
            shadow_maps_enabled: real_sky,
            contact_shadows_enabled: quality == Quality::High,
            illuminance: if real_sky {
                lux::RAW_SUNLIGHT
            } else {
                PLAIN_SUNLIGHT
            },
            ..default()
        },
        Sun,
        CascadeShadowConfigBuilder {
            num_cascades: if quality == Quality::High { 4 } else { 3 },
            first_cascade_far_bound: 12.0,
            maximum_distance: if quality == Quality::High {
                280.0
            } else {
                160.0
            },
            ..default()
        }
        .build(),
        Transform::from_xyz(0.3, 1.0, 0.4).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    if real_sky {
        sun.insert(SunDisk::EARTH);
        commands.spawn(Atmosphere::earth(
            mediums.add(ScatteringMedium::earth(256, 256)),
        ));
        // The sky lights the shade; a little warm light stands for what
        // sunlit walls throw back, or shade would be blue.
        commands.insert_resource(GlobalAmbientLight {
            color: Color::srgb(1.0, 0.93, 0.82),
            brightness: BOUNCED_LIGHT,
            ..default()
        });
    } else {
        commands.insert_resource(GlobalAmbientLight {
            color: Color::srgb(0.8, 0.88, 1.0),
            brightness: PLAIN_SKYLIGHT,
            ..default()
        });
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

fn turn_the_sun(towards: Res<TowardsSun>, mut sun: Single<&mut Transform, With<Sun>>) {
    sun.look_to(-towards.0, Vec3::Y);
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
