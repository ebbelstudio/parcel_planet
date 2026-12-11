# Spur C der Sendungskette: Touren und Zustellung (tour.rs, delivery.rs).
# Spec docs/specs/sendungskette.md, Abschnitt Parallelplan. Alle Schlüssel beginnen mit chain-c-.
# Nur Spur C schreibt in diese Datei.

chain-c-loyalty-fast = Schneller da als erwartet.
chain-c-loyalty-late = Später da als erwartet.
chain-c-loyalty-damaged = Beschädigt oder verdorben angekommen.
chain-c-loyalty-doorstep = Vor der Tür abgelegt.
chain-c-loyalty-stolen = Vor der Tür gestohlen.
chain-c-loyalty-queue-left = Am Schalter zu lange gewartet und gegangen.

# Nachtrag 1 zum Vertrag (Spur 0)
chain-c-step-park = Parken
chain-c-step-alight = Aussteigen
chain-c-step-door-open = Laderaum öffnen
chain-c-step-walk = Zur Tür gehen
chain-c-step-ring = Klingeln
chain-c-step-wait = Warten
chain-c-step-hand-over = Übergeben
chain-c-step-drop = Vor der Tür ablegen
chain-c-step-mailbox = In den Briefkasten
chain-c-step-door-close = Laderaum schließen
chain-c-step-board = Einsteigen
chain-c-tour-end-done = Alle Halte angefahren.
chain-c-tour-end-shift-end = Schicht zu Ende.
chain-c-tour-held-no-driver = Kein Fahrer frei.
chain-c-tour-held-no-vehicle = Kein Fahrzeug frei.
chain-c-tour-held-unreachable = Das Gebiet ist nicht erreichbar.
chain-c-tour-kind-delivery = Zustellung
chain-c-tour-kind-pickup = Abholung
chain-c-tour-outcome-served = Zugestellt
chain-c-tour-outcome-closed = Geschlossen
chain-c-tour-outcome-outside-window = Außerhalb des Zeitfensters
chain-c-tour-outcome-shift-end = Schicht zu Ende

# Touren (tour.info: kind, leg, ended)
chain-c-tour-leg-driving = Fährt zum nächsten Stopp
chain-c-tour-leg-at-stop = Am Stopp
chain-c-tour-leg-returning = Fährt zurück zum Standort
chain-c-tour-leg-ended = Beendet
chain-c-tour-no-driver = Keine Tour: kein Fahrer in Schicht.
chain-c-tour-left-behind = { $count } Sendungen passten nicht in den Laderaum und bleiben im Lager.

# Schritte eines Stopps (tour.info: rows.steps)
chain-c-step-cargo-door-open = Hecktür öffnen
chain-c-step-search = Sendungen suchen
chain-c-step-load = Einladen
chain-c-step-walk-there = Zur Tür gehen
chain-c-step-door-wait = An der Tür warten
chain-c-step-ramp = An der Rampe abgeben
chain-c-step-roll-cage = Rollbehälter bewegen
chain-c-step-locker = Ins Fach legen
chain-c-step-counter = Am Schalter abgeben
chain-c-step-postbox-empty = Briefkasten leeren
chain-c-step-walk-back = Zurück zum Wagen
chain-c-step-cargo-door-close = Hecktür schließen
