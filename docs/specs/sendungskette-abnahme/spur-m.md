# Abnahmekriterien Spur M: Hülle und Bauteile per Code

Stand: 10.12.2026. Grundlage: docs/specs/sendungskette.md (Abschnitte „Firmen und die Staatspost“ mit Kennfarbe und Auftritt jeder Firma, „Annahme“, „Freies Bauen“, „Sortierung“ Punkt Briefe, „Behälter“, „Was man sieht“, „Welt, Kamera und Referenzbilder“, „Parallelplan“ mit „Firmenauftritt je Spur“ und „Abhängigkeiten, die bleiben“, „Neue Modelle und Bauteile“ Zeile Code), dazu docs/specs/art-style-und-modell-pipeline.md, docs/specs/zoomstufen-und-kamera.md, die Skills `prozedurale-welt` und `3d-assets`, `assets/pipeline/procgen.ron` und der Code in `crates/procgen`.

## Umfang

Spur M liefert alle Teile der Sendungskette, die per Code als Mesh entstehen: Schalter, Regal, Briefkasten, Hausbriefkasten, Packstationsmodul, Rollbehälter, Briefkiste, Brieflinie, Container mit offener Tür, Zaun, Schranke, Tore, Rampen, Stellflächen, die Fahne an der Einfahrt und die Gebäudehülle aus Wandzügen mit Öffnungen und Dach. Jedes Teil steht in `gallery::pieces`, kommt aus `pp-procgen gallery` als GLB mit benannten Farbmaterialien und trägt, wo die Spec es verlangt, ein Material für die Firmenfarbe und eine Fläche für den Logo-Aufkleber. Eigene Dateien: `crates/procgen/src/site/` (siehe „Noch auszuarbeiten“ Punkt 1 zum Namen), die Einträge in `crates/procgen/src/gallery.rs`, die eigenen Schlüssel in `assets/pipeline/procgen.ron`, Tests in `crates/procgen`. Bauabschnitt M1, Abnahme über das Kontaktblatt.

M teilt sich in zwei Lieferungen. Teil 1 (sofort): alle Bauteile und die Fahne. Teil 2 (später, mit dem Häuser-Thread nach Keiths Abnahme der Häuser): die Hülle aus Wandzügen. Bis Teil 2 fertig ist, zeigen L und N die Hülle als einfache Wandkörper in Zielgröße; das ist kein Mangel von Teil 1.

Nicht zu M gehören: das Umfärben je Firma und das Setzen der Aufkleber im Spiel (Spur N), die Logik von Wänden und Räumen (Spur J), Kommandos und Kosten (Spur K), die Einträge in `content/grid_parts/`, `content/walls/`, `content/units/` (Spuren 0, B, E, J), Tripo-Modelle (Spur Q), Referenzbilder (Spur R), Bilder aus dem laufenden Spiel (Spur N und S).

Stand im Code am 10.12.2026 (zur Einordnung, kein Kriterium): `crates/procgen/src/post.rs` enthält bereits `counter`, `shelf`, `postbox`, `house_mailbox`, `letter_tray`, `letter_line`; `street.rs` enthält `locker_module`; `conveyor.rs` enthält `roll_cage`; `cargo.rs` enthält `container_open`; `estate.rs` enthält `mesh_fence`, `sliding_gate`, `barrier`; `border.rs` enthält `flag_pole` für Staaten; `meshkit::infra::loading_area` baut Lkw- und Containerflächen im 8-m-Raster. Die Kriterien unten gelten für den Endstand, gleich ob ein Teil neu entsteht oder ein vorhandenes ergänzt wird.

## Voraussetzungen

| Von | Was | Wofür |
| --- | --- | --- |
| Spur 0 | Gerüst `engine/buildkit` mit den öffentlichen Datentypen für Wandzug, Etage, Öffnung und Raum | Eingabe der Hülle (M-40 bis M-56) |
| Spur 0, B, E | Einträge in `content/grid_parts/` für Schalter, Regal, Packstationsmodul, Briefkasten, Brieflinie, Rollbehälterplatz, Containerstellplatz mit `size_cells`; `content/units/` mit Innenmaß von Rollbehälter, Briefkiste, Container | Abgleich Mesh gegen Daten (M-06, M-21, M-25, M-29, M-36) |
| Spur J | `content/walls/` mit Wandarten und Öffnungen (Breite, Höhe, Brüstung) | Öffnungen der Hülle (M-46 bis M-49) |
| Häuser-Thread | Umzug des Baukastens nach `engine/meshkit`, Abnahme der Häuser durch Keith | Start von Teil 2 |
| Spur R | Referenzbilder aus dem Abschnitt „Fehlende Referenzbilder“ | Bildvergleiche, die dort genannt sind |

Testwelt: keine Spielwelt. M prüft gegen die Galerie mit festem Startwert `--seed=1` und gegen feste Wandzüge als Testdaten in `crates/procgen` (Namen als VORSCHLAG):

| Name | Inhalt |
| --- | --- |
| `shell_rect` | Rechteck 10 × 8 m, eine Etage 3 m, eine Tür, zwei Fenster |
| `shell_l` | L-Form aus 20 × 12 m und 8 × 10 m, zwei Etagen je 3 m |
| `shell_oct` | Achteck mit vier 45-Grad-Wänden, Umkreis 12 × 12 m, eine Etage 6 m |
| `shell_hall` | Rechteck 60 × 30 m, eine Etage 12 m, sechs Ladetore mit Rampe im Abstand von 4 m, ein Rolltor, innen eine Trennwand |
| `shell_tower` | Rechteck 12 × 10 m, vier Etagen mit 3, 3, 4 und 3 m |
| `shell_shop` | Rechteck 8 × 6 m, eine Etage 3 m, Schaufenster und Kundentür an der Front |
| `shell_open` | drei Wandstücke, die keinen Raum schließen (offenes Ende) |

## Kriterien

Abkürzungen: „Galerie“ heißt `cargo run -p procgen --bin pp-procgen -- gallery <ordner> --seed=1`, „Bericht“ heißt die Datei `report.json` dieses Laufs, „Blatt“ heißt `node tools/procgen-sheet/sheet.mjs <ordner> <bild.png> <filter>`. Maße sind Breite × Höhe × Tiefe in Metern (X, Y, Z), Front nach +Z, Drehpunkt unten mittig. Wo ein Maß aus `assets/pipeline/procgen.ron` kommt, steht der Schlüssel dabei; der Wert in Klammern ist der Stand vom 10.12.2026 und nur Anhalt.

### Für jedes Teil (Galerie, GLB, Materialien, Daten)

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| M-01 | Galerie mit Startwert 1. Jedes Teil dieser Spur hat genau einen Eintrag mit eigener ID nach der Tabelle „Galerie-IDs“ unten; keine ID kommt in `gallery::pieces` zweimal vor. (Stand heute: `pg_postbox` steht zweimal, für `town::postbox` und `post::postbox`; die zweite Datei überschreibt die erste.) | Unit-Test in `crates/procgen/tests/procgen.rs`: IDs eindeutig, Pflicht-IDs vorhanden | Schnell |
| M-02 | Galerie. Zu jeder ID liegt `<id>.glb` im Ordner; die Datei ist gültiges glTF 2.0 binär mit genau einem Mesh-Knoten und einem leeren Knoten je Andockpunkt. | vorhandener Test `glb_files_are_well_formed`, erweitert auf die IDs dieser Spur | Schnell |
| M-03 | GLB eines Teils. Jedes Material trägt einen Namen; erlaubt sind nur Palettennamen aus `assets/pipeline/palette.json` sowie `firm_primary` und `firm_secondary`. Kein Material heißt leer, `default` oder `Material`. | Unit-Test liest den JSON-Teil des GLB | Schnell |
| M-04 | Der Bericht nennt je Teil zusätzlich zu `triangles`, `size_m` und `sockets` die Liste der Materialnamen (Feld `materials`, VORSCHLAG). | Unit-Test auf den Bericht | Schnell |
| M-05 | Quelltext der Spur. Jede Farbe kommt als Rolle aus `procgen.ron`, die auf eine Palettenfarbe zeigt; jedes Außenmaß eines Teils (Breite, Höhe, Tiefe, Rastermaß, Öffnungswinkel) kommt aus `procgen.ron`. Zahlen im Code sind nur Blechdicken, Fugen und Versätze bis 0,1 m. | Wächter-Test in `crates/guards` (VORSCHLAG: Suche nach Zahlen über 0,1 in den Dateien der Spur außerhalb von Tests) plus `every_gallery_piece_is_valid_mesh_data` | Schnell |
| M-06 | Zu jedem Teil mit Eintrag in `content/grid_parts/`: Die Grundfläche des Meshes (X und Z der Bounding Box) liegt innerhalb von `size_cells` × 1 m und füllt auf mindestens einer Achse 70 Prozent davon. | Unit-Test in `crates/procgen` oder Wächter in `crates/guards`, der beide Dateien liest | Schnell |
| M-07 | Jedes Teil steht auf dem Boden: kleinste Y-Koordinate zwischen -0,001 und +0,001 m; die Bounding Box ist in X um 0 zentriert (Abweichung höchstens 0,02 m), ausgenommen Teile mit offener Tür oder Schranke in offener Stellung. | Unit-Test | Schnell |
| M-08 | Jede Fläche zeigt nach außen (Normale vom Körpermittelpunkt weg); kein Dreieck hat Fläche 0. | vorhandener Test `boxes_and_beams_face_outwards`, erweitert | Schnell |
| M-09 | Zwei Galerie-Läufe mit Startwert 1 ergeben für jedes Teil dieser Spur Byte für Byte dieselbe GLB-Datei; ein Lauf mit Startwert 2 ändert kein Teil, das keinen Zufall braucht (alle Teile außer der Hülle). | Unit-Test nach dem Muster `output_is_deterministic_per_seed` | Schnell |
| M-10 | Kein Teil enthält Schrift, Ziffern oder ein Logo als Geometrie oder Textur. Das GLB hat keine Textur und keine UV-Koordinaten. | Unit-Test (kein `images`, kein `TEXCOORD_0` im GLB) | Schnell |

Galerie-IDs (vorhandene bleiben, neue sind VORSCHLAG):

| Teil | ID |
| --- | --- |
| Schalter | `pg_post_counter` |
| Regal | `pg_post_shelf` |
| Briefkasten | `pg_post_postbox` (VORSCHLAG, löst den Doppelnamen `pg_postbox`) |
| Hausbriefkasten | `pg_house_mailbox` |
| Packstationsmodul, Bedienmodul | `pg_locker_module`, `pg_locker_console` |
| Rollbehälter | `pg_conv_roll_cage` |
| Briefkiste | `pg_letter_tray` |
| Brieflinie | `pg_letter_line` |
| Container mit offener Tür | `pg_container_open` |
| Zaun, Schiebetor, Schranke | `pg_estate_fence`, `pg_estate_sliding_gate`, `pg_estate_barrier` |
| Fahne | `pg_firm_flag` (VORSCHLAG) |
| Stellflächen | `pg_slot_roll_cage`, `pg_slot_container`, `pg_slot_vehicle`, `pg_slot_dock` (VORSCHLAG) |
| Hülle | `pg_shell_rect`, `pg_shell_l`, `pg_shell_oct`, `pg_shell_hall`, `pg_shell_tower`, `pg_shell_shop`, `pg_shell_open` (VORSCHLAG) |
| Öffnungen einzeln | `pg_shell_door`, `pg_shell_window`, `pg_shell_roll_gate`, `pg_shell_dock_gate`, `pg_shell_shopfront` (VORSCHLAG) |

### Firmenfarbe und Aufkleberflächen (für alle Teile mit Firmenauftritt)

Teile mit Firmenfarbe nach der Spec: Schalter (Farbband), Briefkasten (Körper), Packstationsmodul (Fachtüren), Rollbehälter, Briefkiste, Container, Fahne, Firmenschild, Markise, Hülle (Farbband, Wandflächen, Dachflächen). Ohne Firmenfarbe: Hausbriefkasten (gehört zum Haus), Regal, Brieflinie, Zaun, Schranke, Stellflächen.

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| M-11 | GLB jedes Teils mit Firmenfarbe. Es enthält ein Material mit dem Namen `firm_primary`; alle Flächen der Firmenfarbe und nur diese hängen an diesem Material. Ein Teil ohne Firmenfarbe enthält kein Material `firm_primary` und kein `firm_secondary`. | Unit-Test auf die Materialliste je ID | Schnell |
| M-12 | Mesh-Daten eines Teils mit Firmenfarbe. Die Firmenflächen sind im Mesh von gleichfarbigen anderen Flächen unterscheidbar: Baut man das Teil mit zwei verschiedenen Firmenfarben (Parameter oder Rolle, Schnittstelle legt M fest), unterscheiden sich die beiden Meshes nur in der Farbe der Firmenflächen, Positionen und Normalen sind gleich, und mindestens 5 Prozent der Oberfläche wechseln die Farbe. | Unit-Test je Teil | Schnell |
| M-13 | Ohne Angabe einer Firma zeigt jedes Teil als Firmenfarbe die Rolle aus `procgen.ron` (`postkit.firm`, heute `mustard`); nirgends im Code der Spur steht ein Farbname oder Farbwert. | Unit-Test und Wächter aus M-05 | Schnell |
| M-14 | Jedes Teil der folgenden Tabelle hat die genannten Andockpunkte für Logo-Aufkleber. Jeder Punkt liegt auf einer ebenen Fläche: In einem Rechteck der genannten Mindestgröße (VORSCHLAG, als Daten in `procgen.ron`), zentriert um den Punkt und senkrecht zu seiner Normale, liegt die Oberfläche des Teils höchstens 0,03 m hinter dem Punkt, und kein Teil des Meshes ragt davor. Die Normale des Punkts zeigt vom Teil weg. | Unit-Test mit Strahlen im Raster von 5 cm über das Rechteck | Schnell |
| M-15 | Die Fläche unter einem Logo-Andockpunkt hat die Firmenfarbe oder eine einzige andere Farbe; sie ist nicht von einer Kante zwischen zwei Farben durchzogen. | derselbe Unit-Test: alle Treffer der Strahlen haben dieselbe Farbe | Schnell |
| M-16 | Blatt in zwei Firmenfarben. Ein Galerie-Lauf mit der Rolle `postkit.firm` auf `coral` und einer mit `sky_blue` (über eine Kopie von `procgen.ron` oder einen Schalter `--firm=<palettenfarbe>`, VORSCHLAG) ergibt zwei Blätter; auf beiden sind bei jedem Teil mit Firmenfarbe genau die Flächen aus M-11 umgefärbt. | Kontaktblatt, zwei Bilder nebeneinander, Prüfung an der Merkmalsliste je Teil | Integration |

Andockpunkte und Mindestflächen (Maße VORSCHLAG):

| Teil | Andockpunkt | Mindestfläche B × H |
| --- | --- | --- |
| Schalter | `socket_logo_front` mittig auf dem Farbband | 0,40 × 0,20 m |
| Briefkasten | `socket_logo_front` (vorhanden) | 0,25 × 0,25 m |
| Packstation, Bedienmodul | `socket_logo_front` über dem Bildschirm | 0,40 × 0,30 m |
| Rollbehälter | `socket_logo_front` auf einem Schild am Bügel | 0,30 × 0,15 m |
| Briefkiste | `socket_logo_front` an der Stirnseite | 0,20 × 0,10 m |
| Container | `socket_logo_left`, `socket_logo_right` (vorhanden) | 1,50 × 1,00 m |
| Fahne | `socket_logo_front`, `socket_logo_back` auf dem Tuch | 0,80 × 0,80 m |
| Firmenschild | `socket_sign`, `socket_sign_back` (vorhanden in `estate::company_sign`) | 1,00 × 0,60 m |
| Hülle | `socket_sign` über jeder Kundentür und an der Straßenseite auf dem Farbband | 2,00 × 0,60 m |

### Schalter

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| M-17 | `pg_post_counter`. Maße: Breite `postkit.counter_width` (2,0), Tiefe `postkit.counter_depth` (0,7), Plattenhöhe `postkit.counter_height` (1,0), je mit Abweichung höchstens 0,1 m; Gesamthöhe mit Bildschirm höchstens 1,6 m. Dreiecke höchstens 120. | Unit-Test `post_fittings_have_their_data_sizes_and_stand_on_the_ground` | Schnell |
| M-18 | Andockpunkte: `socket_staff` hinter dem Schalter (z kleiner 0), `socket_customer` davor (z größer 0), `socket_parcel` auf der Platte (y gleich Plattenhöhe, Abweichung 0,1 m). Der Abstand zwischen `socket_staff` und `socket_customer` beträgt 1,5 bis 2,5 m. Genau eine Stelle für Personal (die Spec: ein Bauteil mit einer Stelle). | Unit-Test | Schnell |
| M-19 | Materialien im GLB: Körper, Platte, Sockel, Bildschirm, Waage als Palettenmaterialien (heute `plaster_cream`, `wood`, `rock`, `shadow`, `metal`), das Farbband als `firm_primary`. Das Farbband bedeckt mindestens 15 Prozent der Frontfläche. | Unit-Test | Schnell |
| M-20 | Bildvergleich. Blatt mit Filter `pg_post_` neben dem Referenzbild „Postshop im Laden“ (fehlt, Spur R). Merkmale: niedriger Tresen mit überstehender Platte, ein Farbband in Firmenfarbe über die ganze Front, ein Bildschirm auf der Personalseite, eine Waage, kein Text, harte Kanten, eine Farbe je Fläche. | Kontaktblatt | Lang |

### Regal

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| M-21 | `shelf(kit, bays, levels)` für `bays` 1 bis 6 und `levels` 1 bis 6. Breite gleich `bays` × `postkit.shelf_bay` (1,0), Tiefe `postkit.shelf_depth` (0,5), Höhe gleich 0,1 + `levels` × `postkit.shelf_level` (0,5), je auf 0,001 m genau. | Unit-Test über alle 36 Kombinationen | Schnell |
| M-22 | Jedes Fach nimmt Pakete im 0,5-m-Zellenraster auf: lichte Breite je Feld mindestens 0,5 × 2 = 1,0 m abzüglich höchstens 0,06 m für Pfosten, lichte Höhe je Ebene mindestens die Höhe eines XL-Pakets (`ParcelTier::XL.size`, 0,5 m). Stand heute: 0,5 m Raster minus 0,04 m Boden ergibt 0,46 m, ein XL-Paket passt nicht; entweder steigt `postkit.shelf_level` oder das Kriterium wird per Rückfrage 3 anders entschieden. | Unit-Test | Schnell |
| M-23 | Das Regal liefert je Feld und Ebene die Stellfläche als Funktion oder Andockpunkt (VORSCHLAG `shelf_slot(kit, bay, level) -> [x, y, z]`, Oberkante des Bodens, Mitte des Felds), damit N Pakete dort ablegt; für jedes Feld liegt der Punkt innerhalb der Bounding Box und auf einem Boden (Abweichung 0,01 m). | Unit-Test | Schnell |
| M-24 | Dreiecke: `shelf(3, 4)` höchstens 260; je weiterem Feld oder weiterer Ebene höchstens 40 mehr; `shelf(6, 6)` höchstens 400 (Budget Innenausbau). Kein `firm_primary`. Bildvergleich mit referenzen/logistik/01-bauteile.jpg (Regale im ersten und zweiten Obergeschoss links): graue Stahlpfosten, helle Böden, vorn offen, keine Rückwand; Pakete auf dem Blatt in zwei Fächern zur Probe eingestellt. | Unit-Test, Kontaktblatt | Schnell, Lang |

### Briefkasten

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| M-25 | `pg_post_postbox`. Maße `postkit.postbox_width` × `postkit.postbox_height` × `postkit.postbox_depth` (0,5 × 1,3 × 0,4), Abweichung höchstens 0,05 m; die Grundfläche passt auf einen Gehwegplatz von 1 × 1 m. Dreiecke höchstens 120. | Unit-Test | Schnell |
| M-26 | Materialien: Körper und Dach `firm_primary`, Fuß, Einwurfschlitz und Leerungsschild als Palettenmaterialien (heute `rock`, `shadow`, `light`). Der Anteil der Firmenfarbe an der sichtbaren Oberfläche liegt bei mindestens 60 Prozent. | Unit-Test | Schnell |
| M-27 | Andockpunkte: `socket_logo_front` (M-14), `socket_slot` am Einwurfschlitz (VORSCHLAG, Ziel der Hand beim Einwerfen, Höhe 0,9 bis 1,2 m), `socket_plate` auf dem Leerungsschild (VORSCHLAG, Fläche mindestens 0,2 × 0,1 m für den Aufkleber der Leerungszeit). | Unit-Test | Schnell |
| M-28 | Bildvergleich. Blatt neben dem Referenzbild „Briefkasten und Abholung am Gehweg“ (fehlt, Spur R); bis dahin gegen referenzen/stadtbild/05-strasse-nah.jpg nur im Größenverhältnis: Der Briefkasten ist niedriger als eine Figur von 1,7 m und höher als der Abfalleimer im Bild. Merkmale: Kasten auf schmalem Fuß, überstehendes Dach, dunkler Schlitz vorn, helles Schild darunter, ganzer Kasten in Firmenfarbe. | Kontaktblatt | Lang |

### Hausbriefkasten

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| M-29 | `pg_house_mailbox`. Höhe `postkit.mailbox_height` (1,15) auf 0,001 m genau; Kasten höchstens 0,4 m breit und 0,2 m tief; die lichte Tiefe des Schlitzes ist kleiner als die kleinste Kante eines XS-Pakets (0,125 m), sodass nur Briefe passen. Dreiecke höchstens 60. | Unit-Test | Schnell |
| M-30 | Andockpunkt `socket_letter` am Schlitz mit Normale nach +Z. Kein `firm_primary` im GLB. Materialien heute `metal`, `roof_slate`, `shadow`. | Unit-Test | Schnell |
| M-31 | Der Hausbriefkasten passt an `socket_mailbox` jedes Hauses aus `building::house`: An diesem Punkt aufgestellt, schneidet seine Bounding Box weder die Hauswand noch ragt sie über die Grundstücksfront hinaus (Probe an den Galerie-Häusern `pg_house_*_free`). Bildvergleich: Nahbild „Zustellung an der Tür“ fehlt (Spur R). | Unit-Test, Kontaktblatt | Schnell, Lang |

### Packstationsmodul

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| M-32 | `locker_module(kit, console, layout)`. Maße `streetkit.locker_column` × `streetkit.locker_height` × `streetkit.locker_depth` (0,7 × 2,3 × 0,8), Abweichung höchstens 0,05 m in Breite und Höhe; Dach und Sockel dürfen in Z bis 0,15 m überstehen. Dreiecke je Modul höchstens 200. | Unit-Test | Schnell |
| M-33 | 1 bis 4 Module nebeneinander im Abstand der Modulbreite stoßen bündig aneinander: Die Seitenflächen liegen genau auf x = ±Breite/2, nichts ragt seitlich darüber, und die Gesamtbreite von n Modulen ist n × Modulbreite (0,001 m). | Unit-Test nach dem Muster der Brandwände | Schnell |
| M-34 | Materialien: Fachtüren `firm_primary`, Rahmen, Dach, Sockel und Bedienfeld als Palettenmaterialien; das Bedienmodul hat einen dunklen Bildschirm und `socket_logo_front`. Jede Fachtür ist ein eigenes Rechteck mit Fuge; die Zahl der Türen je `layout` ist über eine Funktion abfragbar (VORSCHLAG `locker_doors(layout) -> Vec<Stufe>`), damit Spur B und N die Fächer zuordnen. | Unit-Test | Schnell |
| M-35 | Bildvergleich mit referenzen/stadtbild/05-strasse-nah.jpg (Packstation in der Bildmitte unten). Merkmale: Wand aus Modulen mit Fachtüren verschiedener Größe in einer Akzentfarbe, grauer Rahmen und graues Dach, ein Modul mit Bildschirm, Höhe etwas über einer Figur (2,0 bis 2,5 m), keine Schrift. Blatt: vier Module in einer Reihe, davon eines Bedienmodul. | Kontaktblatt | Lang |

### Rollbehälter

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| M-36 | `pg_conv_roll_cage`. Maße `conv.cage_width` × `conv.cage_height` × `conv.cage_depth` (0,72 × 1,5 × 0,8); die Grundfläche liegt innerhalb von 1 × 1 m (Stellfläche nach der Spec). Das lichte Innenmaß des Meshes ist in jeder Achse mindestens so groß wie das Innenmaß des Rollbehälters in `content/units/`. | Unit-Test, Abgleich mit `content/units/` | Schnell |
| M-37 | Dreiecke höchstens 800 (Budget Anlagenteile). Andockpunkt `socket_load` auf dem Boden des Behälters. Drei Seiten Gitter, Front offen mit einem Bügel. Die Rollen berühren den Boden. | Test `conveyor_parts_stay_inside_their_cells_and_budget`, Unit-Test | Schnell |
| M-38 | Firmenfarbe: Bodenplatte und Bügel sind `firm_primary`; das Schild für das Logo trägt `socket_logo_front` (M-14). Rahmen und Gitter bleiben Palettenmaterialien. | Unit-Test | Schnell |
| M-39 | Bildvergleich mit referenzen/logistik/01-bauteile.jpg (Rollbehälter unten rechts am Hof) und referenzen/logistik/02-sortierzentrum-innen.jpg (unter dem Hochband und an den Toren). Merkmale: hoher Drahtkorb auf vier Rollen, helles Gitter, durch das Gitter sind Pakete zu sehen, Höhe unter einer Figur. Auf dem Blatt steht ein leerer und ein mit Paketen gefüllter Behälter. | Kontaktblatt | Lang |

### Briefkiste

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| M-40 | `letter_tray(kit, fill)`. Außenmaße genau die eines M-Pakets (`ParcelTier::M.size`, 0,5 × 0,25 × 0,25) auf 0,001 m; die Spec: eine Briefkiste belegt den Platz eines Pakets der Stufe M. Zwei Kisten lassen sich stapeln: flacher Rand oben, keine Geometrie über der Höhe 0,25 m. | Unit-Test (vorhanden, um Stapelprobe ergänzen) | Schnell |
| M-41 | `fill` 0 ergibt eine leere Kiste ohne Briefe, `fill` 1 eine volle; die Briefe ragen nie über den Rand; Werte unter 0 und über 1 werden begrenzt, ohne Absturz. Dreiecke höchstens 80. | Unit-Test | Schnell |
| M-42 | Materialien: Kiste `firm_primary`, Briefe Palettenmaterial (`light`). `socket_logo_front` an einer Stirnseite. Bildvergleich mit referenzen/logistik/01-bauteile.jpg (blaue und orange Kisten im ersten Obergeschoss): offene Kiste mit geraden Wänden in kräftiger Farbe; Abweichung: Die Kiste des Spiels ist kleiner (M-Paket) als die Sammelbehälter im Bild. | Unit-Test, Kontaktblatt | Schnell, Lang |

### Brieflinie

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| M-43 | `letter_line(kit, cells)` für `cells` 1 bis 8. Breite genau `cells` × 1,0 m, Tiefe `postkit.line_depth` (0,8), Tischhöhe `postkit.line_height` (0,9), Gesamthöhe Tisch plus `postkit.line_rack` (0,75); das Teil bleibt in seinen Zellen des 1-m-Rasters. | Unit-Test | Schnell |
| M-44 | Sortierfächer: Die Zahl der Fächer ist `postkit.line_rows` × gerundet(Breite / `postkit.line_hole`) und über eine Funktion abfragbar (VORSCHLAG `letter_line_holes(kit, cells)`); bei 2 Zellen und heutigen Werten 3 × 8 = 24. Jedes Fach ist vorn offen und mindestens 0,2 m breit. | Unit-Test | Schnell |
| M-45 | Andockpunkte `socket_staff` vor dem Tisch (z größer 0) und `socket_tray` auf der Tischplatte; auf `socket_tray` passt eine Briefkiste, ohne das Fachregal zu schneiden. Dreiecke: 2 Zellen höchstens 320, je Zelle höchstens 250 (Budget je Zelle wie bei den Förderteilen). Kein `firm_primary`. | Unit-Test | Schnell |
| M-46 | Bildvergleich: Referenzbild „Brieflinie mit Sortierfächern“ fehlt (Spur R, siehe unten). Merkmale auf dem Blatt: Tisch mit Stahlbeinen, darüber Fachregal aus Holz mit drei Reihen, eine Briefkiste auf dem Tisch, zwei Linien nebeneinander stoßen bündig. | Kontaktblatt | Lang |

### Container mit offener Tür

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| M-47 | `container_open(kit, seed, Ft20, paint, key, open)`. Bei `open` 0 ist das Mesh identisch mit `container(...)`. Der Körper hat ISO-Maße 6,058 × 2,591 × 2,438 m (Länge, Höhe, Breite aus `container.*`), Abweichung 0,01 m. Bei `open` 1 stehen beide Türflügel um `container.door_open_deg` (110 Grad) offen. | Tests `containers_have_iso_sizes` und `post_fittings…` | Schnell |
| M-48 | Bei `open` 1 ist der Laderaum sichtbar: Innenwände (Rolle `container.inside`) und Boden (`container.floor`) sind eigene Flächen, die lichte Öffnung ist mindestens 2,2 m breit und 2,2 m hoch, und das Innenmaß des Meshes ist in jeder Achse mindestens das Innenmaß des Containers in `content/units/`. Der Körper des offenen Containers steht genau dort, wo der geschlossene steht (gleiche Bounding Box ohne Türflügel). | Unit-Test | Schnell |
| M-49 | Die Türflügel sind eigene Teile mit Drehachse am Scharnier (wie `DoorLeaf` der Häuser), sodass N sie stufenlos öffnet; `open` zwischen 0 und 1 ergibt jeden Zwischenwinkel, die Flügel durchdringen den Körper in keiner Stellung. | Unit-Test in Schritten von 0,1 | Schnell |
| M-50 | Farbe: `paint: None` würfelt eine Farbe aus `container.paint` (Container in Palettentönen); mit Firmenangabe sind die Seitenwände und Türen `firm_primary`. `socket_logo_left` und `socket_logo_right` bleiben. Dreiecke höchstens 1.500. | Unit-Test, `small_pieces_stay_inside_the_prop_budget` | Schnell |
| M-51 | Bildvergleich mit referenzen/logistik/03-containerhafen.jpg (Stapel auf der Stellfläche) für Farbe und Proportion des geschlossenen Körpers; für die offene Tür fehlt das Bild „Packen eines Containers am Tor“ (Spur R). Merkmale: gerippte Seitenwände, Eckbeschläge, zwei Türflügel mit Verschlussstangen, dunkler Innenraum, Holzboden. | Kontaktblatt | Lang |

### Zaun, Schranke, Schiebetor

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| M-52 | `mesh_fence(kit, punkte)` entlang eines Linienzugs aus Punkten auf dem 1-m-Raster mit Richtungen 0, 45 und 90 Grad. Höhe `estate.fence_h` (2,0) auf 0,05 m, Pfosten im Abstand von höchstens `estate.fence_post` (2,0), ein Pfosten an jedem Knick und jedem Ende; der Zaun weicht seitlich höchstens 0,1 m vom Linienzug ab. Dreiecke höchstens 30 je Meter und höchstens 1.200 für 40 m. | Unit-Test, `estate_pieces_stay_small` | Schnell |
| M-53 | `barrier(kit, lane, open)` für Spurbreiten 3 bis 8 m. Bei `open` 0 liegt der Baum waagerecht in 0,9 bis 1,2 m Höhe und überspannt die Spur auf mindestens 95 Prozent; bei `open` 1 steht er senkrecht (Abweichung 5 Grad) und gibt die Spur ganz frei. Der Pfosten steht außerhalb der Spur. Dreiecke höchstens 200. | Unit-Test nach dem Muster `boom_gate_closes_the_lane_and_stands_upright_when_open` | Schnell |
| M-54 | Materialien: Zaun als Palettenmaterial (heute `conifer`), Schrankenbaum in zwei Palettenfarben im Wechsel (`estate.barrier_a`, `estate.barrier_b`), Pfosten `estate.barrier_post`. Kein `firm_primary` (Warnfarben bleiben für alle Firmen gleich). Der Baum ist ein eigenes Teil mit Drehachse am Pfosten. | Unit-Test | Schnell |
| M-55 | Bildvergleich mit referenzen/logistik/02-sortierzentrum-innen.jpg (Schranken an beiden Einfahrten, links oben und rechts unten) und referenzen/logistik/03-containerhafen.jpg (Zaun um den Zollhof unten rechts). Merkmale: rot-weiß gestreifter Baum an gelbem Pfosten; Stabgitterzaun mit Pfosten, durchsichtig, niedriger als ein Lkw. | Kontaktblatt | Lang |

### Fahne an der Einfahrt

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| M-56 | `pg_firm_flag`. Mast und Tuch in den Maßen aus `procgen.ron` (VORSCHLAG: eigene Schlüssel `firmflag.*` mit den Startwerten der Staatsflagge: Mast 7,0 m, Tuch 2,4 × 1,5 m); der Fuß des Masts belegt höchstens 1 × 1 m. Dreiecke höchstens 400. | Unit-Test, `small_pieces_stay_inside_the_prop_budget` (ID-Liste ergänzen) | Schnell |
| M-57 | Das Tuch ist ganz `firm_primary`, Mast und Knauf sind Palettenmaterialien. `socket_logo_front` und `socket_logo_back` liegen in der Tuchmitte auf beiden Seiten (M-14 gilt für das Tuch in Ruhe, Wind 0). | Unit-Test | Schnell |
| M-58 | Das Tuch weht zustandslos als Funktion von Zeit und Wind (wie `border::flag_cloth`): Gleiche Eingaben ergeben dasselbe Mesh, verschiedene Zeiten verschiedene Positionen, die Mastkante des Tuchs bleibt in jeder Stellung am Mast (Abweichung 0,01 m), und die Zahl der Dreiecke bleibt gleich. | Unit-Test nach dem Muster `flags_wave_with_time_but_stay_on_the_pole` | Schnell |
| M-59 | Die Firmenfahne ist von jeder Staatsflagge unterscheidbar: Sie hat kein Muster und kein Emblem aus `border::flag_design`, nur eine Farbfläche mit Aufkleberplatz. Bildvergleich: Referenzbild „Standort außen in Firmenfarbe“ fehlt (Spur R). Merkmale auf dem Blatt: heller Mast, einfarbiges Tuch in Firmenfarbe, in zwei Firmenfarben gezeigt. | Unit-Test, Kontaktblatt | Schnell, Lang |

### Stellflächen

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| M-60 | Vier Flächenarten als Bodenmarkierung: Rollbehälterplatz 1 × 1 m; Containerstellplatz, auf den ein 20-Fuß-Container (6,058 × 2,438 m) mit mindestens 0,2 m Rand je Seite passt, in ganzen Metern (VORSCHLAG 7 × 3 m); Fahrzeugstellplatz in der Größe aus `procgen.ron` je Fahrzeugklasse; Andockfläche vor einem Ladetor in Torbreite mal Wendetiefe aus `procgen.ron`. Jede Fläche füllt genau ihr Rechteck (0,01 m). | Unit-Test | Schnell |
| M-61 | Markierungen liegen flach, alle Normalen zeigen nach oben, Höhe über dem Boden gleich `road.paint_lift` über der vom Aufrufer genannten Höhe; nichts ragt über die Fläche hinaus. Mehrere Plätze nebeneinander teilen sich die Linie (keine Doppellinie). Dreiecke höchstens 40 je Platz. | Unit-Test nach dem Muster `town_markings_lie_flat_and_face_up` | Schnell |
| M-62 | Bildvergleich mit referenzen/logistik/02-sortierzentrum-innen.jpg (Stellplätze mit weißen Linien am Hof oben und rechts) und referenzen/logistik/03-containerhafen.jpg (gelbe Rahmen um die Containerblöcke). Merkmale: dünne helle Linien auf dunklem Belag, keine Schrift, Containerplätze mit Rahmenlinie. Kein `firm_primary`. | Kontaktblatt | Lang |

### Hülle aus Wandzügen: Wände und Ecken (Teil 2)

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| M-63 | Eingabe ist der Wandzug aus `engine/buildkit` (Punkte auf dem 1-m-Raster, Richtungen 0, 45, 90 Grad, Etagen mit Höhe, Öffnungen); `crates/procgen` bekommt dafür keine Abhängigkeit von `sim`. Für alle sieben Testwandzüge entsteht ein gültiges Mesh ohne Absturz. | Unit-Test, Wächter `engine_crates_do_not_depend_on_game_crates` | Schnell |
| M-64 | Jedes Wandstück steht genau auf seiner Achse: Die Außenfläche liegt um die halbe Wanddicke (aus `content/walls/` bzw. `procgen.ron`) neben der Linie, Abweichung 0,01 m; die Wandhöhe ist die Summe der Etagenhöhen. `shell_tower` ist 13,0 m hoch bis Oberkante Wand ohne Attika, `shell_hall` 12,0 m. | Unit-Test | Schnell |
| M-65 | Etagenhöhen von 3 m und von 3 bis 12 m in Schritten von 1 m werden je Etage getrennt umgesetzt; zwischen zwei Etagen liegt außen eine sichtbare Geschossfuge oder ein Gesims auf der Höhe der Decke (Abweichung 0,05 m). Bis zu vier Etagen. Eine fünfte Etage oder eine Höhe außerhalb von 3 bis 12 m liefert einen Fehlerwert statt eines Meshes. | Unit-Test | Schnell |
| M-66 | Ecken: An jeder Ecke mit 90 oder 45 Grad (Innenwinkel 90, 135, 225, 270 Grad) schließen die Wände ohne Spalt und ohne Überlappung, mit Gehrung oder Pfeiler. Prüfung: In einem waagerechten Schnitt auf halber Wandhöhe ist der Umriss von `shell_rect`, `shell_l` und `shell_oct` ein geschlossener Linienzug, und kein Dreieck einer Wand liegt im Inneren einer anderen. | Unit-Test (Schnitt, Kantenpaare) | Schnell |
| M-67 | Offene Enden (`shell_open`): Jedes freie Wandende hat eine geschlossene Stirnfläche; es entsteht kein Dach und kein Boden. | Unit-Test | Schnell |
| M-68 | Innenwände (`shell_hall`): Die Trennwand schließt bündig an die Außenwand an, ohne durch sie hindurchzuragen; sie hat kein Farbband und keinen Sockel. | Unit-Test | Schnell |
| M-69 | Aussehen nach der Spec: helle Wand (Rolle aus `procgen.ron`, Palettenfarben wie `hall.wall`), Sockel am Boden (Höhe aus Daten, heute `hall.plinth_h` 0,7), Farbband unter der Dachkante (Höhe aus Daten, heute `hall.band_h` 0,9) rund um das ganze Gebäude. Die Achsenteilung gliedert jede Wand in Felder mit einem festen Achsmaß aus Daten; ein Wandstück von n Metern hat gerundet(n / Achsmaß) Felder, mindestens eines. | Unit-Test (Farbanteile je Höhenband, Zahl der Pfeiler) | Schnell |

### Hülle: Öffnungen, Tore, Rampen (Teil 2)

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| M-70 | Fünf Öffnungsarten: Tür, Fenster, Rolltor, Ladetor mit Rampe, Schaufenster. Jede Öffnung sitzt an der Stelle und in der Größe, die der Wandzug nennt (ganze Meter Breite, Maße aus `content/walls/`), Abweichung 0,02 m; die Wand ist dort tatsächlich offen (ein Strahl durch die Mitte der Öffnung trifft nur Tür, Tor oder Glas, keine Wand). | Unit-Test | Schnell |
| M-71 | Türblatt und Rolltor sind eigene Teile: Türblätter als `DoorLeaf` mit Drehachse am Scharnier, das Rolltor mit einem Öffnungsgrad 0 bis 1, bei 1 ist die Durchfahrt in voller Breite und mindestens 90 Prozent der Höhe frei. Jede Tür liefert `socket_door` am Boden außen vor der Tür. | Unit-Test | Schnell |
| M-72 | Ladetor mit Rampe: Die Torschwelle liegt auf Lkw-Höhe (aus Daten, heute `hall.dock_h` 1,1), die Rampe ragt außen um das Maß aus Daten (heute `hall.ramp_reach` 2,4) vor, das Tor hat einen dunklen Dichtungsrahmen. Jedes Ladetor liefert `socket_dock_<i>` am Boden außen vor dem Tor und `socket_gate_<i>` in der Tormitte; die Nummern laufen in der Reihenfolge der Öffnungen im Wandzug. Bei `shell_hall` sind es sechs Paare im Abstand von 4,0 m. | Unit-Test nach dem Muster `halls_have_door_sign_and_places_for_trucks` | Schnell |
| M-73 | Schaufenster (`shell_shop`): Glasfläche als Palettenmaterial `glass`, Brüstung höchstens 0,5 m, darüber ein Schildband mit `socket_sign` und eine Markise aus `firm_primary`, die höchstens 1,8 m über den Gehweg ragt. Auch `socket_partner_1` und `socket_partner_2` sind vorhanden, wie bei den Läden der Stadt. | Unit-Test | Schnell |
| M-74 | Bildvergleich mit referenzen/logistik/02-sortierzentrum-innen.jpg (Torreihen oben und unten) und referenzen/stadtbild/02-industriegebiet.jpg (Hof und Torreihe). Merkmale auf dem Blatt `pg_shell_hall`: Torreihe in gleichem Abstand, dunkle Dichtungsrahmen, Rampen auf einer Höhe, Fensterband über den Toren, kein Tor schneidet den Sockel schief. | Kontaktblatt | Lang |

### Hülle: Dach, Firmenfarbe, Detailstufen, Budget (Teil 2)

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| M-75 | Dach aus dem Umriss: Für jeden geschlossenen Wandzug entsteht von selbst ein Flachdach mit Attika, das den Umriss genau füllt (Dachfläche gleich Fläche des Vielecks, Abweichung 1 Prozent; kein Punkt des Dachs außerhalb des Umrisses plus Attikadicke). Das gilt für Rechteck, L-Form und Achteck. Auf Wunsch ein flaches Satteldach bei rechteckigem Umriss; die Neigung kommt aus Daten. | Unit-Test (Flächenvergleich, Punkt-im-Vieleck) | Schnell |
| M-76 | Dachaufbauten sind eigene Teile und werden gesetzt, nicht gewürfelt: Solardach (`estate::solar_rows`) und Lüfter (`estate::roof_fan`) liegen ganz auf der Dachfläche innerhalb der Attika. | Unit-Test | Schnell |
| M-77 | Firmenfarbe der Hülle in drei getrennt wählbaren Stufen: nur Farbband, ganzes Dach, ganzes Gebäude (Wandflächen). Dafür sind Farbband, Wandflächen und Dachflächen im Mesh drei getrennte, einzeln ansprechbare Flächengruppen (im GLB drei Materialien mit den Namen `firm_band`, `firm_wall`, `firm_roof`, VORSCHLAG; Spur N färbt je nach Wahl der Firma um). Sockel, Tore, Fenster, Attikakante und Rampen gehören zu keiner der drei Gruppen. | Unit-Test: drei Meshes mit je einer umgefärbten Gruppe, Differenz betrifft nur diese Gruppe | Schnell |
| M-78 | Flächenanteile: Bei `shell_hall` wechseln mit „ganzes Gebäude“ mindestens 60 Prozent der Wandaußenfläche die Farbe, mit „ganzes Dach“ mindestens 85 Prozent der Dachfläche, mit „nur Farbband“ ein umlaufender Streifen von mindestens 0,5 m Höhe. | Unit-Test | Schnell |
| M-79 | Dreiecksbudget der höchsten Stufe (VORSCHLAG, siehe Rückfrage 5): je Etage das Hallenbudget nach Grundfläche aus `hall.small_area` und `hall.large_area` (bis 400 m² 1.500, bis 2.500 m² 3.000, darüber 4.500), für jede weitere Etage die Hälfte davon dazu. `shell_rect` höchstens 1.500, `shell_hall` höchstens 4.500, `shell_tower` höchstens 3.750. | Unit-Test nach dem Muster `halls_fill_their_footprint_and_stay_inside_the_budget` | Schnell |
| M-80 | Vier Detailstufen wie die Klasse `buildings` in `crates/client/world-style.ron` (`view_ranges`: 600 m, 2 km, 8 km, 40 km): voll; höchstens 50 Prozent der Dreiecke; Körper mit Dach, höchstens 15 Prozent; Blockkörper mit höchstens 40 Dreiecken. Jede Stufe hat dieselbe Bounding Box (Abweichung 0,3 m) und behält die drei Farbgruppen aus M-77, sodass ein ganz eingefärbtes Gebäude in jeder Stufe dieselbe Farbe zeigt. | Unit-Test nach dem Muster `a_simplified_house_keeps_its_shape_with_far_fewer_triangles` | Schnell |
| M-81 | Bildvergleich der Hülle. Blatt mit allen `pg_shell_*` in drei Fassungen (nur Farbband, Dach, ganzes Gebäude) neben referenzen/logistik/02-sortierzentrum-innen.jpg (helle Wände, Büroteil links, Flachdach) und referenzen/logistik/03-containerhafen.jpg (Halle unten rechts mit blauem Farbband unter der Dachkante). Für das ganz eingefärbte Gebäude und für den Baumodus fehlen Referenzbilder (Spur R). Merkmale: helle Wand, dunkler Sockel, Farbband unter der Dachkante, Flachdach mit Attika, keine scharfkantige Kiste (gefaste Ecken oder Pfeiler), keine flache Wand ohne Gliederung über mehr als das doppelte Achsmaß. | Kontaktblatt | Lang |
| M-82 | Übergangslösung bis Teil 2: M liefert in Teil 1 eine Funktion, die aus demselben Wandzug einfache Wandkörper in Zielgröße baut (Quader je Wandstück in voller Höhe, Flachdach als Platte, Farbe hell, keine Öffnungen als Geometrie). Bounding Box und Grundfläche stimmen mit M-64 und M-75 überein, sodass L und N ohne Umbau auf die fertige Hülle wechseln (gleiche Funktionssignatur). | Unit-Test über die sieben Testwandzüge | Schnell |

### Detailstufen der Bauteile

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| M-83 | Jedes Bauteil ist genau einer Sichtklasse aus `view_ranges` zugeordnet, und die Zuordnung steht als Daten bei M (VORSCHLAG: Tabelle in `procgen.ron` oder im Bericht, Feld `view_class`): Briefkasten und Packstation `street_furniture` (600 m, wie die Spec); Schalter, Regal, Briefkiste, Brieflinie, Rollbehälter, Hausbriefkasten `small_props` (250 m); Zaun, Schranke, Stellflächen-Markierung `fences` bzw. `markings`; Container `heavy_vehicles`; Fahne `street_furniture` (VORSCHLAG, siehe Rückfrage 4). | Unit-Test auf Vollständigkeit der Tabelle | Schnell |
| M-84 | Teile in Klassen mit nur einer Stufe (alle Bauteile außer Zaun, Container und Hülle) brauchen keine zweite Fassung. Für den Zaun gibt es eine einfache Fassung für 400 m bis 1,5 km mit höchstens 4 Dreiecken je Meter und gleicher Höhe; der offene Container wird jenseits von 250 m durch den geschlossenen ersetzt (gleiche Bounding Box des Körpers, M-48). | Unit-Test | Schnell |

## Übergreifend

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| M-85 | Determinismus: M-09 gilt für alle Teile; die Hülle zieht jeden Zufall (etwa Wandfarbe, wenn nicht vorgegeben) aus `Rng::for_object(welt_seed, art, schlüssel)`, und zwei verschiedene Schlüssel verschieben einander nicht. | Unit-Test | Schnell |
| M-86 | Keine Spiellogik und keine Texte: Die Dateien der Spur hängen nicht von `sim`, `protocol` oder `server` ab und enthalten keine sichtbaren Texte; Namen der Bauteile stehen in `locales/de/` und `locales/en/` bei den Spuren, die die Bauteile im Spiel anbieten. | `cargo tree -p procgen` im Wächter-Test, Sichtprüfung im Review | Schnell |
| M-87 | Erzeugungszeit: `cargo run --release -p procgen --bin pp-procgen -- bench --filter=<id>` meldet je Bauteil höchstens 1 ms und für `pg_shell_hall` höchstens 10 ms (VORSCHLAG, Messrechner von Keith). Die Summe aller Teile der Spur liegt unter 50 ms. Werte vor und nach der Änderung stehen in der Abschlussmeldung. | Messlauf `pp-procgen bench` | Integration |
| M-88 | Speicher und Bildrate: Die Summe der Dreiecke aller Bauteile der Spur in der Galerie (ohne Hülle) liegt unter 8.000 (Summe der Einzelbudgets dieser Datei rund 6.800); jedes GLB eines Bauteils ist kleiner als 100 kB, jedes GLB der Hülle kleiner als 400 kB. M ändert nichts an Tick oder Simulation; `perf.stats` und `pp-loadtest` sind für M nicht betroffen, die Bildrate mit gesetzten Teilen misst Spur N. | Unit-Test auf den Bericht | Schnell |
| M-89 | Testzeit: `cargo test -p procgen` bleibt mit allen neuen Tests unter 5 Sekunden Gesamtlaufzeit (ohne Übersetzen), kein einzelner Test der Spur über 1 Sekunde; keiner der Tests der Spur steht unter den 10 langsamsten des Workspace-Laufs. | Ausgabe von cargo-nextest | Schnell |
| M-90 | Galerie-Lauf und `cargo clippy -p procgen --all-targets` enden ohne Fehler und ohne Warnung; `content-check` bleibt grün. | Befehle wie genannt | Integration |
| M-91 | Der Skill `.claude/skills/prozedurale-welt/SKILL.md` nennt je Bauteil und für die Hülle eine Regel mit Maßquelle, Andockpunkten, Budget und Wächter-Test; jeder dort in Backticks genannte Pfad existiert. | vorhandener Wächter gegen veraltete Anleitungen in `crates/guards` | Schnell |
| M-92 | `docs/features.md` hat je einen Eintrag „Bauteile der Sendungskette per Code“ (Teil 1) und „Gebäudehülle aus Wandzügen“ (Teil 2) mit ihren Wächter-Tests. | Skill `zusammenfuehren`, Prüfung des Merge-Tors | Integration |
| M-93 | Kontaktblatt als Abnahmestück: Ein Blatt je Teil-Lieferung liegt unter `assets/contact-sheets/sheet_<datum>_sendungskette-bauteile.png` bzw. `…_sendungskette-huelle.png`, zeigt jedes Teil der Tabelle „Galerie-IDs“ genau einmal mit seiner ID als Beschriftung und liegt zusätzlich in zwei Firmenfarben vor (M-16). | Kontaktblatt, Zählung der Kacheln gegen die ID-Liste | Integration |

## Abnahme der Spur

- **Teil 1 (Bauteile) ist fertig,** wenn M-01 bis M-62 und M-82 bis M-93 erfüllt sind (M-92 und M-93 für Teil 1) und Keith das Kontaktblatt der Bauteile gesehen hat. Bildvergleiche, deren Referenzbild noch fehlt, werden gegen die Merkmalsliste abgenommen und nach Lieferung des Bilds durch Spur R nachgeholt.
- **Teil 2 (Hülle) ist fertig,** wenn zusätzlich M-63 bis M-81 erfüllt sind und das Kontaktblatt der Hülle in drei Farbfassungen vorliegt.
- Damit ist der Bauabschnitt M1 für die Zeile „Code“ der Tabelle „Neue Modelle und Bauteile“ nachgewiesen. Zur Verprobung trägt M die Formen bei, die Spur N in der Bilderfolge an den Stationen 2, 3, 5, 6, 7 und 11 zeigt (Schalter und Regal, Briefkasten, Rollbehälter, Container, Hausbriefkasten) und die Formen für Station 0 (Hülle).

## Rückfragen an Keith

1. **Was zeigt logistik/01-bauteile?** Die Spec nennt referenzen/logistik/01-bauteile.jpg als Vorbild für „Bauteile der Anlagen“. Das Bild ist ein Schnitt durch ein mehrstöckiges Verteilzentrum mit Regalen, Rollbehältern, Kisten, Toren und Wendeln. Schalter, Briefkasten, Hausbriefkasten, Packstation, Briefkiste, Brieflinie, offener Container, Zaun, Schranke und Fahne sind darin nicht zu sehen. Das zählt, weil die Abnahme von M ein Bildvergleich ist. Optionen: (a) ein freigestelltes Bauteilblatt wie fahrzeuge/01-fahrzeugblatt erzeugen lassen, (b) je Teil das Stationsbild abwarten, das Spur R ohnehin liefert. EMPFEHLUNG: (a), ein Blatt deckt alle Teile von M ab und passt genau zum Kontaktblatt.
2. **Ganzes Gebäude in Firmenfarbe: was genau wird gefärbt?** Die Spec sagt „das ganze Gebäude oder nur das Dach“. Offen ist, ob bei „ganzes Gebäude“ auch das Dach mitgefärbt wird und ob der Sockel hell bleibt. Das zählt für M-77 und M-78. Optionen: (a) drei unabhängige Schalter Farbband, Wand, Dach, die die Firma frei kombiniert, (b) drei feste Stufen. EMPFEHLUNG: (a); der Sockel, Tore und Fenster bleiben immer neutral, damit das Gebäude lesbar bleibt.
3. **Muss ein XL-Paket ins Regal der Annahmestelle passen?** Das Regal hat heute 0,5 m Ebenenabstand, mit Boden bleiben 0,46 m; ein XL-Paket ist 0,5 m hoch. Das zählt für M-22 und für das Lager in Spur B (Regalplätze in Zellen). Optionen: (a) Ebenenabstand auf 0,55 m, alle Stufen passen, (b) XL steht nur auf dem Boden oder im Rollbehälter. EMPFEHLUNG: (a), dann gilt eine Regel für alle Stufen.
4. **Wie groß ist die Fahne und wie weit ist sie zu sehen?** Die Spec nennt die Fahne als setzbares Bauteil ohne Maß. Vorschlag in M-56: wie die Staatsflagge (Mast 7 m, Tuch 2,4 × 1,5 m), sichtbar bis 600 m. Da die Firmenfarbe „überall sichtbar“ sein soll, käme auch eine größere Fahne (Mast 10 m) mit Sicht bis 1,5 km in Frage. EMPFEHLUNG: Mast 7 m und 600 m; für die Ferne sorgen Dach und Wand in Firmenfarbe.
5. **Dreiecksbudget der frei gebauten Hülle.** Für frei gezogene Gebäude gibt es kein Budget; die Hallen der Stadt haben 1.500, 3.000 und 4.500 Dreiecke je Größe. Vorschlag in M-79: dasselbe je Etage nach Grundfläche, jede weitere Etage die Hälfte dazu. Das zählt, weil ein Spieler beliebig große und verwinkelte Gebäude ziehen kann. Optionen: (a) Vorschlag wie M-79, (b) Budget je Meter Wand (etwa 25 Dreiecke je Meter und Etage). EMPFEHLUNG: (b) als harte Grenze je Wandstück und (a) als Richtwert für die Testwandzüge, weil nur (b) bei jeder Form greift.
6. **Tragen Rollbehälter und Briefkisten die Firmenfarbe?** „Firmenauftritt je Spur“ nennt Behälter ausdrücklich; die Referenzbilder zeigen Rollbehälter als blanke Drahtkörbe. Vorschlag in M-38 und M-42: beim Rollbehälter nur Bodenplatte, Bügel und Schild, bei der Briefkiste die ganze Kiste. EMPFEHLUNG: so übernehmen.

## Noch auszuarbeiten

1. **Ordnername `crates/procgen/src/site/`.** `procgen` reicht bereits `meshkit::site` als `procgen::site` weiter (Baustelle, Gerüst, Verfall). Ein eigenes Modul `site` in `crates/procgen` stößt damit zusammen. Vorschlag: Der Parallelplan nennt stattdessen `crates/procgen/src/chainkit/` (oder behält `post.rs` und ergänzt `shell.rs`); Spur 0 trägt den Namen ein. Die vorhandenen Teile liegen heute verstreut in `post.rs`, `street.rs`, `conveyor.rs`, `cargo.rs`, `estate.rs`, `border.rs`; ob M sie zusammenzieht oder nur ergänzt, sollte der Plan sagen, weil `estate.rs`, `street.rs` und `conveyor.rs` anderen Threads gehören.
2. **Materialname der Firmenfarbe bei Code-Teilen.** Der GLB-Schreiber (`engine/meshkit/src/glb.rs`) benennt Materialien nach der Palettenfarbe; die Firmenfarbe ist heute die Rolle `postkit.firm` und erscheint im GLB als `mustard`. Die Art-Style-Spec verlangt `firm_primary` und `firm_secondary`. Zu ergänzen: wie ein Mesh Firmenflächen kennzeichnet (eigener Palettenplatz oder Markierung je Dreieck), ob Code-Teile `firm_secondary` brauchen, und die drei Gruppen der Hülle (M-77). Das muss mit Spur N abgestimmt sein, bevor beide bauen.
3. **Schnittstelle zum Wandzug.** Die Spec nennt für die Hülle nur, was im Baukasten fehlt. Zu ergänzen: der genaue Eingabetyp aus `engine/buildkit` (Spur 0 und J), Wanddicke, Sockelhöhe und Achsmaß als Daten, Regeln für Wände, die an Nachbargebäude stoßen, und für Etagen mit kleinerem Umriss als die Etage darunter.
4. **Maße der Öffnungen und Stellflächen.** `content/walls/` ist noch leer. Zu ergänzen: Breite, Höhe und Brüstung je Öffnungsart, Größe von Containerstellplatz und Fahrzeugstellplatz im 1-m-Raster. Vorhanden ist `infra::loading_area` im 8-m-Raster der Terminals; ob Standorte der Firmen dasselbe Raster nutzen, ist offen.
5. **Sichtbare Zustände.** Die Spec sagt, was man sieht, sei der Zustand der Simulation, nennt aber für die Teile keine Zustandsbilder. Zu ergänzen: voller Briefkasten, offene Fachtür der Packstation, Füllgrad des Rollbehälters, geschlossener Rollbehälter (die Spec kennt „geschlossen“ als Behälterzustand), Paket auf dem Schalter. Für die Briefkiste gibt es den Füllgrad schon.
6. **Fächer der Packstation.** „Fächer je Stufe begrenzt“ braucht eine feste Zuordnung von Türgröße zu Paketstufe und die Zahl je Modul als Daten, die Mesh und Simulation gemeinsam lesen (M-34).
7. **Teile ohne Spur.** „Freies Bauen“ nennt Pförtnerhaus, Gleisanschluss, Solardach, Lüfter, Treppen und Aufzüge; die Zeile „Code“ der Modellliste nennt sie nicht. Pförtnerhaus, Solardach und Lüfter gibt es in `estate.rs`, Treppen in `conveyor.rs`. Der Plan sollte sagen, ob M sie auf Firmenfarbe und Raster prüft.
8. **Detailstufen kleiner Teile.** `zoomstufen-und-kamera.md` nennt Klassen, aber keine Zuordnung der neuen Teile; `view_models` liegt in `crates/client/world-style.ron` und gehört nicht M. M-83 schlägt die Zuordnung vor, eintragen muss sie der Besitzer der Datei.
9. **Markise und Schild am gemieteten Laden.** Dort ist die Hülle fest und gehört dem Häuser-Thread. Wer Markise und Schild dort mit `firm_primary` und Aufkleberfläche versieht, steht nicht im Plan.

## Fehlende Referenzbilder

Vorhanden und genutzt: logistik/01-bauteile, logistik/02-sortierzentrum-innen, logistik/03-containerhafen, stadtbild/02-industriegebiet, stadtbild/05-strasse-nah. Die Spec plant bei Spur R bereits „Postshop im Laden“, „Briefkasten und Abholung am Gehweg“, „Packen eines Containers am Tor“, „Zustellung an der Tür“ und „Baumodus“; sie werden hier nicht noch einmal verlangt, nur als Bedarf von M genannt. Dateinamen sind Vorschläge, die Nummern vergibt Spur R.

| Motiv | Beschreibung (was zu sehen ist, Tageszeit Mittag) | Zoombereich | Stilreferenz | Zielordner und Dateiname | Kriterien-IDs |
| --- | --- | --- | --- | --- | --- |
| Bauteilblatt der Sendungskette | freigestellt auf hellem Grund in einer Reihe mit einer Figur als Maßstab: Schalter mit Farbband, Regal mit Paketen, Briefkasten, Hausbriefkasten am Pfosten, Packstation aus vier Modulen, Rollbehälter leer und voll, Briefkiste mit Briefen, Brieflinie mit Fachregal, 20-Fuß-Container mit offenen Türen, Stück Stabgitterzaun, Schranke, Fahne am Mast; Firmenfarbe einheitlich Koralle | Straße | fahrzeuge/01-fahrzeugblatt, logistik/01-bauteile | referenzen/logistik/06-bauteilblatt-post.jpg | M-20, M-24, M-28, M-31, M-35, M-39, M-42, M-46, M-51, M-55, M-59 |
| Brieflinie mit Sortierfächern | Raum eines Briefzentrums im Schnitt: zwei Brieflinien nebeneinander, Personal sortiert aus Briefkisten in die Fächer, gestapelte Briefkisten, ein Rollbehälter mit Briefkisten | Straße | logistik/02-sortierzentrum-innen | referenzen/logistik/07-brieflinie.jpg | M-46 |
| Standort außen in Firmenfarbe | Halle mit Torreihe und Büroteil in drei Fassungen nebeneinander oder als drei Gebäude: nur Farbband, Dach in Firmenfarbe, ganzes Gebäude in Firmenfarbe; Einfahrt mit Zaun, Schranke, Firmenschild und Fahne in Firmenfarbe mit Logo | Stadt, Straße | stadtbild/02-industriegebiet, logistik/03-containerhafen | referenzen/logistik/08-standort-firmenfarbe.jpg | M-59, M-77, M-78, M-81 |
| Postshop im Laden (bei R geplant) | Schalter mit Schlange, Regal mit Paketen dahinter, Rollbehälter, Markise in Firmenfarbe | Straße | stadtbild/05-strasse-nah | vergibt Spur R | M-20, M-73 |
| Briefkasten und Abholung am Gehweg (bei R geplant) | Briefkasten in Kennfarbe am Gehweg, Postauto daneben | Straße | stadtbild/05-strasse-nah | vergibt Spur R | M-28 |
| Packen eines Containers am Tor (bei R geplant) | Container mit offenen Türen am Ladetor, Personal lädt Rollbehälter | Straße | logistik/02-sortierzentrum-innen | vergibt Spur R | M-51 |
| Zustellung an der Tür (bei R geplant) | Haustür mit Hausbriefkasten am Gartentor, Paket auf der Schwelle | Straße | stadtbild/04-vorort | vergibt Spur R | M-31 |
| Baumodus mit gezogenen Wänden (bei R geplant) | Hülle im Bau mit Wandstücken auf dem Raster, 45-Grad-Ecke, Raumstile | Straße | logistik/02-sortierzentrum-innen | vergibt Spur R | M-66, M-81 |
