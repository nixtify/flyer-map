//! The help names the controls of the app in „…“. Whoever renames or removes one hears from here that the help still speaks of it.
use super::fixed::{files, literals};
use std::{collections::BTreeMap, path::Path};

/// Speak of other programs, or are what is checked here.
const NOT_LABELS: [&str; 2] = ["hilfe.ftl", "installieren.ftl"];

/// The messages of one language by their key, from the files `take` wants.
fn messages(language: &str, take: impl Fn(&str) -> bool) -> BTreeMap<String, String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("i18n").join(language);
    let mut all = BTreeMap::new();
    for file in std::fs::read_dir(dir).expect("i18n is there").flatten().filter(|f| take(&f.file_name().to_string_lossy())) {
        let text = std::fs::read_to_string(file.path()).expect("readable");
        all.extend(text.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once(" = ")).map(|(k, v)| (k.to_string(), v.to_string())));
    }
    all
}

/// What stands between the quotation marks.
fn quoted(text: &str, open: char, close: char) -> Vec<&str> {
    text.split(open).skip(1).filter_map(|rest| rest.split(close).next()).collect()
}

#[test]
fn the_help_only_names_what_the_app_calls_so() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut code = Vec::new();
    files(&src, &mut code);
    // the names of hints and markers belong to the note itself
    code.push(src.join("../../fm-domain/src/note.rs"));
    let samples = |p: &Path| p.to_string_lossy().contains("gallery") || p.ends_with("text/labels.rs") || p.ends_with("text/fixed.rs");
    let said: Vec<String> =
        code.iter().filter(|p| !samples(p)).flat_map(|p| literals(&std::fs::read_to_string(p).expect("readable"))).map(|(_, l)| l).collect();
    let (de, en) = (messages("de", |f| !NOT_LABELS.contains(&f)), messages("en", |f| !NOT_LABELS.contains(&f)));
    let (help, english) = (messages("de", |f| f == NOT_LABELS[0]), messages("en", |f| f == NOT_LABELS[0]));
    let mut wrong = Vec::new();
    for (key, text) in &help {
        let (names, translated) = (quoted(text, '„', '“'), quoted(&english[key], '“', '”'));
        if names.len() != translated.len() {
            wrong.push(format!("{key}: names {names:?}, in English {translated:?}"));
            continue;
        }
        for (name, translated) in names.into_iter().zip(translated) {
            let keys: Vec<&String> = de.iter().filter(|(_, v)| *v == name).map(|(k, _)| k).collect();
            if keys.is_empty() && !said.iter().any(|l| l == name) {
                wrong.push(format!("{key}: nothing is called „{name}“"));
            }
            // (a word that still stands in the code has no English yet)
            if !keys.is_empty() && !keys.iter().any(|k| en[*k] == translated) {
                wrong.push(format!("{key}: „{name}“ is not “{translated}” in English"));
            }
        }
    }
    assert!(help.values().any(|t| !quoted(t, '„', '“').is_empty()), "nothing was looked at");
    assert!(wrong.is_empty(), "the help is behind the app:\n{}", wrong.join("\n"));
}
