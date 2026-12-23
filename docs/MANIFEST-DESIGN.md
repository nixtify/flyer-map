# Design-Manifest Flyer Map

Verbindlich für jede Oberfläche in `fm/crates/fm-app`. Wer eine Oberfläche baut oder ändert, liest dieses Dokument vorher, prüft danach
jede Regel ab (Checkliste in §8) und lässt `node scripts/fm-e2e/design-check.mjs` laufen. Eine Abweichung braucht die ausdrückliche
Zustimmung des Eigentümers; „sah so besser aus“ reicht nicht. Die Beispiele unter den Regeln sind echte Fehler, die passiert sind.

Grundlage ist Material 3 Expressive, kombiniert mit der Ruhe der Noctalia-Werkzeugfamilie (Wunsch des Eigentümers, 23.12.2026). Aus Material
kommen Farbrollen hell und dunkel, Formskala, Federn und Tippziele. Aus Noctalia kommen ein einziger Akzent je Ansicht für das, was jetzt zählt,
Ebenen durch fein abgestufte Flächen und dünne Linien statt Schatten, dichte und trotzdem ruhige Anordnung. Der Eigentümer hat die Skizzen
am 23.12.2026 gewählt; das Bedienkonzept daraus sind die [UI-Vorgaben](https://claude.ai/artifact/AJFxXzrRsTztPBLei27qaS). Sie legen Aufbau,
Zustände und Abläufe fest, dieses Dokument die Regeln für alles darin. Widersprechen sie sich, gelten die UI-Vorgaben. Der Eigentümer hat
sie samt Prototyp am 24.12.2026 als grobe Grundlage angenommen; wo seine Rückmeldung davon abweicht, gilt die Rückmeldung (§0a).
Einzelheiten, die in den UI-Vorgaben unter „Annahmen“ stehen (etwa die Grenze von 840 px), hat er nicht eigens bestätigt.
Die Werte stehen in `fm/crates/fm-app/style/00-tokens.css`, die Bausteine in `fm/crates/fm-app/src/ui/`; zu sehen sind alle unter `?baukasten`.
Technische Regeln (Rust, Texte, Dateien) stehen in `docs/MANIFEST-TECHNIK.md`.

**Heute und nach dem Umbau.** Die heutige App folgt den UI-Vorgaben noch nicht, umgebaut wird in Etappe 4 des Entwicklungsplans. Bis eine
Ansicht umgebaut ist, behält sie bei Korrekturen ihren Aufbau. Für sie gelten §0.3, §0.4, §0a.2 bis §0a.4, §3, §7.1, §7.2 und der letzte
Satz von §0.1 samt ihren Punkten in der Checkliste und den Verweisen auf den Einladesatz noch nicht, alles andere schon. Der Umbau passt
`bench-flow.mjs` und `design-check.mjs` im selben Pull Request an.

## 0. Leitbild

1. **Die Karte ist alles.** Wie bei Google Maps schwimmen wenige, klare Bedienelemente über der Karte. Im Arbeitsmodus gehört der
   Bildschirm der Karte (§7). Sie verschiebt sich nie, wenn sich etwas öffnet, und über ihr liegt höchstens **eine** Fläche.
2. **Symbol statt Wort**, wo das Symbol eindeutig ist (Gebiet zeichnen ist ein Stift, nicht „Gebiet zeichnen“).
3. **Unter 840 px gilt der Aufbau vom Handy**, wie eine installierte App: Kacheln als Menü, ein Blatt von unten für den Inhalt, keine Reiter (§0a).
   Eine Kachel sieht nur, wer ihr Thema benutzen darf.
   Ab 840 px schwebt links **eine** Insel, in der sich Liste, Details, Suche und Einladen ablösen. Rechts klappt nichts auf.
4. **Zurück führt genau einen Schritt zurück**, gleich ob Pfeil, Android-Geste oder Escape. Einen Dialog auf einem Blatt gibt es nicht:
   auch eine Bestätigungsfrage löst den Inhalt in derselben Fläche ab.
5. **Nichts Schwebendes verdeckt, was man braucht.** Knöpfe, Kacheln, Statusleiste, Meldungen und Blasen liegen nie auf Inhalt, den man
   lesen oder antippen muss; Listen lassen sich über schwebende Knöpfe hinaus scrollen, Meldungen stehen über den Knöpfen.
6. **Es muss mit Hunderten gehen**: Gruppen, Gebiete, Läufe, Personen. Listen haben Suche, eine Auswahl ist eine Liste mit Suche, keine
   Punktreihe (§2).
7. **Ausbauen heißt vollständig ausbauen.** Wer eine Sicht baut, baut sie ganz: Einstellungen zum Aussehen sind nicht „hell/dunkel“,
   sondern alles, was dazugehört (Farbthemen, Hell, Dunkel, OLED-Schwarz, eigene Farbe, Kontrast). Vorher sammeln, was v5, die Plattform
   und gute Apps dazu bieten; dann entscheiden, was hineingehört.

8. **Jeder Knopf hat einen durchdachten Platz.** Knöpfe werden nicht aneinandergereiht oder untereinander gestapelt, bis alle da sind. Zuerst
   steht fest, was am häufigsten gebraucht wird: das ist die eine gefüllte Hauptaktion und bekommt den besten Platz.
   Seltenes kommt eine Ebene tiefer, Zerstörendes weg vom Daumen.
9. **Menüs so einfach wie möglich**: wenige Einträge, klare Gruppen, höchstens eine Ebene auf einmal.

## 0a. Rückmeldung des Eigentümers zum Prototyp (24.12.2026)

1. **Schnell, flüssig, nicht im Weg.** Die Karte hat Vorrang, jeder Ablauf braucht so wenige Handgriffe wie möglich. Oben liegt höchstens eine
   schmale Zeile: der Fortschritt im Prototyp war zu dick. Beim Markieren bleibt am meisten Karte frei (so verstanden:
   dort muss man kleine Punkte genau sehen).
2. **Handy: Kachelmenü statt Reiter.** Eine Kachel öffnet genau ihr Thema (Läufe, Team), Reiter daneben wären doppelt. Das Menü darf
   weitere Kacheln bekommen, auch für die Verwaltung.
3. **Den Platz auf dem Handy nutzen.** Ein Blatt zum Bearbeiten (Einladen, Gruppe) öffnet groß, nichts quetscht sich oder verrutscht.
4. **Die Suchleiste geht über die ganze Breite und bleibt beim Öffnen an ihrem Platz.** Der Zurück-Pfeil ersetzt das Suchsymbol an derselben
   Stelle. Offen: ob sie auf dem Handy dauerhaft die schmale Zeile oben bildet („vielleicht eine Suchleiste“); das klärt der nächste Prototyp.
5. **Aktionen einer Ansicht oder eines Blatts nie untereinander stapeln.** Zusammengehörige sind zum Beispiel drei Symbole unten rechts in
   der Ecke. Die Kartenknöpfe (§7.3) sind damit nicht gemeint, ihre Anordnung klärt der nächste Prototyp.
6. **Keine Werbe- oder Erklärtexte** in der Oberfläche, außer der kurzen Hilfszeile aus §4.2. Wie etwas geht, steht auf einer eigenen Hilfeseite.
7. Gefallen haben Aussehen der Knöpfe, Farben, Kachelmenü und die Leiste beim Markieren. Noch nicht gut ist die Anordnung: vor dem Bau einer
   Ansicht zeigt ein überarbeiteter Prototyp sie, und der Eigentümer bestätigt.

## 1. Platz bestimmt das Layout, nicht der Zufall

1. **Nichts rutscht in eine zweite Reihe, weil der Platz nicht reicht.** Eine Reihe gleichartiger Elemente (Farbkreise, Reiter,
   Kennzahlen) wird so gebaut, dass sie immer in eine Reihe passt: feste Spaltenzahl, die Elemente werden kleiner
   oder größer (`grid-template-columns: repeat(n, 1fr)`), nicht umgebrochen. Passt sie auf 360 px nicht, ist es keine Reihe, sondern
   eine Liste oder ein waagerecht wischbarer Streifen, dessen Anschnitt zeigt, dass es weitergeht.
   Fehler, der passiert ist: sieben Farbkreise in der ersten Reihe, der Kreis „Eigene Farbe“ allein in der zweiten.
2. **Kein `flex-wrap` für Bedienelemente.** Umbruch ist nur für Fließtext erlaubt.
3. **Nichts läuft seitlich aus dem Bildschirm** (kein waagerechtes Scrollen der Seite, kein abgeschnittener Text ohne Auslassung).
4. Gebaut und geprüft wird zuerst für **360 px Breite**, dann 390, 820 (Tablet) und 1280 (Desktop), jeweils hell und dunkel.

## 2. Viele Einträge sind eine Liste

1. **Auswahl aus mehr als vier Dingen oder aus unterschiedlich langen Texten: eine Liste**, nie eine Wolke aus Chips. Jede Zeile
   ist volle Breite, gleich hoch, mit Symbol oder Avatar links, Titel, höchstens einer Unterzeile, Aktion rechts.
   Fehler, der passiert ist: „Gruppenleitung · Gruppe Nord“, „Mitglied · Gruppe Süd“ … als 14 Chips unterschiedlicher Breite.
2. **Keine Kreuzprodukte.** Was aus zwei Fragen besteht (Rolle und Gruppe), wird in zwei Schritten gefragt: erst die Rolle (Liste),
   dann der Ort (Liste oder Auswahl mit Suche). Nie alle Kombinationen untereinander.
   Beim Einladen übernimmt der Satz diese Aufgabe (§3.3), jedes Wort hat seine eigene Auswahl.
3. **Ab acht Einträgen gibt es eine Suche** über der Liste.
4. **Viele Einträge rücken nicht ein.** Gruppiert wird mit einer Abschnittsüberschrift über den Zeilen, nicht durch Einrücken oder
   verschachtelte Karten. 20 Einträge sehen aus wie 2 Einträge, nur länger.
5. **Eine Liste ist kein Stapel gleicher Kästen.** Sie hat eine Ordnung, die der Aufgabe folgt (läuft gerade, meine, übrige), und zeigt je Zeile
   nur, was bei der Wahl hilft. Verschiedene Dinge (Teams, Orte, Befehle, Einladungslinks) stehen nicht gleichrangig untereinander.
6. Chips nur für **höchstens vier kurze Filter** in einer Reihe (zum Beispiel Log-Stufe), alle gleich hoch.

## 3. Bestand in der Liste, Neues im selben Platz

1. Eine Liste zeigt, **was es gibt** (Personen, offene Einladungen, Gebiete, Läufe).
2. **Etwas anlegen löst die Liste ab**: am PC in der Insel, auf dem Handy im Blatt, nie als zweites Fenster darüber. Das Ergebnis
   erscheint an derselben Stelle. Zurück führt zur Liste, dort steht der neue Eintrag.
   Fehler, der passiert ist: Formular „Jemanden einladen“ mitten auf der Seite, darunter der Code als lose Karte.
3. **Sinnvoll vorbelegen statt abfragen.** Einladen ist ein Satz mit antippbaren Wörtern (Rolle, Gruppe, Dauer); wer nichts ändert, braucht
   nur die Hauptaktion.
4. Keine eigenen Reiter für etwas, das zu einer Liste gehört: Einladungen gehören zu **Personen** (offene Einladungen als
   Abschnitt der Liste), nicht in einen Reiter „Zugänge“.

## 4. Text: kurz, sachlich, kein KI-Ton

1. **Beschriftungen sind Wörter, keine Sätze**: „Einladen“, „Rolle“, „Gruppe“, „Gültig bis 6.12.“. Ausnahmen: der Einladesatz (§3.3) und die
   Zustände in Punkt 5.
2. **Keine Erklärsätze unter Überschriften.** Was die Oberfläche selbst zeigt, wird nicht beschrieben. Erklärung nur, wo ein Fehler
   droht, als kurze Hilfszeile direkt am Feld oder als Bestätigungsfrage vor etwas, das sich nicht zurücknehmen lässt.
   Fehler, der passiert ist: „Wer den Code bekommt, tritt mit dieser Rolle bei. Ein Code gilt eine Woche.“
3. Keine Füllwörter, keine Begeisterung, keine Gedankenstriche, korrekte Umlaute, Du-Form.
4. Zahlen mit Einheit, deutsch formatiert („1,2 km“, „14:05“, „6.12.“).
5. **Leer, lädt, Fehler und offline sind eigene Zustände** mit einem Satz und einer Aktion.
6. Deutsch und Englisch passen in jede Fläche.

## 5. Abstände und Lesbarkeit

1. **Raster 4 px.** Erlaubte Abstände: 4, 8, 12, 16, 24, 32. Seitenrand 16, zwischen Abschnitten 24, innerhalb eines Abschnitts 8 bis
   12, zwischen Überschrift und ihrem Inhalt 8 (die Überschrift gehört sichtbar zum Inhalt darunter, nicht zu dem darüber).
2. **Keine Karte in einer Karte.** Eine Fläche, ein Rand, ein Radius pro Ebene; Radien verschachtelter Flächen sind konzentrisch.
3. **Lesbarkeit auf dem Telefon:** Fließtext mindestens 14 px, Beschriftungen unter Symbolen mindestens 12 px, Titel einer Zeile 16 px;
   ein Listeneintrag hat eine Titelzeile und höchstens eine Unterzeile; Kontrast mindestens 4,5:1; **keine Festbreitenschrift für Bedientext** (nur für Codes).
4. **Tippziele: sichtbar mindestens 40 × 40 px, die Tippfläche 48 × 48 px** (die Fläche reicht über den sichtbaren Knopf hinaus).
5. Gleiches sieht gleich aus: gleiche Höhe, gleiche Radien, gleiche Abstände für gleiche Elemente auf allen Seiten. Bausteine aus
   `fm-app/src/ui/` benutzen, keine Einzelanfertigungen.

## 6. Bewegung

1. Animationen ja: sie zeigen, woher etwas kommt und wohin es geht (Knopf wird Karte, Leiste klappt auf).
2. Nur `transform` und `opacity`, 150 bis 320 ms, Federkurven aus den Tokens; `prefers-reduced-motion` schaltet sie ab.
3. Platz schaffen heißt **zurücktreten, nicht verschwinden**: beim Ziehen der Karte treten Knöpfe zurück und kommen wieder. Nichts,
   was man braucht, ist ohne sichtbaren Weg zurück weg.
4. Eine Animation blockiert nie eine Eingabe und hinterlässt keine Reste (keine Linie beim Zuklappen).

## 7. Karte und Werkzeuge

1. **Im Arbeitsmodus gehört der Bildschirm der Karte.** Markieren ist Feinarbeit auf kleinen Telefonen: oben (am PC in der Insel) Fortschrittsring,
   Gebietsname und „Fertig“, unten die Statusleiste mit allen vier Status. Werkzeug und Zurücknehmen liegen am PC daneben, auf dem Handy
   rechts darüber. Die Leiste behält immer Höhe und Platz: sie klappt nicht auf und zu und tritt auch beim Ziehen nicht zurück. Kein
   Hinweistext erklärt die Bedienung (Erklärungen nur in der Hilfe). Das ersetzt die heutige Werkbank.
2. Wenig Festes in Ruhe. Handy: oben der Fortschritt, rechts der Zoom, unten Kachelknopf und Hauptaktion. PC: links die Insel, unten rechts
   der Zoom. Eine Suche findet Gruppen, Gebiete, Personen, Straßen und Befehle, der beste Treffer steht groß oben.
3. Die Kartenknöpfe: Näher, Weiter weg, Mein Standort, **Alle Gebiete zeigen**; der Kompass nur bei gedrehter Karte.
4. Status-Farben sind fest (Erledigt grün, Später gelb, Geht nicht rot, Offen grau) und folgen nicht der Akzentfarbe. Farbe allein
   trägt nie eine Bedeutung: jeder Status hat dazu ein Symbol und einen Namen.

## 8. Prüfen (Pflicht vor jedem Push, der die Oberfläche ändert)

Automatisch: `node scripts/fm-e2e/design-check.mjs` (nach `scripts/fm-web-build.sh --release`). Er öffnet jede Seite und jedes Fenster
auf 360, 390 und 1280 px, hell und dunkel, und schlägt fehl bei:

- Elementen einer Reihe (`[data-row]`), die nicht auf einer Höhe stehen (Umbruch),
- `flex-wrap: wrap` an einem Behälter mit Knöpfen,
- waagerechtem Überlauf der Seite oder eines Blatts,
- Zeilen einer Liste mit unterschiedlicher Höhe (gleiche Art),
- Chip-Gruppen mit mehr als vier Chips,
- sichtbaren Tippzielen unter 40 px (bei Feldern zählt das ganze Feld), Text unter 12 px, Festbreitenschrift außerhalb von Codes,
- Sätzen unter Überschriften (Absatz mit Punkt direkt nach einer Überschrift in Seiten und Fenstern).

Von Hand, mit Bildschirmfotos auf 360 px (hell und dunkel), für jede geänderte Seite:

- [ ] Passt jede Reihe in eine Reihe? Ist etwas allein in eine zweite Reihe gerutscht?
- [ ] Sind Auswahlen mit mehr als vier Einträgen Listen? Gibt es ein Kreuzprodukt?
- [ ] Löst Neues die Liste im selben Platz ab, ohne zweite Fläche darüber?
- [ ] Geht der häufigste Ablauf mit weniger Handgriffen? Bleibt genug Karte frei (§0a)?
- [ ] Hat der Bildschirm genau eine gefüllte Hauptaktion?
- [ ] Führt Zurück genau einen Schritt zurück?
- [ ] Steht irgendwo ein Erklärsatz, den man streichen kann? Streichen.
- [ ] Stimmen die Abstände (Raster 4, Abschnitte 24, Überschrift näher am eigenen Inhalt)?
- [ ] Sind alle Einträge einer Liste gleich hoch und gleich gebaut, auch bei 20 und mehr?
- [ ] Ist alles auf dem Telefon ohne Zoomen lesbar und mit dem Daumen treffbar?
- [ ] Gibt es für alles, was zurücktritt, einen sichtbaren Weg zurück?
