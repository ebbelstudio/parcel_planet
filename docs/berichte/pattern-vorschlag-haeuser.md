# Vorschlag: Muster für die Häuser in `engine/meshkit/src/pattern.rs`

Stand 10.12.2026, Häuser-Thread. Die Datei gehört dem Stadtbild-Thread; diese Änderungen trägt er ein. Die Häuser weisen die Muster danach an je einer Stelle pro Material zu (Wand, Dach, Glas).

## Neue Varianten (nur anhängen, nicht umnummerieren)

| Variante | id | `key()` | Zweck |
| --- | --- | --- | --- |
| `Brick` | 4 | `brick` | Backstein im Läuferverband |
| `RoofTiles` | 5 | `roof_tiles` | Dachziegelreihen, schwach |
| `Slate` | 6 | `slate` | Schiefer, kleine Platten mit runden Ecken, noch schwächer |
| `Glass` | 7 | `glass` | Fensterglas: Verlauf von oben hell nach unten dunkel, eine Kachel je Scheibe |

`ALL` wird `[Pattern; 7]` mit den vier Varianten am Ende.

## Neuer Zweig in `tile()` für den Verlauf

Direkt nach `let size_m = num("tile_m");`:

```rust
// a plain gradient from top to bottom (`gradient_top`, `gradient_bottom`)
if let Some(top) = kit.try_num(&format!("pattern.{key}.gradient_top")) {
    let bottom = num("gradient_bottom");
    let light = (0..px * px).map(|i| top + (bottom - top) * ((i / px) as f32 + 0.5) / px as f32).collect();
    return Tile { px, size_m, light };
}
```

## Werte für `assets/pipeline/procgen.ron`

| Schlüssel | brick | roof_tiles | slate | glass |
| --- | --- | --- | --- | --- |
| `tile_m` | 0.96 | 1.2 | 1.2 | 1.0 |
| `across` | 4 | 4 | 6 | – |
| `rows` (gerade) | 12 | 4 | 6 | – |
| `joint_px` | 3 | 4 | 3 | – |
| `joint` | 0.72 | 0.86 | 0.9 | – |
| `cross_joint` | – (wie joint) | 0.95 | – | – |
| `round_px` | – | – | 10 | – |
| `shade_0..n` | 1.0, 0.96, 0.93, 0.98 | 1.0, 0.97, 0.99 | 1.0, 0.97, 0.95 | – |
| `gradient_top` / `gradient_bottom` | – | – | – | 1.0 / 0.7 |

Maße: Ziegel 24 × 7 cm mit 1 cm Fuge (Bericht `strassenbild-plastizitaet.md`), Dachziegelreihen 0,3 m mit Kontrast unter 5 % außer der Reihenfuge, Schiefer 0,2 m.

## Mittelton (gerechnet, für die Fernfassung über `Tile::mean`)

| Muster | Mittelton etwa |
| --- | --- |
| brick | 0,92 |
| roof_tiles | 0,98 |
| slate | 0,97 |
| glass | 0,85 |

## Zuweisung in den Häusern (Häuser-Thread, nach dem Eintrag)

- Wand: Flächen in der Wandfarbe, wenn die Wand Backstein ist (`house.brick`), mit `pattern::uv`. Lisenen und Bögen in `detail` bleiben glatt. Die bisherigen Mörtelstreifen (`courses`) entfallen dann.
- Dach: geneigte Flächen in der Dachfarbe, `Slate` bei `house.slate`, sonst `RoofTiles`.
- Glas: jede Scheibe eine Kachel, u und v über die Scheibe auf 0 bis `tile_m` gestreckt.
