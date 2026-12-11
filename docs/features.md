# Feature-Register

Jedes fertige Feature steht hier mit den Dateien, die es trägt, dem, was nicht kaputtgehen darf, und den Tests, die das bewachen. Das Merge-Tor (`scripts/merge-to-main.sh`) nennt bei jedem Merge die Features, deren Dateien sich ändern. Wer ein Feature fertig baut, trägt es hier ein (Skill `zusammenfuehren`).

Format je Eintrag: Überschrift `## Name`, darunter die Zeilen `- Thread:`, `- Spec:`, `- Dateien:` (Pfade in Backticks, Ordner enden mit `/`), `- Darf nicht kaputtgehen:` und `- Wächter:` (Testnamen in Backticks). Ein Feature ohne Wächter-Test gibt es nicht: fehlt er, wird er geschrieben. (Wächter: `features_register_is_valid`)

## Deterministische Simulation und Prüfsumme
- Thread: Fundament
- Spec: `docs/specs/kommandos-und-events.md`
- Dateien: `crates/sim/src/game.rs`, `crates/sim/src/rng.rs`, `crates/sim/src/queue.rs`, `crates/protocol/src/hash.rs`, `engine/det/`
- Darf nicht kaputtgehen: gleicher Startwert ergibt dieselbe Welt und denselben Ablauf; Spielstände laden und laufen identisch weiter; die Prüfsumme ändert sich nur bewusst.
- Wächter: `same_seed_same_world_different_seed_different_world`, `golden_checksum`, `save_and_load_continue_identically`, `hash_is_stable_across_builds`, `sequences_never_change`

## Kommandos, Replays und Spielstände
- Thread: Fundament
- Spec: `docs/specs/kommandos-und-events.md`
- Dateien: `crates/server/`, `crates/protocol/src/command.rs`, `crates/protocol/src/replay.rs`
- Darf nicht kaputtgehen: Kommandos laufen in fester Reihenfolge; ein Replay reproduziert jeden Prüfpunkt; manipulierte Replays fallen auf.
- Wächter: `commands_run_in_tick_firm_arrival_order`, `replay_reproduces_every_checkpoint`, `tampered_replay_is_detected`, `saved_session_continues_like_the_original`, `command_binary_roundtrip`

## Einwohner mit Tagesplan
- Thread: Fundament
- Spec: `docs/specs/system-specs.md`
- Dateien: `crates/sim/src/citizens.rs`
- Darf nicht kaputtgehen: Einwohner folgen ihrem Tagesplan und wohnen in Häusern ihres Wohlstands; unbeobachtete Einwohner erzeugen keine Events.
- Wächter: `citizens_follow_their_daily_plan`, `citizens_live_in_homes_of_their_wealth_level`, `unwatched_citizens_emit_no_events`

## Geld, Fahrzeugkauf und Wartung
- Thread: Fundament
- Spec: `docs/specs/fuhrpark.md`
- Dateien: `crates/sim/src/game.rs`, `balance/`
- Darf nicht kaputtgehen: Geld entsteht und verschwindet nicht aus dem Nichts; Kauf ohne Geld wird abgelehnt.
- Wächter: `buying_vehicles_moves_money_and_rejects_when_broke`, `daily_maintenance_is_charged_and_money_is_conserved`, `price_tiers_and_bad_commands`

## Bandrechnung (engine/flow)
- Thread: Spur D Bandrechnung (Sendungskette)
- Spec: `docs/specs/sendungskette.md`
- Dateien: `engine/flow/`
- Darf nicht kaputtgehen: Erhaltung der Stückzahl (angenommen = im Netz + abgeholt + beim Umbau zurückgegeben); Durchsatz je Schritt als Bruch mit verfallendem Guthaben, kein Abschnitt übertrifft ihn; Rückstau wandert je Schritt einen Abschnitt, Zusammenläufe teilen reihum zu; Personalanteil senkt den Durchsatz anteilig; gleicher Lauf ergibt gleichen Hash, ob Schritt für Schritt oder übersprungen.
- Wächter: `d09_random_networks_1_to_25`, `d13_fractional_throughput`, `d21_chain_fills_up`, `d22_gap_travels_upstream`, `d25_merge_takes_turns`, `d31_to_d34_throughput_follows_staff`, `d42_blocks_and_single_steps_agree`, `d45_state_hash_is_pinned`, `single_feeder_shortcut_equals_round_by_round`

## Weltkugel und Gelände
- Thread: Weltkonzept
- Spec: `docs/specs/weltkugel.md`
- Dateien: `engine/planet/`, `crates/sim/src/land.rs`, `crates/sim/src/terrain.rs`, `content/worldgen/`
- Darf nicht kaputtgehen: gleicher Startwert ergibt denselben Planeten; Städte stehen auf trockenem Land; Wasser fließt bergab; ein Spielstand bringt seinen Planeten zurück.
- Wächter: `same_seed_same_world`, `towns_stand_on_dry_land_of_their_country`, `water_lies_below_its_banks_and_runs_downhill`, `a_save_game_brings_its_planet_back`, `terrain_is_deterministic_and_varied`, `towns_stand_on_land_and_the_sea_lies_below_it`

## Staaten, Grenzen und Verkehrsnetz
- Thread: Staaten
- Spec: `docs/specs/weltkugel.md`
- Dateien: `engine/planet/src/borders.rs`, `engine/planet/src/network.rs`
- Darf nicht kaputtgehen: Staaten ohne Exklaven; Straßen überqueren Grenzen nur an Übergängen; das Netz ist zusammenhängend; jeder Staat hat einen Hafen.
- Wächter: `countries_have_no_exclaves_and_every_cell_a_district`, `roads_cross_borders_only_at_crossings`, `network_is_whole_and_routes_add_up`, `every_country_has_a_port_on_its_shore`, `network_routes_and_facilities_can_be_asked`

## Zoll und Postzulassungen
- Thread: Staaten
- Spec: `docs/specs/system-specs.md`
- Dateien: `crates/sim/src/customs.rs`, `crates/sim/src/license.rs`, `balance/licenses.ron`
- Darf nicht kaputtgehen: Zoll wird je Sendung einmal fällig; Inland zahlt nie; Zulassungen gibt es nur im Ausland; unbezahlte Gebühren entziehen die Zulassung.
- Wächter: `a_shipment_through_a_third_country_pays_once`, `domestic_shipments_never_pay_even_across_a_neighbour`, `licences_are_sold_only_abroad_in_open_markets`, `unpaid_fees_revoke_the_licence_and_rebuying_costs_more`, `customs_clears_once_and_rights_follow_the_licence`

## Stadtgenerierung
- Thread: Stadtgenerierung
- Spec: `docs/specs/stadtgenerierung.md`
- Dateien: `engine/townkit/src/town/`, `crates/sim/src/world.rs`, `crates/sim/src/trig.rs`
- Darf nicht kaputtgehen: jede Stadt hat Straßen, Blöcke, Grundstücke und Häuser; jedes Grundstück ist ein Rechteck auf Punkten des Baurasters mit der Front an einer Straße (`engine/townkit/src/town/lots.rs`): aus ganzen Zellen, an einer Diagonale um 45° gedreht mit der Front an ihr und ihrem Abschnitt als Straße; ein Haus darf am Fußweg stehen, sein Grundstück (`on_path`) gehört dann zur nächsten befahrbaren Straße und hat keine Zufahrt; geschnitten nach dem, was die Stadt bauen will; Stadtpläne sind deterministisch; bebaute Blöcke sind voll; im Gewerbe- und Industriegebiet steht kein Wohnhaus, Industrie grenzt nie an einen Wohnblock; Hallen stehen nur im Gebiet, mit Ladeseite, der Supermarkt mit Vorplatz.
- Wächter: `cities_get_streets_blocks_plots_and_houses`, `street_layouts_are_deterministic_and_queryable`, `built_blocks_are_full_of_plots`, `city_buildings_list_every_building_of_the_city_once`, `zones_keep_homes_and_industry_apart`, `shops_move_into_ground_floors_and_houses_have_storeys`, `blocks_are_tiled_with_cell_rectangles`, `lots_become_plots_with_their_front_on_the_street`, `plots_stay_inside_their_block`, `parks_have_a_kind_and_entrances_on_their_streets`, `lots_keep_clear_of_a_cut_corner`, `plots_along_a_diagonal_street_face_it`, `plots_at_footpaths_belong_to_a_street_nearby`

## Straßennetz nach Stadtmustern
- Thread: Stadtmuster
- Spec: `docs/specs/stadtgenerierung.md`, Bericht `docs/berichte/stadtmuster-osm.md`
- Dateien: `engine/townkit/src/town/net.rs`, `engine/townkit/src/town/graph.rs`, `content/worldgen/default.ron` (Abschnitt streets.net), `tools/city-samples/`
- Darf nicht kaputtgehen: Straßen treffen sich als Einmündungen nahe am rechten Winkel; keine spitzen Einmündungen, keine Kreuzungen dicht nebeneinander, keine Stummel; Gewerbe- und Industriegebiete haben größere Blöcke; tiefe Blöcke im Kern teilt eine Gasse; Straßen tragen ihre Nutzung (Fußgängerzone ab 20.000 Einwohnern, Erschließungsstraßen im Gewerbe); Blockmaße kommen aus streets.net; der Generator bleibt mit `dump_city_samples` gegen echte Orte messbar.
- Wächter: `streets_meet_in_junctions_close_to_square`, `streets_have_no_odd_junctions`, `estates_have_larger_blocks`, `core_blocks_are_shallow`, `streets_are_marked_by_use`


## Straßennetz im Kugelraster
- Thread: Stadtmuster
- Spec: `docs/specs/stadtgenerierung.md` (Abschnitt „Straßennetz im Kugelraster“), Konzept `docs/konzepte/bauraster.md`
- Dateien: `engine/townkit/src/town/net.rs`, `engine/townkit/src/town/graph.rs`, `engine/townkit/src/town/geom.rs`, `content/worldgen/default.ron` (Abschnitt streets.net)
- Darf nicht kaputtgehen: Jede Straße läuft entlang einer Rasterlinie und belegt ganze 2-m-Zellen; das Bauland jedes Blocks ist ein Rechteck aus ganzen Zellen; zwei Einmündungen in dieselbe Straße liegen genau gegenüber oder mindestens 32 m auseinander; blind enden nur Hauptstraßen; `Graph::cell_blocks` liefert je Block Rechteck und Straßenklasse je Seite. Diagonalen (in den Daten noch abgeschaltet): Straßen unter 45° von einer Marktecke, Blöcke daneben mit genau einer abgeschrägten Ecke in ganzen Zellen.
- Wächter: `streets_run_along_the_grid_in_whole_cells`, `junctions_keep_apart_and_only_main_roads_end_blind`, `blocks_are_rectangles_of_whole_cells`, `faces_of_a_grid_are_rectangles_of_cells`, `diagonals_cut_corners_off_rectangles_of_cells`, `a_diagonal_cuts_a_corner_off_a_block`, `the_net_is_loosened_up_outside_the_core`, `a_block_around_a_bend_comes_in_rectangles`, `a_block_around_a_cul_de_sac_comes_in_rectangles`, `a_block_at_the_corner_of_a_square_is_cut`
- Nahtstraße (09.12.2026): kein Bauland und keine Straße über eine Naht des Kugelrasters, auf der Naht läuft eine Straße; Wächter `a_street_runs_along_a_seam_and_no_land_lies_across_it`
- Aufgelockertes Netz (09.12.2026): außerhalb des Kerns Sackgassen mit Wendeplatz und Fußweg (Nutzung footpath), zusammengelegte Blöcke in L- und T-Form aus Zellrechtecken, kleine Plätze im Kern; alles auf Rasterlinien

## Wetter
- Thread: Weltkonzept
- Spec: `docs/specs/weltkugel.md`
- Dateien: `crates/sim/src/weather.rs`
- Darf nicht kaputtgehen: Wetter ist eine reine Funktion von Startwert, Ort und Zeit; Stürme ziehen; Wechsel werden gemeldet.
- Wächter: `weather_is_deterministic_bounded_and_follows_the_biome`, `storms_move_and_raise_the_wind`, `weather_changes_are_reported_and_queryable`

## HUD und Rangliste
- Thread: HUD
- Spec: `docs/specs/ui-designsystem.md`
- Dateien: `crates/client/src/hud.rs`, `crates/sim/src/score.rs`, `balance/ranking.ron`
- Darf nicht kaputtgehen: Rangliste nach bestätigter Formel; gehortete Pakete bringen nichts; der eigene Platz wird richtig gezeigt; die Uhr zeigt die Ortszeit der gezeigten Stadt mit Zeitzone, darunter die Weltzeit.
- Wächter: `balance_sheet_and_ranking`, `hoarding_parcels_earns_nothing`, `own_place_below_the_top_three`, `progress_towards_the_next_place`, `the_clock_shows_the_local_time_of_the_shown_city`

## Minimap als politische Karte
- Thread: Staaten
- Spec: `docs/specs/weltkugel.md`
- Dateien: `crates/client/src/world/minimap.rs`
- Darf nicht kaputtgehen: Staaten färben ihr Land, Grenzen als Bänder, Norden oben, Klicks treffen die nächste Stadt.
- Wächter: `countries_tint_their_land_and_borders_become_ribbons_facing_outwards`, `face_centres_are_the_axes_and_north_is_up`, `clicks_hit_the_globe_and_pick_the_nearest_city`

## Stadtansicht: Straßen, Grundstücke, Blöcke
- Thread: Welt
- Spec: `docs/specs/stadtgenerierung.md`
- Dateien: `crates/client/src/world/streets.rs`, `crates/client/src/world/plots.rs`, `crates/client/src/world/blocks.rs`, `crates/client/src/world/roads.rs`, `crates/client/src/world/poly.rs`, `crates/client/src/world/parked.rs`, `crates/client/src/world/trip.rs` Die Mittellinie ist einfach: gestrichelt als Regel, durchgezogen vor Kreuzungen und in engen Kurven, auf vierspurigen Straßen durchgehend.
- Darf nicht kaputtgehen: Straßen aus `city.streets` mit runden Bordsteinecken; in Kurven bleibt die Fahrbahn so breit wie auf der Geraden, auch wo zwei Straßenklassen im Knick aufeinandertreffen (Außenkante als Bogen um die innere Bordsteinecke); blinde Straßen enden im Wendekreis; kein Gelände scheint durch Straßen und Höfe; geparkte Autos nur aus `city.cars` auf freien Plätzen ihres Gebäudes, am Straßenrand auf dem Stellplatz der Simulation (`city.parking`) längs zur Fahrtrichtung, die Buchtlinien und die Randlinie des Parkstreifens nur an diesen Stellplätzen (nie über Zebrastreifen), Autos in der Garage unsichtbar; fahrende Autos folgen `car.trip`; Busse fahren rechts auf ihrer Spur, auf schmalen Straßen so weit rechts, wie die Fahrbahn erlaubt, nie mit einer Seite auf dem Gehweg, und biegen im Bogen ab (Selbstprüfung `world.stats` → `lanes.paths`); Nachbarn teilen einen Zaun; Blockinneres ist Wiese mit Bäumen.
- Wächter: `curb_corners_are_arcs_from_edge_to_edge`, `turning_circles_leave_the_way_in_open`, `corners_a_street_bends_round_are_brought_back_inside_the_curve`, `unfolding_drops_spikes_and_crowded_points`, `conformed_faces_keep_their_area_and_each_lie_in_one_terrain_triangle`, `cars_take_free_places_and_give_them_back`, `parked_cars_stand_on_the_stands_of_the_game_facing_their_heading`, `bay_lines_are_painted_only_at_the_ends_of_the_given_bays`, `a_point_beside_a_path_has_its_distance_along_and_its_side`, `no_vehicle_touches_the_sidewalk_also_on_narrow_curved_streets`, `offset_stays_the_same_where_a_path_runs_straight_through_a_node`, `vehicles_turn_through_a_curve_not_on_the_spot`, `parking_bays_lie_between_the_painted_lines_also_in_bends`, `centre_lines_are_dashed_and_solid_only_before_junctions_and_in_bends`, `main_roads_have_a_single_centre_line_not_a_double_one`, `parking_strip_lines_run_only_from_the_first_to_the_last_bay_of_their_side`, `cars_follow_their_planned_pieces_and_wait_at_the_end`, `only_parked_cars_stand`, `neighbours_share_one_fence_and_houses_cut_it`, `the_inside_of_a_housing_block_is_meadow_with_trees_clear_of_the_plots`, `network_reads_metres_widths_and_skips_planned_streets`, `bends_between_two_kinds_of_street_keep_their_width_on_the_outside`

## Stadtansicht: Fußgänger und Ampeln
- Thread: Welt
- Spec: `docs/specs/strassenverkehr.md`
- Dateien: `crates/client/src/world/walk.rs`, `crates/client/src/world/agents.rs`, `crates/client/src/world/signals.rs`
- Darf nicht kaputtgehen: Fußgänger folgen den Abschnitten aus `citizen.walk` (aus der Tür, Gehweg, Warten an der Ampel mit Blick über die Straße, Zebrastreifen, zum Auto, hinein); im Auto ist die Figur unsichtbar und das Auto fährt; Fahrer und Busfahrgäste gehen zu Fuß zum Fahrzeug und vom Fahrzeug; jede gezeichnete Ampel folgt dem Phasenplan aus `junction.signals` ihres Arms (rot, gelb am Ende der Grünzeit, grün), Selbstprüfung `world.stats` → `view.signals` (`drawn` gleich `following`).
- Wächter: `figures_follow_their_legs_and_wait_facing_the_crossing`, `citizens_at_home_have_no_walk`, `lights_show_green_then_amber_and_all_red_while_the_junction_clears`, `drawn_lights_follow_the_nearest_junction_and_the_arm_they_stand_on`, `dark_traffic_light_has_the_same_sockets_and_no_lit_lens`

## Code-Häuser im Stadtbild
- Thread: Stadtbild
- Spec: `docs/specs/art-style-und-modell-pipeline.md`
- Dateien: `crates/client/src/world/mod.rs`, `crates/client/src/world/plots.rs`, `crates/client/src/world/blocks.rs`, `crates/client/src/world/cover.rs`, `crates/client/world-style.ron`
- Darf nicht kaputtgehen: Code-Häuser und Meshy-Modelle stehen gemischt (Anteil `code_houses.percent`); ein Zeilenende ist immer ein Code-Haus; eine Hausseite ohne angebauten Zeilennachbarn (fehlt, freistehend, niedrig, Zeile knickt) ist offen und mit Fenstern statt Brandwand; Höfe zentraler Blöcke sind Rasen ohne Überlappung mit Grundstücken; Parkhöfe enden wenige Meter hinter dem Haus, gepflasterte Höfe sind versiegelte Innenhöfe bis zur Hinterkante (Mülltonnen, Fahrradständer, Wäscheleine, höchstens ein Baum in der Baumscheibe oder ein kleines Beet); jedes Meshy-Gebäude zeigt mit der Tür zur Straße (geprüft in `fronts_checked` oder gedreht über `model_turn_deg`); Parkhöfe sind zu den Nachbarn mit Hecken abgegrenzt, gepflasterte Höfe mit Mauern; kein Baum, Schuppen oder Requisit steht im Straßenraum (Haus- zu Hauslinie), Selbstprüfung `world.stats` → `in_street`; ein Laden, Kiosk oder eine Werkstatt im Erdgeschoss (`ground_building` des Grundstücks) ist kein eigenes Haus, das Wohnhaus darüber baut der Baukasten mit Laden unten (`ground_trades` in `world.stats`); Hallen (Werkstatt, Lager, Fabrik, Supermarkt) baut der Baukasten mit Ladehof zur Seite aus `hall_yard`, ihr Grundstück ist gepflastert ohne Garten und Hecke, mit Parkplatz wo Platz ist (Supermarkt vor der Glasfront; `halls`, `forecourts` in `world.stats`); Gärten und die langen Gärten hinter gepflasterten Höfen reichen bis zur Hinterkante des Grundstücks und tragen Alltagsdinge ohne Überlappung: Mülltonnen an der Hintertür, Wäscheleine, Gemüsebeete in tiefen Gärten, Holzstapel am hinteren Zaun. Stellplätze der Betriebe (`stalls` aus `city.plots`) werden gezeichnet, nie mehr als verlangt: Betrieb mit Zufahrt als Parkplatz hinter dem Haus, sonst Buchten vor dem Haus (längs der Bordkante, wenn der Vorgarten flach ist), Hallen auf dem Hof mit Zufahrt zur Straße oder längs der Halle; der Streifen des Hallenparkplatzes ist bis zur Grundstückskante asphaltiert, damit Nachbarparkplätze ineinander übergehen (`stalls` in `world.stats`: wanted, drawn, drives).
- Wächter: `paved_yards_are_sealed_courtyards_to_the_back_edge_with_bins_and_bikes` (Innenhöfe), `business_stalls_are_drawn_behind_in_front_or_beside_the_hall_never_more_than_wanted` (Stellplätze), `long_back_gardens_get_bins_a_washing_line_and_beds_inside_the_plot` (Hinterhöfe), `hall_plots_are_paved_with_a_car_park_where_there_is_room` (Hallen), `street_space_holds_the_whole_width_and_nothing_beside_it` (Straßenraum), `style_parses_and_uses_only_palette_colours` (Fronten), `neighbours_share_one_fence_and_houses_cut_it` (Hecken), `grid_plots_with_a_cut_corner_keep_yard_and_fences_inside` (Grundstücke im Kugelraster mit 45°-Schnittecke), `a_code_house_opens_the_side_where_the_plot_has_no_neighbour`, `a_row_house_beside_a_detached_neighbour_opens_that_side`, `the_inside_of_a_housing_block_is_meadow_with_trees_clear_of_the_plots`, `a_line_cuts_a_polygon_into_two_parts_that_add_up`

## Meer, Seegang und Schiffe
- Thread: Wasser
- Spec: `docs/specs/art-style-und-modell-pipeline.md`
- Dateien: `engine/meshkit/src/sea.rs`, `crates/client/src/world/sea.rs`, `crates/client/src/world/water.wesl`, `crates/client/src/world/water_prepass.wesl`
- Darf nicht kaputtgehen: Wellen deterministisch, Schiffe schwimmen auf ihrem Tiefgang, Containerschiffe tragen genau ihre sichtbare Ladung, beide Shader nutzen denselben Wellencode.
- Wächter: `fft_matches_a_direct_sum`, `ships_float_at_their_draft_in_calm_water`, `ships_carry_exactly_their_deck_load`, `ships_match_their_models_and_the_container_ship_carries_sixteen`, `shared_wave_code_is_identical_in_both_shaders`

## Prozedurale Welt-Elemente
- Thread: Procgen
- Spec: `docs/specs/art-style-und-modell-pipeline.md`
- Dateien: `crates/procgen/`, `assets/pipeline/procgen.ron`
- Darf nicht kaputtgehen: alle Galerie-Teile sind gültige Meshes im Budget, Ausgabe deterministisch, Pakete in DIN-Größen, Container in ISO-Größen, Bänder und Laternen entlang von Linien mit doppelten Punkten liegen flach und stehen seitlich.
- Wächter: `every_gallery_piece_is_valid_mesh_data`, `output_is_deterministic_per_seed`, `roads_lie_flat_over_repeated_points`, `narrow_streets_keep_room_for_a_car_each_way_and_narrow_their_sidewalks`, `streets_have_gully_grates_in_both_gutters_and_manholes_in_the_lane`, `lamps_stand_beside_a_line_with_repeated_points`, `parcels_have_exact_din_sizes_and_label_sockets`, `containers_have_iso_sizes`

## Gebäudebaukasten
- Thread: Gebäudebaukasten
- Spec: `docs/specs/art-style-und-modell-pipeline.md`
- Keith: „pbernimm von dem aktuellen hauscode code so viel wie du nötig hälst, alles andere wird gelöscht“, 10.12.2026; der Meshy/Tripo-Modulbaukasten (`modkit`) ist damit entfallen
- Dateien: `engine/housekit/`, `crates/procgen/src/building.rs`, `assets/pipeline/houses/`, `tools/procgen-sheet/house_views.py`, `tools/procgen-sheet/house_compare.sh`, `tools/procgen-sheet/street.mjs`
- Darf nicht kaputtgehen: Häuser und Läden entstehen aus Grundstück und Startwert immer gleich, Brandwände sind bündig auf der Grundstücksbreite, Fronten haben Relief, Dreiecksbudget, Andockpunkte für Tür, Briefkasten und Ladenschild. Jedes Haus ist eine Beschreibung (`Spec`), die drei Referenzhäuser liegen als RON-Dateien vor und bauen sich zu ganzen Häusern; Grundflächen rasten auf ganze Zellen des Kugelrasters ein.
- Wächter: `the_reference_houses_build_from_their_descriptions`, `code_house_lots_snap_to_whole_grid_cells`, `houses_differ_by_key_and_repeat_by_seed`, `party_walls_are_flush_and_rows_stand_wall_to_wall`, `houses_stay_inside_the_building_budget_and_fronts_have_relief`, `houses_have_door_and_mailbox_and_shops_a_sign`, `corner_houses_dress_the_side_on_the_second_street`, `detached_homes_have_gabled_roofs_as_a_rule`, `door_leaves_are_parts_of_their_own_hinged_at_the_side`, `the_side_to_the_yard_is_dressed_too`, `houses_work_at_the_sizes_measured_in_real_towns`, `sheds_fill_their_footprint_and_stay_small`

## Hallen für Gewerbe und Industrie
- Thread: Gebäudebaukasten
- Spec: `docs/specs/art-style-und-modell-pipeline.md`
- Dateien: `crates/procgen/src/industry.rs`
- Darf nicht kaputtgehen: Werkstätten, Lagerhallen, Fabriken und Supermärkte entstehen in jeder Breite und Tiefe aus Grundfläche und Startwert immer gleich, füllen ihre Grundfläche, bleiben im Dreiecksbudget und haben Andockpunkte für Tür, Firmenschild, Ladetore und Schornsteinrauch.
- Wächter: `halls_differ_by_key_and_repeat_by_seed`, `halls_fill_their_footprint_and_stay_inside_the_budget`, `halls_have_door_sign_and_places_for_trucks`

## Industriegebiete: Grundstücke, Zäune, genutzte Höfe
- Thread: Industriegebiete authentischer machen
- Spec: `docs/specs/stadtgenerierung.md`
- Dateien: `crates/procgen/src/estate.rs`, `crates/procgen/src/industry.rs`, `crates/client/src/world/estate.rs`, `engine/townkit/src/town/lots.rs`, `assets/pipeline/procgen.ron`
- Darf nicht kaputtgehen: Hallengrundstücke sind Rechtecke rechtwinklig zur Straße und reichen bis zur Blockmitte, keine Keile; jedes Hallengrundstück (außer Supermarkt) hat einen Stabgitterzaun mit Tor oder Schranke an der Zufahrt, große Werke ein Pförtnerhaus, alle ein Firmenschild; Höfe mit Rampen haben mindestens einen Lkw, Höfe mit Toren oft einen Lieferwagen; Lkw, Auflieger, Container und Gitterboxen bleiben im Hof, aus der Zufahrt und von der Halle weg; vor der Halle ein Grünstreifen mit Baumreihe, unbebaute Reste im Gebiet sind Rasen mit Bäumen (`world.stats` → `view.estate`).
- Wächter: `hall_plots_are_rectangles_square_to_the_street`, `estate_yards_hold_trucks_and_stock_inside_and_off_the_drive`, `estate_pieces_stay_small`, `estate_plots_are_fenced_with_a_gate_and_their_yards_are_in_use`, `leftover_estate_land_is_green_with_trees`, `halls_fill_their_footprint_and_stay_inside_the_budget`

## 3D-Modelle und Asset-Versionen
- Thread: 3D-Assets
- Spec: `docs/specs/art-style-und-modell-pipeline.md`
- Dateien: `assets/models/`, `crates/content/src/assets.rs`, `crates/client/src/world/models.rs`, `tools/asset-pipeline/`
- Darf nicht kaputtgehen: die höchste Modellversion gewinnt; Modellnamen folgen dem Schema; fehlende Modelle sind im strengen Modus Fehler.
- Wächter: `highest_version_wins`, `strict_assets_turns_missing_models_into_errors`, `vehicle_models_follow_the_naming_scheme`, `citizen_models_fit_sex_and_role`

## Datendateien und Inhaltsprüfung
- Thread: Fundament
- Spec: `docs/specs/content-daten.md`
- Dateien: `crates/content/`, `content/`, `balance/`
- Darf nicht kaputtgehen: die Daten im Repo sind gültig; Fehler nennen Datei, Zeile und Feld; neue Fahrzeugtypen brauchen keinen Code.
- Wächter: `repository_data_is_valid`, `broken_reference_names_file_line_entry_field`, `new_vehicle_type_needs_no_code`, `fuel_and_service_values_must_be_consistent`

## Übersetzungen
- Thread: Fundament
- Spec: `docs/specs/lokalisierung.md`
- Dateien: `engine/l10n/`, `locales/`
- Darf nicht kaputtgehen: jeder Text in Deutsch und Englisch; Sprache wechselt ohne Neustart; fehlende Schlüssel sind sichtbar statt tödlich.
- Wächter: `missing_english_key_fails`, `switches_language_without_restart`, `every_ui_text_has_both_languages`, `used_text_keys_exist_in_all_languages`

## UI-Kit und Tokens
- Thread: UI-Kit
- Spec: `docs/specs/ui-designsystem.md`
- Dateien: `engine/ui_kit/`, `crates/client/tokens.ron`, `crates/client/src/tokens.rs`, `crates/guards/tests/ui.rs`
- Darf nicht kaputtgehen: keine festen Farben oder Texte im Code; Tokens gültig und lesbar; UI-IDs eindeutig.
- Wächter: `no_hard_coded_colors_or_texts`, `builtin_tokens_are_valid`, `body_text_is_readable`, `tree_reports_missing_and_duplicate_ids`

## Testschnittstelle ohne Fenster
- Thread: Testschnittstelle
- Spec: `docs/specs/testschnittstelle-und-logs.md`
- Dateien: `engine/control/`, `crates/headless/`, `crates/tools/`, `engine/telemetry/`, `crates/protocol/error-codes.ron`, `crates/client/src/control.rs`
- Darf nicht kaputtgehen: ein Spieltag ohne Fenster spielbar; Abstürze schreiben einen Bericht mit Replay; jeder Fehlercode steht im Katalog; der Client ist über den Steuerport bedienbar.
- Wächter: `play_a_day_without_help`, `intentional_crash_is_reproduced_from_its_report`, `panic_writes_report_with_replay`, `all_rpc_error_codes_are_in_the_catalog`, `game_catalog_is_valid`, `finance_panel_opens_by_click_over_the_control_port`

## Wiederverwendbare Engine-Crates
- Thread: Engine
- Spec: `.claude/skills/engine-crates/SKILL.md`
- Dateien: `engine/`, `crates/guards/tests/workspace.rs`
- Darf nicht kaputtgehen: Crates unter `engine/` hängen an keiner Spiel-Crate; Zufallsfolgen bleiben bitgleich; Spiel-Fehlercodes kommen über `Catalog::add_codes` herein.
- Wächter: `engine_crates_do_not_depend_on_game_crates`, `sequences_never_change`, `reference_values_never_change`, `merge_sorts_and_rejects_codes_in_two_lists`

## Merge-Tor und Aufräumen
- Thread: Schutz gegen zurückgedrehte Features
- Spec: `CLAUDE.md`
- Dateien: `scripts/merge-to-main.sh`, `scripts/merge_check.py`, `scripts/githooks/`, `scripts/clean-targets.sh`, `docs/features.md`
- Darf nicht kaputtgehen: main bewegt sich nur über das Tor; das Register bleibt gültig; Aufräumen löscht keine ignorierten Dateien ohne Sicherung.
- Wächter: `features_register_is_valid`, `merge_gate_is_wired`

## Straßenverkehr: Spuren, Routen, kein Durchfahren
- Thread: Fundament
- Spec: `docs/specs/strassenverkehr.md`
- Dateien: `engine/townkit/src/roads.rs`, `engine/townkit/src/traffic.rs`, `crates/sim/src/query_roads.rs`, `balance/traffic.ron`
- Darf nicht kaputtgehen: Fahrzeuge fahren nur auf der Fahrbahn, auf Spuren rechts der Mittellinie; zwei Fahrzeuge belegen nie dieselbe Zelle oder Kreuzung zugleich und kommen sich nie näher als eine Wagenlänge; die Spuren folgen den gezeichneten Straßen; Fahrten laufen nach dem Laden gleich weiter; jede Straßenart hat eine feste Spurbreite, in die jedes Fahrzeug mit Rand passt (Keith 08.12.2026), auch auf schmalen Straßen; Wenden und scharfe Abbiegungen laufen als Bogen ohne Spitzknick.
- Wächter: `every_lane_point_is_on_the_right_of_the_road`, `routes_keep_to_the_right_lane_on_the_road`, `cars_never_drive_through_each_other`, `trips_are_queried_hop_by_hop_without_gaps`, `save_and_load_continue_identically`, `traffic_lanes_match_the_drawn_streets`, `vehicles_fit_their_lanes`, `cars_drive_round_corners_without_jumps`

## Fußgänger, Ampeln, Ein- und Aussteigen, Straßenzeit
- Thread: Fundament
- Spec: `docs/specs/fussgaenger.md`
- Dateien: `engine/townkit/src/walkways.rs`, `engine/townkit/src/pedestrians.rs`, `crates/sim/src/query_walks.rs`, `engine/townkit/src/roads.rs`, `engine/townkit/src/traffic.rs`, `balance/traffic.ron`
- Darf nicht kaputtgehen: Fußgänger gehen auf dem Gehweg und queren nur an Kreuzungen mit drei oder mehr Armen; an Ampeln nur im Fußgängergrün, sonst nie, während ein Auto durch die Kreuzung fährt; Autos fahren an Ampeln nur bei Grün ein; Fahrer gehen zum Auto, steigen ein und am Ziel aus; Bewegungen in der Stadt zählen in Straßenzeit; Wege laufen nach dem Laden gleich weiter.
- Wächter: `sidewalks_run_on_both_sides_of_every_street`, `walkers_keep_to_the_sidewalk_and_cross_safely`, `drivers_walk_to_their_car_get_in_and_out`, `cars_enter_junctions_with_lights_only_on_green`, `walk_queries_show_people_and_sidewalks`, `save_and_load_continue_identically`

## Ortszeit und wandernde Sonne
- Thread: Fundament
- Spec: `docs/specs/ortszeit.md`
- Dateien: `crates/sim/src/localtime.rs`, `balance/time.ron`
- Darf nicht kaputtgehen: jede Stadt lebt nach ihrer Ortszeit in vollen Stunden zur Weltzeit; Einwohner kommen nach Ortszeit ihrer Stadt zur Arbeit; die erste Stadt hat den Abstand 0.
- Wächter: `citizens_keep_the_local_time_of_their_city`

## Autos mit Besitzer
- Thread: Fundament
- Spec: `docs/design-dokument.md`
- Dateien: `crates/sim/src/cars.rs`, `balance/citizens.ron`
- Darf nicht kaputtgehen: jedes Auto gehört genau einem Einwohner, steht, wo sein Besitzer ist, und fährt mit ihm; es gibt keine Autos ohne Besitzer.
- Wächter: `cars_belong_to_citizens_and_go_with_them`

## Tanken und Wartung der Flotte (Daten)
- Thread: Fundament
- Spec: `docs/specs/fuhrpark.md`
- Dateien: `balance/fleet.ron`, `content/grid_parts/fleet.ron`
- Darf nicht kaputtgehen: Verbrauch, Tank, Reichweite, Wartungsintervall und Preise der Fahrzeuge passen zusammen; eigene Tankstellen und Werkstätten sind günstiger als öffentliche.
- Wächter: `fuel_and_service_values_must_be_consistent`

## Bauraster: Maßkette und Modulprüfung
- Thread: Bauraster
- Spec: `docs/konzepte/bauraster.md`
- Dateien: `crates/guards/tests/build_grid.rs`, `crates/content/src/types.rs`, `content/worldgen/default.ron`
- Darf nicht kaputtgehen: Grundstücks-, Fluchtlinien- und Straßenraummaße in `content/worldgen` sind ganze 2-m-Module; die Liste der noch abweichenden Maße wird nur kürzer; die Stufen 1, 2 und 8 m teilen einander.
- Wächter: `world_measures_are_whole_modules`, `build_grid_steps_must_nest`

## Animierte Figuren mit Detailstufen
- Thread: Pop-Animationen
- Spec: `docs/specs/animation.md`
- Dateien: `crates/client/src/world/anim.rs`, `crates/client/src/figures.rs`, `assets/anim/chr/`, `assets/pipeline/animation.json`, `assets/models/chr/`, `tools/asset-pipeline/src/rig.mjs`, `tools/asset-pipeline/src/clips.mjs`, `tools/asset-pipeline/src/skin.mjs`
- Darf nicht kaputtgehen: alle Figuren tragen das Skelett der gemeinsamen Clips und stehen mit den Füßen auf dem Boden; Gehclips laufen nach der Strecke; ab 80 m zeigen Figuren vorberechnete Posen ohne Skelett; geriggte Modelle als einfache Teile werden ohne Hautgewichte gezeichnet; 2.000 Figuren halten 60 Bilder pro Sekunde (`--view figures --crowd 2000`, `docs/berichte/figuren-lasttest.md`).
- Wächter: `every_figure_model_is_rigged_with_the_clip_skeleton`, `clip_names_match_the_pipeline_table`, `walk_time_follows_the_distance`, `detail_level_follows_the_distance_without_flicker`, `pose_frames_spread_over_the_clip`, `baked_pose_follows_the_joints`

## Parken auf Stellplätzen
- Thread: Fundament
- Spec: `docs/specs/parken.md`
- Dateien: `engine/townkit/src/parking.rs`, `crates/sim/src/game.rs`, `crates/sim/src/cars.rs`, `balance/traffic.ron`
- Darf nicht kaputtgehen: kein parkendes Auto auf der Fahrbahn oder in einer Busbucht; Garagen nur für die Bewohner; fast jedes Auto findet einen Stellplatz; Fahrer steigen am Stellplatz ein und aus.
- Wächter: `street_stands_lie_beside_the_carriageway`, `every_car_has_a_stand_and_none_takes_a_bus_bay`, `drivers_get_in_and_out_where_the_car_stands`, `save_and_load_continue_identically`, `business_stalls_are_lot_stands_off_the_house`, `cars_drive_round_corners_without_jumps`

## Autotüren und Clips je Wegabschnitt
- Thread: Pop-Animationen
- Spec: `docs/specs/animation.md` (Fahrzeuge und Anlagen)
- Dateien: `crates/client/src/world/doors.rs`, `crates/client/src/world/anim.rs` (leg_motion, door_open), `assets/pipeline/doors.json`, `tools/asset-pipeline/src/doors.mjs`, `assets/models/veh/` (alle veh_car_*)
- Darf nicht kaputtgehen: jedes Auto hat eine eigene Fahrertür `door_fl`, die zur Fahrerseite (+X) aufschwingt; jeder Abschnitt eines Wegs zeigt seinen Clip, Türen stehen nur bei Aus-, Ein-, Zu- und Absteigen offen.
- Wächter: `every_car_model_has_the_doors_of_the_plan`, `car_doors_swing_out_on_the_drivers_side`, `legs_of_a_way_choose_their_clip`

## Haustüren öffnen sich
- Thread: Pop-Animationen
- Spec: `docs/specs/animation.md` (Fahrzeuge und Anlagen)
- Dateien: `crates/client/src/world/house_doors.rs`, `crates/client/src/world/walk.rs`
- Darf nicht kaputtgehen: jedes Code-Haus, das ein Gebäude der Simulation ist, hat ein eigenes Haupttürblatt; es sitzt geschlossen genau dort, wo es im zusammengeführten Haus säße, und schwingt um sein Scharnier, wenn ein Einwohner aus- oder eintritt; nur die Haupttür öffnet sich.
- Wächter: `only_the_main_door_of_a_game_building_opens`, `an_open_door_turns_about_its_hinge_in_the_house_frame`, `figures_follow_their_legs_and_wait_facing_the_crossing`

## Globales Bauraster (nach Dyson Sphere Program)
- Thread: Bauraster
- Spec: `docs/konzepte/bauraster.md`
- Dateien: `engine/grid/`, `crates/sim/src/query_grid.rs`, `crates/sim/src/land.rs`, `content/worldgen/default.ron`, `crates/content/src/types.rs`
- Darf nicht kaputtgehen: 2-m-Zeilen, 14 Bänder je Halbkugel bis zur Eiskante bei 75,7° mit höchstens ±5 % Stauchung, Spaltenzahlen durch 384 teilbar, 24 Meridiane auf Zellkanten; Kugelpunkt und Rasterposition rechnen ganzzahlig hin und zurück; kein Rechteck über eine Naht oder auf Eis.
- Wächter: `planet_grid_keeps_its_promises`, `standard_bands_match_the_plan`, `locate_inverts_point_everywhere`, `rectangles_stay_in_one_band_and_off_the_ice`, `snapping_and_crossing_seams`

## Blaupausen auf dem Kugelraster
- Thread: Bauraster
- Spec: `docs/konzepte/bauraster.md`
- Dateien: `engine/blueprint/`, `crates/sim/src/query_blueprint.rs`, `content/standard_plots/standard_plots.ron`
- Darf nicht kaputtgehen: Blaupausen-Text mit Prüfsumme, veränderter Text wird abgelehnt; vier Vierteldrehungen und zweimal Spiegeln ergeben die Blaupause wieder; Bereiche rasten auf ganze Zellen und überdecken keine Naht und kein Eis; eine Blaupause über eine Naht passt nur an ihrer Ankerzeile; `blueprint.check` meldet unbekannte Bauteile, falsche Größen und Zellen außerhalb der eigenen Grundstücke.
- Wächter: `text_round_trips_and_detects_tampering`, `four_turns_and_two_mirrors_give_the_same_blueprint`, `placing_follows_cells_and_refuses_seams_and_ice`, `blueprints_over_a_seam_paste_only_at_their_row`, `a_lot_becomes_a_blueprint_that_fits_only_on_own_land`

## Baumodus mit Raster-Overlay und Einrasten
- Thread: Spielwelt darstellen
- Spec: `docs/konzepte/bauraster-umstellung.md`
- Dateien: `crates/client/src/world/build_grid.rs`, `crates/client/src/world/build_grid.wesl`
- Darf nicht kaputtgehen: Taste B zeigt das Raster (Linien 2, 8, 32 m, Nähte braun, Meridiane kräftig) nur im Baumodus; der Shader rechnet vom Anker nahe der Kamera aus; der Zeiger rastet genau wie `grid::PlanetGrid::snap` ein (Tasten 1 bis 4: 1, 2, 8, 32 m); das Raster des Spiels kommt aus `grid.info`, der Ursprung der Stadt aus `city.list` grid_origin. Testschnittstelle `build.mode`, `build.pointer`, `world.stats` build. Code-Häuser stehen auf ganzen Zellen (`Lot::on_grid`), Abweichungen der Spielmaße zählt `world.stats` code_houses_off_cells.
- Wächter: `code_houses_stand_on_whole_grid_cells_and_odd_sizes_are_counted`, `the_grid_comes_from_grid_info_and_the_origin_from_the_city`, `the_pointer_snaps_like_the_game`, `seams_and_meridians_near_a_city_are_found_where_the_grid_has_them`, `a_ray_meets_the_ground_where_it_crosses_the_height`

## Zoom von der Stadt bis in den Orbit (Stufe 1)
- Thread: Spielwelt darstellen
- Spec: `docs/konzepte/alles-auf-der-kugel.md` (Stufe 2, erster Schritt)
- Dateien: `crates/client/src/world/globe_view.rs`, `crates/client/src/world/camera.rs`
- Darf nicht kaputtgehen: Unter der Stadt liegt der ganze Planet in echter Größe (Kamerahöhe aus `world.globe`, Boden aus `world.tile`), die Stadt an ihrem Platz und mit Norden nach -Z (Richtungen aus `world.locate`). Das Mausrad zoomt ohne Schnitt bis 1.100 km; ab 2,5 km neigt sich die Kamera, ab 400 km blickt sie senkrecht nach unten (Kurve siehe „Kamera gleitet um den Planeten“). Verschieben läuft auf der Kugel entlang Breitenkreis und Meridian, die Pol-Sperre hält den Fokus unter 85° Breite. Nebel, Fernebene und Hintergrund folgen der Kameraentfernung. In der Stadt ist die Kamera die bisherige Stadtkamera. Testschnittstelle `camera.set` distance_m, `world.stats` view.globe.
- Wächter: `the_city_sits_on_top_of_the_planet_north_up_the_screen`, `a_focus_maps_to_the_sphere_and_back`, `panning_keeps_the_distance_and_stops_at_the_pole_lock`, `the_camera_turns_to_look_straight_down_on_the_way_out`, `cells_are_found_for_directions`, `globes_read_the_query_and_fall_back_to_the_cities`

## Kamera gleitet um den Planeten

- Thread: Zoomstufen und Kamera
- Spec: `docs/specs/zoomstufen-und-kamera.md`
- Dateien: `engine/orbitcam/src/lib.rs`, `crates/client/src/world/camera.rs`, `crates/client/src/world/globe_view.rs`, `crates/client/world-style.ron` (camera, globe.bands)
- Darf nicht kaputtgehen: WASD führt einmal um den ganzen Planeten, auch über den Punkt gegenüber der Stadt; das Tempo wächst mit dem Abstand bis höchstens 45 Grad der Kugel je Sekunde, Umschalt dreifach. Tasten und Mausrad gleiten an und aus. Das Mausrad zoomt zum Zeiger, ein Zug mit der linken Taste hält den Boden unter dem Zeiger. Die Neigung folgt der Kurve 45 Grad bis 2,5 km, 75 Grad bei 40 km, 89 Grad ab 400 km; das Kippen des Spielers bleibt beim Zoomen erhalten. Abstand 15 m bis 1.100 km. Fünf Zoombereiche (street, city, region, continent, orbit) nach Abstand; `camera.state` und `camera.input` über den Steuerport.
- Wächter: `pan_has_a_top_speed_and_a_fast_key`, `the_pitch_follows_its_curve_and_keeps_the_players_tilt`, `the_wheel_zooms_towards_the_pointer`, `dragging_keeps_the_grabbed_ground_under_the_pointer`, `keys_and_wheel_glide_in_and_out` (orbitcam), `panning_east_goes_once_round_the_planet_and_comes_back`, `places_have_latitude_longitude_and_a_zoom_band` (client)

## Sichtweiten je Objektklasse

- Thread: Zoomstufen und Kamera
- Spec: `docs/specs/zoomstufen-und-kamera.md`
- Dateien: `engine/viewrange/src/lib.rs`, `crates/client/src/world/models.rs`, `crates/client/src/world/style.rs`, `crates/client/world-style.ron` (view_ranges, view_models)
- Darf nicht kaputtgehen: Wie weit eine Objektklasse gezeichnet wird, steht als Daten in `view_ranges` (Abstand zur Kamera, nicht zur Stadtmitte), jeder Wechsel blendet über 15 Prozent seines Abstands. Modelle bekommen ihre Klasse über den Präfix in `view_models`; ohne einfachere Fassung bleibt das volle Modell bis zum letzten Abstand der Klasse. Gebäude haben keine Klasse, bis ihre einfachen Fassungen gebaut sind. `view.lod` meldet je Klasse, was gezeichnet wird.
- Wächter: `a_step_fades_out_over_its_share_and_the_next_takes_over`, `without_a_stand_in_the_whole_object_stays_to_the_last_distance`, `faulty_tables_are_refused`, `the_tally_counts_meshes_per_class_and_what_is_drawn` (viewrange), `models_are_drawn_by_the_distances_of_their_class` (client)

## Himmel: Horizontverlauf, Atmosphärensaum, Sterne

- Thread: Zoomstufen und Kamera
- Spec: `docs/specs/zoomstufen-und-kamera.md`
- Dateien: `crates/client/src/world/sky.rs`, `crates/client/src/world/globe_view.rs` (follow_distance), `crates/client/world-style.ron` (globe.sky)
- Darf nicht kaputtgehen: Kein Nebel über dem Land. Der Boden blendet nur auf dem letzten Viertel vor dem Horizont in die Himmelsfarbe, der Horizont folgt der Höhe der Kamera über der Kugel, der Boden senkrecht unter der Kamera bleibt klar. Ab 40 km kommen Atmosphärensaum und Sterne mit dem Dunkel des Alls.
- Wächter: `the_ground_fades_only_on_its_last_stretch_before_the_horizon`, `space_comes_up_between_its_two_distances`, `the_stars_are_spread_over_the_whole_sky_and_the_same_every_time` (client)

## Ortsnamen, Ländernamen und Grenzen auf der Kugel

- Thread: Zoomstufen und Kamera
- Spec: `docs/specs/zoomstufen-und-kamera.md`
- Dateien: `crates/client/src/world/map_marks.rs`, `crates/client/world-style.ron` (globe.marks)
- Darf nicht kaputtgehen: Ab 15 km Stadtnamen und Grenzlinien, ab 60 km Ländernamen, ab 150 km nur noch Hauptstädte. Namen folgen ihrem Ort, hinter dem Planetenrand sind sie weg, und sie fangen keine Klicks ab.
- Wächter: `names_come_by_distance_and_far_out_only_capitals_stay`, `places_behind_the_planets_edge_carry_no_name` (client)

## Wolkenschicht mit Schatten

- Thread: Zoomstufen und Kamera
- Spec: `docs/specs/zoomstufen-und-kamera.md`
- Dateien: `crates/client/src/world/clouds.rs`, `crates/client/world-style.ron` (clouds), `crates/client/src/world/daylight.rs` (cascades), `crates/client/src/world/planet_tiles.rs` (Gelände nimmt Schatten an)
- Darf nicht kaputtgehen: Wolken auf 2.000 m ziehen mit dem Wind des Spiels, trocken höchstens zwei Fünftel der Schicht. Nahe der Kamera lösen sie sich auf, der Schatten bleibt. Taste C und `world.clouds` schalten sie ab.
- Wächter: `rain_brings_clouds_and_the_wind_carries_them`, `the_cloud_square_repeats_around_the_focus` (client)

## Gelände der Kugel in Kacheln, je näher desto feiner
- Thread: Spielwelt darstellen
- Konzept: https://claude.ai/artifact/6ijjy4xEWcvMdRdE5kFLKh (Schritt 1)
- Dateien: `crates/client/src/world/planet_tiles.rs`, `crates/client/src/world/globe_view.rs`, `crates/client/world-style.ron` (globe.tile_*)
- Darf nicht kaputtgehen: Der Boden des Planeten kommt aus `world.tile`, je Würfelseite ein Quadtree mit gleich vielen Punkten je Kachel; eine Kachel teilt sich in vier, wenn die Kamera näher als `tile_split` Kachelkanten ist und die Kachel im Blickfeld liegt, bis `tile_max_level`. Eine Kachel zeigt sich erst, wenn alle vier Kinder da sind, sonst steht die Eltern-Kachel für sie: keine Löcher, keine Überlappung. Nahe der Stadt liegt der Boden auf ihrer flachen Karte, weiter weg auf der Kugel, wie die Kamera; unter dem Stadtgelände liegt er tiefer und bleibt grob. Neue Kacheln entstehen im Zeitbudget je Bild, grobe zuerst. `world.stats` view.globe.tiles (loaded, shown, waiting, finest_level, build_ms, failed).
- Wächter: `tiles_split_into_four_that_cover_their_parent`, `ground_points_meet_the_flat_city_and_drop_under_it`, `tiles_get_finer_near_the_camera_and_none_overlap`, `a_tile_answer_becomes_ground_with_water_surfaces`, `tile_meshes_face_outwards_with_their_edges_hanging_down`

## Grundstücke kaufen
- Thread: Grundstückskauf
- Konzept: `docs/konzepte/grundstueckskauf.md`
- Dateien: `crates/sim/src/estate.rs`, `crates/sim/src/query_lots.rs`, `balance/land.ron`, `crates/client/src/world/lots.rs`
- Darf nicht kaputtgehen: ein Grundstück sind Rechtecke in Zeilen und Spalten des Kugelrasters, nie gedreht, die Kante an Kante hängen; ganz in einem Band (keine Naht, kein Eis) und in einem Staat; nie über Wasser, Straßen, Stadtgrundstücken, fremden Grundstücken, Niemandsland oder ohne Zulassung; der Kauf zahlt an die Staatskasse und lässt das Eigenkapital gleich; jeden Tag geht Grundsteuer an den Staat des Grundstücks, mehr je m², je mehr Land die Firma besitzt; derselbe Boden wird nie zweimal verkauft; der Dialog nennt Preis und Eignung je Anlagentyp.
- Wächter: `land_is_bought_once_and_keeps_its_value`, `joined_rectangles_make_one_lot_and_apart_they_do_not`, `water_streets_and_town_plots_cannot_be_bought`, `a_lot_follows_grid_rows_and_columns`, `lots_stay_in_one_band_and_off_the_ice`, `drags_snap_to_grid_cells_without_turning`, `land_lies_wholly_in_one_country`, `land_tax_goes_to_the_country_and_rises_with_hoarding`, `land_costs_money_the_firm_must_have`, `the_dialog_says_what_a_lot_is_good_for`, `land_balance_must_be_consistent`, `panel_names_the_first_problem_and_what_sites_lack`

## Städte auf dem Kugelraster und Gelände der ganzen Kugel
- Thread: Weltkugel
- Spec: `docs/specs/weltkugel.md` (Abschnitt Städte auf dem Bauraster), `docs/konzepte/alles-auf-der-kugel.md`, `docs/specs/ortszeit.md`
- Dateien: `engine/planet/src/chart.rs`, `engine/planet/src/globe.rs`, `engine/planet/src/fine.rs`, `engine/planet/src/generate.rs`, `crates/sim/src/land.rs`, `crates/sim/src/query_globe.rs`, `crates/sim/src/localtime.rs`
- Darf nicht kaputtgehen: jede Stadt hat einen Ursprung auf einer 32-m-Linie des Baurasters, in einem Band, ab vom Eis und mit Abstand zu den Nähten (`Land::origin`, `Land::seam_rows`, `city.list` Feld `grid_origin`); örtliche Punkte sind Rasterdezimeter ab dem Ursprung und liegen im Band genau bei `grid.offset`; ein Punkt geht über `world.locate` auf die Kugel und zurück; das Stadtgelände ist auch über Nähte hinweg ein Blatt; `world.tile` liefert Kacheln der Kugel, die ohne Lücke aneinander und an das Stadtgelände schließen; Zeitzonen sind die Meridianstreifen des Rasters.
- Wächter: `towns_stand_between_the_seams_on_the_large_grid`, `chart_axes_point_east_and_north`, `project_undoes_on_sphere`, `tiles_share_their_corners`, `globe_ground_has_no_steps`, `globe_and_chart_agree_away_from_rivers`, `cities_lie_on_the_grid_and_points_go_to_the_globe_and_back`, `globe_tiles_join_each_other_and_the_ground_of_the_cities`, `east_is_ahead_and_zones_are_whole_hours`

## Parks mit Wegen und Spielplatz
- Thread: Neues Stadtbild
- Keith: „richtige Parks mit Grünanlagen, auch mal einem Spielplatz und vor allem Gehwegen“ (09.12.2026)
- Dateien: `crates/client/src/world/blocks.rs` (park_plan, draw_park), `engine/meshkit/src/town.rs` (Abschnitt parks), Werte park_* in `crates/client/world-style.ron`, park.* und play.* in `assets/pipeline/procgen.ron`
- Darf nicht kaputtgehen: Parks auf dem Bauraster haben je Straßenseite einen Eingang (aus city.blocks Feld park, sonst Mitte der Seite, lange Seiten zwei), Wege nur in 0°, 90° und 45°, die vom Rasen-Rand ausgehen; große Parks haben einen Rundweg mit 45°-Ecken und vier Achsen zur Mitte; die Mitte liegt auf einer 2-m-Linie und ist je nach Typ ein Brunnenplatz, ein eingezäunter Spielplatz mit Durchgängen für die Wege oder ein kleiner Platz mit Bänken; kein Baum steht auf Wegen, der Mitte oder Bänken; Spielgeräte und Parkbank sind Code-Modelle in der Galerie (GLB).
- Wächter: `grid_parks_get_entrances_on_street_sides_paths_in_the_grid_and_a_middle`, `blocks_read_metres_and_parks_get_lawn_paths_and_trees`, `every_gallery_piece_is_valid_mesh_data`, `small_pieces_stay_inside_the_prop_budget`

## Einwohner und Autos auswählen
- Thread: Pop und Auto auswählen
- Keith: „wenn ein auto oder ein pop angeklickt wird, das dieser auf der spielwelt quasi als markiert gilt … die kamera diesen verfolgt … dialog rechts“ (09.12.2026)
- Spec: `docs/design-dokument.md`
- Dateien: `crates/client/src/world/select.rs`, `crates/sim/src/citizens.rs` (name_of), `crates/sim/src/query.rs` (q_citizen_profile), `crates/client/src/world/parked.rs` (ParkedCar owner)
- Darf nicht kaputtgehen: Klick auf Figur oder Auto wählt den Einwohner (Auto = Besitzer), Ring und Nadel markieren ihn; der Dialog zeigt Name, Schicht, Wohnung, Arbeit, Tätigkeit, Auto; Pakete und Treue bleiben leer („Noch keine Daten“), solange die Sim sie nicht kennt; Namen sind deterministisch aus Startwert und ID.
- Wächter: `citizen_profile_names_home_work_and_what_is_missing`, `panel_shows_profile_and_leaves_missing_data_empty`, `picks_the_thing_under_the_cursor_and_nothing_beside_it`, `every_state_has_a_text_key`

## Anschriften und Bewohner eines Hauses
- Thread: Pop und Auto auswählen
- Keith: „ja zu beiden fragen“ (Straße mit Hausnummer statt Haustyp; Klick auf ein Haus zeigt die Bewohner), 09.12.2026
- Spec: `docs/design-dokument.md`
- Dateien: `engine/townkit/src/town/address.rs`, `crates/sim/src/query.rs` (building_place, q_building_profile), `crates/client/src/world/select.rs` (HouseBox, Houses, Gebäude-Dialog), `crates/client/src/world/mod.rs` (house_boxes)
- Darf nicht kaputtgehen: jedes Grundstück an einer Straße hat Straße und Hausnummer, links ungerade, rechts gerade, keine Anschrift doppelt; gerade Straßenzüge sind eine Straße, Ecken über 45° trennen; der Einwohner-Dialog zeigt Anschriften statt „Haustyp in Stadt“; ein Klick auf ein Haus umrandet es und listet Bewohner (bei Arbeitsstätten Beschäftigte) mit Namen, ein Name wählt den Einwohner; Figuren und Autos gehen beim Klick vor Häusern.
- Wächter: `straight_runs_are_one_street_and_corners_split`, `buildings_have_street_addresses_and_list_their_residents`, `addresses_name_street_and_number_and_the_building_lists_its_people`, `a_ray_picks_the_nearest_house_it_meets`

## Buslinien und Fahrgäste

- Keith: „aktuell stimmt das verhältnis von büssen und autos auch nicht, es gibt unglaublich viele büse“, „ein auto sollte natürlich auch nicht einfach irgendwo verschwinden sondern erstmal parken müssen, das gleiche auch für pops die müssen dann aussteigen und das gebäude betreten wo sie hin möchten“, 09.12.2026
- Dateien: `engine/townkit/src/buses.rs`, `engine/townkit/src/traffic.rs` (plan_long, add_long), `engine/townkit/src/parking.rs` (Haltestellen, cars_overlap), `crates/sim/src/game.rs` (bus_step, bus_walk, way_mode), `crates/client/src/world/agents.rs` (sync_buses, Fahrgäste), `crates/client/src/world/parked.rs` (read_now)
- Darf nicht kaputtgehen: Busse fahren nur auf Linien im Takt, kein Bus je Fahrgast; Fahrgäste gehen zur Haltestelle, warten, fahren mit und gehen vom Halt zum Ziel; ohne Linie gehen sie zu Fuß; Parkstände überlappen nicht; Wege zu Fuß und per Bus sind immer geplant, Autofahrten ohne Plan unter einem Fünftel.
- Wächter: `buses_run_on_lines_to_a_timetable`, `passengers_ride_the_buses`, `every_way_is_planned`, `stands_never_overlap`, `moving_cars_never_overlap`, `buses_never_share_a_bay`

## Stadtbild nach den Referenzbildern (Schritt 1: Darstellung)
- Thread: Städte und Landschaft wie die Referenzbilder darstellen
- Keith: „alles wie empfohlen“ (vier Entscheidungen zum Stadtbild), 10.12.2026
- Spec: `docs/design-dokument.md`
- Dateien: `crates/client/src/world/code_models.rs`, `crates/client/src/world/house_lod.rs`, `crates/client/src/world/furniture.rs`, `crates/client/src/world/blocks.rs` (market_stalls), `crates/client/src/world/mod.rs` (code_lot), `crates/client/world-style.ron` (code_houses, house_detail, model_swap, furniture), `engine/housekit/src/lib.rs` (Design::simplified), `engine/meshkit/src/nature.rs` (tree), `engine/meshkit/src/town.rs` (market_stall, fountain, tree_grate), `assets/pipeline/procgen.ron` (house.plaster, house.brick, house.roof, hall.wall, hall.roof, tree.*, market.*)
- Darf nicht kaputtgehen: alle Häuser, Läden und Büros baut der Code, nur Wahrzeichen behalten ein Modell; Fassaden nur in Weiß, Creme, Ziegel und Ziegel dunkel; Bäume, Büsche und Straßenmöbel sind Code-Modelle mit Ids `code_*`, alte Natur-Ids werden ersetzt; Hauptstraßen sind Alleen mit Baumscheiben, auch kurze Straßen bekommen ihren Baum; der Markt hat Stände um den Brunnen; fern stehen vereinfachte Häuser, volle Häuser mit Tür nur nahe der Stadtkamera.
- Wächter: `houses_differ_by_key_and_repeat_by_seed`, `a_simplified_house_keeps_its_shape_with_far_fewer_triangles`, `every_code_model_builds_and_stands_on_the_ground`, `near_chunks_get_detail_nearest_first_and_far_ones_lose_it`, `furniture_stands_on_the_sidewalk_clear_of_lamps_and_ends`, `a_code_house_opens_the_side_where_the_plot_has_no_neighbour`

## Weltbild: eine Spec für das Aussehen der ganzen Welt
- Thread: Weltbild festlegen
- Keith: eine verbindliche Spec, wie die ganze Welt aussieht; überholte Teile raus, 10.12.2026
- Spec: `docs/specs/weltbild.md`
- Dateien: `docs/specs/weltbild.md`, `docs/specs/README.md`
- Darf nicht kaputtgehen: die Spec nennt nur Pfade, die es gibt; ihre Tabelle der Zoombereiche hat je Bereich des Clients eine Zeile mit derselben Obergrenze; sie nennt die Größe der Palette richtig.
- Wächter: `the_world_spec_matches_the_repo`

## Stadtbild nach den Referenzbildern (Schritt 2: Kanal, Bahn, Bahnhof, Straßenbild)
- Thread: Städte und Landschaft wie die Referenzbilder darstellen
- Keith: „alle 3 ja“ (Kanal durch den Kern, Bahnhof an der Hauptstraße, spätere Anbindung), Merge freigegeben am 10.12.2026
- Spec: `docs/design-dokument.md`
- Dateien: `engine/townkit/src/town/mod.rs` (made ways, quays), `engine/townkit/src/town/net.rs` (quays), `engine/townkit/src/town/site.rs` (made_way), `engine/townkit/src/traffic.rs` (add_long), `crates/sim/src/world.rs` (station_site, assign_plots), `content/worldgen/default.ron` (made, sorting_centre, station, small_town_storeys), `content/buildings/buildings.ron` (post_sorting_centre, railway_station), `crates/client/src/world/blocks.rs` (Water, Rails), `crates/client/src/world/furniture.rs` (shop_front, Fahrräder an Bügeln), `crates/client/src/world/streets.rs` (Laternen in Gassen), `engine/meshkit/src/paving.rs`, `engine/meshkit/src/roads.rs` (joint_grid), `engine/meshkit/src/mesh.rs` (ico_blob), `engine/meshkit/src/town.rs` (park_bench, litter_bin, bollard, tree_grate, planter), `engine/meshkit/src/linear.rs` (lamp)
- Darf nicht kaputtgehen: eine Stadt ab 8.000 Einwohnern hat einen Kanal durch den Kern und genau ein Sortierzentrum der Staatspost, ab 12.000 eine Bahnlinie mit genau einem Bahnhof an der Linie; Kanal und Gleis sind eigene Blockarten, die Straßen an ihnen entlang liegen auf dem Raster und das Netz einer geteilten Stadt bleibt ohne Sackgassen; unter 15.000 Einwohnern hat der Kern höchstens vier Geschosse; ein Bus, der wendet, sperrt keine Kreuzung gegen sich selbst; vor Läden stehen Tische, Aufsteller und Kübel nur innerhalb ihrer Front, Fahrräder nur an Bügeln; Gassen sind gepflastert, breite Gehwege haben einen Pflasterstreifen, und der Belag bleibt unter 2.600 Dreiecken je 100 m Straße.
- Wächter: `a_town_with_a_railway_line_has_one_station_at_the_line`, `cars_never_drive_through_each_other`, `shops_get_tables_boards_and_plants_within_their_front`, `furniture_stands_on_the_sidewalk_clear_of_lamps_and_ends`, `paving_pieces_lie_flat_and_keep_their_size`, `wide_sidewalks_carry_a_strip_of_small_stones_and_lanes_are_cobbled`

## Freies Bauen, Logik
- Thread: Freies Bauen als Logik (Spur J)
- Spec: `docs/specs/sendungskette.md`
- Dateien: `engine/buildkit/`, `content/rooms/`, `content/walls/`, `crates/content/src/building.rs`, `crates/content/src/load/building.rs`, `locales/de/chain_j.ftl`, `locales/en/chain_j.ftl`
- Darf nicht kaputtgehen: Wände nur auf 1 m und in acht Richtungen; jeder geschlossene Wandzug ist ein Raum mit Fläche bis zur Wandachse (G1 24 m², G2 27 m², G3 22 m², G4 4,5 m², G6 74 und 6 m², G7 zweimal 12 m²); Raumkennungen bleiben beim Teilen und Vereinen beim Teil mit der ersten Ecke; abgelehnte Handlungen ändern nichts; obere Etagen nur über Räumen der Etage darunter; die Prüfung meldet Raum ohne Tür, Stelle ohne Weg, Ladetor ohne Andockfläche oder Zufahrt und Anlage im falschen Raum mit festen Codes; gleiche Handlungen ergeben denselben Hash; der Crate kennt keine Spielwerte.
- Wächter: `j16_rectangle`, `j17_l_shape`, `j18_cut_corner`, `j19_triangle`, `j20_open_loop_closes`, `j21_room_in_room`, `j59_room_without_door`, `j66_gate_without_dock`, `j92_same_actions_same_shell`, `j75_codes_are_complete_and_tested`, `j77_sample_site_is_clean`, `buildkit_knows_no_game_values`, `j87_broken_building_data_is_refused`

## Mustertextur per Code (Pflaster, Gehwegplatten)
- Thread: Städte und Landschaft wie die Referenzbilder darstellen
- Keith: Pflaster „vielleicht durch Texturen“, kleinteilig in nahen Grautönen, Gehweg aus großen hellen Platten (10.12.2026)
- Spec: `docs/specs/art-style-und-modell-pipeline.md`
- Dateien: `engine/meshkit/src/pattern.rs` (Kacheln, PNG), `engine/meshkit/src/mesh.rs` (patterns, uvs, set_pattern), `engine/meshkit/src/glb.rs` (to_glb_patterned), `engine/meshkit/src/roads.rs` (sidewalk_paving), `engine/meshkit/src/paving.rs`, `crates/client/src/world/streets.rs` (to_bevy_parts, pattern_materials), `crates/client/src/world/plots.rs` (conform trägt Muster mit), `assets/pipeline/procgen.ron` (Schlüssel mit Vorsatz pattern)
- Darf nicht kaputtgehen: jede Fläche eines Code-Modells kann neben ihrer Palettenfarbe ein Muster tragen; die Kachel wiederholt sich ohne Naht und multipliziert die Farbe; Gehwege tragen Platten, breite Gehwege einen Pflasterstreifen mit Reihen längs der Straße, Gassen Pflaster in Bögen; Pflaster kostet keine Dreiecke je Stein; Pflastersteine sind verschieden lang, ihre Längsfuge ist nur auf einem Teil der Steinlänge dunkel, und ein Muster mit Höhe liefert eine Normal Map; die Muster Backstein, Dachziegel, Schiefer und Glas stehen für die Häuser bereit; ein Muster darf seine Fläche auch aufhellen (helle Backsteinfuge); jede Ecke eines Meshs kann eine Helligkeit tragen, die Client und GLB (COLOR_0) einrechnen; GLB-Dateien betten Kachel und Normal Map ein; neue Muster kommen ans Ende der Musterliste und werden nie umnummeriert
- Wächter: `pattern_tiles_repeat_without_a_seam_and_keep_their_tone`, `glb_embeds_the_tile_of_a_patterned_face`, `wide_sidewalks_carry_a_strip_of_small_stones_and_lanes_are_cobbled`, `paving_pieces_lie_flat_and_keep_their_size`

## Sendung und Anlass (Spur A der Sendungskette)
- Thread: Spur A der Sendungskette bauen
- Keith: „leg los“, 10.12.2026
- Spec: `docs/specs/sendungskette.md`, Abnahme `docs/specs/sendungskette-abnahme/spur-a.md`
- Dateien: `crates/sim/src/chain/parcel.rs`, `crates/sim/src/chain/demand.rs`, `crates/content/src/chain/demand.rs`, `balance/demand.ron`, `locales/de/chain_a.ftl`, `locales/en/chain_a.ftl`, `crates/sim/tests/chain_a.rs`
- Darf nicht kaputtgehen: Sendungen entstehen nur aus Anlässen und nur in demand.rs; Ort, Träger, Zustand, Verlauf und Event ändern sich nur zusammen über parcel.rs; erlaubte Zustandswechsel; Porto wird bei der Annahme genau einmal gebucht, niemand rutscht durchs Porto ins Minus; jeder Einwohner hat drei bis sechs eigene Kontakte; die Dienstwahl folgt Preis, Ruf, Treue und Umweg.
- Wächter: `contacts_three_to_six_and_fixed_by_seed`, `state_machine`, `shipments_arise_from_occasions`, `acceptance_books_postage_once`, `choice_follows_each_input`, `move_several_all_or_nothing`, `save_and_load_keep_shipments`

## Bauteile der Sendungskette per Code (Spur M, Teil 1)
- Thread: Spur M Hülle und Bauteile per Code
- Spec: `docs/specs/sendungskette.md`
- Dateien: `crates/procgen/src/chainkit/`, `engine/meshkit/src/kit.rs` (Farbslots), `assets/pipeline/procgen.ron` (chain, firmflag, slot), `crates/procgen/tests/chainkit.rs`
- Darf nicht kaputtgehen: Flächen in Firmenfarbe hängen am Slot `firm_primary` und heißen im GLB so, eine zweite Firmenfarbe ändert nur sie; Aufkleberflächen sind eben und einfarbig; Öffnungen haben ihre Datenmaße, ein offenes Rolltor gibt Breite und 90 Prozent der Höhe frei, Ladetore liegen auf Lkw-Höhe mit Andockpunkten; Galerie-IDs sind eindeutig; jede Staatspost hat einen eigenen Gelbton.
- Wächter: `firm_faces_use_the_slot_and_the_glb_names_it_firm_primary`, `a_second_firm_colour_changes_only_the_firm_faces`, `decal_places_are_flat_single_coloured_and_large_enough`, `openings_have_their_data_sizes_and_places_for_people_and_trucks`, `gallery_ids_are_unique_and_the_chain_pieces_are_there`, `every_state_post_gets_its_own_yellow`

## Sendungskette: Vertrag
- Thread: Spur 0 der Sendungskette
- Keith: „starte spur 0“, 10.12.2026
- Spec: `docs/specs/sendungskette.md`
- Dateien: `crates/protocol/src/chain.rs`, `crates/sim/src/chain/mod.rs`, `crates/sim/src/chain/testkit.rs`, `crates/content/src/chain/mod.rs`, `content/setups/chain.ron`
- Darf nicht kaputtgehen: Namen und Felder der Kettenkommandos, -events und -abfragen bleiben stabil und haben je genau einen Besitzer; die Simulation ruft die Kette nur an ihren festen Einhängepunkten; die Testwelten halten mit ihren festen Startwerten, was den Spuren zugesagt ist.
- Wächter: `chain_names_have_one_owner`, `chain_spec_names_are_in_the_catalog`, `chain_skeleton_is_complete`, `chain_has_one_hook`, `chain_worlds_are_as_promised`


## Fernverkehr und Zoll
- Thread: Spur H der Sendungskette
- Keith: Umsetzung der Masterplan-Spuren freigegeben, 10.12.2026
- Spec: `docs/specs/sendungskette-abnahme/spur-h.md`
- Dateien: `crates/sim/src/chain/terminal.rs`, `crates/sim/src/chain/voyage.rs`, `crates/sim/src/chain/border.rs`, `crates/content/src/chain/shipping.rs`, `balance/shipping.ron`, `crates/sim/tests/chain_h.rs`, `crates/guards/tests/chain_h.rs`
- Darf nicht kaputtgehen: einmal Zoll je Sendung und nur am fernen Ende, nie Zoll im Inland; kein Container ohne Stellplatz, keine Fahrt überbucht; ein Container ist an genau einem Ort; Stellplatz, Umschlag und Zoll sind je eine Buchung zwischen zwei Konten, die Geldmenge bleibt erhalten; Sturm hält Kräne an und bremst Schiffe nur nach Daten.
- Wächter: `containers_go_by_sea_and_are_cleared_once_at_the_far_end`, `booking_places_pays_the_carrier_and_never_overbooks`, `only_shipments_for_this_country_are_cleared`, `the_crane_serves_the_firms_in_turn`, `storms_slow_ships_and_keep_them_in_port`, `track_h_has_no_game_values_in_code`, `track_h_has_no_floats`


## Fahrpläne und Leitwege (engine/timetable)
- Thread: Spur F Fahrpläne und Leitwege
- Spec: `docs/specs/sendungskette.md`
- Dateien: `engine/timetable/`
- Darf nicht kaputtgehen: früheste Ankunft über Schluss und Umsteigezeit (verpasster Schluss kostet genau eine Periode), billigster Weg, Klassen mit erlaubten Verkehrsarten und Vorgaben je Knotenpaar ohne stilles Ausweichen, Gleichstand nach Ankunft, Zahl der Strecken, kleinerer ID der ersten Strecke und hängt nie von der Reihenfolge des Anlegens ab, Leitwegtabellen stimmen mit der Direktsuche überein und führen nie im Kreis, Neuberechnung nach einer Änderung gleich Neuaufbau, Prüfsumme der Tabellen fest.
- Wächter: `f10_f11_missed_cutoff_costs_one_period`, `f23_f24_f41_search_and_tables_match_brute_force`, `f28_building_order_does_not_matter`, `f46_changes_equal_a_fresh_build`, `f29_f58_checksum_is_fixed`, `f53_no_game_words`

## Sortierung und Behälter (Spur E, erster Stand)
- Thread: Spur E Sortierung und Behälter
- Spec: `docs/specs/sendungskette.md`, Abnahme `docs/specs/sendungskette-abnahme/spur-e.md`
- Dateien: `crates/sim/src/chain/sorting.rs`, `crates/sim/src/chain/sorting/tests.rs`, `crates/sim/src/chain/units.rs`, `crates/content/src/chain/units.rs`, `content/units/units.ron`, `balance/sorting.ron`, Spur-E-Teile in `content/grid_parts/chain.ron`
- Darf nicht kaputtgehen: jede Sendung wird am Scanner genau einmal gelesen, das Ergebnis folgt nur aus Sendung, Bauteil, Startwert und Etikett; nicht gelesene laufen über die Nachkontrolle und halten gelesene nicht auf; jede Sendung landet in genau einem Behälter ihres Ziels; Behälter entstehen und verschwinden nicht im Lauf; Entladen folgt Durchsatz und Personal; fehlende Behälter, fehlende Rutsche oder fehlendes Personal stauen, verlieren aber nichts; ein Standort ohne Arbeit rechnet nichts.
- Wächter: `e14_e15_e18_every_parcel_is_scanned_once_by_the_pure_roll`, `e13_e32_e59_all_shipments_reach_their_own_chute`, `e07_e33_e38_e73_every_shipment_ends_in_one_container_of_its_destination`, `e10_e42_unloading_follows_throughput_and_staff`, `e19_e43_unstaffed_manual_check_holds_only_the_unread`, `e39_missing_cages_back_up_the_chutes`, `e04_room_is_counted_in_cells`, `e08_self_check_finds_broken_containers`

## Straßenbahn, Handrequisiten und Innenecke per Code
- Thread: Tripo-Assetliste erstellen und Modelle ausmisten (W4 Modelle)
- Spec: `docs/specs/art-style-und-modell-pipeline.md`
- Dateien: `crates/procgen/src/transit.rs`, `crates/procgen/src/handheld.rs`, `crates/procgen/src/street.rs`
- Darf nicht kaputtgehen: die Straßenbahn hat zwei gleiche Wagenteile, Glas auf beiden Seiten und den Stromabnehmer über den Dachkästen; Requisiten hängen am Griff im Ursprung, die Botentasche trägt die Firmenfarbe; die Innenecke ragt nicht in die Fahrbahn.
- Wächter: `the_tram_has_two_mirrored_sections_and_a_pantograph_above_the_roof`, `handheld_pieces_hang_from_their_grip_and_the_courier_bag_takes_the_firm_colour`, `the_inner_kerb_corner_fills_the_corner_up_to_the_kerb_arc`


## Sendungskette: Vertrag
- Thread: Spur 0 der Sendungskette
- Keith: „starte spur 0“, 10.12.2026
- Spec: `docs/specs/sendungskette.md`
- Dateien: `crates/protocol/src/chain.rs`, `crates/sim/src/chain/mod.rs`, `crates/sim/src/chain/testkit.rs`, `crates/content/src/chain/mod.rs`, `content/setups/chain.ron`
- Darf nicht kaputtgehen: Namen und Felder der Kettenkommandos, -events und -abfragen bleiben stabil und haben je genau einen Besitzer; die Simulation ruft die Kette nur an ihren festen Einhängepunkten; die Testwelten halten mit ihren festen Startwerten, was den Spuren zugesagt ist.
- Wächter: `chain_names_have_one_owner`, `chain_spec_names_are_in_the_catalog`, `chain_skeleton_is_complete`, `chain_has_one_hook`, `chain_worlds_are_as_promised`

## Darstellung der Sendungskette (Spur N)
- Thread: Spur N der Sendungskette
- Keith: Umsetzung der Masterplan-Spuren freigegeben, 10.12.2026
- Spec: `docs/specs/sendungskette.md`, Abnahme `docs/specs/sendungskette-abnahme/spur-n.md`
- Dateien: `crates/client/src/world/chain/`, `crates/client/chain-style.ron`, `crates/client/tests/fixtures/chain/`
- Darf nicht kaputtgehen: die Darstellung liest das Spiel nur und sendet kein Kommando; keine Farbwerte im Code; Paketmaße aus procgen.ron; Pakete auf einer Schwelle überlappen nicht und das größere steht unten; jede Testdatei ist lesbar und stimmig; die Schlange am Schalter hält ihre Abstände und bleibt vor der Tür; beim Folgen richtet sich der Kameraabstand nach der Ortsart (80 m, 600 m, 8 km).
- Wächter: `chain_view_sends_no_commands`, `chain_view_has_no_colour_values`, `parcels_on_a_doorstep_stack_without_overlap`, `tier_sizes_come_from_the_kit_and_grow`, `every_fixture_reads_and_checks`, `a_queue_keeps_its_spacing_and_stays_in_front_of_the_door`, `a_site_outside_the_stage_is_refused`, `the_follow_distance_comes_from_the_kind_of_place`

## Güterzug und Portalhubwagen per Code
- Thread: Tripo-Assetliste erstellen und Modelle ausmisten (W4 Modelle)
- Spec: `docs/specs/art-style-und-modell-pipeline.md`
- Dateien: `crates/procgen/src/freight.rs`
- Darf nicht kaputtgehen: Lokomotive mit zwei gleichen Führerständen und Stromabnehmern über dem Dach, Räder aller Schienenfahrzeuge auf der Spurweite und auf Schienenoberkante; der Portalhubwagen fährt über eine Containerreihe und hebt einen Container über zwei gestapelte.
- Wächter: `rail_vehicles_stand_on_the_gauge_and_the_straddle_carrier_clears_a_container`

## Vorfeldgeräte und Propellerflugzeug per Code
- Thread: Tripo-Assetliste erstellen und Modelle ausmisten (W4 Modelle)
- Spec: `docs/specs/art-style-und-modell-pipeline.md`
- Dateien: `crates/procgen/src/apron.rs`
- Darf nicht kaputtgehen: Schlepper, Wagen, Luftfrachtbehälter, Hubbühne und Leitwerk tragen die Firmenfarbe; der Behälter passt auf den Wagen; die Hubbühne hebt bis zur Ladeluke; das Flugzeug steht auf seinen Rädern.
- Wächter: `apron_equipment_carries_the_firm_colour_and_the_turboprop_stands_on_its_wheels`

## Bauten des Güterbahnhofs und Binnenschiff per Code
- Thread: Tripo-Assetliste erstellen und Modelle ausmisten (W4 Modelle)
- Spec: `docs/specs/art-style-und-modell-pipeline.md`
- Dateien: `crates/procgen/src/railyard.rs`, `crates/procgen/src/freight.rs`
- Darf nicht kaputtgehen: der Lokschuppen hat je Gleis ein Tor, durch das die Lokomotive passt; das Stellwerk ist rundum verglast; die Signalbrücke hat je Gleis ein Signal über der Lokomotive; das Binnenschiff liegt mit dem Drehpunkt auf der Wasserlinie.
- Wächter: `goods_yard_buildings_span_their_tracks_and_the_barge_floats_at_its_waterline`

## Sendungskette: Linien und Netz (Spur G)
- Thread: Spur G der Sendungskette
- Spec: `docs/specs/sendungskette.md`, Abnahme `docs/specs/sendungskette-abnahme/spur-g.md`
- Dateien: `crates/sim/src/chain/line.rs`, `crates/sim/src/chain/network.rs`, `crates/sim/tests/chain_g.rs`, `balance/lines.ron`
- Darf nicht kaputtgehen: line.set prüft jede Ablehnung mit eigenem Grund und Code, Abfahrten in Ortszeit werden Welt-Ticks an ihren Wochentagen, die Rückfahrt fährt nach Fahrt und Wendezeit, Express lädt zuerst und Leere nach Vollen über dem Eigenbedarf, Leitwege je Firma laufen auf Postbezirken und hängen nicht von der Reihenfolge ab, Netze sind abgeleitet und nicht in der Prüfsumme, unbekannte Linien und Standorte ändern nichts, Standorte sind Knoten und stellen ihren Postbezirk zu, Behälter für einen Standort finden ihn auch ohne dessen Zustellung, eine Linie fährt nur mit eigenem passendem Fahrzeug und Fahrer in Schicht, sonst fällt die Abfahrt mit Grund aus, die Rückfahrt startet erst am anderen Ende, Behälter bleiben nie im Fahrzeug.
- Wächter: `a_line_runs_on_its_timetable_and_carries_what_is_bound_for_the_far_site`, `without_a_vehicle_the_departure_falls_out_and_nothing_moves`, `a_line_needs_an_own_suitable_free_vehicle_and_a_round_within_one_shift`, `a_line_between_two_depots_routes_the_far_district_and_removing_it_ends_that`, `g08_to_g14_and_g49_every_refusal_has_its_reason`, `local_departures_become_world_ticks_on_their_weekdays`, `the_return_trip_leaves_after_drive_and_turn`, `g20_g25_g26_express_first_late_ones_stay_and_overflow_is_left_behind`, `g37_g38_g41_empties_after_full_ones_and_above_the_own_need`, `the_order_of_the_inputs_does_not_matter`, `tables_are_derived_and_never_compare_or_clone`, `line_commands_refuse_unknown_lines_and_sites_and_change_nothing`

## Sendungskette: Annahme und Standorte
- Thread: Spur B der Sendungskette
- Keith: „mach endlich“, 10.12.2026
- Spec: `docs/specs/sendungskette-abnahme/spur-b.md`
- Dateien: `crates/sim/src/chain/site.rs`, `crates/sim/src/chain/counter.rs`, `crates/sim/src/chain/staff.rs`, `balance/sites.ron`, `locales/de/chain_b.ftl`, `locales/en/chain_b.ftl`
- Darf nicht kaputtgehen: Schalter im Kiosk ohne Miete mit Zeiten und Personal des Betreibers und Provision je Annahme; leerer Laden mit Tagesmiete; Rollen folgen dem Inhalt; Stellen je Schalter, Fahrzeug und Schicht mit arbeitslosen Einwohnern und Tageslohn; Schlange in Ankunftsreihenfolge mit Bedienzeit aus den Daten; Ablehnung bei vollem Lager je Sendung, ohne Geld oder bei geschlossenem Schalter; Briefkasten nur Briefe, Packstation kleinstes passendes Fach, beide rund um die Uhr, Wertsendungen nur am Schalter; Abholung nach 7 Tagen zurück; jede Sendung im Lager steht genau einmal in der Lagerliste.
- Wächter: `b12_a_counter_in_a_kiosk_costs_nothing_and_accepts`, `b19_b20_b21_an_empty_shop_pays_rent_every_day`, `b65_b67_b70_staff_are_citizens_out_of_work_and_get_a_wage`, `b27_b29_b31_b33_the_counter_serves_in_order_of_arrival`, `b39_b40_a_full_store_refuses_per_shipment`, `b48_b49_b60_mailbox_takes_letters_only_at_any_hour`, `b55_b57_the_locker_takes_the_smallest_fitting_compartment`, `b58_b59_pickups_wait_in_the_locker_and_go_back_after_days`, `b42_b43_take_never_more_than_is_there_and_the_store_is_checked`, `c18_delivery_vehicles_give_driver_posts`

## Laderaum im Raster (engine/packing)
- Thread: Spur C Touren und Zustellung
- Keith: engine/packing als Engine-Crate freigegeben, 10.12.2026
- Spec: `docs/specs/sendungskette-abnahme/spur-c.md`
- Dateien: `engine/packing/`, `crates/sim/src/chain/tour/cargo.rs`
- Darf nicht kaputtgehen: Pakete liegen im 125-mm-Raster des Fahrzeugs, nie überlappend und nie über den Rand; was nicht passt, bleibt im Lager und steht in der Liste „nicht mitgenommen“; Briefe reisen in Briefkisten; gleiche Ladeliste ergibt dieselben Zellen.
- Wächter: `exact_fill_leaves_no_gap_and_one_more_does_not_fit`, `too_many_boxes_never_overlap_or_stick_out`, `same_boxes_same_cells`, `overfull_lists_stay_inside_the_space`, `exactly_full_then_one_more_stays`, `letters_take_crates`, `a_broken_load_is_found`

## Zustelltour und Zustellung an der Tür
- Thread: Spur C Touren und Zustellung
- Spec: `docs/specs/sendungskette-abnahme/spur-c.md`
- Dateien: `crates/sim/src/chain/tour.rs`, `crates/sim/src/chain/tour/`, `balance/delivery.ron`, `crates/content/src/chain/delivery.rs`, `locales/de/chain_c.ftl`, `locales/en/chain_c.ftl`
- Darf nicht kaputtgehen: Zum Schluss fährt je Bezirk genau eine Tour mit einem Stopp je Anschrift; Briefe kommen ohne Klingeln in den Hausbriefkasten, Pakete werden übergeben oder vor die Tür gelegt, Wertsendungen nie abgelegt; der Fahrer kehrt vor Schichtende um; was übrig ist, liegt danach wieder im Lager; keine Sendung entsteht oder verschwindet; gleicher Zustand ergibt dieselbe Tour; für alle Firmen gleich.
- Wächter: `delivery_tour_runs_to_the_end`, `same_state_same_tour`, `no_tour_without_shipments_or_driver`, `shift_end_sends_the_tour_home`, `valuable_comes_back_and_waits`, `route_set_reorders_open_stops`, `self_checks_find_broken_tours`, `time_follows_the_amount`, `letters_need_no_ringing`, `delivery_is_the_same_for_every_firm`, `delivery_has_no_floats_and_no_free_randomness`

## Paket vor der Tür mit Regenschaden
- Thread: Spur C Touren und Zustellung
- Spec: `docs/specs/sendungskette-abnahme/spur-c.md`
- Dateien: `crates/sim/src/chain/delivery.rs`, `crates/sim/src/chain/delivery/rules.rs`
- Darf nicht kaputtgehen: Ein abgelegtes Paket liegt ohne Rechenzeit je Tick, bis der Empfänger heimkommt und es hineinnimmt; Regen schadet erst nach der Liegezeit und höchstens einmal; ein beschädigtes Paket bringt genau eine Erstattung; der Diebstahlwurf ist je Einwohner und Paket fest.
- Wächter: `doorstep_parcel_is_taken_in_and_soaked_one_refunded`, `rain_needs_time`, `refund_amounts`, `roll_is_fixed_per_pair`, `some_never_steal`

## Treue nach Zustellung
- Thread: Spur C Touren und Zustellung
- Spec: `docs/specs/sendungskette-abnahme/spur-c.md`
- Dateien: `crates/sim/src/chain/delivery.rs`, `crates/sim/src/chain/delivery/rules.rs`
- Darf nicht kaputtgehen: Treue ändert sich nur mit `loyalty.changed`, bleibt in ihrem Bereich, folgt Laufzeit gegen Erwartung und Art der Zustellung (übergeben ≥ hineingenommen ≥ beschädigt > gestohlen); der Ruf je Firma und Staat passt zu den Treuewerten.
- Wächter: `loyalty_and_reputation`, `loyalty_follows_the_time`, `loyalty_follows_the_ending`, `loyalty_stays_in_range`

## Bauen im Spiel (Spur K der Sendungskette)
- Thread: Spur K Bauen im Spiel
- Spec: `docs/specs/sendungskette-abnahme/spur-k.md`
- Dateien: `crates/sim/src/chain/build.rs`, `crates/sim/src/chain/build/`, `engine/buildkit/src/parts.rs`, `content/yards/`, `content/blueprints/plans/`, `balance/build.ron`
- Darf nicht kaputtgehen: jede Bauhandlung läuft in einer Bausitzung und kostet erst beim Bestätigen; Abbrechen stellt alles wieder her und kostet nichts; abgelehnte Kommandos ändern nichts; Bauteile überlappen nie und stehen nur, wo die Etage hoch genug ist; eine Blaupause oder Vorlage kostet genauso viel wie derselbe Bau von Hand, auch gedreht und gespiegelt; ein gemieteter Laden behält seine Hülle; nach dem Bestätigen kennt das Standort-Register den Inhalt und leitet daraus die Rollen ab; die Staatspost-Blaupausen geben ihre Rollen ohne Prüffund.
- Wächter: `k09_k36_wall_cost_is_face_times_price_booked_on_confirm`, `k37_cancel_restores_and_pays_nothing`, `k96_save_load_mid_session_keeps_everything`, `k57_k60_k68_template_builds_the_same_for_the_same_money`, `k59_turned_and_mirrored_cost_the_same`, `k74_k76_a_rented_shop_keeps_its_hull`, `k78_k81_k84_auto_fit_a_rented_shop`, `k01_k37_the_register_gives_and_takes_the_site`, `standard_plans_match_their_files`, `standard_plans_give_their_roles_without_findings`, `overlap_is_refused_per_level`, `transform_matches_the_shell_transform`
