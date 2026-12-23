---
name: diagnose-auswerten
description: Wertet einen Diagnose-Bericht (JSON aus Einstellungen → Diagnose → „Bericht kopieren“) oder eine Fehlermeldung des Eigentümers vom Telefon aus, findet die Ursache im Code und behebt sie mit Test. Verwenden, wenn der Eigentümer einen Bericht, Log oder Screenshot schickt oder schreibt, dass etwas auf dem Handy nicht geht („geht nicht“, „hängt“, „keine Straßen“, „Verbindung bricht ab“).
---

# Diagnose auswerten

Der Eigentümer testet auf dem Telefon, Claude sieht nur den Bericht. Ziel: die wirkliche Ursache, belegt, und ein Test, der sie künftig
fängt. Keine Vermutung als Ursache melden.

## 1. Den Bericht lesen

Aufbau (`fm/crates/fm-diag/src/report.rs`, Schema `REPORT_SCHEMA`):

| Feld | Was drinsteht |
| --- | --- |
| `build` | welche Version lief; mit dem Commit im Repo vergleichen, bevor gesucht wird |
| `findings` | die Befunde in Worten (gebildet in `fm-app/src/diag/findings.rs`), zuerst lesen |
| `problems` | Fehlerarten mit Anzahl, erstem und letztem Zeitpunkt |
| `counters`, `gauges`, `histograms` | Zähler (Netz je Route, Sync, Markieren, Karte), Werte, Zeiten mit Median und 95 % |
| `env`, `probes` | Gerät, Browser, Bildschirm, Speicher, Netzart |
| `breadcrumbs`, `events` | die letzten Schritte und Log-Zeilen mit Zeit; hier steht die Reihenfolge |

Der Bericht ist geschwärzt (keine Namen, Orte, Adressen). Trotzdem nichts daraus in Commits, Issues oder Tests kopieren außer Zahlen und
Fehlercodes.

## 2. Eingrenzen

1. Zeitleiste bilden: was geschah in `events`/`breadcrumbs` kurz vor dem Problem (Seite im Hintergrund, Netz weg, Verbindung zu mit Code,
   Lauf beendet …)?
2. Die Stelle im Code finden, die den Zähler oder die Log-Zeile schreibt (`git grep` nach dem Namen), und von dort rückwärts lesen.
3. Eine Erklärung aufstellen, die **alle** Beobachtungen des Berichts erklärt. Passt eine nicht, ist es nicht die Ursache.
4. Lässt sich die Ursache aus dem Bericht nicht sicher sagen: das so sagen, und was fehlt. Dann die Diagnose genauer machen (eine
   zusätzliche Log-Zeile oder ein Zähler in `fm-app/src/diag/`), damit der nächste Bericht es zeigt.

## 3. Nachstellen und beheben

- Nachstellen, wo es geht: als Test im Kern, in `fm-sim` (schlechtes Netz, Abstürze), im Bench-Flow oder App-Flow (Browser, workerd).
- Beheben, der Test wird grün; **Gegenprobe**: Fix entfernen, Test muss rot werden.
- Fehlt ein Befund, der dieses Problem in Worten genannt hätte, einen in `findings.rs` ergänzen (mit Test).

## 4. Melden

Dem Eigentümer in wenigen Sätzen: was passiert ist, warum, was jetzt anders ist, und was er auf dem Telefon prüfen soll. Geprüftes und
nur Vermutetes getrennt. Dann Skill `pruefen` und Skill `pull-request`.
