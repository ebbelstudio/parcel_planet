# Stadtgenerierung

Stand 07.12.2026. Freigegeben von Keith am 07.12.2026. Ausführliches Konzept mit Pseudocode, Begründung und Quellen: `../konzepte/stadtgenerierung.md` (Quelle: https://claude.ai/artifact/NXBqaXJKqx4BXcBRbqEhW9). Diese Spec ist der Arbeitsauftrag daraus.

## Ziel

Städte sehen europäisch gewachsen aus, obwohl alles dem verdeckten Bauraster in den Richtungen 0, 90 und 45 Grad folgt: Jedes Viertel hat seine eigene Richtung, Ecken sind Bögen, der Umriss ist nicht rund. Wie die Stadt aussieht, legt `docs/specs/weltbild.md` fest; der neue Stadtplan entsteht zuerst als 2D-Plan zur Abnahme (Thread Städte und Landschaft), danach wird diese Spec nachgezogen. Häuser stehen im Kern Wand an Wand um geschlossene Blöcke, am Rand in Zeilen mit kleinem Garten, in der Vorstadt frei auf Grundstücken mit Garten. Jedes Haus steht auf einem Grundstück.

## Feste Regeln

- Der Block ist die Grundeinheit. Erst das Netz, dann die Blöcke, dann die Parzellen am Blockrand. Parzellen werden nie einzeln an Straßen gestempelt.
- Der Generator ist ein Modul der Simulation unter `engine/townkit/src/town/` und ersetzt `crates/sim/src/streets.rs`. procgen und Client rechnen nie selbst am Plan.
- Nur Ganzzahlen in Dezimetern, Winkel über die Tabelle in `crates/sim/src/trig.rs`, Zufall nur aus dem Stadtstrom des Startwerts. Gleicher Startwert und gleiche Daten ergeben denselben Plan auf jedem Rechner.
- Ein Durchlauf ohne Neuwürfeln: Die Welt sagt genug Bauland zu, die Stadt passt sich an.
- Alle Maße, Abstände, Schwellen und Anteile stehen in `content/worldgen/`, nichts davon im Code.
- Der Plan einer Stadt steht mit Generator-Version im Spielstand und wird beim Laden nicht neu berechnet.

## Ablauf

| Schritt | Ergebnis |
| --- | --- |
| 1 Standortkarte | Raster von 16 m im Baufenster: Höhe, Neigung, Wasser, Abstand zum Ufer, Baubarkeit |
| 2 Typ und Anker | Größenklasse (Dorf, Kleinstadt, Stadt) und Lagemerkmale (Fluss, Hafen, Hang); Markt auf flachem, trockenem Grund, höchstens 300 m von der Stadtkoordinate |
| 3 Gerüst | Hauptstraßen als billigste Wege vom Markt zu den Zufahrten (Kosten aus Steigung, Kurven, Brücken, Rabatt auf vorhandene Straßen), Uferstraße, Ring ab 6.000 Einwohnern |
| 4 Richtungsfeld | Hauptrichtung je Ort aus Hauptstraßen, Ufer, Höhenlinien, Platz und Ring |
| 5 Nebennetz | Stromlinien im Richtungsfeld in Blockabständen; Einmündungen statt Kreuzungen, Stummel entfernt, Knoten mindestens 24 m auseinander, Winkel mindestens 60 Grad |
| 6 Blöcke | Flächen des Netzes, eingestuft als Wohnblock, Markt, Plätzchen, Park, Gewerbe, Sonder, Wasser; zu große Blöcke geteilt |
| 7 Parzellen | Umlauf am Blockrand: Eckparzellen zuerst, dann Breiten 6, 8 und 10 m ohne Rest; in der Kurve auf der Sehne, Keile bis 1,5 m schließt die Füllwand |
| 8 Belegung | Gebäudeform und Modell je Zone, Lagewert und Straße |
| 9 Wachstum | Rang je Parzelle und Straße, Zustände geplant, Baustelle, gebaut, Verfall; Erweiterungsring bei 85 % Bebauung |

Zonen folgen dem Lagewert (Weg zum Markt über das Netz, Hauptstraßen und Ufer zählen kürzer), nicht Kreisen: Kern, Rand, Vorstadt. Geplante, unbebaute Blöcke erscheinen als Felder mit Feldwegen und bilden den Übergang ins Umland.

## Nacharbeit nach Keiths Rückmeldung (07.12.2026)

- Grundstücke sind Vierecke entlang der Straße (`outline`: Front Anfang, Front Ende, hinten Ende, hinten Anfang). Die Seiten stehen senkrecht zur Straße, Nachbarn teilen sie, hinten liegt die Grenze in der Mitte zwischen zwei Straßen. Die Hausfläche wird aus der wirklichen Form berechnet, das Haus steht immer im Grundstück. (Test: `cities_get_streets_blocks_plots_and_houses`)
- Blöcke, die tiefer sind als zwei Grundstücksreihen, werden entlang des Richtungsfelds geteilt, im Kern auch mit Gassen. (nur Absprache)
- Dichte Kerne mit Reihen Wand an Wand ab `centre.min_population` (1200).
- `built` eines Segments: Hauptstraße, Haus am Abschnitt oder kürzester Weg von dort zur Mitte (`mark_built`). Mehr als die Hälfte der gebauten Nebenstraßen trägt Häuser. (Test: derselbe)
- Jedes Grundstück hat `yard`: `garden`, `garage`, `parking` oder `paved`, Anteile je Stil in `yard_permille`. Der Client zeichnet danach Garten, Garage oder Stellplätze. (Test: derselbe)
- Messung: Welterzeugung 100.000 Einwohner, 20 Städte: 493 ms (erster Generator 266 ms), Spielstand 3,0 MB (vorher 1,9 MB). Einzelheiten in `docs/berichte/lasttest-100k.md`.
- Das Straßennetz jeder Stadt ist ein Stück, das gebaute Netz ebenfalls. Ortsteile ohne Verbindung zur Mitte entfallen. (Test: `cities_get_streets_blocks_plots_and_houses`)
- Offene Entscheidung: Das Konzept speichert den Stadtplan im Spielstand (Frage 9 der Freigabe), das Weltkugel-Konzept speichert nur Startwert, Generatorstand und Prüfsumme und erzeugt neu. Bis Keith entscheidet, bleibt der Plan im Spielstand.
- Läden und Werkstätten stehen mit in den Zeilen des Kerns: an Hauptstraßen und rund um den Markt zuerst, sonst dort, wo kein Wohnhaus mehr passt. Eckgrundstücke sind Rechtecke an der Front und tragen Eckhäuser. (Test: derselbe)
- Keine Leerstellen in Blöcken (Keith, 07.12.2026: „es gibt noch viele Leerstellen in den Städten, vor allem in geschlossenen Blöcken“). Das Land eines bebauten Blocks gehört seinen Grundstücken:
  - Nach dem Schneiden wachsen die Grundstücke reihum in Schritten von 3 m nach hinten, bis sie an Nachbarn, eine Straße oder Wasser stoßen, höchstens bis `reach_m` (Kern 45 m, außen 80 m). Rücken an Rücken treffen sie sich in der Blockmitte. Das Haus bleibt, wo es steht, der Garten oder Hof wird größer.
  - Passt an der Straße kein Grundstück mit voller Tiefe, wird eines mit Mindesttiefe versucht. Passt auch das nicht, bekommt das Grundstück davor oder dahinter den Streifen.
  - Ecken zwischen 50 und 130 Grad bekommen im Kern ein Eckgrundstück mit zwei Fronten, die Zeilen beider Straßen schließen daran an.
  - Messung über zwölf Städte: Blockmitte zu 85 bis 92 Prozent von Grundstücken belegt (vorher rund 70), Streifen an der Straße zu 79 bis 86 Prozent (vorher rund 66). Der Rest sind kleine Keile an schiefen Ecken, sie bleiben Grund des Blocks. (Test: `built_blocks_are_full_of_plots`)
  - Welterzeugung 100.000 Einwohner: 467 ms.
- Dichte und runde Straßen (Keith, 07.12.2026: „die Straßen sind noch ziemlich eckig und die Städte sind immer noch nicht dicht bebaut, außerdem kann in einer Innenstadt auch mal ein Stadthaus mit ganz wenig oder keinem Grundstück stehen“):
  - (Entfallen mit dem Rasternetz, 09.12.2026: Straßen knicken nur rechtwinklig, den Bogen zeichnet die Darstellung.) Knicke der Straßen wurden zu Bögen gerundet: zwischen zwei Segmenten einer Straße liegen höchstens etwa 6 Grad, harte Winkel gibt es nur noch an Kreuzungen. Grundstücke und Häuser folgen dem Bogen. Die Fahrbahn zeichnet der Client als gleichmäßig versetzte Linie, damit sie in der Kurve gleich breit bleibt. (Test: `bends_become_arcs_that_turn_gently_and_keep_their_ends`)
  - Grundstücke außen sind so breit wie die Gebäude, die die Stadt braucht (`Site.fronts_m`: Hausbreite plus Seitenabstand plus 2 m), 24 m tief statt 30, Vorgarten 2 bis 4 m. Fläche je Gebäude 720 statt 900 m², Reserve 5 statt 20 Prozent.
  - Der Kern wächst nicht mit, wenn eine Stadt größer neu ausgelegt wird (`Site.core_radius_m`), sonst hätte er mehr Reihenplätze als die Stadt Wohnhäuser hat. Einen Kern gibt es ab 400 Einwohnern, er reicht bis 45 Prozent des Radius.
  - Stadthäuser: Ein Viertel der Reihengrundstücke im Kern ist nur so tief wie das Haus (`townhouse_permille`), ohne Hof. Das Land dahinter nehmen die Nachbarn von der anderen Straße.
  - Messung über zwölf Städte: 12 bis 17 m gebaute Straße je Gebäude, 2 bis 7 Prozent leere Grundstücke unter den inneren neun Zehnteln der Stadt (vorher bis 37 Prozent). (Test: `cities_get_streets_blocks_plots_and_houses`, Hilfsfunktion `density`)
  - Welterzeugung 100.000 Einwohner: 390 ms, weil 19 von 20 Städten jetzt im ersten Anlauf passen.
  - Geplant: Häuserzeilen per Code in `crates/procgen` (durchgehende Fassaden entlang der Straße), Modelle nur noch für Wahrzeichen.
- Offen aus dieser Stufe: Ring nur wo das Gelände ihn trägt, weniger offene Zeilenenden im Kern (heute 35 bis 70 je 100 Reihenhäuser).

### Markt, Hofzufahrt und bebaute Straßen (Keith, 07.12.2026 abends)

- **Markt:** Jede Hauptstraße verlässt den Markt an einer Ecke in Verlängerung einer Marktseite und läuft `centre.exit_m` weit gerade. Keine zwei Hauptstraßen nehmen denselben Ausgang. So treffen sich am Markt keine Straßen im spitzen Winkel. Die Marktseiten werden vor allen anderen Straßen mit Grundstücken besetzt, Rathaus und Kirche in der Mitte einer Seite. (Test: `cities_get_streets_blocks_plots_and_houses`)
- **Zufahrt:** Garage oder Stellplätze im Hof gibt es nur mit Weg zur Straße. `city.plots` meldet `access`: `drive` (Fahrweg neben dem freistehenden Haus, mindestens `drive_m` breit), `passage` (Durchfahrt durch das Reihenhaus, ab `passage_house_m` Hausbreite) oder `none`. Ohne möglichen Weg wird der Hof gepflastert oder Garten. (Test: `cities_get_streets_blocks_plots_and_houses`)
- **Läden in der Zeile:** Ein Laden oder Betrieb steht nur dann in einer Häuserzeile, wenn er das Grundstück in der Breite füllt. Kein Kiosk allein auf dem Grund eines Stadthauses.
- **Bebaute Straßen:** Eine Straße gilt von Kreuzung zu Kreuzung als gebaut, nicht nur bis zum letzten Haus. Das beseitigt Stummel, die im Bild als Sackgassen endeten.

### Prüfung im flachen Plan, Ring und Richtungsfeld (Keith, 08.12.2026)

- **Erst 2D, dann Weltkugel:** Das Stadtbild wird im flachen Plan geprüft und abgenommen (`PP_SVG_DIR=… cargo test -p sim --test sim_tests town::dump_city_plans -- --ignored`), erst danach im Spiel. Der Plan zeigt Gärten, gepflasterte Höfe, Stellplätze, unbebaute Grundstücke und Blockland ohne Grundstück in eigenen Farben; `PP_SVG_DEBUG` markiert offene Zeilenenden. Natürliches Aussehen hat Vorrang.
- **Ring:** Die Ringstraße ist kein Kreis. Drei Wellen ziehen sie um bis zu `ring_swing_permille` nach innen und außen.
- **Richtungsfeld:** Der Markt richtet nur noch seine nächste Umgebung aus (`field.market`), damit der Kern nicht in Kreisringen um den Markt liegt.
- **Wahrzeichen:** Das Grundstück für Rathaus und Kirche war zuerst 24 × 28 m (jetzt 32 × 34 m, siehe Kirchplatz), damit beide auch auf schiefem Grund Platz finden.

- **Kernrand:** Der Rand des Kerns ist kein Kreis (`centre.edge_swing_permille`). Reihenhäuser reichen an manchen Straßen weiter hinaus, Gärten an anderen weiter hinein.
- **Lücken:** Ein Gartengrundstück nimmt in einer Kurve mehr Straßenfront, bis das Haus hinten seine Breite hat; ein Fächer in enger Kurve geht an die Nachbarn. In der bebauten Fläche bleiben höchstens 3 Prozent der Grundstücke leer. (Test: `cities_get_streets_blocks_plots_and_houses`)
- **Blockinneres:** Land eines bewohnten Blocks, das keinem Grundstück gehört, ist sein gemeinsames Inneres: im Kern gepflasterter Hof, außerhalb Wiese mit Bäumen. Gärten wachsen bis `reach_m` (70 m) in den Block. Grundstücke ohne Haus jenseits der bebauten Fläche sind Reserve und sehen aus wie das umliegende Land.

- **Verästelte Außenbezirke (Keith, 08.12.2026):** Außerhalb des Kerns dürfen Straßen ab `dead_end_min_m` Länge blind enden. Die Außenbezirke sind damit kein geschlossenes Netz mehr, sondern haben Stichstraßen und Sackgassen und fransen nach außen aus. Im Kern bleibt jede Straße an beiden Enden angeschlossen.
- **Parks (Keith, 08.12.2026):** Auf 2500 Einwohner kommt ein Park (`citizens_per_park`). Parks dürfen klein sein (ab 18 m Radius, `park_radius_m`) und auch im Kern liegen, nur nicht direkt am Markt (außerhalb eines Viertels des Kernradius).
- **Ungleiche Grundstücke (Keith, 08.12.2026):** Grundstücke sind nicht alle gleich groß und nicht immer rechteckig. Etwa jedes fünfte Gartengrundstück nimmt 1,3 bis 2 mal so viel Straßenfront wie nötig (`wide_permille`). Die Tiefe ergibt sich seit dem Zuschnitt bis zur Blockmitte aus dem Block (siehe unten); die früheren Werte `reach_m` und `reach_min_permille` sind entfallen.
- **Häuser an beiden Straßenseiten (Keith, 08.12.2026):** Im Kern soll an jeder Straßenseite eine Häuserfront stehen. Reihengrundstücke beginnen mit der kleinsten Tiefe und wachsen erst danach in den Block, damit die Zeile der Straße dahinter ihren Platz findet. Ein Block, der für zwei übliche Grundstückstiefen zu flach ist, bekommt trotzdem zwei Zeilen Rücken an Rücken mit kleinen Höfen (Stadthäuser). Ein schmaler Streifen zwischen zwei Straßen ab `strip_min_m` (9 m) bekommt Häuser, die von Straße zu Straße reichen. Parallele Straßen halten mindestens 85 Prozent des üblichen Abstands. Der Test misst im Kern den Anteil der Straßenseiten mit Hausfront (mindestens 76 Prozent, Ziel 90). (Test: `cities_get_streets_blocks_plots_and_houses`)
- **Geschlossene Straßenzüge (Keith, 08.12.2026):** Straßen sind größtenteils geschlossen bebaut, Einfamilienhäuser mit Garten stehen nur am Rand. Der Kern mit Häusern Wand an Wand reicht bis 70 Prozent des Stadtradius (`centre.radius_permille`) und wächst mit, wenn die Stadt für ihre Gebäude größer angelegt werden muss, die Stadt ist entsprechend kleiner angelegt (`area_per_building_m2` 300). Reihengrundstücke sind 6 bis 14 m breit. Ihre Breiten werden aus dem gezogen, was in der Stadt in Zeilen stehen wird: Mietshäuser, Läden und Büros mit ihrer Breite, kleine Wohnhäuser mit der Breite der Reihenhäuser ihrer Wohlstandsstufe. So bleiben keine Reihengrundstücke leer, für die es kein Haus gibt. In der Zeile stehen neben Reihenhäusern auch Mietshäuser, wenn sie die Grundstücksbreite füllen, auch auf Eckgrundstücken. Vorrang auf einem Reihengrundstück: Läden an Hauptstraßen und am Markt, dann Mietshäuser, dann Reihenhäuser, zuletzt Werkstätten, Büros und große Einzelhäuser.
- **Stadtrand ohne Mietshäuser (Keith, 08.12.2026):** Ein Mietshaus (Wohnhaus mit mehr Wohnplätzen als das kleinste freistehende Haus seiner Wohlstandsstufe) steht in der Zeile. Auf freistehenden Grundstücken stehen Einfamilienhäuser; ein Mietshaus kommt dorthin nur, wenn sonst nichts mehr zu bauen ist. Der Test lässt höchstens ein Zehntel der Mietshäuser frei stehen, gemessen 0. (Test: `cities_get_streets_blocks_plots_and_houses`)
- **Nebengebäude (Stadtmuster, 08.12.2026):** Ein Grundstück kann hinten einen Schuppen oder ein Hinterhaus haben (`Plot.outbuilding`: Art, Lage, Maße, Ausrichtung wie das Haus). Anteile und Maße stehen je Grundstücksstil in `shed_permille`, `shed_m`, `rear_house_permille`, `rear_house_m`. Gemessen an echten Städten: 0,12 bis 0,27 Schuppen und 3 bis 14 Prozent Hinterhäuser je Haus; erzeugt werden 8 bis 9 Prozent. Hinterhäuser haben noch keine Bewohner. (Test: `cities_get_streets_blocks_plots_and_houses`)
- **Kirchplatz:** Rathaus und Kirche stehen auf einem Grundstück von 32 × 34 m mit Grün und wachsen wie Gärten in den Block, damit um sie keine leere Pflasterfläche bleibt.

### Straßennetz im Kugelraster (Keith, 09.12.2026)

Das Netz liegt seit der Umstellung aufs Bauraster (`docs/konzepte/bauraster.md`, `docs/konzepte/bauraster-umstellung.md`) auf Rasterlinien (`engine/townkit/src/town/net.rs`). Die Abschnitte darunter zu Knicken, Richtungsfeld, Ring, Blockteilung und Aufräumen des Graphen beschreiben das alte Netz und gelten nur noch, wo sie hier nicht ersetzt sind.

- **Ganze Zellen:** Jede Straße läuft entlang einer Zeile oder Spalte und belegt ganze 2-m-Zellen: Gasse 10 m, Straße 16 m, Hauptstraße 18 m (`streets.width_m`). Das Bauland zwischen den Straßenrändern ist ein Rechteck aus ganzen Zellen, fast immer in 4-m-Schritten tief.
- **Aufbau:** Der Marktplatz ist ein Rechteck um die Mitte. Von jeder Ecke geht eine Hauptstraße in Verlängerung einer Marktseite ab, dazwischen liegen vier Viertel. Jedes Viertel besteht aus Bändern zwischen durchgehenden Straßen, jedes Band aus Vierteln mit Blöcken längs (Reihen zwischen Längsstraßen, jede Reihe mit eigenen Querstraßen) oder quer zum Band.
- **Blockmaße:** `streets.net.depth_m` und `block_m` als Paare (Kern, außen), im Gewerbe- und Industriegebiet `estate_depth_m` und `estate_block_m` als Paare (Gewerbe, Industrie). Ein Viertel, das ins Gewerbegebiet hineinläuft, bekommt dessen Maße und Straßen statt Gassen.
- **Einmündungen:** Zwei Straßen, die an derselben Straße enden, liegen genau gegenüber oder mindestens `streets.junction_apart_m` (32 m) auseinander. Eine Straße nimmt eine eigene Einmündung, auch etwas über ihr Maß hinaus, bevor sie gegenüber einer anderen endet. Passt beides nicht, rückt sie in einzelnen Zellen und wechselt zwischen Gasse und Straße.
- **Gelände:** Ein Block steht nur auf trockenem Land innerhalb des Ortsrands mit höchstens `max_slope_permille` Gefälle; sonst bleibt er grün. Ein Straßenstück gibt es nur neben stehendem Bauland. Durchgehende Straßen überbrücken Lücken bis `streets.net.gap_max_m`, Flüsse bis `bridge_max_m`.
- **Enden:** Blind enden nur Hauptstraßen am Ortsrand (ab `dead_end_min_m`).
- **Schnittstelle zum Zuschnitt:** `Graph::cell_blocks` liefert je Block das Zellrechteck (`CellRect`), die abgeschrägten Ecken (`cut`, bisher immer 0) und je Seite Klasse, Nutzung und Straßenstück (`BlockSide`); Typen in `engine/townkit/src/town/geom.rs`.
- **Gemessen (Startwert 5, vier Städte):** höchstens 10 % der Kreuzungen haben vier Arme, keine spitzen Einmündungen, 1 bis 3 blinde Enden je Stadt. Gegen echte Orte (`tools/city-samples/measure-generator.sh`): Anteil dreiarmiger Knoten 0,83 bis 0,95 (echt 0,86 bis 0,93), Straßenlänge 10,1 km je km² (echt 6,6 bis 9,4). Die Ausrichtung ist mit 1,0 noch ein reines Gitter (echt 0,12 bis 0,19).
- **Wächter:** `crates/sim/tests/town_net.rs` (`streets_run_along_the_grid_in_whole_cells`, `junctions_keep_apart_and_only_main_roads_end_blind`, `blocks_are_rectangles_of_whole_cells`), dazu `graph::tests::faces_of_a_grid_are_rectangles_of_cells`.
- **Diagonalen (Stufe 2, 09.12.2026, noch abgeschaltet):** Städte ab `streets.net.diagonal_min_population` Einwohnern bekommen `streets.net.diagonals` (von, bis) diagonale Straßen. Jede beginnt an einer Marktecke und läuft unter 45° durch ihr Viertel (Klasse Straße, Achse durch Zellecken; das Bauland hält entlang einer Zeile 12 m Abstand zur Achse, die Straße ist quer gemessen rund 17 m breit). Die Diagonale teilt das Viertel in zwei Keile, jeder mit Bändern entlang seiner Hauptstraße. Die Straßen entlang der Bänder und Reihen enden an der Diagonale wie ein Fischgrät, unter 45° und 135°; entlang der Diagonale liegen zwei Einmündungen mindestens `junction_apart_m` auseinander. Deshalb gilt `junction_min_deg` 40 statt 60.
- **Blöcke an der Diagonale:** Rechteck aus Zellen mit genau einer abgeschrägten Ecke (`CellBlock.cut`, Reihenfolge SW, SE, NE, NW, Schenkel in ganzen Zellen, höchstens die kürzere Blockseite; `diagonals` nennt an derselben Stelle die Straße an der Schräge). Ist der Schenkel so lang wie die Blocktiefe, ist der Block ein Trapez; an seiner oberen Straße bleiben mindestens 30 m Front.
- **Schalter:** Diagonalen sind seit 09.12.2026 eingeschaltet (`diagonal_min_population` 15000, ein bis zwei je Stadt). An der Diagonale behält der Kern seine kleinen Blöcke, auch neben dem Gewerbegebiet. Wächter: `diagonals_cut_corners_off_rectangles_of_cells`, `graph::tests::a_diagonal_cuts_a_corner_off_a_block`.
- **Aufgelockertes Netz (Keith 09.12.2026: Städte sind nicht nur Blöcke):** Nach dem Aufbau lockert `Graph::loosen` das Netz außerhalb des Kerns auf. Hauptstraßen, Markt und Gewerbegebiete bleiben, alles bleibt auf Rasterlinien.
  - **Sackgasse mit Fußweg:** Von 100 Gassen zwischen zwei einfachen Blöcken enden `streets.net.court_percent` nach mindestens `dead_end_min_m` in einem Wendeplatz; dahinter führt ein Fußweg (Nutzung `footpath`, mindestens `path_min_m`) bis zur Straße. Gasse und Fußweg belegen Land in der Breite des Wendeplatzes (`streets.turn_square_m`, Fahrbahn bleibt 10 m, daneben Platz für Parkstreifen und Bäume), die Blöcke daneben bleiben Rechtecke.
  - **Zusammengelegte Blöcke:** `streets.net.merge_percent` der Straßen zwischen zwei einfachen Blöcken entfallen. Die beiden Blöcke werden ein Block in L-, T- oder Z-Form; die Straße davor und dahinter knickt um 90° ab. Liegen die Blöcke genau nebeneinander, entfällt die Straße nur, wenn das Rechteck nicht tiefer als ein Block wird.
  - **Blöcke aus Teilen:** `Graph::cell_parts` liefert das Bauland jedes Blocks als Rechtecke aus Zellen ohne Überlappung (`Block.cells`): eines für einfache Blöcke und Blöcke an der Diagonale, mehrere für zusammengelegte. Jedes Teil misst mindestens 16 m; eine Seite nennt ihre Straße nur, wenn sie an der ganzen Seite liegt, innere Grenzen haben keine.
  - **Kleine Plätze:** Im Kern wird je `citizens_per_square` Einwohner ein kleiner Block (Seiten `square_side_m`) zum Platz (`Graph::squares`, `BlockKind::Square`). Blöcke, die einen Platz oder den Markt mit genau einer Ecke berühren, bekommen dort eine Schräge von `square_cut_m` (`CellBlock.cut` ohne Straße an der Schräge; `Graph::shaping`).
  - Wächter: `the_net_is_loosened_up_outside_the_core`, `blocks_are_rectangles_of_whole_cells`, `graph::tests::a_block_around_a_bend_comes_in_rectangles`, `a_block_around_a_cul_de_sac_comes_in_rectangles`, `a_block_at_the_corner_of_a_square_is_cut`.
  - **Kreuzungen werden Einmündungen:** Endet eine Straße zwischen zwei einfachen Blöcken an einer Kreuzung mit vier Armen, entfällt sie mit `cross_percent`, auch im Kern; Kreuzungen werden zuerst behandelt.
  - **Gewachsene Viertel (09.12.2026):** Der Kern sowie Land, das höchstens `grown_reach_m` vom Wasser liegt oder über die doppelte Strecke um mehr als `grown_slope_permille` ansteigt, gelten als gewachsen. Dort entfallen `grown_percent` der Straßen zwischen zwei einfachen Blöcken (unregelmäßige Blöcke, abknickende Straßen), Sackgassen gibt es dort nicht. Gewerbe und neue Wohngebiete behalten das klare Raster.
  - **Nahtstraße (09.12.2026):** `town::Site.seams_dm` nennt die Nähte des Kugelrasters südlich und nördlich der Stadt (y ab Stadtursprung, aus `Land::seam_rows`). Kein Bauland liegt über einer Naht: Ein Block, der sie erreicht, endet an der Straße auf der Naht (Klasse Straße), Blöcke jenseits entfallen. Straßen enden an der Naht und münden dort in die Nahtstraße; sie läuft so weit, wie daneben gebaut ist. Wächter: `a_street_runs_along_a_seam_and_no_land_lies_across_it` (Seed 5, vier Städte, 100.000 Einwohner: eine Stadt erreicht ihre Naht bei 864 m).
  - **Zeilen an der Diagonale (09.12.2026):** Passen an einer Diagonale keine gleichmäßigen Zeilen zwischen die Straßen der anderen Seite, nimmt `rows()` Zeile für Zeile die passende Straße, die einer üblichen Zeilentiefe am nächsten liegt, statt ein Dreieck in voller Bandtiefe stehen zu lassen. Längster Schenkel einer Schräge vorher 388 m, jetzt 112 m (Seed 5, vier Städte, 60.000 Einwohner). Wächter: `diagonals_cut_corners_off_rectangles_of_cells` (höchstens 120 m).
  - Schrägen an Markt- und Platzecken sind seit 09.12.2026 eingeschaltet (`square_cut_m` 6; Seed 5, vier Städte, 60.000 Einwohner: 14 Ecken). Wächter: `diagonals_cut_corners_off_rectangles_of_cells` zählt sie.
- **Offen:** abgeschrägte Ecken der Blöcke am Marktplatz (zusammen mit dem Zuschnitt, die Blöcke tragen Rathaus und Kirche), Nahtstraße an der Flächengrenze (wartet auf `Land::seam_rows`). Parks sind bereits ganze Blöcke (`BlockKind::Park`).

### Straßennetz nach gemessenen Stadtmustern (Keith, 08.12.2026)

Grundlage ist die Auswertung von 462 echten Orten in `docs/berichte/stadtmuster-osm.md`. Der Generator wird mit denselben Kennzahlen gemessen wie die echten Orte (`tools/city-samples/measure-generator.sh`, Test `dump_city_samples`). Alle Werte stehen in `content/worldgen/default.ron` unter `streets.net`.

- **Blockmaße statt Grundstückstiefe:** Der Abstand gleichlaufender Straßen (`spacing_m`) und der Querstraßen (`block_m`) kommt aus gemessenen Blockmaßen, je ein Bereich für Kern und Außenbezirk, und schwankt von Ort zu Ort. Ziel: Blocktiefe 70 m im Kern und 85 bis 100 m außen, Blockfläche im Median 5.500 bis 12.000 m².
- **Gerade Straßen mit Knicken:** Eine Straße läuft gerade und knickt alle `kink_every_m` um höchstens `kink_max_deg` zum Richtungsfeld hin. Knicke unter `kink_min_deg` entfallen. Ziel: Weglänge zu Luftlinie bei neun von zehn Abschnitten unter 1,1.
- **Einmündungen:** Eine Straße endet an der ersten Straße, die sie trifft (`cross_stops`). Trifft sie flacher als 68 Grad auf, schwenkt sie auf den letzten 28 m rechtwinklig ein, unter 50 Grad entfällt sie. Ziel: höchstens 15 % vierarmige Knoten, Blockecken unter 60 Grad höchstens 5 %.
- **Ortsrand:** Der Ort reicht an den Ausfallstraßen weiter hinaus und bleibt dazwischen zurück (`lobe_permille`).
- **Blockteilung:** Ein Block wird erst geteilt, wenn seine Mitte weiter als `split_room_m` von jeder Straße liegt.
- **Sackgassen:** Echte Orte haben 16 % Sackgassen im Kern und 20 % außen. Die Grenze von 2 % aus Stufe 2 gilt deshalb nur noch für Stummel ohne Haus, nicht für bebaute Stichstraßen.
- **Offen:** dreieckige Blöcke (34 bis 38 % statt 14 bis 25 %), Kern zu gerade, geschlossene Zeilen im Kern und die Zone mit Reihenhäusern dazwischen (Grundstücke).

### Straßenbreiten (Keith, 08.12.2026)

Der Straßenraum von Grundstücksgrenze zu Grundstücksgrenze ist 10 m beim Wohnweg, 16 m bei der Straße und 18 m bei der Hauptstraße (`streets.width_m` in content/worldgen, vorher 5, 8 und 12 m). Darin liegen Fahrbahn, Parkstreifen und Gehwege: Wohnweg 4,0 m Fahrbahn und 2,5 m Gehweg je Seite plus 0,5 m Rand, Straße 6,0 m plus 2,0 m Parkstreifen und 3,0 m Gehweg je Seite, Hauptstraße 7,0 m plus 2,0 m und 3,5 m je Seite. Die Breiten sind Vielfache des 2-m-Baurasters. Gemessen passt das zu echten Städten: Hausfronten stehen im Kern 6 bis 9 m von der Straßenachse (`docs/berichte/stadtmuster-ganze-staedte.md`). Die Abstände im Netz zählen von Achse zu Achse und bleiben unverändert, die Blöcke werden je Seite 2 bis 4 m schmaler. Die Aufteilung des Querschnitts zeichnet der Client, zuständig ist der Thread Straßenverkehr.

Damit die Grundstücke ihre Tiefe behalten, sind die Abstände gleichlaufender Straßen (`streets.net.spacing_m`, von Achse zu Achse gemessen) um die Mehrbreite gewachsen: im Kern 60 bis 94 m, außen 82 bis 122 m. Die Blockkurzseite außen liegt damit bei 100 m, echte Orte haben 94 bis 99 m.

## Grundstücke im Kugelraster (09.12.2026)

Seit der Umstellung aufs Bauraster (`docs/konzepte/bauraster.md`) schneidet `engine/townkit/src/town/lots.rs` die Grundstücke. Der frühere Zuschnitt entlang von Straßensehnen (`parcels.rs`, Stationierung nach Manor Lords) ist entfernt.

- **Zellrechtecke:** Jedes Grundstück ist ein Rechteck aus ganzen 2-m-Zellen im Bauland seines Blocks, die Front liegt an einer Straße, das Haus steht mit der Front zur Straße. Spitze Grundstücke und Fächer gibt es nicht mehr.
- **Blockschnitt:** Zwei Reihen Rücken an Rücken entlang der langen Seiten, an den Blockenden Grundstücke zur Seitenstraße. Ein Block, der für zwei Reihen zu flach ist, hat eine Reihe von Straße zu Straße. Grün bleibt nur die Mitte sehr tiefer Blöcke.
- **Eckhäuser:** Im Kern hat jede Blockecke ein eigenes Eckgrundstück; das Eckhaus schließt die Zeile beider Straßen.
- **Nach Bedarf:** Jedes geplante Gebäude meldet genau ein Grundstück an (`town::PlotAsk`): seine Front in einer Zeile, seine Front mit Garten oder beides. Erst werden die Zeilen des Kerns von der Mitte nach außen geschnitten; was dort keinen Platz findet, bekommt ein Gartengrundstück, die breitesten direkt am Kern. Ein Reihenhaus fasst mehr Bewohner als das kleine Haus, für das es steht, deshalb werden weniger Grundstücke angemeldet als kleine Häuser geplant sind. Ein begonnener Block wird zu Ende geschnitten, weiter außen liegen Reservegrundstücke.
- **Gewerbe und Industrie:** Jede geplante Halle und jeder Betrieb bekommt sein Grundstück, die größten zuerst, Industrie vor Gewerbe, von der Stadt nach außen. Das Grundstück trägt Vorhof und Ränder der Halle (`HallPlot`); Zufahrt und Wendefläche regelt `hall_size`. Land, das niemand anmeldet, bleibt frei. Das Gebiet wächst nicht mehr mit, wenn die Stadt größer neu ausgelegt wird.
- **Landmarken:** Rathaus und Kirche stehen dem Marktplatz gegenüber, auf zusammengelegten Grundstücken möglichst mittig zur Platzseite.
- **Straßenstück:** Jedes Grundstück gehört zum nächstliegenden Teilstück entlang seiner Front (`lots::assign_segments`), auch wenn eine Blockseite über mehrere Einmündungen läuft.
- **Gärten:** Jenseits der Zeilen steht das Haus im Garten; dort werden Gärten höchstens so oft gepflastert wie am Stadtrand.
- **Blöcke an Diagonalen:** Ein Block mit schräger Ecke (`CellBlock::cut`) wird in Rechtecke geschnitten: bei tiefem Schnitt der Teil neben der Schräge von Straße zu Straße und der Teil dahinter, bei flachem Schnitt werden die Grundstücke an der Ecke gekürzt. Grundstücke bleiben Rechtecke. Bei tiefem Schnitt steht entlang der Diagonale eine eigene Reihe, deren Grundstücke mit der Schräge zurückspringen wie Treppenstufen (`lots::step_back`), die Häuser schauen zur Diagonale; die kleinen Dreiecke vor ihnen sind Vorplätze. Sie gehören zum Straßenstück der Diagonale.
- **Zusammengesetzte Blöcke:** `Block.cells` nennt das Bauland eines Blocks als Rechtecke, die sich nicht überlappen (`Graph::cell_parts`): eines beim einfachen Block, mehrere bei L-, T- und U-Formen und bei Blöcken mit Sackgasse. Der Zuschnitt schneidet Teil für Teil; innere Grenzen zwischen Teilen sind keine Straße, dort stoßen Gärten aneinander. `Block.cell` bleibt für Blöcke aus einem Rechteck gesetzt. Kleine Stadtplätze legt das Netz als Block der Art `square` an, sie bekommen keine Grundstücke.
- **Parks (Keith, 09.12.2026):** Ein Park ist mehr als eine Wiese. `city.blocks` nennt je Park die Art (Wiese, Spielplatz, Platz mit Brunnen; Anteile und Mindestflächen in `park_kind_permille` und `park_kind_min_m2`) und die Eingänge: je Seite mit Straße einer in der Mitte auf einer Rasterlinie, bei Seiten über `park_two_entrances_m` zwei auf den Dritteln, an einer schrägen Ecke einer in der Mitte der Schräge. Wege, Spielgeräte und Brunnen zeichnet der Client. Die Angaben werden aus Startwert und Block berechnet und nicht gespeichert.
- **Offen:** Diagonalen einschalten (mit dem Straßennetz), Ladenzeile an der Fußgängerzone, durchgesteckte Grundstücke für die größten Hallen.

Bild: `docs/berichte/bilder/stadtplan-kugelraster.png`.

## Schnittstellen

- Welt und Stadt: `CitySite` und `CityFootprint` in `engine/planet/src/site.rs` (Weltkugel-Thread, abgestimmt 07.12.2026): Höhenraster 16 m, Bodenarten Dry, Shore, River, Water, Richtungen in Kompassgraden, `chart_radius_dm` deckt den größten Versuch ab. Bis die Welt das liefert, füllt `world.rs` die Werte aus dem heutigen Gelände.

- **Welt an Stadt:** Baufenster in Kartenmetern, Ziel-Einwohner, Zufallsstrom, Geländeabfrage, Ufer und Flüsse als Linienzüge mit Breite, Zufahrten am Rand des Baufensters (Punkt, Richtung, Klasse), Gleis als Linienzug, Hafenabschnitt, Biom und Wind. Bis die neue Welt steht, liefert ein Adapter diese Eingaben aus der heutigen Welt.
- **Stadt an Welt:** Marktpunkt, Anschlusspunkte, Umriss der geplanten Fläche, eingeebnete Flächen mit Zielhöhe. Den Bahnhof setzt die Stadt an das Gleis der Welt.
- **Abfragen:** `city.plan`, `city.streets`, `city.blocks`, `city.plots`, `city.plan_svg`. `city.streets` und `city.plots` behalten ihre bisherigen Felder (unter anderem `left`, `right`, `open_left`, `open_right`, `landmark`) und bekommen neue dazu.
- **Ereignisse mit Ursache:** `PlotStateChanged`, `StreetStateChanged`, `CityExtended`.
- **procgen:** Kreuzungen mit freien Winkeln und drei bis fünf Armen, Kreisplatz, Flächen für Vielecke, Feldweg, Stützmauer, Kaimauer am Bogen, Straßenbaustelle, Treppenweg.

## Selbstprüfungen

Jedes Gebäude steht auf einer Parzelle. Parzellen überschneiden sich nicht und liegen nicht im Wasser. Jede bebaute Parzelle ist über gebaute, befahrbare Straßen mit dem Markt verbunden. Häuser einer geschlossenen Zeile berühren sich (Fuge höchstens 20 cm, sonst Füllwand). Knoten liegen mindestens 24 m auseinander. Im Kern sind höchstens 25 % der Knoten vierarmig und mindestens 85 % der Blockränder bebaubar.

## Leistung

Welt mit 100.000 Einwohnern und 20 Städten: alle Stadtpläne zusammen mit der übrigen Welterzeugung in höchstens 500 ms auf einem Kern. Abfragen liefern Ausschnitte nach Rechteck und Revision, damit der Client nur Geändertes nachlädt.

## Stufen und Abnahme

| Stufe | Inhalt | Abnahme über die Testschnittstelle |
| --- | --- | --- |
| 1 | Blöcke finden, Umlauf-Parzellierung mit Eckparzellen und Kurvenregel, `city.blocks` | Im Kern mindestens 85 % der Blockränder bebaubar, keine Überschneidung, Fugen höchstens 20 cm |
| 2 | Straßen als Geraden und Bögen, Knotenregeln, Stummel entfernen | Kein Knoten näher als 24 m, Mindestradien eingehalten, höchstens 2 % Sackgassen |
| 3 | Standortkarte, Anker, Gerüst per Wegsuche, Uferstraßen, Brücke | Hauptstraßen unter 8 % Steigung, Markt trocken und flach, ein Durchlauf |
| 4 | Richtungsfeld und Stromlinien ersetzen das Straßenwachstum | Im Kern höchstens 25 % vierarmige Knoten, Blocktiefen im Sollbereich, Zeitlimits |
| 5 | Stadttypen, Zonen nach Lagewert, Belegung | Jeder Typ aus Daten erzeugbar, kein Gewerbe am Markt, Nachbarn nie mit demselben Modell |
| 6 | Wachstumsrang, Zustände, Baustellen, Verfall je Viertel, Erweiterungsring | Stadt wächst von 2.000 auf 10.000 Einwohner ohne Fehler der Selbstprüfungen, Replay stimmt |
| 7 | Umland, Parks, Details, Hangzeilen mit Treppen, Dörfer | Referenzbilder je Stadttyp und Biom im nächtlichen Vergleich |

## Entscheidungen zu den offenen Fragen

Keith hat die neun Fragen des Konzepts nicht einzeln beantwortet. Mit der Freigabe gelten die Empfehlungen:

1. Das Straßenwachstum wird durch Gerüst, Richtungsfeld und Blöcke ersetzt.
2. Die Ringstraße ist keine Pflicht mehr; Städte ab 15.000 Einwohnern dürfen einen unregelmäßigen Grünzug auf Teilen eines alten Walls haben, die Lage wird am neuen 2D-Plan abgenommen (Keith, 10.12.2026, `docs/specs/weltbild.md`). Der heutige Generator baut den Ring noch.
3. Treppenwege in Hangstädten gehören zum Stadtbild, zunächst ohne Spielwirkung. Jedes Grundstück bleibt befahrbar erreichbar.
4. Ampeln nur an Kreuzungen zweier Hauptstraßen, sonst einfache Einmündungen.
5. Fassaden: überall nur die vier Wandfarben Weiß, Creme, Ziegel und Ziegel dunkel und die Dachfarben Terrakotta und Schiefer (Keith, 10.12.2026); was das Biom daran ändert, steht in `docs/specs/weltbild.md`.
6. Häuser, Läden und Büros baut der Code; Modelle gibt es nur für Wahrzeichen (Keith, 10.12.2026).
7. Dörfer gibt es als Straßendorf, Angerdorf und Haufendorf, gewählt nach Gelände.
8. Verdichtung ist eine zweite Ausbaustufe nach Stufe 7, jetzt werden nur die Daten vorgesehen.
9. Die Stadtgröße bleibt, entschieden wird am Bild nach Stufe 5.
- **Bauraster, Stufe 2a (Keith, 08.12.2026, `docs/konzepte/bauraster.md`):** Grundstücksseiten stehen entlang der Blockfront an ganzen Modulen (2 m), Tiefen sind ganze Module, Kerntiefen 16 bis 28 m. Gemessen: 93 Prozent der Tiefen und rund zwei Drittel der Fronten im Modul; daneben liegen Grundstücke in Kurven und solche, die einen Rest der Front aufgenommen haben. Offen ist die Stationierung entlang der Straßenachse, damit beide Straßenseiten an denselben Stationen teilen. (Test: `cities_get_streets_blocks_plots_and_houses`, Wächter: `world_measures_are_whole_modules`)
- **Geschosse und Erdgeschoss (Keith, 08.12.2026):** Jedes Grundstück mit Haus nennt in `city.plots` die Geschosszahl `storeys` (aus dem Bereich `storeys` des Gebäudetyps, fest je Grundstück) und die Nutzung des Erdgeschosses `ground_use` (`home`, `shop`, `kiosk`, `workshop`). Ein Laden, Kiosk oder eine kleine Werkstatt (Gebäudetyp mit `ground`, Läden immer) kann ins Erdgeschoss eines Reihenhauses mit Wohnungen darüber ziehen statt ein eigenes Grundstück zu nehmen: Der Betrieb bleibt ein eigenes Gebäude mit seinen Arbeitsplätzen, steht auf demselben Grundstück und ist dort als `ground_building` eingetragen; das Haus hat dann mindestens zwei Geschosse. Anteile: `ground_trade_busy_permille` an Hauptstraßen und am Markt, `ground_trade_permille` sonst. Eingeschaltet seit 08.12.2026 mit 600 und 60, seit die Stadtansicht solche Betriebe im Haus zeichnet. Eine Tordurchfahrt steht wie bisher in `access` (`passage`). Bei Eckgrundstücken liegt die zweite Straße an der Seite zwischen der vierten und der ersten Ecke des Umrisses, von der Straße aus gesehen rechts, vom Haus aus links (nur Absprache). (Test: `shops_move_into_ground_floors_and_houses_have_storeys`)
- **Baugebiete (Keith, 08.12.2026):** Jeder Block trägt ein Baugebiet `zone`: Wohngebiet, Mischgebiet, Gewerbegebiet oder Industriegebiet. Ein Gebäudetyp kann mit `zone` (`trade` oder `industry`) in ein Gebiet gehören; die Werkstatt gehört ins Gewerbegebiet. Das Gebiet beginnt an einer Hauptstraße, möglichst bei zwei Dritteln des Stadtradius und nie näher an der Mitte als der halbe Radius (`zone_ring_permille`), und nimmt ganze, aneinander liegende Blöcke, bis die Fläche für seine Betriebe reicht (`zone_plot_permille` der Grundfläche je Betrieb). Zuerst kommt die Industrie, um sie herum das Gewerbe; Blöcke, die an Industrie grenzen und nicht zum Gebiet gehören, werden Mischgebiet. Der Kern mit den Häuserzeilen ist Mischgebiet. Regeln: Im Gewerbe- und Industriegebiet steht kein Wohnhaus und keine Häuserzeile, die Grundstücke sind so breit wie die Betriebe und haben einen Hof statt eines Gartens. Betriebe des Gebiets werden zuerst dort untergebracht; Gewerbe, das dort keinen Platz mehr findet, steht wie bisher in der Stadt, Industrie nie außerhalb der Gebiete. Ein Industrieblock grenzt nie an einen Wohnblock. Kleine Orte, deren Betriebe keinen ganzen Block füllen, haben kein Gebiet. (Test: `zones_keep_homes_and_industry_apart`)
- **Hallen (Keith, 08.12.2026):** Werkstatthalle, Lagerhallen (klein, mittel, groß), Fabriken (mittel, groß) und Supermarkt sind Gebäudetypen mit `hall` (`workshop`, `warehouse`, `factory`, `market`) und ohne Modell: Die Halle baut der Baukasten per Code in der Größe, die das Haus auf dem Grundstück hat. Maße nach `docs/berichte/stadtmuster-gewerbe.md`. Hallen stehen nur im Gewerbe- oder Industriegebiet. Mittlere und große Typen gibt es erst ab `min_population` Einwohnern; der Supermarkt kommt über die Gewichte der Läden auf etwa einen je 2.500 bis 3.000 Einwohner. Das Grundstück einer Halle schneidet die Stadt eigens: Breite und Tiefe der Halle plus Land ringsum (`hall_margin_permille`: je Seite, sowie vor und hinter der Halle zusammen, ein Drittel davon vorn), beim Supermarkt zusätzlich der Vorplatz `forecourt_m` für den Parkplatz vor dem Eingang. Die größten Hallen bekommen ihre Grundstücke zuerst. Ist der Block nicht tief genug, wird das Grundstück flacher und die Halle kleiner, bis `hall_min_permille` ihrer Breite und Tiefe. Die übrigen Grundstücke im Gebiet reichen bis zur Blockmitte. Jedes Hallengrundstück nennt in `city.plots` die Ladeseite `hall_yard` (`front`, `left`, `back`, `right`, von der Straße gesehen): hinten, beim Supermarkt `front` (Eingang zum Parkplatz, Ladetore hinten). Eine Halle, die im Gebiet kein Grundstück findet (Ort ohne Gebiet, zu flache Blöcke), wird durch gewöhnliche Gebäude ihrer Art ersetzt, so viele, dass kein Arbeitsplatz verloren geht; die Stadterzeugung scheitert daran nie. (Test: `zones_keep_homes_and_industry_apart`, `a_hall_needs_a_zone_and_only_a_hall_has_a_forecourt`)
- **Parkplätze statt Garten (Keith, 08.12.2026):** Hallen und Werkstätten haben keinen Garten, sondern einen gepflasterten Hof mit Stellplätzen für Angestellte und Kunden. Jeder Betrieb, der allein auf seinem Grundstück steht und keinen Garten hat oder Kundenstellplätze nennt, bekommt `stalls` in `city.plots`: `customer_stalls` des Gebäudetyps plus `staff_stall_permille` je tausend Arbeitsplätze, höchstens so viele, wie der Hof bei `stall_m2` je Stellplatz fasst. Passt neben dem Haus eine Zufahrt (`drive_m`), heißt der Hof `parking` mit `access: drive`; sonst liegen die Stellplätze nur vor dem Haus. Bei Hallen bleibt der Hof `paved`. Wohnhäuser und Häuser in der Zeile haben keine solchen Stellplätze. (Test: `zones_keep_homes_and_industry_apart`)
- **Zuschnitt bis zur Blockmitte (Keith, 08.12.2026, Vorbild Manor Lords):** Die Straßenfront eines Blocks wird in Streifen geteilt, jede Grenze läuft senkrecht zur Straße in den Block bis zur Mittellinie: dem Punkt, ab dem das Land näher an einer anderen Straße des Blocks liegt als an der eigenen. Nachbarn teilen sich die Grenze, Grundstücke Rücken an Rücken treffen sich auf der Mittellinie, die Tiefe ergibt sich aus dem Block und ist nicht mehr gedeckelt (`depth_max_m` gilt nur noch am offenen Stadtrand, `reach_m` ist entfallen). Das Rechteck für das Haus (`depth_dm`) bleibt in ganzen Modulen des Baurasters. Schuppen rücken nach vorn, wo die Rückgrenze schräg läuft. Wächter: mindestens 860 ‰ der Blockmitte gehören einem Grundstück (Test: `built_blocks_are_full_of_plots`); Ziel ist lückenlos, offen sind Ecken und Straßenbögen.
- **Höhere Häuser im Zentrum (Keith, 08.12.2026):** Häuser in der Zeile sind zur Mitte hin höher: `centre.storey_rings` nennt Geschosse zusätzlich zu denen des Gebäudetyps bis zu einem Abstand von der Mitte in Promille des Kernradius (Mitte 4 bis 6 Geschosse, dann 3 bis 5, am Rand des Kerns 2 bis 4; am Stadtrand stehen Einfamilienhäuser mit 1 bis 2). Eingeschossige Bauten und Landmarken bleiben, wie sie sind. Kleinere Grundstücke im Zentrum folgen aus kleineren Kernblöcken im Netz. (Test: `shops_move_into_ground_floors_and_houses_have_storeys`)
- **Keine leere Ecke (Keith, 08.12.2026):** Im Kern bekommt jede Blockecke zwischen 30 und 150 Grad ein Eckgrundstück (vorher 50 bis 130). Passt an einer spitzen Ecke kein Eckhaus, wird das Haus flacher; passt gar kein Haus, ist die Ecke ein kleiner gepflasterter Platz, auf dem der kleinste Laden (Kiosk) steht, wenn er Platz hat. Kein Eckgrundstück bleibt Rasen ohne Gebäude. (Test: `cities_get_streets_blocks_plots_and_houses`)
- **Versiegelte Innenstadt (Keith, 08.12.2026):** Zur Mitte hin sind die Höfe gepflastert, auch um Wohnhäuser; Gärten nehmen nach außen zu. `centre.sealed_rings` nennt, wie viele Promille der Gärten bis zu einem Abstand von der Mitte (Promille des Kernradius) stattdessen `paved` sind. Der Client liest weiter `yard` je Grundstück. (Test: `shops_move_into_ground_floors_and_houses_have_storeys`)
- **Parkplatz der Hallen:** Stellplätze einer Halle zählen nur vor und neben ihr, der Hof dahinter gehört den Lastwagen. Offen: Hallengrundstücke um die fehlende Parkfläche größer schneiden (ein erster Versuch hat die Gebietsgrößen aus dem Gleichgewicht gebracht).
- **Gebiete füllen sich zuerst:** Die Grundstücke der Gebiete werden in zwei Runden vergeben, bevor die Stadt dran ist: erst was in genau dieses Gebiet gehört, dann jeder Betrieb, der in irgendein Gebiet gehört. Erst was dann noch übrig ist, steht in der Stadt (Industrie nie). So bleibt kein Gebiet halb leer, während seine Betriebe zwischen Wohnhäusern stehen.
- **Grundstücke bleiben im Block:** Beim Wachsen nach hinten bleibt jede Ecke im Umriss des Blocks (Wächter `plots_stay_inside_their_block`); in Blöcken, die zum Land offen sind, wuchsen Grundstücke sonst ohne Ende.
- **Stadtparks im Kern (Keith, 08.12.2026):** Zusätzlich zu den Parks der Stadt (einer je 2.500 Einwohner, irgendwo) wird je 15.000 Einwohnern ein Block im dichten Kern zum Park (`centre.citizens_per_park`), und zwar der größte, der als Park in Frage kommt: Das wären sonst die Blöcke mit den tiefsten Höfen. Wächter: mindestens ein Park im Kern.
- **Werkstatt in der Zeile zählt nicht als verirrt:** Eine Werkstatt im Erdgeschoss oder in einer Häuserzeile der Stadt ist dort zu Hause. Der Wächter für die Gebiete zählt nur freistehende Betriebe (334 von 349 im Gebiet).
- **Keine Spitzen (Keith, 08.12.2026):** Ein Grundstück im Block ist hinten mindestens halb so breit wie vorn (`taper_min_permille`) und keine Seite mehr als doppelt so tief wie die andere. An der Innenseite eines Straßenbogens endet es also, bevor es spitz zuläuft; den Rest nimmt die Gegenseite beim Wachsen. Wächter: höchstens 1 % Spitzen (`plots_stay_inside_their_block`). Parks im Kern sind höchstens so groß wie der größte Parkkreis (rund 2 Hektar).

### Netz im Gewerbe- und Industriegebiet (08.12.2026)

Gemessen (`docs/berichte/stadtmuster-gewerbe.md`): Gewerbeblöcke etwa 120 × 210 m, Industrieblöcke etwa 200 × 350 m, öffentliches Netz halb so dicht wie im Wohngebiet.

- Das Netz legt den Sitz des Gebiets fest, bevor die Nebenstraßen entstehen: der Punkt, an dem die erste Hauptstraße den Ring `zone_ring_permille.1` auf trockenem Land erreicht.
- Um den Sitz liegt die Industrie, darum das Gewerbe. Die Reichweite ergibt sich aus der Fläche, die die Betriebe brauchen (`Site::estates_m2`), mal `streets.net.estate_land_permille`.
- Innerhalb gelten `estate_spacing_m`, `estate_block_m` und `estate_split_room_m` als Paare für (Gewerbe, Industrie) statt der Werte für Kern und außen.
- Die Zonenvergabe beginnt am Block, der dem Sitz am nächsten liegt. So fallen die großen Blöcke und die Zone zusammen.
- Offen bei der Stadtgenerierung: Grundstücke im Gebiet müssen tiefer werden (30 × 55 m bis 85 × 140 m), sonst bleibt die Blockmitte leer.

### Keine komischen Kreuzungen (Keith, 08.12.2026)

Keith zu einem Bild aus dem Gewerbegebiet: „komische straßen wie diese darf es auch nicht geben“. Der Straßengraph räumt deshalb nach dem Verschmelzen auf (`engine/townkit/src/town/graph.rs`):

- Verlassen zwei Straßen eine Kreuzung mit weniger als `streets.junction_min_deg` (60°) zwischen sich, fällt die geringere weg (Gasse vor Straße, bei gleicher Klasse die kürzere). Der Keil dazwischen wird Teil des Blocks. Hauptstraßen und der Markt bleiben.
- Liegen zwei Kreuzungen an einer Straße näher als `streets.junction_apart_m` (24 m) beieinander, werden sie zu einer: Die Straßen der schwächeren schwenken zur stärkeren hinüber. Würde dabei eine Straße eine andere kreuzen, verliert stattdessen eine der beiden ihre geringere Seitenstraße.
- Tiefe Blöcke im Kern teilt immer eine Gasse, siehe „Dichter Kern“.
- Wächter: `streets_have_no_odd_junctions` in `crates/sim/tests/town.rs` (keine nahen Kreuzungen, keine Stummel, kein Knick an der Kreuzung, höchstens 1 % spitze Einmündungen; zwei Hauptstraßen dürfen sich gabeln).
- Offen: Sackgassen ab `dead_end_min_m` gibt es außerhalb des Kerns weiter (echte Orte: 13 bis 20 % der Straßenenden). Eine Wendefläche muss die Darstellung zeichnen.

### Dichter Kern (Keith, 08.12.2026)

Keith zu einem Bild des Zentrums: Im dicht besiedelten Kern soll es keine großen Blöcke mit viel Grün in der Mitte geben, sondern kleinere oder engere Blöcke, damit mehr Häuser Platz finden.

- Im Kern teilt eine 10 m breite Gasse jeden Block, dessen Mitte weiter als `streets.net.split_room_m.0` (44 m) von jeder Straße liegt, der also tiefer als etwa 88 m ist. Die Gasse läuft gerade und längs durch den Block; die Hälften werden erneut geprüft. Die Grenze ist so gewählt, dass in beiden Hälften noch zwei Reihen Grundstücke Rücken an Rücken Platz haben (je mindestens 16 m tief): Bei kleineren Werten zeigen zu viele Häuser der Gasse den Rücken (bei 35 m nur noch 65 % Fronten zur Straße statt über 84 %).
- Die Gassen werden in das bereits aufgeräumte Netz gelegt (`Net::settle`): erst fallen spitze Einmündungen, nahe Kreuzungen und Sackgassen weg, dann kommen die Gassen. Vorher gingen viele Gassen beim Aufräumen wieder verloren, weil sie an einer Straße endeten, die danach wegfiel.
- Eine Gasse endet nie näher als `streets.junction_apart_m` an einer bestehenden Kreuzung und nie flacher als `streets.junction_min_deg`. Passt die Mitte nicht, rückt sie bis zu 20 m zur Seite.
- Gemessen an vier Städten (Startwert 5): Die Hälfte der Kernblöcke ist höchstens 66 m tief, 90 % höchstens 86 m (vorher 132 m), 98 % höchstens 149 m (vorher 223 m), der tiefste 164 m (vorher 226 m). Die Reste sind verwinkelte Blöcke, durch die keine gerade Gasse passt.
- Wächter: `core_blocks_are_shallow` in `crates/sim/tests/town.rs`.

### Nutzung der Straßen (Keith, 08.12.2026)

Jedes Straßenstück trägt in `city.streets` neben der Klasse das Feld `usage` (`RoadSegment.usage`, Typ `RoadUse`):

| Wert | Bedeutung |
| --- | --- |
| `street` | gewöhnliche Straße |
| `pedestrian` | Fußgängerzone: keine Autos außer Lieferverkehr, keine Fahrspuren, keine Parkstreifen |
| `estate` | Erschließungsstraße im Gewerbe- oder Industriegebiet, für Lkw gebaut |

- **Fußgängerzone** (Keith: „so etwas wie Einkaufsstraßen, so wie es das in Frankfurt gibt“): Städte ab `streets.pedestrian.min_citizens` (20.000) Einwohnern mit Marktplatz bekommen eine Einkaufsstraße ab dem Marktplatz. Ihre Länge wächst von 300 m auf 800 m bei 100.000 Einwohnern (`length_m`, `full_citizens`). Sie bleibt im Kern und hält von Kreuzung zu Kreuzung ihre Richtung (`bend_deg`). Gesucht wird zuerst eine Nebenstraße, die weit genug reicht; gibt es keine, wird eine der Hauptstraßen ab dem Markt zur Fußgängerzone, wie die alte Hauptstraße in den meisten Städten. Die Klasse bleibt (mindestens `street`), die Breite folgt wie überall der Klasse. Beliefert wird über die Gassen dahinter.
- **Erschließungsstraße:** jede Straße, an der auf einer Seite Gewerbe oder Industrie liegt und auf der anderen keine Wohnblöcke. Hauptstraßen, die durch das Gebiet laufen, bleiben `street`. Erschließungsstraßen sind immer 16 m breit (Klasse `street`), auch wo das Netz eine Gasse angelegt hatte. Endet eine blind (Knoten mit nur einem Straßenstück), zeichnet die Darstellung dort einen Wendehammer.
- Autoverkehr, Parkstände und Darstellung werten `usage` in ihren eigenen Threads aus.
- Wächter: `streets_are_marked_by_use` in `crates/sim/tests/town.rs`.

