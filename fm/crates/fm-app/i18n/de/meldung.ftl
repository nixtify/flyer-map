### Ein Problem oder eine Idee melden, und die Liste der Meldungen für die Leitung.

meldung-melden = Problem melden
meldung-liste = Meldungen
meldung-eine = Meldung
meldung-art = Art
meldung-fehler = Fehler
meldung-idee = Idee
meldung-idee-einreichen = Idee einreichen
meldung-idee-auch = vorschlag wunsch verbesserung feedback
meldung-was-ist-passiert = Was ist passiert?
meldung-was-fehlt-dir = Was fehlt dir?
meldung-logs-mitsenden = Technische Logs mitsenden
meldung-logs-ohne = 7 Tage, ohne Namen, Orte, Links
meldung-was-gesendet-wird = Was gesendet wird
meldung-senden = Senden
meldung-angekommen = Meldung gesendet
meldung-wartet = Wird gesendet, sobald du Netz hast
meldung-abgelehnt = Der Server nimmt diese Meldung nicht an. Dein Text ist noch da.
meldung-verloren = Nicht gesendet. Dein Text ist noch da.
meldung-offen = Offen
meldung-erledigt = Erledigt
meldung-wieder-oeffnen = Wieder öffnen
meldung-aeltere = Ältere laden
meldung-suchen = In den Meldungen suchen
meldung-keine = Noch keine Meldungen
meldung-laedt-nicht = Der Server ist nicht erreichbar
meldung-nochmal = Nochmal versuchen
meldung-weg = Diese Meldung wurde gelöscht
meldung-nicht-geaendert = Der Server antwortet gerade nicht.
meldung-aufgefallen = Aufgefallen
# $n (Number) - wie viele Einträge
meldung-eintraege = { $n ->
    [one] { $n } Eintrag
   *[other] { $n } Einträge
}
meldung-kopieren = Kopieren
meldung-kopiert = Meldung kopiert
meldung-kopieren-ging-nicht = Kopieren ging nicht.
meldung-geraet = Gerät
meldung-version = Version
meldung-messwerte = Messwerte
meldung-verlauf = Verlauf
meldung-ohne-logs = Diese Meldung kam ohne Logs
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
meldung-titel = Melden
meldung-wird-gesendet = Wird gesendet
meldung-wartet-bis-morgen = Für heute sind es genug. Wird morgen gesendet
meldung-wartet-noch = Der Server nimmt gerade nichts an. Wird später gesendet
# $n (Number) - wie viele Meldungen der Server später doch nicht wollte
meldung-spaet-abgelehnt = { $n ->
    [one] Eine wartende Meldung hat der Server nicht angenommen. Sie ist gelöscht.
   *[other] { $n } wartende Meldungen hat der Server nicht angenommen. Sie sind gelöscht.
}
meldung-ansehen = Zur Meldung
# $n (Number) - wie viele Zeichen es sind
# $hoechstens (Number) - wie viele es sein dürfen
meldung-zeichen = { $n } von { $hoechstens } Zeichen
meldung-in-aelteren-suchen = In älteren suchen
meldung-zur-liste = Zur Liste
meldung-technische-logs = Technische Logs
meldung-fehler-und-warnungen = Fehler und Warnungen
# $n (Number) - wie oft
meldung-so-oft = { $n }×
# $n (Number) - wie viele Einträge zu alt waren, um mitzugehen
meldung-fehlen = { $n ->
    [one] Ein älterer Eintrag fehlt
   *[other] { $n } ältere Einträge fehlen
}
# $aenderungen (Number) - wie viele Änderungen auf dem Gerät warten
# $meldungen (Number) - wie viele Meldungen auf dem Gerät warten
meldung-beides-beim-abmelden = Noch nicht beim Server: { $aenderungen ->
    [one] eine Änderung
   *[other] { $aenderungen } Änderungen
} und { $meldungen ->
    [one] eine Meldung
   *[other] { $meldungen } Meldungen
}. Beim Abmelden wird alles von diesem Gerät gelöscht. Öffne die Aktion mit Netz, dann geht es raus.
meldung-wo-hakt-es = Wo hakt es?
meldung-freiwillig = Freiwillig
meldung-idee-statt-fehler = Idee statt Fehler
meldung-bereich = Bereich
meldung-alle-bereiche = Alle Bereiche
meldung-bereich-karte = Karte und Häuser
meldung-bereich-markieren = Markieren
meldung-bereich-lauf = Lauf
meldung-bereich-abgleich = Abgleich mit anderen
meldung-bereich-einladen = Einladen und Beitreten
meldung-bereich-anmelden = Anmelden
meldung-bereich-sonst = Etwas anderes
meldung-alle = Alle
meldung-ideen = Ideen
meldung-schwer = Schwere Fehler
meldung-zeitraum = Zeitraum
# $von (String) - Tag und Uhrzeit
# $bis (String) - Tag und Uhrzeit
meldung-von-bis = { $von } bis { $bis }
meldung-screenshot = Screenshot
meldung-screenshot-pruefen = Stehen Namen darauf?
meldung-screenshot-gross = Screenshot groß zeigen
meldung-screenshot-entfernen = Screenshot entfernen
meldung-screenshot-zu-gross = Dieses Bild ist zu groß.
meldung-screenshot-geht-nicht = Dieses Bild lässt sich nicht öffnen.
