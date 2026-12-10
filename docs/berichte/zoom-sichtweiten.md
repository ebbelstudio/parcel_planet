# Messung: Sichtweiten je Objektklasse (Zoom Schritt 2)

10.12.2026, M1 Pro, Release-Build von `pp-client`, Startstadt mit 20.000 Einwohnern, Fenster in Standardgröße. Gemessen über `perf.stats` je sechs Sekunden nach `camera.set preset=city_low distance_m=…`. „Vorher“ ist derselbe Stand mit leerer Liste `view_models` (kein Modell hat eine Klasse), „nachher“ mit den Sichtweiten aus `crates/client/world-style.ron`.

| Abstand | Bildzeit vorher | Bildzeit nachher | Speicher vorher | Speicher nachher |
| --- | --- | --- | --- | --- |
| 60 m | 42,5 ms | 44,8 ms | 1.506 MB | 1.530 MB |
| 300 m | 43,2 ms | 44,9 ms | 1.508 MB | 1.534 MB |
| 1 km | 43,6 ms | 46,2 ms | 1.514 MB | 1.537 MB |
| 2,5 km | 41,2 ms | 40,4 ms | 1.517 MB | 1.549 MB |
| 8 km | 44,8 ms | 38,3 ms | 1.511 MB | 1.536 MB |
| 100 km | 48,3 ms | 31,6 ms | 1.515 MB | 1.538 MB |

## Befund

- Ab 2,5 km sinkt die Bildzeit, bei 100 km um ein Drittel: Bäume, Autos und Kleinteile werden dort nicht mehr gezeichnet.
- Nah an der Stadt kostet die Prüfung der rund 28.000 markierten Netze 1,5 bis 2,5 ms je Bild; das liegt nahe an der Streuung der Messung, ist aber kein Gewinn. Abhilfe mit dem nächsten Schritt: Streuobjekte je Kachel zusammenfassen, dann wird je Kachel statt je Netz geprüft.
- Der Speicher steigt um etwa 25 MB (zwei Komponenten je Netz).
- Das Budget der Spec (60 Bilder je Sekunde, 16,7 ms) verfehlt die Stadtansicht schon vorher deutlich: rund 43 ms in jedem Abstand, auch aus 100 km, wo kaum etwas gezeichnet wird. Die Zeit hängt also nicht an den hier geregelten Objekten. Was sie kostet, ist noch nicht untersucht (Kandidaten: die 16.500 Netze der Autos, die Figuren, die Schatten, die Simulation im selben Prozess).

## Zählung im Spiel (`view.lod`)

Gezeichnete von allen markierten Netzen, Debug-Build, gleiche Stadt:

| Abstand | Bäume | Büsche, Felsen | Kleinteile | Straßenmöbel | Autos |
| --- | --- | --- | --- | --- | --- |
| 100 m | 518 von 2.544 | 1.009 von 5.381 | 612 von 2.823 | 169 von 656 | 7.045 von 16.525 |
| 500 m | 1.425 | 3.956 | 0 | 345 | 15.571 |
| 1 km | 2.029 | 3.707 | 0 | 0 | 16.497 |
| 4 km | 2.544 | 0 | 0 | 0 | 0 |
| 20 km | 2.544 | 0 | 0 | 0 | 0 |

Bäume bleiben bis 40 km, weil ihre zusammengefassten Fassungen noch fehlen; in 100 m zählen nur die Netze im Bild.
