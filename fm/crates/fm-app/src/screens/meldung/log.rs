//! A log as it is sent: everything in it can be read here, by who sends it before and by who gets it after.
use super::{eine::findings, Blank};
use crate::{
    model::meldung::{at, history, span, when},
    model::overview::clock,
    screens::diag::{env_name, level_icon, probe, shown, table, value},
    text::t,
    ui::*,
};
use fm_diag::{kept::Line, report::Problem, sent::Sent, Report};
use leptos::prelude::*;

/// So many lines at first, and with each "load older ones".
const LINES: usize = 200;

/// A line of the log. With something more to say it opens.
fn entry(class: &str, icon: IconName, time: String, mark: String, text: String, more: String) -> AnyView {
    let mark = (!mark.is_empty()).then(|| view! { <span class="diag-area">{mark}</span> });
    let line = view! {
        <Icon name=icon />
        <span class="diag-time">{time}</span>
        {mark}
        <span class="diag-msg">{text}</span>
    };
    let inner = if more.is_empty() {
        view! { <div class="diag-plain">{line}</div> }.into_any()
    } else {
        view! { <details><summary>{line}</summary><p class="body-s">{more}</p></details> }.into_any()
    };
    view! { <li class=format!("diag-line {class}")>{inner}</li> }.into_any()
}

fn line(l: &Line, offset: i64) -> AnyView {
    let time = clock(at(l), offset);
    match l {
        Line::Page { build, .. } => entry("", IconName::Repeat, time, String::new(), build.clone(), String::new()),
        Line::Step(s) => entry("", IconName::Tap, time, String::new(), s.n.map_or_else(|| s.step.clone(), |n| format!("{} ({n})", s.step)), String::new()),
        Line::Event(e) => {
            let fields = e.fields.iter().map(|(k, v)| format!("{k}: {}", value(v)));
            let more = e.code.iter().cloned().chain(fields).collect::<Vec<_>>().join(" · ");
            entry(e.level.as_str(), level_icon(e.level), time, e.area.clone(), e.message.clone(), more)
        }
    }
}

fn problem(p: &Problem, offset: i64) -> AnyView {
    entry(p.level.as_str(), level_icon(p.level), clock(p.last_t, offset), t().meldung_so_oft(p.count), p.last_message.clone(), p.code.clone())
}

/// What was measured and what the parts said.
fn measured(r: &Report) -> Vec<(String, String)> {
    let histograms = r.histograms.iter().map(|(k, h)| (k.clone(), shown(k, h)));
    let counters = r.counters.iter().map(|(k, v)| (k.clone(), v.to_string()));
    let gauges = r.gauges.iter().map(|(k, v)| (k.clone(), value(&(*v).into())));
    let probes = r.probes.keys().flat_map(|name| probe(r, name).into_iter().map(move |(k, v)| (format!("{name}: {k}"), v)));
    histograms.chain(counters).chain(gauges).chain(probes).collect()
}

#[component]
pub fn LogView(text: String) -> impl IntoView {
    let Ok(sent) = serde_json::from_str::<Sent>(&text) else {
        return view! { <Blank icon=IconName::Chart text=t().meldung_ohne_logs() /> }.into_any();
    };
    let offset = super::offset();
    let lines = StoredValue::new(history(&sent));
    let shown = RwSignal::new(LINES);
    let r = &sent.report;
    let mut env = vec![(t().meldung_version(), r.build.clone())];
    if let Some((from, to)) = span(&sent) {
        let when = |ms| when(ms, to, offset);
        env.push((t().meldung_zeitraum(), t().meldung_von_bis(when(from), when(to))));
    }
    env.extend(r.env.iter().map(|(k, v)| (env_name(k), value(v))));
    let missing = r.events_dropped + r.breadcrumbs_dropped;
    let problems = (!r.problems.is_empty()).then(|| {
        view! {
            <section>
                <h3 class="list-heading">{t().meldung_fehler_und_warnungen()}</h3>
                <ul class="diag-log">{r.problems.iter().map(|p| problem(p, offset)).collect_view()}</ul>
            </section>
        }
    });
    view! {
        <div class="stack meldung-log">
            {findings(&r.findings)}
            {table(&t().meldung_geraet(), env)}
            {problems}
            <section>
                <h3 class="list-heading">{t().meldung_verlauf()}</h3>
                <ul class="diag-log">
                    {move || lines.with_value(|l| l.iter().take(shown.get()).map(|l| line(l, offset)).collect_view())}
                </ul>
                {(missing > 0).then(|| view! { <p class="body-s muted">{t().meldung_fehlen(missing)}</p> })}
            </section>
            <Show when=move || { lines.with_value(Vec::len) > shown.get() }>
                <Button label=t().meldung_aeltere() tone=Tone::Tonal on_click=move |()| shown.update(|n| *n += LINES) />
            </Show>
            <div class="meldung-werte">{table(&t().meldung_messwerte(), measured(r))}</div>
        </div>
    }
    .into_any()
}
