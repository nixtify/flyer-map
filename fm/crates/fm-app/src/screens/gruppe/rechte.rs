//! What the Members of a Gruppe may do: a switch each, at once and for everybody who is a Member there, also who comes later.
use super::Seite;
use crate::{model::gruppe, text::t, ui::*};
use fm_domain::{Body, GruppeIn};
use fm_rights::Capability;
use leptos::prelude::*;

fn words(capability: Capability) -> Option<(String, IconName)> {
    Some(match capability {
        Capability::Mark => (t().gruppe_darf_markieren(), IconName::Brush),
        Capability::Annotate => (t().gruppe_darf_notizen(), IconName::Message),
        Capability::StartRun => (t().gruppe_darf_starten(), IconName::Flag),
        Capability::CountPersons => (t().gruppe_darf_personen(), IconName::Users),
        Capability::LetIn => (t().gruppe_darf_einladen(), IconName::Plus),
        Capability::EditEnded => (t().gruppe_darf_berichtigen(), IconName::Undo),
        _ => return None,
    })
}

#[component]
pub fn Rechte(seite: Seite) -> impl IntoView {
    let switch = move |capability: Capability| {
        let (label, icon) = words(capability)?;
        let on = Signal::derive(move || seite.held.with(|g| g.as_ref().is_some_and(|g| g.lets_members(capability))));
        let turn = move |on: bool| {
            if let Some(g) = seite.held.get_untracked() {
                let schalter = Some(gruppe::turned(&g, capability, on));
                seite.act(Body::Gruppe { gruppe: GruppeIn { schalter, ..GruppeIn::of(&g) } });
            }
        };
        Some(view! { <Switch label=label icon=icon on=on on_change=turn /> })
    };
    view! { <div class="stack"><ul class="list" aria-label=t().gruppe_rechte()>{Capability::OF_A_TEAM.map(switch).into_iter().flatten().collect_view()}</ul></div> }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_switch_has_its_words() {
        assert!(Capability::OF_A_TEAM.into_iter().all(|c| words(c).is_some()));
    }
}
