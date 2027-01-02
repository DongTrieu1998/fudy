//! The outline of a paper, as the page drew it. Pure geometry, so it can be unit
//! tested without a screen.
//!
//! Coordinates are physical pixels relative to the top left corner of a window.

/// A closed outline.
#[derive(Debug, Clone)]
pub struct Polygon(Vec<(f64, f64)>);

impl Polygon {
    /// From CSS pixels, `ratio` being how many physical pixels one of those is.
    /// Non-finite coordinates or a non-positive/non-finite ratio produce an empty outline.
    pub fn new(points: &[(f64, f64)], ratio: f64) -> Self {
        if !ratio.is_finite() || ratio <= 0.0 {
            return Self(Vec::new());
        }
        let scaled: Vec<(f64, f64)> = points.iter().map(|(x, y)| (x * ratio, y * ratio)).collect();
        if scaled.iter().any(|(x, y)| !x.is_finite() || !y.is_finite()) {
            return Self(Vec::new());
        }
        Self(scaled)
    }

    /// Where the outline crosses the horizontal line at `y`, left to right.
    fn crossings(&self, y: f64) -> Vec<f64> {
        let next = self.0.iter().cycle().skip(1);
        let mut xs: Vec<f64> = self
            .0
            .iter()
            .zip(next)
            .filter(|((_, ay), (_, by))| (*ay > y) != (*by > y))
            .map(|((ax, ay), (bx, by))| ax + (y - ay) / (by - ay) * (bx - ax))
            .collect();
        xs.sort_by(f64::total_cmp);
        xs
    }

    pub fn contains(&self, (x, y): (f64, f64)) -> bool {
        if self.0.len() < 3 {
            return false;
        }
        self.crossings(y).iter().filter(|cross| **cross > x).count() % 2 == 1
    }
}

/// Is the pointer, in screen pixels, on a paper of the window whose top left
/// corner is at `origin`? A pixel counts when its centre is inside.
pub fn is_on_paper(papers: &[Polygon], pointer: (i32, i32), origin: (i32, i32)) -> bool {
    let centre = (
        f64::from(pointer.0 - origin.0) + 0.5,
        f64::from(pointer.1 - origin.1) + 0.5,
    );
    papers.iter().any(|paper| paper.contains(centre))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 240 by 200 paper at 10, 4 with its bottom right corner cut.
    const PAPER: [(f64, f64); 7] = [
        (10.0, 4.0),
        (250.0, 4.0),
        (250.0, 84.0),
        (249.0, 182.0),
        (241.0, 195.0),
        (130.0, 204.0),
        (10.0, 204.0),
    ];

    /// Screen pixel of a point given in CSS pixels of the window.
    fn pixel(origin: (i32, i32), (x, y): (f64, f64), ratio: f64) -> (i32, i32) {
        (origin.0 + (x * ratio) as i32, origin.1 + (y * ratio) as i32)
    }

    /// F-NOTE-01/A4: hit testing matches the paper outline at 100%, 150%, 200% and on negative
    /// monitor origins.
    #[test]
    fn only_the_paper_is_hit_at_every_scale_and_on_negative_coordinates() {
        for ratio in [1.0, 1.5, 2.0] {
            for origin in [(0, 0), (-2560, -300), (1920, -1080)] {
                let papers = [Polygon::new(&PAPER, ratio)];
                let hit = |point| is_on_paper(&papers, pixel(origin, point, ratio), origin);
                for inside in [(130.0, 104.0), (11.0, 5.0), (248.0, 6.0), (130.0, 200.0)] {
                    assert!(hit(inside), "{inside:?} at {ratio} from {origin:?}");
                }
                // Margins, the shadow below and to the right, and the cut corner.
                for outside in [
                    (5.0, 104.0),
                    (130.0, 1.0),
                    (130.0, 212.0),
                    (258.0, 130.0),
                    (247.0, 201.0),
                ] {
                    assert!(!hit(outside), "{outside:?} at {ratio} from {origin:?}");
                }
            }
        }
    }

    /// F-NOTE-01/A4: an empty outline never catches clicks.
    #[test]
    fn an_empty_outline_is_never_hit() {
        let papers = [Polygon::new(&[], 1.0)];
        assert!(!is_on_paper(&papers, (0, 0), (0, 0)));
        // A window whose page has not sent anything yet.
        assert!(!is_on_paper(&[], (0, 0), (0, 0)));
    }

    /// F-NOTE-01/A4: non-finite coordinates or ratio collapse to an empty outline instead of
    /// poisoning hit testing.
    #[test]
    fn non_finite_coordinates_or_ratio_produce_an_empty_outline() {
        for ratio in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.0, -1.0] {
            let polygon = Polygon::new(&PAPER, ratio);
            assert!(!is_on_paper(&[polygon], (130, 104), (0, 0)), "{ratio}");
        }
        let bad_points = [
            [(f64::NAN, 0.0), (100.0, 0.0), (100.0, 100.0)],
            [(0.0, f64::INFINITY), (100.0, 0.0), (100.0, 100.0)],
            [(0.0, f64::NEG_INFINITY), (100.0, 0.0), (100.0, 100.0)],
            [(f64::MAX, 0.0), (100.0, 0.0), (100.0, 100.0)],
        ];
        for points in bad_points {
            let polygon = Polygon::new(&points, 2.0);
            assert!(!is_on_paper(&[polygon], (50, 50), (0, 0)));
        }
    }
}
