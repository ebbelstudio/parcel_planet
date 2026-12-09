# Umstellung aller Systeme auf das Kugelraster

Stand 08.12.2026. Gehört zu `docs/konzepte/bauraster.md`. Keith: „wenn das raster steht sollen alle anderen threads parallel daran arbeiten“, „möglichst orchestriert …, sodass alle threads miteinander abgesprochen sind und nichts doppelt machen“.

Diese Datei regelt, wer was umbaut, welche Dateien wem gehören, in welcher Reihenfolge und über welche Schnittstellen. Fragen zur Raster-API beantwortet der Thread Bauraster. Ändert ein Thread eine gemeinsame Schnittstelle, sagt er es vorher dem Koordinator, der es an die betroffenen Threads gibt.

## Grundlage, die in main ist

| Was | Wo |
| --- | --- |
| Raster-Crate ohne Spielbezug: Bänder, Nähte, Meridiane, Zeitzonen, Zeilenfaktor, Kugelpunkt ↔ Raster, Einrasten, Rechteckprüfung | `engine/grid/` |
| Daten je Planet (Standard und Testkugel), Radius 350.141 m | `content/worldgen/default.ron` (`planets.<name>.grid`) |
| Raster des laufenden Spiels | `Land::grid` in `crates/sim/src/land.rs` |
| Abfragen `grid.info` und `grid.cell` | `crates/sim/src/query_grid.rs`, Katalog `docs/katalog.md` |
| Wächter | `crates/guards/tests/build_grid.rs`, Unit-Tests in `engine/grid/src/tests.rs` |

Die wichtigsten Aufrufe von `grid::PlanetGrid`:

| Aufruf | Wozu |
| --- | --- |
| `band_of_row`, `band_rows`, `seams`, `rows_to_seams`, `seam_between` | Bänder und Nähte |
| `row_of`, `col_of`, `cols_of_row`, `span_dm`, `wrap` | Zeile, Spalte, Umfang |
| `offset(p, dx_dm, dy_dm)`, `delta(a, b)` | örtliche Koordinaten einer Stadt als Versatz von ihrem Ursprung |
| `snap(p, Step::Fine/Cell/Block/Large)`, `step_dm` | Einrasten auf 1, 2, 8, 32 m |
| `transfer_x(x_dm, von_zeile, nach_zeile)` | gleiche Länge über eine Naht (Übergangsstücke) |
| `row_factor_ppm`, `east_mm` | echte Ost-West-Länge |
| `point_mm(p, höhe_mm)`, `locate_mm(punkt)` | Kugelpunkt hin und zurück, ganzzahlig |
| `lat_udeg`, `lon_udeg`, `at_udeg` | Breite und Länge |
| `meridian_at`, `meridian_x`, `time_zone` | Meridiane und Zeitzonen |
| `check_rect(GridRect)` | darf hier gebaut werden (eine Naht, Eis, Größe) |
| `buildable_row` | Eiskappe |

## Gemeinsame Festlegungen

1. **Stadtkoordinaten:** Eine Stadt liegt in einem Band. Ihr Ursprung ist ein `GridPos` auf einer 32-m-Linie (`snap(…, Step::Large)`). Alle örtlichen Positionen der Stadt bleiben `ChartPos { x_dm, y_dm }`, bedeuten aber ab jetzt **Rasterdezimeter als Versatz vom Ursprung**. Damit läuft der heutige Code mit geraden Linien und rechten Winkeln weiter; der Wechsel zur Kugel ist `grid.offset(ursprung, x_dm, y_dm)` und dann `point_mm`.
2. **Maße:** Längen in der Stadt rechnen in Rasterdezimetern. Wo echte Länge zählt (Fahrzeit, Verbrauch), multipliziert der Verkehr Ost-West-Anteile mit `row_factor_ppm` der Zeile.
3. **Winkel:** In Städten nur 0°, 90°, 45°. Fernstraßen und Schienen zusätzlich 1:2 und 1:3.
4. **Nähte:** Kein Gebäude, Grundstück, keine Halle und kein Kauf über eine Naht oder auf Eis (`check_rect`). Linien dürfen kreuzen, mit Übergangsstück.
5. **Abfragen behalten ihre Namen** (`city.streets`, `city.plots`, `city.blocks`, `city.lanes`, `city.parking`, `city.cars`, `car.trip`, `city.sidewalks`, `city.walkers`, `city.buildings`). Wer eine besitzt, darf Felder ergänzen. Ein Feld umbenennen oder streichen nur nach Absprache über den Koordinator, weil der Client davon liest.
6. **Tests:** Jeder Thread schreibt neue Tests in seine eigene Testdatei (Tabelle unten). `crates/sim/tests/town.rs` und `crates/sim/tests/game.rs` sind geteilt: dort nur die eigenen Tests ändern, und eine Änderung an einem fremden Test meldet das Merge-Tor.
7. **Daten:** Neue Werte in `content/worldgen/default.ron` stehen im Block des Besitzers (Tabelle unten). Jedes neue Maß in Metern kommt in `WorldGen::grid_measures`, damit der Wächter prüft, dass es ganze Module sind.

## Wer besitzt was

| Thread | Aufgabe | Dateien, die er allein ändert | Wächter-Tests (Datei) |
| --- | --- | --- | --- |
| **Bauraster** | Raster-API pflegen, Fragen beantworten, Blaupausen (Stufe 7) | `engine/grid/`, `crates/sim/src/query_grid.rs`, `planets.*.grid` in den Daten, `crates/guards/tests/build_grid.rs`, später `crates/sim/src/blueprint*.rs` | `planet_grid_keeps_its_promises`, `world_measures_are_whole_modules`, Unit-Tests in `engine/grid/` |
| **Weltkugel** | Städte zwischen Nähte und ab vom Eis legen, Ursprung je Stadt als `GridPos`; `chart.rs`, `world.charts`, `world.locate` und das 2-km-Übergangsband durch Raster ersetzen; `planet::globe` und `world.tile` vom Branch `docs/weltkonzept` mergen; Zeitzonen aus den Meridianen | `engine/planet/` außer `network.rs`, `crates/sim/src/land.rs`, `crates/sim/src/terrain.rs`, `crates/sim/src/localtime.rs`, `crates/sim/src/query_globe.rs` | Unit-Tests in `engine/planet/src/`, `crates/sim/tests/terrain.rs` |
| **Stadtmuster** | Straßennetz auf Rasterlinien: Hauptachsen, Diagonalen 45°, versetzte Blöcke verschiedener Größe, T-Kreuzungen, Plätze mit abgeschrägten Ecken, Parks, Nahtstraße; Gelände über Steigung statt Kurven; vorher und nachher messen (`tools/city-samples/measure-generator.sh`) | `engine/townkit/src/town/net.rs`, `engine/townkit/src/town/graph.rs`, `engine/townkit/src/town/geom.rs`, Block `streets` in den Daten (Netz, Breiten) | neue Datei `crates/sim/tests/town_net.rs`; eigene Tests in `town.rs` |
| **Stadtgenerierung** | Grundstücke als Zellrechtecke in den Blöcken (12/14/16 m Front), Manor-Lords-Stationierung entfernen, Häuser mit Front zur Straße, Landmarken am Platz; vorher die Branches `feat/stadtgenerierung` (b77ad2f) und nach Industriegebiete dessen `parcels.rs` übernehmen | `engine/townkit/src/town/parcels.rs`, `engine/townkit/src/town/mod.rs`, `engine/townkit/src/town/site.rs`, `crates/sim/src/world.rs`, Block `streets.centre` und Grundstücksmaße in den Daten | `crates/sim/tests/town.rs` (bisherige eigene Tests) |
| **Industriegebiete** | Branch `feat/industriegebiete` (1f81140) zuerst nach main bringen; dann Hallen, Zufahrt, Wendefläche und Zäune in ganzen Zellen, Gebiet als Rechteck in einem Band | `crates/procgen/src/estate.rs`, `crates/procgen/src/industry.rs`, Hallenwerte in den Daten (`hall_*`) | `crates/procgen/tests/procgen.rs` (eigene Tests) |
| **Verkehr** | Spuren, Haltelinien, Parkstände, Gehwege auf Rasterlinien, Kreuzungen nur 90°/45°; Fahrzeit mit Zeilenfaktor; Fernnetz (Straße, Schiene) mit 1:2/1:3 und Übergangsstücken an Nähten | `engine/townkit/src/roads.rs`, `traffic.rs`, `cars.rs`, `parking.rs`, `walkways.rs`, `pedestrians.rs`, `query_roads.rs`, `query_walks.rs`, `engine/planet/src/network.rs` | `crates/sim/tests/traffic.rs`, `parking.rs`, `pedestrians.rs` |
| **Spielwelt darstellen** | Kugelposition aller Stadtobjekte über `grid` (Client darf von `grid` abhängen, nicht von `sim`); Baumodus: Overlay-Shader mit kamerarelativem Ursprung (Nähte braun, Meridiane kräftig, Linien 2/8/32 m), Einrasten des Zeigers über `locate_mm` und `snap`, Förderbänder im 1-m-Raster; Straßenecken als Bögen in der Zelle | `crates/client/src/world/` außer `plots.rs`, `blocks.rs`, `cover.rs`, `furniture.rs`; `engine/meshkit/src/roads.rs`, `conveyor.rs`, `linear.rs` | `crates/client/tests/control_port.rs` und neue Client-Tests, Screenshot-Vergleich |
| **Neues Stadtbild** | Grundstücke, Höfe, Gärten, Hecken und Bodendecke auf Zellrechtecken zeichnen | `crates/client/src/world/plots.rs`, `blocks.rs`, `cover.rs`, `furniture.rs`, `engine/meshkit/src/town.rs`, `nature.rs` | eigene Client-Tests, Screenshot-Vergleich |
| **Grundstückskauf** | Rechteck-Werkzeug in Zeilen × Spalten, ein Band, ein Staat, Ablehnung mit Grund aus `check_rect` (Naht, Eis) | `crates/sim/src/query_lots.rs`, Kauf-Kommandos, Dialog im Client (eigene Datei unter `crates/client/src/`), Texte `lots-*` | `crates/sim/tests/lots.rs` |
| **Baukasten/Tripo** | Module und Grundflächen in ganzen 2-m-Zellen, Modelle Ost-West auf die Zellbreite dehnen (außer runde Formen), neue Modelle nur über Tripo mit Kostenfreigabe | `crates/procgen/src/modkit.rs`, `kit.rs`, `building.rs`, `assets/` | `crates/procgen/tests/` (eigene Tests) |

Texte (`locales/`) und `docs/features.md` ändert jeder Thread nur in seinen eigenen Schlüsseln und Einträgen.

## Reihenfolge

```
Jetzt parallel ─┬─ Weltkugel: Städte zwischen Nähten, Ursprung je Stadt, globe mergen
                ├─ Industriegebiete: eigenen Branch nach main (vor Stadtgenerierung)
                ├─ Stadtmuster: Netz im Raster (örtliche Koordinaten, braucht die Weltkugel nicht)
                ├─ Spielwelt darstellen: Overlay, Einrasten, Kugelpositionen über grid
                ├─ Baukasten/Tripo: Module auf 2-m-Zellen
                └─ Grundstückskauf: Rechteck in Zeilen × Spalten (auf eigenem Branch)
Danach          ─┬─ Stadtgenerierung: Grundstücke in den Blöcken (nach Netz und Industriegebiete)
                 └─ Verkehr: Spuren und Fernnetz (nach Netz; Fernnetz nach Weltkugel)
Zuletzt         ─┬─ Neues Stadtbild: Höfe und Gärten (nach Grundstücken)
                 ├─ Grundstückskauf nach main (nach Grundstücken)
                 └─ Bauraster: Blaupausen (nach Einrasten im Client)
```

Die Schnittstelle zwischen Stadtmuster und Stadtgenerierung legen beide zu Beginn gemeinsam fest: Das Netz liefert Blöcke als Zellrechtecke (oder Rechtecke mit einer abgeschrägten Ecke an Diagonalen) mit der Straßenklasse jeder Seite. Bis das Netz in main ist, arbeitet Stadtgenerierung gegen einen einfachen Rasterplan aus Rechteckblöcken.

## Wer muss mit wem sprechen

| Schnittstelle | Liefert | Nutzt |
| --- | --- | --- |
| Ursprung und Band je Stadt (`Land`), Abstand zur Naht | Weltkugel | alle Stadt-Threads, Client |
| Blöcke mit Straßenklassen je Seite | Stadtmuster | Stadtgenerierung, Verkehr, Neues Stadtbild |
| `city.streets`, `city.blocks` | Stadtmuster | Client, Verkehr |
| `city.plots`, `city.buildings` | Stadtgenerierung | Neues Stadtbild, Grundstückskauf, Client |
| `city.lanes`, `city.parking`, `city.cars`, `car.trip`, `city.sidewalks`, `city.walkers` | Verkehr | Client |
| Hallen und Gebiete | Industriegebiete | Stadtgenerierung (Platz im Plan), Client |
| Raster-API | Bauraster | alle |

## Fertig je Thread

Pflichtprüfung aus `CLAUDE.md` (Messung vorher und nachher, Spielmechanik über die Testschnittstelle), Merge über `scripts/merge-to-main.sh`, Eintrag in `docs/features.md`, Meldung an den Koordinator mit dem, was jetzt in main ist.
