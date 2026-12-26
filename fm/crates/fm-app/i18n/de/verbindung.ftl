### Ob das eigene Getane beim Server ist: in der Suchleiste und in den Einstellungen.

verbindung-angekommen = Alles beim Server gespeichert.
verbindung-alles-da = Verbunden. Alles ist beim Server gespeichert.
verbindung-getrennt = Nicht verbunden. Hier wartet nichts.
# $n (Number) - Änderungen, zu denen der Server noch nichts gesagt hat
verbindung-unbestaetigt = { $n ->
    [one] { $n } Änderung noch nicht vom Server bestätigt.
   *[other] { $n } Änderungen noch nicht vom Server bestätigt.
}
# $n (Number) - Änderungen, zu denen der Server noch nichts gesagt hat
verbindung-wartet = { $n ->
    [one] { $n } Änderung wartet auf diesem Gerät. Sie wird gesendet, sobald Verbindung da ist.
   *[other] { $n } Änderungen warten auf diesem Gerät. Sie werden gesendet, sobald Verbindung da ist.
}
# $n (Number) - Änderungen, die der Server gerade nicht annimmt
verbindung-abgewiesen = { $n ->
    [one] { $n } Änderung liegt nur auf diesem Gerät. Der Server nimmt sie gerade nicht an.
   *[other] { $n } Änderungen liegen nur auf diesem Gerät. Der Server nimmt sie gerade nicht an.
}
