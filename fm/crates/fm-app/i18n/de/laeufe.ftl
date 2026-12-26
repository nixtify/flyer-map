### Die Läufe als Liste und wer gerade unterwegs ist.

laeufe-gerade = Gerade unterwegs
# $n (Number) - Menschen in laufenden Läufen
laeufe-unterwegs = { $n } unterwegs
# $von (String) - Uhrzeit
# $bis (String) - Uhrzeit
laeufe-von-bis = { $von } bis { $bis }
# $von (String) - Uhrzeit
laeufe-seit = seit { $von }
laeufe-beendet = Beendet
# $gebiet (String) - wo der Lauf ist, für Vorlesehilfen
laeufe-mitmachen-in = Mitmachen in { $gebiet }
laeufe-keiner = Kein Lauf
laeufe-keiner-weg = Einen Lauf startest du auf der Karte mit dem Knopf unten rechts.
# Wann ein Lauf war, der nicht heute begann oder nicht am selben Tag endete
# $tag (String) - „22.12.“
# $uhrzeit (String) - „16:05“
laeufe-tag = { $tag }, { $uhrzeit }
# $n (Number) - laufende Läufe
laeufe-laufen = { $n ->
    [one] { $n } läuft
   *[other] { $n } laufen
}
laeufe-eigener = Mein Lauf
laeufe-eigener-pause = Mein Lauf, Pause
# statt der Häuser eines Laufs, den die Leitung zurückgenommen hat
laeufe-zurueck = zählt nicht mit
