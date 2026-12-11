# Leitfaden: Darstellung, Licht und Modellbau

Stand 10.12.2026. Für alle Sitzungen, die Gebäude, Bauteile, Fahrzeuge, Gelände oder den Client bauen. Er fasst zusammen, was der Nachbau von Referenz 05 (`referenzen/stadtbild/05-strasse-nah.jpg`, 13 Runden) gelehrt hat. Belegt ist alles am Code und an den Berichten. Pfade, Funktionen und Schlüssel sind aus dem Code kopiert.

**Wo es liegt.** Jede Angabe trägt eine Marke:

- **[main]**: gilt in main (Stand `30a9900`).
- **[Branch H]**: nur auf dem Häuser-Branch `claude/project-thread-swxw1i`, noch nicht abgenommen.
- **[Branch P]**: nur auf dem Pflaster-Branch `claude/project-thread-bibnsx` (Pflaster B); im Häuser-Branch enthalten.

Was mit Branch markiert ist, gilt erst, wenn der Branch durchs Merge-Tor ist. Bis dahin ist es Vorlage, kein Vertrag.

## 1. Grundsatz und Arbeitsweise

- **Messlatte ist das Firefly-Referenzbild** aus `referenzen/` (Hauptordner, nicht in git; siehe CLAUDE.md, Abschnitt Referenzbilder). Jede Szene muss sich mit Spielmodellen nachstellen lassen. Ein Modell gilt erst dann als fertig, wenn es neben seiner Referenz besteht.
- **Vermessen statt schätzen.** Maße, Farben und Abstände werden aus dem Bild gemessen, in Pixeln auf 1024² skaliert (`measure_patches.py`, Abschnitt 7).
- **Vergleich immer Vorlage links, Spiel rechts**, bei fester Kamera, in drei Formen:
  - Gesamtbild;
  - Raster aus 4 × 4 Feldern, Feld für Feld abhaken;
  - Nahbilder der Problemstellen.

  Die Abhakliste je Runde nennt pro Feld, was abweicht und was erledigt ist.
- **Ausschnitt und Maßstab zuerst**, vor Farben und Details. Dafür Vorlage und Render mit 50 % Deckkraft übereinanderlegen. Dann Passpunkte vergleichen: Traufen, Firste, Hauskanten, Bordsteinbogen, Stirn der Tram. Die Abweichung je Passpunkt in Pixeln nennen. Weicht ein Haus ab, sind seine Breite und Geschosszahl in der Beschreibung zu korrigieren, nicht die Kamera.
  - Beispiel Runde 13: Haus 2 war 21 px schmal (≈ 0,77 m), Breite also 8,0 → 8,75 m. Haus 1 war zwei Geschosse zu hoch: 4 statt 5 Geschosse, 7,25 m breit.
- **Messfelder nur auf freier, ebener Fläche** in voller Sonne oder vollem Schatten. Fehlmessungen, die uns passiert sind:
  - das Feld lag in einer Nische (Türlaibung);
  - es lag auf einer Wand, die im Schatten stand, obwohl die besonnte Seite gemeint war;
  - es lag auf dem falschen Haus, weil sich der Ausschnitt verschoben hatte.

  Vor jeder Messung den Ausschnitt ansehen (`crop` als Bild ausgeben).

## 2. Licht

### Werte des Clients [main]

Die Werte stehen in `crates/client/world-style.ron`, eingebaut von `crates/client/src/world/daylight.rs`.

| Feld | Wert | Bedeutung |
| --- | --- | --- |
| `sun_color` | `plaster_cream` | warmes Sonnenlicht |
| `sun_illuminance` | 4000.0 | Sonne in lx |
| `sun_elevation_deg` / `sun_azimuth_deg` | 49.0 / 220.0 | Sonnenstand Mittag |
| `sky_color` | `sky_lilac` | Umgebungslicht lila: Schatten werden violett statt schwarz (Keith 10.12.: bleibt so) |
| `ambient_brightness` | 970.0 | Schatten zu Sonne auf hellem Pflaster ≈ 0,46/0,47/0,65 (Vorlage 0,49/0,49/0,70) |
| `fill_color` | `pavement_warm` | Fülllicht |
| `fill_illuminance` | 800.0 | ein Fünftel der Sonne |
| `fill_rise_deg` | 15.0 | Fülllicht steigt um 15° an |
| `tonemapping` | `"none"` | keine Tonkurve: sie machte Backstein und Putz grau und dunkel |
| `contact_shadows` | `Some((0.6, 16, 0.25))` | Kontaktschatten der Kamera |

**Fülllicht.** `daylight::fill_rotation(sun_azimuth_deg, rise_deg)` stellt es gegenüber der Sonne auf (Azimut + 180°), von unten schräg nach oben und ohne Schatten. Das ist Absicht, kein Vorzeichenfehler: Es bildet das Licht nach, das das besonnte Pflaster zurückwirft. So hebt es Wände im Schatten und nimmt das Lila aus weißem Putz. Der Boden selbst bekommt davon nichts.

**Regel:** Licht, Belichtung und Tonkurve ändert nur der Zoom-Thread (Besitzer von `world-style.ron` und `daylight.rs`). Wer etwas anderes braucht, misst und meldet fertige Zahlen.

### Zielwerte je Fläche

Gemessen auf 1024², als sRGB 0–255.

| Fläche | Vorlage 05 | Client (Abnahme-Ansicht) | Blender-Szene |
| --- | --- | --- | --- |
| Gehweg in der Sonne | 227 200 191 (Feld `24:10:200:900`) | 221 201 194 | 222 201 204 |
| Gehweg im Schatten | – | 104 95 128 | 104 96 129 |
| weiße Wand im Schatten | 155 143 155 | 155 142 161 (Messung des Zoom-Threads, sonnenabgewandte helle Fassade, focus 20/-10, yaw 20, 12 Uhr) | 140 134 168 (mit Fülllicht) |
| Backstein im Schatten | nicht vermessen | – | 100 93 115 |

### Feste Abnahme-Ansicht des Clients [main]

```bash
pp-client --citizens 20000 --seed 1 --control-port 0
```

Danach über den Steuerport:

1. `camera.set preset=street focus_x=20 focus_z=20 yaw_deg=200 pitch_deg=32 distance_m=40`
2. `world.daylight hour=12`
3. `frames.wait frames=60`
4. `screenshot`

Der Screenshot hat 3024 × 1714 Pixel. Zum Vergleich mit älteren Bildern auf 1920 × 1018 skalieren.

### Blender-Vergleichsszene ans Client-Licht angleichen [Branch H]

Eine physikalische Umrechnung von lx in W/m² bringt hier nichts, weil Bevy und Blender anders belichten. Wir haben **auf Messwerte geeicht**: Gehweg in Sonne und Schatten in der Abnahme-Ansicht des Clients messen, dann in der Szene so lange einstellen, bis dieselben Felder dieselben Werte liefern.

Ergebnis in `tools/procgen-sheet/scenes/strasse-05.json`:

| Schlüssel | Wert |
| --- | --- |
| `sun_energy` | 6.9 |
| `sun_color` | `#F3E6CF` |
| `sky` | `#B4AEF0` |
| `sky_strength` | 1.1 |
| `exposure` | -0.9 |
| `view_transform` | `Standard` (= ohne Tonkurve) |
| `look` | `None` |
| `fill_energy` | 1.38 (= `sun_energy` × 800/4000) |
| `fill_color` | `#D8CEC6` |
| `fill_rise` | 15.0 |

Ändert der Client sein Licht, wird neu geeicht, nicht umgerechnet.

## 3. Häuser per Code

**[main]** Häuser entstehen in `crates/procgen/src/building.rs` (ein Würfelwurf je Grundstück).

**[Branch H]** Der Branch ersetzt das durch die Engine-Crate `engine/housekit/` (`spec.rs`, `roll.rs`, `facade.rs`, `roof.rs`, `lib.rs`; abhängig nur von meshkit, in procgen weitergereicht als `procgen::building`; welche Werte sie liest, steht in ihrer Crate-Doku), dazu deklarative Hausbeschreibungen in `assets/pipeline/houses/haus_0N.ron`. Die Referenzhäuser haus_01 bis haus_05 stammen aus Referenz 05.

### Beschreibung

Breite `w`, Geschosse `storeys`, Dach, je Seite eine Fassade. Die Fassade besteht aus Achsen (`Even { n, margin }` oder `At([...])`) und je Geschoss einer Zeile:

- `Windows { … }`
- `Shop(Shop)`
- `Plain { … }`

Dazu kommen Einzelteile (`Feature`):

- `Band`
- `Cornice { h, depth }`
- `Oriel { … }` (Erker mit Konsole)
- `Balcony { … }` (`Iron`, `Balusters`, `Solid`)
- `FlowerBoxes { … }`
- `Awning { from, to, reach, drop }`
- `Sign { … }` (Blende, Hängeschild)
- `Cross` / `GlassCross` (Apotheke)
- `Downpipe { x }`
- `Lesenes { … }`
- `Anchors { xs, storeys }`
- `Passage { x, w }`

### Bausteine und gemessene Regeln [Branch H]

| Baustein | Regel |
| --- | --- |
| Laibung | Fenster sitzen `house.reveal` = 0.21 m tief, gemessen an der Vorlage. Die Laibungsseiten werden durch Vertex-AO zum Glas hin dunkler. |
| Fensterteilung | `bars`: `None`, `Cross`, `Tee` (Pfosten und Kämpfer), `High` (Oberlicht) |
| Verdachung | `head`: `Plain`, `Hood`, `Arch`, `Pediment`; Sohlbank und Fasche über `surround` |
| Fase | `house.chamfer` = 0.025 m an der oberen Vorderkante von Sohlbank und Gesims |
| Ladenfront | Kein Glas, dafür ein beleuchteter flacher Raum mit Ware dahinter, damit man hineinsieht (`shop_room`). Ware dichter mit `goods_spacing`, Café-Tische mit `cafe: true` (`cafe_room`, Tiefe `house.cafe_reveal`). Oberlicht mit `transom: true`. |
| Laden mit dunklem Glas | `glazed: true`: dunkles Glas mit Verlauf über das ganze Schaufenster. Nur dort, wo die Vorlage kein Inneres zeigt (05: Haus 1 und Apotheke). Keith will sonst in die Läden sehen. |
| Markise | Mit Unterseite; wirft über `house.ao_canopy` Schatten auf die Wand darunter |

**Würfeln:** `Design::roll(kit, seed, lot)` erzeugt eine Beschreibung aus dem Grundstück. `Design::simplified()` gibt die Fernfassung: gleiche Hülle ohne Fenster und Bauteile, rund 150–240 Dreiecke.

### Dreiecksbudgets

Die Budgets prüfen die Tests in `crates/procgen/tests/procgen.rs`.

| Was | Grenze |
| --- | --- |
| Referenzhaus | ≤ 4000 |
| gewürfeltes Wohnhaus ≤ 10 m | ≤ 3000 |
| Laden oder großes Haus | ≤ 4400 |

Stand Runde 13 (`pp-procgen houses`):

| Haus | Dreiecke |
| --- | --- |
| haus_01 | 1548 |
| haus_02 | 3155 |
| haus_03 | 3104 |
| haus_04 | 2402 |
| haus_05 | 1975 |

### Werte, Farben, Export

- **Werte** stehen nur in `assets/pipeline/procgen.ron` unter `house.*`, keine Zahl im Code. Gilt eine Ausnahme nur für ein Haus, gehört sie als Feld in die Beschreibung (Beispiel `goods_spacing`), nicht in einen globalen Schlüssel. So bleiben die gewürfelten Häuser im Budget.
- **Farben** nur als Palettennamen aus `assets/pipeline/palette.json`.
- **Export:** `pp-procgen houses <dir>` schreibt je Haus eine GLB mit benannten Farbmaterialien, die Blender öffnet.

## 4. Plastizität ohne Dreiecke

### Mustertexturen [main]

`engine/meshkit/src/pattern.rs` erzeugt Graustufen-Kacheln per Code. Der Shader rechnet Helligkeit mal Palettenfarbe, es gibt also keine Fototexturen.

**Varianten** (nur anhängen, nie umnummerieren):

| Id | Variante |
| --- | --- |
| 1 | `CobbleRows` |
| 2 | `CobbleArcs` |
| 3 | `Slabs` |
| 4 | `Brick` |
| 5 | `RoofTiles` |
| 6 | `Slate` |
| 7 | `Glass` |
| 8 | `CobbleRowsLarge` [Branch P] |

**Funktionen:**

- `Mesh::set_pattern(start, pattern, uv)` weist die Kachel ab Vertex `start` zu; `pattern::uv` ist die Standard-Abbildung.
- `glb::to_glb_patterned(mesh, kit, name)` bettet Kachel und Normal Map ins GLB ein.

**Schlüssel** `pattern.<key>.*` in Metern, zum Beispiel:

- `tile_m`, `rows`, `across`;
- `joint_m`, `joint`;
- `shade_0…4`, `shade_jitter`;
- `depth_m`, `edge_m`, `tilt`.

Die Bedeutung jedes Schlüssels steht im Doc-Kommentar von `pattern::tile`.

| Mittel | Wofür |
| --- | --- |
| `Tile::gain` | Helligkeiten über 1 werden geteilt gespeichert und beim Zeigen wieder multipliziert |
| `Tile::mean` | Mittelton für die Ferne: ab etwa 150 m die Fläche in diesen Ton überblenden statt die Kachel zu zeigen |
| `depth_m` | Fugentiefe; daraus entsteht die Normal Map (`Tile::normal_bytes`). Ohne `depth_m` ist die Kachel flach. |
| `Tile::mips` | Mipmaps bis 1 Pixel. Bevy erzeugt für Bilder aus Code keine; sie müssen mitgeliefert werden. |

Für Häuser [Branch H] zeigen `house.pattern_brick`, `house.pattern_roof_tiles`, `house.pattern_slate` und `house.pattern_glass` auf die Varianten-Id. Wie die Häuser die Muster zuweisen, steht in `docs/berichte/pattern-vorschlag-haeuser.md` [Branch H].

### Vertex-AO [main: Werkzeug, Branch H: Häuser]

`Mesh::set_shade(start, shade)` [main] multipliziert die Vertexfarbe. Die Häuser backen damit Verdeckung ein: `Facade::ambient_occlusion` [Branch H].

| Schlüssel | Wert | Wo |
| --- | --- | --- |
| `house.ao_reveal` | 0.35 | Laibungen zum Glas hin |
| `house.ao_soffit` | 0.3 | Unterseiten (auch geneigte) |
| `house.ao_under` / `house.ao_under_reach` | 0.25 / 0.6 | Wand direkt unter Vorsprüngen |
| `house.ao_foot` / `house.ao_foot_h` | 0.2 / 0.8 | Wandfuß |
| `house.ao_corner` / `house.ao_corner_reach` | 0.2 / 0.6 | Wand neben Erkerseiten |
| `house.ao_canopy` | 0.35 | Wand unter Markisen |

- Verdeckung wirkt auch in der Sonne. Die SSAO von Bevy wirkt nur auf das Umgebungslicht und ist dort unsichtbar.
- **Nicht doppelt abdunkeln:** Wo schon ein dunkler Palettenton liegt (Fuge, Rinne), kein AO zusätzlich.
- **Jede Fläche nur einmal treffen.** Ein Fund aus Runde 12: Sohlbank-Fasen zählten als Markisen und multiplizierten sich, die Fassaden wurden fast schwarz. Deshalb gilt die Markisenregel nur für Flächen über 1 m Ausladung und Breite und wird einmal angewandt (`any`).

### Weitere Mittel

| Mittel | Regel |
| --- | --- |
| Fasen | Nur an großen, hellen Kanten (Bordstein, Sohlbank, Gesims), 2 bis 4 Dreiecke je Kantenmeter |
| Glas mit Verlauf | `Glass` (oben heller) plus schräger Glanzstreifen (`glint`, Farbe `house.glint`) |
| Kontaktschatten | [main] `contact_shadows` im Client |

### Was sich nicht lohnt

Aus `docs/berichte/strassenbild-plastizitaet.md` [Branch H], gemessen mit `tools/pflaster-probe/`:

| Technik | Warum nicht |
| --- | --- |
| Parallax | Bei 16 m Abstand und 12 mm Fugentiefe nicht sichtbar, kostet 4–16 Texturabfragen je Pixel, kein glTF-Standard |
| echte Steingeometrie | Erst unter 20 m besser. Pflaster braucht 115 Dreiecke je m² (Straße 7 × 100 m ≈ 80 000), flimmert in 130 m (Maß 17 gegen 3 bis 4 bei Textur mit Mipmaps) |
| Interior Mapping | Eigener Shader, nicht exportierbar; der flache Ladenraum ist besser und landet im GLB |
| Trim Sheets | Alle Fassaden bräuchten UVs, Atlas 1024² ≈ 1,4 MB; Gesimse als Geometrie mit Fase reichen |
| Detailtextur, gebackene Lightmap | Widerspricht der Stilregel bzw. braucht eindeutige UVs je Modell; Vertex-AO deckt es ab |

## 5. Fallstudie Pflaster

**Entscheidung B (Keith, 10.12.2026):** große Steine, `CobbleRowsLarge` auf `pavement_warm` [Branch P]. Die Werte:

| Schlüssel | Wert |
| --- | --- |
| `pattern.cobble_rows_large.tile_m` | 6.0 |
| Raster | 10 × 15 Steine |
| `joint_m` | 0.038 |
| `joint` | 0.0 (geschlossene dunkle Fuge) |
| Töne | 0.64–0.82 |
| `depth_m` | 0.008 |

Gelegt wird über `paving::cobbles(&kit, w, d, arcs)` in `engine/meshkit/src/paving.rs` (in procgen als `procgen::paving::cobbles`), Farbe `paving.cobble`. In main ist `paving.cobble` noch `concrete`.

### Messgrößen

`measure_patches.py --paving` liefert diese Werte. Zum Vergleich der Bordsteinbogen in Referenz 05:

| | Pflaster/Gehweg | dunkle Fugen | p10/Median | Steinton | dunkelste 2,5 % |
| --- | --- | --- | --- | --- | --- |
| Vorlage | 0,83 | 7 % | 0,79 | 190 167 162 | 84 71 83 |
| Spiel (Runde 13) | 0,85 | 12 % | 0,68 | 189 172 175 | 105 96 99 |

### Regeln

- **Texelgröße begrenzt die Fuge.** Eine Kachel von 6 m auf 512 px ergibt 1,2 cm je Pixel. Eine Fuge unter etwa 3 Pixeln (≈ 3,5 cm) zerfällt beim Verkleinern zu Grau. Deshalb sind die Fugen breit und dunkel statt fein und blass.
- **Mipmaps und anisotrope Filterung sind Pflicht.** [main] Die Straßen im Client nutzen `mipmap_filter: Linear` und `anisotropy_clamp: 16` (`crates/client/src/world/streets.rs`). Ohne Mipmaps flimmert die Textur so stark wie Geometrie (12 gegen 3 bei 130 m).
- **Ringe und Bögen:** `u` ist die Bogenlänge längs der Bordsteinlinie, `v` der Abstand zu ihr. Dann laufen die Reihen von selbst um die Kurve (`cobble_ring`, `crates/procgen/src/paving_ring.rs` [Branch H]).

## 6. Figuren und Fahrzeuge in Szenen [main, Client]

Alles hier steht in `crates/client/src/world/anim.rs`.

- `Figure`, `Motion` und `leg_motion(...)` wählen den Clip je Weg.
- Die Clips liegen in `assets/anim/chr/clips.glb`, die Tabelle in `clips.json`.
- `Carried` setzt das Paket in jedem Bild zwischen die beiden Handknochen. Ferne Figuren ohne Skelett tragen es vor der Brust.
- `lift_m` (aus `clips.json`, je Modell) hebt die Figur, damit die Füße auf dem Boden stehen. Die Clips halten die Hüfte in der Höhe der Referenzfigur.
- **Figuren nicht skalieren.** `lift_m` gilt für die Originalgröße, eine skalierte Figur schwebt oder versinkt.
- **Fahrzeugtüren** stehen in `assets/pipeline/doors.json` [main]. Gedreht wird um die Hochachse des Türknotens mit `-side × open_deg`, Ladetüren wie `cargo_l`/`cargo_r` mit eigenem Winkel. Die Blender-Szene macht es genauso (`street_scene.py`, `doors: "open"`).
- Fremde Modelle (Fahrzeuge, Figuren, Stadtmöbel, Bäume) in Szenen nur platzieren, nie verändern. Wer eine Abweichung findet, meldet sie dem Besitzer.

## 7. Werkzeuge [Branch H, außer `pp-procgen`]

| Werkzeug | Aufruf | Was |
| --- | --- | --- |
| `tools/procgen-sheet/street_compare.sh` | `street_compare.sh <out.png> [scene.json]` | Baut `pp-procgen`, rendert die Szene in Blender, schreibt `<out>.png` (Vorlage neben Render) und `<out>.render.png` |
| Szenendatei | `tools/procgen-sheet/scenes/strasse-05.json` | Kamera, Licht, Boden, Häuser (`houses` Wand an Wand ab x = 0, `opposite` mit `x`/`y`), Objekte (`props:<id>`, `asset:<pfad>`, `house:<id>`; `x`, `z`, `y`, `yaw`, `scale`, `firm`) |
| `tools/procgen-sheet/measure_patches.py` | `measure_patches.py <bild> name:w:h:x:y …` | Median-RGB und Helligkeit je Feld (Bild wird auf 1024² skaliert) |
| | `measure_patches.py --paving <bild> w:h:x:y <gehweg w:h:x:y>` | Pflasterwerte wie in Abschnitt 5 |
| | `measure_patches.py --colors <bild> name:w:h:x:y …` | Anteil und Farbe der satten Farbgruppen (Blumen) |
| `pp-procgen` [main] | `pp-procgen houses <dir>`, `pp-procgen props <dir>`, `pp-procgen gallery` | GLB je Haus bzw. Teil, mit Dreieckszahl |
| `tools/procgen-sheet/figure_pose.py` | aus `street_scene.py` | stellt eine Figur in einem Clip aus `clips.glb` auf ein Bild |

Überlagerung zum Prüfen des Ausschnitts (ffmpeg):

```bash
ffmpeg -i vorlage.png -i render.png -filter_complex "[0]scale=1024:1024,format=rgba[a];[1]scale=1024:1024,format=rgba,colorchannelmixer=aa=0.5[b];[a][b]overlay" ov.png
```

In zsh werden Variablen nicht in Wörter zerlegt. Mehrere Felder für `measure_patches.py` deshalb über `bash -c` übergeben.

## 8. Zusammenarbeit, die sich bewährt hat

- **Besitz von Dateien:**

  | Bereich | Besitzer |
  | --- | --- |
  | `engine/meshkit/src/pattern.rs`, `mesh.rs`, `glb.rs` | Stadtbild-Thread |
  | `crates/procgen/src/street.rs` | Asset-Thread |
  | `crates/client/world-style.ron`, Client-Licht | Zoom-Thread |
  | `assets/pipeline/palette.json` | Asset-Thread |
  | Figuren, `anim.rs` | Animations-Thread |

  Wer etwas braucht, schickt dem Besitzer einen Vorschlag mit Werten, Beispiel `docs/berichte/pattern-vorschlag-haeuser.md`.
- **Werte lokal einregeln, fertige Zahlen melden:** mit Messung vorher und nachher, nicht „etwas heller“.
- **Berichte mit Belegblock:** unverändert kopierte Ausgabe von `git log --oneline`, Testzeile und clippy-Zeile, je mit Befehl. Was nicht lief, heißt „nicht ausgeführt“. Hashes nur aus git kopieren.
- **Vergleichsbilder vor der Abnahme zeigen** (Vorlage links, Spiel rechts), nie nur beschreiben.
- **Sparsam bauen:** vor jedem Build `df -h`. Nur die eigene Crate bauen und testen (`cargo test -p procgen`). Workspace-Test und clippy einmal am Ende. Unter 8 GB frei nicht bauen, sondern melden.

## 9. Checkliste: neues Modell oder neue Fläche

1. Referenzbild in `referenzen/<thema>/` gewählt; die Szene lässt sich mit Spielmodellen nachstellen.
2. Maße aus dem Bild vermessen (Passpunkte, Pixel auf 1024²), nicht geschätzt.
3. Alle Zahlen in `procgen.ron` oder der Beschreibungsdatei, Farben nur aus der Palette.
4. Dreiecksbudget eingehalten und per Test bewacht; Fernfassung vorhanden.
5. Oberfläche über Mustertextur statt Geometrie; Fugen mindestens 3 Pixel der Kachel breit; Mipmaps mitgeliefert.
6. Vertex-AO an Laibungen, Unterseiten, Fuß und Innenecken, ohne doppelte Abdunklung.
7. Fasen nur an großen, hellen Kanten.
8. Unter dem Licht des Clients geprüft (Abnahme-Ansicht oder geeichte Blender-Szene); Zielwerte aus Abschnitt 2 gemessen.
9. GLB über `pp-procgen` exportiert, öffnet in Blender.
10. Vergleichsbild Vorlage | Spiel, Raster und Nahbilder, Abhakliste und Bericht mit Belegblock.

## 10. Offene Punkte und Grenzen

- Häuserbaukasten, Vertex-AO der Häuser, `glazed`, Werkzeuge und Berichte liegen nur auf Branch H und warten auf Keiths Abnahme.
- Pflaster B (`CobbleRowsLarge`, `paving.cobble` auf `pavement_warm`) liegt auf Branch P; in main ist `paving.cobble` noch `concrete`.
- Pflaster im Spiel hat doppelt so viele dunkle Fugenpixel wie die Vorlage (12 % gegen 7 %), die dunkelsten Töne sind heller (105 gegen 84).
- Weiße Wand im Schatten: Der Client trifft die Vorlage (Messung des Zoom-Threads: 155 142 161 gegen 155 143 155, Ansicht focus 20/-10, yaw 20, 12 Uhr). Die Abweichung in der Blender-Vergleichsszene (140 134 168) liegt an deren Eichung (`street_compare.sh`), nicht am Client-Licht; die Szene ist an diesem Feld nachzueichen.
- Vorgemerkt: `contact_shadows_until_m: 600.0` (Kontaktschatten nur bis 600 m Kameraabstand, etwa 6 ms je Bild) kommt in die Lichttabelle in Abschnitt 2, sobald der Zoom-Thread meldet, dass der Wert in main ist (am 11.12. steht er noch nicht in `crates/client/world-style.ron` auf main).
- Abgerundete Gehwegecken an Parkbuchten fehlen als Bodenteil (Asset-Thread).
- Baumkronen sind ein fremdes Modell. In Szene 05 stehen sie mit `scale` 0.72, das Modell selbst ist für die Vorlage zu groß.
- Weiche Schattenkanten und die Auflösung der Schattenkarte im Straßenzoom sind offen (Zoom-Thread).
- Die Umrechnung des Blender-Lichts ist geeicht, nicht hergeleitet. Ändert der Client sein Licht, muss neu gemessen werden.
