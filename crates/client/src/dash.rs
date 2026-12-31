//! What is written over the city while one drives: how fast, in which gear,
//! how high the revs are, and the kilometres.

use bevy::prelude::*;

use crate::car::is_driving;
use crate::flow::{Screen, Session, Step};
use crate::hud::Overlay;
use crate::look::{Fonts, palette, written};
use crate::text;

/// How many marks the revs are drawn with, and from which one they are red.
const MARKS: usize = 30;
const RED_FROM: usize = 26;

/// A line whose words follow the car.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
enum Line {
    Speed,
    Gear,
    Driven,
}

/// A mark of the revs: which one.
#[derive(Component, Debug)]
struct Mark(usize);

/// See the [module docs](self).
#[derive(Debug)]
pub struct DashPlugin;

impl Plugin for DashPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(Screen::Playing), lay.run_if(is_driving))
            .add_systems(
                Update,
                (write, rev)
                    .in_set(Step::View)
                    .run_if(in_state(Screen::Playing))
                    .run_if(is_driving),
            );
    }
}

fn lay(mut commands: Commands, fonts: Res<Fonts>) {
    let (bold, body) = (&fonts.bold, &fonts.body);
    commands
        .spawn((
            DespawnOnExit(Screen::Playing),
            Overlay,
            Node {
                position_type: PositionType::Absolute,
                bottom: px(40),
                right: px(44),
                padding: UiRect::axes(px(22), px(12)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::End,
                row_gap: px(6),
                border: UiRect::right(px(4)),
                border_radius: BorderRadius::left(px(10)),
                ..default()
            },
            BackgroundColor(palette::SHADE),
            BorderColor::all(palette::AMBER),
        ))
        .with_children(|panel| {
            panel.spawn((
                Node {
                    align_items: AlignItems::Baseline,
                    column_gap: px(10),
                    ..default()
                },
                children![
                    (written(bold, 40.0, palette::AMBER, ""), Line::Gear),
                    (
                        written(bold, 92.0, palette::CHALK, ""),
                        Line::Speed,
                        TextLayout::justify(Justify::Right),
                        Node {
                            width: px(132),
                            ..default()
                        }
                    ),
                    written(body, 24.0, palette::DUST, "km/h"),
                ],
            ));
            panel
                .spawn(Node {
                    height: px(14),
                    column_gap: px(4),
                    ..default()
                })
                .with_children(|row| {
                    for at in 0..MARKS {
                        row.spawn((
                            Mark(at),
                            Node {
                                width: px(5),
                                height: percent(100),
                                border_radius: BorderRadius::all(px(1)),
                                ..default()
                            },
                            BackgroundColor(palette::LINE),
                        ));
                    }
                });
            panel.spawn((written(body, 18.0, palette::DUST, ""), Line::Driven));
        });
}

fn write(session: Res<Session>, mut lines: Query<(&Line, &mut Text)>) {
    let Some(drive) = session.0.drive() else {
        return;
    };
    let car = drive.car();
    for (line, mut words) in &mut lines {
        let fresh = match line {
            Line::Speed => format!("{:.0}", car.speed().abs() * 3.6),
            Line::Gear if car.is_reversing() => "R".to_owned(),
            Line::Gear if car.speed() < 0.3 => "N".to_owned(),
            Line::Gear => car.gear().0.to_string(),
            Line::Driven => text::driven(drive.driven()),
        };
        if words.0 != fresh {
            words.0 = fresh;
        }
    }
}

fn rev(session: Res<Session>, mut marks: Query<(&Mark, &mut BackgroundColor)>) {
    let Some(drive) = session.0.drive() else {
        return;
    };
    let car = drive.car();
    let revs = 0.16 + 0.84 * car.gear().1;
    for (Mark(at), mut colour) in &mut marks {
        let on = (*at as f32) < revs * MARKS as f32;
        colour.set_if_neq(BackgroundColor(match (on, *at >= RED_FROM) {
            (true, true) => palette::RED,
            (true, false) => palette::CHALK,
            (false, true) => palette::RED.with_alpha(0.25),
            (false, false) => palette::LINE,
        }));
    }
}
