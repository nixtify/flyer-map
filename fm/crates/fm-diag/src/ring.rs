use std::collections::VecDeque;

/// A buffer that keeps the newest `capacity` items. Old ones fall off the front; nothing grows without bound.
#[derive(Clone, Debug)]
pub struct Ring<T> {
    items: VecDeque<T>,
    capacity: usize,
    dropped: u64,
    pushed: u64,
}

impl<T> Ring<T> {
    pub fn new(capacity: usize) -> Ring<T> {
        Ring { items: VecDeque::with_capacity(capacity.min(1024)), capacity: capacity.max(1), dropped: 0, pushed: 0 }
    }
    pub fn push(&mut self, item: T) {
        if self.items.len() == self.capacity {
            self.items.pop_front();
            self.dropped += 1;
        }
        self.items.push_back(item);
        self.pushed += 1;
    }
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.items.iter()
    }
    /// How many items ever came in: hand it to [`Ring::since`] later.
    pub fn pushed(&self) -> u64 {
        self.pushed
    }
    /// Those that came in after the first `seen` ones and are still here.
    pub fn since(&self, seen: u64) -> impl Iterator<Item = &T> {
        let new = usize::try_from(self.pushed.saturating_sub(seen)).unwrap_or(usize::MAX);
        self.items.iter().skip(self.items.len().saturating_sub(new))
    }
    pub fn len(&self) -> usize {
        self.items.len()
    }
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
    /// How many items fell off the front so far: a report says "and N older ones".
    pub fn dropped(&self) -> u64 {
        self.dropped
    }
    pub fn clear(&mut self) {
        self.items.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_newest_and_counts_what_fell_off() {
        let mut r = Ring::new(3);
        for n in 1..=5 {
            r.push(n);
        }
        assert_eq!(r.iter().copied().collect::<Vec<_>>(), [3, 4, 5]);
        assert_eq!(r.dropped(), 2);
    }

    #[test]
    fn tells_what_is_new_also_after_some_fell_off_or_all_were_cleared() {
        let mut r = Ring::new(3);
        r.push(1);
        r.push(2);
        let seen = r.pushed();
        assert_eq!(r.since(seen).count(), 0);
        r.push(3);
        assert_eq!(r.since(seen).copied().collect::<Vec<_>>(), [3]);
        for n in 4..=9 {
            r.push(n);
        }
        assert_eq!(r.since(seen).copied().collect::<Vec<_>>(), [7, 8, 9]);
        let seen = r.pushed();
        r.clear();
        r.push(10);
        assert_eq!(r.since(seen).copied().collect::<Vec<_>>(), [10]);
    }
}
