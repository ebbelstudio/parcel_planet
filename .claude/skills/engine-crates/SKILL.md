---
name: engine-crates
description: Nutzen bei Arbeit an engine/ oder beim Herauslösen spielunabhängiger Systeme (Zufall, Weltkugel, Stadtgenerierung, Mesh-Baukasten, Infrastruktur) aus Parcel Planet in wiederverwendbare Crates. Trigger: Engine, wiederverwendbar, spielunabhängig, engine/, det, herauslösen, Crate verschieben, künftige Spiele.
---

# Engine-Crates

Unter `engine/` liegen Crates, die in künftigen Spielen wiederverwendbar sind. Sie kennen kein Parcel Planet: keine Firmen, Sendungen, Zoll, Coins und keine Datei aus `content/` oder `balance/`.

## Regeln

- Eine Engine-Crate hängt nie an einer Crate unter `crates/`. Spielwerte kommen als Parameter-Structs der Engine-Crate herein, `content` befüllt sie aus den RON-Dateien. (Test: `engine_crates_do_not_depend_on_game_crates` in `crates/guards/tests/workspace.rs`)
- Deterministische Engine-Crates rechnen nur mit Ganzzahlen. (Test: `game_logic_crates_deny_float_arithmetic`)
- `engine/timetable` rechnet nur mit Ganzzahlen, kennt keine Uhr, keinen Kalender und keine Post; Leitwegtabellen sind immer gleich einem Neuaufbau (jede Änderung leert den Zwischenspeicher) und gleich der Direktsuche. (Test: `f46_changes_equal_a_fresh_build`, `f23_f24_f41_search_and_tables_match_brute_force`, `f53_no_game_words` in `engine/timetable/src/tests.rs`)
- `engine/det` hält Hashes, Zufallsströme und die Kompass-Tabelle. Ihre Folgen dürfen sich nie ändern, sonst ändern sich jede Welt, jede Stadt und jedes Replay. (Test: `sequences_never_change`, `reference_values_never_change` in `engine/det/src/`)
- Kleine, heiße Funktionen über Crate-Grenzen bekommen `#[inline]`, weil ohne LTO sonst nicht inlinet wird. (nur Absprache)
- Beim Herauslösen bleibt der alte Pfad als Weiterleitung (`pub use`), damit laufende Threads nicht kollidieren. Aufräumen erst, wenn der Bereich ruht. (nur Absprache)
- `engine/flow` rechnet die Bänder nach den Regeln R1 bis R10 im Kopf von `engine/flow/src/lib.rs`. Wer eine Regel ändert, ändert den Kommentar und die Tests mit; der Zustands-Hash ist festgeschrieben, Blockrechnung und Einzelschritte müssen dasselbe ergeben. (Tests: `d45_state_hash_is_pinned`, `d42_blocks_and_single_steps_agree`, `single_feeder_shortcut_equals_round_by_round`)

## Reihenfolge des Herauslösens

Ein Schritt je Merge, nur wenn kein Thread gerade im betroffenen Bereich arbeitet:

1. `engine/det` (erledigt)
2. `engine/l10n`, `engine/telemetry`, `engine/control` (erledigt; Spiel-Codes kommen über `Catalog::add_codes` herein)
3. `engine/meshkit` (erledigt 09.12.): Mesh, GLB, Palette-Kit, Straßen, Stadtdetails, Natur, Wasser, Seegang, Himmel, Baustellen, Infrastruktur; `crates/procgen` reicht die Module unter den alten Pfaden weiter und behält Pakete, Förderbänder, Grenzposten, Gebäude, Hallen und Grundstücke. Das Spiel setzt den Asset-Ordner mit `kit::set_default_root`.
4. `engine/planet`, `engine/grid`, `engine/blueprint` (erledigt 09.12.; nur die Ordner verschoben, Crate-Namen geblieben)
5. `engine/townkit` (erledigt 09.12.): Stadtanlage (Straßennetz, Blöcke, Grundstücke, Straßennamen), Straßengraph, Gehwege, Parken, Verkehr, Busse und Fußgänger; die Parameter (`StreetGen`, `TrafficBalance` usw.) liegen in `engine/townkit/src/params.rs`, `content` reicht sie weiter. Den Boden gibt das Spiel über das Trait `SiteGround` (in Parcel Planet `TownGround` in `crates/sim/src/terrain.rs`). `sim` reicht die Module unter den alten Pfaden weiter. Ortszeit bleibt in `sim`, sie hängt an Uhr und Weltkugel.
7. `engine/orbitcam` (erledigt 09.12.): Orbit-Kamera vom Straßenzoom bis Orbit, Eingabe, Grenzen; das Spiel gibt die Pan-Funktion (Kugel) und die Platzierung über dem Gelände. Offen: Minimap-Kugel als Bevy-Teil (hängt an Spielabfragen und UI-Kit).
8. `engine/viewrange` (10.12.): Sichtweiten je Objektklasse als Daten, Bevys `VisibilityRange` daraus, Zählung je Klasse; das Spiel gibt die Tabelle und die Zuordnung der Modelle.
9. `engine/buildkit` (10.12., neu gebaut, nicht herausgelöst): freies Bauen nach Software Inc. Wände als Einheitsschritte auf dem 1-m-Raster, Räume als Flächen des Wandgraphen, Kennungen bleiben beim Teil mit der ersten Ecke, Prüfung ohne Text (Codes `build-reject-…`, `build-problem-…`). Grenzen und Kataloge kommen als `Kit` herein, `ContentSet::build_kit` füllt es. Abnahme: `docs/specs/sendungskette.md`, Tests in `engine/buildkit/tests/suite/`.
10. `engine/flow` (10.12., neu gebaut, nicht herausgelöst): Bandrechnung der Sortierzentren; das Spiel (Spur E) gibt Parameter und Router herein.
11. `engine/housekit` (10.12., herausgelöst aus dem Ordner building von procgen): Häuser und Läden aus Beschreibungen (`Spec`, RON) oder gewürfelt (`Design::roll`), Fassaden, Dächer, Nah- und Fernfassung; hängt nur an meshkit. Werte und Farben (`house.*`, `roof.*`, Palettenrollen) gibt das Spiel über `meshkit::Kit`, die Crate-Doku listet jeden gelesenen Wert (Test: `every_value_the_library_reads_is_listed_in_its_documentation`); den Ordner der Hausbeschreibungen gibt das Spiel an `templates(dir)`. procgen reicht alles unter `procgen::building` weiter; Hallen (`industry`) und Grundstücke (`estate`) bleiben in procgen.
6. `engine/ui_kit` (erledigt; das Spiel gibt seine Tokens aus `crates/client/tokens.ron` herein, Firmen- und Staatsfarben heißen im Kit Team und Region)

Eigenes Repo erst, wenn ein zweites Spiel startet (`git subtree split --prefix=engine`).
