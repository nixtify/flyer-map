---
name: pull-request
description: Bringt eine Änderung an Flyer Map per Branch und Pull Request auf main, einzeln oder als Stapel, hält Pull Requests konfliktfrei, holt das unabhängige Review ein, merged und sichert stabile Stände. Verwenden, sobald Arbeit committet, hochgeladen oder gemergt werden soll, bei Konflikten, bei mehreren aufeinander aufbauenden Pull Requests und wenn der Eigentümer eine Stable- oder Backup-Version will.
---

# Pull Request

Ziel ist immer `main`, direkt oder am Ende eines Stapels. Ein Hook fängt versehentliche Pushes auf `main`, `referenz/*` und
vorhandene `stable/*` ab.

## 1. Schneiden, bevor gebaut wird

Konflikte entstehen beim Schneiden, nicht beim Mergen:

- Ein Pull Request, ein Thema. Nichts nebenbei umformatieren, umbenennen oder umsortieren.
- Vorher offene Pull Requests ansehen. Brauchen zwei Vorhaben dieselben Dateien, sind sie ein **Stapel** und laufen nicht parallel.
- Aufräumen, das andere stört (Dateien teilen, umbenennen), kommt als eigener kleiner Pull Request zuerst und wird sofort gemergt.
- Klein halten und schnell landen. In `docs/FEATURES.md` nur die eigene Zeile ändern.

```bash
git fetch origin main
git switch --no-track -c <art>/<thema> origin/main      # art: ui, feature, fix, umbau, docs
```

Gibt die Umgebung einen Branch-Namen vor, gilt der.

## 2. Stapel

Für Arbeit, die aufeinander aufbaut, etwa Kern, dann Server und Gerät, dann Ansicht. Die unterste Lage zielt auf `main`, jede weitere auf
die Lage darunter. Jede Lage ist für sich prüfbar und grün. Gemergt wird von unten nach oben.

Mit der GitHub-Erweiterung (`gh extension install github/gh-stack`): `gh stack init`, `add <name>`, `push`, `submit`; nach Änderungen unten
`gh stack rebase` und `gh stack push`. GitHub setzt die oberen Lagen nach einem Merge selbst neu auf.

Ohne Erweiterung, etwa in Cloud-Sitzungen: Lage 2 von Lage 1 abzweigen und deren Branch als Ziel angeben. Solche Lagen mit einem
Merge-Commit mergen, nicht mit Squash, sonst kollidiert die nächste Lage mit ihren eigenen Commits. Danach die nächste Lage auf `main` umstellen
(`gh api -X PATCH repos/nixtify/flyer-map/pulls/<nr> -f base=main`), erst dann den gemergten Branch löschen.

## 3. Anlegen

Skill `pruefen` ausführen, committen (kurz, deutsch, mit Kürzel aus `docs/FEATURES.md`), pushen. Der Text folgt
`.github/pull_request_template.md`: was sich für die Person ändert, geprüft, nicht geprüft.

In Cloud-Sitzungen geht nur REST, nicht `gh pr create`:

```bash
gh api repos/nixtify/flyer-map/pulls -f title='<was>' -f head='<branch>' -f base='main' -F body=@<datei>
```

## 4. Review

Wer gebaut hat, gibt nicht selbst frei.

1. Agent `qualitaets-pruefer` beauftragen, mit Branch, Ziel und Zweck. Bei geänderten Ansichten zusätzlich `design-pruefer`. Eigene
   Einschätzungen weglassen, damit der Blick frisch bleibt. Kennt die Umgebung die Agenten nicht, einen neuen Agenten mit Opus 5.6 starten
   und ihm die Datei aus `.claude/agents/` als Auftrag geben.
2. „Muss behoben werden“ beheben oder am Code widerlegen. Danach prüft der Prüfer die Änderung erneut.
3. Ergebnis mit geprüftem Commit in den Abschnitt „Review“ des Pull Requests schreiben.

## 5. Mergen

Claude merged selbst, wenn alles zutrifft: Freigabe für genau den aktuellen Commit, GitHub-Prüfungen grün, kein Konflikt, keine offene
Entscheidung des Eigentümers. Hat sich `main` seit der Prüfung in denselben Dateien oder Regeln geändert, erst nachziehen und neu prüfen. Sonst bleibt der Pull Request offen, mit einem Satz, worauf er wartet.

```bash
gh api -X PUT repos/nixtify/flyer-map/pulls/<nr>/merge -f merge_method=squash -f sha=<geprüfter Commit>   # im Stapel: merge
```

`sha` sorgt dafür, dass nichts Ungeprüftes mitrutscht. Danach den Branch löschen und dem Eigentümer sagen, was er testen kann.

## 6. Konflikte

`git fetch origin main && git rebase origin/main`, bei Stapeln auf der obersten Lage mit `--update-refs`. Beide Absichten verstehen und
erhalten, nie blind eine Seite nehmen. Danach `pruefen` und neues Review der Auflösung, dann `git push --force-with-lease` auf den eigenen
Branch. Ist er schon von anderen benutzt oder verbietet die Umgebung Force-Pushes, `main` hineinmergen statt rebasen.

## 7. Stable sichern

Wenn der Eigentümer einen Stand für stabil erklärt, oder vor einem Umbau, der `main` länger unruhig macht:

```bash
git fetch origin main && git push origin origin/main:refs/heads/stable/v<version>
```

`<version>` sind die ersten beiden Stellen aus `package.json` (`7.0.0` wird `stable/v7.0`), vorher per Pull Request angehoben. Eine vorhandene Sicherung wird nie überschrieben; für den nächsten Stand
gibt es die nächste Nummer.
