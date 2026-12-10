# Testschnittstelle und Logs

Claude, Tests und Bots steuern das Spiel über eine einzige Schnittstelle: JSON-RPC 2.0 über Standard-Ein- und -Ausgabe oder einen lokalen Port. Dieselben Methoden gelten für das Programm ohne Fenster und für den laufenden Client. Zuständig: Thread "Testschnittstelle", mit dem Fundament zusammen im ersten Bauabschnitt.

## Programme

- `pp-headless`: Spiel ohne Fenster. Startet Partien, nimmt Kommandos, spult Zeit vor, liefert Zustände. Grundlage für Claude, automatische Tests und Balancing-KI.
- `pp-client --control-port 7878`: der normale Client mit offener Steuerschnittstelle, nur im Entwicklermodus und nur auf localhost.
- `pp-cli`: kleines Kommandozeilen-Werkzeug, das Methoden aufruft und Ergebnisse lesbar ausgibt, etwa `pp-cli query firm.finances --firm 1`.

## Methoden

| Methode | Zweck | headless | Client |
| --- | --- | --- | --- |
| `game.new` | Partie mit Startwert und Einstellungen anlegen | ja | ja |
| `game.load`, `game.save` | Spielstand laden, speichern | ja | ja |
| `cmd.send` | Kommando senden, Ergebnis mit Events oder Ablehnung | ja | ja |
| `time.advance` | um Ticks vorspulen oder bis zu einer Bedingung | ja | ja |
| `query.*` | alle Abfragen aus `kommandos-und-events.md` | ja | ja |
| `events.subscribe`, `events.poll` | Events mitlesen | ja | ja |
| `log.tail` | letzte Logeinträge, filterbar nach Stufe, System, Tick | ja | ja |
| `errors.list` | alle Fehler und Regelverstöße seit Start | ja | ja |
| `invariants.check` | Selbstprüfungen sofort ausführen | ja | ja |
| `replay.run` | Replay abspielen und Prüfsummen vergleichen | ja | nein |
| `perf.stats` | Tickdauer, Objektzahlen, Speicher, Bildrate | ja | ja |
| `ui.tree` | UI-Baum als JSON mit IDs und Texten | nein | ja |
| `ui.click`, `ui.type`, `ui.hover` | Bedienelement über `UiId` auslösen | nein | ja |
| `camera.set` | Kamera auf Position oder benannte Voreinstellung | nein | ja |
| `camera.state`, `camera.input` | Kamerazustand mit Zoombereich; Kamera wie mit Tasten, Mausrad und Zeiger fahren | nein | ja |
| `view.lod` | Sichtweiten je Objektklasse und was die Kamera davon gerade zeichnet | nein | ja |
| `screenshot` | Bild aus Kamera, Größe, optional ohne UI, als PNG-Datei | nein | ja |

## Screenshots

- Der Client kann ohne sichtbares Fenster in ein Bild rendern. Damit funktionieren Screenshot-Tests auch in der Cloud.
- Benannte Kameras für wiederholbare Bilder: `globe`, `city_overview`, `street`, `sorting_center`, `vehicle_interior`, `ui_gallery`.
- Screenshot-Tests vergleichen mit gespeicherten Referenzbildern und melden Abweichungen über einer Schwelle.

## Logs

- Alle Programme loggen über `tracing` als JSON-Zeilen in `logs/<programm>-<datum>.jsonl`, mit Rotation.
- Pflichtfelder: Zeit, Tick, Stufe, System, Firma (wenn vorhanden), Meldungs-Code, Daten.
- Fehlercodes sind fest: `E-<SYSTEM>-<NUMMER>`, zum Beispiel `E-SIM-0012`. Jeder Code ist in einem Katalog erklärt.
- Die letzten 10.000 Einträge liegen zusätzlich im Speicher und sind über `log.tail` sofort abrufbar.

## Absturzberichte

Bei einem Absturz schreibt das Programm `crashes/<zeit>/` mit Fehlermeldung, Aufrufkette, Version, Startwert, Datenprüfsumme, Replay bis zum Absturz und den letzten 1.000 Logzeilen. `replay.run` auf diesen Ordner stellt den Absturz nach.

## Selbstprüfungen

- Regeln als eigene Funktionen in `sim`, im Entwicklermodus nach jedem Tick, sonst stündlich in Spielzeit.
- Startliste: Geldmenge bleibt erhalten (nur bekannte Quellen und Senken), jede Sendung hat Absender, Empfänger und Ort, jeder Einwohner hat eine Wohnung, kein Fahrzeug ist doppelt vorhanden oder verschwunden, kein Lager ist negativ.
- Verstöße werden als Fehler mit Code geloggt und hängen das Replay an.

## Entwicklerwerkzeuge

Zusätzlich zur eigenen Schnittstelle kann im Entwicklermodus das Bevy Remote Protocol aktiv sein, um Objekte der Engine direkt zu untersuchen. Es ersetzt die eigene Schnittstelle nicht, weil es keine Spielkommandos kennt.

## Abnahme

- Claude legt über `pp-headless` eine Partie an, kauft einen Postwagen, setzt eine Route, spult einen Tag vor und liest die zugestellten Sendungen aus, ohne Hilfe eines Menschen.
- Claude startet den Client, klickt sich per `ui.click` in das Finanzmenü und speichert einen Screenshot.
- Ein absichtlich ausgelöster Absturz lässt sich aus dem Bericht nachstellen.

## Umsetzung und Festlegungen (07.12.2026)

- Transport: eine JSON-RPC-2.0-Nachricht je Zeile, auch Stapel (Arrays). Fehler tragen ihren festen Code immer in `error.data.code`. Ablehnungen von Kommandos sind normale Ergebnisse (`rejected`), keine Fehler.
- Der Steuerport bindet nur an 127.0.0.1. `--control-port 0` wählt einen freien Port und meldet ihn auf stderr.
- Fehlercodes: Systemname aus Großbuchstaben und Ziffern, erster Buchstabe Pflicht (`E-L10N-0001`). Katalog des Spiels in `crates/protocol/error-codes.ron`, Codes der Engine-Crates in `engine/telemetry/error-codes.ron`, abrufbar über `errors.explain` und `pp-cli explain`.
- Absturz einer Methode beendet `pp-headless` nicht. Die Antwort nennt den Berichtsordner, danach lehnen Spielmethoden ab, bis `game.new` oder `game.load` aufgerufen wird.
- Ein Absturzbericht enthält das Replay bis zum Beginn des abgestürzten Aufrufs und den Aufruf selbst. `replay.run` auf den Ordner spielt das Replay mit Prüfsummen ab und führt den Aufruf erneut aus. Das Ergebnis `crash.reproduced` sagt, ob derselbe Absturz wieder auftritt.
- `time.advance` nimmt `ticks`, `hours`, `days` oder `until` (Event-Name oder `bereich.*`) mit `max_ticks`, höchstens 10.000.000 Ticks je Aufruf.
- Zusätzliche Methoden: `program.info`, `program.shutdown`, `log.stats`, `errors.explain`, `events.unsubscribe`, `game.replay`, `rpc.methods`, im Entwicklermodus `debug.crash` und `debug.log`.
- `pp-cli script` führt viele Aufrufe in einer Partie aus, eine Zeile je Aufruf.
- Der Client `pp-client` öffnet mit `--control-port` denselben Steuerport. `ui.click`, `ui.hover`, `ui.type`, `ui.set_value`, `frames.wait` und `screenshot` antworten erst nach einigen Bildern, wenn die Wirkung eingetreten bzw. die Datei geschrieben ist. Deshalb gehen sie nur als einzelne Anfrage, nicht im Stapel.
- Screenshots der Galerie brauchen ein sichtbares Fenster. macOS zeichnet ein mit `--hidden` verstecktes Fenster nicht, das Bild wäre leer. `screenshot` lehnt dann mit `E-CLIENT-0006` ab. Bei gesperrtem Bildschirm rechnet der Client zwar weiter, macOS liefert aber nur ein weißes Bild. `screenshot` lehnt dann mit `E-CLIENT-0007` ab. `ui.tree` und Eingaben funktionieren auch versteckt.
- Die 3D-Weltansicht (`pp-client --view world`, Standard) fotografiert über eine zweite Kamera, die in ein Bild zeichnet. Das klappt auch bei gesperrtem Bildschirm oder verstecktem Fenster, zeigt aber keine Oberfläche.
- `camera.set` kennt `ui_gallery` in der Galerie und `city_overview`, `street`, `city_low` und `harbour` (Blick vom Land hinter dem Hafen auf die Reede, nur in Städten mit Hafen) in der Weltansicht. `globe`, `sorting_center` und `vehicle_interior` kommen mit ihren Ansichten. Zu jeder Voreinstellung lassen sich `focus_x`, `focus_z` oder `lat_deg` und `lon_deg`, `yaw_deg`, `pitch_deg` (die gesehene Neigung) und `distance_m` (15 m bis 1.100 km) angeben. `camera.state` nennt Blickpunkt, Drehung, Neigung, Abstand und den Zoombereich (`street`, `city`, `region`, `continent`, `orbit`). `camera.input {pan, fast, turn, tilt, wheel_lines, pointer, seconds}` fährt die Kamera in festen Schritten von 1/60 s wie mit Tasten, Mausrad und Zeiger und lässt sie ausgleiten (`docs/specs/zoomstufen-und-kamera.md`).
- Nur im Client: `world.clouds {on?, cover?}` schaltet die Wolkenschicht wie Taste C und setzt den Anteil fliegender Wolken (0 bis 1, `null` folgt wieder dem Wetter); Antwort wie `world.stats` → `clouds` (on, cover, forced, flying, drawn, shadow_casters, wind).
- Nur im Client: `world.stats` meldet Zustand und Last der Weltansicht (Gebäude, Streuobjekte, Geländestücke, Modelle, Reisende je Verkehrsmittel, Spielzeit, Tickdauer, Entitäten, `ready`), `world.pause {paused}` hält die Spielzeit der Ansicht an, `world.sea {beaufort, from_deg?}` setzt den Seegang der Ansicht (Windstärke 0 bis 12; das Wetter des Spiels bleibt unverändert, `beaufort: null` folgt wieder dem Wetter), `world.follow {mode}` (walk, bus, car) richtet die Kamera auf den nächsten Reisenden dieses Verkehrsmittels und folgt ihm, bis er ankommt oder die Kamera von Hand bewegt wird.
