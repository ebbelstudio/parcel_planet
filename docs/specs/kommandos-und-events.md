# Kommandos und Events

Jede Änderung am Spielzustand ist ein Kommando, jede Folge davon ist ein Event. Oberfläche, KI-Gegner, Balancing-Agenten, Netzwerk, Testschnittstelle und Replays benutzen genau diesen einen Weg. Das System liegt in den Crates `protocol` (Typen) und `sim` (Ausführung). Zuständig: Thread "Fundament".

## Ablauf

1. Ein Absender (Spieler, KI, Test) schickt ein Kommando mit Firma und gewünschtem Tick.
2. Der Server reiht es ein. Kommandos werden nur zu Beginn eines Ticks und in fester Reihenfolge ausgeführt (Tick, dann Firma, dann Eingangsnummer).
3. `sim` prüft das Kommando. Ergebnis ist entweder eine Liste von Events oder eine Ablehnung mit Fehlercode und Text-Schlüssel.
4. Events ändern den Zustand und werden an Oberfläche, Ton, Statistik, Log und Netzwerk verteilt.

## Kommandos

- Name: `<bereich>.<verb>`, zum Beispiel `route.set_stops`, `vehicle.buy`, `price.set_tier`, `grid.place`, `staff.set_wage_level`, `contract.accept`, `game.vote_speed`.
- Jedes Kommando ist ein Rust-Typ mit `serde`, als JSON (Tests, Claude) und kompakt binär (Netzwerk, Speicherstände) serialisierbar.
- Jedes Kommando hat eine Versionsnummer. Alte Replays bleiben über Umwandler lesbar.
- Kommandos enthalten nur IDs und Werte, nie Verweise auf Objekte im Speicher.
- Ablehnungen sind normale Ergebnisse, keine Abstürze: `reject { code: "vehicle.buy.insufficient_funds", message_key, args }`.
- Ein Kommando ist erlaubt, wenn ein Mensch es in der Oberfläche auslösen könnte. KI-Gegner bekommen keine zusätzlichen Kommandos.

## Client-Kommandos

Reine Darstellungsaktionen ändern keinen Spielzustand und laufen deshalb nicht durch `sim`: `camera.move`, `camera.preset`, `ui.open`, `ui.click`, `overlay.show`. Sie haben dasselbe Namensschema und sind über die Testschnittstelle genauso auslösbar.

## Events

- Name in der Vergangenheitsform: `parcel.created`, `parcel.sorted`, `parcel.delivered`, `parcel.lost`, `vehicle.arrived`, `money.transferred`, `trust.changed`, `contract.breached`, `staff.quit`.
- Jedes Event trägt Tick, betroffene IDs und die Ursache (das auslösende Kommando oder das auslösende Ereignis der Simulation). Damit kann jede Zahl im Spiel ihren Grund anzeigen, wie es das Design für Haushalte und Firmen verlangt.
- Andere Systeme hängen sich an Events, nie an interne Zustandsänderungen: Toasts, Tonauslöser, Animationen, Statistik, Selbstprüfungen.
- Interne Einwohner-Ereignisse (Arbeitsweg, Einkauf) laufen über die Ereigniswarteschlange von `sim` und werden nur als Event ausgegeben, wenn jemand sie abonniert. So bleibt die Menge bei über 100.000 Einwohnern beherrschbar.

## Abfragen

- Zustand wird über benannte Abfragen gelesen: `query.firm.finances`, `query.parcel.get`, `query.city.overview`, `query.household.orders`, `query.bottlenecks`.
- Abfragen liefern Sichten mit fester Struktur als JSON, nicht die internen Daten.
- Sichtbarkeit: Eine Firma bekommt nur, was sie sehen darf. Dieselbe Regel nutzt später das Netzwerk.
  Stand 07.12.2026: Finanzen sind privat (fremder `viewer` wird mit E-QUERY-0003 abgelehnt). Fahrzeuge und
  Preise sind öffentlich, weil jede Firma sie in der Welt sieht (Transporter auf der Straße, Preisaushang).
  Ein `viewer`, den es nicht gibt, wird bei jeder Abfrage abgelehnt (Test: `queries_respect_visibility_and_report_errors`).

## Replays und Speicherstände

- Speicherstand = Zustandsabbild + Kommandoverlauf seit dem Abbild.
- Replay = Startwert + Einstellungen + alle Kommandos. Wird es abgespielt, muss nach jedem Tick dieselbe Prüfsumme über den Zustand entstehen. Abweichungen sind Fehler.
- Jeder Absturzbericht enthält das Replay bis zum Absturz.

## Abnahme

- Alle Kommandos und Abfragen sind in einem automatisch erzeugten Katalog mit Beispiel-JSON dokumentiert.
- Ein aufgezeichnetes Replay läuft zweimal auf verschiedenen Betriebssystemen mit identischer Prüfsumme.
- Die Oberfläche enthält keinen Code, der Spielzustand außerhalb von Kommandos verändert (Prüfung über Crate-Abhängigkeiten: `client` darf `sim` nur lesend nutzen).
