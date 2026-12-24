//! How to put the app on the device (docs/FEATURES.md V): the way for each kind of device, this one's first. Where the browser offers it,
//! one button does it.
use crate::{
    platform::install::{ask, signals, Device},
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
            (IconName::Computer, t.installieren_browser(), t.installieren_browser_wie()),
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
    let device = RwSignal::new(Device::this());
    let (offered, installed) = signals();
    let devices = vec![
        (Device::IPhone, t().installieren_iphone(), None),
        (Device::IPad, t().installieren_ipad(), None),
        (Device::Android, t().installieren_android(), None),
        (Device::Computer, t().installieren_pc(), None),
    ];
    view! {
        <div class="stack steady">
            <Show when=move || installed.get()>
                <Banner icon=IconName::Check text=t().installieren_laeuft() kind=BannerKind::Quiet />
            </Show>
            <Show when=move || offered.get() && !installed.get()>
                <Button label=t().installieren_knopf() tone=Tone::Filled icon=IconName::Download on_click=move |()| ask() />
            </Show>
            <Choice label=t().installieren_geraet() tonal=true options=devices value=device on_change=move |d| device.set(d) />
            <ol class="steps card">{move || steps(device.get()).into_iter().map(step).collect_view()}</ol>
            <Show when=move || device.get() == Device::Computer>
                <ul class="steps card">{step((IconName::Share, t().installieren_mac(), t().installieren_mac_wie()))}</ul>
            </Show>
            <p class="body muted">{t().installieren_anmelden()}</p>
        </div>
    }
}
