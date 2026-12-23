# Flyer Map

Eine mobile Web-App (PWA), mit der eine Gruppe Flyer verteilt: Gebiete auf der Karte, Häuser und Straßen darin, wer wo schon war. Mehrere
Personen arbeiten gleichzeitig am selben Stand, auch mit schlechtem Netz.

`main` wird als eigene Instanz `flyer-map-8` ausgeliefert. Version 7 läuft unverändert weiter: https://flyer-map-7.flyer-map.workers.dev

## Wo was steht

- `AGENTS.md`: Regeln und Wegweiser für die Arbeit am Code (`CLAUDE.md` importiert sie)
- `docs/ARCHITEKTUR.md`: wie das System gebaut ist, Glossar
- `docs/FEATURES.md`: was die App kann und was noch kommt
- `docs/MANIFEST-DESIGN.md`, `docs/MANIFEST-TECHNIK.md`: verbindliche Regeln für Oberfläche und Code
- `fm/`: der Rust-Arbeitsbereich (App, Server, geteilter Kern)

## Branches

- `main`: der neueste Stand. Änderungen nur per Pull Request.
- `stable/v…`: Sicherungen von `main` zu einer Version, werden nie verändert.
- `referenz/v5`: Version 5.7 (Build 1675), nur zum Nachschlagen.

## Bauen und prüfen

```bash
scripts/rs-setup.sh                   # einmal
npm ci
scripts/rs-check.sh                   # Format, Clippy, Tests, Ringe, Dateilängen
scripts/fm-web-build.sh --release     # die App nach dist-fm/
node scripts/fm-e2e/bench-flow.mjs    # Abläufe im Headless-Chromium
scripts/fm-edge-local.sh              # Server und App lokal in workerd
```
