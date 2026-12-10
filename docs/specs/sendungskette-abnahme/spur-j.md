# Abnahmekriterien Spur J: Freies Bauen, Logik

Stand: 10.12.2026. Grundlage: docs/specs/sendungskette.md (Abschnitte „Freies Bauen“, „Daten“, „Bauabschnitte“ mit Parallelplan, „Engine oder Spiel“, „Entscheidungen vom 10.12.2026“), dazu docs/specs/raster-editor.md, Skill `engine-crates`, vorhandene Crates `engine/grid` und `engine/blueprint`.

## Umfang

Spur J liefert den spielfreien Crate `engine/buildkit`: ein Modell der Gebäudehülle aus Wandstücken, Etagen und Öffnungen, die Raumerkennung aus geschlossenen Wandzügen, Flächen und Längen als exakte Ganzzahlen und die Prüfung der Hülle mit Codes. Dazu gehören die Daten `content/rooms/` (Raumarten) und `content/walls/` (Wandarten und Öffnungen). Bauabschnitt B1, getestet mit eigenen Tests des Crates.

Nicht zu Spur J gehören: die `build.*`-Kommandos, das Buchen von Kosten, Eigentum am Grundstück, Rollen aus dem Inhalt und Blaupausen mit Hülle (Spur K), der Baumodus im Client (Spur L), das Aussehen der Hülle und das Dach als Mesh (Spur M), die Bauteile der Anlagen und ihre Wege auf Zellenebene (Raster-Editor).

Schreibweise in diesem Dokument: Punkte sind `(x, y)` in ganzen Metern ab der Südwestecke des Baufelds, x nach Osten, y nach Norden. Eine Wand ist `A → B`. Alle Namen von Funktionen, Typen, Codes, Feldern und Dateien, die es im Repo noch nicht gibt, sind VORSCHLAG; Spur 0 legt die öffentliche Schnittstelle von `engine/buildkit` fest. Ein Kriterium gilt mit dem Namen, den Spur 0 gewählt hat, wenn das Verhalten gleich ist.

## Voraussetzungen

| Von | Was |
| --- | --- |
| Spur 0 | Gerüst `engine/buildkit` mit öffentlicher Schnittstelle, Eintrag im Workspace, leere Datendateien mit Schema und Prüfung für `content/rooms/` und `content/walls/` in `crates/content` (Programm `content-check`), Sprachdateien `locales/de/chain_j.ftl` und `locales/en/chain_j.ftl` |
| Spur 0 | Festlegung, wie die Prüfcodes aus `engine/buildkit` zu Text-Schlüsseln werden (VORSCHLAG: Schlüssel `build-problem-<code>` mit Bindestrichen statt Unterstrichen, wie `grid-…` in `locales/de/grid.ftl`) |
| Raster-Editor, Spuren B und E | Kennungen der Bauteile in `content/grid_parts/`, auf die „erlaubte Anlagen“ der Raumarten verweisen |
| keine | Spur J braucht keine Testwelt und keinen Spielstand. Alle Kriterien laufen gegen Grundrisse, die der Test selbst aufbaut oder aus einer Textdatei im Crate lädt (VORSCHLAG: `engine/buildkit/tests/plans/*.ron`). |

Grundrisse, auf die sich die Kriterien beziehen (alle im Erdgeschoss, Baufeld 40 × 40 m, wenn nichts anderes dasteht):

| Name | Wände | Erwartung |
| --- | --- | --- |
| G1 Rechteck | (0,0)→(6,0)→(6,4)→(0,4)→(0,0) | 1 Raum, 24 m², Umfang 20 m |
| G2 L-Form | (0,0)→(6,0)→(6,3)→(3,3)→(3,6)→(0,6)→(0,0) | 1 Raum, 27 m², Umfang 24 m |
| G3 Schräge Ecke | (0,0)→(6,0)→(6,2)→(4,4)→(0,4)→(0,0) | 1 Raum, 22 m², 4 gerade Wände mit zusammen 16 m, 1 Wand unter 45 Grad über 2 Schritte |
| G4 Dreieck | (0,0)→(3,0)→(0,3)→(0,0) | 1 Raum, 4,5 m² |
| G5 Offener Zug | (0,0)→(6,0)→(6,4)→(0,4) | 0 Räume |
| G6 Raum in Raum | außen (0,0)→(10,0)→(10,8)→(0,8)→(0,0); innen (3,3)→(6,3)→(6,5)→(3,5)→(3,3) | 2 Räume: innen 6 m², außen 74 m² |
| G7 Zwei Räume | G1 plus Trennwand (3,0)→(3,4) | 2 Räume je 12 m² |
| G8 Stummel | G1 plus Wand (3,0)→(3,2) | 1 Raum, 24 m² |
| G9 Zwei Etagen | G1 im Erdgeschoss, darüber auf Etage 1 derselbe Wandzug | je Etage 1 Raum, 24 m² |

## Kriterien

### Wände: Raster und Richtungen

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| J-01 | Leere Hülle. Wand (0,0)→(6,0) setzen. Ergebnis: angenommen, die Hülle hat 1 Wandstück mit Länge 6 m und Richtung 0 Grad. | Unit-Test in `engine/buildkit` | Schnell |
| J-02 | Leere Hülle. Je eine Wand in allen acht Richtungen ab (10,10) über 3 Schritte setzen: nach (13,10), (13,13), (10,13), (7,13), (7,10), (7,7), (10,7), (13,7). Ergebnis: alle acht angenommen. | Unit-Test | Schnell |
| J-03 | Leere Hülle. Wand (0,0)→(3,1) und Wand (0,0)→(5,2) setzen. Ergebnis: beide abgelehnt mit Code `wall_bad_angle`, die Hülle bleibt leer. | Unit-Test | Schnell |
| J-04 | Leere Hülle. Wand (2,2)→(2,2) setzen. Ergebnis: abgelehnt mit `wall_zero_length`. | Unit-Test | Schnell |
| J-05 | Die Schnittstelle nimmt Wandpunkte nur als ganze Meter an. Nimmt sie eine feinere Einheit an (wie `GridPos` in Dezimetern), dann wird ein Punkt, der kein Vielfaches von 1 m ist, mit `wall_off_grid` abgelehnt. Beispiel: (0,0)→(2,5 m; 0). | Unit-Test | Schnell |
| J-06 | Einrasten für den Baumodus: Funktion `snap_end(start, zeiger)` mit Zeiger in Dezimetern. Start (0,0). Zeiger (5,4 m; 0,3 m) ergibt (5,0). Zeiger (4,2 m; 3,9 m) ergibt (4,4). Zeiger (0,2 m; 7,6 m) ergibt (0,8). Zeiger (−3,6 m; −3,4 m) ergibt (−4,−4) oder (−3,−3), fest und in jedem Lauf gleich; der Test schreibt den Wert fest. Das Ergebnis liegt immer auf dem 1-m-Raster und in einer der acht Richtungen. | Unit-Test, zusätzlich Eigenschaftstest über 10.000 feste Zeigerpunkte | Schnell |
| J-07 | Baufeld 40 × 40 m als Parameter. Wand (38,0)→(42,0) setzen. Ergebnis: abgelehnt mit `wall_outside_site`. Wand auf der Grenze (0,0)→(40,0): angenommen. | Unit-Test | Schnell |
| J-08 | Baufeld aus zwei Rechtecken (L-förmiges Grundstück: 0..20 × 0..20 und 20..40 × 0..10). Wand (25,5)→(25,15) setzen. Ergebnis: abgelehnt mit `wall_outside_site`. | Unit-Test | Schnell |
| J-09 | Hülle mit Wand (0,0)→(6,0). Wand (2,0)→(4,0) setzen (liegt ganz auf der ersten). Ergebnis: abgelehnt mit `wall_duplicate`, weiter 1 Wand von 6 m Gesamtlänge. Wand (4,0)→(9,0) setzen (überlappt teilweise): angenommen, Gesamtlänge der Wände auf dieser Geraden 9 m, kein Meter doppelt gezählt. | Unit-Test | Schnell |
| J-10 | Hülle mit Wand (0,2)→(6,2). Wand (3,0)→(3,4) setzen. Ergebnis: angenommen; im Punkt (3,2) entsteht ein Knoten, die Hülle meldet 4 Wandstücke mit den Längen 3, 3, 2, 2 m. | Unit-Test | Schnell |
| J-11 | Hülle mit schräger Wand (0,0)→(1,1). Schräge Wand (1,0)→(0,1) setzen (Kreuzung im Punkt (0,5; 0,5), kein Rasterpunkt). Ergebnis: abgelehnt mit `wall_crossing_off_grid`. Schräge Wand (2,0)→(0,2) gegen (0,0)→(2,2) (Kreuzung im Rasterpunkt (1,1)): angenommen mit Knoten in (1,1). | Unit-Test | Schnell |
| J-12 | Jede Wand trägt eine Wandart als Namen. Der Katalog der erlaubten Wandarten kommt als Parameter herein. Wand mit unbekannter Wandart setzen: abgelehnt mit `wall_unknown_kind`. | Unit-Test | Schnell |
| J-13 | Grundriss G1. Wand (0,0)→(6,0) entfernen. Ergebnis: 3 Wandstücke bleiben, 0 Räume. Eine Wand entfernen, die es nicht gibt: abgelehnt mit `wall_not_found`. | Unit-Test | Schnell |
| J-14 | Grundriss G1. Teilstück (2,0)→(4,0) entfernen. Ergebnis: es bleiben (0,0)→(2,0) und (4,0)→(6,0) mit je 2 m, 0 Räume. | Unit-Test | Schnell |
| J-15 | Längen: Die Hülle meldet für G3 die Summe der geraden Wände mit 16 m und die schräge Wand mit 2 Schritten. Die Länge einer schrägen Wand wird als Ganzzahl in Millimetern geliefert, je Schritt 1.414 mm (VORSCHLAG, siehe „Noch auszuarbeiten“ Punkt 1): 2.828 mm. Keine Gleitkommazahl in der Schnittstelle. | Unit-Test | Schnell |

### Räume: Erkennung und Flächen

Flächen werden bis zur Wandachse gemessen; Wände haben in der Logik keine Dicke (VORSCHLAG, Rückfrage 1). Da alle Ecken auf dem 1-m-Raster liegen, ist jede Fläche ein Vielfaches von 0,5 m². Die Schnittstelle liefert sie als Ganzzahl in halben Quadratmetern (VORSCHLAG: `area_half_m2`).

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| J-16 | G1 aufbauen. Ergebnis: genau 1 Raum, Fläche 24 m² (`area_half_m2` = 48), Umfang 20 m, Umriss mit den 4 Ecken (0,0), (6,0), (6,4), (0,4) gegen den Uhrzeigersinn, beginnend mit der Ecke mit kleinstem y, dann kleinstem x. | Unit-Test | Schnell |
| J-17 | G2 aufbauen. Ergebnis: genau 1 Raum, 27 m², Umfang 24 m, Umriss mit 6 Ecken. | Unit-Test | Schnell |
| J-18 | G3 aufbauen. Ergebnis: genau 1 Raum, 22 m², Umriss mit 5 Ecken, darunter (6,2) und (4,4). | Unit-Test | Schnell |
| J-19 | G4 aufbauen. Ergebnis: genau 1 Raum, 4,5 m² (`area_half_m2` = 9). | Unit-Test | Schnell |
| J-20 | G5 aufbauen. Ergebnis: 0 Räume. Die fehlende Wand (0,4)→(0,0) setzen. Ergebnis: 1 Raum mit 24 m². | Unit-Test | Schnell |
| J-21 | G6 aufbauen. Ergebnis: genau 2 Räume. Der innere hat 6 m². Der äußere hat 74 m² (Fläche ohne den inneren Raum, VORSCHLAG) und meldet den inneren Wandzug als Loch. Die Summe aller Raumflächen ist 80 m². | Unit-Test | Schnell |
| J-22 | G7 aufbauen. Ergebnis: 2 Räume mit je 12 m²; die Wand (3,0)→(3,4) grenzt an beide Räume, die übrigen Wandstücke an je einen Raum und an „außen“. | Unit-Test | Schnell |
| J-23 | G7. Trennwand (3,0)→(3,4) entfernen. Ergebnis: 1 Raum mit 24 m². | Unit-Test | Schnell |
| J-24 | G8 aufbauen. Ergebnis: 1 Raum mit 24 m²; der Stummel (3,0)→(3,2) teilt nicht. Wand (3,2)→(3,4) ergänzen: 2 Räume je 12 m². | Unit-Test | Schnell |
| J-25 | G1 und daneben ein zweites Rechteck (6,0)→(10,0)→(10,4)→(6,4), das die Wand (6,0)→(6,4) mit G1 teilt. Ergebnis: 2 Räume mit 24 m² und 16 m², 7 Wandstücke, die gemeinsame Wand ist einmal vorhanden. | Unit-Test | Schnell |
| J-26 | Zwei Rechtecke, die sich nur in der Ecke (6,4) berühren: G1 und (6,4)→(9,4)→(9,7)→(6,7)→(6,4). Ergebnis: 2 Räume mit 24 m² und 9 m², kein dritter Raum, keiner mit Fläche 0. | Unit-Test | Schnell |
| J-27 | Kreuz: Rechteck (0,0)…(6,6), dazu Wände (3,0)→(3,6) und (0,3)→(6,3). Ergebnis: 4 Räume mit je 9 m². | Unit-Test | Schnell |
| J-28 | Raute nur aus schrägen Wänden: (2,0)→(4,2)→(2,4)→(0,2)→(2,0). Ergebnis: 1 Raum, 8 m². | Unit-Test | Schnell |
| J-29 | Reihenfolge: Die Wände von G6 und G7 werden in 20 festen, verschiedenen Reihenfolgen gesetzt. Ergebnis: Räume, Flächen, Umrisse und die Reihenfolge der gemeldeten Räume (sortiert nach Etage, dann erster Ecke des Umrisses) sind in allen 20 Läufen gleich. | Unit-Test | Schnell |
| J-30 | Summenprobe: Für 200 fest erzeugte Grundrisse (Zufallsstrom aus `engine/det` mit festem Startwert, je 5 bis 40 gültige Wände) gilt: Summe der Raumflächen ist gleich der Fläche innerhalb der äußeren Umrisse, jede Raumfläche ist größer als 0, kein Wandstück grenzt an mehr als zwei Seiten. | Eigenschaftstest im Crate | Schnell |
| J-31 | Raumkennung bleibt: G1 hat Raumkennung r. Eine Wand außerhalb, (10,10)→(12,10), setzen und wieder entfernen. Ergebnis: G1 hat weiter die Kennung r und seine Raumart. | Unit-Test | Schnell |
| J-32 | Teilen: G1 mit Raumart `storage`. Trennwand (3,0)→(3,4) setzen. Ergebnis (VORSCHLAG): Der Teil, der die erste Ecke des alten Umrisses (0,0) enthält, behält Kennung und Raumart; der andere Teil bekommt eine neue Kennung und keine Raumart. Der Aufruf meldet beide Kennungen als Änderung zurück. | Unit-Test | Schnell |
| J-33 | Vereinen: G7 mit Raumarten `storage` (links) und `office` (rechts). Trennwand entfernen. Ergebnis (VORSCHLAG): Der vereinte Raum behält Kennung und Raumart des Teils mit der Ecke (0,0), also `storage`; die andere Kennung wird als entfallen gemeldet und nie wieder vergeben. | Unit-Test | Schnell |
| J-34 | Raumart setzen: G1, Raumart `hall` aus dem Katalog setzen: angenommen. Raumart `xyz`, die nicht im Katalog steht: abgelehnt mit `room_unknown_kind`. Raumart für eine Kennung, die es nicht gibt: abgelehnt mit `room_not_found`. | Unit-Test | Schnell |
| J-35 | Lage abfragen: In G6 liefert `room_at` für den Punkt (4,5 m; 4,0 m) den inneren Raum, für (1,0 m; 1,0 m) den äußeren, für (20 m; 20 m) „außen“. Für einen Punkt genau auf einer Wand liefert sie ein festes, im Test festgeschriebenes Ergebnis. | Unit-Test | Schnell |
| J-36 | Mengengerüst: Für G7 mit Raumarten liefert die Hülle je Raumart die Summe der Fläche, je Wandart die Länge und je Öffnungsart die Anzahl und Breite. Erwartung G7 ohne Öffnungen: 24 m² in den gesetzten Raumarten, 24 m Wand (20 m außen und 4 m Trennwand). Die Kosten selbst rechnet und bucht Spur K. | Unit-Test | Schnell |

### Etagen und Höhen

Die Grenzen (höchstens 4 Etagen, Höhe 3 bis 12 m in Schritten von 1 m, Standard 3 m, Ebene der Anlagen 2,5 m) kommen als Parameter in den Crate und stehen in den Daten, nicht im Code (siehe J-62).

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| J-37 | Neue Hülle. Ergebnis: genau 1 Etage (Erdgeschoss, Index 0) mit Höhe 3 m. | Unit-Test | Schnell |
| J-38 | Etagen ergänzen bis 4. Ergebnis: Etagen 0 bis 3, jede mit 3 m. Eine fünfte ergänzen: abgelehnt mit `floor_limit`. | Unit-Test | Schnell |
| J-39 | Höhe der Etage 0 auf 3, 6 und 12 m setzen: jeweils angenommen. Auf 2 m und 13 m: abgelehnt mit `floor_height_out_of_range`. Auf 3,5 m (falls die Schnittstelle Dezimeter annimmt): abgelehnt mit `floor_height_off_step`. | Unit-Test | Schnell |
| J-40 | Hülle mit Höhen 6, 3, 3 m. Ergebnis: Unterkante der Etagen bei 0, 6 und 9 m, Gesamthöhe 12 m. Höhe der Etage 0 auf 12 m ändern: Unterkanten 0, 12 und 15 m, Gesamthöhe 18 m. | Unit-Test | Schnell |
| J-41 | Bandebenen je Etage: Höhe 3 m ergibt 1 Ebene, 5 m ergibt 2, 6 m ergibt 2, 7 m ergibt 2, 8 m ergibt 3, 10 m ergibt 4, 12 m ergibt 4 (ganzzahlig Höhe geteilt durch 2,5 m). Die Ebenen liegen bei 0, 2,5, 5 und 7,5 m über der Unterkante der Etage. | Unit-Test mit Tabelle | Schnell |
| J-42 | G9 aufbauen. Ergebnis: 2 Räume, je einer auf Etage 0 und 1, je 24 m²; Wände und Räume einer Etage erscheinen nie in der Raumliste einer anderen. | Unit-Test | Schnell |
| J-43 | Hülle mit nur dem Erdgeschoss. Wand auf Etage 1 setzen: abgelehnt mit `floor_not_found`. | Unit-Test | Schnell |
| J-44 | G1 im Erdgeschoss, Etage 1 vorhanden. Auf Etage 1 die Wand (0,0)→(8,0) setzen (ragt 2 m über den Umriss der Etage darunter hinaus). Ergebnis (VORSCHLAG, Rückfrage 2): abgelehnt mit `wall_unsupported`. Die Wand (0,0)→(6,0) auf Etage 1: angenommen. | Unit-Test | Schnell |
| J-45 | G9. Im Erdgeschoss die Wand (0,0)→(6,0) entfernen, sodass der Raum unter Etage 1 aufgeht. Ergebnis (VORSCHLAG, Rückfrage 2): abgelehnt mit `wall_supports_floor_above`; die Hülle ist unverändert. | Unit-Test | Schnell |
| J-46 | G9. Oberste Etage entfernen, solange sie Wände hat. Ergebnis (VORSCHLAG): abgelehnt mit `floor_not_empty`. Nach Entfernen ihrer Wände: angenommen. Das Erdgeschoss entfernen: abgelehnt mit `floor_is_ground`. Eine mittlere Etage entfernen: abgelehnt mit `floor_not_top`. | Unit-Test | Schnell |
| J-47 | Gemietete Fläche: Hülle mit den Parametern „höchstens 1 Etage“ und „Hülle fest“, vorgegeben als G1 mit einer Tür. Wand setzen, Wand entfernen, Öffnung setzen, Etage ergänzen, Höhe ändern. Ergebnis: jede Handlung abgelehnt mit `shell_locked`; Räume, Flächen und Prüfung lassen sich weiter abfragen (1 Raum, 24 m²). | Unit-Test | Schnell |
| J-48 | Umriss für Dach und Hülle: Für G2 liefert `outline(0)` genau ein Vieleck mit den 6 Ecken von G2. Für G6 liefert sie ein Vieleck mit 4 Ecken (der innere Raum erzeugt kein Loch im Umriss). Für G1 und ein getrenntes Rechteck (10,10)…(14,13) liefert sie 2 Vielecke. Offene Wandzüge (G5) liefern keinen Umriss. | Unit-Test | Schnell |

### Öffnungen

Öffnungsarten kommen als Katalog herein (Name, Breite in ganzen Metern, begehbar für Personen, befahrbar, braucht Andockfläche, Sicht). Die Lage einer Öffnung ist: Wand, Abstand vom ersten Punkt der Wand in ganzen Metern.

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| J-49 | G1. Tür (Breite 1 m) in Wand (0,0)→(6,0) bei Abstand 2 setzen. Ergebnis: angenommen; die Öffnung belegt den Abschnitt von x = 2 bis x = 3 und verbindet den Raum mit „außen“. | Unit-Test | Schnell |
| J-50 | G1. Rolltor (Breite 3 m laut Katalog des Tests) in Wand (6,0)→(6,4) bei Abstand 2 setzen. Ergebnis: abgelehnt mit `opening_does_not_fit` (2 + 3 ist größer als 4). Bei Abstand 1: angenommen. | Unit-Test | Schnell |
| J-51 | G1 mit Tür bei Abstand 2 in der Südwand. Fenster (Breite 2 m) in derselben Wand bei Abstand 1 setzen. Ergebnis: abgelehnt mit `opening_overlap`. Bei Abstand 3: angenommen. | Unit-Test | Schnell |
| J-52 | G7. Öffnung der Breite 2 m in der Südwand bei Abstand 2 setzen (läge über dem Knoten (3,0), an dem die Trennwand ansetzt). Ergebnis: abgelehnt mit `opening_across_node`. | Unit-Test | Schnell |
| J-53 | G1 mit Tür in der Südwand bei Abstand 2. Wand (3,0)→(3,4) setzen (Knoten am Rand der Tür, x = 3): angenommen. Zweiter Fall: G1 mit einem Fenster der Breite 2 m in der Südwand bei Abstand 2 (belegt x = 2 bis x = 4). Wand (3,0)→(3,4) setzen (Knoten mitten im Fenster): abgelehnt mit `wall_through_opening`. | Unit-Test | Schnell |
| J-54 | G1 mit Tür. Die Wand mit der Tür entfernen. Ergebnis: Die Tür entfällt mit; der Aufruf meldet die entfallene Öffnung zurück. Es bleibt keine Öffnung ohne Wand. | Unit-Test | Schnell |
| J-55 | Öffnung mit unbekannter Art setzen: abgelehnt mit `opening_unknown_kind`. Öffnung in einer Wand, die es nicht gibt: abgelehnt mit `wall_not_found`. Öffnung entfernen, die es nicht gibt: abgelehnt mit `opening_not_found`. | Unit-Test | Schnell |
| J-56 | G3. Tür in der schrägen Wand (6,2)→(4,4) setzen. Ergebnis (VORSCHLAG, Rückfrage 3): abgelehnt mit `opening_on_diagonal`. | Unit-Test | Schnell |
| J-57 | G7 mit Tür in der Trennwand (3,0)→(3,4) bei Abstand 1 und Tür in der Südwand bei Abstand 1. Ergebnis der Nachbarschaft: Raum links grenzt über eine Tür an „außen“ und über eine Tür an Raum rechts; Raum rechts grenzt nur an Raum links. Fenster und Schaufenster zählen nicht als Verbindung. | Unit-Test | Schnell |
| J-58 | G9 mit Tür im Erdgeschoss. Auf Etage 1 eine Tür in die Außenwand (0,0)→(6,0) setzen (Tür ins Freie in 3 m Höhe). Ergebnis (VORSCHLAG): abgelehnt mit `opening_above_ground`; das gilt für jede begehbare oder befahrbare Öffnung in einer Außenwand oberhalb des Erdgeschosses. Ein Fenster an derselben Stelle: angenommen. Eine Tür in einer Innenwand auf Etage 1: angenommen. | Unit-Test | Schnell |

### Prüfung der Hülle

Die Prüfung ist eine reine Funktion `check(hülle, eingaben)` und ändert nichts. Sie liefert eine Liste von Problemen; jedes Problem hat einen Code (Kleinbuchstaben mit Unterstrichen, serialisiert wie `Problem` in `engine/blueprint` mit dem Feld `problem`), die betroffene Etage, den betroffenen Raum, die Wand, die Öffnung oder die Stelle und keinen fertigen Text. Die Liste ist fest sortiert: Etage, Code, Kennung. Eingaben des Spiels sind: Katalog der Raumarten mit erlaubten Anlagen, Anlagen als Name mit Etage und Grundfläche, Stellen für Personal als Punkt mit Etage, senkrechte Verbindungen (Treppe, Aufzug) als Lage mit den Etagen, die sie verbinden, Außenflächen als Rechtecke mit Art und dem Merkmal befahrbar, und die Anschlusspunkte des Grundstücks an die Straße.

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| J-59 | G1 ohne Öffnung prüfen. Ergebnis: genau 1 Problem `room_without_door` mit der Kennung des Raums. Nach Setzen einer Tür: 0 Probleme. | Unit-Test | Schnell |
| J-60 | G1 nur mit einem Fenster und einem Schaufenster prüfen. Ergebnis: weiter 1 Problem `room_without_door`. Mit einem Rolltor (befahrbar und begehbar laut Katalog) statt der Tür: 0 Probleme. | Unit-Test | Schnell |
| J-61 | G6 mit Tür nur im inneren Raum (zum äußeren Raum hin) prüfen. Ergebnis: 0 Probleme `room_without_door` für den inneren und für den äußeren Raum (beide haben eine Tür in ihren Wänden). Eine Stelle für Personal im inneren Raum, Punkt (4,5 m; 4,0 m): 1 Problem `spot_unreachable`, weil kein Weg von außen hineinführt. Nach einer Tür in der Außenwand: 0 Probleme. | Unit-Test | Schnell |
| J-62 | G7 mit Tür in der Südwand des linken Raums, ohne Tür in der Trennwand. Stelle im rechten Raum, Punkt (4,5 m; 2,0 m). Ergebnis: `room_without_door` für den rechten Raum und `spot_unreachable` für die Stelle. Mit Tür in der Trennwand: 0 Probleme. | Unit-Test | Schnell |
| J-63 | G9 mit Tür im Erdgeschoss, Stelle auf Etage 1, Punkt (2,0 m; 2,0 m), keine Treppe. Ergebnis: 1 Problem `spot_unreachable` für die Stelle. Mit einer senkrechten Verbindung, deren Fuß im Raum des Erdgeschosses und deren Kopf im Raum der Etage 1 liegt: 0 Probleme. | Unit-Test | Schnell |
| J-64 | Wie J-63 mit Treppe, aber die Treppe verbindet nur Etage 0 und 1, die Stelle liegt auf Etage 2 (drei Etagen G1 übereinander). Ergebnis: 1 Problem `spot_unreachable`. Ein Aufzug über Etage 0 bis 2: 0 Probleme. | Unit-Test | Schnell |
| J-65 | Stelle außerhalb jedes Raums, Punkt (20 m; 20 m) im Erdgeschoss, auf dem Baufeld. Ergebnis: kein `spot_unreachable` (außen ist von außen erreichbar). Stelle außerhalb des Baufelds: Problem `spot_outside_site`. | Unit-Test | Schnell |
| J-66 | G1 mit Ladetor (Breite 3 m, braucht Andockfläche) in der Ostwand (6,0)→(6,4) bei Abstand 0, keine Außenfläche. Ergebnis: 1 Problem `gate_without_dock` mit der Kennung der Öffnung. | Unit-Test | Schnell |
| J-67 | Wie J-66, dazu eine befahrbare Außenfläche (Art Hof) als Rechteck x 6..18, y 0..4 direkt vor dem Tor, aber kein Anschlusspunkt an die Straße auf oder an dieser Fläche. Ergebnis: 1 Problem `gate_without_access`. | Unit-Test | Schnell |
| J-68 | Wie J-67, dazu eine Außenfläche (Art Zufahrt), Rechteck x 18..40, y 0..4, und ein Anschlusspunkt bei (40,2) am Rand des Baufelds. Ergebnis: 0 Probleme. Wird die Zufahrt auf x 19..40 verkürzt (1 m Lücke zum Hof): wieder `gate_without_access`. | Unit-Test | Schnell |
| J-69 | Wie J-68, aber die Fläche vor dem Tor ist weniger tief als die Tiefe der Andockfläche aus dem Katalog der Öffnungsart (Wert aus `content/walls/`, VORSCHLAG Feld `dock_depth_m`). Ergebnis: `gate_without_dock`. | Unit-Test | Schnell |
| J-70 | Ladetor in einer Innenwand (Trennwand von G7). Ergebnis: Problem `gate_not_outside`. | Unit-Test | Schnell |
| J-71 | G1 mit Tür, Raumart `office`, deren Liste erlaubter Anlagen im Katalog des Tests `desk` enthält und `belt` nicht. Anlage `belt` mit Grundfläche x 1..3, y 1..2 im Raum. Ergebnis: 1 Problem `part_in_unsuitable_room` mit Anlage und Raum. Anlage `desk` an derselben Stelle: 0 Probleme. | Unit-Test | Schnell |
| J-72 | Anlage, deren Grundfläche über einer Wand liegt (G7, Grundfläche x 2..4, y 1..2 über der Trennwand). Ergebnis: 1 Problem `part_across_wall`. | Unit-Test | Schnell |
| J-73 | Raum mit Tür, aber ohne Raumart, mit einer Anlage darin. Ergebnis (VORSCHLAG): 1 Problem `room_without_kind`; kein `part_in_unsuitable_room`. | Unit-Test | Schnell |
| J-74 | G5 (offener Wandzug) prüfen. Ergebnis (VORSCHLAG): 1 Hinweis `wall_open_end` je offenem Ende (hier 2), als Stufe „Hinweis“ gekennzeichnet, nicht als Fehler. G8 (Stummel im Raum): 1 Hinweis für das Ende (3,2). | Unit-Test | Schnell |
| J-75 | Vollständigkeit der Codes: Der Crate legt die Liste aller Ablehnungs- und Problemcodes offen (VORSCHLAG `Problem::ALL`, `Reject::ALL`). Jeder Code ist eindeutig, besteht aus Kleinbuchstaben, Ziffern und Unterstrichen, und kommt in mindestens einem Test als erwartetes Ergebnis vor. | Unit-Test im Crate, der die Liste mit einer festgeschriebenen Liste vergleicht | Schnell |
| J-76 | Die Prüfung ändert nichts: Hülle vor und nach `check` sind gleich (Vergleich der serialisierten Form), zweimal `check` liefert dieselbe Liste in derselben Reihenfolge. | Unit-Test | Schnell |
| J-77 | Ein gültiger Musterstandort (zwei Etagen, Halle 6 m hoch mit 20 × 12 m, Büro, Pausenraum, Treppe, 2 Ladetore mit Hof, Zufahrt und Anschlusspunkt, 6 Stellen, 8 Anlagen in passenden Räumen) ergibt 0 Probleme und 0 Hinweise. Die Flächen sind festgeschrieben: Halle 240 m², dazu die Räume des Musters laut Testdatei. | Unit-Test mit Testdatei `tests/plans/sample_site.ron` (VORSCHLAG) | Schnell |

### Austausch, Drehen, Blaupausen

Spur K speichert Hülle und Anlagen zusammen als Blaupause. Dafür liefert Spur J die Hülle als Daten.

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| J-78 | Der Musterstandort wird mit `serde` nach RON und JSON geschrieben und wieder gelesen. Ergebnis: Die gelesene Hülle ist gleich der geschriebenen; Räume, Flächen, Kennungen und Raumarten sind gleich. | Unit-Test | Schnell |
| J-79 | Dieselbe Hülle, in zwei verschiedenen Reihenfolgen aufgebaut, ergibt denselben Text und denselben Hash (Hash aus `engine/det`). | Unit-Test | Schnell |
| J-80 | Ein Text mit einer ungültigen Hülle (Wand unter falschem Winkel, Öffnung ohne Wand, Etage 5) wird beim Lesen abgelehnt und nennt die Codes aus den Kriterien oben. | Unit-Test | Schnell |
| J-81 | Drehen und Spiegeln: G2 und G3 werden um 1, 2 und 3 Vierteldrehungen gedreht und gespiegelt (wie `Blueprint::turned`). Ergebnis: Zahl der Räume und alle Flächen bleiben gleich (27 m², 22 m²), alle Punkte liegen wieder auf dem 1-m-Raster, vier Vierteldrehungen ergeben die Ausgangshülle. | Unit-Test | Schnell |
| J-82 | Verschieben: G6 um (7, −3) verschoben ergibt dieselben Räume und Flächen; Kennungen und Raumarten bleiben. | Unit-Test | Schnell |
| J-83 | Einpassen: Eine Hülle wird gegen ein Baufeld geprüft, in das sie nicht ganz passt (G6 auf einem Baufeld 8 × 8 m). Ergebnis: Liste der Wände außerhalb mit `wall_outside_site`; die Funktion ändert nichts. Das ist die Grundlage für „der Editor zeigt die Konflikte“ in Spur K. | Unit-Test | Schnell |

### Daten: Raumarten, Wandarten, Öffnungen

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| J-84 | `content/rooms/` enthält genau die neun Raumarten der Spec: Halle, Lager, Schalterraum, Büro, Pausenraum, Werkstatt, Technik, Kühlraum, gesicherter Raum (VORSCHLAG Kennungen: `hall`, `storage`, `counter_room`, `office`, `break_room`, `workshop`, `utility`, `cold_room`, `secure_room`). Jede hat Kosten je m² als Ganzzahl in Hundertsteln Coins größer als 0, einen Stil und eine Liste erlaubter Anlagen. | `cargo run -p content --bin content-check`, Test in `crates/content` | Schnell |
| J-85 | `content/walls/` enthält mindestens eine Wandart und genau die fünf Öffnungsarten der Spec: Tür, Fenster, Rolltor, Ladetor mit Rampe, Schaufenster (VORSCHLAG Kennungen: `door`, `window`, `roller_door`, `loading_gate`, `shop_window`). Jede hat Kosten je Meter in Hundertsteln Coins größer als 0; jede Öffnungsart hat eine Breite in ganzen Metern von mindestens 1 und die Merkmale begehbar, befahrbar, braucht Andockfläche. Erwartet: Tür begehbar; Fenster und Schaufenster weder begehbar noch befahrbar; Rolltor begehbar und befahrbar; Ladetor braucht Andockfläche. | `content-check`, Test in `crates/content` | Schnell |
| J-86 | Die Grenzen des Bauens stehen in den Daten und kommen als Parameter in den Crate: Rasterschritt 1 m, höchstens 4 Etagen, Höhe 3 bis 12 m, Schritt 1 m, Standard 3 m, Ebene der Anlagen 2,5 m (VORSCHLAG Datei `content/walls/rules.ron`). Ein Test baut die Hülle mit geänderten Parametern (höchstens 2 Etagen, Höhe 3 bis 6 m) und erhält `floor_limit` bei der dritten Etage und `floor_height_out_of_range` bei 7 m. | Unit-Test im Crate, `content-check` | Schnell |
| J-87 | `content-check` lehnt ab: eine Raumart mit einer erlaubten Anlage, die es in `content/grid_parts/` nicht gibt; eine doppelte Kennung; Kosten 0 oder negativ; eine Öffnungsart mit Breite 0; ein Ladetor ohne Tiefe der Andockfläche. Je Fall ein Test mit einer absichtlich falschen Datei. | Test in `crates/content` | Schnell |
| J-88 | Texte: Jede Raumart, Wandart und Öffnungsart hat einen Namensschlüssel, und jeder Problem- und Ablehnungscode aus J-75 hat einen Text-Schlüssel, je in `locales/de/chain_j.ftl` und `locales/en/chain_j.ftl` mit nicht leerem Text. | Schlüsselprüfung von `engine/l10n` über `content-check`; Test, der die Codeliste aus J-75 gegen beide Sprachdateien hält | Schnell |
| J-89 | Im Quelltext von `engine/buildkit` (ohne Tests) steht keiner der Namen aus J-84 und J-85 und keine der Zahlen 3, 12 und 4 als Grenze für Etagen oder Höhen; der Crate liest keine Datei aus `content/`, `balance/` oder `locales/`. | Wächter-Test in `crates/guards` (Suche im Quelltext), VORSCHLAG Name `buildkit_knows_no_game_values` | Schnell |

## Übergreifend

| ID | Kriterium | Prüfweg | Stufe |
| --- | --- | --- | --- |
| J-90 | Spielfrei: `engine/buildkit/Cargo.toml` nennt keine Crate unter `crates/`. Im Quelltext kommen die Wörter parcel, post, firm, customs und coin nicht vor (ohne Rücksicht auf Groß- und Kleinschreibung). | vorhandener Wächter `engine_crates_do_not_depend_on_game_crates` in `crates/guards/tests/workspace.rs`; Wortsuche im Wächter aus J-89 | Schnell |
| J-91 | Keine Gleitkommazahlen: `engine/buildkit/src/lib.rs` trägt `#![deny(clippy::float_arithmetic)]`, der Crate steht in der Liste des Wächters `game_logic_crates_deny_float_arithmetic`, und kein öffentlicher Typ hat ein Feld vom Typ `f32` oder `f64`. | Wächter-Test, `cargo clippy --workspace --all-targets` ohne Meldung | Schnell |
| J-92 | Determinismus: Eine feste Folge von 1.000 Handlungen (Wände setzen und entfernen, Öffnungen, Raumarten, Etagen; Zufallsstrom aus `engine/det`, fester Startwert) ergibt in zwei Läufen denselben Hash der Hülle, dieselbe Raumliste und dieselbe Problemliste. Der Hash ist im Test festgeschrieben. Der Crate benutzt keine `HashMap` oder `HashSet` mit zufälliger Reihenfolge in Ergebnissen. | Unit-Test mit festgeschriebenem Hash | Schnell |
| J-93 | Abgelehnte Handlungen ändern nichts: Nach jeder der Ablehnungen aus J-03 bis J-12, J-38, J-39, J-43 bis J-47 und J-50 bis J-58 ist der Hash der Hülle gleich dem Hash davor. | Unit-Test, in die jeweiligen Tests eingebaut | Schnell |
| J-94 | Kein Absturz: Die Folge aus J-92 mit zusätzlich 1.000 absichtlich ungültigen Handlungen (Punkte bis ±1.000.000 m, Etage 255, unbekannte Kennungen) läuft ohne Panic und ohne Überlauf durch; jede ungültige Handlung liefert eine Ablehnung mit Code. | Unit-Test | Schnell |
| J-95 | Rechenzeit: Ein Standort mit 2.000 Wandstücken, 300 Räumen und 400 Öffnungen auf 4 Etagen (fest erzeugt). Vollständige Raumerkennung und `check` zusammen dauern im Release-Build höchstens 20 ms; eine einzelne Wand setzen mit neuer Raumerkennung höchstens 2 ms (VORSCHLAG für beide Werte, Messung auf dem Entwicklungsrechner, Mittel aus 100 Läufen). | Messprogramm oder Test mit Zeitmessung im Crate, Ergebnis in `docs/berichte/` | Integration |
| J-96 | Speicher: Die Hülle aus J-95 belegt höchstens 2 MB (VORSCHLAG), gemessen über die Größe der serialisierten Form und die gezählten Elemente. | Test im Crate | Integration |
| J-97 | Tick unberührt: `engine/buildkit` wird nicht im Tick aufgerufen. Der Lasttest `cargo run --release -p sim --bin pp-loadtest` und `perf.stats` zeigen vor und nach dem Merge der Spur eine mittlere Tickdauer, die sich um höchstens 2 % unterscheidet. | `pp-loadtest`, `perf.stats`, Bericht in `docs/berichte/` | Lang |
| J-98 | Testzeit: Alle Tests von `engine/buildkit` zusammen laufen mit `cargo nextest run -p buildkit` in höchstens 5 Sekunden; kein einzelner Test braucht mehr als 1 Sekunde. Die Liste der 10 langsamsten Tests enthält nach dem Merge keinen Test dieser Spur über 1 Sekunde. | Ausgabe von cargo-nextest | Schnell |
| J-99 | Logs und Prüfungen: `cargo test --workspace`, `cargo clippy --workspace --all-targets` und `cargo run -p content --bin content-check` laufen ohne Fehler und ohne neue Warnung. | Merge-Tor `scripts/merge-to-main.sh` | Integration |
| J-100 | `docs/features.md` hat einen Eintrag „Freies Bauen, Logik“ mit Thread, Spec, Dateien (`engine/buildkit/`, `content/rooms/`, `content/walls/`), „Darf nicht kaputtgehen“ (Flächen der Grundrisse G1 bis G9, Codes der Prüfung, gleiche Eingabe ergibt gleichen Hash) und mindestens diesen Wächtern: die Tests zu J-16 bis J-21, J-59, J-66, J-92. `CLAUDE.md` nennt `engine/buildkit/` in der Tabelle „Orientierung im Code“; der Skill `engine-crates` nennt den Crate. | Wächter `features_register_is_valid`, `paths_in_agent_instructions_exist` | Schnell |

## Abnahme der Spur

Spur J ist fertig, wenn alle Kriterien J-01 bis J-100 erfüllt sind. Im Kern heißt das:

1. Die neun Grundrisse G1 bis G9 ergeben die Räume und Flächen aus der Tabelle oben (J-16 bis J-28, J-42).
2. Raster und Winkel werden durchgesetzt, jede Ablehnung hat einen Code und ändert nichts (J-01 bis J-14, J-93).
3. Etagen und Höhen halten die Entscheidungen von Keith ein: höchstens 4 Etagen, 3 bis 12 m, Standard 3 m, gemietete Fläche nur Erdgeschoss mit fester Hülle (J-37 bis J-47).
4. Die vier Prüfungen der Spec liefern ihre Codes: Raum ohne Tür, Stelle ohne Weg, Ladetor ohne Zufahrt, Anlage im ungeeigneten Raum (J-59 bis J-73).
5. Der Crate ist spielfrei, ganzzahlig und deterministisch (J-89 bis J-92), die Daten sind vollständig und zweisprachig (J-84 bis J-88).

Damit ist von der Verprobung der Spec der logische Unterbau von Station 0 („Bauen“) und von Variante 10 (Postshop im gemieteten Laden und auf gekauftem Grundstück) nachgewiesen. Station 0 selbst (Bauen über Kommandos, Kosten, Blaupausen) weist Spur K nach, das Bild Spur L und M.

## Rückfragen an Keith

1. **Wie wird die Fläche eines Raums gemessen?** Davon hängen die Zahl an der Wand beim Ziehen, die Kosten je m² und alle Flächen in den Tests ab. Optionen: (a) bis zur Wandachse, Wände haben in der Rechnung keine Dicke, ein Rechteck von 6 × 4 m hat 24 m²; (b) lichte Fläche innen abzüglich der Wanddicke, dasselbe Rechteck hätte bei 20 cm Wand rund 22 m² und die Flächen wären keine glatten Zahlen. EMPFEHLUNG: (a). Glatte Zahlen, exakt mit Ganzzahlen, und so rechnet auch Software Inc.
2. **Darf eine obere Etage über die Etage darunter hinausragen, und darf man unten eine Wand entfernen, auf der oben etwas steht?** Zählt für die Kriterien J-44 und J-45 und für das Dach. Optionen: (a) obere Etagen nur innerhalb des Umrisses der Etage darunter, tragende Wände unten sind gesperrt, solange oben etwas steht; (b) frei, Überstände erlaubt (Vordächer, Durchfahrten); (c) frei, aber als Prüfmeldung statt Ablehnung. EMPFEHLUNG: (a) für die erste Fassung; Durchfahrten und Vordächer später als eigene Bauteile.
3. **Öffnungen in schrägen Wänden?** Eine 45-Grad-Wand ist je Schritt 1,414 m lang; Türen und Tore mit ganzen Metern Breite passen dort nicht ins Raster, und die Bauteile der Hülle (Spur M) müssten schräge Tore können. Optionen: (a) Öffnungen nur in geraden Wänden (0 und 90 Grad); (b) nur Tür und Fenster auch in schrägen Wänden, Tore nicht; (c) alles überall. EMPFEHLUNG: (a), bei Bedarf später (b).
4. **Wie zählt ein Raum im Raum?** In G6 liegt ein Raum mit 6 m² frei in einer Halle mit 80 m² Außenmaß. Optionen: (a) die Halle hat 74 m² und zahlt die Raumart Halle für 74 m², der innere Raum seine Art für 6 m²; (b) die Halle zählt 80 m², der innere Raum zusätzlich 6 m². EMPFEHLUNG: (a), keine Fläche wird doppelt bezahlt.
5. **Mindestgröße für einen Raum?** Auf dem Raster ist der kleinste Raum ein Dreieck mit 0,5 m². Optionen: (a) keine Grenze in der Logik, die Prüfung meldet nichts; (b) Mindestfläche je Raumart in `content/rooms/` (z. B. Büro ab 4 m²) als Prüfmeldung. EMPFEHLUNG: (b) als Datenfeld mit Prüfmeldung `room_too_small`, Startwert je Raumart von Keith oder aus dem Balancing; bis dahin (a).
6. **Gibt es eine größte Gesamthöhe?** 4 Etagen mit je 12 m ergeben 48 m. Optionen: (a) keine Grenze; (b) Grenze für die Summe aus den Daten (z. B. 24 m), damit Standorte zum Stadtbild passen. EMPFEHLUNG: (b) mit einem Wert in den Daten, den Keith am Bild festlegt; bis dahin (a).

## Noch auszuarbeiten

1. **Länge schräger Wände für Kosten je Meter.** Die Spec nennt Kosten je Meter, eine 45-Grad-Wand ist aber ein Vielfaches von √2 m. Vorschlag: Länge in Millimetern, je Schritt 1.414 mm, Kosten abgerundet auf ganze Hundertstel Coins; Festlegung im Abschnitt „Freies Bauen“ ergänzen. Die Rundung der Kosten gehört zu Spur K.
2. **Treppen und Aufzüge.** Die Spec nennt sie, aber weder ein `build.*`-Kommando noch die Liste neuer Bauteile in `content/grid_parts/` enthält sie. Vorschlag: Treppe und Aufzug als Bauteile des Raster-Editors mit einem Merkmal „verbindet Etagen“; Spur K reicht sie als senkrechte Verbindungen an die Prüfung von Spur J (so sind J-63 und J-64 formuliert). Es fehlt auch, wie eine Treppe zwischen Etagen verschiedener Höhe (3 m und 12 m) aussieht und wie viel Grundfläche sie braucht.
3. **Außenflächen.** `build.yard` steht bei den Kommandos, aber keine Spur nennt Hof, Stellplätze, Zufahrt, Zaun, Schranke, Pförtnerhaus, Containerstellfläche und Gleisanschluss als ihren Inhalt, und es gibt keine Datendatei dafür. Die Prüfung „Ladetor ohne Zufahrt“ braucht sie. Vorschlag: Spur J führt Außenflächen als Rechtecke mit Art und dem Merkmal befahrbar im selben Modell (so sind J-66 bis J-69 formuliert); die Arten und Kosten kommen in eine neue Datei `content/yards/`, die Spur 0 anlegt und der Abschnitt „Daten“ nennt.
4. **Anschlusspunkt an die Straße.** Die Spec sagt „Andockfläche mit Zufahrt“, aber nicht, woher die Zufahrt zur Straße kommt (Grundstücksgrenze an einer Straße, eigener Anschluss). Vorschlag: Das Spiel (Spur K) gibt die Anschlusspunkte des Grundstücks aus dem Straßennetz herein; die Spec nennt die Regel, wann ein Grundstück einen Anschluss hat.
5. **Maße der Andockfläche.** Tiefe und Breite der Fläche vor einem Ladetor fehlen. Vorschlag: Feld je Öffnungsart in `content/walls/`, Startwert passend zu den Wendeflächen der Industriegebiete und zum Tor-Raster von 2 m dort. Dabei klären, ob Ladetore auf dem 1-m-Raster der Wände oder auf dem 2-m-Raster der vorhandenen Hallen sitzen.
6. **Abgrenzung der Prüfung „Stelle ohne Weg für Personal“.** Spur J prüft auf Raumebene (Türen, Treppen). Wege zwischen Bauteilen innerhalb eines Raums prüft der Raster-Editor („fehlende Wege für Personal“ in `raster-editor.md`). Die Spec sollte sagen, dass beide Prüfungen zusammen gelten und welcher Code von wem kommt.
7. **Erlaubte Anlagen je Raumart.** Die Liste in `content/rooms/` verweist auf Bauteile, die erst andere Spuren anlegen (Schalter, Regal, Brieflinie). Vorschlag: Raumarten erlauben Aufgaben (`role` der Bauteile) oder Markierungen statt einzelner Kennungen; dann bleibt die Datei stabil, wenn neue Bauteile kommen. Die Spec sollte je Raumart die erlaubten Aufgaben als Tabelle nennen und sagen, was Kühlraum und gesicherter Raum bewirken (Markierungen `cooling`, `secure` aus dem Raster-Editor).
8. **Abfragen für Räume und Prüfmeldungen.** Die Liste der Abfragen der Spec enthält keine für die Hülle. Damit Claude ohne Fenster Räume, Flächen und Prüfmeldungen eines Standorts lesen kann, fehlen Namen wie `query.site.rooms` und `query.build.check` (Vorschlag) im Vertrag von Spur 0; sie gehören zu Spur K und geben die Ergebnisse von Spur J aus.
9. **Wandarten.** Die Spec nennt „Wandarten“ ohne Liste. Vorschlag: Außenwand, Innenwand, Glaswand als Startmenge, mit Kosten je Meter; ob die Art von selbst aus der Lage folgt (außen oder innen) oder gewählt wird, sollte dastehen.
10. **Raumkennung beim Teilen und Vereinen.** Die Regel aus J-32 und J-33 (der Teil mit der ersten Ecke behält Kennung und Raumart) ist ein Vorschlag; für Spur K (Rückgängig, Kosten beim Umwidmen) und Spur L (Anzeige) sollte sie in der Spec stehen.
11. **Dachflächen bei Rücksprüngen.** Liegt eine obere Etage nur über einem Teil der unteren, entsteht unten eine Dachfläche. Spur J liefert den Umriss je Etage (J-48); wer daraus die freien Dachflächen bildet (J oder M), ist offen.
12. **Bezug zum Kugelraster.** `engine/grid` rechnet in Dezimetern und dehnt Zellen je Band um bis zu 5 %; `engine/blueprint` zählt deshalb Zellen statt Meter. Für die Hülle ist festzulegen, dass ihre Meter die Zellen des Grundstücks sind (ein Wandschritt gleich eine 1-m-Zelle), damit Flächen überall gleich zählen. So sind die Kriterien gemeint.

## Fehlende Referenzbilder

Keine. Spur J ist reine Logik und braucht keinen Bildvergleich. Das Referenzbild „Baumodus mit gezogenen Wänden und Raumstilen“ fehlt laut Spec und gehört zu den Spuren L und R.
