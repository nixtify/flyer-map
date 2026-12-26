//! Tiles: a menu of places as a grid of three columns (style/25-tile.css). The first tile is twice as wide and coloured, the last one fills its
//! row, so there is never a gap, however many there are.
use super::icon::{Icon, IconName};
use leptos::prelude::*;

/// The grid. Its children are [`Tile`]s and nothing else: their place in it decides their width.
#[component]
pub fn Tiles(children: Children) -> impl IntoView {
    view! { <div class="tiles">{children()}</div> }
}

/// One place: its symbol, its name, and at most one short number or word about it.
#[component]
pub fn Tile(
    icon: IconName,
    #[prop(into)] label: Signal<String>,
    #[prop(optional, into)] value: Signal<Option<String>>,
    #[prop(into)] on_click: Callback<()>,
) -> impl IntoView {
    view! {
        <button type="button" class="tile state" on:click=move |_| on_click.run(())>
            <Icon name=icon />
            <span class="tile-name">{move || label.get()}</span>
            {move || value.get().map(|v| view! { <span class="tile-value">{v}</span> })}
        </button>
    }
}
