---
name: 3d-assets
description: Nutzen, wenn 3D-Modelle für Parcel Planet erzeugt, nachbearbeitet, geprüft oder freigegeben werden. Trigger: Tripo, Meshy, Modell, glb, Stilanker, Kontaktblatt, Palette, Polygonbudget, assets/models.
---

# 3D-Modelle mit Tripo

Spec: `docs/specs/art-style-und-modell-pipeline.md`. Werkzeug: `tools/asset-pipeline` (Node 22).

## Ablauf

```bash
cd tools/asset-pipeline && npm install     # einmalig
node src/cli.mjs concept <id>               # nur noch Altbestand: Meshy-Konzeptbild, wird nicht mehr benutzt
node src/cli.mjs model <id>                 # nur noch Altbestand: Meshy Image to 3D, wird nicht mehr benutzt
node src/cli.mjs process <id>               # Nachbearbeitung nach assets/models/<kürzel>/
node src/cli.mjs check [<id>]               # Prüfung, schreibt Ergebnis in .meta.ron
node src/cli.mjs sheet                      # Kontaktblatt nach assets/contact-sheets/
node src/cli.mjs rig [<id>]                 # Figuren riggen (Meshy, 5 Credits je Figur), nach assets/raw/<id>/rig/
node src/cli.mjs animate                    # Bibliotheks-Clips aus assets/pipeline/animation.json auf die Referenzfigur
node src/cli.mjs clips                      # assets/anim/chr/clips.glb und clips.json, geriggte Figuren nach assets/models/chr/
node src/cli.mjs animsheet [<id>...]        # Kontaktblatt Figuren × Clips
node src/cli.mjs doors                      # Türen aus assets/pipeline/doors.json aus den Automodellen schneiden, Kontaktblatt
node src/cli.mjs tripo-prompt <id>          # Anfrage für tripo_text_to_model (Tripo-MCP), aus Vorlage und assets/pipeline/tripo.json
node src/cli.mjs tripo-import <id> <datei.glb> --task=.. --model=..   # Rohdatei nach assets/raw/<id>/, gedreht nach +Z (tripo.glb), Protokoll
node src/cli.mjs tripo-fit <id>...           # tripo.glb auf target_polycount reduzieren (tripo_fit.glb), danach process, bei Autos doors
node src/cli.mjs tripo-rig <id>...          # von Tripo geriggte Figur (assets/raw/<id>/tripo_rigged.glb) aufs Clip-Skelett bringen, danach clips
node src/cli.mjs kit [<id>]                 # Baukasten-Modul: kit_fit.py auf tripo.glb, nach assets/models/kit/<id>.glb und .blend
npm test                                    # unter 10 Sekunden
```

Ohne id gilt der Befehl für alle Modelle in `assets/pipeline/models/`.

## Regeln

- Neues Modell = neue Datei in `assets/pipeline/models/`. Nur der Objektteil des Prompts ändert sich, der Stilteil in `assets/pipeline/style.json` nur mit Keiths Entscheidung. (Test: "model templates are complete…")
- Kein Modell ins Repo, das die Prüfung nicht besteht. (Test: "committed models pass the acceptance checks")
- Der Meshy-Schlüssel steht nur im macOS-Schlüsselbund (`meshy-api-key`), nie in Dateien, Logs oder Nachrichten. (nur Absprache)
- Meshy-Kennzeichnungen in Dateien nicht entfernen (Nutzungsbedingungen). Die Nachbearbeitung übernimmt `asset` und `extras`. (nur Absprache)
- Rohdaten in assets/raw (nicht eingecheckt) sind die einzige Kopie, Meshy löscht nach 3 Tagen. Nicht löschen. Die Pipeline schreibt sie immer in den Hauptordner, auch aus einem Worktree (`PP_RAW_DIR` ändert den Ort). (Wächter: `tools/asset-pipeline/src/config.mjs`)
- Blumen werden in Code gebaut, nicht in Meshy: Vorlage mit Feld `procedural`, Bau mit `node src/cli.mjs process <id>`. Farben nur aus der Palette, das Material `petal` färbt das Spiel ein. (Test: "procedural flowers: palette colours…")
- Nur noch Tripo (Keith, 08.12.2026): Meshy-Credits sind aufgebraucht und werden nicht nachgekauft. Neue Modelle entstehen über Tripo, bestehende Meshy-Modelle bleiben. Jede kostenpflichtige Charge legt man Keith vorher mit Kosten vor; bestellt wird erst auf Keiths eigene Nachricht im Thread. (nur Absprache)
- Tripo läuft über die Tripo-MCP-Verbindung (Keiths Studio-Konto, kein Schlüssel). Weg: Text direkt nach HD (`tripo_text_to_model`, family hd, rund 15 Credits), Anfrage aus `tripo-prompt`; Konzeptbilder gibt es über das MCP nicht. Die signierte Download-URL nur zum Herunterladen benutzen, nie in Dateien oder Logs; dann `tripo-import`. Tripo-Modelle schauen nach +X, `tripo_orient.py` dreht sie (`front` in tripo.json). Smart Mesh taugt für Baukasten-Module nicht (große Dreiecke über mehrere Farben). Wo die Vorlage bei Tripo nicht trifft, steht ein Ersatz-Prompt unter `prompts` in tripo.json. (Test: "tripo requests: …")
- Tripo dreht Modelle nicht einheitlich (mal Front nach +X, mal nach +Z oder -Z, bei Bildvorlagen meist +Z): nach `tripo-import` das Modell rendern und bei falscher Front `tools/asset-pipeline/blender/tripo_orient.py` mit anderem Front-Wert auf `tripo_raw.glb` laufen lassen. Für Figuren gilt ein eigener Prompt unter `prompts` in tripo.json ohne den Satz zum Fensterglas, sonst bekommt die Figur ein Visier. Modelle `bld_ref_*` sind reine Vorlagen für die Hausbibliothek und kommen nie ins Spiel. (nur Absprache)
- Jedes Modell muss in Blender nachbearbeitbar sein (Keith, 08.12.2026): Meshy-Rohdaten und fertige Modelle als GLB, in Blender nachbearbeitete zusätzlich mit ihrer Blender-Datei. Per Code gebaute Teile kommen als GLB aus `cargo run -p procgen --bin pp-procgen -- gallery <ordner>`. Blender 5.3 liegt unter /Applications und läuft ohne Fenster mit `--background --python`. (nur Absprache)
- Module des Hausbaukastens haben Vorlagen `bld_kit_*` mit einem Block `kit` (Art `wall`, `overlay` oder `roof`, Zellen, Höhe). Nach der Pipeline passt `tools/asset-pipeline/blender/kit_fit.py` das Modul ins Raster aus `assets/pipeline/kit.json`: Breite und Höhe auf die Zelle (Wände und Aufsätze Ost-West genau auf ganze 2-m-Zellen gedehnt, nur Dachaufbauten schmaler; Bauraster, Test: "fitted kit modules span whole 2 m grid cells…"), Wandfläche auf z = 0, Glas und Türen höchstens `recess_m` dahinter, plane Seitenkanten, Drehpunkt unten Mitte, Dreiecksbudget, je Farbrolle ein Material `role_<name>`. Aufruf: `/Applications/Blender.app/Contents/MacOS/Blender --background --python tools/asset-pipeline/blender/kit_fit.py -- <eingang.glb> <modul-id>`; es schreibt GLB und Blender-Datei in den Ordner `out_dir` aus dieser Datei und meldet Maße und Dreiecke in einer Zeile `KIT_FIT`. Geprüft ist das Skript an den Platzhaltern aus `pp-procgen gallery` und an einem Tripo-Probemodul mit Textur (08.12.2026): Maße und Farbrollen stimmen, bei 400 Dreiecken zerreißt die runde Form, bei 1.500 ist sie sauber. Deshalb gilt je Wandmodul ein Budget von 1.500 Dreiecken, für Balkon, Gesims und Gaube 1.200 (Keith, 08.12.2026; bei 400 zerfielen die Tripo-Aufsätze), die Platzhalter aus `crates/procgen/src/modkit.rs` sind die Fernstufe. (Test: kit_templates_match_the_grid; Skriptlauf nur Absprache)
- Häuser und Läden baut der Code (Keith, 10.12.2026): Die Hausbibliothek in `crates/procgen` wird an den Tripo-Vorlagen `bld_ref_house_*` ausgerichtet, Gebäude in `content/buildings/buildings.ron` haben nur noch als Wahrzeichen Modelle. Der Plan mit Tripo-Wandmodulen auf dem 2-m-Raster ist damit abgelöst; die Regeln zu `bld_kit_*` oben gelten nur noch für die vorhandenen Module, neue werden nicht bestellt. (Test: strict_assets_turns_missing_models_into_errors)
- Tripo-Modell zum Spielmodell: `tripo-fit`, `process`, bei Autos `doors`, dann `check`. Tripo liefert rund 4.700 Dreiecke; unter 2.300 zerknittern Autos sichtbar, deshalb liegt das Budget kleiner Fahrzeuge bei 2.600. Räder sind mit der Karosserie verschweißt, `process` schneidet sie nach dunkler Farbe an den vier Ecken aus. Eine Schattenplatte unter dem Modell entfernt `"ground_plate": true` in der Vorlage. Die Lackfarbe steht als Palettenfarbe unter `firm_colors.firm_primary`, Schattierungen des Lacks führt `palette_remap` darauf zusammen. (Test: "welded wheels: …")
- Freigabe steht im Feld `approval` der meta.ron-Datei neben dem Modell. Die 8 Stilanker gibt nur Keith frei, danach gibt der Asset-Thread selbst frei und legt wöchentlich ein Kontaktblatt vor. (nur Absprache)
- Autotüren schneidet `doors` nach `process` aus den fertigen Modellen (Knoten `door_fl`, Drehpunkt am Scharnier, dunkle Innenfläche dahinter); ein Modell mit dem Knoten bleibt unberührt. Nach jedem neuen `process` eines Autos `doors` wieder laufen lassen und das Türen-Kontaktblatt ansehen. (Test: `every_car_model_has_the_doors_of_the_plan`)
- Hecktüren von Transportern schneidet `doors` als Knoten `cargo_l` und `cargo_r` (Eintrag mit `face: "rear"` in `assets/pipeline/doors.json`). Der Client schwenkt bisher nur `door_*` mit dem Fahrer; die Ladetüren öffnet noch niemand im Spiel. (Test: `every_car_model_has_the_doors_of_the_plan`)
- Figuren (`chr`) sind geriggt: `process` schreibt sie nach `assets/raw/<id>/static.glb`, die Spieldatei entsteht erst mit `rig` und `clips`. Clips teilen sich alle Figuren über ein Skelett; ein neuer Clip ist ein Eintrag in `assets/pipeline/animation.json`, danach `animate` und `clips`. Spec: `docs/specs/animation.md`. (Test: "rigged figures stand on the ground…", Rust-Test `every_figure_model_is_rigged_with_the_clip_skeleton`)
- Stilblock und Assetliste (Keith, 10.12.2026): Der Stilteil in `assets/pipeline/style.json` ist auf die Referenzbilder umgestellt (harte Kanten, eine Farbe je Fläche, dunkles Glas). Was Tripo liefert und was der Code baut, die Chargen und die Löschliste stehen in https://claude.ai/artifact/Wm19zut1ykDXG8JXCwDJ7r. Zeigt ein Referenzblatt das Objekt freigestellt, geht der Ausschnitt als Bild an Tripo (`tripo_image_to_model`); der Schatten des Blatts kommt dabei als Bodenplatte mit und muss weg. Von der Stadt genutzte Meshy-Modelle löscht man erst, wenn ihr Ersatz in main ist. (nur Absprache)
- Figuren aus Tripo (Vorlagen `chr_pop_*`, Feld `rig_source: "tripo"`) riggt Tripo selbst mit Mixamo-Knochennamen. `tripo-rig` lässt `tools/asset-pipeline/blender/tripo_rig_fit.py` laufen (Blick nach +Z, Finger in die Hand gefaltet, Höhe aller Rigs, Dreiecksbudget), rastet die Textur auf die Palette und schreibt assets/raw/<id>/rig/rigged.glb; `clips <ids>` baut daraus die Spieldatei. `clips` immer mit den gewünschten ids aufrufen und die neuen `lift_m`-Werte in `assets/anim/chr/clips.json` ergänzen, ohne die übrigen Figuren neu zu schreiben. Figuren mit Gegenstand in den Händen oder mit Stoff, der am Arm anliegt (Kleid, Parka), verziehen sich in den Clips: für die Vorlage Arme frei vom Körper und leere Hände wählen. (Test: `every_figure_model_is_rigged_with_the_clip_skeleton`; Blender-Lauf nur Absprache) Farben je Figur richtet `palette_remap` in der Vorlage; mit `firm_colors` (Personal: `firm_primary` auf `coral`) wandern die Flächen dieser Farbe in ein Material ohne Textur, das das Spiel einfärbt. (Test: "figures with firm colours carry a material…")
