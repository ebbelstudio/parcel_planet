# Parken

Stand 08.12.2026, Vorgabe von Keith vom 08.12.2026: Parkende Autos stehen nicht mitten auf der Straße, sondern in Parkbuchten, auf markierten Parkplätzen, im Hinterhof oder in der Garage. Ab und zu gibt es Busbuchten.

Zuständig ist das Fundament (`engine/townkit/src/parking.rs`, Belegung in `crates/sim/src/game.rs`). Die Darstellung zeichnet die Autos an den Stellplätzen aus `city.parking` und entscheidet selbst nichts. Werte stehen in `balance/traffic.ron`.

## Stellplätze

Die Stellplätze werden aus dem Spurnetz und den Grundstücken abgeleitet und nie gespeichert. Gespeichert wird nur, welches Auto auf welchem Stellplatz steht (`Cars::stand`, ab Spielstand 12).

| Art | Wo | Wer |
| --- | --- | --- |
| `street_bay` | im Parkstreifen neben der Fahrbahn, alle 6 m (`bay_dm`) auf beiden Seiten | alle |
| `lot` | Betriebe: so viele Stellplätze wie `Plot::stalls` der Stadtgenerierung (Angestellte und Kunden), im Hof in Reihen 2,5 × 5 m mit 6 m Fahrgasse, ohne Zufahrt in einer Reihe vor dem Haus (quer ab 5 m Vorgarten, sonst längs); Wohnhäuser mit Parkplätzen im Hof: zwei, erreichbar über Zufahrt oder Durchfahrt (Hinterhof) | alle, zuerst die Bewohner |
| `garage` | in der Garage neben dem Haus; das Auto ist nicht zu sehen | nur die Bewohner |
| `bus_bay` | in der Mitte von Hauptstraßen ab 150 m (`bus_bay_min_way_dm`), 35 m lang (`bus_bay_dm`), 2,5 m tief | nur Busse |

- **Parkstreifen:** Straßen und Hauptstraßen haben einen Parkstreifen von 2 m (`parking_dm`), Wohnwege keinen. Der Stellplatz liegt mitten im Streifen, das Auto ganz neben der Fahrbahn.
- **Frei gehalten:** 1,5 m um jede Grundstückszufahrt (`bay_drive_clear_dm`) und 5 m vor jedem Wegende (`bay_junction_clear_dm`), an Kreuzungen mit drei oder mehr Armen zusätzlich die Haltelinie.
- **Wohnwege:** Auf 4 m Fahrbahn würde ein halb auf dem Gehweg geparktes Auto die Fahrspur zustellen. Dort parkt man in Garage, Hof oder in der nächsten Straße.
- Grundstücke mit Garten oder gepflastertem Hof haben keine Zufahrt; ihre Bewohner parken auf der Straße.

## Belegung

- Bei Spielbeginn und bei jeder Fahrt sucht der Fahrer am Ziel einen freien Stellplatz: zuerst auf dem Grundstück (die Garage nur am eigenen Haus), sonst den nächsten freien Stellplatz im Parkstreifen bis 400 m von der Grundstücksfront.
- Beim Losfahren wird der alte Stellplatz frei.
- Findet sich keiner, steht das Auto ohne Stellplatz an der Grundstücksfront (`cars_without_stand`). In der Testwelt sind das gut 1 % der Autos.

## Fahrt und Fußweg

- **Abbiegen in Kurven (Keith, 08.12.2026):** Ein Auto verlässt die Spur eine Wende (3 m) vor der Zufahrt oder dem Stellplatz und fädelt eine Wende danach ein, nur auf der Spur seiner Straßenseite. `drive_out` und `drive_in` in `car.trip` sind Bézier-Bögen in Fahrtrichtung, aus der Parklücke als S-Bogen; kein Rückwärtsfahren. Kreuzungsbögen und Wendekreise folgen den Tangenten der Spuren ohne Knick.

- Zu einem Stellplatz an der Straße geht der Fahrer über die Gehwege (mit Warten und Queren), zu einem Stellplatz auf dem Grundstück um das Haus herum, nie hindurch.
- Der Fahrer geht von der Tür zum Stellplatz, steigt dort ein, fährt vom Zugang des Stellplatzes los, steigt am Stellplatz des Ziels aus und geht zur Tür.
- Die Fahrt (`car.trip`) beginnt und endet an der Spur neben dem Stellplatz. Bei Stellplätzen auf dem Grundstück ist das die Spur vor der Zufahrt; den Weg über die Zufahrt zeigt die Darstellung.

## Abfrage

`city.parking {city}`: alle Stellplätze mit `id`, `kind`, Mitte des Autos `x_dm`/`y_dm`, `heading_deg`, `plot` oder `way` und dem Auto darauf (`car`), dazu je Art Anzahl und belegte (`counts`) und `cars_without_stand`.

## Selbstprüfung und Tests

- **E-SIM-0011 `parking.stand`:** Kein Stellplatz im Parkstreifen ragt in die Fahrbahn, kein Auto steht in einer Busbucht oder in der Garage eines fremden Hauses, Stellplatz und Auto nennen einander.
- **Tests in `crates/sim/tests/parking.rs`:**
  - Stellplätze an der Straße liegen neben der Fahrbahn, die Testwelt hat alle Arten außer Busbuchten.
  - Fast jedes parkende Auto hat einen Stellplatz, keines steht in einer Busbucht.
  - Betriebe haben mindestens 80 % ihrer Stellplätze als `lot`, keiner auf dem Haus.
  - Fahrer steigen am Stellplatz aus.
- **Wächter `cars_drive_round_corners_without_jumps`** (`crates/sim/tests/traffic.rs`): Die ganze Fahrt vom Stellplatz über Spuren und Kreuzungen zum Stellplatz hat keine Lücke und keine Ecke über 60° je Meter.
  - Laden und Speichern ändert nichts.
