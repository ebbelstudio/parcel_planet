# Lasttest Figuren (08.12.2026)

Gerät: Apple M1 Pro, Fenster 1600 × 900, Release-Build, Bildrate an die Bildwiederholung gebunden (60 Hz).
Aufruf: `pp-client --view figures --crowd 2000 --size 1600x900`; das Spiel schreibt alle 5 Sekunden die Zeile „crowd frame times“ ins Log (Mittel, Spitze, Figuren je Stufe, vorberechnete Posen).

Szene: 2.000 Figuren aller 48 Modelle gehen auf Kreisen in einem Raster von 4 m, Kamera 20 m hoch am Rand (wie ein Blick die Straße hinunter). So dicht stehen Figuren im Spiel nirgends: 444 Figuren sind näher als 80 m.

| Stand | Bilder pro Sekunde | Bemerkung |
| --- | --- | --- |
| alle mit Skelett, Schatten an (Kamera hoch, alle 100 bis 300 m entfernt) | 9 bis 13 | Grafikkarte zu 70 bis 85 % ausgelastet, Rechenkerne warten |
| dieselbe Szene, 500 Figuren | 25 | |
| dieselbe Szene, 100 Figuren | 36 bis 47 | |
| alle mit Skelett, ohne Schatten | 35 bis 40 | |
| starre Figuren ohne Skelett, mit Schatten (Versuch) | 53 bis 59 | |
| Detailstufen, Kamera hoch: 2.000 Posen | 51 bis 68 | 192 Posen vorberechnet |
| Detailstufen, Kamera am Rand: 444 mit Skelett (Schatten bis 40 m), 1.556 Posen | 59 bis 60 | Spitzen 22 bis 73 ms, Arbeitsspeicher 490 MB |

Folgerung: Teuer ist die Figur mit Skelett auf der Grafikkarte, vor allem im Schattendurchgang (vier Kaskaden). Die halbe Abspielrate der alten Spec hätte daran nichts geändert. Umgesetzt sind deshalb vorberechnete Posen ab 80 m und Schatten nur bis 40 m (`docs/specs/animation.md`, Animations-LOD).

Offen: Die Spitzen von bis zu 73 ms treten in den ersten Sekunden und vereinzelt danach auf; ihre Ursache ist noch nicht eingegrenzt. Im echten Stadtbild liegen weniger Figuren nah an der Kamera, dafür kommen Häuser und Fahrzeuge dazu; die Messung dort folgt mit dem Einbau der Fußgänger.
