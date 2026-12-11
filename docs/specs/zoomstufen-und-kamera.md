# Zoomstufen und Kamera

Stand 10.12.2026. Online führend: https://claude.ai/artifact/6qGedXcK1ZmipsZ8petUwH. Diese Datei ist die Kurzfassung für das Repo; die vollen Tabellen (Materialien je Bereich, Wolken, Himmel) stehen online.

Die Kamera fährt ohne Schnitt vom ganzen Planeten bis auf 15 m an die Straße und gleitet mit WASD um die Kugel. Vorbilder: `zoom/01` bis `03`, `stadtbild/01`, `03` und `05` unter referenzen/.

## Entscheidungen (Keith, 10.12.2026, „alles wie empfohlen“)

1. Neigung: 45 Grad bis 2,5 km Abstand, 75 Grad bei 40 km, senkrecht ab 400 km. R und F kippen jederzeit flacher bis 20 Grad (Horizont wie in zoom/02 und 03).
2. Wolken auf 2.000 m. Näher als 1.500 m an der Kamera lösen sie sich auf, ihre Schatten bleiben. Taste C blendet sie aus, höchstens 40 Prozent des Bildes sind bedeckt.
3. Zoom nach außen bis 1.100 km, der Planet füllt dann 85 Prozent der Bildhöhe.
4. Die Kamera gleitet: Anfahren 0,12 s, Ausgleiten 0,25 s, auch bei Zoom und Drehen.
5. Muster (Pflaster, Plattenfugen, Ackerfurchen) nur unter 250 m, per Code in zwei Palettentönen. Keine Fototexturen.
6. Kein Dunst, nur ein schmaler Verlauf ins Himmelblau vor dem Horizont und der Atmosphärensaum aus dem All. Der Nebel ab 1,4 km entfällt.
7. Ab 3 km werden eigene Fahrzeuge und Gebäude sowie Häfen, Bahnhöfe und Flughäfen zu Symbolen fester Bildgröße; fremde Autos und Figuren verschwinden.
8. Kugelkamera in `engine/orbitcam`, Sichtweiten je Objektklasse als Crate `engine/viewrange`.

## Zoombereiche

Abstand heißt: Strecke von der Kamera zum Blickpunkt am Boden. Die Bereiche stehen in `crates/client/world-style.ron` (`globe.bands`), `camera.state` meldet den aktuellen.

| Bereich | Schlüssel | Abstand | Neigung von selbst | Vorbild |
| --- | --- | --- | --- | --- |
| Straße | `street` | 15 bis 250 m | 45 Grad | stadtbild/05-strasse-nah |
| Stadt | `city` | 250 m bis 2,5 km | 45 Grad | stadtbild/03-altstadt |
| Region | `region` | 2,5 bis 40 km | 45 auf 75 Grad | stadtbild/01, zoom/02, zoom/03 |
| Kontinent | `continent` | 40 bis 400 km | 75 auf 89 Grad | zwischen zoom/03 und zoom/01 |
| Orbit | `orbit` | 400 bis 1.100 km | 89 Grad | zoom/01-planet |

Regeln über alle Bereiche: Kein Sprung (jeder Wechsel blendet über 15 Prozent seines Abstands über). Gleiche Farbe in jeder Stufe (die gröbere Fassung hat die Farbe, die die feinere aus der Ferne ergibt). Gemessen wird zur Kamera, nicht zur Stadtmitte.

## Sichtweiten (Startwerte, Abstand zur Kamera)

| Objekt | Voll bis | Einfach bis | Danach |
| --- | --- | --- | --- |
| Figuren | 80 m Skelett, 300 m Pose | 400 m stehend | weg |
| Kleinteile, Gartenmöbel | 250 m | | weg |
| Bodendecker | 150 m | | Bodenfarbe |
| Laternen, Ampeln, Bänke, Packstationen | 600 m | | weg |
| Markierungen, Zebrastreifen, Parkbuchten | 600 m | Mittellinie 1,5 km | weg |
| Zäune, Mauern, Hecken | 400 m | Hecken, Lärmschutz 1,5 km | weg |
| Autos, Lieferwagen, Busse | 800 m | Kasten 3 km | eigene Symbol, fremde weg |
| Lkw, Züge, Schiffe, Flugzeuge | 3 km | 15 km | Symbol |
| Pakete, Ladeeinheiten (`parcels`, `units`) | 250 m | | weg |
| Container (`containers`) | 3 km | 15 km | Symbol |
| Bauteile eigener Standorte (`site_parts`) | 600 m | | im Gebäudekörper |
| Bäume | 300 m | 3 km je Kachel zusammengefasst | Wald als Fläche bis 40 km |
| Gebäude | 600 m | 2 km halbe Dreiecke, 8 km Körper mit Dach | 8 bis 40 km Blockkörper, dann Stadtfleck |
| Wahrzeichen | 2 km | 25 km | Nadel bis 150 km |
| Stadtstraßen | 2 km | Band 15 km | Hauptstraßen Linie 40 km |
| Fernstraßen, Gleise | 2 km | Band 40 km | Linie bis 400 km |
| Felder | Furchen 250 m | einfarbig 150 km | Biomfarbe |
| Wasser | Wellen 2,5 km | Facetten, Brandung 8 km | tiefes Blau, Flachwasser türkis |
| Objektschatten | 2,5 km | | Wolkenschatten, Hangschattierung |
| Stadtnamen, Grenzen | ab 15 km, Staaten ab 60 km | | bis Orbit |

Die Tabelle steht als Daten in `crates/client/world-style.ron`: `view_ranges.classes` gibt je Klasse die Abstände, an denen eine Fassung endet und die nächste beginnt (Gebäude: 600, 2.000, 8.000, 40.000), `view_ranges.fade_share` den Anteil, über den überblendet wird, `view_models` ordnet Modell-Präfixe den Klassen zu. Das Engine-Crate `engine/viewrange` macht daraus Bevys `VisibilityRange` (Überblenden mit Punktmuster): `ViewRanges::tag(klasse, Step::At(n))` für Fassung n, `Step::Whole` für das volle Objekt, solange es keine einfachere Fassung gibt (es bleibt dann bis zum letzten Abstand). Die Marke gehört auf jedes Mesh, sie vererbt sich nicht.

Heute nach Kameraabstand gezeichnet: Bäume (bis 3 km), Büsche und Felsen, Kleinteile, Blumen, Straßenmöbel als Modelle, Ampellichter, Autos und Busse (bis 3 km), Lkw und Schiffe. Noch nicht: Gebäude (bleiben, bis es ihre einfachen Fassungen gibt), Figuren (eigene Stufen in `anim.rs`), alles, was in große Netze zusammengefasst ist (Markierungen, Zäune, Gärten), und der Streukreis um die Stadtmitte (`scatter_radius_m`), der mit dem Nachladen je Kachel fällt.

Einfache Gebäudefassungen, Blockkörper, Stadtfleck, Felder, Wald und Muster baut der Thread „Städte und Landschaft“; er hängt sie an die Sichtweiten.

## Licht

Nach der Straßenvorlage stadtbild/05 (Keith, 10.12.2026): warme Sonne auf 49 Grad mit 4.000 lx, das Umgebungslicht in der Palettenfarbe `sky_lilac` mit 970, damit Schatten violett statt schwarz werden. Keine Tonkurve am Tag (`tonemapping: "none"`): Die Kurve hat Backstein und Putz grau und dunkel gemacht. Kontaktschatten im Bild (`contact_shadows`) für Hausfüße, Räder und Möbel, nur bis 600 m Kameraabstand (`contact_shadows_until_m`): Im Straßenbild kosten sie rund 6 ms je Bild (gemessen 11.12.2026, 30 statt 24 ms im Debug-Build), weiter draußen sind sie kleiner als ein Pixel. Gemessen im Straßenbild (preset street, 40 m, Mittag): heller Platz in der Sonne #E1CCC7, im Schatten #686081, Verhältnis 0,46 / 0,47 / 0,65; Vorlage #E3C9BB und #6E6284, Verhältnis 0,49 / 0,49 / 0,70. Geprüft im Bild: Stadt aus 600 m, Nacht mit Laternen, Orbit. Ein warmes Fülllicht ohne Schatten (`fill_color`, `fill_illuminance`, `fill_rise_deg`) kommt aus der Gegenrichtung der Sonne und steigt leicht an: Es steht für das Licht, das besonntes Pflaster auf Schattenwände wirft, hebt weiße Wände im Schatten von lila auf neutral und lässt den Boden unberührt; nachts ist es aus. Abnahme-Ansicht des Häuser-Threads: preset street, focus 20/20, yaw 200, pitch 32, 40 m, 12 Uhr. Entschieden (Keith, 10.12.2026): Es bleibt bei `sky_lilac`; ein graueres Umgebungslicht #CBB8CC traf das besonnte Pflaster genauer, machte die Schatten aber grau.

## Himmel

Kein Dunst über dem Land. Der Boden geht nur auf dem letzten Viertel des Wegs zum Horizont in die Himmelsfarbe über (`globe.sky.horizon_fade_from` 0,75); wie weit der Horizont liegt, ergibt sich aus der Höhe der Kamera über der Kugel, mindestens 2,5 km (`horizon_min_m`). Der Boden senkrecht unter der Kamera bleibt immer klar. Aus dem All ist derselbe Verlauf der helle Rand des Planeten; zwei dünne Schalen (`rim_shells`) zeichnen außen den Atmosphärensaum, die Sterne (`star_count`) kommen mit dem Dunkel des Alls zwischen 40 und 600 km. Code: `crates/client/src/world/sky.rs`; Zustand in `world.stats` unter `view.globe.sky` (`haze_from_m`, `horizon_m`, `space`, `rim_shells`, `stars`).

## Wolken

Kantige Wolken aus dem Mesh-Baukasten (`procgen::sky`) auf 2.000 m über der Kugel, in einem Quadrat von 40 km, das sich um den Kamerafokus wiederholt und mit dem Wind des Spiels zieht (`weather.at`). Trocken fliegen zwei Fünftel der Schicht, mit Regen mehr (`clouds.cover_by_rain`). Eine Wolke nahe der Kamera löst sich auf (`dissolve_m`, gemessen zur Wolkenmitte), ihr Schatten bleibt: Den wirft ein Zwilling, den nur die Sonne sieht. Das Gelände der Kugel nimmt Schatten an, wirft aber keine. Ab 2,5 km Kameraabstand reicht die Schattenkarte über das ganze Bild und wird grob; ab 50 bis 80 km blenden Wolken und Schatten aus. Taste C und `world.clouds {on?, cover?}` schalten die Schicht; Zustand in `world.stats` unter `clouds`. Code: `crates/client/src/world/clouds.rs`.

## Namen und Grenzen

Ab 15 km Kameraabstand tragen die Städte ihren Namen und die Staatsgrenzen liegen als helle Linien fester Bildbreite über dem Land; ab 60 km kommen die Ländernamen dazu, ab 150 km behalten nur Hauptstädte ihren Namen (`globe.marks`). Die Namen sind UI-Texte (`world.label.city_<id>`, `world.label.country_<id>` in `ui.tree`), die ihrem Ort auf der Kugel folgen; hinter dem Rand des Planeten sind sie ausgeblendet. Daten kommen aus dem Globus der Minimap (`world.globe`, `world.countries`, `world.borders`). Zustand in `world.stats` unter `view.globe.marks`. Im Bild der Fotokamera (`screenshot`) fehlen die Namen, mit `target=window` sind sie drin. Code: `crates/client/src/world/map_marks.rs`.

## Kamera

Die Kamera schaut auf einen Blickpunkt auf der Kugel; „oben“ ist die Richtung vom Planetenmittelpunkt weg. Navigiert wird wie in Planetary Annihilation.

| Eingabe | Wirkung |
| --- | --- |
| W, A, S, D, Pfeile | Blickpunkt gleitet über die Kugel, einmal ganz herum; Umschalt dreifach schnell |
| Mausrad, + und - | Zoom zum Mauszeiger |
| Linke Maustaste ziehen | greift den Boden, der Punkt folgt dem Zeiger |
| Rechte Maustaste ziehen, Q und E | Drehen |
| R und F | Neigen zwischen 20 und 89 Grad |
| N | Norden nach oben, Neigung zurück auf die Kurve |

- Tempo: 1,2 mal Abstand je Sekunde, höchstens 45 Grad der Kugel je Sekunde (`max_pan_speed_m`).
- Neigung: `camera.pitch_curve` gibt je Abstand die Neigung von selbst und die flachste erlaubte. Die gespeicherte Neigung ist die am Boden; weiter außen verschiebt sie die Kurve (`OrbitCamera::view_pitch`).
- Gleiten: `orbitcam::OrbitGlide` glättet Tasten und Mausrad; Ziehen wirkt direkt.
- Pol-Sperre: Norden bleibt oben, Blickpunkt bis 85 Grad Breite.
- Der Blickpunkt ist im Client weiter eine Karte um die geladene Stadt (Abstand und Richtung entlang der Kugel). Sie reicht um den ganzen Planeten; erst mit mehreren geladenen Städten wird er eine Richtung in doppelter Genauigkeit.

## Testschnittstelle

- `camera.state`: Blickpunkt (Szene und `lat_deg`, `lon_deg`), Drehung, Neigung gespeichert und gesehen (`view_pitch_deg`), Abstand, Zoombereich `band`, `gliding`.
- `camera.set`: wie bisher, dazu `lat_deg` und `lon_deg`; `pitch_deg` ist die gesehene Neigung. Setzt ohne Gleiten.
- `camera.input {pan, fast, turn, tilt, wheel_lines, pointer, seconds}`: fährt die Kamera wie mit Tasten, Mausrad und Zeiger in festen Schritten von 1/60 s und lässt sie ausgleiten.

- `view.lod`: je Klasse die Abstände (`steps_m`), die markierten Netze (`meshes`) und wie viele davon die Kamera gerade zeichnet (`drawn`), insgesamt, je Fassung (`steps`) und als volles Objekt ohne Fassung (`whole`); dazu `distance_m` und `band`.

## Budgets und Abnahme

60 Bilder je Sekunde in jedem Abstand auf dem M1 Pro (Stadt mit 20.000 Einwohnern), kein Bild länger als 25 ms während einer Fahrt von 1.100 km auf 15 m, höchstens 6 ms je Bild fürs Nachladen, höchstens 3 Millionen Dreiecke je Bild, höchstens 300 MB mehr Arbeitsspeicher.

1. Sechs Bilder einer Fahrt aus 60 m, 500 m, 5 km, 30 km, 200 km und 1.000 km neben ihren Vorbildern.
2. Eine Umrundung mit Taste D endet am Ausgangspunkt.
3. Zoom zum Zeiger hält den Punkt unter dem Zeiger auf 3 Pixel.
4. `view.lod` zeigt je Abstand nur erlaubte Fassungen.
5. Budgets gemessen, Bericht unter `docs/berichte/`.
6. Kein sichtbarer Sprung beim Wechsel der Detailstufen: Jede Stufe blendet über `view_ranges.fade_share` (15 Prozent ihres Abstands) in die nächste, geprüft an einer Bildfolge in Schritten von 5 Prozent Abstand über jede Grenze der Tabelle; zwischen zwei Bildern ändert sich `view.lod` je Klasse nur innerhalb des Überblendbereichs.
7. Bildrate je Zoombereich einzeln im Bericht: Straße, Stadt, Region, Kontinent, Orbit, gemessen über `perf.stats` auf ruhigem Rechner (Stand 10.12.2026: nur unter Last gemessen, 60 Bilder je Sekunde nicht erreicht, siehe `docs/berichte/zoom-sichtweiten.md`).
8. Gemeinsame Schlussabnahme mit der Sendungskette (Masterplan, Spur W3): der Hauptlauf der Verprobung als eine Kamerafahrt vom Einwohner mit Paket auf der Straße über Hafen und Schiff bis zur Haustür im anderen Staat, ohne Schnitt und in jedem Zoombereich innerhalb der Budgets.

## Umsetzung

| Schritt | Inhalt | Stand |
| --- | --- | --- |
| 1 | Kamera: Umrundung, Tempogrenze, Gleiten, Zoom zum Zeiger, Greifen, Neigungskurve, `camera.state`, `camera.input` | in main (10.12.2026); offen: Kamera 2 m über dem Gelände, Leertaste, C |
| 2 | Sichtweiten als Daten (`engine/viewrange`), `view.lod`, vorhandene Objekte nach Kameraabstand | in main (10.12.2026) für alle einzeln gesetzten Modelle; offen: zusammengefasste Netze (Markierungen, Zäune), Figuren, Gebäude |
| 3 | Himmel: Horizontverlauf statt Nebel, Atmosphärensaum, Sterne, Tag- und Nachtseite | in main (10.12.2026): Verlauf, Saum, Sterne; offen: Tag- und Nachtseite der Kugel, Sterne nachts in der Stadt |
| 4 | Wolkenschicht mit Schatten | in main (10.12.2026); offen: Wolken aus dem Orbit (ab 50 bis 80 km blenden sie aus), Sturmwolken, kühle Unterseite |
| 5 | Symbole, Ortsnamen, Grenzen (mit dem HUD) | in main (10.12.2026): Ortsnamen, Ländernamen, Grenzen; offen: Symbole für eigene Fahrzeuge und Gebäude, Häfen, Bahnhöfe, Flughäfen (kommen mit dem HUD, sobald es eigene Fahrzeuge gibt) |
