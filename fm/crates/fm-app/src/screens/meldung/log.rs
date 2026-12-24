//! A log as it is sent: everything in it can be read here, by who sends it before and by who gets it after.
use crate::{
    model::meldung::{at, history},
    model::overview::clock,
    screens::diag::{env_name, level_icon, table, value},
    text::t,
    ui::*,
};
use fm_diag::{kept::Line, sent::Sent};
use leptos::prelude::*;

/// So many lines at first, and with each "load older ones".
const LINES: usize = 200;

fn line(l: &Line, offset: i64) -> AnyView {
    let (class, icon, area, text, more) = match l {
        Line::Page { build, .. } => ("", IconName::Repeat, "", build.clone(), String::new()),
        Line::Step(s) => ("", IconName::Tap, "", s.step.clone(), s.n.map(|n| n.to_string()).unwrap_or_default()),
        Line::Event(e) => {
            let fields = e.fields.iter().map(|(k, v)| format!("{k}: {}", value(v)));
            (e.level.as_str(), level_icon(e.level), e.area.as_str(), e.message.clone(), e.code.iter().cloned().chain(fields).collect::<Vec<_>>().join(" · "))
        }
    };
    let area = (!area.is_empty()).then(|| view! { <span class="diag-area">{area.to_string()}</span> });
    view! {
        <li class=format!("diag-line {class}")>
            <details>
                <summary>
                    <Icon name=icon />
                    <span class="diag-time">{clock(at(l), offset)}</span>
                    {area}
                    <span class="diag-msg">{text}</span>
                </summary>
                <p class="body-s">{more}</p>
            </details>
        </li>
    }
    .into_any()
}

/// What was measured and what the parts said, as it stands in the log.
fn measured(sent: &Sent) -> Vec<(String, String)> {
    let r = &sent.report;
    let counters = r.counters.iter().map(|(k, v)| (k.clone(), v.to_string()));
    let gauges = r.gauges.iter().map(|(k, v)| (k.clone(), v.to_string()));
    let histograms = r.histograms.iter().map(|(k, v)| (k.clone(), serde_json::to_string(v).unwrap_or_default()));
    let probes = r.probes.iter().map(|(k, v)| (k.clone(), v.to_string()));
    counters.chain(gauges).chain(histograms).chain(probes).collect()
}

#[component]
pub fn LogView(text: String) -> impl IntoView {
    let Ok(sent) = serde_json::from_str::<Sent>(&text) else {
        return view! { <Empty icon=IconName::Chart title=t().meldung_ohne_logs() text=t().meldung_ohne_logs_text() /> }.into_any();
    };
    let offset = super::offset();
    let lines = StoredValue::new(history(&sent));
    let shown = RwSignal::new(LINES);
    let mut env = vec![(t().meldung_version(), sent.report.build.clone())];
    env.extend(sent.report.env.iter().map(|(k, v)| (env_name(k), value(v))));
    let findings = sent
        .report
        .findings
        .iter()
        .map(|f| view! { <li class=format!("diag-finding {}", f.level.as_str())><Icon name=level_icon(f.level) /><span>{f.detail.clone()}</span></li> });
    view! {
        <div class="stack">
            <ul class="diag-findings">{findings.collect_view()}</ul>
            {table(&t().meldung_geraet(), env)}
            <section aria-label=t().meldung_verlauf()>
                <h3 class="list-heading">{t().meldung_verlauf()}</h3>
                <ul class="diag-log">
                    {move || lines.with_value(|l| l.iter().take(shown.get()).map(|l| line(l, offset)).collect_view())}
                </ul>
            </section>
            <Show when=move || { lines.with_value(Vec::len) > shown.get() }>
                <Button label=t().meldung_aeltere() tone=Tone::Tonal on_click=move |()| shown.update(|n| *n += LINES) />
            </Show>
            {table(&t().meldung_messwerte(), measured(&sent))}
        </div>
    }
    .into_any()
}
