---
name: pull-request
description: Legt für eine Änderung an Flyer Map einen Branch und Pull Request auf latest an, stapelt abhängige Pull Requests (GitHub Stacked PRs), hält sie konfliktfrei und löst Konflikte. Verwenden, sobald Arbeit committet, hochgeladen oder zur Abnahme gegeben werden soll, und wenn ein Pull Request Konflikte hat oder auf einem anderen aufbaut.
---

# Pull Request

`latest` ist der Hauptbranch. Alles kommt per Pull Request hinein; der Eigentümer prüft und merged, außer er sagt etwas anderes. Jeder
Merge liefert auf `flyer-map-7` aus. Direkt auf `latest`, `main`, `unstable` oder `v5` pushen blockt ein Hook.

## 1. Branch

```bash
git fetch origin latest
git switch -c <art>/<thema> origin/latest     # art: ui, feature, fix, umbau, docs; thema kurz, klein, mit Bindestrich
```

Beispiele: `ui/einstellungen-aussehen`, `fix/lauf-erscheint-spaet`, `umbau/store-nach-rust`. Ein Thema je Branch.

## 2. Konflikte vermeiden

- **Ein Pull Request, ein Thema.** Nebenbei Gefundenes wird notiert, nicht mit hineingenommen.
- **Keine fremden Zeilen anfassen**: nichts umformatieren, umsortieren oder umbenennen, was nicht zum Thema gehört.
- In `docs/FEATURES.md` nur die eigene Zeile ändern. Texte liegen je Bildschirm in einer eigenen Datei (`docs/MANIFEST-TECHNIK.md` §4).
- Zwei offene Pull Requests, die dieselben Dateien ändern müssen, sind keine parallelen Pull Requests, sondern ein **Stapel**.
- Vor dem Hochladen auf den neuesten Stand bringen: `git fetch origin latest && git rebase origin/latest`.

## 3. Stapel (Stacked PRs)

Für Änderungen, die aufeinander aufbauen, etwa Kern → Server/Gerät → Ansicht. Jede Lage ist ein eigener, prüfbarer Pull Request; die
unterste zielt auf `latest`, jede weitere auf die Lage darunter. GitHub zeigt sie als Stapel, ändert sich eine untere Lage, werden die
oberen nachgezogen, und nach dem Merge der untersten zielt die nächste von selbst auf `latest`. Gemergt wird von unten nach oben, auch
als ganzer Stapel auf einmal.

Mit der Erweiterung `gh stack` (`gh extension install github/gh-stack`; GitHub hält dazu einen eigenen Skill bereit:
`gh skill install github/gh-stack`):

```bash
gh stack init                 # Stapel auf latest beginnen, erste Lage anlegen
gh stack add <name>           # nächste Lage obendrauf
gh stack push                 # alle Lagen hochladen
gh stack submit               # Pull Requests anlegen bzw. aktualisieren und als Stapel verbinden
gh stack rebase               # nach einer Änderung unten: alle Lagen darüber neu aufsetzen
gh stack sync                 # neuesten Stand holen, Gemergtes aufräumen, neu aufsetzen
gh stack view                 # Überblick
```

Ohne die Erweiterung geht es mit Git allein: Lage 2 von Lage 1 abzweigen, ihr Pull Request bekommt als Ziel den Branch von Lage 1.
Nach einer Änderung unten: `git rebase --update-refs origin/latest` auf der obersten Lage setzt alle Lagen auf einmal neu auf; dann jede
Lage mit `git push --force-with-lease origin <lage>` hochladen.

## 4. Pull Request anlegen

Commit-Nachrichten kurz und deutsch: was sich ändert, mit Kürzel aus `docs/FEATURES.md`. Dann:

```bash
git push -u origin <branch>
gh pr create --base latest --title "<was>" --body-file <datei>          # Text nach .github/pull_request_template.md
```

In Cloud-Sitzungen von Claude Code ist GraphQL gesperrt; dann über REST:
`gh api repos/madebycli/flyer-map/pulls -f title='…' -f head='<branch>' -f base='latest' -F body=@<datei>`.
Ob `gh stack` dort läuft, ist ungeprüft; sonst der Weg mit Git allein.

Die Beschreibung folgt der Vorlage: was sich für die Person ändert, warum, geprüft, nicht geprüft. Bei Oberflächen die Bildschirmfotos
der 360-px-Ansicht nennen.

## 5. Konflikte lösen

1. `git fetch origin latest && git rebase origin/latest` (bei Stapeln `--update-refs` oder `gh stack rebase`).
2. Jeden Konflikt verstehen, nicht blind eine Seite nehmen: was wollte die andere Änderung, was diese? Beides erhalten.
3. Danach Skill `pruefen` erneut, dann `git push --force-with-lease`. Nur eigene Branches überschreiben, nie `latest`.

## 6. Nach dem Merge

Branch löschen. Im Issue #133 die betroffenen Punkte auf 🧪 „zum Testen“ setzen; das Häkchen setzt der Eigentümer.
