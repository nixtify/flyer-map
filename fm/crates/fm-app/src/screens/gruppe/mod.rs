//! The page of a Gruppe (FEATURES.md P2, W7): short, with a way to each of its parts, so that it stays short with thirty people in it. What may be
//! done is asked of the rights on the device; the server decides.
mod bearbeiten;
mod gebiete;
mod link;
mod personen;
mod rechte;

use crate::{
    app::state::{Place, Teil, Ui},
    core::Core,
    model::{bilanz::Moment, gruppe, words},
    screens::{bilanz::moment, people::follow},
    text::t,
    ui::*,
};
use fm_domain::{Body, Gruppe, GruppeId, GruppeIn};
use fm_protocol::{Invite, Person};
use fm_rights::{may_grant, Role, Scope};
use leptos::prelude::*;

pub use bearbeiten::ColorChoice;

/// What every part of the page works with.
#[derive(Clone, Copy)]
struct Seite {
    core: Core,
    ui: Ui,
    id: StoredValue<GruppeId>,
    held: Memo<Option<Gruppe>>,
    people: RwSignal<Vec<Person>>,
    invites: RwSignal<Vec<Invite>>,
}

impl Seite {
    fn show(self, teil: Teil) {
        self.ui.show(Place::Gruppe(self.id.get_value(), teil));
    }

    fn scope(self) -> Option<Scope> {
        self.core.peek(|i| {
            let frame = i.device.aktion();
            Scope::Gruppe { org: frame.org.clone(), aktion: frame.aktion.clone(), gruppe: self.id.get_value() }
        })
    }

    /// May the person change the Gruppe? (To give it what it has already changes nothing.)
    fn may_edit(self) -> Memo<bool> {
        Memo::new(move |_| self.held.with(|g| g.as_ref().is_some_and(|g| self.core.check(&Body::Gruppe { gruppe: GruppeIn::of(g) }).is_ok())))
    }

    fn may_invite(self, role: Role) -> bool {
        let Some(scope) = self.scope() else { return false };
        self.core.peek(|i| may_grant(&i.device.me().access, crate::core::now(), role, &scope).is_allowed()).unwrap_or(false)
    }

    fn may_manage(self) -> bool {
        let Some(scope) = self.scope() else { return false };
        let member = fm_rights::Grant::new(Role::Member, scope);
        self.core.peek(|i| fm_rights::may_take(&i.device.me().access, crate::core::now(), &member).is_allowed()).unwrap_or(false)
    }

    fn members(self) -> Vec<Person> {
        self.people.with(|p| gruppe::people_in(p, &self.id.get_value()))
    }

    fn link(self) -> Option<Invite> {
        self.invites.with(|i| gruppe::link_of(i, &self.id.get_value(), crate::core::now()))
    }

    /// Leave these parts, if the person is still there when the answer comes.
    fn leave(self, gone: impl Fn(&Teil) -> bool) {
        let gone = |place: &Place| matches!(place, Place::Gruppe(id, teil) if self.id.with_value(|own| own == id) && gone(teil));
        if self.ui.place.with_untracked(|p| p.as_ref().is_some_and(gone)) {
            self.ui.leave(gone);
        }
    }

    fn act(self, body: Body) -> bool {
        match self.core.check(&body) {
            Ok(()) => {
                self.core.act(body);
                true
            }
            Err(r) => {
                self.ui.say(t().allgemein_geht_nicht(words::reason(&r)));
                false
            }
        }
    }
}

fn online(core: Core) -> Memo<Vec<String>> {
    Memo::new(move |_| core.read(|i| i.device.online().iter().map(|o| o.principal.clone()).collect()).unwrap_or_default())
}

fn day(ms: u64) -> String {
    Moment::tag(moment(ms))
}

/// The title of a part, under that of the page.
pub fn title(core: Core, id: &GruppeId, teil: &Teil) -> String {
    match teil {
        Teil::Start => {
            core.read(|i| i.device.world().gruppe(id).map(|g| t().navigation_gruppe_name(&g.name))).flatten().unwrap_or_else(|| t().navigation_gruppe())
        }
        Teil::Personen => t().gruppe_personen(),
        Teil::Person(who) => core
            .people(fm_protocol::PeopleAsk::List)
            .ok()
            .and_then(|p| p.people.into_iter().find(|p| p.principal == *who).map(|p| p.name))
            .unwrap_or_else(|| t().gruppe_personen()),
        Teil::Entfernen(_) => t().gruppe_person_entfernen(),
        Teil::Rechte => t().gruppe_rechte(),
        Teil::Link => t().gruppe_link(),
        Teil::LinkNeu => t().gruppe_link_erneuern(),
        Teil::Gebiete => t().gruppe_gebiete(),
        Teil::Bearbeiten => t().gruppe_bearbeiten(),
        Teil::Loeschen => t().gruppe_loeschen(),
    }
}

#[component]
pub fn GruppeSheet(core: Core, ui: Ui, gruppe: GruppeId, teil: Teil) -> impl IntoView {
    let id = gruppe.clone();
    let held = Memo::new(move |_| core.read(|i| i.device.world().gruppe(&id).cloned()).flatten());
    let (people, invites) = (RwSignal::new(Vec::new()), RwSignal::new(Vec::new()));
    follow(core, people, invites);
    let seite = Seite { core, ui, id: StoredValue::new(gruppe), held, people, invites };
    let there = Memo::new(move |_| held.with(Option::is_some));
    let part = move || match teil.clone() {
        Teil::Start => view! { <Start seite=seite /> }.into_any(),
        Teil::Personen => view! { <personen::Personen seite=seite /> }.into_any(),
        Teil::Person(who) => view! { <personen::Eine seite=seite who=who /> }.into_any(),
        Teil::Entfernen(who) => view! { <personen::Entfernen seite=seite who=who /> }.into_any(),
        Teil::Rechte => view! { <rechte::Rechte seite=seite /> }.into_any(),
        Teil::Link => view! { <link::Link seite=seite /> }.into_any(),
        Teil::LinkNeu => view! { <link::Erneuern seite=seite /> }.into_any(),
        Teil::Gebiete => view! { <gebiete::Gebiete seite=seite /> }.into_any(),
        Teil::Bearbeiten => view! { <bearbeiten::Bearbeiten seite=seite /> }.into_any(),
        Teil::Loeschen => view! { <bearbeiten::Loeschen seite=seite /> }.into_any(),
    };
    view! {
        <Show when=move || there.get() fallback=|| view! { <Empty icon=IconName::Users title=t().gruppe_weg() text=t().gruppe_weg_warum() /> }>
            {part.clone()}
        </Show>
    }
}

/// The way to each part, with the one number that says whether one needs to go there.
#[component]
fn Start(seite: Seite) -> impl IntoView {
    let (may_edit, may_manage, may_link) = (seite.may_edit(), seite.may_manage(), seite.may_invite(Role::Member));
    let here = online(seite.core);
    let who = move || {
        let members = seite.members();
        let n = here.with(|o| members.iter().filter(|p| o.contains(&p.principal)).count());
        t().gruppe_davon_da(t().allgemein_personen(members.len() as u32), n as u32)
    };
    let switched = move || {
        let all = seite.held.with(|g| g.as_ref().map(gruppe::switches)).unwrap_or_default();
        t().gruppe_rechte_an(all.iter().filter(|(_, on)| *on).count() as u32, all.len() as u32)
    };
    let link = move || seite.link().map_or_else(|| t().gruppe_link_keiner(), |i| t().gruppe_link_bis(day(i.not_after)));
    let gebiete = move || gebiete::of(seite.core, &seite.id.get_value()).to_string();
    let way = move |icon: IconName, title: String, support: Signal<String>, teil: Teil| {
        view! { <Row headline=title support=support lead=Lead::Icon(icon) on_click=move |()| seite.show(teil.clone())><Icon name=IconName::Chevron /></Row> }
    };
    let acts = Signal::derive(move || {
        let edit = || Act::new(IconName::Pen, t().gruppe_bearbeiten(), move || seite.show(Teil::Bearbeiten));
        may_edit.get().then(edit).into_iter().collect::<Vec<_>>()
    });
    view! {
        <div class="stack gruppe-sheet">
            <ul class="list">
                {may_manage.then(|| way(IconName::Users, t().gruppe_personen(), Signal::derive(who), Teil::Personen))}
                <Show when=move || may_edit.get()>{way(IconName::Shield, t().gruppe_rechte(), Signal::derive(switched), Teil::Rechte)}</Show>
                {may_link.then(|| way(IconName::Link, t().gruppe_link(), Signal::derive(link), Teil::Link))}
                {way(IconName::MapPin, t().gruppe_gebiete(), Signal::derive(gebiete), Teil::Gebiete)}
            </ul>
        </div>
        <Acts acts=acts />
    }
}
