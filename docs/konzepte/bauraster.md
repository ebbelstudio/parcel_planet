# Konzept Bauraster für den Planeten

Stand 08.12.2026. Online führend: https://claude.ai/artifact/JwffGtZR57CD1VFeDFCXpU

**Entscheidung (Keith, 08.12.2026):** „okay dann mache es bitte so“, nach dem Vergleich mit Manor Lords (freie Straßenkurven, Grundstücke automatisch senkrecht zur Straße, Breite aus der Front, Haus mit Front zur Straße). Alle acht Fragen gelten nach den Empfehlungen.

## Kurzfassung

Ein einheitliches Maß für den ganzen Planeten, aber kein einziges Gitter über die Kugel. Grundmodul 2 m, darunter 1 m fein, darüber 8 m grob. Jede Stadt und jedes Baufeld rechnet auf seiner eigenen flachen Karte (`crates/planet/src/chart.rs`).

- Das Raster folgt der Straße: Straßenachsen bleiben frei, gekrümmt und dem Gelände folgend. Gerastert werden Fluchtlinie, Grundstücksbreiten entlang der Straße, Tiefen quer dazu und Hausmaße.
- Maßkette als Zweierreihe: 0,125 m Paket, 0,5 m Fahrzeug-Innenraum, 1 m Sortierzentrum, 2 m Grundmodul, 8 m Terminalplatz.
- Werte in `content/worldgen/default.ron` unter `build_grid`.

## Warum lokale Karten statt eines Kugelrasters

Auf der Würfelkugel (350 km Radius, 4.096 Zellen je Kante) ist eine Zelle in der Seitenmitte 134 × 134 m, am Rand 134 × 95 m, an den Würfelecken eine Raute mit 120°. Eine flache Karte je Stadt verzerrt kaum:

| Abstand von der Kartenmitte | Maßstabsfehler | ein 2-m-Modul wird |
| --- | --- | --- |
| 5 km | 0,02 % | 2,0004 m |
| 10 km | 0,08 % | 2,0016 m |
| 20 km | 0,33 % | 2,007 m |
| 100 km | 8,6 % | 2,17 m |

Verworfen: ein Raster je Würfelseite (Zellen schwanken um 30 %), Sechseck- oder Geodätenraster (keine rechten Winkel), eine Karte je Staat (zu viel Fehler). Die Würfelkugel bleibt Adresse und Ladekachel.

## Maße im Modul

| Maß | gemessen (`docs/berichte/stadtmuster-ganze-staedte.md`) | im Modul |
| --- | --- | --- |
| Zeilenhaus, Grundstück | 13 × 29 m | 12 oder 14 × 28 oder 30 m |
| Freistehend, Grundstück | 20–25 × 31–38 m | 20, 22, 24 × 32 bis 38 m |
| Hausfront ab Straßenachse | Kern 6–9 m, außen 9–13 m | Kern 6 oder 8 m, außen 10 oder 12 m |
| Lücke zwischen Häusern | 8–9 m | 8 m |
| Straßenraum Wohnweg / Straße / Hauptstraße | 9 / 16 / 18 m | 10 / 16 / 18 m |

Straßenraum = Grundstücksgrenze zu Grundstücksgrenze. Fahrbahn, Parkstreifen und Gehweg darin bleiben frei in Dezimetern (Wohnweg: Fahrbahn 9 m, je 0,5 m Rand). Höhen gehören nicht zum Bauraster.

## Raster folgt der Straße

1. Stationierung: Entlang der Achse wird gezählt, Grundstücksgrenzen an ganzen 2-m-Stationen, senkrecht zur Achse.
2. Fluchtlinie parallel zur Achse im Abstand ganzer Module, Hausfront darauf.
3. Tiefe quer zur Straße in ganzen Modulen; Hinterhof = Grundstückstiefe minus Haustiefe.
4. Der unregelmäßige Rest im Blockinneren wird Hof, Garten, Schuppen oder Hinterhaus.
5. In Kurven werden Grundstücke außen hinten breiter, innen schmaler; die Front bleibt im Modul.
6. Kreuzungen und Einmündungen rasten unsichtbar auf 1 m der Stadtkarte ein.

Vor und nach der Umstellung wird mit `tools/city-samples/measure-generator.sh` gemessen.

## Spieler

- Eigenes Grundstück: flaches, rechtwinkliges Raster an der längsten Straßenfront, gebaut im 1-m-Raster, 2-m-Linien kräftiger. Zusammengelegte Grundstücke richten sich nach der längsten Front des Ganzen.
- Terminals bleiben 8 × 8 m je Platz.
- Sichtbar nur im Baumodus als Overlay.
- Meshy-Gebäude: Grundfläche auf ganze Module aufrunden, Modell mittig; bei mehr als 1 m Rand neu erzeugen.
- Baufelder außerhalb von Städten bekommen eine eigene flache Karte wie eine Stadt.

## Stufen

| Stufe | Inhalt | Bereich |
| --- | --- | --- |
| 1 | Maßkette in `content/worldgen`, Wächter `crates/guards/tests/build_grid.rs` | Bauraster |
| 2 | Stationierung und Fluchtlinie beim Grundstückszuschnitt, Kerntiefen ins Modul | Stadtgenerierung |
| 3 | Straßenraum 10/16/18 m, Knoten auf 1 m | Stadtmuster |
| 4 | Karte je Baufeld außerhalb von Städten | Weltkugel |
| 5 | Raster-Overlay im Baumodus, Meshy-Grundflächen aufrunden | Spielwelt darstellen, 3D-Assets |
