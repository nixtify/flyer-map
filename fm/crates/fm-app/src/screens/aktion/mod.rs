//! The page of the Aktion, for who runs it: its name (FEATURES.md P3), how its two tasks stand, its time window, its map as a template (P11).
//! What is changed is held here until it is saved, in one step: closing a task ends the Läufe in it. Whether something goes says the core.
mod vorlage;

use crate::{
    app::state::Ui,
    core::{directory, Core},
    model::{
        rahmen::{self, Draft},
        words,
    },
    platform::day,
    text::t,
    ui::*,
};
use fm_domain::{Aufgabe, Body, Reason, Stand};
use leptos::prelude::*;

#[component]
pub fn AktionSheet(core: Core, ui: Ui) -> impl IntoView {
    let t = t();
    let draft = RwSignal::new(Draft::default());
    let name = RwSignal::new(core.peek_remote(|r| r.name.clone()).unwrap_or_default());
    let busy = RwSignal::new(false);
    // the frame as it would be, and as it is
    let new = Memo::new(move |_| core.read(|i| draft.with(|d| d.rahmen(&i.device.world().rahmen))));
    let changed =
        Memo::new(move |_| core.read(|i| new.with(|n| n.as_ref().is_some_and(|n| *n != fm_domain::RahmenIn::of(&i.device.world().rahmen)))) == Some(true));
    let refused = Memo::new(move |_| {
        core.rev.track();
        new.get().filter(|_| changed.get()).and_then(|rahmen| core.check(&Body::Rahmen { rahmen }).err())
    });
    let new_name = Memo::new(move |_| name.with(|now| draft.with(|d| d.new_name(now).map(String::from))));

    let save_rahmen = move || {
        let Some(rahmen) = new.get_untracked().filter(|_| changed.get_untracked()) else { return true };
        let body = Body::Rahmen { rahmen };
        match core.check(&body) {
            Ok(()) => {
                core.act(body);
                true
            }
            Err(r) => {
                ui.say(t.allgemein_geht_nicht(words::reason(&r)));
                false
            }
        }
    };
    let save = move || {
        if busy.get_untracked() || !save_rahmen() {
            return;
        }
        // only this leaves the draft: the fields stay open while the answer is on its way
        let sent = draft.get_untracked();
        let done = move || {
            draft.try_update(|d| d.saved(&sent));
            ui.note(t.aktion_gespeichert());
        };
        // the name is the directory's: it answers over the network
        let (Some(wanted), Some(id)) = (new_name.get_untracked(), core.peek_remote(|r| r.aktion.clone())) else { return done() };
        busy.set(true);
        leptos::task::spawn_local(async move {
            match directory::rename_aktion(&id, &wanted).await {
                Ok(()) => {
                    core.with_remote(|r| r.name = wanted.clone());
                    name.try_set(wanted);
                    done();
                }
                Err(e) => ui.say(e),
            }
            busy.try_set(false);
        });
    };
    let cannot = Signal::derive(move || busy.get() || new_name.with(|n| n.as_ref().is_some_and(String::is_empty)) || refused.with(Option::is_some));
    let anything = Memo::new(move |_| changed.get() || new_name.with(Option::is_some));
    let acts = Signal::derive(move || match anything.get() {
        true => vec![Act::new(IconName::Check, t.aktion_speichern(), save).words(t.aktion_speichern()).disabled(cannot)],
        false => Vec::new(),
    });

    let task = move |heading: String, aufgabe: Aufgabe| {
        let options = vec![
            (Stand::Aus, t.aktion_aus(), None),
            (Stand::Geplant, t.aktion_geplant(), None),
            (Stand::Laeuft, t.aktion_laeuft(), None),
            (Stand::Abgeschlossen, t.aktion_beendet(), None),
        ];
        let stand = Signal::derive(move || new.with(|n| n.as_ref().map_or_else(Stand::default, |n| rahmen::stand(n, aufgabe))));
        let ending = Memo::new(move |_| core.read(|i| new.with(|n| n.as_ref().map_or(0, |n| rahmen::ending(i.device.world(), n, aufgabe)))).unwrap_or(0));
        view! {
            <Block heading=heading.clone()>
                <Choice label=heading tonal=true options=options value=stand on_change=move |s| draft.update(|d| d.put(aufgabe, s)) />
                <Show when=move || { ending.get() > 0 }>
                    <Banner icon=IconName::Warning text=Signal::derive(move || t.aktion_laeufe_enden(ending.get())) />
                </Show>
            </Block>
        }
    };
    let von = Signal::derive(move || new.with(|n| n.as_ref().and_then(|n| n.von)).map(day::of).unwrap_or_default());
    let bis = Signal::derive(move || new.with(|n| n.as_ref().and_then(|n| n.bis)).map(day::of).unwrap_or_default());
    // emptied: no such day; not whole yet (a year being typed): nothing changes
    let picked = |text: &str, at: fn(&str) -> Option<u64>| if text.is_empty() { Some(None) } else { at(text).map(Some) };
    view! {
        <div class="stack">
            <Show when=move || core.is_remote()>
                <TextField label=t.allgemein_name() value=Signal::derive(move || draft.with(|d| d.name.clone()).unwrap_or_else(|| name.get())) on_input=move |v| draft.update(|d| d.name = Some(v)) max=80u32 on_enter=move |()| if !cannot.get_untracked() { save() } />
            </Show>
            {task(t.aktion_verteilen(), Aufgabe::Verteilen)}
            {task(t.aktion_einsammeln(), Aufgabe::Einsammeln)}
            <Block heading=t.aktion_zeitfenster()>
                <div class="pair" data-row="">
                    <TextField label=t.aktion_anfang() kind="date" value=von on_input=move |v: String| if let Some(day) = picked(&v, day::start) { draft.update(|d| d.von = Some(day)) } />
                    <TextField label=t.aktion_ende() kind="date" value=bis on_input=move |v: String| if let Some(day) = picked(&v, day::end) { draft.update(|d| d.bis = Some(day)) } bad=Signal::derive(move || refused.get() == Some(Reason::BadValue)) />
                </div>
            </Block>
            // why it cannot be saved
            {move || {
                refused.get().map(|reason| {
                    // the only value of the frame that can be wrong is the window
                    let text = match reason {
                        Reason::BadValue => t.aktion_ende_vor_anfang(),
                        other => t.allgemein_geht_nicht(words::reason(&other)),
                    };
                    view! { <Banner icon=IconName::Warning text=text kind=BannerKind::Error /> }
                })
            }}
            <vorlage::Vorlage core=core ui=ui />
            <Acts acts=acts />
        </div>
    }
}
