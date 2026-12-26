# Flyer Map

Mobile Web-App (PWA), mit der eine Gruppe Flyer verteilt: Gebiete auf der Karte, Häuser und Straßen darin, wer wo schon war, gleichzeitig
und auch offline. Eigener Code ist Rust (`fm/`), die Karte MapLibre GL JS, der Server Cloudflare im kostenlosen Tarif. In Arbeit ist
Version 8. Code und Tests sind die Wahrheit, danach die Dokumente unten, zuletzt diese Datei.

Der Eigentümer spricht Deutsch und testet auf dem Telefon. Antworte deutsch, kurz und ohne unnötigen Fachjargon.

## Was gilt

- **Qualität vor Menge und Tempo.** Ein Thema je Pull Request, dafür vollständig. Keine Workarounds, keine Anbauten, keine Riesendateien.
- **Rust ist Standard.** Neues in JavaScript oder TypeScript nur für die Ausnahmen in `docs/MANIFEST-TECHNIK.md` §1, etwa die Brücke zu
  MapLibre. „Geht in TypeScript schneller“ ist kein Grund.
- **Version 5 ist Ideenquelle, kein Codelager.** Funktionen werden verstanden, verbessert und in Rust neu gebaut, nie kopiert oder übersetzt.
- **Sichtbare Texte** kommen aus dem Textsystem (`docs/MANIFEST-TECHNIK.md` §4), nie verstreut aus dem Code.
- **Neue oder umgebaute Oberflächen** beginnen mit Skizzen zur Auswahl. Gebaut wird, was der Eigentümer gewählt hat.
- **Rechte entscheidet der Server.** Jede Fach- und Rechteregel steht genau einmal, in `fm-domain` bzw. `fm-rights`.
- **Keine Geheimnisse im Repo**, keine Standorte, Namen, Adressen, Tokens oder freien Texte in Logs, Diagnose und Berichten.
- **Produktion und alte Instanzen bleiben unberührt**: Worker `flyer-map`, D1 `flyer-map-db`, Version 7 (`flyer-map-7*`), alles mit
  `flyer-map-unstable*`, `-beta`, `-staging`, `-admin-*`. Diese App läuft als `flyer-map-8` (Stabil, aus `main`)
  und `flyer-map-8-unstable` (Testlink, aus dem zuletzt geprüften Pull Request), dazu `flyer-map-8-unstable-karten` nur mit Kartendateien.
- **Ehrlich melden**: Geprüftes und Ungeprüftes trennen. „Flake“ ist keine Ursache.
- **Fragen**, wenn etwas schwer rückgängig zu machen ist oder Bedienung, Aussehen oder Umfang betrifft. Sonst entscheiden und es sagen.

## Branches

- `main` ist immer der neueste Stand. Alles kommt per Pull Request dorthin, auch gestapelt.
- Mergen darf Claude selbst, sobald ein getrennter Prüfer (Agent `qualitaets-pruefer`, Opus 5.6) freigegeben hat und die Prüfungen grün sind.
- `stable/v…` sind versionierte Sicherungen von `main`, `referenz/v5` ist Version 5.7 (Build 1675). Beide werden nie verändert.

## Wo was steht

| Frage | Ort |
| --- | --- |
| Regeln für Code | `docs/MANIFEST-TECHNIK.md`, vor jeder Arbeit am Code lesen |
| Regeln für die Oberfläche | `docs/MANIFEST-DESIGN.md`, vor jeder Arbeit an der Oberfläche lesen |
| Aufbau, Glossar, feste Entscheidungen | `docs/ARCHITEKTUR.md` |
| Was es gibt, was fehlt, Kürzel wie `P8` | `docs/FEATURES.md` |
| Abläufe | `.claude/skills/<name>/SKILL.md` |
| Prüfer mit eigenem Blick | `.claude/agents/` |

Passt ein Skill zur Aufgabe, zuerst ihn laden, ohne dass der Eigentümer ihn nennen muss. Werkzeuge ohne Skill-Unterstützung lesen die
`SKILL.md` direkt.

| Aufgabe | Skill |
| --- | --- |
| Neue Funktion, Regel, Recht, Fehler im Sync | `feature-bauen` |
| Bildschirm, Menü, Liste, Knopf, Layout | `oberflaeche-bauen` |
| „Wie in v5“, Funktion zurückholen | `v5-feature-neu-denken` |
| Ruckeln, Straßen-Engine, D1- oder Tarifverbrauch | `leistung-verbessern` |
| Rechte, Anmeldung, Standort, Angriffsfläche | `sicherheit-pruefen` |
| Diagnose-Bericht, „geht auf dem Handy nicht“ | `diagnose-auswerten` |
| Fertig melden, vor dem Commit | `pruefen` |
| Branch, Pull Request, Stapel, Konflikt, Merge, Stable | `pull-request` |
| Regel oder Skill ändern | `skills-pflegen` |
| Von Hand ausliefern oder zur vorigen Version zurückgehen, nur auf Wunsch des Eigentümers | `deploy` |

## Projektseite

Auf der [Projektseite](https://claude.ai/artifact/HsUG15zTpcyeHfnuKESCSt) stehen Fortschritt, Skizzen und die Wahl des Eigentümers. Was er dort
eingibt, weckt niemanden: vor Arbeit an der Oberfläche seine Wahl und Nachrichten lesen, nach fertiger Arbeit den eigenen Stand
eintragen. Wie, steht im Projekt unter `/mnt/project-files/projektseite/ANLEITUNG.md`.

Der [Entwicklungsplan](https://claude.ai/artifact/JQiSb4s52X8eebsSfRwCjT) ordnet die Arbeit in acht Etappen. Eine neue beginnt erst, wenn das
Tor der vorigen bestanden ist, außer dem, was dort unter „Was parallel läuft“ steht.

## Befehle

```bash
scripts/rs-setup.sh && npm ci         # einmal je Umgebung
scripts/rs-check.sh                   # Dateilängen, Format, Clippy, Tests, Ringe
scripts/fm-web-build.sh --release     # App nach dist-fm/, Voraussetzung für die Browser-Prüfungen
node scripts/fm-web-serve.mjs         # ansehen: http://localhost:8170 (?debug, ?diag=1, ?baukasten)
```

Browser-, Server- und Leistungsprüfungen stehen im Skill `pruefen`, ebenso die Eigenheiten der Cloud-Umgebung.
