//! The outline of a paper, as the page drew it. Pure geometry, so it can be unit
//! tested without a screen.
//!
//! Coordinates are physical pixels relative to the top left corner of a window.

// Each system uses only part of this, and macOS none of it.
#![cfg_attr(not(test), allow(dead_code))]

/// A closed outline.
#[derive(Debug)]
pub struct Polygon(Vec<(f64, f64)>);

/// `x`, `y`, `width`, `height`.
pub type Rect = (i32, i32, i32, i32);

impl Polygon {
    /// From CSS pixels, `ratio` being how many physical pixels one of those is.
    pub fn new(points: &[(f64, f64)], ratio: f64) -> Self {
        Self(points.iter().map(|(x, y)| (x * ratio, y * ratio)).collect())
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

/// The papers as rectangles, for systems that take a region. `unit` is how many
/// physical pixels one unit of the region is.
pub fn rects(papers: &[Polygon], unit: f64) -> Vec<Rect> {
    let mut rects: Vec<Rect> = Vec::new();
    for paper in papers {
        let rows = paper.0.iter().map(|(_, y)| y / unit);
        let first = rows.clone().fold(f64::MAX, f64::min).floor() as i32;
        let last = rows.fold(f64::MIN, f64::max).ceil() as i32;
        for row in first..last {
            let edge = |x: f64| (x / unit - 0.5).ceil() as i32;
            for span in paper
                .crossings((f64::from(row) + 0.5) * unit)
                .as_chunks::<2>()
                .0
            {
                let (x, width) = (edge(span[0]), edge(span[1]) - edge(span[0]));
                match rects.last_mut() {
                    // The straight part of a paper becomes one tall rectangle.
                    Some(r) if r.0 == x && r.2 == width && r.1 + r.3 == row => r.3 += 1,
                    _ if width > 0 => rects.push((x, row, width, 1)),
                    _ => {}
                }
            }
        }
    }
    rects
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 240 by 200 paper at 10, 4 with its bottom right corner cut, roughly as
    /// `scene.js` draws it.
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

    #[test]
    fn rectangles_cover_the_same_pixels_as_the_outline() {
        for (ratio, unit) in [(1.0, 1.0), (1.5, 1.0), (2.0, 2.0), (3.0, 2.0)] {
            let papers = [Polygon::new(&PAPER, ratio)];
            let rects = rects(&papers, unit);
            for x in 0..(270.0 * ratio / unit) as i32 {
                for y in 0..(230.0 * ratio / unit) as i32 {
                    let covered = rects
                        .iter()
                        .any(|r| x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3);
                    let centre = ((f64::from(x) + 0.5) * unit, (f64::from(y) + 0.5) * unit);
                    assert_eq!(covered, papers[0].contains(centre), "{x} {y} at {ratio}");
                }
            }
        }
    }

    #[test]
    fn an_empty_outline_is_never_hit() {
        let papers = [Polygon::new(&[], 1.0)];
        assert!(!is_on_paper(&papers, (0, 0), (0, 0)));
        assert!(rects(&papers, 1.0).is_empty());
        // A window whose page has not sent anything yet.
        assert!(!is_on_paper(&[], (0, 0), (0, 0)));
        assert!(rects(&[], 1.0).is_empty());
    }
}
