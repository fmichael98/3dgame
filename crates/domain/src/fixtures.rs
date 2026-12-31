//! A small invented yard: a paved square with a house to the east, an arch,
//! a parapet, two steps and a road. Flat, at the height of the sea.

use glam::{Vec2, Vec3};

use crate::math::to_world;
use crate::matter::Matter;
use crate::solid::{Block, Solid};
use crate::walkable::{Against, Datum, Floor, FreePlaces, Obstacle, Sides, Terrain, Walkable};
use crate::world::{Place, PlaceKind, World};

/// The first of two steps; the second is one metre to the east.
pub const STEPS_AT: Vec2 = Vec2::new(-10.0, 10.0);
/// Under the lintel of an arch 2.4 m high.
pub const ARCH_AT: Vec2 = Vec2::new(-10.0, -10.0);
/// On a parapet one metre high.
pub const PARAPET_AT: Vec2 = Vec2::new(0.0, 15.0);
/// A point over the water, a metre and a half below.
pub const POND_AT: Vec2 = Vec2::new(0.0, -28.5);
/// The middle of a fence two metres and a half high.
pub const FENCE_AT: Vec2 = Vec2::new(-20.0, -4.0);
/// In the middle of a road drawn 12 cm lower.
pub const ROAD_AT: Vec2 = Vec2::new(0.0, -20.0);
/// Half the side of the yard.
const HALF: f32 = 30.0;

fn stretch(a: Vec2, b: Vec2, normal: Vec2, top: f32) -> Obstacle {
    Obstacle {
        a,
        b,
        normal,
        foot: f32::NEG_INFINITY,
        top,
        sides: Sides::Both,
        against: Against::Body,
        datum: Datum::Ground,
    }
}

fn square(centre: Vec2, half: Vec2) -> Vec<Vec2> {
    vec![
        centre - half,
        centre + Vec2::new(half.x, -half.y),
        centre + half,
        centre + Vec2::new(-half.x, half.y),
    ]
}

/// Where one walks in the yard.
///
/// # Panics
/// Never: the numbers are written here.
#[expect(clippy::expect_used, reason = "constants of a test yard")]
pub fn yard() -> Walkable {
    let corner = Vec2::splat(-HALF);
    let terrain = Terrain::new(corner, HALF, 3, 3, vec![0.0; 9]).expect("a flat ground");
    let half = Vec2::new(0.5, 1.0);
    let floors = [(STEPS_AT, 0.25), (STEPS_AT + Vec2::X, 0.5)]
        .into_iter()
        .filter_map(|(at, level)| Floor::new(square(at, half), level, Matter::Stone))
        .collect();
    let across = Vec2::new(3.0, 0.0);
    let obstacles = vec![
        // The house: its front looks to the west.
        Obstacle {
            sides: Sides::One,
            ..stretch(Vec2::new(10.0, -8.0), Vec2::new(10.0, 8.0), -Vec2::X, 9.0)
        },
        // The lintel of the arch.
        Obstacle {
            foot: 2.4,
            ..stretch(ARCH_AT - across, ARCH_AT + across, Vec2::Y, 5.0)
        },
        stretch(PARAPET_AT - across, PARAPET_AT + across, Vec2::Y, 1.0),
        stretch(FENCE_AT - across, FENCE_AT + across, Vec2::Y, 2.5),
        // The bank of the water: never climbed.
        stretch(
            Vec2::new(-HALF, -27.0),
            Vec2::new(HALF, -27.0),
            Vec2::Y,
            f32::INFINITY,
        ),
        // The side of the second step, for who comes from the east.
        Obstacle {
            against: Against::Feet,
            sides: Sides::One,
            ..stretch(
                STEPS_AT + Vec2::new(1.5, -1.0),
                STEPS_AT + Vec2::new(1.5, 1.0),
                Vec2::X,
                0.5,
            )
        },
    ];
    let rows: Vec<Vec<bool>> = (0..30)
        .map(|row| {
            (0..30)
                .map(|column| {
                    let at = corner + (Vec2::new(column as f32, row as f32) + 0.5) * 2.0;
                    at.y > -26.0 && !(at.x > 10.0 && at.y.abs() < 8.0)
                })
                .collect()
        })
        .collect();
    let free = FreePlaces::new(corner, 2.0, &rows).expect("a rectangle");
    Walkable::new(terrain, floors, obstacles, free, 0.3)
}

/// Two triangles over four corners, counter-clockwise from the side they look to.
fn pane(corners: [Vec3; 4], matter: Matter, into: &mut (Vec<Vec3>, Vec<([u32; 3], Matter)>)) {
    let first = into.0.len() as u32;
    into.0.extend(corners);
    into.1.push(([first, first + 1, first + 2], matter));
    into.1.push(([first, first + 2, first + 3], matter));
}

/// The yard with what is drawn of it.
///
/// # Panics
/// Never: the numbers are written here.
#[expect(clippy::expect_used, reason = "constants of a test yard")]
pub fn world() -> World {
    let mut drawn = (Vec::new(), Vec::new());
    let mut lay = |south: f32, north: f32, height: f32, matter: Matter| {
        let corners = [(-HALF, south), (HALF, south), (HALF, north), (-HALF, north)]
            .map(|(east, north)| to_world(Vec2::new(east, north), height));
        pane(corners, matter, &mut drawn);
    };
    lay(-HALF, -27.0, -1.5, Matter::Water);
    lay(-27.0, -24.0, 0.0, Matter::Paving);
    lay(-24.0, -16.0, -0.12, Matter::Asphalt);
    lay(-16.0, HALF, 0.0, Matter::Paving);
    // The front of the house, seen from the west.
    let front = [(8.0, 0.0), (-8.0, 0.0), (-8.0, 9.0), (8.0, 9.0)]
        .map(|(north, height)| to_world(Vec2::new(10.0, north), height));
    pane(front, Matter::Plaster, &mut drawn);
    let block = Block::new(drawn.0, drawn.1).expect("sound triangles");
    let place = Place {
        name: "Piazza di prova".to_owned(),
        kind: PlaceKind::Square,
        at: Vec2::ZERO,
        seen_from: Vec2::new(0.0, -10.0),
        yaw: 0.0,
    };
    World::new(yard(), Solid::new(vec![block]), vec![place], Vec2::ZERO)
}
