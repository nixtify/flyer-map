---
name: pruefen
description: Führt die Prüfkette von Flyer Map aus (Rust-Prüfungen, Bau, Browser-Abläufe, Design-Check, workerd) passend zur Änderung, macht Gegenproben für neue Tests und meldet ehrlich, was geprüft ist und was nicht. Verwenden vor jedem Commit oder Pull Request und immer, wenn eine Änderung als fertig gemeldet werden soll.
---

# Prüfen

„Fertig“ heißt: die passenden Prüfungen sind gelaufen und grün, und es ist klar gesagt, was keine Prüfung hier zeigen kann.

## 1. Was laufen muss

Immer:

```bash
scripts/rs-check.sh                   # Dateilängen (300 weich, 500 hart), Format, Clippy -D warnings, alle Tests, Ringe
```

Je nach Änderung zusätzlich:

| Geändert | Prüfung |
| --- | --- |
| Oberfläche, CSS, `fm-app` | `scripts/fm-web-build.sh --release`, dann `node scripts/fm-e2e/bench-flow.mjs` und `node scripts/fm-e2e/design-check.mjs` |
| Gesten, Karte, Leistung | dazu `node scripts/fm-e2e/measure.mjs` und `node scripts/fm-e2e/measure-city.mjs` (eine ganze Stadt: 0 Neuaufbauten im Stillstand) |
| Server, Sync, Anmelden, `fm-edge`, `fm-directory`, `fm-aktion` | `scripts/fm-edge-local.sh` (Rand-Flow und App-Flow in workerd) |
| Rechte, Anmeldung, neue Routen, Standort | dazu Skill `sicherheit-pruefen` |
| Hooks, Skripte zum Ausliefern | `node --test '.claude/hooks/*.test.mjs' 'scripts/*.test.mjs'` |
| Nur Doku, Skills | genannte Pfade und Befehle gibt es (`ls`, `git grep`) |

Bauten dauern Minuten: großzügige Zeitgrenzen setzen und nicht abbrechen, weil es still ist. Erst die billigen Prüfungen, dann die
teuren; schlägt eine fehl, zuerst sie lösen.

## 2. Gegenprobe

Jeder neue oder geänderte Test: den Fehler, den er fangen soll, absichtlich einbauen, Test ausführen (er muss rot werden, an der
erwarteten Stelle), zurückbauen. Mehrere unabhängige Fehler auf einmal im Bench-Flow: `KEEP_GOING=1 node scripts/fm-e2e/bench-flow.mjs`
nennt jede rote Prüfung. Eine Gegenprobe, die grün bleibt, heißt: der Test prüft es nicht; dann den Test verbessern.

## 3. Wenn etwas rot ist

- Die Ursache suchen, nicht neu starten, bis es grün ist. „Flake“ ist keine Ursache; ein Test, der mal rot ist, hat einen Grund.
- Bekannte Eigenheit: `measure.mjs` reißt die 150-ms-Grenze in Headless-Chromium gelegentlich, weil WebGL dort in Software läuft.
  Mit `PROFILE=1` nachsehen: liegt die Zeit in „(program)“ und nicht in Rust/Wasm, ist es die Umgebung; das so melden.
- Overpass und das Ausliefern gehen aus der Cloud-Sandbox nicht; das ist kein Fehler der Änderung.

## 4. Melden

Im Pull Request und an den Eigentümer, getrennt:

- **Geprüft**: welche Befehle grün liefen, welche Gegenproben gemacht wurden.
- **Nicht geprüft**: was nur ein echtes Telefon zeigt (iOS, Vibration, Ton, Daumenreichweite, echtes Netz), was nicht lief und warum.

Vor jedem Merge prüft zusätzlich der Agent `qualitaets-pruefer`, bei geänderten Ansichten auch `design-pruefer` (Skill `pull-request`).

## 5. Eigenheiten der Umgebung

- Chromium kann, was Safari nicht kann (etwa Vibrieren). Neue Browser-APIs immer auch ohne sie prüfen, wie Abschnitt 13 im Bench-Flow.
- Kann rustup die feste Version aus `fm/rust-toolchain.toml` nicht laden, `rustc +stable --version` vergleichen. Ist es dieselbe, mit
  `RUSTUP_TOOLCHAIN=stable` arbeiten.
- Getrennte Target-Verzeichnisse halten Bauten auseinander: `CARGO_TARGET_DIR`, `FM_WASM_TARGET_DIR`, `FM_NATIVE_TARGET_DIR`.
- Der Bench-Flow braucht den Release-Bau, ein Debug-Bau reißt seine Zeitgrenzen. Er und `design-check.mjs` speichern mit `SHOTS=/ordner` Bilder.
- Einen einzelnen Test zuerst: `cd fm && cargo test -p <crate> <name>`.
- Der Offline-Schalter von Playwright stellt einen Neustart ohne Netz nicht verlässlich nach. Der App-Flow beendet dafür den Server.
- Die Probe-Aktion nimmt eine erfundene Kartenquelle (`fm-maps`, `made_up`), den echten Weg über Overpass prüft sie nicht.
