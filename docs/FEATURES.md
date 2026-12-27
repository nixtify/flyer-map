# Funktionen Flyer Map

Was die App kann und was noch kommt. Die Kürzel (`B1`, `N5`, `P8`, …) stehen auch im Code und in den Tests. „Gebaut“ heißt
nicht „abgenommen“: vieles unter A hat der Eigentümer noch nicht auf dem Telefon bestätigt.

Pflege: Wer etwas fertig baut, streicht es im selben Pull Request aus den offenen Abschnitten und trägt es in A ein. Nur die eigene Zeile
ändern, nichts umsortieren (sonst Konflikte mit anderen Pull Requests).

Ziel von Version 8: Version 7 poliert, dazu mindestens der Umfang von v5 (Branch `referenz/v5`), neu gedacht auf dieser Architektur.

## A. Was die App kann

**Navigation (Telefon und Tablet; der Desktop hat Seitenleiste, Liste und Details rechts, N8)**
- N1 Kachelmenü: der Knopf unten links klappt die Orte auf (Läufe, Gebiete, Team, Fortschritt, Einladen, Aktion, Melden, Idee, Hilfe, Einstellungen; nur, was man darf), jeder mit der
  Zahl, die zählt, darüber die Restzeit der Aktion.
- Suche: Gruppen, Gebiete, Läufe, Personen, Adressen und Befehle; der beste Treffer groß oben, der Rest nach Art, höchstens vier je Art.
  Umlaute (ü, ue, u) und Groß/Klein egal, ein Tippfehler verziehen. Adressen findet sie in allen Gebieten der Aktion und sagt, wenn Karten
  dafür noch fehlen. Vor dem Tippen das zuletzt Geöffnete (nur Kennungen, nur auf dem Gerät) und die häufigen Befehle, die man geben darf. Am
  Handy eine Seite hinter der Leiste, die sich nicht bewegt; am Desktop ein Kasten darunter, Strg K, Pfeile, Enter.
- Zurück des Geräts (Android-Geste, Browser-Pfeil) geht wie der Pfeil unten links Schritt für Schritt: Dialog, Kamera, Suche, Kacheln, Karte des
  Markers (erst „Womit?“, dann „Wo?“), Seite, Liste. Beim Zeichnen nimmt es die letzte Ecke weg, ohne eigene Ecken endet das Zeichnen; beim
  Markieren erst die aufgeklappte Leiste und die Punkte der Strecke, dann endet es wie mit „Fertig“. Erst auf der freien Karte verlässt es die App.
- N2 Seiten: jeder Bereich ist am Handy Vollbild, unten links Zurück (Schritt für Schritt), unten rechts höchstens drei Aktionen; Listen mit Filter. U11: Suche in allen langen Listen.
- N3 Stand: die Suchleiste nennt das Gebiet, um das es geht, und wie weit es ist (sonst alle zusammen), mit einer dünnen Linie am unteren Rand; ein Tipp
  öffnet es. N4: Wie viele Läufe laufen, steht auf der Kachel.
- N3b Beim Server angekommen: liegt Eigenes noch auf dem Gerät (ohne Verbindung sofort, mit Verbindung nach 8 Sekunden ohne Antwort), steht die Zahl mit
  einer Wolke in der Suchleiste, danach kurz ein Haken. Ob andere Geräte es schon haben, weiß die App nicht und sagt es nicht.
- N5 Knöpfe unten rechts: Mein Standort, Lauf starten (im eigenen Lauf seine Uhr), Markieren; nur, was man darf. Markieren führt im eigenen Lauf direkt hinein;
  sonst wählt es das Gebiet (nur bei mehreren), dann Mitmachen, Lauf starten, Weitermachen oder Ohne Lauf, und wird zur Werkbank. „Neues Gebiet zeichnen“ ist seine letzte Zeile.
- N6 Kartenknöpfe rechts: Näher, Weiter weg, Alle Gebiete zeigen, beim Markieren auch Mein Standort; Kompass nur bei gedrehter Karte. Mein Standort verlässt das Gerät nie.
- N7 Karte auf Zuruf: Tipp auf leere Karte blendet alles Schwebende aus; beim Ziehen treten die Knöpfe zurück. Die Zeile mit den Quellen der Karte bleibt immer stehen.
- N9 Alle Häuser: das Auge in den Kartenknöpfen zeigt die Häuser aller Gebiete, die man lesen darf, sobald die Karte nah genug ist (höchstens
  40 Gebiete im Bild). Weiter weg bleibt es bei Grün und Prozent. Es bleibt an, bis man es ausschaltet, auch nach einem Neustart.
- U3 die Suchleiste bleibt im Markiermodus. U9 leise Rückmeldungen: Meldungen nur für Fehler, Gelungenes als kleine helle Notiz.
- U12 ein Eintrag öffnet seine Details, „Auf der Karte“ ist ein Knopf darin.

**Markieren**
- Werkbank: Fortschritt, Status, Werkzeug, Zurück, Fertig; klappt an Ort und Stelle auf, auch als Geste (drücken, ziehen, loslassen).
- Vier Status: Erledigt, Später, Geht nicht, Offen (B7, Radierer). Rückgängig für jeden Schritt.
- Werkzeuge: Tippen, Wischen (B4 breiter Markerstrich), Lasso (B2 gefüllt, nur Häuser des Gebiets, jedes einmal; U10 in der Akzentfarbe),
  Strecke (Weg entlang der Straßen zwischen angetippten Stücken, mit Häusern). Finger und Maus: ruhen gehört dem Werkzeug (ein Ring
  zeigt es), sofort ziehen schiebt die Karte, zwei Finger schieben immer.
- P10 Optionen: Strichbreite Fein/Mittel/Breit, „+ Häuser“ (eine Straße nimmt ihre Häuser mit), „Nur mit Häusern“.
- Ton und Vibration als Wahl; Bildschirm bleibt beim Markieren an.

**Gebiete**
- Zeichnen mit Einrasten und Andocken an Nachbarn (B1), keine kreuzenden Ecken (B3). U6: Zeichnen ist ein Stift-Symbol.
- P4 bearbeiten: umbenennen, Gruppe, neuer Umriss, löschen mit Rückfrage.
- Karte des Gebiets: vorbereitet vom eigenen Server, sonst vom Gerät bei Overpass (fünf Server nacheinander), Fortschritt je
  Gebiet unter der Suchleiste, „Ohne Karte“ mit „Kartendaten laden“, Diagnose-Befund, wenn die Quelle nicht erreichbar ist.
- Ein Haus mit mehreren Hausnummern zeigt sie („Marktstraße 5, 5a, Am Wall 2“, ab der fünften „…“); Blöcke mit Innenhof sind Häuser.
- Fortschritt in Häusern (Erledigt und Geht nicht, durch alle).
- „Grün wächst“ (Wahl des Eigentümers): auf der Karte wird die Fläche jedes Gebiets mit dem Fortschritt grüner, der Rand trägt die Farbe der
  Gruppe. Darin stehen die Prozente, der Name darüber erst, wenn er mit deutlichem Rand ins Gebiet passt. Beides ist Kartenschrift und wächst
  beim Zoomen mit. Was das Gerät nicht weiß, heißt „? %“.

**Gruppen und Aktion**
- P2 Gruppen: Seite aus der Überschrift, darin je eine für Personen, Rechte der Mitglieder, Gruppenlink, Gebiete, Name und Farbe (auch eigene),
  löschen wenn leer. U7: Gruppenwahl als Liste
  mit Suche. B8: Gruppen ohne Gebiet stehen in der Liste.
- P3 Aktion umbenennen (Seite „Aktion“), neue Aktion anlegen.
- P11 Vorlagen (Seite „Aktion“): Karte der Aktion als Datei speichern und laden (v5-Format), Plan als Liste vor dem Übernehmen.

**Läufe**
- P6 Lauf-Seite: Gebiet, seit wann, Häuser, Personen, wer wie viel, Mitmachen, Link teilen und QR-Code zeigen (auch Mitglieder), wer
  mitmachen darf, beenden. Die Liste der Läufe zeigt laufende zuerst, Mitmachen geht dort mit einem Tipp. B10: Mitglieder starten Läufe.
- P6b Sichtbarkeit eines Laufs: nur mit Einladung, die Gruppe (Standard) oder alle Gruppen. Ein Link lädt in jeden davon Gäste ein.
- D1 Fortsetzen: ein beendeter Lauf lässt sich einen Tag lang fortsetzen; die Zeit dazwischen gilt als Pause.
  Beim Verteilen ruht ein Lauf von selbst, wenn sich eine Stunde lang nichts ändert, und endet nach einem Tag. Im Kern gebaut, in der App noch ohne
  eigenen Hinweis; ebenso das Nachtragen von Häusern und einer geschätzten Dauer in einen beendeten Lauf.
- Uhr mit Pausen, Personenzahl über die Zeit, Zeiten nachträglich berichtigen, mehrere Läufe zugleich in einem Gebiet. Kern, Server und
  Gerät; Pause und Berichtigen bekommen ihre Knöpfe mit der neuen Oberfläche.
- B11 Läufe erscheinen ohne Neuladen. B15: Listen zeigen nachkommende Zahlen.

**Team und Zugang**
- P5 Einladen in einem Bildschirm: wer, wohin und wie lange der Link gilt, vorbelegt und direkt zu sehen. Der Link entsteht erst beim Teilen,
  Kopieren oder als QR-Code, je Auswahl einer, für die Leitung auf Wunsch ein weiterer. Offene Einladungen lassen sich benennen, verlängern, teilen und zurückziehen. B9: Beigetretene
  erscheinen sofort.
- P7 Aktivität: je Person „heute N Häuser“ und wann zuletzt, die letzten Änderungen.
- Anmelden mit Passwort oder Passkey; Beitreten per Code oder Link (`#code=…`).
- Einladung als QR-Code zeigen und in der App scannen (Startseite), auch für schon Angemeldete. Der Code wird erkannt, ob getippt, als ganzer
  Link eingefügt oder gescannt; ohne Kamera oder ohne Erlaubnis bleibt das Feld.
- W7a Schalter je Team: die Teamleitung stellt ein, was Mitglieder dürfen (Markieren, Notizen, Läufe starten, Personenzahl, Gäste einladen, beendete
  Läufe berichtigen), auf der Seite der Gruppe.
- W7b Läufe verwalten: die Teamleitung benennt einen Lauf, nimmt einen beendeten ganz zurück (jedes Haus ist dann wie ohne ihn), lässt ihn wieder zählen
  oder löscht ihn und sagt dabei, ob die Häuser bleiben. Stift auf der Seite des Laufs.
- W7c Link und Geräte: ein Team-Link bekommt einen neuen Code, auf Wunsch müssen alle neu beitreten. Die Personenliste weiß, wer wann zuletzt da war, einzelne
  Personen lassen sich entfernen, auf der Seite der Gruppe.
- Ein Einladungslink führt ohne Umweg in seine Aktion, ein Lauf-Link gleich in den Lauf, auch bei offener App. Wer schon mitmachen darf, bleibt
  Mitglied, alle anderen sind Gast bis zum Ende des Laufs. Wer angemeldet ist, wird nichts gefragt. Was angefangen
  ist (Zeichnung, Strecke, Text), geht dabei nicht verloren: der Link wartet, bis es fertig ist.
  Auf dem Telefon öffnet ein Link den Browser, nicht immer die App: dort gibt es „Ich habe die App“ mit dem Code zum Kopieren, oder man macht
  gleich hier mit. In der App führt „Beitreten“ in den Läufen und in der Suche zu Code-Feld und Scanner.

**Notizen und Abholen**
- P8 Hinweise am Haus als Schalter und Notiz, Ring auf der Karte; alle Hinweise eines Gebiets als Liste mit Filter; „Nochmal“ zum Abhaken;
  Notiz zum Gebiet. Sondermarker am Haus oder Straßenstück: Titel, Hinweis, offen oder erledigt, Punkt auf der Karte.
- P8 Sondermarker auch an einem Punkt oder am ganzen Gebiet, mit Art (Vergessen, Noch nicht abgeholt, Besonderheit). Kern, Server, Gerät und Karte;
  anlegen lässt sich in der App bisher nur eine Besonderheit am Haus oder Straßenstück.
- P9 Abholen: Sammelgebiet mit Teilgebieten, „Teilgebiet zeichnen“, übernehmen, „Gebiet erledigt“, zurückgeben.
- P9b Allgemeiner Abhol-Link: einer je Aktion, ohne Gruppe, jederzeit wieder zu zeigen. In „Einladen“ unter „Helfer“; wie lange er gilt, steht
  unter den offenen Einladungen. Wer selbst nur auf Zeit leitet, macht dort weiter eigene Links.
- P9 Gemeinsam einsammeln: Übernehmen beginnt einen Lauf, die Nächsten machen darin mit, Verlassen gilt nur für einen selbst, und mit dem Letzten
  ist das Gebiet frei. Ein Gebiet je Person zur selben Zeit (die Leitung der Aktion darf mehr). „Gebiet fertig“ geht in beiden Aufgaben ohne ein
  markiertes Haus und lässt sich zurücknehmen. Kern, Server und Gerät; Mitmachen, „Gebiet fertig“ und Zurücknehmen bekommen ihre Knöpfe
  mit der neuen Oberfläche.
- Verteilen und Einsammeln getrennt je Gebiet: eigene Markierungen, Läufe und Zuteilung. Kern, Server und Gerät; die Bedienung für das
  Einsammeln in einem Verteilgebiet kommt mit der neuen Oberfläche.
- Seite „Aktion“, nur für die Leitung: Zeitfenster, Aufgaben einzeln planen, starten, beenden und abschalten. Vor dem Speichern steht da, wie
  viele Läufe damit enden.
- Mitgliederzahl je Gruppe: Kern, Server und Gerät; die Bedienung kommt mit der neuen Oberfläche.

**Einstellungen und Diagnose**
- P1 Akzentfarbe (sechs und eine eigene), Design Hell/Dunkel/Gerät, OLED-Schwarz, mehr Kontrast, Strichbreite, Vibration, Ton, Bildschirm
  bleibt an, Straßenkarte ein/aus, Sprache Deutsch/Englisch, Jetzt abgleichen, Version.
- P1 „Linke Hand“ legt Marker und Werkbank nach links.
- P1 Diagnose wie v5: Befunde in Worten, dann Engine, Sync, Netz, Karte (fps), Markieren, Log; Bericht kopieren oder herunterladen, ohne
  Namen, Orte oder Adressen. Diagnose-Modus mit `?diag=1`. Das Log bleibt bis 1 MB und sieben Tage auf dem Gerät, auch nach Neuladen und Absturz;
  „Vorherige Sitzung“ zeigt die letzte, höchstens ihre jüngsten rund 160 kB, und der Bericht nimmt sie mit. Abmelden löscht es.
- Hilfe: Fragen zum Aufklappen mit Suche, nur zu dem, was die Person darf. Ein Test hält sie an den Wörtern der App fest.
- Als App installieren: der Weg für iPhone, iPad, Android und PC, das eigene Gerät zuerst; ein Knopf, wo der Browser es anbietet.
- „Nach Updates suchen“ von Hand: aktuell, wird geladen, keine Verbindung oder wartet auf Ungespeichertes; sonst
  wird eine neue Version sofort angeboten.

**Offline**
- Start ohne Netz aus dem Service Worker, Weiterarbeiten in der zuletzt geöffneten Aktion; Änderungen im Ausgang, nachgeliefert beim
  Wiederverbinden. Abmelden räumt das Gerät.
- Der Stand der drei zuletzt bearbeiteten Gebiete bleibt auf dem Gerät. Fehlen dem offenen Gebiet Häuser oder Stand, steht es unter der Suche.

**Ausprobieren**
- Probe-Aktion ganz im Gerät, mit erfundener Stadt und Personen je Rolle.

## W. Vom Eigentümer gewünscht (23.12.2026)

Reihenfolge und Umfang klärt der Entwicklungsplan. Hier steht nur, was gewünscht ist.

- W1 Bedienung und Aussehen neu, auf Telefon und Desktop: Material 3 Expressive mit der Ruhe der Noctalia-Werkzeuge, einfache Menüs, durchdachte
  Plätze für Knöpfe. Abgelehnt sind die gestapelten Seitenmenüs links und rechts auf dem Desktop (N8) und die heutige Suche mit Team und Links.
- W2 Als installierte App vollwertig nutzbar. Updates kommen von selbst oder auf „Nach Updates suchen“ (`docs/ARCHITEKTUR.md` §3).
- W3 Funktionsumfang von v5, neu gedacht (Abschnitt V).
- W4 Karte flüssig bei vielen Gebieten und großen Städten, vor allem auf Handys.
- W5 Straßen-Engine neu durchdacht und sparsam. Der Ansatz von v5 gilt als der beste, war aber noch zu schwer.
- W6 Lauf-Räume: Standort freiwillig, datenschutzfreundlich und sicher teilen, kurze Nachrichten an die Gruppe, Marker mit Nachricht auf der Karte.
- W7 Berechtigungen überarbeiten. Fertig im Kern und am Server: einzelne Fähigkeiten je Person (`PATCH /v6/grants/:id`, auch in Einladungen), Rechte mit
  Ende, dazu die neuen Fähigkeiten Nachrichten schreiben, Marker setzen und geteilte Standorte sehen. Gäste eines einzelnen Laufs: der Link eines
  Laufs lässt nur in diesen Lauf, und der Zugang endet mit ihm; was ohne Netz davor markiert wurde, reicht das Gerät noch 2 Stunden lang nach.
  Kam davon etwas zu spät, zeigt die App das noch nicht, nur dass der Zugang beendet ist.
  Es fehlt die Oberfläche für die Fähigkeiten.
- W8 Sicherheit mit Angriffstests prüfen und verbessern.
- W9 Zwei Links: `main` und der zuletzt geprüfte Pull Request laufen (`docs/ARCHITEKTUR.md` §4.5). Unstable zeigt immer einen Pull Request mit allen,
  auf denen er aufbaut, nicht alle offenen zusammen.
- W10 Fehler oder Idee aus der App melden, technische Logs nur auf eigene Auswahl. Fertig: melden mit einem Satz, vorher alles ansehen,
  was gesendet wird (der Schalter für die Logs ist anfangs aus, nur für die Leitung an), ohne Netz warten lassen, Liste für die Leitung mit Suche und Abhaken.
  Ein Screenshot kann mit, ausgewählt aus den Bildern des Geräts: den Bildschirm selbst aufnehmen können Browser auf Android nicht.
  „Wo hakt es?“ ist freiwillig, reicht aber auch ohne Text; über die Kachel „Melden“ und die Suche („Problem melden“) beginnt das Melden damit. Eine Idee hat ihren eigenen Einstieg: Kachel, Einstellungen und Suche. Schwere Fehler (Abgleich,
  Anmelden, oder das Log zeigt, dass Arbeit verloren gehen kann) stehen vor dem übrigen Offenen, gefiltert wird nach Art und Bereich. An jeder Fehlermeldung
  in einer Aktion steht „Melden“ und nimmt ihre Worte mit, nach einem Absturz auch. Vor dem Beitreten geht es nicht, dort gibt es noch keine Leitung.
- W11 Statistik: Fortschritt aller Gebiete mit ihren beendeten Läufen, Verlauf je Gebiet als Zeitleiste, Auswertung für die Leitung (Personenstunden, Häuser je
  Personenstunde je Gruppe und Gebiet, Personen je Lauf), CSV. Gerechnet wird in `fm-bilanz`. Beendete Läufe bleiben für immer im Schnappschuss.
  Läuft ein Einsammel-Lauf 12 Stunden ohne Pause, gilt er als vergessen: seine Häuser zählen, seine Zeit nicht. Ein als fertig gemeldetes Gebiet steht bei
  100 % mit dem Hinweis, dass es als Ganzes gemeldet ist. Seine geschätzte Dauer steht nur in der Zeitleiste, weil niemand sagt, wie viele unterwegs waren.
  Ein kleiner Umschalter zeigt statt der Gebiete die beendeten Läufe nach Tag. Am PC steht die Zeitleiste des gewählten Gebiets neben allen Gebieten,
  die Karte zeigt es im Stand der gewählten Aufgabe, und die Liste links macht so lange Platz.
  Fortschritt und Zeitleiste sagen auch, wie lang die Straßen und wie groß die Fläche sind. Gezählt werden die Straßen beim Anheften der Karte
  (`MapPins.streets_m`): Gebiete von vorher sagen nur ihre Fläche, bis ihre Karte neu gemacht wird,
  also bis ihr Umriss sich ändert. Eine Straße auf der Grenze zählt in beiden Gebieten, wenn in beiden Häuser daran stehen.
  „Läufe auf der Karte“ (Knopf neben dem Balken) gibt jedem Lauf eine Farbe, seinem Punkt und seinen Häusern: am PC auf der Karte daneben, auf dem Handy
  mit der Karte oben und der Zeitleiste als Blatt darunter. Ein Lauf lässt sich allein zeigen (PC: Zeiger oder Tastatur, Handy: antippen). Die sechs
  neuesten Läufe haben eine eigene Farbe (`model/lauffarben.rs`), die ein neuer Lauf nicht ändert, ältere und zurückgenommene sind grau wie „Ohne Lauf“.
  Es fehlen Sonderänderungen und der genaue Stand
  eines Sammelgebiets: Häuser, die in ihm und in einem Teilgebiet erledigt sind, lassen sich nicht unterscheiden. Gezählt wird der höhere Stand, der Fortschritt
  sagt dann „mindestens“, und die Zeitleiste kennt nur die Häuser des Gebiets selbst.

## O. Offen in Version 8

- B6 Werkbank ruckelt beim Auf- und Zuklappen: im Browser nicht nachgestellt; auf dem Telefon mit Diagnose → Karte (fps) messen.
- U8 Abstände und Eingabefelder in Formularen: teilweise; einzelne Blätter fehlen noch in `design-check.mjs`.
- Erste Einrichtung in der App: gebaut (`docs/ARCHITEKTUR.md` §4.6). Offen: auf einem echten Telefon und gegen das echte Cloudflare bestätigen.
- Fortschrittszeile „Karte wird gemacht“ (Overpass, Server nacheinander) auf einem echten Telefon bestätigen.
- Live-Verbindung riss laut einem Bericht siebenmal ab (Code 1006) und kam erst nach gut sechs Minuten wieder; Ursache ungeklärt.
- P5 Ein Link für die Leitung gilt für eine Person, jeder andere für hundert. Der Server kann die Zahl ändern, die App bietet es noch nicht an.
- P9 Ungeprüft: ob „Gebiet erledigt“ wartet, bis das Blatt des Gebiets geladen ist.
- Prüfen, ob es Passwort ändern und Aktion archivieren in der App gibt; Fehlendes nachziehen.

## I. Infrastruktur und Messen

- Rechenzeit je Anfrage auf Cloudflare nachmessen, auch direkt nach einem Kaltstart: bisher nur lokal gemessen (`docs/ARCHITEKTUR.md` §5a).
- Auf echten Telefonen messen: Antippen bis Farbe, Ableiten einer dichten Zelle, Overpass aus dem Browser (CORS), Offline-Start auf iOS.
  Für die Karte sagt es der Diagnose-Bericht: Link mit `?stadt&diag=1` öffnen, „Leitung der Aktion“ ausprobieren, das Diagnose-Blatt schließen,
  Karte 20 Sekunden bewegen, in einem Gebiet mit „Tippen“ zehn Häuser antippen, Bericht kopieren. Darin: Anteil langsamer Bilder beim Bewegen =
  `map.moving.over32` geteilt durch `count` von `map.moving_ms` (p50 und p95 gelten nur für die letzten 200 Bilder, Kameraflüge der App zählen
  mit); `map.tap_ms` (Antippen bis Farbe); `map.fed` (Daten der Aktion neu an die Karte gegeben).
  Danach entscheiden, ob Kopie und Sync einen eigenen Kern-Worker brauchen (`docs/ARCHITEKTUR.md` §3).
- `fm-host` teilen: Traits (Ring 1) und D1-/Worker-Seite (Ring 2); heute sieht die native Ringprüfung die Plattformseite nicht.
- Pfade `/v6/...` und `/v7/pieces` zu einem Schema vereinheitlichen; Protokollversion nicht mehr „v6“ nennen.
- Die Migrationen des Verzeichnisses zu einem Anfangsschema zusammenfassen.
- Der Eigentümer ersetzt das Startpasswort des Kontos `inhaber` durch einen Passkey und löscht die Datei mit den Zugangsdaten. Ob das
  geschehen ist, ist nicht bekannt.
- Zwei einmalige, ungeklärte Hänger: Zeitüberschreitung im Bench-Flow; in `measure.mjs` ein angetipptes Haus ohne Farbe nach 10 s. Beim nächsten
  Auftreten Ort und Zustand festhalten.
- Den Rand-Flow gegen die echte Instanz (`flyer-map-8`) wiederholbar machen.
- `measure.mjs`: die Blockade-Grenze von 150 ms ist in Headless-Chromium (WebGL in Software) nicht stabil; eine Messung finden, die App-Arbeit
  von Zeichenarbeit trennt.
- GitHub Actions auf Node 24 heben; beim nächsten Rust-Update `result_unit_err` in `fm-app/src/core/directory.rs` mit eigenem Fehlertyp lösen.

## R. Umbau nach dem Technik-Manifest

- **Texte nach Fluent**: Der Katalog steht (`fm-app/i18n/<sprache>/<bildschirm>.ftl`, Deutsch und Englisch, Aufruf `t().karte_naeher()`, ansehen mit
  `?sprache=en`). Umgezogen sind Karte, Suche, Navigation, Listen, Einstellungen und die Seite „Aktion“, die Sprache wählt man in den
  Einstellungen. Es fehlen die Dateien, die `fm-app/src/text/fixed.rs` aufzählt; diese Liste wird nur kürzer. Danach ein Skill `texte` (Skill `skills-pflegen`) und Weblate.
- **JS nach Rust** (neu entworfen, nicht übersetzt; `docs/MANIFEST-TECHNIK.md` §1):
  - `js/store.js` (IndexedDB): typisierte Schlüssel und Fehler; am wichtigsten, weil Ausgang und Kopie daran hängen.
  - `js/derive.js`: Auftragsliste zum Hintergrund-Thread; das Nachrichtenformat wird ein Rust-Typ, `derive-worker.js` bleibt nur Start.
  - `js/passkey.js`: Base64url aus `fm-identity`, WebAuthn über `web-sys`.
  - `js/share.js`, `js/sound.js`, `js/wake.js`, `js/locate.js`, `js/diag.js`: Browser-APIs über `web-sys`; was dort fehlt (Wake Lock,
    `navigator.connection`, `deviceMemory`), über eine kleine Rust-Hülle. Der Code aus dem Link wird dabei nur noch von
    `fm_protocol::normalize_code` gelesen, heute zusätzlich von einem Muster in `share.js`.
- **Zu lange Dateien teilen** (über 300 Zeilen): `fm-app/src/core/mod.rs`, `fm-app/src/map/layers.rs`, `fm-app/src/screens/start.rs`,
  `fm-app/src/map/view.rs`, `fm-client/src/device.rs`, `fm-client/tests/device.rs`.
- Die Engine aus der Byte-Gleichheit mit v5 lösen (camelCase, JS-Zahlenformat); die Testvektoren in `fm-pack` bleiben als Verhaltensprüfung.
- Abmelden, seltene Reste: Ein anderer Tab kann seine Kopie oder sein Protokoll knapp nach dem Löschen noch einmal ablegen, und antwortet
  IndexedDB gar nicht, wartet das Abmelden darauf ohne Zeitgrenze (`fm-app/src/core/abmelden.rs`).
- Kommentare und Namen bereinigen, die noch „aus 6“ oder „v5 request“ sagen.

## V. Aus v5, noch nicht in Version 8

Vor dem Bauen im Branch `referenz/v5` nachsehen, ob und wie es dort war (Skill `v5-feature-neu-denken`); hier steht nur, was dort gefunden wurde.

- Auswertung nach der Aktion: Countdown bis zum Ende der Aktion, Zahlen je Gruppe (Läufe, Zeit, Personenstunden, Häuser) für die
  Nachbesprechung und die Planung (`src/v5/app/roomsLogic.ts`).
- Große Gebiete: die Teile nahe der zuletzt angesehenen Stelle zuerst laden (`src/v5/app/lastView.ts`).
- „Mehr“-Menü im Kopf eines Blatts für seltene und zerstörende Aktionen (`src/v5/app/overflowMenu.tsx`).
- Brainrot-Modus: Menüknopf fünf Sekunden halten öffnet ein stummes Video in einem kleinen verschiebbaren Fenster (`src/v5/app/focusVideo.tsx`).
