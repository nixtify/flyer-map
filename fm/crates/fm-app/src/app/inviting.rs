//! What a person is inviting to (FEATURES.md P5): the choice and the links made for it so far. It lives beside the places (`ui.inviting`),
//! because its QR code is a place of its own (`Place::InviteQr`) and the way back from there leads to the same choice.
use super::state::{Place, Ui};
use crate::{
    core::Core,
    model::einladen::{places, start_at, Link, Target, Who, HOLDS},
};
use fm_domain::LaufId;
use fm_protocol::Invite;
use fm_rights::{Role, Scope};
use leptos::prelude::*;

/// Every role and place the person may invite to. What is offered; the directory decides.
pub fn targets(core: Core) -> Vec<Target> {
    core.peek(|i| {
        let frame = i.device.aktion();
        let (org, aktion) = (&frame.org, &frame.aktion);
        let whole = (Scope::Aktion { org: org.clone(), aktion: aktion.clone() }, None);
        let gruppen = i.device.world().gruppen.values().filter(|h| !h.deleted).map(|h| {
            let scope = Scope::Gruppe { org: org.clone(), aktion: aktion.clone(), gruppe: h.value.id.clone() };
            (scope, Some(h.value.name.clone()))
        });
        let (access, now) = (&i.device.me().access, crate::core::now());
        let roles = [Role::Admin, Role::Lead, Role::Member, Role::Helper, Role::Viewer];
        std::iter::once(whole)
            .chain(gruppen)
            .flat_map(|(scope, name)| roles.map(|role| (role, scope.clone(), name.clone())))
            .filter_map(|(role, scope, name)| Target::new(access, now, role, scope, name))
            .collect()
    })
    .unwrap_or_default()
}

/// What is done with an invitation once there is one.
pub type Then = Box<dyn FnOnce(Invite)>;

#[derive(Clone, Copy)]
pub struct Inviting {
    targets: RwSignal<Vec<Target>>,
    pub who: RwSignal<Who>,
    /// The number of the place in [`Inviting::there`], and the one the person tapped, whoever it was for.
    pub place: RwSignal<usize>,
    tapped: StoredValue<Option<Scope>>,
    pub days: RwSignal<u32>,
    /// The links made so far: who goes back to a choice hands on the same one.
    made: RwSignal<Vec<(Link, Invite)>>,
    pub busy: RwSignal<bool>,
    /// The link into the Lauf it was last made for (`beitreten::lauf`). It lasts as long as a page of a Lauf is open or lies on
    /// the way back.
    pub lauf: RwSignal<Option<(LaufId, Invite)>>,
    /// Counts the times it was over: an answer for an earlier time does nothing any more.
    round: StoredValue<u32>,
}

impl Default for Inviting {
    fn default() -> Inviting {
        Inviting {
            targets: RwSignal::new(Vec::new()),
            who: RwSignal::new(Who::Members),
            place: RwSignal::new(0),
            tapped: StoredValue::new(None),
            days: RwSignal::new(HOLDS),
            made: RwSignal::new(Vec::new()),
            busy: RwSignal::new(false),
            lauf: RwSignal::new(None),
            round: StoredValue::new(0),
        }
    }
}

fn is_inviting(place: &Place) -> bool {
    matches!(place, Place::Invite | Place::InviteQr)
}

/// The choice and its links last as long as one of the two screens is open or lies on the way back (beside the map something else can be
/// opened over it). The same holds for the link on the page of a Lauf.
pub fn watch(ui: Ui) {
    let within = move |is: fn(&Place) -> bool| ui.place.with(|p| p.as_ref().is_some_and(is)) || ui.trail.with(|t| t.iter().any(is));
    Effect::new(move |_| {
        if !within(is_inviting) {
            ui.inviting.clear();
        }
    });
    Effect::new(move |_| {
        if !within(|p| matches!(p, Place::Lauf(_))) {
            ui.inviting.lauf.set(None);
        }
    });
}

impl Inviting {
    /// Its screen opens: from the start, or where the person was when they come back from the QR code.
    pub fn open(self, core: Core) {
        if self.targets.with_untracked(Vec::is_empty) {
            self.targets.set(targets(core));
            if let Some(first) = self.whom().first() {
                self.choose_who(*first);
            }
        }
    }

    /// The person leaves the Aktion: nothing of theirs stays for whoever comes next on this device.
    pub fn over(self) {
        self.clear();
        self.lauf.set(None);
    }

    fn clear(self) {
        self.targets.set(Vec::new());
        self.tapped.set_value(None);
        self.days.set(HOLDS);
        self.made.set(Vec::new());
        self.busy.set(false);
        self.round.update_value(|n| *n += 1);
    }

    /// Whom the person may invite.
    pub fn whom(self) -> Vec<Who> {
        self.targets.with(|all| Who::ALL.into_iter().filter(|w| all.iter().any(|t| t.who == *w)).collect())
    }

    /// Is there a place to choose, for whomever? Then the places always show, so that nothing moves under the finger with another tile.
    pub fn has_places(self) -> bool {
        self.targets.with(|all| Who::ALL.into_iter().any(|w| places(all, w).len() > 1))
    }

    /// The places for whom is chosen.
    pub fn there(self) -> Vec<Target> {
        self.targets.with(|all| places(all, self.who.get()))
    }

    pub fn target(self) -> Option<Target> {
        self.there().into_iter().nth(self.place.get())
    }

    fn link(self) -> Option<Link> {
        self.target().map(|t| t.link(self.days.get()))
    }

    /// Everybody who collects comes by this link: how long it holds is not chosen here.
    pub fn is_abhollink(self) -> bool {
        self.link() == Some(Link::Abholen)
    }

    /// The link lets one person in only.
    pub fn for_one(self) -> bool {
        matches!(self.link(), Some(Link::Own(o)) if o.max_uses == 1)
    }

    /// The invitation for what is chosen, if there is one already.
    pub fn ready(self) -> Option<Invite> {
        let now = self.link()?;
        self.made.with(|all| all.iter().find(|(o, _)| *o == now).map(|(_, invite)| invite.clone()))
    }

    /// The invitation was withdrawn or holds for another time now: its link is no longer the one for the choice.
    pub fn forget(self, id: &str) {
        self.made.update(|all| all.retain(|(_, invite)| invite.id != id));
        if self.lauf.with_untracked(|l| l.as_ref().is_some_and(|(_, invite)| invite.id == id)) {
            self.lauf.set(None);
        }
    }

    pub fn choose_who(self, who: Who) {
        self.who.set(who);
        self.place.set(untrack(|| self.tapped.with_value(|was| start_at(&self.there(), was.as_ref()))));
    }

    pub fn choose_place(self, n: usize) {
        self.tapped.set_value(untrack(|| self.there()).into_iter().nth(n).map(|t| t.scope));
        self.place.set(n);
    }

    /// A new invitation for what is chosen, in place of the one there was.
    pub fn make(self, core: Core, ui: Ui, then: Then) {
        let Some(wanted) = untrack(|| self.link()).filter(|_| !self.busy.get_untracked()) else { return };
        let round = self.round.get_value();
        self.busy.set(true);
        let link = wanted.clone();
        let done = move |answer: Result<Invite, String>| {
            // (it may be over by now)
            if self.round.get_value() != round {
                return;
            }
            self.busy.set(false);
            match answer {
                Ok(invite) => {
                    let still = untrack(|| self.link()).as_ref() == Some(&wanted);
                    self.made.update(|all| {
                        all.retain(|(o, _)| *o != wanted);
                        all.push((wanted, invite.clone()));
                    });
                    // (something else was chosen or opened meanwhile: this link waits until it is wanted)
                    if still && ui.place.with_untracked(|p| p.as_ref().is_some_and(is_inviting)) {
                        then(invite);
                    }
                }
                Err(why) => ui.say(why),
            }
        };
        match link {
            Link::Abholen => core.abhollink(done),
            Link::Own(offer) => core.invite(offer, done),
        }
    }

    /// The invitation for what is chosen: the one there is, or a new one.
    pub fn with_link(self, core: Core, ui: Ui, then: Then) {
        match untrack(|| self.ready()) {
            Some(invite) => then(invite),
            None => self.make(core, ui, then),
        }
    }
}
