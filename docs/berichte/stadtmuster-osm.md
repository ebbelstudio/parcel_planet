# Stadtmuster aus echten Orten

Stand 08.12.2026. Auftrag von Keith: Karten echter Städte laden, auswerten, herausfinden, wie Städte normalerweise aufgebaut sind, den Stadtgenerator dagegenhalten und verbessern.

## Daten und Verfahren

- **Quelle:** OpenStreetMap, © OpenStreetMap-Mitwirkende, ODbL 1.0, als Länder-Extrakte von download.geofabrik.de. Die öffentlichen Overpass-Server waren überlastet und sind für automatische Abfragen nicht gedacht.
- **Stichprobe:** 462 Orte (Niederlande 101, Deutschland 307, Irland 19, Luxemburg 6, Frankreich 29), je ein Kreis um die Ortsmitte: Dorf 700 m, Kleinstadt 1.000 m, Mittelstadt 1.300 m, Stadt 1.600 m, Großstadt 2.000 m. Keith hat das Laden bei 462 Orten beendet. Großbritannien, Belgien, Dänemark, Süd- und Osteuropa fehlen deshalb.
- **Bebauung:** Gebäudeumrisse aus OpenStreetMap statt Satellitenbildern. Sie sind direkt messbar und lizenzrechtlich eindeutig.
- **Ablage:** `data/city-samples/` im Hauptordner, nicht im Git (rund 200 MB). Die Werkzeuge liegen in `tools/city-samples/` (siehe dortige `README.md`).
- **Rechenweg:** Jede Kennzahl wird erst innerhalb eines Ortes berechnet, dann wird der Median über die Orte einer Größenklasse gebildet. Eine Großstadt zählt so viel wie ein Dorf. Abstände gelten ab der Ortsmitte (Ortspunkt in OpenStreetMap).
- **Bebauungsart eines Blocks:** geschlossen (mindestens 70 % der Häuser angebaut und mindestens 30 % überbaut), Zeilen (mindestens 50 % angebaut), offen (darunter).
- **Generator:** Der Test `dump_city_samples` schreibt 24 erzeugte Städte ins selbe Format, dieselben Skripte messen sie. Aufruf: `tools/city-samples/measure-generator.sh`.

Bilder: `stadtmuster/beispiele-nordwest.png` (echte Orte), `stadtmuster/generator-vorher.png`, `stadtmuster/generator-nachher.png`, alle im selben Stil und Maßstab (800 m Kantenlänge).

## Wie Städte aufgebaut sind: die Regeln

### Straßennetz

1. **Straßen sind zwischen zwei Kreuzungen fast gerade.** 40 bis 45 % der Abschnitte sind ganz gerade, der Median liegt bei 10 Grad Richtungswechsel auf 100 m, das Verhältnis Weglänge zu Luftlinie bleibt bei neun von zehn Abschnitten unter 1,06. Das gewachsene Bild entsteht aus schiefen Blöcken und versetzten Einmündungen, nicht aus geschwungenen Straßen.
2. **Einmündungen statt Kreuzungen.** 86 bis 88 % der Knoten haben drei Arme, 7 bis 13 % vier (Großstadt bis 23 %), fünf Arme kommen praktisch nicht vor. 88 % der Einmündungen haben T-Form: Eine Straße läuft durch, die andere endet.
3. **Straßen treffen sich fast rechtwinklig.** Der kleinste Winkel einer Einmündung liegt im Median bei 85 Grad, nur jede zehnte liegt unter 60 Grad (im Kern unter 67). Von den vierarmigen Kreuzungen sind 50 bis 60 % rechtwinklig. 68 % aller Blockecken liegen zwischen 75 und 105 Grad, nur 2 bis 4 % unter 60 Grad.
4. **Abschnittslängen:** im Kern 28/64/123 m (p10/Median/p90), außen 30/84/205 m.
5. **Sackgassen gehören dazu:** 16 % der Knoten im Kern, 20 % außen. Die bisherige Grenze der Spec (höchstens 2 %) widerspricht der Wirklichkeit.
6. **Straßendichte:** Dorf 4,5 km je km², Kleinstadt 6,6, Mittelstadt 9,4, Stadt 12,1, Großstadt 14,5. Ein Viertel der Straßenlänge sind Hauptstraßen.
7. **Ausfallstraßen:** Dorf 2 bis 3, Kleinstadt 3 bis 5, Mittelstadt 5 bis 8, Stadt 8 bis 13.
8. **Keine gemeinsame Ausrichtung:** Die Ordnung der Straßenrichtungen (1 = Raster, 0 = alle Richtungen gleich häufig) liegt bei 0,09 bis 0,26. Dörfer sind geordneter als Städte, weil sie an einer Straße hängen.
9. **Der Ortsrand ist kein Kreis.** Orte wachsen an den Ausfallstraßen hinaus. Bebauter Radius: Dorf 400 m (300 bis 500), Kleinstadt 600 m (500 bis 700).

### Blöcke

10. **Blockgröße wächst nach außen:** Median 5.800 m² bis 150 m, 9.500 m² bis 300 m, 10.700 bis 12.800 m² weiter außen. Die Streuung ist groß: p10 2.000 bis 2.800 m², p90 12.800 bis 44.800 m².
11. **Blocktiefe (kurze Seite):** 70 m im Kern, 83 bis 97 m außen. Geschlossene Blöcke 52/81/134 m (p10/Median/p90), Zeilen 64/107/216 m, offene 73/121/234 m. Zwei Hausreihen Rücken an Rücken mit Hof oder Garten brauchen also 70 bis 100 m, nicht 45 bis 55.
12. **Blöcke sind 1,6 bis 1,7 mal so lang wie tief** und füllen ihr umschreibendes Rechteck zu 76 bis 80 %.
13. **Eckenzahl:** 14 bis 26 % dreieckig, 40 bis 48 % viereckig, 16 bis 25 % fünfeckig, 10 bis 20 % mit sechs und mehr Ecken.

### Bebauung

14. **Drei Zonen, nach Größe verschieden weit.** Kleinstadt: bis 150 m zur Hälfte geschlossen, danach Zeilen und offene Blöcke gemischt. Mittelstadt: bis 150 m zu 83 % geschlossen, bis 300 m ein Drittel, danach Zeilen (44 %) und offen. Stadt: geschlossen bis 300 m (88 %), noch 61 % bis 500 m. Dörfer haben keine geschlossenen Blöcke.
15. **Geschlossene Blöcke:** 40 % überbaut (32 bis 54), Rand zu 100 % bebaut (schwächstes Zehntel 89 %), 80 % der Blöcke ganz geschlossen, eine Lücke je Kilometer Blockrand, Lücke 24 m. Hof 20 m breit (8 bis 32), größter Hof 2.000 m². Fassade 6,7 m von der Straßenmitte, also Straßenräume von 13 m.
16. **Zeilen-Blöcke:** 23 % überbaut, Rand zu 92 % bebaut (schwächstes Zehntel 62 %), Fassade 10,4 m von der Straßenmitte, also 4 bis 5 m Vorgarten. Inneres zu 46 % frei.
17. **Offene Blöcke:** 19 % überbaut, Rand zu 88 % bebaut, Fassade 11,4 m von der Straßenmitte, Inneres zu 51 % frei.
18. **Ecken:** im geschlossenen Block zu 78 % bebaut, in Zeilen zu 46 %, offen zu 35 %. Außerhalb des Kerns liegt an der Ecke meist ein Garten.
19. **Keine Brachen:** In Klein- und Mittelstädten haben 0 bis 2 % der Blockfläche kein Gebäude, in Städten 2 bis 6 %. Was leer ist, ist im Kern Parkplatz oder Platz, weiter außen Park, Grünfläche oder Acker.
20. **Hofzufahrten:** 39 bis 47 % der Blöcke haben eine Zufahrt ins Innere. Tordurchfahrten durch ein Haus sind selten erfasst (Kleinstadt 1 %, Großstadt 22 % der geschlossenen Blöcke).

### Häuser

21. **Breite an der Straße, angebaut:** 6,6/8,3/11,0/15,0/21,4 m (p10/p25/Median/p75/p90) im geschlossenen Block, in Zeilen 6,2/7,7/10,2/13,3/17,6 m. Freistehend 10/13/17 m (p25/Median/p75).
22. **Tiefe:** angebaut 10/12,6/16 m, freistehend 10/13/17 m. Grundfläche 50/110/273 m² (p10/Median/p90).
23. **Zeilen:** im geschlossenen Block 11 Häuser am Stück (p90 23), in Zeilen-Blöcken 5 (p90 11). Im geschlossenen Block sind 92 % angebaut und 63 % beidseitig, Doppelhäuser 7 %. In offenen Blöcken sind 28 % angebaut, 16 % Doppelhäuser.
24. **Nebengebäude und Hinterhäuser:** 0,12 Schuppen oder Garagen je Haus im Kern, 0,21 außen. 5 % der Häuser im Kern stehen in zweiter Reihe, außen 10 bis 14 %.
25. **Dichte:** Dorf 2,2 Einwohner je Hauptgebäude und 19 je Hektar, Kleinstadt 3,1 und 24, Mittelstadt 7,9 und 56.

### Plätze, Kirchen, Parks

26. **Platz in der Mitte:** Dorf 8 %, Kleinstadt 31 %, Mittelstadt 57 %, Stadt 84 % haben einen Platz bis 300 m. Größter Platz im Kern: Kleinstadt 1.170 m², Mittelstadt 1.980 m², Stadt 4.150 m², Großstadt 7.030 m².
27. **Kirche:** nächste Kirche 115 bis 155 m von der Ortsmitte, im Dorf steht eine je 800 Einwohner, in der Stadt eine je 5.500. Nur 13 bis 20 % der Kirchen stehen an einem Platz (Dorf 48 %). Die Kirche steht im Block, einen Block neben dem Markt, ohne eigene Freifläche.
28. **Rathaus** 120 bis 170 m von der Mitte. **Bahnhof** 470 bis 710 m (Kleinstadt 23 %, Mittelstadt 59 %, Stadt 94 % haben einen). **Friedhof** 230 m im Dorf, 410 m in der Kleinstadt, 590 bis 730 m in der Stadt.
29. **Parks:** Kleinstadt 0,6 je km², Mittelstadt 1,3, Stadt 3,7, typisch 1.900 bis 3.500 m². Parkanteil an der Fläche 0,8 %, 2,5 % und 8 %.
30. **Wasser:** 29 % der Kleinstädte, 43 % der Mittelstädte und 54 % der Städte haben Fluss oder Kanal bis 400 m von der Mitte.

## Generator gegen echte Orte

Vergleichswerte sind echte Klein- und Mittelstädte. Abstände 0–150, 150–300 und 300–500 m von der Mitte, wo drei Werte stehen.

| Kennzahl | echt (Klein- / Mittelstadt) | Generator vorher | Generator nachher |
| --- | --- | --- | --- |
| Straße km je km² | 6,6 / 9,4 | 15,1 | 9,7 |
| Blockfläche Median m² | 7.040–12.270 / 5.580–12.540 | 3.810 / 4.930 / 5.240 | 4.900 / 9.290 / 14.080 |
| Blocktiefe Median m | 75–94 / 66–99 | 53 / 63 / 67 | 65 / 92 / 111 |
| Blocklänge Median m | 114–173 / 110–168 | 92 / 100 / 107 | 109 / 135 / 166 |
| Vierarmige Knoten % | 7–9 / 12–14 | 22 / 19 / 17 | 19 / 7 / 0 |
| Krümmung °/100 m, Median | 10 / 11–16 | 0 / 7 / 11 | 0 / 7 / 5 |
| Krümmung °/100 m, p90 | 65–76 / 70–89 | 111 / 109 / 110 | 49 / 52 / 46 |
| Weglänge zu Luftlinie, p90 | 1,04–1,09 / 1,05–1,06 | 1,14 / 1,22 / 1,33 | 1,04 / 1,03 / 1,05 |
| Abschnitt p90 m | 135–209 / 126–191 | 103 / 124 / 136 | 114 / 150 / 174 |
| Dreieckige Blöcke % | 17–25 / 14–18 | 33 / 26 / 37 | 27 / 29 / 32 |
| Blockecken unter 60° % | 2–3 / 2 | 5 / 3 / 2 | 5 / 3 / 2 |
| Blockfläche ohne Gebäude % | 0–1 / 1 | 6 / 2 / 7 | 6 / 9 / 5 |
| Geschlossene Blöcke bis 150 m % | 47 / 83 | 22 | 20 |
| Offene Blöcke 300–500 m % | 47 / 28 | 86 | 71 |

**Was sich am Netz geändert hat** (`crates/sim/src/town/net.rs`, Werte in `content/worldgen/default.ron`, Abschnitt `net`):

- Der Abstand gleichlaufender Straßen und der Querstraßen hängt nicht mehr an der Grundstückstiefe, sondern an gemessenen Blockmaßen, und schwankt von Ort zu Ort.
- Straßen laufen gerade und knicken alle 40 bis 110 m um höchstens 15 Grad zum Richtungsfeld hin. Die Zwiebelringe um die Hauptstraßen sind weg.
- Eine Straße endet an der ersten Straße, die sie trifft. Trifft sie flacher als 68 Grad auf, schwenkt sie auf den letzten 28 m rechtwinklig ein. Unter 50 Grad entfällt sie.
- Der Ortsrand reicht an den Ausfallstraßen weiter hinaus und bleibt dazwischen zurück.
- Unter 50 Grad endet keine Straße mehr mit einem Haken auf einer anderen, sie entfällt. Eine Straße dreht sich höchstens 50 Grad von ihrer Anfangsrichtung weg und rollt sich nicht mehr ein.
- Eine Straße, die im Freien endet, läuft bis zur nächsten Straße weiter, wenn eine in Reichweite liegt. Querstraßen halten 48 m Abstand von einem offenen Ende, damit dort eine Sackgasse bleibt und kein Knick ohne Kreuzung.
- Zwei Straßen münden nie näher als 24 m nebeneinander ein, sonst würden sie zu einer Kreuzung verschmelzen.
- Blöcke werden erst geteilt, wenn ihre Mitte 50 m (Kern) oder 60 m (außen) von jeder Straße entfernt ist.

**Offen, nach Wichtigkeit:**

1. **Leere Blöcke und Blockinneres** (Grundstücke, Thread Stadtgenerierung): Die tieferen Blöcke werden noch nicht gefüllt. Grundstücke außen müssen bis 50 m tief werden dürfen (`plots.reach_m`), der Kern braucht geschlossene Zeilen auf allen Seiten. Das ist die größte sichtbare Abweichung.
2. **Zone mit Zeilen** zwischen Kern und Vorstadt fehlt als eigener Stil: Reihenhäuser mit 4 bis 5 m Vorgarten.
3. **Häuser:** Breite, Tiefe und Zeilenlänge streuen (Regeln 21 bis 23), Schuppen, Garagen und Hinterhäuser ergänzen (Regel 24).
4. **Dreieckige Blöcke:** 26 % aller Blöcke statt 18 bis 19 %. Der Rest entsteht dort, wo ein Arm einer Einmündung noch unbebaut ist und die Straße deshalb nur um die Ecke führt, und am Ring, wo Hauptstraßen spitz zusammenlaufen.
5. **Kern und Netz zu gerade:** Median 0 bis 7 Grad je 100 m statt 10 bis 16. Vierarmige Kreuzungen fehlen außen ganz (0 % statt 7 bis 14 %), im Kern sind es noch zu viele (19 %).
6. **Sackgassen:** echte Orte haben 13 bis 18 %. Sinnvoll erst, wenn Grundstücke das Ende einer Sackgasse umschließen.
7. **Straßendichte** liegt mit 11 km je km² noch über dem Wert echter Mittelstädte (9,4). Sie sinkt, sobald die Blöcke gefüllt sind und die Stadt für dieselbe Einwohnerzahl weniger Fläche auslegt.

## Tabellen der echten Orte


**Stichprobe**

| Klasse | Einwohner | Fenster-Radius | Orte | davon mit Gebäuden |
| --- | --- | --- | --- | --- |
| Dorf | 300–2.000 | 700 m | 71 | 69 |
| Kleinstadt | 2.000–10.000 | 1.000 m | 128 | 128 |
| Mittelstadt | 10.000–50.000 | 1.300 m | 129 | 129 |
| Stadt | 50.000–200.000 | 1.600 m | 91 | 91 |
| Großstadt | über 200.000 | 2.000 m | 43 | 43 |
| alle |  |  | 462 | 460 |

**Netz je Größenklasse**

| Klasse | Straße km/km² | Anteil Hauptstraßen % | Ausfallstraßen | Ordnung der Richtungen | Splitterflächen % |
| --- | --- | --- | --- | --- | --- |
| Dorf | 4,5 (3,5–6,4) | 27 | 2 (2–3) | 0,26 (0,18–0,45) | 0 |
| Kleinstadt | 6,6 (4,9–8,2) | 23 | 4 (3–5) | 0,18 (0,12–0,34) | 9 |
| Mittelstadt | 9,4 (8,1–11,7) | 21 | 6 (5–8) | 0,12 (0,08–0,22) | 12 |
| Stadt | 12,1 (10,4–14,6) | 27 | 10 (8–13) | 0,11 (0,07–0,18) | 19 |
| Großstadt | 14,5 (13,1–17,0) | 32 | 16 (14–19) | 0,09 (0,06–0,15) | 20 |
| alle | 8,9 (6,0–12,3) | 25 | 6 (3–9) | 0,15 (0,09–0,26) | 13 |

**Knoten und Abschnitte nach Abstand vom Zentrum (alle Klassen)**

| Abstand m | Sackgassen % | 3 Arme % | 4 Arme % | T-Form % | kleinster Winkel p10/p50 | 4 Arme rechtwinklig % | Abschnitt m p10/p50/p90 | gerade % | Krümmung °/100 m p50/p90 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 0-150 | 16 | 87 | 13 | 88 | 67/86 | 50 | 28/64/123 | 42 | 12/81 |
| 150-300 | 18 | 87 | 13 | 88 | 59/85 | 60 | 32/78/167 | 40 | 12/72 |
| 300-500 | 20 | 86 | 14 | 89 | 51/84 | 50 | 30/80/189 | 42 | 11/76 |
| 500-800 | 21 | 86 | 14 | 91 | 47/84 | 58 | 31/84/205 | 41 | 10/74 |
| 800-1200 | 21 | 87 | 13 | 91 | 42/85 | 61 | 31/84/208 | 44 | 8/73 |
| 1200-2000 | 16 | 81 | 18 | 92 | 32/86 | 60 | 29/85/216 | 48 | 6/71 |

**Knoten im Kern (0–300 m) je Größenklasse**

| Klasse | Sackgassen % 0–150/150–300 | 4 Arme % 0–150/150–300 | T-Form % | Abschnitt m p50 0–150/150–300 | gerade % |
| --- | --- | --- | --- | --- | --- |
| Dorf | 12/22 | 10/7 | 86 | 74/88 | 36 |
| Kleinstadt | 13/18 | 9/7 | 87 | 72/84 | 41 |
| Mittelstadt | 15/16 | 12/13 | 89 | 63/78 | 38 |
| Stadt | 17/16 | 18/18 | 87 | 58/68 | 43 |
| Großstadt | 24/18 | 20/23 | 89 | 59/63 | 41 |

**Blöcke nach Bebauungsart**

|  | Fläche m² p10/p50/p90 | Tiefe m p10/p50/p90 | Länge m p10/p50/p90 | Länge:Tiefe | Rechteck-Füllung | Ecken 3/4/5/6+ % | Eckwinkel p10/p50/p90 | Ecken 75–105° % | Ecken unter 60° % |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| geschlossen | 4029/9036/20517 | 52/81/134 | 86/138/239 | 1,6 | 0,80 | 13/48/22/14 | 78/91/123 | 72 | 2 |
| Zeilen | 6257/15482/49686 | 64/107/216 | 107/187/365 | 1,6 | 0,78 | 18/40/18/20 | 80/91/132 | 70 | 2 |
| offen | 7827/18674/61380 | 73/121/234 | 125/213/416 | 1,7 | 0,76 | 21/39/17/18 | 79/92/132 | 68 | 2 |

**Blöcke nach Abstand vom Zentrum**

|  | Fläche m² p10/p50/p90 | Tiefe m p10/p50/p90 | Länge m p10/p50/p90 | Länge:Tiefe | Rechteck-Füllung | Ecken 3/4/5/6+ % | Eckwinkel p10/p50/p90 | Ecken 75–105° % | Ecken unter 60° % |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 0-150 | 2048/5759/12771 | 39/70/107 | 66/110/179 | 1,6 | 0,78 | 14/40/25/18 | 78/92/127 | 68 | 2 |
| 150-300 | 2839/9479/27195 | 43/83/155 | 80/144/270 | 1,7 | 0,76 | 16/40/20/20 | 78/92/127 | 68 | 3 |
| 300-500 | 2822/10736/35816 | 42/90/178 | 79/156/314 | 1,7 | 0,76 | 20/39/18/18 | 76/92/130 | 65 | 3 |
| 500-800 | 2686/12798/44771 | 41/97/199 | 81/168/356 | 1,7 | 0,77 | 23/40/16/17 | 76/91/131 | 67 | 4 |
| 800-1200 | 2101/11564/36567 | 35/91/183 | 78/162/330 | 1,7 | 0,78 | 26/43/16/14 | 76/91/128 | 68 | 4 |
| 1200-2000 | 1688/10686/31586 | 31/86/168 | 71/155/292 | 1,7 | 0,81 | 24/47/16/10 | 74/90/122 | 71 | 5 |

**Blockfläche (Median, m²) je Klasse und Abstand**

| Klasse | 0-150 | 150-300 | 300-500 | 500-800 | 800-1200 | 1200-2000 |
| --- | --- | --- | --- | --- | --- | --- |
| Dorf | – | 9868 | 7782 | – | – | – |
| Kleinstadt | 7038 | 11846 | 12271 | 13723 | 6344 | – |
| Mittelstadt | 5583 | 10890 | 12535 | 13254 | 11376 | – |
| Stadt | 6035 | 7729 | 9831 | 12798 | 12934 | 10136 |
| Großstadt | 5398 | 7520 | 7785 | 9504 | 11921 | 11542 |

**Blocktiefe (Median der kurzen Seite, m) je Klasse und Abstand**

| Klasse | 0-150 | 150-300 | 300-500 | 500-800 | 800-1200 | 1200-2000 |
| --- | --- | --- | --- | --- | --- | --- |
| Dorf | – | 80 | 79 | – | – | – |
| Kleinstadt | 75 | 87 | 94 | 97 | 68 | – |
| Mittelstadt | 66 | 88 | 98 | 100 | 90 | – |
| Stadt | 69 | 78 | 88 | 99 | 96 | 83 |
| Großstadt | 69 | 76 | 77 | 82 | 96 | 94 |

**Bebaute Blöcke nach Bebauungsart**

|  | überbaut % p10/p50/p90 | Rand bebaut % p10/p50 | Blöcke ganz geschlossen % | Straßenmitte bis Fassade m | Ecken bebaut % | Ecke bis Haus m | Hofbreite m p10/p50/p90 | größter Hof m² | frei im Inneren % | Lücken je km Rand | Lücke m | Häuser je 100 m Rand | Blöcke mit Zufahrt % | mit Durchfahrt % (Mittel) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| geschlossen | 32/40/54 | 89/100 | 80 | 6,7 | 78 | 10,5 | 8/20/32 | 2018 | 27 | 1,0 | 24 | 5,7 | 39 | 9,0 |
| Zeilen | 17/23/29 | 62/92 | 41 | 10,4 | 46 | 15,9 | 16/32/60 | 6406 | 46 | 2,6 | 32 | 4,8 | 47 | 3,5 |
| offen | 14/19/26 | 58/88 | 32 | 11,4 | 35 | 17,7 | 20/36/60 | 9042 | 51 | 3,2 | 28 | 3,2 | 46 | 1,5 |

**Bebaute Blöcke nach Abstand vom Zentrum**

|  | überbaut % p10/p50/p90 | Rand bebaut % p10/p50 | Blöcke ganz geschlossen % | Straßenmitte bis Fassade m | Ecken bebaut % | Ecke bis Haus m | Hofbreite m p10/p50/p90 | größter Hof m² | frei im Inneren % | Lücken je km Rand | Lücke m | Häuser je 100 m Rand | Blöcke mit Zufahrt % | mit Durchfahrt % (Mittel) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 0-150 | 34/48/58 | 86/100 | 75 | 5,9 | 79 | 9,2 | 5/14/27 | 861 | 19 | 1,3 | 32 | 4,6 | 27 | 5,3 |
| 150-300 | 22/33/48 | 78/98 | 60 | 7,7 | 64 | 12,2 | 10/23/42 | 3185 | 34 | 1,9 | 28 | 4,5 | 43 | 6,7 |
| 300-500 | 18/25/36 | 68/96 | 52 | 9,3 | 54 | 14,2 | 13/26/50 | 4414 | 40 | 2,3 | 32 | 4,2 | 46 | 5,6 |
| 500-800 | 16/23/32 | 63/94 | 48 | 10,0 | 47 | 15,5 | 16/32/59 | 5916 | 44 | 2,5 | 30 | 4,3 | 47 | 5,0 |
| 800-1200 | 16/22/31 | 64/95 | 49 | 10,4 | 45 | 15,8 | 16/32/56 | 5720 | 44 | 2,5 | 28 | 4,3 | 46 | 4,7 |
| 1200-2000 | 16/25/36 | 67/96 | 53 | 10,3 | 47 | 15,4 | 14/32/50 | 5029 | 41 | 2,3 | 28 | 4,4 | 42 | 6,7 |

**Geschlossene Blöcke je Größenklasse**

|  | überbaut % p10/p50/p90 | Rand bebaut % p10/p50 | Blöcke ganz geschlossen % | Straßenmitte bis Fassade m | Ecken bebaut % | Ecke bis Haus m | Hofbreite m p10/p50/p90 | größter Hof m² | frei im Inneren % | Lücken je km Rand | Lücke m | Häuser je 100 m Rand | Blöcke mit Zufahrt % | mit Durchfahrt % (Mittel) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Dorf | –/–/– | –/– | – | – | – | – | –/–/– | – | – | – | – | – | – | – |
| Kleinstadt | 34/41/51 | 95/100 | 86 | 5,0 | 87 | 8,4 | 8/16/28 | 1540 | 25 | 0,8 | – | 6,3 | 33 | 0,9 |
| Mittelstadt | 32/40/51 | 90/100 | 82 | 6,0 | 81 | 9,2 | 8/20/32 | 1876 | 28 | 1,0 | 28 | 5,8 | 35 | 3,0 |
| Stadt | 32/40/56 | 89/100 | 78 | 6,8 | 77 | 10,7 | 8/20/40 | 2022 | 27 | 1,0 | 26 | 5,4 | 42 | 11,2 |
| Großstadt | 33/42/56 | 86/100 | 75 | 8,1 | 67 | 12,2 | 8/20/40 | 2481 | 28 | 1,2 | 24 | 5,3 | 54 | 22,2 |

**Gebäude nach Bebauungsart des Blocks**

|  | Grundfläche m² p10/p50/p90 | angebaut % | beidseitig angebaut % | Doppelhaus % | Zeilenlänge Häuser p50/p90 | Breite angebaut m p10/p25/p50/p75/p90 | Tiefe angebaut m p25/p50/p75 | Breite frei m p25/p50/p75 | Tiefe frei m p25/p50/p75 | Straßenmitte bis Fassade m angebaut/frei | Nebengebäude je Haus | Hinterhäuser % |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| geschlossen | 50/110/273 | 92 | 63 | 7 | 11/23 | 6,6/8,3/11,0/15,0/21,4 | 10,1/12,6/16,1 | 9,0/12,9/18,8 | 9,8/13,0/17,8 | 6,4/7,4 | 0,12 | 5 |
| Zeilen | 48/95/225 | 74 | 32 | 21 | 5/11 | 6,2/7,7/10,2/13,3/17,6 | 9,3/11,4/13,9 | 9,9/12,7/16,9 | 10,2/12,8/16,4 | 9,2/9,6 | 0,21 | 10 |
| offen | 56/123/286 | 28 | 5 | 16 | 4/6 | 6,8/8,7/11,1/14,6/20,0 | 10,0/12,1/15,2 | 10,5/13,0/16,6 | 10,5/12,9/16,0 | 9,8/9,7 | 0,21 | 14 |

**Gebäude nach Abstand vom Zentrum**

|  | Grundfläche m² p10/p50/p90 | angebaut % | beidseitig angebaut % | Doppelhaus % | Zeilenlänge Häuser p50/p90 | Breite angebaut m p10/p25/p50/p75/p90 | Tiefe angebaut m p25/p50/p75 | Breite frei m p25/p50/p75 | Tiefe frei m p25/p50/p75 | Straßenmitte bis Fassade m angebaut/frei | Nebengebäude je Haus | Hinterhäuser % |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 0-150 | 52/119/303 | 77 | 40 | 10 | 9/17 | 6,7/8,6/11,4/15,5/22,0 | 10,2/13,0/16,8 | 10,0/12,7/16,2 | 10,2/12,9/16,1 | 6,4/8,5 | 0,13 | 8 |
| 150-300 | 50/114/280 | 66 | 30 | 13 | 7/15 | 6,5/8,3/11,1/14,9/20,7 | 10,0/12,4/15,8 | 10,1/12,8/16,7 | 10,1/12,6/16,2 | 7,3/8,8 | 0,15 | 10 |
| 300-500 | 49/114/269 | 60 | 22 | 14 | 6/13 | 6,5/8,2/10,8/14,3/19,6 | 9,5/12,1/15,0 | 10,4/13,3/17,4 | 10,4/13,1/16,8 | 8,3/9,4 | 0,17 | 13 |
| 500-800 | 50/115/272 | 51 | 17 | 16 | 5/12 | 6,3/8,0/10,4/13,6/18,5 | 9,7/11,8/14,5 | 10,4/13,2/17,2 | 10,5/13,1/16,5 | 9,2/9,7 | 0,19 | 16 |
| 800-1200 | 50/109/264 | 53 | 16 | 16 | 5/10 | 6,4/7,8/10,3/13,2/17,7 | 9,5/11,6/14,0 | 10,3/13,2/17,0 | 10,4/13,0/16,4 | 9,6/10,1 | 0,20 | 16 |
| 1200-2000 | 53/116/298 | 70 | 36 | 14 | 6/17 | 6,4/8,0/10,5/14,6/19,9 | 9,6/11,6/14,1 | 10,4/13,8/19,1 | 10,4/13,5/17,9 | 9,3/10,4 | 0,20 | 17 |

**Gebäude in geschlossenen Blöcken je Größenklasse**

|  | Grundfläche m² p10/p50/p90 | angebaut % | beidseitig angebaut % | Doppelhaus % | Zeilenlänge Häuser p50/p90 | Breite angebaut m p10/p25/p50/p75/p90 | Tiefe angebaut m p25/p50/p75 | Breite frei m p25/p50/p75 | Tiefe frei m p25/p50/p75 | Straßenmitte bis Fassade m angebaut/frei | Nebengebäude je Haus | Hinterhäuser % |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Dorf | –/–/– | – | – | – | –/– | –/–/–/–/– | –/–/– | –/–/– | –/–/– | –/– | – | – |
| Kleinstadt | 48/94/216 | 88 | 52 | 12 | 8/14 | 6,4/7,8/10,8/13,9/18,5 | 9,0/11,4/14,1 | 8,0/10,8/13,5 | 8,4/10,6/14,0 | 5,6/6,2 | 0,19 | 3 |
| Mittelstadt | 49/102/246 | 90 | 60 | 9 | 8/18 | 6,4/7,9/10,4/14,7/20,4 | 9,8/12,5/16,0 | 8,6/11,4/16,6 | 9,4/12,1/15,7 | 5,6/6,5 | 0,15 | 5 |
| Stadt | 52/124/320 | 93 | 69 | 6 | 12/28 | 6,8/8,7/11,8/16,2/22,7 | 10,5/12,8/16,3 | 9,3/13,6/20,6 | 10,0/13,2/18,6 | 6,5/7,7 | 0,12 | 6 |
| Großstadt | 60/155/339 | 95 | 78 | 4 | 18/37 | 7,8/10,3/13,4/17,3/24,1 | 11,3/13,3/16,9 | 11,0/16,3/26,7 | 11,0/14,7/21,3 | 7,5/8,8 | 0,09 | 11 |

**Anteil geschlossener Blöcke % je Klasse und Abstand**

| Klasse | 0-150 | 150-300 | 300-500 | 500-800 | 800-1200 | 1200-2000 |
| --- | --- | --- | --- | --- | --- | --- |
| Dorf | – | 0 | 0 | – | – | – |
| Kleinstadt | 47 | 0 | 0 | 0 | 0 | – |
| Mittelstadt | 83 | 33 | 9 | 4 | 0 | – |
| Stadt | 100 | 88 | 61 | 36 | 21 | 10 |
| Großstadt | 100 | 94 | 87 | 82 | 71 | 59 |

**Anteil Zeilen-Blöcke % je Klasse und Abstand**

| Klasse | 0-150 | 150-300 | 300-500 | 500-800 | 800-1200 | 1200-2000 |
| --- | --- | --- | --- | --- | --- | --- |
| Dorf | – | 50 | 28 | – | – | – |
| Kleinstadt | 33 | 44 | 40 | 36 | 50 | – |
| Mittelstadt | 12 | 33 | 44 | 45 | 50 | – |
| Stadt | 0 | 11 | 31 | 41 | 50 | 50 |
| Großstadt | 0 | 5 | 11 | 13 | 23 | 30 |

**Anteil offener Blöcke % je Klasse und Abstand**

| Klasse | 0-150 | 150-300 | 300-500 | 500-800 | 800-1200 | 1200-2000 |
| --- | --- | --- | --- | --- | --- | --- |
| Dorf | – | 50 | 72 | – | – | – |
| Kleinstadt | 12 | 29 | 47 | 60 | 17 | – |
| Mittelstadt | 0 | 12 | 28 | 42 | 50 | – |
| Stadt | 0 | 0 | 5 | 13 | 20 | 26 |
| Großstadt | 0 | 0 | 0 | 2 | 4 | 6 |

**Überbauter Anteil der gesamten Fläche % je Klasse und Abstand**

| Klasse | 0-150 | 150-300 | 300-500 | 500-800 | 800-1200 | 1200-2000 |
| --- | --- | --- | --- | --- | --- | --- |
| Dorf | 15 | 8 | 4 | 2 | – | – |
| Kleinstadt | 22 | 16 | 10 | 5 | 4 | – |
| Mittelstadt | 29 | 22 | 17 | 14 | 9 | – |
| Stadt | 44 | 36 | 26 | 19 | 17 | 14 |
| Großstadt | 49 | 46 | 38 | 30 | 26 | 23 |

**Blockfläche ohne Gebäude % je Klasse und Abstand**

| Klasse | 0-150 | 150-300 | 300-500 | 500-800 | 800-1200 | 1200-2000 |
| --- | --- | --- | --- | --- | --- | --- |
| Dorf | – | 1 | 0 | – | – | – |
| Kleinstadt | 0 | 0 | 1 | 2 | 6 | – |
| Mittelstadt | 1 | 1 | 1 | 1 | 2 | – |
| Stadt | 2 | 2 | 2 | 2 | 3 | 3 |
| Großstadt | 4 | 4 | 4 | 6 | 5 | 5 |

**Was auf Blöcken ohne Gebäude liegt (Mittel über alle Orte, % der Blockfläche des Rings)**

| Abstand | park | green | sport | cemetery | farmland | wood | water | parking | commercial | railway | allotments | brownfield | residential | square | unknown |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 0-150 | – | – | – | – | – | – | – | 9,5 | 4,7 | – | – | – | 4,4 | 5,0 | 4,0 |
| 150-300 | 8,7 | 4,8 | – | – | – | – | – | 1,6 | 2,0 | – | – | – | 2,7 | 4,1 | 4,9 |
| 300-500 | 7,2 | 3,1 | – | – | 29,1 | – | – | 0,9 | 1,2 | – | – | – | 3,5 | 3,4 | 2,8 |
| 500-800 | 2,3 | 1,9 | – | – | 23,2 | 4,5 | 5,8 | 0,6 | 0,5 | – | – | – | 2,5 | 7,0 | 2,2 |
| 800-1200 | 2,6 | 1,6 | 1,1 | – | 10,2 | 2,8 | – | 0,4 | 0,4 | 0,3 | – | 1,6 | 2,0 | 2,4 | 2,2 |
| 1200-2000 | 1,2 | 1,7 | 0,2 | – | – | 1,0 | 1,2 | 0,5 | 0,5 | 0,6 | – | 1,1 | 2,0 | 0,8 | 1,3 |

**Plätze, Kirchen, Parks je Größenklasse**

| Klasse | Platz bis 150 m % (Mittel) | Platz bis 300 m % | größter Platz im Kern m² | Plätze im Kern | Kirche: nächste m | Kirchen im Fenster | Kirchen je 1.000 Einw. | Kirche am Platz % | Rathaus m | Bahnhof vorhanden % | Bahnhof m | Friedhof m | Parks je km² | Park m² p50 | Parkanteil % | Fluss/Kanal bis 400 m % |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Dorf | 8 | 8 | – | – | 114 (53–229) | 1 | 1,22 | 48 | 242 | 3 | – | 229 | 0,0 | – | 0,4 | 18 |
| Kleinstadt | 21 | 31 | 1174 (679–1635) | 1 | 154 (88–263) | 2 | 0,49 | 20 | 137 | 23 | 473 | 410 | 0,6 | 1864 | 0,8 | 29 |
| Mittelstadt | 43 | 57 | 1978 (1310–3518) | 2 | 149 (102–282) | 5 | 0,32 | 13 | 135 | 59 | 543 | 586 | 1,3 | 3549 | 2,5 | 43 |
| Stadt | 66 | 84 | 4147 (2371–5966) | 7 | 143 (77–248) | 14 | 0,18 | 16 | 172 | 94 | 713 | 731 | 3,7 | 2708 | 8,1 | 54 |
| Großstadt | 86 | 100 | 7029 (5118–10730) | 20 | 125 (76–198) | 37 | 0,10 | 18 | 122 | 100 | 685 | 1183 | 5,6 | 2765 | 8,9 | 51 |

**Ortsrand und Dichte (nur Orte, deren Rand im Fenster liegt)**

| Klasse | Orte | bebauter Radius m | Einwohner je Hauptgebäude | Einwohner je ha |
| --- | --- | --- | --- | --- |
| Dorf | 59 | 400 (300–500) | 2,2 (1,8–3,1) | 19 (13–28) |
| Kleinstadt | 69 | 600 (500–700) | 3,1 (2,5–4,8) | 24 (18–38) |
| Mittelstadt | 11 | 800 (250–1000) | 7,9 (5,2–11,5) | 56 (41–1927) |
| Stadt | 0 | – | – | – |
| Großstadt | 0 | – | – | – |
