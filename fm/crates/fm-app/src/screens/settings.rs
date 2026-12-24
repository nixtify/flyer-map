//! Help: few things, each said plainly.
use crate::ui::*;
use leptos::prelude::*;

#[component]
pub fn Help() -> impl IntoView {
    let topics: [(IconName, &str, &str); 11] = [
        (IconName::Search, "Suchleiste", "Antippen zeigt Gebiete, Läufe, Team und Einladen. Tippen sucht Straßen, Häuser, Gebiete, Personen und Befehle."),
        (
            IconName::Tap,
            "Markieren",
            "Der Knopf unten rechts: Gebiet wählen, dann mit dem laufenden Lauf mitmachen, einen Lauf starten oder ohne Lauf markieren. „Fertig“ beendet es.",
        ),
        (IconName::MapPin, "Gebiet antippen", "Zeigt, wie weit es ist und wer unterwegs ist. „Hier verteilen“ geht auch von dort."),
        (IconName::Flag, "Lauf", "Ein Lauf zeigt, wer wie viel geschafft hat. Mit „Mit Link“ lädst du Leute nur für dieses Gebiet ein."),
        (
            IconName::Tap,
            "Tippen",
            "Ein Haus antippen setzt es auf den gewählten Status. Nochmal antippen nimmt es zurück. Eine Straße antippen setzt sie von Kreuzung zu Kreuzung samt ihren Häusern.",
        ),
        (IconName::Brush, "Wischen", "Finger kurz halten, bis der Ring erscheint, dann über die Häuser wischen. Sofort ziehen oder zwei Finger bewegen die Karte."),
        (IconName::Route, "Strecke", "Straßen nacheinander antippen: der Weg dazwischen wird mit seinen Häusern angezeigt. „Setzen“ setzt alles auf einmal."),
        (IconName::Lasso, "Lasso", "Finger kurz halten, dann eine Schlinge um Häuser ziehen: alles darin wird gesetzt."),
        (
            IconName::Check,
            "Status und Werkzeug",
            "Unten antippen klappt die Auswahl auf, bei den Werkzeugen mit Strichbreite und „+ Häuser“. Schneller: draufdrücken, auf die Wahl ziehen, loslassen. Tasten: 1 2 3 4 und T W S L A.",
        ),
        (IconName::Fit, "Mehr Karte", "Ein Tipp auf eine leere Stelle der Karte blendet Leiste und Knöpfe aus, der nächste holt sie zurück."),
        (IconName::CloudOff, "Ohne Netz", "Alles geht auch ohne Verbindung. Änderungen warten auf dem Gerät und gehen raus, sobald es wieder Netz gibt."),
    ];
    view! {
        <ul class="list full">
            {topics.into_iter().map(|(icon, title, text)| view! { <Row headline=title support=text lead=Lead::Primary(icon) /> }).collect_view()}
        </ul>
        <p class="body muted">"Was du darfst, entscheidet der Server. Was du nicht darfst, bietet die App gar nicht erst an."</p>
    }
}
