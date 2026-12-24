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
meldung-wartet = The report is sent as soon as possible
meldung-abgelehnt = The server does not accept this report.
meldung-verloren = Not sent. Your text is still here.
meldung-offen = Open
meldung-erledigt = Done
meldung-wieder-oeffnen = Reopen
meldung-aeltere = Load older ones
meldung-suchen = Search the reports
meldung-keine = No reports
meldung-keine-text = What others report from the app shows up here.
meldung-laedt-nicht = Cannot load right now
meldung-laedt-nicht-text = The server cannot be reached.
meldung-nochmal = Try again
meldung-weg = No longer there
meldung-weg-text = This report was deleted.
meldung-nicht-geaendert = The server is not answering right now.
meldung-aufgefallen = Noticed
meldung-alle-logs = All logs
meldung-eintraege = { $n ->
    [one] { $n } entry
   *[other] { $n } entries
}
meldung-mal = { $n ->
    [one] Once, { $zuletzt }
   *[other] { $n } times, last at { $zuletzt }
}
meldung-kopieren = Copy
meldung-kopiert = Report copied
meldung-kopieren-ging-nicht = Copying did not work.
meldung-geraet = Device
meldung-version = Version
meldung-messwerte = Measurements
meldung-verlauf = History
meldung-ohne-logs = No logs included
meldung-ohne-logs-text = This report came without logs.
meldung-zurueck-zur-meldung = Back to the report
meldung-heute = Today, { $uhrzeit }
meldung-gestern = Yesterday, { $uhrzeit }
meldung-am = { $tag }, { $uhrzeit }
meldung-geschrieben = Written: { $wann }
meldung-beim-abmelden = { $n ->
    [one] One report has not reached the server yet. Signing out deletes it from this device. Open the campaign with a connection and it is sent.
   *[other] { $n } reports have not reached the server yet. Signing out deletes them from this device. Open the campaign with a connection and they are sent.
}
