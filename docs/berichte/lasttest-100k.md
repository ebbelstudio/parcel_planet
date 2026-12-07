# Lasttest Simulation

- Datum: automatisch erzeugt von `pp-loadtest`
- Build: release
- Plattform: macos aarch64
- Einwohner: 100000, Städte: 20, Gebäude: 10959
- Simulierte Spieltage: 3 (25920 Ticks à 10 s Spielzeit)
- Startwert: 1

| Messgröße | Wert |
| --- | --- |
| Content laden und prüfen | 3.7 ms |
| Welt erzeugen | 8.9 ms |
| Tickdauer Mittel | 0.001 ms |
| Tickdauer p50 / p99 | 0.000 / 0.016 ms |
| Tickdauer max | 0.721 ms (Tag 3, 00:00) |
| Budget je Tick bei schnellstem Tempo (36 Ticks/s) | 27.8 ms |
| Anteil p99 am Budget | 0.06 % |
| Ticks pro Sekunde (reine Simulation) | 834665 |
| Einwohner-Ereignisse gesamt | 1009022 (3.4 je Einwohner und Tag) |
| Einwohner-Ereignisse pro Sekunde | 32492105 |
| Speicher Simulation (Schätzung) | 7.6 MB (79 Byte je Einwohner) |
| Prozess-Speicher vor / nach Welt / Spitze | 1.5 / 7.7 / 10.9 MB |
| Prüfsumme über Gesamtzustand | 2.82 ms (7c4b57fe99fcba28) |
| Spielstand speichern / laden | 2.54 / 2.99 ms, 1.9 MB |
| Selbstprüfungen | 0.51 ms, 0 Verstöße |
| Geladener Stand gleich Original | ja |
| Nach weiterem Tag gleich (geladen vs. original) | ja (28 ms für 2 Spiele) |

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
- **Prüfsumme über den Gesamtzustand** kostet bei 100.000 Einwohnern rund 3 bis 4 ms. Die Sitzung legt sie
  deshalb nicht jeden Tick an, sondern alle 360 Ticks (eine Spielstunde, Entwicklermodus alle 60 Ticks).
- **Ereignisse:** 3,4 Einwohner-Ereignisse je Einwohner und Tag (Arbeitsweg hin und zurück, Einkauf,
  Tagesplanung).

Erneut messen: `cargo run --release -p sim --bin pp-loadtest -- --days 3 --report docs/berichte/lasttest-100k.md`
