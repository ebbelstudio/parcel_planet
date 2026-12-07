---
name: prozedurale-welt
description: Nutzen bei Arbeit an crates/procgen oder assets/pipeline/procgen.ron, also an Straßen, Zäunen, Hecken, Mauern, Masten, Laternen, Gleisen, Weichen, Feldern, Bodendecke, Flüssen, Brücken, Baustellen, Gerüsten, Verfall, Paketen, Containern, Ladeflächen, Kaimauern, Bahnsteigen, Start- und Landebahnen, Wolken, Rauch, Regen, Seegang oder Schiffsbewegung, Fahrbahnmarkierungen, Parkplätzen, Gehwegfugen, Ampeln, Gärten, Teichen, Pools, Keilspalten in Häuserzeilen, Dachaufbauten, Schornsteinen, Förderbändern, Weichen im Sortierzentrum, Rutschen, Wendelförderern, Teleskopbändern, Laufstegen oder Treppen. Trigger: prozedural, procgen, per Code erzeugt, Straßenbaukasten, Verfall, Baustelle, Seegang, Wellen, Schiff schaukelt, Kontaktblatt procgen, Ampel, Parkbucht, Schornstein, Klimagerät, Förderband, conveyor, Rutsche, Wendel, Teleskopband.
---

# Prozedurale Welt-Elemente

Crate `crates/procgen`, ohne Engine und ohne Abhängigkeit von `sim`. Liefert Mesh-Daten (Positionen, flache Normalen, Palettenindex je Ecke, Andockpunkte). Die Welt-Darstellung im Client wandelt sie in Bevy-Meshes um.

## Prüfen und Ansehen

```bash
cargo test -p procgen                                        # unter 1 Sekunde
cargo run -p procgen --bin pp-procgen -- gallery <ordner>    # alle Teile als glb plus report.json
node tools/procgen-sheet/sheet.mjs <ordner> <bild.png> [filter]   # Kontaktblatt (braucht npm ci in tools/asset-pipeline)
cargo run --release -p procgen --bin pp-procgen -- bench     # Erzeugungszeit je Teil
cargo run --release -p procgen --bin pp-procgen -- ships     # Heben, Stampfen, Rollen dreier Rümpfe bei Bft 2, 6, 10
```

## Regeln

- Farben nur als Rolle aus `assets/pipeline/procgen.ron`, die auf eine Palettenfarbe aus `assets/pipeline/palette.json` zeigt. Maße und Mengen stehen dort ebenfalls, nicht im Code. (Test: every_gallery_piece_is_valid_mesh_data, Kit::load prüft jede Palettenfarbe)
- Jeder Zufall kommt aus `Rng::for_object(welt_seed, art, schlüssel)`. Gleicher Seed ergibt dasselbe Bild. Ein Objekt darf die Zufallsfolge eines anderen nie verschieben. (Test: output_is_deterministic_per_seed, ground_cover_has_no_seams_between_tiles)
- Jeder neue Generator kommt in `gallery::pieces`. Dann läuft er in allen Tests mit, und jede fehlende Datenrolle fällt sofort auf. (Test: every_gallery_piece_is_valid_mesh_data)
- Nur Darstellung, kein Spielzustand. Wetter (Wind, Regen, Stürme) kommt aus der Sim über `weather.at` und `weather.storms`. Für den Seegang nimmt man `Ocean::set_weather` (Windstärke, Windrichtung in Grad). In der Stadtansicht zeigt Norden nach -Z und Osten nach +X. (Test: weather_wind_from_north_blows_south)
- Zeitabhängiges wie Rauch, Regen und Wolken ist zustandslos, als Funktion von t. Die Wellen sind eine Tessendorf-FFT (`sea::Ocean`, JONSWAP-Spektrum, zwei Kaskaden): aus Startwert und Zeit deterministisch, nur ein Windwechsel blendet über `sea.change_s` über. Schiffe sind starre Körper (`sea::ShipBody`, Auftrieb an 4×3 Rumpfpunkten), die pro Bild mit `step` fortgeschrieben werden. (Test: waves_are_deterministic_and_move_with_time, a_change_of_wind_builds_up_smoothly, ships_float_at_their_draft_in_calm_water, small_boats_move_more_than_container_ships, container_ships_visibly_rock_in_a_storm)
- Der Seegang ist für die Optik überhöht (`sea.height_scale`); Wellenhöhe je Windstärke steht in `sea.hs`. Die Physik der Schiffe nutzt dieselben Wellen wie der Shader. (Test: calm_sea_is_flat_and_storm_waves_match_their_height)
- Ein Schiff trägt genau die Container, die auf seinem Deck stehen: wie viele, steht in `content/vehicles` (`containers`), wo sie stehen in `crates/client/world-style.ron`. (Test: ships_match_their_models_and_the_container_ship_carries_sixteen)
- Gebäude kommen von Meshy nur im Zustand „fertig“. Baustelle, Gerüst und Verfall liefert `site` als Überlagerung aus der Bounding Box. Dazu kommt die Farbabdunkelung `Kit::darker`, die keine Farbe heller machen darf. (Test: decay_darkens_and_never_brightens)
- Pakete haben genaue DIN-A-Stufen auf dem 0,125-m-Raster, Container ISO-Maße. Terminal-, Bahn- und Flughafenflächen liegen auf dem 8-m-Raster (`infra.cell`). (Test: parcels_have_exact_din_sizes_and_label_sockets, containers_have_iso_sizes)
- Blumen baut der 3D-Thread (`nat_flower_*`). Hier gibt es nur ihre Platzierung in der Bodendecke. (nur Absprache)
- Kleine Teile wie Pakete, Laternen, Ampeln, Dachgeräte, Schornsteine, Bodendecke und Rauch bleiben im Budget für Requisiten (höchstens 400 Dreiecke). (Test: small_pieces_stay_inside_the_prop_budget)
- Stil wie die Meshy-Modelle: Freistehende Kästen baut man mit `Mesh::bevel_box` und Fase `bevel.wall`. Kacheln, die an Nachbarteile stoßen, bekommen keine Fase. Pakete haben je Stufe ein zusätzliches Detail: XS Streifen, S Etikett, M Klebekreuz mit Grifflöchern, L Eckschutz, XL Gurte. (Test: parcels_have_exact_din_sizes_and_label_sockets; sonst nur Absprache)
- Stadtbild-Teile liegen in `town`. Markierungen sind flach und zeigen nach oben, in der Höhe, die der Aufrufer angibt. Ampeln stehen an der rechten Ecke jedes Arms und blicken zum ankommenden Verkehr, ein Fahrer Richtung +Z hat +X links. Füllwände nehmen die Palettenfarbe der Nachbarfassade. (Test: town_markings_lie_flat_and_face_up, traffic_light_has_three_lamp_sockets_facing_traffic, gap_filler_fills_exactly_its_outline_in_the_facade_colour)
- Förderteile im Sortierzentrum liegen in `conveyor` auf dem 1-m-Raster. Der Fluss läuft nach +Z, `y = 0` ist der Hallenboden, und die Bandoberkante liegt auf `conv.level_height` mal Ebene plus `conv.belt_top`. Bänder stoßen bündig an der Zellkante an. Jedes Teil bleibt in seiner Grundfläche und im Budget von 800 Dreiecken je Teil bzw. 250 je Zelle. Steigungen werden nie steiler als `conv.max_slope`. Bewegung ist zustandslos: Mitnehmerleisten über `BeltRun::cleats`, Pakete über `BeltRun::point_at`, Schwenkarm und Teleskop als `Moving`. (Test: conveyor_belts_meet_at_cell_edges_on_the_level_height, conveyor_parts_stay_inside_their_cells_and_budget, conveyor_slopes_never_get_steeper_than_allowed, belt_cleats_move_with_time_and_repeat_after_one_pitch, telescope_slides_out_to_its_reach_and_back_inside, sorter_chutes_drop_to_the_floor_beside_the_belt)
