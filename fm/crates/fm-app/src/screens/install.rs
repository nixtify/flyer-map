//! How to put the app on the device (docs/FEATURES.md V): the way for each kind of device, this one's first. Where the browser offers it,
//! one button does it.
use crate::{
    platform::install::{Device, Installing},
    text::t,
    ui::*,
};
use leptos::prelude::*;

/// What to look for, what it is called, and where it is.
type Step = (IconName, String, String);

fn steps(device: Device) -> Vec<Step> {
    let t = t();
    let apple = |place: String| {
        vec![
            (IconName::Share, t.installieren_teilen(), place),
            (IconName::AddHome, t.installieren_home(), t.installieren_home_wo()),
            (IconName::Check, t.installieren_hinzufuegen(), t.installieren_hinzufuegen_wie()),
        ]
    };
    match device {
        Device::IPhone => apple(t.installieren_teilen_iphone()),
        Device::IPad => apple(t.installieren_teilen_ipad()),
        Device::Android => vec![
            (IconName::More, t.installieren_menue(), t.installieren_menue_wo()),
            (IconName::AddHome, t.installieren_startbildschirm(), t.installieren_startbildschirm_sonst()),
            (IconName::Check, t.installieren_bestaetigen(), t.installieren_bestaetigen_wo()),
        ],
        Device::Computer => vec![
            (IconName::Download, t.installieren_adresse(), t.installieren_adresse_wo()),
            (IconName::Check, t.installieren_bestaetigen(), t.installieren_bestaetigen_wo()),
        ],
    }
}

fn step((icon, title, line): Step) -> impl IntoView {
    view! {
        <li class="step">
            <span class="list-lead primary"><Icon name=icon /></span>
            <span class="step-text">
                <span class="step-title">{title}</span>
                <span class="step-line">{line}</span>
            </span>
        </li>
    }
}

#[component]
pub fn Install() -> impl IntoView {
    let own = Device::this();
    let device = RwSignal::new(own);
    let installing = Installing::follow();
    let (offered, done) = (installing.offered, installing.done);
    let devices = vec![
        (Device::IPhone, t().installieren_iphone(), None),
        (Device::IPad, t().installieren_ipad(), None),
        (Device::Android, t().installieren_android(), None),
        (Device::Computer, t().installieren_pc(), None),
    ];
    let way = move || {
        let steps = view! { <ol class="steps card">{steps(device.get()).into_iter().map(step).collect_view()}</ol> };
        let way = if device.get() == Device::Computer {
            view! {
                <section class="stack">
                    <h3 class="title-s">{t().installieren_chrome()}</h3>
                    {steps}
                </section>
                <section class="stack">
                    <h3 class="title-s">{t().installieren_safari()}</h3>
                    <ol class="steps card">{step((IconName::AddHome, t().installieren_dock(), t().installieren_dock_wo()))}</ol>
                </section>
            }
            .into_any()
        } else {
            steps.into_any()
        };
        view! {
            {way}
            <p class="body muted">{t().installieren_anmelden()}</p>
        }
    };
    view! {
        <div class="stack steady install">
            <Choice label=t().installieren_geraet() tonal=true options=devices value=device on_change=move |d| device.set(d) />
            <Show when=move || device.get() == own && offered.get() && !done.get()>
                <Button label=t().installieren_knopf() tone=Tone::Filled icon=IconName::Download on_click=move |()| installing.ask() />
            </Show>
            // whoever has it here can still look up the way for somebody else's device
            <Show when=move || device.get() == own && done.get() fallback=way>
                <Banner icon=IconName::Check text=t().installieren_laeuft() kind=BannerKind::Quiet />
            </Show>
        </div>
    }
}
