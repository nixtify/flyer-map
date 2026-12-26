//! The addresses of the whole Aktion, ready to be searched with every key pressed (a city has 40 000). What the search does for an entry it
//! does here for each distinct word once: a city has a few thousand of them, streets and numbers. The addresses of a Gebiet are put in once,
//! when its map is there; each result is the one `search::find` would give.
use super::search::{fit, fold, natural, starts, total};
use fm_field::Field;
use std::collections::HashMap;

/// Every distinct word, by the number it stands under.
#[derive(Default)]
struct Words {
    numbers: HashMap<String, u32>,
    all: Vec<String>,
}

impl Words {
    fn number(&mut self, word: &str) -> u32 {
        if let Some(n) = self.numbers.get(word) {
            return *n;
        }
        let n = self.all.len() as u32;
        self.numbers.insert(word.into(), n);
        self.all.push(word.into());
        n
    }
}

/// A house as the search sees it: its words in `Section::words` from `from`, those of its address first.
struct Doc {
    house: u32,
    from: u32,
    address: u16,
}

/// The houses of one Gebiet, in the order of their addresses.
struct Section<K> {
    key: K,
    name: String,
    docs: Vec<Doc>,
    words: Vec<u32>,
}

/// A house found: the Gebiet it is in (`K`), its place in the houses of that Gebiet, and how well it fits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit<K> {
    pub key: K,
    pub house: u32,
    pub score: u32,
}

/// `K` names a Gebiet in the state its houses were read in: another key, and they are read again.
pub struct Addresses<K> {
    words: Words,
    sections: Vec<Section<K>>,
}

impl<K: Clone + PartialEq> Default for Addresses<K> {
    fn default() -> Self {
        Addresses { words: Words::default(), sections: Vec::new() }
    }
}

impl<K: Clone + PartialEq> Addresses<K> {
    /// Hold exactly these Gebiete, in this order: key, name, houses. Answers whether anything changed.
    pub fn hold<'a>(&mut self, gebiete: impl IntoIterator<Item = (K, &'a str, &'a Field)>) -> bool {
        let mut before: Vec<Option<Section<K>>> = std::mem::take(&mut self.sections).into_iter().map(Some).collect();
        let mut changed = false;
        for (at, (key, name, field)) in gebiete.into_iter().enumerate() {
            let same = |s: &Option<Section<K>>| s.as_ref().is_some_and(|s| s.key == key && s.name == name);
            // nearly always where it was
            let found = if before.get(at).is_some_and(same) { Some(at) } else { before.iter().position(same) };
            changed |= found != Some(at);
            let section = found.and_then(|i| before[i].take()).unwrap_or_else(|| self.read(key, name, field));
            self.sections.push(section);
        }
        let gone = before.iter().any(Option::is_some);
        if gone {
            self.drop_unused_words();
        }
        changed | gone
    }

    /// Keep the words of what is held only, under new numbers: each word costs a comparison with every query.
    fn drop_unused_words(&mut self) {
        let old = std::mem::take(&mut self.words);
        let mut number: Vec<Option<u32>> = vec![None; old.all.len()];
        for word in self.sections.iter_mut().flat_map(|s| s.words.iter_mut()) {
            let at = *word as usize;
            *word = *number[at].get_or_insert_with(|| self.words.number(&old.all[at]));
        }
    }

    fn read(&mut self, key: K, name: &str, field: &Field) -> Section<K> {
        let mut titles: Vec<(u32, String)> = field.houses.iter().enumerate().map(|(i, h)| (i as u32, field.address(h))).collect();
        titles.sort_by(|a, b| natural(&a.1, &b.1));
        let gebiet: Vec<u32> = fold(name).split_whitespace().map(|w| self.words.number(w)).collect();
        let mut section = Section { key, name: name.into(), docs: Vec::with_capacity(titles.len()), words: Vec::new() };
        for (house, title) in titles {
            let from = section.words.len() as u32;
            section.words.extend(fold(&title).split_whitespace().map(|w| self.words.number(w)));
            let address = (section.words.len() as u32 - from) as u16;
            section.words.extend(&gebiet);
            // the address shown names only the first few of a house; it is found by each
            for more in &field.houses[house as usize].more {
                let text = fold(&format!("{} {}", more.street.as_deref().unwrap_or_default(), more.number));
                section.words.extend(text.split_whitespace().map(|w| self.words.number(w)));
            }
            section.docs.push(Doc { house, from, address });
        }
        section
    }

    /// The houses that fit the query, the best first and at most `limit` of each Gebiet; those that cannot be among the best `limit` of all
    /// are left out.
    pub fn find(&self, query: &str, limit: usize) -> Vec<Hit<K>> {
        let query = fold(query);
        let query: Vec<&str> = query.split_whitespace().collect();
        if query.is_empty() || limit == 0 {
            return Vec::new();
        }
        let fits: Vec<Vec<u8>> = query.iter().map(|q| self.words.all.iter().map(|w| fit(q, w)).collect()).collect();
        let mut hits = Vec::new();
        for section in &self.sections {
            let mut best: Vec<(u32, u32)> = Vec::with_capacity(limit + 1);
            for (i, doc) in section.docs.iter().enumerate() {
                let to = section.docs.get(i + 1).map_or(section.words.len(), |next| next.from as usize);
                let words = &section.words[doc.from as usize..to];
                let Some(sum) = fits.iter().try_fold(0, |sum, fits| {
                    let best = words.iter().map(|w| fits[*w as usize]).max().unwrap_or(0);
                    (best > 0).then_some(sum + u32::from(best))
                }) else {
                    continue;
                };
                let address = words[..usize::from(doc.address)].iter().map(|w| self.words.all[*w as usize].as_str());
                let score = total(sum, starts(address, &query), super::search::Kind::Street);
                // after those that fit as well: the houses come in the order of their addresses
                let at = best.partition_point(|(s, _)| *s >= score);
                if at < limit {
                    best.insert(at, (score, doc.house));
                    best.truncate(limit);
                }
            }
            hits.extend(best.into_iter().map(|(score, house)| Hit { key: section.key.clone(), house, score }));
        }
        hits.sort_by_key(|h| std::cmp::Reverse(h.score));
        if let Some(least) = hits.get(limit - 1).map(|h| h.score) {
            hits.retain(|h| h.score >= least);
        }
        hits
    }
}

#[cfg(test)]
mod tests {
    use super::super::search::{find, Entry, Kind, Target};
    use super::*;
    use fm_domain::{GebietId, Key};
    use fm_field::{Address, House};

    const STREETS: [&str; 5] = ["Mühlenweg", "Am Markt", "Marktstraße", "Mühlenstraße", "Straße 12"];

    /// Houses like those of a town: streets that share words, numbers with letters, some with further addresses, some with none.
    fn town(seed: usize) -> Field {
        let house = |i: usize| {
            let n = i * 7 % 40 + seed;
            let more = |k: usize| Address { street: (k == 1).then(|| STREETS[(i + 1) % 5].into()), number: format!("{}", n + k) };
            House {
                key: Key::house(&format!("{seed}-{i}")),
                at: [0.0, 0.0],
                ring: Vec::new(),
                holes: Vec::new(),
                street: None,
                number: if i.is_multiple_of(9) { String::new() } else { format!("{n}{}", if i.is_multiple_of(5) { "a" } else { "" }) },
                addr: (!i.is_multiple_of(11)).then(|| STREETS[i % 5].into()),
                more: (0..if i.is_multiple_of(6) { 6 } else { 0 }).map(more).collect(),
            }
        };
        Field { streets: Vec::new(), houses: (0..120).map(house).collect() }
    }

    fn entries(gebiete: &[(u32, &str, Field)]) -> Vec<Entry> {
        let of = |(key, name, field): &(u32, &str, Field)| {
            let entry = |(i, h): (usize, &House)| {
                let more: Vec<String> = h.more.iter().map(|a| format!("{} {}", a.street.as_deref().unwrap_or_default(), a.number)).collect();
                let target = Target::House(GebietId::new(key.to_string()), Key::house(&i.to_string()));
                Entry::new(Kind::Street, field.address(h), *name, target).also(&more.join(" "))
            };
            field.houses.iter().enumerate().map(entry).collect::<Vec<_>>()
        };
        gebiete.iter().flat_map(of).collect()
    }

    #[test]
    fn it_finds_what_the_search_finds_in_the_same_order() {
        let gebiete = [(1, "Nordstadt", town(0)), (2, "Markt und Hafen", town(3)), (3, "Süd 12", town(9))];
        let mut addresses = Addresses::default();
        addresses.hold(gebiete.iter().map(|(k, n, f)| (*k, *n, f)));
        let entries = entries(&gebiete);
        let mut found = 0;
        for query in [
            "m",
            "muhl",
            "mühlenweg 1",
            "Mühlenweg 14",
            "markt",
            "markt 12",
            "am markt",
            "straße 12",
            "12",
            "5a",
            "nord muhlen",
            "mulhen",
            "marktstr 7 süd",
            "haus ohne",
            "xyz",
            " ",
            "45",
        ] {
            for limit in [1, 8, 50] {
                let slow: Vec<(String, String)> = find(&entries, query, Vec::new(), limit).iter().map(|e| (e.title.clone(), e.sub.clone())).collect();
                let mut fast: Vec<(u32, String, String)> = addresses
                    .find(query, limit)
                    .iter()
                    .map(|h| {
                        let (_, name, field) = &gebiete[h.key as usize - 1];
                        (h.score, field.address(&field.houses[h.house as usize]), name.to_string())
                    })
                    .collect();
                fast.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| natural(&a.1, &b.1)));
                fast.truncate(limit);
                assert_eq!(fast.into_iter().map(|(_, title, name)| (title, name)).collect::<Vec<_>>(), slow, "{query} {limit}");
                found += slow.len();
            }
        }
        assert!(found > 300, "the queries do find something ({found})");
    }

    #[test]
    fn a_gebiet_is_read_again_only_when_it_changed() {
        let (a, b) = (town(0), town(3));
        let mut addresses = Addresses::default();
        assert!(addresses.hold([(1, "Nord", &a), (2, "Süd", &b)]));
        assert!(!addresses.hold([(1, "Nord", &a), (2, "Süd", &b)]), "nothing new");
        assert!(addresses.hold([(1, "Norden", &a), (2, "Süd", &b)]), "renamed");
        assert!(addresses.find("norden", 1).len() == 1 && addresses.find("norden 2", 1)[0].key == 1);
        assert!(addresses.hold([(1, "Norden", &a), (4, "Süd", &a)]), "another map");
        assert!(addresses.find("süd", 200).iter().all(|h| h.key == 4));
        assert!(addresses.hold([(4, "Süd", &a)]), "one gone");
        assert!(addresses.find("norden", 1).is_empty());
        assert!(addresses.hold([]) && addresses.find("markt", 8).is_empty());
    }

    #[test]
    fn the_words_of_a_gebiet_go_with_it() {
        let (a, b) = (town(0), town(3));
        let mut addresses = Addresses::default();
        addresses.hold([(1, "Nord", &a), (2, "Hafen", &b)]);
        let mut only = Addresses::default();
        only.hold([(2, "Hafen", &b)]);
        assert!(addresses.words.all.len() > only.words.all.len(), "the first has words of its own");
        addresses.hold([(2, "Hafen", &b)]);
        let sorted = |a: &Addresses<i32>| {
            let mut words = a.words.all.clone();
            words.sort();
            words
        };
        assert_eq!(sorted(&addresses), sorted(&only));
        for query in ["hafen", "markt 12", "mühlenweg", "nord"] {
            assert_eq!(addresses.find(query, 8), only.find(query, 8), "{query}");
        }
        addresses.hold([(2, "Kai", &b)]);
        assert!(!addresses.words.all.iter().any(|w| w == "hafen"), "renamed: the old name is gone");
        addresses.hold([]);
        assert!(addresses.words.all.is_empty() && addresses.words.numbers.is_empty());
    }
}
