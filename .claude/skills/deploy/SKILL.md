---
name: deploy
description: Liefert Flyer Map auf die Instanz flyer-map-8 aus (GitHub Actions) und prüft, dass die neue Version läuft. Nur auf ausdrücklichen Wunsch des Eigentümers starten.
disable-model-invocation: true
---

# Ausliefern auf flyer-map-8

Normalerweise nicht nötig: jeder Merge in `main` liefert von selbst aus (`.github/workflows/deploy.yml`). Dieser Ablauf ist für ein
erneutes Ausliefern von Hand.

Ziel ist immer und nur die Instanz `flyer-map-8` (Worker `flyer-map-8`, D1 `flyer-map-8-db`, KV `flyer-map-8-pieces`). Produktion, Version 7
und alte Instanzen werden nie berührt (`docs/MANIFEST-TECHNIK.md` §6). Der erste Lauf legt Datenbank und Kartenspeicher leer an.

## Ablauf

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

## Geheimnisse

Der Workflow braucht das Repo-Secret `FM8_CLOUDFLARE_API_TOKEN` (Cloudflare: Workers Scripts, D1 und Workers KV bearbeiten). Fehlt es, liefert er
nichts aus und sagt das als Warnung im Lauf. Setzen kann es nur der Eigentümer: GitHub, Settings, Secrets and variables, Actions.

Die zwei Secrets des Workers (`SEAL_KEY`, `SETUP_KEY_SHA256`) setzt nur der Eigentümer auf seinem Rechner
(`SETUP_KEY_FILE=… SECRETS=only scripts/fm-edge-deploy.sh`), einmal nach der ersten Auslieferung. Der Einrichtungsschlüssel geht nie durch einen Runner, ein Log oder diese
Sitzung.

`FM7_CLOUDFLARE_API_TOKEN` und `CLOUDFLARE_API_TOKEN` hier nie anlegen: die alten Workflows auf `stable/v7.0` und `referenz/v5` lesen sie und
würden damit Version 7 oder die Produktion treffen.
