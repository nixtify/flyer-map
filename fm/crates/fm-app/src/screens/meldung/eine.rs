//! One Meldung for who manages the Aktion: its text, the device, what the app itself noticed, the log, and ticking it off.
use super::{bereich::sign, bild::Bild, board::Board, log::LogView, offset, Blank, Failed};
use crate::{
    app::state::{Place, Ui},
    core::{
        meldung::{Not, Whole},
        now, Core,
    },
    model::meldung::{bereich, history, read, version, when},
    screens::diag::level_icon,
    text::t,
    ui::*,
};
use fm_diag::{Finding, Level};
use leptos::prelude::*;

/// So many of the findings of the app stand on the page itself.
const NOTICED: usize = 3;

pub fn waiting() -> AnyView {
    view! { <div class="row"><Loading size=LoadingSize::Small /><span class="body muted">{t().allgemein_laedt()}</span></div> }.into_any()
}

/// What the app says about itself, in sentences.
pub fn findings(found: &[Finding]) -> impl IntoView {
    let line =
        |f: &Finding| view! { <li class=format!("diag-finding {}", f.level.as_str())><Icon name=level_icon(f.level) /><span>{f.detail.clone()}</span></li> };
    view! { <ul class="diag-findings">{found.iter().map(line).collect_view()}</ul> }
}

/// One Meldung, on a page of its own.
#[component]
pub fn Meldung(core: Core, ui: Ui, id: String) -> impl IntoView {
    let board = Board::here(core, ui);
    board.ensure(id.clone());
    let log = Place::MeldungLog(id);
    view! { <One board=board ui=ui on_log=move |()| ui.show(log.clone()) on_list=move |()| ui.back() /> }
}

/// The log of one, on a page of its own.
#[component]
pub fn MeldungLog(core: Core, ui: Ui, id: String) -> impl IntoView {
    let board = Board::here(core, ui);
    board.ensure(id);
    show(board, move |whole| view! { <LogView text=whole.log.unwrap_or_default() /> }.into_any(), Callback::new(move |()| ui.show(Place::Meldungen)))
}

/// The text, the device, what the log noticed, and ticking it off.
#[component]
pub fn One(board: Board, ui: Ui, #[prop(into)] on_log: Callback<()>, #[prop(into)] on_list: Callback<()>) -> impl IntoView {
    let kept = StoredValue::new_local(board.clone());
    show(board, move |whole| page(kept, ui, whole, on_log).into_any(), on_list)
}

/// The open one as soon as it is there, or why it is not.
fn show(board: Board, there: impl Fn(Whole) -> AnyView + Send + 'static, on_list: Callback<()>) -> impl IntoView {
    let kept = StoredValue::new_local(board.clone());
    let open = RwSignal::from(board.open);
    let got = Memo::new(move |_| open.with(|o| o.as_ref().and_then(|o| o.got.clone())));
    move || match got.get() {
        None => waiting(),
        Some(Ok(one)) => there(one),
        Some(Err(Not::There)) => {
            view! { <Blank icon=IconName::Mailbox text=t().meldung_weg()><Button label=t().meldung_zur_liste() tone=Tone::Tonal on_click=on_list /></Blank> }
                .into_any()
        }
        Some(Err(Not::Reached)) => {
            let again = move |()| {
                if let Some(id) = open.with_untracked(|o| o.as_ref().map(|o| o.id.clone())) {
                    kept.with_value(|b| b.ask(id));
                }
            };
            view! { <Failed again=again /> }.into_any()
        }
    }
}

fn page(board: StoredValue<Board, LocalStorage>, ui: Ui, whole: Whole, on_log: Callback<()>) -> impl IntoView {
    let Whole { meldung: m, log, bild } = whole;
    let (now, offset) = (now(), offset());
    let sent = read(log.as_deref());
    let noticed: Vec<Finding> = sent.iter().flat_map(|s| s.report.findings.iter()).filter(|f| f.level >= Level::Warn).take(NOTICED).cloned().collect();
    let lines = sent.as_ref().map(|s| history(s).len());
    // without the network it waited on the device: then the two times differ by more than the way takes
    let written = (m.at.saturating_sub(m.written_at) > 60_000).then(|| t().meldung_geschrieben(when(m.written_at, now, offset)));
    let done = m.done_at.is_some();
    let (id, own) = (m.id.clone(), m.id.clone());
    let ticking = RwSignal::from(board.with_value(|b| b.ticking.clone()));
    let busy = Signal::derive(move || ticking.with(|t| t.contains(&own)));
    let (device, window) = m.geraet.split_once(" · ").unwrap_or((&m.geraet, ""));
    let build = [window, version(&m.version)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
    let all = format!("{}\n\n{}\n{}\n{}", m.text, m.version, m.geraet, log.unwrap_or_default());
    let copy = move || {
        crate::platform::copy(all.clone(), move |ok| if ok { ui.note(t().meldung_kopiert()) } else { ui.say(t().meldung_kopieren_ging_nicht()) });
    };
    let (icon, label) = if done { (IconName::Undo, t().meldung_wieder_oeffnen()) } else { (IconName::Check, t().meldung_erledigt()) };
    let tick = Act::new(icon, label.clone(), move || board.with_value(|b| b.tick(ui, id.clone(), !done))).words(label).disabled(busy);
    view! {
        <div class="stack meldung-eine">
            {(!m.text.is_empty()).then(|| view! { <p class="meldung-text">{m.text.clone()}</p> })}
            {bild.map(|jpeg| view! { <Bild jpeg=jpeg /> })}
            <ul class="list">
                {m.bereich.map(|b| view! { <Row headline=bereich(b) lead=Lead::Icon(sign(b)) /> })}
                <Row
                    headline=when(m.at, now, offset)
                    support=written.unwrap_or_else(|| crate::model::words::ago(now.saturating_sub(m.at)))
                    lead=Lead::Icon(IconName::Later)
                />
                <Row headline=device.to_string() support=build lead=Lead::Icon(IconName::Info) />
            </ul>
            {(!noticed.is_empty())
                .then(|| view! { <section><h3 class="list-heading">{t().meldung_aufgefallen()}</h3>{findings(&noticed)}</section> })}
            {lines
                .map(|n| {
                    view! {
                        <ul class="list">
                            <Row headline=t().meldung_technische_logs() support=t().meldung_eintraege(n) lead=Lead::Icon(IconName::Chart) on_click=on_log>
                                <Icon name=IconName::Chevron />
                            </Row>
                        </ul>
                    }
                })}
            <Acts acts=vec![Act::new(IconName::Clipboard, t().meldung_kopieren(), copy), tick] />
        </div>
    }
}
