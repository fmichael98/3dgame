//! What a match writes over the city: points and clock, who brought down
//! whom, how one is, where shots come from, who is winning.

use bevy::prelude::*;
use bevy::ui::{BackgroundGradient, ColorStop, RadialGradient, RadialGradientShape};
use game_app::domain::event::{MatchEvent, PLAYER, Who};
use game_app::domain::fighter::{Fighter, HEALTH, Vitals, Zone};
use game_app::domain::math::{to_plan, wrap_angle, yaw_towards};
use game_app::domain::skirmish::{Format, Phase, Skirmish};
use game_app::session::Event;

use crate::flow::{Happened, Paused, Screen, Seen, Session, Step};
use crate::look::{Fonts, palette, written};
use crate::people::Person;
use crate::scene;
use crate::text;

/// How long a line of the chronicle stays, in seconds.
const TOLD_FOR: f32 = 5.5;
/// How many lines there are.
const TOLD: usize = 5;
/// How long the word under the cross stays.
const WORD_FOR: f32 = 1.6;
/// How long the sign of where a shot came from stays.
const SIGN_FOR: f32 = 1.4;
/// How many of those signs there are.
const SIGNS: usize = 4;
/// The most rows of the table.
const ROWS: usize = game_app::domain::skirmish::MOST;

/// A line whose words follow the match.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
enum Line {
    Clock,
    Mine,
    Theirs,
    MineName,
    TheirsName,
    Word,
    Big,
    Small,
    Told(usize),
    TableTitle,
    Row(usize, Column),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Column {
    Place,
    Name,
    Downs,
    Falls,
}

/// The bar of the health, and the red at the edges of the picture.
#[derive(Component, Debug)]
struct Health;
#[derive(Component, Debug)]
struct Blood;
/// The sign of where a shot came from.
#[derive(Component, Debug)]
struct Sign(usize);
/// The table with everybody.
#[derive(Component, Debug)]
struct Table;
/// The name over the head of a mate.
#[derive(Component, Debug)]
struct Tag(Who);
/// Everything of this module.
#[derive(Component, Debug)]
struct Whole;

/// What is remembered to be written.
#[derive(Resource, Debug, Default)]
struct Chronicle {
    told: Vec<(String, Color, f32)>,
    word: (String, f32),
    /// Where shots came from, on the plan, and for how long it is shown.
    signs: Vec<(Who, f32)>,
    /// Who brought down the player the last time.
    by: Option<Who>,
    /// How red the edges are.
    red: f32,
}

/// See the [module docs](self).
#[derive(Debug)]
pub struct BoardPlugin;

impl Plugin for BoardPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Chronicle>()
            .add_systems(OnEnter(Screen::Playing), spawn)
            .add_systems(
                Update,
                (remember, write, feel, signs, table, tags)
                    .chain()
                    .in_set(Step::View)
                    .after(scene::look)
                    .run_if(in_state(Screen::Playing))
                    .run_if(in_a_match),
            );
    }
}

/// Conditions are asked even when there is no game.
fn in_a_match(session: Option<Res<Session>>) -> bool {
    session.is_some_and(|session| session.0.skirmish().is_some())
}

fn across(top: Val, bottom: Val) -> Node {
    Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        top,
        bottom,
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        ..default()
    }
}

fn spawn(
    mut commands: Commands,
    fonts: Res<Fonts>,
    session: Res<Session>,
    mut chronicle: ResMut<Chronicle>,
) {
    *chronicle = Chronicle::default();
    let Some(game) = session.0.skirmish() else {
        return;
    };
    let (bold, body) = (&fonts.bold, &fonts.body);
    let red = |alpha: f32| Color::srgba(0.55, 0.02, 0.01, alpha);
    let edges = RadialGradient {
        // The corners are the darkest, not a ring.
        shape: RadialGradientShape::FarthestCorner,
        stops: vec![
            ColorStop::new(red(0.0), percent(42)),
            ColorStop::new(red(0.85), percent(100)),
        ],
        ..default()
    };
    commands
        .spawn((
            Whole,
            DespawnOnExit(Screen::Playing),
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                ..default()
            },
        ))
        .with_children(|screen| {
            screen.spawn((
                Blood,
                Node {
                    position_type: PositionType::Absolute,
                    width: percent(100),
                    height: percent(100),
                    ..default()
                },
                BackgroundGradient::from(edges),
                Visibility::Hidden,
            ));
            points_and_clock(screen, &fonts);
            // The word under the cross.
            screen.spawn((
                across(percent(60), auto()),
                children![(written(bold, 25.0, palette::CHALK, ""), Line::Word)],
            ));
            // What fills the screen: the countdown, who shot, who won.
            screen.spawn((
                across(percent(25), auto()),
                children![
                    (written(bold, 74.0, palette::CHALK, ""), Line::Big),
                    (written(body, 25.0, palette::CHALK, ""), Line::Small),
                ],
            ));
            // The chronicle.
            screen
                .spawn(Node {
                    position_type: PositionType::Absolute,
                    top: px(92),
                    right: px(44),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::End,
                    row_gap: px(4),
                    ..default()
                })
                .with_children(|column| {
                    for at in 0..TOLD {
                        column.spawn((written(body, 19.0, palette::DUST, ""), Line::Told(at)));
                    }
                });
            health_bar(screen);
            lay_the_signs(screen);
            for who in 1..game.fighters().len() {
                if game.are_mates(PLAYER, who) {
                    screen.spawn((
                        Tag(who),
                        written(bold, 15.0, palette::MATE, text::fighter(who)),
                        Node {
                            position_type: PositionType::Absolute,
                            ..default()
                        },
                        Visibility::Hidden,
                    ));
                }
            }
            lay_the_table(screen, &fonts, game.fighters().len());
        });
}

fn points_and_clock(screen: &mut ChildSpawnerCommands<'_>, fonts: &Fonts) {
    let (bold, body) = (&fonts.bold, &fonts.body);
    screen.spawn(across(px(26), auto())).with_children(|top| {
        top.spawn(Node {
            align_items: AlignItems::Center,
            column_gap: px(30),
            ..default()
        })
        .with_children(|row| {
            let side = |name: Line, points: Line, colour: Color| {
                (
                    Node {
                        width: px(230),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    children![
                        (written(bold, 44.0, colour, ""), points),
                        (written(body, 17.0, palette::DUST, ""), name),
                    ],
                )
            };
            row.spawn(side(Line::MineName, Line::Mine, palette::MATE));
            row.spawn((written(bold, 34.0, palette::CHALK, ""), Line::Clock));
            row.spawn(side(Line::TheirsName, Line::Theirs, palette::FOE));
        });
    });
}

fn health_bar(screen: &mut ChildSpawnerCommands<'_>) {
    screen
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(48),
                bottom: px(50),
                width: px(300),
                height: px(10),
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.45)),
        ))
        .with_child((
            Health,
            Node {
                width: percent(100),
                height: percent(100),
                ..default()
            },
            BackgroundColor(palette::CHALK),
        ));
}

/// Hidden until a shot comes.
fn lay_the_signs(screen: &mut ChildSpawnerCommands<'_>) {
    for at in 0..SIGNS {
        screen.spawn((
            Sign(at),
            Node {
                position_type: PositionType::Absolute,
                left: percent(50),
                top: percent(50),
                width: px(84),
                height: px(9),
                margin: UiRect {
                    left: px(-42),
                    top: px(-4),
                    ..default()
                },
                border_radius: BorderRadius::all(px(4)),
                ..default()
            },
            BackgroundColor(Color::NONE),
            UiTransform::default(),
        ));
    }
}

fn lay_the_table(screen: &mut ChildSpawnerCommands<'_>, fonts: &Fonts, rows: usize) {
    let (bold, body) = (&fonts.bold, &fonts.body);
    screen
        .spawn((
            Table,
            Node {
                position_type: PositionType::Absolute,
                left: percent(50),
                top: percent(42),
                width: px(720),
                margin: UiRect::left(px(-360)),
                padding: UiRect::axes(px(34), px(22)),
                flex_direction: FlexDirection::Column,
                row_gap: px(5),
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.025, 0.035, 0.84)),
            Visibility::Hidden,
        ))
        .with_children(|table| {
            table.spawn((written(bold, 19.0, palette::AMBER, ""), Line::TableTitle));
            for at in 0..rows.min(ROWS) {
                table
                    .spawn(Node {
                        width: percent(100),
                        ..default()
                    })
                    .with_children(|row| {
                        for (column, wide) in [
                            (Column::Place, 60),
                            (Column::Name, 352),
                            (Column::Downs, 130),
                            (Column::Falls, 100),
                        ] {
                            row.spawn((
                                written(body, 21.0, palette::CHALK, ""),
                                Line::Row(at, column),
                                Node {
                                    width: px(wide),
                                    ..default()
                                },
                            ));
                        }
                    });
            }
        });
}

/// Which colour somebody has for the player.
fn colour_of(game: &Skirmish, who: Who) -> Color {
    if who == PLAYER {
        palette::AMBER
    } else if game.are_mates(PLAYER, who) {
        palette::MATE
    } else {
        palette::FOE
    }
}

fn remember(
    session: Res<Session>,
    time: Res<Time>,
    paused: Res<Paused>,
    mut happened: MessageReader<Happened>,
    mut chronicle: ResMut<Chronicle>,
) {
    let Some(game) = session.0.skirmish() else {
        return;
    };
    let seconds = if paused.0 { 0.0 } else { time.delta_secs() };
    chronicle.told.retain_mut(|(.., left)| {
        *left -= seconds;
        *left > 0.0
    });
    chronicle.signs.retain_mut(|(_, left)| {
        *left -= seconds;
        *left > 0.0
    });
    chronicle.word.1 -= seconds;
    for Happened(event) in happened.read() {
        let Event::Match(event) = event else { continue };
        match *event {
            MatchEvent::Hurt {
                who: PLAYER, by, ..
            } => {
                chronicle.red = 1.0;
                chronicle.signs.retain(|(who, _)| *who != by);
                chronicle.signs.insert(0, (by, SIGN_FOR));
                chronicle.signs.truncate(SIGNS);
            }
            MatchEvent::Down { who, by, gun, zone } => {
                let line = text::told(who, by, gun, zone == Zone::Head);
                let colour = if who == PLAYER || by == PLAYER {
                    palette::CHALK
                } else {
                    palette::DUST
                };
                chronicle.told.insert(0, (line, colour, TOLD_FOR));
                chronicle.told.truncate(TOLD);
                if who == PLAYER {
                    chronicle.by = Some(by);
                    chronicle.signs.clear();
                } else if by == PLAYER {
                    let streak = game.tallies()[PLAYER].streak;
                    let word = text::brought_down(who, zone == Zone::Head, streak);
                    chronicle.word = (word, WORD_FOR);
                }
            }
            MatchEvent::Back(PLAYER) => chronicle.red = 0.0,
            _ => {}
        }
    }
}

fn write(
    session: Res<Session>,
    chronicle: Res<Chronicle>,
    mut lines: Query<(&Line, &mut Text, &mut TextColor)>,
) {
    let Some(game) = session.0.skirmish() else {
        return;
    };
    let sides = game.rules().format == Format::Sides;
    let order = game.standings();
    let rival = order.iter().copied().find(|who| *who != PLAYER);
    let (mine, theirs) = if sides {
        (game.points(0), game.points(1))
    } else {
        let downs = |who: Who| game.tallies()[who].downs;
        (downs(PLAYER), rival.map_or(0, downs))
    };
    let (big, small, tint) = headline(game, &chronicle);
    for (line, mut words, mut colour) in &mut lines {
        let (fresh, tint) = match *line {
            Line::Clock => {
                let left = match game.phase() {
                    Phase::Running(left) => left.seconds(),
                    Phase::Warmup(_) => game.rules().length.seconds(),
                    Phase::Over => 0.0,
                };
                let tint = if left <= 30.0 {
                    palette::RED
                } else {
                    palette::CHALK
                };
                (text::clock(left), tint)
            }
            Line::Mine => (mine.to_string(), palette::MATE),
            Line::Theirs => (theirs.to_string(), palette::FOE),
            Line::MineName => {
                let name = if sides {
                    text::SIDES[0]
                } else {
                    text::fighter(PLAYER)
                };
                (name.to_owned(), palette::DUST)
            }
            Line::TheirsName => {
                let name = if sides {
                    text::SIDES[1]
                } else {
                    rival.map_or("", text::fighter)
                };
                (name.to_owned(), palette::DUST)
            }
            Line::Word => {
                let seen = chronicle.word.1 > 0.0;
                let words = if seen { &chronicle.word.0 } else { "" };
                (words.to_owned(), palette::CHALK)
            }
            Line::Big => (big.clone(), tint),
            Line::Small => (small.clone(), palette::CHALK),
            Line::Told(at) => chronicle.told.get(at).map_or_else(
                || (String::new(), palette::DUST),
                |(line, colour, left)| {
                    let seen = left.min(1.0) * colour.alpha();
                    (line.clone(), colour.with_alpha(seen))
                },
            ),
            Line::TableTitle => (text::table_title(game.rules()), palette::AMBER),
            Line::Row(at, column) => {
                let who = order.get(at).copied().unwrap_or(PLAYER);
                let tally = game.tallies()[who];
                let words = match column {
                    Column::Place => format!("{}", at + 1),
                    Column::Name => text::fighter(who).to_owned(),
                    Column::Downs => format!("{} a terra", tally.downs),
                    Column::Falls => format!("{} cadute", tally.falls),
                };
                (words, colour_of(game, who))
            }
        };
        if words.0 != fresh {
            words.0 = fresh;
        }
        colour.set_if_neq(TextColor(tint));
    }
}

/// The largest words, those under them, and their colour.
fn headline(game: &Skirmish, chronicle: &Chronicle) -> (String, String, Color) {
    match game.phase() {
        Phase::Warmup(left) => (
            format!("{}", left.seconds().ceil()),
            text::goal(game.rules()),
            palette::AMBER,
        ),
        Phase::Over => {
            let won = game.leader().map(|side| side == game.side(PLAYER));
            let tint = match won {
                Some(true) => palette::MATE,
                Some(false) => palette::FOE,
                None => palette::CHALK,
            };
            (text::outcome(won).to_owned(), text::AGAIN.to_owned(), tint)
        }
        Phase::Running(_) => {
            if let Vitals::Down(left) = game.fighters()[PLAYER].vitals() {
                let who = chronicle.by.unwrap_or(PLAYER);
                return (
                    text::DOWN.to_owned(),
                    text::down_by(who, left.seconds()),
                    palette::RED,
                );
            }
            if let Some(left) = game.leave() {
                return (
                    format!("{}", left.seconds().ceil()),
                    text::COME_BACK.to_owned(),
                    palette::RED,
                );
            }
            (String::new(), String::new(), palette::CHALK)
        }
    }
}

/// The bar, and the edges of the picture.
fn feel(
    session: Res<Session>,
    time: Res<Time>,
    mut chronicle: ResMut<Chronicle>,
    mut bar: Single<(&mut Node, &mut BackgroundColor), With<Health>>,
    mut blood: Single<(&mut Visibility, &mut BackgroundGradient), With<Blood>>,
) {
    let part = (session.0.player().health() / HEALTH).clamp(0.0, 1.0);
    bar.0.width = percent(part * 100.0);
    bar.1.0 = if part < 0.4 {
        palette::RED
    } else {
        palette::CHALK
    };
    chronicle.red *= 1.0 - (time.delta_secs() * 2.2).min(1.0);
    // A flash at every hit; then only who is badly hurt sees it.
    let badly = ((0.62 - part) / 0.62).max(0.0);
    let seen = (chronicle.red * 0.4 + badly * 0.65).min(0.8);
    let playing = session
        .0
        .skirmish()
        .is_some_and(|game| game.phase() != Phase::Over);
    let seen = match (playing, session.0.player().is_up()) {
        (false, _) => 0.0,
        (true, false) => 0.45,
        (true, true) => seen,
    };
    let (visibility, gradient) = &mut *blood;
    visibility.set_if_neq(if seen > 0.03 {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
    if let Some(Gradient::Radial(edges)) = gradient.0.first_mut()
        && let Some(edge) = edges.stops.last_mut()
    {
        edge.color = edge.color.with_alpha(seen * 0.8);
    }
}

/// Around the cross: where shots came from.
fn signs(
    session: Res<Session>,
    chronicle: Res<Chronicle>,
    mut signs: Query<(&Sign, &mut UiTransform, &mut BackgroundColor)>,
) {
    let body = session.0.body();
    for (Sign(at), mut place, mut colour) in &mut signs {
        let Some((by, left)) = chronicle.signs.get(*at) else {
            colour.set_if_neq(BackgroundColor(Color::NONE));
            continue;
        };
        let there = session
            .0
            .fighters()
            .get(*by)
            .map_or(body.at(), |by| by.body().at());
        // Ahead is up on the screen; a larger yaw is to the left.
        let aside = -wrap_angle(yaw_towards(there - body.at()) - body.yaw());
        let out = Vec2::new(aside.sin(), -aside.cos()) * 150.0;
        place.translation = Val2::px(out.x, out.y);
        place.rotation = Rot2::radians(aside);
        colour.0 = palette::RED.with_alpha((left / SIGN_FOR).min(1.0) * 0.9);
    }
}

fn table(
    session: Res<Session>,
    keys: Res<ButtonInput<KeyCode>>,
    mut table: Single<&mut Visibility, With<Table>>,
) {
    let over = session
        .0
        .skirmish()
        .is_some_and(|game| game.phase() == Phase::Over);
    table.set_if_neq(if over || keys.pressed(KeyCode::Tab) {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
}

/// Names over the heads of one's own.
fn tags(
    session: Res<Session>,
    seen: Res<Seen>,
    time: Res<Time<Fixed>>,
    scale: Res<UiScale>,
    camera: Single<(&Camera, &Transform), With<scene::Camera>>,
    people: Query<(), With<Person>>,
    mut tags: Query<(&Tag, &mut Node, &mut Visibility, &ComputedNode)>,
) {
    let (lens, eyes) = *camera;
    for (Tag(who), mut node, mut visibility, size) in &mut tags {
        let up = session.0.fighters().get(*who).is_some_and(Fighter::is_up);
        let head = seen.stand(*who, time.overstep_fraction()).feet + Vec3::Y * 2.05;
        let near = to_plan(head - eyes.translation).length() < 70.0;
        let place = lens
            .world_to_viewport(&GlobalTransform::from(*eyes), head)
            .ok()
            .filter(|_| up && near && !people.is_empty());
        if let Some(place) = place {
            let half = size.size().x * size.inverse_scale_factor() / 2.0;
            node.left = px(place.x / scale.0 - half);
            node.top = px(place.y / scale.0 - 18.0);
        }
        visibility.set_if_neq(if place.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}
