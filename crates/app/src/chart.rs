//! The city seen from above, for the map in a corner of the screen: made
//! from the same triangles one shoots at, so that it cannot be wrong.

use game_domain::math::to_plan;
use game_domain::matter::Matter;
use game_domain::world::World;
use glam::Vec2;

/// What is this much over the ground is a building, in metres.
const TALL: f32 = 2.6;
/// How many times finer it is looked at than it is kept.
const FINE: usize = 2;

/// What is seen of a spot from above.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ground {
    Building,
    Road,
    Green,
    Water,
    Open,
}

/// How much of every square is covered by what: a picture, row by row from
/// the north-west, four numbers a square: building, road, green, water.
#[derive(Debug, Clone, PartialEq)]
pub struct Chart {
    corner: Vec2,
    cell: f32,
    columns: usize,
    rows: usize,
    pixels: Vec<u8>,
}

impl Chart {
    /// Draws the whole city with squares of some metres.
    pub fn of(world: &World, cell: f32) -> Self {
        let walkable = world.walkable();
        let (south_west, north_east) = walkable.free_places().bounds();
        let size = (north_east - south_west).max(Vec2::splat(cell));
        let (columns, rows) = (
            (size.x / cell).ceil() as usize,
            (size.y / cell).ceil() as usize,
        );
        let corner = Vec2::new(south_west.x, north_east.y);
        let step = cell / FINE as f32;
        let (wide, high) = (columns * FINE, rows * FINE);
        // The highest thing over every spot.
        let mut seen = vec![(f32::NEG_INFINITY, Matter::Other); wide * high];
        for (corners, matter) in world.solid().faces() {
            let flat = corners.map(|at| {
                let from = to_plan(at) - corner;
                Vec2::new(from.x, -from.y) / step - 0.5
            });
            cover(flat, corners.map(|at| at.y), (wide, high), |at, height| {
                if height > seen[at].0 {
                    seen[at] = (height, matter);
                }
            });
        }
        let ground = |x: usize, y: usize| {
            let (height, matter) = seen[y * wide + x];
            let from = Vec2::new(x as f32 + 0.5, -(y as f32) - 0.5) * step;
            let over = height - walkable.terrain().height_at(corner + from);
            match matter {
                _ if over > TALL && matter != Matter::Foliage => Ground::Building,
                Matter::Asphalt => Ground::Road,
                Matter::Water => Ground::Water,
                Matter::Foliage | Matter::Earth => Ground::Green,
                _ => Ground::Open,
            }
        };
        let share = 255 / (FINE * FINE) as u8;
        let mut pixels = vec![0; columns * rows * 4];
        for y in 0..high {
            for x in 0..wide {
                let channel = match ground(x, y) {
                    Ground::Building => 0,
                    Ground::Road => 1,
                    Ground::Green => 2,
                    Ground::Water => 3,
                    Ground::Open => continue,
                };
                pixels[(y / FINE * columns + x / FINE) * 4 + channel] += share;
            }
        }
        Self {
            corner,
            cell,
            columns,
            rows,
            pixels,
        }
    }

    /// How many squares there are, from west to east and from north to south.
    pub fn squares(&self) -> (usize, usize) {
        (self.columns, self.rows)
    }

    /// The north-west corner on the plan.
    pub fn corner(&self) -> Vec2 {
        self.corner
    }

    /// Metres from west to east and from north to south.
    pub fn metres(&self) -> Vec2 {
        Vec2::new(self.columns as f32, self.rows as f32) * self.cell
    }

    /// The numbers of the picture.
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }
}

/// Tells every spot whose middle is under a triangle, and how high it is there.
fn cover(
    [a, b, c]: [Vec2; 3],
    heights: [f32; 3],
    (wide, high): (usize, usize),
    mut tell: impl FnMut(usize, f32),
) {
    let area = (b - a).perp_dot(c - a);
    if area.abs() < 1e-9 {
        return;
    }
    let low = a.min(b).min(c).ceil().max(Vec2::ZERO);
    let top = a.max(b).max(c).floor();
    let top = top.min(Vec2::new(wide as f32, high as f32) - 1.0);
    if low.x > top.x || low.y > top.y {
        return;
    }
    for y in low.y as usize..=top.y as usize {
        for x in low.x as usize..=top.x as usize {
            let at = Vec2::new(x as f32, y as f32);
            let one = (b - at).perp_dot(c - at) / area;
            let two = (c - at).perp_dot(a - at) / area;
            let three = 1.0 - one - two;
            if one >= 0.0 && two >= 0.0 && three >= 0.0 {
                let height = one * heights[0] + two * heights[1] + three * heights[2];
                tell(y * wide + x, height);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use game_domain::fixtures;

    use super::*;

    #[test]
    fn roads_are_where_they_are() {
        let world = fixtures::world();
        let chart = Chart::of(&world, 1.0);
        assert_eq!(chart.squares(), (60, 60));
        assert_eq!(chart.metres(), Vec2::splat(60.0));
        let at = |east: f32, north: f32| {
            let from = Vec2::new(east, north) - chart.corner();
            let (column, row) = (from.x as usize, (-from.y) as usize);
            &chart.pixels()[(row * 60 + column) * 4..][..4]
        };
        assert_eq!(at(0.5, -20.5), [0, 252, 0, 0], "the road");
        assert_eq!(at(0.5, 4.5), [0, 0, 0, 0], "the yard");
    }

    #[test]
    fn a_triangle_covers_the_middles_it_holds() {
        let mut held = Vec::new();
        let corners = [
            Vec2::new(-0.5, -0.5),
            Vec2::new(3.2, -0.5),
            Vec2::new(-0.5, 3.2),
        ];
        cover(corners, [0.0, 4.0, 0.0], (3, 3), |at, height| {
            held.push((at, height));
        });
        let spots: Vec<usize> = held.iter().map(|(at, _)| *at).collect();
        assert_eq!(spots, [0, 1, 2, 3, 4, 6]);
        assert!((held[1].1 - 1.5 * 4.0 / 3.7).abs() < 1e-5);
    }
}
