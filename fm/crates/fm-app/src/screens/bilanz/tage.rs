//! The feed by day: the ended Läufe of all Gebiete one under the other, the latest first.
use crate::{
    model::bilanz::{self, LaufRow},
    text::t,
    ui::*,
};
use fm_domain::GebietId;
use leptos::prelude::*;

#[component]
pub fn Tage(rows: Memo<Vec<LaufRow>>, chosen: Memo<Option<GebietId>>, on_choose: Callback<LaufRow>) -> impl IntoView {
    let shown = RwSignal::new(ROWS);
    let tage = Memo::new(move |_| {
        rows.with(|rows| rows[..rows.len().min(shown.get())].chunk_by(|a, b| a.tag == b.tag).map(|tag| (tag[0].tag.clone(), tag.to_vec())).collect::<Vec<_>>())
    });
    view! {
        <For each=move || tage.get() key=|tag| tag.clone() let((name, tag))>
            <section>
                <h3 class="list-heading">{name.clone()}</h3>
                <ul class="list" aria-label=name>
                    {tag.into_iter().map(|row| {
                        let gebiet = row.blatt.gebiet.clone();
                        let selected = Signal::derive(move || chosen.with(|c| c.as_ref() == Some(&gebiet)));
                        let houses = row.houses;
                        view! {
                            <Row headline=row.name.clone() support=row.line.clone() selected=selected on_click=move |()| on_choose.run(row.clone())>
                                {(houses > 0).then(|| view! {
                                    <span class="zeit-plus" aria-hidden="true">{t().bilanz_plus_haeuser(bilanz::number(houses))}</span>
                                    <span class="sr-only">{t().allgemein_haeuser(houses)}</span>
                                })}
                            </Row>
                        }
                    }).collect_view()}
                </ul>
            </section>
        </For>
        <More total=Signal::derive(move || rows.with(Vec::len)) shown=shown />
    }
}
