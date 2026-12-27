# Architektur Flyer Map

Wie das System gebaut ist und warum. Gilt für `main`. Code und Tests sind die Wahrheit; wo dieses Dokument und der Code
auseinanderlaufen, wird das Dokument im selben Pull Request korrigiert. Regeln für das Schreiben von Code: `docs/MANIFEST-TECHNIK.md`.

## 0. Glossar

Die Fachbegriffe sind deutsch, auch im Code (`Gebiet`, `Lauf`, `Aktion`).

| Begriff | Bedeutung |
| --- | --- |
| Organisation | Wer die App betreibt (ein Verein, eine Partei vor Ort). Hat Personen und Aktionen. |
| Aktion | Eine Kampagne mit zwei Aufgaben: Verteilen und Einsammeln. Ihr Zustand ist ein Protokoll (§4). |
| Aufgabe | Verteilen oder Einsammeln. Jede hat in einem Gebiet eigene Markierungen, eigene Läufe und eine eigene Zuteilung. |
| Rahmen | Zeitfenster der Aktion und der Stand jeder Aufgabe: Aus, Geplant, Läuft, Abgeschlossen. |
| Zuteilung | Welche Gruppe ein Gebiet für eine Aufgabe bearbeitet; einsammeln darf eine andere Gruppe als verteilen. Ohne Zuteilung zum Einsammeln kann es jeder übernehmen, der einsammeln darf und dort lesen kann. |
| Gruppe | Ein Team in einer Aktion, mit Farbe und Mitgliederzahl (trägt die Leitung ein, nicht jedes Mitglied hat ein Gerät). Hat Gebiete. |
| Gebiet | Eine Fläche mit Umriss, darin Häuser und Straßenstücke. Gilt für beide Aufgaben oder ist nur zum Einsammeln gezeichnet (Art `Abholen`). |
| Sammelgebiet, Teilgebiet | Abholen: ein Sammelgebiet ist in Teilgebiete geschnitten, die Helfer übernehmen und abarbeiten. |
| Lauf | Ein Einsatz in einem Gebiet für eine Aufgabe, mit Uhr, Pausen und Personenzahl. Mehrere je Gebiet sind möglich, auch zugleich. |
| Markierung, Status | Der Stand eines Hauses oder Straßenstücks: Offen, Erledigt, Später, Geht nicht. |
| Hinweis, Notiz, Sondermarker | Schalter und Text an einem Haus oder Gebiet. Ein Sondermarker ist eine Notiz über etwas, um das sich jemand kümmern muss: vergessen, noch nicht abgeholt oder eine Besonderheit, am Haus, am Straßenstück, an einem Punkt oder am ganzen Gebiet, offen oder erledigt. |
| Rollen | Inhaber (Organisation), Leitung der Aktion, Gruppenleitung, Mitglied, Helfer (nur Einsammeln), Zuschauen, Gast (nur ein Lauf). |
| Welt | Gruppen, Gebiete, Läufe, Kartenverweise einer Aktion: klein, ganz im Speicher. |
| Blatt | Die Markierungen und Notizen eines Gebiets in einer Aufgabe: der große Teil, geladen nach Bedarf. |
| Takt | Der Schlag, zu dem Geräte senden und der Server eine Schreibgruppe speichert (Anfangswert 4 s). |
| Ausgang | Die eigenen Änderungen eines Geräts, die der Server noch nicht bestätigt hat. |
| Kopie | Der bestätigte Stand einer Aktion auf dem Gerät. |
| Zelle, Stück | Die Welt ist in ein festes Raster geschnitten; ein Stück ist die abgeleitete Karte einer Zelle, benannt nach seinem SHA-256. |
| Akteur | Der Server einer Aktion: ein Durable Object mit eigenem SQLite (`fm-aktion` im Wirt `fm-edge`). |
| Rand, Verzeichnis | Der zustandslose Worker vorn; das Verzeichnis (D1) kennt Personen, Sitzungen, Einladungen, Grants. |
| Werkbank | Die eine Leiste unten im Arbeitsmodus (Fortschritt, Status, Werkzeug, Zurück, Fertig), klappt an Ort und Stelle auf. |
| Marker | Der Knopf „Markieren“ unten rechts außerhalb des Arbeitsmodus: wählt Gebiet und Lauf, wird dann zur Werkbank. |
| Kachelmenü | Die Orte der App auf Telefon und Tablet, aus dem Knopf unten links. Eine neue Kachel ist ein Eintrag in `fm-app/src/model/kacheln.rs`. |
| Ausprobieren, Probe-Aktion | Eine Aktion ganz im Gerät (`fm-local`) mit erfundener Stadt und erfundenen Personen; ohne Server. |

## 1. Ziel und Rahmen

Eine mobile Web-App (PWA), mit der eine Gruppe Flyer verteilt: Gebiete auf der Karte, Häuser und Straßen darin, wer wo schon war. Mehrere
Personen arbeiten gleichzeitig am selben Stand, auch mit schlechtem Netz und offline.

- Alles Eigene ist Rust; das einzige fremde Bauteil der App ist MapLibre GL JS (`docs/MANIFEST-TECHNIK.md` §1).
- Läuft auf Cloudflare im **kostenlosen Tarif** (§5a). Daraus folgen viele Formen unten.
- Zwei Links mit eigenen Datenbanken, `flyer-map-8` (Stabil) und `flyer-map-8-unstable` (§4.5); die Produktion (Version 5) und Version 7
  (`flyer-map-7`) werden von hier aus nie angefasst. Der Code von Version 5 liegt zum Nachschlagen auf `referenz/v5`.
- Anmelden mit Passwort, Passkey, zweitem Faktor (TOTP) und Wiederherstellungscodes; Beitreten per Einladungscode.

## 2. Leitsätze

1. **Eine Aktion ist ein Protokoll.** Ihr Zustand ist allein die Folge ihrer nummerierten Ereignisse. Der Server ordnet sie, jedes Gerät ist
   eine Kopie, die dieselben Ereignisse in derselben Reihenfolge anwendet.
2. **Eine Logik, zwei Wirte.** Regeln (`decide`, `judge`, `apply`) sind reine Funktionen in einem geteilten Kern. Server und Gerät rufen
   denselben Code; was das Gerät vorab zeigt, ist genau das, was der Server entscheiden wird.
3. **Kerne ohne Ein-/Ausgabe, dünne Wirte.** Jede Zustandsmaschine (Akteur, Live-Kanal, Gerät) bekommt Ereignisse und gibt Anweisungen
   zurück. Uhr, Zufall, Netz und Speicher kommen von außen. Nur die Wirte kennen Cloudflare oder den Browser, und sie entscheiden nichts.
4. **Das ganze System ist im Test ein Programm.** Viele Geräte, der Akteur und ein fehlerhaftes Netz laufen in einem deterministischen
   Prozess mit Startwert (`fm-sim`). Fehler sind wiederholbar, nicht „manchmal“.
5. **Die Oberfläche ist nur Ansicht.** Nichts Schweres blockiert je eine Geste. Schweres (Ableiten, Zusammensetzen der Stücke, Kacheln der Karte)
   läuft im Hintergrund-Thread (`fm-derive`).
6. **Abgeleitetes wird einmal abgeleitet und nach Inhalt benannt.** Kartendaten sind unveränderliche Stücke; welche Stücke ein Gebiet
   benutzt, steht im Protokoll, damit alle dieselben Häuser sehen.
7. **Rechte, die aus dem Zustand folgen, sind Regeln, keine Datensätze.** Wer ein Teilgebiet übernommen hat, darf darin markieren, weil
   `decide` das am Zustand sieht.
8. **Sparsam aus Prinzip.** Eine Zeile je Takt statt mehrerer je Markierung, Schweres auf dem Gerät, Weiterarbeiten, wenn ein Tageslimit
   erreicht ist.

## 3. Laufzeitbild

```
Gerät (Browser)                                       Cloudflare
┌──────────── Haupt-Thread ─────────────────┐         ┌──────── Rand-Worker (ohne Zustand, fm-edge) ────────┐
│ fm-app: Leptos-Oberfläche, MapLibre       │         │ App ausliefern · Anmelden · Verzeichnis (D1)        │
│ core: fm-client (Kopie, Ausgang, Sync)    │  HTTP   │ Kartenstücke (KV) · Tor zum Akteur                  │
│ Speicher: Ausgang localStorage,           │◄───────►└───────────────────────┬─────────────────────────────┘
│           Kopie IndexedDB                 │                                 │
└──────────┬────────────────────────────────┘  ein WebSocket je Aktion  ┌─────▼──── Akteur (Durable Object) ──┐
           │ Aufträge                       ◄──────────────────────────►│ fm-aktion: Protokoll, Blätter,      │
┌──────────▼──── Hintergrund-Thread ────────┐                           │ Live-Kanal; SQLite im Objekt        │
│ fm-derive: Stück ableiten, Gebiet aus     │                           └─────────────────────────────────────┘
│ Stücken zusammensetzen, Kacheln der Karte │
└───────────────────────────────────────────┘
```

- Der Rand prüft jede Anfrage gegen das Verzeichnis. Das Durable Object ist von außen nicht erreichbar; es bekommt vom Rand, wer anfragt
  und mit welchen Grants.
- Kopie und Sync laufen heute im Haupt-Thread (`fm-app/src/core`). Ein eigener Kern-Worker dafür war geplant und ist nicht gebaut; ob er
  nötig ist, entscheidet eine Messung auf echten Telefonen (`docs/FEATURES.md`, Abschnitt I).
- Ein Service Worker hält die Dateien der App (ein Zwischenspeicher je Build) und jedes gesehene Kartenstück; ohne Netz startet die App aus
  dem Gerät und arbeitet in der zuletzt geöffneten Aktion weiter.
- **Neue Versionen** (`fm-app/src/app/update.rs`): Eine Seite startet immer ganz aus einem Build, nie halb aus zweien. Nach einem neuen
  sieht sie beim Start, beim Zurückkommen und alle zehn Minuten. Er wird im Hintergrund geladen (nur, was sich geändert hat), Datei für
  Datei am SHA-256 geprüft und wartet dann. Gewechselt wird von selbst, wenn niemand markiert, zeichnet oder schreibt, sonst auf „Jetzt
  aktualisieren“. Wechselt die offene App von selbst, sagt sie danach einmal „Aktualisiert“, sobald jemand die Karte sieht. Wer in
  den Einstellungen selbst sucht, bekommt den neuen Build sofort angeboten. Fehlt eine Datei, bleibt der alte Build. Solange etwas verloren
  ginge (Text in einem Feld, Änderungen, für die auf dem Gerät kein Platz war), wechselt auch ein Tipp nicht. Kann ein Build nicht starten,
  übernimmt der nächste sofort.
- **Texte**: `fm-app/build.rs` macht mit `fluent-typed` aus jedem Text in `fm-app/i18n/<sprache>/` eine Funktion, die Ansichten rufen `t().…` auf
  (`fm-app/src/text`). Fehlt ein Text in einer Sprache, baut die App nicht.
- **Was die Seite darf**, steht in `fm-app/web/index.html` (Content-Security-Policy: nur eigene Skripte, Verbindungen nur zu den dort
  genannten Orten) und in `fm-app/web/_headers` (keine fremden Rahmen, kein Mikrofon, die Kamera nur für die App selbst). Ein neuer fremder Dienst muss dort
  eingetragen werden, sonst sperrt ihn der Browser.

## 4. Daten und Sync

### 4.1 Der geteilte Kern

- **Welt**: `judge(welt, zugriff, befehl) -> Ereignisse | Grund` und `apply(welt, ereignis)` sind rein und auf beiden Seiten derselbe Code.
- **Markierungen und Notizen**: jede ist ein Register „neuester Stempel gewinnt“ (HLC: Zeit, Zähler, Gerät), gesammelt je Gebiet
  und Aufgabe in einem Blatt. Das Blatt der Aufgabe, für die ein Gebiet gezeichnet ist, heißt wie das Gebiet, das zweite trägt den Zusatz
  `!e` (`BlattId`). So überschreiben sich Verteilen und Einsammeln nie. Aufräumen und Umziehen
  gelten dagegen dem Gebiet und damit beiden Blättern, die genannte Zahl zählt beide. Ein Entfernen bekommt je Eintrag den Stempel, der genau ihn schlägt.
- **Uhr eines Laufs**: gespeichert sind nur die Zeitpunkte, an denen sich Personenzahl oder Pause ändert (`Lauf.uhr`). Laufzeit und Personenstunden
  rechnet `Lauf::time` daraus. Den Zeitpunkt nennt das Gerät, der Server lässt nur Mögliches zu. Nichts tickt, also geht ohne Netz nichts verloren.
- **Ruhe eines Laufs** (`regung.rs`, nur beim Verteilen): Ändert sich über eine Stunde lang kein Haus und keine Straße, zählt die Zeit seit der letzten
  Änderung nicht; die nächste weckt den Lauf. Gespeichert sind das letzte Lebenszeichen und die längeren Pausen davor, in welcher Reihenfolge die
  Geräte sie auch bringen. Beginn, Pause und Weitermachen sind Lebenszeichen, die Personenzahl nicht. `Lauf::clock` zeigt die Uhr mit diesen Pausen; was die
  Leitung daran berichtigt, gilt danach ganz. Einen Tag nach dem letzten Lebenszeichen ist der Lauf zu Ende. Dafür läutet kein Wecker, das stellt der nächste Befehl
  von irgendwem fest. Ist das ein Haus in diesem Lauf, geht er weiter.
- **Gemeinsam einsammeln** (`judge/collect.rs`, `mit.rs`): `Collect` beginnt einen Lauf oder stellt den Absender in den, der dort schon läuft; ein zweiter
  entsteht so nicht, auch wenn zwei Geräte ohne Netz übernommen haben. Kommen und Gehen ändert die Personenzahl ab dem Zeitpunkt, den das Gerät nennt (`uhr::moved_at`). Wie viele es sind, sagt nur,
  wer dabei ist, und jeder nimmt beim Gehen seine Leute mit. Ein Verlassen, das erst nach dem Ende ankommt, gilt trotzdem ab seinem Zeitpunkt. Wer dabei ist, steht im Lauf (`Lauf.mit`: Kennung, Personenzahl, von, bis), nie mit
  Namen. Daraus folgt das Recht, dort zu markieren; `Release` beendet es nur für den Absender, mit dem Letzten endet der Lauf. Von selbst wird nichts frei:
  ein vergessenes Gebiet gibt die Leitung mit `RunEnd` frei. Jeder ist in höchstens einem Gebiet dabei, außer wer die Aktion leitet. Übernehmen
  zeigt nie etwas Neues: man muss das Gebiet vorher schon lesen dürfen. Was das Gerät vor dem Verlassen oder „Gebiet fertig“ gesammelt hat, schickt es davor.
- **Gebiet fertig** (`fertig.rs`, `judge/fertig.rs`): eine Aussage über ein ganzes Blatt (`World.fertig`), sie ändert keine Markierung und beendet die Läufe
  dort. Sagen dürfen es, wer dabei ist und wer dort Läufe starten darf; zurücknehmen dieselben, dann laufen die Läufe mit denen weiter, die bis dahin dabei
  waren (`Mitwirkend.blieb`) und nicht schon anderswo sind, außer das Gebiet gehört inzwischen einer anderen Gruppe. Solange es gilt, beginnt dort kein Lauf. Wie ein Gebiet für das Einsammeln steht (frei, übernommen,
  fertig), sagt `World::sammelstand`, niemand rechnet es selbst aus.
  Die Meldung erfährt jeder, der auch den Fortschritt des Gebiets erfährt (`Ctx::sees_progress`); wer sie gemacht hat, steht nicht darin.
- **Nachtragen**: Wer dort Läufe starten darf, kann einem beendeten Lauf Häuser hinzufügen (`MarkIn.nachtrag`) und eine geschätzte Dauer nennen
  (`RunEstimate`). Die Häuser sagen nichts über die Zeit, und die Schätzung steht getrennt (`LaufTime.geschaetzt`).
  Kommt eine Änderung verspätet, steht sie an ihrer Zeit und gilt bis zur nächsten Änderung derselben Sache. Ein verspätetes Ende gilt frühestens
  ab der letzten bekannten Änderung: wer danach noch etwas geändert hat, war noch draußen.
  Von zwei Enden gilt das frühere.
- **Stand der Aufgaben**: markiert wird nur in einer laufenden Aufgabe. Beim Abschließen enden ihre Läufe. Was laut Stempel vorher gemacht wurde,
  kommt auch danach noch an (ohne Netz gemacht oder zurückdatiert, das lässt sich nicht unterscheiden; die Grenze sind 60 Tage). Zuteilen,
  Hinweise, Aufräumen und Umziehen gehen in jedem Stand, Übernehmen beginnt einen Lauf und braucht eine laufende Aufgabe. Das Zeitfenster ist nur Plan und schaltet nichts. Der Name der Aktion steht im Verzeichnis.
- **Welcher Lauf**: jede Markierung trägt den Lauf, in dem sie entstand. Passt die Angabe nicht (anderes Gebiet, geschlossen, nach dem Ende), gilt
  die Markierung trotzdem, nur ohne Lauf. Eine von vor dem Beginn zählt mit, denn der Beginn lässt sich nachträglich
  berichtigen. Die Häuser eines Laufs zählt `handle` beim Anwenden der Ereignisse mit, über alle Blätter.
- **Schichten einer Markierung** (`schicht.rs`): Was ein Lauf überschreibt, bleibt darunter liegen, je Lauf eine Schicht, höchstens fünf je Haus. Es gilt die
  neueste, deren Lauf nicht zurückgenommen ist. Was in keinem Lauf gesagt wurde (auch jedes Entfernen), lässt sich nicht zurücknehmen, also liegt darunter nichts
  mehr. Eine Markierung, die gegen die eines anderen Laufs verliert, kommt deshalb trotzdem ins Protokoll.
- **Einen Lauf zurücknehmen, wieder zählen lassen, löschen** (`judge/lauf_pflege.rs`, nur beendet, nur die Leitung): Ein einziges Ereignis (`LaufGilt`) sagt
  dem Blatt, ob der Lauf zählt, egal wie viele Häuser er hat. Auch das ist ein Register, das spätere Wort gilt, also bleibt verspätet Eintreffendes eines
  zurückgenommenen Laufs verdeckt. Der Lauf bleibt mit `zurueck` in der Welt. Der Befehl zum Löschen sagt selbst, ob die Häuser stehen
  bleiben oder mitgehen, egal was vorher umgeschaltet war, und nennt das Ende, das die Leitung gesehen hat (ging der Lauf inzwischen weiter, wird er
  abgelehnt). Gehen sie mit, sind sie endgültig weg (`LaufVerworfen`), auch die, die erst später eintreffen. Mit ihm gehen alle Häuser, die der Server
  ihm beim Eintreffen zugeordnet hat; ein nachträglich früher gesetztes Ende ändert die Zuordnung nicht, auch ein zweites Eintreffen derselben Markierung nicht. Was erst nach dem Löschen
  eintrifft und nach seinem Ende markiert wurde, zählt ohne Lauf. Die Statistik lässt zurückgenommene Läufe aus. Zieht ein Haus in ein anderes Gebiet um,
  nimmt es seine Schichten mit. Der Lauf merkt sich das Blatt (`Lauf.auch`) und wird auch dort zurückgenommen. Aufräumen entfernt auch, was gerade nicht
  zählt. Die Grenze der Markierungen je Gebiet zählt jede Schicht. Grenzen: Markiert ein Gerät dasselbe Haus ohne Netz in zwei Läufen, kommt nur die letzte
  Markierung an. Lagen auf einem Haus schon fünf Schichten, ist vergessen, was darunter war. Ist ein Lauf gelöscht, können seine Gäste und die Helfer, die
  darin gesammelt haben, nichts mehr nachreichen. Hatte ein Gerät dem Sammel-Lauf ohne Netz eine eigene Kennung gegeben, zählt nach dem Löschen Eintreffendes
  ohne Lauf. „Gebiet fertig“ bleibt stehen, auch wenn der Lauf dazu zurückgenommen oder gelöscht wird. Eine doppelt zugestellte Markierung erkennt der Server
  an den Antworten, die er sich je Gerät merkt, danach nur noch, solange sie auf dem Blatt liegt. Ist sie dort ersetzt oder mit ihrem Lauf gelöscht, kann sie
  ein zweites Mal ohne Lauf zählen. Häuser, die vor Einführung der Schichten umgezogen sind, kennt ihr Lauf im neuen Gebiet nicht.
- **Speicher des Akteurs**: eine Tabelle aus Namen und Binärblock hinter dem Trait `Journal`. Das Log ist ein Ring fester Größe, **eine
  Zeile je Takt** mit allen Ereignissen des Takts; Welt und Blätter werden nur beim Sichern geschrieben, ein Blatt in Teilen, damit eine
  Änderung einen kleinen Block neu schreibt. Keine Zeile je Markierung, keine Indexe, keine Regeln in SQL. Blöcke sind kompaktes JSON; ein
  Binärformat erst nach Messung.
- **Ein Blatt ist zugleich die Seite für das Gerät**: wer ein Gebiet in einer Aufgabe lesen darf, bekommt dessen Blatt-Teile unverändert und die Ereignisse
  danach.
- **Rechte**: `decide(zugriff, handlung, ressource)` in `fm-rights` ist die einzige Stelle. Die Ressource trägt, was der Zustand dazu sagt
  (wer ein Teilgebiet übernommen hat, ob ein Lauf läuft).
  Ein Recht (`Grant`) ist eine Rolle an einem Ort, bei Bedarf mit Ende. Die Rolle ist eine Vorlage: `plus` und `minus` schalten einzelne Fähigkeiten für
  eine Person. Weitergeben entscheidet `hand_out`: keine Fähigkeit, die der Gebende dort nicht hat (auch keine, die erst aus dem Übernehmen folgt), keine Aufgabe, in der er nicht arbeitet, nicht länger
  als sein eigenes Recht. Eine Einladung wird beim Einlösen noch einmal daran gemessen, was ihr Ersteller dann vergeben darf. Ein Inhaber ist ohne Ende
  und ohne Abzug, und der letzte kann nicht entfernt werden (geprüft in derselben SQL-Anweisung).
- **Notizen lesen** (`ReadNotes`): Was jemand geschrieben hat, lesen nur, die dort arbeiten: die Gruppe, die Leitung, Gäste des Laufs und wer dort
  gerade einsammelt. Wer nur zuschaut oder als Helfer nirgends dabei ist, sieht die Markierungen, die Texte nicht. Der Server schickt gespeicherte
  Teile eines Blatts sonst unverändert; nur Teile mit Notizen packt er für diese Leute aus und lässt die Notizen weg (`fm-aktion/src/read.rs`). Beginnt oder
  endet das Recht, holt das Gerät das eine Blatt neu oder wirft die Notizen gleich weg (`notes_come_or_go`); es merkt sich je Blatt, ob es mit Notizen kam.
- **Schalter je Team** (`Gruppe.schalter`, `rights_team.rs`): Die Teamleitung ändert für ihre Mitglieder den Standard der Rolle: Markieren, Notizen,
  Läufe starten, Personenzahl, Gäste einladen (alle an) und einen beendeten Lauf berichtigen (aus). Gespeichert ist nur, was abweicht. Kein Recht wird
  dafür umgeschrieben, es folgt aus dem Zustand und gilt sofort, auch für später Beigetretene. `plus` und `minus` einer Person gehen vor. Kein Schalter ändert, was
  jemand sieht. Einschalten kann nur, wer es dort selbst darf. Das Verzeichnis kennt die Schalter nicht, also gibt ein Mitglied, das Personen verwaltet, eine
  dieser Fähigkeiten nur weiter, wenn sie ihm selbst einzeln gegeben wurde. Grenzen: Wer Läufe startet, nennt auch die Personenzahl am Anfang. Was vor dem Ende
  eines Laufs war (Personenzahl, Pause), darf ein Gerät noch einen Tag nachliefern, denn es kann ohne Netz gewesen sein. Nachtragen hängt am Starten von Läufen.
  Ausgeschaltetes gilt auch für Markierungen, die noch auf einem Gerät ohne Netz liegen. Wer schon als Gast in einem Lauf ist, bleibt es bis zu dessen Ende.
- **Link erneuern** (`POST /v6/invites/:id/renew`): Dieselbe Einladung bekommt einen neuen Code, der alte gilt sofort nicht mehr. Ihr Ende bleibt, außer
  ein neues wird genannt. Sie gehört dann dem, der sie erneuert hat, also muss er sie selbst vergeben dürfen, den Abhol-Link ohne Ende. Wer schon da ist,
  bleibt. Mit `rejoin` sind alle draußen, die an genau diesem Ort in dieser Rolle über irgendeinen Link kamen, außer dem Aufrufer (`may_put_out`). Andere
  offene Links dorthin gelten weiter; wer sie kennt, kommt damit zurück.
- **Wer zuletzt da war**: Die Personenliste nennt je Person, wann zuletzt ein Gerät das Verzeichnis gefragt hat (App geöffnet, wieder Netz, etwas geladen),
  auf die Stunde genau. Was über die offene Live-Verbindung läuft, zählt nicht mit; wann jemand zuletzt markiert hat, weiß die Aktion. Die Zeit gilt für
  die Person, nicht für die Aktion. Wer ohne Konto beitritt, ist mit jedem Gerät eine eigene Person.
- **Abhol-Link** (`GET` und `POST /v6/aktionen/:id/abhollink`): ein Link je Aktion für alle, die einsammeln, ohne Gruppe (Rolle Helfer am Ort Aktion). Wer
  Helfer für die ganze Aktion ohne Ende vergeben darf (ein befristetes Recht reicht nicht), bekommt immer denselben, auf jedem Gerät. Darum liegt sein Code
  verschlüsselt im Verzeichnis (`code_sealed`, `seal.rs`), als einziger, und höchstens einer je Aktion (Index); zurückgezogen wird er gelöscht. Er gilt
  90 Tage und für 10.000 Geräte. Gezeigt wird er nur, solange er noch jemanden hereinlässt. Wer das Recht eines Links schon hat, wird beim Öffnen nur
  hingeführt und belegt keinen weiteren Platz; das gilt für jede Einladung, solange sie selbst noch Plätze hat.
- **Gast eines Laufs**: ein Recht am Ort „Lauf“. Es gilt, solange der Lauf läuft, dort wo der Lauf ist, und nur in dessen
  Aufgabe; das folgt aus dem Zustand (`rights::effective`), niemand muss es beenden. Endet der Lauf, trennt der Akteur den Gast im selben Takt.
  Geht der Lauf weiter, gilt es wieder. Ein Recht als Gast wird nie für mehr als 24 Stunden vergeben, auch nicht auf Wunsch (`GUEST_MS`).
  In einen anderen Lauf im selben Gebiet kommt ein Gast nicht. Ein Gast sieht das Gebiet des Laufs und die Personen darin, sonst nichts der Aktion.
  Hereinlassen darf, wer dort Läufe starten, Gäste einladen und in diesem Lauf sein darf. Den Lauf kennt nur der Akteur, also fragt das Verzeichnis ihn beim
  Erstellen und beim Einlösen (`judge::guest`); der Gast bekommt nichts, was dem Einladenden dort fehlt.
- **Wer einen Lauf sieht** (`Join`, `Ctx::sees_lauf`): solange er läuft bei „privat“ nur wer ihn begonnen hat, wer hereingelassen wurde und wer die Aktion
  leitet, dazu wer darin einsammelt oder eingesammelt hat (sonst erführe sein Gerät nicht, dass es gegangen ist), bei „Team“ die Gruppe des Gebiets, bei „alle“ zusätzlich die Personen aller Gruppen, die in derselben Aufgabe arbeiten. Diese sind dann wie Gäste in
  dem Gebiet, ohne gespeichertes Recht: es folgt aus dem Zustand und endet mit dem Lauf. Ein beendeter Lauf gehört zum Fortschritt, ihn sieht jeder, der die
  Aktion und das Gebiet kennt. Wer ihn begonnen oder beendet, darin eingesammelt oder das Gebiet
  fertig gemeldet hat, erfährt nur, wer das Blatt lesen darf, und jeder seinen eigenen Teil (`Ctx::lauf_for`, `Ctx::told`). Ebenso, wie weit ein Gebiet in jeder Aufgabe ist (`Ctx::sees_progress`, nur Zahlen je Status und ob es als Ganzes fertig gemeldet ist), auch das einer anderen Gruppe.
  Gäste eines Laufs erfahren davon nichts. Beendete Läufe bleiben für immer im Schnappschuss und in der Kopie, mit Gebiet und Gruppe, auch wenn diese gelöscht sind. Von einem privaten Lauf erfahren andere höchstens die Kennung an seinen Markierungen, nicht wer darin unterwegs ist.
- **Nachreichen**: War das Gerät eines Gastes beim Ende ohne Netz, nimmt der Akteur noch 2 Stunden lang (`LATE_MS`) an, was es davor markiert oder
  notiert hat, sonst nichts. Es zählt der Stempel der Änderung; was danach liegt, wird einzeln abgelehnt. Lesen und Verbinden bleiben zu. Das Gerät
  gibt seinen Ausgang deshalb über HTTP ab (`Do::HandIn`, `POST push`) und sagt erst danach, dass der Zugang beendet ist. Frist und
  Stempel rechnen ab dem gemeldeten Ende. Der Stempel kommt vom Gerät: geht dessen Uhr falsch und hatte es seit dem Start der App kein Netz, wird Richtiges abgelehnt oder etwas Späteres angenommen, beides nur im Gebiet des Laufs.
  Wer beim Einsammeln dabei war, hat dafür einen Tag (`SAMMELN_LATE_MS`): sein Recht, das Gebiet zu übernehmen, gilt ja weiter.

### 4.2 Das Gerät als Kopie

`Ansicht = Bestätigt ⊕ Ausstehend`

- **Bestätigt**: Welt und Markierungen bis zur Protokollnummer `n`, so wie der Server sie diesem Gerät zeigt.
- **Ausstehend** (Ausgang): eigene Befehle mit Befehls-Id; derselbe Befehl zweimal geschieht einmal. Ein Befehl, den der neue Stand nicht
  mehr erlaubt, fällt sichtbar heraus, mit Grund.
- Ein Befehl verlässt den Ausgang erst, wenn die Antwort da ist **und** die Kopie deren Protokollnummer erreicht hat.
- **Speichern**: der Ausgang sofort in `localStorage`; die Kopie gesammelt in IndexedDB (höchstens einmal je Sekunde, sofort beim
  Verlassen). Regel `StoredOutbox::keeping`: der gespeicherte Ausgang gibt keine quittierte Änderung her, bevor die gespeicherte Kopie sie
  hält. Ein Abbruch an beliebiger Stelle kostet nichts, was als gespeichert gezeigt wurde.
- **Log** (`fm-diag/src/kept.rs`, `fm-app/src/diag/kept.rs`): alle 20 Sekunden und beim Weglegen der App geht Neues als Stück aus Zeilen nach IndexedDB,
  höchstens 1 MB und sieben Tage. Was der Schlüssel eines Stücks sagt (Seite, Nummer, Zeit, Größe), genügt zum Aufräumen. Weil IndexedDB beim
  Neuladen nicht mehr fertig wird, liegen Warnungen sofort und beim Weglegen alles Ungeschriebene (die neuesten 200 Zeilen) in `localStorage`, bis IndexedDB
  den Empfang bestätigt.
- **Meldung** (`fm-app/src/core/meldung.rs`, `fm-diag/src/sent.rs`): sie liegt ganz in IndexedDB, bis der Server sie hat, höchstens fünf auf einmal. Gesendet
  wird gleich und jedes Mal, wenn die Live-Verbindung aufgeht. Die Id vergibt das Gerät, deshalb kommt nichts doppelt an. Mit geht, wenn die Person
  es wählt (für die Leitung ist es vorgewählt), der Bericht dieser Seite und so viel vom aufgehobenen Log, wie in 200 kB passt, das Älteste fällt weg. Wer das Log vorher ansieht, sendet genau dieses.
  `scripts/fm-e2e/meldung-flow.mjs` füllt die App mit erkennbaren Namen, Orten, Codes und Passwörtern und sucht sie im angekommenen Log.
- **Ein Schreiber je Browser** (`fm-client/src/tabs.rs`, `fm-app/src/core/tabs.rs`): ist die App mehrfach offen, führt ein Tab. Nur er sendet und nur er
  schreibt Ausgang und Kopie; welcher es ist, regelt ein Web Lock, den der Browser beim Schließen sofort weitergibt. Die anderen hören den Server über
  einen eigenen Kanal, zeigen den Ausgang des führenden Tabs und legen ihm ihre Änderungen als Zettel in `localStorage`. Er nimmt sie in den Ausgang,
  speichert ihn und räumt den Zettel weg. Es führt der Tab, den die Person sieht: Browser
  lassen einen verdeckten nur einmal je Minute laufen. Er übernimmt, sobald der führende sagt, dass er verdeckt ist oder nicht mehr senden kann, oder
  einen Zettel 1,5 s liegen lässt.
  Mit welchem Lauf die Person unterwegs ist, hält jeder Tab für sich. Ein neuer Start macht mit dem des Tabs weiter, in
  dem die Person zuletzt losgegangen ist, markiert oder eine Notiz geschrieben hat; ein Tab, in dem niemand etwas tut, ändert daran nichts.
  Jeder Tab hat bei jedem Start einen eigenen Namen in seinen Stempeln. Ohne Web Locks (alte Browser) führt jeder Tab für sich.
- Abmelden löscht alles, was die Person auf dem Gerät hält, außer den Kartenstücken; Ungesendetes wird vorher genannt.
  Erreicht es den Server nicht, ist es nicht fertig (`fm-app/src/core/abmelden.rs`): Das Cookie kann nur er wegnehmen. Die App merkt sich, dass es
  aussteht, holt es beim nächsten Start und mit dem Netz nach und lässt bis dahin niemanden herein. Es fragt immer nur
  ein Tab und nie länger als 10 s: Eine späte Antwort nähme sonst der nächsten Person das Cookie. Lässt sich auf dem Gerät etwas nicht löschen, endet
  die Sitzung trotzdem, und die App sagt es, bis es weg ist.

### 4.3 Der Weg zum Server

- **Ein geordneter Kanal je Aktion** (WebSocket mit Hibernation): Befehle hin, Antworten und Ereignisse zurück, dazu Flüchtiges
  (Anwesenheit, Fortschritt je Gebiet). HTTP für Start, Schnappschuss, Blätter, Stücke und als Ausweichweg.
- **Takt**: Geräte sammeln bis zum nächsten Schlag; der Akteur nimmt, was eintrifft, als eine Schreibgruppe an und antwortet danach. Den
  Takt gibt der Server beim Verbinden vor. Die Farbe auf dem eigenen Gerät wartet nie darauf. Lesen wartet nicht auf den Takt und kostet meist keine
  Zeile: Blätter, Fortschritt und Aufholen kommen aus dem Gespeicherten, was im offenen Takt liegt, folgt mit ihm. Vorab gespeichert wird er
  nur für einen Schnappschuss, für die Fragen, ob jemand Gäste in einen Lauf lassen oder selbst hinein darf, und wenn er Rechte ändert.
- **Reihenfolge**: Ein Befehl überholt nie die Markierungen und Notizen, die davor gemacht wurden (`fm-client/src/gather.rs`). Ist ein Befehl über die
  Welt dabei (ein Gebiet übernehmen oder zurückgeben), geht alles Unbeantwortete noch einmal mit, in einer Sendung (bis 100 Befehle): Verliert der
  Server einen Takt, hört er nicht nur die zweite Hälfte.
- **Nochmal gesendet**: Der Server behält je Gerät (je Start der App) die Antworten seiner letzten sechs Takte, zusammen höchstens 1 000 (`fm-aktion/src/acks.rs`). So bekommt auch
  ein Gerät, das Stunden ohne Netz war, die Antwort von damals statt „gibt es schon“. Fragt es erneut, zählt die Antwort wieder als neu.
- **Nein bleibt nein**: Auch Ablehnungen merkt sich der Server, aber nur im Arbeitsspeicher, denn sie sollen keine Zeile kosten. Kommt derselbe Befehl
  doppelt an, wird er nicht neu beurteilt und nachträglich doch ausgeführt. Nur wenn der Server genau dazwischen ersetzt wird oder abstürzt, ist das vergessen. Wer mit dem Stand eines Takts abgelehnt wurde, der nicht gespeichert
  werden konnte, hört „nicht gespeichert“ und sendet erneut.
- **Aufholen** ab Nummer `n`; liegt `n` hinter der verdichteten Stelle, kommt ein billiges `Resync` (Welt und Blätter der sichtbaren Gebiete).
  Jede Lieferung nennt die Nummer, ab der sie gilt. Endet die Kopie davor, fragt das Gerät nach, statt eine Lücke zu überspringen.
- **Was jemand nicht mehr sehen darf, verschwindet**: ging ein Gebiet inzwischen an eine andere Gruppe (`moved`) und darf das Gerät das Ereignis nicht
  mehr erfahren, kommt ebenfalls `Resync`. Ändern sich die Regeln der Sicht mit einer neuen Version, zählt `SIGHT` hoch: der Server nennt den Stand beim Verbinden, und jedes Gerät holt
  seine Kopie einmal neu.
- **Ein Blatt kommt als eigene Anfrage** und kann den Strom überholen oder von ihm überholt werden. Das Gerät merkt sich, wo seine Kopie bei der Frage
  stand, sammelt, was seitdem kam, und nimmt keine Seite an, die älter ist. Ein hier gezeichnetes Gebiet beginnt leer, ohne Anfrage.
- **Rechtewechsel**: jedes Gerät, dessen Sicht sich ändert, startet neu. Ändert jemand Rechte, trennt der Server die Verbindungen der Person; das Gerät
  verbindet sich neu und hört dabei, was jetzt gilt. Jeder Schnappschuss nennt die Rechte, nach denen er zugeschnitten ist, und die Kopie
  behält sie: passt das nicht zu den Rechten von jetzt (geändert, abgelaufen, aus einer überholten Antwort), holt das Gerät einen neuen. Nennt der
  Schnappschuss andere Rechte als der Kanal, verbindet es sich neu. Erst wenn auch der Schnappschuss verweigert wird (auch: abgemeldet), ist der Zugang zu.
  Kommt gar kein Kanal zustande, sagt der Browser nicht, warum; darum fragt das Gerät bei den nächsten Versuchen auch nach dem Schnappschuss.
  Dabei zählt nur, ob er verweigert wird; was das Gerät hält, bleibt.
- **Wer verbunden ist, wird nachgefragt** (`fm-aktion/src/channel/standing.rs`): Die Nachricht, dass eine Sitzung oder ein Recht endet, trennt sofort.
  Verlassen darf sich darauf niemand, deshalb fragt der Akteur das Verzeichnis einmal je Minute nach allen Verbundenen (eine Rundreise zu D1), bevor er
  etwas ausliefert oder annimmt. Wer nicht mehr angemeldet ist oder andere Rechte hat, wird getrennt. Schläft der Akteur, fragt er beim Aufwachen.
  Antwortet das Verzeichnis nicht, gilt sein letztes Wort höchstens fünf Minuten, danach arbeiten die Geräte ohne Netz weiter.
- **Verbinden** wird nach jedem Versuch seltener (1 s bis 60 s), bis der Strom wieder läuft, auch wenn der Kanal aufgeht und dann nichts passt.
- **Limit erreicht**: der Akteur antwortet mit eigenem Grund, die Geräte arbeiten offline weiter und versuchen es in großen Abständen.
- **Format**: JSON über serde, Protokollversion in jedem Rahmen; neue Felder sind verträglich, weil ein gespeicherter Ausgang auch die nächste
  App-Version überstehen muss. Wer ein Gebiet noch aus der Zeit vor dem gemeinsamen Einsammeln hält, bekommt beim ersten Lesen den Lauf dazu
  (`World::bring_up_to_date`), auf dem Server und auf dem Gerät denselben.

### 4.4 Was der Server gegen Missbrauch tut

- **Raten** (`fm-directory/src/auth/brake.rs`): Nur Fehlversuche zählen, je zehn Minuten. Gezählt wird, bevor das Geheimnis geprüft wird,
  in einem Schritt mit der Frage, ob gesperrt ist; war es richtig, wird der Versuch zurückgenommen. So bringen viele Anfragen zugleich
  nicht mehr Versuche. Bricht die Anfrage vorher ab, zählt auch ein richtiger. Das gilt für Passwort, Codes, Passkeys, Einladungen, den
  Einrichtungsschlüssel und den zweiten Faktor, auch wenn jemand Angemeldetes ihn abschalten oder neue Wiederherstellungscodes will. Ein
  Gerät, das schon einmal als diese Person angemeldet war, trägt dafür ein eigenes Cookie und zählt für sich (8), alle solchen Geräte
  einer Person zusammen 60. Fremde zählen je Name und Ort (8), je Name (60) und je Ort (40). So sperrt niemand eine andere Person von
  ihrem Gerät aus. Ein Browser merkt sich nur die zuletzt angemeldete Person. Ein Ort ist eine IPv4-Adresse oder ein IPv6-/64; wer ein
  größeres Netz besitzt, hat entsprechend mehr Versuche.
- **Nicht gelöst**: Eine Flut von Anfragen kann die Tagesgrenzen des ganzen Kontos (§5a) aufbrauchen. Dagegen hilft nur eine Bremse vor dem
  Worker.
- **Größe**: Ein Inhalt wird nur bis zur erlaubten Größe gelesen (2 MB, Kartenstück 8 MB), ein Kartenstück erst nach der Rechteprüfung.
- **Menge** (`fm-directory/src/pieces.rs`): höchstens 200 neue Kartenstücke am Tag je Person und 400 je Organisation, damit niemand die 1 000
  Schreibvorgänge des ganzen Kontos verbraucht (§5a).
- **Meldungen aus der App** (`fm-directory/src/api/meldungen.rs`): Melden darf, wer die Aktion betreten darf, lesen und abhaken nur, wer sie verwaltet.
  Eine Meldung sagt nicht, von wem sie ist. Am Tag höchstens 5 je Gerät, 10 je Person, 50 je Aktion, ein Text bis 1 000 Zeichen und ein Log bis 200 kB
  (`fm-protocol/src/meldung.rs`, für App und Server). Wer meldet, kann dazu sagen, wo es hakt. Ob ein Fehler schwer wiegt, entscheidet die App beim Senden aus Bereich und Log (`model/meldung.rs`).
  Die Liste beginnt mit dem offenen Schweren, dann kommt das übrige Offene, auch wenn es alt ist. Sie lässt sich nach Art und Bereich filtern.
  Ein Screenshot liegt als JPEG in Base64 (höchstens 300 kB) in einer eigenen Tabelle derselben Datenbank, nicht bei einem fremden Dienst. Das Gerät zeichnet ihn
  neu und klein (`platform/bild.rs`), damit fallen Ort und Zeit eines Fotos weg. Sehen kann ihn nur, wer die Meldung lesen darf; er wird mit ihr gelöscht.
  Behalten werden die neuesten 60 einer Aktion und 300 aller Aktionen.
  Nur die neuesten 200 einer Aktion und 1 000 aller Aktionen behalten ihr Log, viele Meldungen verdrängen also die Logs der anderen. Nach 90 Tagen zeigt der Server eine Meldung nicht mehr. Gelöscht wird sie
  einmal am Tag nach der Uhr (`App::daily`, Cron in `scripts/fm-edge-deploy.sh`; ein kostenloses Konto hat fünf davon), ein Teil schon, wenn sich jemand
  anmeldet oder etwas meldet. Dabei verschwinden auch die Tageszähler früherer Tage. Bis dahin
  steht in ihnen, welche Person und welche Sitzung an dem Tag gemeldet hat, lesbar nur mit Zugriff auf die Datenbank. Die Sicherung von D1 (Time Travel) hält Gelöschtes im kostenlosen Tarif noch sieben Tage. Wer viele Gäste-Zugänge einlöst, kann das Tageslimit einer Aktion aufbrauchen.

### 4.5 Zwei Links und der Weg zurück

| Link | Was dort läuft | Daten |
| --- | --- | --- |
| Stabil, `flyer-map-8` | `main`, nach jedem Merge (`deploy.yml`) | echte |
| Unstable, `flyer-map-8-unstable` | der Pull Request, der zuletzt seine Prüfungen bestanden hat (`unstable.yml`) | nur Testdaten |

- **Unstable baut nicht selbst.** Es bekommt genau die App, mit der die Prüfungen gelaufen sind, und lädt sie unverändert hoch. So trifft der
  Cloudflare-Token auf dem Runner nur auf die Skripte von `main`. Installiert heißt sie „FM Unstable“. Von Hand lässt sich jeder Lauf von „Prüfen“ der letzten
  sieben Tage dorthin bringen. Entwürfe prüft GitHub nicht, sie kommen also auch nicht nach Unstable.
- **Nach jedem Ausliefern** fragt `fm-edge-live.sh` den Link: Ist die neue App da, und ergibt ein falsches Passwort 401?
- **Zurück**: GitHub Actions, „Zurück zu einer früheren Version“, Link wählen, Commit oder Tag angeben (leer: die Version davor). Es wird nichts
  gebaut, Cloudflare hält die letzten 100 Versionen vor. Der nächste Merge liefert wieder die neueste aus: den Fehler vorher in `main`
  zurücknehmen.
- **Hinter das Zurücknehmen von Läufen führt kein Weg zurück.** Sobald in einer Aktion ein Lauf zurückgenommen, wieder gezählt oder gelöscht wurde,
  stehen `lauf-gilt`, `lauf-verworfen` oder `lauf-removed` in ihrem Log. Ein Server vor Protokoll 14 kennt diese Ereignisse nicht und kann die Aktion
  dann nicht mehr laden (`OpenError::Unreadable`). Also nicht auf eine Version davor zurückgehen, sondern nach vorn berichtigen.
- **Daten gehen nicht mit zurück.** Migrationen ergänzen deshalb nur, damit ein älterer Worker weiterläuft. Über eine Änderung an den Secrets oder
  den Durable-Object-Klassen hinweg verweigert Cloudflare den Schritt.
- **Ein neues Format der Kartenstücke geht auch nicht mit zurück.** Eine App von vor Format 2 (§5) öffnet kein Gebiet, das inzwischen damit
  angeheftet wurde; das gilt nach einem Zurück und für Geräte, die das Update noch nicht übernommen haben. Neuere Apps lesen beide Formate.
- **Neue Arten von Einträgen gehen auch nicht mit zurück.** Ein Worker von vor Protokoll 11 kennt „Gebiet fertig“ nicht, einer von vor 12 keinen
  erledigten Sondermarker. Sobald so etwas gespeichert ist, öffnet er die Aktion oder das Blatt nicht mehr. Neuere lesen alles Alte.
- Beide Links teilen sich die Tagesgrenzen des Kontos (§5a). Auf Unstable sammeln sich die Migrationen aller Pull Requests an, und jede läuft nach
  ihrem Dateinamen genau einmal. Wird eine nach dem Prüfen noch umbenannt oder geändert, passt die Datenbank dort nicht mehr (eine Änderung am Inhalt
  meldet niemand) und muss neu angelegt werden.

### 4.6 Die erste Einrichtung

- Solange es keine Organisation gibt, zeigt die App statt der Anmeldung „Einrichten“ (`screens/einrichten.rs`): Konto, Organisation und erste
  Aktion entstehen zusammen oder gar nicht. Das geht nur mit dem **Einrichtungsschlüssel**, damit kein Fremder zuvorkommt.
- **Der Schlüssel öffnet genau einmal.** Eingerichtet ist, sobald es eine Organisation gibt, auch eine, die ein älterer Worker angelegt hat. Von zwei
  gleichzeitigen Versuchen lässt die eine Zeile in `einrichtung` (Migration 0008) nur einen durch. Weitere Organisationen gibt es nur, wenn der
  Betreiber `OPEN_SIGNUP=1` setzt.
- `GET /v6/setup` sagt jedem, ob noch einzurichten ist, und wenn ja, welche Secrets fehlen (nur ihre Namen). Fehlende (`SEAL_KEY`,
  `SETUP_KEY_SHA256`) würfelt die App auf dem Gerät aus, der Mensch trägt sie bei Cloudflare ein. Der Server erfährt vom Schlüssel nur den Hash,
  bis er benutzt wird. Bis dahin liegen beide im Speicher dieses einen Tabs. Sobald die App sieht, dass eingerichtet ist, löscht sie sie dort.
- Ist der Schlüssel verloren, bevor er benutzt wurde: `SETUP_KEY_SHA256` bei Cloudflare löschen, dann macht die App einen neuen.

## 5. Karte

- **Zellen**: ein festes Raster (0,03° × 0,02°, `fm_domain::map`). Ein Gebiet braucht jede Zelle, mit der sein Umriss Fläche teilt.
- **Abgeleitet auf dem Gerät dessen, der das Gebiet anlegt**: das Gerät holt die Rohdaten der Zelle bei Overpass (mehrere Server
  nacheinander, `fm-app/src/core/source.rs`), leitet im Hintergrund-Thread Straßennetz und Häuser ab (`fm-maps` mit `fm-engine`) und lädt
  das Stück einmal hoch. Alle anderen laden nur Fertiges. Dieselben Rohdaten ergeben dieselben Bytes.
- **Workers KV, nach Inhalt benannt** (R2 bräuchte eine Zahlungskarte). Ein Stück ist unter seinem SHA-256 unveränderlich und für immer
  cachebar. Der Rand prüft beim Hochladen Recht, Größe, Namen und den Kopf (`fm_maps::looks_like_piece`), nicht den ganzen Inhalt;
  jedes Gerät liest ein Stück beim Laden ganz.
- **Ein Stück ist binär** (Format 2, `fm-maps/src/binary/`): ganze Zahlen im Raster von OpenStreetMap (1e-7 Grad), als Differenzen, jeder Name
  einmal. Die Reihenfolge legt das Format fest, nicht die Eingabe. Format 1 (JSON) wird nicht mehr geschrieben, aber immer gelesen: Gebiete
  haben solche Stücke für immer angeheftet. Der Stand der Kartendaten steht nicht im Stück, sonst bekäme jeder Stand neue Namen.
- **Im Protokoll angeheftet**: welche Stücke ein Gebiet benutzt, ist ein Ereignis (`MapPin`). Anheften darf, wer das Gebiet zeichnen darf,
  und nur, was in dieser Aktion hochgeladen wurde. Ein neuer Umriss löst die Anheftung.
- Ein Stück enthält seine Häuser streng aufgeteilt und jedes Straßenstück, zu dem eines seiner Häuser gehört.
- **Gezeichnet wird nur der Ausschnitt** (`fm-tiles`): Der Hintergrund-Thread hält jedes ausgelegte Gebiet und macht daraus die Kacheln,
  nach denen die Karte fragt (`fm://z/x/y`): bis Zoom 15 Punkte, ab 16 Umrisse, Straßen ab 14. Ein Haus hat auf der Karte eine Zahl: Platz
  des Gebiets mal 2^20 plus Stelle im `Field`. Die Kachel trägt den Status, den es beim Auslegen hatte; was sich danach ändert, sagt die App
  der Karte je Haus (`fm-app/src/map/paint.rs`), ohne dass eine Kachel neu gemacht wird. Ebenso die Farben der Läufe: solange ein Verlauf sie
  zeigen will, steht je Haus ein zweiter Wert über dem Status (`map/laeufe.rs`), danach gilt wieder der Status.
- **Häuser aller Gebiete** (`fm-app/src/map/city.rs`): Geladen wird nur, was im Bild ist, bei mehr als 40 Gebieten oder unter Zoom 12 nichts; 60
  bleiben für den Weg zurück. `Device::turn` sagt je Blatt, ob sich ein Status geändert haben kann, also sieht die Karte bei einer Markierung nur
  ein Gebiet durch. Wer ein Blatt braucht, hält es (`core/holds.rs`), es geht mit dem Letzten. Was nur zum Ansehen da ist, kommt nicht in die Kopie
  auf dem Gerät: eine beendete App sagt niemandem, dass sie fertig ist, und die Blätter blieben für immer. Die drei Gebiete, in denen zuletzt
  gearbeitet wurde (das offene eingerechnet), behalten ihr Blatt, damit ihr Stand ohne Netz da ist; Platz macht eins erst, wenn ein neueres da ist. Fehlt ein Blatt, ist der Stand eines Hauses unbekannt
  (`Device::known_status`), nicht offen: ein Tipp setzt dann nur den gewählten Status, und zurücknehmen lässt sich nur, was das Gerät kannte.
- **Ein Haus ist ein Gebäude**, mit einem Schlüssel und einem Status, auch wenn mehrere Adressen darin liegen: die erste ist seine Adresse, die
  übrigen stehen in `more`. Ein Gebäude, das OpenStreetMap als Relation führt (Block mit Innenhof), hat den Schlüssel `h:r<Relation>`; ist
  sein ganzer Umriss ein Weg, der selbst schon Gebäude ist, zählt nur dieser und übernimmt Adresse, Art und Innenhöfe. Innenhöfe (`holes`)
  gehören nicht zum Haus: was darin steht, ist eigen. Sein Platz (`at`) ist die Mitte, oder der Eingang, wenn die Mitte nicht im Gebäude
  liegt. Ein Tipp zählt auf der ganzen Fläche, bei übereinander gezeichneten Gebäuden für das kleinere.
- **Schlüssel gelten für den Stand, mit dem ein Gebiet angeheftet wurde.** Wird es neu geladen, kann ein Haus einen anderen Schlüssel haben
  (aus dem Adresspunkt `h:a…` wird das Gebäude `h:r…`); Markierungen am alten Schlüssel passen dann nicht mehr.
- **Die Straßenkarte im Hintergrund ist Gast** (OpenFreeMap, `fm-app/src/map/basemap.rs`): die eigene Karte steht zuerst und kommt ohne sie
  aus. Antwortet der fremde Server, wird sie daruntergelegt, sonst wird weiter gefragt.
- **Eine Stadt vorab** (`fm-city`, von Hand auf einem Rechner): aus einem Auszug von OpenStreetMap leitet es alles auf einmal ab, mit demselben
  Code wie das Gerät (`fm_maps::pieces`), und legt die Stücke als einfache Dateien ab: `s/<Name>` das Stück, `b/<x>_<y>.json` für je 16 × 16
  Zellen, welche Zelle welches Stück hat und von welchem Tag die Daten sind (`fm_maps::prepared`). Vorbereitet wird nur, was der Auszug ganz
  enthält; bei einem Auszug entlang einer Grenze (Geofabrik) muss dazu ein Kasten innerhalb der Grenze genannt werden. Die Bytes sind nicht
  dieselben wie vom Gerät, weil die ganze Stadt auf einmal gerechnet wird: der Platz eines Hauses kann in der letzten Stelle abweichen, und
  einzelne Häuser liegen an einem anderen Straßenstück.
- **Vorbereitetes zuerst**: Wer ein Gebiet anlegt, fragt je Zelle den eigenen Server danach (`GET /v7/karte/…`,
  `fm-app/src/core/prepared.rs`) und erst dann Overpass: wenn nichts vorbereitet, etwas kaputt, das Format neuer als die App oder nach
  15 Sekunden keine Antwort da ist. Das Stück geht danach denselben Weg wie ein selbst abgeleitetes: hochladen, anheften. So bleibt ein
  Gebiet vollständig, auch wenn die Stadt neu vorbereitet wird. Bis zu vier Zellen sind zugleich unterwegs; Overpass gehört allen und wird
  je Gebiet für eine nach der anderen gefragt. Der Rand holt die Dateien über die Bindung `KARTEN` von einem eigenen Worker
  (`fm-edge/src/maps.rs`); ohne sie gibt es nichts Vorbereitetes. Lesen darf nur, wer Gebiete zeichnen darf: Welche Orte vorbereitet sind,
  verrät, wo eine Gruppe arbeitet.
- **Vorbereitetes ausliefern**: GitHub Actions, „Karten ausliefern“ (`karten.yml`), von Hand und nur von `main`. Es bereitet die Orte aus dem
  Geheimnis `FM8_KARTEN_ORTE` vor (eine Zeile je Ort: Adresse des Auszugs, dahinter bei Bedarf der Kasten, `scripts/fm-karten-build.sh`) und lädt die
  Dateien als Worker `<Link>-karten` hoch (`scripts/fm-karten-deploy.sh`). Er hat keine Adresse, nur die Bindung der App führt zu ihm; sie entsteht
  beim nächsten Ausliefern der App. Es gilt immer die ganze Liste: Ein Ort, der dort fehlt, ist danach nicht mehr vorbereitet. Protokolle sind
  öffentlich, deshalb nennen sie weder Orte noch Dateinamen.
- **Die Karte nennt ihre Quellen** (`fm-app/src/screens/credit.rs`): Die Lizenz von OpenStreetMap verlangt Namen und Link auf der Karte, auch wenn
  nur unsere eigenen Häuser und Straßen zu sehen sind. Jede weitere Kartenquelle kommt in dieselbe Zeile.

## 5a. Die Grenzen des kostenlosen Cloudflare-Tarifs

Stand der Cloudflare-Dokumentation vom 15.11.2026 (KV vom 28.11.2026). Tageslimits gelten für das ganze Konto, Rücksetzung 00:00 UTC; wer
sie überschreitet, bekommt Fehler statt Antworten. Vor einer Änderung, die davon abhängt, die aktuelle Dokumentation prüfen.

| Grenze (je Tag, Speicher insgesamt) | Wert | Antwort der Architektur |
| --- | --- | --- |
| Zeilen geschrieben, Durable Objects | 100 000 | eine Zeile je Takt: Tabelle `WITHOUT ROWID` (sonst zählt der Textschlüssel als zweite Zeile), Takt als Timer im Speicher (ein Alarm wäre eine Zeile), Sichern in wenigen Blöcken |
| Zeilen gelesen, Durable Objects | 5 Mio. | Blöcke statt Zeilen |
| Wache Zeit, Durable Objects | 13 000 GB-s (rund 28 h bei 128 MB) | WebSocket-Hibernation, Takt statt Dauerbetrieb, keine Timer, die wach halten |
| Anfragen, Worker und Durable Objects | je 100 000 | Sync über den WebSocket (20 Nachrichten zählen als eine Anfrage), App als statische Dateien |
| Rechenzeit je Anfrage, Worker | 10 ms (Warten zählt nicht) | Ableiten auf dem Gerät, schlanker Rand ohne Engine, wenige Rundreisen zu D1 |
| Rechenzeit je Anfrage oder Nachricht, Durable Objects | 30 s | kein Engpass |
| Zeilen gelesen, D1 | 5 Mio. | der Akteur fragt einmal je Minute nach allen Verbundenen (§4.3), nur solange er wach ist; ohne Antwort enden Live-Verbindungen nach fünf Minuten, die Geräte arbeiten offline weiter |
| Zeilen geschrieben, D1 | 100 000 | keine Schreibzugriffe im Normalbetrieb einer Sitzung |
| Speicher, D1 | 500 MB je Datenbank | nur kleine Zeilen; groß sind allein Logs und Screenshots von Meldungen, zusammen auf 200 MB und 90 MB begrenzt (§4.4) |
| Workers KV | 1 000 geschriebene, 100 000 gelesene Schlüssel, 1 GB, 25 MiB je Wert | ein Stück nur einmal hochladen, auf dem Gerät für immer cachen |
| Größe des Workers | 3 MB gepackt | wird beim Bau gemessen |

Gemessen im Test, nicht auf Cloudflare: ein Takt mit 200 Markierungen von drei Personen ist eine Zeile, ebenso das Zurücknehmen eines Laufs mit 1 000 Häusern
(das nächste Sichern schreibt Welt und einen Teil des Blatts); ein Aufwachen mitten in der Arbeit
liest drei Zeilen. In workerd zählt `rowsWritten` genau eine Zeile je geschriebenem Block; `scripts/fm-edge-local.sh` bricht ab, wenn es mehr
sind. Das sind bei 8 Stunden Dauerbetrieb 7 200 Zeilen für die Takte, dazu alle 32 Takte eine Sicherung aus wenigen Blöcken. Nicht im Takt
liegen Schnappschüsse, die einen offenen Takt sofort speichern (§4.3), und Änderungen über HTTP: sie kosten je eine eigene Zeile. Im simulierten Tag mit
50 Geräten, die ständig kommen und gehen (`fm-sim/tests/einsatz.rs`), sind es im Mittel 1,2 Zeilen je aktivem Takt; der Test bricht über 1,33 ab. Dazu kommt
dort alle 32 Takte eine Sicherung von bis zu 43 Zeilen, weil in allen Gebieten zugleich gearbeitet wird.

**Rundreisen zu D1**: Jede kostet den Worker eigene Rechenzeit, egal wie viel sie fragt; lokal in workerd sind es rund 1,8 ms. Darum gehen Fragen,
die einander nicht brauchen, zusammen (`Db::read`), beim Anmelden, Anlegen und Einlösen auch Geschriebenes und sein Protokoll-Eintrag (`Db::batch`).
Wer fragt und was er darf, ist eine Rundreise. `fm-directory/tests/trips.rs` hält die Zahl je Anfrage fest, `server-timing` und die Logzeile nennen
sie. Über 10 ms bleibt das Anmelden mit Passwort: allein die Ableitung des Schlüssels braucht lokal rund 18 ms, und weniger Runden wären weniger
Schutz. Wie viel Rechenzeit Cloudflare wirklich zählt, ist nicht gemessen.

## 5b. QR-Codes und Kamera

- `fm-qr` zeichnet einen Text als QR-Code (`qrcodegen`) und findet Codes in einem Bild (`rqrr`). Den `BarcodeDetector` der Browser nutzt die
  App nicht: in Safari auf dem iPhone ist er ab Werk aus, in Firefox fehlt er. So geht überall derselbe Weg.
- Die Kamera (`fm-app/src/platform/camera.rs`) ist nur an, solange der Scanner offen ist. Rund alle 120 ms geht die Mitte des Bilds (höchstens
  600 × 600) an den Hintergrund-Thread, gelesen wird nie im Haupt-Thread. Die Bilder verlassen das Gerät nicht, in die Diagnose kommt nur,
  wie lange das Lesen dauert.
- Was ein Code bringt, wertet `fm_protocol::code_in` aus: den Code selbst oder einen Link mit `#code=…`. Alles andere ist „keine Einladung“,
  einer fremden Adresse folgt die App nie.
- Ein Link kommt in `fm-app/src/app/arrive.rs` an, beim Start oder über `hashchange` in der offenen App (`launch_handler` im Manifest holt auf
  Android das offene Fenster). Beim Einlösen fragt das Verzeichnis zuerst den Akteur, ob die Person schon in den Lauf darf (`judge::may_join`):
  Dann vergibt es kein Recht und zählt keinen Platz, die Antwort nennt nur Aktion und Lauf.
- Vor jedem Schritt, der die Person woandershin bringt, fragt `arrive.rs`, ob etwas Angefangenes verloren ginge (`app/unsaved.rs`: Zeichnung,
  Umriss, Strecke, Getipptes). Dann wartet der Link, bis das fertig ist oder die Person „Öffnen“ tippt. Dieselbe Frage stellt `update.rs`.

## 5c. Oberfläche: ein neuer Bereich

- **Ein Bereich ist ein `Place`** (`fm-app/src/app/state.rs`) mit je einer Zeile in `title` und `body` (`screens/shell.rs`), eigenen Dateien
  unter `screens/<bereich>/`, eigenen Texten in `i18n/` und, wenn nötig, eigenem CSS. Was ohne Bildschirm zu rechnen ist, steht in `model/`.
- **Rahmen, Titel und Zurück kommen vom Gerüst**: am Handy `ui::Page` über den ganzen Bildschirm, am Desktop die Spalte rechts. Nur ein Haus
  ist auch am Handy ein Blatt, weil man es auf der Karte ansieht. Der Inhalt ist ein `<div class="stack">` ohne eigenen Rahmen.
- **Der Weg** steht in `Ui::trail`: `ui.show(…)` öffnet als nächsten Schritt, `ui.enter(…)` beginnt neu (aus Leiste, Liste, Karte oder Suche
  gewählt), `ui.back()` geht einen Schritt zurück, `ui.close()` schließt den Bereich,
  `ui.to_map()` räumt auch die Liste weg, wenn es auf der Karte weitergeht. Ein Bereich baut keinen eigenen Zurück-Knopf.
- **Zurück des Geräts** folgt demselben Weg. Den Verlauf des Browsers fasst nur `platform/back.rs` an: was sich über die Karte legt, meldet
  mit `closes(tiefe, zurück)`, wie viele Schritte es offen ist. Bereiche, Liste, Suche, Kacheln, Markierkarte, Zeichnen und Markieren stehen in
  `app/way_back.rs`, eine andere Adresse setzt `back::rename`,
  `ui::Dialog` meldet sich selbst. Ein Bereich braucht dafür nichts.
- **Aktionen sind `ui::Acts`**, irgendwo im Inhalt geschrieben, immer unten rechts zu sehen: höchstens drei, die letzte ist gefüllt und die
  Hauptaktion, Löschen (`danger`) ist rot und nie gefüllt. Was jemand nicht darf, fehlt. Dazwischen darf kein Vorfahr `position` oder
  `transform` haben, sonst hängen sie dort (`design-check.mjs` prüft es).

## 6. Crates und Ringe

Arbeitsbereich `fm/`, Ringe in `fm/rings.txt`.

| Ring | Crate | Aufgabe |
| --- | --- | --- |
| 0 | `fm-domain` | Ids, Schlüssel, Status, HLC, Welt, Blatt, `judge`, `apply`, Grenzen, Kartenraster |
| 0 | `fm-rights` | `decide`, Rollen, Bereiche, Grants |
| 0 | `fm-protocol` | Befehle, Ereignisse, Antworten, Rahmen, Seiten |
| 0 | `fm-area` | Gebiete zeichnen: Einrasten, verbundenes Zeichnen, Teilen, Prüfen |
| 0 | `fm-bilanz` | Fortschritt, Verlauf eines Gebiets je Lauf, Feed, Auswertung je Gruppe, CSV; nur gezählt, nichts gespeichert |
| 0 | `fm-field` | Häuser und Straßenstücke eines Gebiets; was ein Werkzeug trifft; Weg entlang der Straßen |
| 0 | `fm-tiles` | Häuser und Straßenstücke der Gebiete als Vektorkacheln für die Karte |
| 0 | `fm-diag` | Log, Zähler, Zeiten, Brotkrumen, Bericht, Schwärzen, Log über die Seite hinaus |
| 0 | `fm-qr` | QR-Codes zeichnen und in einem Bild finden |
| 0 | `fm-testkit` | nur für Tests: eine kleine Aktion, fester Zufall |
| 1 | `fm-aktion` | der Akteur: Takte, Log, Blätter, Sichern, Live-Kanal; über `Journal` |
| 1 | `fm-client` | das Gerät: Kopie, Ausgang, Sync, Speicherplan |
| 1 | `fm-directory` | Personen, Anmeldung, Sitzungen, Einladungen, Grants, Audit, Meldungen; über `Db` |
| 1 | `fm-identity` | Einladungscodes, Tokens, TOTP, Passkeys, Wiederherstellung |
| 1 | `fm-maps`, `fm-engine`, `fm-pack` | Zellen, Ableiten, Stück; Straßen-Engine; Overpass-Anfrage und Bereinigung |
| 1 | `fm-local` | die Probe-Aktion im Gerät |
| 1 | `fm-sim` | das ganze System in einem Prozess |
| 1 | `fm-host` | Traits für Datenbank, HTTP, Plattform (die D1-Seite liegt noch darin, siehe `docs/FEATURES.md`, Abschnitt I) |
| 2 | `fm-edge` | Cloudflare: Rand-Worker, Akteur als Durable Object, D1, KV |
| 2 | `fm-app` | Leptos-Oberfläche, MapLibre-Brücke, Gerätewirt (`core`) |
| 2 | `fm-derive` | Hintergrund-Thread: Ableiten, Zusammensetzen, Kacheln, QR-Codes lesen |
| 2 | `fm-city` | Werkzeug: eine ganze Stadt aus einem Auszug vorbereiten; weder App noch Server sind daraus gebaut |

## 7. Feste Entscheidungen

Schwer rückgängig zu machen; ändern nur mit dem Eigentümer, dann hier mit Datum.

- Ein Durable Object je Aktion mit eigenem SQLite; D1 nur als Verzeichnis; Kartenstücke in KV.
- `decide` als einzige Rechte-Stelle; das Protokoll mit lückenloser Nummer; Befehle alles-oder-nichts mit Befehls-Id.
- Leptos für die Oberfläche, MapLibre GL JS für die Karte (Version fest in `package.json`).
- Material 3 Expressive als Grundlage des Designs (`docs/MANIFEST-DESIGN.md`).
- Rust auf fester Version (`fm/rust-toolchain.toml`), `unsafe` verboten.
- Eigene Instanz `flyer-map-8` mit leerem Start (Eigentümer, 23.12.2026); Produktion, Version 7 und alle alten Instanzen werden nie
  angefasst. Der zweite Link für Pull Requests, `flyer-map-8-unstable`, ist ebenfalls eine eigene Instanz mit eigenen Datenbanken (§4.5).
- Alle bisherigen Daten sind Testdaten: keine Migration und keine Adapter für Daten, Links oder Sitzungen aus Version 5 und 6.
- 23.12.2026: neues Repo. `main` ist der neueste Stand, Arbeit nur per Pull Request; `stable/v…` sind Sicherungen, `referenz/v5` (Build
  5.7.1675) ist die Ideenquelle. Der Eigentümer hat Umbauten der Architektur ausdrücklich erlaubt; diese Liste ändert sich nach Absprache.

## 8. Woran Qualität gemessen wird

| Eigenschaft | Nachweis |
| --- | --- |
| Jede Regel steht einmal | Ring-Test; keine Fach- oder Rechteregel in einem Wirt |
| Geräte laufen nie auseinander | Simulation mit festen Startwerten bei jeder Prüfung, auch ein Tag mit 50 Geräten; viele weitere Startwerte von Hand nach jeder Änderung am Sync |
| Keine gezeigte Änderung geht verloren | Simulation mit Absturz an jeder Stelle; App-Flow mit echtem Abbruch |
| Niemand sieht oder ändert, was er nicht darf | Tests je Rolle und Angriff, auf dem Server und in der Simulation |
| Tests prüfen wirklich | je Regel ein absichtlich eingebauter Fehler, der einen Test rot macht |
| Gesten bleiben flüssig | `measure.mjs` (CPU vierfach gedrosselt); Ziel: Antippen bis Farbe unter einem Bild auf einem Mittelklasse-Telefon |
| Mittlere und schwache Handys | `measure-phones.mjs`: Start, Gebiet öffnen, Tipp, Bewegen, Speicher und Stillstand bei 4- und 6-fach gebremstem Seitenprozess, gegen Zielwerte; Simulation ohne Grafikkarte, keine Schranke |
| Im Stillstand ruht die App | `measure-city.mjs` (`?stadt`: 100 Gebiete, rund 40 000 Häuser): die Karte bekommt keine neuen Daten, solange nichts geschieht |
| Die Suche bleibt flüssig | `measure-city.mjs`: Obergrenze für die Rechenzeit je Buchstabe bei rund 40 000 Adressen; `model/addresses.rs` findet dasselbe wie die einfache Suche (Test) |
| Eine volle Stadt bleibt leicht | `measure-map.mjs`: 39 000 Häuser und 96 000 Straßenstücke auf der Karte; Obergrenzen für Eckpunkte je Bild und für die Rechenzeit nach dem Loslassen, im Stillstand kein Bild |
| Alle Häuser einblenden bleibt leicht | `measure-all-houses.mjs`: Obergrenzen für das Einschalten, eine Markierung mit allen Gebieten im Bild und das Weiterziehen, im Stillstand Ruhe; `fm-sim`: ändert sich ein Status, bewegt sich `Device::turn` |
| Größe spielt keine Rolle | Übersicht ohne Markierungen; Gebiete laden nach Bedarf |
| Der Gratis-Tarif hält | Tests halten geschriebene und gelesene Zeilen je Takt und je Aufwachen fest |

## 9. Offene Risiken

1. **Rechenzeit im Worker**: Anmelden mit Passwort liegt über 10 ms (§5a). Cloudflare hat bisher nichts abgewiesen. Kommt es dazu, kann die Ableitung in
   ein Durable Object, dort sind 30 s erlaubt.
   Passwörter werden mit PBKDF2 und 100 000 Runden abgeleitet: mehr lehnt Cloudflare ab, ein lokales workerd dagegen nicht
   (`fm-directory/src/kdf.rs`). OWASP empfiehlt 600 000; Passkeys sind deshalb der bessere Weg.
2. **Echte Geräte**: fast alles ist nur in der Sandbox geprüft (nativ, workerd, Headless-Chromium). iOS (Speicher, Schlafen der PWA),
   Vibration, Ton und flüssiges Aufklappen zeigt erst ein Telefon.
3. **Overpass vom Gerät**: ob alle Server Anfragen aus dem Browser zulassen (CORS), ist ungeprüft; wer es nicht tut, gilt als „keine
   Antwort“ und der nächste wird gefragt.
4. **Wache Zeit**: Cloudflare lässt ein Objekt erst nach 10 Sekunden ohne Ereignis schlafen, bei einem Takt von 4 Sekunden ist es während der
   Arbeit also ohnehin wach. Der Timer des Takts verlängert das nur am Ende um höchstens einen Takt. Wie viel es wirklich ist, zeigt nur Cloudflare.
5. **Ableiten auf dem Telefon**: eine dichte Zelle sind Megabyte an Rohdaten über Mobilfunk; nicht gemessen.
