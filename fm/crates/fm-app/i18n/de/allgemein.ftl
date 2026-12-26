### Wörter, die auf vielen Bildschirmen gleich sind.

allgemein-schliessen = Schließen
allgemein-zurueck = Zurück
allgemein-abbrechen = Abbrechen
allgemein-anlegen = Anlegen
allgemein-einladen = Einladen
allgemein-name = Name
allgemein-laedt = Wird geladen
allgemein-nichts-gefunden = Nichts gefunden.
# $grund (String) - warum, ein Halbsatz
allgemein-geht-nicht = Geht nicht: { $grund }
# $n (Number) - wie viele
allgemein-haeuser = { $n ->
    [one] { $n } Haus
   *[other] { $n } Häuser
}
# $n (Number) - wie viele
allgemein-personen = { $n ->
    [one] { $n } Person
   *[other] { $n } Personen
}
allgemein-aktionen = Aktionen
# $anzahl (Number) - wie viele Zeilen einer Liste noch kommen
allgemein-weitere = { $anzahl } weitere
# $tag (Number) - Tag im Monat
# $monat (Number) - 1 bis 12
allgemein-tag = { $tag }.{ $monat }.
# trennt die Nachkommastellen einer Zahl
allgemein-komma = ,
