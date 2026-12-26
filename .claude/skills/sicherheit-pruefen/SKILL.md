---
name: sicherheit-pruefen
description: Prüft und verbessert Sicherheit und Datenschutz von Flyer Map mit Angriffstests gegen die lokale Instanz. Verwenden bei Rechten, Rollen, Anmeldung, Einladungen, Sitzungen, neuen Server-Routen oder Live-Nachrichten, beim Teilen von Standorten, Chat oder Karten-Markern in Läufen und wenn der Eigentümer nach Sicherheit, Cybersecurity, Angriffsfläche oder Datenschutz fragt.
---

# Sicherheit prüfen

Angriffe laufen nur gegen die lokale Instanz (`scripts/fm-edge-local.sh`), nie gegen Produktion, Version 7, `flyer-map-8` oder
`flyer-map-8-unstable`, außer der Eigentümer beauftragt genau das.

## Wo entschieden wird

| Thema | Ort |
| --- | --- |
| Wer darf was, wer darf welche Rolle vergeben | `fm-rights`: `decide`, `may_grant`; Tests in `fm-rights/tests/rights.rs` |
| Regeln am Zustand einer Aktion | `fm-domain/src/judge/` |
| Anmeldung, Sitzung, Bremse gegen Raten | `fm-directory/src/auth/`; Routen in `src/api/` |
| Tor zum Akteur, Kartenstücke | `fm-edge/src/`; Tests in `fm-edge/tests/serve.rs` |
| Was ein Gerät live sieht | `fm-aktion` (`Channel`), Zuschnitt je Verbindung |

## Vorgehen

1. **Fläche aufschreiben**: Was ist wertvoll, wer greift an (Fremder, Mitglied einer anderen Gruppe, Mitglied mit entzogenem Recht, wer einen
   Link weitergeleitet bekam), über welchen Eingang?
2. **Angreifen, nicht nur lesen.** Je Eingang: ohne Anmeldung, mit falscher Rolle, mit fremder Id, mit abgelaufenem oder entzogenem Zugang,
   doppelt gesendet, zu groß, kaputt geformt, von fremder Herkunft (Origin), in schneller Folge.
3. **Jede Lücke bekommt zuerst einen roten Test**, dann die Korrektur an der einen Stelle, die entscheidet, nie zusätzlich in der Ansicht.
4. **Abhängigkeiten**: `npm audit` und `cargo audit` (falls installiert). Bewerten, ob der betroffene Teil benutzt wird.
5. **Melden** nach Schwere, mit Weg zum Nachstellen. Ausgenutzte Lücken in einer laufenden Instanz sofort dem Eigentümer sagen.

## Standort, Lauf-Nachrichten und Marker

Standorte von Personen, die Flyer verteilen, sind besonders heikel. Der Eigentümer will das Teilen datenschutzfreundlich. Als Ausgangspunkt für
den Entwurf, vor dem Bauen mit ihm abzustimmen:

- Aus, bis die Person es für diesen Lauf einschaltet. Sichtbar, solange es läuft, mit einem Tipp beendet und von selbst mit dem Lauf.
- Nur für Personen im selben Lauf. Der Server prüft bei jeder Zustellung; wer das Recht verliert, bekommt sofort nichts mehr.
- Nur die letzte Position, flüchtig wie Anwesenheit: nicht im Protokoll der Aktion, nicht auf Platte, kein Verlauf.
- Nie in Logs, Diagnose, Fehlertexten oder Benachrichtigungen.
- Nachrichten und Marker eines Laufs haben eine feste Lebensdauer und eine Grenze für Länge und Häufigkeit.
