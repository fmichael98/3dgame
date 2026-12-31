//! The game in progress: one player in a city, at the shooting range.
//!
//! It advances one step at a time from the [`Input`] of that step and says
//! what happened ([`Event`]): views, sounds and one day the network only
//! read events and state. Same city, seed and inputs: same game.

use std::sync::Arc;

use game_domain::body::{Body, Gait, Moves, Stirred};
use game_domain::math::to_plan;
use game_domain::range::{Phase, Range, RangeError, RangeEvent};
use game_domain::solid::{Hit, Ray};
use game_domain::weapon::{Arms, Gun, Hands, Report, Stance};
use game_domain::world::World;
use glam::{Vec2, Vec3};
use thiserror::Error;

/// How far a shot goes, in metres.
const REACH: f32 = 600.0;

/// What the player asks for in one step.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Input {
    /// Legs and neck.
    pub moves: Moves,
    /// Hands.
    pub hands: Hands,
    /// Start a run at the range, or leave it.
    pub start: bool,
    /// Go back to where the range is shot from.
    pub back: bool,
}

/// What happened in a step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Event {
    /// The body did something that is heard.
    Body(Stirred),
    /// The gun did something other than firing.
    Gun(Report),
    /// A shot left, along this line, and ended there.
    Shot {
        /// The line.
        ray: Ray,
        /// Where it ended; nothing when it went into the sky.
        end: Option<Struck>,
    },
    /// Something happened at the range.
    Range(RangeEvent),
}

/// What a shot ended on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Struck {
    /// The city.
    City(Hit),
    /// A target, here.
    Target(Vec3),
}

/// Why a game does not begin.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum BeginError {
    /// The map has no place with that name.
    #[error("la mappa non ha un luogo che si chiama «{0}»")]
    NoSuchPlace(String),
    /// There is no room for a range there.
    #[error(transparent)]
    Range(#[from] RangeError),
}

/// See the [module docs](self).
#[derive(Debug, Clone)]
pub struct Session {
    world: Arc<World>,
    body: Body,
    arms: Arms,
    range: Range,
    /// Steps since the beginning.
    now: u64,
    events: Vec<Event>,
}

impl Session {
    /// A shooting range at a named place.
    pub fn at_the_range(world: Arc<World>, place: &str, seed: u64) -> Result<Self, BeginError> {
        let place = world
            .place(place)
            .ok_or_else(|| BeginError::NoSuchPlace(place.to_owned()))?;
        let range = Range::around(&world, place, seed)?;
        let (stand, yaw) = range.stand();
        Ok(Self {
            body: Body::standing(&world, stand, yaw),
            arms: Arms::new(seed),
            range,
            now: 0,
            events: Vec::new(),
            world,
        })
    }

    /// The city.
    pub fn world(&self) -> &World {
        &self.world
    }

    /// The player's body.
    pub fn body(&self) -> &Body {
        &self.body
    }

    /// The player's guns.
    pub fn arms(&self) -> &Arms {
        &self.arms
    }

    /// The range.
    pub fn range(&self) -> &Range {
        &self.range
    }

    /// Steps since the beginning.
    pub fn now(&self) -> u64 {
        self.now
    }

    /// Half angle of the cone the next shot falls in.
    pub fn spread(&self) -> f32 {
        self.arms.spread(self.stance())
    }

    /// What happened in the last step.
    pub fn events(&self) -> &[Event] {
        &self.events
    }

    /// Puts the player somewhere else: for looking around and for pictures.
    pub fn stand_at(&mut self, at: Vec2, yaw: f32, pitch: f32) {
        self.body = Body::standing(&self.world, at, yaw);
        let look = Moves {
            tilt: pitch,
            ..Moves::default()
        };
        self.body.step(&self.world, &look, false, &mut Vec::new());
    }

    fn stance(&self) -> Stance {
        let gait = self.body.gait();
        Stance {
            speed: self.body.speed(),
            airborne: self.body.is_airborne(),
            crouched: matches!(gait, Gait::Crouched | Gait::Sliding(_)),
            sprinting: gait == Gait::Sprinting,
        }
    }

    /// Advances by one step.
    pub fn step(&mut self, input: &Input) {
        self.events.clear();
        self.now += 1;
        let mut said = Vec::new();
        if input.start {
            self.range.toggle(&mut said);
            if matches!(self.range.phase(), Phase::Countdown(_)) {
                self.arms.refill();
            }
        }
        if input.back {
            let (stand, yaw) = self.range.stand();
            self.body = Body::standing(&self.world, stand, yaw);
        }
        self.range.step(&mut said);

        // Pulling the trigger or aiming ends a sprint.
        let mut moves = input.moves;
        moves.sprint &= !input.hands.trigger && !input.hands.aim;
        let mut heard = Vec::new();
        self.body
            .step(&self.world, &moves, self.arms.aim() > 0.5, &mut heard);
        self.events.extend(heard.into_iter().map(Event::Body));

        let look = (self.body.eye(), self.body.yaw(), self.body.pitch());
        let mut reports = Vec::new();
        self.arms
            .step(input.hands, self.stance(), look, &mut reports);
        for report in reports {
            let event = match report {
                Report::Fired(ray) => self.shoot(ray, &mut said),
                other => Event::Gun(other),
            };
            self.events.push(event);
        }
        self.events.extend(said.into_iter().map(Event::Range));
    }

    fn shoot(&mut self, ray: Ray, said: &mut Vec<RangeEvent>) -> Event {
        self.range.count_shot();
        let wall = self.world.solid().first_hit(&ray, REACH);
        let reach = wall.map_or(REACH, |hit| hit.distance);
        let end = if let Some(met) = self.range.first_met(&ray, reach, self.now) {
            self.range.strike(met, &self.arms.held().spec(), said);
            Some(Struck::Target(ray.at(met.1)))
        } else {
            wall.map(Struck::City)
        };
        Event::Shot { ray, end }
    }

    /// The named place nearest to the player.
    pub fn nearest_place(&self) -> Option<&str> {
        let here = to_plan(self.body.eye());
        let distance = |at: Vec2| at.distance_squared(here);
        self.world
            .places()
            .iter()
            .min_by(|one, other| distance(one.at).total_cmp(&distance(other.at)))
            .map(|place| place.name.as_str())
    }

    /// The gun that is not in the hands.
    pub fn other_gun(&self) -> Gun {
        match self.arms.held() {
            Gun::Corso => Gun::Pigna,
            Gun::Pigna => Gun::Corso,
        }
    }
}

#[cfg(test)]
mod tests {
    use game_domain::fixtures;
    use game_domain::math::{atan2, wrap_angle};
    use game_domain::matter::Matter;
    use game_domain::rng::DetRng;
    use game_domain::target::{HEAD, Part, Pose};
    use game_domain::units::Axis;

    use super::*;

    fn session() -> Session {
        Session::at_the_range(Arc::new(fixtures::world()), "Piazza di prova", 9).expect("a game")
    }

    /// The input that turns the eyes to a point at once.
    fn look_at(session: &Session, point: Vec3) -> Input {
        let gap = point - session.body().eye();
        let flat = Vec2::new(gap.x, -gap.z);
        let yaw = atan2(-flat.x, flat.y);
        let pitch = atan2(gap.y, flat.length());
        let turn = wrap_angle(yaw - session.body().yaw());
        let tilt = pitch - session.body().pitch();
        Input {
            moves: Moves {
                turn,
                tilt,
                ..Moves::default()
            },
            ..Input::default()
        }
    }

    const AIM: Hands = Hands {
        trigger: false,
        aim: true,
        reload: false,
        take: None,
    };

    #[test]
    fn a_shot_at_the_head_brings_the_target_down() {
        let mut game = session();
        for _ in 0..60 {
            game.step(&Input {
                hands: AIM,
                ..Input::default()
            });
        }
        let still = |target: &&game_domain::target::Target| target.post.track == 0.0;
        let target = *game
            .range()
            .targets()
            .iter()
            .find(still)
            .expect("a still one");
        let head = Vec3::new(
            target.post.at.x,
            target.post.base + HEAD.0,
            -target.post.at.y,
        );
        let input = look_at(&game, head);
        game.step(&Input {
            hands: Hands {
                trigger: true,
                ..AIM
            },
            ..input
        });
        assert!(game.events().iter().any(|event| matches!(
            event,
            Event::Range(RangeEvent::TargetHit {
                part: Part::Head,
                down: true,
                ..
            })
        )));
        assert!(game.events().iter().any(|event| matches!(
            event,
            Event::Shot { end: Some(Struck::Target(at)), .. } if at.distance(head) < 0.05
        )));
    }

    #[test]
    fn a_wall_is_hit_with_its_matter_and_stops_what_is_behind() {
        let mut game = session();
        game.step(&look_at(&game, Vec3::new(10.0, 3.0, 0.0)));
        game.step(&Input {
            hands: Hands {
                trigger: true,
                ..Hands::default()
            },
            ..Input::default()
        });
        let struck = game.events().iter().find_map(|event| match event {
            Event::Shot {
                end: Some(Struck::City(hit)),
                ..
            } => Some(hit.matter),
            _ => None,
        });
        assert_eq!(struck, Some(Matter::Plaster));
    }

    #[test]
    fn a_run_starts_loaded_and_shooting_stops_a_sprint() {
        let mut game = session();
        let fire = Hands {
            trigger: true,
            ..Hands::default()
        };
        for _ in 0..30 {
            game.step(&Input {
                hands: fire,
                ..Input::default()
            });
        }
        assert!(game.arms().rounds() < 30);
        game.step(&Input {
            start: true,
            ..Input::default()
        });
        assert_eq!(game.arms().rounds(), 30);
        assert!(matches!(game.range().phase(), Phase::Countdown(_)));
        let run = Moves {
            forward: Axis::clamped(1.0),
            sprint: true,
            ..Moves::default()
        };
        game.step(&Input {
            moves: run,
            ..Input::default()
        });
        assert_eq!(game.body().gait(), Gait::Sprinting);
        game.step(&Input {
            moves: run,
            hands: fire,
            ..Input::default()
        });
        assert_eq!(game.body().gait(), Gait::Upright);
        assert!(
            game.events()
                .iter()
                .any(|event| matches!(event, Event::Shot { .. }))
        );
    }

    #[test]
    fn unknown_places_are_refused() {
        let error = Session::at_the_range(Arc::new(fixtures::world()), "Atlantide", 1)
            .expect_err("nowhere");
        assert_eq!(error, BeginError::NoSuchPlace("Atlantide".to_owned()));
    }

    #[test]
    fn the_same_inputs_give_the_same_game() {
        let play = || {
            let (mut game, mut rng) = (session(), DetRng::new(77));
            for _ in 0..3000 {
                let mut half = || rng.unit() < 0.5;
                let input = Input {
                    moves: Moves {
                        forward: Axis::clamped(if half() { 1.0 } else { -0.4 }),
                        sprint: half(),
                        jump: half() && half() && half(),
                        crouch: half() && half(),
                        turn: if half() { 0.05 } else { -0.03 },
                        ..Moves::default()
                    },
                    hands: Hands {
                        trigger: half(),
                        aim: half(),
                        ..Hands::default()
                    },
                    start: false,
                    back: false,
                };
                game.step(&input);
            }
            let lying = |pose: Pose| pose == Pose::Down;
            let down = game
                .range()
                .targets()
                .iter()
                .filter(|t| lying(t.pose()))
                .count();
            (*game.body(), game.arms().clone(), down)
        };
        assert_eq!(play(), play());
    }
}
