---
name: v5-feature-neu-denken
description: Holt eine Funktion oder Bedienidee aus Flyer Map Version 5 (Branch referenz/v5, Build 5.7.1675, TypeScript/React) und entwirft sie neu auf der Rust-Architektur von heute, statt sie zu übersetzen. Verwenden, wenn der Eigentümer sagt „wie in v5“, „das hatten wir früher“, eine v5-Funktion wiederhaben will, oder bevor ein Punkt aus docs/FEATURES.md Abschnitt V gebaut wird.
---

# v5-Funktion neu denken

Version 5 ist die Ideenquelle: Bedienung und Umfang waren gut, der Code passt nicht zu heute. Genommen wird die Idee, gebaut wird neu.
Kein kopierter Code, kein 1:1-Port nach Rust, keine TypeScript-Brücke für eigene Funktionen, keine Byte-Gleichheit mit dem alten Code, keine alten Namen oder Datenmodelle (Ops, Cursor, Räume, RxDB) übernehmen.

## 1. In v5 finden

Der Branch `referenz/v5` (Version 5.7, Build 1675) wird nur gelesen, nie ausgecheckt oder geändert.

```bash
git fetch origin referenz/v5                           # falls er lokal fehlt
git grep -n -i "<begriff>" origin/referenz/v5 -- src worker      # suchen
git show origin/referenz/v5:src/v5/app/<datei>                   # lesen
git ls-tree -r --name-only origin/referenz/v5 -- src/v5/app      # Überblick
```

Wo was lag: `src/v5/app/` Oberfläche (React) und Abläufe, `src/pwa/` Installieren, Start, Update, `src/v5/engine/` Straßen-Engine,
`src/v5/store/` Speicher, `src/v5/notes/` Notizen, `src/v5/diag/` Diagnose, `src/organization/` Konten und Rechte, `worker/` der Server,
`docs/` die damalige Doku (Produkt, Entscheidungen). Die Kopfkommentare der Dateien sagen meist in einem Satz, was sie tun.

## 2. Die Idee aufschreiben

Kurz, für den Eigentümer lesbar, bevor etwas gebaut wird:

- **Was die Person damit tun konnte** (Bedienung, Schritte, was sie sah), nicht wie es programmiert war.
- **Was daran gut war** und was nicht (Rückmeldungen des Eigentümers, Fehler, die es gab).
- **Was heute schon da ist**: in `docs/FEATURES.md` und im Code nachsehen; oft gibt es einen Teil schon.

## 3. Neu entwerfen

- **Wo lebt es heute?** Regel und Recht im Kern (`fm-domain`, `fm-rights`), gemeinsame Daten im Protokoll der Aktion, reine Gerätesachen
  (Aussehen, Ton) als Einstellung auf dem Gerät, Ansicht in `fm-app`. Die Ringe gelten (`docs/MANIFEST-TECHNIK.md` §2).
- **Besser machen**: was passt zur heutigen Bedienung (Suche als Navigation, Marker, Werkbank, Seiten und Fenster,
  `docs/MANIFEST-DESIGN.md`)? Was ist heute einfacher, weil der Kern geteilt ist (das Gerät weiß vorab, was der Server erlaubt)?
- **Abweichungen von v5 nennen**, mit Grund. Fällt etwas weg oder ändert sich die Bedienung spürbar, fragt Claude den Eigentümer.
- Was zum Gratis-Tarif passen muss (`docs/ARCHITEKTUR.md` §5a), vorher durchrechnen.

## 4. Bauen

Mit Skill `feature-bauen` (Regeln, Daten, Sync) und Skill `oberflaeche-bauen` (Ansicht). Im Code-Kommentar steht „(as v5)“ und das Kürzel
aus `docs/FEATURES.md`; der Punkt wird dort von Abschnitt V nach A verschoben.
