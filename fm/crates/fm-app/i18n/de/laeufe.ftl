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
# Wann ein Lauf war, der nicht heute begann oder nicht am selben Tag endete
# $tag (String) - „22.12.“
# $uhrzeit (String) - „16:05“
laeufe-tag = { $tag }, { $uhrzeit }
laeufe-sonderaenderung = Sonderänderung
# $n (Number) - Häuser, die durch die Sonderänderung wieder offen sind
laeufe-wieder-offen = { $n } wieder offen
# $n (Number) - Häuser, die durch die Sonderänderung auf „Später“ stehen
laeufe-spaeter = { $n } später
laeufe-sonderaenderung-was = Etwas berichtigen, ohne Lauf
laeufe-sonderaenderung-fertig = Fertig
laeufe-keiner-hier = Gerade ist hier kein Lauf unterwegs.
laeufe-keiner-unterwegs = Kein Lauf unterwegs
laeufe-starten = Lauf starten
# $n (Number) - Häuser, deren Zahl darüber steht
laeufe-haeuser =
    { $n ->
        [one] Haus
       *[other] Häuser
    }
