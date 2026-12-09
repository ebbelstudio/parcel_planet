---
name: content-daten
description: Nutzen bei Arbeit an Datendateien in content/ oder balance/ oder an Sprachdateien in locales/ von Parcel Planet, z. B. neues Fahrzeug, Gebäude, Ware, Preis, Balancing-Wert oder Text. Trigger: Content, RON, Balancing, Datendatei, Fahrzeugtyp, Gebäudetyp, Sprachdatei, Fluent, ftl, Übersetzung, Text-Schlüssel.
---

# Content-Daten und Texte

- Format RON, Ordner siehe `docs/specs/content-daten.md`. Eine Datei darf einen Eintrag oder eine Liste `[ ... ]` enthalten. (Wächter: `content-check`)
- IDs: Kleinbuchstaben, Ziffern, Unterstrich; nie umbenennen. Text-Schlüssel: Kleinbuchstaben mit Bindestrich, beginnend mit dem Bereich. (Wächter: `content-check`)
- Feldnamen tragen die Einheit (`_cents`, `_kmh`, `_g`, `_m`, `_mm`, `_minutes`, `_permille`). Keine Kommazahlen. (Wächter: Schema in `crates/content/src/types.rs`, unbekannte Felder sind Fehler)
- Jeder Text-Schlüssel steht in `locales/de/` und `locales/en/`; deutsche Datei mit Kommentar zu Zusammenhang und Länge. (Wächter: `content-check`)
- Fehlende 3D-Modelle sind Warnungen, mit `content-check --strict-assets` Fehler. (Wächter: `content-check`)
- Neues Feld im Schema: Typ in `crates/content/src/types.rs`, Prüfung in `crates/content/src/load.rs`, Test in `crates/content/tests/load.rs`. (nur Absprache)
- Datenänderungen ändern die Datenprüfsumme und damit die Referenz-Prüfsumme der Simulation (`GOLDEN` in `crates/sim/tests/game.rs`). (Test: `golden_checksum`)
- Sendungen sind nur Briefe und Pakete (`content/parcels/tiers/`). Kein Sperrgut, Schüttgut, keine Flüssigkeiten und keine Container als Sendung; Container, Paletten und Rollbehälter sind nur Bündel für Pakete. Ressourcen sind Standortfaktoren für Industrien, jede Industrie nennt in `ships` die Warengruppen, die sie als Pakete verschickt. (Wächter: `content-check` prüft `ships`; sonst nur Absprache)
- Bauteile der Raster-Editoren stehen in `content/grid_parts/` mit `role`; Scanner brauchen `scanner` mit Fehlerquoten (gedruckt ≤ handschriftlich ≤ beschädigt), Hochbänder `chutes`, Entladen und Nachkontrolle Personal. (Test: `grid_parts_need_consistent_roles_and_scanner_values`)
- Fahrzeuge brauchen Reichweite (`fuel` mit Tank oder Akku), `service_interval_km` und `service_cents`; Anlagen für Fahrzeuge (Zapfsäule, Ladepunkt, Werkstattplatz) zählen `vehicles_per_day` statt Pakete, stehen nur in `SortCentre` oder `FleetYard`, Werkstattplätze haben Personal; `balance/fleet.ron` muss in sich stimmig sein (eigene Werkstatt schneller, Herstellerintervall im Bereich). (Test: `fuel_and_service_values_must_be_consistent`)
- Flugzeuge sind das schnellste Verkehrsmittel: Jedes andere Fahrzeug fährt langsamer als das langsamste Flugzeug (Planet 350 km Radius, Flugzeug 100 km/h, Keith 07.12.2026). (Test: `planes_are_the_fastest_vehicles`)
- Bauraster (Keith 08.12.2026, `docs/konzepte/bauraster.md`): Grundstücksbreiten, -tiefen, Fluchtlinien (`front_m`), Eckhäuser, Wahrzeichen-Grundstücke und Straßenraum (`width_m`) in `content/worldgen` sind ganze Vielfache von `build_grid.module_m` (2 m). Noch abweichende Maße stehen in `KNOWN_OFF`; die Liste wird nur kürzer. (Test: `world_measures_are_whole_modules` in `crates/guards/tests/build_grid.rs`)
- Grundstückskauf (Keith 08.12.2026): `balance/land.ron` mit Raster (grob `cell_m` ist Vielfaches von `fine_m`), Größen, Bodenpreis und Eignung je Anlagentyp (`sites`, ID einmalig, Breite ≤ Länge ≤ längste Seite, `name_key` in `locales/*/world.ftl`). (Test: `land_balance_must_be_consistent`)
