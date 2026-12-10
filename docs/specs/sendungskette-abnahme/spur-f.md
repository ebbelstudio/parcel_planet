# Abnahmekriterien Spur F: Fahrpläne und Leitwege

Stand: 10.12.2026. Grundlage: docs/specs/sendungskette.md (Abschnitte „Begriffe“, „Leitwege“, „Transporte“ soweit Fahrplan, „Sortierung“ Punkt „Schluss“, „Firmen und die Staatspost“ Punkt „Fahrplan der Staatspost“, „Parallelplan“, „Engine oder Spiel“), CLAUDE.md, Skill `engine-crates`.

## Umfang

Spur F liefert den spielfreien Engine-Crate `engine/timetable`: ein Netz aus Knoten und gerichteten Strecken mit periodischem Fahrplan (Abfahrt, Ankunft, Schluss), die Suche nach der frühesten Ankunft und je Knoten eine Leitwegtabelle (Zielschlüssel, nächster Knoten, nächste Abfahrt). Eigene Dateien sind ausschließlich `engine/timetable/` (Quelltext, Tests, Benchmark). Bauabschnitt S5. Der Crate kennt keine Sendung, keine Firma, keine Postleitzahl, keinen Zoll und keine Datei aus `content/` oder `balance/`; er rechnet nur mit Ganzzahlen und ist deterministisch.

Nicht zum Umfang gehören: das Netz einer Firma, `line.set`, `route.table`, `firm.network`, die Events `line.departed` und `line.arrived`, der Laderaum und was nicht mitgenommen wird (Spur G), Stellplätze auf Schiff, Zug und Flug (Spur H), die Ablehnung `no_route` bei der Annahme (Spuren A, B, G), der Sortierplan (Spur E) und die Fahrplanwerte der Staatspost (Spur O).

Im Dokument heißen die Dinge des Crates neutral: Knoten (im Spiel ein Standort), Strecke (gerichtete Verbindung zweier Knoten mit Verkehrsart und Fahrplan), Abfahrt (ein Eintrag im Fahrplan einer Strecke), Zielschlüssel (im Spiel eine Postleitzahl oder ein Zielstandort), Klasse (im Spiel Standard oder Express), Verkehrsart (im Spiel Lkw, Bahn, Schiff, Flug). Alle Typ- und Funktionsnamen legt Spur 0 fest; wo dieses Dokument einen Namen nennt, ist er ein VORSCHLAG.

Zeiten in den Rechenbeispielen sind ganze Zeiteinheiten; ein Tag hat dort 1.440 Einheiten, eine Woche 10.080. Der Crate bekommt die Periodenlänge als Parameter und kennt keine Uhr des Spiels. Schreibweise: „Tag 1, 240“ bedeutet 1 × 1.440 + 240 = 1.680.

## Voraussetzungen

| Von | Was |
| --- | --- |
| Spur 0 | Gerüst `engine/timetable` mit öffentlicher Schnittstelle, Eintrag als Workspace-Mitglied, Zeile in der Orientierungstabelle von CLAUDE.md, Eintrag von `engine/timetable/src/lib.rs` in der Liste des Wächter-Tests `game_logic_crates_deny_float_arithmetic` (`crates/guards/tests/workspace.rs`). Fehlt einer dieser Punkte, bittet Spur F den Thread der Spur 0 über den Koordinator. |
| `engine/det` | Hash für die Prüfsumme der Tabellen, Zufallsstrom für die Zufallsnetze der Tests. |
| Andere Spuren | keine. Spur F ist ohne jede andere Spur abnehmbar. |

Testwelt: keine Datei aus `content/setups/`. Spur F testet mit eigenen Netzen, die als Baufunktionen in den Tests des Crates liegen (VORSCHLAG: `engine/timetable/src/tests.rs`, Aufbau wie `engine/blueprint/src/tests.rs`). Die Beispielnetze N1 bis N7 unten sind diese Netze. Zufallsnetze entstehen aus einem festen Startwert über `engine/det`.

### Beispielnetze

Wenn nicht anders gesagt: Periode ein Tag (1.440), jede Abfahrt täglich, Schluss 0 vor der Abfahrt, Umsteigezeit an jedem Knoten 0, eine Klasse, eine Verkehrsart. Die Nummern der Strecken (S1, S2 …) sind ihre IDs in aufsteigender Folge.

| Netz | Knoten | Strecken (Abfahrt, Ankunft als Abstand zur Abfahrt in Klammern) |
| --- | --- | --- |
| N1 Kette | A, B, C | S1 A→B ab 1.320 (Fahrzeit 240, an Tag 1, 120); S2 B→C ab 240 (Fahrzeit 180, an 420) |
| N2 Gleichstand | A, B, C, D | S1 A→B ab 100 (100); S2 A→C ab 100 (100); S3 B→D ab 300 (100); S4 C→D ab 300 (100) |
| N3 Direkt gegen Umweg, gleiche Ankunft | A, B, D | S1 A→B ab 100 (100); S2 B→D ab 300 (600, an 900); S3 A→D ab 500 (400, an 900) |
| N4 Umweg schneller | A, B, D | S1 A→D ab 100 (900, an 1.000); S2 A→B ab 200 (100); S3 B→D ab 400 (400, an 800) |
| N5 Kein Weg | A, B, X | S1 A→B ab 100 (100); X hat keine Strecke |
| N6 Verkehrsarten | A, Z | S1 A→Z Verkehrsart „sea“ ab 0 (Fahrzeit 4.320, Kosten 100); S2 A→Z Verkehrsart „air“ ab 600 (Fahrzeit 300, Kosten 900); S3 A→Z Verkehrsart „road“ ab 60 (Fahrzeit 1.940, an 2.000, Kosten 300). Klasse „standard“ darf „sea“ und „road“, Klasse „express“ darf alle. |
| N7 Woche | A, B, C | wie N1, aber Periode eine Woche (10.080); S1 fährt an allen sieben Tagen, S2 an den Tagen 0 bis 5 und nicht an Tag 6 |

## Kriterien

### Fahrplan: Netz, Strecken, Abfahrten

| ID | Kriterium (Ausgangslage, Handlung, erwartetes Ergebnis) | Prüfweg | Stufe |
| --- | --- | --- | --- |
| F-01 | Ausgangslage: leeres Netz mit Periode 1.440. Handlung: Knoten A, B, C und die Strecken von N1 anlegen, danach Knoten und Strecken auflisten. Ergebnis: 3 Knoten, 2 Strecken, jede Strecke mit Start, Ziel, Verkehrsart, Abfahrt, Fahrzeit und Schluss genau wie eingegeben; die Auflistung ist nach ID aufsteigend sortiert. | Unit-Test im Crate | Schnell |
| F-02 | Ausgangslage: N1. Handlung: „nächste Abfahrt der Strecke S1 ab Zeit t“ für t = 0, 1.320, 1.321 und Tag 3, 0 abfragen. Ergebnis: 1.320; 1.320; 2.760; 5.640 (Tag 3, 1.320). Eine Abfahrt genau zur Anfragezeit zählt als erreichbar. | Unit-Test | Schnell |
| F-03 | Ausgangslage: Strecke mit drei Abfahrten je Tag (ab 300, 700, 1.100). Handlung: nächste Abfahrt ab 301, ab 1.101. Ergebnis: 700; 1.740 (Tag 1, 300). | Unit-Test | Schnell |
| F-04 | Ausgangslage: N7. Handlung: nächste Abfahrt von S2 ab Tag 5, 241 und ab Tag 6, 0. Ergebnis: in beiden Fällen Tag 7, 240 = 10.320 (Tag 6 fällt aus, der Fahrplan beginnt in der nächsten Woche wieder bei Tag 0). | Unit-Test | Schnell |
| F-05 | Ausgangslage: N1, S1 ändert sich auf eine Fahrzeit von 1.500 (länger als die Periode). Handlung: Ankunft der Abfahrt 1.320 abfragen. Ergebnis: 2.820. Fahrzeiten über die Periodengrenze und länger als eine Periode (Seeweg über mehrere Tage) werden richtig addiert. | Unit-Test | Schnell |
| F-06 | Ausgangslage: Strecke mit einem Versatz der Phase von 180 (im Spiel: Ortszeit des Startknotens) und Abfahrt 1.320 im Fahrplan. Handlung: nächste Abfahrt ab 0. Ergebnis: Der Crate rechnet nur in absoluter Zeit; die Abfahrt liegt bei dem Wert, den der Aufrufer als absolute Zeit im Fahrplan angibt. Es gibt im Crate keine Zeitzone und keinen Wochentagsnamen; der Test belegt das mit zwei Strecken gleicher Ortsabfahrt, die der Aufrufer mit 1.320 und 1.140 einträgt und die genau dort abfahren. | Unit-Test | Schnell |
| F-07 | Negativfälle beim Aufbau, je ein Fehlerwert statt Absturz (Namen VORSCHLAG): Strecke mit unbekanntem Knoten (`UnknownNode`); Start gleich Ziel (`SelfLoop`); Fahrzeit 0 (`ZeroDuration`); Abfahrt außerhalb der Periode (`DepartureOutsidePeriod`); Schluss länger als die Periode (`CutoffTooLong`); doppelte ID eines Knotens oder einer Strecke (`DuplicateId`); Periode 0 (`ZeroPeriod`); Strecke ohne jede Abfahrt (`EmptySchedule`). Nach jedem abgelehnten Aufruf ist das Netz unverändert (Prüfsumme gleich wie vorher). | Unit-Test, ein Fall je Fehler | Schnell |
| F-08 | Ausgangslage: Zeiten nahe der oberen Grenze des Zeittyps (Anfrage bei größter darstellbarer Zeit minus 10). Handlung: nächste Abfahrt und früheste Ankunft abfragen. Ergebnis: Fehlerwert `TimeOverflow` (VORSCHLAG) oder „nicht erreichbar“, nie ein Überlauf, nie ein Absturz, auch nicht im Release-Build. | Unit-Test, zusätzlich im Release-Profil | Schnell |
| F-09 | Ausgangslage: Zufallsstrom mit festem Startwert. Handlung: 10.000 zufällige Folgen aus Anlegen, Ändern, Entfernen und Abfragen, darunter ungültige Eingaben. Ergebnis: kein Absturz; jede Antwort ist ein gültiges Ergebnis oder ein Fehlerwert aus F-07 oder F-08. | Unit-Test mit `engine/det` | Schnell |

### Schluss und Umsteigezeit

| ID | Kriterium | Prüfweg | Stufe |
| --- | --- | --- | --- |
| F-10 | Ausgangslage: N1, S1 mit Schluss 60 (Schlusszeit 1.260). Handlung: früheste Ankunft von A nach C ab t = 1.260. Ergebnis: Abfahrt 1.320, Ankunft in C bei Tag 1, 420 = 1.860. Wer genau zum Schluss da ist, kommt mit. | Unit-Test | Schnell |
| F-11 | Ausgangslage: wie F-10. Handlung: ab t = 1.261. Ergebnis: Abfahrt in A erst 2.760, Ankunft in B 3.000, Abfahrt in B 3.120, Ankunft in C 3.300. Der verpasste Schluss kostet genau eine Periode (3.300 − 1.860 = 1.440). | Unit-Test | Schnell |
| F-12 | Ausgangslage: wie F-10. Handlung: „Schluss für Ziel C am Knoten A ab t = 0“ abfragen. Ergebnis: nächster Knoten B, nächste Abfahrt 1.320, nächster Schluss 1.260. Der Wert ist der, den das Feld `route` der Sendung (nächstes Ziel, nächster Schluss) braucht. | Unit-Test | Schnell |
| F-13 | Ausgangslage: N1, Umsteigezeit an B 60. Handlung: A nach C ab 600. Ergebnis: Ankunft in B 1.560, bereit 1.620, Abfahrt 1.680, Ankunft in C 1.860. | Unit-Test | Schnell |
| F-14 | Verpasster Anschluss. Ausgangslage: N1, Umsteigezeit an B 180. Handlung: A nach C ab 600. Ergebnis: bereit in B 1.740, die Abfahrt 1.680 ist verpasst, nächste Abfahrt 3.120, Ankunft in C 3.300. | Unit-Test | Schnell |
| F-15 | Ausgangslage: N1, Umsteigezeit an B 60 und Schluss von S2 60. Handlung: A nach C ab 600. Ergebnis: bereit in B 1.620, Schlusszeit von S2 ist 1.620, Anschluss erreicht, Ankunft in C 1.860. Mit Umsteigezeit 61: Ankunft in C 3.300. Umsteigezeit und Schluss addieren sich. | Unit-Test | Schnell |
| F-16 | Ausgangslage: N1, Umsteigezeit an A 500. Handlung: A nach C ab 1.000 mit Start am Knoten A. Ergebnis: Abfahrt 1.320. Die Umsteigezeit gilt nur nach einer Ankunft per Strecke, nicht am Startknoten; dort zählt nur der Schluss. (VORSCHLAG, siehe „Noch auszuarbeiten“ 2.) | Unit-Test | Schnell |

### Früheste Ankunft

| ID | Kriterium | Prüfweg | Stufe |
| --- | --- | --- | --- |
| F-17 | Ausgangslage: N1. Handlung: A nach C ab 600. Ergebnis: Weg A, B, C über S1 und S2; Abfahrten 1.320 und 1.680; Ankunft 1.860. Das Ergebnis nennt die ganze Folge aus Knoten, Strecken, Abfahrts- und Ankunftszeiten. | Unit-Test | Schnell |
| F-18 | Ausgangslage: N4. Handlung: A nach D ab 0. Ergebnis: Weg über B mit Ankunft 800, nicht die direkte Strecke mit Ankunft 1.000. Die frühere Ankunft schlägt die frühere Abfahrt und die kleinere Zahl an Strecken. | Unit-Test | Schnell |
| F-19 | Ausgangslage: N1. Handlung: Start gleich Ziel (A nach A ab 600). Ergebnis: Ankunft 600, leere Folge von Strecken, kein nächster Knoten. | Unit-Test | Schnell |
| F-20 | Kein Weg. Ausgangslage: N5. Handlung: A nach X ab 0; B nach A ab 0 (Strecke nur in Gegenrichtung). Ergebnis: beide Male das Ergebnis „nicht erreichbar“ als eigener Wert (VORSCHLAG `Unreachable`), kein Fehler, kein Absturz, keine Endlosschleife (Laufzeit unter 1 ms). Das Spiel bildet daraus `parcel.accept.rejected` mit Grund `no_route`. | Unit-Test | Schnell |
| F-21 | Ausgangslage: N7. Handlung: A nach C ab Tag 5, 600 = 7.800. Ergebnis: Abfahrt in A 8.520, Ankunft in B 8.760 (Tag 6, 120), S2 fährt an Tag 6 nicht, Abfahrt in B 10.320, Ankunft in C 10.500. | Unit-Test | Schnell |
| F-22 | Ausgangslage: Netz mit Kreis (A→B, B→C, C→A, C→D), Abfahrten stündlich. Handlung: A nach D ab 0. Ergebnis: Weg A, B, C, D; kein Knoten kommt im Weg zweimal vor. | Unit-Test | Schnell |
| F-23 | Vergleich mit einer einfachen Vollsuche. Ausgangslage: 500 Zufallsnetze mit 3 bis 8 Knoten, 0 bis 20 Strecken, 1 bis 3 Abfahrten je Strecke, zufälligem Schluss und zufälliger Umsteigezeit, fester Startwert. Handlung: für jedes Knotenpaar und 5 Startzeiten die früheste Ankunft rechnen und mit einer im Test geschriebenen Vollsuche über alle Wege ohne Knotenwiederholung vergleichen. Ergebnis: Ankunftszeit in allen Fällen gleich; „nicht erreichbar“ genau dann, wenn die Vollsuche keinen Weg findet. | Unit-Test mit `engine/det` | Schnell |
| F-24 | Ausgangslage: N1. Handlung: A nach C für zwei Startzeiten t1 < t2. Ergebnis: Ankunft(t1) ≤ Ankunft(t2). Über die 500 Zufallsnetze aus F-23 gilt das für jedes Paar und je 20 Zeitpaare: Wer später losgeht, kommt nie früher an. | Unit-Test | Schnell |
| F-25 | Ausgangslage: N1, Anfrage von B nach C ab 1.560 (Sendung steht nach Fehlsortierung oder Verspätung an einem beliebigen Knoten). Ergebnis: Abfahrt 1.680, Ankunft 1.860. Jeder Knoten des Netzes kann Start einer Anfrage sein, zu jeder Zeit; der Crate setzt keinen vorher gerechneten Weg voraus. | Unit-Test | Schnell |

### Gleichstand

Die Regel der Rangfolge ist ein VORSCHLAG (siehe „Noch auszuarbeiten“ 1): erstens früheste Ankunft, zweitens weniger Strecken, drittens die kleinere ID der ersten Strecke. Verbindlich und unabhängig vom Vorschlag ist: Das Ergebnis hängt nie von der Reihenfolge des Anlegens, von einer Speicheradresse oder vom Lauf ab.

| ID | Kriterium | Prüfweg | Stufe |
| --- | --- | --- | --- |
| F-26 | Ausgangslage: N2. Handlung: A nach D ab 0. Ergebnis: Ankunft 400 auf beiden Wegen mit je 2 Strecken; gewählt wird der Weg über B (erste Strecke S1 vor S2). | Unit-Test | Schnell |
| F-27 | Ausgangslage: N3. Handlung: A nach D ab 0. Ergebnis: beide Wege kommen bei 900 an; gewählt wird die direkte Strecke S3 (eine Strecke statt zwei). | Unit-Test | Schnell |
| F-28 | Ausgangslage: N2 und N3, jeweils in allen 24 Reihenfolgen des Anlegens der vier Knoten und in umgekehrter Reihenfolge der Strecken aufgebaut (IDs bleiben gleich). Handlung: dieselben Anfragen wie F-26 und F-27 und die Prüfsumme aller Tabellen. Ergebnis: in allen Aufbauten derselbe Weg und dieselbe Prüfsumme. | Unit-Test | Schnell |
| F-29 | Ausgangslage: Zufallsnetz mit 200 Knoten und 1.000 Strecken, fester Startwert. Handlung: Netz und alle Tabellen in einem Prozess 10-mal aufbauen und zusätzlich in zwei getrennten Testprozessen. Ergebnis: Prüfsumme der Tabellen in allen Läufen gleich und gleich dem im Test hinterlegten Festwert. Im Quelltext des Crates bestimmt keine Iteration über `HashMap` oder `HashSet` eine Ausgabe (Prüfung über diesen Test, nicht über Textsuche). | Unit-Test mit Festwert | Schnell |

### Klassen, Verkehrsarten und Vorgaben

| ID | Kriterium | Prüfweg | Stufe |
| --- | --- | --- | --- |
| F-30 | Express zuerst. Ausgangslage: N6. Handlung: A nach Z ab 0 für Klasse „express“ und für Klasse „standard“. Ergebnis: express nimmt S2 („air“), Ankunft 900; standard darf „air“ nicht und nimmt S3 („road“), Ankunft 2.000 (früher als „sea“ mit 4.320). | Unit-Test | Schnell |
| F-31 | Ausgangslage: N6, Klasse „standard“ darf nur „sea“. Handlung: A nach Z ab 0 und ab 1. Ergebnis: Ankunft 4.320 und Tag 1, 0 + 4.320 = 5.760. | Unit-Test | Schnell |
| F-32 | Vorgabe eines Verkehrsmittels je Verbindung. Ausgangslage: N6, Vorgabe „von A nach Z nur sea“ für alle Klassen. Handlung: A nach Z ab 0 für „express“. Ergebnis: S1, Ankunft 4.320. Nach dem Entfernen der Vorgabe wieder S2 mit Ankunft 900. | Unit-Test | Schnell |
| F-33 | Ausgangslage: N6, Vorgabe „von A nach Z nur rail“, eine Strecke dieser Verkehrsart gibt es nicht. Handlung: A nach Z ab 0. Ergebnis (VORSCHLAG, siehe Rückfrage 3): „nicht erreichbar“ mit dem Zusatz, dass eine Vorgabe den Weg sperrt (VORSCHLAG `BlockedByPreset` mit Knotenpaar), kein stilles Ausweichen auf eine andere Verkehrsart. | Unit-Test | Schnell |
| F-34 | Ausgangslage: Netz A→B („road“), B→Z („sea“ und „air“ wie N6, Abfahrten 240 Einheiten nach der Ankunft in B), Vorgabe nur für das Paar B, Z: „sea“. Handlung: A nach Z für „express“. Ergebnis: Der Weg nutzt A→B und dann die Strecke „sea“; die Vorgabe wirkt auf das Knotenpaar, gleich von welchem Startknoten die Anfrage kommt. | Unit-Test | Schnell |
| F-35 | Billigster Weg (VORSCHLAG, gilt nur, wenn Rückfrage 1 so entschieden wird). Ausgangslage: N6 mit ganzzahligen Kosten je Strecke, Anfrageart „billigster Weg“, Klasse „standard“. Handlung: A nach Z ab 0. Ergebnis: S1 („sea“, Kosten 100, Ankunft 4.320) statt S3 (Kosten 300, Ankunft 2.000). Bei gleichen Kosten entscheidet die frühere Ankunft, danach die Regel aus „Gleichstand“. Kosten sind Ganzzahlen ohne Einheit; der Crate kennt keine Währung. | Unit-Test | Schnell |
| F-36 | Ausgangslage: N6. Handlung: Klassen und Verkehrsarten mit anderen Namen und Nummern anlegen (5 Klassen, 7 Verkehrsarten). Ergebnis: Der Crate nimmt beliebig viele Klassen und Verkehrsarten als Daten des Aufrufers an; im Quelltext des Crates steht keine feste Liste. | Unit-Test, Textsuche in F-53 | Schnell |

### Leitwegtabelle

| ID | Kriterium | Prüfweg | Stufe |
| --- | --- | --- | --- |
| F-37 | Ausgangslage: N1, Zielschlüssel 100 → Knoten C, 200 → Knoten B, 300 → Knoten A. Handlung: Tabelle des Knotens A zur Zeit 600 für die eine Klasse abfragen. Ergebnis: genau drei Zeilen, nach Zielschlüssel aufsteigend: 100 → nächster Knoten B, nächste Abfahrt 1.320, Schluss 1.320, Ankunft am Ziel 1.860; 200 → B, 1.320, 1.320, 1.560; 300 → „hier“ (Ziel ist der Knoten selbst), keine Abfahrt. | Unit-Test | Schnell |
| F-38 | Ausgangslage: N5, Zielschlüssel 900 → Knoten X. Handlung: Tabelle von A. Ergebnis: Die Zeile 900 ist als „nicht erreichbar“ ausgewiesen (VORSCHLAG: Zeile bleibt in der Tabelle, damit `route.table` die Lücke zeigen kann); jeder angelegte Zielschlüssel kommt in jeder Tabelle genau einmal vor. | Unit-Test | Schnell |
| F-39 | Ausgangslage: N1 wie F-37. Handlung: Tabelle von A zu den Zeiten 600, 1.320, 1.321. Ergebnis: nächste Abfahrt für Ziel 100: 1.320; 1.320; 2.760. Die Tabelle nennt immer die nächste noch erreichbare Abfahrt zur Anfragezeit. | Unit-Test | Schnell |
| F-40 | Ausgangslage: N6 mit Zielschlüssel 500 → Z. Handlung: Tabelle von A zur Zeit 0 je Klasse. Ergebnis: „express“: nächste Abfahrt 600 über S2; „standard“: nächste Abfahrt 60 über S3. Die Tabelle wird je Klasse geführt. | Unit-Test | Schnell |
| F-41 | Tabelle und Wegsuche stimmen überein. Ausgangslage: die 500 Zufallsnetze aus F-23, je Knoten ein Zielschlüssel. Handlung: von jedem Knoten zu jedem Zielschlüssel dem Eintrag „nächster Knoten, nächste Abfahrt“ Sprung für Sprung folgen (am nächsten Knoten wieder dessen Tabelle zur Ankunftszeit plus Umsteigezeit fragen). Ergebnis: Die Folge endet nach höchstens (Knotenzahl − 1) Sprüngen am Zielknoten, die Ankunftszeit ist gleich der frühesten Ankunft aus der direkten Anfrage, und kein Knoten wird zweimal besucht. Eine Sendung, die nur den Tabellen folgt, kann nicht im Kreis fahren. | Unit-Test | Schnell |
| F-42 | Ausgangslage: zwei Zielschlüssel zeigen auf denselben Knoten; ein Zielschlüssel wird auf einen anderen Knoten umgehängt. Handlung: Tabellen vor und nach dem Umhängen. Ergebnis: Vorher haben beide Schlüssel dieselbe Zeile bis auf den Schlüssel; nachher folgt der umgehängte Schlüssel dem neuen Knoten. Ein Zielschlüssel auf einen unbekannten Knoten wird mit `UnknownNode` abgelehnt. | Unit-Test | Schnell |
| F-43 | Ausgangslage: Zufallsnetz aus F-29. Handlung: Netz und Zielschlüssel serialisieren (serde), neu laden, Tabellen neu rechnen. Ergebnis: Prüfsumme der Tabellen gleich wie vor dem Speichern. Das Spiel kann Tabellen nach dem Laden eines Spielstands neu rechnen, ohne dass sich ein Ergebnis ändert. | Unit-Test | Schnell |

### Neuberechnung bei Fahrplanänderung

| ID | Kriterium | Prüfweg | Stufe |
| --- | --- | --- | --- |
| F-44 | Ausgangslage: N1, Anfrage A nach C ab 600 ergibt 1.860. Handlung: S2 auf Abfahrt 100 ändern (liegt vor der Ankunft in B bei Tag 1, 120). Ergebnis: neue Antwort Abfahrt in B Tag 2, 100 = 2.980, Ankunft 3.160. Danach zweite Abfahrt für S2 bei 300 ergänzen: Abfahrt in B 1.740, Ankunft 1.920. | Unit-Test | Schnell |
| F-45 | Ausgangslage: N1. Handlung: S2 entfernen. Ergebnis: A nach C und B nach C „nicht erreichbar“, Tabellenzeile für den Zielschlüssel von C in allen Knoten außer C „nicht erreichbar“. S2 wieder anlegen: Ergebnisse wie in F-17. | Unit-Test | Schnell |
| F-46 | Ausgangslage: Zufallsnetz aus F-29. Handlung: 200 zufällige Änderungen nacheinander (Strecke anlegen, entfernen, Abfahrt ändern, Schluss ändern, Umsteigezeit ändern, Vorgabe setzen, Zielschlüssel umhängen); nach jeder Änderung die Prüfsumme aller Tabellen mit der eines aus denselben Daten frisch aufgebauten Netzes vergleichen. Ergebnis: in allen 200 Schritten gleich. Eine Neuberechnung in Teilen darf nie von der vollen Neuberechnung abweichen. | Unit-Test mit `engine/det` | Schnell |
| F-47 | Ausgangslage: N1. Handlung: Änderungsstand des Netzes (VORSCHLAG `revision`, Ganzzahl) vor und nach einer Änderung lesen; danach eine abgelehnte Änderung (F-07) ausführen. Ergebnis: Der Stand steigt bei jeder angenommenen Änderung um genau 1 und bleibt bei einer abgelehnten gleich. Jede Antwort (Weg, Tabelle) trägt den Stand, mit dem sie gerechnet wurde, damit der Aufrufer veraltete Antworten erkennt. | Unit-Test | Schnell |
| F-48 | Ausgangslage: N1, eine Anfrage wurde vor der Änderung beantwortet. Handlung: Fahrplan ändern, dieselbe Anfrage erneut stellen, ohne einen eigenen Aufruf zum Neurechnen. Ergebnis: Die Antwort entspricht dem neuen Fahrplan. Es gibt keinen Zustand, in dem der Crate nach einer Änderung eine Antwort mit altem Fahrplan und neuem Stand liefert. | Unit-Test | Schnell |

### Kapazität und nicht Mitgenommenes

Die Spec verlangt keine Kapazität in der Leitwegrechnung: Was nicht in den Laderaum passt, bleibt stehen (Spur G), ein volles Schiff lässt den Container bis zur nächsten Abfahrt stehen (Spur H). Spur F liefert dafür nur die Folgeabfahrt. Ob die Wegsuche gebuchte Plätze vorab berücksichtigen soll, ist Rückfrage 4.

| ID | Kriterium | Prüfweg | Stufe |
| --- | --- | --- | --- |
| F-49 | Ausgangslage: N1; eine Sendung hat die Abfahrt 1.320 von S1 nicht bekommen (voll). Handlung: „nächste Abfahrt von S1 nach der Abfahrt 1.320“ (ausschließend) abfragen und die Tabelle von A zur Zeit 1.321 für das Ziel C lesen. Ergebnis: 2.760; Tabelle nennt B, Abfahrt 2.760, Ankunft am Ziel 3.300. Der Aufrufer kann nicht Mitgenommenes ohne Sonderweg auf die nächste Abfahrt setzen. | Unit-Test | Schnell |
| F-50 | Ausgangslage: Netz mit zwei Wegen A nach D: über B (Ankunft 800) und direkt (Ankunft 1.000), wie N4. Handlung: Anfrage mit einer vom Aufrufer übergebenen Liste gesperrter Abfahrten (S3 um 400 gesperrt, im Spiel: ausgebucht oder ausgefallen). Ergebnis: Ankunft 1.000 über S1. Ohne Sperrliste wieder 800. Die Sperrliste ändert das Netz und seinen Änderungsstand nicht. (VORSCHLAG; entfällt, wenn Rückfrage 4 mit „nein“ entschieden wird und Spur 0 die Schnittstelle ohne Sperrliste festlegt.) | Unit-Test | Schnell |

### Engine oder Spiel: der Crate ist spielfrei

| ID | Kriterium | Prüfweg | Stufe |
| --- | --- | --- | --- |
| F-51 | `engine/timetable/Cargo.toml` hängt an keinem Crate unter `crates/`. Erlaubte Abhängigkeiten: `det`, `serde`, für Tests `ron`. | Wächter-Test `engine_crates_do_not_depend_on_game_crates` in `crates/guards/tests/workspace.rs` (erfasst jeden Ordner unter `engine/` von selbst) | Schnell |
| F-52 | `engine/timetable/src/lib.rs` enthält `#![deny(clippy::float_arithmetic)]` und steht in der Liste von `game_logic_crates_deny_float_arithmetic`. Im ganzen Ordner `engine/timetable/src/` kommen die Typen `f32` und `f64` nicht vor, auch nicht in Tests und im Benchmark (Zeitmessung über `Duration` in ganzen Mikrosekunden). | Wächter-Test (Eintrag durch Spur 0), `cargo clippy --workspace --all-targets` ohne Befund, Textsuche als Test im Crate | Schnell |
| F-53 | Der Quelltext unter `engine/timetable/` (Bezeichner, Kommentare, Fehlertexte, Testnamen) enthält keines der Wörter `parcel`, `post`, `postal`, `customs`, `firm`, `coin`, `cent`, `truck`, `ship`, `express` außerhalb von Testdaten in Anführungszeichen (VORSCHLAG der Wortliste). Er liest keine Datei aus `content/`, `balance/` oder `locales/` und enthält keinen Pfad dorthin. | Unit-Test im Crate, der die eigenen Quelldateien durchsucht | Schnell |
| F-54 | Alle Werte (Periode, Fahrzeiten, Schluss, Umsteigezeiten, Kosten, Klassen, Verkehrsarten, Vorgaben) kommen als Parameter oder Daten des Aufrufers herein. Im Quelltext außerhalb der Tests steht keine Zahl mit fachlicher Bedeutung (keine 1.440, keine 7, keine 24). | Unit-Test mit Textsuche nach den Literalen 1440, 10080, 86400 außerhalb von Testmodulen; Durchsicht beim Merge | Schnell |
| F-55 | Der Crate enthält keinen für Menschen bestimmten Text. Fehler sind Werte eines Aufzählungstyps mit Feldern (IDs, Zeiten); das Spiel bildet sie auf Text-Schlüssel in `locales/de/` und `locales/en/` ab (Spur G). | Durchsicht der öffentlichen Schnittstelle, Unit-Test: jeder Fehlerwert ist ohne Text vergleichbar (`PartialEq`) | Schnell |
| F-56 | Der Crate ruft keine Uhr, keinen Zufall außerhalb von `engine/det`, kein Dateisystem und kein Netz auf. `std::time` kommt nur im Benchmark vor. Die öffentliche Schnittstelle enthält kein `unsafe`. | Unit-Test mit Textsuche nach `std::time`, `SystemTime`, `rand::`, `std::fs`, `unsafe` in `src/` außerhalb des Benchmarks | Schnell |
| F-57 | Jede öffentliche Funktion und jeder öffentliche Typ hat einen englischen Dokumentationskommentar; `cargo doc -p timetable` (Crate-Name VORSCHLAG) läuft ohne Warnung. Bezeichner und Kommentare sind englisch. | `cargo doc`, `#![warn(missing_docs)]` im Crate | Integration |

## Übergreifend

| ID | Kriterium | Prüfweg | Stufe |
| --- | --- | --- | --- |
| F-58 | Determinismus über Builds. Die Prüfsumme der Tabellen des Netzes aus F-29 ist im Debug- und im Release-Build gleich und gleich dem Festwert im Test. Der Festwert wird nur zusammen mit einer bewussten Änderung der Regel und einem Satz in der Abschlussmeldung geändert. | Unit-Test, im Lauf `cargo test` und zusätzlich mit `--release` | Schnell, Integration |
| F-59 | Leistung großes Netz, Aufbau (Zahlen VORSCHLAG, siehe „Noch auszuarbeiten“ 5). Ausgangslage: Zufallsnetz mit festem Startwert, 2.000 Knoten, 10.000 Strecken, je Strecke 1 bis 4 Abfahrten je Tag, Wochenperiode, 2.000 Zielschlüssel, 2 Klassen. Handlung: Netz aufbauen und alles vorrechnen, was der Crate vorrechnet, im Release-Build auf dem Entwicklungsrechner. Ergebnis: höchstens 2.000 ms, Mittel aus 5 Läufen; gemessener Wert steht in der Abschlussmeldung und im Bericht `docs/berichte/timetable-benchmark.md`. | Benchmark im Crate (VORSCHLAG: Programm `pp-timetable-bench` oder Test mit `#[ignore]`, Ausgabe als JSON) | Lang |
| F-60 | Leistung großes Netz, Abfrage. Ausgangslage: Netz aus F-59. Handlung: 1.000.000 Abfragen „nächster Knoten und nächste Abfahrt“ für zufällige Tripel aus Knoten, Zielschlüssel und Zeit (fester Startwert). Ergebnis: höchstens 2.000 ms gesamt (im Mittel 2 Mikrosekunden je Abfrage). Das deckt den Lasttest der Spec (10.000 Sendungen je Tag mit wenigen Sprüngen) mit weitem Abstand. | Benchmark wie F-59 | Lang |
| F-61 | Leistung Neuberechnung. Ausgangslage: Netz aus F-59. Handlung: 100 einzelne Änderungen (je eine Abfahrt einer Strecke ändern), nach jeder eine Abfrage. Ergebnis: Mittel je Änderung samt erster Abfrage höchstens 200 ms, größter Einzelwert höchstens 500 ms; die Prüfsumme nach den 100 Änderungen ist gleich der eines frisch aufgebauten Netzes. | Benchmark wie F-59 | Lang |
| F-62 | Speicher. Ausgangslage: Netz aus F-59 voll aufgebaut. Ergebnis: Der Crate meldet über eine eigene Zählfunktion (VORSCHLAG `memory_bytes`) höchstens 256 MB für Netz und Tabellen; der Wert steht im Bericht. | Benchmark wie F-59 | Lang |
| F-63 | Leistung kleines Netz im schnellen Lauf, unabhängig vom Rechner. Ausgangslage: Zufallsnetz mit 200 Knoten und 1.000 Strecken aus F-29. Handlung: voller Aufbau und 10.000 Abfragen; der Crate zählt im Testbuild seine Arbeitsschritte (VORSCHLAG: Zähler der geprüften Abfahrten). Ergebnis: Der Zähler ist gleich dem im Test hinterlegten Festwert oder kleiner; steigt er, schlägt der Test fehl. So fällt eine Verschlechterung der Rechenweise ohne Zeitmessung auf. | Unit-Test | Schnell |
| F-64 | Tickdauer des Spiels. Ausgangslage: main vor und nach dem Merge von Spur F. Handlung: `cargo run --release -p sim --bin pp-loadtest`. Ergebnis: Die Prüfsumme der Simulation (`golden_checksum`) ist unverändert, weil Spur F nichts in `crates/sim` anfasst; die mittlere Tickdauer weicht um höchstens 2 % ab. Die Messung über `perf.stats` mit angeschlossenen Leitwegen gehört zu Spur G und Spur S. | Lasttest `pp-loadtest`, Wächter `golden_checksum` | Integration |
| F-65 | Testzeit. `cargo nextest run -p timetable` (schnelle Stufe) braucht insgesamt höchstens 5 Sekunden, jeder einzelne Test höchstens 1 Sekunde. Die Tests F-59 bis F-62 laufen nicht in der schnellen Stufe. Die Liste der 10 langsamsten Tests des Laufs steht in der Abschlussmeldung. | `cargo nextest run`, Profil `default` aus `.config/nextest.toml` | Schnell |
| F-66 | `cargo clippy --workspace --all-targets` meldet für `engine/timetable` keine Warnung; `cargo test --workspace` ist grün; der Crate erzeugt im Betrieb keine Log-Zeile (er hängt nicht an `engine/telemetry`). | Befehle laut CLAUDE.md | Integration |
| F-67 | Feature-Register. `docs/features.md` hat einen Eintrag „Fahrpläne und Leitwege“ mit `- Thread:`, `- Spec: docs/specs/sendungskette.md`, `- Dateien: engine/timetable/`, „Darf nicht kaputtgehen“ (früheste Ankunft, Schluss, Gleichstand ohne Einfluss der Reihenfolge, Neuberechnung gleich Neuaufbau) und mindestens den Wächtern zu F-11, F-23, F-28, F-41, F-46 und F-58 mit ihren Testnamen. | Wächter-Test `features_register_is_valid` | Schnell |
| F-68 | Agenten-Anleitung. Die Orientierungstabelle in CLAUDE.md nennt `engine/timetable/`, und der Skill `engine-crates` nennt den Crate mit seiner Regel (Ganzzahlen, spielfrei, Tabellen gleich Neuaufbau) und ihrem Wächter. Spur F liefert den Text, eingetragen wird er über den Besitzer der Dateien. | Wächter-Test `paths_in_agent_instructions_exist` | Schnell |

Texte in Deutsch und Englisch und Datendateien betreffen Spur F nicht unmittelbar (F-54, F-55): Der Crate hat weder Texte noch Datendateien. Zustandsänderungen über Kommandos betreffen Spur F nicht; `line.set` gehört Spur G.

## Abnahme der Spur

Spur F ist fertig, wenn:

1. F-01 bis F-49 und F-51 bis F-58 grün sind (F-35 und F-50 nur, wenn die Rückfragen 1 und 4 so entschieden sind, sonst entfallen sie mit einem Satz in der Abschlussmeldung);
2. der Benchmark F-59 bis F-62 gelaufen ist und der Bericht mit den vier Zahlen vorliegt;
3. F-63 bis F-68 erfüllt sind;
4. die Abschlussmeldung nach Skill `fertigmeldung` die Pflicht-Prüfung aus CLAUDE.md festhält.

Damit ist aus der Verprobung nachgewiesen, soweit es ohne Spiel geht: die Rechnung hinter „Verpasster Schluss kostet einen Tag“ (Hauptlauf 5, über F-11 und F-14), die Wahl des Wegs für Hauptlauf 6 und 10 im Inland (F-17, F-37, F-41), die Trennung von Express und Standard für Variante 3 (F-30), „nur Schiff und Flug“ für Variante 4 und „kein Zustellweg“ für Störfall 7 als Ergebnis „nicht erreichbar“ (F-20, F-31), der Rückweg nach einer Fehlsortierung von jedem Knoten aus (F-25). Der Nachweis im Spiel über `route.table`, `firm.network` und `parcel.trace` ist Sache der Spuren G und S.

## Rückfragen an Keith

1. **Billigster Weg oder früheste Ankunft.** Die Spec sagt: Eine Sendung folgt dem Weg mit der frühesten Ankunft. Sie sagt auch: Die Staatspost wählt je Staatenpaar den billigsten vorhandenen Weg. Für die Abnahme zählt, ob der Crate neben „früheste Ankunft“ auch „billigster Weg“ rechnen muss (F-35) oder ob die Staatspost ihr Ziel allein über Vorgaben je Verbindung erreicht. Optionen: (a) Jede Firma stellt je Verbindung oder Staatenpaar ein, ob der schnellste oder der billigste Weg gilt; der Crate rechnet beides. (b) Der Crate rechnet nur die früheste Ankunft; die Staatspost setzt je Staatenpaar eine Vorgabe auf das billigste Verkehrsmittel, das Spur O aus den Preisen ermittelt. EMPFEHLUNG: (a), weil der Spieler dieselbe Wahl dann auch hat (Grundsatz 1) und die Regel an einer Stelle gerechnet wird.
2. **Was „Express zuerst“ heißt.** Möglich sind: (a) Express darf Verkehrsmittel nutzen, die Standard nicht nutzt (Flugzeug), und bekommt dadurch den früheren Weg; zusätzlich wird Express bei knappem Platz zuerst verladen. (b) Nur die Reihenfolge beim Verladen, der Weg ist für alle gleich. Für die Abnahme zählt, ob die Leitwegtabelle je Klasse getrennt geführt wird (F-30, F-40). EMPFEHLUNG: (a); die Tabelle je Klasse liegt in Spur F, die Reihenfolge beim Verladen in den Spuren G und H.
3. **Vorgegebenes Verkehrsmittel, das es auf der Verbindung nicht gibt.** Der Spieler gibt für eine Verbindung „Bahn“ vor, es fährt dort aber kein Zug (nie gebaut oder Linie gestrichen). Optionen: (a) Das Ziel gilt über diese Verbindung als nicht erreichbar, der Spieler bekommt eine Meldung, die Annahme lehnt mit `no_route` ab, wenn es keinen anderen Weg gibt. (b) Stilles Ausweichen auf das nächstbeste Verkehrsmittel. EMPFEHLUNG: (a), weil eine Vorgabe sonst unbemerkt nicht gilt und Kosten entstehen, die der Spieler ausschließen wollte (F-33).
4. **Volle Fahrzeuge in der Wegrechnung.** Soll die Leitwegrechnung vorab wissen, dass ein Schiff oder ein Lkw ausgebucht ist, und die Sendung gleich auf einen anderen Weg schicken? Optionen: (a) Nein. Geplant wird nach Fahrplan; was nicht mitkommt, wartet auf die nächste Abfahrt derselben Strecke (so steht es bei Laderaum und Reederei). (b) Ja, ausgebuchte Abfahrten werden bei der Wegsuche übersprungen (F-50). EMPFEHLUNG: (a) für den ersten Stand; es passt zu „Langsam ist, wer selten fährt“ und macht Engpässe sichtbar, statt sie wegzurechnen. Die Sperrliste aus F-50 kann später folgen.
5. **Bearbeitungszeit am Standort in der Planung.** Zwischen Ankunft an einem Standort und Weiterfahrt liegt die Sortierung. Für die geplante Ankunft (und damit für die Wahl des Wegs und die Erwartung des Empfängers) braucht die Rechnung je Standort eine Zeit. Optionen: (a) ein fester Planwert je Standort, den das Spiel aus Daten oder aus den Anlagen ableitet; die echte Sortierung kann länger dauern, dann ist der Anschluss verpasst. (b) keine Bearbeitungszeit in der Planung, nur der Schluss der nächsten Abfahrt. EMPFEHLUNG: (a), sonst plant die Rechnung Anschlüsse, die nie zu schaffen sind (F-13 bis F-16).

## Noch auszuarbeiten

1. **Regel bei Gleichstand.** Die Spec nennt keine. VORSCHLAG in diesem Dokument: früheste Ankunft, dann weniger Strecken, dann kleinere ID der ersten Strecke. In der Spec sollte ein Satz dazu stehen, weil die Regel im Spiel sichtbar ist (welcher Standort die Sendung bekommt).
2. **Genaue Bedeutung von „Schluss“.** Offen ist: gilt der Schluss je Strecke oder je Abfahrt; zählt „genau zum Schluss da“ als erreicht (hier: ja); wie verhält sich der Schluss zur Bearbeitungszeit am Standort (hier: beide addieren sich); gilt die Bearbeitungszeit auch am ersten Standort nach der Annahme (hier: nein, F-16). Ergänzen im Abschnitt „Leitwege“ oder „Sortierung“.
3. **Periode des Fahrplans.** Die Spec kennt „einmal am Tag“ und „nicht am Sonntag“. Daraus folgt eine Wochenperiode. Offen: Feiertage, einmalige Fahrten nach Auftrag (Begriff „Strecke … nach Fahrplan oder Auftrag“) und einmalige Ausfälle. VORSCHLAG: Der Crate kennt nur periodische Abfahrten; einmalige Fahrten und Ausfälle führt Spur G außerhalb oder über die Sperrliste aus F-50.
4. **Ortszeit.** Wochentage und Tage gelten nach `ortszeit.md` je Stadt lokal. Der Crate rechnet in absoluter Zeit (F-06); die Umrechnung der lokalen Abfahrtszeit eines Standorts ist Sache von Spur G. Das sollte im Abschnitt „Leitwege“ stehen, damit G und O gleich umrechnen.
5. **Größe des großen Netzes und Zeitgrenzen.** Die Spec nennt nur den Lasttest mit 10.000 Sendungen je Tag über zwei Staaten. Die Zahlen in F-59 bis F-62 (2.000 Knoten, 10.000 Strecken, 2.000 ms, 2 Mikrosekunden, 200 ms, 256 MB) sind VORSCHLAG. Benötigt wird: die größte erwartete Zahl an Standorten und Strecken einer Firma auf dem vollen Planeten und wie viele Firmen gleichzeitig ein Netz haben, dazu der Referenzrechner.
6. **Zielschlüssel und Postleitzahl.** Die Postleitzahl hat drei Stufen (Staat, Bezirk, Viertel), der Sortierplan kennt Ziele wie „Zielstaat“ und „Rest“. Offen ist, ob der Crate Zielschlüssel mit Stufen kennt (Zusammenfassen aller Schlüssel eines Staats zu einer Zeile) oder nur flache Schlüssel, die das Spiel vorher zusammenfasst. Dieses Dokument prüft flache Schlüssel (F-37, F-42). Wer welchen Schlüssel auf welchen Standort legt (Zustellbezirke), gehört zu den Spuren C und G.
7. **Öffentliche Fahrpläne.** Reederei, Bahn und Fluglinie haben einen Fahrplan für alle Firmen (`balance/shipping.ron`). Offen ist, ob jede Firma ein eigenes Netz im Crate hat, in das Spur H die öffentlichen Strecken kopiert, oder ob Netze sich Strecken teilen. Für F-59 bis F-62 zählt das wegen Speicher und Neuberechnung (eine Änderung des öffentlichen Fahrplans träfe alle Firmen).
8. **Übergabe an fremde Träger.** „Kein Weg und kein Abkommen“ ergibt `no_route`. Ob ein Abkommen als Strecke im Netz der Firma erscheint (Ziel gilt ab Übergabestandort als erreicht) oder außerhalb des Crates entschieden wird, sollte zwischen den Spuren F, G und I festgelegt werden. Der Crate kann es über einen Zielschlüssel abbilden, der auf den Übergabeknoten zeigt (F-42).
9. **Tabellen im Spielstand.** Offen ist, ob Tabellen gespeichert oder nach dem Laden neu gerechnet werden. F-43 sichert, dass Neurechnen dasselbe ergibt; die Entscheidung trifft Spur 0 mit Spur G.
10. **Messweg für Benchmarks.** Im Repo gibt es bisher keinen Benchmark-Rahmen für Engine-Crates. VORSCHLAG: ein kleines Programm im Crate mit JSON-Ausgabe, das die Stufe „Lang“ nächtlich startet und dessen Zahlen in `docs/berichte/timetable-benchmark.md` stehen.

## Fehlende Referenzbilder

Keine. Spur F hat keine Darstellung und braucht keinen Bildvergleich.
