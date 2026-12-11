# Animation

Animation zeigt, was die Simulation tut, und entscheidet nichts selbst. Sie wird über Events ausgelöst und zwischen zwei Simulationsticks flüssig interpoliert. Zuständig: Thread "Animation".

## Grundsatz

- Die Simulation läuft in festen Ticks, die Darstellung mit 60 Bildern pro Sekunde und interpoliert Positionen dazwischen.
- Alle Animationen sind kurz, weich und leicht verspielt: sanftes Abbremsen, kleine Überzeichnung beim Ankommen, nie hektisch.
- Was nicht sichtbar ist, wird nicht animiert.

## Figuren

- Alle menschlichen Figuren teilen ein gemeinsames Skelett. Damit läuft jede Animation auf jeder Figur.
- Pflichtset: `idle`, `walk`, `walk_carry_box`, `run`, `hand_over`, `sort_at_station`, `scan_parcel`, `sit_drive`, `talk`, `cheer`, `protest` (Streik).
- Zusätzlich für den Einwohner-Verkehr: `wait_at_stop`, `board_bus`, `enter_car`.
- Figuren sind leicht überzeichnet; Bewegungen dazu passend etwas übertrieben und gut lesbar aus der Schrägansicht.

### Umsetzung (Keith, 08.12.2026)

- **Rig:** Meshy riggt jede Figur (`pp-assets rig`, Skelettvorlage Mixamo, 5 Credits je Figur). Die Spieldatei `assets/models/chr/<id>_v01.glb` ist die geriggte Figur ohne Clips; die ungeriggte Fassung bleibt in `assets/raw/<id>/static.glb` als Eingang des Riggings.
- **Clips:** Bibliotheks-Animationen von Meshy werden einmal auf die Referenzfigur gelegt (`pp-assets animate`, 3 Credits je Clip) und als eine gemeinsame Datei `assets/anim/chr/clips.glb` für alle Figuren gespeichert (`pp-assets clips`). Plan mit Aktions-IDs: `assets/pipeline/animation.json`. Übertragen werden nur Drehungen und die Hüfthöhe; Knochenlängen bleiben die der Figur.
- **Ruhelage angleichen:** Meshy richtet die Knochen je Figur etwas anders aus. Die Pipeline gibt jeder Figur die Knochenausrichtung der Referenz (Gelenkorte und Mesh bleiben gleich), sonst würden Figuren mit geneigter Hüfte gestreckt.
- **Größe:** Meshy riggt in einer Höhe; das Armature wird auf die Zielgröße der Figur skaliert (Kinder 1,25 m). Wie weit eine Figur angehoben wird, damit die Füße auf dem Boden stehen, misst die Pipeline (`lift_m` in `assets/anim/chr/clips.json`).
- **Abspielen:** Die Darstellung setzt je Figur nur Clip und Zeitpunkt (`Motion` in `crates/client/src/world/anim.rs`). Gehclips laufen nach der gegangenen Strecke (`speed_m_s`, gemessen am Standfuß), damit die Füße nicht rutschen und Screenshots gleich bleiben. Clipwechsel blenden über `crossfade_s`.
- **Clips heute:** `idle`, `walk`, `wait` (Warten an Ampel und Haltestelle), `door_open`, `walk_carry_bag`, `walk_carry_box`, `sit`, `talk`, `sit_down`, `stand_up`, dazu aus vorhandenen Clips abgeleitet `hold_box` (Stehen mit Paket) und `hold_letter` (Brief in der rechten Hand). Fehlende Clips (Bus einsteigen) kommen nach demselben Weg dazu; ins Auto steigt die Figur mit `sit_down` und `stand_up`.
- **Detailstufen:** siehe Animations-LOD. Posen rechnet eine versteckte Figur des Modells im Spiel aus dem Clip vor (`PoseBank` in `crates/client/src/world/anim.rs`), Screenshots warten, bis alle angefragten Posen fertig sind. Eine Figur behält ihre bisherige Stufe, bis die neue sichtbar ist.
- **Prüfung:** `pp-assets animsheet` zeichnet Figuren × Clips aufs Kontaktblatt; der Pipeline-Test prüft je Figur Bodenkontakt und Größe in den stehenden Clips. Galerie im Spiel: `pp-client --view figures`, Lasttest `--view figures --crowd 2000`.

## Fahrzeuge und Anlagen

- Fahrzeuge werden ohne Skelett über benannte Knoten bewegt: Räder drehen nach Geschwindigkeit, Federung wippt leicht, Türen öffnen beim Stopp, Propeller drehen, Kranarme schwenken.
- **Autotüren (08.12.2026):** Die Pipeline schneidet die Fahrertür aus jedem Automodell in einen eigenen Knoten `door_fl` mit Drehpunkt am Scharnier und schließt die Öffnung dahinter mit einer dunklen Innenfläche (`pp-assets doors`, Plan `assets/pipeline/doors.json` mit Seite und Öffnungswinkel 65°). Die Fahrerseite ist links in Fahrtrichtung (Rechtsverkehr). Im Spiel trägt das Auto `CarDoor { open }` (0 zu, 1 offen); `crates/client/src/world/doors.rs` dreht die Türteile danach.
- **Haustüren (08.12.2026):** Code-Häuser, die Gebäude der Simulation sind, bekommen ihr Türblatt an `socket_door` als eigenes Teil (`crates/client/src/world/house_doors.rs`, Tür 0 in `citizen.walk`); Körper und übrige Türen bleiben im zusammengeführten Mesh des Chunks. Beim Aus- und Eintreten (`exit`, `enter` mit Gebäude und Tür) schwingt das Blatt nach `anim::door_open` nach innen. Meshy-Häuser und Hinterhäuser haben noch keine beweglichen Türen. `world.stats` zeigt `house_doors` mit Blättern und offenen Türen.
- **Wege der Einwohner:** Je Abschnitt von `citizen.walk` (`docs/specs/fussgaenger.md`) wählt `anim::leg_motion` den Clip: `exit`/`enter` Tür öffnen, `board` Hinsetzen, `alight` Aufstehen, `wait` Warten, `drive` Sitzen, sonst Gehen (mit Tasche, wenn die Figur eine trägt). Tür- und Einsteigeclips werden über die ganze Dauer des Abschnitts gestreckt. `anim::door_open` sagt, wie weit Haus- oder Autotür dabei offen steht: im ersten Viertel auf, im letzten zu.
- Schiffe und Flugzeuge folgen ihren Routen auf der Kugel mit Kurvenneigung.
- Förderbänder: Bandoberfläche über verschobene Textur, Pakete als Instanzen entlang der Bandabschnitte.
- Pakete: kleiner Hüpfer beim Ablegen, kurzes Aufleuchten bei Zustellung, Wackeln bei Beschädigung.
- Einwohner-Verkehr: Fußgänger, Stadtbusse mit Ein- und Aussteigen an Haltestellen und Privatautos sind sichtbar. Wer Bus oder Auto fährt, ist als Figur im Fahrzeug nur in der Nähe zu sehen.
- Baustellen: Kräne schwenken, Bauarbeiter-Figuren arbeiten, Zustände wechseln mit kurzem Staub- und Aufbaueffekt. Verfall und Instandsetzung wechseln die Zustände ebenfalls sichtbar, Instandsetzung mit Gerüst.

## Animations-LOD

| Kameraabstand | Figuren | Fahrzeuge |
| --- | --- | --- |
| bis 80 m | volles Skelett, Schatten bis 40 m | alle Knoten bewegt |
| 80 bis 300 m | vorberechnete Posen ohne Skelett und Schatten, wechseln mit dem Clip | nur Räder |
| 300 m bis Stadtübersicht | vorberechnete Pose, steht still | starr |
| Globus | keine Figuren | Symbole für Schiffe und Flugzeuge |

Ziel: 2.000 sichtbare Figuren und 500 sichtbare Fahrzeuge bei 60 Bildern pro Sekunde auf einem mittleren Rechner.

**Entscheidung (08.12.2026), statt „Skelett mit halber Rate“:** Gemessen ist eine Figur mit Skelett für die Grafikkarte teuer, egal wie oft ihr Clip weiterläuft: 2.000 Figuren mit Skelett und Schatten liefen mit 10 Bildern pro Sekunde, und die halbe Rate spart nur Rechenzeit, die nicht der Engpass ist. Ab 80 m zeigt eine Figur deshalb Posen, die das Spiel einmal je Figurmodell, Clip und Bild aus denselben Clips vorberechnet (Anzahl je Clip: `pose_frames` in `assets/pipeline/animation.json`, Gehen 4, Stehen 1). Grenzen und Schattenweite stehen dort unter `lod`; ein Rand von 5 m verhindert Hin- und Herspringen. Messung: `docs/berichte/figuren-lasttest.md`.

## Oberfläche

UI-Bewegungen nutzen nur die Bewegungs-Tokens aus dem UI-Designsystem (120 und 220 ms). Panels gleiten, Toasts fallen sanft ein, Zahlenänderungen zählen kurz hoch.

## Abnahme

- Animations-Galerie im Entwicklermodus: jede Figur mit jeder Animation, als Screenshot-Test.
- Lasttest mit 2.000 Figuren meldet Bildrate über `perf.stats`.
