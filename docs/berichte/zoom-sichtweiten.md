# Messung: Sichtweiten je Objektklasse (Zoom Schritt 2)

10.12.2026, M1 Pro, Release-Build von `pp-client`, Startstadt mit 20.000 Einwohnern, Fenster in Standardgröße. Gemessen über `perf.stats` je sechs Sekunden nach `camera.set preset=city_low distance_m=…`. „Vorher“ ist derselbe Stand mit leerer Liste `view_models` (kein Modell hat eine Klasse), „nachher“ mit den Sichtweiten aus `crates/client/world-style.ron`.

| Abstand | Bildzeit vorher | Bildzeit nachher | Speicher vorher | Speicher nachher |
| --- | --- | --- | --- | --- |
| 60 m | 42,5 ms | 44,8 ms | 1.506 MB | 1.530 MB |
| 300 m | 43,2 ms | 44,9 ms | 1.508 MB | 1.534 MB |
| 1 km | 43,6 ms | 46,2 ms | 1.514 MB | 1.537 MB |
| 2,5 km | 41,2 ms | 40,4 ms | 1.517 MB | 1.549 MB |
| 8 km | 44,8 ms | 38,3 ms | 1.511 MB | 1.536 MB |
| 100 km | 48,3 ms | 31,6 ms | 1.515 MB | 1.538 MB |

## Befund

- Ab 2,5 km sinkt die Bildzeit, bei 100 km um ein Drittel: Bäume, Autos und Kleinteile werden dort nicht mehr gezeichnet.
- Nah an der Stadt kostet die Prüfung der rund 28.000 markierten Netze 1,5 bis 2,5 ms je Bild; das liegt nahe an der Streuung der Messung, ist aber kein Gewinn. Abhilfe mit dem nächsten Schritt: Streuobjekte je Kachel zusammenfassen, dann wird je Kachel statt je Netz geprüft.
- Der Speicher steigt um etwa 25 MB (zwei Komponenten je Netz).
- Das Budget der Spec (60 Bilder je Sekunde, 16,7 ms) verfehlt die Stadtansicht schon vorher deutlich: rund 43 ms in jedem Abstand, auch aus 100 km, wo kaum etwas gezeichnet wird. Die Zeit hängt also nicht an den hier geregelten Objekten. Was sie kostet, ist noch nicht untersucht (Kandidaten: die 16.500 Netze der Autos, die Figuren, die Schatten, die Simulation im selben Prozess).

## Zählung im Spiel (`view.lod`)

Gezeichnete von allen markierten Netzen, Debug-Build, gleiche Stadt:

| Abstand | Bäume | Büsche, Felsen | Kleinteile | Straßenmöbel | Autos |
| --- | --- | --- | --- | --- | --- |
| 100 m | 518 von 2.544 | 1.009 von 5.381 | 612 von 2.823 | 169 von 656 | 7.045 von 16.525 |
| 500 m | 1.425 | 3.956 | 0 | 345 | 15.571 |
| 1 km | 2.029 | 3.707 | 0 | 0 | 16.497 |
| 4 km | 2.544 | 0 | 0 | 0 | 0 |
| 20 km | 2.544 | 0 | 0 | 0 | 0 |

Bäume bleiben bis 40 km, weil ihre zusammengefassten Fassungen noch fehlen; in 100 m zählen nur die Netze im Bild.

## Nachtrag: Wellen des Meers (10.12.2026)

`world.stats` meldete `sea.wave_update_ms` 27: Die Wellenfelder des Meers wurden in jedem Bild neu berechnet, auch in einer Stadt ohne Meer und bei weit herausgezoomter Kamera. Jetzt rechnet `sea::animate` nur, wenn das geladene Gebiet Meer hat und das Meeresgitter gezeigt wird.

| Abstand | Bildzeit vorher | mit Sichtweiten | dazu ohne Wellen |
| --- | --- | --- | --- |
| 60 m | 42,5 ms | 44,8 ms | 43,4 ms |
| 300 m | 43,2 ms | 44,9 ms | 45,2 ms |
| 1 km | 43,6 ms | 46,2 ms | 43,0 ms |
| 2,5 km | 41,2 ms | 40,4 ms | 38,0 ms |
| 8 km | 44,8 ms | 38,3 ms | 32,3 ms |
| 100 km | 48,3 ms | 31,6 ms | 25,6 ms |

Der Arbeitsspeicher sinkt dabei von rund 1.535 auf 1.320 MB.

Nah an der Stadt bleibt es bei rund 43 ms. Eine Stichprobe des Prozesses (`sample`, 5 s bei 300 m) zeigt: Die Fäden warten überwiegend; der Render-Faden steht ein knappes Viertel der Zeit in `nextDrawable` (Warten auf das nächste Bild des Bildschirms), die Systeme der Hauptwelt brauchen rund ein Drittel. Die leere Galerie läuft im selben Aufbau mit 66 Bildern je Sekunde, ein kleines Fenster (640 mal 360) bringt die Stadt nur von 43 auf 35 ms: Es liegt also weder an der Füllrate noch am Messaufbau allein. Offen bleibt, welche Systeme die Zeit kosten; dafür braucht es einen Lauf mit einem Profiler je System (Tracy über das Bevy-Feature `trace_tracy`).

## Nachtrag: Zeit je System (10.12.2026)

Aufzeichnung mit dem Bevy-Feature `trace_chrome` (`cargo build --release -p client --features bevy/trace_chrome`, Umgebungsvariable `TRACE_CHROME` für die Datei), 124 Bilder bei 300 m Abstand, 47,9 ms je Bild. Vorbehalt für alle Zahlen dieses Berichts: Während der Messungen bauten andere Threads auf demselben Rechner (Last 44 bis 56 auf 10 Kernen), die absoluten Zeiten sind deshalb zu hoch und schwanken von Lauf zu Lauf um mehrere Millisekunden. Die Verhältnisse stimmen.

| Wo | ms je Bild | Was |
| --- | --- | --- |
| Render-Faden, `prepare_windows` | 25,1 | Warten auf das nächste Bild des Bildschirms (`nextDrawable`), keine Arbeit |
| Render-Faden, übrige Arbeit | etwa 20 | davon `render_system` 6,2, Befehle abschicken 4,5, Puffer für Instanzen und Schatten 3,9 |
| Hauptwelt gesamt | 21,4 | läuft parallel zum Render-Faden |
| davon Sichtbarkeit | 5,2 | `check_visibility` über 38.000 Entities |
| davon Schatten-Sichtbarkeit | 3,4 | `check_dir_light_mesh_visibility` |
| davon `planet_tiles::update` | 2,2 | wählte in jedem Bild zweimal die Kacheln neu; ruht jetzt bei stehender Kamera |
| davon `parked::follow` | 2,1 im Mittel | liest alle paar Sekunden alle Autos und Stellplätze in einem Bild: ein Ruck von rund 250 ms (`frame_ms_max`) |
| davon `agents::move_walkers` | 1,0 | |
| davon `anim::pose_figures`, `house_doors::open_house_doors` | je 0,5 | |

Was daraus folgt, in der Reihenfolge des Nutzens:

1. Entities senken. 16.500 der 38.000 Entities sind Einzelteile von rund 1.300 Autos (etwa 13 Netze je Auto). Ein Auto als ein Netz (Räder und Türen nur nah als eigene Teile) spart den größten Teil der Sichtbarkeitsprüfung und der Instanzpuffer.
2. `parked::follow` auf mehrere Bilder verteilen oder nur Änderungen lesen, damit der Ruck verschwindet.
3. Messung auf dem ruhenden Rechner wiederholen; erst dann lässt sich sagen, wie weit die Stadt vom Budget 16,7 ms entfernt ist.
