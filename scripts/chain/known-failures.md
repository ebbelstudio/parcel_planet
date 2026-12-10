# Bekannte Fehlschläge der Verprobung

Ein Eintrag je aktivem Szenario, das wegen eines gemeldeten Fehlers einer anderen Spur noch nicht grün ist (spur-s.md S-08, S-09). Der Test des Szenarios prüft in dieser Zeit, dass der Fehler noch besteht, und wird rot, sobald er behoben ist; dann wird die Zeile gestrichen. Die Zahl der Zeilen ist gleich `MAX_KNOWN_FAILURES` in `crates/sim/tests/chain_manifest.rs` und wird nur kleiner.

| Szenario | Spur | Kriterium | Erwartet | Gemessen | Replay | Datum |
| --- | --- | --- | --- | --- | --- | --- |
