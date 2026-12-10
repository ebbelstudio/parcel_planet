# Abnahmekriterien Spur K: Bauen im Spiel

Stand: 10.12.2026. Grundlage: docs/specs/sendungskette.md (Abschnitte „Grundsätze“ 1, 5 und 9, „Firmen und die Staatspost“ Punkt „Start“, „Annahme“ Tabelle der drei Wege, „Freies Bauen“, „Geld“, „Kommandos, Events und Abfragen“, „Daten“, „Verprobung“ Station 0 und Variante 10, „Bauabschnitte“ B1, „Parallelplan“ Zeile K, „Entscheidungen vom 10.12.2026“), dazu docs/specs/raster-editor.md, docs/konzepte/grundstueckskauf.md, docs/konzepte/bauraster.md, `engine/blueprint`, `balance/land.ron`.

## Umfang

Spur K macht das freie Bauen im Spiel wirksam: Sie füllt die Rümpfe der Kommandos `build.wall`, `build.remove_wall`, `build.room_kind`, `build.opening`, `build.floor`, `build.yard`, `build.floor_height` und `site.auto_fit` in `crates/sim/src/chain/build.rs`, prüft Besitz und Miete, bucht die Baukosten, leitet die Rollen eines Standorts aus seinem Inhalt ab, speichert und fügt Blaupausen und Vorlagen mit Hülle und Anlagen ein und liefert die mitgelieferten Blaupausen in `content/blueprints/`. Die Geometrie (Einrasten, Raumerkennung, Etagen, Öffnungen, Prüfregeln) rechnet `engine/buildkit` aus Spur J; K ruft sie nur auf. Bauabschnitt ist B1, Nachweis sind Station 0 des Hauptlaufs und der Bau-Teil von Variante 10.

Nicht zu Spur K gehören: die Geometrielogik selbst (J), das Mieten und Schließen von Flächen `site.rent` und `site.close`, Schalter, Lager und Stellen im Betrieb (B), der Baumodus im Client (L), das Aussehen der Hülle, des Dachs und der Bauteile (M), das Setzen des Startnetzes in der Weltgenerierung (O), mietbare Läden und Terminalflächen in der Stadt (P).

## Voraussetzungen

| Von | Was Spur K braucht |
| --- | --- |
| Spur 0 | Namen und Felder der Kommandos `build.*` und `site.auto_fit`, der zugehörigen Events und Ablehnungen, der Abfrage `site.info`; Rumpf `sim/chain/build.rs`; Einhängepunkt in Tick, Kommandos und Abfragen; leere Datendateien `content/rooms/`, `content/walls/`, `content/blueprints/` mit Schema; `locales/de/chain_k.ftl` und `locales/en/chain_k.ftl`; Gerüst `engine/buildkit`. Fehlende Namen (siehe „Noch auszuarbeiten“) ergänzt der Thread der Spur 0. |
| Spur J | `engine/buildkit`: Einrasten von Wänden, Raumerkennung, Etagen mit Höhe, Öffnungen, Prüfregeln mit Code. K testet bis zur Lieferung gegen die Schnittstelle aus Spur 0. |
| Spur J | Datensätze in `content/rooms/` (Raumarten mit Kosten je m², erlaubte Anlagen) und `content/walls/` (Wandarten, Öffnungen mit Kosten je Meter). |
| Spur B und Raster-Editor | Bauteile in `content/grid_parts/` mit Aufgabe für Schalter, Regal, Packstationsmodul, Briefkasten; die `grid.*`-Kommandos zum Setzen von Anlagen (siehe „Noch auszuarbeiten“ Punkt 1). |
| Spur B | Standort als Datentyp, gemietete Fläche als Standort (`site.rent`). Für die Abnahme von K kommt die gemietete Fläche fertig aus dem Spielstand T2. |
| vorhanden in main | `lot.buy`, `query.lot.preview`, `query.firm.lots`, `query.blueprint.check`, `query.blueprint.lots`, `query.blueprint.parcels`, `query.firm.finances`, `query.money.supply`, `money.transferred`, `invariants.check`, `replay.run`, `perf.stats`. |

**Testwelten** (Dateinamen sind VORSCHLAG, anzulegen von Spur 0 unter `content/setups/` oder als Spielstand; fester Startwert 1, Start am Mittag):

| Kürzel | Inhalt |
| --- | --- |
| T1 „leeres Grundstück“ (`chain_build_lot`) | eine Stadt mit 300 Einwohnern; Firma 1 (Spieler) mit Startkapital aus dem Setup und einem gekauften, ebenen, leeren Grundstück von 96 × 64 m mit Straße in höchstens 40 m Abstand; Firma 2 mit einem eigenen Grundstück daneben; kein Gebäude, keine Anlage. |
| T2 „gemieteter Laden“ (`chain_build_shop`) | wie T1, zusätzlich hat Firma 1 einen leeren Laden im Erdgeschoss gemietet (Standort mit fester Hülle, keine Anlagen). Die Grundfläche des Ladens steht in `site.info`. |
| T3 „Grundstück am Kai“ (`chain_build_quay`) | Hafenstadt; Firma 1 besitzt ein leeres Grundstück an der Kaikante (Terminalfläche). |
| T4 „Staatspost baut“ (`chain_build_state_post`) | ein Staat mit Hafen; die Staatspost als Firma mit Startkapital und je einem leeren eigenen Grundstück für Postshop, Standort mit Sortierung, Standort für die Zustellung und Hafenterminal; Firma 1 (Spieler) mit gleich großen leeren Grundstücken in gleicher Lage (gleicher Höhenunterschied 0). |

Alle Geldwerte sind ganze Hundertstel Coins. „Abfrage Baustand“ meint `site.info` oder die unter „Noch auszuarbeiten“ Punkt 2 vorgeschlagene Abfrage `build.info`.

## Kriterien

### Grundstück und Baurecht

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| K-01 | T1. Firma 1 sendet `build.wall` mit beiden Endpunkten innerhalb ihres Grundstücks. Das Kommando wird angenommen, das Ergebnis enthält ein Event mit Ursache (das Kommando), und die Abfrage Baustand nennt genau ein Wandstück mit diesen Endpunkten. | Szenario `cmd.send`, `query.site.info` | Schnell |
| K-02 | T1. Firma 1 sendet `build.wall` mit mindestens einem Endpunkt außerhalb ihres Grundstücks (auf freiem Land und auf dem Grundstück von Firma 2). Beide Kommandos werden abgelehnt (Code VORSCHLAG `build.wall.not_on_own_land`), kein Event, Kontostand und Baustand unverändert. | Szenario `cmd.send`, `query.firm.finances` | Schnell |
| K-03 | T1. Firma 2 sendet `build.wall`, `build.remove_wall`, `build.room_kind`, `build.opening`, `build.floor`, `build.floor_height`, `build.yard` und `site.auto_fit` auf das Grundstück oder den Standort von Firma 1. Jedes Kommando wird abgelehnt (Code VORSCHLAG `<kommando>.not_owner`), der Zustand bleibt gleich (Prüfsumme vor und nach den acht Kommandos identisch). | Unit-Test in `sim` (`chain/build.rs`) | Schnell |
| K-04 | T1. Jedes der acht Kommandos mit unbekannter Firma, unbekanntem Standort, unbekannter Stadt, unbekannter Wandart, Raumart, Öffnungsart oder Hofart wird mit eigenem Ablehnungscode und Text-Schlüssel abgelehnt und führt nie zu einem Absturz (`errors.list` bleibt leer). | Unit-Test, tabellengetrieben | Schnell |
| K-05 | T1. Die erste angenommene Bauhandlung auf einem Grundstück legt genau einen Standort an, der in `query.site.info` und `query.firm.network` mit Firma, Stadt und Grundstück erscheint. Weitere Bauhandlungen auf demselben Grundstück legen keinen zweiten Standort an. | Szenario `cmd.send`, `query.firm.network` | Schnell |

### Wände (`build.wall`, `build.remove_wall`)

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| K-06 | T1. `build.wall` mit Endpunkten auf ganzen Metern in den Richtungen 0, 45, 90 und 135 Grad zum Bauraster (je ein Stück) wird angenommen. Die gespeicherten Endpunkte sind ganze Meter ohne Nachkommaanteil. | Unit-Test | Schnell |
| K-07 | T1. `build.wall` von (0, 0) nach (5, 2) Metern (freier Winkel) wird abgelehnt (Code VORSCHLAG `build.wall.bad_angle`). Ein Wandstück der Länge 0 wird abgelehnt (VORSCHLAG `build.wall.zero_length`). | Unit-Test | Schnell |
| K-08 | T1. Ein Wandstück, das deckungsgleich auf einem vorhandenen Wandstück derselben Etage liegt, wird abgelehnt (VORSCHLAG `build.wall.overlap`) und kostet nichts. | Unit-Test | Schnell |
| K-09 | T1. Die Kosten eines Wandstücks sind Länge in Metern mal `cost_per_m` der Wandart aus `content/walls/` (Feldname nach Schema der Spur J). Für ein gerades Stück von 10 m gilt genau 10 × Wert. Für diagonale Stücke gilt die Rundungsregel aus „Rückfragen“ Punkt 3; der Test rechnet mit derselben ganzzahligen Formel und ohne Gleitkommazahl. | Unit-Test gegen Datenwert | Schnell |
| K-10 | T1 mit einem geschlossenen Raum 8 × 6 m. `build.remove_wall` auf ein Wandstück des Raums wird angenommen. Danach nennt die Abfrage Baustand das Wandstück nicht mehr und den Raum nicht mehr (der Wandzug ist offen). | Szenario `cmd.send`, Abfrage Baustand | Schnell |
| K-11 | T1. `build.remove_wall` auf ein Wandstück, das es nicht gibt, wird abgelehnt (VORSCHLAG `build.remove_wall.unknown_wall`). | Unit-Test | Schnell |
| K-12 | T1 mit einem Raum, in dem ein Bauteil aus `content/grid_parts/` steht. `build.remove_wall` auf eine Wand dieses Raums führt genau zu dem Verhalten aus „Rückfragen“ Punkt 5 (EMPFEHLUNG: Ablehnung mit VORSCHLAG `build.remove_wall.room_in_use`, solange Anlagen im Raum stehen). In keinem Fall bleibt ein Bauteil in einem Raum, dessen Raumart es nicht erlaubt, ohne dass die Prüfung es meldet. | Unit-Test | Schnell |

### Räume und Raumarten (`build.room_kind`)

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| K-13 | T1. Vier `build.wall` schließen ein Rechteck von 8 × 6 m. Danach nennt die Abfrage Baustand genau einen Raum mit Fläche 48 m². Nach nur drei der vier Wände gibt es keinen Raum. | Szenario `cmd.send`, Abfrage Baustand | Schnell |
| K-14 | T1 mit dem Raum aus K-13. `build.room_kind` setzt nacheinander jede Raumart aus `content/rooms/` (laut Spec: Halle, Lager, Schalterraum, Büro, Pausenraum, Werkstatt, Technik, Kühlraum, gesicherter Raum). Jedes Kommando wird angenommen, die Abfrage nennt die neue Raumart. Ein Wächter-Test prüft, dass `content/rooms/` genau diese neun Raumarten enthält. | Unit-Test, Wächter-Test in `crates/guards` | Schnell |
| K-15 | T1. `build.room_kind` auf einen Raum, den es nicht gibt, oder auf eine Stelle ohne geschlossenen Wandzug wird abgelehnt (VORSCHLAG `build.room_kind.no_room`). | Unit-Test | Schnell |
| K-16 | T1 mit dem Raum aus K-13. Die Kosten der Raumart sind Fläche in m² mal `cost_per_m2` der Raumart aus `content/rooms/`: bei 48 m² genau 48 × Wert. | Unit-Test gegen Datenwert | Schnell |
| K-17 | T1 mit dem Raum aus K-13 als „Lager“. Wechsel der Raumart auf „Kühlraum“ und zurück: Die gebuchten Beträge folgen der Regel aus „Rückfragen“ Punkt 4, und nach dem Hin und Zurück ist der Kontostand der Firma nie höher als vorher. | Unit-Test | Schnell |
| K-18 | T1 mit einem Schalterraum, in dem ein Schalter steht. `build.room_kind` auf eine Raumart, deren erlaubte Anlagen (Daten in `content/rooms/`) den Schalter nicht enthalten, wird abgelehnt (VORSCHLAG `build.room_kind.parts_not_allowed`) oder nach „Rückfragen“ Punkt 5 angenommen und von der Prüfung als „Anlage in ungeeignetem Raum“ gemeldet. Genau eines von beiden, festgelegt nach Keiths Antwort. | Unit-Test | Schnell |
| K-19 | T1. Ein Bauteil wird per `grid.place` in einen Raum gesetzt, dessen Raumart es laut `content/rooms/` nicht erlaubt. Die Prüfung (K-43) meldet dafür den Code „Anlage in ungeeignetem Raum“. Welche Bauteile erlaubt sind, liest der Code nur aus den Daten: Ein Test ändert die Liste in einer Testdatei und erhält das umgekehrte Ergebnis. | Unit-Test mit Testdaten | Schnell |

### Etagen und Etagenhöhe (`build.floor`, `build.floor_height`)

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| K-20 | T1 mit einem Raum. `build.floor` legt die Etagen 2, 3 und 4 an (je angenommen). Die fünfte Etage wird abgelehnt (VORSCHLAG `build.floor.too_many`). Die Obergrenze 4 steht als Wert in den Daten (`content/` oder `balance/`), nicht im Code. | Unit-Test, Wächter-Test „keine Spielwerte im Code“ | Schnell |
| K-21 | T1. Eine neu angelegte Etage hat ohne weiteres Kommando die Höhe 3 m (Standardwert aus den Daten). | Unit-Test | Schnell |
| K-22 | T1. `build.floor_height` mit 3, 4, 5, 6, 7, 8, 9, 10, 11 und 12 m wird je angenommen und in der Abfrage Baustand gemeldet. 2 m, 13 m und jeder nicht ganzzahlige Wert werden abgelehnt (VORSCHLAG `build.floor_height.out_of_range`). Untergrenze, Obergrenze und Schritt stehen in den Daten. | Unit-Test, tabellengetrieben | Schnell |
| K-23 | T1. Die Zahl der Anlagen-Ebenen einer Etage ist Etagenhöhe geteilt durch 2,5 m, abgerundet (gerechnet in Dezimetern: Höhe in dm / 25): 3 m ergibt 1, 5 m ergibt 2, 6 m ergibt 2, 8 m ergibt 3, 10 m ergibt 4, 12 m ergibt 4. `grid.place` auf Ebene 2 wird in einer 6-m-Etage angenommen und in einer 3-m-Etage abgelehnt. | Unit-Test | Schnell |
| K-24 | T1 mit einer 6-m-Etage, in der ein Bauteil auf Ebene 2 steht oder ein Bauteil mit `levels: 2` (z. B. `chute_sorter`). `build.floor_height` auf 3 m wird abgelehnt (VORSCHLAG `build.floor_height.parts_too_high`), nichts wird gebucht. | Unit-Test | Schnell |
| K-25 | T1. Kosten: Eine Wand in einer Etage mit Höhe h kostet nach der Regel aus „Rückfragen“ Punkt 3 (EMPFEHLUNG: Kosten je Meter Länge und je Meter Höhe, also 12 m hoch = viermal 3 m hoch). `build.floor_height` von 3 auf 6 m bucht genau die Differenz für alle Wände der Etage. | Unit-Test gegen Datenwert | Schnell |
| K-26 | T1. `build.floor` für eine obere Etage ohne tragende Etage darunter (keine Wand und kein Raum in der Etage darunter) wird abgelehnt (VORSCHLAG `build.floor.no_support`). Das Entfernen einer Etage, auf der eine weitere steht oder in der Anlagen stehen, wird abgelehnt. | Unit-Test | Schnell |

### Öffnungen (`build.opening`)

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| K-27 | T1 mit einer Wand von 10 m. `build.opening` setzt je eine Tür, ein Fenster, ein Rolltor, ein Ladetor mit Rampe und ein Schaufenster (alle Öffnungsarten aus `content/walls/`). Jedes wird angenommen und erscheint in der Abfrage Baustand mit Art, Wand und Lage in ganzen Metern. Ein Wächter-Test prüft, dass `content/walls/` genau diese fünf Öffnungsarten enthält. | Unit-Test, Wächter-Test | Schnell |
| K-28 | T1. Eine Öffnung, die über das Ende ihrer Wand hinausragt, sich mit einer anderen Öffnung überschneidet oder höher ist als die Etage, wird abgelehnt (VORSCHLAG `build.opening.no_space`). Eine Öffnung auf einer Wand, die es nicht gibt, wird abgelehnt (`build.opening.unknown_wall`). | Unit-Test | Schnell |
| K-29 | T1. Die Kosten einer Öffnung sind der Datenwert der Öffnungsart aus `content/walls/` (je Stück oder je Meter Breite nach Schema der Spur J). Der gebuchte Betrag ist genau dieser Wert. | Unit-Test gegen Datenwert | Schnell |
| K-30 | T1. Ein Ladetor in einer Außenwand ohne Andockfläche und ohne Zufahrt außen wird angenommen, die Prüfung (K-43) meldet „Ladetor ohne Zufahrt“. Nach `build.yard` mit Andockfläche und Zufahrt bis zur Straße meldet die Prüfung den Fund nicht mehr. | Szenario `cmd.send`, Prüfabfrage | Schnell |
| K-31 | T1. Ein Ladetor oder Rolltor in einer oberen Etage (Etage 2 bis 4) wird abgelehnt (VORSCHLAG `build.opening.not_ground_floor`). | Unit-Test | Schnell |

### Außenflächen (`build.yard`)

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| K-32 | T1. `build.yard` setzt je eine Fläche oder ein Element jeder Art: Hof, Stellplätze, Zufahrt, Zaun, Schranke, Pförtnerhaus, Containerstellfläche, Gleisanschluss. Jedes wird angenommen und erscheint in der Abfrage Baustand mit Art und Rechteck oder Linienzug in ganzen Metern. Die Arten und ihre Kosten stehen in den Daten. | Unit-Test, tabellengetrieben | Schnell |
| K-33 | T1. `build.yard` außerhalb des eigenen Grundstücks, über einem Raum oder über einer vorhandenen Außenfläche anderer Art wird abgelehnt (VORSCHLAG `build.yard.not_on_own_land`, `build.yard.occupied`). | Unit-Test | Schnell |
| K-34 | T1. Eine Zufahrt gilt als angeschlossen, wenn sie die Grundstücksgrenze an einer Seite erreicht, an der laut `query.lot.preview` oder `query.city.streets` eine Straße in höchstens `road_near_m` (aus `balance/land.ron`) liegt. Die Abfrage Baustand nennt je Zufahrt `connected: true` oder `false`. Ein Stellplatz und eine Zapfsäule ohne angeschlossene Zufahrt werden von der Prüfung als „Anlage ohne Zufahrt“ gemeldet. | Szenario, Prüfabfrage | Schnell |
| K-35 | T1 (kein Gleis in der Nähe). Ein Gleisanschluss wird angenommen und von der Prüfung als nicht angeschlossen gemeldet, oder abgelehnt. Welches von beiden gilt, steht in „Noch auszuarbeiten“ Punkt 6; der Test prüft die dort festgelegte Fassung. | Unit-Test | Schnell |

### Kosten und Buchung

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| K-36 | T1. Vor dem Bestätigen liefert die Kostenvorschau (VORSCHLAG Abfrage `build.preview`, oder Feld `cost_cents` im Ergebnis jedes `build.*`-Kommandos) die Summe aller noch nicht gebuchten Bauhandlungen. Beim Bestätigen (VORSCHLAG Kommando `build.confirm`, siehe „Rückfragen“ Punkt 1) entsteht genau ein Event `money.transferred` je Empfängerkonto mit der Firma als Zahler, dem Betrag der Vorschau und der Ursache „Bau“ mit Verweis auf den Standort. `query.firm.finances` zeigt den Kontostand genau um diesen Betrag niedriger. | Szenario `cmd.send`, `events.poll`, `query.firm.finances` | Schnell |
| K-37 | T1. Zwischen der ersten Bauhandlung und dem Bestätigen ändert sich der Kontostand der Firma nicht. Nach einem Abbruch (VORSCHLAG `build.cancel`) ist der Baustand gleich dem Stand vor der ersten unbestätigten Handlung und es gibt kein `money.transferred`. | Szenario | Schnell |
| K-38 | T1, Kontostand der Firma per Testwelt auf 1.000 Hundertstel gesetzt. Ein Bau mit höheren Kosten wird beim Bestätigen abgelehnt (VORSCHLAG `build.confirm.insufficient_funds`), nichts wird gebaut, nichts gebucht. | Unit-Test | Schnell |
| K-39 | T1. Nach einer Folge aus 50 Bau- und Abrisskommandos (fest im Test, mit Bestätigen) meldet `invariants.check` keinen Fund, `query.money.supply` zeigt dieselbe Geldmenge wie vorher, und die Summe aller `money.transferred` der Firma mit Ursache „Bau“ ist gleich der Abnahme ihres Kontostands. Das Empfängerkonto ist das aus „Rückfragen“ Punkt 2. | Szenario, Selbstprüfung `invariants.check` | Schnell |
| K-40 | T1. Ausnutzbares: Bauen und sofort wieder Abreißen desselben Gebäudes, hundertmal wiederholt, erhöht den Kontostand der Firma nie über den Ausgangswert (Erstattung nach „Rückfragen“ Punkt 4 höchstens gleich dem gezahlten Betrag). | Unit-Test | Schnell |
| K-41 | Grundstück mit Höhenunterschied größer 0 (Testwelt mit einem zweiten, geneigten Grundstück von Firma 1). Beim ersten bestätigten Bau werden die Planierkosten gebucht, die `query.lot.preview` für dieses Grundstück geschätzt hat (`levelling_cents_per_m3` aus `balance/land.ron`), genau einmal je Grundstück; weitere Bauten auf demselben Grundstück buchen sie nicht erneut. Gilt nur, wenn Keith „Rückfragen“ Punkt 6 so entscheidet. | Unit-Test | Schnell |
| K-42 | T1. Für jede Kostenart (Wand, Öffnung, Raumart, Außenfläche, Bauteil) ändert ein Test den Datenwert in einer Testdatei auf das Doppelte und erhält genau den doppelten gebuchten Betrag. In `sim/chain/build.rs` steht keine Zahl für Preise, Grenzen oder Höhen. | Unit-Test mit Testdaten, Wächter-Test in `crates/guards` | Schnell |

### Prüfung des Baus

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| K-43 | T1. Die Prüfung ist über die Testschnittstelle abrufbar (VORSCHLAG Feld `problems` in `query.site.info` oder Abfrage `build.check`). Jeder Fund hat einen Code, einen Text-Schlüssel und die Stelle (Etage, Raum, Wand oder Bauteil, Koordinaten in Metern). Ein leerer, fehlerfreier Bau liefert eine leere Liste. | Szenario `query.site.info` | Schnell |
| K-44 | T1. Je ein Bau mit genau einem Fehler liefert genau einen Fund der passenden Art: (a) Raum ohne Tür, (b) Stelle ohne Weg für Personal (Schalter in einem Raum, der nur über einen Raum ohne Tür erreichbar ist), (c) Ladetor ohne Zufahrt, (d) Anlage in ungeeignetem Raum. Nach Behebung des Fehlers (Tür setzen, Zufahrt bauen, Bauteil entfernen) ist die Liste leer. | Unit-Test, vier Fälle | Schnell |
| K-45 | Für jeden Prüfcode gibt es den Text-Schlüssel in `locales/de/chain_k.ftl` und `locales/en/chain_k.ftl`; die Schlüsselprüfung von `engine/l10n` meldet keinen fehlenden Schlüssel. | Wächter-Test (Schlüsselprüfung) | Schnell |
| K-46 | T1. Ein Bau mit Prüffunden lässt sich bestätigen oder nicht, nach der Regel aus „Noch auszuarbeiten“ Punkt 5 (VORSCHLAG: Bestätigen ist erlaubt, Funde bleiben in `site.info` stehen und die betroffene Rolle entsteht nicht). Der Test prüft die festgelegte Fassung. | Unit-Test | Schnell |

### Rollen aus dem Inhalt

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| K-47 | T1. Ein Standort ohne Anlagen (nur Wände und Räume) hat in `query.site.info` eine leere Liste `roles`. | Unit-Test | Schnell |
| K-48 | T1. Rolle Annahme entsteht in drei getrennten Bauten: (a) Schalter in einem Raum mit Kundentür nach außen, (b) Packstationsmodul, (c) Briefkasten. Gegenprobe: Ein Schalter in einem Raum ohne Tür nach außen ergibt keine Rolle Annahme. | Unit-Test, `query.site.info` | Schnell |
| K-49 | T1. Rolle Sortierung entsteht bei Entladestelle (`telescopic_unloader`), Scanner (`scanner_basic`) und mindestens zwei Zielen (z. B. `chute_sorter` mit `chutes` ≥ 2). Gegenproben: ohne Scanner keine Rolle; ohne Entladestelle keine Rolle; mit genau einem Ziel keine Rolle. | Unit-Test, drei Gegenproben | Schnell |
| K-50 | T1. Rolle Zustellung entsteht bei Ladetor oder Stellplatz mit Beladestelle und einem diesem Standort zugeordneten Zustellfahrzeug (in der Testwelt per `vehicle.buy` oder aus dem Spielstand). Gegenprobe: ohne Fahrzeug keine Rolle; ohne Beladestelle keine Rolle. | Unit-Test | Schnell |
| K-51 | T3. Rolle Umschlag entsteht bei Kran oder Ladefläche auf einem Grundstück am Kai. Gegenprobe in T1 (kein Kai, Gleis oder Vorfeld): derselbe Kran ergibt keine Rolle Umschlag. | Unit-Test | Schnell |
| K-52 | T1. Rolle Fuhrpark entsteht nach der Regel aus „Rückfragen“ Punkt 7 (EMPFEHLUNG: mindestens ein Stellplatz und dazu eine Zapfsäule, ein Ladepunkt oder ein Werkstattplatz). Gegenprobe: nur ein Stellplatz ergibt die Rolle nach derselben Regel nicht. | Unit-Test | Schnell |
| K-53 | T1. Rolle Briefbearbeitung entsteht bei einer Brieflinie mit Sortierfächern. Ein Standort mit nur dieser Rolle und ohne Paketanlagen meldet `roles` = [Briefbearbeitung] (Briefzentrum). Ein Standort mit Brieflinie und Paketsortierung meldet beide Rollen. | Unit-Test | Schnell |
| K-54 | T1. Ein Standort mit Schalter samt Kundentür, Sortieranlage aus K-49 und Fuhrparkanlagen aus K-52 meldet alle drei Rollen zugleich. Nach `grid.remove` des Scanners fehlt genau die Rolle Sortierung, die anderen bleiben. Die Rollen werden beim Abfragen oder nach jeder Bauhandlung neu abgeleitet und stehen nie als gesetzter Wert im Kommando. | Szenario `cmd.send`, `query.site.info` | Schnell |
| K-55 | Kein Gebäudetyp: Weder ein `build.*`-Kommando noch der Standort im Spielstand hat ein Feld für einen Gebäudetyp. Ein Wächter-Test prüft, dass die Kommandotypen `build.*` in `crates/protocol` kein Feld `kind`/`type` des Standorts tragen und dass `sim/chain/build.rs` die Rolle nur aus Aufgaben der Bauteile (`role` in `content/grid_parts/`), Raumarten und Öffnungen ableitet. Welche Aufgaben welche Rolle ergeben, steht als Tabelle in den Daten. | Wächter-Test in `crates/guards` | Schnell |
| K-56 | T1. Bei jeder Änderung der Rollen eines Standorts entsteht ein Event mit Ursache (VORSCHLAG `site.roles_changed` mit alter und neuer Liste und dem auslösenden Kommando). Ohne Änderung der Rollen entsteht keines. | Szenario `events.poll` | Schnell |

### Blaupausen mit Hülle

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| K-57 | T1 mit einem Bau aus zwei Etagen (Erdgeschoss 6 m, Obergeschoss 3 m), drei Räumen mit Raumart, je einer Öffnung jeder Art, Hof, Zufahrt, Zaun und zehn Bauteilen. Die Blaupause des Standorts (VORSCHLAG Abfrage `blueprint.site`, oder erweitertes `query.blueprint.lots`) enthält Wände, Etagen mit Höhe, Raumarten, Öffnungen, Außenflächen und Bauteile. `query.blueprint.check` mit diesem Text meldet `ok: true` und eine gültige Prüfsumme. | Szenario, `query.blueprint.check` | Schnell |
| K-58 | T1 mit zweitem leerem Grundstück gleicher Größe. Die Blaupause aus K-57 wird dort eingefügt (`grid.apply_blueprint` oder VORSCHLAG `build.apply_blueprint`). Die Blaupause des zweiten Standorts ist bis auf Name und Anker textgleich mit der ersten; `site.info` meldet dieselben Rollen, Räume und Flächen. | Szenario, Textvergleich | Schnell |
| K-59 | T1. Einfügen mit Drehung um 1, 2 und 3 Vierteldrehungen und mit Spiegelung: Alle Wände bleiben auf ganzen Metern und in den Richtungen 0, 45, 90, 135 Grad, die Raumflächen und die Kosten sind gleich dem ungedrehten Einfügen. | Unit-Test | Schnell |
| K-60 | T1. Die Kosten des Einfügens einer Blaupause sind auf den Hundertstel gleich der Summe der Kosten, wenn derselbe Bau mit einzelnen `build.*`- und `grid.*`-Kommandos entsteht. Gebucht wird beim Bestätigen in einem Vorgang. | Unit-Test (zwei Wege, Kontostand vergleichen) | Schnell |
| K-61 | T1. Einfügen einer Blaupause, die über die Grundstücksgrenze ragt oder auf vorhandene Wände trifft: `query.blueprint.check` nennt die Konflikte je Wand, Raum und Bauteil mit Lage. Das Einfügekommando verhält sich nach „Rückfragen“ Punkt 8 (EMPFEHLUNG: Es baut den passenden Teil und nennt im Ergebnis die ausgelassenen Elemente; bezahlt wird nur das Gebaute). | Szenario, `query.blueprint.check` | Schnell |
| K-62 | T1. Eine Blaupause mit falscher Prüfsumme, unbekannter Version, unbekannter Raumart, Wandart oder unbekanntem Bauteil wird beim Einfügen abgelehnt (je eigener Code, VORSCHLAG `build.apply_blueprint.checksum`, `.version`, `.unknown_kind`), nichts wird gebaut oder gebucht. | Unit-Test, tabellengetrieben | Schnell |
| K-63 | Alte Blaupausen ohne Hülle (Format Version 1 aus `engine/blueprint`, z. B. die Texte aus `query.blueprint.parcels`) bleiben lesbar und einfügbar. | Unit-Test | Schnell |
| K-64 | `content/blueprints/` enthält mindestens: Standort der Staatspost in drei Größen, Postshop, Postamt, Terminal, Auslandspostamt (Spec „Daten“). `content-check` lädt jede Datei ohne Fund (Text gültig, Prüfsumme stimmt, alle Raum-, Wand-, Öffnungs- und Bauteilnamen existieren). | `cargo run -p content --bin content-check`, Wächter-Test | Schnell |
| K-65 | Jede Blaupause aus `content/blueprints/` wird in einer Testwelt auf einem passenden leeren Grundstück eingefügt (Terminal in T3, die übrigen in T1 oder T4). Ergebnis je Blaupause: Prüfung ohne Fund (K-43 leer) und Rollen wie in der Tabelle unter „Noch auszuarbeiten“ Punkt 7 (VORSCHLAG: Postshop und Postamt = Annahme; Standort klein = Zustellung; Standort mittel und groß = Sortierung, Zustellung, Fuhrpark; Terminal = Umschlag; Auslandspostamt = Annahme, Sortierung). Die Rolle Zustellung wird mit einem zugeordneten Fahrzeug geprüft. | Integrationstest in `crates/sim/tests` | Integration |
| K-66 | Jede Blaupause aus `content/blueprints/` nennt ihre Mindestgröße des Grundstücks; sie passt auf die zugehörige Standardparzelle aus `content/standard_plots/` (z. B. Postshop auf die Parzelle „Filiale 16 × 16 m“), geprüft mit `query.blueprint.check` = `ok: true`. | Wächter-Test | Schnell |

### Vorlagen

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| K-67 | Die Liste der Vorlagen (VORSCHLAG Abfrage `template.list`) nennt die mitgelieferten Vorlagen mit Namens-Schlüssel, Maßen und Kosten: mindestens Postshop, Filiale, kleine Zustellhalle, Fuhrparkhof. Jeder Namens-Schlüssel hat einen deutschen und einen englischen Text. | Szenario, Schlüsselprüfung | Schnell |
| K-68 | T1 mit dem Bau aus K-57. Firma 1 speichert ihn als Vorlage (VORSCHLAG Kommando `template.save` mit Standort und Name). Die Vorlage erscheint in `template.list` der Firma 1 mit Name, enthält Hülle und Anlagen und kostet beim Speichern nichts. Firma 2 sieht sie in ihrer Liste nicht. | Szenario | Schnell |
| K-69 | T1. Firma 1 fügt ihre Vorlage aus K-68 auf ihrem zweiten Grundstück ein. Ergebnis wie K-58 (gleicher Bau, gleiche Rollen), Kosten wie K-60. | Szenario | Schnell |
| K-70 | T1. Eine Vorlage, die größer ist als das Zielgrundstück, liefert vor dem Einfügen die Liste der Konflikte (`query.blueprint.check`), jeder mit Code, Text-Schlüssel und Lage. Die Liste ist nicht leer und nennt jedes Element außerhalb des Grundstücks. | Szenario | Schnell |
| K-71 | T1. Speichern, `game.save`, `game.load`: Die eigene Vorlage ist nach dem Laden in `template.list` vorhanden und textgleich. Ob eigene Vorlagen auch über Partien hinweg gelten, regelt „Rückfragen“ Punkt 9. | Szenario `game.save`, `game.load` | Schnell |
| K-72 | T2. Eine Vorlage für Filialen (nur Anlagen, ohne Hülle), gespeichert aus einem ausgestatteten gemieteten Laden, lässt sich in einem zweiten gemieteten Laden einfügen. Anlagen außerhalb der Fläche des zweiten Ladens erscheinen als Konflikte. Die feste Hülle des Ladens bleibt unverändert. | Szenario mit zwei gemieteten Läden | Schnell |

### Gemietete Fläche

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| K-73 | T2. `query.site.info` des gemieteten Ladens nennt genau eine Etage (Erdgeschoss), die Grundfläche des Ladens aus der Stadt (gleich der Fläche des Ladens in `query.city.plots` bzw. `query.building.profile`) und `shell_fixed: true` (Feldname VORSCHLAG). | Szenario | Schnell |
| K-74 | T2. `build.wall`, `build.remove_wall`, `build.opening`, `build.floor`, `build.floor_height` und `build.yard` auf den gemieteten Laden werden je abgelehnt (VORSCHLAG `<kommando>.shell_fixed`). Der Zustand bleibt gleich. | Unit-Test, sechs Fälle | Schnell |
| K-75 | T2. `grid.place` eines Schalters und eines Regals innerhalb der Ladenfläche wird angenommen und kostet den Preis des Bauteils. `grid.place` mit einem Teil der Grundfläche außerhalb des Ladens wird abgelehnt. `grid.place` auf Ebene 2 wird abgelehnt. | Unit-Test | Schnell |
| K-76 | T2. `build.room_kind` im gemieteten Laden verhält sich nach „Noch auszuarbeiten“ Punkt 8 (VORSCHLAG: abgelehnt, der Laden hat fest die Raumart Schalterraum). | Unit-Test | Schnell |
| K-77 | T2. Nach dem Setzen eines Schalters hat der gemietete Laden die Rolle Annahme (die Ladentür gilt als Kundentür). | Szenario `query.site.info` | Schnell |

### „Filiale automatisch ausstatten“ (`site.auto_fit`)

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| K-78 | T2 (leerer gemieteter Laden). `site.auto_fit` wird angenommen. Danach stehen im Laden mindestens ein Schalter, mindestens ein Regal und ein Wartebereich, alle innerhalb der Ladenfläche und ohne Überschneidung; die Prüfung (K-43) meldet keinen Fund; `site.info` meldet die Rolle Annahme. | Szenario `cmd.send`, `query.site.info` | Schnell |
| K-79 | T1 mit einem selbst gebauten Schalterraum 8 × 6 m mit Kundentür. `site.auto_fit` auf diesen Raum liefert dasselbe wie K-78: Schalter, Regale, Wartebereich, keine Funde, Rolle Annahme. | Szenario | Schnell |
| K-80 | „Passend zur Fläche“: Die Zahl der Schalter und Regalplätze folgt aus der Fläche nach einer Tabelle in den Daten (VORSCHLAG `balance/` oder `content/rooms/`, z. B. Schalter je angefangene x m², Anteil Wartebereich). Für drei Flächen (kleinster Laden der Testwelt, 48 m², 120 m²) stimmen die Zahlen mit der Tabelle überein, und die größere Fläche bekommt nie weniger Schalter oder Regalplätze als die kleinere. | Unit-Test gegen Datenwert | Schnell |
| K-81 | `site.auto_fit` ist deterministisch: zweimal dieselbe Ausgangslage (T2, Startwert 1) ergibt Bauteil für Bauteil dieselbe Lage und Drehung und dieselbe Prüfsumme des Spielstands. | Unit-Test, Replay | Schnell |
| K-82 | Die Kosten von `site.auto_fit` sind die Summe der Preise der gesetzten Bauteile aus `content/grid_parts/` und werden wie in K-36 gebucht. Reicht das Geld nicht, wird das Kommando abgelehnt und nichts gesetzt. | Unit-Test | Schnell |
| K-83 | T1 mit einem Standort, der die Rolle Sortierung hat (Bau aus K-49). `site.auto_fit` auf diesen Standort wird abgelehnt (VORSCHLAG `site.auto_fit.has_sorting`). | Unit-Test | Schnell |
| K-84 | T2 nach K-78. Der Spieler entfernt per `grid.remove` ein Regal und setzt per `grid.place` einen zweiten Schalter: beide Kommandos werden angenommen (das Ergebnis der Automatik ist von Hand änderbar). | Szenario | Schnell |
| K-85 | `site.auto_fit` auf einen Raum, der schon Anlagen enthält, verhält sich nach „Rückfragen“ Punkt 10 (EMPFEHLUNG: Ablehnung mit VORSCHLAG `site.auto_fit.not_empty`). In keinem Fall überschneiden sich danach Bauteile oder wird ein vorhandenes Bauteil ohne Erstattungsregel entfernt. | Unit-Test | Schnell |
| K-86 | `site.auto_fit` auf einen Raum, in den kein Schalter mit Zugang passt (z. B. 2 × 2 m), auf eine Raumart, die Schalter nicht erlaubt, oder auf einen Raum ohne Tür wird abgelehnt (VORSCHLAG `site.auto_fit.too_small`, `.room_kind`, `.no_door`). | Unit-Test, drei Fälle | Schnell |

### Station 0: Die Staatspost baut wie der Spieler

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| K-87 | T4. Ein Skript sendet als Firma Staatspost die Einfügekommandos für die vier Blaupausen Postshop, Standort mit Sortierung, Standort für die Zustellung und Hafenterminal aus `content/blueprints/` und bestätigt. Alle vier werden angenommen. `query.firm.network` der Staatspost nennt vier Standorte; `site.info` meldet je Standort die erwartete Rolle (Annahme; Sortierung; Zustellung mit zugeordnetem Fahrzeug; Umschlag) und keine Prüffunde. | Szenario `pp-cli script` unter `scripts/chain/` (Ablage durch Spur S), Integrationstest | Integration |
| K-88 | T4. Dasselbe Skript als Firma 1 (Spieler) auf ihren gleich großen Grundstücken: Die Summe der `money.transferred` mit Ursache „Bau“ ist für Spieler und Staatspost auf den Hundertstel gleich, je Blaupause und gesamt. | Integrationstest, Vergleich beider Kontostände | Integration |
| K-89 | T4. Die im Replay des Laufs K-87 aufgezeichneten Kommandos der Staatspost sind ausschließlich Kommandos aus dem Katalog `docs/katalog.md` (dieselben Namen wie beim Spieler). Der Zustand entsteht nur aus diesen Kommandos: `replay.run` auf das Replay ergibt denselben Baustand und dieselbe Prüfsumme. | `replay.run`, `game.replay` | Integration |
| K-90 | Kein Sondercode: `sim/chain/build.rs` enthält keine Abfrage auf die Art der Firma (Staatspost, KI, Spieler). Wächter-Test: Die Datei nennt keinen Bezeichner für die Staatspost, und die Kostenfunktion hat keinen Parameter für die Firmenart. | Wächter-Test in `crates/guards` | Schnell |
| K-91 | T4, Kontostand der Staatspost per Testwelt unter den Kosten des Standorts mit Sortierung. Das Einfügen wird für die Staatspost mit demselben Ablehnungscode abgelehnt wie für den Spieler in K-38. | Unit-Test | Schnell |

### Variante 10: Postshop im gemieteten Laden und auf gekauftem Grundstück

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| K-92 | T2. Im gemieteten leeren Laden entsteht ein Postshop mit `site.auto_fit`. Ergebnis: Rolle Annahme, keine Prüffunde, gebucht sind nur die Preise der Bauteile (keine Wand-, Raum- oder Grundstückskosten). | Szenario | Schnell |
| K-93 | T1. Auf dem gekauften Grundstück entsteht ein Postshop einmal aus der Blaupause „Postshop“ und einmal von Hand (vier Wände, Raumart Schalterraum, Kundentür, `site.auto_fit`). Ergebnis beide Male: Rolle Annahme, keine Prüffunde, Baukosten gebucht nach K-36. | Szenario | Schnell |
| K-94 | Vergleich K-92 und K-93: Beide Standorte melden in `site.info` dieselbe Rolle und dieselben Felder (Lager, Stellen). Der einzige Unterschied im Baurecht ist `shell_fixed` (K-74). Kein Kommando unterscheidet nach „gemietet“ oder „gekauft“ außer über diese Sperre der Hülle. | Unit-Test | Schnell |

## Übergreifend

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| K-95 | Determinismus: Das Replay eines festen Bauskripts in T1 (alle `build.*`-Kommandos, `site.auto_fit`, Blaupause speichern und einfügen, 1 Spieltag Vorlauf) läuft zweimal mit gleicher Prüfsumme nach jedem Tick. | `replay.run` | Integration |
| K-96 | Spielstand: Nach `game.save` und `game.load` mitten im Bau (unbestätigte und bestätigte Handlungen) liefern Abfrage Baustand, `site.info`, Kostenvorschau und Prüfliste dieselben Werte wie vorher, und die Prüfsumme ist gleich. | Szenario `game.save`, `game.load` | Schnell |
| K-97 | Keine Gleitkommazahlen: `sim/chain/build.rs` übersteht `#![deny(clippy::float_arithmetic)]` bzw. den vorhandenen Wächter für `sim`; Längen in ganzen Metern oder Dezimetern, Geld in ganzen Hundertsteln. | `cargo clippy --workspace --all-targets`, Wächter-Test | Schnell |
| K-98 | Jede Zustandsänderung läuft über ein Kommando: Es gibt keinen Weg, Wände, Räume oder Anlagen ohne Kommando zu ändern (kein öffentlicher schreibender Zugriff außerhalb der Kommandoausführung). Jedes angenommene Kommando liefert mindestens ein Event mit Tick, Standort und Ursache. | Unit-Test über alle acht Kommandos, Code-Review-Wächter | Schnell |
| K-99 | Texte: Jeder Ablehnungscode, jeder Prüfcode, jeder Vorlagen- und Blaupausenname aus Spur K hat einen Schlüssel in `locales/de/chain_k.ftl` und `locales/en/chain_k.ftl`. Die Schlüsselprüfung meldet keinen fehlenden und keinen unbenutzten Schlüssel. Im Code steht kein fester Text. | Wächter-Test (Schlüsselprüfung `engine/l10n`) | Schnell |
| K-100 | Katalog: Alle Kommandos, Events, Ablehnungen und Abfragen der Spur K stehen mit Beispiel-JSON in `docs/katalog.md`; `rpc.methods` nennt die Abfragen. Der vorhandene Katalog-Wächter ist grün. | Wächter-Test | Schnell |
| K-101 | Leistung Tick: In einer Welt mit 200 fertig gebauten Standorten (aus Blaupausen, Spielstand) ist die mittlere Tickdauer laut `perf.stats` über einen Spieltag höchstens 5 % (VORSCHLAG) höher als in derselben Welt ohne Standorte. Gebäude ohne Betrieb rechnen im Tick nichts (Rollen werden nur bei Änderung abgeleitet). Messwerte vorher und nachher stehen in `docs/berichte/`. | `perf.stats`, Bericht | Lang |
| K-102 | Leistung Kommando: Das Einfügen der größten Blaupause aus `content/blueprints/` (Kommando samt Prüfung, Raumerkennung und Rollen) dauert im Release-Build höchstens 50 ms (VORSCHLAG), ein einzelnes `build.wall` in einem Standort mit 500 Wandstücken höchstens 5 ms (VORSCHLAG). | Benchmark-Test, `perf.stats` | Lang |
| K-103 | Speicher und Lasttest: `cargo run --release -p sim --bin pp-loadtest` zeigt nach dem Merge der Spur keine Verschlechterung der Tickdauer und des Speichers über 2 % (VORSCHLAG) gegenüber main davor; `query.perf.counts` nennt die Zahl der Standorte, Wände und Räume. | `pp-loadtest`, `query.perf.counts` | Lang |
| K-104 | Testzeit: Alle Tests der Spur in der Stufe Schnell laufen zusammen in unter 10 Sekunden (VORSCHLAG als Anteil am Budget von 30 Sekunden), kein einzelner Test über 2 Sekunden; die Integrationstests K-65 und K-87 bis K-89 zusammen unter 30 Sekunden. Jeder Test hat ein Zeitlimit. | cargo-nextest, Liste der 10 langsamsten Tests | Schnell |
| K-105 | Logs: Nach dem vollen Lauf aller Szenarien der Spur ist `errors.list` leer und `log.tail` mit Stufe Fehler leer. `invariants.check` meldet nach jedem Szenario keinen Fund. | Szenario `errors.list`, `log.tail`, `invariants.check` | Integration |
| K-106 | Feature-Register: `docs/features.md` nennt „Freies Bauen im Spiel“, „Rollen aus Inhalt“, „Blaupausen mit Hülle und Vorlagen“ und „Filiale automatisch ausstatten“ je mit mindestens einem Wächter-Test aus dieser Liste (z. B. K-55, K-60, K-88, K-83). | Wächter des Merge-Tors (`scripts/merge-to-main.sh`) | Integration |
| K-107 | Sichtbarkeit: `site.info` einer fremden Firma liefert nur öffentliche Felder (Lage, Rollen); Baukosten, Vorlagen und die Blaupause des Standorts sind privat (fremder `viewer` wird wie bei `query.blueprint.lots` abgelehnt, Code E-QUERY-0003). | Unit-Test | Schnell |

## Abnahme der Spur

Die Spur ist fertig, wenn:

1. alle Kriterien K-01 bis K-107 grün sind, wobei die mit „Rückfragen“ verknüpften Kriterien (K-09, K-12, K-17, K-18, K-25, K-39, K-41, K-52, K-61, K-71, K-85) in der von Keith entschiedenen Fassung gelten;
2. Station 0 des Hauptlaufs nachgewiesen ist: K-87 bis K-91 zusammen mit K-60 (Blaupause kostet dasselbe wie Einzelkommandos) und K-64 bis K-66 (Blaupausen in `content/blueprints/`);
3. der Bau-Teil von Variante 10 nachgewiesen ist: K-92 bis K-94 mit K-73 bis K-86. Das Mieten selbst und der Betrieb des Postshops (Annahme einer Sendung) weist Spur B nach, die ganze Variante Spur S;
4. der Bauabschnitt B1 „Station 0 per Kommandos“ mit einem gespeicherten Replay (K-89, K-95) belegt ist;
5. die Pflicht-Prüfung aus CLAUDE.md in der Abschlussmeldung steht: Messwerte K-101 bis K-103 vorher und nachher, Durchspielen auf Ausnutzbares (K-39, K-40) mit Replay.

## Rückfragen an Keith

1. **Wann wird gebucht: beim Bestätigen einer Bausitzung oder je Kommando?** Die Spec sagt „Baukosten werden beim Bestätigen gebucht“, nennt aber kein Kommando dafür. Für die Abnahme zählt es, weil davon abhängt, wann Geld abgeht und ob ein Abbruch möglich ist. Optionen: (a) eigene Kommandos `build.confirm` und `build.cancel`, bis dahin ist der Bau ein Entwurf ohne Wirkung; (b) jedes `build.*`-Kommando bucht sofort, „Bestätigen“ gibt es nur im Client, der die Kommandos sammelt. EMPFEHLUNG: (a), weil dann Kostenvorschau, Abbruch und „nicht pro Klick“ auch ohne Fenster prüfbar sind und die Staatspost denselben Weg geht.
2. **An wen fließen die Baukosten?** Die Tabelle „Geld“ nennt keine Zeile für Baukosten; die Geldmenge muss erhalten bleiben. Optionen: (a) an das Konto „Upkeep“ (Handwerker außerhalb der Wirtschaft, wie heute Wartung und Kraftstoff); (b) an die Staatskasse; (c) an Baufirmen der Stadt, sobald es sie gibt. EMPFEHLUNG: (a) jetzt, (c) mit dem Bauabschnitt Wirtschaft.
3. **Wie rechnen sich Wandkosten bei Diagonalen und hohen Etagen?** „Kosten je Meter“ ist bei 45 Grad nicht ganzzahlig, und die Spec sagt nicht, ob eine 12 m hohe Wand mehr kostet als eine 3 m hohe. Optionen Länge: (a) echte Länge, auf ganze Hundertstel gerundet mit fester Ganzzahlformel (1 m diagonal = 1,414 m); (b) Zahl der Rasterschritte. Optionen Höhe: (a) Preis je Meter Länge und je Meter Höhe; (b) Höhe kostet nichts. EMPFEHLUNG: Länge (a), Höhe (a), sonst ist das Hochregallager geschenkt.
4. **Gibt es beim Abreißen Geld zurück?** Zählt für die Abnahme wegen „Geld aus dem Nichts“ und Ausnutzbarkeit. Optionen: (a) nichts zurück; (b) fester Anteil aus `balance/` (z. B. 50 %) für Wände und Bauteile; (c) voller Betrag nur innerhalb der unbestätigten Bausitzung, danach (a) oder (b). EMPFEHLUNG: (c) mit (b) für Bauteile und nichts für Wände, Abriss selbst kostenlos.
5. **Was geschieht mit Anlagen, wenn ihr Raum aufgelöst oder seine Raumart geändert wird?** Optionen: (a) das Kommando wird abgelehnt, solange Anlagen betroffen sind; (b) es wird angenommen, die Prüfung meldet „Anlage in ungeeignetem Raum“ und die Anlage arbeitet nicht; (c) die Anlagen werden mit entfernt. EMPFEHLUNG: (a) beim Abriss der Wand, (b) beim Wechsel der Raumart.
6. **Planierkosten:** `balance/land.ron` sagt „bezahlt wird erst beim Bauen“, die Sendungskette erwähnt sie nicht. Sollen sie beim ersten Bau auf einem Grundstück einmal für das ganze Grundstück gebucht werden? Optionen: (a) einmal für das ganze Grundstück beim ersten Bau; (b) anteilig je bebauter Fläche; (c) vorerst gar nicht. EMPFEHLUNG: (a), der Betrag steht schon im Kaufdialog.
7. **Rolle Fuhrpark:** Die Tabelle nennt „Stellplätze, Zapfsäule, Ladepunkt, Werkstattplatz“ ohne „und“ oder „oder“. Reicht ein Stellplatz, oder braucht es eine der drei Anlagen dazu? EMPFEHLUNG: mindestens ein Stellplatz und mindestens eine von Zapfsäule, Ladepunkt, Werkstattplatz.
8. **Vorlage passt nicht ganz:** Die Sendungskette sagt „zeigt der Editor die Konflikte“, der Raster-Editor sagt „zeigt die Konflikte und baut den passenden Teil“. Optionen: (a) passenden Teil bauen und nur diesen bezahlen; (b) ganz ablehnen, bis keine Konflikte mehr bestehen. EMPFEHLUNG: (a) für Anlagen; für die Hülle (b), wenn dadurch ein Raum offen bliebe, weil ein halbes Gebäude niemandem nützt.
9. **Wo leben eigene Vorlagen?** Optionen: (a) im Spielstand der Partie; (b) als Datei beim Spieler, in jeder Partie verfügbar; (c) beides. EMPFEHLUNG: (c), im Spielstand für das Replay, als Datei zum Mitnehmen; KI-Firmen und Staatspost nutzen nur mitgelieferte Blaupausen.
10. **`site.auto_fit` in einem Raum, der schon Anlagen hat:** Optionen: (a) ablehnen; (b) nur freie Fläche ergänzen; (c) vorhandene Anlagen ersetzen. EMPFEHLUNG: (a), einfach und nicht ausnutzbar.

## Noch auszuarbeiten

1. **Wer baut die `grid.*`-Kommandos?** `grid.place`, `grid.remove`, `grid.rotate`, `grid.move`, `grid.draw_line`, `grid.apply_blueprint` stehen in raster-editor.md, sind aber weder im Katalog noch im Code vorhanden (dort bisher nur die Abfragen `blueprint.check`, `blueprint.lots`, `blueprint.parcels`); bauraster.md verweist auf einen künftigen Crate `editor`. Keine Spur des Parallelplans nennt sie als eigenen Inhalt. Ohne sie lassen sich Rollen, Blaupausen mit Anlagen und `site.auto_fit` nicht abnehmen. Vorschlag: Spur 0 legt die Namen an; Spur K füllt sie für Standorte in `sim/chain/build.rs` (Setzen, Entfernen, Einfügen einer Blaupause), der Editor-Crate übernimmt später Fahrzeug-Innenräume.
2. **Fehlende Namen für Spur 0:** Abfrage für den Baustand eines Standorts (Wände, Räume, Etagen, Öffnungen, Außenflächen; Vorschlag `build.info` oder Felder in `site.info`), Kostenvorschau (`build.preview`), Prüfliste (`build.check` oder `site.info.problems`), Bestätigen und Abbrechen (`build.confirm`, `build.cancel`), Entfernen von Öffnungen, Außenflächen und Etagen (die Spec nennt nur `build.remove_wall`; Vorschlag `build.remove_opening`, `build.remove_yard`, `build.remove_floor` oder ein Feld `remove` in den vorhandenen Kommandos), Blaupause eines Standorts lesen und einfügen (`blueprint.site`, `build.apply_blueprint` oder `grid.apply_blueprint`), Vorlagen (`template.save`, `template.delete`, `template.list`), Events (`build.confirmed` oder je Kommando ein Event, `site.roles_changed`), alle Ablehnungscodes dieser Datei.
3. **Blaupausenformat mit Hülle:** `engine/blueprint` kennt heute nur Bereiche und Bauteile in einer Ebene (Version 1). Für „Blaupausen mit Hülle“ fehlen Wände, Etagen mit Höhe, Raumarten, Öffnungen, Außenflächen und die Ebene eines Bauteils. Der Crate gehört laut Parallelplan keiner Spur. Vorschlag: Spur 0 oder J erweitert das Format auf Version 2 (Hülle als Daten von `engine/buildkit`), Version 1 bleibt lesbar (K-63).
4. **Einsatzorte der Bauteile:** `content/grid_parts/*.ron` trägt je Bauteil `sites: [SortCentre, FreightTerminal, …]`, also feste Gebäudetypen. Das widerspricht Grundsatz 5; nach „Daten“ regeln die Raumarten in `content/rooms/` die erlaubten Anlagen. Vorschlag: `sites` durch die erlaubten Raumarten und Außenflächen ersetzen; bis dahin ist K-19 nicht eindeutig.
5. **Darf ein Bau mit Prüffunden bestätigt werden?** Die Spec sagt nur „Der Editor meldet“. Vorschlag: Bestätigen ist erlaubt, die betroffene Rolle entsteht nicht (K-46).
6. **Anschluss von Außenflächen:** Was „Zufahrt“ genau heißt (Abstand zur Straße, Seite des Grundstücks) und woran ein Gleisanschluss oder eine Kaikante erkannt wird, steht nirgends. Vorschlag: Zufahrt gilt als angeschlossen bei Straße in höchstens `road_near_m`; Kai, Gleis und Vorfeld kommen als Kennzeichen des Grundstücks aus Spur P (`city.plots`) und werden für die Rolle Umschlag (K-51) gelesen.
7. **Inhalt der mitgelieferten Blaupausen:** Die Spec nennt Namen, aber keine Maße, Räume, Anlagen und erwarteten Rollen je Blaupause, und nennt Blaupausen („Standorte in drei Größen, Postshop, Postamt, Terminal, Auslandspostamt“) und Vorlagen („Postshop, Filiale, kleine Zustellhalle, Fuhrparkhof“) mit verschiedenen Listen. Vorschlag: eine Tabelle je Blaupause mit Grundstücksgröße (Standardparzelle), Raumliste, Anlagenliste, erwarteter Rolle und Zielkosten; und die Festlegung, dass Vorlagen und Blaupausen dasselbe Format und denselben Ordner `content/blueprints/` nutzen.
8. **Raumart im gemieteten Laden:** fest „Schalterraum“ oder wählbar? Vorschlag: fest (K-76).
9. **Rolle Zustellung braucht ein Fahrzeug:** Die Zuordnung eines Fahrzeugs zu einem Standort gehört zu Fuhrpark oder Spur C. Für K-50 genügt ein Feld „Heimatstandort“ am Fahrzeug im Spielstand; wer es setzt, sollte Spur 0 festlegen.
10. **Etagenhöhe und Ebenen:** Die Regel „Ebenen = Höhe / 2,5 m, abgerundet“ (K-23) ist aus dem Beispiel „6 m fasst zwei Bandebenen“ abgeleitet und sollte in der Spec stehen, samt der Aussage, ob die Summe aller Etagen begrenzt ist (vier Etagen zu 12 m wären 48 m).
11. **Dach, Treppen, Aufzüge, Wendelförderer:** Solardach und Lüfter sowie Treppe und Aufzug sind laut Spec Bauteile, stehen aber nicht in der Liste neuer Bauteile unter „Daten“. Für die Prüfung „Stelle ohne Weg für Personal“ über Etagen hinweg (K-44 b) braucht es mindestens die Treppe als Bauteil.
12. **Abriss eines ganzen Standorts** und was mit einem Standort ohne Wände und Anlagen geschieht (bleibt er im Netz der Firma?), ist nicht geregelt; `site.close` gehört Spur B.

## Fehlende Referenzbilder

Keine. Spur K liefert nur Logik und Daten; alle Kriterien werden über Kommandos, Abfragen, Events und Daten geprüft. Das Bild des Baumodus („Baumodus mit gezogenen Wänden und Raumstilen“, fehlt laut Spec) brauchen die Spuren L und M und verlangt Spur R.
