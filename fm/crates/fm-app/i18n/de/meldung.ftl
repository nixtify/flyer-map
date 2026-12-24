### Ein Problem oder eine Idee melden, und die Liste der Meldungen für die Leitung.

meldung-melden = Problem melden
meldung-liste = Meldungen
meldung-eine = Meldung
meldung-art = Art
meldung-fehler = Fehler
meldung-idee = Idee
meldung-was-ist-passiert = Was ist passiert?
meldung-was-fehlt-dir = Was fehlt dir?
meldung-logs-gehen-mit = Technische Logs gehen mit
meldung-logs-ohne = Ohne Namen, Orte und Links
meldung-logs-ansehen = Logs ansehen
meldung-senden = Senden
meldung-angekommen = Meldung gesendet
meldung-wartet = Die Meldung geht raus, sobald es wieder geht
meldung-abgelehnt = Der Server nimmt diese Meldung nicht an.
meldung-verloren = Nicht gesendet. Dein Text ist noch da.
meldung-offen = Offen
meldung-erledigt = Erledigt
meldung-wieder-oeffnen = Wieder öffnen
meldung-aeltere = Ältere laden
meldung-suchen = In den Meldungen suchen
meldung-keine = Keine Meldungen
meldung-keine-text = Hier steht, was andere aus der App melden.
meldung-laedt-nicht = Lädt gerade nicht
meldung-laedt-nicht-text = Der Server ist nicht erreichbar.
meldung-nochmal = Nochmal versuchen
meldung-weg = Nicht mehr da
meldung-weg-text = Diese Meldung wurde gelöscht.
meldung-nicht-geaendert = Der Server antwortet gerade nicht.
meldung-aufgefallen = Aufgefallen
meldung-alle-logs = Alle Logs
# $n (Number) - wie viele Einträge
meldung-eintraege = { $n ->
    [one] { $n } Eintrag
   *[other] { $n } Einträge
}
# $n (Number) - wie oft
# $zuletzt (String) - Uhrzeit
meldung-mal = { $n ->
    [one] Einmal, { $zuletzt }
   *[other] { $n }-mal, zuletzt { $zuletzt }
}
meldung-kopieren = Kopieren
meldung-kopiert = Meldung kopiert
meldung-kopieren-ging-nicht = Kopieren ging nicht.
meldung-geraet = Gerät
meldung-version = Version
meldung-messwerte = Messwerte
meldung-verlauf = Verlauf
meldung-ohne-logs = Keine Logs dabei
meldung-ohne-logs-text = Diese Meldung kam ohne Logs.
meldung-zurueck-zur-meldung = Zurück zur Meldung
# $uhrzeit (String)
meldung-heute = Heute, { $uhrzeit }
# $uhrzeit (String)
meldung-gestern = Gestern, { $uhrzeit }
# $tag (String) - Tag und Monat
# $uhrzeit (String)
meldung-am = { $tag }, { $uhrzeit }
# $wann (String) - Tag und Uhrzeit
meldung-geschrieben = Geschrieben: { $wann }
# $n (Number) - wie viele Meldungen auf dem Gerät warten
meldung-beim-abmelden = { $n ->
    [one] Eine Meldung ist noch nicht beim Server. Beim Abmelden wird sie von diesem Gerät gelöscht. Öffne die Aktion mit Netz, dann geht sie raus.
   *[other] { $n } Meldungen sind noch nicht beim Server. Beim Abmelden werden sie von diesem Gerät gelöscht. Öffne die Aktion mit Netz, dann gehen sie raus.
}
