//! The picture that goes along with a Meldung: picked from what the device has (a browser on a phone cannot take one of the screen itself), looked
//! at before it is sent, and looked at by who gets it.
use super::{entwurf::Draft, melden};
use crate::{
    app::state::Ui,
    core::Core,
    platform::bild::{small, Unfit},
    text::t,
    ui::*,
};
use fm_protocol::meldung::MAX_BILD;
use leptos::{html, prelude::*, task::spawn_local};

/// A picture as wide as there is room; a tap shows it in its full size.
#[component]
pub fn Bild(#[prop(into)] jpeg: String) -> impl IntoView {
    let large = RwSignal::new(false);
    view! {
        <button
            type="button"
            class="meldung-bild state"
            class:large=large
            aria-pressed=move || large.get().to_string()
            aria-label=t().meldung_screenshot_gross()
            on:click=move |_| large.update(|l| *l = !*l)
        >
            <img src=format!("data:image/jpeg;base64,{jpeg}") alt=t().meldung_screenshot() />
        </button>
    }
}

/// The row that picks one.
#[component]
pub fn BildWahl(core: Core, ui: Ui) -> impl IntoView {
    let field = NodeRef::<html::Input>::new();
    let draft = RwSignal::from(melden::draft(core));
    let state = Memo::new(move |_| draft.with(|d| (d.picking, d.bild.is_some())));
    let picked = move |_| {
        let Some(input) = field.get_untracked() else { return };
        let Some(file) = input.files().and_then(|f| f.get(0)) else { return };
        // so that the same one can be picked again
        input.set_value("");
        // (the draft itself, not the signal of this page: the page can be left while an old phone works on it)
        let draft = melden::draft(core);
        draft.update(|d| d.picking = true);
        spawn_local(async move {
            let made = small(&file, MAX_BILD).await;
            draft.update(|d| d.picking = false);
            match made {
                Ok(jpeg) => draft.update(|d| d.change(|d| d.bild = Some(jpeg))),
                Err(Unfit::TooLarge) => ui.tell(t().meldung_screenshot_zu_gross()),
                Err(Unfit::Unreadable) => ui.tell(t().meldung_screenshot_geht_nicht()),
            }
        });
    };
    let support = Signal::derive(move || match state.get() {
        (true, _) => t().allgemein_laedt(),
        (_, true) => t().meldung_screenshot_pruefen(),
        _ => t().meldung_freiwillig(),
    });
    let open = move |()| {
        if let Some(input) = field.get_untracked().filter(|_| !state.get_untracked().0) {
            input.click();
        }
    };
    view! {
        <Row headline=t().meldung_screenshot() support=support lead=Lead::Icon(IconName::Image) on_click=open>
            <Icon name=IconName::Chevron />
        </Row>
        <li hidden><input node_ref=field type="file" accept="image/*" on:change=picked /></li>
    }
}

/// The one picked, and the way to take it out again.
#[component]
pub fn Gewaehlt(draft: RwSignal<Draft>) -> impl IntoView {
    let bild = Memo::new(move |_| draft.with(|d| d.bild.clone()));
    let remove = move |()| draft.update(|d| d.change(|d| d.bild = None));
    move || {
        bild.get().map(|jpeg| {
            view! {
                <div class="meldung-gewaehlt">
                    <Bild jpeg=jpeg />
                    <IconButton icon=IconName::Trash label=t().meldung_screenshot_entfernen() on_click=remove />
                </div>
            }
        })
    }
}
