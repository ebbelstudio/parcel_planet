# Abnahmekriterien Spur C: Touren und Zustellung

Stand: 10.12.2026. Grundlage: docs/specs/sendungskette.md (Abschnitte „Die Kette im Überblick“ Stationen 3, 10, 11, 12; „Die Sendung“; „Transporte“ soweit Abholtour und Zustelltour; „Zustellung“; „Geld“ Zeile Erstattung; „Kommandos, Events und Abfragen“; „Daten“; „Verprobung“ Hauptlauf 4 und 11, Störfall 6; Bauabschnitt S3; Parallelplan Zeile C). Dazu docs/specs/strassenverkehr.md, parken.md, fussgaenger.md, fuhrpark.md, testschnittstelle-und-logs.md, kommandos-und-events.md.

## Umfang

Spur C liefert in `crates/sim/src/chain/tour.rs` und `delivery.rs` die Abholtour und die Zustelltour: Zustellbezirke und Tourbau durch den Disponenten, Stoppliste (`route.set`), Beladen in den Laderaum im 0,5-m-Raster, Fahrer als Einwohner mit Schicht, Fahren, Parken und Gehen über die vorhandenen Systeme, Tragen je Gang, die sechs Zustellfälle an der Tür, das Paket auf der Schwelle mit Diebstahl und Regenschaden, die Erstattung und die Änderung der Treue. Die Werte stehen in `balance/delivery.ron`, die Texte in `locales/de/chain_c.ftl` und `locales/en/chain_c.ftl`. Bauabschnitt S3, Abnahme über Hauptlauf 4 und 11 in einer Stadt und Störfall 6.

Nicht dazu gehören: Entstehen und Annahme der Sendung (A, B), Standort, Lager, Schalter, Packstation und Stellen (B), Feinsortierung in Tourfolge, Rollbehälter und Briefkisten als Behälter (E), Linien (G), Panne, Tanken und Wartung (Thread Fahrzeuge nach `fuhrpark.md`), der Fahrplan der Staatspost samt „nicht am Sonntag“ (O), alle Bilder der Zustellung (N), Modelle (M, Q).

## Voraussetzungen

| Von | Was Spur C braucht |
| --- | --- |
| Spur 0 | Typen `ParcelId`, `TourId`, `SiteId`, Zustände und Orte der Sendung in `crates/protocol/src/chain.rs`; Kommando `route.set`; Events `tour.started`, `tour.stop_done`, `tour.ended`, `parcel.collected`, `parcel.delivered`, `parcel.dropped`, `parcel.stolen`, `parcel.damaged`, `parcel.returned`, `loyalty.changed`; Abfragen `tour.info`, `parcel.trace`, `parcel.list`, `citizen.parcels`, `site.info`, `chain.stats`; Ablehnungscodes `route.set.*` (Namen in Abschnitt „Stoppliste“ sind VORSCHLAG, Spur 0 legt sie fest); `MoneyReason` für Erstattung (VORSCHLAG `Refund`); `balance/delivery.ron` mit Schema und Prüfung; Sprachdateien `chain_c.ftl`; Testwelt „eine Stadt“ (VORSCHLAG `content/setups/chain_city.ron`, 300 Einwohner, fester Startwert). |
| Spur A | Datentyp Sendung mit `at`, `trace`, `condition`; Selbstprüfungen „genau ein Ort“ und „keine Sendung ohne Event“. Spur C prüft gegen die Schnittstelle, nicht gegen die Erzeugung. |
| Spur B | Standort mit Lager, Annahmestelle mit Lager (für Abholung und für zurückgehende Wertsendungen), Packstation mit Fächern, Briefkasten mit Inhalt, Stelle „Fahrer“ mit Schicht. Im Spielstand von Hand vorgegeben. |
| Spur E | Kennzeichen „in Tourfolge sortiert“ je Bezirk, Rollbehälter und Briefkiste als Behälter. Im Spielstand als Feld vorgegeben. |
| Vorhanden in main | `engine/townkit` (Spurnetz, Zellenbelegung, Stellplätze, Gehwegnetz, Ampeln), Abfragen `city.route`, `car.trip`, `city.traffic`, `city.parking`, `citizen.walk`, `city.walkers`, `weather.at`, `money.supply`, `firm.finances`, `firm.vehicles`, `firm.ranking`; `content/vehicles/postvan.ron` (`interior_grid`); `content/parcels/tiers/tiers.ron`; `FirmStats` in `crates/sim/src/score.rs`. |

**Spielstand der Spur (VORSCHLAG Name `crates/sim/tests/fixtures/chain_c_filled_site.save`, erzeugt aus der Testwelt „eine Stadt“ mit festem Startwert):** eine Firma F1 mit einem Standort Z (Rolle Zustellung, Ladetor, 2 Stellplätze), 2 Fahrzeuge `postvan_a`, 2 Fahrer mit Schicht, 1 Annahmestelle K (Schalter im Kiosk, Lager mit 12 Sendungen zur Abholung, davon so viele XL, dass nicht alle in einen Laderaum passen), 1 Briefkasten mit 30 Briefen, 1 Betrieb mit Rampe und Vertrag (1 Rollbehälter bereitgestellt, Öffnungszeit bekannt), 1 Packstation. Im Lager von Z liegen 60 Sendungen für einen Bezirk: 20 Briefe, 34 Pakete an Wohnungen (bei mindestens 10 ist der Empfänger zur Tourzeit zu Hause, bei mindestens 10 nicht), 2 Wertsendungen (je eine mit und ohne Empfänger zu Hause), 2 Pakete an den Betrieb mit Rampe, 2 Pakete an die Packstation. Uhrzeit: 05:00 Ortszeit am Tag vor dem ersten Tourstart. Eine zweite Firma F2 mit eigenem Standort und 5 Paketen dient dem Nachweis „für alle Firmen gleich“.

Alle Szenarien laufen über `pp-headless` oder `pp-cli script` mit `game.load`, `cmd.send`, `time.advance`, `query.*`, `events.poll`, `invariants.check`, `errors.list`. Wo unten „Szenario“ steht, ist das gemeint; der Test liegt in `crates/sim/tests/chain_tour.rs` oder `chain_delivery.rs` (VORSCHLAG Dateinamen; Tests der Verprobung über alle Spuren gehören S).

## Kriterien

### Zustellbezirke und Tourbau durch den Disponenten

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| C-01 | Spielstand der Spur. Handlung: `time.advance` bis zum Schluss am Morgen (Wert `tour_cutoff` aus `balance/delivery.ron` oder Vorgabe der Firma). Ergebnis: Für den Bezirk von Z gibt es genau eine Zustelltour für diesen Tag; `tour.info` nennt Fahrzeug, Fahrer, Standort, Bezirk und eine Stoppliste, die jede der 60 Sendungen genau einem Stopp zuordnet. | Szenario, `tour.info`, `parcel.list {site}` | Schnell |
| C-02 | Wie C-01, zusätzlich wird eine Sendung 1 Tick nach dem Schluss ins Lager von Z gelegt (Spielstand-Variante). Ergebnis: Diese Sendung steht nicht in der Tour des Tages, bleibt mit Ort „Lager Z“ in `parcel.list` und steht in der Tour des Folgetags. | Szenario, `tour.info`, `parcel.trace` | Schnell |
| C-03 | Standort mit Adressen in zwei Vierteln und 2 Fahrzeugen. Ergebnis: `site.info` oder `tour.info` (Feld `district`) zeigt mindestens 2 Bezirke; jede Zustelladresse im Gebiet des Standorts gehört zu genau einem Bezirk; kein Bezirk ist leer. | Unit-Test in `tour.rs` über alle Grundstücke der Testwelt | Schnell |
| C-04 | Sendungen eines Stopps: 1 Brief und 2 Pakete an dieselbe Anschrift. Ergebnis: Die Tour hat für diese Anschrift genau einen Stopp mit 3 Sendungen (Briefe und Pakete fahren in derselben Tour, Keith 10.12.2026). Es gibt keine zweite Tour nur für Briefe. | Szenario, `tour.info` | Schnell |
| C-05 | Zwei Läufe mit gleichem Spielstand. Ergebnis: Stoppliste, Reihenfolge und Zuordnung sind Byte für Byte gleich (`tour.info` als JSON verglichen). | Unit-Test | Schnell |
| C-06 | Bezirk ohne Sendungen am Schluss. Ergebnis: Es startet keine Tour, kein `tour.started`, keine Kosten für Kraftstoff; das Fahrzeug bleibt `Ready`. | Szenario, `events.poll`, `firm.finances` | Schnell |

### Stoppliste von Hand (`route.set`)

| ID | Kriterium | Prüfweg | Stufe |
| --- | --- | --- | --- |
| C-07 | Tour aus C-01 vor dem Start. Handlung: `cmd.send route.set` mit derselben Menge Stopps in anderer Reihenfolge. Ergebnis: angenommen, `tour.info` zeigt die neue Reihenfolge, die Tour fährt sie in dieser Reihenfolge (`tour.stop_done` in der gesetzten Folge). | Szenario | Schnell |
| C-08 | Handlung: `route.set` durch eine fremde Firma. Ergebnis: `rejected` mit Code `route.set.not_owner` (VORSCHLAG), Zustand unverändert (Prüfsumme vor und nach gleich). | Szenario | Schnell |
| C-09 | Handlung: `route.set` mit unbekannter Tour, mit unbekanntem Stopp, mit doppeltem Stopp, mit einem Stopp ohne Straßenanschluss (kein Weg nach `city.route`). Ergebnis: je eine Ablehnung mit eigenem Code (VORSCHLAG `route.set.unknown_tour`, `.unknown_stop`, `.duplicate_stop`, `.unreachable_stop`), je mit Text-Schlüssel in DE und EN; kein Absturz, kein Eintrag in `errors.list`. | Szenario | Schnell |
| C-10 | Tour ist bereits unterwegs. Handlung: `route.set` ändert nur noch nicht angefahrene Stopps. Ergebnis: angenommen; ein Versuch, einen erledigten Stopp zu ändern oder zu entfernen, wird mit `route.set.stop_done` (VORSCHLAG) abgelehnt. | Szenario | Schnell |
| C-11 | Handlung: `route.set` entfernt einen Stopp, dessen Sendungen schon geladen sind. Ergebnis: Die Sendungen bleiben im Fahrzeug und kehren am Tourende ins Lager zurück (Trace-Einträge vorhanden); keine Sendung verschwindet (`invariants.check` ohne Fund). | Szenario | Schnell |

### Laderaum

| ID | Kriterium | Prüfweg | Stufe |
| --- | --- | --- | --- |
| C-12 | Fahrzeug `postvan_a` mit `interior_grid` aus `content/vehicles/postvan.ron`. Handlung: Beladen mit mehr Sendungen, als hineinpassen (Maße aus `content/parcels/tiers/tiers.ron`). Ergebnis: Das belegte Volumen in Zellen ist kleiner oder gleich dem Innenraum; jede geladene Sendung hat eine Lage im Raster ohne Überschneidung und innerhalb der Grenzen. | Unit-Test (Packen) mit 3 festen Ladelisten | Schnell |
| C-13 | Wie C-12. Ergebnis: Sendungen, die nicht passen, behalten den Ort „Lager“ und erscheinen in `tour.info` unter „nicht mitgenommen“ (VORSCHLAG Feld `left_behind` mit IDs und Anzahl); geladen + nicht mitgenommen = bereitgestellt. | Szenario | Schnell |
| C-14 | Laderaum genau voll (Ladeliste, die das Raster lückenlos füllt). Ergebnis: alle geladen, `left_behind` = 0. Eine weitere Sendung XS dazu: genau diese bleibt stehen. | Unit-Test | Schnell |
| C-15 | Selbstprüfung „Zahl der Sendungen in einem Fahrzeug übersteigt nie dessen Platz“ ist für Tourfahrzeuge aktiv: Ein Test setzt den Zustand absichtlich falsch, `invariants.check` meldet den Verstoß mit Code. Im normalen Lauf über einen Spieltag kein Fund. | Selbstprüfung, Unit-Test mit verfälschtem Zustand | Schnell |
| C-16 | Briefe reisen in Briefkisten; eine Briefkiste belegt den Platz eines Pakets der Stufe M. Ergebnis: 20 Briefe belegen so viele M-Plätze, wie Briefkisten nötig sind (Fassungsvermögen aus `content/units/`), nicht 0 und nicht 20. | Unit-Test | Schnell |
| C-17 | Zustelltour mit Kennzeichen „in Tourfolge sortiert“ gegen dieselbe Tour ohne. Ergebnis: Die Zeit je Stopp ist ohne Tourfolge um den Wert `search_time_unsorted` aus `balance/delivery.ron` länger; mit Tourfolge ist der Zuschlag 0. | Szenario, `tour.info` (Dauer je Stopp) | Schnell |

### Fahrer und Schicht

| ID | Kriterium | Prüfweg | Stufe |
| --- | --- | --- | --- |
| C-18 | Tour aus C-01. Ergebnis: Der Fahrer ist ein bestimmter Einwohner (`citizen.get` liefert ihn, Arbeitsplatz ist die Stelle am Standort Z); `tour.started` nennt Fahrer, Fahrzeug, Standort und als Ursache den Tourplan. Der Fahrer ist beim Start am Standort seines Fahrzeugs (sein Weg zur Arbeit endet dort vor `tour.started`). | Szenario, `tour.info`, `citizen.get`, `citizen.walk` | Schnell |
| C-19 | Stelle des Fahrers unbesetzt oder Fahrer nicht in Schicht. Ergebnis: Die Tour startet nicht; es gibt ein Event oder einen Hinweis mit Grund `no_driver` (VORSCHLAG); die Sendungen bleiben im Lager; kein Fahrzeug fährt ohne Fahrer (`city.traffic` zeigt es nicht). | Szenario | Schnell |
| C-20 | Schichtende liegt vor dem Ende der Tour (Spielstand-Variante mit verkürzter Schicht). Ergebnis: Der Fahrer kehrt um; `tour.ended` mit Grund `shift_end` (VORSCHLAG) nennt die Zahl der ausgefallenen Stopps; die nicht zugestellten Sendungen sind nach der Rückkehr im Lager von Z und stehen in der Tour des Folgetags; kein Stopp wird nach Schichtende noch begonnen. | Szenario, `tour.info`, `parcel.trace` | Schnell |
| C-21 | Ein Fahrer kann nicht zwei Touren zugleich fahren, ein Fahrzeug nicht in zwei Touren zugleich stehen. Handlung: Spielstand mit 2 Bezirken, 1 Fahrer. Ergebnis: höchstens eine Tour läuft; die zweite startet erst nach `tour.ended` der ersten oder gar nicht, mit Grund. | Szenario | Schnell |
| C-22 | Nach `tour.ended` steht das Fahrzeug auf seinem Stellplatz am Standort (`firm.vehicles` Status `Ready`), der Fahrer ist wieder Einwohner ohne Tour und geht nach Schichtende nach Hause (`citizen.walk`). | Szenario | Schnell |

### Fahren, Parken und Gehen über die vorhandenen Systeme

| ID | Kriterium | Prüfweg | Stufe |
| --- | --- | --- | --- |
| C-23 | Tour unterwegs. Ergebnis: Das Tourfahrzeug erscheint in `city.traffic` auf einer Spur oder Kreuzung; `car.trip` (oder die entsprechende Fahrt in `tour.info`) liefert Stücke mit `in_ms`/`out_ms` ohne Lücke. Die Selbstprüfungen E-SIM-0007 `traffic.on_road`, E-SIM-0008 `traffic.no_overlap` und E-SIM-0010 `traffic.red_light` melden über die ganze Tour keinen Fund. | Szenario, `invariants.check` nach jedem Stopp | Integration |
| C-24 | An jedem Stopp parkt das Fahrzeug nach `parken.md`: auf dem Grundstück oder dem nächsten freien Stellplatz im Parkstreifen bis 400 m; `city.parking` zeigt das Fahrzeug während des Stopps auf genau einem Stellplatz, nie in einer Busbucht und nie in einer fremden Garage (E-SIM-0011 ohne Fund). Findet sich keiner, steht es an der Grundstücksfront und zählt in `cars_without_stand`. | Szenario, `city.parking` | Integration |
| C-25 | Der Fahrer geht die letzten Meter nach `fussgaenger.md`: Sein Weg vom Stellplatz zur Tür besteht aus den Abschnitten `alight`, `path`, `walk`, `wait`, `cross`; E-SIM-0009 `walk.safe` meldet keinen Fund. Er geht nie durch ein Haus und quert nur an Querungen. | Szenario, `citizen.walk`, `city.walkers` | Integration |
| C-26 | Stau verspätet die Tour (Hauptlauf 4): gleiche Tour einmal um 03:00 Ortszeit und einmal im Berufsverkehr der Testwelt. Ergebnis: Die Ankunftszeit am letzten Stopp ist im Berufsverkehr später oder gleich, an keinem Stopp früher; mindestens ein Stück der Fahrt hat eine Wartezeit größer 0. Die Verspätung entsteht nur aus der Zellenbelegung, nicht aus einem Zuschlagswert. | Szenario, zwei Läufe, `tour.info` | Integration |
| C-27 | Alle Zeiten der Tour auf der Straße (Fahren, Türen, Aussteigen, Gehen, Tragen) zählen in Straßenzeit mit `street_slowdown` aus `balance/traffic.ron`. Probe: Mit `street_slowdown` 30 und 15 (Testbalance) verhalten sich die Dauern der Geh- und Fahrabschnitte einer festen Tour wie 2 zu 1 (Toleranz 1 Tick je Abschnitt). | Unit-Test mit zwei Balance-Werten | Schnell |
| C-28 | Anschrift ohne gebaute Straße am Grundstück. Ergebnis: Der Tourbau nimmt die Sendung nicht in die Tour; sie bleibt im Lager, und es gibt eine Meldung mit Grund `unreachable` (VORSCHLAG). Keine Tour bleibt deswegen stehen (keine Sackgasse). | Szenario | Schnell |

### Stopp und Tragen

| ID | Kriterium | Prüfweg | Stufe |
| --- | --- | --- | --- |
| C-29 | Ein Stopp besteht aus den Schritten Halten, Aussteigen, Hecktür öffnen, Gänge mit Tragen, Hecktür schließen, Einsteigen. `tour.info` zeigt je Stopp diese Schritte mit Beginn und Ende; die Summe ist die Dauer des Stopps. Jeder Schrittwert stammt aus `balance/delivery.ron` oder `balance/traffic.ron` (`door_ms`, `board_ms`, `alight_ms`). | Szenario, `tour.info` | Schnell |
| C-30 | Tragemenge je Gang: Wert `carry_capacity` aus `balance/delivery.ron` (Einheit und Wert siehe Rückfrage und „Noch auszuarbeiten“). Stopp mit n Paketen bei Kapazität k je Gang. Ergebnis: Zahl der Gänge = aufgerundet n/k; die Dauer des Stopps steigt mit jedem Gang um Hinweg plus Rückweg. Probe mit n = 1, k, k+1, 3k. | Unit-Test | Schnell |
| C-31 | Die Dauer folgt aus der Menge: Stopp mit 6 Paketen dauert länger als derselbe Stopp mit 1 Paket; zwei Läufe mit gleicher Menge dauern gleich lang. | Unit-Test | Schnell |
| C-32 | Während eines Gangs ist jede getragene Sendung am Ort „Einwohner (Fahrer)“, vorher „Fahrzeug“, nachher am Zielort. `parcel.trace` enthält die Wechsel mit Tick; zu keinem Tick meldet `invariants.check` eine Sendung an zwei oder null Orten. | Szenario mit `invariants.check` in jedem Tick eines Stopps | Schnell |
| C-33 | Rollbehälter über die Rampe: Am Stopp „Betrieb mit Rampe“ wird ein Rollbehälter als Ganzes bewegt (ein Gang für den ganzen Behälter); die Dauer ist der Wert `rollcage_move_time` aus `balance/delivery.ron` und hängt nicht an der Zahl der Sendungen darin. | Szenario | Schnell |

### Abholtour (Station 3, Hauptlauf 4)

| ID | Kriterium | Prüfweg | Stufe |
| --- | --- | --- | --- |
| C-34 | Spielstand der Spur, Abholtour mit Stopps Annahmestelle K, Briefkasten, Rampe. Ergebnis: Je Stopp ein `tour.stop_done`; je abgeholter Sendung ein `parcel.collected` mit Ursache (Tour und Stopp); danach ist ihr Ort „Fahrzeug“, das Lager von K ist um genau diese Sendungen leerer (`site.info`). | Szenario, `events.poll`, `parcel.list` | Schnell |
| C-35 | Was nicht passt, bleibt: Im Lager von K liegen mehr Sendungen, als in den Laderaum passen. Ergebnis: Die nicht geladenen bleiben mit Ort „Lager K“, `tour.stop_done` nennt geladen und nicht mitgenommen; die Summe ist der Bestand vor dem Stopp. Am Folgetag holt die nächste Tour sie ab. | Szenario | Schnell |
| C-36 | Briefkasten: Die Leerung nimmt alle Briefe in Briefkisten mit; der Briefkasten ist danach leer und nimmt wieder an. Die Briefe haben je ein `parcel.collected`. | Szenario | Schnell |
| C-37 | Annahmestelle geschlossen (Öffnungszeit des Betreibers) bei Ankunft der Tour. Ergebnis: `tour.stop_done` mit Ergebnis `closed` (VORSCHLAG), 0 Sendungen abgeholt, die Tour fährt weiter; die Sendungen bleiben im Lager. | Szenario | Schnell |
| C-38 | Rampe mit Zeitfenster: Ankunft im Zeitfenster holt den Rollbehälter ab (alle Sendungen darin `parcel.collected`); Ankunft außerhalb ergibt `tour.stop_done` mit Ergebnis `outside_window` (VORSCHLAG) und 0 Sendungen. | Szenario, zwei Varianten | Schnell |
| C-39 | Am Tourende am Standort Z werden die abgeholten Sendungen ins Lager oder an die Entladestelle übergeben: Ort wechselt von „Fahrzeug“ zu „Lager Z“, das Fahrzeug ist leer; `tour.ended` nennt die Zahl. | Szenario | Schnell |
| C-40 | Der Fahrer trägt vom Schalter zum Wagen: Der Stopp an K enthält Gehwege zwischen Stellplatz und Kundentür (`citizen.walk` des Fahrers) und Gänge nach C-30. | Szenario | Schnell |

### Zustellung an der Tür (Station 11, Hauptlauf 11)

| ID | Kriterium | Prüfweg | Stufe |
| --- | --- | --- | --- |
| C-41 | Brief. Ergebnis: Ort „Hausbriefkasten“ der Anschrift, Zustand `delivered`, `parcel.delivered` mit Art `mailbox` (VORSCHLAG); der Stopp enthält keinen Schritt „Klingeln“ und keine Wartezeit an der Tür; ob der Empfänger zu Hause ist, ändert nichts. | Szenario, zwei Varianten | Schnell |
| C-42 | Paket, Empfänger zu Hause (laut `citizen.get` zur Ankunftszeit in der Wohnung). Ergebnis: Schritte Klingeln, Tür, Übergabe mit Zeiten aus `balance/delivery.ron`; Ort „Einwohner (Empfänger)“ oder Wohnung, Zustand `delivered`, `parcel.delivered` mit Art `handed_over` (VORSCHLAG). | Szenario | Schnell |
| C-43 | Paket, niemand zu Hause. Ergebnis: `parcel.dropped` mit Ursache (Tour, Stopp, Grund „niemand zu Hause“); Ort „Türschwelle“ der Anschrift. Die Sendung fährt nicht zurück zum Standort. | Szenario | Schnell |
| C-44 | Kein zweiter Versuch (Keith 10.12.2026): Über 3 Spieltage nach C-43 gibt es für diese Sendung kein weiteres `tour.stop_done` und keinen Eintrag in einer späteren Tour. | Szenario, `parcel.trace`, `tour.info` der Folgetage | Integration |
| C-45 | Für alle Firmen gleich: Derselbe Fall mit Firma F2 (und mit einer Firma, die als Staatspost markiert ist) führt zum selben Ablauf und denselben Eventarten. Der Code in `tour.rs` und `delivery.rs` enthält keine Verzweigung nach Firmenart. | Szenario mit 2 Firmen; Wächter-Test in `crates/guards` (Textsuche nach Staatspost-Kennzeichen in beiden Dateien) | Schnell |
| C-46 | Wertsendung, niemand zu Hause. Ergebnis: kein `parcel.dropped`; die Sendung bleibt im Fahrzeug und liegt nach der Tour im Lager der nächsten Annahmestelle des Dienstes (nächste nach Weglänge laut `city.route`); `parcel.returned` oder ein Trace-Eintrag „zur Abholung“ (Name siehe „Noch auszuarbeiten“); der Empfänger hat eine Benachrichtigung (`citizen.parcels` zeigt „abholbereit“ mit Annahmestelle). | Szenario | Schnell |
| C-47 | Abholung der Wertsendung: Der Empfänger geht in der Öffnungszeit zur Annahmestelle (`citizen.walk`), danach Zustand `delivered`, Ort beim Empfänger, Lagerplatz frei. | Szenario über 2 Spieltage | Integration |
| C-48 | Wertsendung, Empfänger zu Hause: Übergabe wie C-42. | Szenario | Schnell |
| C-49 | Betrieb mit Rampe in der Öffnungszeit: Übergabe an der Rampe, `parcel.delivered` mit Art `ramp` (VORSCHLAG). Außerhalb der Öffnungszeit: kein Ablegen, die Sendung kehrt ins Lager zurück und steht in der Tour des nächsten Tages. | Szenario, zwei Varianten | Schnell |
| C-50 | Gewählte Packstation: Einlegen ins Fach der passenden Stufe; Ort „Fach“, Empfänger benachrichtigt; nach Abholung `delivered`. Ist kein Fach der Stufe frei: Die Sendung kehrt ins Lager zurück mit Grund `locker_full` (VORSCHLAG) und fährt am nächsten Tag wieder mit. Kein Fach wird doppelt belegt. | Szenario, zwei Varianten | Schnell |
| C-51 | Gewählte Annahmestelle: Einlegen ins Lager der Annahmestelle; ist das Lager voll, Rückkehr mit Grund `store_full`. | Szenario | Schnell |
| C-52 | Je Stopp genau ein `tour.stop_done` mit Zahlen je Ergebnis (übergeben, Briefkasten, abgelegt, zurück); die Summe über alle Stopps plus „nicht mitgenommen“ ist die Zahl der Sendungen der Tour. | Szenario | Schnell |
| C-53 | Zustand `out_for_delivery`: Jede Sendung der Tour hat diesen Zustand von `tour.started` bis zu ihrem Ergebnis; Sendungen, die zurückkehren, wechseln zurück zu `in_transit`. Jeder Wechsel hat ein Event mit Ursache. | Szenario, `parcel.trace` | Schnell |

### Vor der Tür: Schwelle, Hineinnehmen

| ID | Kriterium | Prüfweg | Stufe |
| --- | --- | --- | --- |
| C-54 | Paket liegt nach C-43 auf der Schwelle. Ergebnis: `parcel.list {at: doorstep}` (VORSCHLAG Filterwert) und `citizen.parcels` des Empfängers zeigen es mit Anschrift und Tick des Ablegens, bis der Empfänger heimkommt. | Szenario | Schnell |
| C-55 | Der Empfänger kommt heim (sein Weg endet mit `enter` an der Haustür). Ergebnis: im selben Tick oder dem folgenden `parcel.delivered` mit Art `taken_in` (VORSCHLAG), Ort beim Empfänger, die Schwelle ist leer. Laufzeit für die Treue endet an diesem Zeitpunkt oder am Ablegen (siehe Rückfrage 7). | Szenario | Schnell |
| C-56 | Mehrere Pakete an einer Schwelle (zwei Empfänger im selben Haus): Jeder Bewohner nimmt nur seine eigenen Pakete hinein; die anderen bleiben liegen. | Szenario | Schnell |
| C-57 | Sackgasse ausgeschlossen: Kommt der Empfänger nie heim (Spielstand-Variante: Empfänger verreist für die Dauer des Tests), bleibt das Paket ohne Fehler liegen; `invariants.check` ohne Fund; das Paket erscheint in `chain.stats` als „liegt vor der Tür“ mit Alter. | Szenario über 5 Spieltage | Integration |

### Diebstahl (Störfall 6)

| ID | Kriterium | Prüfweg | Stufe |
| --- | --- | --- | --- |
| C-58 | Paket auf der Schwelle; ein bestimmter Einwohner, dessen Lage die Bedingung aus `balance/delivery.ron` erfüllt (arm, arbeitslos) und dessen geplanter Gehweg (`citizen.walk`) an der Grundstücksfront vorbeiführt, geht vorbei; der feste Wurf über Einwohner-ID und Paket-ID trifft (Spielstand so gewählt). Ergebnis: `parcel.stolen` nennt Paket, Dieb (`CitizenId`), Anschrift und Ursache (Lage und Wurf); Zustand `lost`; die Schwelle ist leer; der Ort der Sendung ist der Dieb. | Szenario, `events.poll`, `parcel.trace` | Schnell |
| C-59 | Der Dieb ist immer ein bestimmter Einwohner, der laut `city.walkers` zum Tick des Diebstahls höchstens `theft_reach_dm` (Wert aus `balance/delivery.ron`) von der Schwelle entfernt auf dem Gehweg ist. Kein Diebstahl ohne Einwohner in Reichweite, kein Diebstahl durch einen Einwohner im Auto oder im Haus. | Szenario über 30 Spieltage mit Prüfung jedes `parcel.stolen` | Lang |
| C-60 | Determinismus des Wurfs: Derselbe Einwohner und dasselbe Paket ergeben bei gleichem Startwert immer dasselbe Ergebnis, auch wenn er mehrmals vorbeigeht (kein neuer Wurf je Vorbeigehen). Unit-Test über 1.000 Paare: Ergebnis hängt nur von Startwert, Einwohner-ID und Paket-ID ab. | Unit-Test | Schnell |
| C-61 | Die Lage zählt: Mit Diebstahlwerten aus `balance/delivery.ron` stiehlt ein Einwohner, dessen Lage die Bedingung nicht erfüllt, nie (Rate 0, wenn der Datenwert 0 ist) oder mit der dort genannten kleineren Rate. Messung: 10.000 Paare je Lageklasse, Anteil Treffer weicht höchstens 1 Prozentpunkt vom Datenwert ab. | Unit-Test | Schnell |
| C-62 | Der Empfänger stiehlt sein eigenes Paket nicht; Bewohner desselben Hauses stehlen nicht (VORSCHLAG, siehe „Noch auszuarbeiten“); der Fahrer der Tour stiehlt nicht. | Unit-Test | Schnell |
| C-63 | Haftung: Nach `parcel.stolen` gibt es genau eine Buchung `money.transferred` vom Dienst an den Absender mit Grund Erstattung (VORSCHLAG `MoneyReason::Refund`) in Höhe des Werts aus `balance/delivery.ron` (Regel siehe Rückfrage 2); Betrag in ganzen Hundertsteln; `money.supply` vor und nach gleich. | Szenario, `firm.finances`, `money.supply` | Schnell |
| C-64 | Ist der Träger nicht der Dienst (Tour als Auftrag gefahren), zahlt der Dienst die Erstattung; die Strafe des Trägers an den Dienst gehört zu Spur I. Spur C liefert dafür das Event mit `service` und `carrier`. | Szenario, Feldprüfung im Event | Schnell |
| C-65 | Kein Geld aus dem Nichts: Ein Paket kann höchstens einmal gestohlen und höchstens einmal erstattet werden. Versuch im Test, denselben Diebstahl zweimal auszulösen (Laden des Spielstands kurz davor, zweimal vorspulen), ergibt je Lauf genau eine Erstattung. Ein Absender, der zugleich Dieb ist, bekommt keine Erstattung (VORSCHLAG, siehe Rückfrage 3). | Szenario | Schnell |
| C-66 | Störfall 6 als Replay: Das Szenario „Diebstahl vor der Tür“ ist als Replay gespeichert und läuft über `replay.run` zweimal mit gleicher Prüfsumme; `parcel.trace` zeigt Ablegen, Diebstahl mit Dieb, Erstattung und Treueänderung in dieser Reihenfolge. | Replay mit Prüfsumme | Integration |

### Regenschaden

| ID | Kriterium | Prüfweg | Stufe |
| --- | --- | --- | --- |
| C-67 | Paket liegt auf der Schwelle, am Ort regnet es laut `weather.at` (Niederschlag ab Schwelle `rain_damage_min_precipitation`) länger als `rain_damage_after` (beides aus `balance/delivery.ron`). Ergebnis: genau ein `parcel.damaged` mit Ursache Regen und Liegezeit; `condition` wechselt von heil zu beschädigt. | Szenario mit Wetter der Testwelt oder Unit-Test mit gesetztem Wetter | Schnell |
| C-68 | Ohne Regen oder bei kürzerer Liegezeit entsteht kein Schaden. Ein Brief im Hausbriefkasten wird nie durch Regen beschädigt. Ein schon beschädigtes Paket bekommt kein zweites `parcel.damaged`. | Unit-Test | Schnell |
| C-69 | Ein beschädigtes Paket, das der Empfänger hineinnimmt, löst die Erstattung für Schaden nach `balance/delivery.ron` aus (Regel siehe Rückfrage 2) und eine negative Treueänderung nach C-72. | Szenario | Schnell |

### Wirkung: Treue und Rangliste (Station 12)

| ID | Kriterium | Prüfweg | Stufe |
| --- | --- | --- | --- |
| C-70 | Nach jeder Zustellung (Übergabe, Hausbriefkasten, Hineinnehmen, Abholung) gibt es je ein `loyalty.changed` für den Empfänger und für den Absender, je mit Einwohner oder Betrieb, Dienst, altem und neuem Wert und Ursache (Sendung, Laufzeit, Erwartung, Zustand, Art der Zustellung). | Szenario, `events.poll` | Schnell |
| C-71 | Laufzeit gegen Erwartung: Erwartung je Entfernungsklasse aus `balance/delivery.ron`. Sendung schneller als erwartet: Änderung größer oder gleich 0; langsamer: kleiner oder gleich 0; die Größe folgt der Formel aus den Datenwerten. Probe mit 3 Laufzeiten (halb, gleich, doppelt). | Unit-Test | Schnell |
| C-72 | Zustand und Art: Bei gleicher Laufzeit gilt für die Änderung des Empfängers: übergeben ≥ vor die Tür gelegt und heil hineingenommen ≥ beschädigt > gestohlen. Jeder Schritt ist ein eigener Datenwert in `balance/delivery.ron`. | Unit-Test | Schnell |
| C-73 | Diebstahl: `loyalty.changed` für Empfänger und Absender mit negativer Änderung und Ursache Diebstahl. | Szenario (Teil von C-66) | Schnell |
| C-74 | Die Treue bleibt in ihrem Wertebereich (Grenzen aus `balance/delivery.ron`), ist eine Ganzzahl und ändert sich nur durch Events: Summe aller `loyalty.changed` eines Einwohners über 30 Spieltage = Endwert minus Startwert. | Szenario, `citizen.profile` (Feld `loyalty`, heute `null`) | Lang |
| C-75 | `citizen.profile` und `citizen.parcels` liefern für Empfänger des Tests Treue je Dienst und Pakete statt `null`; `missing` nennt „loyalty“ und „parcels“ nicht mehr, soweit Spur C sie füllt. | Szenario | Schnell |
| C-76 | Rangliste: Bei jeder Zustellung steigt `FirmStats::delivered_total` des Dienstes um 1 und `in_transit` sinkt um 1; Laufzeit, Entfernung und erwartete Zeit gehen in das Tagesfenster ein. Ein gestohlenes Paket zählt nicht als zugestellt. `firm.ranking` zeigt die Werte. | Szenario, `firm.ranking` | Schnell |
| C-77 | `chain.stats` enthält je Firma für den Testtag: zugestellt, vor die Tür gelegt, gestohlen, beschädigt, zurück zur Annahmestelle, nicht mitgenommen, ausgefallene Stopps; die Zahlen stimmen mit der Zählung der Events überein. | Szenario | Schnell |

### Nachweis Hauptlauf 4 und 11 in einer Stadt

| ID | Kriterium | Prüfweg | Stufe |
| --- | --- | --- | --- |
| C-78 | Hauptlauf 4: Aus dem Spielstand fährt die Abholtour vollständig; nachgewiesen sind in einem Lauf: echter Laderaum (C-12), Fahrer mit Schicht (C-18), Parken (C-24), Tragen (C-30), „was nicht passt, bleibt“ (C-35), Stau verspätet (C-26). Der Lauf ist als Replay gespeichert. | Szenario-Skript, Replay | Integration |
| C-79 | Hauptlauf 11: Aus dem Spielstand fährt die Zustelltour vollständig; in einem Lauf kommen vor: Übergabe an der Tür, Ablegen vor der Tür, Brief im Hausbriefkasten, Treue ändert sich. `parcel.trace` für ein verfolgtes Paket und einen verfolgten Brief zeigt jede Station ab Lager Z mit Tick, Ort, Träger und Ursache, ohne Lücke zwischen zwei Orten. Der Lauf ist als Replay gespeichert. | Szenario-Skript, Replay | Integration |
| C-80 | Am Ende von C-78 und C-79: Jede Sendung des Spielstands ist an genau einem Ort; Zahl der Sendungen = Startzahl (keine entstanden, keine verschwunden); `invariants.check` ohne Fund; `errors.list` leer. | Szenario | Integration |

## Übergreifend

| ID | Kriterium | Prüfweg | Stufe |
| --- | --- | --- | --- |
| C-81 | Determinismus: Die Replays aus C-66, C-78 und C-79 laufen über `replay.run` je zweimal mit gleicher Prüfsumme nach jedem Tick. Speichern mitten in einer Tour (Fahrer trägt gerade) und Laden ergibt nach einem weiteren Spieltag dieselbe Prüfsumme wie der Lauf ohne Speichern. | Replay, Unit-Test Speichern/Laden | Integration |
| C-82 | Keine Gleitkommazahlen in `crates/sim/src/chain/tour.rs` und `delivery.rs`; Geld als ganze Hundertstel; Zufall nur über die Zufallsströme aus `engine/det` mit Startwert. | Wächter-Test in `crates/guards` (Textsuche nach `f32`, `f64`, `rand::`) | Schnell |
| C-83 | Daten statt Code: Alle Zeiten (Klingeln, Warten an der Tür, Übergabe, Einwurf, Hecktür, Suchen ohne Tourfolge, Rollbehälter), Tragekapazität, Diebstahlwerte, Regenschwelle und Liegezeit, Erstattung, Erwartung an Laufzeiten, Treuewerte und Schluss am Morgen stehen in `balance/delivery.ron`. Probe: Ein Test lädt eine Testbalance mit verdoppelter Übergabezeit, die Dauer eines Stopps mit einer Übergabe steigt um genau diesen Wert. `cargo run -p content --bin content-check` prüft die Datei (alle Zeiten größer 0, Raten 0 bis 1000 Promille, Treuegrenzen geordnet) und lehnt einen Wert außerhalb mit Code ab. | Unit-Test, `content-check` | Schnell |
| C-84 | Texte DE und EN: Jeder Ablehnungscode, jeder Grund (`no_driver`, `shift_end`, `closed`, `outside_window`, `locker_full`, `store_full`, `unreachable`), jede Art der Zustellung und jede Meldung der Spur hat einen Schlüssel in `locales/de/chain_c.ftl` und `locales/en/chain_c.ftl`; die Schlüsselprüfung von `engine/l10n` meldet keinen fehlenden und keinen unbenutzten Schlüssel; kein deutscher oder englischer Satz steht als Literal in `tour.rs` oder `delivery.rs`. | vorhandene Schlüsselprüfung, Wächter-Test | Schnell |
| C-85 | Jede Zustandsänderung läuft über Kommandos oder über die Simulation im Tick; `tour.rs` und `delivery.rs` haben keine öffentliche Funktion, die den Zustand außerhalb des Einhängepunkts aus Spur 0 ändert. Der Katalog `docs/katalog.md` enthält `route.set`, die Events und Abfragen der Spur mit Beispiel-JSON; der vorhandene Katalog-Test ist grün. | Katalog-Test, Durchsicht im Merge | Schnell |
| C-86 | Spurgrenze: Der Branch der Spur ändert außer `sim/chain/tour.rs`, `sim/chain/delivery.rs`, `balance/delivery.ron`, `locales/*/chain_c.ftl`, eigenen Tests und Fixtures keine Datei einer anderen Spur; in `game.rs`, `query.rs`, `command.rs`, `event.rs`, `catalog.rs` höchstens Rümpfe in der eigenen Datei. | `git diff --stat main` im Merge-Tor | Integration |
| C-87 | Leistung Tick: Lasttest `pp-loadtest` (100.000 Einwohner, 20 Städte) vor und nach der Spur ohne Touren: p99 der Tickdauer steigt um höchstens 0,05 ms. Mit Touren (VORSCHLAG Last: 200 Touren je Tag mit zusammen 10.000 Sendungen in einer Stadt, 3 Spieltage): p99 unter 2 ms, Spitze unter 27,8 ms (Budget bei 36 Ticks je Sekunde). Messweg `perf.stats`, Bericht in `docs/berichte/`. | `pp-loadtest`, `perf.stats` | Lang |
| C-88 | Kein Aufwand je Tick für Liegendes und Stehendes: Pakete auf der Schwelle, Fahrzeuge am Standort und Touren zwischen zwei Ereignissen kosten keine Rechenzeit je Tick. Probe: 10.000 Pakete auf Schwellen ohne Fußgänger ändern die mittlere Tickdauer um höchstens 0,01 ms. Die Diebstahlprüfung läuft nur, wenn ein Gehweg geplant wird oder ein Paket abgelegt wird, nicht je Tick über alle Paare. | Unit-Benchmark oder `pp-loadtest`-Variante, `perf.stats` | Lang |
| C-89 | Speicher: Zustand je Tour und je Sendung der Spur wird über `perf.stats` (`query.perf.counts`) gezählt; Zuwachs im Spielstand je Sendung auf Tour höchstens 64 Byte (VORSCHLAG), gemessen als Größe von `game.save` mit und ohne 10.000 Sendungen auf Touren. | Messung, Bericht | Lang |
| C-90 | Testzeit: Alle Tests der Stufe Schnell dieser Spur laufen zusammen in unter 10 Sekunden (Anteil am Budget von 30 Sekunden), kein einzelner über 2 Sekunden; die der Stufe Integration zusammen unter 60 Sekunden. Jeder Test startet aus dem Spielstand, keiner simuliert mehr als 2 Spieltage Vorlauf. Jeder Test hat ein Zeitlimit in der nextest-Konfiguration. | `cargo nextest` mit Zeitbericht der 10 langsamsten Tests | Schnell |
| C-91 | Logs: Nach C-78, C-79 und C-66 enthält `log.tail {level: error}` keinen Eintrag und `errors.list` ist leer. | Szenario | Integration |
| C-92 | Feature-Register: `docs/features.md` hat je einen Eintrag „Abholtour“, „Zustelltour und Zustellung an der Tür“, „Paket vor der Tür mit Diebstahl und Regenschaden“, „Treue nach Zustellung“, je mit Wächter-Test (mindestens die Tests zu C-35, C-43/C-44, C-58, C-70). | Durchsicht im Merge-Tor, Skill `zusammenfuehren` | Integration |
| C-93 | Sichtbarkeit: `tour.info` einer fremden Firma liefert nur, was in der Welt zu sehen ist (Fahrzeug, Position, Stopp jetzt), nicht die Stoppliste und nicht die Sendungen; ein unbekannter `viewer` wird wie bei den vorhandenen Abfragen abgelehnt (E-QUERY-0003). | Szenario | Schnell |
| C-94 | Schnittstelle für Spur N: Aus `tour.info`, `citizen.walk` des Fahrers, `city.walkers` und `parcel.list {at: doorstep}` lässt sich ohne weitere Annahme abspielen, wo das Fahrzeug steht, ob die Hecktür offen ist, welche Sendungen der Fahrer in welcher Stufe trägt und welches Paket auf welcher Schwelle liegt. Probe: Ein Test liest nur diese Abfragen und rekonstruiert für jeden Tick eines Stopps den Ort jeder Sendung; das Ergebnis stimmt mit `parcel.trace` überein. | Unit-Test | Schnell |

## Abnahme der Spur

Die Spur ist fertig, wenn alle Kriterien C-01 bis C-94 erfüllt sind. Kurzfassung:

1. C-78 und C-79 grün und als Replay gespeichert: Damit sind Hauptlauf 4 und Hauptlauf 11 in einer Stadt nachgewiesen (Abnahme von S3).
2. C-66 grün: Störfall 6 „Diebstahl vor der Tür“ nachgewiesen.
3. C-43, C-44, C-45: Keiths Entscheidung „vor die Tür, für alle Firmen, kein zweiter Versuch“ nachgewiesen. C-04 und C-41: Briefe zusammen mit Paketen. C-38 und C-49: Rampe bei Betrieben.
4. C-80, C-81, C-63: jede Sendung an genau einem Ort, keine aus dem Nichts, Geldmenge erhalten, gleiche Prüfsumme.
5. C-87 bis C-91: Leistung, Testzeit, Logs.
6. C-92: Eintrag im Feature-Register; neue Entscheidungen aus den Rückfragen im Design-Dokument eingetragen.

Nicht Teil dieser Abnahme: die volle Kette von Tür zu Tür, die Bilderfolge und die Messreihe der Laufzeiten (Spur S), Varianten 5 und 6 als Ganzes (Spur S; Spur C liefert dafür C-38, C-49).

## Rückfragen an Keith

1. **Straßenzeit und Tourlänge.** Alle Abläufe auf der Straße laufen mit `street_slowdown` 30 auf der Spieluhr langsamer (300 m zu Fuß sind 1,8 Spielstunden, 1 km Fahrt 45 Spielminuten). Gilt das auch für Tragen, Klingeln und Übergabe, schafft ein Fahrer in einer Schicht von 8 Spielstunden nur wenige Stopps (grob 5 bis 15), und „eine Tour je Bezirk am Tag“ braucht sehr kleine Bezirke und viele Fahrzeuge. Das bestimmt, was C-01, C-20 und die Laufzeiten der Staatspost messen. Optionen: (a) Touren zählen voll in Straßenzeit, Bezirke werden entsprechend klein; (b) nur Fahren und Gehen in Straßenzeit, Bedienzeiten an der Tür in Uhrzeit; (c) Touren mit eigenem, kleinerem Faktor. EMPFEHLUNG: (a), weil sonst Fahrer und Einwohner auf derselben Straße verschieden schnell wären; die Spur misst in der Abnahme die Stopps je Schicht und legt Keith die Zahl vor, bevor der Faktor endgültig gewählt wird.
2. **Höhe der Erstattung.** Die Spec sagt, der Dienst haftet dem Absender, eine Sendung hat aber kein Feld für ihren Wert. Zählt für C-63 und C-69. Optionen: (a) Porto zurück; (b) Porto plus Pauschale je Stufe aus `balance/delivery.ron`, bei Wertsendung höher; (c) Warenwert aus der Bestellung, sobald die Wirtschaft Werte kennt. EMPFEHLUNG: (b) jetzt, (c) später mit dem Bauabschnitt Wirtschaft. Bei Regenschaden derselbe Weg mit eigenem, kleinerem Satz.
3. **Wer darf stehlen.** Die Spec nennt „ein bestimmter Einwohner, der vorbeigeht“. Offen ist, ob Nachbarn im selben Haus, der Absender selbst oder Angestellte des Dienstes stehlen können (Ausnutzen: Absender stiehlt sein Paket und kassiert die Erstattung). EMPFEHLUNG: Bewohner desselben Hauses, Absender, Empfänger und der Fahrer der Tour stehlen nie.
4. **Mehrfamilienhaus und „zu Hause“.** Wo liegt das Paket bei einem Haus mit mehreren Wohnungen, und zählt als „Empfänger zu Hause“ nur der Empfänger oder jedes Mitglied seines Haushalts? Zählt für C-42, C-43, C-56. EMPFEHLUNG: Schwelle ist die Haustür des Gebäudes (Tür 0 nach `fussgaenger.md`), mehrere Pakete können dort liegen; jedes Haushaltsmitglied nimmt an und nimmt hinein.
5. **Wertsendung an der Annahmestelle.** Offen ist, was geschieht, wenn der Dienst in der Stadt keine Annahmestelle hat oder ihr Lager voll ist, und wie lange die Sendung dort liegt. Zählt für C-46, C-47. Optionen: (a) liegt unbegrenzt; (b) Frist aus `balance/delivery.ron`, danach Rücksendung an den Absender als `parcel.returned`; ohne Annahmestelle bleibt sie im Lager des Zustellstandorts und der Empfänger holt dort ab. EMPFEHLUNG: (b) mit 7 Spieltagen als Startwert.
6. **Betrieb geschlossen und volle Packstation.** „Sonst am nächsten Tag“ ist bei Betrieben faktisch ein weiterer Versuch. Gilt „kein zweiter Versuch“ nur für Pakete an Wohnungen? Und wie oft wird ein Betrieb oder eine volle Packstation erneut angefahren? EMPFEHLUNG: Die Regel „kein zweiter Versuch“ gilt nur für Wohnungen; Betriebe und Packstationen werden täglich neu eingeplant, nach 5 Tagen (Datenwert) geht die Sendung an den Absender zurück.
7. **Wann gilt ein abgelegtes Paket als zugestellt.** Für Laufzeit, Rangliste und Treue: beim Ablegen (`parcel.dropped`) oder erst, wenn der Empfänger es hineinnimmt? Zählt für C-55, C-71, C-76. EMPFEHLUNG: Die Laufzeit endet beim Ablegen (der Dienst hat seine Arbeit getan), `delivered` und die Treueänderung folgen beim Hineinnehmen, weil erst dann der Zustand (heil, beschädigt, gestohlen) feststeht.
8. **Parken des Zustellwagens.** Nach `parken.md` sucht jedes Auto einen Stellplatz bis 400 m und steht sonst an der Grundstücksfront. Soll der Zustellwagen genauso behandelt werden, oder darf er kurz am Bordstein halten? Zählt für C-24 und für die Länge der Gänge. EMPFEHLUNG: wie alle Autos, ohne Sonderrecht; lange Gänge sind dann die Folge voller Parkstreifen und ein Grund, Packstationen zu bauen.
9. **Schichtende mitten in der Tour.** Die Spec sagt „kehrt um, der Rest fällt aus“. Offen: Kommen die Sendungen am nächsten Tag in die normale Tour, und ändert der Ausfall schon die Treue? EMPFEHLUNG: Sie liegen wieder im Lager und fahren mit der Tour des nächsten Tages; die Treue ändert sich erst bei der Zustellung über die längere Laufzeit, nicht durch eine eigene Strafe (Grundsatz 6).

## Noch auszuarbeiten

- **Tragekapazität einer Figur.** „So viele, wie eine Figur tragen kann“ hat kein Maß. Vorschlag: `carry_capacity` in `balance/delivery.ron` als Volumen in 125-mm-Zellen und Höchstgewicht in Gramm (Startwert: ein XL oder L, zwei M, vier S, acht XS; Briefe eines Stopps zusätzlich in der Hand), dazu ob ein Handwagen (Modell-Liste Tripo) die Kapazität erhöht.
- **Aufbau von `balance/delivery.ron`.** Die Spec nennt nur Überschriften (Bedien- und Tragezeiten, Diebstahl, Regenschaden, Erwartung an Laufzeiten). Für C-83 braucht es die Feldliste mit Einheiten: Zeiten in Millisekunden Straßenzeit, Raten in Promille, Geld in Hundertsteln, Treue als Ganzzahl mit Grenzen. Vorschlag: Spur 0 legt das Schema mit den in dieser Datei genannten Feldnamen an.
- **Treue.** Wertebereich, Startwert, Formel der Änderung aus Laufzeit, Zustand und Art sowie der Besitzer des Speichers sind nicht festgelegt. Spur A liest die Treue bei der Dienstwahl, Spur B ändert sie beim Warten am Schalter, Spur C bei der Zustellung. Vorschlag: Speicher und Wertebereich in Spur 0 (`chain.rs`), eine gemeinsame Funktion zum Ändern mit Ursache, Formel der Zustellung in `delivery.rs`.
- **Feldlisten der Events und Abfragen.** `tour.info`, `tour.stop_done`, `tour.ended`, `parcel.delivered` (Art der Zustellung), `parcel.dropped`, `parcel.stolen`, `loyalty.changed` und die Filter von `parcel.list` haben in der Spec nur Namen. Die in den Kriterien als VORSCHLAG markierten Felder und Werte (`left_behind`, Arten `handed_over`, `mailbox`, `ramp`, `taken_in`, Gründe `shift_end`, `no_driver`, `closed`, `outside_window`, `locker_full`, `unreachable`, Filter `doorstep`) sollte Spur 0 übernehmen oder ersetzen.
- **Weg der Wertsendung zurück.** Die Spec nennt `parcel.returned` sowohl als Event als auch `returned` als Zustand, ohne zu sagen, ob „zur Annahmestelle zur Abholung“ damit gemeint ist oder nur die Rücksendung an den Absender. Vorschlag: eigener Trace-Eintrag „abholbereit“ ohne Zustandswechsel auf `returned`; `returned` nur für die Rücksendung an den Absender.
- **Abholtour im Tagesablauf.** Für die Abholtour fehlen: wer die Stoppliste baut (Disponent wie bei der Zustellung), ob Abholung und Zustellung in einer Tour kombiniert werden dürfen, und was am Tourende mit den Sendungen geschieht, wenn der Standort keine Sortierung hat. Vorschlag: getrennte Touren, Stoppliste vom Disponenten aus allen Annahmestellen, Briefkästen und Rampen des Bezirks, Übergabe ins Lager des Standorts.
- **Zustellbezirke.** Die Regel für das Teilen des Gebiets (nach Postleitzahl-Viertel, nach Zahl der Fahrzeuge, nach Fahrzeit) fehlt. Vorschlag: Bezirke sind Gruppen von Vierteln der Postleitzahl, so viele wie Zustellfahrzeuge am Standort; der Spieler kann sie ändern (dafür fehlt noch ein Kommando, etwa `district.set`).
- **Panne auf Tour.** `fuhrpark.md` regelt Ersatzfahrzeug und Umladen, die Fahrzeugfelder (`status`, `home`) gibt es im Code noch nicht. Solange sie fehlen, prüft Spur C nur, dass eine stehende Tour ihre Sendungen im Fahrzeug festhält und `tour.info` den Grund nennt. Vorschlag: Zuständigkeit für `OnRound` und Verbrauch je Stopp zwischen Spur C und dem Thread Fahrzeuge ausdrücklich festlegen.
- **Längere Fahrzeuge im Verkehr.** `strassenverkehr.md` nennt als offenen Punkt, dass Lieferwagen dieselbe Belegung nutzen und längere Fahrzeuge zwei Zellen belegen. Für den Postwagen genügt eine Zelle; für Lkw der Abholung an Rampen ist das zu klären (Fundament).
- **Hausbriefkasten.** Fassungsvermögen und ob Briefe dort gestohlen oder nass werden können, ist nicht geregelt. Vorschlag: unbegrenzt, weder Diebstahl noch Regen.
- **Widerspruch Brief und Laderaum.** `content/parcels/tiers/tiers.ron` sagt, Briefe belegen kein Rasterfeld; die Spec sagt, Briefe reisen in Briefkisten mit dem Platz eines M-Pakets. C-16 folgt der Spec. Der Kommentar in `tiers.ron` sollte angepasst werden.
- **Fehlende Arbeiter.** Für die Zustellung fehlt die Aussage, wer morgens belädt (Fahrer selbst oder Stelle am Ladetor) und wie lange das dauert. Vorschlag: Der Fahrer belädt selbst, Dauer je Sendung aus `balance/delivery.ron`; mit Rollbehältern in Tourfolge ein fester kurzer Wert.

## Fehlende Referenzbilder

Spur C ist reine Simulation und braucht keinen Bildvergleich. Das Bild „Zustellung an der Tür mit Paket auf der Schwelle“ (Nahbild im Vorort, in der Spec als fehlend geführt) brauchen Spur N und Spur R, nicht Spur C. C-94 stellt sicher, dass Spur N die Daten dafür bekommt.
