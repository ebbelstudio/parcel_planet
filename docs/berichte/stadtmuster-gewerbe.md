# Stadtmuster: Gewerbe, Industrie und Märkte

Stand 08.12.2026. Ergänzt `docs/berichte/stadtmuster-ganze-staedte.md`. Frage von Keith: Was ist mit Supermärkten im Stadtbild, mit Lagerhallen, Industriegebäuden und Industriegebieten, und wie groß sind kleine, mittlere und große Industriegebäude.

Quellen: Flächennutzung, Gebäude, Läden, Parkplätze, Straßen und Bahn © OpenStreetMap-Mitwirkende, ODbL 1.0, über download.geofabrik.de. Flurstücke wie im Bericht über ganze Städte (Geobasis NRW, Geoportal Berlin, HVBG Hessen). Werkzeuge: `tools/city-samples/city_trade.py`, `tools/city-samples/city_trade_analyze.py`.

Karten (violett Industrie, orange Gewerbe, rot Einzelhandel, beige Wohnen, dunkel Hallen, rote Punkte Supermärkte, blaue Punkte Baumärkte, gestrichelt Bahn):

![Berlin](stadtmuster/gewerbe-berlin.jpg)
![Frankfurt](stadtmuster/gewerbe-frankfurt.jpg)
![Wuppertal](stadtmuster/gewerbe-wuppertal.jpg)
![Ennepetal](stadtmuster/gewerbe-ennepetal.jpg)

## Messweg

- Flächen: OSM-Nutzung `industrial`, `commercial` (Büros, Handwerk, Großhandel) und `retail` (Einkaufen). Flächen einer Art, die höchstens 15 m auseinanderliegen, bilden ein Gebiet.
- Besiedelte Fläche: Wohnen plus diese drei Arten.
- Hallen: Gebäude in einem Gebiet. Gebäude, die sich berühren, zählen als eine Halle. Größenklassen nach Grundfläche: Schuppen unter 200 m², klein 200 bis 800 m², mittel 800 bis 3.000 m², groß 3.000 bis 10.000 m², sehr groß ab 10.000 m². Kurze und lange Seite vom kleinsten umschließenden Rechteck.
- Grundstücke: echte Flurstücke, deren Mitte im Gebiet liegt, nach der größten Halle darauf eingeordnet.
- Blöcke: Flächen zwischen öffentlichen Straßen. Hofstraßen zählen getrennt.
- Märkte: Laden-Tag aus OSM, dem Gebäude zugeordnet, in dem er liegt. Parkplatz: ebenerdige Parkflächen bis 40 m vom Gebäude.
- Einwohnerzahlen für die Angaben je Einwohner sind gerundete Werte aus meinem Wissen (Berlin 3,7 Mio., Frankfurt 770.000, Wuppertal 360.000, Ennepetal 30.000), keine Messung.

## Wie viel Fläche

Anteil am Stadtgebiet und in Klammern an der besiedelten Fläche.

| Stadt | Industrie | Gewerbe | Einzelhandel | Bahnflächen |
| --- | --- | --- | --- | --- |
| Berlin | 2,5 % (6 %) | 3,4 % (8 %) | 1,2 % (3 %) | 1,6 % |
| Frankfurt | 5,1 % (14 %) | 2,7 % (8 %) | 0,3 % (1 %) | 1,5 % |
| Wuppertal | 3,3 % (12 %) | 2,6 % (9 %) | 0,5 % (2 %) | 0,4 % |
| Ennepetal | 3,1 % (18 %) | 0,3 % (1 %) | 0,1 % (1 %) | wenig |

Je Einwohner sind das etwa 6 m² Industrie in Berlin, 16 m² in Frankfurt und Wuppertal und 60 m² in der Industrie-Kleinstadt Ennepetal. Gewerbe liegt in den Großstädten bei 8 bis 12 m² je Einwohner, in Ennepetal bei 5 m².

## Wo die Gebiete liegen

Anteil der Ringfläche (Industrie / Gewerbe / Einzelhandel in Prozent):

| Abstand | Berlin | Frankfurt | Wuppertal | Ennepetal |
| --- | --- | --- | --- | --- |
| 0 bis 1 km | 0 / 26 / 1 | 0 / 4 / 1 | 0 / 5 / 6 | 6 / 1 / 0 |
| 1 bis 2 km | 0 / 11 / 1 | 1 / 1 / 0 | 3 / 6 / 0 | 6 / 0 / 0 |
| 2 bis 3 km | 1 / 7 / 1 | 6 / 5 / 1 | 2 / 4 / 1 | 6 / 0 / 0 |
| 3 bis 5 km | 2 / 7 / 2 | 5 / 4 / 0 | 3 / 3 / 1 | 2 / 0 / 0 |
| 5 bis 8 km | 5 / 6 / 2 | 5 / 4 / 0 | 3 / 2 / 0 | 0 / 0 / 0 |
| 8 bis 12 km | 4 / 4 / 1 | 5 / 1 / 0 | 5 / 2 / 0 | |
| 12 bis 20 km | 1 / 2 / 1 | 7 / 0 / 0 | | |

| Industriegebiete | Berlin | Frankfurt | Wuppertal | Ennepetal |
| --- | --- | --- | --- | --- |
| Anzahl | 270 | 49 | 107 | 34 |
| mittlere Größe | 2,0 ha | 3,2 ha | 1,6 ha | 1,9 ha |
| größtes | 136 ha | 450 ha | 65 ha | 52 ha |
| Fläche in Gebieten ab 10 ha | 79 % | 93 % | 68 % | 60 % |
| mittlerer Abstand zur Mitte (nach Fläche) | 8,9 km | 6,4 km | 5,3 km | 2,6 km |
| an einer Hauptstraße (100 m) | 75 % | 84 % | 82 % | 53 % |
| an der Bahn (100 m) | 64 % | 85 % | 46 % | 45 % |
| am Wasser (150 m) | 45 % | 64 % | 16 % | 15 % |
| Autobahn in 800 m | 37 % | 67 % | 76 % | keine |

Gewerbegebiete sind kleiner (Mitte 0,7 bis 1,9 ha, größtes 3 bis 101 ha) und liegen näher an der Mitte, zu 76 bis 93 % an einer Hauptstraße. Einzelhandelsflächen sind die kleinsten (Mitte 0,7 bis 1,7 ha, größte 12 bis 25 ha) und liegen zu 82 bis 100 % an einer Hauptstraße.

## Hallen in Größenklassen

Die Maße sind in allen vier Städten fast gleich, die Tabelle nennt die Spanne der Mittelwerte für Industriegebiete. Gewerbegebiete weichen um wenige Prozent ab.

| Klasse | Grundfläche | kurze × lange Seite | Anteil nach Anzahl | Anteil an der Hallenfläche | Form |
| --- | --- | --- | --- | --- | --- |
| Schuppen | 100 bis 130 m² | 8 × 13 m | 26 bis 28 % | 2 % | Rechteck |
| klein | 390 bis 500 m² | 15 bis 18 × 30 m | 30 bis 34 % | 7 bis 9 % | Rechteck |
| mittel | 1.400 bis 1.600 m² | 30 bis 34 × 60 m | 22 bis 27 % | 19 bis 27 % | meist Rechteck |
| groß | 4.600 bis 5.000 m² | 60 × 105 bis 110 m | 10 bis 15 % | 33 bis 42 % | oft mit Anbau |
| sehr groß | 13.700 bis 16.700 m² | 100 bis 117 × 180 bis 234 m | 2 bis 4 % | 26 bis 34 % | oft L- oder Kammform |

Die Hallen bedecken 27 bis 38 % eines Industriegebiets, 32 bis 34 % eines Gewerbegebiets und 30 bis 47 % einer Einzelhandelsfläche. Auf einem Hektar stehen 1,7 bis 2,0 Hallen, im Gewerbe 1,8 bis 4,0.

## Grundstücke

Flurstücke in Industriegebieten nach der größten Halle darauf (Spanne der Mittelwerte):

| Halle | Grundstück | kurze × lange Seite | überbaut |
| --- | --- | --- | --- |
| klein | 1.250 bis 1.600 m² | 27 bis 34 × 51 bis 65 m | 28 bis 37 % |
| mittel | 3.100 bis 4.000 m² | 45 bis 56 × 82 bis 95 m | 40 bis 50 % |
| groß | 7.000 bis 10.600 m² | 72 bis 95 × 130 bis 152 m | 47 bis 60 % |
| sehr groß | 29.000 bis 40.600 m² | 119 bis 187 × 246 bis 304 m | 40 bis 67 % |

Gewerbegrundstücke sind etwa 15 % kleiner bei gleichem überbauten Anteil. Ein Grundstück ist also rund das Zwei- bis Dreifache der Halle, der Rest sind Hof, Stellplätze und Lager im Freien.

## Blöcke und Straßen

| | Industrie | Gewerbe | Wohnen |
| --- | --- | --- | --- |
| Block, kurze × lange Seite | 144 bis 290 × 280 bis 450 m | 113 bis 134 × 195 bis 232 m | 93 bis 126 × 163 bis 227 m |
| Blockfläche | 2,8 bis 8,9 ha | 1,8 bis 2,3 ha | 1,2 bis 2,4 ha |
| öffentliche Straßen | 2,7 bis 8,1 km/km² | 6 bis 17 km/km² | 12,5 bis 17 km/km² |
| mit Hofstraßen | 11 bis 19 km/km² | 15 bis 24 km/km² | 14 bis 21 km/km² |

Industrieblöcke sind in jeder Richtung etwa doppelt so groß wie Wohnblöcke. Das öffentliche Netz ist halb so dicht, dafür kommen viele Hofstraßen dazu.

## Supermärkte und Baumärkte

| Supermärkte | Berlin | Frankfurt | Wuppertal | Ennepetal |
| --- | --- | --- | --- | --- |
| Anzahl | 1.298 | 307 | 128 | 10 |
| Einwohner je Markt (gerundet) | 2.900 | 2.500 | 2.800 | 3.000 |
| Gebäude, Mitte | 1.270 m² | 690 m² | 1.040 m² | 1.580 m² |
| mit eigenem Parkplatz | 56 % | 32 % | 67 % | 100 % |
| Gebäude mit Parkplatz | 1.420 m², 31 × 52 m | 1.490 m² | 1.290 m² | 1.580 m², 31 × 60 m |
| Parkplatz | 2.450 m² | 2.370 m² | 2.770 m² | 3.660 m² |
| Parkplatz zu Gebäude | 1,6 | 1,8 | 2,3 | 2,3 |
| freistehendes Gebäude | 47 % | 32 % | 36 % | 70 % |
| im Wohngebiet / auf Einzelhandelsfläche | 42 / 43 % | 68 / 11 % | 29 / 50 % | 20 / 40 % |
| Weg vom Wohnhaus zum nächsten Markt, Mitte | 420 m | 290 m | 490 m | 730 m |

Märkte ohne Parkplatz sitzen im Erdgeschoss von Wohnhäusern der Innenstadt und haben 250 bis 800 m². Baumärkte gibt es etwa einen je 30.000 bis 45.000 Einwohner. Die Hälfte sind kleine Fachgeschäfte, die großen haben 9.000 bis 11.000 m² (70 bis 85 × 130 bis 165 m) und einen Parkplatz von etwa gleicher Größe. Möbelhäuser stehen zu 60 % im Wohngebiet und sind meist klein (400 bis 750 m²), die wenigen großen haben 7.000 bis 15.000 m². Großhandel liegt zur Hälfte im Gewerbegebiet (350 bis 2.700 m²).

## Regeln

Fläche und Lage

1. Industrie nimmt 3 bis 5 % des Stadtgebiets und 6 bis 18 % der besiedelten Fläche ein. Je kleiner und industrieller die Stadt, desto höher der Anteil an der besiedelten Fläche. Richtwert: 15 m² je Einwohner, in Industrieorten bis 60 m².
2. Gewerbe nimmt in Großstädten 2,5 bis 3,5 % des Stadtgebiets ein (8 bis 12 m² je Einwohner), in der Kleinstadt fast nichts. Einzelhandelsflächen 0,1 bis 1,2 %.
3. Im innersten Kilometer einer Großstadt gibt es keine Industrie. Sie beginnt bei etwa einem Fünftel des Stadtradius und hat ihren Schwerpunkt bei der Hälfte bis zwei Dritteln. In der Kleinstadt liegt sie direkt neben dem Kern im Tal.
4. Gewerbe ist in der Mitte am dichtesten (Büros) und fällt nach außen ab. Einzelhandelsflächen liegen im Kern und als kleine Inseln an Hauptstraßen.
5. Industrie liegt an Verkehrswegen: 75 bis 85 % an einer Hauptstraße, die Hälfte bis über vier Fünftel an der Bahn, mit Hafen bis zwei Drittel am Wasser. Große Gebiete suchen die Autobahn.
6. Wenige große Gebiete tragen die Fläche: 60 bis 93 % der Industriefläche liegt in Gebieten ab 10 ha, obwohl das mittlere Gebiet nur 2 ha hat. Das größte Gebiet hat 50 bis 140 ha, mit Hafen oder Chemiepark bis 450 ha.
7. Gewerbegebiete sind kleiner (meist 1 bis 7 ha, größte 30 bis 100 ha) und über die Stadt verteilt, oft als Rand eines Industriegebiets.

Hallen und Grundstücke

8. Drei Hauptklassen für den Baukasten: klein 450 m² (16 × 30 m), mittel 1.500 m² (32 × 60 m), groß 4.800 m² (60 × 108 m). Dazu Schuppen 100 m² (8 × 13 m) und sehr große Hallen 15.000 m² (110 × 200 m). Das Seitenverhältnis ist immer etwa 1 zu 1,8 bis 2.
9. Mischung nach Anzahl: 26 % Schuppen, 32 % klein, 26 % mittel, 12 % groß, 3 % sehr groß. Große und sehr große Hallen tragen zusammen zwei Drittel der Hallenfläche.
10. Kleine und mittlere Hallen sind reine Rechtecke. Große füllen ihr Rechteck zu 70 bis 80 %, haben also Anbauten oder L-Form.
11. Grundstück je Halle: klein 1.500 m² (30 × 55 m), mittel 3.500 m² (50 × 90 m), groß 9.000 m² (85 × 140 m), sehr groß 30.000 bis 40.000 m² (150 × 270 m). Überbaut ein Drittel bei kleinen, die Hälfte bei großen.
12. Über das ganze Gebiet bedecken Hallen ein Drittel der Fläche, es stehen knapp 2 Hallen je Hektar.

Straßen

13. Industrieblöcke sind etwa 200 × 350 m groß (3 bis 9 ha), Gewerbeblöcke 120 × 210 m (2 ha), Wohnblöcke 100 × 180 m.
14. Das öffentliche Netz im Industriegebiet ist halb so dicht wie im Wohngebiet (3 bis 8 statt 13 bis 17 km/km²). Die Erschließung im Block läuft über Hofstraßen und Stichstraßen.

Märkte

15. Ein Supermarkt je 2.500 bis 3.000 Einwohner. Vom Wohnhaus bis zum nächsten sind es in der Großstadt 300 bis 500 m, in der Kleinstadt 700 m.
16. Markt mit Parkplatz: Gebäude 1.300 bis 1.600 m² (31 × 52 bis 60 m), flach, freistehend, Parkplatz 2.400 bis 3.700 m², also das 1,6- bis 2,3-fache. Grundstück damit 4.500 bis 6.000 m². Lage an einer Hauptstraße am Rand eines Wohnviertels oder auf einer Einzelhandelsfläche.
17. Markt ohne Parkplatz: 250 bis 800 m² im Erdgeschoss einer Häuserzeile. In der Großstadt-Innenstadt die Regel (Frankfurt zwei Drittel), in der Kleinstadt gibt es ihn nicht.
18. Ein großer Baumarkt je 60.000 bis 90.000 Einwohner: Halle 9.000 bis 11.000 m² (75 × 150 m), Parkplatz gleich groß, im Gewerbegebiet oder auf einer Einzelhandelsfläche an der Hauptstraße.
19. Einkaufsinseln (Einzelhandelsfläche außerhalb des Kerns) haben 0,5 bis 3 ha, große Fachmarktzentren 12 bis 25 ha, und sind zu 30 bis 47 % überbaut.

## Grenzen

- Die Nutzung stammt aus OSM und ist unterschiedlich fein erfasst. Die Grenze zwischen `industrial` und `commercial` zieht jede Stadt anders, die Summe ist verlässlicher als die Teile.
- Fabrik, Lager und Logistik lassen sich in OSM nicht sauber trennen (das Lager-Tag kommt kaum vor). Die Größenklassen gelten für alle Hallen im Gebiet.
- Für Ennepetal gibt es keine Autobahn im Stadtgebiet und zu wenige Gewerbe- und Einzelhandelsblöcke für eine Blockstatistik.
- Parkhäuser und Tiefgaragen zählen nicht als Parkplatz, große Märkte in Einkaufszentren zählen als Teil des ganzen Gebäudes.
- Einwohnerzahlen sind gerundet und nicht gemessen.
