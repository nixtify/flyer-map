//! Coming along in a Lauf, on its page (FEATURES.md P6): the link as a guest of it, shared or held out as a QR code, and who may join without one.
use super::teilen::hand_on_lauf;
use crate::{app::state::Ui, core::Core, model::einladen::MANY, platform::join_link, screens::gebiet::act, text::t, ui::*};
use fm_domain::{Body, Join, LaufId};
use fm_protocol::{display_code, Invite, Offer};
use fm_rights::{Role, Scope};
use leptos::prelude::*;

/// Who may join, as offered wherever it is chosen.
pub fn join_options() -> Vec<(Join, String, Option<IconName>)> {
    vec![(Join::Team, t().lauf_die_gruppe(), None), (Join::Privat, t().lauf_nur_eingeladen(), None), (Join::Alle, t().lauf_alle_gruppen(), None)]
}

/// A link that ends sooner than this (ms) is not handed on any more: a new one is made.
const SOON: u64 = 60 * 60 * 1000;

/// The link into one Lauf: an invitation as a guest, who is in as long as the Lauf is under way. Made when it is first needed, then the same one
/// (`ui.inviting.lauf`).
#[derive(Clone, Copy)]
pub struct LaufLink {
    core: Core,
    ui: Ui,
    lauf: StoredValue<LaufId>,
    pub busy: RwSignal<bool>,
}

impl LaufLink {
    pub fn new(core: Core, ui: Ui, lauf: LaufId) -> LaufLink {
        LaufLink { core, ui, lauf: StoredValue::new(lauf), busy: RwSignal::new(false) }
    }

    fn made(self) -> Option<Invite> {
        let good = |(lauf, invite): &(LaufId, Invite)| self.lauf.with_value(|l| l == lauf) && invite.not_after > crate::core::now() + SOON;
        self.ui.inviting.lauf.with(|l| l.as_ref().filter(|l| good(l)).map(|(_, invite)| invite.clone()))
    }

    fn with(self, then: impl FnOnce(Invite) + 'static) {
        if let Some(invite) = untrack(|| self.made()) {
            return then(invite);
        }
        if self.busy.get_untracked() {
            return;
        }
        let Some(scope) = self.core.peek(|i| {
            let frame = i.device.aktion();
            Scope::Lauf { org: frame.org.clone(), aktion: frame.aktion.clone(), lauf: self.lauf.get_value() }
        }) else {
            return;
        };
        let offer = Offer { role: Role::Guest, scope, label: t().einladen_name_lauf(), valid_days: 1, max_uses: MANY };
        self.busy.set(true);
        self.core.invite(offer, move |answer| {
            // (the page may be closed by now)
            if self.busy.try_set(false).is_some() {
                return;
            }
            match answer {
                Ok(invite) => {
                    self.ui.inviting.lauf.set(Some((self.lauf.get_value(), invite.clone())));
                    then(invite);
                }
                Err(why) => self.ui.say(why),
            }
        });
    }

    pub fn share(self, gebiet: String) {
        self.with(move |invite| hand_on_lauf(self.ui, &invite, &gebiet));
    }
}

/// `may_link`: the person may let guests in; `ready`: the server knows the Lauf, so it will make a link. `may_run`: they say who may join.
#[component]
pub fn Beitreten(
    link: LaufLink,
    #[prop(into)] may_link: Signal<bool>,
    #[prop(into)] ready: Signal<bool>,
    #[prop(into)] may_run: Signal<bool>,
    #[prop(into)] join: Signal<Join>,
) -> impl IntoView {
    let showing = RwSignal::new(false);
    let code = move || link.made().filter(|_| showing.get()).map(|invite| display_code(&invite.code));
    let choose = move |join| {
        let id = link.lauf.get_value();
        act(link.core, link.ui, Body::RunUpdate { id, persons: None, join: Some(join), paused: None, at: None }, "");
    };
    view! {
        <Show when=move || may_link.get() || may_run.get()>
            <section class="stack lauf-join">
                <h3 class="list-heading">{t().lauf_beitreten()}</h3>
                <Show when=move || may_link.get()>
                    {move || match code() {
                        Some(code) => {
                            view! {
                                <QrCode text=join_link(&code) label=t().beitreten_qr() />
                                <p class="code-text">{code}</p>
                            }
                            .into_any()
                        }
                        None => {
                            view! {
                                <Button
                                    label=t().einladen_qr_zeigen()
                                    tone=Tone::Tonal
                                    block=true
                                    icon=IconName::Qr
                                    busy=Signal::derive(move || !ready.get() || link.busy.get())
                                    on_click=move |()| link.with(move |_| showing.set(true))
                                />
                            }
                            .into_any()
                        }
                    }}
                </Show>
                <Show when=move || may_run.get()>
                    <h4 class="label">{t().lauf_wer_darf()}</h4>
                    <Choice label=t().lauf_wer_darf() tonal=true options=join_options() value=join on_change=choose />
                </Show>
            </section>
        </Show>
    }
}
