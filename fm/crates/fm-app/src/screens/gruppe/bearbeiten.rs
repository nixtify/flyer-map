//! Name and colour of a Gruppe (twelve to choose from, or one of one's own), and deleting it, once no Gebiet is left in it.
use super::{gebiete, Seite};
use crate::{
    app::{
        draft::Draft,
        state::{Place, Teil},
    },
    map::layers::{gruppe_color, own_color, OWN_COLORS_FROM},
    text::t,
    ui::*,
};
use fm_domain::{Body, GruppeIn, Reason};
use leptos::prelude::*;

#[component]
pub fn Bearbeiten(seite: Seite) -> impl IntoView {
    let held = seite.held;
    let typed = seite.ui.resume(&Place::Gruppe(seite.id.get_value(), Teil::Bearbeiten));
    let Draft { name, color } =
        typed.or_else(|| untrack(|| held.with(|g| g.as_ref().map(|g| Draft { name: g.name.clone(), color: g.color })))).unwrap_or_default();
    let (name, color) = (RwSignal::new(name), RwSignal::new(color));
    let may_delete = Memo::new(move |_| {
        let Some(g) = held.get() else { return false };
        matches!(seite.core.check(&Body::GruppeRemove { id: g.id, base_rev: g.rev }), Ok(()) | Err(Reason::HasChildren))
    });
    let nameless = Signal::derive(move || name.with(|n| n.trim().is_empty()));
    let save = move || {
        let Some(g) = held.get_untracked().filter(|_| !nameless.get_untracked()) else { return };
        let new = GruppeIn { name: name.get_untracked().trim().to_string(), color: color.get_untracked(), ..GruppeIn::of(&g) };
        if (new.name == g.name && new.color == g.color) || seite.act(Body::Gruppe { gruppe: new }) {
            seite.ui.back();
        }
    };
    let acts = Signal::derive(move || {
        let to_delete = move || {
            let draft = Draft { name: name.get_untracked(), color: color.get_untracked() };
            seite.ui.show_keeping(Place::Gruppe(seite.id.get_value(), Teil::Loeschen), draft);
        };
        let delete = || Act::new(IconName::Trash, t().gruppe_loeschen(), to_delete).danger();
        let save = Act::new(IconName::Check, t().gruppe_speichern(), save).disabled(nameless);
        may_delete.get().then(delete).into_iter().chain([save]).collect::<Vec<_>>()
    });
    view! {
        <div class="stack gruppe-sheet">
            <TextField label=t().allgemein_name() value=name on_input=move |v| name.set(v) max=80u32 on_enter=move |()| save() />
            <h3 class="list-heading">{t().gruppe_farbe()}</h3>
            <ColorChoice color=color />
        </div>
        <Acts acts=acts />
    }
}

#[component]
pub fn Loeschen(seite: Seite) -> impl IntoView {
    let in_it = Memo::new(move |_| gebiete::left_in(seite.core, &seite.id.get_value()));
    let name = move || seite.held.with(|g| g.as_ref().map(|g| g.name.clone())).unwrap_or_default();
    let remove = move || {
        let Some(g) = seite.held.get_untracked() else { return };
        if seite.act(Body::GruppeRemove { id: g.id.clone(), base_rev: g.rev }) {
            seite.ui.note(t().gruppe_geloescht());
            seite.ui.leave(|place| matches!(place, Place::Gruppe(id, _) if *id == g.id));
        }
    };
    let act =
        Act::new(IconName::Trash, t().gruppe_loeschen_ja(), remove).words(t().gruppe_loeschen_ja()).danger().disabled(Signal::derive(move || in_it.get() > 0));
    view! {
        <div class="stack gruppe-sheet">
            <ul class="list">
                <Row headline=Signal::derive(name) lead=Lead::Icon(IconName::Users) />
                <Show when=move || { in_it.get() > 0 }>
                    <Row headline=Signal::derive(move || t().gruppe_hat_noch(in_it.get() as u32)) lead=Lead::Icon(IconName::MapPin) on_click=move |()| seite.show(Teil::Gebiete)>
                        <Icon name=IconName::Chevron />
                    </Row>
                </Show>
            </ul>
        </div>
        <Acts acts=Signal::stored(vec![act]) />
    }
}

/// The colour of a Gruppe, also of a new one.
#[component]
pub fn ColorChoice(color: RwSignal<u8>) -> impl IntoView {
    let own = move || color.get() >= OWN_COLORS_FROM;
    view! {
        <div class="gruppe-colors" role="radiogroup" aria-label=t().gruppe_farbe()>
            {(0..OWN_COLORS_FROM)
                .map(|c| view! {
                    <button type="button" role="radio" class="color-pick state" aria-label=format!("{} {}", t().gruppe_farbe(), c + 1) aria-checked=move || (color.get() == c).to_string() style=format!("--c:{}", gruppe_color(c)) on:click=move |_| color.set(c)></button>
                })
                .collect_view()}
        </div>
        <label class="select-field own-color" class:chosen=own>
            <span class="swatch" style=move || format!("background:{}", gruppe_color(color.get().max(OWN_COLORS_FROM)))></span>
            <span class="grow">{t().gruppe_eigene_farbe()}</span>
            <input type="color" aria-label=t().gruppe_eigene_farbe() on:change=move |e| if let Some(h) = crate::ui::theme::hue_of(&event_target_value(&e)) { color.set(own_color(h)) } />
        </label>
    }
}
