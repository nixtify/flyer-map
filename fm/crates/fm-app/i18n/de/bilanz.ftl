### Wie weit alle sind: Fortschritt, Verlauf eines Gebiets, Auswertung.

bilanz-fortschritt = Fortschritt
# was außer dem Namen in der Suche dorthin führt
bilanz-suchwoerter = stand statistik auswertung wie weit prozent feed
bilanz-verlauf = Verlauf
bilanz-auswertung = Auswertung
bilanz-aufgabe = Aufgabe
bilanz-verteilen = Verteilen
bilanz-einsammeln = Einsammeln
# zwischen Tausendern
bilanz-tausender = .
# $prozent (Number) - ganze Prozent
bilanz-prozent = { $prozent } %
# $erledigt (String) - Häuser, als Zahl geschrieben
# $alle (String) - Häuser, als Zahl geschrieben
bilanz-von-haeusern = { $erledigt } von { $alle } Häusern
# $stand (String) - „12 von 40 Häusern“
bilanz-mindestens = mindestens { $stand }
# $n (Number) - wie viele
bilanz-fehlen = { $n ->
    [one] Der Stand von { $n } Gebiet fehlt.
   *[other] Der Stand von { $n } Gebieten fehlt.
}
bilanz-stand-fehlt = Stand nicht bekannt
bilanz-karte-fehlt = Häuser noch nicht ermittelt
bilanz-in-arbeit = Noch offen
bilanz-fertig = Fertig
bilanz-suchen = Gebiet suchen
# Umschalter neben Verteilen und Einsammeln: alle Läufe untereinander statt der Gebiete
bilanz-nach-tag = Nach Tag
bilanz-heute = Heute
# $n (String) - in diesem Lauf fertig gewordene Häuser, als Zahl geschrieben
bilanz-fertige-haeuser = { $n } fertig
bilanz-kein-gebiet = Noch kein Gebiet
# $n (Number) - wie viele
bilanz-laeufe = { $n ->
    [one] { $n } Lauf
   *[other] { $n } Läufe
}
bilanz-noch-kein-lauf = Noch kein Lauf
# $n (Number) - wie viele Läufe zurückgenommen sind, wenn es sonst keinen gibt
bilanz-laeufe-zurueck = { $n ->
    [one] { $n } Lauf, zählt nicht mit
   *[other] { $n } Läufe, zählen nicht mit
}
# $laeufe (String) - „3 Läufe“
# $tag (String) - „22.12.“
bilanz-zuletzt = { $laeufe }, zuletzt { $tag }
# $haupt (String) - Name des Hauptgebiets
bilanz-teil-von = in { $haupt }
# $tag (String) - „22.12.“
# $uhrzeit (String) - „16:05“
bilanz-beginn = { $tag }, { $uhrzeit }
# $uhrzeit (String) - „16:05“
bilanz-laeuft-seit = Läuft seit { $uhrzeit }
# $dauer (String) - „1 h 35 min“
bilanz-etwa = etwa { $dauer }
# $prozent (Number) - ganze Prozent
bilanz-plus = +{ $prozent } %
bilanz-unter-eins = unter 1 %
# Knopf neben dem Balken: jeder Lauf bekommt eine Farbe, im Verlauf und auf der Karte
bilanz-auf-der-karte = Läufe auf der Karte
bilanz-ohne-lauf = Ohne Lauf
bilanz-verlauf-leer = Hier war noch kein Lauf
bilanz-laeufe-titel = Läufe
bilanz-personenstunden = Personenstunden
bilanz-haeuser = Häuser
bilanz-tempo = Häuser je Personenstunde
bilanz-vergleich = Vergleich
bilanz-gruppen = Gruppen
bilanz-gebiete = Gebiete
bilanz-geloeschtes-gebiet = Gelöschtes Gebiet
# $haeuser (String) - „315 Häuser“
# $stunden (String) - „21 h“
# $laeufe (String) - „5 Läufe“
bilanz-basis = { $haeuser }, { $stunden }, { $laeufe }
# $stunden (String) - als Zahl geschrieben
bilanz-stunden = { $stunden } h
bilanz-personen-je-lauf = Personen je Lauf
bilanz-keine-laeufe = Noch kein Lauf beendet
bilanz-csv = CSV speichern
# ohne Umlaut und Leerzeichen: nicht jeder Browser nimmt sie in den Namen einer Datei
bilanz-datei-verteilen = laeufe-verteilen.csv
bilanz-datei-einsammeln = laeufe-einsammeln.csv
bilanz-spalte-gebiet = Gebiet
bilanz-spalte-gruppe = Gruppe
bilanz-spalte-beginn = Beginn
bilanz-spalte-bis = Bis
bilanz-spalte-minuten = Minuten
bilanz-spalte-geschaetzt = davon geschätzt
bilanz-spalte-personen = Personen
bilanz-spalte-personenstunden = Personenstunden
bilanz-spalte-haeuser = Häuser
# in der Zeitleiste, wenn die Anteile fehlen
bilanz-ohne-netz = Die Anteile kommen, sobald wieder Netz da ist.
# $personen (String) - „3 Personen“
bilanz-laeuft = Läuft · { $personen }
# $zahl (String) - eine Zahl, in der etwas geschätzt ist
bilanz-ungefaehr = ≈ { $zahl }
bilanz-gemeldet = als Ganzes fertig gemeldet
# statt der Dauer eines Laufs, den niemand beendet hat
bilanz-vergessen = nicht beendet
# $n (Number) - wie viele Läufe
bilanz-vergessene = { $n ->
    [one] { $n } vergessener Lauf ohne Zeit
   *[other] { $n } vergessene Läufe ohne Zeit
}
bilanz-spalte-hinweis = Hinweis
# $laenge (String) - wie lang alle Straßen zusammen sind, mit Einheit: „12,4 km“
bilanz-strassen = { $laenge } Straßen
