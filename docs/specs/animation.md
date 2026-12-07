# Animation

Animation zeigt, was die Simulation tut, und entscheidet nichts selbst. Sie wird über Events ausgelöst und zwischen zwei Simulationsticks flüssig interpoliert. Zuständig: Thread "Animation".

## Grundsatz

- Die Simulation läuft in festen Ticks, die Darstellung mit 60 Bildern pro Sekunde und interpoliert Positionen dazwischen.
- Alle Animationen sind kurz, weich und leicht verspielt: sanftes Abbremsen, kleine Überzeichnung beim Ankommen, nie hektisch.
- Was nicht sichtbar ist, wird nicht animiert.

## Figuren

- Alle menschlichen Figuren teilen ein gemeinsames Skelett. Damit läuft jede Animation auf jeder Figur.
- Rig kommt aus dem Meshy-Rigging (humanoid), Animationen aus der Meshy-Animationsbibliothek oder Text to Motion, danach Nachbearbeitung auf das gemeinsame Skelett.
- Pflichtset: `idle`, `walk`, `walk_carry_box`, `run`, `hand_over`, `sort_at_station`, `scan_parcel`, `sit_drive`, `talk`, `cheer`, `protest` (Streik).
- Zusätzlich für den Einwohner-Verkehr: `wait_at_stop`, `board_bus`, `enter_car`.
- Figuren sind leicht überzeichnet; Bewegungen dazu passend etwas übertrieben und gut lesbar aus der Schrägansicht.

## Fahrzeuge und Anlagen

- Fahrzeuge werden ohne Skelett über benannte Knoten bewegt: Räder drehen nach Geschwindigkeit, Federung wippt leicht, Türen öffnen beim Stopp, Propeller drehen, Kranarme schwenken.
- Schiffe und Flugzeuge folgen ihren Routen auf der Kugel mit Kurvenneigung.
- Förderbänder: Bandoberfläche über verschobene Textur, Pakete als Instanzen entlang der Bandabschnitte.
- Pakete: kleiner Hüpfer beim Ablegen, kurzes Aufleuchten bei Zustellung, Wackeln bei Beschädigung.
- Einwohner-Verkehr: Fußgänger, Stadtbusse mit Ein- und Aussteigen an Haltestellen und Privatautos sind sichtbar. Wer Bus oder Auto fährt, ist als Figur im Fahrzeug nur in der Nähe zu sehen.
- Baustellen: Kräne schwenken, Bauarbeiter-Figuren arbeiten, Zustände wechseln mit kurzem Staub- und Aufbaueffekt. Verfall und Instandsetzung wechseln die Zustände ebenfalls sichtbar, Instandsetzung mit Gerüst.

## Animations-LOD

| Kameraabstand | Figuren | Fahrzeuge |
| --- | --- | --- |
| bis 80 m | volles Skelett | alle Knoten bewegt |
| 80 bis 300 m | Skelett mit halber Rate | nur Räder |
| 300 m bis Stadtübersicht | einfache Instanzen ohne Skelett | starr |
| Globus | keine Figuren | Symbole für Schiffe und Flugzeuge |

Ziel: 2.000 sichtbare Figuren und 500 sichtbare Fahrzeuge bei 60 Bildern pro Sekunde auf einem mittleren Rechner.

## Oberfläche

UI-Bewegungen nutzen nur die Bewegungs-Tokens aus dem UI-Designsystem (120 und 220 ms). Panels gleiten, Toasts fallen sanft ein, Zahlenänderungen zählen kurz hoch.

## Abnahme

- Animations-Galerie im Entwicklermodus: jede Figur mit jeder Animation, als Screenshot-Test.
- Lasttest mit 2.000 Figuren meldet Bildrate über `perf.stats`.
