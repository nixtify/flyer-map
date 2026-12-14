---
name: oberflaeche-bauen
description: Baut oder überarbeitet einen Bildschirm, ein Blatt, ein Fenster oder ein Bedienelement der Flyer-Map-App (fm-app, Leptos, CSS) vollständig nach dem Design-Manifest, mit Bildschirmfotos und design-check. Verwenden, wenn der Eigentümer eine Ansicht bauen, ausbauen, schöner oder bedienbarer haben will („der Screen sieht schlecht aus“, „bau die Einstellungen aus“, „Theming“, „Knöpfe“, „Layout“, „UI“).
---

# Oberfläche bauen

Ein Bildschirm je Auftrag, der aber ganz. „Ausbauen“ heißt: alles, was zu diesem Thema gehört, nicht das Nötigste. Beispiel Theming:
nicht nur Hell/Dunkel, sondern Farbthemen, OLED-Schwarz, eigene Farbe, Kontrast, und wie das in Einstellungen, Karte und Statusfarben wirkt.

## 1. Sammeln, bevor gebaut wird

1. `docs/MANIFEST-DESIGN.md` ganz lesen. Seine Regeln gelten ohne Ausnahme.
2. Den heutigen Stand lesen: die Ansicht in `fm/crates/fm-app/src/screens/`, ihren Zustand in `src/app/state.rs`, ihr CSS in
   `fm/crates/fm-app/style/`, die Bausteine in `src/ui/` (Knopf, Feld, Blatt, Fläche, Rückmeldung, Symbole).
3. Den heutigen Stand **ansehen**: bauen und Bildschirmfotos machen (Abschnitt 3), 360 px hell und dunkel. Erst sehen, dann urteilen.
4. Nachsehen, was es dazu gab und gibt: `docs/FEATURES.md` (Kürzel, offene Punkte), die Entsprechung in v5 (Skill
   `v5-feature-neu-denken`), was die Plattform kann (Material 3 Expressive, Browser-APIs).
5. Eine Liste schreiben: was der Bildschirm am Ende alles kann und zeigt. Gehört eine Entscheidung dem Eigentümer (Umfang, Bedienung,
   Aussehen, etwas fällt weg), ihn fragen, mit zwei bis drei konkreten Möglichkeiten. Sonst den Plan in wenigen Sätzen nennen und bauen.

## 2. Bauen

- **Nur Ansicht.** Was angeboten wird, sagen `Device::may`/`Device::check` (`fm-client/src/view.rs`); eine neue Regel gehört in den Kern
  (Skill `feature-bauen`), nie in die Ansicht.
- **Bausteine aus `src/ui/` benutzen.** Fehlt einer, ihn dort als Baustein anlegen und in `?baukasten` zeigen, keine Einzelanfertigung.
- **Werte nur aus den Tokens** (`style/00-tokens.css`): Farben, Radien, Abstände im 4-px-Raster, Bewegung nur `transform`/`opacity`.
- **Texte** nach `docs/MANIFEST-DESIGN.md` §4 (Wörter, keine Sätze, Du-Form) und an den Ort, den `docs/MANIFEST-TECHNIK.md` §4 nennt.
- **Dateien klein halten**: eine Ansicht über 300 Zeilen wird nach Teilen geteilt (`screens/<thema>/mod.rs` plus Teile).
- Ein neuer Ablauf bekommt einen Abschnitt im Bench-Flow (`scripts/fm-e2e/bench-flow.mjs`), ein neues Blatt oder Fenster einen `step(…)`
  in `scripts/fm-e2e/design-check.mjs`, damit beide es künftig mitprüfen.

## 3. Ansehen

```bash
scripts/fm-web-build.sh --release
SHOTS=/tmp/shots node scripts/fm-e2e/design-check.mjs    # jedes Blatt und Fenster: 360, 390, 1280 px, hell und dunkel
SHOTS=/tmp/shots node scripts/fm-e2e/bench-flow.mjs      # dazu die Abläufe
```

Die Bilder mit dem Read-Werkzeug öffnen und wirklich ansehen: 360 px hell und dunkel jeder geänderten Ansicht. Fragen dabei: Passt jede
Reihe? Ist etwas abgeschnitten, gequetscht, verdeckt? Stimmen Abstände und Höhen? Würde der Eigentümer das am Telefon mit dem Daumen
treffen? Was nicht stimmt, beheben und neu ansehen.

## 4. Prüfen und abschließen

1. `design-check.mjs` und `bench-flow.mjs` grün, dann die Checkliste aus `docs/MANIFEST-DESIGN.md` §8 Punkt für Punkt.
2. Bei einem ganzen Bildschirm oder mehreren Ansichten den Agenten `design-pruefer` mit den geänderten Ansichten beauftragen; seine
   Befunde beheben oder begründet ablehnen.
3. Weiter mit Skill `pruefen` (ganze Prüfkette) und Skill `pull-request`. Im Pull Request die Bildschirmfotos der 360-px-Ansicht nennen
   und was nur auf einem echten Telefon zu sehen ist (Vibration, Daumenreichweite, iOS-Safari).
