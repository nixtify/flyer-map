//! Cutting what is drawn to a tile and a little around it. The map holds a place in a tile in sixteen bits: a long building in a small tile
//! would reach over their end and come out bent.

/// A place in the units of a tile.
pub type Point = [i32; 2];

/// Both ends included, the same for both directions.
#[derive(Clone, Copy)]
pub struct Frame {
    pub min: i32,
    pub max: i32,
}

/// Where the line from `a` to `b` has `v` in direction `i`. (`a` and `b` lie on different sides of it.)
fn crossing(a: Point, b: Point, i: usize, v: i32) -> Point {
    let [a64, b64] = [a, b].map(|p| p.map(i64::from));
    let way = (b64[i] - a64[i]).signum();
    let (part, whole) = ((i64::from(v) - a64[i]) * way, (b64[i] - a64[i]) * way);
    let j = 1 - i;
    let mut out = [v; 2];
    out[j] = (a64[j] + ((b64[j] - a64[j]) * part + whole / 2).div_euclid(whole)) as i32;
    out
}

impl Frame {
    pub fn holds(self, p: Point) -> bool {
        p.iter().all(|v| (self.min..=self.max).contains(v))
    }

    /// The four edges: direction, place, and which side of it is inside.
    fn edges(self) -> [(usize, i32, bool); 4] {
        [(0, self.min, true), (0, self.max, false), (1, self.min, true), (1, self.max, false)]
    }

    /// An outline (open: the first point is not repeated), cut edge by edge. Where it leaves and comes back it runs along the frame.
    pub fn ring(self, ring: &[Point]) -> Vec<Point> {
        let mut ring = ring.to_vec();
        for (i, v, above) in self.edges() {
            let inside = |p: Point| if above { p[i] >= v } else { p[i] <= v };
            let mut cut = Vec::with_capacity(ring.len() + 4);
            for (n, &p) in ring.iter().enumerate() {
                let before = ring[(n + ring.len() - 1) % ring.len()];
                if inside(before) != inside(p) {
                    cut.push(crossing(before, p, i, v));
                }
                if inside(p) {
                    cut.push(p);
                }
            }
            ring = cut;
        }
        ring
    }

    /// The parts of a line that lie inside.
    pub fn line(self, line: &[Point]) -> Vec<Vec<Point>> {
        let mut parts: Vec<Vec<Point>> = Vec::new();
        let mut goes_on = false;
        for ends in line.windows(2) {
            let (mut a, mut b) = (ends[0], ends[1]);
            let mut there = true;
            for (i, v, above) in self.edges() {
                let inside = |p: Point| if above { p[i] >= v } else { p[i] <= v };
                match (inside(a), inside(b)) {
                    (true, true) => {}
                    (false, false) => there = false,
                    (true, false) => b = crossing(a, b, i, v),
                    (false, true) => a = crossing(a, b, i, v),
                }
                if !there {
                    break;
                }
            }
            if there {
                match parts.last_mut().filter(|_| goes_on) {
                    Some(part) => part.push(b),
                    None => parts.push(vec![a, b]),
                }
            }
            goes_on = there && b == ends[1];
        }
        parts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: Frame = Frame { min: -10, max: 110 };

    #[test]
    fn an_outline_is_cut_where_it_crosses_the_frame() {
        assert_eq!(FRAME.ring(&[[50, 50], [5000, 50], [5000, 60], [50, 60]]), [[50, 50], [110, 50], [110, 60], [50, 60]]);
        assert_eq!(FRAME.ring(&[[-900, -900], [900, -900], [900, 900], [-900, 900]]).len(), 4, "all around the tile: the whole frame");
        assert!(FRAME.ring(&[[200, 0], [300, 0], [300, 90]]).is_empty());
        // the edge keeps its slope: at a tenth of the way it has a tenth of the rise
        assert!(FRAME.ring(&[[10, 10], [1010, 1000], [0, 1000]]).contains(&[110, 109]));
    }

    #[test]
    fn a_line_that_leaves_and_comes_back_is_two() {
        assert_eq!(
            FRAME.line(&[[0, 0], [50, 0], [50, 500], [60, 500], [60, 0], [60, 20]]),
            [vec![[0, 0], [50, 0], [50, 110]], vec![[60, 110], [60, 0], [60, 20]]]
        );
        assert_eq!(FRAME.line(&[[-1000, 50], [1000, 50]]), [vec![[-10, 50], [110, 50]]]);
        assert!(FRAME.line(&[[-1000, 0], [0, 1200]]).is_empty(), "past a corner");
    }
}
