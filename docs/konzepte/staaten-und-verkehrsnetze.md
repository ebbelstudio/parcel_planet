# Konzept: Staaten, Grenzen und Verkehrsnetze

> **Teilweise überholt (10.12.2026).** Dieses Konzept bleibt als Verlauf stehen. Nicht mehr gültig sind die eigene kleine Karte je Grenzübergang, die Zollstation je Fassadenfamilie und die Zoomstufen nach Kamerahöhe. Es gilt `docs/specs/weltbild.md`. Das Auslandspostamt ist kein eigenes Gebäude der Welt mehr, sondern ein Standort der Staatspost aus einer Blaupause (`docs/specs/sendungskette.md`).

Stand: 07.12.2026. Status: von Keith am 07.12.2026 freigegeben, alle elf Fragen sind beantwortet. Führend ist das Online-Dokument https://claude.ai/artifact/SvEK5j2JXwZK8cakguhnyQ, diese Datei ist der Abzug davon. Das Konzept baut auf dem freigegebenen Konzept Weltkugel (`weltkugel.md`) und dem Konzept Stadtgenerierung (`stadtgenerierung.md`) auf und verfeinert deren Abschnitte zu Staaten und Fernverkehr.

## Kurzfassung

Staaten sind feste Gebiete mit Kennfarbe, Kürzel und Flagge. Pakete und Briefe laufen zwischen Städten über ein öffentliches Netz aus Straße, Schiene, See und Luft, das die Welt aus dem Startwert erzeugt. An der Grenze fällt automatisch Zoll an, ohne dass der Spieler etwas bedienen muss.

Die wichtigsten Entscheidungen:

- **Darstellung in drei Schichten:** Im Orbit und auf dem Kontinent eine Grenzlinie mit weichem Farbsaum nach innen, wie in einem Atlas. Auf der Minimap gefärbte Flächen. Am Boden keine gemalte Linie, sondern Dinge: Zollstation, Grenzsteine, Flaggen und die Farbe der Staatspost.
- **Zuordnung über die Lage:** Eine Stadt gehört dem Staat, auf dessen Gebiet ihr Anker liegt. Jede Stadt hält 10 km Abstand zur Landgrenze. Grenzen ändern sich im Spiel nie.
- **Postbezirke:** Jede Stelle eines Staats gehört zum Bezirk der Stadt, die über die Straße am schnellsten erreichbar ist. Daraus folgen Postleitzahlen und die Zuordnung von Dörfern und Erzeugern.
- **Netz im Staat:** Fernstraßen verbinden alle Städte einer Landmasse und laufen an den Städten vorbei. Die Bahn ist eine Stammstrecke über die größeren Städte. Jeder Staat hat mindestens einen Seehafen und einen Flughafen an der Hauptstadt.
- **Netz zwischen Staaten:** Je Landgrenze ein bis drei Straßenübergänge und höchstens ein Bahnübergang, an Pässen und Flussbrücken. Über See und Luft ist jedes Staatenpaar verbunden.
- **Zoll einmal je Sendung:** Verzollt wird beim Eintritt in den Zielstaat, als Wartezeit und Gebühr. Durchfahrt durch einen dritten Staat ist frei.
- **Zustellung braucht Zulassung:** Ohne Vertrauen oder Zulassung im Zielstaat übergibt die Firma ihre Sendungen an der Grenze, im Hafen oder am Flughafen an die Staatspost oder einen Partner.

Nicht Teil dieses Konzepts: das Innere der Städte, der Editor für Frachtterminals, Fahrpläne und die Bedienung des Fernverkehrs durch den Spieler. Die elf Fragen an Keith und seine Antworten stehen am Ende.

## Staaten darstellen

Ein Staat ist auf jeder Zoomstufe erkennbar, aber nie als harte Farbfläche über der Landschaft. Die Landschaft bleibt das Bild, der Staat ist eine Schicht darüber, die mit der Nähe von der Linie zum Gegenstand wird.

### Was ein Staat zum Zeigen mitbringt

| Merkmal | Inhalt | Herkunft |
| --- | --- | --- |
| Name | Eigenname aus dem Namensgenerator, wird nicht übersetzt | Startwert |
| Kürzel | drei Buchstaben, eindeutig, für Minimap, Listen und Postleitzahl | aus dem Namen |
| Kennfarbe | eine von sechs festen Staatsfarben, auch für Farbfehlsichtige unterscheidbar | UI-Tokens, Zuteilung aus dem Startwert |
| Flagge | zwei oder drei Farbfelder plus ein Zeichen für das Leitbiom, per Code erzeugt | procgen |
| Hauptstadt | Stern statt Punkt auf allen Karten | Welt |

Die Kennfarbe ist die Farbe der Staatspost: Briefkästen, Postwagen und Postämter der Staatspost tragen sie. So erkennt der Spieler am Boden an jedem Briefkasten, in welchem Staat er ist.

### Grenzlinien

Die Welt speichert den Staat je Grobzelle von rund 2 km. Daraus entstehen einmal bei der Welterzeugung Grenzlinien als geglättete Linienzüge, ganzzahlig und deterministisch:

1. Kanten zwischen Zellen verschiedener Staaten zu Linienzügen verketten.
2. Wo die Grenze an einem Fluss liegt, den Flusslauf übernehmen. Wo sie an einem Kamm liegt, die Kammlinie des feinen Geländes.
3. Den Rest zweimal glätten, sodass kein Zellraster sichtbar bleibt.

Jeder Abschnitt trägt seine Art: Fluss, Kamm, offenes Land, Küste oder Rand zur Wildnis. Die Art bestimmt, was am Boden steht.

### Die Zoomstufen

| Stufe | Kamerahöhe | Staat im Bild |
| --- | --- | --- |
| Orbit | über 350 km | Helle Grenzlinie, nach innen ein weicher Saum in der Kennfarbe von 30 km Breite. Staatsname in großen, gesperrten Buchstaben über der Fläche. Hauptstadt als Stern, übrige Städte als Lichtpunkte. Wildnis bleibt ohne Saum und ohne Namen. |
| Kontinent | 70 bis 350 km | Linie und Saum von 8 km. Grenzübergänge, Häfen und Flughäfen als Symbole. Fernstraßen und Gleise als Linien, Schiffs- und Fluglinien als Bögen. Stadtnamen. |
| Region | 5 bis 30 km | Gestrichelte Linie auf dem Gelände, kein Saum mehr. Schild am Übergang mit beiden Staatsnamen. |
| Stadt und Straße | unter 5 km | Keine gemalte Linie. Zollstation mit Schlagbaum und beiden Flaggen, Grenzsteine in Sichtweite der Straße, Flagge an Rathaus, Bahnhof, Hafen und Flughafen, Staatspost in Kennfarbe. |

Überquert die Kamera in der Nahsicht eine Grenze, blendet das HUD kurz Flagge und Namen des Staats ein. Das ersetzt die Linie am Boden.

### Kartenmodus „Politisch“

Ein Schalter färbt die Staatsflächen voll in ihrer Kennfarbe, auf dem Globus wie auf der Minimap. In diesem Modus hängen auch die Einfärbungen, die je Staat gelten: Vertrauen, Zulassung, Marktanteil, Zollgebühr. Die Landschaftsansicht bleibt der Standard.

### Minimap

- **In Stadt und Region:** flacher Ausschnitt mit Norden oben. Staatsflächen sind gedämpft gefärbt, die Grenze ist eine Linie, Übergänge sind Symbole.
- **Ab Kontinent:** ein kleiner Globus, der sich mit der Kamera dreht. Er zeigt immer die politische Ansicht, weil dort die Übersicht zählt. Ein Klick springt zur Stelle.
- **Netz:** Straße, Schiene, See und Luft sind einzeln zuschaltbar. Eigene Strecken und Standorte der Firma liegen darüber.
- **Hoheitsgewässer:** ein blasser Streifen von 12 km vor der Küste in der Kennfarbe. Er hat keine Spielwirkung und macht nur den Inselstaat und Küstenstaaten auf dem Meer lesbar.

### Was am Boden an der Grenze steht

| Abschnitt | Am Boden |
| --- | --- |
| Übergang an Straße | Zollstation mit zwei bis vier Spuren, Schlagbaum, Flaggen, Parkstreifen für wartende LKW, Auslandspostamt der Staatspost |
| Übergang an Bahn | Grenzbahnhof mit Abstellgleis und Zollrampe |
| Offenes Land | Grenzsteine alle 200 m, nur im Umkreis von 2 km um Straßen und Wege |
| Wald | zusätzlich eine schmale Schneise |
| Fluss | nichts, der Fluss ist die Grenze; Flaggen an beiden Brückenköpfen |
| Kamm | Steinmann oder Grenzstein am Pass |
| Wildnis | nichts |

Grenzsteine, Schneise, Schlagbaum und Flaggen entstehen per Code. Das Gebäude der Zollstation ist ein Modell der Asset-Pipeline, eines je Fassadenfamilie.

### Übersetzbarkeit

Staatsnamen und Kürzel sind Eigennamen und in allen Sprachen gleich. Alles andere läuft über Schlüssel mit Platzhaltern, zum Beispiel „Grenzübergang {$name}“ und „Willkommen in {$staat}“. Die Texte vermeiden Formen, die sich nicht aus dem Namen bilden lassen, also kein „die {$staat}ische Post“.

## Städte den Staaten zuordnen

Eine Stadt gehört dem Staat, auf dessen Gebiet ihr Anker liegt, und das für die ganze Partie. Weil die Welt die Städte innerhalb der Staaten setzt, stimmt das von Anfang an; die Regeln unten sorgen dafür, dass es auch am Rand eindeutig bleibt.

| Regel | Inhalt | Prüfung |
| --- | --- | --- |
| Lage entscheidet | Staat der Stadt ist der Staat der Grobzelle unter ihrem Anker (`CitySite.country`). | Selbstprüfung: beide Werte stimmen überein |
| Abstand zur Landgrenze | Der Anker liegt mindestens 10 km von jeder Landgrenze. Die Karte einer Stadt reicht bis 8 km, also liegt jede Stadt samt Umland ganz in ihrem Staat. | Platz wird sonst bei der Welterzeugung verworfen |
| Feste Grenzen | Grenzen und Zuordnung ändern sich im Spiel nie. Es gibt keine Gebietswechsel. | Grenzen stehen nicht im Spielstand, nur in der Welt |
| Zusammenhang | Das Gebiet eines Staats ist je Landmasse ein Stück, ohne Exklaven. | Selbstprüfung nach dem Wachsen der Staaten |
| Nebeninseln | Eine Insel ohne Stadt gehört dem Staat, dessen Küste über See am nächsten liegt, höchstens 40 km. Sonst ist sie Wildnis. | Welterzeugung |
| Wildnis | In der Wildnis liegen keine Städte und keine Anlagen. Straßen dürfen sie queren. | Welterzeugung |

### Rollen der Städte

Jeder Staat hat vier Städte. Ihre Rolle folgt aus der Lage und ist nur eine Beschreibung, die Namen, Symbole und die Ausstattung mit Anlagen steuert. Es gibt keine Sonderregeln je Rolle.

| Rolle | Wer | Anlagen |
| --- | --- | --- |
| Hauptstadt | größte Stadt, Keim des Staats | Bahnhof, Flughafen, Sitz der Staatspost; Hafen, wenn sie an der Küste liegt |
| Hafenstadt | Stadt mit der besten geschützten Bucht | Seehafen, Bahnhof |
| Grenzstadt | Stadt mit dem kürzesten Straßenweg zu einem Landübergang; fehlt beim Inselstaat | Bahnhof, wenn die Stammstrecke über die Grenze führt |
| Landstadt | alle übrigen | Bahnhof ab 6.000 Einwohnern |

Eine Stadt kann zwei Rollen tragen, zum Beispiel Hauptstadt und Hafenstadt.

### Postbezirke

Jeder Staat wird in so viele Postbezirke geteilt, wie er Städte hat. Eine Stelle gehört zum Bezirk der Stadt, von der aus sie über das Straßennetz am schnellsten erreicht wird. Bezirksgrenzen sind nur im Kartenmodus „Politisch“ als dünne Linie zu sehen.

Die Bezirke leisten drei Dinge:

- **Umland zuordnen:** Dörfer, Höfe und Erzeuger gehören zum Bezirk ihrer Stadt. Ihre Post läuft über diese Stadt.
- **Postleitzahl:** Kürzel des Staats, eine Ziffer für den Bezirk, zwei Ziffern für das Viertel, zum Beispiel NOR 3-12. Sortierregeln und Zustellbezirke des Spielers können sich darauf beziehen.
- **Versorgungspflicht messen:** Der Staat zählt je Bezirk, wie viele Einwohner eine Firma erreicht.

### Der Inselstaat

Der Inselstaat hat keine Landgrenze und deshalb keine Grenzstadt und keinen Zollpunkt an der Straße. Liegen seine Städte auf mehreren Inseln, bekommt jede Insel mit einer Stadt einen eigenen Hafen. Er ist nur über See und Luft erreichbar; das macht ihn zum natürlichen Ort für das spätere Drehkreuz der Luftfracht.

## Verbindungen innerhalb eines Staats

Innerhalb eines Staats trägt die Straße die Grundlast, die Bahn die Menge, das Schiff die Küste und das Flugzeug die Eile. Alle vier Netze sind öffentlich, entstehen aus dem Startwert und treffen sich an Umschlagpunkten am Stadtrand.

### Straße

| Klasse | Verbindet | Tempo LKW | Regel der Erzeugung |
| --- | --- | --- | --- |
| Schnellstraße | Hauptstadt mit der zweitgrößten Stadt, dazu der Korridor zur Hauptstadt jedes Nachbarstaats mit Landgrenze | 70 km/h | Aufwertung der Fernstraße auf diesen Wegen; zwei Spuren je Richtung, kein Stau im Normalbetrieb |
| Fernstraße | alle Städte einer Landmasse, Häfen, Flughäfen, Grenzübergänge | 70 km/h | kürzestes Gesamtnetz, dazu Abkürzungen, wo der Umweg über 50 % liegt (wie im Konzept Weltkugel) |
| Landstraße | Dörfer, Höfe und Erzeuger mit der nächsten Fernstraße oder Stadt | 50 km/h | billigster Weg zum Netz, vorhandene Straßen werden mitbenutzt |

Die drei Klassen gibt es in der Schnittstelle schon (`RoadClass`). Die Schnellstraße ist nicht schneller, sie hat mehr Kapazität. So bleibt das Flugzeug mit 100 km/h das schnellste Verkehrsmittel.

Fernstraßen laufen an der Stadt vorbei, nicht durch den Markt. Die Welt führt sie um den Umriss der Stadt (`CityFootprint.outline`) herum; von dort zweigen zwei bis vier Zufahrten ab und enden als `gateways` am Rand des Baufensters. Durchgangsverkehr belastet die Stadt also nicht, und der Spieler findet am Abzweig den naheliegenden Platz für ein Sortierzentrum.

### Bahn

- **Stammstrecke:** Je Staat eine durchgehende Strecke von der Hauptstadt zur Hafenstadt. Sie nimmt jede Stadt ab 6.000 Einwohnern mit, die höchstens 30 % Umweg kostet.
- **Anschluss:** Mindestens drei der vier Städte eines Staats liegen an der Bahn. Auf dem Festland schließt die Stammstrecke an die des Nachbarstaats an.
- **Trasse:** höchstens 2,5 % Steigung und große Bögen, deshalb durch Täler und über die niedrigsten Pässe. Tunnel gibt es zuerst nicht; findet die Wegsuche keinen Weg, bleibt die Stadt ohne Bahn.
- **Bahnhof:** Die Stadt setzt ihn an das Gleis der Welt (`CitySite.rail`, `CityFootprint.station`). Er ist zugleich der Güterbahnhof mit Platz für Frachtterminals.
- **Betrieb:** Das Netz ist für alle Firmen offen. Kapazität ist eine Zahl von Zügen je Tag und Abschnitt, keine Gleisbelegung im Einzelnen.

### Häfen

- **Seehafen:** Jeder Staat hat mindestens einen, an der Stadt mit der besten geschützten Bucht (`CitySite.harbour`). Weitere Küstenstädte bekommen einen Hafen, wenn ihre Bucht taugt.
- **Küstenverkehr:** Schiffe fahren auch zwischen zwei Häfen desselben Staats, ohne Zoll. Das lohnt sich für Staaten mit langer Küste oder Gebirge im Inneren.
- **Flüsse:** Flüsse sind Landschaft und Grenze, aber kein Verkehrsweg. Binnenschiffe wären bei 20 bis 30 km/h auf kurzen Strecken ohne Nutzen.

### Flughäfen

- **Hauptstadt:** Jede Hauptstadt hat einen Flughafen, 5 bis 10 km außerhalb auf einer eigenen Karte.
- **Zweiter Flughafen:** nur, wenn eine Stadt über die Straße mehr als 150 km von der Hauptstadt entfernt ist oder auf einer anderen Landmasse liegt. Das ergibt sechs bis neun Flughäfen auf dem Planeten.
- **Zubringer:** Eine Fernstraße verbindet Flughafen und Stadt. Die Zufahrt in die Stadt ist ein eigenes `gateway`.
- **Inlandsflug:** möglich, wo ein Staat zwei Flughäfen hat. Sonst dient der Flughafen dem Auslandsverkehr.

### Umschlagpunkte

An jedem Hafen, Bahnhof und Flughafen gibt es die öffentliche Abfertigung und Stellplätze für gekaufte Frachtterminals, wie im Design-Dokument beschlossen. Neu ist nur der Ort: Alle drei liegen am Rand oder außerhalb der Stadt und sind über eine Zufahrt angebunden.

| Anlage | Lage | Angebunden über |
| --- | --- | --- |
| Bahnhof | 400 bis 900 m vom Markt, am Gleis | Hauptstraße der Stadt |
| Hafen | am Uferabschnitt der Stadt | Hauptstraße vom Markt, Gleisanschluss, wenn die Stammstrecke am Hafen endet |
| Flughafen | 5 bis 10 km außerhalb, eigene Karte | Fernstraße |
| Grenzübergang | an der Grenze, eigene Karte | Fernstraße, bei Bahnübergang das Gleis |

### Zusagen des Netzes

Die Welt wird nur angenommen, wenn diese Zusagen gelten. Sie sind zugleich Selbstprüfungen.

- Jede Stadt ist über Straßen mit jeder anderen Stadt ihrer Landmasse verbunden.
- Jede Stadt erreicht ihre Hauptstadt, über Straße oder über Hafen und Seeweg.
- Jede Landmasse mit einer Stadt hat einen Hafen.
- Jeder Staat hat einen Hafen, einen Flughafen und mindestens drei Bahnhöfe. Der Inselstaat darf weniger Bahnhöfe haben.
- Keine Fernstraße führt durch ein Baufenster, außer über eine Zufahrt.

### Laufzeiten im Staat

| Strecke | Weg | Fahrzeit |
| --- | --- | --- |
| Nachbarstadt, 100 km Fernstraße | LKW | 1 h 25 min |
| Quer durch den Staat, 250 km | LKW | 3 h 35 min |
| Quer durch den Staat, 250 km | Zug mit 80 km/h | 3 h 10 min, dazu Umschlag an zwei Bahnhöfen |
| Dorf zur Stadt, 25 km Landstraße | Postwagen | 30 min |
| Küstenverkehr, 200 km | Schiff mit 25 km/h | 8 h |

Im Staat gewinnt der LKW fast immer die Zeit und die Bahn den Preis je Sendung. Das ist gewollt: Die Wahl des Verkehrsmittels wird erst über Menge und Entfernung spannend.

## Verbindungen zwischen den Staaten

Jedes Staatenpaar ist über See und Luft verbunden, Nachbarn mit Landgrenze zusätzlich über wenige, feste Übergänge an Straße und Bahn. Die Übergänge sind Engstellen mit Absicht: Dort bündelt sich der Verkehr, dort steht der Zoll, und dort lohnt sich ein Standort.

| Verkehr | Wo die Grenze gequert wird | Wo verzollt wird | Verbindet |
| --- | --- | --- | --- |
| Straße | Grenzübergang | am Übergang | Nachbarn mit Landgrenze |
| Bahn | Grenzbahnhof | am Zielbahnhof, der Zug hält an der Grenze nicht | Nachbarn mit Landgrenze |
| See | auf offener See | im Zielhafen | alle Staaten |
| Luft | in der Luft | am Zielflughafen | alle Staaten |

### Grenzübergänge an der Straße

- **Anzahl:** je Staatenpaar mit Landgrenze ein Übergang je 120 km Grenzlänge, mindestens einer, höchstens drei.
- **Lage:** Die Welt sucht entlang der Grenze die günstigsten Stellen: den tiefsten Sattel eines Kamms, die schmalste Stelle eines Grenzflusses oder flaches Land. Unter ihnen gewinnt, was dem kürzesten Weg zwischen den nächsten Städten beider Seiten am nächsten liegt.
- **Bündelung:** Die Wegsuche der Fernstraßen darf die Grenze nur an diesen Stellen queren. Alle Straßen zwischen zwei Staaten laufen deshalb auf die Übergänge zu.
- **Anlage:** Jeder Übergang hat eine eigene kleine Karte mit Zollstation, Wartespuren, dem Auslandspostamt beider Staatsposten und Stellplätzen für ein eigenes Zollterminal. An Flüssen gehört die Brücke dazu, am Kamm die Passstraße.
- **Name:** nach dem Pass, dem Fluss oder den beiden nächsten Orten, über einen Textschlüssel mit Platzhalter.
- **Grüne Grenze:** Abseits der Übergänge führt keine Straße über die Grenze. Fahrzeuge fahren nur auf Straßen, also gibt es keinen Weg am Zoll vorbei.

### Bahn über die Grenze

Je Staatenpaar mit Landgrenze gibt es höchstens einen Bahnübergang, dort, wo sich die Stammstrecken beider Staaten am billigsten verbinden lassen. Alle Staaten haben dieselbe Spurweite, es wird nichts umgespurt. Ein Güterzug fährt durch und wird am Zielbahnhof verzollt. Das ist der Vorteil der Bahn im Auslandsverkehr: Sie steht nicht in der Schlange am Straßenübergang.

### Seewege

- **Linien:** Zwischen allen Häfen sucht die Welt Wege über tiefes Wasser. Weil vorhandene Linien billiger sind, bündeln sie sich zu Schifffahrtslinien und laufen durch Meerengen.
- **Durchfahrt:** Gewässer anderer Staaten sind frei befahrbar. Verzollt wird nur im Zielhafen.
- **Kein Fährverkehr:** LKW fahren nicht auf Schiffe. Sendungen werden im Hafen in Container umgeschlagen und im Zielhafen wieder auf LKW oder Bahn verteilt.

### Luftwege

Flüge folgen Großkreisen zwischen Flughäfen, ohne Netz und ohne Überflugrechte. Verzollt wird am Zielflughafen. Mit sechs bis neun Flughäfen entstehen von selbst wenige starke Verbindungen, aus denen später die Drehkreuze werden.

### Wildnis und Durchfahrt

- **Wildnis:** Straßen und Gleise dürfen Wildnis queren. Dort gibt es keinen Zoll; verzollt wird am Übergang in den nächsten Staat.
- **Durchfahrt durch einen dritten Staat:** Fährt ein LKW von Staat A durch Staat B nach Staat C, hält er an beiden Übergängen. In B fällt nur eine kurze Kontrolle an, keine Gebühr. Zoll und Gebühr gibt es einmal, in C.
- **Inland über Ausland:** Führt der kürzeste Weg zwischen zwei Städten desselben Staats durch einen Nachbarn, gilt dasselbe: zwei kurze Kontrollen, kein Zoll.

### Weg einer Auslandssendung

1. Abholung und Sortierung in der Startstadt.
2. Fahrt zum Umschlagpunkt: Abzweig der Fernstraße, Bahnhof, Hafen oder Flughafen.
3. Bündelung im Container oder Rollbehälter und Fahrt über das Fernnetz.
4. Eintritt in den Zielstaat: am Übergang, im Zielbahnhof, Zielhafen oder Zielflughafen. Dort wird verzollt.
5. Mit Zulassung im Zielstaat: Weiterfahrt und Zustellung durch die eigene Firma. Ohne Zulassung: Übergabe an die Staatspost oder einen Partner am Ort der Verzollung.

### Laufzeiten zwischen Staaten

| Strecke | Weg | Fahrzeit | Dazu |
| --- | --- | --- | --- |
| Nachbarstaat, 300 km | LKW über einen Übergang | 4 h 20 min | Zoll am Übergang |
| Nachbarstaat, 300 km | Zug | 3 h 45 min | Umschlag an zwei Bahnhöfen, Zoll am Ziel |
| Anderer Kontinent, 600 km | Schiff mit 25 km/h | 24 h | Umschlag in zwei Häfen, Zoll im Zielhafen |
| Anderer Kontinent, 600 km | Flugzeug | 6 h | Zubringer zu zwei Flughäfen, Zoll am Ziel |
| Weitester Flug, 1.100 km | Flugzeug | 11 h | wie oben |

Die Laufzeitklassen aus dem Konzept Weltkugel bleiben: am selben Tag im Staat, am nächsten Tag auf dem Kontinent und per Luft, zwei bis drei Tage über See.

## Zoll und Postzulassung

Zoll ist eine Wartezeit und eine Gebühr je Sendung, die beim Eintritt in den Zielstaat von selbst anfallen. Der Spieler füllt nichts aus und klickt nichts an. Er beeinflusst den Zoll nur über Entscheidungen, die er ohnehin trifft: Verkehrsmittel, Route, Vertrauen und Terminals.

### Regeln

| Regel | Inhalt |
| --- | --- |
| Einmal je Sendung | Verzollt wird beim Eintritt in den Zielstaat. Durchfahrt durch andere Staaten kostet nur eine kurze Kontrolle. |
| Gebühr | je Sendung nach Paketstufe, Briefe am günstigsten. Die Firma zahlt an die Staatskasse des Zielstaats (Konto `country`). Jeder Staat hat einen eigenen Satz. |
| Wartezeit | Jede Zollstelle hat einen Durchsatz in Sendungen je Stunde. Kommt mehr an, bildet sich eine Schlange. Die öffentliche Abfertigung teilen sich alle Firmen. |
| Inland | Zwischen Städten desselben Staats gibt es nie Zoll, auch nicht über See. |
| Schmuggel | Der Zoll prüft einen Anteil der Sendungen. Fällt dort ein Schmuggelpaket auf, das die Firma nicht selbst entdeckt hat, sinkt ihr Vertrauen, wie im Design-Dokument beschlossen. |

Vorgeschlagene Startwerte für die Abfertigung ohne Schlange: Straßenübergang 1 Stunde, Flughafen 2 Stunden, Bahnhof 2 Stunden, Hafen 4 Stunden, Kontrolle bei Durchfahrt 10 Minuten. Die Gebühren legt das Balancing fest. Alle Werte stehen in `balance/customs.ron`.

### Womit der Spieler den Zoll beschleunigt

Es gibt keinen Techtree. Schneller wird der Zoll auf drei Wegen, die alle aus bestehenden Systemen kommen:

- **Vertrauen im Zielstaat:** Ab der Vertrauensstufe „Auslandsgeschäft“ gilt die Firma als bekannter Versender und wird in der halben Zeit abgefertigt.
- **Eigenes Terminal:** Wer am Übergang, im Hafen, am Bahnhof oder am Flughafen ein Frachtterminal hat, verzollt dort in der eigenen Spur statt in der öffentlichen Schlange. Der Durchsatz folgt aus der Ausrüstung.
- **Wahl des Weges:** Bahn und Flugzeug verzollen am Ziel und stehen nicht am Straßenübergang. Ein zweiter Übergang weiter entfernt kann schneller sein als der volle nächste.

### Zustellen nur mit Zulassung

Grenzen trennen Märkte. Was eine Firma in einem Staat darf, hängt an ihrem Vertrauen dort oder an der gekauften Postzulassung.

| Lage der Firma im Staat | Durchfahrt | Umschlag an Hafen, Bahnhof, Flughafen | Abholen und Zustellen |
| --- | --- | --- | --- |
| Ohne Vertrauen und ohne Zulassung | ja | ja, über die öffentliche Abfertigung | nein, Übergabe an Staatspost oder Partner |
| Vertrauensstufe „Auslandsgeschäft“ im Heimatstaat, im Zielstaat neu | ja | ja, Terminal kaufbar | nur Aufträge der dortigen Staatspost |
| Vertrauen im Zielstaat aufgebaut oder Zulassung gekauft | ja | ja | ja |
| Zulassung entzogen | ja | nur öffentliche Abfertigung, eigene Terminals stehen zum Verkauf | nein |

Die Übergabe geschieht am Auslandspostamt, das die Staatspost an jedem Übergang, Hafen, Bahnhof mit Auslandsverkehr und Flughafen betreibt. Von dort stellt die Staatspost langsam und teuer zu, ein Partner mit Abkommen schneller und günstiger. Das Abkommen aus dem Design-Dokument bekommt damit einen festen Ort.

In einem Staat ohne Staatspost gibt es kein Auslandspostamt mehr. Sendungen dorthin kann nur annehmen, wer selbst zugelassen ist oder ein Abkommen mit einer zugelassenen Firma hat. Sonst lehnt das Spiel den Auftrag mit dem Grund „kein Zustellweg“ ab, statt eine Sendung in eine Sackgasse zu schicken.

### Was der Spieler davon sieht

- An der Zollstelle eine Anzeige: Länge der Schlange und geschätzte Wartezeit, auch als Einfärbung im Kartenmodus „Politisch“.
- In der Sendungsverfolgung der Schritt „Im Zoll“ mit Ort, Dauer und Gebühr.
- In der Routenwahl je Verkehrsmittel die erwartete Laufzeit samt Zoll, damit die Entscheidung auf einen Blick fällt.

## Schnittstellen und Daten

Staaten, Grenzen und Netz gehören der Welt. Die Simulation liest daraus einen kleinen Graphen für Routen und Zoll, der Client liest Linien und Flächen für die Darstellung. Die Stadt sieht davon nur, was heute schon in `engine/planet/src/site.rs` steht.

### Datenmodell

| Objekt | Felder | Gespeichert |
| --- | --- | --- |
| Staat | Nummer, Name, Kürzel, Farbindex, Flagge, Leitbiom, Hauptstadt, Landmassen, Nachbarn mit Landgrenze | Welt |
| Grenzlinie | Linienzug auf der Kugel, Staat links und rechts, Art je Abschnitt | Welt |
| Postbezirk | Staat, Stadt, Ziffer | Welt |
| Anlage | Art (Hafen, Bahnhof, Flughafen, Grenzübergang), Stadt oder eigene Karte, Staat oder Staatenpaar, Besitz | Spielstand, wie heute die Häfen |
| Netzknoten | Art (Zufahrt, Kreuzung, Anlage), Lage, Staat | Welt |
| Netzkante | Verkehrsart, Klasse, zwei Knoten, Länge in Metern, Linienzug, quert Grenze ja oder nein | Welt |
| Zollstelle | Anlage, Staat, Durchsatz, Schlange je Firma | Spielstand |

Das Netz hat höchstens etwa 600 Knoten und 1.500 Kanten. Eine Route ist eine Wegsuche darauf und kostet unter einer Millisekunde. Fahrzeuge im Fernverkehr bleiben Ereignisse mit Abfahrt und Ankunft und kosten keine Rechenzeit je Tick.

### Abfragen der Testschnittstelle

| Abfrage | Inhalt |
| --- | --- |
| `world.countries` | Staaten mit allen Feldern oben, dazu Fläche, Einwohner, Städte |
| `world.borders` | Grenzlinien, wahlweise nur ein Ausschnitt oder eine vereinfachte Stufe für Orbit und Minimap |
| `world.network` | Knoten und Kanten, gefiltert nach Verkehrsart, Staat oder Ausschnitt |
| `world.route` | Von, nach, Verkehrsart: Strecke, Länge, gequerte Grenzen, Fahrzeit, erwartete Zollzeit |
| `world.facilities` | Anlagen mit Art, Lage, Staat, Besitz, Terminalplätzen |
| `customs.queue` | Schlange und Wartezeit je Zollstelle |

Ob `world.countries`, `world.borders` und `world.network` eigene Abfragen werden oder Teile von `world.globe`, entscheidet der Thread, der `world.globe` baut. Wichtig ist nur, dass der Client Grenzen und Netz in Ausschnitten und Stufen bekommt.

Ereignisse mit Ursache: `customs.cleared` (Sendungen, Zollstelle, Gebühr, Wartezeit), `customs.seized` (Schmuggelfund), `handover.done` (Übergabe an Staatspost oder Partner). Neue Kommandos für den Spieler braucht der Zoll nicht.

### Wünsche an die Schnittstelle zur Stadt

`site.rs` wird durch dieses Konzept nicht geändert. Diese drei Punkte gehen als Vorschlag an den Thread der Weltkugel:

1. **Ziel einer Zufahrt:** `Gateway.to_city` kennt nur Städte. Zufahrten führen aber auch zum Flughafen, zum Grenzübergang oder auf die Umgehung. Vorschlag: ein Ziel mit den Fällen Stadt, Anlage und Fernnetz.
2. **Karte für Anlagen außerhalb:** Flughafen und Grenzübergang brauchen einen Bauplatz wie die Stadt, nur kleiner: Karte, Gelände, Zufahrten, bei Bedarf Gleis.
3. **Gleis am Hafen:** ein Merkmal, ob das Gleis in der Stadt endet oder durchläuft, und ob es den Hafen berührt.

`rail`, `harbour`, `station` und `outline` reichen sonst aus.

### Inhalte und Texte

- `content/worldgen/network.ron`: Übergänge je Grenzlänge, Schwellen für Bahn und zweiten Flughafen, Abstand zur Grenze, Kosten der Wegsuche.
- `balance/customs.ron`: Abfertigungszeiten, Durchsätze, Gebühren je Paketstufe, Prüfanteil.
- `crates/client/tokens.ron`: sechs Staatsfarben, Linienstärken und Saumbreiten je Zoomstufe.
- `locales/`: alle Bezeichnungen für Klassen, Anlagen, Rollen und Zollschritte auf Deutsch und Englisch.

### Determinismus

Grenzlinien, Bezirke, Übergänge und jedes Netz ziehen aus einem eigenen Zufallsstrom. Gerechnet wird mit ganzen Zahlen, Gleichstände löst die Nummer. Die Prüfsumme der Welt schließt Grenzen und Netz ein.

## Stand der Umsetzung

**Stufe 1 und 2 sind umgesetzt (08.12.2026).** Einzelheiten und Abfragen stehen in `docs/specs/weltkugel.md`. Abweichungen vom Konzept und offene Punkte der Stufe 2:

- **Kontrollpunkt an der Wildnis:** Straßen dürfen Wildnis queren. Verbindet eine Straße so zwei Staaten, steht ein Kontrollpunkt am Rand jedes der beiden Staaten. Damit hat jeder Staatswechsel auf der Straße eine Zollstelle, auch ohne gemeinsame Grenze.
- **Zusagen als Selbstprüfung:** Die Zusagen des Netzes werden geprüft und gemeldet, eine Welt wird ihretwegen noch nicht verworfen. Über 30 Startwerte hielten alle 30 jede Zusage.
- **Werte:** Sie stehen je Planet unter `network` in `content/worldgen/default.ron` statt in einer eigenen Datei `network.ron`, weil der kleine Testplanet andere Werte braucht.
- **Flughäfen (Keith, 08.12.2026):** Höchstens zwei je Staat und nur an großen Städten. Den zweiten bekommt die größte Stadt neben der Hauptstadt, wenn der Staat mindestens drei Städte hat und sie über 150 km Straße von der Hauptstadt entfernt oder nicht über die Straße erreichbar ist. Das ergibt 6 bis 10 Flughäfen je Planet.
- **Bahn:** Die Schwelle von 6.000 Einwohnern gilt noch nicht, weil die Welt nur Anteile kennt; jede Stadt mit höchstens 30 % Umweg liegt an der Stammstrecke. Fehlt danach ein Bahnhof bis zur Zusage, bekommt die nächste Stadt eine Stichstrecke.
- **Offen:** Umgehungen um den Stadtumriss und Zufahrten als `gateways` (brauchen den Bauplatz der Stadt), Landstraßen zu Dörfern, eigene Karten für Flughafen und Übergang, Namen der Übergänge, beste Bucht für den Hafen, Besitz und Terminalplätze der Anlagen, erwartete Zollzeit in `world.route` (kommt mit Stufe 5), Ausschnitt als Filter in `world.network`.

## Umsetzungsstufen und Abnahme

Umgesetzt wird in sechs Stufen. Die ersten beiden gehören zum Generator der Weltkugel (dort Stufen 4 und 5), die letzten beiden zum Bauabschnitt „Region und Welt“ des Design-Dokuments.

| Stufe | Inhalt | Wer | Abnahme über die Testschnittstelle |
| --- | --- | --- | --- |
| 1 | Staatsdaten, Grenzlinien mit Art, Postbezirke, Abstand der Städte zur Grenze | Weltkugel | Jede Grenzlinie ist geschlossen oder endet an der Küste; kein Staat hat Exklaven; jede Stadt liegt 10 km von der Landgrenze; zehn Startwerte als Kartenbild |
| 2 | Straßenklassen, Umgehungen, Übergänge, Stammstrecken, Seewege, Flughäfen, `world.network` und `world.route` | Weltkugel | Alle Zusagen des Netzes gelten; je Landgrenze 1 bis 3 Übergänge; Route zwischen jedem Städtepaar existiert auf mindestens einem Verkehrsweg |
| 3 | Grenzen, Namen, Symbole und Netz in Orbit, Kontinent und Minimap; Kartenmodus „Politisch“ | Client, HUD | Referenzbilder je Zoomstufe im Screenshot-Vergleich; alle Texte in Deutsch, Englisch und der Pseudo-Sprache |
| 4 | Zollstation, Grenzsteine, Schneise, Flaggen, Staatspost in Kennfarbe | procgen, 3D, Client | Kontaktblatt der neuen Teile neben den Meshy-Modellen; Bild je Grenzart |
| 5 | Zoll in der Simulation: Zollstellen, Schlange, Gebühr, Ereignisse, Durchfahrt | Fundament, mit dem Fernverkehr | Replay: Sendung A nach C über B zahlt einmal; Geld bleibt in der Summe gleich; keine Sendung verschwindet in der Schlange |
| 6 | Übergabe am Auslandspostamt, Rechte je Vertrauen und Zulassung, Ablehnung „kein Zustellweg“ | Fundament | Firma ohne Zulassung kann nicht zustellen, aber durchfahren; Entzug der Zulassung lässt keine Sendung liegen |

Mechanikfehler, nach denen die Stufen 5 und 6 gezielt suchen: Zoll umgehen über Wildnis oder Durchfahrt, doppelte Gebühr, Sendungen ohne Zustellweg, endlose Schlangen durch eine einzige Firma an der öffentlichen Abfertigung.

## Fragen an Keith und seine Antworten

1. **Atlas-Stil für Staaten?** Im Orbit und auf dem Kontinent eine Grenzlinie mit weichem Farbsaum, die Landschaft bleibt sichtbar; volle Farbflächen nur im Kartenmodus „Politisch“ und auf der Minimap. Empfehlung: ja. Der Planet bleibt schön, und die Staaten sind trotzdem auf einen Blick zu lesen.
2. **Am Boden Dinge statt Linie?** Zollstation, Grenzsteine, Flaggen und die Staatspost in Kennfarbe, dazu eine kurze Einblendung beim Überqueren. Empfehlung: ja. Eine gemalte Linie im Gelände würde das Stadtbild stören.
3. **Flaggen per Code?** Zwei oder drei Farbfelder plus ein Zeichen für das Leitbiom, aus dem Startwert. Empfehlung: ja, mit sechs festen Kennfarben, damit die Staaten in jeder Partie gut unterscheidbar sind.
4. **Postbezirke und Postleitzahlen?** Jeder Staat wird nach Fahrzeit in Bezirke seiner Städte geteilt, daraus folgt eine Postleitzahl wie NOR 3-12. Empfehlung: ja. Das ordnet das Umland zu und gibt Sortierregeln einen Anker, ohne neue Bedienung.
5. **Schnellstraße mit mehr Kapazität statt mehr Tempo?** LKW fahren überall höchstens 70 km/h, die Schnellstraße staut nur nicht. Empfehlung: ja, damit das Flugzeug das schnellste Verkehrsmittel bleibt.
6. **Wenige feste Grenzübergänge?** Ein bis drei je Landgrenze, an Pässen und Brücken, sonst führt keine Straße hinüber. Empfehlung: ja. Engstellen machen Standorte an der Grenze wertvoll und den Zoll sichtbar.
7. **Bahn verzollt am Ziel?** Das Konzept Weltkugel sieht einen Zollpunkt vor, wo die Bahn die Grenze kreuzt. Vorschlag hier: Der Zug fährt durch und wird am Zielbahnhof verzollt. Empfehlung: ja. Die Bahn bekommt so im Auslandsverkehr einen klaren Vorteil gegenüber dem LKW.
8. **Zoll nur einmal, Durchfahrt frei?** Gebühr und Wartezeit nur im Zielstaat, in Durchfahrtsstaaten nur eine Kontrolle von 10 Minuten. Empfehlung: ja. Sonst würden Staaten in der Mitte eines Kontinents jede Route verteuern.
9. **Durchfahrt ohne Zulassung erlaubt?** Fahrzeuge dürfen jeden Staat durchqueren und an Häfen, Bahnhöfen und Flughäfen umschlagen, aber nur mit Vertrauen oder Zulassung abholen und zustellen. Empfehlung: ja. Verbote für die Durchfahrt wären schwer zu durchschauen.
10. **Auslandspostamt als fester Übergabeort?** An jedem Übergang, Hafen und Flughafen übernimmt die Staatspost oder ein Partner die Sendungen. Empfehlung: ja. Das Abkommen aus dem Design-Dokument bekommt damit einen Ort auf der Karte.
11. **Zuerst ohne Fähren, Binnenschiffe und Tunnel?** LKW fahren nicht auf Schiffe, Flüsse sind kein Verkehrsweg, die Bahn nimmt Pässe. Empfehlung: ja. Alle drei lassen sich später ergänzen, ohne das Netz umzubauen.

Keith hat am 07.12.2026 alle elf Fragen mit Ja beantwortet. Zwei Antworten tragen einen Zusatz:

- **Zu Frage 7:** Ja, und dasselbe gilt für Flugzeug und Schiff. Bahn, Schiff und Flugzeug verzollen also alle am Ziel; nur der LKW verzollt am Grenzübergang.
- **Zu Frage 10:** Ja, es sei denn, die Firma darf selbst zustellen, weil sie die Zulassung hat. Die Übergabe am Auslandspostamt gilt nur für Firmen ohne Zulassung im Zielstaat.

## Grundlagen

Dieses Konzept stützt sich auf Projektunterlagen, nicht auf neue Recherche: das Design-Dokument, das Konzept Weltkugel mit seiner Spec, das Konzept Stadtgenerierung und die Schnittstelle `engine/planet/src/site.rs`. Fahrzeiten sind eigene Rechnungen aus den Tempi im Konzept Weltkugel. Die Zahlen zu Übergängen, Flughäfen, Netzgröße und Abfertigungszeiten sind Vorschläge und noch an keiner erzeugten Welt gemessen.
