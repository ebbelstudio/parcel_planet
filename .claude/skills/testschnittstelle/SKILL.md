---
name: testschnittstelle
description: Nutzen, wenn das Spiel ohne Fenster bedient, geprüft oder untersucht wird oder wenn an Logs, Fehlercodes, Absturzberichten, Replays, pp-headless, pp-cli oder der Steuerschnittstelle gearbeitet wird. Trigger: pp-headless, pp-cli, JSON-RPC, log.tail, errors.list, Fehlercode, Absturz, crashes, Replay, Steuerport, Testschnittstelle, perf.stats.
---

# Testschnittstelle

Spec: `docs/specs/testschnittstelle-und-logs.md`. Code: `engine/telemetry` (Logs, Fehlerkatalog, Absturzberichte), `engine/control` (JSON-RPC, Router, Transporte, Events, Client), `crates/headless` (pp-headless), `crates/tools` (pp-cli), `crates/client/src/control.rs` (Steuerport des Clients).

## Spiel bedienen

```
cargo build -p headless -p tools
target/debug/pp-cli --compact script sitzung.txt     # eine Partie, ein Aufruf je Zeile
target/debug/pp-cli call log.tail min_level=warn limit=20
target/debug/pp-cli explain E-SIM-0001               # ohne laufendes Spiel
```

Eine Skriptzeile ist `methode`, `methode key=value ...` oder `methode {json}`. Typischer Ablauf:
`game.new {"seed": 7}`, `cmd.send {"firm": 0, "command": {"vehicle.buy": {"model": "postvan_a"}}}`,
`time.advance days=1` (oder `ticks`, `hours`, `until=day.started`), `query.firm.finances {"firm": 0}`,
`invariants.check`, `errors.list`. Alle Methoden: `rpc.methods`; Abfragen und Kommandos: `docs/katalog.md`.

pp-headless direkt: eine JSON-RPC-2.0-Nachricht je Zeile auf stdin, Antworten auf stdout.
`--control-port 0` öffnet zusätzlich einen Port nur auf 127.0.0.1, `--dev` erlaubt `debug.*` und prüft nach jedem Tick.

## Client bedienen

```
target/debug/pp-client --control-port 0          # meldet "pp-client control port <adresse>" auf stderr
target/debug/pp-cli --port <port> call ui.click id=gallery.overlays.open_panel
target/debug/pp-cli --port <port> call screenshot path=/abs/pfad/finanzen.png
```

Methoden: `ui.tree`, `ui.click`, `ui.hover`, `ui.type`, `ui.set_value`, `camera.set`, `camera.state`, `camera.input`, `view.lod` (Sichtweiten je Objektklasse und was gerade gezeichnet wird), `screenshot`, `frames.wait`, `perf.stats` (Bildzeiten, Speicher), `program.shutdown`, dazu `log.tail` und `errors.list`.
Eingaben und Screenshots antworten erst, wenn sie wirkten bzw. die Datei geschrieben ist; im Stapel lehnt der Client sie mit `E-CLIENT-0005` ab.

## Regeln

- Screenshots nur mit sichtbarem Fenster: macOS zeichnet ein Fenster mit `--hidden` nicht, `screenshot` lehnt dann mit `E-CLIENT-0006` ab, bei gesperrtem Bildschirm mit `E-CLIENT-0007` (macOS liefert dann nur ein weißes Bild). `ui.tree` und Eingaben gehen auch versteckt. (Test: `crates/client/tests/control_port.rs`)

- stdout von pp-headless trägt nur JSON-RPC, Logs gehen in den Ordner logs und ab Warnung nach stderr. (Test: `crates/headless/tests/headless.rs`)
- Loggen nur über `tracing` mit Feld `system`; Fehler zusätzlich mit `code`. (nur Absprache)
- Jeder Fehlercode `E-<SYSTEM>-<NUMMER>` steht in einem Katalog, sortiert, mit Erklärung auf Deutsch: Codes des Spiels in `crates/protocol/error-codes.ron`, Codes der Engine-Crates (E-CRASH, E-L10N, E-RPC, E-TEL) in `engine/telemetry/error-codes.ron`. Jedes Programm meldet den Spielkatalog beim Start mit `telemetry::Catalog::add_codes(protocol::ERROR_CODES)` an. (Test: `catalog_is_valid`, `game_catalog_is_valid`, `sim_rule_codes_are_in_the_catalog`; unbekannte Codes zählt `log.stats` als `unknown_codes_total`)
- Fehlerantworten tragen ihren Code in `error.data.code`; Ablehnungen von Kommandos sind normale Ergebnisse, keine Fehler. (Test: `crates/headless/tests/game.rs`)
- Eine abgestürzte Methode beendet pp-headless nicht: Antwort `E-RPC-0005` mit `data.report`, danach lehnen Spielmethoden mit `E-HEADLESS-0006` ab, bis `game.new` oder `game.load`. (Test: `intentional_crash_is_reproduced_from_its_report`)
- Neue Methoden, die den Spielzustand ändern, kommen in `rerun_game_method` in `crates/headless/src/game.rs`, damit `replay.run` einen Absturz in ihnen nachstellen kann. (nur Absprache)

## Absturz untersuchen

`crashes/<zeit>/` enthält `report.json` (Meldung, Ort, Tick, Startwert, laufender Aufruf), `backtrace.txt`, `replay.json` und `log-tail.jsonl`.
`pp-cli --dev call replay.run path=crashes/<zeit>` spielt das Replay mit Prüfsummen ab und führt den abgestürzten Aufruf erneut aus; `crash.reproduced` sagt, ob derselbe Absturz wieder auftritt.
