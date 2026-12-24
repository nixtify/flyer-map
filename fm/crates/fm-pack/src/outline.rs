//! The outline of a building drawn as a relation: its outer ways, each a stretch of the wall in either direction, joined end to end.
use crate::plan::LngLat;

/// Twice the signed area of a closed ring, in square degrees: only to tell the larger ring from the smaller.
fn area(ring: &[LngLat]) -> f64 {
    let Some(&[x, y]) = ring.first() else { return 0.0 };
    ring.windows(2).map(|w| (w[0][0] - x) * (w[1][1] - y) - (w[1][0] - x) * (w[0][1] - y)).sum::<f64>().abs()
}

/// The largest closed ring the lines make (a building of several parts is tapped and drawn by its largest). `None` when none closes.
/// Lines meet where they share a node, so their ends are equal to the last digit.
pub fn outline(lines: &[Vec<LngLat>]) -> Option<Vec<LngLat>> {
    let mut open: Vec<&[LngLat]> = lines.iter().map(Vec::as_slice).filter(|l| l.len() >= 2).collect();
    let mut best: Option<Vec<LngLat>> = None;
    while !open.is_empty() {
        let mut ring = open.remove(0).to_vec();
        while ring.first() != ring.last() {
            let end = ring[ring.len() - 1];
            let Some(next) = open.iter().position(|l| l.first() == Some(&end) || l.last() == Some(&end)) else { break };
            let line = open.remove(next);
            if line.first() == Some(&end) {
                ring.extend(&line[1..]);
            } else {
                ring.extend(line.iter().rev().skip(1));
            }
        }
        if ring.len() >= 4 && ring.first() == ring.last() && best.as_ref().is_none_or(|b| area(&ring) > area(b)) {
            best = Some(ring);
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: LngLat = [0.0, 0.0];
    const B: LngLat = [2.0, 0.0];
    const C: LngLat = [2.0, 2.0];
    const D: LngLat = [0.0, 2.0];

    #[test]
    fn stretches_in_any_order_and_direction_make_one_ring() {
        assert_eq!(outline(&[vec![A, B], vec![A, D, C], vec![B, C]]), Some(vec![A, B, C, D, A]));
        assert_eq!(outline(&[vec![A, B, C, A]]), Some(vec![A, B, C, A]), "one closed way is the ring");
    }

    #[test]
    fn of_several_parts_the_largest_stands_for_the_building() {
        let small = vec![[5.0, 5.0], [5.5, 5.0], [5.5, 5.5], [5.0, 5.0]];
        assert_eq!(outline(&[small.clone(), vec![A, B, C, D, A]]), Some(vec![A, B, C, D, A]));
        assert_eq!(outline(&[vec![A, B, C, D, A], small]), Some(vec![A, B, C, D, A]));
    }

    #[test]
    fn what_does_not_close_is_no_outline() {
        assert_eq!(outline(&[vec![A, B], vec![C, D]]), None);
        assert_eq!(outline(&[]), None);
        assert_eq!(outline(&[vec![A, B], vec![B, A]]), None, "there and back encloses nothing");
    }
}
