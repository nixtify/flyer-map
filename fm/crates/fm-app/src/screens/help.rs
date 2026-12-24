//! The help: questions that fold out, only those the person can do something with (`model/help.rs`), and a field that finds them.
use crate::{
    app::{
        rights::holds,
        state::{Place, Ui},
    },
    core::{now, Core},
    model::help::{fitting, found, Reader, Topic},
    screens::studio::NoneFits,
    text::t,
    ui::*,
};
use fm_rights::Role;
use leptos::prelude::*;

fn reader(core: Core) -> Reader {
    core.read(|i| {
        let access = &i.device.me().access;
        let guest = access.active(now()).next().is_some() && access.active(now()).all(|g| g.role == Role::Guest);
        Reader::of(|c| holds(&i.device, c, now()), guest, core.is_remote(), crate::platform::mouse())
    })
    .unwrap_or_default()
}

fn questions(topics: Vec<Topic>) -> impl IntoView {
    // the only one that fits is what was looked for
    let open = topics.len() == 1;
    topics.into_iter().map(|x| view! { <Disclosure title=x.question open=open>{x.answer}</Disclosure> }).collect_view()
}

#[component]
pub fn Help(core: Core, ui: Ui) -> impl IntoView {
    let who = Memo::new(move |_| reader(core));
    let topics = Memo::new(move |_| who.with(fitting));
    let query = RwSignal::new(String::new());
    // emptied by the button, the field stays the one that is typed into
    let field = NodeRef::<leptos::html::Input>::new();
    let empty = move || {
        query.set(String::new());
        if let Some(field) = field.get_untracked() {
            let _ = field.focus();
        }
    };
    let searching = Memo::new(move |_| query.with(|q| !q.trim().is_empty()));
    let hits = Memo::new(move |_| topics.with(|all| query.with(|q| found(all, q))));
    view! {
           <div class="stack steady">
               <div class="searchbar small">
                   <Icon name=IconName::Search />
                   <input
                       type="search"
                       node_ref=field
                       placeholder=t().hilfe_suchen()
                       aria-label=t().hilfe_suchen()
                       prop:value=move || query.get()
                       on:input=move |e| query.set(event_target_value(&e))
                       on:keydown=move |e: leptos::ev::KeyboardEvent| {
                           if e.key() == "Escape" {
                               // the first Escape empties the field, the next one closes the help
                               if query.with_untracked(String::is_empty) {
                                   ui.close();
                               } else {
                                   query.set(String::new());
                               }
                           }
                       }
                   />
                   <Show when=move || !query.with(String::is_empty)>
                       <IconButton icon=IconName::Close label=t().hilfe_suche_leeren() on_click=move |()| empty() />
                   </Show>
               </div>
               <Show
                   when=move || searching.get()
                   fallback=move || {
                       view! {
                           <ul class="list">
                               <Row headline=t().installieren_titel() lead=Lead::Primary(IconName::AddHome) on_click=move |()| ui.show(Place::Install)>
                                   <Icon name=IconName::Chevron />
                               </Row>
                           </ul>
                           {move || {
                               topics
                                   .with(|all| all.chunk_by(|a, b| a.part == b.part).map(<[Topic]>::to_vec).collect::<Vec<_>>())
                                   .into_iter()
                                   .map(|part| view! { <Disclosures heading=part[0].part.name()>{questions(part)}</Disclosures> })
                                   .collect_view()
                           }}
                       }
                   }
               >
                   {move || match hits.get() {
                       none if none.is_empty() => view! {
    <NoneFits />
    <Button label=t().hilfe_alle() tone=Tone::Tonal on_click=move |()| query.set(String::new()) />
    }.into_any(),
                       some => view! { <Disclosures>{questions(some)}</Disclosures> }.into_any(),
                   }}
               </Show>
           </div>
       }
}
