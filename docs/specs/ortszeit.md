# Ortszeit und wandernde Sonne

Stand 09.12.2026, Vorgabe von Keith vom 07.12.2026. Zuständig ist das Fundament (`crates/sim/src/localtime.rs`). Die Darstellung der Sonne übernehmen der Welt- und der Weltkugel-Thread. Grundlage ist der Punkt „Die Sonne wandert“ im Design-Dokument.

## Modell

- **Drehung:** Der Planet dreht sich einmal pro Spieltag um seine z-Achse, von West nach Ost. Längengrad 0 liegt bei +x, 90° bei +y.
- **Sonne:** Sie steht über dem Äquator und wandert 15° pro Stunde nach Westen. Jahreszeiten gibt es vorerst nicht.
- **Weltzeit:** die Zeit der Zeitzone, in der die erste Stadt des Spiels liegt, damit Spiele mit einer Stadt wie bisher laufen. „Nullmeridian“ meint hier die Mitte dieser Zone.
  - Um 12:00 Weltzeit steht die Sonne über dem Nullmeridian.
  - Die Spielticks zählen in Weltzeit (`Clock`). Der Spieltag der Buchhaltung beginnt um `day_start_hour` Weltzeit: Tageskosten, Gebühren, Wetterwechsel, Tagesstatistik.
- **Ortszeit:** Jede Stadt hat einen festen Abstand zur Weltzeit. Die Zeitzonen sind die 24 Streifen zwischen den Meridianen des Baurasters (`PlanetGrid::time_zone`, seit 09.12.2026); eine Stadt hat die Zeit der Zone, in der ihr Ursprung liegt, gerundet auf `time_zone_step_minutes` in `balance/time.ron` (60 = volle Stunden).
  - Der Abstand liegt zwischen −12 und +12 Stunden. Positiv heißt: Die Stadt ist voraus, also östlich.
  - Er folgt aus dem Planeten und wird nie gespeichert.
- **Tage und Wochentage gelten je Stadt lokal.** Tag 0 einer Stadt beginnt an ihrer Mitternacht.
  - Liegt eine Stadt hinter der Weltzeit, zählt der Abend vor Spielbeginn noch zu Tag 0.
  - Liegt sie voraus, ist Tag 0 bei Spielbeginn schon angebrochen. Termine, die dann schon vorbei sind, beginnen im ersten Tick.

## Was nach Ortszeit läuft

| System | Stand |
| --- | --- |
| Tagesplan der Einwohner (Arbeitsbeginn, Einkauf, Planung des nächsten Tags), Arbeitstage | gebaut (Test `citizens_keep_the_local_time_of_their_city`) |
| Öffnungszeiten von Läden, Filialen, Packstationen und Behörden | mit den Standorten |
| Zustellfenster: Einwohner sind tagsüber bei der Arbeit, abends zu Hause | mit Routen und Zustellung |
| Betriebszeiten und Schichten der Standorte (Spieler stellt z. B. 18 bis 6 Uhr ein), Nachtzuschlag ab 22 Uhr Ortszeit | mit Personal |
| Lärm nachts (Depots, Nachtverkehr, Flughäfen) | mit Stadtwachstum |
| Fahrpläne von Linien-LKW, Zügen und Flügen: Abfahrt in Ortszeit des Abgangsorts, Ankunft in Ortszeit des Ziels | mit Fernverkehr |

Die Sortierschichten in der Nacht sind kein Sondercode. Sie entstehen von selbst:
- Ein Sortierzentrum mit Betriebszeit am Abend und in der Nacht sortiert, was tagsüber gesammelt wurde.
- Linien-LKW fahren über Nacht.
- Die Zustellwagen laden morgens.
- In Städten mit anderer Zeitzone liegen diese Phasen versetzt.

Die Automatik der Disponenten plant Abfahrten mit dem Zeitunterschied. Ein Flug nach Osten kommt in Ortszeit später an, als er dauert.

## Abfragen

- **`world.summary`:**
  - Weltzeit (`day`, `weekday`, `hour`, `minute`)
  - `sun_longitude_deg`: Längengrad unter der Mittagssonne, relativ zum Nullmeridian
  - `sun_dir`: Richtung zur Sonne im Planetenrahmen als Einheitsvektor in Millionsteln, für Licht und Tag-Nacht-Grenze
- **`city.list` je Stadt:**
  - `utc_offset_minutes`
  - `local` (`day`, `weekday`, `hour`, `minute`)
  - `local_minute`

## HUD-Uhr

- Die Uhr zeigt groß die Ortszeit der Stadt, die der Spieler gerade ansieht, oder der Stadt unter der Kameramitte.
- Dazu gehören der Stadtname, der Abstand zur Weltzeit (etwa „UTC+3“) und eine Sonne oder ein Mond.
- Klein darunter steht die Weltzeit. Wochentag und Datum gelten lokal, deshalb kann es neben der Weltzeit ein anderer Tag sein.
- In der Globusansicht zeigt die Uhr nur die Weltzeit, und die Tag-Nacht-Grenze ist sichtbar.
- Tempo und Pause wirken auf die Weltzeit, für alle Städte gleich.

## Leistung

- Je Stadt ein fester Abstand in Ticks. Ein Termin kostet eine Addition, sonst fällt kein Aufwand je Tick an.
- Die Tagesplanung der Einwohner verteilt sich auf die Mitternacht ihrer Stadt statt auf einen einzigen Tick. Das senkt die Spitze zum Tagesbeginn bei Welten mit mehreren Zeitzonen.

## Offene Punkte

- Jahreszeiten mit wandernder Sonnenhöhe (Deklination) bleiben vorerst aus. Bei Bedarf bekommt `sun_dir` dann eine z-Komponente.
- Zeitzonen je Staat statt je Stadt sind möglich, wenn ein Staat einheitlich ticken soll. Das ist eine Frage an Keith, bevor es Fahrpläne gibt.

## Abnahme

- Jeder Einwohner kommt ab dem zweiten Ortstag zwischen frühestem und spätestem Arbeitsbeginn nach Ortszeit seiner Stadt an der Arbeit an, auch in Städten mit anderem Abstand (Test `citizens_keep_the_local_time_of_their_city`).
- Die Abstände sind volle Stunden zwischen −12 und +12. Die erste Stadt hat 0.
- Gleicher Startwert gibt die gleichen Abstände und den gleichen Spielverlauf (Prüfsumme).
