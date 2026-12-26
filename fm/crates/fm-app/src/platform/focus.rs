//! Where the keyboard and a screen reader stand when something opens over the rest, and where they go on when it is gone.
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, FocusOptions, HtmlElement};

fn focus(el: &HtmlElement) {
    let quietly = FocusOptions::new();
    quietly.set_prevent_scroll(true);
    let _ = el.focus_with_options(&quietly);
}

/// What has the focus now.
pub fn held() -> Option<HtmlElement> {
    document().active_element().and_then(|el| el.dyn_into().ok())
}

/// What scrolls in the open place: a page on a phone, a sheet beside or over the map.
fn scroller() -> Option<Element> {
    document().query_selector(".shell ~ .page > .page-scroll, .sheet.open > .sheet-body").ok().flatten()
}

/// How far down the open place is scrolled.
pub fn scrolled() -> i32 {
    scroller().map_or(0, |el| el.scroll_top())
}

/// Another place is open: it starts `down` from its top, and on a page the keyboard goes on in it.
pub fn arrive(down: i32) {
    request_animation_frame(move || {
        let Some(el) = scroller() else { return };
        el.set_scroll_top(down);
        if let Some(page) = el.parent_element().filter(|p| p.class_list().contains("page")) {
            if !page.contains(document().active_element().filter(|el| el.tag_name() == "INPUT").as_deref()) {
                focus(page.unchecked_ref());
            }
        }
    });
}

/// What just opened takes the focus, unless a field in it has it already. `on` needs a `tabindex`.
pub fn focus_on(on: impl AsRef<Element> + 'static) {
    request_animation_frame(move || {
        let on = on.as_ref();
        if on.is_connected() && !on.contains(document().active_element().as_deref()) {
            focus(on.unchecked_ref());
        }
    });
}

/// Where someone was: the thing itself, and the page around it for when the thing has gone meanwhile (a list was sorted anew).
#[derive(Clone)]
pub struct Spot {
    on: HtmlElement,
    page: Option<HtmlElement>,
}

impl Spot {
    pub fn new(on: HtmlElement) -> Spot {
        let page = on.closest(".page").ok().flatten().and_then(|el| el.dyn_into().ok());
        Spot { on, page }
    }

    /// In the bar of the search over the map.
    pub fn in_the_search(&self) -> bool {
        self.on.closest(".top .searchbar").ok().flatten().is_some()
    }
}

/// It closed: go on where the person was. Never into a text field, that would open the keyboard of a phone.
pub fn focus_back(to: Spot) {
    request_animation_frame(move || {
        // what closed holds it for a moment longer: that is no place to go on
        if held().is_some_and(|el| el.tag_name() != "BODY" && el.closest("[inert]").ok().flatten().is_none()) {
            return;
        }
        let fits = to.on.is_connected() && !matches!(to.on.tag_name().as_str(), "INPUT" | "TEXTAREA");
        if let Some(el) = if fits { Some(to.on) } else { to.page.filter(|p| p.is_connected()) } {
            focus(&el);
        }
    });
}
