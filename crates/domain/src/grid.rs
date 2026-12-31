//! Finding what is near without looking at everything: a square grid over
//! the plan, each cell with the list of what touches it.

use glam::Vec2;

/// A rectangle of the plan.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    /// South-west corner.
    pub min: Vec2,
    /// North-east corner.
    pub max: Vec2,
}

impl Area {
    /// The smallest area around some points; `None` without points.
    pub fn around(points: impl IntoIterator<Item = Vec2>) -> Option<Self> {
        points.into_iter().fold(None, |area: Option<Self>, point| {
            Some(area.map_or(
                Self {
                    min: point,
                    max: point,
                },
                |area| Self {
                    min: area.min.min(point),
                    max: area.max.max(point),
                },
            ))
        })
    }

    /// The square of this half side around a point.
    pub fn square(centre: Vec2, half: f32) -> Self {
        Self {
            min: centre - half,
            max: centre + half,
        }
    }

    /// Whether a point is in it, edges included.
    pub fn contains(self, point: Vec2) -> bool {
        point.cmpge(self.min).all() && point.cmple(self.max).all()
    }
}

/// See the [module docs](self).
#[derive(Debug, Clone)]
pub struct Grid {
    origin: Vec2,
    side: f32,
    columns: usize,
    rows: usize,
    /// Where the list of each cell starts in `items` (one more at the end).
    starts: Vec<u32>,
    items: Vec<u32>,
}

impl Grid {
    /// Files things by the area each covers, in cells of `side` metres.
    pub fn new(areas: &[Area], side: f32) -> Self {
        let side = side.max(0.5);
        let all =
            Area::around(areas.iter().flat_map(|area| [area.min, area.max])).unwrap_or(Area {
                min: Vec2::ZERO,
                max: Vec2::ZERO,
            });
        let size = (all.max - all.min) / side;
        let mut grid = Self {
            origin: all.min,
            side,
            columns: size.x as usize + 1,
            rows: size.y as usize + 1,
            starts: Vec::new(),
            items: Vec::new(),
        };
        // Count, then fill: two passes and no list of lists.
        let mut counts = vec![0u32; grid.columns * grid.rows + 1];
        for area in areas {
            grid.each_cell(*area, |cell| counts[cell + 1] += 1);
        }
        for cell in 1..counts.len() {
            counts[cell] += counts[cell - 1];
        }
        let mut next = counts.clone();
        let mut items = vec![0u32; counts.last().map_or(0, |total| *total as usize)];
        for (index, area) in areas.iter().enumerate() {
            grid.each_cell(*area, |cell| {
                items[next[cell] as usize] = index as u32;
                next[cell] += 1;
            });
        }
        (grid.starts, grid.items) = (counts, items);
        grid
    }

    /// The columns and rows an area touches, clamped to the grid.
    fn span(&self, area: Area) -> Option<[usize; 4]> {
        let low = (area.min - self.origin) / self.side;
        let high = (area.max - self.origin) / self.side;
        if high.x < 0.0 || high.y < 0.0 || low.x >= self.columns as f32 || low.y >= self.rows as f32
        {
            return None;
        }
        // A negative number becomes 0 with `as`: exactly the clamp we want.
        Some([
            low.x as usize,
            low.y as usize,
            (high.x as usize).min(self.columns - 1),
            (high.y as usize).min(self.rows - 1),
        ])
    }

    fn each_cell(&self, area: Area, mut act: impl FnMut(usize)) {
        if let Some([west, south, east, north]) = self.span(area) {
            for row in south..=north {
                for column in west..=east {
                    act(row * self.columns + column);
                }
            }
        }
    }

    /// The indices of what may touch an area, always in the same order. What
    /// lies across several cells may come more than once.
    pub fn near(&self, area: Area) -> impl Iterator<Item = usize> + '_ {
        let [west, south, east, north] = self.span(area).unwrap_or([1, 1, 0, 0]);
        (south..=north)
            .flat_map(move |row| (west..=east).map(move |column| row * self.columns + column))
            .flat_map(|cell| {
                let range = self.starts[cell] as usize..self.starts[cell + 1] as usize;
                self.items[range].iter().map(|item| *item as usize)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_near_is_found_and_what_is_far_is_not() {
        let areas: Vec<Area> = (0..100)
            .map(|i| Area::square(Vec2::new(i as f32 * 5.0, 3.0), 1.0))
            .collect();
        let grid = Grid::new(&areas, 8.0);
        for (index, area) in areas.iter().enumerate() {
            assert!(grid.near(*area).any(|found| found == index));
        }
        let near = grid.near(Area::square(Vec2::new(250.0, 3.0), 1.0));
        assert!(near.count() < 6);
        assert_eq!(
            grid.near(Area::square(Vec2::new(-900.0, 0.0), 1.0)).count(),
            0
        );
        assert_eq!(
            grid.near(Area::square(Vec2::new(9000.0, 0.0), 1.0)).count(),
            0
        );
    }

    #[test]
    fn an_empty_grid_has_nothing() {
        assert_eq!(
            Grid::new(&[], 8.0)
                .near(Area::square(Vec2::ZERO, 5.0))
                .count(),
            0
        );
    }
}
