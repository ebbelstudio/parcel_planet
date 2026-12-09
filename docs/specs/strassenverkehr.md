# Straßenverkehr: Spuren, Routen und Abstand

Stand 08.12.2026, Vorgaben von Keith vom 08.12.2026:
- Die Straße hat Wegpunkte, an denen Fahrzeuge entlangfahren, und eine Wegberechnung.
- Fahrzeuge fahren wirklich auf der Straße.
- Sie fahren rechts.
- Kein Fahrzeug fährt durch ein anderes hindurch.

Zuständig ist das Fundament (`crates/sim/src/roads.rs`, `crates/sim/src/traffic.rs`). Die Darstellung bewegt die Fahrzeuge nach den Abfragen unten. Werte stehen in `balance/traffic.ron`.

## Spurnetz

Das Spurnetz wird aus dem Straßennetz der Stadt (`city.streets`) abgeleitet und nie gespeichert. Es folgt den Straßen, wie der Client sie zeichnet (`crates/client/src/world/streets.rs`).

- **Weg:** eine Kette gebauter Segmente derselben Klasse zwischen zwei Kreuzungen oder Sackgassenenden.
  - Die Mittellinie endet am Kreis der Kreuzungsfläche. Den Radius rechnet das Spurnetz nach derselben Regel wie der Client, aus Breiten, Winkeln und 5 m Bordsteinradius.
  - Knicke sind mit 14 m Radius ausgerundet.
- **Spur:** Jeder Weg hat je Richtung eine Spur, ein Viertel der Fahrbahnbreite rechts der Mittellinie (Rechtsverkehr). Jede Straßenart hat eine feste Spurbreite, in die jedes Fahrzeug mit 20 cm Rand je Seite passt (Keith, 08.12.2026; `lane_width_cm`, `country_lane_width_cm`, `motorway_lane_width_cm`, `lane_margin_cm`): Wohnweg 3,00 m, Straße 3,30 m, Hauptstraße 3,50 m, Landstraße 3,50 m, Autobahn 3,75 m. Die Fahrbahn ist zwei Spuren breit. Der Querschnitt je Klasse wie im Client: Fahrbahn, Parkstreifen, Gehweg (Wohnweg 6,0/–/2,0 m, Straße 6,6/2,0/2,7 m, Hauptstraße 7,0/2,0/3,5 m; Breiten 10/16/18 m bleiben, die Gehwege geben nach). Wächter `vehicles_fit_their_lanes` (jedes Fahrzeugmodell und die Autobreite passen in die schmalste Spur) und `traffic_lanes_match_the_drawn_streets`. Der Bordstein liegt hinter dem Parkstreifen; nach ihm richten sich Kreuzungsflächen, Bordsteinbögen, Wendekreise und die Gehwege.
- **Haltelinie:** An Kreuzungen mit drei oder mehr Armen enden die Spuren 4 m hinter der Kreuzungsfläche, hinter der Querung der Fußgänger (`docs/specs/fussgaenger.md`). An Ampeln fahren Autos nur bei Grün ein.
- **Kolonne an der Ampel (Keith, 08.12.2026):** Wartende Autos stehen mit 1,5 m Lücke (`queue_gap_dm`): Die Spur ist ab der Haltelinie in Zellen aus einer Wagenlänge und dieser Lücke geteilt. Bei Grün fahren sie nacheinander an, jedes gut 2 s nach dem vorigen. Geradeaus geht es mit dem Tempo der Straße über die Kreuzung, beim Abbiegen mit Kreuzungstempo. Jede Grünphase (15 s) hat danach eine Räumzeit (3 s, Gelb und Rot für alle, `signal_clear_ms`), in der die bei Grün eingefahrenen Autos die Kreuzung verlassen. `junction.signals` meldet `car_clear_ms`, `clear_from_ms` und `clearing_arm`. Aus einer Schlange von vier und mehr Autos kommen je Grün meist vier durch; nicht immer, weil ein Auto den Platz behält, den es bei der Abfahrt geplant hat, und nahe Ampeln noch keine grüne Welle haben. (Test: queues_close_up_and_drain_four_cars_per_green)
- **Stellplätze auf großen Grundstücken (09.12.2026):** Stellplätze liegen vom Rand der Grundstücksfront aus gemessen (`x_dm`/`y_dm` ist die Mitte des Hausrechtecks) und füllen eine Reihe von der Mitte nach außen, also nahe der Zufahrt. Liegt der Stand an der Front oder näher an der Spur als sie, fährt das Auto in einer Kurve direkt hin. (Test: cars_drive_round_corners_without_jumps, drivers_get_in_and_out_where_the_car_stands)
- **Kreuzung:** Abbiegen ist eine Kurve (quadratische Bézierkurve über den Schnittpunkt beider Spuren) vom Ende der einen Spur zum Anfang der nächsten. Wenden ist an Kreuzungen nicht erlaubt.
- **Sackgasse:** Am blinden Ende liegt der Wendekreis wie im Client. Seine Mitte liegt 2,5 m vor dem Endknoten, der Asphaltradius ist die halbe Fahrbahn plus 2,5 m. Fahrzeuge wenden darin links herum, auf einem Kreis eine halbe Wagenbreite innerhalb des Asphalts.
- **Zellen:** Jede Spur ist in Zellen geteilt, jede mindestens eine Wagenlänge plus Abstand lang (7 m). Die Grenzen liegen möglichst an den Zufahrten der Grundstücke. Dort fährt ein Auto vom Grundstück auf die Spur und zurück.

Der Wächter `traffic_lanes_match_the_drawn_streets` hält die Werte in `balance/traffic.ron` gleich mit dem Client (`world-style.ron`, `assets/pipeline/procgen.ron`).

## Routen

- A* über die Spuren nach Fahrzeit bei freier Straße. Die Geschwindigkeit hängt an der Straßenklasse (30, 40, 50 km/h), in Kreuzungen gilt 15 km/h.
- **Bauraster (09.12.2026):** Spuren, Kreuzungen und Positionen liegen in Rasterdezimetern. Fahrzeiten rechnen mit echter Länge: Ost-West zählt ein Rasterdezimeter den Zeilenfaktor (`row_factor_ppm`, 950.000 bis 1.050.000 ppm) am Ursprung der Stadt, Nord-Süd genau 10 cm (`RoadNet::east_ppm`, je Spur `ratio_ppm`). Bis die Städte ihren Ursprung im Raster tragen, ist der Faktor 1. Test `travel_times_follow_the_row_factor_of_the_grid`. Seit dem Stadtursprung auf dem Raster (Land::origin) gilt je Stadt der Zeilenfaktor an ihrem Ursprung. (Test: city_nets_use_the_row_factor_at_their_origin)
- Start ist die Zufahrt des Abfahrtsgrundstücks, in eine der beiden Richtungen. Ziel ist die Zufahrt des Zielgrundstücks.
- Gebäude ohne gebaute Straße an ihrem Grundstück haben keine Route. Ihre Autos fahren dann nach der bisherigen einfachen Reisezeit, ohne Position auf der Straße.

## Verkehr ohne Durchfahren

- Jede Zelle und jede Kreuzung hält zu jeder Zeit höchstens ein Fahrzeug.
- Ein Fahrzeug belegt ein Stück, sobald seine Front hineinfährt. Es gibt das Stück erst frei, wenn seine Front es verlassen hat und eine Nachlaufzeit vergangen ist. Die Nachlaufzeit ist die Zeit für eine Wagenlänge plus Abstand bei Kreuzungstempo, rund 1,7 s.
- Wer losfährt, hält auch das Stück hinter seiner Zufahrt für eine Nachlaufzeit. Daraus folgt: Zwei Fahrzeuge sind sich nie näher als eine Wagenlänge plus Abstand, auch an Einmündungen und beim Ausparken.
- Kreuzungen sind exklusiv: Es fährt immer nur ein Fahrzeug hindurch, wie an einer Rechts-vor-Links-Kreuzung ohne Gleichzeitigkeit.
- **Planung bei Abfahrt:** Fährt ein Auto los, plant die Simulation die ganze Fahrt auf einmal. Für jedes Stück der Route wählt sie das früheste freie Zeitfenster.
  - Ist das nächste Stück belegt, wartet das Fahrzeug am Ende seiner Zelle. So entsteht Stau.
  - In Kreuzungen und zu kurzen Zellen wird nicht gewartet. Das Fahrzeug wartet stattdessen davor.
  - Die Ankunftszeit folgt aus dem Plan. Je Tick kostet der Verkehr nichts.
- **Straßenzeit:** Alle Fahrzeiten und die Nachlaufzeit zählen in Straßenzeit, `street_slowdown` mal länger auf der Spieluhr (`docs/specs/fussgaenger.md`).
- **Position:** Die Front fährt im Stück mit dessen Tempo und wartet am Ende, bis sie es verlässt, also Position = min(v · (t − Einfahrt), Länge). Spielzeit in Millisekunden ist Tick · 10 000.

## Abfragen

- `city.route {from, to}`: Gebäude zu Gebäude. Liefert Wegpunkte in dm, Länge, Fahrzeit bei freier Straße und die Spuren.
- `car.trip {car}`: die geplante Fahrt.
  - `drive_out` und `drive_in`: Haus, Grundstücksfront, Spurpunkt.
  - Je Stück: `kind` (cell oder junction), `points`, `speed_kmh` (auf der Spieluhr), `street_kmh` (sichtbar), `in_ms`, `out_ms`.
  - Dazu `depart_ms`, `arrive_ms` und `now_ms`.
- `city.traffic {city}`: jedes fahrende Auto jetzt, mit x_dm, y_dm, heading_deg und ob es auf einer Spur oder in einer Kreuzung ist.
- `city.lanes {city}`: Wege mit gezeichneter Mittellinie, Spuren mit Zellgrenzen, Kreuzungen mit Radius und Wendekreis.

## Selbstprüfungen und Tests

- **E-SIM-0007 `traffic.on_road`:** Jedes fahrende Auto liegt auf der Fahrbahn. Auf Spuren liegt es rechts der Mittellinie und innerhalb der halben Fahrbahn, in Kreuzungen auf der Kreuzungsfläche oder im Wendekreis.
- **E-SIM-0008 `traffic.no_overlap`:** Keine zwei Zeitfenster eines Stücks überschneiden sich, und keine zwei Autos auf derselben Spur sind sich näher als eine Wagenlänge.
- **Tests in `crates/sim/tests/traffic.rs`:**
  - Jeder Punkt jeder Spur und Kreuzungskurve liegt im Meterabstand auf der Fahrbahn und rechts.
  - Routen über viele Grundstückspaare bleiben auf der Straße.
  - Im Berufsverkehr fährt kein Auto durch ein anderes.
  - Fahrten lassen sich Stück für Stück ohne Lücke abfragen.
  - Der Verkehr läuft nach Speichern und Laden gleich weiter.

## Leistung (Lasttest 100 000 Einwohner, 20 Städte, 08.12.2026)

- Tickdauer im Mittel 0,07 ms statt 0,002 ms ohne Verkehr, p99 0,27 ms. Das sind 1 % des Budgets bei schnellstem Tempo.
- Eine Autofahrt kostet rund 4 µs für Route und Planung.
- Speicher: 96 statt 93 Byte je Einwohner. Belegt sind nur Stücke mit Fahrzeugen.
- Das Spurnetz wird beim Start und beim Laden gebaut.
- Hebel für später: Routen je Auto zwischenspeichern (Pendler fahren täglich dieselbe Strecke).

## Offene Punkte

- Kreuzungen lassen sich nicht widersprechende Ströme gleichzeitig fahren lassen, etwa Rechtsabbieger aus zwei Richtungen. An Hauptstraßen kommen Ampeln mit Phasen dazu.
- Hauptstraßen mit zwei Spuren je Richtung.
- Lieferwagen, Busse und LKW nutzen dieselbe Belegung, sobald es Touren gibt. Längere Fahrzeuge belegen dann zwei Zellen.
- Die Simulation plant nicht um, wenn später ein Stau entsteht. Wer früher losfuhr, hat Vorrang.
