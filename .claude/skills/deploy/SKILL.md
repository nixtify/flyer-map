---
name: deploy
description: Liefert Flyer Map auf den stabilen oder den Testlink aus (GitHub Actions), geht bei einem Fehler zur vorigen Version zurück und prüft, dass die richtige Version läuft. Nur auf ausdrücklichen Wunsch des Eigentümers starten.
disable-model-invocation: true
---

# Ausliefern und zurückgehen

Normalerweise nicht nötig: Jeder Merge in `main` geht von selbst auf Stabil (`deploy.yml`), jeder grüne Lauf von „Prüfen“ eines Pull
Requests auf Unstable (`unstable.yml`). Was wo läuft und warum, steht in `docs/ARCHITEKTUR.md` §4.5. Dieser Ablauf ist für Ausliefern und
Zurückgehen von Hand.

Ziele sind immer und nur `flyer-map-8` und `flyer-map-8-unstable`. Produktion, Version 7 und alte Instanzen werden nie berührt
(`docs/MANIFEST-TECHNIK.md` §6). Der erste Lauf legt Datenbank und Kartenspeicher leer an.

## Stabil ausliefern

1. Sicherstellen, dass `main` grün ist (letzter Lauf des Workflows, oder Skill `pruefen` auf `origin/main`).
2. Auslösen (aus der Cloud-Sandbox geht wrangler nicht, nur über GitHub Actions):
   ```bash
   gh api repos/nixtify/flyer-map/actions/workflows/deploy.yml/dispatches -f ref=main
   ```
3. Lauf verfolgen, bis er fertig ist:
   ```bash
   gh api 'repos/nixtify/flyer-map/actions/runs?branch=main&per_page=3' --jq '.workflow_runs[] | "\(.run_number) \(.status) \(.conclusion) \(.html_url)"'
   ```
   Schlägt er fehl: Log lesen (`gh api repos/nixtify/flyer-map/actions/runs/<id>/jobs`), Ursache benennen, nicht einfach neu starten.
4. Dem Eigentümer die Nummer des Laufs nennen: die App zeigt sie in Einstellungen → Diagnose als Version. Dazu, was er testen soll.

Einen älteren Lauf von „Prüfen“ (höchstens sieben Tage alt) auf Unstable bringen: Workflow `unstable.yml`, Eingabe `run` mit der Nummer
aus der Adresse des Laufs.

## Zurück zur vorigen Version

```bash
gh api repos/nixtify/flyer-map/actions/workflows/zurueck.yml/dispatches -f ref=main -f 'inputs[link]=stable'
```

`link` ist `stable` oder `unstable`; mit `-f 'inputs[to]=…'` ein bestimmter Commit oder Tag, sonst die Version davor. Es
dauerte in der Übung 33 Sekunden. Daten gehen nicht mit zurück. Danach den Fehler in `main` zurücknehmen: Der nächste Merge liefert sonst
wieder die fehlerhafte Version aus. Bevor jemand Secrets setzt, erst wieder normal ausliefern.

## Geheimnisse

Der Workflow braucht das Repo-Secret `FM8_CLOUDFLARE_API_TOKEN` (Cloudflare: Workers Scripts, D1 und Workers KV bearbeiten). Fehlt es, liefert er
nichts aus und sagt das als Warnung im Lauf. Setzen kann es nur der Eigentümer: GitHub, Settings, Secrets and variables, Actions.

Die zwei Secrets jedes Workers (`SEAL_KEY`, `SETUP_KEY_SHA256`) setzt nur der Eigentümer auf seinem Rechner
(`SETUP_KEY_FILE=… SECRETS=only scripts/fm-edge-deploy.sh`, für Unstable mit `LINK=unstable`), einmal nach der ersten Auslieferung.
Der Einrichtungsschlüssel geht nie durch einen Runner, ein Log oder diese Sitzung.

`FM7_CLOUDFLARE_API_TOKEN` und `CLOUDFLARE_API_TOKEN` hier nie anlegen: die alten Workflows auf `stable/v7.0` und `referenz/v5` lesen sie und
würden damit Version 7 oder die Produktion treffen.
