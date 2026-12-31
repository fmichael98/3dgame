//! What is written over the city: the cross, the clock of the range, the
//! rounds, and the pages one reads while the game waits.

use bevy::diagnostic::{Diagnostic, DiagnosticsStore, FrameTimeDiagnosticsPlugin};
use bevy::prelude::*;
use game_app::domain::range::{Phase, RangeEvent};
use game_app::domain::target::Part;
use game_app::domain::weapon::Doing;
use game_app::session::Event;

use crate::config::ClientConfig;
use crate::flow::{Happened, MapOrigin, Paused, Screen, Session, Step};
use crate::input::Panels;
use crate::look::{Fonts, palette, written};
use crate::scene::FIELD_OF_VIEW;
use crate::text;

/// The height of the window the sizes below are meant for.
const DESIGN_HEIGHT: f32 = 1080.0;
/// How long the keys are shown at the start, in seconds.
const KEYS_SECONDS: f32 = 20.0;
/// How long the sign of a hit lasts.
const HIT_SECONDS: f32 = 0.22;

/// A line whose words follow the game.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
enum Line {
    Headline,
    Subline,
    Place,
    Rounds,
    Magazine,
    Gun,
    Keys,
    Numbers,
}

/// One of the four bars of the cross, or of the sign of a hit: which way it
/// is from the middle.
#[derive(Component, Debug)]
struct Bar(Vec2);

/// One of the four bars of the sign of a hit.
#[derive(Component, Debug)]
struct Mark;

/// A page over the game.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Pause,
    Credits,
}

/// How long the sign of the last hit is still seen, and its colour.
#[derive(Resource, Debug, Default)]
struct LastHit {
    left: f32,
    colour: Color,
}

/// See the [module docs](self).
#[derive(Debug)]
pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(FrameTimeDiagnosticsPlugin::default())
            .init_resource::<LastHit>()
            .add_systems(OnEnter(Screen::Playing), (spawn, spawn_pages))
            .add_systems(Update, scale)
            .add_systems(
                Update,
                (write, cross, hits, pages)
                    .in_set(Step::View)
                    .run_if(in_state(Screen::Playing)),
            );
    }
}

/// Everything is sized for a window 1080 pixels tall and scaled to the real one.
fn scale(window: Single<&Window>, mut scale: ResMut<UiScale>) {
    let fresh = (window.height() / DESIGN_HEIGHT).max(0.3);
    if (scale.0 - fresh).abs() > 1e-3 {
        scale.0 = fresh;
    }
}

fn whole() -> Node {
    Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        ..default()
    }
}

/// A bar in the middle of the screen, moved by its transform.
fn bar(size: Vec2, colour: Color) -> impl Bundle {
    (
        Node {
            position_type: PositionType::Absolute,
            left: percent(50),
            top: percent(50),
            width: px(size.x),
            height: px(size.y),
            margin: UiRect {
                left: px(-size.x / 2.0),
                top: px(-size.y / 2.0),
                ..default()
            },
            ..default()
        },
        BackgroundColor(colour),
        UiTransform::default(),
    )
}

fn spawn(mut commands: Commands, fonts: Res<Fonts>) {
    let (bold, body) = (&fonts.bold, &fonts.body);
    commands.spawn(whole()).with_children(|screen| {
        for way in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
            let size = if way.x == 0.0 {
                Vec2::new(2.5, 11.0)
            } else {
                Vec2::new(11.0, 2.5)
            };
            screen.spawn((Bar(way), bar(size, palette::CHALK)));
        }
        for turn in [1.0, 3.0, 5.0, 7.0] {
            let angle = turn * core::f32::consts::FRAC_PI_4;
            let place = Vec2::from_angle(angle) * 17.0;
            screen
                .spawn((Mark, bar(Vec2::new(14.0, 3.0), Color::NONE)))
                .insert(UiTransform {
                    translation: Val2::px(place.x, place.y),
                    rotation: Rot2::radians(angle),
                    ..default()
                });
        }
        screen.spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                top: px(34),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(2),
                ..default()
            },
            children![
                (written(bold, 52.0, palette::CHALK, ""), Line::Headline),
                (written(body, 22.0, palette::DUST, ""), Line::Subline),
            ],
        ));
        screen.spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(36),
                left: px(44),
                ..default()
            },
            children![(written(body, 24.0, palette::CHALK, ""), Line::Place)],
        ));
        screen.spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(36),
                right: px(44),
                ..default()
            },
            children![(written(body, 18.0, palette::DUST, ""), Line::Numbers)],
        ));
        screen.spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: px(40),
                right: px(48),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::End,
                ..default()
            },
            children![
                (
                    Node {
                        align_items: AlignItems::Baseline,
                        column_gap: px(10),
                        ..default()
                    },
                    children![
                        (written(bold, 76.0, palette::CHALK, ""), Line::Rounds),
                        (written(body, 30.0, palette::DUST, ""), Line::Magazine),
                    ],
                ),
                (written(bold, 21.0, palette::DUST, ""), Line::Gun),
            ],
        ));
        screen.spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                bottom: px(26),
                justify_content: JustifyContent::Center,
                ..default()
            },
            children![(written(body, 17.0, palette::DUST, text::KEYS), Line::Keys)],
        ));
    });
}

/// The credits of the package without the marks of its format.
fn plain(credits: &str) -> String {
    credits
        .lines()
        .map(|line| {
            line.trim_start_matches(['#', '>', ' '])
                .replace("**", "")
                .replace('`', "")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The part of the credits that whoever shows the map must show.
fn first_part(credits: &str) -> &str {
    credits.split("\n---").next().unwrap_or(credits)
}

fn spawn_pages(mut commands: Commands, fonts: Res<Fonts>, origin: Res<MapOrigin>) {
    let page = |colour: Color| {
        (
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: px(18),
                ..whole()
            },
            BackgroundColor(colour),
            GlobalZIndex(5),
            Visibility::Hidden,
        )
    };
    commands.spawn((
        page(palette::SHADE),
        Page::Pause,
        children![
            written(&fonts.bold, 64.0, palette::CHALK, text::PAUSED),
            written(&fonts.body, 24.0, palette::CHALK, text::PAUSED_HINT),
            Node {
                height: px(20),
                ..default()
            },
            written(&fonts.body, 18.0, palette::DUST, text::KEYS),
        ],
    ));
    let words = plain(first_part(&origin.0.credits));
    let map = format!(
        "Mappa: fmichael98/rimini {} · {}",
        origin.0.commit, origin.0.date
    );
    commands.spawn((
        page(palette::DARK),
        Page::Credits,
        children![
            written(&fonts.bold, 38.0, palette::CHALK, text::CREDITS),
            written(&fonts.body, 17.0, palette::AMBER, &map),
            (
                written(&fonts.body, 16.0, palette::CHALK, &words),
                Node {
                    max_width: percent(78),
                    ..default()
                }
            ),
        ],
    ));
}

fn write(
    session: Res<Session>,
    panels: Res<Panels>,
    config: Res<ClientConfig>,
    time: Res<Time>,
    diagnostics: Res<DiagnosticsStore>,
    mut lines: Query<(&Line, &mut Text, &mut TextColor)>,
    mut played: Local<f32>,
) {
    *played += time.delta_secs();
    let game = &session.0;
    let (arms, phase) = (game.arms(), game.range().phase());
    let full = arms.held().spec().magazine;
    for (line, mut words, mut colour) in &mut lines {
        let (fresh, tint) = match line {
            Line::Headline => {
                let hurried = matches!(phase, Phase::Running(left, _) if left.seconds() <= 10.0);
                let tint = match phase {
                    Phase::Countdown(_) | Phase::Over(_) => palette::AMBER,
                    _ if hurried => palette::RED,
                    _ => palette::CHALK,
                };
                (text::headline(phase), tint)
            }
            Line::Subline => (text::subline(phase), palette::DUST),
            Line::Place => (
                game.nearest_place().unwrap_or_default().to_owned(),
                palette::CHALK,
            ),
            Line::Rounds => {
                let reloading = matches!(arms.doing(), Doing::Reloading(_));
                let few = arms.rounds() * 4 <= full;
                let tint = if few { palette::RED } else { palette::CHALK };
                let rounds = if reloading {
                    "—".to_owned()
                } else {
                    arms.rounds().to_string()
                };
                (rounds, tint)
            }
            Line::Magazine => (format!("/ {full}"), palette::DUST),
            Line::Gun => (text::gun(arms.held()).to_owned(), palette::DUST),
            Line::Keys => {
                let shown = *played < KEYS_SECONDS && config.capture.is_none();
                (
                    if shown { text::KEYS } else { "" }.to_owned(),
                    palette::DUST,
                )
            }
            Line::Numbers => {
                let numbers = if panels.numbers {
                    let frame = diagnostics
                        .get(&FrameTimeDiagnosticsPlugin::FRAME_TIME)
                        .and_then(Diagnostic::smoothed)
                        .unwrap_or_default();
                    let fps = if frame > 0.0 { 1000.0 / frame } else { 0.0 };
                    let (at, feet) = (game.body().at(), game.body().feet());
                    format!(
                        "{fps:.0} fps · {frame:.1} ms\nest {:.1} · nord {:.1} · quota {feet:.2}",
                        at.x, at.y
                    )
                } else {
                    String::new()
                };
                (numbers, palette::DUST)
            }
        };
        if words.0 != fresh {
            words.0 = fresh;
        }
        colour.set_if_neq(TextColor(tint));
    }
}

/// The cross opens as much as shots may stray, and goes when one aims.
fn cross(
    session: Res<Session>,
    paused: Res<Paused>,
    mut bars: Query<(&Bar, &mut UiTransform, &mut BackgroundColor)>,
) {
    let aim = session.0.arms().aim();
    // How many design pixels an angle is, in the middle of the screen.
    let gap = session.0.spread().tan() / (FIELD_OF_VIEW / 2.0).tan() * DESIGN_HEIGHT / 2.0;
    let seen = if paused.0 {
        0.0
    } else {
        (1.0 - aim * 2.0).clamp(0.0, 1.0)
    };
    for (Bar(way), mut place, mut colour) in &mut bars {
        let at = *way * (gap + 7.0);
        place.translation = Val2::px(at.x, at.y);
        colour.0 = palette::CHALK.with_alpha(seen * 0.92);
    }
}

fn hits(
    time: Res<Time>,
    mut happened: MessageReader<Happened>,
    mut last: ResMut<LastHit>,
    mut marks: Query<&mut BackgroundColor, With<Mark>>,
) {
    last.left = (last.left - time.delta_secs()).max(0.0);
    for Happened(event) in happened.read() {
        if let Event::Range(RangeEvent::TargetHit { part, down, .. }) = event {
            last.left = HIT_SECONDS;
            last.colour = match (down, part) {
                (true, _) => palette::RED,
                (false, Part::Head) => palette::AMBER,
                (false, Part::Torso) => palette::CHALK,
            };
        }
    }
    let seen = last.left / HIT_SECONDS;
    for mut colour in &mut marks {
        colour.0 = last.colour.with_alpha(seen);
    }
}

fn pages(paused: Res<Paused>, panels: Res<Panels>, mut pages: Query<(&Page, &mut Visibility)>) {
    for (page, mut visibility) in &mut pages {
        let open = paused.0 && (*page == Page::Credits) == panels.credits;
        let fresh = if open {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        visibility.set_if_neq(fresh);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credits_are_read_without_their_marks() {
        let credits = "# Crediti\n\n- **Mappa** `x`\n> una riga\n---\nil resto";
        assert_eq!(plain(first_part(credits)), "Crediti\n\n- Mappa x\nuna riga");
    }
}
