# Messbericht engine/timetable (Spur F)

Stand 10.12.2026. Programm: `cargo run --release -p timetable --bin timetable-bench [knoten strecken threads]`, Ausgabe als JSON. Zufallsnetz mit festem Startwert, Wochenperiode (10.080 Einheiten), je Strecke 1 bis 4 Abfahrten am Tag an allen sieben Tagen, ein Zielschlüssel je Knoten, 2 Klassen, Objective „früheste Ankunft“. Der Rechner war während der Messung stark ausgelastet (Load Average 140 bis 156 durch parallele Threads); die Zeiten sind deshalb eher zu hoch.

| Netz | Threads | Aufbau und alle Tabellen vorrechnen | 1.000.000 Abfragen „nächster Knoten“ | Änderung plus erste Abfrage, Mittel / Max | Direktsuche je Anfrage | Speicher |
| --- | --- | --- | --- | --- | --- | --- |
| 100 Knoten, 500 Strecken | 4 | 125 ms | 508 ms | 4,4 ms / 84 ms | – | 16 MB |
| 300 Knoten, 1.500 Strecken | 1 | 12.013 ms | 2.283 ms | 26 ms / 106 ms | 95 µs | 150 MB |
| 300 Knoten, 1.500 Strecken | 4 | 2.142 ms | 1.399 ms | 30 ms / 117 ms | 140 µs | 150 MB |
| 500 Knoten, 2.500 Strecken | 4 | 4.955 ms | 2.468 ms | 37 ms / 423 ms | – | 412 MB |

Prüfsumme der Tabellen nach 100 Änderungen gleich der eines frisch aufgebauten Netzes: in allen Läufen ja.

## Bewertung gegen die Vorschläge F-59 bis F-62

Das Vorschlagsnetz mit 2.000 Knoten, 10.000 Strecken und Wochenfahrplan ist für vollständig vorgerechnete Tabellen zu groß: Aufwand und Speicher wachsen mit Knoten mal Zielen. Hochgerechnet aus den Messungen bräuchte es rund 80 s und 6 bis 7 GB. Deshalb rechnet der Crate die Tabelle eines Ziels erst bei der ersten Abfrage und hält sie in einem Zwischenspeicher mit Obergrenze (Standard 64 MB, `Network::set_cache_limit`). Ergebnisse hängen davon nicht ab, nur die Zeit. Einzelne Anfragen ohne Tabelle (Direktsuche) bleiben auch im großen Netz schnell, weil sie nur einen Weg suchen.

Vorschlag für die Grenzwerte (Rückfrage an Keith): Referenznetz einer Firma 300 Knoten und 1.500 Strecken, Ziele: vollständiges Vorrechnen höchstens 3 s mit 4 Threads, 1.000.000 Abfragen höchstens 2 s, Änderung plus erste Abfrage im Mittel höchstens 50 ms, Speicher höchstens 256 MB.

## Rechenweise

Je Ziel ein Profil über die ganze Periode: für jeden Knoten und jeden Abschnitt der Periode der beste nächste Schritt. Die Werte werden über eine Arbeitsliste verbessert, bis sich nichts mehr ändert; das Ergebnis ist das eindeutige Optimum und hängt nicht von der Reihenfolge ab. Gemessen am Zähler `work_done` braucht das rund drei Durchläufe über alle Fahrplaneinträge. Eine Reihenfolge nach Restfahrzeit war langsamer (mehr Auswertungen) und wurde verworfen.
