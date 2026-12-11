# Parcel Planet – Arbeitsregeln für Agenten

Parcel Planet ist ein nativer Desktop-Logistik-Tycoon (Rust + Bevy). Grundlage aller Arbeit:

- Design: `docs/design-dokument.md` (Quelle: https://claude.ai/artifact/By6nQLWzDBJVhGqsFFfasJ)
- Specs und Frameworks: `docs/specs/` (Quelle: https://claude.ai/artifact/NxVzdGeqsVDApCaPMjJXWz)
- Darstellung, Licht und Modellbau: `docs/specs/darstellung-leitfaden.md`

Die Online-Dokumente sind führend. Neue Entscheidungen werden dort eingetragen und danach hier im Repo nachgezogen.

## Feste Regeln

- Jede Änderung am Spielzustand läuft über Kommandos (`docs/specs/kommandos-und-events.md`).
- Keine festen Texte, Farben oder Spielwerte im Code: Texte in `locales/`, Farben und Abstände in UI-Tokens, Spielwerte in `content/` und `balance/`.
- Das Spiel muss für Claude vollständig ohne Fenster bedienbar und prüfbar sein (`docs/specs/testschnittstelle-und-logs.md`).
- Alles ist übersetzbar, Deutsch und Englisch von Anfang an.
- Bezeichner, Kommentare und Commit-Nachrichten auf Englisch, Specs und Design auf Deutsch.
- Jedes Modell liegt in einem Format vor, das Blender öffnet: GLB, nachbearbeitete Modelle zusätzlich als Blender-Datei. Per Code gebaute Teile schreibt `pp-procgen gallery` als GLB mit benannten Farbmaterialien (Skill `3d-assets`).
- In `sim` keine Gleitkommazahlen in der Spiellogik, Geld in ganzen Hundertsteln der Planetenwährung Coins, deterministischer Zufall.

## Referenzbilder

Alle von Keith abgenommenen Referenzen (Firefly-Bilder usw.) liegen im Hauptordner unter referenzen/ und nicht in git. Neue fertige Referenzen kommen dorthin, nummeriert und nach Thema in Unterordnern, jeweils in zwei Fassungen:

- referenzen/originale/<thema>/NN-name.png: das unveränderte Original.
- referenzen/<thema>/NN-name.jpg: Fassung für Firefly, JPG Qualität 92 in voller Auflösung, sicher unter dem Firefly-Limit von 20 MB (z. B. mit `sips -s format jpeg -s formatOptions 92`).

Beispiel: referenzen/originale/stadtbild/01-region-hamburg.png und referenzen/stadtbild/01-region-hamburg.jpg. Verworfene Referenzbilder werden gelöscht, nicht aufbewahrt (Keith, 10.12.2026); einen Ordner für Verworfenes gibt es nicht. Wie die Bilder aussehen müssen, legt der Style- und Designguide fest (Link in `docs/specs/art-style-und-modell-pipeline.md`). Das Aufräumskript fasst den Ordner nicht an.

## Nach main nur über das Merge-Tor

main ist gesperrt. Ein Branch kommt nur mit `scripts/merge-to-main.sh` aus seinem Worktree nach main: Es holt main herein, meldet verlorene Zeilen anderer Threads und geänderte Tests, lässt alle Prüfungen laufen und spult main vor. Fertige Features stehen mit ihren Wächter-Tests in `docs/features.md`. Einzelheiten: Skill `zusammenfuehren`.

## Pflicht-Prüfung bei jeder Implementierung

Regel von Keith: Bei jedem Arbeitsschritt diese Punkte durchgehen und das Ergebnis in der Abschlussmeldung festhalten.

- [ ] **Worktree:** Vor Beginn prüfen, ob die Arbeit einen eigenen Git-Worktree braucht. Immer dann, wenn parallel ein anderer Thread im selben Bereich arbeitet oder die Änderung länger als eine Sitzung dauert.
- [ ] **Bestehender Code:** Berührten Code auf Vereinfachung, doppelte Logik und bessere Struktur prüfen und verbessern.
- [ ] **Tests:** Veraltete oder doppelte Tests entfernen, fehlende Tests für die Änderung ergänzen.
- [ ] **Performance und Speicher:** Tickdauer, Bildrate und Arbeitsspeicher vor und nach der Änderung über `perf.stats` und den Lasttest messen. Verschlechterungen begründen oder beheben, Verbesserungsmöglichkeiten umsetzen oder notieren.
- [ ] **Spielmechanik:** Änderung über die Testschnittstelle durchspielen und gezielt nach Fehlern in der Mechanik suchen: unlogische Ergebnisse, Ausnutzbares, Geld oder Sendungen aus dem Nichts, Sackgassen. Funde mit Replay melden.

## Schnelle Tests von Anfang an

Regel von Keith: Tests werden vom ersten Tag an auf Geschwindigkeit optimiert.

| Stufe | Läuft | Zeitbudget gesamt |
| --- | --- | --- |
| Schnell | bei jeder Änderung, nur betroffene Crates | unter 30 Sekunden |
| Integration | vor jedem Merge | unter 5 Minuten |
| Lang | nächtlich: Lasttest, Replays, Balancing-Läufe, Screenshot-Vergleich | unter 60 Minuten |

- Tests laufen parallel (cargo-nextest, Einstellungen `.config/nextest.toml`) mit Build-Cache: sccache (`.cargo/config.toml`) hält alles Übersetzte für alle Worktrees bereit, auch die eigenen Crates, weil inkrementelles Bauen aus ist (`Cargo.toml`). Ein Worktree ohne target ist damit in wenigen Minuten statt 20 Minuten gebaut (Messung 10.12.2026).
- Jeder Compiler-Lauf geht über `scripts/rustc-wrapper.pl`: Auf dem ganzen Mac laufen höchstens 4 gleichzeitig (Umgebungsvariable `PP_BUILD_SLOTS`), weitere warten. Während das Merge-Tor läuft, warten alle anderen Builds ganz; das Tor selbst wartet nie (`PP_BUILD_PRIORITY=1`). Das gilt für jeden Worktree, der main enthält, ohne eigenes Zutun.
- Regel von Keith (10.12.2026): Threads testen nur die betroffenen Crates mit `scripts/test-changed.sh` (geänderte Crates, alle davon abhängigen und die Wächter-Tests). Den ganzen Workspace bauen und testen nur das Merge-Tor und der nächtliche Lauf, kein `cargo test --workspace` und kein `cargo build --workspace` im Thread. (nur Absprache)
- Kleine Testwelten statt voller Planet: wenige hundert Einwohner, fester Startwert.
- Gespeicherte Zwischenstände statt langer Vorlaufzeit: Ein Test startet aus einem Spielstand, statt erst 30 Spieltage zu simulieren.
- Jeder Test hat ein Zeitlimit. Ein Test, der sein Budget überschreitet, gilt als Fehler und wird beschleunigt oder in eine langsamere Stufe verschoben.
- Der Testlauf meldet die 10 langsamsten Tests. Wer am Code arbeitet, schaut sie sich mit an.

## Fertig heißt

Abnahme der Spec über die Testschnittstelle nachgewiesen, Tests grün, Logs ohne Fehler, neue Entscheidungen im Design-Dokument eingetragen.

## Orientierung im Code

Crates unter `engine/` kennen kein Parcel Planet und sind für künftige Spiele wiederverwendbar (Skill `engine-crates`).

| Ort | Inhalt |
| --- | --- |
| `crates/protocol/` | IDs, Kommandos, Events mit Ursache, Ablehnungen, Replays; Katalog in `docs/katalog.md` |
| `crates/sim/` | deterministische Simulation (Tick, Zufall, Einwohner, Selbstprüfungen); Lasttest `pp-loadtest` |
| `crates/sim/src/chain/` | Sendungskette: eine Datei je Spur des Parallelplans, Schnittstellen in `crates/sim/src/chain/mod.rs`, Testwelten in `crates/sim/src/chain/testkit.rs`; Namen und Besitz in `crates/protocol/src/chain.rs` |
| `crates/server/` | `Session`: Kommando-Reihenfolge, Replay-Aufzeichnung, `replay_run`, Spielstände |
| `crates/content/` | Laden und Prüfen von `content/` und `balance/`; Programm `content-check` |
| `engine/l10n/` | Fluent-Texte aus `locales/`, Zahlen- und Geldformate, Schlüsselprüfung, Pseudo-Sprache `qps` |
| `crates/guards/` | Wächter-Tests für die Regeln dieser Datei |
| `engine/telemetry/` | JSON-Logs, Ringpuffer, Fehlercode-Katalog (Engine-Codes `engine/telemetry/error-codes.ron`, Spiel-Codes `crates/protocol/error-codes.ron`), Absturzberichte |
| `engine/control/` | JSON-RPC 2.0: Router, stdio- und Port-Transport, Event-Abos, Client |
| `crates/headless/` | `pp-headless`: Spiel ohne Fenster mit allen Spielmethoden |
| `crates/tools/` | `pp-cli`: Methoden aufrufen, Skripte, Fehlercodes erklären |
| `engine/ui_kit/` | UI-Kit: Tokens, UiId, Komponenten auf Bevy UI, UI-Baum; die Tokens des Spiels liegen in `crates/client/tokens.ron` |
| `crates/client/` | `pp-client`: Bevy-Client mit Komponenten-Galerie, Skript-Steuerung, Screenshots |
| `crates/procgen/` | prozedurale Welt-Elemente ohne Engine (Häuser und Läden über `engine/housekit`, Hallen für Gewerbe und Industrie, Straßen, Zäune, Gleise, Felder, Brücken, Baustellen, Verfall, Pakete, Terminals, Förderbänder, Wetter-Optik, Seegang); `pp-procgen`, Daten `assets/pipeline/procgen.ron` |
| `engine/det/` | Hashes, Zufallsströme, Kompass-Tabelle |
| `engine/townkit/` | Stadtanlage und Straßenverkehr: Straßennetz, Grundstücke, Straßennamen, Gehwege, Parken, Autos, Busse, Fußgänger; Boden über das Trait `SiteGround` |
| `engine/orbitcam/` | Orbit-Kamera für Bevy vom Straßenzoom bis Orbit; `crates/client/src/world/camera.rs` setzt sie mit Presets und Kugel-Pan ein |
| `engine/viewrange/` | Sichtweiten je Objektklasse als Daten (Abstand zur Kamera, Überblenden), Zählung für `view.lod`; die Tabelle des Spiels steht in `crates/client/world-style.ron` (`view_ranges`) |
| `engine/housekit/` | Häuser, Häuser mit Laden und Läden aus Beschreibungen (RON) oder gewürfelt, Fassaden, Dächer, Nah- und Fernfassung; Werte und Farben über `meshkit::Kit` |
| `engine/meshkit/` | allgemeiner Mesh-Baukasten (Mesh, GLB, Palette-Kit, Straßen, Stadtdetails, Natur, Wasser, Seegang, Himmel, Baustellen); `crates/procgen` baut darauf auf |
| `engine/planet/` | Weltkugel: Würfelkugel, Platten, Klima, Flüsse, Staaten, Grenzen, Städte, Fernnetz |
| `engine/grid/` | Bauraster auf der Kugel nach Dyson Sphere Program |
| `engine/blueprint/` | Blaupausen auf dem Bauraster |
| `engine/buildkit/` | freies Bauen nach Software Inc.: Wände auf 1 m in acht Richtungen, Räume aus Wandzügen, Etagen, Öffnungen, Prüfung der Hülle; Daten in `content/rooms/` und `content/walls/` |
| `engine/flow/` | Bandrechnung: Abschnitte mit Warteschlangen, Durchsatz je Schritt als Bruch, Rückstau, Personalanteil, reihum zuteilende Zusammenläufe; rechnet nur aktive Abschnitte; Messprogramm `flow-bench`, Bericht `docs/berichte/flow-lasttest.md` |
| `engine/timetable/` | Fahrpläne mit Periode, Schluss und Umsteigezeit, früheste Ankunft oder billigster Weg, Leitwegtabellen je Knoten; Messprogramm `timetable-bench` |
| `docs/berichte/` | Messberichte, z. B. Lasttest |

Rust liegt unter `~/.rustup/toolchains/stable-aarch64-apple-darwin/bin` und ist nicht im PATH: vor `cargo` diesen Ordner voranstellen.

Jeder Worktree baut in sein eigenes Verzeichnis target. Build-Ausgaben liegen auf der externen Platte Ebbel Studio (Keith, 11.12.2026): target ist in jedem Worktree ein Link nach /Volumes/Ebbel Studio/software/parcel planet/build/<worktree>/target (Hauptordner: `main`), der sccache-Cache liegt in build/sccache (Umgebungsvariable `PP_BUILD_VOLUME`). Die Platte ist von Time Machine ausgenommen, daher hält dort kein lokaler Schnappschuss gelöschte Builds fest. Neue Worktrees bekommen den Link über den git-Hook `scripts/githooks/post-checkout`, bestehende beim nächsten Aufräumlauf. Ist die Platte nicht angesteckt, wird intern gebaut: `scripts/test-changed.sh` und das Merge-Tor prüfen das vor jedem Build und entfernen einen verwaisten Link, der Aufräumlauf alle 15 Minuten ebenso; ein direkter cargo-Aufruf mit verwaistem Link scheitert bis dahin. Kein gemeinsames `target-dir` und kein `CARGO_TARGET_DIR` über Worktrees hinweg: Cargo erkennt Quellen in Worktrees als dasselbe Paket und hält dann Binärdateien aus einem anderen Worktree für aktuell (veraltete Programme und Tests mit fremdem Stand, 07.12.2026). Klein bleiben die Builds durch die Profile in Cargo.toml (Abhängigkeiten ohne Debug-Infos). Speicherplatz räumt ein launchd-Job alle 15 Minuten selbst auf (`scripts/clean-targets.sh --auto`, Vorlage `scripts/launchd/com.parcelplanet.clean-targets.plist`, Log `~/Library/Logs/parcel-planet-clean.log`): Er entfernt Worktrees, deren Branch in main gemergt ist, die keine offenen Änderungen haben, seit 6 Stunden unberührt sind und in denen kein Prozess läuft; der Branch bleibt. Von git ignorierte Dateien außer Build-Ausgaben sichert er vorher in den Ordner .worktree-archive im Hauptordner. Das target eines Worktrees, in dem 30 Minuten nichts passiert ist und kein Build läuft, löscht er ganz (ein Neubau kostet dank sccache nur etwa 3,5 Minuten). Bei weniger als 60 GB frei löscht er zusätzlich incremental der übrigen Worktrees ohne laufenden Build. Außerdem löscht er bei jedem Lauf alte Build-Einheiten der eigenen Crates (je Crate bleiben die 10 neuesten unter `target/<profil>/build/<crate>/`), sonst wächst target mit jeder Codeänderung um Hunderte MB. Jeder Lauf nimmt alle Ordner target, die noch auf der internen Platte liegen, von der Time-Machine-Sicherung aus (`tmutil addexclusion`); lokale Schnappschüsse halten dort gelöschte Build-Ordner trotzdem bis zu 24 Stunden fest. Nach jedem Merge räumt `scripts/merge-to-main.sh` die Build-Reste des Worktrees selbst auf, und ein Thread, der auf die Sperre des Merge-Tors wartet, verliert dabei sein ganzes target (`clean-targets.sh --waiting`), weil das Tor nach dem Hereinholen von main ohnehin neu baut. Regel für Threads: Wer fertig ist, entfernt seinen Worktree mit `git worktree remove`; Keith muss nie selbst ans Aufräumen denken. Von Hand: `scripts/clean-targets.sh` (`--dry-run` zeigt nur an). Programme finden ihre Daten zur Laufzeit (`content::repo_root`: Umgebungsvariable `PP_ROOT`, sonst aktueller Ordner und darüber).

Prüfen: `scripts/test-changed.sh` (im Thread), `cargo nextest run --workspace` (nur Merge-Tor und nächtlich), `cargo clippy --workspace --all-targets`, `cargo run -p content --bin content-check`, Lasttest `cargo run --release -p sim --bin pp-loadtest`.

| Arbeit an | Skill |
| --- | --- |
| Abschlussmeldung einer Aufgabe | `fertigmeldung` |
| Merge nach main, Konflikte, Feature-Register | `zusammenfuehren` |
| Simulation, Kommandos, Events, Selbstprüfungen | `simulation` |
| Datendateien, Balancing-Werte, Sprachdateien | `content-daten` |
| Spiel ohne Fenster bedienen, Logs, Fehlercodes, Abstürze, Replays | `testschnittstelle` |
| Oberfläche, UI-Kit, Tokens, Galerie, Screenshots | `oberflaeche` |
| 3D-Modelle, Meshy, Asset-Pipeline, Aufkleber | `3d-assets` |
| Prozedurale Welt-Elemente, Seegang, Verfall, Baustellen | `prozedurale-welt` |
| Wiederverwendbare Engine-Crates unter `engine/` | `engine-crates` |
