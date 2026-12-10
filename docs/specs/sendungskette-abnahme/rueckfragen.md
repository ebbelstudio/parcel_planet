# Rückfragen an Keith zur Sendungskette

Stand 10.12.2026. Gesammelt aus den Abnahmekriterien aller 19 Spuren, Doppelte zusammengelegt. Jede Frage nennt die Empfehlung und in Klammern, aus welcher Spur sie stammt (Nummer der Rückfrage dort; die Datei der Spur nennt die Optionen ausführlich und die betroffenen Kriterien). Solange eine Frage offen ist, gelten die Kriterien mit dem als VORSCHLAG markierten Wert.

Antworten genügt in der Form „alle wie empfohlen, außer Nr. …“.

## Die zwölf Fragen mit der größten Wirkung

Sie stehen unten an ihrer Stelle noch einmal; hier nur als Wegweiser: 27 (Grundstück in der Stadt kaufen), 29 (Straßenzeit und Tourlänge), 40 (woher Behälter kommen), 48 (was Express bewirkt), 53 (billigster oder schnellster Weg), 62 (Containerlänge), 73 (Einlieferung bei fremden Firmen als Zustellweg), 77 (Pleiteregel), 78 (Sendungen bei der Pleite), 82 (Bauen mit Bestätigen), 97 (Türen und Höfe im Baumodus), 118 (Grenzwerte der Leistung).

## Sendung und Anlass

1. **Liste der Anlässe.** Das Feld der Sendung nennt sieben Anlässe, die Tabelle „Wie Sendungen entstehen“ mehr, und „Vertrag“ kommt dort nicht vor. Empfehlung: Bestellung, Retoure, Geschenk, privater Brief, Rechnung, Bescheid, Nachschub. Mahnung zählt zu Rechnung, Wahlunterlagen zu Bescheid, Vorprodukte zu Nachschub, „Vertrag“ entfällt. (A 1, 0 1)
2. **Anlässe im ersten Bauabschnitt.** Fabriken, Großhandel und Nachschub brauchen die Wirtschaft, die es noch nicht gibt. Empfehlung: zuerst Geschenk, privater Brief, Bestellung beim Laden, Retoure und Behördenpost; Nachschub kommt mit dem Bauabschnitt Wirtschaft. (A 2)
3. **Wer wählt den Dienst bei einer Bestellung?** Absender ist der Händler, der keine Treue und keine Wege hat. Empfehlung: Der Händler wählt nach Preis und Ruf; mit Vertrag gilt der Vertragspartner. (A 3)
4. **Sind Kontakte gegenseitig?** Empfehlung: nein, jeder Einwohner hat drei bis sechs eigene Kontakte. (A 4)
5. **Umzug.** Umzüge gibt es in der Simulation noch nicht. Empfehlung: Jetzt nur die Fortschreibung der Kontaktliste mit Test, Umzüge selbst mit dem Bauabschnitt Wirtschaft. (A 5)
6. **Absender kann das Porto nicht zahlen.** Empfehlung: Er nimmt den billigsten Dienst und verzichtet erst, wenn auch der zu teuer ist; der Anlass wird dann als „kein Geld“ gezählt. Niemand rutscht durch Porto ins Minus. (A 6)
7. **Porto der Retoure.** Empfehlung: Der Händler zahlt bei der Annahme. (A 7)
8. **Anlass ohne Zustellweg.** Empfehlung: Er verfällt und wird gezählt; der Zähler zeigt dem Spieler die Marktlücke. (A 9)
9. **Zustand „verloren“ und Diebstahl.** Für `lost` gibt es kein Event und keinen Fall. Empfehlung: Event `parcel.lost` ergänzen; ein gestohlenes Paket endet im Zustand `lost` mit Ort „beim Dieb“. (0 3, S 4)
10. **Wie lange bleiben zugestellte Sendungen abfragbar?** Sonst wächst der Spielstand bei 10.000 Sendungen je Tag ohne Grenze. Empfehlung: 30 Spieltage, danach nur noch Zähler. (S 2, A)
11. **Rollen und Palette.** Empfehlung: sechs Rollen wie in der Rollentabelle (mit Fuhrpark und Briefbearbeitung); die Palette ist vorerst keine Behälterart. (0 2)

## Annahme und Standorte

12. **Briefkasten und Packstation an der Straße aufstellen.** Kommando und Kosten fehlen. Empfehlung: feste Standplätze im Straßenraum (rund einer je 400 Einwohner, für jede Firma, ein Kasten je Platz), gemietet über `site.rent` mit Pacht je Tag an die Stadt; dasselbe mit größerer Fläche für Packstationen an breiten Gehwegen und Parkplätzen. (B 1, P 3, P 7)
13. **Öffnungszeiten und Leerungszeit.** Empfehlung: neues Kommando `site.set_hours` für eigene Standorte; die Leerungszeit folgt aus der Abholtour und wird am Briefkasten nur angezeigt. (B 2)
14. **Mehrere Firmen in einem Kiosk?** Empfehlung: ein Schalter je Kiosk, wer zuerst mietet, hat ihn. Lage wird so zum knappen Gut. (B 3)
15. **Miete für leere Läden.** Empfehlung: an ein Sammelkonto „Vermieter“ je Stadt, bis die Wirtschaft Eigentümer kennt; kann die Firma nicht zahlen, geht das Konto ins Minus wie bei anderen Tageskosten. (B 4)
16. **Provision des Kioskbetreibers.** Empfehlung: fester Betrag je angenommener Sendung und ein kleiner Betrag je Abholung. (B 5)
17. **Wartende bei Ladenschluss.** Empfehlung: Wer in der Schlange steht, wird noch bedient. (B 6)
18. **Packstation: größeres Fach, wenn die eigene Stufe voll ist?** Empfehlung: ja, das kleinste freie Fach, das passt. (B 7)
19. **Wertsendungen.** Empfehlung: Einlieferung und Abholung nur am besetzten Schalter, nicht in Packstation oder Briefkasten; ein gesichertes Regal ist vorerst nicht nötig. (B 8)
20. **Lagerfrist bei Abholung.** Empfehlung: Die Abholung wird in den Tagesplan des Empfängers gesetzt; nach 7 Spieltagen geht die Sendung an den Absender zurück. (B 9, C 5)
21. **Standort schließen, in dem noch Sendungen liegen.** Empfehlung: Er nimmt nichts mehr an und schließt von selbst, sobald er leer ist. (B 10)
22. **Personal einstellen.** Empfehlung: `staff.hire` nennt Standort und Zahl, die Simulation wählt die Einwohner; einzelne Personen plant der Spieler nie. (B 12)
23. **Passt ein XL-Paket ins Regal?** Das Regal hat 0,46 m lichte Höhe, XL ist 0,5 m hoch. Empfehlung: Ebenenabstand auf 0,55 m, dann gilt eine Regel für alle Stufen. (M 3)

## Stadtflächen

24. **Was heißt „vermietet“ bei einem Laden?** Empfehlung: zwei Zustände. „Vermietet“ heißt, der Laden hat einen Betreiber, dort kann man einen Schalter mieten; „leer“ heißt ohne Betreiber, dort mietet man den ganzen Laden. (P 1)
25. **Wie viele Läden stehen leer?** Empfehlung: rund 8 Prozent, zusätzlich zu den Läden, die die Stadt braucht, in jeder Stadt mindestens einer. (P 2)
26. **Terminalflächen je Hafen.** Empfehlung: zwei je Hafen (Staatspost und eine freie), je mindestens 120 × 80 m mit 80 m Kai; Zahl und Maß als Datenwert. (P 4)
27. **Wo kauft eine Firma in der Stadt ein Grundstück?** Der Kauf lehnt heute alles ab, was Stadtgrundstücke berührt; kaufbares Land liegt nur am Rand, wo niemand vorbeikommt. Ein Postshop auf gekauftem Grund (Variante 10) geht so nicht. Empfehlung: Die Stadtgenerierung legt in jeder Stadt einige unbebaute Baulücken an belebten Straßen an, und unbebaute Reservegrundstücke am Stadtrand werden kaufbar. (P 5)
28. **Zählt der Supermarkt als Laden mit Schalter?** Empfehlung: ja, ein Schalter ist dort mietbar, leer steht er nie. (P 6)

## Touren und Zustellung

29. **Straßenzeit und Tourlänge.** Auf der Straße läuft alles um den Faktor 30 langsamer. Gilt das auch für Tragen, Klingeln und Übergabe, schafft ein Fahrer je Schicht nur etwa 5 bis 15 Stopps. Empfehlung: Touren zählen voll in Straßenzeit, Bezirke werden entsprechend klein; die Spur misst die Stopps je Schicht und legt dir die Zahl vor, bevor der Faktor endgültig steht. (C 1)
30. **Höhe der Erstattung bei Verlust und Schaden.** Empfehlung: Porto plus Pauschale je Stufe, bei Wertsendung höher; der Warenwert kommt mit der Wirtschaft. Regenschaden hat einen eigenen, kleineren Satz. (C 2)
31. **Wer darf stehlen?** Empfehlung: Bewohner desselben Hauses, Absender, Empfänger und der Fahrer der Tour stehlen nie. (C 3)
32. **Mehrfamilienhaus.** Empfehlung: Die Schwelle ist die Haustür des Gebäudes, mehrere Pakete können dort liegen; jedes Mitglied des Haushalts nimmt an und nimmt hinein. (C 4)
33. **Betrieb geschlossen oder Packstation voll.** Empfehlung: „Kein zweiter Versuch“ gilt nur für Wohnungen. Betriebe und Packstationen werden täglich neu eingeplant, nach 5 Tagen geht die Sendung zurück. (C 6)
34. **Wann gilt ein abgelegtes Paket als zugestellt?** Empfehlung: Die Laufzeit endet beim Ablegen; „zugestellt“ und die Treueänderung folgen, wenn der Empfänger es hineinnimmt. (C 7)
35. **Parken des Zustellwagens.** Empfehlung: wie alle Autos, ohne Sonderrecht. Lange Gänge sind die Folge voller Parkstreifen und ein Grund für Packstationen. (C 8)
36. **Schichtende mitten in der Tour.** Empfehlung: Die Sendungen fahren mit der Tour des nächsten Tages; die Treue ändert sich nur über die längere Laufzeit. (C 9)

## Sortierung und Behälter

37. **Nachkontrolle.** Empfehlung: Sie klebt ein neues gedrucktes Etikett auf; das Paket scheitert danach nicht an jedem Standort erneut. (E 1)
38. **Was geschieht mit „Rest“?** Empfehlung: Er fährt mit der nächsten Abfahrt zu dem Standort, den der Leitweg nennt; eine zweite Runde gibt es nur, wenn der Spieler sie einstellt. (E 2)
39. **Woraus entsteht Fehlsortierung?** „Bauqualität“ gibt es noch nicht. Empfehlung: vorerst nur aus Überlast einer Weiche; ein Datenfeld für die Grundquote je Bauteil wird vorbereitet und startet mit 0. (E 3)
40. **Woher kommen Behälter, und was kosten sie?** Zwei Spuren empfehlen Verschiedenes. Option a: Jeder Rollbehälterplatz und Containerstellplatz bringt beim Bau einen Behälter mit, der im Baupreis steckt. Option b: Kauf je Stück über ein neues Kommando. Empfehlung: a, weil der Bestand aus dem Gebauten folgt und die Staatspost ihre Behälter über dieselben Blaupausen bekommt. (E 4, 0 4)
41. **Scheitern Briefe am Briefsortierer?** Empfehlung: ja, mit eigenen niedrigeren Quoten; nicht gelesene Briefe gehen an einen Handsortierplatz. (E 5)
42. **Wurf am Scanner.** Empfehlung: je Scanner neu, also über Paketnummer und Bauteil. (E 6)
43. **Standorte, die niemand ansieht.** Die Sendungskette sagt „dieselben Zeiten“, der Raster-Editor „nur Durchsatz“. Empfehlung: immer dieselbe Rechnung je Stück, den Satz im Raster-Editor streichen. Sonst hinge die Ankunft eines Pakets davon ab, ob jemand hinsieht. (D 1)
44. **Platz auf dem Band.** Empfehlung: Jedes Stück zählt 1, egal welche Stufe; ein Band fasst einen festen Wert je Zelle aus den Daten (Start: 2 Stück). (D 2, D 3)

## Linien und Leitwege

45. **Wie entsteht der Schluss einer Abfahrt?** Empfehlung: vom Spieler je Abfahrt einstellbar, mit Standard aus den Daten. (G 1)
46. **Panne ohne Ersatzfahrzeug.** Empfehlung: Das nächste freie Fahrzeug der Firma lädt am Pannenort um; wird bis zum Ende der Reparatur keines frei, fährt der reparierte Lkw mit der Ladung weiter. (G 2)
47. **Schichtende des Fahrers auf der Linie.** „Kehrt um“ passt nicht zu einer Fahrt zwischen zwei Städten. Empfehlung: Fahrpläne, die nicht in die Schicht passen, werden abgelehnt; bei Verspätung fährt er mit Überzeit bis zum nächsten Standort. (G 3)
48. **Was heißt „Express zuerst“?** Empfehlung: Express wird bei knappem Platz zuerst verladen und darf teurere Verkehrsmittel nutzen (Flugzeug); einen eigenen späteren Schluss bekommt er nicht. (G 4, F 2)
49. **Wie viele leere Behälter nimmt die Rückfahrt mit?** Empfehlung: alle über dem Eigenbedarf des Standorts. (G 5)
50. **Fährt eine Linie auch leer?** Empfehlung: ja, immer nach Fahrplan; ein dichter Fahrplan kostet so ehrlich Geld. (G 6)
51. **Ist eine Strecke immer hin und zurück?** Empfehlung: ja, ein Umlauf mit einem Fahrzeug; Linien über mehr als zwei Standorte später. (G 7)
52. **Fahrplan nach Wochentagen.** Empfehlung: je Abfahrt wählbar, Standard täglich. (G 8)
53. **Billigster oder schnellster Weg?** Die Spec sagt „früheste Ankunft“ und zugleich „die Staatspost wählt den billigsten Weg“. Wörtlich wäre das ein Sonderweg für die Staatspost. Empfehlung: Jede Firma stellt je Verbindung oder Staatenpaar ein, ob schnellster oder billigster Weg gilt; die KI der Staatspost stellt „billigster“ ein. (F 1, H, O)
54. **Vorgegebenes Verkehrsmittel fährt dort nicht.** Empfehlung: Das Ziel gilt über diese Verbindung als nicht erreichbar, der Spieler bekommt eine Meldung; kein stilles Ausweichen. (F 3)
55. **Volle Fahrzeuge in der Wegrechnung.** Empfehlung: vorerst nicht berücksichtigen; was nicht mitkommt, wartet auf die nächste Abfahrt. Engpässe bleiben sichtbar. (F 4)
56. **Bearbeitungszeit am Standort in der Planung.** Empfehlung: ein fester Planwert je Standort; dauert die Sortierung länger, ist der Anschluss verpasst. (F 5)

## Fernverkehr und Zoll

57. **Woher kommt ein Schmuggelfund?** Schmuggler als Akteure gibt es noch nicht, Zufall widerspricht dem Grundsatz. Empfehlung: Die Prüfung kostet vorerst nur Zeit; die Beschlagnahme wird gebaut und mit einer gekennzeichneten Sendung getestet, im normalen Spiel gibt es bis zum Bauabschnitt Schmuggel keinen Fund. (H 1)
58. **Stellplatzbuchung.** Empfehlung: Buchung je Abfahrt mit Zahlung bei Buchung und sicherem Platz; wird der Schluss verpasst, gilt die Buchung für die nächste Abfahrt mit freiem Platz. Der Disponent bucht nach einer einmal eingestellten Vorgabe. (H 2)
59. **Eigene Bahnwaggons.** Empfehlung: jetzt nur Stellplätze im öffentlichen Zug, eigene Waggons später mit eigenen Schiffen und Flugzeugen. (H 3)
60. **Leere Container zurück.** Empfehlung: Sie zahlen den vollen Stellplatz; unausgeglichene Ströme kosten so Geld. (H 4)
61. **Eigene Zollspur am eigenen Terminal.** Empfehlung: jetzt nur die öffentliche Zollstelle, die eigene Spur als späterer Punkt. (H 6)
62. **Containerlänge.** Sendungskette und Spieldaten rechnen mit 20 Fuß, die Art-Style-Spec mit 40 Fuß, die Vorlagen von Auflieger und Wagen mit „ein 40er oder zwei 20er“, und die Containerfahrt lädt laut Spec „einen Container“. Empfehlung: überall 20 Fuß, Schiff mit 16 Plätzen, Auflieger und Güterwagen mit zwei Plätzen; die Zugmaschine fährt dann bis zu zwei Container. (Q 1)
63. **Welches Gerät ist das Ladegerät?** Bestellt ist ein Reachstacker, das Hafenbild zeigt Portalhubwagen. Empfehlung: Reachstacker behalten, das neue Referenzbild des Terminals zeigt ihn. (Q 2)

## Zusammenarbeit zwischen Firmen

64. **Strafe des Trägers ohne Abkommen.** Empfehlung: Bei Verlust erstattet er dem Dienst das Porto und was der Dienst dem Absender schuldet; bei Verspätung nichts. (I 1)
65. **Strafen im Auftrag.** Empfehlung: drei Felder (Nichtantritt oder Verspätung je Auftrag, je verlorener, je beschädigter Sendung); bei Verspätung wird die Vergütung gezahlt und die Strafe abgezogen. (I 2)
66. **Firma ohne Geld nimmt Aufträge an und lässt sie liegen.** Empfehlung: Obergrenze gleichzeitig offener Aufträge je Träger, die mit dem Vertrauen wächst (Start: zwei); unbezahlte Beträge sind Schulden. (I 3)
67. **Träger liefert nie ab.** Empfehlung: Nach 3 Spieltagen gelten die Sendungen als verloren, der Träger zahlt je Sendung, der Dienst erstattet dem Absender. (I 4)
68. **Weitervergabe.** Empfehlung: erlaubt; jeder haftet seinem direkten Auftraggeber, der Dienst dem Absender. (I 5)
69. **Vertrauen.** Empfehlung: nur aus Aufträgen der Staatspost des Staats; ein gebrochener Auftrag kostet mehr Vertrauen, als ein erfüllter bringt. (I 6)
70. **Wer darf welche Aufträge annehmen?** Empfehlung: gestaffelt nach den vier Vertrauensstufen des Design-Dokuments (Heimatstadt, Nachbarstädte, Fernverkehr, Ausland). (I 7)
71. **Übergaben im Kreis.** Empfehlung: Eine Firma, die schon Träger war, übernimmt dieselbe Sendung nicht noch einmal, außer bei Rückgabe aus einem Auftrag und beim Rückweg einer Fehlsortierung. (I 8)
72. **Auftrag einmalig oder laufend?** Empfehlung: Laufzeit in Tagen (1 = einzelne Fahrt), jeder Tag wird für sich abgerechnet; nach einer Zahl gebrochener Tage endet der Auftrag. (I 10)
73. **Zählt die Einlieferung bei einer fremden Firma als Zustellweg?** „Leitwege“ lehnt ohne Weg und Abkommen ab, „Zusammenarbeit“ erlaubt die Einlieferung zum Listenporto bei jeder Firma. Empfehlung: Ohne Abkommen zählt nur die Staatspost als Weg, und der Spieler schaltet das je Zielgebiet ein, damit er nicht unbemerkt Verlust macht. (I 11)
74. **Was sehen andere Firmen?** Empfehlung: öffentlich ist, was man auch in der Welt sieht (Standorte mit Rollen und Öffnungszeit, Ort und Zustand von Sendungen, Ausschreibungen); privat sind Fahrpläne, Lager, Personal, Sortierplan und die Beträge in Verträgen und Abkommen. (G 9, A 8, B, E, I 9)

## Staatspost

75. **Startkapital.** Empfehlung: Der Wert ist der Kontostand nach dem Aufbau; die Baukosten des Startnetzes bekommt die Staatspost zusätzlich aus der Münze, gebucht wird normal. Das Netz steht bei Spielbeginn ohne Bauzeit. (O 1)
76. **Staatshilfe.** Empfehlung: aus der Staatskasse, fester Betrag, höchstens zweimal im Abstand von mindestens 30 Tagen, je Hilfe eine Preisstufe tiefer; bei leerer Kasse keine Hilfe. (O 2)
77. **Wann ist eine Firma pleite?** Eine Regel gibt es noch für keine Firma. Empfehlung: eine allgemeine Regel für alle (Konto 7 Tage in Folge negativ), keine eigene für die Staatspost. (O 3)
78. **Was geschieht mit den Sendungen bei der Pleite?** Zwei Spuren empfehlen Verschiedenes. Option a: Abwicklungsfrist, ab der Pleite keine Annahme mehr, die Staatspost stellt noch 3 Tage zu, der Rest geht an den Absender zurück, erstattet wird aus der Staatskasse. Option b: Wer Standort oder Fahrzeug ersteigert, übernimmt die Sendungen darin und stellt zu. Empfehlung: a. Fällt nur der Zustellweg in einem Zielstaat weg, gehen Sendungen unterwegs an den Absender zurück. (O 4, S 5, H 5)
79. **Versteigerung.** Empfehlung: Jede Firma darf bieten; ein Los je Standort samt Anlagen, je Fahrzeug und je Mietvertrag; 3 Spieltage; Mindestgebot als Anteil des Buchwerts; Erlös an die Staatskasse; Unverkauftes fällt an den Staat. (O 5)
80. **Wann schreibt die Staatspost Aufträge aus?** Empfehlung: immer einen festen Anteil der Strecken je Stadt, mindestens einen in jeder Stadt, in der eine andere Firma ihren Sitz hat. So gelingt der Einstieg als Subunternehmer in jeder Partie. (O 6)
81. **Laufzeiten der Staatspost.** Empfehlung: Die Abnahme verlangt nur die Reihenfolge Stadt, Inland, Ausland und den Bericht; liegen die Werte außerhalb von 2 bis 3, 3 bis 5 und 8 bis 14 Tagen, entscheidest du, ob der Fahrplan oder die Spanne geändert wird. (O 7, S 6)

## Freies Bauen

82. **Entwurf mit Bestätigen oder sofort bauen?** Empfehlung: Bausitzung mit Entwurf. Gezogene Wände kosten erst beim Bestätigen (`build.confirm`), Abbrechen verwirft alles, Rückgängig innerhalb der Sitzung. Die Staatspost geht denselben Weg. (K 1, L 2)
83. **An wen fließen Baukosten?** Empfehlung: an das Konto für Handwerker außerhalb der Wirtschaft (wie heute Wartung und Kraftstoff), später an Baufirmen der Stadt. (K 2)
84. **Wandkosten.** Empfehlung: nach echter Länge (schräg 1,414 m je Schritt) und nach Höhe; sonst wäre das Hochregallager geschenkt. (K 3, J)
85. **Abriss.** Empfehlung: innerhalb der unbestätigten Sitzung volles Geld zurück; danach ein Anteil für Bauteile und nichts für Wände, der Abriss selbst ist kostenlos. (K 4)
86. **Anlagen in einem Raum, der aufgelöst oder umgewidmet wird.** Empfehlung: Abriss der Wand wird abgelehnt, solange Anlagen betroffen sind; beim Wechsel der Raumart meldet die Prüfung „ungeeigneter Raum“, und die Anlage steht still. (K 5)
87. **Planierkosten.** Empfehlung: einmal für das ganze Grundstück beim ersten Bau; der Betrag steht schon im Kaufdialog. (K 6)
88. **Rolle Fuhrpark.** Empfehlung: mindestens ein Stellplatz und eine von Zapfsäule, Ladepunkt, Werkstattplatz. (K 7)
89. **Vorlage passt nicht ganz.** Sendungskette: „zeigt die Konflikte“. Raster-Editor: „baut den passenden Teil“. Empfehlung: Konflikte zeigen und auf Knopfdruck den passenden Teil der Anlagen bauen und nur ihn bezahlen; bliebe bei der Hülle ein Raum offen, wird abgelehnt. (K 8, L 6)
90. **Wo liegen eigene Vorlagen?** Empfehlung: im Spielstand und zusätzlich als Datei, die in jeder Partie verfügbar ist. (K 9)
91. **„Automatisch ausstatten“ in einem Raum mit Anlagen.** Empfehlung: ablehnen. (K 10)
92. **Wie wird die Fläche eines Raums gemessen?** Empfehlung: bis zur Wandachse; ein Raum von 6 × 4 m hat 24 m². (J 1)
93. **Obere Etagen.** Empfehlung: nur innerhalb des Umrisses der Etage darunter; tragende Wände unten sind gesperrt, solange oben etwas steht. Durchfahrten und Vordächer später als Bauteile. (J 2)
94. **Öffnungen in schrägen Wänden.** Empfehlung: vorerst nur in geraden Wänden. (J 3)
95. **Raum im Raum.** Empfehlung: Die Halle zahlt ihre Fläche ohne den inneren Raum; nichts wird doppelt bezahlt. (J 4)
96. **Mindestgröße und Gesamthöhe.** Empfehlung: Mindestfläche je Raumart als Datenwert mit Prüfmeldung; größte Gesamthöhe als Datenwert, den du am Bild festlegst (vier Etagen zu 12 m wären 48 m). (J 5, J 6)
97. **Türen, Tore und Höfe im Baumodus.** Der Parallelplan gibt sie keiner Client-Spur. Ohne sie lässt sich im Fenster kein Raum mit Tür bauen. Empfehlung: Der Baumodus liefert einfache Werkzeuge für Öffnungen und Außenflächen mit. (L 1)
98. **Wie wird eine Wand gezogen?** Empfehlung: Klick für Klick als fortlaufender Wandzug, dazu ein Rechteck-Werkzeug für einen ganzen Raum wie in Software Inc. (L 3)
99. **Etagen im Baumodus.** Empfehlung: Höhe 3 bis 12 m wählbar, nicht niedriger; Etagen über der aktiven und das Dach sind ausgeblendet. (L 4, L 5)
100. **Was ist ein Raumstil im Bild?** Empfehlung: Bodenfarbe je Raumart aus der Palette, dazu Icon, Name und Fläche im Raum; Wandfarbe innen folgt mit der echten Hülle. (L 7)
101. **Läuft die Zeit im Baumodus weiter?** Empfehlung: ja, der Spieler kann selbst pausieren. (L 8)

## Darstellung und Firmenauftritt

102. **Wann zeigt ein Standort die Schnittansicht?** Empfehlung: von selbst, sobald die Kamera unter 250 m auf einen eigenen Standort blickt, dazu ein Knopf zum Festhalten; bei fremden bleibt das Dach zu. (N 1)
103. **Abstände beim Folgen einer Sendung.** Empfehlung: 80 m beim Tragen, 600 m beim Fahren, 8 km auf See; ein von dir gewählter Abstand gilt bis zum nächsten Ortswechsel. (N 2)
104. **Symbole und Linien ab 3 km.** Empfehlung: Der Zoom-Thread baut sie, die Darstellung der Kette liefert die Daten. Zwischen 3 und 15 km tragen eigene Lkw, Züge, Schiffe und Flugzeuge das einfache Modell mit Symbol darüber; Container sind so weit sichtbar wie ihr Träger. (N 3, N 4)
105. **Farbe der Container.** Empfehlung: gemischte Palettentöne mit Farbband und Logo der Firma; das Hafenbild bleibt bunt. (N 5)
106. **Brief und XL in der Hand.** Empfehlung: Brief als kleiner Umschlag in einer Hand; XL trägt der Einwohner beidhändig, der Fahrer nimmt den Handwagen. (N 6)
107. **Zeitleiste der Sendung.** Empfehlung: Ein Klick auf eine frühere Station fährt die Kamera an deren Ort; die Szene von damals wird nicht abgespielt. (N 7)
108. **Bild im Bild.** Empfehlung: eines zugleich, 320 × 180 Bildpunkte unten rechts, verschiebbar, mit 30 Bildern je Sekunde. (N 8)
109. **Wer entscheidet den Bildvergleich?** Ein Bild aus dem Spiel gleicht einem Firefly-Bild nie auf den Bildpunkt. Empfehlung: Merkmalliste und Messwerte entscheiden die Abnahme der Spur; du siehst die Vergleichsblätter einmal am Ende und gibst Wünsche als neue Aufgaben. (N 9)
110. **Bilderfolge am Mittag.** Sortierung läuft nachts, Beladen am Morgen. Empfehlung: Die Aufnahme zeigt den echten Zustand der Station, nur das Licht wird auf Mittag gestellt; auch das Referenzbild „kleiner Standort am Morgen“ entsteht im Mittagslicht. (S 3, R 1)
111. **Ganzes Gebäude in Firmenfarbe.** Empfehlung: drei unabhängige Schalter Farbband, Wand, Dach; Sockel, Tore und Fenster bleiben neutral. (M 2)
112. **Fahne.** Empfehlung: Mast 7 m, Tuch 2,4 × 1,5 m, sichtbar bis 600 m; für die Ferne sorgen Dach und Wand. (M 4)
113. **Firmenfarbe an Behältern und Geräten.** Empfehlung: Rollbehälter nur an Bodenplatte, Bügel und Schild, Briefkiste ganz; Handwagen und Hubwagen an Griff und Gabeln; Kräne am Stahlbau; Auflieger und Güterwagen ohne Firmenfarbe. Schiffe und Flugzeuge der öffentlichen Linien bekommen eine feste Farbe aus den Daten. (M 6, Q 3, Q 4)
114. **Kommandos für Firmenauftritt und Vorlagen.** Die Spec beschreibt die Wahl „Farbe oder Farbe mit Logo“, das Einfärben und das Speichern von Vorlagen ohne Kommando. Empfehlung: Spur 0 legt sie gleich mit an. (0 5)
115. **Dreiecksbudget frei gebauter Gebäude.** Empfehlung: harte Grenze je Meter Wand und Etage (etwa 25 Dreiecke), dazu die Budgets der Stadthallen als Richtwert. (M 5)
116. **Freigabe der Tripo-Modelle.** Empfehlung: Du siehst das Kontaktblatt der elf Modelle einmal als Ganzes und gibst es mit einem Ja frei; einzeln nur den Kai-Kran als Stilanker. (Q 5)
117. **Hof, Seeweg und Zoll in der Darstellung.** Die Zeile der Spur N nennt sie nicht, die Tabelle „Was man sieht“ schon. Empfehlung: Sie gehören zur Darstellung der Kette. (N 10)

## Leistung

118. **Grenzwerte.** Die Spec verlangt Messungen „vorher und nachher“ ohne Grenze. Empfehlung für den Lasttest mit 10.000 Sendungen je Tag: Tickdauer im 99. Perzentil höchstens 10 Prozent des Budgets von 27,8 ms, längster Tick höchstens das Budget, Speicher höchstens 300 MB über dem Lauf ohne Sendungen. Je Spur gilt als Startgrenze höchstens 5 Prozent mehr mittlere Tickdauer; die Werte werden nach der ersten Messung in `docs/berichte/` festgeschrieben. (S 1, B 11)

## Referenzbilder

119. **Umfang.** Für alles Sichtbare ergeben sich 35 neue Bilder: die elf schon geplanten Stationen und 24 weitere (Blätter für Bauteile, Behälter, Fahrzeuge, Figuren und Firmenauftritt, Nahszenen, Störfälle, ferne Zoomstufen, Oberfläche). Die Liste steht in `spur-r.md`. Empfehlung: alle 35 in der Reihenfolge Stationen, Blätter, Nahszenen, Störfälle, Zoom, Oberfläche. (R 7)
120. **Logo und Schrift.** Der Styleguide verbietet Schrift und Logos im Bild, die Spec verlangt Firmen mit Logo und Bilder für Baumodus, Kostenanzeige und Zeitleiste. Empfehlung: Logo als Zeichen ohne Buchstaben; Oberflächen ohne Text mit Symbolen und grauen Balken als Platzhalter. Das Aussehen der Bedienelemente legt weiter das UI-Designsystem fest. (R 2)
121. **Farben in den Bildern.** Empfehlung: Staatspost Senfgelb, Spieler Koralle, in allen Bildern gleich. (R 6)
122. **Auflösung.** Empfehlung: Szenen und Schnitte in 2K, Objektblätter in 1K. (R 5)
123. **Ordner für die Oberfläche.** Empfehlung: neuer Themenordner referenzen/oberflaeche/ für Baumodus und Folgen einer Sendung. (R 3)
124. **Abnahmeliste.** Dein Ja je Bild, Prompt und Messwerte müssen nachweisbar sein, referenzen/ liegt aber nicht in git. Empfehlung: eine Datei unter `docs/berichte/`, dazu die Tabelle im Styleguide. (R 4)
125. **Tabelle der Stationen in der Spec berichtigen.** logistik/01-bauteile ist ein Gebäudeschnitt und kein Bauteilblatt; Güterbahnhof und Frachtflughafen sind Blicke aus mehreren Kilometern; zoom/01 zeigt keine Symbole. Empfehlung: Tabelle berichtigen und die neuen Blätter und Nahbilder eintragen, sonst wird gegen Bilder verglichen, die das Ding nicht zeigen. (R 8, M 1)
126. **Maß für „Palette nahe am Styleguide“.** Ein Maß fehlt. Empfehlung: Farbabstand zum nächsten der 29 Palettentöne, geeicht an den vorhandenen Bildern (Median höchstens 13, 90. Perzentil höchstens 20), als Prüfskript im Repo. (R)

## Für den Vertrag (Spur 0), ohne Entscheidung von Keith

Diese Punkte sind Handwerk und werden beim Anlegen des Vertrags gelöst; die Dateien der Spuren nennen sie unter „Noch auszuarbeiten“. Sie stehen hier, damit der Thread der Spur 0 sie an einer Stelle findet.

- Fehlende Namen: Abfragen für den Bauzustand, Events und Ablehnungen je Kommando, die `grid.*`-Kommandos, Kommandos für Firmenauftritt, Vorlagen, Öffnungszeiten, Personal entlassen, Auftrag zurückziehen, Abkommen kündigen, Gebot bei der Versteigerung; `route.set` gegen `route.set_stops` in `kommandos-und-events.md`.
- Rumpfverhalten: Kommandos ohne Wirkung lehnen mit einem festen Code ab, Abfragen liefern eine leere Struktur mit Kennzeichen; so erkennt die Verprobung, was schon gebaut ist.
- Golden-Wert: Er ändert sich mit den neuen Datendateien einmal; „nichts wirkt“ wird über den Vergleich der Events nachgewiesen.
- Testwelten: zwei Städte im selben Staat brauchen ein Feld im Setup; eine vierte Welt mit Inselstaat und einem Staat ohne Staatspost; Landgrenze, Bahn und Flughäfen in der Welt mit zwei Staaten; Schwellen des Startnetzes für kleine Welten skalierbar; alle Setups stehen heute in einer Datei `content/setups/setups.ron`.
- Geteilte Dateien, die der Parallelplan nicht nennt: `reject.rs`, `invariants.rs`, `error-codes.ron`, `locales/*/reject.ftl`, `crates/content/src/types.rs` und `load.rs`, `world.rs`, `citizens.rs`, `loadtest.rs`, `docs/features.md`, im Client `world-style.ron` und `tokens.ron`.
- Daten ohne Besitzer: Einträge in `content/grid_parts/` und `content/vehicles/`, Preise in `balance/prices.ron`, Windstärke für Kräne; fehlende Dateien `balance/sites.ron`, `balance/lines.ron`, `balance/contracts.ron`, `balance/sorting.ron`.
- `GridPart.sites` im heutigen Schema widerspricht „Gebäude haben keinen Typ“.
- Ordnername `crates/procgen/src/site/` stößt mit dem vorhandenen `procgen::site` zusammen; die Galerie-ID `pg_postbox` ist doppelt vergeben.
- Materialname der Firmenfarbe bei Code-Teilen (`firm_primary`) muss vor dem Start von M und N feststehen.
- Float-Wächter in `crates/guards/tests/workspace.rs` um `engine/flow`, `engine/timetable` und `engine/buildkit` ergänzen.
- Lasttest der Kette braucht ein eigenes Programm und eine Lasttestwelt; Zeitbudgets der Teststufen müssen über alle Spuren verteilt werden.
- Stationsnummern: Der Überblick zählt 1 bis 12, der Hauptlauf 0 bis 11.
