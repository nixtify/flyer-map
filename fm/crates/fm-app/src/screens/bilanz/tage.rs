//! The feed by day: the ended Läufe of all Gebiete one under the other, the latest first. Each says how many houses it completed; not where the timeline
//! of its Gebiet stands beside, which counts all the houses it settled (also those where nothing could be left).
use crate::{
    model::bilanz::{self, LaufRow},
    text::t,
    ui::*,
};
use fm_domain::LaufId;
use leptos::prelude::*;

#[component]
pub fn Tage(rows: Memo<Vec<LaufRow>>, beside: bool, chosen: Signal<Option<LaufId>>, on_choose: Callback<LaufRow>) -> impl IntoView {
    let shown = RwSignal::new(ROWS);
    let tage = Memo::new(move |_| {
        rows.with(|rows| rows[..rows.len().min(shown.get())].chunk_by(|a, b| a.tag == b.tag).map(|tag| (tag[0].tag.clone(), tag.to_vec())).collect::<Vec<_>>())
    });
    view! {
        <div class="bilanz-tage">
            <For each=move || tage.get() key=|tag| tag.clone() let((name, tag))>
                <section>
                    <h3 class="list-heading">{name.clone()}</h3>
                    <ul class="list" aria-label=name>
                        {tag.into_iter().map(|row| {
                            let lauf = row.lauf.clone();
                            let selected = Signal::derive(move || chosen.with(|c| c.as_ref() == Some(&lauf)));
                            let houses = row.houses;
                            view! {
                                <Row headline=row.name.clone() support=row.line.clone() selected=selected on_click=move |()| on_choose.run(row.clone())>
                                    {(houses > 0 && !beside).then(|| view! { <span class="bilanz-tag-zahl">{t().bilanz_fertige_haeuser(bilanz::number(houses))}</span> })}
                                </Row>
                            }
                        }).collect_view()}
                    </ul>
                </section>
            </For>
        </div>
        <More total=Signal::derive(move || rows.with(Vec::len)) shown=shown />
    }
}
