### Die Läufe als Liste und wer gerade unterwegs ist.

laeufe-gerade = Gerade unterwegs
# $n (Number) - Menschen in laufenden Läufen
laeufe-unterwegs = { $n } unterwegs
# $von (String) - Uhrzeit
# $bis (String) - Uhrzeit
laeufe-von-bis = { $von } bis { $bis }
# $von (String) - Uhrzeit
laeufe-seit = seit { $von }
laeufe-keiner = Kein Lauf
laeufe-keiner-weg = Einen Lauf startest du mit dem Knopf unten rechts.
# $n (Number) - laufende Läufe
laeufe-laufen = { $n ->
    [one] { $n } läuft
   *[other] { $n } laufen
}
laeufe-eigener = Mein Lauf
laeufe-eigener-pause = Mein Lauf, Pause
