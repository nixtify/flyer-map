//! Finds words for people that stand in the code instead of in `i18n/`: every string literal of `src/` that holds a capitalised word or an
//! umlaut. What is not moved yet is listed below, and the list may only get shorter.
use std::path::Path;

/// Files whose words still stand in the code. A new file never joins this list.
const NOT_YET: [&str; 42] = [
    "app/actions.rs",
    "app/marking.rs",
    "app/reshape.rs",
    "app/walk.rs",
    "core/derive.rs",
    "core/directory.rs",
    "core/heard.rs",
    "core/mod.rs",
    "core/net.rs",
    "core/passkey.rs",
    "core/remote.rs",
    "core/source.rs",
    "core/store.rs",
    "diag/findings.rs",
    "diag/mod.rs",
    "diag/sense.rs",
    "lib.rs",
    "map/view.rs",
    "model/template.rs",
    "model/words.rs",
    "screens/abholen.rs",
    "screens/access.rs",
    "screens/bench/draw.rs",
    "screens/bench/mod.rs",
    "screens/bench/options.rs",
    "screens/bench/walk.rs",
    "screens/diag/log.rs",
    "screens/diag/mod.rs",
    "screens/diag/parts.rs",
    "screens/forms.rs",
    "screens/gebiet.rs",
    "screens/gebiet_edit.rs",
    "screens/gruppe.rs",
    "screens/house.rs",
    "screens/lauf.rs",
    "screens/notes.rs",
    "screens/people.rs",
    "screens/pins.rs",
    "screens/settings.rs",
    "screens/start.rs",
    "screens/vorlage.rs",
    "ui/theme.rs",
];

/// Capitalised, but not for people: names of keys and of things of the browser, what a browser calls its device.
const NAMES: [&str; 17] = [
    "NotAllowedError",
    "OpenFreeMap",
    "© OpenMapTiles",
    "© OpenStreetMap",
    "Android",
    "ArrowDown",
    "ArrowUp",
    "Control+K Meta+K",
    "Macintosh",
    "Enter",
    "Escape",
    "Feature",
    "FeatureCollection",
    "Point",
    "Polygon",
    "LineString",
    "Flyer Map: {info}",
];

/// Never moved: the samples of the design system (`?baukasten`), which nobody reaches from the app.
const SAMPLES: [&str; 2] = ["screens/gallery.rs", "screens/gallery_overlays.rs"];

/// These two checks themselves.
const CHECKS: [&str; 2] = ["text/fixed.rs", "text/labels.rs"];

/// The string literals of Rust code with the line they begin in: without comments, up to the tests of the file.
pub(super) fn literals(code: &str) -> Vec<(usize, String)> {
    let code = code.split("#[cfg(test)]\nmod tests").next().unwrap_or_default();
    let c: Vec<char> = code.chars().collect();
    let (mut out, mut i, mut line) = (Vec::new(), 0, 1);
    while i < c.len() {
        match c[i] {
            '\n' => line += 1,
            '/' if c.get(i + 1) == Some(&'/') => {
                while i < c.len() && c[i] != '\n' {
                    i += 1;
                }
                continue;
            }
            // a character, not the lifetime of a borrow
            '\'' if c.get(i + 1) == Some(&'\\') || c.get(i + 2) == Some(&'\'') => {
                i += if c[i + 1] == '\\' { 3 } else { 2 };
            }
            // r#"…"#: markup and paths
            'r' if c.get(i + 1) == Some(&'#') && c.get(i + 2) == Some(&'"') => {
                i += 3;
                while i + 1 < c.len() && !(c[i] == '"' && c[i + 1] == '#') {
                    line += usize::from(c[i] == '\n');
                    i += 1;
                }
                i += 1;
            }
            '"' => {
                let (from, mut text) = (line, String::new());
                i += 1;
                while i < c.len() && c[i] != '"' {
                    if c[i] == '\\' {
                        i += 1;
                    }
                    if let Some(x) = c.get(i) {
                        line += usize::from(*x == '\n');
                        text.push(*x);
                    }
                    i += 1;
                }
                out.push((from, text));
            }
            _ => {}
        }
        i += 1;
    }
    out
}

/// Attributes whose value a person reads or hears: there a word in small letters counts too.
const SAID: [&str; 6] = ["label=", "title=", "text=", "placeholder=", "headline=", "support="];

/// A capital followed by a small letter at the start of a word, or a German letter.
fn for_people(text: &str) -> bool {
    text.chars().any(|c| "äöüÄÖÜß".contains(c))
        || text.split(|c: char| !c.is_alphanumeric()).any(|w| {
            let mut w = w.chars();
            w.next().is_some_and(char::is_uppercase) && w.next().is_some_and(char::is_lowercase)
        })
}

pub(super) fn files(dir: &Path, found: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("src is there").flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs") && !path.to_string_lossy().ends_with("_tests.rs") {
            found.push(path);
        }
    }
}

#[test]
fn no_words_for_people_stand_in_the_code() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut all = Vec::new();
    files(&src, &mut all);
    let (mut wrong, mut moved) = (Vec::new(), NOT_YET.to_vec());
    for path in all {
        let name = path.strip_prefix(&src).expect("under src").to_string_lossy().replace('\\', "/");
        let code = std::fs::read_to_string(&path).expect("readable");
        if SAMPLES.contains(&name.as_str()) || CHECKS.contains(&name.as_str()) {
            continue;
        }
        let lines: Vec<&str> = code.lines().collect();
        let log = |line: usize| lines.get(line - 1).is_some_and(|l| l.contains("fm_diag::"));
        let said = |line: usize, l: &str| {
            let at = |a: &&str| lines.get(line - 1).is_some_and(|x| x.contains(&format!("{a}\"{l}\"")));
            l.chars().any(char::is_alphabetic) && SAID.iter().any(at)
        };
        let words: Vec<_> =
            literals(&code).into_iter().filter(|(line, l)| (for_people(l) || said(*line, l)) && !NAMES.contains(&l.as_str()) && !log(*line)).collect();
        if NOT_YET.contains(&name.as_str()) {
            if !words.is_empty() {
                moved.retain(|m| *m != name);
            }
        } else {
            wrong.extend(words.into_iter().map(|(line, l)| format!("src/{name}:{line}: {l:?}")));
        }
    }
    assert!(wrong.is_empty(), "these words belong into i18n/:\n{}", wrong.join("\n"));
    assert!(moved.is_empty(), "nothing left to move, take them off the list: {moved:?}");
}

#[test]
fn the_search_for_words_sees_what_it_should() {
    let code = "// \"Kommentar\"\nlet a = 'x'; f(\"Hallo\", '\"', \"btn state\");\nlet b: &'a str = \"grün\";\n#[cfg(test)]\nmod tests { \"Test\" }";
    let seen: Vec<_> = literals(code).into_iter().filter(|(_, l)| for_people(l)).collect();
    assert_eq!(seen, [(2, "Hallo".to_string()), (3, "grün".to_string())]);
}
