---
name: feature-bauen
description: Baut eine neue Funktion oder Regel von Flyer Map durch alle Schichten, vom Befehl in fm-domain über Rechte, Server und Gerät bis zur Oberfläche, mit Simulation und Gegenprobe. Verwenden, wenn etwas Neues gespeichert, entschieden oder mit anderen geteilt werden soll (neuer Befehl, neues Recht, neue Art von Daten, „Feature XY“), oder wenn ein Fehler in Regeln, Sync oder Rechten liegt.
---

# Funktion bauen

Eine Funktion entsteht von innen nach außen: erst die Regel, dann wer sie darf, dann der Weg dorthin, zuletzt die Ansicht. So steht jede
Regel genau einmal, und Gerät und Server entscheiden gleich (`docs/ARCHITEKTUR.md` §2, §4).

## 1. Klären

- Was kann die Person danach, in ihren Worten? Welche Rollen, welche Gebiete? Gibt es die Idee in v5 (Skill `v5-feature-neu-denken`)?
- Was ändert sich im Zustand einer Aktion: Welt (klein, immer da) oder Blatt eines Gebiets (groß, nach Bedarf)? Braucht es ein neues
  Ereignis oder reicht ein vorhandenes? Was kostet es im Gratis-Tarif (`docs/ARCHITEKTUR.md` §5a)?
- Gehört eine Entscheidung dem Eigentümer (Umfang, wer darf), vorher fragen.

## 2. Bauen, in dieser Reihenfolge

1. **Befehl und Ereignis** in `fm/crates/fm-domain/src/command.rs` (`Body`) und `event.rs`. Neue Felder verträglich (`#[serde(default)]`),
   weil ein gespeicherter Ausgang die nächste Version überstehen muss.
2. **Recht** in `fm/crates/fm-rights` (`Capability`, `decide`), falls ein neues nötig ist. Test in `fm-rights/tests/rights.rs` je Rolle.
3. **Regel** in `fm/crates/fm-domain/src/judge/<thema>.rs`: Form prüfen, Recht fragen (`Ctx`), Zustand ansehen, Ereignisse liefern.
   **Anwenden** in `state.rs`/`world.rs`/`sheet.rs` (`apply_event`). Keine Ein-/Ausgabe, keine Uhr außer der übergebenen.
4. **Tests im Kern**: Regeln in `fm-domain/tests/rules_*.rs` (erlaubt, verboten je Rolle, Grenzen), Wiedergabe in `apply.rs`.
5. **Server und Gerät** brauchen meist nichts Eigenes, weil beide `handle` rufen. Nur wenn der Live-Kanal oder ein Rahmen sich ändert:
   `fm-protocol`, `fm-aktion` (Tests in `fm-aktion/tests/`), `fm-client` (Tests in `fm-client/tests/device.rs`).
6. **Simulation**: wo die Funktion Daten zwischen Geräten bewegt, sie in `fm-sim` mitlaufen lassen (`fm-sim/tests/convergence.rs`).
7. **Ansicht** über `Core` und `Device::may`/`check`, nach Skill `oberflaeche-bauen`.

## 3. Beweisen

- **Gegenprobe für jeden neuen Test**: den Fehler absichtlich einbauen (Bedingung umdrehen, Recht weglassen, Ereignis nicht anwenden),
  Test ausführen, er muss rot werden, zurückbauen. Im Pull Request nennen, welche Gegenproben gemacht wurden.
- `cd fm && cargo test -p fm-domain` zuerst, dann der ganze Skill `pruefen`.
- Geht es um Rechte, Anmeldung, Standort oder neue Routen: Skill `sicherheit-pruefen`.

## 4. Abschließen

`docs/FEATURES.md` nachführen (Kürzel vergeben oder übernehmen und im Code-Kommentar nennen), `docs/ARCHITEKTUR.md`, falls sich am Bau
etwas ändert. Dann Skill `pull-request`. Große Funktionen als Stapel: Kern, Server/Gerät, Ansicht.
