# Fußgänger, Ampeln, Ein- und Aussteigen, Straßenzeit

Stand 08.12.2026, Vorgaben von Keith vom 08.12.2026:
- Die Einwohner laufen auf dem Bürgersteig, nutzen Zebrastreifen und warten an Ampeln.
- Sie steigen sichtbar in ihre Autos ein und aus: vom Haus zum Auto, einsteigen, am Ziel aussteigen und zum Gebäude gehen.
- Bewegungen in der Stadt laufen langsamer als die Uhr (Weg 1), damit Autos bei Normaltempo nicht rasen.

Zuständig ist das Fundament (`engine/townkit/src/walkways.rs`, `engine/townkit/src/pedestrians.rs`, Ampeln in `engine/townkit/src/roads.rs`). Die Darstellung spielt die Wege nach den Abfragen unten ab und entscheidet selbst nichts. Werte stehen in `balance/traffic.ron`.

## Straßenzeit

- Bei Normaltempo vergehen 120 Spielsekunden je echter Sekunde (12 Ticks zu 10 s).
- Alle Bewegungen und Abläufe auf der Straße zählen in Straßenzeit: `street_slowdown` (zunächst 30) mal länger auf der Spieluhr. Das gilt für Fahren, Gehen, Ampelphasen, Nachlaufzeit, Türen, Ein- und Aussteigen.
- Bei 30 bewegen sich Autos und Fußgänger sichtbar in vierfacher Echtgeschwindigkeit. 1 km Stadtfahrt mit 40 km/h dauert dann 45 Spielminuten, 300 m zu Fuß 1,8 Spielstunden.
- Eine Spur trägt je Spielstunde nur 1/Faktor so viele Autos wie in Echtzeit. Bei 60 staute sich der Berufsverkehr der Testwelt bis zu 9 Stunden, deshalb vorerst 30. Den endgültigen Faktor wählt Keith.
- Einwohner brechen zur Arbeit um die geschätzte Wegzeit früher auf (Entfernung, Tempo, Straßenzeit, Türen und Einsteigen).
- Kein Weg dauert länger als einen halben Tag; ein solcher Weg nimmt die einfache Reisezeit ohne Plan.
- `car.trip` meldet `speed_kmh` auf der Spieluhr (Straßentempo geteilt durch den Faktor) und `street_kmh` als sichtbares Tempo, dazu `slowdown`.

## Gehwegnetz

Abgeleitet aus dem Spurnetz, nie gespeichert. Es folgt den Gehwegen, wie der Client sie zeichnet.

- **Gehweg:** Jeder Weg hat auf beiden Seiten einen Gehweg. Die Gehlinie liegt in der Mitte des gezeichneten Gehwegs: (halbe Fahrbahn + halbe Straßenbreite) / 2 von der Mittellinie. Die Breiten sind die gestauchten, wie gezeichnet (auf schmalen Straßen gut 1 m).
- **Querung:** An Kreuzungen mit drei oder mehr Armen quert man jeden Arm, 2 m hinter dem Rand der Kreuzungsfläche (`crossing_dm`). Auf Straßen und Hauptstraßen ist es ein Zebrastreifen, auf Wohnwegen eine Querung ohne Markierung. Anderswo wird nicht gequert.
- **Haltelinie:** Dort enden die Spuren der Autos, 4 m hinter dem Rand der Kreuzungsfläche (`stop_line_dm`). Damit liegt jede Querung innerhalb der Kreuzung, die ein Auto durchfährt.
- **Enge Kehren:** Wo ein Weg enger dreht, als der Gehweg Platz hat (Haarnadel, kurzer Haken am Ende), lässt die Gehlinie die Punkte aus, die über die Fahrbahn zurückfalten, und schneidet die Kehre. Solche Gehwege heißen `squeezed` (in `city.sidewalks`); dort prüft `walk.safe` das Band nicht. Höchstens jeder zwanzigste Gehweg darf so sein (Test).
- **Ecke:** Die Gehwege benachbarter Arme sind um die Kreuzungsfläche verbunden (Bézierkurve). An Sackgassen läuft der Gehweg um den Wendekreis.
- **Grundstück:** Jedes Grundstück an einer gebauten Straße trifft den Gehweg auf seiner Straßenseite. Die Haustür liegt mitten an der Straßenseite des Hauses.
- **Wegsuche:** A* über das Gehwegnetz nach Länge.

## Ampeln

- Ampeln stehen an Kreuzungen mit drei oder mehr Armen, an denen eine Hauptstraße beteiligt ist, wie im Client.
- Phasen: Grün für jeden Arm nacheinander (`signal_car_green_ms`, gegen den Uhrzeigersinn ab Osten), dann Grün für alle Fußgänger (`signal_walk_green_ms`). Jede Kreuzung hat einen eigenen Versatz.
- Phase zur Zeit t: (t + Versatz) mod Umlauf. Arm k hat Grün ab k · Autogrün, Fußgänger ab Armzahl · Autogrün.
- Autos fahren nur bei Grün ihres Arms in die Kreuzung und räumen sie vor Ende der Phase. Sonst warten sie an der Haltelinie.
- Fußgänger queren nur im Fußgängergrün, sonst warten sie an der Bordsteinkante.

## Querung ohne Ampel

- Fußgänger queren in einer Lücke: Ihr Zeitfenster überschneidet sich mit keinem Zeitfenster eines Autos in dieser Kreuzung.
- Autos, die später planen, fahren nicht in die Kreuzung, solange dort jemand quert.
- Fußgänger behindern sich gegenseitig nicht.
- Wer zuerst plant, hat Vorrang. Den Vorrang am Zebrastreifen bildet das noch nicht ab.

## Wege der Einwohner

Ein Weg wird bei Abfahrt ganz geplant, als Folge von Abschnitten mit Beginn und Ende in Spiel-ms (`State::walks`, gespeichert ab Spielstand 11):

| Abschnitt | Bedeutung |
| --- | --- |
| `exit` | aus der Tür treten (Gebäude, Tür 0), `door_ms` |
| `path` | gerade zwischen Tür, Gehweg und Auto |
| `walk` | auf einem Gehweg oder einer Ecke |
| `wait` | an der Bordsteinkante warten, mit Haltepunkt, Kreuzung und ob Ampel |
| `cross` | queren, mit Kreuzung und ob Zebrastreifen |
| `board` | auf der Fahrerseite einsteigen, `board_ms` |
| `drive` | fahren, genau die Fahrt aus `car.trip` |
| `alight` | aussteigen, `alight_ms` |
| `enter` | ins Gebäude treten, `door_ms` |

- **Zu Fuß:** exit, path zum Gehweg, walk/wait/cross, path zur Tür, enter.
- **Mit dem Auto:** exit, path zum Auto, board, drive, alight, path zur Tür, enter. Das Auto steht auf seinem Stellplatz (`docs/specs/parken.md`), ohne Stellplatz an der Grundstücksfront.
- **Tragetasche:** `bag` ist gesetzt auf dem Weg vom Laden.
- **Bus:** Es gibt noch keine Busse. Busfahrer reisen weiter mit der einfachen Reisezeit.

## Abfragen

- `citizen.walk {citizen}`: der geplante Weg mit allen Abschnitten, Wegpunkten in dm und `slowdown`.
- `city.walkers {city}`: jeder Einwohner, der gerade unterwegs ist, mit Position, Richtung, Tätigkeit und Tasche.
- `junction.signals {city}`: jede Ampelkreuzung mit Umlauf, Versatz, Phasen, Armen mit Haltelinien und dem Zustand jetzt.
- `city.sidewalks {city}`: Gehwege, Ecken und Querungen mit Wegpunkten, Zebra und Ampel, dazu die Grundstücksfronten mit Tür.

## Selbstprüfungen und Tests

- **E-SIM-0009 `walk.safe`:** Jeder Fußgänger auf einem Gehweg liegt im Gehwegband (0,5 m Spielraum, weil die Gehlinie am Ende eines Wegs mit kurzem Haken die Biegung schneidet). Jede Querung liegt im Fußgängergrün oder frei von Autos in der Kreuzung.
- **E-SIM-0010 `traffic.red_light`:** Jedes Auto fährt an Ampeln nur bei Grün seines Arms ein.
- **Tests in `crates/sim/tests/pedestrians.rs`:**
  - Gehwege liegen auf beiden Seiten im Gehwegband.
  - Querungen gibt es nur an Kreuzungen mit drei oder mehr Armen.
  - Wege zwischen fast allen Grundstücken werden gefunden.
  - Fußgänger queren sicher.
  - Fahrer steigen ein und aus.
  - Autos fahren nur bei Grün.
  - Die Abfragen liefern Daten.
  - Laden und Speichern ändert nichts.
- **Wächter `traffic_lanes_match_the_drawn_streets`:** Querung und Haltelinie liegen wie im Client.
