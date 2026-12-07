# Messbericht: erste 3D-Stadtansicht (07.12.2026)

Gemessen mit `pp-client` (Debug-Build, Weltansicht, Setup `standard`, Seed 1, Stadt Nono), Fenster 1600 × 900 auf einem MacBook mit Apple Silicon, über den Steuerport (`perf.stats`, `world.stats`).

| Größe | Wert |
| --- | --- |
| Gebäude | 154 |
| Streuobjekte (Bäume, Steine, Bodendecke) | 24.482, flach als Instanzen |
| Geländestücke | 144 (32 × 32 Zellen zu 4 m) |
| Entitäten gesamt | rund 25.500 |
| Aufbau der Ansicht | rund 310 ms |
| Bildrate | 60 Bilder/s im Lauf; Mittel 55 über die ersten 12 s mit Aufbau |
| Tickdauer der Simulation | Mittel 0,002 ms, höchstens 0,12 ms |
| Arbeitsspeicher (RSS) | rund 650 MB |
| Fehler im Log | 0 |

Erster Versuch ohne Begrenzung: 118.000 Streuobjekte, 237.000 Entitäten, 6 Bilder in 35 s. Behoben durch Radius-Grenzen in `crates/client/world-style.ron` (`scatter_radius_m`, kleine Bodendecke nur im Zentrum) und flache Instanzen statt Kind-Entitäten je Modellteil.

Offen: Messung im Release-Build und mit einer großen Stadt; Bodendecke über `procgen::nature::scatter_cover` statt Einzelmodellen.
