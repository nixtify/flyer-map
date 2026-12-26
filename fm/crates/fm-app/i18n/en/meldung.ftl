### meldung.ftl

meldung-melden = Report a problem
meldung-liste = Reports
meldung-eine = Report
meldung-art = Kind
meldung-fehler = Problem
meldung-idee = Idea
meldung-was-ist-passiert = What happened?
meldung-was-fehlt-dir = What is missing?
meldung-logs-gehen-mit = Technical logs are included
meldung-logs-ohne = Without names, places and links
meldung-logs-ansehen = View logs
meldung-senden = Send
meldung-angekommen = Report sent
meldung-wartet = Is sent once you have a connection
meldung-abgelehnt = The server does not accept this report. Your text is still here.
meldung-verloren = Not sent. Your text is still here.
meldung-offen = Open
meldung-erledigt = Done
meldung-wieder-oeffnen = Reopen
meldung-aeltere = Load older ones
meldung-suchen = Search the reports
meldung-keine = No reports yet
meldung-laedt-nicht = The server cannot be reached
meldung-nochmal = Try again
meldung-weg = This report was deleted
meldung-nicht-geaendert = The server is not answering right now.
meldung-aufgefallen = Noticed
meldung-eintraege = { $n ->
    [one] { $n } entry
   *[other] { $n } entries
}
meldung-kopieren = Copy
meldung-kopiert = Report copied
meldung-kopieren-ging-nicht = Copying did not work.
meldung-geraet = Device
meldung-version = Version
meldung-messwerte = Measurements
meldung-verlauf = History
meldung-ohne-logs = This report came without logs
meldung-zurueck-zur-meldung = Back to the report
meldung-heute = Today, { $uhrzeit }
meldung-gestern = Yesterday, { $uhrzeit }
meldung-am = { $tag }, { $uhrzeit }
meldung-geschrieben = Written: { $wann }
meldung-beim-abmelden = { $n ->
    [one] One report has not reached the server yet. Signing out deletes it from this device. Open the campaign with a connection and it is sent.
   *[other] { $n } reports have not reached the server yet. Signing out deletes them from this device. Open the campaign with a connection and they are sent.
}
meldung-titel = Report
meldung-wird-gesendet = Sending
meldung-wartet-bis-morgen = Enough for today. Is sent tomorrow
meldung-wartet-noch = The server is not taking anything right now. Is sent later
meldung-spaet-abgelehnt = { $n ->
    [one] The server did not accept a waiting report. It is deleted.
   *[other] The server did not accept { $n } waiting reports. They are deleted.
}
meldung-ansehen = Show report
meldung-zeichen = { $n } of { $hoechstens } characters
meldung-in-aelteren-suchen = Search older ones
meldung-zur-liste = To the list
meldung-technische-logs = Technical logs
meldung-fehler-und-warnungen = Errors and warnings
meldung-so-oft = { $n }×
meldung-fehlen = { $n ->
    [one] One older entry is missing
   *[other] { $n } older entries are missing
}
meldung-beides-beim-abmelden = Not on the server yet: { $aenderungen ->
    [one] one change
   *[other] { $aenderungen } changes
} and { $meldungen ->
    [one] one report
   *[other] { $meldungen } reports
}. Signing out deletes everything from this device. Open the campaign with a connection and it is sent.
