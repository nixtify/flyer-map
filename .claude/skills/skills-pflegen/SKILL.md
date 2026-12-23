---
name: skills-pflegen
description: Legt Skills, Prüf-Agenten, Hooks, die Manifeste, AGENTS.md oder CLAUDE.md von Flyer Map an oder ändert sie, immer erst nach Freigabe des Eigentümers. Verwenden, wenn der Eigentümer eine Regel, einen Arbeitsablauf oder eine Gewohnheit festhalten oder ändern will („merk dir“, „ab jetzt immer“, „neuer Skill“, „Regel ändern“), oder wenn Claude merkt, dass dieselbe Korrektur wiederholt nötig ist.
---

# Skills und Regeln pflegen

Skills (`.claude/skills/`), Agenten (`.claude/agents/`), Hooks (`.claude/settings.json`, `.claude/hooks/`), die Manifeste
(`docs/MANIFEST-*.md`) und `AGENTS.md` steuern jede künftige Sitzung. Sie ändern sich nur mit Zustimmung des Eigentümers.

## 1. Vorschlagen und freigeben lassen

Hat der Eigentümer die Regel selbst gesagt, ist das die Freigabe: eintragen und nennen, wo sie steht. Kommt der Vorschlag von Claude, vorher dem Eigentümer in ein bis drei Sätzen sagen, **was sich am Verhalten ändert**, nicht den ganzen Text:

> Ich würde im Design-Manifest festlegen: Knöpfe sind mindestens 48 px groß statt 40. Betrifft alle Ansichten; design-check prüft es dann.

Dazu, wo es hingehört und warum dort (Tabelle unten). Erst nach „ja“ ändern. Eine Ablehnung ist eine Antwort, kein Anlass, es anders
verpackt noch einmal zu versuchen.

## 2. Der richtige Ort

| Was | Wohin |
| --- | --- |
| Gilt immer, kurz (eine Zeile) | `AGENTS.md`, unter 100 Zeilen halten; `CLAUDE.md` importiert sie nur |
| Steht schon im Code oder ist daraus ablesbar | nirgends |
| Regel für Oberfläche oder Code | `docs/MANIFEST-DESIGN.md` bzw. `docs/MANIFEST-TECHNIK.md`, in den passenden Abschnitt |
| Ablauf mit mehreren Schritten, der nur manchmal gebraucht wird | ein Skill |
| Muss jedes Mal passieren oder darf nie passieren | ein Hook (deterministisch); Text allein reicht dafür nicht |
| Prüfung mit frischem Blick, eigener Kontext | ein Agent in `.claude/agents/` |

Nichts doppelt: steht eine Regel im Manifest, verweist der Skill darauf.

## 3. Einen Skill schreiben

- Ordner `.claude/skills/<name>/SKILL.md`; Name klein, mit Bindestrich, ohne Umlaute, sagt die Tätigkeit (`oberflaeche-bauen`).
- `description` in der dritten Person: **was** der Skill tut und **wann** er gebraucht wird, mit den Wörtern, die der Eigentümer
  benutzt. Claude lädt einen Skill von selbst, wenn die Beschreibung zur Aufgabe passt; eine vage Beschreibung heißt, er wird nicht
  geladen. Höchstens 1 024 Zeichen, das Wichtigste zuerst.
- Neue Skills auch in die Tabelle in `AGENTS.md` eintragen.
- `disable-model-invocation: true` für Abläufe mit Nebenwirkungen nach außen (Ausliefern), die nur der Eigentümer starten soll.
- Der Text: kurz, deutsch, nur was Claude nicht ohnehin weiß. Ziel und Grund nennen statt jeden Schritt vorzuschreiben; feste Schritte
  nur, wo Reihenfolge oder Vollständigkeit zählen. Keine Verstärker in Großbuchstaben. Unter 500 Zeilen; Längeres in Dateien neben
  `SKILL.md`, eine Ebene tief verlinkt.
- Jeder genannte Pfad, Befehl und jedes Skript muss existieren (`ls`, `git grep`); keine Pläne als Tatsachen.

## 4. Prüfen und abschließen

- Den neuen oder geänderten Skill an einer echten Aufgabe ausprobieren (oder einen frischen Agenten damit arbeiten lassen) und schauen,
  ob er geladen wird und ob er hilft.
- Wenn verfügbar, `/doctor prompt-audit` laufen lassen und Befunde bewerten.
- `AGENTS.md` nachziehen, falls dort darauf verwiesen wird. Dann Skill `pull-request`; im Pull Request steht der Satz aus Schritt 1.
