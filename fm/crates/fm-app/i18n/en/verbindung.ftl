### verbindung.ftl

verbindung-angekommen = Everything saved on the server.
verbindung-alles-da = Connected. Everything is saved on the server.
verbindung-getrennt = Not connected. Nothing is waiting here.
verbindung-unbestaetigt = { $n ->
    [one] { $n } change not confirmed by the server yet.
   *[other] { $n } changes not confirmed by the server yet.
}
verbindung-wartet = { $n ->
    [one] { $n } change is waiting on this device. It is sent once there is a connection.
   *[other] { $n } changes are waiting on this device. They are sent once there is a connection.
}
verbindung-abgewiesen = { $n ->
    [one] { $n } change is only on this device. The server does not take it right now.
   *[other] { $n } changes are only on this device. The server does not take them right now.
}
