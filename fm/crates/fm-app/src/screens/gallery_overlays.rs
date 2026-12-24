//! The overlays of the Baukasten: a sheet, a dialog and a page with its actions, opened from its last part.
use crate::ui::*;
use leptos::prelude::*;

#[component]
pub fn Overlays(sheet_open: RwSignal<bool>, dialog_open: RwSignal<bool>, page_open: RwSignal<bool>, done: RwSignal<u32>) -> impl IntoView {
    let noop = Callback::new(|()| ());
    view! {
        <Scrim open=sheet_open on_close=move |()| sheet_open.set(false) />
        <Sheet
            open=sheet_open
            title="Nordstadt"
            side=true
            on_close=move |()| sheet_open.set(false)
            foot=move || {
                view! {
                    <Button label="Lauf starten" size=Size::M tone=Tone::Filled icon=IconName::Flag on_click=move |()| sheet_open.set(false) />
                    <Button label="Übergeben" size=Size::M tone=Tone::Tonal on_click=noop />
                }
            }
        >
            <Progress value=done label="Fortschritt" meter=Meter::Done thick=true />
            <div class="chips">
                <Chip label="131 erledigt" icon=IconName::Check />
                <Chip label="9 später" icon=IconName::Later />
                <Chip label="2 gehen nicht" icon=IconName::Blocked />
            </div>
            <List heading="Unterwegs">
                <Row headline="Anna Schmidt" support="seit 14:05" lead=Lead::Icon(IconName::Users) />
                <Row headline="Ben" support="seit 14:20" lead=Lead::Icon(IconName::Users) />
            </List>
        </Sheet>
        <Dialog open=dialog_open title="Gebiet löschen?" text="Die 131 Markierungen in „Nordstadt“ gehen für alle verloren." on_close=move |()| dialog_open.set(false)>
            <Button label="Abbrechen" tone=Tone::Text on_click=move |()| dialog_open.set(false) />
            <Button label="Löschen" tone=Tone::Danger on_click=move |()| dialog_open.set(false) />
        </Dialog>
        <Show when=move || page_open.get()>
            <Page title="Gruppe Nord" on_back=move |()| page_open.set(false)>
                <Acts acts=vec![
                    Act::new(IconName::Trash, "Löschen", || {}).danger(),
                    Act::new(IconName::Link, "Einladen", || {}),
                    Act::new(IconName::Check, "Speichern", move || page_open.set(false)).words("Speichern"),
                ] />
                <List heading="Dabei">
                    <Row headline="Anna Schmidt" support="Mitglied" lead=Lead::Icon(IconName::Users) />
                    <Row headline="Ben" support="Helfer" lead=Lead::Icon(IconName::Users) />
                </List>
            </Page>
        </Show>
    }
}
