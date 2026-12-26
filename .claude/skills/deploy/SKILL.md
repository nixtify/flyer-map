---
name: deploy
description: Liefert Flyer Map auf den stabilen oder den Testlink aus (GitHub Actions), geht bei einem Fehler zur vorigen Version zurück, prüft, dass die richtige Version läuft, und erklärt die erste Einrichtung in der App. Nur auf ausdrücklichen Wunsch des Eigentümers starten.
disable-model-invocation: true
---

# Ausliefern und zurückgehen

Normalerweise nicht nötig: Jeder Merge in `main` geht von selbst auf Stabil (`deploy.yml`), jeder Pull Request mit Änderungen an der App auf
Unstable, sobald „Prüfen“ grün ist (`unstable.yml`). Was wo läuft und warum, steht in `docs/ARCHITEKTUR.md` §4.5. Dieser Ablauf ist für
Ausliefern und Zurückgehen von Hand.

Ziele sind immer und nur `flyer-map-8` und `flyer-map-8-unstable`, für Kartendateien `flyer-map-8-unstable-karten`.
Produktion, Version 7 und alte Instanzen werden nie berührt (`docs/MANIFEST-TECHNIK.md` §6). Der erste Lauf legt Datenbank und Kartenspeicher leer an.

## Stabil ausliefern

1. Sicherstellen, dass `main` grün ist (letzter Lauf des Workflows, oder Skill `pruefen` auf `origin/main`).
2. Auslösen (aus der Cloud-Sandbox geht wrangler nicht, nur über GitHub Actions):
   ```bash
   gh api repos/nixtify/flyer-map/actions/workflows/deploy.yml/dispatches -f ref=main
   ```
3. Lauf verfolgen, bis er fertig ist:
   ```bash
   gh api 'repos/nixtify/flyer-map/actions/workflows/deploy.yml/runs?per_page=3' --jq '.workflow_runs[] | "\(.run_number) \(.status) \(.conclusion) \(.html_url)"'
   ```
   Schlägt er fehl: Log lesen (`gh api repos/nixtify/flyer-map/actions/runs/<id>/jobs`), Ursache benennen, nicht einfach neu starten.
4. Dem Eigentümer die Nummer des Laufs nennen: die App zeigt sie in Einstellungen → Diagnose als Version. Dazu, was er testen soll.

Einen älteren Lauf von „Prüfen“ (höchstens sieben Tage alt) auf Unstable bringen, `run` ist die Nummer aus der Adresse des Laufs:

```bash
gh api repos/nixtify/flyer-map/actions/workflows/unstable.yml/dispatches -f ref=main -f 'inputs[run]=…'
```

## Karten ausliefern

Bereitet die Karte der Orte aus dem Repo-Secret `FM8_KARTEN_ORTE` auf und legt sie auf `flyer-map-8-unstable-karten` ab
(`docs/ARCHITEKTUR.md` §5):

```bash
gh api repos/nixtify/flyer-map/actions/workflows/karten.yml/dispatches -f ref=main -f 'inputs[link]=unstable'
```

Beim ersten Mal danach die App auf demselben Link neu ausliefern, erst dann ist sie mit dem Karten-Worker verbunden. `link=stable` legt
`flyer-map-8-karten` an und braucht vorher ein eigenes Ja des Eigentümers. Orte nie in Eingaben, Commits, Logs oder Pull Requests nennen.

## Zurück zur vorigen Version

```bash
gh api repos/nixtify/flyer-map/actions/workflows/zurueck.yml/dispatches -f ref=main -f 'inputs[link]=stable'
```

`link` ist `stable` oder `unstable`; mit `-f 'inputs[to]=…'` ein bestimmter Commit oder Tag, sonst die Version davor. Es dauerte in der
Übung auf Unstable rund eine halbe Minute, auf Stabil ist es noch nicht erprobt. Daten gehen nicht mit zurück.

Nach dem Rückweg auf Stabil den Fehler in `main` zurücknehmen, sonst liefert der nächste Merge wieder die fehlerhafte Version aus. Auf
Unstable hält der Rückweg nur, bis der nächste Pull Request mit Änderungen an der App grün ist. Bevor jemand Secrets setzt, erst wieder
normal ausliefern.

## Erste Einrichtung

Einmal je Link nach der ersten Auslieferung, vom Eigentümer am eigenen Gerät. Regeln und Gründe: `docs/ARCHITEKTUR.md` §4.6.

1. Den Link öffnen. Solange es dort keine Organisation gibt, zeigt die App „Einrichten“ statt der Anmeldung.
2. Fehlen die Secrets des Workers, macht die App sie auf dem Gerät. Sie bei Cloudflare unter dem Worker dieses Links eintragen (Settings,
   Variables and Secrets, Typ „Secret“) und den Einrichtungsschlüssel aufheben. Der Tab bleibt bis zum Ende offen.
3. Konto, Organisation und erste Aktion anlegen. Danach öffnet der Schlüssel nichts mehr.

Ob ein Link noch einzurichten ist und welche Secrets fehlen (nur Namen), sagt `GET /v6/setup`. Ging der Schlüssel vorher verloren:
`SETUP_KEY_SHA256` bei Cloudflare löschen und die App neu laden. `SEAL_KEY` dabei stehen lassen: ein neuer macht jeden gespeicherten zweiten Faktor
unlesbar.

Ohne App geht es weiter vom eigenen Rechner: `SETUP_KEY_FILE=… SECRETS=only scripts/fm-edge-deploy.sh`, für Unstable mit `LINK=unstable` und
einer eigenen Schlüsseldatei, denn das Skript überschreibt eine vorhandene.

## Geheimnisse

Der Workflow braucht das Repo-Secret `FM8_CLOUDFLARE_API_TOKEN` (Cloudflare: Workers Scripts, D1 und Workers KV bearbeiten). Fehlt es, liefert er
nichts aus und sagt das als Warnung im Lauf. Setzen kann es nur der Eigentümer: GitHub, Settings, Secrets and variables, Actions.

`FM8_KARTEN_ORTE` trägt nur der Eigentümer ein, eine Zeile je Ort. Die Form steht im Kopf von `scripts/fm-karten-build.sh`.

Die zwei Secrets jedes Workers (`SEAL_KEY`, `SETUP_KEY_SHA256`) setzt nur der Eigentümer, im Normalfall mit der App (oben). Der
Einrichtungsschlüssel geht nie durch einen Runner, ein Log oder diese Sitzung.

`FM7_CLOUDFLARE_API_TOKEN` und `CLOUDFLARE_API_TOKEN` hier nie anlegen: die alten Workflows auf `stable/v7.0` und `referenz/v5` lesen sie und
würden damit Version 7 oder die Produktion treffen.
