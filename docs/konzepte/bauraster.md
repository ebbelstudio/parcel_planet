# Konzept Bauraster für den Planeten (nach Dyson Sphere Program)

Stand 08.12.2026. Online führend: https://claude.ai/artifact/BC8FmPz2R74rCj8VQQGzZ1 (Plan), Entscheidungen im Design-Dokument.

**Entscheidung (Keith, 08.12.2026 18:26):** alle 13 Empfehlungen, Prio 1. Ersetzt das Konzept „lokale Karten, Raster folgt der Straße“ vom Mittag. Wie die Threads umstellen: `docs/konzepte/bauraster-umstellung.md`.

## Kurzfassung

Ein Raster über die ganze Kugel wie in Dyson Sphere Program: Breitenbänder mit fester Spaltenzahl, Nähte zwischen den Bändern, durchgehende Meridiane. Alles liegt darin, auch die Straßen der Städte.

- Radius genau 350.141 m, damit ein Viertelmeridian 275.000 Zeilen zu 2 m hat.
- Zeilen sind überall genau 2 m hoch. Die Zellbreite läuft in jedem Band von 2,10 m (äquatorseitig) bis 1,90 m (polseitig), also ±5 %.
- 14 Bänder je Halbkugel: das Äquatorband (Band 0) reicht über beide Hälften, dazu Band 1 bis 13 nördlich und −1 bis −13 südlich. 14 Nähte je Halbkugel, die letzte an der Eiskante: ab Zeile 231.344 (75,7°) Eiskappe (Band ±14), unbebaubar. Zusammen 29 Bänder.
- Alle Spaltenzahlen sind durch 384 = 24 × 16 teilbar: 24 Meridiane (alle 15°, zugleich Zeitzonen) und die 32-m-Linien laufen über jede Naht.
- Maßkette: 1 m fein (halbe Zelle), 2 m Zelle, 8 m Block, 32 m Großblock.
- Werte in `content/worldgen/default.ron` unter `planets.<name>.grid`, die kleine Testkugel hat dasselbe Raster mit kleinerem N.

## Bänder der Nordhalbkugel (Süden gespiegelt)

| Band | Zeilen | Spalten |
| --- | --- | --- |
| 0 | −77.040 bis 77.040 | 1.047.552 |
| 1 | 77.040 bis 107.136 | 947.712 |
| 2 | 107.136 bis 129.008 | 857.472 |
| 3 | 129.008 bis 146.480 | 775.680 |
| 4 | 146.480 bis 160.960 | 701.952 |
| 5 | 160.960 bis 173.344 | 635.136 |
| 6 | 173.344 bis 184.048 | 574.848 |
| 7 | 184.048 bis 193.472 | 519.936 |
| 8 | 193.472 bis 201.744 | 470.400 |
| 9 | 201.744 bis 209.056 | 425.856 |
| 10 | 209.056 bis 215.632 | 385.152 |
| 11 | 215.632 bis 221.440 | 348.672 |
| 12 | 221.440 bis 226.656 | 315.648 |
| 13 | 226.656 bis 231.344 | 285.696 |
| 14 (Eis) | 231.344 bis 275.000 (Pol) | 258.432 |

Rechenweg: Ein Band beginnt mit c = N · cos φ / 1,05 Spalten (N = 4 × 275.000 Zellen am Äquator), gerundet auf ein Vielfaches von 384, und endet an der letzten 16er-Zeile, an der eine Zelle noch 1,90 m breit ist. Gerechnet wird nur mit ganzen Zahlen (Taylorreihe in Festkomma), auf jedem Rechner gleich. Live: `query.grid.info`.

## Koordinaten

- `GridPos { x_dm, y_dm }` in Rasterdezimetern: zehn je Meter der Nennzelle. `y_dm = Zeile × 20 + Rest`, `x_dm = Spalte × 20 + Rest`, Spalte im Band der Zeile.
- Nord-Süd ist ein Rasterdezimeter genau 10 cm. Ost-West ist er 10 cm × Zeilenfaktor (950 bis 1.050 Promille, `row_factor_ppm`).
- Eine Stadt liegt in einem Band. Ihre örtlichen Koordinaten sind Versätze in Rasterdezimetern von ihrem Ursprung (`PlanetGrid::offset`, `delta`), also gerade Linien und rechte Winkel wie bisher auf der Stadtkarte.
- Kugelpunkt: `point_mm(pos, höhe)`, +z Nordpol, +x Nullmeridian, +y 90° Ost. Zurück: `locate_mm(punkt)`.
- Einrasten: `snap(pos, Step::Fine|Cell|Block|Large)` auf 1, 2, 8 oder 32 m.

## Regeln an den Nähten

- Gebäude, Grundstücke, Hallen und Blaupausen überdecken keine Naht und liegen nicht auf Eis (`check_rect`). (Test: `rectangles_stay_in_one_band_and_off_the_ice`)
- Straßen, Schienen und Förderbänder dürfen Nähte kreuzen. Eine Linie entlang einer Spalte versetzt sich dabei um höchstens eine halbe Zelle; das Übergangsstück setzt das Spiel selbst (`transfer_x`, dann `snap`). (Test: `snapping_and_crossing_seams`)
- Im Baumodus sind Nähte als braune Linien und Meridiane kräftig zu sehen, sonst nicht.
- Städte liegen zwischen Nähten. Erreicht eine wachsende Stadt eine Naht, wird die Naht zur Straße.

## Städte im Raster, aber europäisch

Straßen in 0°, 90° und 45°, Fernstraßen und Schienen zusätzlich 1:2 und 1:3. Versetzte Blöcke verschiedener Größe (Vielfache von 2 m), T-Kreuzungen, Plätze mit abgeschrägten Ecken, Parks, Diagonalen mit spitzen Eckgrundstücken, Grundstücksbreiten 12, 14, 16 m. Gelände über Steigung, Treppen und Stützmauern statt Kurven, zu steile Lagen werden Grün. Ecken werden in der Darstellung innerhalb der Zelle als Bogen gezeichnet.

## Blaupausen

Wie in DSP in Zellen, nicht Metern: Bereiche mit Ankerzeile, Spaltenzahl beim Kopieren und Größe in Zellen, Inhalt in 1-m-Schritten mit Drehung und Spiegelung. Einfügen nur innerhalb eines Bands, über Nähte nur als Mehrbereichs-Blaupause an derselben Breite. Achsensperre, Rasterschritt, Verschieben, Rückgängig/Wiederholen von Anfang an, jeder Schritt ein Kommando.

Umgesetzt (09.12.2026, Teil 1): Crate `engine/blueprint` mit Format, Text samt Prüfsumme, Drehen in Vierteln und Spiegeln, Platzieren auf dem Kugelraster mit Nähten, Eis und Bändern. Standardparzellen wie die Plots im DSP-Guide in `content/standard_plots/` (Filiale 16 × 16 m bis Paketzentrum 96 × 64 m). Abfragen `blueprint.parcels`, `blueprint.lots` und `blueprint.check` (Raster, Bauteile aus `content/grid_parts/` in ihrer Größe, mit Firma auch: liegt alles auf eigenen Grundstücken). Teil 2, Einfügen und Rückgängig als Kommandos, baut der künftige Editor-Crate `editor` (`docs/specs/raster-editor.md`).

## Speicher

Die Kugel hat 3,85 · 10¹¹ Zellen, gespeichert wird nur Bebautes als Rechtecke. Das Raster selbst ist eine Tabelle mit 29 Bändern; der Zeilenfaktor wird je Zeile gerechnet. Das Overlay zeichnet ein Shader aus der Weltposition, mit Ursprung nahe der Kamera (f32 reicht sonst nur auf etwa 13 cm).

## Stufen

| Stufe | Inhalt | Stand |
| --- | --- | --- |
| 1 | Crate `engine/grid`, Daten, Abfragen `grid.info` und `grid.cell`, Wächter `crates/guards/tests/build_grid.rs` | fertig |
| 2 bis 6 | Weltkugel, Stadt, Verkehr, Client, Grundstückskauf | siehe `docs/konzepte/bauraster-umstellung.md` |
| 7 | Blaupausen: Format, Prüfen, Standardparzellen (`engine/blueprint`, `crates/sim/src/query_blueprint.rs`); Einfügen folgt mit dem Editor | Teil 1 fertig |
