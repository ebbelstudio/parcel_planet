# Stadtmuster: vier ganze Städte

Stand 08.12.2026. Ergänzt `docs/berichte/stadtmuster-osm.md` (462 Ortskerne) um das komplette Stadtgebiet von Berlin, Frankfurt am Main, Wuppertal und Ennepetal. Frage von Keith: Wie viel einer Stadt ist geschlossene Häuserzeile, wo liegen Einfamilienhäuser, wie ist Grün verteilt und wie sind Grundstücke geschnitten.

Quellen: Straßen, Gebäude und Flächen © OpenStreetMap-Mitwirkende, ODbL 1.0, über download.geofabrik.de. Flurstücke für Wuppertal und Ennepetal: Geobasis NRW, ALKIS vereinfacht, Datenlizenz Deutschland Zero 2.0. Werkzeuge: `tools/city-samples/city_full.py`, `tools/city-samples/alkis_nrw.py`, `tools/city-samples/city_full_analyze.py`.

Karten (rot Zeilen ab drei Häusern, orange Doppelhäuser, blau freistehend bis 220 m², grau große Einzelbauten, Kreise 1, 2, 5, 10 km):

![Berlin](stadtmuster/stadt-berlin.jpg)
![Frankfurt](stadtmuster/stadt-frankfurt.jpg)
![Wuppertal](stadtmuster/stadt-wuppertal.jpg)
![Ennepetal](stadtmuster/stadt-ennepetal.jpg)

## Messweg

- Hauptgebäude ab 30 m² Grundfläche. Zeile: mindestens drei Häuser berühren sich. Doppelhaus: zwei. Freistehend: allein und höchstens 220 m². Groß: allein und größer.
- Abstand zur Mitte in Ringen. Mitten von mir gesetzt: Berlin Mitte, Frankfurt Römer, Wuppertal Elberfeld, Ennepetal Milspe.
- Straßenseite: Anteil der Länge einer Straßenseite, vor dem ein Haus steht. Geschlossen heißt mindestens 90 %.
- Viertel: 100-m-Zellen nach vorherrschendem Haustyp, zusammenhängende Zellen bilden ein Viertel.
- Grundstücke: echte Flurstücke, Breite an der Straße und Tiefe quer dazu.

## Bebauung nach Abstand zur Mitte

Anteil der Hauptgebäude nach Anzahl: Zeile / Doppelhaus / freistehend. Dahinter Anteil geschlossener Straßenseiten.

| Abstand km | Berlin (374.000 Häuser) | Frankfurt (106.000) | Wuppertal (73.000) | Ennepetal (9.400) |
| --- | --- | --- | --- | --- |
| 0–0,5 | 86 / 4 / 2, 90 % | 92 / 3 / 2, 78 % | 94 / 2 / 3, 83 % | 29 / 27 / 34, 43 % |
| 0,5–1 | 84 / 5 / 3, 88 % | 85 / 6 / 4, 77 % | 85 / 6 / 6, 65 % | 28 / 27 / 38, 17 % |
| 1–2 | 83 / 6 / 3, 87 % | 67 / 18 / 8, 60 % | 68 / 14 / 13, 52 % | 28 / 24 / 38, 23 % |
| 2–3 | 82 / 7 / 3, 86 % | 63 / 20 / 12, 53 % | 50 / 22 / 23, 28 % | 29 / 20 / 39, 22 % |
| 3–5 | 81 / 8 / 4, 84 % | 58 / 21 / 14, 40 % | 48 / 22 / 25, 34 % | 18 / 23 / 47, 29 % |
| 5–8 | 58 / 14 / 21, 61 % | 50 / 22 / 21, 27 % | 47 / 23 / 26, 31 % | 14 / 22 / 51, 23 % |
| 8–12 | 23 / 18 / 49 | 47 / 23 / 22 | 21 / 25 / 46, 20 % | – |
| 12–20 | 18 / 14 / 59 | – | – | – |
| 20–40 | 6 / 6 / 83 | – | – | – |

Lücken, wo eine Straßenseite eine hat: Median 8 bis 9 m (Viertelwerte 5 und 14 m), in allen vier Städten und allen Ringen gleich. Bebauter Anteil einer Straßenseite im Median: geschlossener Kern 97 bis 100 %, gemischte Lagen 80 bis 92 %, Einfamilienhaus-Lagen 66 bis 77 %.

Einfamilienhaus-Viertel:

| Stadt | Anteil der Zellen freistehend | davon in Vierteln ab 10 ha | größte Viertel | Lage |
| --- | --- | --- | --- | --- |
| Berlin | 46 % | 89 % | 2.805 ha | ab 8 km, größtes bei 13,5 km |
| Frankfurt | 23 % | – | 83 bis 96 ha | 2,5 bis 7 km, einzelne Inseln |
| Wuppertal | 37 % | 62 % | 145 ha, sonst 40 bis 60 ha | 2,5 bis 8 km |
| Ennepetal | 51 % | 58 % | 50 ha | ab der Mitte überall |

Zeilenviertel: In Großstädten ein einziges großes um die Mitte (Frankfurt 887 ha, Wuppertal 1.404 ha entlang des Tals), dazu kleine Zeileninseln von 1 bis 8 ha in den Außenlagen.

## Hausmaße an der Straße

| Typ | Breite an der Straße | Tiefe | Abstand Straßenmitte bis Hausfront | Abstand Haus zu Haus (Mitte zu Mitte) |
| --- | --- | --- | --- | --- |
| Zeile | 11 bis 14 m (Berlin 19 bis 23 m) | 12 m (Berlin 21 bis 26 m) | Kern 6 bis 9 m, außen 9 bis 13 m | 6 bis 10 m, Berlin 15 m |
| Doppelhaushälfte | – | – | – | 9 bis 11 m |
| freistehend | 11 bis 13 m | 11 bis 12 m | 9 bis 13 m | 17 bis 20 m |
| groß | – | – | – | 30 bis 37 m |

## Grün

Anteil an der Stadtfläche:

| Art | Berlin | Frankfurt | Wuppertal | Ennepetal |
| --- | --- | --- | --- | --- |
| Wald | 22,5 % | 19 % | 33 % | 48 % |
| Feld und Wiese | – | 18 % | 18 % | 29 % |
| Park | 6,5 % | 4,2 % | 3,3 % | 0,25 % |
| Kleingärten | 4 % | 5,3 % | 2,1 % | 0,2 % |
| Friedhof | 1,2 % | – | 0,9 % | 0,25 % |
| Wasser | 6 % | – | 1 % | 0,7 % |

- Parks liegen innen: Berlin 12 bis 16 % der Fläche bei 1 bis 5 km, Wuppertal 13 % bei 0,5 bis 1 km, danach 1 bis 5 %. Im innersten halben Kilometer fast kein Grün (Wuppertal 1,5 % Park).
- Weg vom Haus zum nächsten Park ab 2.000 m²: Median 198 m (Berlin), 200 m (Frankfurt), 264 m (Wuppertal), 515 m (Ennepetal).
- Kleingärten bilden einen Gürtel zwischen dichter Stadt und Rand: Berlin 6 bis 7 % bei 5 bis 12 km, Frankfurt 8 % bei 2 bis 5 km, Wuppertal 6 % bei 1 bis 3 km.
- Friedhöfe liegen am Rand der Zeilenbebauung: Wuppertal 3 % bei 1 bis 2 km, Ennepetal 2 % bei 0,5 bis 1 km.
- Wald und Feld nehmen nach außen stetig zu: Berlin Wald 29 % bei 12 bis 20 km und 63 % dahinter, Wuppertal ab 1 km schon 24 %, ab 3 km mit Feld über 50 %.
- Bebaute Fläche: im Kern 39 % (Wuppertal), bei 1 bis 2 km 16 %, bei 3 bis 5 km 8 %, am Rand 4 %.

## Grundstücke (Wuppertal 81.032 Flurstücke, Ennepetal 14.105)

Median, in Klammern 10. und 90. Perzentil.

| Haustyp | Breite an der Straße m | Tiefe m | Fläche m² | überbaut % | Haus nimmt von der Breite % | Viereck % | füllt sein Rechteck zu % |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Zeile | 14 (8–33) | 28 (15–43) | 281 (156–657) | 38 | 80 | 65 | 86 |
| Zeile im Kern bis 1 km | 13 (9–24) | 24 (15–38) | 266 | 53 | 99 | 67 | 92 |
| Doppelhaus | 19 (10–42) | 33 (19–54) | 455 | 23 | 56 | 59 | 83 |
| freistehend | 26 (17–44) | 34 (21–55) | 692 (374–1.223) | 18 | 49 | 52 | 79 |
| groß | 40 (25–76) | 43 (28–70) | 1.222 | 25 | 57 | 32 | 75 |

- Die Maße hängen kaum vom Abstand zur Mitte ab. Was sich ändert, ist der Typ und wie voll das Grundstück ist.
- Leere Wohngrundstücke: Wuppertal 4 % im Kern, 7 bis 13 % bis 5 km, 15 bis 22 % außen. Ennepetal durchgehend 18 bis 23 %.
- Ennepetal schneidet gleich: Zeile 18 × 30 m, freistehend 27 × 34 m, 672 m².

## Regeln

Bebauung

1. Eine Stadt besteht überwiegend aus Zeilen. Freistehende Häuser sind in Mittel- und Großstädten bis zum Rand der dichten Stadt die Ausnahme (unter 15 % der Häuser).
2. Der Kern ist geschlossen: bis etwa 1 km (Großstadt bis 5 km) sind 85 bis 94 % der Häuser Zeilenhäuser, 65 bis 90 % der Straßenseiten ohne Lücke.
3. Dahinter folgt eine Mischzone: rund 50 % Zeilen, 20 % Doppelhäuser, 15 bis 25 % freistehend, ein Drittel der Straßenseiten geschlossen. Zeilen bleiben auch hier die größte Gruppe.
4. Freistehende Häuser überwiegen erst am äußeren Rand (Berlin ab 8 km, Wuppertal ab 8 km) und in Kleinstädten.
5. Einfamilienhäuser stehen in eigenen Siedlungen, nicht eingestreut: zusammenhängende Flächen von 10 bis 150 ha, in der Millionenstadt bis zu mehreren hundert Hektar. Je Stadt wenige solche Siedlungen, am Rand der dichten Bebauung.
6. Größe entscheidet: Eine Kleinstadt wie Ennepetal hat schon in der Mitte nur 29 % Zeilen und 34 % freistehende Häuser.
7. Eine Lücke in einer Straßenseite ist 5 bis 14 m breit, typisch 8 m. Breitere Lücken sind Einmündungen, Höfe oder Grün.
8. In Einfamilienhaus-Straßen sind trotzdem zwei Drittel bis drei Viertel der Straßenlänge bebaut.
9. Zeilen im Kern sind lang (15 bis 30 Häuser am Stück), in der Mischzone 6 bis 20, am Rand 4 bis 8.

Häuser

10. Zeilenhaus 11 bis 14 m breit und 12 m tief, in der Millionenstadt 20 × 23 m. Freistehend 12 × 12 m.
11. Im Kern steht die Front 6 bis 9 m von der Straßenmitte, also direkt am Gehweg. Außen 9 bis 13 m, mit Vorgarten.
12. Achsabstand freistehender Häuser 17 bis 20 m, Doppelhaushälften 9 bis 11 m.

Grundstücke

13. Zeilengrundstück 13 bis 14 m breit, 24 bis 28 m tief, 270 bis 280 m². Das Haus füllt im Kern die ganze Breite und die halbe Fläche.
14. Doppelhausgrundstück 19 × 33 m, 455 m², ein Viertel überbaut.
15. Einfamilienhausgrundstück 26 × 34 m, 690 m², ein Sechstel überbaut, Haus auf der halben Breite.
16. Grundstücke sind meist Vierecke (Zeile zwei Drittel, freistehend die Hälfte) und tiefer als breit, Verhältnis etwa 1 zu 2 bei Zeilen, 3 zu 4 bei freistehenden.
17. Leere Bauplätze: im Kern einer Stadt höchstens 4 %, in der Mischzone rund 10 %, am Rand und in Kleinstädten 15 bis 23 %.

Grün

18. Im innersten halben Kilometer gibt es fast kein Grün. Parks beginnen danach und nehmen in der inneren Stadt 5 bis 15 % der Fläche ein.
19. Von jedem Haus der Stadt ist ein Park in rund 200 m erreichbar, in der Kleinstadt 500 m.
20. Kleingärten liegen als Gürtel zwischen Zeilenstadt und Einfamilienhaus-Siedlungen, 5 bis 8 % der Fläche dieses Rings.
21. Friedhöfe liegen am Rand der Zeilenbebauung, 1 bis 3 % des Rings.
22. Wald und Feld umschließen die Stadt und greifen als Keile bis an die Mischzone. Ihr Anteil steigt nach außen auf über die Hälfte.
23. Die überbaute Fläche fällt von 39 % im Kern auf 16 % bei 1 bis 2 km und unter 8 % ab 3 km.

## Grenzen der Messung

- Flurstücke nur für die beiden Städte in Nordrhein-Westfalen. Für Berlin und Hessen ist das Kataster nicht geladen.
- Die Stadtmitten sind von mir gesetzt. Wuppertal ist eine Bandstadt mit zweiter Mitte in Barmen, das streckt die Ringe.
- OpenStreetMap trennt nicht jedes Reihenhaus einzeln. Wo ein Block als ein Gebäude eingezeichnet ist, zählt er als ein großes Haus. Das drückt den Zeilenanteil eher nach unten.
- Vier Städte sind keine Stichprobe. Die Zahlen sind Richtwerte, die Reihenfolge der Zonen ist in allen vier gleich.
