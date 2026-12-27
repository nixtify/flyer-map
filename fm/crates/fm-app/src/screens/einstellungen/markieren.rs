//! What marking is like on this device: how wide Wischen draws (the same choice as over the bench), what a mark is felt and heard as, the
//! screen, the hand.
use crate::{
    app::{marking::Brush, state::Ui},
    platform::{self, vibration},
    text::t,
    ui::*,
};
use leptos::prelude::*;

#[component]
pub fn Markieren(ui: Ui) -> impl IntoView {
    let t = t();
    let (vibrate, sound) = (RwSignal::new(vibration::wanted()), RwSignal::new(platform::sound_on()));
    let widths =
        vec![(Brush::Fine, t.einstellungen_fein(), None), (Brush::Medium, t.einstellungen_mittel(), None), (Brush::Wide, t.einstellungen_breit(), None)];
    let brush = Signal::derive(move || ui.marking.get().brush);
    let set_brush = move |width| {
        ui.marking.update(|m| m.brush = width);
        ui.marking.get_untracked().keep();
    };
    view! {
        <Block heading=t.einstellungen_markieren()>
            <p class="label muted">{t.einstellungen_strichbreite()}</p>
            <Choice label=t.einstellungen_strichbreite() tonal=true options=widths value=brush on_change=set_brush />
            <ul class="list">
                {vibration::there().then(|| view! {
                    <Switch label=t.einstellungen_vibration() icon=IconName::Vibrate on=vibrate on_change=move |on: bool| {
                        vibrate.set(on);
                        vibration::set_wanted(on);
                        vibration::tick();
                    } />
                })}
                <Switch label=t.einstellungen_ton() icon=IconName::Speaker on=sound on_change=move |on: bool| {
                    sound.set(on);
                    platform::set_sound(on);
                } />
                {platform::can_keep_awake().then(|| view! {
                    <Switch label=t.einstellungen_bildschirm() icon=IconName::Sun on=ui.awake on_change=move |on: bool| {
                        ui.awake.set(on);
                        platform::set_awake_wanted(on);
                    } />
                })}
                <Switch label=t.einstellungen_linke_hand() icon=IconName::Hand on=ui.left_hand on_change=move |on: bool| {
                    ui.left_hand.set(on);
                    platform::keep("fm-hand", if on { "left" } else { "right" });
                } />
            </ul>
        </Block>
    }
}
