//! How the app looks (FEATURES.md P1, as v5): light or dark, black, contrast, the accent colour.
use crate::{app::state::Ui, text::t, ui::*};
use leptos::prelude::*;
use theme::Extra;

#[component]
pub fn Design(ui: Ui) -> impl IntoView {
    let t = t();
    let schemes = vec![
        (Theme::System, t.einstellungen_wie_geraet(), Some(IconName::Settings)),
        (Theme::Light, t.einstellungen_hell(), Some(IconName::Sun)),
        (Theme::Dark, t.einstellungen_dunkel(), Some(IconName::Moon)),
    ];
    let (black, contrast) = (RwSignal::new(Extra::Black.stored()), RwSignal::new(Extra::Contrast.stored()));
    let put = |extra: Extra, now: RwSignal<bool>| {
        move |on: bool| {
            now.set(on);
            extra.choose(on);
        }
    };
    view! {
        <Block heading=t.einstellungen_design()>
            <Choice label=t.einstellungen_design() tonal=true options=schemes value=ui.theme on_change=move |chosen| ui.theme.set(chosen) />
            <Accents />
            <ul class="list">
                // (it changes the dark scheme only)
                <Show when=move || ui.dark.get()>
                    <Switch label=t.einstellungen_schwarz() icon=IconName::Moon on=black on_change=put(Extra::Black, black) />
                </Show>
                <Switch label=t.einstellungen_kontrast() icon=IconName::Eye on=contrast on_change=put(Extra::Contrast, contrast) />
            </ul>
        </Block>
    }
}

/// The hues offered and one's own, in one row.
#[component]
fn Accents() -> impl IntoView {
    let t = t();
    let accent = RwSignal::new(theme::stored_accent());
    let choose = move |hue: Option<u16>| {
        accent.set(hue);
        theme::apply_accent(hue);
    };
    let [green, blue, violet, pink, red, orange] = theme::ACCENTS;
    let offered = [
        (green, t.einstellungen_gruen()),
        (blue, t.einstellungen_blau()),
        (violet, t.einstellungen_violett()),
        (pink, t.einstellungen_pink()),
        (red, t.einstellungen_rot()),
        (orange, t.einstellungen_orange()),
    ];
    view! {
        <div class="accents" data-row="" role="radiogroup" aria-label=t.einstellungen_akzent()>
            {offered
                .into_iter()
                .map(|(hue, name)| {
                    let style = hue.map_or_else(|| "--sw: #006b56".to_string(), |h| format!("--sw: hsl({h} 80% 30%)"));
                    view! {
                        <button
                            type="button"
                            class="accent-swatch state"
                            role="radio"
                            style=style
                            aria-label=name.clone()
                            title=name
                            aria-checked=move || (accent.get() == hue).to_string()
                            on:click=move |_| choose(hue)
                        ></button>
                    }
                })
                .collect_view()}
            <label
                class="accent-swatch own state"
                title=t.einstellungen_eigene_farbe()
                aria-checked=move || accent.get().is_some_and(|h| !theme::ACCENTS.contains(&Some(h))).to_string()
            >
                <Icon name=IconName::Palette />
                <input
                    type="color"
                    aria-label=t.einstellungen_eigene_farbe()
                    on:input=move |e| {
                        if let Some(h) = theme::hue_of(&event_target_value(&e)) {
                            choose(Some(h));
                        }
                    }
                />
            </label>
        </div>
    }
}
