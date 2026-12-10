# Weltkugel

Stand 07.12.2026. Von Keith am 07.12.2026 freigegeben. Begründung, Algorithmus in Pseudocode und Quellen stehen im Konzept `../konzepte/weltkugel.md` ([Online-Fassung](https://claude.ai/artifact/4SN971HM3DqbKGXdE4tVGo)).

Diese Spec legt fest, wie der Planet aus dem Startwert entsteht: Maße, Kugelaufteilung, Gelände, Klima, Staaten, Städte, Fernverkehr, Darstellung und die Schnittstelle zur Stadtgenerierung.

## Festlegungen

| Thema | Festlegung |
| --- | --- |
| Größe | Echte Kugel, Radius 350 km als Wert in `content/worldgen` (Keith, 07.12.2026: Ein Flugzeug mit 100 km/h umrundet den Planeten in etwa einem Spieltag). Umfang 2.199 km, Grobzelle rund 2,1 km. Rund 32 % Land. In Städten 1 Einheit = 1 m. |
| Testplanet | Radius 25 km, 40 × 40 Grobzellen je Seite, zwei Staaten mit je zwei Städten. |
| Aufteilung | Würfelkugel mit sechs Seiten, gleichwinklige Abbildung über eine Tangenstabelle, Pole in der Mitte zweier Seiten. |
| Globale Position | Seite plus zwei ganze Zahlen mit 2²² Schritten je Kante. |
| Örtliche Koordinaten | Jede Stadt hat einen Ursprung auf dem Bauraster (`grid::GridPos` auf einer 32-m-Linie, `Land::origin`, Abfragen `city.list` Feld `grid_origin` und `world.charts`). Örtliche Punkte sind ganzzahlige Rasterdezimeter ab dem Ursprung, x nach Osten, y nach Norden: `grid.offset(origin, x_dm, y_dm)`, auf die Kugel mit `point_mm`. Gebäude, Grundstücke und Einwohner speichern Stadt plus örtlichen Punkt. Die frühere Tangentialebene gibt es nicht mehr (Bauraster nach Dyson Sphere Program, Keith 08.12.2026, `docs/konzepte/bauraster.md`). |
| Kanten | Eine Nachbarschaftstabelle für alle 12 Kanten und 8 Ecken. Rauschen wird am Punkt im Raum berechnet. |
| Grobraster | 256 × 256 Zellen je Seite mit Platte, Höhe, Temperatur, Regen, Abfluss, Biom und Staat. Einmal je Partie berechnet, nicht gespeichert. |
| Feines Gelände | Reine Funktion aus Grobraster, Rauschen, Flussbetten und Einebnungen der Städte. |
| Gelände | Platten mit eigener Drehung, Hebung an den Plattenrändern, Meeresspiegel nach Landanteil, acht Durchläufe Flusserosion. Höchste Berge 2.500 m. |
| Flüsse und Seen | Flüsse folgen dem Gefälle bis ins Meer oder in einen See und gehören zur Welt. Linienzüge mit Breite je Stützpunkt. |
| Flüsse und Ufer als Form | Flüsse, Seen und Küsten sind im Gelände ausgeformt und nicht nur Textur (Keith, 07.12.2026). Jeder Fluss hat ein eingeschnittenes Bett mit Sohle, Böschungen und eigener Wasserfläche unter der Uferkante. Breite und Tiefe folgen der Wassermenge: Bach 4 m breit und 0,5 m tief, großer Strom bis 120 m breit und 5 m tief. Daneben liegt eine Aue als flacher Streifen. Küsten und Seeufer haben je nach Neigung Strand, Flachufer mit Schilf oder Steilufer mit Kliff. Die Höhenabfrage der Welt enthält Bett und Ufer bereits, damit Straßen, Brücken und Städte daran anschließen. Die Maße stehen in content/worldgen. |
| Klima | Temperatur aus Breitengrad, Höhe und Meeresnähe. Regen aus drei Windgürteln je Halbkugel mit Regenschatten. |
| Biome | Gemäßigt, nordisch, trocken, tropisch, Gebirge aus Temperatur, Regen und Höhe. Dazu Eis als unbewohnte Fläche. |
| Staaten | Sechs Staaten mit je vier Städten auf zwei oder drei Kontinenten. Jeder Staat hat ein Leitbiom und darf Zonen anderer Biome enthalten. Leitbiom ist das Biom, in dem die Hauptstadt steht und das ihr Umland prägt (mindestens ein Viertel der bebaubaren Fläche im Umkreis von 60 km, mindestens 800 km²). Ein Staat wächst zuerst in sein Leitbiom und umfasst höchstens 40.000 km² bebaubare Fläche, weil die Klimagürtel nur rund 150 km breit sind. Grenzen an Kämmen, großen Flüssen und Küsten. Land ohne Staat ist Wildnis. |
| Städte | Hauptstädte mindestens 200 km auseinander, weitere Städte 70 bis 160 km von vorhandenen. Einwohner nach Rang, Summe je Staat gleich. |
| Rohstoffe als Standortfaktoren | Aus Geologie und Klima. Jede Ressource kommt in mindestens einem Staat vor, keine in allen. Rohstoffe sind nur Standortfaktoren: Sie bestimmen, welche Industrie wo sitzt und welche Sendungen sie verschickt. Rohstoffe werden nie als Fracht bewegt. Sendungen sind ausschließlich Pakete und Briefe. Container sind nur ein Hilfsmittel, um Pakete gebündelt effizienter zu transportieren (Keith, 07.12.2026). |
| Fernverkehr | Straßen und Gleise per Wegsuche über Steigung, Brücken und vorhandene Trassen. Seewege über tiefes Wasser. Flüge auf Großkreisen. Nur der LKW verzollt am Grenzübergang der Straße (ein bis drei feste Übergänge je Landgrenze). Bahn, Schiff und Flugzeug verzollen am Ziel: im Zielbahnhof, Hafen oder Flughafen (Keith, 07.12.2026, Staatenkonzept Frage 7). Auf allen Achsen reisen nur Pakete und Briefe, im Fernverkehr gebündelt in Containern. |
| Tempi | Flugzeug 100, Zug 80, LKW und Postwagen 70, Schiffe 20 bis 30 km/h als Werte in `content/vehicles`. Das Flugzeug ist immer das schnellste Verkehrsmittel. |
| Tageszeit | Jede Stadt lebt nach ihrer Ortszeit, die Weltzeit dient der Buchhaltung (`docs/specs/ortszeit.md`). |
| Darstellung | Vierbaum je Würfelseite, fünf Zoomstufen (Orbit, Kontinent, Region, Stadt, Straße), Rechnen relativ zur Kamera. |
| Spielstand | Die Welt kommt aus dem Startwert: Der Spielstand speichert Startwert, Versuch des Generators und Prüfsumme des Planeten (Format 7), der Planet wird beim Laden aus genau diesem Versuch neu erzeugt und bei abweichender Prüfsumme abgelehnt. Der Stadtplan (Straßen, Blöcke, Grundstücke) liegt dagegen im Spielstand, ebenso Staaten, Flüsse der Stadtkarten und Häfen. |
| Feines Gelände | Je Stadt eine ebene Karte um die Stadtmitte (`engine/planet/src/fine.rs`). Küste, Seen und Flüsse sind Form: Flussbett mit eigener Wasserfläche, Böschung und Uferkante, Seen mit ebener Fläche, Strand oder Steilufer je nach Höhe des Lands. Die Wasserfläche eines Flusses fällt flussabwärts nie an. Werte in `content/worldgen` unter `terrain.fine`. |
| Koordinaten im Spiel | Alles liegt in einem Raum auf der Kugel und misst im Kugelraster (`docs/konzepte/bauraster.md`, `docs/konzepte/alles-auf-der-kugel.md`); Abfragen `world.charts`, `world.locate`, `world.tile`. |
| Abfragen | `world.globe` liefert den Planeten grob (je Würfelseite Textzeilen mit einem Buchstaben je Biom, Höhen, Städte mit Richtung in Millionsteln, Staaten). `terrain.sample` und `terrain.patch` liefern zusätzlich `water_dm`, die Höhe der Wasserfläche über dem Punkt. |
| Staaten auf der Karte | Nach dem Konzept Staaten, Grenzen und Verkehrsnetze (`docs/konzepte/staaten-und-verkehrsnetze.md`, Stufe 1). Das Gebiet eines Staats ist je Landmasse ein Stück, kleinere Stücke werden Wildnis. Jede Stadt liegt mindestens 10 km (`border_clearance_m`) von der Grenze zu einem anderen Staat. Jeder Staat hat ein Kürzel aus drei Buchstaben, einen Farbindex aus dem Startwert, eine Hauptstadt und die Liste seiner Nachbarn mit Landgrenze. |
| Grenzlinien | Kanten zwischen Grobzellen verschiedener Besitzer, zu Linien verkettet, zweimal geglättet und in Abschnitte nach Art geteilt: Fluss, Kamm, offenes Land, Küste, Rand zur Wildnis. Eine Linie ist geschlossen oder endet an einer Gabelung oder an der Küste. Für ferne Ansichten gibt es Stufen, die jeweils jeden zweiten Punkt behalten. Maßgeblich für die Zugehörigkeit bleibt die Zelle; die geglättete Linie weicht bis etwa 1 km ab. Noch nicht umgesetzt: Die Linie übernimmt nicht den genauen Flusslauf oder die Kammlinie des feinen Geländes. |
| Postbezirke | Jede Zelle eines Staats gehört zum Bezirk der Stadt, die über das Netz am schnellsten erreicht wird (Straße dreimal so schnell wie Gelände). Die Ziffer ist der Rang der Stadt im Staat, die Hauptstadt hat die 1. |
| Abfragen zu Staaten | `world.countries` (Kürzel, Farbindex, Hauptstadt, Nachbarn, Landmassen, Fläche, Einwohner, Städte mit Bezirksziffer), `world.borders` (Linien mit Abschnitten und Punkten in Millionsteln, `level` 0 bis 4, `coast`, `country`), `world.globe` mit `layer` (`biome`, `country`, `district`). |
| Grenzübergänge | Stufe 2 des Konzepts Staaten. Je Staatenpaar mit Landgrenze ein Übergang je 120 km Grenze (`crossing_per_border_m`), mindestens einer, höchstens drei (`crossings_max`), mindestens 60 km auseinander (`crossing_spacing_m`). Es gewinnt die Grenzkante mit dem kürzesten Weg zu den nächsten Städten beider Seiten; Höhe und Stufen zählen wie Umweg. Die Wegsuche der Fernstraßen wechselt den Staat nur an diesen Kanten, eine grüne Grenze gibt es nicht. Jeder Übergang bekommt eine Zufahrt zur nächsten Stadt jeder Seite (`World::approaches`). Führt eine Straße von einem Staat durch Wildnis in einen anderen, steht je ein Kontrollpunkt dort, wo sie den einen Staat verlässt und den anderen betritt (`Crossing::wild`). Die Übergänge gehen in die Prüfsumme der Welt ein. |
| Fernnetz | `planet::network::Network` folgt allein aus der Welt, wird bei der ersten Abfrage gebaut (rund 0,3 s) und nie gespeichert. Knoten: Stadt (mit Bahnhof und Hafen), Kreuzung, Übergang, Flughafen. Kanten: Straße, Bahn, See, Luft, jeweils mit Länge, Linienzug und den Staaten am Weg. **Straße:** die Fernstraßen der Welt als Graph, Schnellstraße auf dem Weg Hauptstadt zur größten weiteren Stadt und zur Hauptstadt jedes Landnachbarn. **Bahn:** je Staat eine Stammstrecke von der Hauptstadt zur größten Hafenstadt, über jede Stadt mit höchstens 30 % Umweg, höchstens 2,5 % Steigung, über die Grenze nur an einem Straßenübergang; Stichstrecken, bis der Staat drei Bahnhöfe hat; je Landgrenze eine Verbindung zwischen den nächsten Bahnhöfen. **Flughäfen:** jede Hauptstadt, 5 bis 10 km außerhalb auf dem flachsten Platz, höchstens zwei je Staat und nur an großen Städten (Keith, 08.12.2026): Den zweiten bekommt die größte weitere Stadt, wenn der Staat mindestens drei Städte hat (`second_airport_min_towns`) und sie über die Straße mehr als 150 km von der Hauptstadt entfernt oder gar nicht erreichbar ist; das ergibt 6 bis 10 Flughäfen je Planet; Flüge zwischen allen Flughäfen auf dem Großkreis. **Seewege:** zwischen allen Häfen über offenes Meer; befahrene Zellen kosten 60 %, Zellen am Ufer 150 %, so bündeln sich die Linien. Alle Werte stehen je Planet unter `network` in `content/worldgen`. |
| Zusagen des Netzes | Geprüft beim Aufbau und in `world.network` gemeldet (`promises`): Städte einer Landmasse sind über Straße verbunden; jede Stadt erreicht ihre Hauptstadt über Straße oder See; jede Landmasse mit Stadt und jeder Staat hat einen Hafen; jeder Staat hat einen Flughafen und drei Bahnhöfe (ein Staat ohne Landnachbarn darf weniger haben); jede Landgrenze hat einen Übergang mit Straße; jedes Städtepaar hat eine Route. Gemessen am 08.12.2026: 30 von 30 Startwerten halten alle Zusagen. Eine Welt wird deswegen noch nicht verworfen, der Lasttest bricht aber bei einem Verstoß ab. Noch nicht geprüft: keine Fernstraße durch ein Baufenster (braucht den Bauplatz der Stadt). |
| Routen und Zoll | `Network::route` sucht den schnellsten Weg zwischen zwei Städten: ohne Verkehrsart über alles, `road` nur Straße, `rail`, `sea` und `air` mit dieser Art als Hauptlauf und Straßen als Zubringer. Fahrzeit aus den Tempi 70, 80, 25 und 100 km/h, ohne Umschlag und Zoll. Jeder Staatswechsel wird mit dem Knoten gemeldet, an dem kontrolliert wird: auf der Straße der Übergang, sonst Bahnhof, Hafen oder Flughafen am Ende des Abschnitts. Zoll fällt einmal an, beim Eintritt in den Zielstaat; alles davor ist Durchfahrt. |
| Abfragen zum Netz | `world.network` (Knoten, Kanten, Zusagen; Filter `mode`, `country`, `points`), `world.route` (`from`, `to`, `mode`: Länge, Minuten, Umstiege, Abschnitte, Grenzen, `customs_at`), `world.facilities` (Häfen, Bahnhöfe, Flughäfen, Übergänge, Bahnübergänge; Filter `kind`). |
| Ländliche Erzeuger und Dörfer | Liegen auf der Kugel im Kulturland um die Städte (`docs/specs/weltbild.md`), gebaut mit dem Bauabschnitt Wirtschaft. Sie gehören zur Welt. |

## Gültigkeit einer Welt

Eine Welt wird nur angenommen, wenn alle Bedingungen erfüllt sind. Sonst erzeugt der Generator mit demselben Startwert und dem nächsten Versuchszähler neu.

- Zwei oder drei Kontinente tragen Staaten.
- Mindestens zwei Staaten teilen eine Landgrenze, mindestens ein Staat ist nur über See und Luft erreichbar.
- Jedes der fünf bewohnbaren Biome ist Leitbiom mindestens eines Staates. Fehlt eines, wird die Welt nicht verworfen: Ein Staat, dessen Leitbiom ein zweiter Staat auch hat, übernimmt das fehlende Biom. Es gewinnt der Staat mit dem meisten bebaubaren Land dieses Bioms, dann mit dem meisten Land dieses Bioms, sonst der, dessen Hauptstadt dem Biom am nächsten liegt (Keith, 08.12.2026).
- Jeder Staat hat mindestens einen Hafen, mindestens zwei Ressourcen und eine passende Industrie.
- Jede Ressource kommt in mindestens einem Staat vor, keine in allen.
- Besiedelbares Land und Einwohner der Staaten weichen höchstens 15 % voneinander ab.

## Schnittstelle zur Stadtgenerierung

Abgestimmt mit dem [Konzept der Stadtgenerierung](https://claude.ai/artifact/NXBqaXJKqx4BXcBRbqEhW9). Der Stadtgenerator sieht nie die Kugel.

- Koordinaten sind ganzzahlige Rasterdezimeter ab dem Ursprung der Stadt. Die Umrechnung auf die Kugel ist eine Funktion des Baurasters (`engine/planet/src/chart.rs`: `Chart::grid_pos`, `on_sphere`, `project`).
- Die Karte hat 4 bis 8 km Radius. Gerechnet wird im Baufenster, dessen Radius aus der Ziel-Einwohnerzahl folgt. Die Formel steht in `content/worldgen`.
- Wächst die Stadt, fordert sie einen Erweiterungsring von 250 m an.

| Richtung | Angaben |
| --- | --- |
| Welt an Stadt | Stammdaten mit Ziel-Einwohnerzahl und eigenem Zufallsstrom; Anker, Nordrichtung, Radius von Karte und Baufenster; Höhenraster mit 16 m im Baufenster und Punktabfrage für Höhe, Bodentyp und Neigung; Küste, Flüsse und Seen als Linienzüge; Zufahrten der Fernstraßen am Rand des Baufensters mit Richtung, Klasse und Zielstadt; Gleis als Linienzug; Uferabschnitt für den Hafen; Biom, Temperatur, Regen, Windrichtung |
| Stadt an Welt | Straßen und Grundstücke; Marktpunkt (bis 300 m von der Stadtkoordinate); Anschlusspunkte der Zufahrten und des Hafens; Bahnhofsblock mit Anschlusspunkt; Umriss der Stadtfläche samt Umlandgürtel; eingeebnete Flächen als Vielecke mit Zielhöhe |

Zusagen der Welt:

- Die bebaubare Fläche im Baufenster ist mindestens das 1,6-Fache des Bedarfs (Neigung bis 25 %, trocken, mit Uferabstand).
- Das Gleis hat im Abstand von 400 bis 900 m zur Stadtkoordinate ein gerades, flaches Stück von mindestens 300 m.
- Zufahrten lassen sich nach außen fortsetzen.

Zusagen der Stadt:

- Sie hängt nur von ihrem Bauplatz und den Inhalten ab und ändert kein Gelände außerhalb ihrer Karte.
- Ihre Hauptstraßen laufen zu den Zufahrten.

## Städte auf dem Bauraster

Stand 09.12.2026, Teil der Umstellung nach `docs/konzepte/bauraster-umstellung.md`.

- **Lage:** Der Generator legt keine Stadtmitte näher als `seam_clearance_m` an eine Naht des Baurasters oder an die Eiskappe (`content/worldgen/default.ron`, je Planet: Standard 3.000 m, Testplanet 900 m). Der Ursprung ist die Stadtmitte, auf die nächste 32-m-Linie gesetzt (`planet::generate::City::origin`).
- **Ein Band je Stadt:** Die Stadt selbst liegt im Band ihres Ursprungs. Das Gelände um die Stadt (16 × 16 km) darf über Nähte reichen: Dort laufen die Spalten des Ursprungsbands auf demselben Meridian weiter, das Gelände bleibt ein zusammenhängendes Blatt. Gebaut wird jenseits einer Naht nicht (`PlanetGrid::check_rect`).
- **Maße:** Nach Norden ist ein örtlicher Dezimeter überall ein Dezimeter. Nach Osten weicht er im Band um höchstens 5 % ab (`row_factor_ppm`), wie jede Zelle des Rasters.
- **Schnittstelle für alle Threads:** `Land::origin(face)`, `Land::seam_rows(face)` (Zeilen bis zur Naht südlich und nördlich), `Land::grid`.
- **Abfragen:** `world.charts` nennt je Stadt Ursprung, Band, Zeile, Spalte, Zeilen bis zu den Nähten, Breite und Länge, Zeitzone, Punkt im Raum und den Fußabdruck (örtlich und als Rasterpunkte). `world.locate` rechnet einen örtlichen Punkt auf die Kugel (`grid`, `point_mm`, `surface_mm`) und einen Punkt im Raum (`point_mm`) zurück auf die Stadt, zu der er gehört. `world.tile` liefert das Gelände der Kugel als Kacheln der Würfelseiten in 15 Detailstufen.
- **Übergang zum Umland:** Außerhalb des Stadtgeländes gilt das Gelände der Kugel (`planet::globe`), über `globe_blend_m` (2.000 m) wird überblendet. Flüsse sind dort noch nicht eingeschnitten, das folgt mit dem Land zwischen den Städten.
- **Zeitzonen:** aus den 24 Meridianen des Rasters, siehe `ortszeit.md`.
- **Wächter:** `towns_stand_between_the_seams_on_the_large_grid`, `project_undoes_on_sphere` (planet), `cities_lie_on_the_grid_and_points_go_to_the_globe_and_back`, `globe_tiles_join_each_other_and_the_ground_of_the_cities` (`crates/sim/tests/terrain.rs`).

## Abnahme

- Gleicher Startwert, gleicher Generatorstand und gleiche Inhalte ergeben auf macOS, Linux und Windows dieselbe Prüfsumme, nachgewiesen für zehn Startwerte.
- Die Nachbarschaft ist für alle Randzellen symmetrisch. Der Höhenunterschied zwischen Nachbarzellen ist über Kanten hinweg nicht größer als im Inneren der Seiten.
- Jede angenommene Welt erfüllt die Gültigkeitsbedingungen. Die Abfrage der Weltübersicht zeigt Radius, Landanteil, Staaten und das Ergebnis jeder Bedingung.
- Selbstprüfungen: Jeder Fluss endet im Meer oder in einem See. Die Wasserfläche eines Flusses liegt überall unter beiden Uferkanten und fällt flussabwärts nie an. Jede Stadt liegt auf Land mit zulässiger Neigung. Jeder Staat hat einen Hafen. Alle Städte eines Kontinents sind über Straßen verbunden.
- Leistung: Ein Versuch des Standardplaneten unter 1 s auf einem Kern, neues Spiel im Lasttest unter 2 s, Planet suchen und Planet beim Laden je unter 1 s für jeden Startwert der festen Liste, Testplanet unter 50 ms, Grobraster unter 8 MB, Geländeabfrage unter 200 ns. Die Tickdauer der Simulation ändert sich nicht.
- Darstellung: Screenshots der fünf Zoomstufen, keine sichtbare Naht an Würfelkanten, 60 Bilder pro Sekunde mit einer Stadt im Lasttest.

## Baureihenfolge

1. Prototyp des Grobrasters mit zehn Kartenbildern.
2. Kugelkoordinaten und lokale Karte.
3. Gelände aus Grobraster und Flüssen der Welt.
4. Staaten, Städte und Ressourcen samt Schnittstelle zur Stadt.
5. Fernverkehrsnetz mit Häfen, Flughäfen und Grenzübergängen.
6. Darstellung mit Vierbaum, Kamera und Zoomstufen.
7. Wetter auf der Kugel.
