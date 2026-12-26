//! Vorlagen (FEATURES.md P11, as v5): "Als Datei speichern" downloads the map of the Aktion as a file; "Aus Datei laden" reads one, shows the plan as a list and carries it out step by step (each step judged by the rules, a refused one
//! is counted and the rest goes on). See `model::template`.
use crate::{
    app::state::Ui,
    core::Core,
    map::layers::{gruppe_color, GRUPPE_COLORS},
    model::{
        search::fold,
        template::{self, Plan, Template},
    },
    screens::forms::id_from,
    text::t,
    ui::*,
};
use fm_domain::{Art, Body, GebietId, GebietIn, GruppeId, GruppeIn};
use leptos::prelude::*;
use std::collections::BTreeMap;

/// Carry a plan out: Gruppen first, then new Gebiete, then new outlines; each Gebiet gets its map made anew. Answers how many steps were
/// taken and how many the rules refused.
fn carry_out(core: Core, p: &Plan) -> (u32, u32) {
    let (mut done, mut refused) = (0, 0);
    let mut step = |body: Body| {
        if core.check(&body).is_ok() {
            core.act(body);
            done += 1;
            true
        } else {
            refused += 1;
            false
        }
    };
    let tail = crate::core::now();
    let mut gruppen: BTreeMap<String, GruppeId> = core
        .peek(|i| i.device.world().gruppen.values().filter(|h| !h.deleted).map(|h| (fold(&h.value.name), h.value.id.clone())).collect())
        .unwrap_or_default();
    for (n, team) in p.new_gruppen.iter().enumerate() {
        let id = GruppeId::new(id_from(&team.name, tail + n as u64));
        let color = template::nearest(&team.color, &GRUPPE_COLORS);
        if step(Body::Gruppe { gruppe: GruppeIn { id: id.clone(), name: team.name.clone(), color, size: None, schalter: None, base_rev: 0 } }) {
            gruppen.insert(fold(&team.name), id);
        }
    }
    let mut made = Vec::new();
    for (n, area) in p.new_gebiete.iter().enumerate() {
        let id = GebietId::new(id_from(&area.name, tail + 1_000 + n as u64));
        let gruppe = (!area.team.is_empty()).then(|| gruppen.get(&fold(&area.team)).cloned()).flatten();
        let gebiet = GebietIn {
            id: id.clone(),
            art: Art::Austeilen,
            gruppe,
            einsammeln: None,
            parent: None,
            name: area.name.clone(),
            ring: area.ring.clone(),
            base_rev: 0,
        };
        if step(Body::Gebiet { gebiet }) {
            made.push(id);
        }
    }
    for (id, ring, rev) in &p.reshaped {
        let Some(old) = core.peek(|i| i.device.world().gebiet(id).cloned()).flatten() else { continue };
        let gebiet = GebietIn { ring: ring.clone(), base_rev: *rev, ..GebietIn::of(&old) };
        if step(Body::Gebiet { gebiet }) {
            made.push(id.clone());
        }
    }
    for id in made {
        core.prepare_map(&id, |_| {});
    }
    (done, refused)
}

#[component]
pub fn Vorlage(core: Core, ui: Ui) -> impl IntoView {
    let t = t();
    let loaded: RwSignal<Option<(Template, Plan)>> = RwSignal::new(None);
    let save = move || {
        let name = core.peek_remote(|r| r.name.clone()).unwrap_or_default();
        let Some(made) = core.peek(|i| template::make(&name, i.device.world(), |c| gruppe_color(c).to_string())) else { return };
        if made.areas.is_empty() {
            ui.tell(t.aktion_vorlage_leer());
            return;
        }
        crate::diag::download(&template::file_name(&made.name), &template::to_text(&made));
    };
    let load = move || {
        crate::platform::open_file(".json,application/json", 1024 * 1024, move |picked| match picked {
            None => {}
            Some(Err(())) => ui.tell(t.aktion_vorlage_zu_gross()),
            Some(Ok(text)) => match template::parse(&text) {
                Err(why) => ui.say(why),
                Ok(read) => {
                    let p = core.peek(|i| template::plan(&read, i.device.world())).unwrap_or_default();
                    loaded.set(Some((read, p)));
                }
            },
        });
    };
    let apply = move || {
        let Some((_, p)) = loaded.get_untracked() else { return };
        loaded.set(None);
        let (done, refused) = carry_out(core, &p);
        if refused > 0 {
            ui.say(t.aktion_uebernommen_bis_auf(refused));
        } else {
            ui.note(t.aktion_uebernommen(done));
        }
    };
    let count = move |f: fn(&Plan) -> usize| Signal::derive(move || loaded.with(|l| l.as_ref().map_or(0, |(_, p)| f(p))).to_string());
    view! {
        <Block heading=t.aktion_vorlage()>
            <ul class="list">
                <Row headline=t.aktion_vorlage_speichern() lead=Lead::Icon(IconName::Download) on_click=move |()| save() />
                <Row headline=t.aktion_vorlage_laden() lead=Lead::Icon(IconName::Upload) on_click=move |()| load() />
            </ul>
        </Block>
        <Dialog
            open=Signal::derive(move || loaded.with(Option::is_some))
            title=Signal::derive(move || loaded.with(|l| l.as_ref().map(|(read, _)| read.name.clone()).unwrap_or_default()))
            on_close=move |()| loaded.set(None)
            body=move || view! {
                <ul class="list dialog-list" aria-label=t.aktion_plan()>
                    <Row headline=t.aktion_neue_gruppen() support=count(|p| p.new_gruppen.len()) lead=Lead::Icon(IconName::Users) />
                    <Row headline=t.aktion_neue_gebiete() support=count(|p| p.new_gebiete.len()) lead=Lead::Icon(IconName::Plus) />
                    <Row headline=t.aktion_neuer_umriss() support=count(|p| p.reshaped.len()) lead=Lead::Icon(IconName::Polygon) />
                    <Row headline=t.aktion_unveraendert() support=count(|p| p.same) lead=Lead::Icon(IconName::Check) />
                    <Row headline=t.aktion_nicht_in_vorlage() support=count(|p| p.kept) lead=Lead::Icon(IconName::Lock) />
                </ul>
            }
        >
            <Button label=t.allgemein_abbrechen() tone=Tone::Text on_click=move |()| loaded.set(None) />
            <Button label=t.aktion_uebernehmen() tone=Tone::Filled disabled=Signal::derive(move || loaded.with(|l| l.as_ref().is_none_or(|(_, p)| p.is_empty()))) on_click=move |()| apply() />
        </Dialog>
    }
}
