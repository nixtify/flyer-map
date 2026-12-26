//! How far a Gebiet is.
use fm_domain::{BlattId, Status, Tally, World};

/// `part` of `whole` in percent, rounded down so that "100" is only said when it is all; nothing of nothing is 0.
fn percent(part: u32, whole: u32) -> u32 {
    if whole == 0 {
        return 0;
    }
    (u64::from(part.min(whole)) * 100 / u64::from(whole)) as u32
}

/// How far a Gebiet, or several together, are in one task.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    pub houses: u32,
    pub done: u32,
    pub later: u32,
    pub nope: u32,
}

impl Progress {
    /// By the marks alone. What is shown is [`stand`].
    pub(crate) fn of(tally: &Tally, houses: u32) -> Progress {
        let at = |s: Status| tally.houses[s.index()];
        Progress { houses, done: at(Status::Completed), later: at(Status::Later), nope: at(Status::NotDeliverable) }
    }
    /// Done or not deliverable: nothing more to do there.
    pub fn settled(&self) -> u32 {
        self.done + self.nope
    }
    pub fn percent(&self) -> u32 {
        percent(self.settled(), self.houses)
    }
    /// The same Gebiet when somebody said of the whole that it is done ([`fm_domain::Fertig`]): what nobody marked counts as done by that word.
    fn as_a_whole(self) -> Progress {
        Progress { done: self.houses.saturating_sub(self.nope).max(self.done), later: 0, ..self }
    }
    pub fn open(&self) -> u32 {
        self.houses.saturating_sub(self.done + self.later + self.nope)
    }
}

/// How far one sheet is, the one rule for every place that says it: as `tally` counts the marks, and all of it once somebody said of the whole that
/// it is done. Without a number of houses that word has nothing to count.
pub fn stand(world: &World, blatt: &BlattId, tally: &Tally, houses: u32) -> Progress {
    let marked = Progress::of(tally, houses);
    if houses > 0 && world.fertig.contains_key(blatt) {
        marked.as_a_whole()
    } else {
        marked
    }
}

impl std::ops::Add for Progress {
    type Output = Progress;
    fn add(self, more: Progress) -> Progress {
        Progress { houses: self.houses + more.houses, done: self.done + more.done, later: self.later + more.later, nope: self.nope + more.nope }
    }
}

/// Each part of `whole` in whole percent, so that together they are exactly what [`percent`] says of their sum: rounded down, and what is then
/// missing goes to those that lost most by it (of equals to the first).
pub(crate) fn shares(parts: &[u32], whole: u32) -> Vec<u32> {
    let sum: u32 = parts.iter().sum();
    // more houses settled than the map knows of (it was drawn smaller since): then they are all there is
    let whole = u64::from(whole.max(if whole == 0 { 0 } else { sum }));
    if whole == 0 {
        return vec![0; parts.len()];
    }
    let mut shares: Vec<u32> = parts.iter().map(|p| (u64::from(*p) * 100 / whole) as u32).collect();
    let missing = (u64::from(sum) * 100 / whole) as u32 - shares.iter().sum::<u32>();
    let mut by_loss: Vec<usize> = (0..parts.len()).collect();
    by_loss.sort_by_key(|i| std::cmp::Reverse(u64::from(parts[*i]) * 100 % whole));
    by_loss.into_iter().take(missing as usize).for_each(|i| shares[i] += 1);
    shares
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_counts_what_is_settled() {
        let mut t = Tally::default();
        t.houses[Status::Completed.index()] = 6;
        t.houses[Status::NotDeliverable.index()] = 2;
        t.houses[Status::Later.index()] = 1;
        let p = Progress::of(&t, 10);
        assert_eq!((p.settled(), p.percent(), p.open()), (8, 80, 1));
        assert_eq!(Progress::of(&t, 0).percent(), 0);
    }

    #[test]
    fn a_sheet_said_to_be_done_as_a_whole_stands_at_all_of_it() {
        let blatt = BlattId::own(&fm_domain::GebietId::new("g"));
        let mut t = Tally::default();
        t.houses[Status::Completed.index()] = 3;
        t.houses[Status::Later.index()] = 2;
        t.houses[Status::NotDeliverable.index()] = 1;
        let mut world = World::default();
        assert_eq!(stand(&world, &blatt, &t, 10), Progress::of(&t, 10));
        world.fertig.insert(blatt.clone(), fm_domain::Fertig { at: 1, laeufe: Vec::new(), geschaetzt: 0 });
        assert_eq!(stand(&world, &blatt, &t, 10), Progress { houses: 10, done: 9, later: 0, nope: 1 });
        assert_eq!(stand(&world, &blatt, &t, 0), Progress::of(&t, 0), "no number of houses: the marks as they are");
    }

    #[test]
    fn percent_says_100_only_when_it_is_all() {
        assert_eq!([percent(0, 0), percent(1, 3), percent(199, 200), percent(200, 200), percent(5, 3)], [0, 33, 99, 100, 100]);
    }

    #[test]
    fn shares_add_up_to_the_whole() {
        assert_eq!(shares(&[1, 1, 1], 3), [34, 33, 33]);
        assert_eq!(shares(&[10, 13, 5], 100), [10, 13, 5]);
        // 1.9 + 1.9 + 0.2 of a hundred are 4: the two that lost 0.9 get it back
        assert_eq!(shares(&[2, 19, 19], 1000), [0, 2, 2]);
        assert_eq!(shares(&[6, 6], 10), [50, 50], "more than the map knows");
        assert_eq!(shares(&[6, 6], 0), [0, 0], "no map yet");
        assert_eq!(shares(&[], 10), [0; 0]);
        for whole in 1..60 {
            for (a, b, c) in [(0, 1, 2), (7, 7, 7), (20, 3, 11), (1, 0, 58)] {
                assert_eq!(shares(&[a, b, c], whole).iter().sum::<u32>(), percent(a + b + c, whole), "{a} {b} {c} of {whole}");
            }
        }
    }
}
