//! Two tabs of one browser: two phones that share a disk. What one writes the other hears of later; what they say to each other travels, too; and
//! a tab that is out of sight can be frozen, with everything it still wanted to do.
use crate::{Phone, Sim};
use fm_client::{Errand, Errands, StoredOutbox};
use fm_domain::{BlattId, Key};
use std::collections::VecDeque;

pub(crate) struct Tab {
    /// The other tab.
    other: usize,
    errands: Errands,
    /// What the browser tells this tab about the disk, on its way here: the outbox was stored; a note was left, or taken.
    stored: VecDeque<StoredOutbox>,
    heard: VecDeque<Heard>,
    frozen: bool,
    /// The other one took the lead, and this one has not looked since.
    relieved: bool,
}

type Note = (String, u64);

enum Heard {
    Left(Note),
    Taken(Note),
}

impl Phone {
    pub(crate) fn frozen(&self) -> bool {
        self.tabs.as_ref().is_some_and(|t| t.frozen)
    }

    pub(crate) fn nothing_between_tabs(&self) -> bool {
        self.tabs.as_ref().is_none_or(|t| t.stored.is_empty() && t.heard.is_empty() && !t.frozen) && self.disk_notes.is_empty()
    }
}

impl Sim {
    /// `q` is not a phone of its own but another tab on phone `p`, opened after it.
    pub fn share(&mut self, p: usize, q: usize) {
        let tab = |other| Tab { other, errands: Errands::default(), stored: VecDeque::new(), heard: VecDeque::new(), frozen: false, relieved: false };
        self.phones[p].tabs = Some(tab(q));
        self.phones[q].tabs = Some(tab(p));
        self.phones[q].skew = self.phones[p].skew;
        let now = self.clock(q);
        let stored = self.phones[p].disk_out.clone();
        self.phones[q].device.step_back(stored.clone(), stored, now);
    }

    /// Does this tab lead, whether or not it heard that it no longer does?
    pub(crate) fn leads(&self, p: usize) -> bool {
        self.phones[p].device.leads() && !self.phones[p].tabs.as_ref().is_some_and(|tab| tab.relieved)
    }

    fn tab(&mut self, p: usize) -> &mut Tab {
        self.phones[p].tabs.as_mut().expect("a tab")
    }

    /// The tabs of the browser `p` is in.
    pub(crate) fn browser(&mut self, p: usize) -> impl Iterator<Item = &mut Phone> {
        let other = self.phones[p].tabs.as_ref().map(|t| t.other);
        self.phones.iter_mut().enumerate().filter(move |(i, _)| *i == p || Some(*i) == other).map(|(_, phone)| phone)
    }

    /// The person saw these marks take effect. Of two they made on one house in two tabs only the later one is to stand.
    pub(crate) fn stands(&mut self, p: usize, marked: &[(BlattId, Key)]) {
        for at in marked {
            let latest = self.browser(p).filter_map(|phone| Some(phone.made.get(at)?.0.clone())).max();
            for phone in self.browser(p).filter(|phone| phone.made.get(at).is_some_and(|(op, _)| Some(op) != latest.as_ref())) {
                phone.made.remove(at);
            }
        }
    }

    /// The device said that its outbox changed: whoever leads stores it, whoever follows hands on what is new in it.
    pub(crate) fn save_outbox(&mut self, p: usize) {
        if !self.phones[p].device.leads() {
            return self.errand(p, |errands, device, now| errands.hand_over(device, now));
        }
        assert!(self.leads(p), "a tab that was relieved stores nothing any more");
        let out = self.phones[p].to_keep();
        self.browser(p).for_each(|phone| phone.disk_out = out.clone());
        if let Some(other) = self.phones[p].tabs.as_ref().map(|t| t.other) {
            self.tab(other).stored.push_back(out);
        }
    }

    fn errand(&mut self, p: usize, what: impl FnOnce(&mut Errands, &fm_client::Device, u64) -> Option<Errand>) {
        let now = self.clock(p);
        let phone = &mut self.phones[p];
        let Some(tab) = phone.tabs.as_mut() else { return };
        let other = tab.other;
        match what(&mut tab.errands, &phone.device, now) {
            Some(Errand::Leave(n, note)) => {
                let id = (phone.name.clone(), n);
                self.browser(p).for_each(|phone| {
                    phone.disk_notes.insert(id.clone(), (*note).clone());
                });
                self.tab(other).heard.push_back(Heard::Left(id));
            }
            Some(Errand::Relieve) => {
                self.count("leaders relieved");
                self.lead(p);
            }
            None => {}
        }
    }

    /// The lock goes to this tab. The other one hears of it when it runs next ([`Sim::look_who_leads`]).
    fn lead(&mut self, p: usize) {
        self.look_who_leads(p);
        let now = self.clock(p);
        let other = self.tab(p).other;
        if self.phones[other].device.leads() {
            self.tab(other).relieved = true;
        }
        let stored = self.phones[p].disk_out.clone();
        let dos = self.phones[p].device.lead(stored, now);
        self.perform(p, dos);
        for id in self.phones[p].disk_notes.keys().cloned().collect::<Vec<_>>() {
            self.take_note(p, &id);
        }
    }

    /// Before a tab does anything it looks whether it still leads, and whether its note was taken. What it last stored is what the other one took over.
    pub(crate) fn look_who_leads(&mut self, p: usize) {
        let now = self.clock(p);
        let phone = &mut self.phones[p];
        let Some(tab) = phone.tabs.as_mut() else { return };
        tab.errands.catch_up(&mut phone.device, |n| phone.disk_notes.contains_key(&(phone.name.clone(), n)));
        if !std::mem::take(&mut tab.relieved) {
            return;
        }
        let kept = phone.device.outbox().clone();
        phone.device.step_back(kept, phone.disk_out.clone(), now);
        self.count("tabs that heard late");
    }

    /// The leader takes a note, unless it is gone already.
    fn take_note(&mut self, p: usize, id: &Note) {
        let now = self.clock(p);
        let Some(note) = self.phones[p].disk_notes.get(id).cloned() else { return };
        let dos = self.phones[p].device.take(&note, now);
        self.perform(p, dos);
        self.browser(p).for_each(|phone| {
            phone.disk_notes.remove(id);
        });
        let other = self.tab(p).other;
        self.tab(other).heard.push_back(Heard::Taken(id.clone()));
        self.count("notes taken");
    }

    /// The tab was killed and opened again. If it led, the other one leads now.
    pub(crate) fn reopened(&mut self, p: usize) {
        let Some(tab) = self.phones[p].tabs.as_mut() else { return };
        let other = tab.other;
        // (a new device leads until it is told otherwise)
        (tab.errands, tab.frozen, tab.relieved) = (Errands::default(), false, false);
        tab.stored.clear();
        tab.heard.clear();
        if !self.leads(other) {
            self.tab(other).frozen = false;
            self.lead(other);
        } else {
            let now = self.clock(p);
            let stored = self.phones[p].disk_out.clone();
            let phone = &mut self.phones[p];
            phone.device.step_back(stored.clone(), stored, now);
            phone.disk_notes.values().for_each(|note| phone.device.heed(note));
        }
        self.count("tabs reopened");
    }

    fn hear(&mut self, p: usize) {
        let now = self.clock(p);
        if let Some(stored) = self.tab(p).stored.pop_front() {
            self.phones[p].device.mirror(stored, now);
        }
        match self.tab(p).heard.pop_front() {
            Some(Heard::Left(id)) if self.phones[p].device.leads() => self.take_note(p, &id),
            Some(Heard::Taken((of, n))) if of == self.phones[p].name => {
                let phone = &mut self.phones[p];
                phone.tabs.as_mut().expect("a tab").errands.taken(&mut phone.device, n);
            }
            _ => {}
        }
    }

    /// Something between the tabs, in place of a step of the phone? A frozen tab does nothing at all.
    pub(crate) fn tab_step(&mut self, p: usize) -> bool {
        if self.tab(p).frozen {
            if self.rng.chance(3) {
                self.tab(p).frozen = false;
            }
            return true;
        }
        self.look_who_leads(p);
        match self.rng.below(100) {
            0..=24 => self.hear(p),
            25..=44 => {
                // (the one that leads went into the background)
                let away = self.rng.chance(20);
                self.errand(p, |errands, device, now| errands.tick(device, true, away, now));
            }
            45 => {
                // (the browser freezes what nobody looks at, never both)
                let other = self.tab(p).other;
                self.tab(p).frozen = !self.tab(other).frozen;
                self.count("tabs frozen");
            }
            _ => return false,
        }
        true
    }

    pub(crate) fn settle_tabs(&mut self, p: usize) {
        if self.phones[p].tabs.is_none() {
            return;
        }
        self.tab(p).frozen = false;
        self.look_who_leads(p);
        while !(self.tab(p).stored.is_empty() && self.tab(p).heard.is_empty()) {
            self.hear(p);
        }
        self.errand(p, |errands, device, now| errands.tick(device, true, false, now));
    }
}
