//! The list of the Meldungen: its order, its filters, its pages, and what a Meldung says about itself.
mod support;
use fm_directory::{api::meldungen as api, directory::meldungen as table};
use fm_host::{db::stmt, db::Db, params};
use futures::executor::block_on;
use serde_json::{json, Value};
use support::{meldungen::*, *};

/// Every page of the list with this filter, one after the other.
fn pages(w: &World, cookie: &str, aktion: &str, filter: &str) -> Vec<Vec<String>> {
    let (mut all, mut before) = (Vec::new(), String::new());
    loop {
        let page = w.get(&format!("/v6/meldungen?aktion={aktion}{filter}{before}"), cookie).json;
        all.push(ids(&page));
        match page["next"].as_str() {
            Some(next) => before = format!("&before={next}"),
            None => return all,
        }
    }
}

/// `n` Meldungen, a later number is newer; `change` makes of each what the test needs.
fn fill(w: &World, aktion: &str, n: u64, change: impl Fn(u64, &mut table::MeldungRow)) {
    for i in 0..n {
        let mut row = row(format!("m{i:03}"), aktion, w.clock.get() - 1000 + i);
        change(i, &mut row);
        block_on(table::insert(&w.app.db, &row, None, None)).unwrap();
    }
}

fn named(numbers: impl IntoIterator<Item = u64>) -> Vec<String> {
    numbers.into_iter().map(|i| format!("m{i:03}")).collect()
}

#[test]
fn open_and_serious_then_open_then_done_across_the_pages() {
    let w = World::new();
    let (owner, org) = w.organisation("anna");
    let aktion = w.aktion(&owner, &org);
    // the oldest are serious, the next ones open, the newest done
    fill(&w, &aktion, 250, |i, row| row.schwer = !(105..240).contains(&i));
    for i in 210..250 {
        block_on(table::set_done(&w.app.db, &format!("m{i:03}"), Some(i))).unwrap();
    }
    let all = pages(&w, &owner, &aktion, "");
    assert_eq!(all.iter().map(Vec::len).collect::<Vec<_>>(), [100, 100, 50], "the ranks change in the middle of a page");
    assert_eq!(all.concat(), named((0..105).rev().chain((105..210).rev()).chain((210..250).rev())));
    for wrong in ["", "1", "3.5.m001", "0.x.m001"] {
        assert_eq!(w.get(&format!("/v6/meldungen?aktion={aktion}&before={wrong}"), &owner).status, 400, "{wrong}");
    }
    let p = params![aktion.as_str(), 0u32, 1u32, 1u32, 1u32, 1u32, "", "idee", "idee", "karte", "karte", 100u32];
    let plan = block_on(w.app.db.all(&stmt(format!("EXPLAIN QUERY PLAN SELECT id {}", table::PAGE), p))).unwrap();
    let plan = serde_json::to_string(&plan).unwrap();
    assert!(plan.contains("meldungen_by_rang") && !plan.contains("TEMP B-TREE"), "a page must not sort all of them: {plan}");
}

#[test]
fn the_list_is_narrowed_to_an_art_and_a_bereich_page_by_page() {
    let w = World::new();
    let (owner, org) = w.organisation("anna");
    let aktion = w.aktion(&owner, &org);
    fill(&w, &aktion, 420, |i, row| {
        row.art = if i % 2 == 0 { "fehler" } else { "idee" }.into();
        row.bereich = (i % 4 < 2).then(|| "karte".into());
    });
    let wanted = |filter: &str, keep: fn(u64) -> bool| {
        let all = pages(&w, &owner, &aktion, filter);
        assert!(all.len() > 1, "{filter}");
        assert_eq!(all.concat(), named((0..420).rev().filter(|i| keep(*i))), "{filter}");
    };
    wanted("&art=fehler", |i| i % 2 == 0);
    wanted("&art=idee", |i| i % 2 == 1);
    wanted("&bereich=karte", |i| i % 4 < 2);
    let both = pages(&w, &owner, &aktion, "&art=idee&bereich=karte").concat();
    assert_eq!(both, named((0..420).rev().filter(|i| i % 4 == 1)));
    assert_eq!(pages(&w, &owner, &aktion, "&bereich=lauf"), [Vec::<String>::new()]);
    for wrong in ["art=lob", "art=", "bereich=dach", "bereich=", "bereich=karte%27%20OR%201"] {
        assert_eq!(w.get(&format!("/v6/meldungen?aktion={aktion}&{wrong}"), &owner).status, 400, "{wrong}");
    }
}

#[test]
fn a_report_may_say_where_it_hurts_and_that_it_is_serious() {
    let w = World::new();
    let (owner, org) = w.organisation("anna");
    let aktion = w.aktion(&owner, &org);
    let send = |body: Value| w.post("/v6/meldungen", body, Some(&owner)).status;
    let seen = |id: &str| {
        let one = w.get(&format!("/v6/meldungen/{id}"), &owner).json["meldung"].clone();
        (one["bereich"].clone(), one["schwer"].clone())
    };
    // an app of before sends neither
    assert_eq!(send(report("m1", &aktion)), 201);
    assert_eq!(seen("m1"), (Value::Null, json!(false)));
    for (n, bereich) in api::BEREICHE.iter().take(2).enumerate() {
        let id = format!("b{n}");
        assert_eq!(send(with(with(report(&id, &aktion), "bereich", json!(bereich)), "schwer", json!(true))), 201);
        assert_eq!(seen(&id), (json!(bereich), json!(true)));
    }
    assert_eq!(send(with(with(report("i1", &aktion), "art", json!("idee")), "schwer", json!(true))), 201);
    assert_eq!(seen("i1").1, json!(false), "an idea is never serious");
    for (key, value) in [("bereich", json!("dach")), ("bereich", json!("")), ("bereich", json!(3)), ("schwer", json!("ja")), ("schwer", json!(1))] {
        assert_eq!(send(with(report("x", &aktion), key, value)), 400, "{key}");
    }
    let wordless = |id: &str| with(report(id, &aktion), "text", json!(""));
    assert_eq!(send(with(wordless("w1"), "bereich", json!("lauf"))), 201, "where it hurts is enough");
    assert_eq!(send(wordless("w2")), 400);
    let first = &list(&w, &owner, &aktion).json["meldungen"][0];
    assert_eq!((&first["schwer"], first.get("rang")), (&json!(true), None));
}

#[test]
fn the_log_stands_last_so_that_the_list_does_not_read_it() {
    let w = World::new();
    let sql = "SELECT name FROM pragma_table_xinfo('meldungen') ORDER BY cid DESC LIMIT 1";
    assert_eq!(block_on(w.app.db.first(&stmt(sql, params![]))).unwrap().unwrap()["name"], "log");
}
