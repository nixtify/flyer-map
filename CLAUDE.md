# Flyer Map

Mobile Web-App (PWA) zum Verteilen von Flyern auf einer Karte: Gebiete, Häuser und Straßen darin, wer wo schon war, mehrere Personen
gleichzeitig, auch offline. Alles Eigene ist Rust (`fm/`, 20 Crates in drei Ringen), die Karte ist MapLibre GL JS, der Server läuft auf
Cloudflare im kostenlosen Tarif. Arbeitsstand: Version 8 entsteht (Version 7 poliert plus der Umfang von v5). Code und Tests sind die Wahrheit.

Der Eigentümer spricht Deutsch und testet auf dem Telefon. Antworten an ihn: deutsch, kurz, ohne Fachjargon, wo er nicht nötig ist.

## Wegweiser

| Wann | Lesen |
| --- | --- |
| Vor jeder Arbeit am Code | `docs/MANIFEST-TECHNIK.md` (Rust zuerst, Ringe, Dateien, Texte, Tests) |
| Vor jeder Arbeit an der Oberfläche | `docs/MANIFEST-DESIGN.md`, danach jede Regel abprüfen |
| Wie das System gebaut ist, Glossar | `docs/ARCHITEKTUR.md` |
| Was es gibt, was fehlt, Kürzel wie `P8` | `docs/FEATURES.md`; abgenommen wird im GitHub-Issue #133 |
| Wie etwas in Version 5 war | Branch `v5` (Build 5.7.1675), nur als Ideenquelle |

Die Arbeitsabläufe stehen als Skills in `.claude/skills/`, die Prüf-Agenten in `.claude/agents/`.

## Arbeitsweise

- **Ein Thema je Sitzung, das aber ganz.** Ein Bildschirm, eine Funktion, ein Fehler. Erst alles sammeln, was dazugehört (Code, v5,
  `docs/FEATURES.md`, Plattform), dann vollständig bauen statt das Nötigste. Was außerhalb des Themas auffällt, wird notiert, nicht
  nebenbei umgebaut.
- **Vor größeren Änderungen** den Plan in wenigen Sätzen nennen. Fragen nur, wenn eine Entscheidung schwer rückgängig zu machen ist oder
  dem Eigentümer gehört (Bedienung, Umfang, Aussehen).
- **Fertig heißt geprüft**: die Prüfkette ist grün, neue Tests haben eine Gegenprobe, Oberflächen sind auf 360 px angesehen. Was nicht
  geprüft werden konnte (echte Telefone, iOS), wird genannt.
- **Doku im selben Pull Request**: ändert sich Architektur oder Funktionsumfang, werden `docs/ARCHITEKTUR.md` bzw. `docs/FEATURES.md`
  mitgeändert. Keine Stand-Logs und keine Geschichte in der Doku; die steht in Git.
- **Skills, Manifeste und diese Datei** ändert Claude nur nach Freigabe des Eigentümers (Skill `skills-pflegen`).

## Harte Regeln

- **Produktion und alte Instanzen nie anfassen**: Worker `flyer-map`, D1 `flyer-map-db`, alles mit `flyer-map-unstable*`, `-beta`, `-staging`,
  `-admin-*`. Diese App läuft nur als `flyer-map-7`. Version 5 lebt auf `main` und wird hier nicht geändert. Ein Hook blockt wrangler gegen
  diese Namen.
- **Nur per Pull Request auf `latest`.** Nie direkt auf `latest`, `main`, `unstable` oder `v5` pushen (Hook). Jeder Merge in `latest`
  liefert auf `flyer-map-7` aus.
- **Rechte entscheidet der Server**; jede Fach- und Rechteregel steht genau einmal in `fm-domain` bzw. `fm-rights`.
- **Keine Geheimnisse ins Repo**; keine Standorte, Namen, Adressen, Tokens oder freien Texte in Logs, Diagnose oder Berichte.
- **Ehrlich**: Geprüftes und Ungeprüftes trennen, „Flake“ ist keine Ursache, nichts als erledigt melden, was nicht gelaufen ist.

## Befehle

```bash
scripts/rs-setup.sh                   # einmal: wasm32-Ziel, wasm-bindgen-cli und worker-build passend zu fm/Cargo.lock
npm ci                                # MapLibre GL JS und wrangler; Browser-Tests brauchen Playwright mit Chromium (global)
scripts/rs-check.sh                   # Dateilängen, Format, Clippy, Tests, Ringe
scripts/fm-web-build.sh --release     # App nach dist-fm/ (Debug-Bau ist für die Zeitgrenzen der Browser-Tests zu langsam)
node scripts/fm-e2e/bench-flow.mjs    # Abläufe der App in Headless-Chromium, Probe-Aktion, 360/390/820/1280 px
node scripts/fm-e2e/design-check.mjs  # Design-Manifest automatisch (SHOTS=/ordner für Bildschirmfotos)
node scripts/fm-e2e/measure.mjs       # Antippen bis Farbe und Blockaden, CPU vierfach gedrosselt
scripts/fm-edge-local.sh              # Server und App lokal in workerd: Rand-Flow und App-Flow
node scripts/fm-web-serve.mjs         # dist-fm ansehen auf http://localhost:8170 (?debug, ?diag=1, ?baukasten)
```

Getrennte Target-Verzeichnisse halten Bauten auseinander: `CARGO_TARGET_DIR`, `FM_WASM_TARGET_DIR`, `FM_NATIVE_TARGET_DIR`.
Einen einzelnen Test zuerst: `cd fm && cargo test -p <crate> <name>`.

## Bekannte Eigenheiten der Umgebung

- Kann rustup die feste Version aus `fm/rust-toolchain.toml` nicht laden (Cloud-Sandbox ohne Zugang zu static.rust-lang.org), ist
  sie oft schon als `stable` installiert: `rustc +stable --version` vergleichen, dann mit `RUSTUP_TOOLCHAIN=stable` arbeiten.

- Ausliefern geht aus der Cloud-Sandbox nicht (der Proxy ersetzt wranglers eigenes Token); es läuft über GitHub Actions
  (`.github/workflows/fm7-deploy.yml`).
- Overpass ist aus der Sandbox meist nicht erreichbar; die Probe-Aktion nimmt eine erfundene Quelle (`fm-maps`, `made_up`).
- `measure.mjs` reißt die 150-ms-Grenze in Headless-Chromium gelegentlich, weil WebGL dort in Software läuft; das ist kein App-Fehler,
  solange das Profil die Zeit in „(program)“ zeigt.
