//! The city as the rules see it: where one stands, what stops a shot, and
//! the places with a name.

use glam::{Vec2, Vec3};

use crate::body::Body;
use crate::math::to_world;
use crate::matter::Matter;
use crate::solid::{Ray, Solid};
use crate::streets::Streets;
use crate::walkable::{Stature, Support, Walkable};

/// Carriageways are drawn this much lower than the ground of the data, at
/// most (the map says 12 cm): so far down we look for the drawn asphalt.
const DEEPEST_ROAD: f32 = 0.2;
/// How far under the ground of the data water is looked for.
const DEEPEST_WATER: f32 = 15.0;
/// How much of who stands in it is under water.
const WADING: f32 = 1.2;

/// What a place is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlaceKind {
    /// A square.
    Square,
    /// A monument.
    Monument,
    /// A church.
    Church,
    /// Something else, or something the map has and we do not know yet.
    Other,
}

/// A place with a name, and where to stand to have it in front.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    /// Its name.
    pub name: String,
    /// What it is.
    pub kind: PlaceKind,
    /// Its middle, on the plan.
    pub at: Vec2,
    /// Where to appear to see it.
    pub seen_from: Vec2,
    /// The yaw that looks at it from there.
    pub yaw: f32,
}

/// What is under the feet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Footing {
    /// Metres above the sea.
    pub height: f32,
    /// What it is made of: for the sound of steps.
    pub matter: Matter,
}

/// See the [module docs](self).
#[derive(Debug, Clone)]
pub struct World {
    walkable: Walkable,
    solid: Solid,
    places: Vec<Place>,
    streets: Streets,
    /// Where one begins when nobody says otherwise.
    start: Vec2,
}

impl World {
    /// Puts the city together.
    pub fn new(walkable: Walkable, solid: Solid, places: Vec<Place>, start: Vec2) -> Self {
        Self {
            walkable,
            solid,
            places,
            streets: Streets::default(),
            start,
        }
    }

    /// The same with its streets.
    #[must_use]
    pub fn with_streets(mut self, streets: Streets) -> Self {
        self.streets = streets;
        self
    }

    /// The streets.
    pub fn streets(&self) -> &Streets {
        &self.streets
    }

    /// Where one stands and what stops a body.
    pub fn walkable(&self) -> &Walkable {
        &self.walkable
    }

    /// What stops a shot.
    pub fn solid(&self) -> &Solid {
        &self.solid
    }

    /// The places with a name, as the map lists them.
    pub fn places(&self) -> &[Place] {
        &self.places
    }

    /// The place with this name.
    pub fn place(&self, name: &str) -> Option<&Place> {
        self.places.iter().find(|place| place.name == name)
    }

    /// Where one begins when nobody says otherwise.
    pub fn start(&self) -> Vec2 {
        self.start
    }

    /// What feet at this height stand on. The data of the map put the
    /// carriageways as high as their kerbs: on asphalt, what is drawn wins.
    pub fn footing(&self, at: Vec2, feet: f32) -> Footing {
        let ground = match self.walkable.support(at, feet) {
            Support::Floor { height, matter } => return Footing { height, matter },
            Support::Ground { height } => height,
        };
        let above = 0.05;
        let drawn = Ray::new(to_world(at, ground + above), -Vec3::Y)
            .and_then(|down| self.solid.first_hit(&down, above + DEEPEST_ROAD));
        match drawn {
            Some(hit) if hit.matter == Matter::Asphalt => Footing {
                height: hit.point.y.min(ground),
                matter: hit.matter,
            },
            Some(hit) => Footing {
                height: ground,
                matter: hit.matter,
            },
            None => self.in_the_water(at, ground).unwrap_or(Footing {
                height: ground,
                matter: Matter::Other,
            }),
        }
    }

    /// The data go straight over rivers, as if frozen: where only water is
    /// drawn, one is in it up to the chest.
    fn in_the_water(&self, at: Vec2, ground: f32) -> Option<Footing> {
        let down = Ray::new(to_world(at, ground), -Vec3::Y)?;
        let hit = self.solid.first_hit(&down, DEEPEST_WATER)?;
        (hit.matter == Matter::Water).then_some(Footing {
            height: hit.point.y - WADING,
            matter: Matter::Water,
        })
    }

    /// Whether somebody has fallen in a river, and cannot get out.
    pub fn is_sunk(&self, body: &Body) -> bool {
        let ground = self.walkable.terrain().height_at(body.at());
        // Cheap first: nearly everybody is on the ground.
        !body.is_airborne()
            && body.feet() < ground - WADING / 2.0
            && self.footing(body.at(), body.feet()).matter == Matter::Water
    }

    /// Whether a body can be put down here: on a free square, with room.
    pub fn is_free(&self, at: Vec2, radius: f32, tall: f32) -> bool {
        let feet = self.walkable.top_support(at).height();
        self.walkable.free_places().holds(at)
            && self.walkable.has_room(at, Stature { radius, feet, tall })
    }

    /// The free place nearest to a point, within a few steps; the point
    /// itself when there is none.
    pub fn free_near(&self, wanted: Vec2, radius: f32, tall: f32) -> Vec2 {
        if self.is_free(wanted, radius, tall) {
            return wanted;
        }
        self.walkable
            .free_places()
            .near(wanted, 40.0)
            .filter(|at| self.is_free(*at, radius, tall))
            .min_by(|one, other| {
                one.distance_squared(wanted)
                    .total_cmp(&other.distance_squared(wanted))
            })
            .unwrap_or(wanted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;

    #[test]
    fn on_the_road_the_feet_are_on_the_asphalt() {
        let world = fixtures::world();
        let road = world.footing(fixtures::ROAD_AT, 0.0);
        assert_eq!(road.matter, Matter::Asphalt);
        assert!((road.height + 0.12).abs() < 1e-4);
        let square = world.footing(Vec2::ZERO, 0.0);
        assert_eq!((square.height, square.matter), (0.0, Matter::Paving));
        let step = world.footing(fixtures::STEPS_AT, 0.0);
        assert_eq!((step.height, step.matter), (0.25, Matter::Stone));
    }

    #[test]
    fn a_river_is_not_walked_on() {
        let world = fixtures::world();
        let pond = world.footing(fixtures::POND_AT, 0.0);
        assert_eq!(pond.matter, Matter::Water);
        assert!((pond.height + 2.7).abs() < 1e-4, "{}", pond.height);
    }

    #[test]
    fn nobody_is_put_down_in_a_wall() {
        let world = fixtures::world();
        assert!(world.is_free(Vec2::ZERO, 0.32, 1.8));
        let wall = Vec2::new(9.9, 0.0);
        assert!(!world.is_free(wall, 0.32, 1.8));
        let near = world.free_near(wall, 0.32, 1.8);
        assert!(world.is_free(near, 0.32, 1.8) && near.distance(wall) < 3.0);
        assert!(world.place("Piazza di prova").is_some() && world.place("Atlantide").is_none());
    }
}
