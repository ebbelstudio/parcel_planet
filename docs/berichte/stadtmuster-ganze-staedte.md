# Stadtmuster: vier ganze Städte

Stand 08.12.2026. Ergänzt `docs/berichte/stadtmuster-osm.md` (462 Ortskerne) um das komplette Stadtgebiet von Berlin, Frankfurt am Main, Wuppertal und Ennepetal. Frage von Keith: Wie viel einer Stadt ist geschlossene Häuserzeile, wo liegen Einfamilienhäuser, wie ist Grün verteilt und wie sind Grundstücke geschnitten.

Quellen: Straßen, Gebäude und Flächen © OpenStreetMap-Mitwirkende, ODbL 1.0, über download.geofabrik.de. Flurstücke: Geobasis NRW, ALKIS vereinfacht (Datenlizenz Deutschland Zero 2.0), Geoportal Berlin, ALKIS Berlin Flurstücke (Datenlizenz Deutschland Zero 2.0), Hessische Verwaltung für Bodenmanagement und Geoinformation, ALKIS vereinfacht (freie Nutzung nach § 24 HVGG). Werkzeuge: `tools/city-samples/city_full.py`, `tools/city-samples/alkis.py`, `tools/city-samples/city_full_analyze.py`.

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
- Grundstücke: echte Flurstücke, Breite an der Straße und Tiefe quer dazu. Eine Kante liegt an der Straße, wenn sie höchstens 30 m von einer Straßenachse entfernt und etwa parallel dazu ist und kein bebautes Grundstück dazwischen liegt.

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

## Grundstücke aus dem Kataster

Echte Flurstücke aller vier Städte, zusammen rund 595.000: Berlin 354.781, Frankfurt 144.739, Wuppertal 81.025, Ennepetal 14.106 (jeweils 40 bis 6.000 m²). Die Dienste liefern nur Umrisse und Nutzung, keine Eigentümer.

Lage im Block, bestimmt aus den Grundstückskanten, die an einer Straße liegen:

- normal: eine Straßenfront
- Eck: Fronten an zwei Straßen, die im Winkel zueinander stehen
- durchgehend: Straße vorn und hinten
- Fahne: nur ein Zufahrtsstreifen unter 6 m an der Straße, Haus dahinter
- Hinterlieger: keine eigene Straßenfront (zweite Reihe, Hof, Wohnweg)

![Ausschnitt Berlin, 13 km vor der Mitte](stadtmuster/kataster-berlin-ausschnitt.jpg)

Im Bild: grün die Kanten an der Straße, gelb Eckgrundstücke, rot Hinterlieger, hellgrün durchgehend, violett Fahne. Quelle Geoportal Berlin und OpenStreetMap.

**Maße normaler Grundstücke** (Median, in Klammern mittlere Hälfte):

| Haustyp | Maß | Berlin | Frankfurt | Wuppertal | Ennepetal |
| --- | --- | --- | --- | --- | --- |
| Zeile | Breite m | 19 (14–25) | 13 (9–19) | 13 (10–18) | 16 (11–24) |
| Zeile | Tiefe m | 37 (29–47) | 29 (22–35) | 29 (23–35) | 30 (25–38) |
| Zeile | Fläche m² | 606 | 279 | 286 | 317 |
| Doppelhaus | Breite × Tiefe m | 17 × 39 | 15 × 32 | 17 × 34 | 21 × 34 |
| Doppelhaus | Fläche m² | 579 | 405 | 457 | 513 |
| freistehend | Breite m | 20 (18–23) | 19 (15–24) | 25 (20–32) | 26 (21–33) |
| freistehend | Tiefe m | 38 (30–47) | 31 (23–39) | 36 (28–45) | 34 (27–42) |
| freistehend | Fläche m² | 708 | 514 | 699 | 681 |
| groß | Breite × Tiefe m | 30 × 49 | 35 × 41 | 37 × 44 | 38 × 43 |

**Wie voll das Grundstück ist:**

| Kennzahl | Berlin | Frankfurt | Wuppertal | Ennepetal |
| --- | --- | --- | --- | --- |
| Zeile im Kern: überbaut | 64 bis 81 % (bis 5 km) | 71 bis 92 % (bis 1 km), 52 % bei 1 bis 2 km | 52 bis 55 % (bis 1 km) | 45 % |
| Zeile außen: überbaut | 29 % | 38 % | 35 % | 23 bis 28 % |
| freistehend: überbaut | 17 % | 25 % | 18 % | 19 % |
| Zeile: Haus nimmt von der Breite | 99 % | 87 % | 91 % | 62 % |
| freistehend: Haus nimmt von der Breite | 54 % | 59 % | 51 % | 52 % |

**Form:**

| Kennzahl | Berlin | Frankfurt | Wuppertal | Ennepetal |
| --- | --- | --- | --- | --- |
| Zeile: Viereck | 74 % | 67 % | 69 % | 65 % |
| freistehend: Viereck | 86 % | 69 % | 59 % | 55 % |
| Zeile: Seitengrenzen weichen vom rechten Winkel zur Straße ab (Median) | 0,5° | 0,7° | 1,0° | 4,5° |
| Zeile: Seitengrenzen bis 10° am rechten Winkel | 91 % | 89 % | 85 % | 72 % |
| freistehend: Abweichung (Median) | 0,5° | 2,0° | 4,7° | 5,9° |
| freistehend: bis 10° am rechten Winkel | 92 % | 84 % | 70 % | 66 % |

Im flachen Berlin sind Grundstücke fast immer Rechtecke quer zur Straße. Im bergigen Wuppertal und Ennepetal ist nur gut die Hälfte ein Viereck, und die Seiten laufen schiefer.

**Lage im Block** (Anteil der bebauten Wohngrundstücke):

| Abstand km | Berlin normal / Eck / Hinterlieger | Frankfurt | Wuppertal | Ennepetal |
| --- | --- | --- | --- | --- |
| 0–1 | 67 / 24 / 5 | 66 / 22 / 4 | 79 / 13 / 3 | 70 / 11 / 12 |
| 1–3 | 75 / 17 / 7 | 74 / 16 / 7 | 74 / 9 / 10 | 63 / 10 / 17 |
| 3–8 | 71 / 19 / 7 | 65 / 13 / 17 | 67 / 10 / 15 | 61 / 10 / 17 |
| über 8 | 66 / 12 / 18 | 64 / 15 / 15 | 62 / 10 / 22 | – |

Fahnengrundstücke: 1 % überall, in den Berliner Außenbezirken 2 bis 3 %. Durchgehende Grundstücke: 2 bis 6 %, in Ennepetal am Hang bis 12 %.

**Sonderformen gegenüber dem normalen Grundstück desselben Haustyps:**

| Form | Breite | Tiefe | Fläche | Bemerkung |
| --- | --- | --- | --- | --- |
| Eck, Zeile | 24 bis 35 m, also das 1,9-Fache | 22 bis 33 m, das 0,8-Fache | 336 bis 920 m², das 1,2- bis 1,5-Fache | 37 bis 60 m Straßenfront, 42 bis 58 % überbaut |
| Eck, freistehend | 25 bis 33 m, das 1,3-Fache | 21 bis 28 m, das 0,75-Fache | gleich groß | 41 bis 51 m Straßenfront, Haus auf 40 % der Breite |
| Hinterlieger, Zeile | 27 m | 13 bis 17 m | 185 bis 207 m² | Zeilen quer zur Straße an einem Wohnweg, flache Grundstücke |
| Hinterlieger, freistehend | wie normal | 23 bis 32 m | 404 bis 596 m², das 0,7- bis 0,85-Fache | liegt im Median 28 bis 37 m von der Straße |
| Fahne, freistehend | Zufahrt 3 bis 4 m | 38 bis 47 m mit Zufahrt | 556 bis 715 m² | Haus hinter dem Vorderhaus |
| durchgehend | wie normal | 37 bis 41 m | 1,1-fach | 33 bis 40 m Front an zwei Straßen |

Häuser in zweiter Reihe (auf Hinterlieger- oder Fahnengrundstück oder hinter einem anderen Haus desselben Grundstücks): Wuppertal 6 % im Kern, 12 bis 16 % bis 3 km, 19 bis 27 % außen. Frankfurt 17 % innen, 21 bis 25 % außen. Berlin 23 bis 31 % überall, im Kern sind das Hinterhäuser im Blockinneren.

Leere Wohngrundstücke (nur Nordrhein-Westfalen, dort nennt das Kataster die Nutzung): Wuppertal 9 % im Kern, 12 bis 15 % bis 8 km, 20 % außen. Ennepetal durchgehend 20 bis 27 %. Darin stecken auch Garten- und Garagenflurstücke, echte Baulücken sind seltener.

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

13. Zeilengrundstück 13 m breit (9 bis 19 m) und 29 m tief (22 bis 35 m), rund 280 m². In der Millionenstadt 19 × 37 m, 600 m². Das Haus füllt die ganze Breite.
14. Im Kern ist ein Zeilengrundstück zu 50 bis 90 % überbaut, je größer die Stadt, desto mehr. Außen zu einem Drittel.
15. Doppelhausgrundstück 15 bis 17 m breit, 32 bis 38 m tief, 400 bis 580 m², ein Viertel überbaut.
16. Einfamilienhausgrundstück 20 bis 25 m breit, 31 bis 38 m tief, 500 bis 700 m², ein Sechstel bis ein Viertel überbaut, Haus auf der halben Breite.
17. Grundstücke sind tiefer als breit: Zeile 1 zu 2, freistehend 2 zu 3. Die Tiefe ist bei allen Haustypen fast gleich (29 bis 38 m), die Breite macht den Unterschied.
18. Seitengrenzen stehen senkrecht zur Straße: in flachen Städten bei 9 von 10 Grundstücken auf wenige Grad genau, im Hügelland bei 7 von 10.
19. Zwei Drittel bis drei Viertel der Grundstücke sind einfache Vierecke. Der Rest hat fünf oder mehr Ecken, vor allem an Ecken und Kurven.
20. Jedes fünfte bis zehnte Grundstück ist ein Eckgrundstück: im Kern einer Großstadt 20 bis 25 %, sonst 10 bis 15 %.
21. Ein Eckgrundstück ist breiter und flacher als seine Nachbarn. Bei Zeilen ist es bis zur Hälfte größer und dichter bebaut, bei Einfamilienhäusern gleich groß.
22. Hinterlieger gibt es im Kern kaum (2 bis 5 %), in der Mischzone und außen bei jedem sechsten bis siebten Grundstück. Meist sind es Zeilen quer zur Straße an einem Wohnweg oder ein Haus in zweiter Reihe, 30 m hinter der Straße.
23. Fahnengrundstücke mit 3 bis 4 m breiter Zufahrt sind selten: 1 %, in großen Einfamilienhaus-Gebieten 2 bis 3 %.
24. Leere Grundstücke: im Kern einer Stadt unter 10 %, in der Mischzone 12 bis 15 %, am Rand und in Kleinstädten 20 % und mehr.

Grün

25. Im innersten halben Kilometer gibt es fast kein Grün. Parks beginnen danach und nehmen in der inneren Stadt 5 bis 15 % der Fläche ein.
26. Von jedem Haus der Stadt ist ein Park in rund 200 m erreichbar, in der Kleinstadt 500 m.
27. Kleingärten liegen als Gürtel zwischen Zeilenstadt und Einfamilienhaus-Siedlungen, 5 bis 8 % der Fläche dieses Rings.
28. Friedhöfe liegen am Rand der Zeilenbebauung, 1 bis 3 % des Rings.
29. Wald und Feld umschließen die Stadt und greifen als Keile bis an die Mischzone. Ihr Anteil steigt nach außen auf über die Hälfte.
30. Die überbaute Fläche fällt von 39 % im Kern auf 16 % bei 1 bis 2 km und unter 8 % ab 3 km.

## Grenzen der Messung

- Welche Flurstücke Wohngrundstücke sind, sagt nur das Kataster in Nordrhein-Westfalen. In Berlin und Frankfurt gilt ein Flurstück als Wohngrundstück, wenn es in einer Wohnbaufläche der Karte liegt oder ein Wohnhaus trägt. Anteile leerer Grundstücke sind deshalb nur für Wuppertal und Ennepetal angegeben.
- Hinterlieger heißt: keine Kante an einer öffentlichen Straße der Karte. Private Zufahrten und Fußwege zählen nicht als Straße. Tief im Block liegende Grundstücke ohne erkennbares Wohnhaus fehlen, der Anteil ist eher zu niedrig.
- Hamburg stellt sein Kataster ebenfalls frei bereit (Namensnennung), ist aber nicht geladen, weil dazu die ganze Stadt neu ausgeschnitten werden müsste.
- Die Stadtmitten sind von mir gesetzt. Wuppertal ist eine Bandstadt mit zweiter Mitte in Barmen, das streckt die Ringe.
- OpenStreetMap trennt nicht jedes Reihenhaus einzeln. Wo ein Block als ein Gebäude eingezeichnet ist, zählt er als ein großes Haus. Das drückt den Zeilenanteil eher nach unten.
- Vier Städte sind keine Stichprobe. Die Zahlen sind Richtwerte, die Reihenfolge der Zonen ist in allen vier gleich.
