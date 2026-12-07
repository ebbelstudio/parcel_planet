# Lasttest Simulation

- Datum: automatisch erzeugt von `pp-loadtest`
- Build: release
- Plattform: macos aarch64
- Einwohner: 100000, Städte: 20, Gebäude: 10959
- Simulierte Spieltage: 3 (25920 Ticks à 10 s Spielzeit)
- Startwert: 1

| Messgröße | Wert |
| --- | --- |
| Content laden und prüfen | 1.3 ms |
| Welt erzeugen | 390 ms (Stadtgenerierung mit Blöcken, runden Straßen und dichten Grundstücken, 07.12.2026; erster Generator 266 ms) |
| Tickdauer Mittel | 0.001 ms |
| Tickdauer p50 / p99 | 0.000 / 0.016 ms |
| Tickdauer max | 0.769 ms (Tag 2, 00:00) |
| Budget je Tick bei schnellstem Tempo (36 Ticks/s) | 27.8 ms |
| Anteil p99 am Budget | 0.06 % |
| Ticks pro Sekunde (reine Simulation) | 918538 |
| Einwohner-Ereignisse gesamt | 1009022 (3.4 je Einwohner und Tag) |
| Einwohner-Ereignisse pro Sekunde | 35757147 |
| Speicher Simulation (Schätzung) | 7.6 MB (79 Byte je Einwohner) |
| Prozess-Speicher vor / nach Welt / Spitze | 1.5 / 15.5 / 18.1 MB |
| Prüfsumme über Gesamtzustand (Mittel aus 20) | 2.90 ms (7c4b57fe99fcba28) |
| Spielstand speichern / laden | 4.80 / 5.21 ms, 3.1 MB |
| Selbstprüfungen | 0.52 ms, 0 Verstöße |
| Geladener Stand gleich Original | ja |
| Nach weiterem Tag gleich (geladen vs. original) | ja (29 ms für 2 Spiele) |

## Einordnung (07.12.2026, MacBook mit Apple Silicon, Release-Build)

- **Ziel aus dem Design gehalten:** 100.000 einzeln simulierte Einwohner mit Tagesplan brauchen im Mittel
  unter 0,01 ms pro Tick, die Spitze liegt unter 1 ms. Das Budget bei schnellstem Tempo sind 27,8 ms pro Tick.
- **Reserve:** Ein Gegenlauf mit 1.000.000 Einwohnern in 25 Städten (2 Spieltage) ergab im Mittel 0,06 ms,
  p99 0,83 ms, Spitze 24 ms (Arbeitsbeginn 06:35, Tag 0), 78 Byte je Einwohner, 82 MB Prozess-Speicher,
  Prüfsumme 61 ms, Spielstand 21 MB. Die Einwohnerzahl ist damit kein Engpass; die Kosten verlagern sich in
  Wirtschaft, Sendungen und Darstellung, die noch fehlen.
- **Spitzen** entstehen dort, wo viele Einwohner im selben Tick handeln: am Tagesbeginn (Tagesplanung der
  Einwohner ohne Termin) und zum Arbeitsbeginn. Bei Bedarf lässt sich die Tagesplanung über die erste
  Stunde verteilen.
- **Prüfsumme über den Gesamtzustand** kostet bei 100.000 Einwohnern rund 2,6 ms (Mittel aus 20 Läufen).
  Fast alles davon ist das Kodieren der Einwohner-Spalten mit postcard (2,2 ms), das Hashen selbst nur
  0,06 ms. Ein Versuch, die Bytes ohne Zwischenpuffer in den Hasher zu streamen, war mit 4,4 ms langsamer
  und wurde verworfen. Die Sitzung legt deshalb alle 2160 Ticks (6 Spielstunden) eine Prüfsumme an, im
  Entwicklermodus alle 60 Ticks. Stündlich (vorher) kostete das im Schnelldurchlauf rund 62 ms je Spieltag
  bei 10 ms reiner Simulation; jetzt rund 10 ms. Nächster Hebel, falls nötig: die Einwohner-Spalten mit
  fester Breite direkt hashen statt über postcard.
- **Welterzeugung** dauert seit dem Straßennetz (07.12.2026) rund 0,27 s statt 5 ms, für 20 Städte mit
  zusammen rund 20.000 Grundstücken. Die erste Fassung brauchte 5,3 s. Schneller wurde sie durch diese Schritte:
  Flüsse nur aus der Nähe der Stadt prüfen, Bauland je 3-m-Zelle merken, Abstand zu Straßen erst grob über
  die Box und dann exakt ohne Wurzel prüfen, nach Fehlversuchen weiter springen und genug Fläche für einen
  einzigen Versuch je Stadt einplanen. Nächster Hebel, falls nötig: Städte parallel erzeugen, denn jede hat
  ihren eigenen Zufallsstrom.
- **Stadtgenerierung mit Blöcken** (`crates/sim/src/town/`, 07.12.2026, 2 Spieltage, 13.991 Gebäude): Welt
  erzeugen 493 ms, Budget bleibt 0,5 s. Die erste Fassung brauchte 798 ms. Schneller wurde sie so: Reserve
  des Plans von 1,4 auf 1,2 des Radius, Zugkosten der Hauptstraßensuche je Zelle und Richtung nur einmal
  berechnen, Blockteilung mit einem Graphaufbau statt bis zu vier (die Hälften werden aus dem Umriss
  geschnitten), Grundstücksstile ohne Kopie und mit vorsortierten Breiten. Der Spielstand wächst auf 3,0 MB,
  weil Blöcke und Grundstücksumrisse dazukommen; Umrisse stehen relativ zum Grundstück als 16-Bit-Werte.
  Nächste Hebel: Städte parallel erzeugen, Stadtplan beim Laden neu erzeugen statt speichern (offene
  Entscheidung, siehe Spec Stadtgenerierung).
- **Weltkugel** (`crates/planet`, `crates/sim/src/land.rs`, 07.12.2026, 2 Spieltage, 14.175 Gebäude): Welt
  erzeugen 4,1 s statt 0,47 s, Prozess-Speicher 123 MB statt 16 MB, Spielstand laden im selben Prozess
  176 ms statt 5 ms, Tickdauer unverändert (Mittel 0,001 ms, p99 0,014 ms). Davon braucht der Planet mit
  6 × 256² Zellen rund 1,9 s, das feine Gelände der 20 Städte 0,16 s, der Rest ist die Stadtgenerierung,
  die das Gelände jetzt aus Fluss- und Uferformen statt aus einem Streifen liest (rund 0,2 µs je Punkt).
  Der Planet wird je Startwert einmal erzeugt und im Prozess gemerkt (die letzten vier); ein frisch
  gestartetes Programm baut ihn beim Laden eines Spielstands neu (rund 2 s). Nächste Hebel: Planet in
  einer Datei neben dem Spielstand ablegen, Würfelseiten und Städte parallel erzeugen, Höhen je Stadt
  vorab in ein Raster legen.
- **Ereignisse:** 3,4 Einwohner-Ereignisse je Einwohner und Tag (Arbeitsweg hin und zurück, Einkauf,
  Tagesplanung).

Erneut messen: `cargo run --release -p sim --bin pp-loadtest -- --days 3 --report docs/berichte/lasttest-100k.md`
