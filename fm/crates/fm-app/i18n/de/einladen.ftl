### Einladen: wen, wohin, wie lange der Link gilt, und den Link weitergeben.

einladen-wer = Wer
einladen-mitglieder = Mitglieder
einladen-helfer = Helfer
einladen-leitung = Leitung
einladen-zuschauer = Zuschauer
einladen-wohin = Wohin
einladen-ganze-aktion = Ganze Aktion
einladen-gruppe-suchen = Gruppe suchen
# $n (Number) - wie viele es insgesamt sind
einladen-alle-zeigen = Alle { $n } zeigen
einladen-gilt = Link gilt
# $n (Number) - wie viele Tage, unter einer Woche
einladen-tage = { $n ->
    [one] { $n }{"\u00A0"}Tag
   *[other] { $n }{"\u00A0"}Tage
}
# $n (Number) - wie viele Wochen
einladen-wochen = { $n ->
    [one] { $n }{"\u00A0"}Woche
   *[other] { $n }{"\u00A0"}Wochen
}
# $wer (String) - zum Beispiel „Mitglieder“
# $gruppe (String) - Name der Gruppe
# $dauer (String) - zum Beispiel „1 Woche“
einladen-satz = { $wer } in { $gruppe }, { $dauer } gültig
# $wer (String) - zum Beispiel „Mitglieder“
# $dauer (String) - zum Beispiel „1 Woche“
einladen-satz-aktion = { $wer } in der ganzen Aktion, { $dauer } gültig
# $wer (String) - zum Beispiel „Leitung“
# $gruppe (String) - Name der Gruppe
# $dauer (String) - zum Beispiel „1 Woche“
einladen-satz-einer = { $wer } in { $gruppe }, für eine Person, { $dauer } gültig
# $wer (String) - zum Beispiel „Leitung“
# $dauer (String) - zum Beispiel „1 Woche“
einladen-satz-aktion-einer = { $wer } in der ganzen Aktion, für eine Person, { $dauer } gültig
einladen-satz-abhollink = Helfer in der ganzen Aktion, für alle derselbe Link
einladen-naechster = Link für die nächste Person
einladen-naechster-bereit = Neuer Link für die nächste Person
einladen-link-kopieren = Link kopieren
einladen-qr-zeigen = QR-Code zeigen
einladen-teilen = Teilen
einladen-code-kopieren = Code kopieren
einladen-link-kopiert = Link kopiert
einladen-code-kopiert = Code kopiert
einladen-link-bereit = Der Link ist bereit.
einladen-code-bleibt = Der Code ließ sich nicht kopieren.
einladen-ohne-netz = Einladen geht nur mit Netz.
einladen-niemanden = Du kannst hier niemanden einladen.
# Titel im Teilen-Menü des Telefons
einladen-betreff = Einladung zur Flyer Map
# $gebiet (String) - Name des Gebiets; Titel im Teilen-Menü des Telefons
einladen-betreff-lauf = Mitmachen in { $gebiet }
# so heißt die Einladung in der Liste der offenen
einladen-name-lauf = Link zum Lauf
