# Flyer Map

Eine mobile Web-App (PWA), mit der eine Gruppe Flyer verteilt: Gebiete auf der Karte, Häuser und Straßen darin, wer wo schon war. Mehrere
Personen arbeiten gleichzeitig am selben Stand, auch mit schlechtem Netz.

Testinstanz: https://flyer-map-7.flyer-map.workers.dev (jeder Merge in `latest` wird dorthin ausgeliefert).

## Wo was steht

- `CLAUDE.md`: Regeln, Befehle und Wegweiser für die Arbeit am Code (für Menschen und KI)
- `docs/ARCHITEKTUR.md`: wie das System gebaut ist, Glossar
- `docs/FEATURES.md`: was die App kann und was noch kommt
- `docs/MANIFEST-DESIGN.md`, `docs/MANIFEST-TECHNIK.md`: verbindliche Regeln für Oberfläche und Code
- `fm/`: der Rust-Arbeitsbereich (App, Server, geteilter Kern)

## Branches

- `latest`: die aktuelle Entwicklung (Version 8). Arbeit nur per Pull Request.
- `v5`: Version 5.7 (Build 1675), als Nachschlagewerk für Funktionen von damals.
- `main`: Version 5 in Produktion; wird von hier aus nicht angefasst.

## Bauen und prüfen

```bash
scripts/rs-setup.sh                   # einmal
npm ci
scripts/rs-check.sh                   # Format, Clippy, Tests, Ringe, Dateilängen
scripts/fm-web-build.sh --release     # die App nach dist-fm/
node scripts/fm-e2e/bench-flow.mjs    # Abläufe im Headless-Chromium
scripts/fm-edge-local.sh              # Server und App lokal in workerd
```
