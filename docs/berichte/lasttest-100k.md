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
- **Weltkugel** (`crates/planet`, `crates/sim/src/land.rs`, 07.12.2026, 2 Spieltage, 14.175 Gebäude): Die
  Tickdauer ist unverändert (Mittel 0,001 ms, p99 0,014 ms). Die erste Fassung brauchte für die Welt 4,1 s
  statt 0,47 s und 123 MB Prozess-Speicher statt 16 MB. Die Kosten lagen bei den Versuchen des Planeten:
  Ein Versuch dauerte rund 1,0 s, über die Startwerte 1 bis 30 waren im Mittel 2,3 Versuche nötig (Startwert
  19 sechs, Startwert 23 fünf), fast immer wegen der Regel, dass jedes der fünf Biome Leitbiom eines Staats
  sein muss. Die Stadtgenerierung kostet rund 0,65 s, das feine Gelände der 20 Städte 0,16 s. Nach der
  Durchsicht des Fundaments (07.12.2026):
  - Versuche laufen zu viert nebeneinander, der kleinste gültige gewinnt (Ergebnis unabhängig von der Zahl
    der Kerne). Ein Versuch gibt auf, sobald Leitbiome oder Landmassen nicht mehr passen können; das spart
    nur rund 25 ms, weil die Hauptstädte erst nach Gelände, Klima und Erosion feststehen.
  - Ein Versuch dauert noch rund 0,73 s: Die Kosten der Plattengrenzen werden je Zelle einmal berechnet,
    die Umkreissuche um die Hauptstadtplätze läuft ohne Hash-Menge.
  - Der Spielstand nennt den Versuch (Format 7), Laden baut genau diesen einen.
  - Im Prozess bleibt nur noch ein Planet gemerkt statt vier.
  - Gemessen: Welt erzeugen 1,45 s (Startwert 1), Planet suchen 0,8 s bei zwei Versuchen und 1,6 s bei
    fünf bis sechs, Planet beim Laden 0,73 s, Spielstand laden im selben Prozess 174 ms. Der Lasttest misst
    dafür die Startwerte 1, 7, 19 und 23 und schreibt die Tabelle unter die Messwerte.
  - Speicher: Die Spitze liegt bei 292 MB, weil vier Versuche gleichzeitig je einen Planeten halten; belegt
    bleiben rund 60 MB. Nächste Hebel: Richtungen der Zellen als 32-Bit-Werte (rund 4,7 MB), Zwischenfelder
    eines Versuchs früher freigeben, bei wenig Arbeitsspeicher nur zwei Versuche nebeneinander.
  - Seit dem 08.12.2026 übernimmt ein Staat ein fehlendes Leitbiom, statt dass der Planet verworfen wird
    (Keith). Über die Startwerte 1 bis 30 sind es damit 34 statt 50 Versuche, die meisten Startwerte
    brauchen nur einen. Deshalb laufen nur noch zwei Versuche nebeneinander; die Speicherspitze sinkt auf
    170 MB. Gemessen am 08.12.2026 auf ruhigem Rechner, mit Exklaven-Bereinigung, Grenzabstand und
    Postbezirken (zusammen rund 25 ms je Versuch): Welt erzeugen 1,77 s, Planet suchen 0,91 s und Planet
    beim Laden 0,89 s für jeden der Startwerte 1, 7, 19 und 21, Spielstand laden im selben Prozess 220 ms.
    Ein Versuch kostete in dieser Messung 0,89 s statt 0,73 s am Vortag; der Rechner lief insgesamt rund
    ein Fünftel langsamer (auch das Laden), am Generator liegt davon nur der genannte Anteil.
  - Seit dem 08.12.2026 wählt der Generator Grenzübergänge und führt Straßen nur dort über die Grenze.
    Ein Versuch kostet damit so viel wie vorher (abwechselnd gegen den Stand davor gemessen: 0,94 s zu
    0,94 s bei den Startwerten 1 und 7). Das Fernnetz (Straßengraph, Bahn, Seewege, Flughäfen) entsteht
    erst bei der ersten Abfrage und kostet 0,25 bis 0,43 s je Startwert; der Lasttest misst es als eigene
    Spalte und prüft die Zusagen des Netzes. Tickdauer und Speicher sind unverändert (Spitze 176 MB).
- **Ereignisse:** 3,4 Einwohner-Ereignisse je Einwohner und Tag (Arbeitsweg hin und zurück, Einkauf,
  Tagesplanung).

Erneut messen: `cargo run --release -p sim --bin pp-loadtest -- --days 3 --report docs/berichte/lasttest-100k.md`
