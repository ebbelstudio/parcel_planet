# Spur E der Sendungskette: Sortierung und Behälter (sorting.rs, units.rs).
# Spec docs/specs/sendungskette.md, Abschnitt Parallelplan. Alle Schlüssel beginnen mit chain-e-.
# Nur Spur E schreibt in diese Datei.

chain-e-unit-letter-crate-name = Briefkiste
chain-e-unit-roll-cage-name = Rollbehälter
chain-e-unit-container-20-name = Container (20 Fuß)
chain-e-unit-letter-crate-desc = Kiste für bis zu 300 Briefe, passt in einen Rollbehälter.
chain-e-unit-roll-cage-desc = Rollbare Gitterbox für Pakete und Briefkisten, passt in Container und Laderäume.
chain-e-unit-container-20-desc = Standardcontainer für Schiff, Bahn und Lkw, nimmt Pakete und Rollbehälter auf.

# Bauteile der Spur E in content/grid_parts/chain.ron
grid-letter-line-name = Brieflinie
grid-letter-line-desc = Hier werden Briefkisten geleert und die Briefe auf den Briefsortierer gegeben.
grid-letter-sorter-name = Briefsortierer
grid-letter-sorter-desc = Liest die Anschrift jedes Briefs und legt ihn in das Fach seines Ziels. Nicht gelesene Briefe gehen an den Handsortierplatz.
grid-letter-manual-sort-name = Handsortierplatz für Briefe
grid-letter-manual-sort-desc = Hier liest eine Person die Briefe, die der Briefsortierer nicht lesen konnte, und legt sie ins richtige Fach.
grid-cage-spot-name = Rollbehälterplatz
grid-cage-spot-desc = Stellfläche für einen Rollbehälter unter einer Rutsche oder am Tor. Ein Rollbehälter ist im Preis enthalten.
