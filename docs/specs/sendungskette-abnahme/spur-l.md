# Abnahmekriterien Spur L: Baumodus im Client

Stand: 10.12.2026. Grundlage: docs/specs/sendungskette.md (Abschnitte „Freies Bauen“, „Was man sieht“, „Welt, Kamera und Referenzbilder“, „Bauabschnitte“ B2, Parallelplan Spur L und „Abhängigkeiten, die bleiben“), dazu docs/specs/ui-designsystem.md, docs/specs/raster-editor.md („Bedienung“, „Vorlagen“), docs/specs/testschnittstelle-und-logs.md, docs/specs/kommandos-und-events.md, docs/specs/lokalisierung.md, docs/specs/zoomstufen-und-kamera.md.

## Umfang

Spur L liefert die Bedienung des freien Bauens im Client `pp-client`: Wand ziehen und entfernen, Raumart mit Stil wählen, Etagen anlegen und ihre Höhe wählen, Kostenanzeige beim Ziehen und vor dem Bestätigen, Prüfmarken des Editors in der Welt und im Panel, dazu Vorlagen speichern und einfügen und der Knopf „Filiale automatisch ausstatten“. Eigene Dateien: `crates/client/src/build/`, Texte in `locales/de/chain_l.ftl` und `locales/en/chain_l.ftl`. Bauabschnitt B2, Abnahme „Bildvergleich mit dem Vorbild“.

Nicht zum Umfang gehören: die Baulogik (Raumerkennung, Prüfregeln: Spur J), die Wirkung der Kommandos, Kosten und Blaupausen (Spur K), die echte Gebäudehülle aus dem Baukasten (Spur M, Häuser-Thread), das Setzen der Anlagen im Raster-Editor (Editor-Thread) und die Darstellung der Kette (Spur N). Bis die echte Hülle da ist, zeigt L einfache Wandkörper in Zielgröße. Der Client ändert nie selbst Spielzustand; er sendet nur Kommandos und liest Abfragen.

## Voraussetzungen

| Von | Was | Wofür |
| --- | --- | --- |
| Spur 0 | Kommandos `build.wall`, `build.remove_wall`, `build.room_kind`, `build.opening`, `build.floor`, `build.yard`, `build.floor_height`, `site.auto_fit` mit Feldern und Ablehnungen in `crates/protocol`, Katalog `docs/katalog.md` | L sendet genau diese Kommandos |
| Spur 0 | Abfragen zum Bauzustand. Die Spec nennt keine. VORSCHLAG (Spur 0 legt die Namen fest): `query.build.plan {site}` (Wände, Räume mit Raumart und Fläche, Etagen mit Höhe, Öffnungen, Außenflächen), `query.build.preview {site, commands}` (Länge, Fläche, Kosten in Hundertsteln und Ablehnung, ohne etwas zu ändern, nach dem Muster von `query.lot.preview`), `query.build.check {site}` (Probleme mit Code, Text-Schlüssel und Ort) | Anzeige und Nachweis „danach stimmt die Abfrage“ |
| Spur 0 | Sprachdateien `locales/de/chain_l.ftl`, `locales/en/chain_l.ftl`; Testwelt mit einer Stadt in `content/setups/chain_*.ron` | Texte, Testwelt |
| Spur J | Raumerkennung und Prüfregeln in `engine/buildkit` | Flächen und Prüfmarken stammen aus der Abfrage, nicht aus dem Client |
| Spur K | Wirkung der `build.*`-Kommandos, Kosten, `site.auto_fit`, Blaupausen mit Hülle | alle Kriterien mit dem Vermerk „mit K“ |
| Editor-Thread | `grid.apply_blueprint`, Abfrage `query.blueprint.check` (vorhanden) | Vorlagen einfügen |
| Spur P | mietbarer Laden in der Testwelt | Kriterien zum gemieteten Laden |
| Spur R | Referenzbild Baumodus (fehlt, siehe unten) | Bildvergleich |
| Client | Der Steuerport von `pp-client` muss `query.*` und `cmd.send` annehmen (laut `testschnittstelle-und-logs.md` vorgesehen, im Code am 10.12.2026 nicht registriert). Liefert L das nicht selbst, prüft das Szenario den Zustand über die Antwort der Client-Methoden. | Abfragen im selben Lauf |

**Zwei Prüfstufen je Bedienung.** Die Kommandos aus Spur 0 haben anfangs keine Wirkung. Darum gilt jedes Bedienkriterium in zwei Stufen:

- **Stufe 1 (L allein):** Das Skript bedient den Client, und das gesendete Kommando stimmt Feld für Feld mit dem erwarteten JSON überein. Nachweis über die Antwort der Skript-Methode (Feld `sent`, VORSCHLAG) und den Logeintrag des Intents.
- **Stufe 2 (mit K):** Nach derselben Bedienung liefert die Abfrage des Spiels den erwarteten Zustand.

**Testwelt.** Eine Stadt aus `content/setups/chain_*.ron` (Name legt Spur 0 fest), fester Startwert, Spielerfirma 1 mit einem gekauften, leeren, rechteckigen Grundstück von mindestens 40 × 30 m und einem gemieteten leeren Laden. Liefert die Testwelt kein Grundstück, kauft das Szenario es zuerst mit `lot.buy`. Koordinaten in den Kriterien sind Meter ab der Südwestecke des Grundstücks, x nach Osten, y nach Norden („Grundstücksmeter“). Start: `pp-client --view world --setup <chain-setup> --seed <fest> --control-port 0`.

**Skript-Methoden des Clients.** Vorhanden: `ui.tree`, `ui.click`, `ui.hover`, `ui.type`, `ui.set_value`, `frames.wait`, `screenshot`, `camera.set`, `camera.state`, `build.mode`, `build.pointer`, `world.stats`, `world.daylight`, `world.pause`, `perf.stats`. Neu, als VORSCHLAG nach dem Muster von `lot.drag`:

| Methode (VORSCHLAG) | Zweck |
| --- | --- |
| `build.drag {tool, floor, points: [[x, y], ...], fine?}` | Werkzeug führen, als wäre es mit der Maus gezogen: je Punkt ein Tastendruck, dazwischen Zeigerbewegung. Antwortet mit Vorschau (eingerastete Punkte, Länge, Fläche, Kosten, Ablehnung) und, wenn gesendet wurde, dem Kommando in `sent`. |
| `build.state {}` | Zustand des Baumodus: Werkzeug, aktive Etage, Entwurf, gezeichnete Wandkörper (Anfang, Ende, Höhe, Dicke, Etage), gezeichnete Prüfmarken, Raumflächen mit Farbname. Alternativ als Abschnitt `build` in `world.stats`, der schon existiert. |

**UiIds.** Alle IDs in den Kriterien sind VORSCHLAG mit dem Präfix `hud.build.`; verbindlich ist nur das Schema `<bildschirm>.<bereich>.<element>` und dass die IDs nach dem ersten Merge stabil bleiben. Der vorhandene Knopf `hud.menu.build` ist heute gesperrt („kommt bald“) und wird der Einstieg.

## Kriterien

### Baumodus öffnen und schließen

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| L-01 | Testwelt geladen, kein Werkzeug offen. `ui.click hud.menu.build`. Danach ist `hud.build.panel` in `ui.tree` sichtbar und aktiv, `build.mode` meldet `on: true`, und der Tooltip von `hud.menu.build` nennt nicht mehr „kommt bald“ (Schlüssel `ui-hud-menu-build` geändert in DE und EN). | Szenario über Steuerport: `ui.click`, `ui.tree`, `build.mode` | Integration |
| L-02 | Baumodus offen. `ui.click hud.build.close` oder erneut `hud.menu.build`. Danach ist `hud.build.panel` nicht sichtbar, `build.mode` meldet `on: false`, `build.state` meldet kein Werkzeug und keinen Entwurf. | wie L-01 | Integration |
| L-03 | Baumodus offen, Kamera auf einen Punkt außerhalb jedes eigenen Grundstücks und jeder gemieteten Fläche. `build.drag {tool: "wall", points: [[x0,y0],[x1,y1]]}` dort. Erwartet: kein Kommando gesendet (`sent` fehlt), die Vorschau trägt eine Ablehnung mit Code und Text-Schlüssel, `ui.tree` zeigt den Text in `hud.build.hint` mit Icon. | Szenario: `build.drag`, `ui.tree` | Integration |
| L-04 | Baumodus offen, zwei eigene Grundstücke. `ui.click hud.build.site.<id>` wählt den Standort. Danach nennt `build.state.site` diese ID, und die Kamera hat ihren Blickpunkt innerhalb des Grundstücks (`camera.state`, Abstand im Bereich `street`). | Szenario | Integration |
| L-05 | Baumodus offen. `ui.tree` enthält für jedes Werkzeug ein Element mit eigener UiId: Wand (`hud.build.tool.wall`), Wand entfernen (`hud.build.tool.remove`), Raumart (`hud.build.tool.room`), Etagenwahl (`hud.build.floor.*`), Kosten (`hud.build.cost.*`), Probleme (`hud.build.problems`), Vorlagen (`hud.build.template.*`), „Filiale automatisch ausstatten“ (`hud.build.auto_fit`), Bestätigen und Abbrechen. `ui.tree.issues` ist leer (keine fehlende oder doppelte ID). | Szenario: `ui.tree`; Unit-Test im Client | Schnell |

### Wand ziehen

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| L-06 | Leeres Grundstück, Werkzeug Wand, Etage 0. `build.drag {tool: "wall", floor: 0, points: [[2,2],[12,2]]}`. Stufe 1: `sent` ist ein `build.wall` der Firma 1 mit Standort, Etage 0, Anfang (2,2) und Ende (12,2). Stufe 2 (mit K): `query.build.plan` enthält genau ein Wandstück von (2,2) nach (12,2) mit Länge 10 m. | Szenario: `build.drag`, `query.build.plan` | Integration |
| L-07 | Wie L-06, Punkte neben dem Raster: `points: [[2.4, 2.6],[11.6, 2.3]]`. Erwartet: Der Anfang rastet auf (2,3) ein. Das Ende rastet auf 1 m und, weil die Richtung auf 0, 45 oder 90 Grad einrastet, auf dieselbe Zeile ein: Ende (12,3), nicht (12,2). Jede Koordinate im gesendeten Kommando ist eine ganze Zahl in Metern. | Unit-Test der Einrastfunktion in `crates/client/src/build/`; Szenario `build.drag` | Schnell |
| L-08 | Richtungen: Für die acht Zielpunkte (10,0), (10,10), (0,10), (-10,10), (-10,0), (-10,-10), (0,-10), (10,-10) relativ zum Anfang wird je ein Wandstück gesendet, dessen Richtung 0, 45, 90, 135, 180, 225, 270 oder 315 Grad zum Bauraster ist. | Unit-Test | Schnell |
| L-09 | Freier Winkel: Zeiger bei (10,3) relativ zum Anfang (18,4 Grad). Erwartet: Die Vorschau rastet auf 0 Grad und das Ende (10,0) ein; für (10,7) (35 Grad) auf 45 Grad und das Ende (7,7) oder (10,10) nach der Regel von `engine/buildkit`. In keinem Fall wird ein Kommando mit einer anderen Richtung als einem Vielfachen von 45 Grad gesendet. Tabellentest über 360 Zeigerrichtungen in 1-Grad-Schritten. | Unit-Test | Schnell |
| L-10 | Wand der Länge 0: `points: [[5,5],[5,5]]`. Erwartet: kein Kommando gesendet, keine Kostenanzeige, kein Fehler im Log. | Szenario; Unit-Test | Schnell |
| L-11 | Wandzug: `points: [[2,2],[12,2],[12,10],[2,10],[2,2]]`. Stufe 1: vier `build.wall` in dieser Reihenfolge. Stufe 2 (mit K): `query.build.plan` meldet vier Wandstücke und genau einen Raum mit 80 m². | Szenario | Integration |
| L-12 | Wand über die Grundstücksgrenze: Endpunkt 3 m außerhalb. Erwartet: Vorschau trägt die Ablehnung des Spiels (Code aus `reject.rs`, von Spur 0 benannt), `hud.build.cost.draft` zeigt Status „Fehler“ mit Icon und Text, kein Kommando wird gesendet, und die Vorschau-Wand ist als ungültig markiert (`build.state.draft.valid: false`). | Szenario: `build.drag`, `build.state`, `ui.tree` | Integration |
| L-13 | Antwortet das Spiel auf ein gesendetes `build.wall` mit einer Ablehnung, zeigt der Client einen Toast mit dem `message_key` der Ablehnung (Text aus `locales/`), der Entwurf bleibt unverändert, und `log.tail` enthält keinen Eintrag der Stufe Fehler. | Szenario mit erzwungener Ablehnung (Wand auf fremdem Grund per direktem Aufruf des Werkzeugs) | Integration |
| L-14 | Vorschau beim Ziehen: Nach `build.pointer` auf einen Punkt, während ein Anfang gesetzt ist, meldet `build.state.draft` Anfang, eingerastetes Ende, Länge in Metern und Kosten in Hundertsteln; ein Vorschau-Wandkörper ist gezeichnet (`build.state.bodies` enthält einen Körper mit `preview: true`). | Szenario: `build.pointer`, `build.state` | Integration |
| L-15 | Abbruch: Anfang gesetzt, dann `ui.click hud.build.cancel` (entspricht Esc oder Rechtsklick). Erwartet: kein Kommando gesendet, `build.state.draft` leer, kein Vorschaukörper. | Szenario | Integration |
| L-16 | Bedienung ohne Maus vollständig: Ein Skript, das nur `ui.click`, `ui.set_value`, `ui.type`, `build.drag` und `build.pointer` nutzt, baut den Grundriss aus L-58 von Anfang bis Ende. Kein Schritt braucht einen echten Zeiger oder eine Taste. | Szenario `scripts/chain/` oder `crates/client/tests/` | Integration |

### Wand entfernen

| ID | Kriterium | Prüfweg | Stufe |
| --- | --- | --- | --- |
| L-17 | Raum aus L-11 gebaut. Werkzeug „Wand entfernen“, `build.drag {tool: "remove", points: [[2,2],[12,2]]}`. Stufe 1: `sent` ist `build.remove_wall` mit denselben Endpunkten. Stufe 2 (mit K): `query.build.plan` meldet drei Wandstücke und keinen Raum; die Raumfläche verschwindet aus `build.state.rooms`, und der Wandkörper ist nicht mehr gezeichnet. | Szenario | Integration |
| L-18 | Entfernen auf einer Stelle ohne Wand sendet kein Kommando und zeigt keinen Fehler-Toast. | Szenario | Integration |
| L-19 | Teilstück: Wand (2,2) bis (12,2), entfernt wird (5,2) bis (8,2). Stufe 1: `build.remove_wall` mit (5,2) und (8,2). Stufe 2 (mit K): zwei Wandstücke (2,2) bis (5,2) und (8,2) bis (12,2). | Szenario | Integration |

### Räume, Raumarten und Raumstile

| ID | Kriterium | Prüfweg | Stufe |
| --- | --- | --- | --- |
| L-20 | Die Auswahl der Raumarten zeigt genau die Einträge aus `content/rooms/`, in der Reihenfolge der Datei, je mit UiId `hud.build.room_kind.<id>`, Text-Schlüssel und Icon. Erwartet werden mindestens die neun Raumarten der Spec: Halle, Lager, Schalterraum, Büro, Pausenraum, Werkstatt, Technik, Kühlraum, gesicherter Raum. Der Client enthält keine eigene Liste der Raumarten (kommt eine zehnte Raumart in die Datendatei, erscheint sie ohne Codeänderung). | Unit-Test mit Testdaten (zehn Einträge); Szenario `ui.tree` | Schnell |
| L-21 | Raum aus L-11 vorhanden. `ui.click hud.build.room_kind.office`, dann `build.drag {tool: "room", points: [[7,6]]}` (ein Punkt im Raum). Stufe 1: `sent` ist `build.room_kind` mit dem Raum und der Raumart. Stufe 2 (mit K): `query.build.plan` meldet für den Raum die Raumart Büro. | Szenario | Integration |
| L-22 | Raumart auf einen Punkt außerhalb jedes Raums: kein Kommando, Hinweis mit Text-Schlüssel in `hud.build.hint`. | Szenario | Integration |
| L-23 | Raumstil sichtbar: Nach L-21 meldet `build.state.rooms[0]` die Bodenfarbe als Namen aus dem Stil der Raumart in `content/rooms/` (kein Hexwert im Client-Code), und zwei Räume mit verschiedenen Raumarten haben verschiedene Farbnamen. Ein Raum ohne Raumart hat die neutrale Farbe aus dem Stil. | Szenario: `build.state`; Unit-Test | Integration |
| L-24 | Farbe allein reicht nie: Jeder Raum trägt in der Welt eine Beschriftung mit Icon und Namen der Raumart und der Fläche in m² (Text aus `locales/`, Zahl über den Formatierer). `build.state.rooms[i].label` nennt Text-Schlüssel und Fläche; die Fläche ist gleich dem Wert aus `query.build.plan`. | Szenario (mit K); Bildmerkmal in L-58 | Integration |
| L-25 | Raumliste im Panel: `hud.build.rooms.<raum>` zeigt je Raum Raumart, Fläche und Etage. `ui.click` auf eine Zeile wechselt auf die Etage des Raums und setzt den Blickpunkt der Kamera in den Raum (`camera.state`). | Szenario | Integration |
| L-26 | Wird ein Raum durch `build.remove_wall` geöffnet, verschwinden Bodenfarbe, Beschriftung und Listenzeile spätestens zwei Bilder nach der Antwort des Spiels (`frames.wait {frames: 2}`, dann `build.state`). | Szenario (mit K) | Integration |

### Etagen und Etagenhöhe

| ID | Kriterium | Prüfweg | Stufe |
| --- | --- | --- | --- |
| L-27 | Standort mit einer Etage. `ui.click hud.build.floor.add`. Stufe 1: `sent` ist `build.floor` für Etage 1. Stufe 2 (mit K): `query.build.plan.floors` hat zwei Einträge, die neue mit 3 m Höhe (Standardwert aus den Daten). Die Etagenwahl zeigt `hud.build.floor.0` und `hud.build.floor.1`. | Szenario | Integration |
| L-28 | Vier Etagen vorhanden. `hud.build.floor.add` ist in `ui.tree` nicht aktiv, sein Tooltip nennt den Grund über einen Text-Schlüssel; ein `ui.click` darauf sendet kein Kommando. Die Obergrenze kommt aus den Daten oder der Abfrage, nicht als Zahl 4 aus dem Client-Code. | Szenario; Wächter (L-51) | Integration |
| L-29 | `ui.click hud.build.floor.1` macht Etage 1 aktiv: `build.state.floor` ist 1, das nächste `build.drag` ohne Angabe `floor` sendet `build.wall` mit Etage 1. | Szenario | Integration |
| L-30 | Etagenhöhe: `ui.set_value {id: "hud.build.floor.height", value: 6}` bei aktiver Etage 0. Stufe 1: `sent` ist `build.floor_height` mit Etage 0 und 6 m. Stufe 2 (mit K): `query.build.plan.floors[0].height_m` ist 6. | Szenario | Integration |
| L-31 | Grenzen der Höhe: Das Bedienelement nimmt nur ganze Meter; Mindest- und Höchstwert und Schrittweite stehen in `ui.tree` und stammen aus den Daten (Spec: Standard 3 m, in Schritten von 1 m bis 12 m). `ui.set_value` mit 13 und mit einem Wert unter dem Mindestwert sendet kein Kommando; der angezeigte Wert bleibt unverändert. | Szenario; Unit-Test | Schnell |
| L-32 | Hinweis auf Bandebenen: Bei 6 m Höhe zeigt `hud.build.floor.levels` den Wert 2 (zwei Bandebenen je 2,5 m), bei 3 m den Wert 1, bei 12 m den Wert 4. Die 2,5 m kommen aus den Daten des Rasters, nicht aus dem Client-Code. | Unit-Test; Szenario `ui.tree` | Schnell |
| L-33 | Sichtbarkeit der Etagen: Ist Etage n aktiv, sind die Wandkörper aller Etagen über n nicht gezeichnet, die der Etagen 0 bis n gezeichnet (`build.state.bodies` je Körper `floor` und `drawn`). Beim Verlassen des Baumodus sind wieder alle gezeichnet. (Verhalten hängt an Rückfrage 5.) | Szenario: `build.state` | Integration |
| L-34 | Höhenlage: Der Wandkörper einer Wand auf Etage 1 beginnt auf der Höhe der Summe der Höhen der Etagen darunter (Etage 0 mit 6 m: Unterkante 6,0 m über dem Boden des Grundstücks, Toleranz 0,01 m). | Szenario: `build.state.bodies` | Integration |

### Kostenanzeige

| ID | Kriterium | Prüfweg | Stufe |
| --- | --- | --- | --- |
| L-35 | Beim Ziehen einer Wand (Anfang gesetzt, `build.pointer` auf das Ende) zeigt eine Beschriftung an der Wand Länge und Kosten: `build.state.draft.label` nennt Länge und Betrag, und beide sind gleich den Werten aus `query.build.preview` für dasselbe Kommando, der Betrag auf den Hundertstel genau. Der Client rechnet keine Kosten selbst (kein Preis und keine Formel in `crates/client/src/build/`). | Szenario; Wächter (L-51) | Integration |
| L-36 | Schließt die gezogene Wand einen Raum, zeigt die Beschriftung zusätzlich die Fläche des entstehenden Raums in m², gleich dem Wert der Vorschau-Abfrage. Beispiel: letzter Zug von L-11 zeigt 80 m². | Szenario (mit K) | Integration |
| L-37 | Beträge laufen über den Geld-Formatierer von `engine/l10n`: Bei `--lang de` und `--lang en` unterscheidet sich der angezeigte Text von `hud.build.cost.draft` nur nach den Regeln des Formatierers; der Text-Schlüssel ist gleich. Zahlen stehen mit fester Ziffernbreite (`tnum`). | Szenario mit zwei Sprachen: `ui.tree` | Integration |
| L-38 | Summe vor dem Bestätigen: `hud.build.cost.total` zeigt die Summe aller noch nicht bestätigten Schritte; sie ist gleich der Summe der Einzelwerte aus `query.build.preview`. Nach drei Wänden zu je k Hundertsteln zeigt sie 3 × k. (Hängt an Rückfrage 2: Entwurf mit Bestätigen oder sofortiges Bauen.) | Szenario (mit K) | Integration |
| L-39 | Buchung erst beim Bestätigen: Vor `ui.click hud.build.confirm` ist der Kontostand in `query.firm.finances` unverändert; danach ist er um genau den Betrag aus `hud.build.cost.total` gesunken, und `hud.build.cost.total` zeigt 0. Kein Hundertstel entsteht oder verschwindet (`invariants.check` ohne Fund). | Szenario (mit K): `query.firm.finances`, `invariants.check` | Integration |
| L-40 | Zu wenig Geld: Spielstand mit Kontostand unter den Kosten des Entwurfs. `hud.build.cost.total` hat den Status „Fehler“ mit Icon und Text, `hud.build.confirm` ist nicht aktiv; `ui.click` darauf sendet kein Kommando. | Szenario (mit K) | Integration |
| L-41 | Abbrechen des Entwurfs: `ui.click hud.build.cancel` mit drei unbestätigten Wänden. Danach meldet `query.build.plan` den Stand vor dem Entwurf, der Kontostand ist unverändert, keine Wandkörper des Entwurfs sind gezeichnet. | Szenario (mit K) | Integration |
| L-42 | Tooltip mit Erklärung: `ui.hover hud.build.cost.total` zeigt die Posten, aus denen die Summe entsteht (je Posten Text-Schlüssel und Betrag), wie sie die Vorschau-Abfrage liefert. Die Summe der Posten ist gleich dem Gesamtbetrag. | Szenario: `ui.hover`, `ui.tree` | Integration |

### Prüfmarken

| ID | Kriterium | Prüfweg | Stufe |
| --- | --- | --- | --- |
| L-43 | Raum ohne Tür (L-11 ohne Öffnung). Erwartet (mit K): `hud.build.problems` listet genau die Probleme aus `query.build.check`, je Zeile mit UiId `hud.build.problems.<n>`, Code, Icon und Text aus dem Text-Schlüssel des Problems. Anzahl in der Liste gleich Anzahl in der Abfrage. | Szenario: `ui.tree`, `query.build.check` | Integration |
| L-44 | Zu jedem Problem ist in der Welt eine Marke am Ort des Problems gezeichnet: `build.state.marks` enthält je Problem einen Eintrag mit Code, Etage und Position; die Position weicht höchstens 0,5 m vom Ort aus der Abfrage ab. | Szenario | Integration |
| L-45 | Die vier Arten der Spec werden angezeigt, wenn die Abfrage sie liefert: Raum ohne Tür, Stelle ohne Weg für Personal, Ladetor ohne Zufahrt, Anlage in ungeeignetem Raum. Test mit vorgegebener Antwort der Abfrage (L allein): vier Probleme hinein, vier Zeilen und vier Marken heraus, jede mit ihrem Text-Schlüssel in DE und EN. Ein unbekannter Code erscheint mit seinem Code und dem Text-Schlüssel aus der Antwort und führt nicht zu einem Fehler. | Unit-Test im Client mit Testantwort | Schnell |
| L-46 | `ui.click hud.build.problems.<n>` wechselt auf die Etage des Problems und setzt den Blickpunkt der Kamera höchstens 1 m neben den Ort (`camera.state`). | Szenario | Integration |
| L-47 | Nach dem Beheben (Tür gesetzt per `cmd.send build.opening` oder über das Werkzeug aus L-62) verschwinden Zeile und Marke spätestens zwei Bilder nach der Antwort des Spiels; `hud.build.problems` zeigt den Leerzustand mit Status „in Ordnung“, Icon und Text. | Szenario (mit K) | Integration |
| L-48 | Marken auf anderen Etagen als der aktiven sind nicht gezeichnet, stehen aber in der Liste mit Angabe der Etage. | Szenario: `build.state.marks[i].drawn` | Integration |

### Wandkörper in Zielgröße

| ID | Kriterium | Prüfweg | Stufe |
| --- | --- | --- | --- |
| L-49 | Für jedes Wandstück aus `query.build.plan` ist genau ein Wandkörper gezeichnet: Anzahl in `build.state.bodies` (ohne Vorschau) gleich Anzahl der Wandstücke; Anfang und Ende je Körper gleich denen der Abfrage (Toleranz 0,01 m); Höhe gleich der Höhe seiner Etage; Dicke gleich dem Wert der Wandart aus `content/walls/` oder, solange dort keiner steht, einem Wert in `crates/client/world-style.ron`. Eine 45-Grad-Wand von (0,0) nach (5,5) hat einen Körper der Länge 7,07 m (Toleranz 0,01 m). | Szenario (mit K): `build.state`, `query.build.plan` | Integration |
| L-50 | Die Wandkörper nutzen nur Farben der Palette über Namen aus `world-style.ron` (helle Wand, Sockelton); die Vorschau, ungültige Wände und Prüfmarken nutzen Status-Farben über Namen. Kein Hexwert und kein `Color::srgb(...)` mit Zahlen in `crates/client/src/build/`. Sobald Spur M die Hülle liefert, lässt sich die Darstellung an einer Stelle austauschen: Die Wandkörper entstehen in genau einer Funktion oder einem Modul, das nur den Plan der Abfrage als Eingabe hat. | Wächter-Test `crates/guards/tests/ui.rs` erweitert auf `crates/client/src/build/`; Code-Durchsicht im Merge | Schnell |

### Feste Regeln der Oberfläche

| ID | Kriterium | Prüfweg | Stufe |
| --- | --- | --- | --- |
| L-51 | Keine festen Farben, Texte oder Spielwerte in `crates/client/src/build/`: `no_hard_coded_colors_or_texts` deckt den Ordner ab und ist grün. Zusätzlich enthält der Ordner keine Zahl für Preise, Höchstzahl der Etagen, Etagenhöhen, Ebenenhöhe oder Wandmaße (Wächter-Test mit Liste verbotener Literale oder Nachweis je Wert, aus welcher Abfrage oder Datendatei er kommt). | Wächter-Test in `crates/guards` | Schnell |
| L-52 | Alle Texte des Baumodus stehen als Schlüssel in `locales/de/chain_l.ftl` und `locales/en/chain_l.ftl`; `used_text_keys_exist_in_all_languages` und `every_ui_text_has_both_languages` sind grün. Kein Schlüssel der einen Sprache fehlt in der anderen. | Wächter-Tests in `crates/guards` | Schnell |
| L-53 | Pseudo-Sprache: Mit `--lang qps` hat im geöffneten Baumodus (Panel, Raumarten, Etagen, Kosten, Problemliste mit vier Einträgen, Vorlagenliste) kein Element in `ui.tree` das Kennzeichen „abgeschnitten“, und kein Element ragt aus seinem Panel. | Szenario: `--lang qps`, `ui.tree` | Integration |
| L-54 | Jedes bedienbare Element des Baumodus hat eine UiId: Im Entwicklermodus erscheint über den ganzen Ablauf von L-58 kein Logeintrag `E-UI-0001`, und `ui.tree.issues` ist leer. Die IDs sind in DE, EN und qps gleich (Vergleich der ID-Mengen aus drei Läufen). | Szenario: `log.tail`, `ui.tree` | Integration |
| L-55 | Der Client ändert Spielzustand nur über Kommandos: `client_does_not_depend_on_sim` bleibt grün; jedes Bedienelement des Baumodus trägt ein `Intent` (Spielkommando als JSON oder Client-Kommando). | Wächter-Test in `crates/guards` | Schnell |
| L-56 | Das Bau-Panel und die Raumliste überdecken zusammen höchstens 40 Prozent der Fensterfläche bei 1920 × 1080 und UI-Größe 100 Prozent (Summe der Rechtecke der sichtbaren Panels aus `ui.tree`). Bei UI-Größe 75 und 200 Prozent ist kein Element abgeschnitten. | Szenario: `--size 1920x1080`, `--scale`, `ui.tree` | Integration |
| L-57 | Status nie nur über Farbe: Kostenstatus, ungültige Vorschau, Problemzeilen und Prüfmarken haben in `ui.tree` je ein Icon und einen Text-Schlüssel. Prüfmarken in der Welt haben eine Form oder ein Icon, das sich von der Raumbeschriftung unterscheidet (Merkmal im Bild L-58). | Szenario: `ui.tree`; Bildmerkmal | Integration |

### Bildvergleich mit dem Vorbild (Abnahme B2)

| ID | Kriterium | Prüfweg | Stufe |
| --- | --- | --- | --- |
| L-58 | Szene „Baumodus“: Testwelt, fester Startwert, `world.daylight {hour: 12}`, `world.pause {paused: true}`. Per Skript gebaut: Außenwände (2,2), (30,2), (30,20), (2,20); Innenwände, die fünf Räume bilden, darunter eine 45-Grad-Wand; Raumarten Halle, Lager, Schalterraum, Büro, Pausenraum; Etage 0 mit 6 m Höhe; ein Raum bewusst ohne Tür; eine Wand als Vorschau im Zug. Kamera: `camera.set {preset: "street", focus auf Grundstücksmitte, yaw_deg: 45, pitch_deg: 45, distance_m: 60}`. Aufnahme mit Oberfläche über `screenshot` (sichtbares Fenster, 1920 × 1080) und ohne Oberfläche über die Fotokamera. Das Bild wird neben das Referenzbild „Baumodus“ gelegt. Das Referenzbild fehlt noch (Spur R, siehe „Fehlende Referenzbilder“); bis dahin dient `referenzen/logistik/02-sortierzentrum-innen.jpg` als Stilvorbild für Räume im Schnitt. | Bildvergleich; Skript in `scripts/chain/` oder `crates/client/tests/` | Lang |
| L-59 | Merkliste zu L-58, jeder Punkt ja oder nein: (1) Alle Wände stehen als Körper in voller Etagenhöhe, die Halle sichtbar doppelt so hoch wie ein 3-m-Raum derselben Szene, wenn dieser auf einer zweiten Aufnahme mit 3 m gebaut ist. (2) Jede der fünf Raumarten hat eine eigene Bodenfarbe aus der Palette, keine Fototextur. (3) Jeder Raum trägt Icon, Namen und Fläche. (4) Die Vorschau-Wand ist von gebauten Wänden unterscheidbar und trägt Länge und Kosten. (5) Am Raum ohne Tür steht eine Prüfmarke. (6) Das Bauraster ist auf dem Grundstück sichtbar. (7) Keine Wand steht außerhalb des Grundstücks. (8) Das Panel zeigt Werkzeuge, Raumarten, Etagenwahl, Summe und Problemliste. (9) Kein Text ist abgeschnitten. (10) Wände sind hell, der Sockelton dunkler, wie in `logistik/02`. | Bildvergleich mit Merkliste, Ergebnis je Punkt in der Abschlussmeldung | Lang |
| L-60 | Messbare Stellvertreter zur selben Szene: `build.state.bodies` meldet die erwartete Zahl an Wandkörpern (Zahl der Wandstücke des Skripts), `build.state.rooms` fünf Räume mit fünf verschiedenen Farbnamen, `build.state.marks` mindestens eine Marke mit dem Code „Raum ohne Tür“, `ui.tree` die Summe gleich `query.build.preview`. | Szenario | Integration |
| L-61 | Wiederholbarkeit: Dasselbe Skript erzeugt zweimal hintereinander Bilder der Fotokamera, die sich in höchstens 0,5 Prozent der Bildpunkte um mehr als 8 von 255 je Kanal unterscheiden (VORSCHLAG für die Schwelle; die Spec nennt nur „Abweichungen über einer Schwelle“). Nach Abnahme durch Keith wird das Bild als Vergleichsbild des Screenshot-Tests gespeichert. | Screenshot-Vergleich | Lang |

### Öffnungen und Außenflächen (unter Vorbehalt, siehe Rückfrage 1)

Der Parallelplan nennt für L nur „Wand ziehen, Raumstile, Etagen, Kostenanzeige, Prüfmarken“. Ohne Werkzeug für Öffnungen kann der Spieler im Client aber keinen Raum mit Tür bauen. Diese Kriterien gelten, wenn Keith Rückfrage 1 mit Ja beantwortet.

| ID | Kriterium | Prüfweg | Stufe |
| --- | --- | --- | --- |
| L-62 | Die Auswahl der Öffnungen zeigt genau die Einträge aus `content/walls/` (Spec: Tür, Fenster, Rolltor, Ladetor mit Rampe, Schaufenster), je mit UiId. `build.drag {tool: "opening", kind: "door", points: [[7,2]]}` auf einer Wand: Stufe 1: `sent` ist `build.opening` mit Wand, Stelle und Art. Stufe 2 (mit K): Die Öffnung steht in `query.build.plan`, der Wandkörper zeigt an der Stelle eine Aussparung oder einen abgesetzten Körper in der Breite der Öffnung aus den Daten. | Szenario | Integration |
| L-63 | Öffnung neben einer Wand (mehr als 0,5 m entfernt): kein Kommando, Hinweis mit Text-Schlüssel. | Szenario | Integration |
| L-64 | Außenflächen: `build.drag {tool: "yard", kind: <Eintrag>, points: [[x0,y0],[x1,y1]]}` sendet `build.yard` mit dem eingerasteten Rechteck; mit K steht die Fläche in `query.build.plan` und ist als Bodenfläche mit Farbnamen aus der Palette gezeichnet. Die Arten kommen aus den Daten (Spec: Hof, Stellplätze, Zufahrt, Zaun, Schranke, Pförtnerhaus, Containerstellfläche, Gleisanschluss). | Szenario | Integration |

### Vorlagen speichern und einfügen

| ID | Kriterium | Prüfweg | Stufe |
| --- | --- | --- | --- |
| L-65 | Gebäude aus L-58 gebaut. `ui.click hud.build.template.save`, `ui.type {id: "hud.build.template.name", text: "Testhalle"}`, `ui.click hud.build.template.save.confirm`. Erwartet (mit K): Die Vorlage erscheint in `hud.build.template.list.<id>` mit dem Namen; ihr Blaupausen-Text besteht `query.blueprint.check` mit `ok` an einer freien Stelle gleicher Größe. Ein leerer Name hält den Bestätigen-Knopf inaktiv; ein Name mit unerlaubten Zeichen wird mit `E-UI-0025` abgelehnt. | Szenario | Integration |
| L-66 | Die Liste zeigt neben den eigenen die mitgelieferten Vorlagen aus `content/blueprints/` (Spec nennt Postshop, Filiale, kleine Zustellhalle, Fuhrparkhof), je mit Text-Schlüssel für den Namen. Die Liste kommt aus der Abfrage oder den Daten, nicht aus dem Client-Code. | Szenario: `ui.tree`; Unit-Test mit Testdaten | Integration |
| L-67 | Einfügen: zweites leeres Grundstück gleicher Größe. `ui.click hud.build.template.list.<id>`, dann `build.drag {tool: "template", points: [[2,2]]}`, `ui.click hud.build.confirm`. Stufe 1: gesendet wird das Einfüge-Kommando des Blaupausen-Formats (`grid.apply_blueprint` oder der Name, den Spur 0 festlegt) mit Anker und Drehung. Stufe 2 (mit K): `query.build.plan` des zweiten Grundstücks hat dieselbe Zahl an Wänden, Räumen mit denselben Raumarten und Etagen mit denselben Höhen wie das erste. Die Kosten wurden einmal gebucht und entsprechen der Anzeige vor dem Bestätigen. | Szenario | Integration |
| L-68 | Vorschau vor dem Einfügen: Solange die Vorlage am Zeiger hängt, sind ihre Wände als Vorschaukörper gezeichnet, und `hud.build.cost.total` zeigt die Kosten des Einfügens. Drehen in 90-Grad-Schritten über `ui.click hud.build.template.rotate` ändert `build.state.draft.rot` um 1 und die Vorschau mit. | Szenario | Integration |
| L-69 | Konflikte: Grundstück, das 5 m schmaler ist als die Vorlage. Erwartet: `hud.build.problems` zeigt die Konflikte aus `query.blueprint.check` (Zellen außerhalb des eigenen Grunds), je mit Code, Icon und Text; die betroffenen Vorschaukörper sind als ungültig markiert (`build.state`). Ob Bestätigen dann gesperrt ist oder den passenden Teil baut, hängt an Rückfrage 6; in beiden Fällen entsteht keine Wand außerhalb des Grundstücks und kein Betrag wird für nicht Gebautes gebucht. | Szenario (mit K) | Integration |
| L-70 | Abbruch beim Einfügen (`hud.build.cancel`) sendet kein Kommando und entfernt alle Vorschaukörper. | Szenario | Integration |

### „Filiale automatisch ausstatten“

| ID | Kriterium | Prüfweg | Stufe |
| --- | --- | --- | --- |
| L-71 | Gemieteter leerer Laden gewählt. `hud.build.auto_fit` ist sichtbar und aktiv. `ui.click hud.build.auto_fit`: Stufe 1: `sent` ist `site.auto_fit` mit Standort (und Raum, falls das Kommando einen verlangt). Stufe 2 (mit K): `query.site.info` meldet die Rolle Annahme, und der Raster-Zustand des Ladens enthält mindestens einen Schalter und ein Regal. | Szenario | Integration |
| L-72 | Selbst gebauter Raum der Raumart Schalterraum gewählt: Knopf aktiv, Klick sendet `site.auto_fit` mit diesem Raum. | Szenario | Integration |
| L-73 | Gewählt ist ein Standort mit der Rolle Sortierung laut `query.site.info`, oder kein Raum und kein Laden: `hud.build.auto_fit` ist nicht aktiv (oder nicht sichtbar), der Tooltip nennt den Grund über einen Text-Schlüssel, ein `ui.click` sendet kein Kommando. | Szenario mit vorgegebener Antwort von `site.info`; Unit-Test | Schnell |
| L-74 | Vor dem Ausführen zeigt der Knopf oder ein Dialog die Kosten der Ausstattung (aus der Vorschau des Spiels); gebucht wird genau dieser Betrag (Kontostand vorher und nachher über `query.firm.finances`). Lehnt das Spiel ab (zu wenig Geld, Fläche zu klein), erscheint ein Toast mit dem `message_key` der Ablehnung, und nichts wird gebaut oder gebucht. | Szenario (mit K) | Integration |
| L-75 | Gemieteter Laden: Die Hülle ist fest. Die Werkzeuge Wand, Wand entfernen, Etage hinzufügen und Etagenhöhe sind nicht aktiv, mit Grund im Tooltip; `build.drag {tool: "wall"}` im Laden sendet kein Kommando. Der Knopf `hud.build.auto_fit` und der Wechsel in den Raster-Editor bleiben aktiv. | Szenario | Integration |

## Übergreifend

| ID | Kriterium | Prüfweg | Stufe |
| --- | --- | --- | --- |
| L-76 | Determinismus der Bedienung: Dasselbe Skript (L-58) zweimal gegen dieselbe Testwelt sendet dieselbe Folge von Kommandos, Feld für Feld gleich. Das Replay der Sitzung läuft über `replay.run` in `pp-headless` zweimal mit gleicher Prüfsumme (mit K). Der Client schickt keine Gleitkommazahlen in Kommandos: alle Längen, Punkte und Höhen in `build.*` sind ganze Zahlen. | Szenario; Replay mit Prüfsumme; Unit-Test über die Serialisierung | Integration |
| L-77 | Keine Wirkung ohne Kommando: Ein Durchlauf, der nur zieht und jedes Mal abbricht (zehn Wandzüge, zwei Vorlagen am Zeiger, Wechsel aller Etagen und Werkzeuge), lässt die Prüfsumme des Spielzustands unverändert und sendet null Kommandos. | Szenario: Zähler gesendeter Kommandos, Prüfsumme vorher und nachher | Integration |
| L-78 | Ausnutzbares: Doppeltes `ui.click hud.build.confirm` im selben Bild bucht den Entwurf genau einmal. Bestätigen nach Abbrechen bucht nichts. Wechsel des Standorts mit offenem Entwurf verwirft den Entwurf oder fragt nach (Dialog mit UiId), baut ihn aber nie auf dem anderen Standort. Nach jedem Fall `invariants.check` ohne Fund. | Szenario (mit K) | Integration |
| L-79 | Sackgassen: Aus jedem Zustand des Baumodus (Werkzeug aktiv, Wand halb gezogen, Vorlage am Zeiger, Dialog offen) führt `hud.build.cancel` gefolgt von `hud.build.close` in den Zustand von L-02. Kein Zustand lässt `ui.tree` ohne aktives Element zum Verlassen zurück. | Szenario über alle Zustände | Integration |
| L-80 | Bildrate: Szene L-58 mit 200 Wandstücken auf vier Etagen, Kamera wie L-58, 1920 × 1080. `perf.stats` des Clients über 600 Bilder mit Baumodus an und aus: `fps_mean` mit Baumodus mindestens 90 Prozent des Werts ohne (VORSCHLAG), `frame_ms_max` beim Ziehen einer Wand (60 Zeigerschritte über `build.pointer`) höchstens das Doppelte von `frame_ms_mean`. Beide Messreihen stehen in der Abschlussmeldung. | Messung über `perf.stats` | Lang |
| L-81 | Abfragelast: Während die Vorschau-Wand am Zeiger hängt und der Zeiger ruht, stellt der Client keine `query.build.preview` (0 Abfragen in 120 Bildern). Je Wechsel des eingerasteten Endpunkts höchstens eine Vorschau-Abfrage. Wandkörper werden nur neu gebaut, wenn sich der Plan geändert hat (Zähler in `build.state`). | Unit-Test oder Szenario mit Zählern | Integration |
| L-82 | Speicher: 50-mal Baumodus öffnen, zehn Wände ziehen, abbrechen, schließen. `memory_rss_bytes` aus `perf.stats` wächst vom 5. zum 50. Durchlauf um höchstens 5 MB (VORSCHLAG), und die Zahl der Entitäten in `world.stats` ist nach jedem Schließen gleich der vor dem ersten Öffnen. | Messung über `perf.stats`, `world.stats` | Lang |
| L-83 | Tickdauer: Spur L ändert keine Datei unter `crates/sim` oder `engine/buildkit`. Der Lasttest `pp-loadtest` und `perf.stats` von `pp-headless` zeigen vor und nach dem Merge dieselbe Tickdauer innerhalb der Messstreuung (Abweichung höchstens 3 Prozent); die Tickdauer in `world.stats` des Clients steigt bei offenem Baumodus nicht um mehr als 5 Prozent. | `pp-loadtest`, `perf.stats`, `world.stats` | Lang |
| L-84 | Zeitbudget der Tests: Alle Unit-Tests in `crates/client/src/build/` und die Wächter-Tests laufen zusammen in unter 5 Sekunden; jeder einzelne unter 1 Sekunde. Die Szenarien über den Steuerport laufen zusammen in unter 90 Sekunden und halten die Stufe Integration unter 5 Minuten; jeder Test hat ein Zeitlimit. Bildvergleich und Messungen laufen in der Stufe Lang. Keiner der Tests von L steht unter den zehn langsamsten der Stufe Schnell. | Testlauf mit cargo-nextest, Liste der langsamsten Tests | Schnell, Integration |
| L-85 | Logs ohne Fehler: Nach dem vollständigen Ablauf (L-58, L-65 bis L-75) liefert `errors.list` keinen Eintrag und `log.tail` keinen der Stufe Fehler; insbesondere kein `E-UI-0001` und kein `E-CLIENT-0015`. Abgelehnte Kommandos zählen nicht als Fehler. | Szenario: `errors.list`, `log.tail` | Integration |
| L-86 | Die neuen Skript-Methoden des Clients stehen in `rpc.methods` mit Beschreibung; `build.drag` in einem Stapel wird wie die anderen verzögerten Methoden mit `E-CLIENT-0005` abgelehnt, falls sie auf Bilder warten muss. `docs/specs/testschnittstelle-und-logs.md` nennt die Methoden. | Szenario: `rpc.methods`; Durchsicht | Integration |
| L-87 | Eintrag „Baumodus im Client“ in `docs/features.md` mit Wächter-Test: ein Test in `crates/client/tests/`, der über den Steuerport den Baumodus öffnet, eine Wand von (2,2) nach (12,2) zieht und das gesendete `build.wall` prüft (L-01 und L-06 Stufe 1). Der Skill `oberflaeche` nennt den Baumodus, seine Skript-Methoden und den Prüfweg; jeder dort genannte Pfad existiert. | Wächter-Test; Test der Anleitungen | Integration |

## Abnahme der Spur

Die Spur ist fertig, wenn:

1. **Allein abnehmbar (vor K):** L-01 bis L-23, L-25, L-27 bis L-33, L-45, L-50 bis L-57, L-65 bis L-73 und L-75 in Stufe 1 (gesendete Kommandos und Anzeige gegen vorgegebene Antworten) sowie L-76 erster Teil, L-77, L-79, L-81, L-84 bis L-87 grün sind.
2. **Mit K zusammengesteckt:** alle Kriterien mit dem Vermerk „mit K“ und Stufe 2 grün sind, insbesondere „Skript zieht Wand von A nach B, danach stimmt die Abfrage“ (L-06, L-11), Buchung erst beim Bestätigen (L-39) und Vorlage speichern und einfügen (L-65, L-67).
3. **Bild:** L-58 bis L-61 vorliegen und Keith das Bild neben dem Referenzbild abgenommen hat (Abnahme B2 „Bildvergleich mit dem Vorbild“).
4. **Leistung:** L-80 bis L-83 gemessen und in der Abschlussmeldung mit Vorher- und Nachher-Werten genannt sind.

Damit ist aus der Verprobung nachgewiesen: Station 0 „Bauen“ lässt sich auch über die Oberfläche bedienen (dieselben Kommandos wie in B1), Variante 10 (Postshop im gemieteten Laden und auf gekauftem Grundstück) ist im Client mit „Filiale automatisch ausstatten“ bedienbar, und die Zeile „Baumodus mit gezogenen Wänden und Raumstilen“ der Tabelle der Referenzbilder ist am Bild gemessen.

## Rückfragen an Keith

1. **Öffnungen und Außenflächen im Baumodus.** Der Parallelplan nennt für L nur Wand, Raumstile, Etagen, Kostenanzeige und Prüfmarken. Tür, Fenster, Tore (`build.opening`) und Hof, Stellplätze, Zaun (`build.yard`) nennt er für keine Client-Spur. Ohne sie lässt sich im Client kein Raum mit Tür bauen, und die Prüfmarke „Raum ohne Tür“ wäre dort nicht behebbar. Optionen: (a) L liefert einfache Werkzeuge für Öffnungen und Außenflächen mit (Kriterien L-62 bis L-64); (b) sie kommen später in einer eigenen Spur, bis dahin nur per Kommando. EMPFEHLUNG: (a), zumindest Öffnungen.
2. **Entwurf mit Bestätigen oder sofort bauen.** Die Spec sagt „Baukosten werden beim Bestätigen gebucht“, das Vorbild Software Inc. baut und bucht jede Wand sofort. Für die Abnahme zählt, wann der Kontostand sich ändert und ob Abbrechen alles zurücknimmt (L-38 bis L-41, L-78). Optionen: (a) Bausitzung mit Entwurf: gezogene Wände sind Entwurf, ein „Bestätigen“ bucht alles, „Abbrechen“ verwirft alles, Rückgängig und Wiederholen innerhalb der Sitzung wie im Raster-Editor; (b) jede Wand wird beim Loslassen gebaut und gebucht. EMPFEHLUNG: (a), gleich wie im Raster-Editor.
3. **Wie die Wand gezogen wird.** „Von Punkt zu Punkt“ lässt offen: (a) Ziehen mit gedrückter Taste je Wandstück; (b) Klick, Klick, Klick als fortlaufender Wandzug bis Doppelklick oder Esc; (c) zusätzlich ein Rechteck-Werkzeug, das wie in Software Inc. einen ganzen Raum mit vier Wänden aufzieht. EMPFEHLUNG: (b) und (c) zusammen; die Skript-Methode bildet beides ab.
4. **Kleinste Etagenhöhe.** „Standard 3 m, für Hallen in Schritten von 1 m bis 12 m“ nennt keine Untergrenze. Für L-31 zählt, welche Werte das Bedienelement anbietet. Optionen: (a) 3 bis 12 m; (b) auch niedriger, etwa 2,5 m passend zu einer Bandebene. EMPFEHLUNG: (a).
5. **Was man beim Bauen von den Etagen sieht.** Optionen: (a) Etagen über der aktiven sind ausgeblendet, darunter sichtbar, Dach im Baumodus aus (wie Software Inc.); (b) alles bleibt sichtbar, obere Etagen durchscheinend. EMPFEHLUNG: (a); L-33 ist so formuliert.
6. **Vorlage passt nicht ganz.** `sendungskette.md` sagt „zeigt der Editor die Konflikte“, `raster-editor.md` sagt „zeigt die Konflikte und baut den passenden Teil“. Für L-69 zählt, ob Bestätigen dann gesperrt ist. Optionen: (a) nur zeigen, Einfügen gesperrt, bis nichts mehr kollidiert; (b) Konflikte zeigen und auf Wunsch den passenden Teil bauen, mit den Kosten nur für diesen Teil. EMPFEHLUNG: (b) mit ausdrücklichem Knopf „passenden Teil bauen“.
7. **Was ein Raumstil im Bild ist.** Die Spec sagt „Raumart mit Stil“, ohne zu sagen, was man sieht. Für den Bildvergleich zählt es. Optionen: (a) Bodenfarbe je Raumart aus der Palette plus Icon, Name und Fläche im Raum; (b) zusätzlich Wandfarbe innen je Raumart; (c) der Spieler wählt Boden und Wand frei wie in Software Inc. EMPFEHLUNG: (a) jetzt, (b) wenn die echte Hülle von Spur M da ist.
8. **Bauen bei laufender Zeit.** Nicht geregelt ist, ob das Spiel im Baumodus weiterläuft. Für die Abnahme zählt es nur bei L-58 (Aufnahme mit angehaltener Ansicht). Optionen: (a) Zeit läuft weiter, der Spieler kann selbst pausieren; (b) Baumodus pausiert im Einzelspiel. EMPFEHLUNG: (a), weil es im Mehrspieler ohnehin so sein muss.

## Noch auszuarbeiten

- **Abfragen zum Bauzustand fehlen in der Spec.** Der Abschnitt „Kommandos, Events und Abfragen“ nennt `site.info`, aber keine Abfrage für Wände, Räume, Etagen, Öffnungen, Probleme und Kostenvorschau. Ohne sie ist weder die Anzeige noch der Nachweis „danach stimmt die Abfrage“ möglich. Vorschlag: Spur 0 nimmt `query.build.plan`, `query.build.preview` und `query.build.check` auf (Namen frei), mit Beispiel-JSON im Katalog.
- **Felder der `build.*`-Kommandos.** Für L zählt: Wie ein Wandstück benannt wird (zwei Punkte in Grundstücksmetern oder Rasterpositionen der Kugel, Etage), ob Wände eine Art aus `content/walls/` tragen, wie ein Raum für `build.room_kind` benannt wird (Raum-ID oder Punkt im Raum), ob `site.auto_fit` einen Raum verlangt. Die Kriterien nennen deshalb nur Inhalte, keine Feldnamen.
- **Bezugssystem der Koordinaten.** `lot.drag` rechnet in Metern ab dem Rasterursprung der Stadt, die Kriterien hier in Grundstücksmetern. Spur 0 sollte eines festlegen; Grundstücke über einer Naht des Kugelrasters brauchen eine Regel (vergleiche `blueprint.lots`).
- **Ablehnungscodes des Bauens.** Die Spec nennt für `build.*` keine Ablehnungen (fremder Grund, Wand außerhalb, Überschneidung, zu viele Etagen, Höhe außerhalb, kein Geld, Hülle fest im Mietladen). L zeigt sie nur an, braucht aber Code und Text-Schlüssel je Fall.
- **Kostenformel.** Offen ist, ob Wandkosten von der Etagenhöhe abhängen, wie die Länge einer 45-Grad-Wand zählt (7,07 m oder gerundet), ob Raumkosten je m² beim Schließen des Raums oder beim Setzen der Raumart anfallen und was ein Abriss erstattet. L zeigt nur, was die Vorschau liefert; die Regeln gehören zu Spur K.
- **Codes der Prüfung.** Die vier Probleme der Spec haben noch keine Codes und Text-Schlüssel und keine Angabe, wo ihr Ort liegt (Raum, Stelle, Tor, Bauteil). Für L-44 braucht die Abfrage je Problem Etage und Position.
- **Kostenanzeige „an der Wand“ und Screenshots.** Die Fotokamera der Weltansicht zeigt keine Oberfläche; ein Bild mit Panel braucht `screenshot` mit sichtbarem Fenster und scheitert bei gesperrtem Bildschirm (`E-CLIENT-0007`). Für den nächtlichen Bildvergleich sollte festgelegt werden: Beschriftungen an der Wand und Prüfmarken sind Weltobjekte (auf dem Bild der Fotokamera sichtbar), das Panel wird über `ui.tree` geprüft.
- **Steuerport des Clients.** `query.*`, `cmd.send`, `log.tail` und `errors.list` sind laut Spec auch im Client vorgesehen, im Code des Steuerports aber nicht registriert. Für Szenarien, die bedienen und abfragen, sollten sie dort verfügbar sein.
- **Benannte Kamera für den Baumodus.** Die Spec der Testschnittstelle kennt `sorting_center` als künftige Voreinstellung. Vorschlag: eine Voreinstellung `build_site`, die auf das gewählte Grundstück zielt, damit Bilder wiederholbar sind.
- **Übergang zum Raster-Editor.** Wie der Spieler vom Ziehen der Hülle zum Setzen der Anlagen wechselt (gleiches Panel mit Reiter oder eigenes Werkzeug) und wie die „Ebenen“ des Raster-Editors (2,5 m) zur Etagenwahl stehen, ist nicht beschrieben.
- **Dach, Treppen, Aufzüge.** Das Dach entsteht von selbst; ob L es im Baumodus zeigt oder ausblendet, steht nirgends (Rückfrage 5). Treppen und Aufzüge nennt die Spec unter Etagen, aber weder als Kommando noch als Bauteil einer Spur.
- **Rückgängig und Wiederholen.** Der Raster-Editor verlangt es ohne Grenze innerhalb einer Bausitzung; für das freie Bauen steht nichts dazu. Hängt an Rückfrage 2.
- **Größe der Wandkörper.** „Einfache Wandkörper in Zielgröße“ nennt keine Wanddicke. Vorschlag: Wert je Wandart in `content/walls/`, bis dahin ein Wert in `crates/client/world-style.ron`.
- **Schwelle des Bildvergleichs.** `testschnittstelle-und-logs.md` nennt „Abweichungen über einer Schwelle“ ohne Zahl; L-61 nutzt einen Vorschlag.

## Fehlende Referenzbilder

Unter referenzen/ liegt kein Bild zum Baumodus. Die Spec führt es in der Tabelle „Welt, Kamera und Referenzbilder“ bereits als „fehlt, neu erzeugen“ (Spur R). Die Nummer vergibt Spur R; der Dateiname ist ein Vorschlag.

| Motiv | Beschreibung (was zu sehen ist, Tageszeit Mittag) | Zoombereich | Stilreferenz | Zielordner und Dateiname | Kriterien-IDs |
| --- | --- | --- | --- | --- | --- |
| Baumodus mit gezogenen Wänden und Raumstilen | Schrägsicht von oben (45 Grad) auf ein eigenes Grundstück im Gewerbegebiet, darauf ein Gebäude im Bau ohne Dach: helle Wände mit dunklerem Sockel als einfache Körper, fünf bis sechs Räume mit je eigener einfarbiger Bodenfläche aus der Palette (Halle doppelt so hoch wie Büro und Pausenraum), eine Wand im 45-Grad-Winkel, eine Wand gerade im Zug als durchscheinende Vorschau mit Maß- und Kostenschild, sichtbares Bauraster auf dem Boden, ein Raum ohne Tür mit Warnmarke, eine Tür und ein Ladetor. Keine Fototexturen, keine Schrift im Bild außer Platzhaltern für Schilder. Mittag, klare Schatten. | Straße (Abstand rund 60 m) | `referenzen/logistik/02-sortierzentrum-innen.jpg` (Räume im Schnitt, Wand- und Bodentöne), Umgebung nach `referenzen/stadtbild/02-industriegebiet.jpg` | `referenzen/logistik/06-baumodus-waende-raumstile.jpg`, Original `referenzen/originale/logistik/06-baumodus-waende-raumstile.png` | L-58, L-59, L-61 |
