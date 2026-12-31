//! The island's coast, made from the seed. Positions are in km from its centre, x east and y north.

use std::f64::consts::TAU;

use crate::data::IslandData;
use crate::rng::Rng;

pub type Point = [f64; 2];

#[derive(Clone, Debug, PartialEq)]
pub struct Island {
    /// Its corners, counterclockwise, without the first again at the end. Every one is seen from the
    /// centre.
    pub coast: Vec<Point>,
}

impl Island {
    /// A circle with waves: long ones that give it its shape, and short ones for bays.
    pub fn new(data: &IslandData, rng: &mut Rng) -> Self {
        const WAVES: std::ops::RangeInclusive<u32> = 2..=9;
        let waves: Vec<(f64, f64, f64)> = WAVES
            .map(|k| {
                let k = f64::from(k);
                (
                    k,
                    rng.between(0.5, 1.0) / k.powf(0.9),
                    rng.between(0.0, TAU),
                )
            })
            .collect();
        let total: f64 = waves.iter().map(|(_, a, _)| a).sum();
        let coast = (0..data.vertices)
            .map(|i| {
                let angle = TAU * i as f64 / data.vertices as f64;
                let wave: f64 = (waves.iter())
                    .map(|(k, a, phase)| a * (k * angle + phase).cos())
                    .sum();
                let r = data.radius_km * (1.0 + 2.0 * data.roughness * wave / total);
                [r * angle.cos(), r * angle.sin()]
            })
            .collect();
        Self { coast }
    }

    /// The place on a bearing, clockwise from north, at a share of the way to the coast.
    pub fn place(&self, bearing_deg: f64, share: f64) -> Point {
        let angle = (90.0 - bearing_deg).to_radians().rem_euclid(TAU);
        let step = TAU / self.coast.len() as f64;
        let at = (angle / step) as usize;
        let within = angle / step - at as f64;
        let radius = |i: usize| {
            let [x, y] = self.coast[i % self.coast.len()];
            x.hypot(y)
        };
        let r = share * (radius(at) * (1.0 - within) + radius(at + 1) * within);
        [r * angle.cos(), r * angle.sin()]
    }

    fn edges(&self) -> impl Iterator<Item = (Point, Point)> {
        let n = self.coast.len();
        (0..n).map(move |i| (self.coast[i], self.coast[(i + 1) % n]))
    }

    pub fn is_land(&self, [x, y]: Point) -> bool {
        let crossed = self.edges().filter(|([x1, y1], [x2, y2])| {
            (*y1 > y) != (*y2 > y) && x < (x2 - x1) * (y - y1) / (y2 - y1) + x1
        });
        crossed.count() % 2 == 1
    }

    /// Whether the straight way between two places on land leaves it.
    pub fn crosses_sea(&self, a: Point, b: Point) -> bool {
        self.edges().any(|(c, d)| cross(a, b, c, d))
    }
}

/// Which side of the line from `a` to `b` the point `p` is on.
fn side(a: Point, b: Point, p: Point) -> f64 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}

fn cross(a: Point, b: Point, c: Point, d: Point) -> bool {
    (side(a, b, c) > 0.0) != (side(a, b, d) > 0.0) && (side(c, d, a) > 0.0) != (side(c, d, b) > 0.0)
}

pub fn distance(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Data;

    #[test]
    fn every_site_is_on_land_whatever_the_seed() {
        let data = Data::standard();
        for seed in 0..200 {
            let island = Island::new(&data.island, &mut Rng::new(seed));
            assert!(island.is_land([0.0, 0.0]));
            assert!(!island.is_land([80.0, 0.0]));
            for site in &data.sites {
                assert!(island.is_land(island.place(site.bearing_deg, site.from_centre)));
            }
        }
    }

    #[test]
    fn a_way_over_a_bay_crosses_the_sea() {
        // A square with a notch cut into its top.
        let coast = vec![
            [-4.0, -4.0],
            [4.0, -4.0],
            [4.0, 4.0],
            [1.0, 4.0],
            [0.0, -1.0],
            [-1.0, 4.0],
            [-4.0, 4.0],
        ];
        let island = Island { coast };
        assert!(island.crosses_sea([-3.0, 3.0], [3.0, 3.0]));
        assert!(!island.crosses_sea([-3.0, -2.0], [3.0, -2.0]));
        assert!(!island.is_land([0.0, 3.0]));
    }

    #[test]
    fn a_bearing_is_clockwise_from_north() {
        let island = Island::new(&Data::standard().island, &mut Rng::new(1));
        let [x, y] = island.place(90.0, 0.5);
        assert!(x > 0.0 && y.abs() < 1e-9);
    }
}
