//! Where one can go on foot around a place, for who has no eyes on a screen.
//!
//! A lattice of points one metre apart, walked once with the same rules a
//! body obeys (a step at a time, with room for the shoulders). What is not
//! reached from the middle is not there: nobody is sent, or born, in a
//! courtyard without a door.

use alloc::collections::{BTreeMap, BinaryHeap};
use core::cmp::Reverse;

use glam::{Vec2, Vec3};

use crate::body::{RADIUS, TALL};
use crate::math::to_world;
use crate::rng::DetRng;
use crate::walkable::{STEP_RISE, Stature};
use crate::world::World;

/// Metres between two points.
const PACE: f32 = 1.0;
/// A stride between two points is tried in so many parts.
const PARTS: usize = 4;
/// A little more than the shoulders, not to scrape along the walls.
const SHOULDERS: f32 = RADIUS + 0.06;
/// A floor this high above the feet cuts a body in two.
const BELLY: f32 = 1.3;
/// The eight ways out of a point; the opposite of `n` is `(n + 4) % 8`.
const WAYS: [(i32, i32); 8] = [
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
    (0, -1),
    (1, -1),
];
/// What a stride costs, straight and across, and more along a wall.
const STRAIGHT: u32 = 10;
const ACROSS: u32 = 14;
const NARROW: u32 = 6;
/// A way that takes more looking than this is not worth walking.
const MOST_LOOKED: u32 = 12_000;

/// A point of the lattice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Spot(u32);

/// See the [module docs](self).
#[derive(Debug, Clone)]
pub struct Footpaths {
    corner: Vec2,
    side: usize,
    /// How high the feet are at each point; NaN where nobody gets.
    heights: Vec<f32>,
    /// Which ways are open from each point, a bit each.
    open: Vec<u8>,
    /// The points one gets to.
    spots: Vec<Spot>,
}

impl Footpaths {
    /// Walks everywhere within `reach` metres of a point.
    pub fn around(world: &World, middle: Vec2, reach: f32) -> Self {
        let half = (reach / PACE) as usize;
        let start = world.free_near(middle, RADIUS, TALL);
        let corner = start - Vec2::splat(half as f32 * PACE);
        Self::walked(world, start, (corner, half * 2 + 1), Some(reach))
    }

    /// Walks the whole city, from a point of it: everything one gets to
    /// from there. Slow: seconds.
    pub fn everywhere(world: &World, from: Vec2) -> Self {
        let (low, high) = world.walkable().free_places().bounds();
        let side = ((high - low).max_element() / PACE).ceil() as usize + 1;
        let start = world.free_near(from, RADIUS, TALL);
        // On the points of the lattice, or the first would be nobody's.
        let start = low + ((start - low) / PACE).round() * PACE;
        Self::walked(world, start, (low, side), None)
    }

    fn walked(
        world: &World,
        start: Vec2,
        (corner, side): (Vec2, usize),
        reach: Option<f32>,
    ) -> Self {
        let mut paths = Self {
            corner,
            side,
            heights: vec![f32::NAN; side * side],
            open: vec![0; side * side],
            spots: Vec::new(),
        };
        let place = ((start - corner) / PACE).round();
        let first = Spot((place.y as usize * side + place.x as usize) as u32);
        if first.0 as usize >= paths.heights.len() {
            return paths;
        }
        paths.heights[first.0 as usize] = world.walkable().top_support(start).height();
        paths.spots.push(first);
        let mut next = 0;
        while let Some(&spot) = paths.spots.get(next) {
            next += 1;
            let (from, feet) = (paths.at(spot), paths.height(spot));
            for (way, _) in WAYS.iter().enumerate() {
                let Some(there) = paths.beyond(spot, way) else {
                    continue;
                };
                let to = paths.at(there);
                let far = reach.is_some_and(|reach| to.distance_squared(start) > reach * reach);
                if far || !is_open(world, to) {
                    continue;
                }
                let Some(reached) = walk(world, from, feet, to) else {
                    continue;
                };
                let known = paths.heights[there.0 as usize];
                if known.is_nan() {
                    paths.heights[there.0 as usize] = reached;
                    paths.spots.push(there);
                } else if (known - reached).abs() > STEP_RISE {
                    // Another floor over the same point: one of the two only.
                    continue;
                }
                paths.open[spot.0 as usize] |= 1 << way;
            }
        }
        paths
    }

    /// Every point one gets to.
    pub fn spots(&self) -> &[Spot] {
        &self.spots
    }

    /// Where a point is, on the plan.
    pub fn at(&self, spot: Spot) -> Vec2 {
        let (row, column) = (spot.0 as usize / self.side, spot.0 as usize % self.side);
        self.corner + Vec2::new(column as f32, row as f32) * PACE
    }

    /// How high the feet are there.
    pub fn height(&self, spot: Spot) -> f32 {
        self.heights[spot.0 as usize]
    }

    /// The point in the world at a height above the feet.
    pub fn above(&self, spot: Spot, up: f32) -> Vec3 {
        to_world(self.at(spot), self.height(spot) + up)
    }

    fn beyond(&self, spot: Spot, way: usize) -> Option<Spot> {
        let (across, up) = WAYS[way];
        let column = (spot.0 as usize % self.side) as i32 + across;
        let row = (spot.0 as usize / self.side) as i32 + up;
        let inside =
            (0..self.side as i32).contains(&column) && (0..self.side as i32).contains(&row);
        inside.then(|| Spot((row as usize * self.side + column as usize) as u32))
    }

    fn ways(&self, spot: Spot) -> impl Iterator<Item = (usize, Spot)> + '_ {
        let open = self.open[spot.0 as usize];
        (0..WAYS.len())
            .filter(move |way| open & (1 << way) != 0)
            .filter_map(move |way| Some((way, self.beyond(spot, way)?)))
    }

    /// The point one gets to that is nearest to a place, within three metres.
    pub fn near(&self, at: Vec2) -> Option<Spot> {
        let place = (at - self.corner) / PACE;
        let (column, row) = (place.x.round() as i32, place.y.round() as i32);
        let mut best: Option<(f32, Spot)> = None;
        for up in -3..=3 {
            for across in -3..=3 {
                let (row, column) = (row + up, column + across);
                let side = self.side as i32;
                if !(0..side).contains(&row) || !(0..side).contains(&column) {
                    continue;
                }
                let spot = Spot((row * side + column) as u32);
                if self.height(spot).is_nan() {
                    continue;
                }
                let far = self.at(spot).distance_squared(at);
                if best.is_none_or(|(least, _)| far < least) {
                    best = Some((far, spot));
                }
            }
        }
        best.map(|(_, spot)| spot)
    }

    /// Any point one gets to.
    pub fn any(&self, rng: &mut DetRng) -> Option<Spot> {
        rng.below(self.spots.len()).map(|pick| self.spots[pick])
    }

    /// Whether one goes straight from a place to another without leaving the
    /// lattice.
    pub fn is_straight(&self, from: Vec2, to: Vec2) -> bool {
        let steps = (from.distance(to) / (PACE * 0.5)).ceil().max(1.0);
        let mut last: Option<Spot> = None;
        for step in 0..=steps as u32 {
            let at = from.lerp(to, step as f32 / steps);
            let place = (at - self.corner) / PACE;
            let (column, row) = (place.x.round(), place.y.round());
            let inside = column >= 0.0 && row >= 0.0;
            if !inside || column >= self.side as f32 || row >= self.side as f32 {
                return false;
            }
            let spot = Spot((row as usize * self.side + column as usize) as u32);
            if self.height(spot).is_nan() {
                return false;
            }
            if let Some(last) = last
                && last != spot
                && !self.ways(last).any(|(_, next)| next == spot)
            {
                return false;
            }
            last = Some(spot);
        }
        true
    }

    /// The way from a point to another, both included; `None` if there is
    /// none, or none worth looking for. Always the same for the same two
    /// points.
    pub fn way(&self, from: Spot, to: Spot) -> Option<Vec<Spot>> {
        let guess = |spot: Spot| {
            let gap = (self.at(spot) - self.at(to)).abs() / PACE;
            let (long, short) = (gap.max_element() as u32, gap.min_element() as u32);
            long * STRAIGHT + short * (ACROSS - STRAIGHT)
        };
        // What it costs to get to a point, and from which: only of the
        // points looked at, or a city would be cleared for every way.
        let mut known = Known::of(self.heights.len());
        let mut open = BinaryHeap::new();
        known.set(from, (0, from));
        open.push(Reverse((guess(from), from)));
        let mut looked = 0;
        while let Some(Reverse((promised, spot))) = open.pop() {
            if spot == to {
                let mut way = vec![to];
                let mut last = to;
                while last != from {
                    last = known.get(last)?.1;
                    way.push(last);
                }
                way.reverse();
                return Some(way);
            }
            let spent = known.get(spot).map_or(u32::MAX, |(cost, _)| cost);
            if promised > spent.saturating_add(guess(spot)) {
                continue;
            }
            looked += 1;
            if looked > MOST_LOOKED {
                return None;
            }
            for (way, next) in self.ways(spot) {
                let stride = if way % 2 == 0 { STRAIGHT } else { ACROSS };
                let wall = if self.open[next.0 as usize] == u8::MAX {
                    0
                } else {
                    NARROW
                };
                let total = spent + stride + wall;
                if known.get(next).is_none_or(|(cost, _)| total < cost) {
                    known.set(next, (total, spot));
                    open.push(Reverse((total + guess(next), next)));
                }
            }
        }
        None
    }
}

/// What it costs to get to a point, and from which: a table for an arena,
/// only the points looked at for a city (or it would be cleared, all of it,
/// for every way).
enum Known {
    Table(Vec<(u32, Spot)>),
    Few(BTreeMap<Spot, (u32, Spot)>),
}

impl Known {
    /// Lattices larger than this are cities.
    const ARENA: usize = 200_000;

    fn of(points: usize) -> Self {
        if points <= Self::ARENA {
            Self::Table(vec![(u32::MAX, Spot(u32::MAX)); points])
        } else {
            Self::Few(BTreeMap::new())
        }
    }

    fn get(&self, spot: Spot) -> Option<(u32, Spot)> {
        match self {
            Self::Table(table) => table
                .get(spot.0 as usize)
                .copied()
                .filter(|(cost, _)| *cost != u32::MAX),
            Self::Few(few) => few.get(&spot).copied(),
        }
    }

    fn set(&mut self, spot: Spot, value: (u32, Spot)) {
        match self {
            Self::Table(table) => {
                if let Some(place) = table.get_mut(spot.0 as usize) {
                    *place = value;
                }
            }
            Self::Few(few) => {
                few.insert(spot, value);
            }
        }
    }
}

/// Whether the map says that somebody can be about here: a square it calls
/// free is not farther than a stride. Not every wall is closed.
fn is_open(world: &World, at: Vec2) -> bool {
    let free = world.walkable().free_places();
    let around = [Vec2::ZERO, Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y];
    around.into_iter().any(|off| free.holds(at + off * PACE))
}

/// Walks from a point to one near by: how high the feet arrive, or `None`
/// if something is in the way.
fn walk(world: &World, from: Vec2, feet: f32, to: Vec2) -> Option<f32> {
    let mut feet = feet;
    for part in 1..=PARTS {
        let at = from.lerp(to, part as f32 / PARTS as f32);
        let height = world.walkable().support(at, feet).height();
        if (height - feet).abs() > STEP_RISE {
            return None;
        }
        // A floor at the height of the belly: one would be inside a step.
        if world.walkable().support(at, height + BELLY).height() > height + STEP_RISE {
            return None;
        }
        feet = height;
        let body = Stature {
            radius: SHOULDERS,
            feet,
            tall: TALL,
        };
        if !world.walkable().has_room(at, body) {
            return None;
        }
    }
    Some(feet)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;

    #[test]
    fn one_gets_everywhere_but_not_into_the_house() {
        let world = fixtures::world();
        let paths = Footpaths::around(&world, Vec2::ZERO, 25.0);
        assert!(paths.spots().len() > 1_500, "{}", paths.spots().len());
        assert!(paths.near(Vec2::new(5.0, 0.0)).is_some());
        for spot in paths.spots() {
            let at = paths.at(*spot);
            let inside = at.x > 11.5 && at.y.abs() < 6.5;
            assert!(
                !inside && (at.x < 9.7 || at.x > 10.2 || at.y.abs() > 7.9),
                "{at}"
            );
        }
        let step = paths.near(fixtures::STEPS_AT + Vec2::X).expect("a step");
        assert_eq!(paths.height(step), 0.5);
    }

    #[test]
    fn the_whole_yard_is_walked_from_any_point() {
        let world = fixtures::world();
        let whole = Footpaths::everywhere(&world, Vec2::new(-7.3, 4.6));
        let round = Footpaths::around(&world, Vec2::ZERO, 25.0);
        assert!(whole.spots().len() >= round.spots().len());
        let (one, other) = (Vec2::new(-12.0, -12.0), Vec2::new(5.0, 12.0));
        let from = whole.near(one).expect("a spot");
        let to = whole.near(other).expect("another");
        assert!(whole.way(from, to).is_some());
        assert!(whole.at(from).distance(one) < 0.8);
    }

    #[test]
    fn a_way_goes_around_the_parapet_one_stride_at_a_time() {
        let world = fixtures::world();
        let paths = Footpaths::around(&world, Vec2::ZERO, 25.0);
        let below = fixtures::PARAPET_AT - Vec2::new(0.0, 2.0);
        let above = fixtures::PARAPET_AT + Vec2::new(0.0, 2.0);
        assert!(!paths.is_straight(below, above));
        assert!(paths.is_straight(below, Vec2::ZERO));
        let (from, to) = (
            paths.near(below).expect("one"),
            paths.near(above).expect("two"),
        );
        let way = paths.way(from, to).expect("a way");
        assert_eq!((way.first(), way.last()), (Some(&from), Some(&to)));
        assert!(way.len() > 6, "it is not straight: {}", way.len());
        for pair in way.windows(2) {
            assert!(paths.at(pair[0]).distance(paths.at(pair[1])) < 1.5);
        }
        assert_eq!(paths.way(from, to), Some(way), "always the same");
    }
}
