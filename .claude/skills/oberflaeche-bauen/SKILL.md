---
name: oberflaeche-bauen
description: Baut oder überarbeitet einen Bildschirm, ein Blatt, ein Fenster oder ein Bedienelement der Flyer-Map-App (fm-app, Leptos, CSS) vollständig nach dem Design-Manifest, mit Bildschirmfotos und design-check. Verwenden, wenn der Eigentümer eine Ansicht bauen, ausbauen, schöner oder bedienbarer haben will („der Screen sieht schlecht aus“, „bau die Einstellungen aus“, „Theming“, „Knöpfe“, „Layout“, „UI“).
---

# Oberfläche bauen

Ein Bildschirm je Auftrag, der aber ganz. „Ausbauen“ heißt: alles, was zu diesem Thema gehört, nicht das Nötigste. Beispiel Theming:
nicht nur Hell/Dunkel, sondern Farbthemen, OLED-Schwarz, eigene Farbe, Kontrast, und wie das in Einstellungen, Karte und Statusfarben wirkt.

## 1. Sammeln, bevor gebaut wird

1. `docs/MANIFEST-DESIGN.md` ganz lesen, dazu die [UI-Vorgaben](https://claude.ai/artifact/AJFxXzrRsTztPBLei27qaS): das Bedienkonzept aus den
   Skizzen, die der Eigentümer gewählt hat (`read` der Claude-Docs-Werkzeuge). Was bis zum Umbau einer Ansicht gilt, steht in der
   Einleitung des Manifests. Sind die UI-Vorgaben nicht erreichbar, das sagen und nicht aus dem Gedächtnis bauen.
2. Den heutigen Stand lesen: die Ansicht in `fm/crates/fm-app/src/screens/`, ihren Zustand in `src/app/state.rs`, ihr CSS in
   `fm/crates/fm-app/style/`, die Bausteine in `src/ui/` (Knopf, Feld, Blatt, Fläche, Rückmeldung, Symbole).
3. Den heutigen Stand **ansehen**: bauen und Bildschirmfotos machen (Abschnitt 4), 360 px hell und dunkel. Erst sehen, dann urteilen.
4. Nachsehen, was es dazu gab und gibt: `docs/FEATURES.md` (Kürzel, offene Punkte), die Entsprechung in v5 (Skill
   `v5-feature-neu-denken`), was die Plattform kann (Material 3 Expressive, Browser-APIs).
5. Eine Liste schreiben: was der Bildschirm am Ende alles kann und zeigt, und was davon am häufigsten gebraucht wird.

Gibt es in der Umgebung die Skills `noctalia-tool-family` und `make-interfaces-feel-better`, für das Aussehen dazunehmen. Vom ersten gilt nur
die Gestaltung, nicht GTK oder der Aufbau als Desktop-Programm.

## 2. Skizzen zur Auswahl

Für Handy- und PC-Aufbau, Suche, Einladen und Markieren ist die Richtung gewählt: dort gelten die UI-Vorgaben, geändert durch
`docs/MANIFEST-DESIGN.md` §0a. Die Anordnung ist noch nicht abgenommen: erst den Prototyp auf der Projektseite überarbeiten und bestätigen
lassen, dann bauen. Bei jeder anderen neuen oder umgebauten Ansicht zuerst zwei bis drei Skizzen, die sich in der Anordnung unterscheiden,
nicht nur in Farben. Jede auf 360 px und auf dem Desktop, mit echten deutschen Texten und einer langen Liste. Dazu ein Satz, was sie gut
kann und was sie kostet, und eine Empfehlung. Skizzen sind HTML auf der Projektseite (`AGENTS.md`) und werden nie in die App kopiert. Dort
zuerst nachsehen, ob es für diese Ansicht schon Skizzen oder eine Wahl gibt. Der Eigentümer wählt, dann wird gebaut. Kleine Korrekturen an
einer bestehenden Ansicht brauchen keine Skizze.

## 3. Bauen

Woran der Eigentümer jede Ansicht misst (`docs/MANIFEST-DESIGN.md` §0a): Karte hat Vorrang, wenige Handgriffe, keine gestapelten Knöpfe, keine
Werbe- oder Erklärtexte, auf dem Handy Kachelmenü statt Reiter.

- **Nur Ansicht.** Was angeboten wird, sagen `Device::may`/`Device::check` (`fm-client/src/view.rs`); eine neue Regel gehört in den Kern
  (Skill `feature-bauen`), nie in die Ansicht.
- **Bausteine aus `src/ui/` benutzen.** Fehlt einer, ihn dort als Baustein anlegen und in `?baukasten` zeigen, keine Einzelanfertigung.
- **Werte nur aus den Tokens** (`style/00-tokens.css`): Farben, Radien, Abstände im 4-px-Raster, Bewegung nur `transform`/`opacity`.
- **Texte** nach `docs/MANIFEST-DESIGN.md` §4 (Wörter, keine Sätze, Du-Form) und an den Ort, den `docs/MANIFEST-TECHNIK.md` §4 nennt.
- **Dateien klein halten**: eine Ansicht über 300 Zeilen wird nach Teilen geteilt (`screens/<thema>/mod.rs` plus Teile).
- Ein neuer Ablauf bekommt einen Abschnitt im Bench-Flow (`scripts/fm-e2e/bench-flow.mjs`), ein neues Blatt oder Fenster einen `step(…)`
  in `scripts/fm-e2e/design-check.mjs`, damit beide es künftig mitprüfen.

## 4. Ansehen

```bash
scripts/fm-web-build.sh --release
SHOTS=/tmp/shots node scripts/fm-e2e/design-check.mjs    # jedes Blatt und Fenster: 360, 390, 1280 px, hell und dunkel
SHOTS=/tmp/shots node scripts/fm-e2e/bench-flow.mjs      # dazu die Abläufe
```

Die Bilder mit dem Read-Werkzeug öffnen und wirklich ansehen: 360 px hell und dunkel jeder geänderten Ansicht. Fragen dabei: Passt jede
Reihe? Ist etwas abgeschnitten, gequetscht, verdeckt? Stimmen Abstände und Höhen? Würde der Eigentümer das am Telefon mit dem Daumen
treffen? Was nicht stimmt, beheben und neu ansehen.

## 5. Prüfen und abschließen

1. `design-check.mjs` und `bench-flow.mjs` grün, dann die Checkliste aus `docs/MANIFEST-DESIGN.md` §8 Punkt für Punkt.
2. Den Agenten `design-pruefer` mit den geänderten Ansichten, der gewählten Skizze und dem passenden
   Abschnitt der UI-Vorgaben im Wortlaut beauftragen; Befunde beheben oder begründet ablehnen.
3. Weiter mit Skill `pruefen` (ganze Prüfkette) und Skill `pull-request`. Im Pull Request die Bildschirmfotos der 360-px-Ansicht nennen
   und was nur auf einem echten Telefon zu sehen ist (Vibration, Daumenreichweite, iOS-Safari).
