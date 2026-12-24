---
name: leistung-verbessern
description: Macht Karte, Straßen-Engine, Sync und Server von Flyer Map messbar schneller oder sparsamer, mit Messung vorher und nachher. Verwenden bei Ruckeln, Laggen, langsamem Laden, vielen Gebieten oder großen Städten, Akku oder Speicher auf dem Handy, bei Arbeit an der Straßen-Engine und bei zu vielen gelesenen oder geschriebenen Zeilen in D1 oder im Durable Object.
---

# Leistung verbessern

Ohne Messung vorher keine Änderung, ohne Messung nachher kein „schneller“.

## 1. Messen, was der Eigentümer spürt

Fall festlegen (Gerät, Zahl der Gebiete und Häuser, Handgriff) und eine Zahl dafür finden:

| Was | Womit |
| --- | --- |
| Antippen bis Farbe, Blockaden | `node scripts/fm-e2e/measure.mjs`, mit `PROFILE=1` das Profil |
| Große Stadt (100 Gebiete, rund 40.000 Häuser), CPU viermal gebremst | `node scripts/fm-e2e/measure-city.mjs`, läuft bei Pull Requests mit Änderungen an der App mit |
| Volle Stadt auf der Karte, Eckpunkte und Rechenzeit | `node scripts/fm-e2e/measure-map.mjs`, läuft dort ebenfalls mit |
| Echtes Telefon | Bericht aus Einstellungen → Diagnose (Skill `diagnose-auswerten`), Anleitung in `docs/FEATURES.md` Abschnitt I: Bilder beim Bewegen, Antippen bis Farbe, Neuaufbauten der Karte |
| Zeilen je Takt und Aufwachen | Tests in `fm-aktion/tests/`, sie halten die Zahlen fest |
| Tageslimits | `docs/ARCHITEKTUR.md` §5a; vor einer Entscheidung die aktuelle Cloudflare-Doku prüfen |

Die Probe-Aktion ist klein; die große Stadt gibt es mit `?stadt`. Mehrere Läufe, Median und schlechtester Wert.
Headless-Chromium zeichnet WebGL in Software: Bildraten von dort sagen nichts über ein Telefon.

## 2. Was schon bekannt ist

- **Arbeit je Änderung darf nicht mit der Gesamtmenge wachsen.** In v5 kostete `setData()` bei 20 000 Häusern 22 bis 29 ms je Änderung,
  `updateData()` und `setFeatureState()` blieben unter 0,5 ms.
- **Übergabe schlägt Rechnen.** In v5 rechnete Rust nativ etwa viermal schneller als JavaScript. In WebAssembly blieben samt Übergabe von
  22 MB JSON nur 0 bis 20 % Gewinn. Große Geometrie gar nicht erst übergeben oder nur den sichtbaren Teil.
- **v5 lieferte der Karte Vektorkacheln** aus der Engine: Kaltstart bei 39 000 Häusern 2,4 s auf 1,2 s, Speicher 147 MB auf etwa 60 MB. Heute
  gehen die Daten als JSON über die Brücke in `setData()` (`fm-app/js/map.js`). Der Eigentümer hält den Ansatz der v5-Engine für den besten; bei einer Neuauflage dort anfangen
  (Skill `v5-feature-neu-denken`, `docs/plans/completed/046-v5-rust-tiles.md` in der Geschichte von `main`, Commit `929315f7`).
- **Eine Zeile je Haus ist für den Gratis-Tarif zu teuer.** Für 10 000 Häuser wurden mit Indexen rund 130 000 geschriebene Zeilen geschätzt,
  mehr als das Tageslimit von 100 000. Darum eine
  Zeile je Takt, keine Zeile je Markierung, Schweres auf dem Gerät.

Die Zahlen stammen aus Version 4 und 5, teils geschätzt, auf anderer Hardware: Hinweise, keine Zielwerte.

## 3. Ändern

Ursache im Profil zeigen, dann die einfachste Änderung, die sie beseitigt. Erst weniger tun (nur Sichtbares, nur Geändertes), dann verschieben
(Hintergrund-Thread, einmal vorab), zuletzt schneller rechnen. Gleiche Ergebnisse sichern: Häuser, Straßen und Ids dürfen sich nicht unbemerkt
ändern. Zwischenspeicher nur mit klarer Regel, wann sie ungültig werden.

## 4. Festhalten

Vorher, nachher, Fall und Umgebung in den Pull Request. Einen Test oder eine Grenze ergänzen, die den Rückfall zeigt. Was nur ein echtes
Telefon beweist, als ungeprüft nennen und dem Eigentümer sagen, was er messen soll.
