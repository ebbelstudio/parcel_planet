---
name: simulation
description: Nutzen bei Arbeit an crates/sim, crates/server oder crates/protocol von Parcel Planet, also an Kommandos, Events, Abfragen, Einwohnern, Tick, Zufall, Prüfsumme, Replays, Spielständen oder Selbstprüfungen. Trigger: sim, Kommando, Event, Abfrage, Query, Tick, deterministisch, Replay, Prüfsumme, Invariante, Selbstprüfung, Einwohner.
---

# Simulation

- Keine Gleitkommazahlen in `crates/sim`, `crates/protocol`, `crates/content`. (Wächter: `crates/guards/tests/workspace.rs`, clippy `float_arithmetic`)
- Kein Bevy, keine Grafik, kein Netzwerk in `sim`. (Wächter: `crates/guards/tests/workspace.rs`)
- Zustand nur über `Game::apply` (Kommando) und `Game::step` (Tick) ändern. Neue Spieleraktion = neues Kommando in `crates/protocol/src/command.rs`, Beispiel in `crates/protocol/src/catalog.rs`, Katalog neu erzeugen mit `UPDATE_CATALOG=1 cargo test -p protocol catalog`. (Wächter: Test `catalog_file_is_current`)
- Jede Ablehnung hat einen `RejectCode` mit Text-Schlüssel in `locales/de/reject.ftl` und `locales/en/reject.ftl`. (Wächter: `content-check`)
- Jedes Event trägt eine `Cause`. Einwohner-Events nur für beobachtete Einwohner (`watch_citizens`). (nur Absprache)
- Zufall nur über `crates/sim/src/rng.rs`; Entscheidungen einzelner Einwohner über `roll`, damit die Reihenfolge egal ist. Keine `HashMap` im Zustand, nur `BTreeMap` und `Vec`. (Test: `golden_checksum`)
- Ändert sich der Ablauf gewollt, ändert sich die Referenz-Prüfsumme in `crates/sim/tests/game.rs` (`GOLDEN`). Nur bewusst anpassen und im Commit begründen. (Test: `golden_checksum`)
- Neue Felder im Zustand (`State`) gehen automatisch in Spielstand und Prüfsumme ein. Format ändern heißt `SAVE_FORMAT_VERSION` erhöhen. (nur Absprache)
- Selbstprüfungen stehen in `crates/sim/src/invariants.rs` mit festem Code `E-SIM-xxxx` in `RULES`; jeder Code gehört in den Fehlerkatalog der Testschnittstelle. (nur Absprache)
- Tests mit Setup `small_test` (300 Einwohner). Lange Läufe gehören in den Lasttest. (nur Absprache)
- Gelände (Höhe, Boden, Streuobjekte) wird in `crates/sim/src/terrain.rs` aus Startwert, Content und Flüssen berechnet und nie gespeichert; Client und Testschnittstelle nutzen dieselben Funktionen bzw. die Abfragen `terrain.*`. Meer und Küste (`Coast`) folgen aus den Stadtlinien der Staaten; Meeresspiegel ist Höhe 0, Land liegt immer darüber. Gespeichert werden nur Staaten, Flüsse und Häfen. (Test: `crates/sim/tests/terrain.rs`)
- Straßen und Grundstücke jeder Stadt erzeugt `crates/sim/src/streets.rs` bei der Welterzeugung (Hauptstraßen, Zentrum mit Platz, Nebenstraßen, Parks, Grundstücke nach `PlotStyle`), gespeichert im Spielstand. Koordinaten in Dezimetern, Winkel als Kompass (0 = +y) aus der Ganzzahltabelle `crates/sim/src/trig.rs`, keine Gleitkommazahlen. Jedes Gebäude hat `plot`, Segmente haben `stage` und `built`. Gebäudetypen haben `form` (Detached, Row, Corner, Landmark): Reihen- und Eckhäuser setzt `assign_plots` in `crates/sim/src/world.rs` auf angebaute Grundstücke (Breite exakt, Wohlstand gleich, verlorene Wohnungen kommen als kleine Häuser dazu), Wahrzeichen auf die Plätze am Marktplatz; `mark_row_ends` setzt `open_left`/`open_right`. Welterzeugung im Lasttest unter 0,5 s halten. (Test: `crates/sim/tests/streets.rs`)
- Postzulassungen im Ausland stehen in `crates/sim/src/license.rs` (`Licensing` im `State`): Kauf über `license.buy`, Gebühren und verfallende Verwarnungen in `start_day`, Verstöße aus anderen Systemen über `Licensing::warn`. Werte aus `balance/licenses.ron`. Im Heimatland gibt es keinen Eintrag, die Zulassung dort ist nie gefährdet. (Test: `licences_are_sold_only_abroad_in_open_markets`, `unpaid_fees_revoke_the_licence_and_rebuying_costs_more`)
- Wetter (Wind, Niederschlag, Sturmzellen) ist ebenso eine reine Funktion von Startwert, Ort und Spielzeit in `crates/sim/src/weather.rs`; nichts davon kommt in den Spielstand. `weather.changed` vergleicht mit dem neu berechneten Wert des vorigen Wechsels statt mit einem gespeicherten. (Test: `crates/sim/tests/terrain.rs`)
