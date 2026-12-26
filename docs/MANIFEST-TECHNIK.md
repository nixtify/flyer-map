# Technik-Manifest Flyer Map

Verbindlich für jeden Code in diesem Repo. Wer Code schreibt, hält sich daran; eine Abweichung braucht die ausdrückliche Zustimmung des
Eigentümers, mit Begründung. Wie das System gebaut ist, steht in `docs/ARCHITEKTUR.md`; wie die Oberfläche aussieht, in
`docs/MANIFEST-DESIGN.md`.

## 1. Rust zuerst

1. **Alles Eigene ist Rust**: Regeln, Sync, Server, Oberfläche, Browser-Anbindung. JavaScript gibt es nur dort, wo Rust nicht geht oder klar
   schlechter ist, nicht dort, wo JS „auch läuft“.
2. **Die festen Ausnahmen** (sonst keine):

   | Was | Warum nicht Rust |
   | --- | --- |
   | MapLibre GL JS und `fm-app/js/map.js` | Es gibt keine brauchbare Karte in Rust für Telefone. `map.js` ist eine dünne Brücke ohne App-Logik: Stile, Ebenen und Daten kommen als JSON aus Rust. |
   | `fm-app/web-sw/sw.js` (Service Worker) | Offline-Start; Wasm im Service Worker würde jeden Start verlangsamen. |
   | `fm-app/web/derive-worker.js` | Ein Web Worker braucht JS, um sein Wasm zu laden. Nur Start und Weiterreichen, keine Logik. |
   | Inline-Skripte in `fm-app/web/index.html` | Laufen vor dem Wasm: Farbschema vor dem ersten Bild, `<base>` für Einladungslinks, Anmeldung des Service Workers, Merken des Installationsangebots (`beforeinstallprompt`): der Browser macht es oft, bevor das Wasm läuft, sonst ginge es verloren. Alles Weitere dazu steht in Rust (`platform/install.rs`). |
   | CSS in `fm-app/style/` | Gestaltung gehört ins CSS; Werte nur über die Tokens in `00-tokens.css`. |
   | Werkzeuge um den Code: Browser-Tests (`scripts/fm-e2e/*.mjs`, Node und Playwright), Bau-Skripte (Bash), wrangler | Sie prüfen und bauen das Produkt, sie sind es nicht. |

   Was heute noch JS ist und nach Rust gehört, steht in `docs/FEATURES.md` (Abschnitt R). Neues JS außerhalb dieser Liste nur mit Zustimmung.
3. **Neu bauen, nicht übersetzen.** Eine Idee aus v5 oder aus altem JS wird als Idee genommen und auf diese Architektur neu entworfen. Ziel
   ist die bessere Lösung, nicht dieselbe Ausgabe: keine Prüfskripte, die Byte für Byte mit dem alten Code vergleichen.
4. **Browser-APIs über `web-sys`/`js-sys`.** Fehlt eine API in `web-sys`, bekommt sie eine kleine typisierte Hülle in Rust (über
   `js-sys::Reflect`), keine neue JS-Datei.
5. **MapLibre-Interna.** `map.js` greift auf nicht öffentliche Teile zu (`_touchPan._shouldBePrevented`, `dragPan._mousePan`,
   `touchZoomRotate._tapDragZoom`, `style.tileManagers`/`sourceCaches`). Die Version ist fest (`package.json`); bei jedem Update werden genau
   diese Stellen geprüft (Bench-Flow, Abschnitte Wischen und Lasso).

## 2. Architektur-Regeln

1. **Drei Ringe** (`fm/rings.txt`, geprüft von `scripts/fm-rings.sh`): Ring 0 reine Werte und Regeln, Ring 1 Zustandsmaschinen über Traits,
   Ring 2 Wirte (Cloudflare, Browser). Ein Crate hängt nur von seinem oder früheren Ringen ab; unter Ring 2 nichts, was eine Plattform berührt.
   Jeder neue Crate bekommt einen Ring.
2. **Jede Regel steht genau einmal**: Fachregeln in `fm-domain` (`judge`, `apply`), Rechte in `fm-rights` (`decide`). Server und Gerät rufen
   denselben Code. Kein Wirt und keine Ansicht entscheidet etwas; keine Rechte in SQL.
3. **Rechte entscheidet der Server.** Die Oberfläche bietet an, was `Device::may`/`Device::check` sagen, entschieden wird beim Server.
4. **Die Oberfläche ist nur Ansicht.** Daten liest sie über `Core` (`fm-app/src/core`), sie hält keine eigenen.
5. **Sparsam aus Prinzip** (Gratis-Tarif, `docs/ARCHITEKTUR.md` §5a): keine Zeile je Markierung, keine Indexe im Akteur, Schweres auf dem Gerät.
   Wer am Speicher des Akteurs etwas ändert, hält die Zahlen je Takt und je Aufwachen im Test fest.

## 3. Ordnung und Wartbarkeit

1. **Ein Begriff je Datei.** Höchstens 300 Zeilen, hart 500 (`scripts/rs-check.sh` bricht ab). Wächst eine Datei darüber, wird sie nach
   Begriffen geteilt, nicht nach Zeilennummern.
2. **Module heißen nach dem Fachbegriff** (`lauf.rs`, `abholen.rs`), nicht nach Technik (`utils`, `helpers`, `misc` gibt es nicht).
3. **Fachbegriffe bleiben deutsch** (Aktion, Gebiet, Lauf, Gruppe; Glossar in `docs/ARCHITEKTUR.md` §0), Namen und Kommentare im Code sind sonst
   englisch. Commit-Nachrichten und Doku sind deutsch.
4. Kein `unsafe` (im Arbeitsbereich verboten), `clippy -D warnings`, Rust fest auf der Version in `fm/rust-toolchain.toml`.
5. **Eine neue Abhängigkeit braucht einen Grund**, der im Commit steht. Erst Standardbibliothek und vorhandene Crates.
6. **Keine toten Pfade.** Was ersetzt ist, wird gelöscht, nicht auskommentiert und nicht hinter einen Schalter gelegt.
7. **Keine Workarounds.** Behoben wird die Ursache an der Stelle, an der sie entsteht. Passt eine Funktion nicht in die vorhandene Struktur,
   wird zuerst die Struktur geändert (eigener Pull Request), nicht angebaut. Zwingt ein fremdes Bauteil zu einem Umweg, entscheidet der
   Eigentümer; im Code steht dann, warum es ihn gibt und wann er wegkann.

## 4. Texte

1. **Jeder sichtbare Text kommt aus dem Katalog**: Fluent-Dateien unter `fm/crates/fm-app/i18n/<sprache>/`, **eine Datei je Bildschirm**
   (`gebiet.ftl`, `einstellungen.ftl`, …), damit zwei Pull Requests nie dieselbe Datei ändern müssen. Schlüssel: `bildschirm-was`
   (`gebiet-umbenennen`). Weblate liest die Dateien direkt.
2. Solange der Katalog noch nicht gebaut ist (`docs/FEATURES.md`, Abschnitt R), stehen neue Texte gesammelt in `fm-app/src/model/words.rs`,
   nicht verstreut in Ansichten.
3. Wie Texte klingen, regelt `docs/MANIFEST-DESIGN.md` §4.

## 5. Tests und Wahrheit

1. **Jeder neue Test bekommt eine Gegenprobe**: den Fehler absichtlich einbauen, der Test muss rot werden; dann zurück.
2. **Geprüft und ungeprüft ehrlich trennen.** Was nur in der Sandbox lief (nativ, workerd, Headless-Chromium), heißt so; echte Telefone
   sind etwas anderes.
3. „Flake“ ist keine Ursache. Ein Test, der mal rot ist, hat einen Grund; der wird gesucht und festgehalten.
4. Fehler im System findet zuerst die Simulation (`fm-sim`), Abläufe der Bench-Flow und der App-Flow.

## 6. Sicherheit und Datenschutz

1. Keine Geheimnisse ins Repo. Keine Standorte, Namen, Adressen, Tokens oder freien Texte in Logs, Berichten oder Diagnose.
2. Codes in Links stehen hinter `#`, damit sie in keinem Server-Log landen.
3. Die Produktion und alle alten Instanzen werden nie angefasst: Worker `flyer-map`, D1 `flyer-map-db` und alles mit
   `flyer-map-7*`, `flyer-map-unstable*`, `-beta`, `-staging`, `-admin-*`. Diese App läuft nur als `flyer-map-8` und
   `flyer-map-8-unstable` (je Worker, D1 `…-db`, KV `…-pieces`), dazu `flyer-map-8-unstable-karten` als Worker nur mit Kartendateien und
   ohne eigene Adresse. `flyer-map-8-karten` für Stabil entsteht erst, wenn der Eigentümer ihm eigens zugestimmt hat. Die Ziele legt nur
   `scripts/fm-edge-target.sh` fest.
