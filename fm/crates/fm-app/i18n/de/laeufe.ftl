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
laeufe-sonderaenderung = Sonderänderung
laeufe-sonderaenderung-was = Etwas berichtigen, ohne Lauf
laeufe-sonderaenderung-fertig = Fertig
laeufe-keiner-hier = Gerade ist hier kein Lauf unterwegs. Zum Markieren braucht es einen.
laeufe-keiner-unterwegs = Kein Lauf unterwegs
laeufe-starten = Lauf starten
# $n (Number) - Häuser, deren Zahl darüber steht
laeufe-haeuser =
    { $n ->
        [one] Haus
       *[other] Häuser
    }
