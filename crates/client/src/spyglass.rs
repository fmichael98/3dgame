//! A spyglass: while a key is held one sees far things near, as near as the
//! wheel says. Only eyes: the game does not know of it.

use bevy::input::mouse::AccumulatedMouseScroll;
use bevy::prelude::*;

use crate::flow::{Paused, Screen, Session, Step};
use crate::look::{Fonts, palette, written};

/// How many times nearer, at the least, at the most, and at first.
const LEAST: f32 = 2.0;
const MOST: f32 = 24.0;
const USUAL: f32 = 6.0;
/// What a notch of the wheel multiplies it by.
const NOTCH: f32 = 1.2;

/// See the [module docs](self).
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct Spyglass {
    power: f32,
    /// How far it has come to the eye, from 0 to 1.
    raised: f32,
}

impl Default for Spyglass {
    fn default() -> Self {
        Self {
            power: USUAL,
            raised: 0.0,
        }
    }
}

impl Spyglass {
    /// How many times nearer things are seen now.
    pub fn magnifies(&self) -> f32 {
        self.power.powf(self.raised)
    }

    /// Whether it is at the eye, and hides the hands.
    pub fn is_up(&self) -> bool {
        self.raised > 0.15
    }

    fn turn(&mut self, notches: f32) {
        self.power = (self.power * NOTCH.powf(notches)).clamp(LEAST, MOST);
    }

    fn bring(&mut self, held: bool, seconds: f32) {
        let wanted = f32::from(u8::from(held));
        self.raised += (wanted - self.raised) * (seconds * 16.0).min(1.0);
        if (self.raised - wanted).abs() < 0.004 {
            self.raised = wanted;
        }
    }
}

/// The words that say how much it magnifies.
#[derive(Component, Debug)]
struct Power;

/// See the [module docs](self).
#[derive(Debug)]
pub struct SpyglassPlugin;

impl Plugin for SpyglassPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Spyglass>()
            .add_systems(OnEnter(Screen::Playing), spawn)
            .add_systems(
                Update,
                (hold.in_set(Step::Input), tell.in_set(Step::View))
                    .run_if(in_state(Screen::Playing)),
            );
    }
}

fn spawn(mut commands: Commands, fonts: Res<Fonts>, mut spyglass: ResMut<Spyglass>) {
    *spyglass = Spyglass::default();
    commands.spawn((
        DespawnOnExit(Screen::Playing),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            top: percent(70),
            justify_content: JustifyContent::Center,
            ..default()
        },
        children![(written(&fonts.bold, 26.0, palette::CHALK, ""), Power)],
    ));
}

fn hold(
    keys: Res<ButtonInput<KeyCode>>,
    wheel: Res<AccumulatedMouseScroll>,
    paused: Res<Paused>,
    session: Res<Session>,
    time: Res<Time>,
    mut spyglass: ResMut<Spyglass>,
) {
    let held = keys.pressed(KeyCode::KeyC) && !paused.0 && session.0.drive().is_none();
    if held && wheel.delta.y != 0.0 {
        // A touchpad gives many small numbers, a wheel ones.
        spyglass.turn(wheel.delta.y.clamp(-3.0, 3.0));
    }
    spyglass.bring(held, time.delta_secs());
}

fn tell(spyglass: Res<Spyglass>, mut words: Single<&mut Text, With<Power>>) {
    let fresh = if spyglass.is_up() {
        format!("{:.1}×", spyglass.power).replace('.', ",")
    } else {
        String::new()
    };
    if words.0 != fresh {
        words.0 = fresh;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wheel_changes_the_power_within_its_ends() {
        let mut glass = Spyglass::default();
        assert_eq!(glass.magnifies(), 1.0);
        for _ in 0..60 {
            glass.bring(true, 1.0 / 60.0);
        }
        assert!((glass.magnifies() - USUAL).abs() < 1e-3 && glass.is_up());
        glass.turn(1.0);
        assert!(glass.magnifies() > USUAL);
        glass.turn(90.0);
        assert!((glass.magnifies() - MOST).abs() < 1e-3);
        glass.turn(-90.0);
        assert!((glass.magnifies() - LEAST).abs() < 1e-3);
        for _ in 0..60 {
            glass.bring(false, 1.0 / 60.0);
        }
        assert_eq!(glass.magnifies(), 1.0);
    }
}
