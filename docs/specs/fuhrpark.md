# Fuhrpark: Tanken, Laden, Wartung und Pannen

Stand 07.12.2026 (Keith). Zuständig: Thread „Fahrzeuge und Routen“ (`system-specs.md`, Abschnitt 8); Datenformat und Prüfung liegen beim Fundament. Grundlage ist der Abschnitt „Tanken, Laden und Wartung“ im Design-Dokument.

## Ziel

Fahrzeuge brauchen Kraftstoff oder Strom und Wartung, und sie können Pannen haben. Das soll Entscheidungen erzeugen (öffentlich oder eigene Anlagen, Wartung sparen oder nicht, Ersatzfahrzeuge), aber keine Klickarbeit. Eine Automatik erledigt alles nach wenigen Vorgaben, und jede Vorgabe ist von Hand übersteuerbar.

## Daten

| Datei | Inhalt |
| --- | --- |
| `content/vehicles/` | je Modell `fuel` mit Verbrauch und Tank bzw. Akku (`Diesel(l_per_100km, tank_l)`, `Electric(kwh_per_100km, battery_kwh)`), `service_interval_km` (Herstellerangabe), `service_cents` (Wartung in der eigenen Werkstatt), `maintenance_cents_per_day` (feste Tageskosten) |
| `content/grid_parts/fleet.ron` | Zapfsäule, Ladepunkt, Schnellladesäule, Werkstattplatz; baubar im Sortierzentrum und auf dem Fuhrparkhof (`FleetYard`); Durchsatz in Fahrzeugen je Tag (`vehicles_per_day`) |
| `balance/fleet.ron` | Kraftstoff- und Strompreis, Aufschläge öffentlich, Rabatt eigene Zapfsäule, Standzeiten, Reserve, Standard-Tankschwelle, erlaubter Bereich des Wartungsintervalls, Pannenrisiko, Abschleppen, Reparatur |

Die Datenprüfung verlangt:

- Reichweite größer 0.
- Wartungsintervall und Wartungskosten größer 0.
- Werkstattplätze mit Personal.
- Anlagen für Fahrzeuge zählen Fahrzeuge, nicht Pakete, und stehen nur im Sortierzentrum oder auf dem Fuhrparkhof.
- Die eigene Werkstatt ist schneller als die öffentliche.
- Die Herstellerangabe liegt im erlaubten Intervallbereich.
- Eine Reparatur kostet mindestens eine Wartung.

(Test: `fuel_and_service_values_must_be_consistent` in `crates/content/tests/load.rs`)

## Zustand je Fahrzeug (Sim)

Alles in Ganzzahlen, wie die übrige Simulation.

| Feld | Bedeutung |
| --- | --- |
| `energy` | Füllstand in Millilitern bzw. Wattstunden, höchstens Tank bzw. Akku |
| `odometer_m` | gefahrene Meter gesamt |
| `service_odometer_m` | Kilometerstand bei der letzten Wartung |
| `bought_day` | für das Alter |
| `home` | Stützpunkt: Sortierzentrum oder Fuhrparkhof, dort steht es über Nacht |
| `status` | `Ready`, `OnRound`, `Refuelling{until}`, `InService{until, site}`, `BrokenDown{since}`, `Towed{to}` |

`VehicleRecord` bekommt diese Felder, sobald Fahrzeuge fahren. Bis dahin bucht die Simulation nur die festen Tageskosten (`maintenance_cents_per_day`, wie heute).

## Vorgaben (Regeln statt Einzelbefehle)

Je Firma, überschreibbar je Standort:

| Vorgabe | Bereich | Standard |
| --- | --- | --- |
| Tankschwelle | Reserve bis 100 % | `default_refuel_below_permille` |
| Wartungsintervall | `service_interval_min_permille` bis `…max…` der Herstellerangabe | 100 % |
| Ersatzfahrzeuge | 0 bis Zahl der Fahrzeuge am Standort | 0 |
| Öffentliche Anlagen erlaubt | ja/nein | ja |

Kommandos:

- `fleet.set_policy {site?, refuel_below_permille?, service_interval_permille?, reserve_vehicles?, public_allowed?}`
- `vehicle.send_to_service {vehicle}` (Übersteuern: sofort warten)
- `vehicle.set_home {vehicle, site}`

Ablehnungen tragen eigene Codes, etwa „Wert außerhalb des Bereichs“ oder „Stützpunkt gehört nicht der Firma“.

## Ablauf der Automatik

1. **Tourplanung:** Der Bedarf ist Tourlänge plus Reserve (`range_reserve_permille` der vollen Reichweite).
   - Liegt der Füllstand darunter oder unter der Tankschwelle, wird vor der Abfahrt getankt, wenn der Stützpunkt eine Zapfsäule oder Ladesäule hat. Das dauert beim Beladen keine Extrazeit.
   - Hat der Stützpunkt keine eigene Anlage, plant die Automatik einen Halt an der öffentlichen Tankstelle ein, deren Umweg auf dem Straßennetz am kleinsten ist. Der Halt kostet `refuel_stop_minutes` bzw. `public_fast_charge_minutes`.
   - Ohne erlaubte öffentliche Anlage und ohne eigene fährt das Fahrzeug nicht los. Das meldet ein Hinweis mit Ursache.
   - Leerfahren unterwegs gibt es nicht.
2. **Verbrauch:** Beim Erreichen jedes Stopps zieht die Simulation den Verbrauch der gefahrenen Meter ab. Gebucht wird beim Tanken: Liter × Preis, je nach Ort mit Aufschlag oder Rabatt (MoneyReason `Fuel`).
3. **Wartung fällig:** Fällig ist sie, wenn `odometer_m − service_odometer_m` das eingestellte Intervall erreicht. Die Automatik legt die Wartung in diese Reihenfolge:
   1. die eigene Werkstatt am Stützpunkt über Nacht,
   2. eine Lücke im Tourenplan,
   3. eine andere eigene Werkstatt,
   4. die öffentliche Werkstatt, wenn erlaubt.

   Die eigene Werkstatt schafft `vehicles_per_day` je Platz, bei weniger Personal anteilig weniger. Kosten: `service_cents` in der eigenen Werkstatt (Teile; die Mechaniker sind Personal des Standorts), in der öffentlichen Werkstatt mit `public_workshop_markup_permille` Aufschlag. Standzeit `own_service_minutes` bzw. `public_service_minutes` plus die Fahrt dorthin. Gebucht wird als MoneyReason `Service`.
4. **Pannen:** Je gefahrenem Abschnitt prüft die Simulation das Pannenrisiko je 1000 km (Promille):
   - Grundwert: `breakdown_base_permille_per_1000km`
   - plus `breakdown_overdue_permille_per_1000km` × überzogene Kilometer / Intervall
   - plus `breakdown_age_permille_per_1000km_per_100_days` × Alter in Tagen / 100

   Der Wurf ist deterministisch aus Startwert, Fahrzeug, Tag und Kilometerstand, nie ohne Ursache.

   Bei einer Panne:
   - Das Fahrzeug steht `breakdown_wait_minutes`.
   - Danach wird es zur nächsten Werkstatt geschleppt, eigene vor öffentlicher. Das kostet `tow_base_cents + tow_cents_per_km × km` (MoneyReason `Towing`).
   - Es folgt eine Reparatur mit `repair_permille_of_service` einer Wartung. Sie setzt auch das Wartungsintervall zurück.
   - Ein Ersatzfahrzeug des Standorts fährt hin, übernimmt die Ladung und fährt die Tour zu Ende. Ohne Ersatz bleiben die Sendungen liegen und kommen zu spät.

## Events und Abfragen

- **Events:**
  - `vehicle.refuelled {vehicle, site, public, amount, price}`
  - `vehicle.service_started {vehicle, site, public, until}`
  - `vehicle.serviced {vehicle, price}`
  - `vehicle.broke_down {vehicle, cause: {overdue_km, age_days, risk_permille}}`
  - `vehicle.towed {vehicle, to, price}`
  - `vehicle.repaired {vehicle, price}`
- **Abfrage `fleet.status {firm, site?}`:** je Fahrzeug Füllstand, Reichweite, Kilometer bis zur Wartung, aktuelles Pannenrisiko, Status und Stützpunkt. Dazu die Kosten für Kraftstoff, Wartung, Abschleppen und Reparatur der letzten 7 Tage, getrennt nach öffentlich und eigen.
- Darauf baut der Hinweis „Eigene Zapfsäule würde X Coins pro Woche sparen“. Er rechnet mit den echten Litern und Umwegen der letzten 7 Tage.

## Leistung

- Kein Rechenaufwand je Tick für stehende Fahrzeuge.
- Verbrauch und Pannenwurf je gefahrenem Abschnitt beim Erreichen eines Stopps.
- Die Wartungsplanung läuft einmal je Spieltag und Standort.
- Der Lasttest misst das mit der vollen Flotte aller Firmen.

## Mechanik-Prüfungen

- **Selbstprüfung:** Füllstand zwischen 0 und Tank, Kilometerstand nur steigend, jede Buchung mit MoneyReason und Gegenkonto. Kraftstoff kommt nie aus dem Nichts: Eigene Zapfsäulen kaufen beim Großhandel.
- **Nicht ausnutzbar:**
  - Eigener Kraftstoff kann nicht verkauft werden.
  - Ein Wartungsintervall außerhalb des Bereichs wird abgelehnt.
  - Pannen lassen sich nicht durch ständiges Umsetzen des Stützpunkts umgehen, denn das Alter zählt immer.

## Abnahme

- Ein Postwagen ohne eigene Zapfsäule fährt eine Woche Touren. Er tankt automatisch an öffentlichen Tankstellen mit Umweg und hat nie einen leeren Tank. Dieselbe Woche mit Zapfsäule im Sortierzentrum ist billiger und kürzer. Beide Zahlen kommen aus `fleet.status`.
- Mit Wartungsintervall 200 % hat eine Testflotte über 365 Tage messbar mehr Pannen als mit 100 %. Jede Panne hat ein Event mit Ursache, und bei gleichem Startwert sind die Pannen in jedem Lauf identisch.
- Ein Ersatzfahrzeug übernimmt die Ladung einer Panne, und die Sendungen kommen an. Ohne Ersatz kommen sie zu spät, mit Ursache.
- Die Werkstatt am Stützpunkt ist voll, also weicht die Automatik auf die öffentliche aus. Ist öffentlich verboten, wartet das Fahrzeug auf den nächsten freien Platz.
