# Parcel Planet: Design-Dokument

2026-12-07 · @Keith Schuijlenburg

## Vision und Leitplanken

Parcel Planet ist ein Logistik-Tycoon für den Desktop, in dem der Spieler aus einem Subunternehmer der Staatspost einen weltweiten Paketdienst aufbaut. Die Spielwelt ist ein kleiner Planet mit einer vollständig simulierten Wirtschaft, in der jede Sendung eine nachvollziehbare Ursache hat.

Diese Regeln gelten für jedes System:

- **Keine zufälligen Sendungen.** Jede Sendung entsteht aus einem Kauf, einer Bestellung, einem Produktionsbedarf oder einem Behördenvorgang.
- **Jeder Einwohner ist ein Einzelobjekt.** Er wohnt in einem konkreten Gebäude, arbeitet an einem konkreten Ort und bewegt sich wirklich durch die Welt.
- **Logistik treibt die Wirtschaft.** Bessere Versorgung lässt Firmen mehr produzieren, mehr Leute einstellen und Wohlstand steigen. Die Welt startet arm.
- **Nur Briefe und Pakete (Keith, 07.12.2026).** Das Spiel dreht sich um die Zustellung von Briefen und Paketen. Schüttgut, Flüssigkeiten wie Öl, Sand oder Erz, Sperrgut und Container als Sendung gibt es nicht. Container, Paletten und Rollbehälter sind nur Hilfsmittel, um Pakete gebündelt effizienter zu transportieren. Ressourcen bestimmen nur, wo welche Industrie sitzt.
- **Harter Wettbewerb.** Effizienz erlaubt Preisunterbietung, Pleite ist möglich, eine Partie endet erst, wenn alle Konkurrenten aufgekauft oder liquidiert sind.
- **Immer etwas zu optimieren.** Eine Partie dauert mehrere Stunden und hat keine zeitliche Grenze. Sie bleibt bis zum Ende fordernd und wird für den Führenden nie zum Selbstläufer.
- **Vollständig durch Claude bedienbar und testbar.** Jede Aktion ist ohne Grafik auslösbar, Logs und Fehler sind jederzeit auslesbar.
- **Alles übersetzbar.** Kein Text steht fest im Code. Deutsch und Englisch von Beginn an.
- **Nur Desktop, nativ, plattformunabhängig.** Windows, macOS und Linux. Voraussichtlich Open Source mit Spenden.
- **Manager-Perspektive.** Der Spieler plant, baut und entscheidet. Er fährt nicht selbst.

## Spielwelt

Die Welt ist ein kleiner, stilisierter Planet mit 24 Städten in sechs Staaten auf zwei oder drei Kontinenten, prozedural aus einem Startwert erzeugt. Der Startwert (Seed) ist bei jeder neuen Partie zufällig; wer eine bestimmte Welt will, gibt ihn fest ein (Keith, 07.12.2026). Der verwendete Startwert wird angezeigt, geloggt und im Spielstand gespeichert, sodass jede Welt wiederherstellbar ist. Zufällige Startwerte haben höchstens 12 Ziffern.

- **Zoom:** Von weit oben sieht man den Globus mit Wolken, Flugzeugen und Schiffsrouten. Beim Heranzoomen flacht die Ansicht nahtlos ab bis zur schrägen Stadtansicht. Die Krümmung bleibt in der Fernsicht immer spürbar.
- **Staaten:** Der Planet ist in mehrere Staaten geteilt, die nach Einwohnerzahl, Stadtgröße und Städtezahl ausgeglichen sind. Jeder Staat hat eine eigene Staatspost. Vertrauen wird pro Staat gesammelt. Sendungen über eine Grenze gehen durch den Zoll, der automatisch abgewickelt wird und Zeit und Gebühren kostet.
- **Biome, Ressourcen und Industrie je Staat (Keith, 07.12.2026):** Jeder Staat hat ein Biom (gemäßigt, nordisch, trocken, tropisch, Gebirge). Das Biom prägt Gelände und Vegetation (Hügelhöhe, Fels und Schnee, Sand oder Gras, Flüsse, Streuobjekte) und legt fest, welche Ressourcen es dort gibt (Holz, Erz, Öl, Getreide, Milch, Sand, Ton, Stein, Obst). Jeder Staat hat außerdem eine Industrie, die dort besonders effizient arbeitet; sie setzt Ressourcen voraus, die der Staat selbst hat. Ressourcen sind nur Standortfaktoren: Sie bestimmen, welche Erzeuger und Industrien wo sitzen, und damit, welche Briefe und Pakete zwischen Staaten laufen. Rohstoffe selbst werden nie transportiert.
- **Gelände:** Höhenraster mit den Bodentypen Gras, Erde, Sand, Fels, Schnee und Wasser, aus dem Startwert berechnet und nicht gespeichert. Flüsse, Seen und Küsten sind Form im Gelände (Keith, 07.12.2026): eingeschnittenes Bett mit eigener Wasserfläche, Böschung und Uferkante; die Abfragen liefern die Höhe der Wasserfläche mit. Gebäude halten Abstand zum Wasser. Straßen und Grundstücke legt die Simulation als eigenes Netz an (siehe Stadtbild).
- **Meer, Küsten und Häfen (07.12.2026):** Der Meeresspiegel liegt bei Höhe 0: Land liegt immer darüber und fällt zur Küste hin ab, mit Sandstrand am Ufer, der Meeresboden fällt über einen Schelf von 3 km auf 50 m Tiefe. Gebäude halten Abstand zur Küste. Hat eine Stadt das Meer höchstens 5 km von ihrer Mitte entfernt, bekommt sie einen Hafen am nächsten Ufer; jeder Staat hat mindestens einen Hafen, notfalls an seiner Stadt, die dem Meer am nächsten liegt. Häfen werden im Spielstand gespeichert, weil auf ihnen später Frachtterminals entstehen, Küste und Meer werden berechnet. Sturmzellen entstehen über dem Meer, und auf See weht der Wind eine Stufe stärker. Schiffsrouten folgen mit dem Fernverkehr. Alle Werte stehen in content/worldgen.
- **Weltkugel (Keith, 07.12.2026):** Das vollständige Konzept mit Algorithmus und Quellen steht in docs/konzepte/weltkugel.md ([Online-Fassung](https://claude.ai/artifact/4SN971HM3DqbKGXdE4tVGo)). Die verbindliche Spec ist docs/specs/weltkugel.md. Die Weltkugel ersetzt mit ihrer Umsetzung die Landstreifen und das feste Städtegitter. Die Entscheidungen:
  - Der Planet ist eine echte Kugel mit 350 km Radius (Umfang 2.199 km, rund 32 % Land; Keith, 07.12.2026: Ein Flugzeug mit 100 km/h braucht für eine Umrundung etwa einen Spieltag). Der Radius steht in content/worldgen. In Städten gilt weiter 1 Einheit = 1 m.
  - Die Würfelkugel bleibt, mit fester Kantenlänge, gleichwinkliger Abbildung und einer Nachbarschaftstabelle für alle Kanten und Ecken. Rauschen wird im Raum abgetastet, damit keine Kante sichtbar ist.
  - Ein Grobraster von 256 × 256 Zellen je Seite trägt Platten, Höhen, Klima, Flüsse und Staaten. Das feine Gelände bleibt eine reine Funktion und wird nicht gespeichert.
  - Kontinente und Gebirge entstehen aus Plattentektonik light, Täler aus vereinfachter Flusserosion. Flüsse laufen bergab bis ins Meer oder in einen See und gehören zur Welt, nicht mehr zur Stadt.
  - Biome folgen aus Temperatur und Regen nach Breitengrad, Höhe und Meeresnähe. Neu ist Eis als unbewohnte Fläche.
  - Sechs Staaten mit je vier Städten wachsen von ihren Hauptstädten bis an Gebirgskämme, große Flüsse und Küsten. Jeder Staat hat ein Leitbiom und darf kleinere Zonen anderer Biome enthalten. Land ohne Staat bleibt Wildnis.
  - Ressourcen folgen aus Geologie und Klima. Jede Ressource kommt in mindestens einem Staat vor, keine in allen. Rohstoffe sind nur Standortfaktoren: Sie bestimmen, welche Industrie wo sitzt und welche Sendungen sie verschickt. Rohstoffe werden nie als Fracht bewegt. Sendungen sind ausschließlich Pakete und Briefe. Container sind nur ein Hilfsmittel, um Pakete gebündelt effizienter zu transportieren (Keith, 07.12.2026).
  - Fernstraßen und Gleise entstehen per Wegsuche über Steigung, Flüsse und vorhandene Trassen, Seewege über tiefes Wasser, Flüge auf Großkreisen. Nur der LKW verzollt am Grenzübergang der Straße; Bahn, Schiff und Flugzeug verzollen am Ziel (Keith, 07.12.2026).
  - Fünf Zoomstufen (Orbit, Kontinent, Region, Stadt, Straße) über einen Vierbaum je Würfelseite. Die Abflachung ergibt sich aus der echten Kugel.
  - **Zoomstufen und Kamera (Keith, 10.12.2026, „alles wie empfohlen“):** Spec https://claude.ai/artifact/6qGedXcK1ZmipsZ8petUwH, im Repo `docs/specs/zoomstufen-und-kamera.md`. Die Bereiche nach Kameraabstand: Straße 15 bis 250 m, Stadt bis 2,5 km, Region bis 40 km, Kontinent bis 400 km, Orbit bis 1.100 km. Jede Objektklasse hat feste Sichtweiten zur Kamera und blendet weich über. Die Kamera gleitet mit WASD um den ganzen Planeten wie in Planetary Annihilation, zoomt zum Mauszeiger und neigt sich von 45 Grad (bis 2,5 km) über 75 Grad (40 km) auf senkrecht (ab 400 km); mit R und F kippt der Spieler bis 20 Grad und sieht den Horizont. Wolken liegen auf 2.000 m, lösen sich nahe der Kamera auf und lassen ihre Schatten zurück. Muster auf Pflaster und Äckern gibt es nur unter 250 m, per Code in zwei Palettentönen. Es gibt keinen Dunst, nur einen schmalen Verlauf vor dem Horizont und den Atmosphärensaum aus dem All; der Nebel ab 1,4 km entfällt. Ab 3 km werden eigene Fahrzeuge, Gebäude und Terminals zu Symbolen.
  - Eine Welt wird nur angenommen, wenn sie die Gültigkeitsbedingungen erfüllt, sonst zählt der Generator einen Versuch weiter. Fehlt einem der fünf Biome ein Staat, wird die Welt nicht verworfen, sondern ein Staat mit doppelt vergebenem Leitbiom übernimmt das fehlende (Keith, 08.12.2026). Die Welt kommt aus dem Startwert: Der Spielstand speichert Startwert, Versuch und Prüfsumme des Planeten, der Stadtplan liegt im Spielstand.
  - Umsetzung (07.12.2026): Das Spiel läuft auf der Kugel. Städte, Staaten, Häfen, Flüsse und Gelände kommen aus dem Planeten, jede Stadt hat eine eigene ebene Karte um ihre Mitte. Die Landstreifen und das feste Städtegitter sind entfernt.
- **Flüsse und Ufer als Form (Keith, 07.12.2026):** Flüsse und Uferbereiche sind auf der Karte physisch sichtbar und nicht nur Textur. Flüsse haben ein eingeschnittenes Bett mit eigener Wasserfläche, Böschungen und Aue, Breite und Tiefe folgen der Wassermenge. Küsten und Seeufer sind je nach Neigung als Strand, Flachufer oder Kliff ausgeformt. Die Höhenabfrage der Welt enthält Bett und Ufer, Brücken und Straßen schließen daran an. Einzelheiten in docs/specs/weltkugel.md.
- **Städte:** Jede Stadt besteht aus Vierteln mit Wohnhäusern, Läden, Firmen, Behörden und Grundstücken. Städte wachsen bei guter Versorgung und schrumpfen bei schlechter Versorgung und Lärm (Depots, Nachtverkehr, Flughäfen). Wachstum ist sichtbar: Auf Baustellen entstehen Gebäude und Straßen Schritt für Schritt. Straßen gibt es in mehreren Größen, vom Wohnweg bis zur großen Hauptstraße. Werden in einem Gebiet zu wenige Pakete zugestellt oder finden die Einwohner dort keine Arbeit, verfallen Gebäude und Straßen sichtbar. Sobald das Gebiet wieder beliefert wird und die Einwohner Arbeit finden, werden sie instand gesetzt.
- **Bauraster (Keith, 08.12.2026, Kugelraster seit 09.12.2026):** Die ganze Kugel trägt ein Bauraster nach Dyson Sphere Program: Zeilen von 2 m in Breitenbändern mit fester Spaltenzahl, Maßkette 1 m (fein), 2 m (Grundmodul), 8 m (grob, Terminalplätze) und 32 m. Straßen, Grundstücke und Gebäude folgen den Richtungen 0, 90 und 45 Grad; jedes Viertel hat seine eigene Richtung, Ecken werden als Bogen gezeichnet. Die Unregelmäßigkeit bleibt im Blockinneren (Hof, Garten, Schuppen). Straßenraum von Grenze zu Grenze: Wohnweg 10 m (Fahrbahn 9 m), Straße 16 m, Hauptstraße 18 m. Das Raster ist nur im Baumodus sichtbar. Konzept: `docs/konzepte/bauraster.md`, Aussehen: `docs/specs/weltbild.md`.
- **Baumodus im Client (09.12.2026):** Taste B schaltet den Baumodus: Das Kugelraster liegt als Overlay auf dem Boden, über Straßen und Grundstücken, unter Gebäuden. Linien alle 2 m (fein), 8 m (kräftiger) und 32 m (gelb), Nähte braun, Meridiane rot; zu dichte Linien blenden mit der Entfernung aus. Der Zeiger rastet auf den gewählten Schritt ein, Tasten 1 bis 4 für 1, 2, 8 und 32 m, mit Marke auf dem Rasterpunkt. Testschnittstelle: `build.mode`, `build.pointer`. Straßenecken bleiben bei den Radien der Fahrspuren (Mittellinie 14 m, Bordstein 5 m), nicht kleiner, damit Fahrzeuge nicht über den Gehweg fahren.
- **Gelände je Abstand feiner (Keith, 09.12.2026):** Konzept https://claude.ai/artifact/6ijjy4xEWcvMdRdE5kFLKh. Keiths Antworten: Low-Poly mit Palettenfarben und weichen Übergängen statt Fototexturen; Felder, Hecken und Feldwege kennt das Spiel (Simulation), sie sind nicht nur Kulisse; Reihenfolge Kacheln, Bodenfarben, Atmosphäre, Bäume je Ring, Felder, ferne Städte; Bevys Planeten-Atmosphäre statt Nebel; Bäume einzeln bis 300 m, nach Messung anpassen. Schritt 1 umgesetzt: Der Boden des Planeten besteht aus Kacheln aus `world.tile`, die nahe der Kamera bis Stufe 12 (134 m, Punkt alle 4 m) feiner werden; die Stadt schließt ohne Sockel an.
- **Stadtgenerierung, Zielkonzept (Keith, freigegeben 07.12.2026):** Ausführlich mit Pseudocode und Quellen in `docs/konzepte/stadtgenerierung.md` (Quelle: https://claude.ai/artifact/NXBqaXJKqx4BXcBRbqEhW9), Arbeitsauftrag in `docs/specs/stadtgenerierung.md`. Die neun offenen Fragen des Konzepts gelten mit der Freigabe als nach den Empfehlungen entschieden. Der erste Generator ist seit dem 07.12.2026 durch `engine/townkit/src/town/` ersetzt, es gilt die Spec; wie die Stadt aussieht, legt `docs/specs/weltbild.md` fest. Beschlossen ist:
- **Weltbild, acht Entscheidungen (Keith, 10.12.2026):** Städte haben in jedem Biom dieselben vier Wandfarben und zwei Dachfarben, das Biom ändert nur Mischung, Dachform und Straßenbäume. Kulturland reicht 4 bis 10 km um Städte, 1,5 km um Dörfer und 500 m beidseits der Fernstraßen, der Rest (etwa zwei Drittel des Landes) ist Wildnis. Dörfer sind echte Orte, 6 bis 10 je Staat mit 80 bis 600 Einwohnern, gebaut mit dem Bauabschnitt Wirtschaft. Die Ringstraße ist keine Pflicht mehr, Städte ab 15.000 Einwohnern dürfen einen unregelmäßigen Grünzug haben. Die Nacht ist ein tiefes Blau mit warmen Lichtern und bleibt lesbar. Reine Kulisse sind Seilbahn, Stausee, Windräder, Frachtkahn, Seilfähre, Fischkutter, Lawinengalerie und alle Tiere; Tunnel gibt es vorerst nicht. Boden und Flächen bekommen eine eigene Landschaftspalette mit höchstens 12 Tönen, Modelle bleiben bei den 29 Farben. Konzepte bleiben als Verlauf mit Hinweis erhalten, in Specs und Design-Dokument wird gelöscht. Einzelheiten: `docs/specs/weltbild.md`.
  - Der Block ist die Grundeinheit. Erst entsteht ein Netz, das brauchbare Blöcke ergibt, dann umschließen Häuserzeilen jeden Block lückenlos. Parzellen werden nicht mehr einzeln an Straßen gestempelt.
  - Hauptstraßen entstehen als billigste Wege über das Gelände zu den Ortseingängen (Steigung, Kurven, Brücken als Kosten). Nebenstraßen folgen einem Richtungsfeld aus Hauptstraße, Ufer, Höhenlinien, Platz und Ring. Straßen bestehen aus Geraden und Bögen mit Mindestradien.
  - Stadttypen sind Größenklasse (Dorf, Kleinstadt, Stadt) plus Lagemerkmale (Hafen, Hang, Fluss), keine getrennten Generatoren.
  - Zonen ergeben sich aus dem Lagewert (Weg zum Markt, Hauptstraßen und Ufer zählen kürzer) statt aus Kreisringen: Kern mit Reihen- und Eckhäusern, Rand mit Zeilen und kleinen Gärten, Vorstadt mit freistehenden Häusern und Garten.
  - Markt, Plätzchen, Parks und Sonderbauten sind eigene Blöcke mit eigenem Umriss, keine Kreise.
  - Wachstum läuft je Parzelle und Straße über Zustände (geplant, Baustelle, gebaut, Verfall) in der Reihenfolge des Wachstumsrangs. Ist der Plan zu 85 % bebaut, kommt ein Erweiterungsring dazu.
  - Geplante, noch unbebaute Blöcke erscheinen als Felder mit Feldwegen und bilden so den Übergang ins Umland.
  - Der Stadtplan wird mit Generatorversion im Spielstand gespeichert und nicht bei jedem Laden neu berechnet. Ganzzahlen und fester Zufall wie bisher.
- **Stadtgenerierung, Nacharbeit (Keith, 07.12.2026):** Umgesetzt in `engine/townkit/src/town/`, der erste Generator ist ersetzt.
- **Keine Leerstellen in Blöcken (Keith, 07.12.2026):** Ein natürliches Stadtbild hat keine herrenlosen Flächen in geschlossenen Blöcken. Grundstücke wachsen nach hinten bis zur Blockmitte, Reste an der Straße gehen an das Nachbargrundstück, Ecken im Kern bekommen Eckgrundstücke. Ein Test misst die Belegung der Blöcke.
- **Dichte Städte, Stadthäuser (Keith, 07.12.2026):** Ecken von Straßen sind Bögen, die Fahrbahn bleibt dort gleich breit. Grundstücke sind so groß wie nötig, leere Grundstücke liegen nur am Stadtrand. Im Kern stehen auch Stadthäuser ohne Hof. Häuserzeilen entstehen per Code als durchgehende Fassaden, Modelle gibt es nur für Wahrzeichen.
- **Markt und Hofzufahrt (Keith, 07.12.2026):** Hauptstraßen verlassen den Markt rechtwinklig in Verlängerung seiner Seiten, die Marktseiten werden zuerst bebaut. Ein Parkplatz oder eine Garage im Hof hat immer einen Weg zur Straße (Fahrweg neben dem Haus oder Durchfahrt durch die Zeile), sonst gibt es dort keinen Parkplatz. In großen Städten gibt es in der bebauten Fläche keine Brache, Reserve liegt nur am Rand.
- **Stadtbild erst im flachen Plan (Keith, 08.12.2026):** Probleme der Stadtgenerierung werden im flachen 2D-Plan gelöst und abgenommen, erst danach wird die Stadt auf der Weltkugel gezeigt. Natürliches Aussehen ist das wichtigste Kriterium. Der Stadtkern liegt nicht in Kreisringen um den Markt, die Ringstraße ist unregelmäßig.
- **Stadtmuster aus echten Orten (Keith, 08.12.2026):** Der Stadtgenerator richtet sich nach Kennzahlen aus 462 echten Orten (OpenStreetMap, `docs/berichte/stadtmuster-osm.md`) und wird mit denselben Kennzahlen gemessen. Daraus gilt: Straßen sind zwischen Kreuzungen fast gerade, treffen sich als Einmündungen nahe am rechten Winkel, Blöcke sind 70 bis 100 m tief und werden nach außen größer, der Ortsrand folgt den Ausfallstraßen, Brachen gibt es nicht. Der Kern ist geschlossen bebaut, danach folgen Zeilen mit Vorgarten, außen offene Bebauung. Sackgassen gehören dazu (16 bis 20 % der Knoten).
- **Außenbezirke, Parks, Grundstücke (Keith, 08.12.2026):** Außenbezirke sind verästelt mit Stichstraßen und Sackgassen. In größeren Städten liegen mehrere Parks, auch kleine im Kern (ein Park je 2500 Einwohner). Grundstücke sind unterschiedlich breit und tief und nicht immer rechteckig.
- **Häuserfront an beiden Straßenseiten (Keith, 08.12.2026):** Im Kern stehen an beiden Seiten einer Straße Häuser, auch in flachen Blöcken und schmalen Streifen zwischen zwei Straßen. Um Kirche und Rathaus liegt ein grüner Kirchplatz statt leerer Pflasterfläche.
- **Geschlossene Straßenzüge, Nebengebäude (Keith, 08.12.2026):** Städte sind größtenteils geschlossen bebaut, auch mit Mietshäusern in der Zeile; Einfamilienhaus-Siedlungen gibt es nur vereinzelt am Rand. Mietshäuser stehen nur in Häuserzeilen, am Stadtrand stehen Einfamilienhäuser. Das Erdgeschoss eines mehrstöckigen Hauses kann einen Kiosk, Laden oder eine kleine Werkstatt enthalten. Industriegebäude gibt es in klein, mittel und groß; Wohn-, Misch-, Gewerbe- und Industriegebiete liegen wie in europäischen Städten getrennt, kein Wohnhaus steht zwischen zwei Fabriken. Hinten auf Grundstücken stehen Schuppen und ab und zu Hinterhäuser. Umgesetzt ist die erste Stufe der Baugebiete: Werkstätten stehen im Gewerbegebiet an einer Hauptstraße bei der Hälfte bis zwei Dritteln des Stadtradius, dort stehen keine Wohnhäuser, und ein Industrieblock grenzt nie an einen Wohnblock; Betriebe im Erdgeschoss sind eingeschaltet. Zweite Stufe: Werkstatthallen, Lagerhallen in drei Größen, Fabriken und Supermärkte mit Vorplatz für den Parkplatz stehen als per Code gebaute Hallen auf eigens geschnittenen, tiefen Grundstücken im Gewerbe- und Industriegebiet; große Betriebe gibt es erst in größeren Städten. Fabrikhallen und Werkstätten haben keinen Garten, sondern Parkplätze für Kunden und Angestellte (Keith, 08.12.2026). Industriegebiete sehen aus wie echte Gewerbegebiete (Keith, 08.12.2026): Hallengrundstücke sind Rechtecke rechtwinklig zur Straße, Hallen stehen parallel zur Straße; jedes Grundstück hat einen Stabgitterzaun mit Schiebetor oder Schranke, große Werke ein Pförtnerhaus, alle ein Firmenschild an der Zufahrt; die Höfe sind genutzt mit Lkw und Lieferwagen an Rampen und Toren, Aufliegern, Containern, Gitterboxen, Paletten, Presscontainern und Mulden; Fabriken haben Silos, viele Hallen Solardächer und Dachlüfter; vor der Halle liegt ein Grünstreifen mit Baumreihe, unbebaute Reste im Gebiet sind Rasen mit Bäumen. Gewerbestraßen sind breit, mit Wendehammer und Lkw-Parkstreifen. Grundstücke werden wie in Manor Lords geschnitten: Streifen entlang der Straßenfront, Grenzen senkrecht zur Straße bis zur Mittellinie des Blocks, ohne Freiflächen dazwischen. Im Zentrum sind die Häuser höher und die Grundstücke kleiner als am Stadtrand (Keith, 08.12.2026).
  - Außenbezirke sind verästelt: Stichstraßen und Sackgassen statt eines geschlossenen Netzes (Keith, 08.12.2026).
  - Der Rand des Kerns ist unregelmäßig. Blockland ohne Grundstück ist das gemeinsame Innere des Blocks (im Kern gepflasterter Hof, sonst Wiese mit Bäumen), Reserve am Stadtrand sieht aus wie das umliegende Land.
  - Grundstücke und Häuser schmiegen sich an den Straßenverlauf. Ein Grundstück ist ein Viereck entlang der Straße (`outline`), seine Seiten stehen senkrecht zur Straße und fächern in Kurven auf, hinten endet es in der Blockmitte. Blöcke und Straßenzüge werden so natürlich gefüllt, nicht mit lauter Rechtecken.
  - Zu tiefe Blöcke bekommen eine weitere Straße oder Gasse durch ihre Mitte.
  - Es gibt dichte Stadtkerne, in denen Haus an Haus steht, auch in kleinen Orten ab 1200 Einwohnern.
  - Straßennetz und Bebauung passen zusammen: Gebaut ist eine Straße nur, wenn an ihr Häuser stehen oder sie zur Mitte führt, dazu die Hauptstraßen. Der Rest des Plans ist Reserve für das Wachstum. Freistehende Grundstücke nimmt das breiteste passende Gebäude, so füllt sich die Stadt dicht von der Mitte nach außen.
  - Nicht jedes Haus hat einen Garten: Jedes Grundstück hat eine Hofnutzung `yard`, nämlich Garten, Garage, Stellplätze oder gepflasterter Hof. Anteile in `content/worldgen/default.ron` (`yard_permille`).
  - Läden und Werkstätten stehen mit in den Häuserzeilen des Kerns, zuerst an Hauptstraßen und rund um den Markt.
  - Blöcke sind über `city.blocks` abfragbar, Grundstücke tragen `outline`, `block` und `yard`.
- **Stadtbild, Recherche und Vorbilder (07.12.2026):**
  - Straßenwachstum mit lokalen Regeln (Kreuzung teilen, an nahe Knoten anschließen, Einmündung): Parish und Müller, „Procedural Modeling of Cities“, SIGGRAPH 2001.
  - Straßen mit Kostenfunktion aus Steigung und Kurven: Galin u. a., „Authoring Hierarchical Road Networks“, 2011. Straßen als Felder von Hauptrichtungen: Chen u. a., „Interactive Procedural Street Modeling“, 2008.
  - Wachstum über die Zeit: Weber u. a., „Interactive Geometric Simulation of 4D Cities“, 2009; Beneš u. a., „Procedural Modelling of Urban Road Networks“, 2014.
  - Grundstücke entlang der Straßenfront: Vanegas u. a., „Procedural Generation of Parcels in Urban Modeling“, 2012.
  - Stilvorbilder: Town to City (gebogene Häuserzeilen an Ufern, Plätze mit Straßen sternförmig, weicher Stadtrand), Watabous „Medieval Fantasy City Generator“ und Lechners Arbeiten zu agentenbasiertem Stadtwachstum.
  - Später geplant: runde Plätze, Felder und Höfe am Stadtrand (gehört zur prozeduralen Welt), Terrassen am Hang und Wahrzeichen wie Kirche, Rathaus und Bahnhof auf eigenen Grundstücken.
- **Infrastruktur:** Straßen, Schienen, Bahnhöfe, Häfen und Flughäfen sind vorhanden und öffentlich. Spieler können eigene Straßen, Häfen und Flughäfen bauen. Das ist extrem teuer und ein Ziel für das späte Spiel. Eigene Straßen entlasten den Verkehr.
- **Staaten auf der Karte (Keith, 07.12.2026):** Jeder Staat hat Namen, Kürzel aus drei Buchstaben, eine von sechs festen Kennfarben und eine per Code erzeugte Flagge. Im Orbit und auf dem Kontinent zeigt eine Grenzlinie mit weichem Farbsaum den Staat, die Landschaft bleibt sichtbar. Volle Farbflächen gibt es nur im Kartenmodus „Politisch“ und auf der Minimap. Am Boden gibt es keine gemalte Linie, sondern Zollstation, Grenzsteine, Flaggen und die Staatspost in der Kennfarbe, dazu eine kurze Einblendung beim Überqueren. Eine Stadt gehört dem Staat, in dem ihr Anker liegt, mindestens 10 km von der Landgrenze. Grenzen ändern sich im Spiel nie. Jeder Staat ist nach Fahrzeit in Postbezirke seiner Städte geteilt; daraus folgen Postleitzahlen (Kürzel, Bezirk, Viertel) und die Zuordnung des Umlands. Einzelheiten in `docs/konzepte/staaten-und-verkehrsnetze.md`.
- **Politische Minimap und Staatsfarben (Keith, 08.12.2026):** Die Minimap zeigt den Planeten wie eine gedruckte politische Weltkarte, etwas verspielt: jeder Staat als Pastellfläche in seiner Kennfarbe, Meer und staatenloses Land in Papiertönen, dunkle Grenzen, feine Küstenlinie, der Name des Staats auf seinem Land, Seewege gestrichelt. Die Kugel ist nicht beleuchtet, die Nachtseite liegt als leichter Schatten darüber. Die sechs Kennfarben sind Koralle, Himmelblau, Senf, Wiesengrün, Flieder und Rosa; Flieder und Rosa kamen dafür neu in die Palette (28 Farben). Die Zollstation am Grenzübergang ist ein neutrales Meshy-Modell ohne Landesfarbe (`bld_customs_station_a`, 16 × 13 m); Flaggen, Schranken, Grenzsteine und Schilder daneben entstehen per Code.
- **Fernnetz und Grenzen (Keith, 07.12.2026):** Fernstraßen verbinden alle Städte einer Landmasse und laufen an den Städten vorbei, Zufahrten zweigen ab. LKW fahren überall höchstens 70 km/h; die Schnellstraße hat mehr Kapazität, nicht mehr Tempo. Je Staat gibt es eine Bahn-Stammstrecke über die größeren Städte, mindestens einen Seehafen und einen Flughafen an der Hauptstadt. Je Landgrenze gibt es ein bis drei feste Straßenübergänge an Pässen und Brücken und höchstens einen Bahnübergang, sonst führt keine Straße über die Grenze. Fähren, Binnenschiffe und Tunnel gibt es zuerst nicht.
- **Öffentliches Fernnetz (08.12.2026):** Die Welt bringt ein öffentliches Netz mit: Fernstraßen mit Schnellstraßen zwischen den Hauptstädten, je Staat eine Stammstrecke der Bahn mit mindestens drei Bahnhöfen, Seewege zwischen allen Häfen und Flüge zwischen sechs bis zehn Flughäfen. Flughäfen liegen nur bei großen Städten: jede Hauptstadt hat einen, ein Staat mit mindestens drei Städten bekommt höchstens einen zweiten an seiner größten weiteren Stadt, wenn sie weit von der Hauptstadt liegt (Keith, 08.12.2026). Straßen wechseln den Staat nur an ein bis drei festen Übergängen je Landgrenze. Führt eine Straße durch Wildnis von einem Staat in einen anderen, steht am Rand beider Staaten ein Kontrollpunkt, damit kein Weg am Zoll vorbeiführt. Das Netz folgt allein aus dem Startwert und wird nicht gespeichert. Einzelheiten in `docs/specs/weltkugel.md`.
- **Alles findet auf der Weltkugel statt (Keith, 08.12.2026):** Städte, Grundstücke, Straßen und Fahrzeuge liegen sichtbar auf der Kugel und nehmen dort Platz ein. Es gibt einen Raum, den Planeten, und keine getrennten flachen Welten, zwischen denen man umschaltet. Die flache Karte je Stadt bleibt nur als unsichtbares Messblatt für das Rechnen (Bauraster, Wegsuche); gezeichnet wird alles auf der Kugel, mit sichtbarem Land, Fernstraßen und Gleisen zwischen den Städten. Navigiert wird wie in Planetary Annihilation: stufenloser Zoom vom Orbit bis auf die Straße ohne Ladebild, Kugel per Ziehen drehen (näher heißt langsamer), Pol-Sperre, strategische Symbole beim Herauszoomen, Bild-im-Bild-Kamera, Springen zu Meldungen. Einzelheiten und Stufen in `docs/konzepte/alles-auf-der-kugel.md`.
- **Zoll und Zustellung im Ausland (Keith, 07.12.2026):** Verzollt wird einmal je Sendung beim Eintritt in den Zielstaat, automatisch als Wartezeit und Gebühr. Der LKW verzollt am Grenzübergang, Bahn, Schiff und Flugzeug verzollen am Ziel (Bahnhof, Hafen, Flughafen). Durchfahrt durch andere Staaten kostet nur eine kurze Kontrolle. Jede Firma darf jeden Staat durchfahren und an Häfen, Bahnhöfen und Flughäfen umschlagen. Abholen und zustellen darf sie nur mit Vertrauen oder Zulassung im Staat; dann stellt sie selbst zu. Ohne Zulassung übergibt sie ihre Sendungen am Auslandspostamt an Übergang, Hafen, Bahnhof oder Flughafen an die Staatspost oder einen Partner mit Abkommen.
- **Heimatgebiet:** Jeder Spieler startet in einer eigenen Stadt, in der die Einwohner ihm gegenüber eine Start-Markentreue haben.
- **Zeit:** Ein Spieltag dauert rund 12 Minuten bei Normaltempo. Ein Simulationstick entspricht 10 Sekunden Spielzeit, also 8.640 Ticks pro Spieltag; die drei Tempi laufen mit 12, 24 und 36 Ticks pro Sekunde (Wert in balance/time.ron). Es gibt drei Geschwindigkeiten, Tag und Nacht, Wochentage und Saisonspitzen wie Weihnachten.
- **Die Sonne wandert (Keith, 07.12.2026):** Der Planet dreht sich einmal pro Spieltag, und die Sonne läuft sichtbar über ihn hinweg. Ist es in einer Stadt Mittag, ist auf der anderen Seite der Welt Nacht. Jede Stadt lebt nach ihrer Ortszeit, in Zeitzonen zu vollen Stunden nach ihrem Längengrad.
  - **Einwohner, Läden und Behörden** richten sich nach der Ortszeit: Arbeitsbeginn, Einkauf, Öffnungszeiten und Zustellfenster gelten immer lokal. Wochentage auch, also kann irgendwo schon Samstag sein.
  - **Abends und nachts wird sortiert:** Pakete, die tagsüber eingesammelt wurden, laufen abends und nachts durch die Sortierzentren. Linien-LKW, Züge und Flüge fahren über Nacht, und am Morgen stehen die Zustellwagen beladen bereit. Weil die Sonne wandert, sortiert eine Stadt, während anderswo zugestellt wird. Ein Netz über mehrere Zeitzonen kann Sendungen „mit der Nacht“ weiterreichen. Das Flugzeug umrundet den Planeten in etwa einem Spieltag und kann so fast mit der Sonne mitfliegen.
  - **Weltzeit:** Sie ist die Ortszeit am Nullmeridian durch die erste Stadt des Spiels. Danach laufen die Buchhaltung und die Tageswerte: Tageskosten, Gebühren, Statistiken.
  - **Die Uhr im HUD** zeigt groß die Ortszeit des Ortes, den der Spieler gerade ansieht. Sie nennt Stadt und Zeitzone, zum Beispiel „Brunnstadt, UTC+3“, und zeigt ein Sonnen- oder Mondsymbol. Klein darunter steht die Weltzeit, und auf dem Globus ist die Tag-Nacht-Grenze zu sehen.
  - Jahreszeiten mit wandernder Sonnenhöhe gibt es vorerst nicht. Die Sonne steht immer über dem Äquator.
- **Ereignisse:** Wetter beeinflusst Verkehr, See- und Luftfracht. Streiks entstehen aus schlechten Arbeitsbedingungen und nie zufällig.
- **Wetter (07.12.2026):** Das Wetter gehört zur Simulation, weil es Spielwirkung hat. Es wird wie das Gelände aus Startwert, Ort und Spielzeit berechnet und nicht gespeichert: Wind in Beaufort (0 bis 12), Windrichtung in Grad und Niederschlag in vier Stufen (trocken, leicht, mäßig, stark), je Wetterregion von 20 km und mit stündlichem Wechsel, fließend dazwischen. Das Biom legt den üblichen Windbereich und die Regenneigung fest. Dazu ziehen Sturmzellen als Kreise geradlinig über die Würfelseiten (zwei je Seite und Tag, 3 bis 9 km Radius, 20 bis 60 km/h, 6 bis 18 Stunden); im Zentrum herrscht Windstärke 10, zum Rand drei Stufen weniger, und es regnet stark. Ändert sich das Wetter in der Hauptstadt eines Staates spürbar (Windstärke, Niederschlag oder Windrichtung um eine von acht Himmelsrichtungen), meldet die Simulation das. Alle Werte stehen in content/worldgen und content/biomes. Die Wirkung auf Verkehr, Schiffe und Flugzeuge folgt mit diesen Systemen.

## Wirtschaftssimulation

Die Wirtschaft ist ein geschlossener Kreislauf aus Einwohnern, Firmen, Händlern und Behörden, angelehnt an die Pops aus Victoria 3, aber mit einzeln simulierten Einwohnern.

### Einwohner

- Jeder Einwohner hat Wohnung, Arbeitsplatz, Beruf, Schicht (arm, mittel, wohlhabend), Vermögen und Bedürfnisse je nach Wohlstand. Arbeitslose, Kinder und Rentner wohnen ebenfalls konkret, haben aber keinen Arbeitsplatz.
- Jeder Einwohner hat einen Tagesplan aus Ereignissen, zum Beispiel Arbeitsweg, Einkauf, Paket im Shop abgeben. Die Simulation springt von Ereignis zu Ereignis. Laufwege und Figuren werden nur für sichtbare Einwohner berechnet. Einwohner sind auf ihren Wegen in der Welt sichtbar: Arme gehen zu Fuß, mit steigendem Wohlstand fahren sie Bus und schließlich eigenes Auto. Autos und Busse belasten die Straßen und tragen zum Stau bei.
- Einwohner ziehen zu, ziehen weg und wechseln den Job. Altern, Familien und Tod gibt es nicht.
- **Jedes Auto gehört einem Einwohner (Keith, 08.12.2026):** Autos sind keine Dekoration. Wer ein Auto besitzt, fährt damit zur Arbeit, zum Einkaufen und wieder nach Hause. Das Auto steht immer dort, wo sein Besitzer gerade ist: nachts im Hof oder auf dem Stellplatz an seinem Haus, tagsüber am Arbeitsplatz oder am Laden, dazwischen fährt es mit ihm über die Straßen. Ein leerer Hof heißt, dass der Besitzer unterwegs ist. Wie viele Einwohner ein Auto haben, hängt am Wohlstand (`car_owner_permille` in `balance/citizens.ron`). Wer keines hat, geht zu Fuß oder fährt Bus. Stellplätze im Hof gibt es nur mit Zufahrt von der Straße (Stadtgenerierung). Hat das Ziel keinen freien Stellplatz, parkt das Auto am Straßenrand davor. Die Ansicht zeichnet nur Autos, die die Simulation meldet (`city.cars`), keine zufälligen.
- **Fahrzeuge fahren auf der Straße, rechts und nie durcheinander (Keith, 08.12.2026):** Straßen haben Spuren mit Wegpunkten, auf denen Fahrzeuge fahren, und eine Wegberechnung nach Fahrzeit. Gefahren wird rechts, auf einer Spur in der Mitte der rechten Fahrbahnhälfte, durch Kreuzungen in Kurven und in Sackgassen durch den Wendekreis. Jede Spur ist in Zellen von mindestens einer Wagenlänge plus Abstand geteilt, und jede Zelle und jede Kreuzung hält zu jeder Zeit höchstens ein Fahrzeug. So halten Fahrzeuge Abstand, stauen sich, wenn vorne kein Platz ist, und fahren nie durch ein anderes. Wer losfährt, bekommt seine ganze Fahrt mit Zeitfenstern geplant; daraus folgt die Ankunftszeit. Selbstprüfungen melden jedes Fahrzeug neben der Fahrbahn oder zu dicht am Vordermann. Einzelheiten: `docs/specs/strassenverkehr.md`.
- **Parken auf Stellplätzen (Keith, 08.12.2026):** Parkende Autos stehen nie auf der Fahrbahn, sondern im Parkstreifen neben ihr (alle 6 m ein Stellplatz), auf den Parkplätzen im Hof eines Grundstücks oder in der Garage des eigenen Hauses. Hauptstraßen ab 150 m haben in der Mitte eine Busbucht, frei für Busse. Wohnwege haben keinen Parkstreifen. Fahrer gehen von der Tür zum Stellplatz und steigen dort ein und aus. Einzelheiten: `docs/specs/parken.md`.
- **Fußgänger auf dem Gehweg, Zebrastreifen und Ampeln (Keith, 08.12.2026):** Einwohner zu Fuß gehen auf dem Bürgersteig, queren Straßen nur an den Querungen der Kreuzungen (Zebrastreifen, auf Wohnwegen ohne Markierung) und warten an Ampeln. Ampeln stehen an Kreuzungen mit Hauptstraße und geben jedem Arm nacheinander Grün, danach allen Fußgängern. Ohne Ampel quert man in einer Lücke, und Autos warten, solange jemand quert. Jeder Weg ist ein Plan aus Abschnitten (aus der Tür, gehen, warten, queren, zum Auto, einsteigen, fahren, aussteigen, hinein), den die Darstellung nur abspielt. Einzelheiten: `docs/specs/fussgaenger.md`.
- **Straßenzeit (Keith, 08.12.2026, Weg 1):** Bewegungen in der Stadt laufen langsamer als die Uhr, damit Autos und Fußgänger bei Normaltempo glaubwürdig wirken (zunächst Faktor 30: sichtbar vierfache Echtgeschwindigkeit; bei 60 reichte die Straßenkapazität im Berufsverkehr nicht). Wege kosten dafür mehr Spielzeit; Einwohner brechen entsprechend früher auf. Der Faktor ist ein Balancing-Wert (`street_slowdown`).
- Arme kaufen Grundbedarf im Laden. Mit steigendem Wohlstand bestellen sie mehr und andere Waren. Daraus entstehen Pakete und Retouren.
- Jeder Einwohner hat einen Treuewert pro Paketdienst und wählt pro Sendung nach Preis, Ruf, Treue und Nähe des Abholpunkts zu seinen Wegen.
- Haushalte und Firmen sind einzeln einsehbar: was bestellt wurde, bei wem und warum.

### Firmen, Händler, Behörden

- Firmen haben eine Branche, brauchen Vorprodukte, produzieren Waren und stellen Einwohner ein. Fehlen Vorprodukte, sinkt die Produktion und es wird entlassen.
- Händler führen Lagerbestand und bestellen bei Großhandel und Herstellern nach. Importware kommt als Pakete über Hafen oder Flughafen, unterwegs gebündelt im Container.
- Behörden, Banken und Firmen erzeugen Briefe aus Ereignissen: Rechnungen, Bescheide, Wahlunterlagen, Mahnungen.
- Firmen vergeben Versandverträge mit Mengen, Laufzeitzielen und Vertragsstrafen. Behörden schreiben öffentlich aus.
- Warenpreise sind vorerst fest. Mengen schwanken mit Nachfrage und Produktion.

### Warenfluss bis zum Kunden

Jede Ware durchläuft eine Kette, und jede Stufe ist eine echte Lieferung, die ein Paketdienst übernimmt:

1. Importware und Vorprodukte gelangen als Pakete zu Herstellern und Großhändlern. Rohstoffe selbst reisen nicht, sie bestimmen nur, wo die Hersteller sitzen.
2. Zulieferer schicken Vorprodukte an Hersteller und Manufakturen.
3. Hersteller und Manufakturen beliefern die Lager von Onlinehändlern und Läden.
4. Händler verschicken an Haushalte und Firmen.
5. Retouren laufen zurück zum Händler.

- Lieferungen zwischen Firmen sind größere Mengen. Sie bestehen immer aus Paketen der fünf Stufen, die der Paketdienst für den Transport auf Paletten, in Rollbehältern oder Containern bündelt, und werden meist über Verträge vergeben.
- Ein Händler kann nur verkaufen, was im Lager liegt. Kommt der Nachschub zu spät, ist die Ware ausverkauft, Haushalte bestellen woanders oder gar nicht, und das Paketaufkommen sinkt.
- Wer die Belieferung der Händler gut macht, erhöht damit die Zahl der Pakete, die er später an Haushalte zustellen kann.
- Entscheidungen zur Sendungskette (Keith, 10.12.2026, alle 126 Rückfragen wie empfohlen; Wortlaut in `docs/specs/sendungskette-abnahme/rueckfragen.md`): Eine Firma ist pleite, wenn ihr Konto 7 Tage in Folge negativ ist, das gilt für alle gleich; danach stellt die Staatspost noch 3 Tage zu, der Rest geht an die Absender zurück, und Standorte, Fahrzeuge und Mietverträge werden versteigert. Ohne Abkommen zählt nur die Staatspost als fremder Zustellweg. Jede Firma wählt je Verbindung den schnellsten oder den billigsten Weg. Express wird zuerst verladen und darf fliegen. Container sind überall 20 Fuß lang. Gebaut wird als Entwurf, bezahlt beim Bestätigen. Behälter kommen mit dem gebauten Stellplatz. In jeder Stadt gibt es kaufbare Baulücken an belebten Straßen.
- Die Staatspost ist eine Firma wie jede andere (Keith, 10.12.2026): gleiche Bausteine, gleiche Kosten. Sie bedient zu Beginn jeden Ort ihres Staats, aber mit dünnem Fahrplan und zu hohen Preisen. Die ganze Kette vom Absender bis zur Haustür beschreibt `docs/specs/sendungskette.md`.

### Exklusivverträge

- Ein Paketdienst kann mit einem Unternehmen einen Exklusivvertrag schließen. Dann läuft dessen gesamter Versand und Empfang über ihn. Der Kunde verlangt dafür einen Rabatt: Der Paketdienst tauscht Marge gegen sichere Menge. Bei guter Auslastung bleibt der Vertrag trotzdem lohnend.
- Beliefert er das Unternehmen nicht in der vereinbarten Zeit, sinken das Vertrauen des Staates und das Vertrauen dieses Kunden. Der Kunde arbeitet dann für lange Zeit nicht mehr mit diesem Paketdienst zusammen.
- Solange der Vertragspartner nicht liefert, darf der Kunde wieder über andere Paketdienste verschicken und empfangen.

### Warengruppen

| Warengruppe | Versender | Empfänger | Besonderheit |
| --- | --- | --- | --- |
| Dokumente und Briefe | Behörden, Banken, Firmen | alle | oft fristgebunden |
| Kleidung und Bücher | Onlinehändler | Haushalte | robust, viele Retouren |
| Elektronik | Händler, Importeure | Haushalte, Firmen | Wertsendung |
| Glas, Keramik, Möbelteile | Manufakturen, Händler | Haushalte | zerbrechlich |
| Lebensmittel und Medikamente | Erzeuger, Apotheken, Labore | Haushalte, Praxen | gekühlt, kurze Frist |
| Ersatzteile und Vorprodukte | Zulieferer | Fabriken, Werkstätten | schwer, zeitkritisch |
| Importware | Übersee | Großhandel | viele Pakete L und XL |

### Kreislauf

1. Zuverlässige und günstige Logistik senkt Kosten und Wartezeiten für Firmen und Händler.
2. Firmen produzieren und verkaufen mehr und stellen Einwohner ein.
3. Löhne steigen, Einwohner steigen in höhere Schichten auf und bestellen mehr.
4. Die Stadt wächst, neue Firmen siedeln sich an, das Sendungsaufkommen steigt.

Der Kreislauf läuft auch rückwärts. Die Staatspost hält die Welt zu Beginn mit ihrem dünnen Fahrplan auf niedrigem Niveau am Laufen.

## Sendungen und Leistungen

Es gibt eine Briefgröße und fünf Paketstufen, in denen Größe und Höchstgewicht zusammengefasst sind. Die Werte sind Startwerte für das Balancing.

| Stufe | Beispiel | Höchstgewicht | Maße B × H × T |
| --- | --- | --- | --- |
| Brief | Dokument | 0,5 kg | flach, 0,25 × 0,125 m |
| XS | Buch | 1 kg | 0,25 × 0,125 × 0,25 m |
| S | Schuhkarton | 3 kg | 0,25 × 0,25 × 0,25 m |
| M | Kleidungspaket | 8 kg | 0,5 × 0,25 × 0,25 m |
| L | Monitor | 20 kg | 0,5 × 0,25 × 0,5 m |
| XL | Möbelteil | 31 kg | 0,5 × 0,5 × 0,5 m |

Die Maße folgen dem Prinzip der DIN-A-Blätter (Entscheidung Keith, 07.12.2026): Zwei Pakete einer Stufe ergeben genau die nächste Stufe. Alle Maße liegen auf einem 0,125-m-Raster und füllen das 0,5-m-Innenraster der Fahrzeuge lückenlos. Alle Pakete sind stapelbar. Sie teilen sich Pappe und Klebeband, und jede größere Stufe bekommt ein Detail dazu: XS Klebestreifen, S Etikett, M Klebekreuz und Grifflöcher, L Eckschutz, XL Spanngurte.

Es gibt keine weiteren Sendungsarten (Keith, 07.12.2026): kein Sperrgut, kein Schüttgut, keine Flüssigkeiten und keine Container als Sendung. Container, Paletten und Rollbehälter sind nur Hilfsmittel des Paketdienstes, um Pakete gebündelt effizienter zu transportieren. Kein Kunde verschickt oder empfängt einen Container.

### Zusatzleistungen

| Zusatzleistung | Gilt für | Wirkung | Bei Versagen |
| --- | --- | --- | --- |
| Express | Brief und Paket | Aufpreis, garantierte Laufzeit | Geldstrafe bei deutlicher Verspätung |
| Zerbrechlich | Paket | Aufpreis, schonende Behandlung nötig | Erstattung und Rufverlust bei Schaden |
| Gekühlt | Paket | Aufpreis, Kühlkette nötig | Erstattung und Rufverlust bei Verderb |
| Wertsendung | Paket | Aufpreis, versichert, gesicherte Bereiche | Warenwert plus deutliche, nicht ruinöse Strafe bei Verlust |

Standardsendungen ohne Express kosten bei Verspätung kein Geld, senken aber das Kundenvertrauen.

### Leistungen des Spielers

- Annahme in Filiale, Paketshop und Packstation sowie Abholung bei Firmen und Haushalten.
- Zustellung an die Haustür. Ist der Empfänger nicht zu Hause, wird das Paket vor die Tür gelegt (Keith, 10.12.2026); einen zweiten Versuch gibt es nicht. Dort kann es ein vorbeikommender Einwohner stehlen. Wertsendungen gehen stattdessen zur nächsten Annahmestelle.
- Hausbriefkästen nehmen nur Briefe, nie Pakete (Keith, 07.12.2026). Briefe gehen ohne Anwesenheit des Empfängers in den Briefkasten; Pakete jeder Stufe gehen an die Tür oder an einen Abholpunkt.
- Retouren vom Haushalt zurück zum Händler.
- Fernverkehr: Sendungen werden gebündelt (Rollbehälter, Paletten, Container) und per LKW, Bahn, Schiff oder Flugzeug transportiert. Der Spieler entscheidet je Strecke und Dringlichkeit über das Verkehrsmittel.
- Der Ort jeder Sendung ist im Spiel immer sichtbar. Sendungsverfolgung ist keine eigene Leistung.

- Sendungen an Orte, die der Spieler nicht selbst bedient, übergibt er über ein Abkommen an die dortige Staatspost oder ein anderes Unternehmen. Das Abkommen legt eine Gebühr pro Sendung fest. Abkommen mit der Staatspost sind teuer und langsam und lohnen sich kaum. Abkommen mit anderen Unternehmen sind deutlich günstiger, was früh im Spiel die Zusammenarbeit zwischen Spielern fördert. Für kleinere Unternehmen ist es wirtschaftlich sinnvoll, die letzte Meile an einen Konkurrenten auszulagern, bis das eigene Liefernetz groß genug ist. Abkommen lassen sich mit Frist kündigen. Liefert ein Partner schlecht, zahlt er Vertragsstrafe.

### Verlust und Schaden

Sendungen gehen durch Fehlsortierung in schlecht gebauten Anlagen, Diebstahl durch unzufriedenes Personal und Einbrüche in ungesicherte Fahrzeuge oder Packstationen verloren.

Später möglich: Lagerhaltung und Versand im Auftrag von Händlern. Nicht vorgesehen: Werbepost, Zeitungen, Wunschtag und Ablageort, Nachnahme, Postfach, Nachsendung, klimaneutraler Versand.

## Betrieb

Die Kernkette ist Annahme, Abholung, Sortierung, Fernverkehr und Zustellung. Jede Stufe hat einen eigenen Engpass, den der Spieler ausbaut.

### Abholpunkte

- Drei Wege zu einer Annahmestelle, für jede Firma gleich (Keith, 10.12.2026): einen Postschalter in einem Kiosk oder Laden mieten (der Betreiber erhält Provision und gibt die Öffnungszeiten vor), einen leerstehenden Laden mieten und als Postshop einrichten, oder ein Grundstück kaufen und frei bauen.
- **Packstation:** Der Spieler pachtet eine kleine Fläche, etwa an einem Supermarkt, oder kauft Grund. Sie läuft rund um die Uhr und hat begrenzte Fächer.
- **Briefkästen** stehen an der Straße und nehmen Briefe zum Verschicken an.
- Gute Standorte sind knapp und können von der Konkurrenz belegt werden.

### Sortierzentren

- Auf eigenen Grundstücken baut der Spieler frei im Raster: Straßenelemente, Gebäude, Ladezonen und Förderbänder.
- Förderbänder funktionieren wie in Factorio und laufen über mehrere Ebenen, mit Weichen, Sortierern, Puffern und Aufzügen.
- Zerbrechliches verträgt keine schnellen Bänder, Rutschen oder hohen Stapel. Gekühltes braucht Kühlzonen. Wertsendungen brauchen gesicherte Bereiche.
- Betrieb erzeugt Lärm, der das Umfeld belastet.

**Anlagen im Paketzentrum (Keith, 07.12.2026, nach Bildern aus großen Paketzentren):** Der Weg eines Pakets durch das Zentrum besteht aus wenigen, gut sichtbaren Anlagen, die der Spieler im Raster frei verbindet.

- **Entladen:** LKW, Wechselbrücke oder Container docken an einem Tor an. Ein Teleskopband fährt in den Laderaum, und Personal legt die Pakete von Hand auf. Der Durchsatz hängt am Personal. Der Container ist dabei nur Behälter (siehe Grundsätze).
- **Scanner:** Er liest das Ziel vom Etikett. Es gibt ihn in Güteklassen, vom einfachen Etikettenscanner bis zum Lesetunnel, der alle Seiten liest. Diese Lesescanner sind andere Geräte als die Durchleuchtungsscanner gegen Schmuggel.
- **Fehlerquote mit Ursache:** Kein Scanner erkennt jedes Paket. Die Quote hängt vom Scanner und vom Etikett ab: Gedruckte Etiketten von Firmen liest er fast immer, handschriftliche von Haushalten deutlich seltener, beschädigte oder verdeckte am schlechtesten. Beschädigte Etiketten entstehen aus grober Behandlung im Zentrum oder unterwegs. Welches Paket scheitert, folgt deterministisch aus Paket und Quote.
- **Weiche:** Eine Gabelung im Band schickt jedes Paket nach dem Scan in die richtige Richtung. Nicht erkannte Pakete leitet sie auf ein eigenes Band zur Nachkontrolle.
- **Nachkontrolle:** An einem Arbeitsplatz liest Personal das Ziel von Hand und legt das Paket zurück aufs Band. Der Platz hat Personal, Durchsatz je Person und Kosten. Ist er zu klein oder fehlt er, stauen sich nicht erkannte Pakete, verpassen ihren Linien-LKW und kommen zu spät. Billige Scanner sparen also Geld bei der Anlage und kosten es beim Personal.
- **Hochband mit Zielrutschen:** Ein erhöhtes Band wirft jedes Paket in die Rutsche seines Ziels, etwa eines Zustellbezirks oder eines Linien-LKW. Unten sammeln Rollbehälter oder Ladebänder die Pakete. Zerbrechliches gehört nicht auf Rutschen.
- **Wendelförderer:** Er verbindet Ebenen auf wenig Fläche.
- **Brieflinie:** Briefkisten werden an einer Brieflinie geleert. Ein Briefsortierer liest wie ein Scanner, mit niedrigeren Fehlerquoten, und legt jeden Brief in das Fach seines Ziels; nicht gelesene Briefe gehen an einen Handsortierplatz. Volle Briefkisten fahren im Rollbehälter ihres Ziels mit (Spur E, 10.12.2026).
- **Abweisband:** Vor der Nachkontrolle sammelt ein Band die nicht gelesenen Pakete; sie halten die gelesenen nie auf. Ein Engpass an der Nachkontrolle verspätet also nur die nicht gelesenen Pakete (Spur E, 10.12.2026).
- Werte und Kosten stehen je Anlage in `content/grid_parts/`.

### Schmuggelware

- Unter den Sendungen sind gelegentlich illegale Pakete mit Schmuggelware. Sie stammen von Schmugglern, die als Akteure in der Welt existieren, und entstehen nicht zufällig.
- Scanner in den Sortierzentren decken sie auf. Es gibt sie in mehreren Güteklassen zu kaufen. Bessere Scanner finden mehr, kosten mehr und bremsen das Band weniger.
- Ein entdecktes Paket wird den Behörden übergeben und bringt Vertrauen.
- Wird ein Schmuggelpaket nicht rechtzeitig entdeckt und fällt erst beim Zoll oder im Zielstaat auf, sinkt das Vertrauen des Spielers in den anderen Staaten.
- Der Spieler wägt ab: Jede Sendung zu scannen kostet Durchsatz, Stichproben sparen Zeit und bergen Risiko.

Schmuggel spielt erst eine Rolle, sobald ein Unternehmen international tätig ist. Der Spieler kann Schmuggelware nicht absichtlich befördern, um daran zu verdienen. Unentdeckter Schmuggel wird immer bestraft.

### Fahrzeuge

- Start mit einem Postwagen, später Transporter, LKW, Kühlfahrzeuge, Züge mit Waggons, Schiffe und Flugzeuge.
- Der Innenraum wird in einem Raster-Editor ausgebaut: Regale, Paletten, Sortierhilfen, Kühlfächer, gepolsterte und gesicherte Fächer.
- Der Ausbau bestimmt Kapazität und Zugriffszeit pro Stopp. Ein gut sortierter Wagen schafft mehr Stopps pro Schicht.
- Fahrzeuge brauchen Kraftstoff oder Strom und Wartung und können Pannen haben. Unfälle gibt es nicht (Einzelheiten unten).
- Stark befahrene Straßen stauen sich.

Fahrzeuge sind dauerhafte Objekte der Welt. Sie werden neu gekauft, geleast oder gebraucht erworben, altern, wechseln über den Gebrauchtmarkt den Besitzer (auch aus Insolvenzen) und werden am Ende verschrottet. Kein Fahrzeug verschwindet einfach.

**Tanken, Laden und Wartung (Keith, 07.12.2026):** Jedes Fahrzeug hat einen Tank oder Akku mit Reichweite und muss in festen Abständen in die Werkstatt. Dafür gibt es drei Wege, die der Spieler mischen kann:

- **Öffentlich:** Tankstellen, Ladesäulen und Werkstätten in den Städten. Sofort verfügbar, aber teuer (Aufschlag auf Kraftstoff und deutlich auf die Wartung), und jeder Halt kostet einen Umweg und Zeit. Werkstätten brauchen länger als eine eigene.
- **Im Sortierzentrum:** Zapfsäule, Ladepunkte und Werkstattplätze werden im Raster des Sortierzentrums gebaut. Getankt wird beim Beladen zum Großhandelspreis, gewartet über Nacht oder in wenigen Stunden.
- **Eigener Fuhrparkhof:** ein eigenes Grundstück mit denselben Anlagen, Stellplätzen und mehr Platz, auch näher an den Zustellbezirken. Lohnt sich ab einer größeren Flotte.

Kein Micromanagement: Eine Automatik plant Tanken und Wartung. Vor jeder Tour prüft sie die Reichweite samt Reserve und tankt am Stützpunkt oder legt einen Halt an der günstigsten Tankstelle mit dem kleinsten Umweg ein. Liegenbleiben mit leerem Tank gibt es deshalb nicht. Fällige Wartung legt sie in die Nacht oder in eine Lücke im Tourenplan und weicht auf die öffentliche Werkstatt aus, wenn die eigene voll ist. Der Spieler stellt je Standort oder Firma nur wenige Regler ein:

- **Tankschwelle:** ab welchem Füllstand getankt wird.
- **Wartungsintervall:** in Prozent der Herstellerangabe, von 50 % (sicher, teuer) bis 200 % (billig, mehr Pannen).
- **Ersatzfahrzeuge:** wie viele Fahrzeuge der Standort für Pannen zurückhält.
- **Öffentliche Anlagen erlaubt:** ja oder nein.

Pannen haben eine Ursache: Ihr Risiko je Kilometer steigt mit überzogener Wartung und mit dem Fahrzeugalter. Bei einer Panne wartet das Fahrzeug auf den Abschleppwagen und fällt für die Reparatur aus. Ein Ersatzfahrzeug übernimmt die Ladung, sonst kommen die Sendungen zu spät. Abschleppen und Reparatur kosten mehr als eine Wartung. Ein altes Fahrzeug wird so immer teurer im Unterhalt und wird irgendwann besser verkauft oder verschrottet. Alle Werte stehen in `balance/fleet.ron`, die Werte je Fahrzeug in `content/vehicles/` und die Anlagen in `content/grid_parts/fleet.ron`.

### Routen

- Der Spieler legt für jeden Wagen fest, welche Häuser und Abholpunkte er in welcher Reihenfolge anfährt.
- Später stellt er Disponenten ein, die Zustellgebiete automatisch planen. Die Qualität hängt von deren Erfahrung ab.
- Zustellzeiten zählen, weil Einwohner tagsüber bei der Arbeit sind.

Zustelltour, wie sie die Simulation fährt (Spur C, 10.12.2026):

- Zum Schluss am Morgen (`tour_cutoff_minute` in `balance/delivery.ron`, Ortszeit) teilt jeder Zustellstandort die Anschriften der Sendungen in seinem Lager in einen Bezirk je Fahrzeug mit Fahrer, ordnet die Stopps nach dem nächsten Nachbarn und belädt den Laderaum im 125-mm-Raster, letzter Stopp zuerst. Was nicht passt, bleibt im Lager.
- Briefe und Pakete fahren in derselben Tour, Briefe in Briefkisten. Ein Stopp je Anschrift.
- An der Tür: Brief ohne Klingeln in den Hausbriefkasten; Paket an den Empfänger, wenn er zur Ankunft zu Hause ist, sonst vor die Tür; Wertsendung nie vor die Tür, sie wartet im Lager auf Abholung; Betriebe nehmen an der Rampe in der Betriebszeit an. Kein zweiter Zustellversuch.
- Ein Paket vor der Tür nimmt der Empfänger hinein, sobald er heimkommt. Regen schadet nach der Liegezeit (`rain` in `balance/delivery.ron`); dafür zahlt der Dienst eine Teilerstattung.
- Der Fahrer kehrt vor Schichtende um; ausgefallene Stopps kommen zurück ins Lager und fahren am nächsten Tag.
- Jede Zustellung ändert die Treue von Empfänger und Absender nach Laufzeit gegen Erwartung und Art der Zustellung; der Ruf eines Dienstes in einem Staat ist die mittlere Treue dort.
- Die Arbeit am Stopp zählt mit eigenem Faktor `stop_slowdown` (10) aus `balance/delivery.ron`, die Fahrt zwischen den Stopps mit `street_slowdown` aus `balance/traffic.ron`. Ein Stopp mit Übergabe dauert so etwa 10 Spielminuten, ein Fahrer schafft rund 32 Stopps in 7 Stunden (Keith, 10.12.2026, Rückfrage 29: vorerst der Vorschlag mit eigenem Tourfaktor).

### Fernverkehr

- Zwischen Sortierzentren fahren Linien-LKW. Zwischen Kontinenten gehen Sendungen gebündelt in Containern per Schiff (günstig, langsam) oder Flugzeug (teuer, schnell). Der Container ist dabei nur Behälter für Pakete und Briefe des Spielers.
- Anfangs bucht der Spieler Platz bei öffentlichen Häfen und Flughäfen. Eigene Anlagen sind möglich, aber extrem teuer.
- **Tempo und Planetengröße (Keith, 07.12.2026, Variante A):** Ein Flugzeug umrundet den Planeten in etwa einem Spieltag und ist das schnellste Verkehrsmittel. Dafür hat der Planet 350 km Radius (rund 2.200 km Umfang), und Flugzeuge fliegen stilisiert 100 km/h: Eine Umrundung dauert etwa 22 Spielstunden, bei Normaltempo rund 11 Minuten. Alle anderen Fahrzeuge sind langsamer: Zug 80 km/h, LKW und Postwagen 70 km/h, Schiffe 20 bis 30 km/h. Die Datenprüfung lehnt jedes Fahrzeug ab, das so schnell ist wie das langsamste Flugzeug oder schneller.
- **Luftfracht und Drehkreuze (Keith, 07.12.2026):** Am Flughafen werden Pakete in Luftfrachtcontainer (ULD) geladen, die in den Frachtraum passen. Wie Seecontainer, Paletten und Rollbehälter sind ULDs nur ein Hilfsmittel, um Pakete gebündelt zu transportieren, kein Kundengut. Im ersten Fernverkehr dürfen Pakete auch lose oder in Rollbehältern geladen werden; ULDs kommen in einer späteren Ausbaustufe.
- Später können Flughäfen als Drehkreuze arbeiten: Flüge aus vielen Städten landen dort, die Pakete werden umgeladen und fliegen gebündelt weiter. Ein Drehkreuz spart Direktflüge zwischen allen Städten, kostet aber Umschlagzeit und braucht genug Durchsatz am Umschlagplatz. Der Umschlag läuft über das Frachtterminal am Flughafen mit denselben Anlagen wie im Sortierzentrum.
- **Schiffe tragen, was man sieht (Keith, 07.12.2026):** Schiffe sind stilisiert und deutlich kürzer als echte, die Container darauf behalten ihre echte Größe. Ein Schiff transportiert genau die sichtbare Menge: das Containerschiff 16 Container (2 lang, 4 breit, 2 hoch), der Feeder 8. Die Seefracht-Ökonomie und das Balancing rechnen mit diesen Kapazitäten, nicht mit realen Schiffsgrößen. Die Werte stehen in content/vehicles (`containers`); die Stadtansicht stellt genau diesen Block aufs Deck. Bis der Seeverkehr kommt, sind die Schiffe nicht kaufbar.
- **Öffentliche Fahrten (Spur H, 10.12.2026, nach den Vorschlägen der Abnahme):** Reederei, Bahn und Fluglinie bedienen jede See-, Bahn- und Luftkante des Fernnetzes zwischen zwei Städten des Spiels nach festem Fahrplan aus `balance/shipping.ron`, auch halb leer. Die Fahrzeit ist die Zeit der Kante; jede Fahrt ist ein eigenes Schiff, ein eigener Zug oder ein eigenes Flugzeug, eine Verspätung verschiebt also keine spätere Abfahrt. Stellplätze werden je Fahrt gebucht und bei Buchung bezahlt; der Preis ist ein Sockel plus ein Betrag je angefangene 100 km. Bleiben gebuchte Plätze beim Schluss leer, wandern sie einmal auf die nächste Fahrt derselben Verbindung mit freiem Platz; bleiben sie dort wieder leer, verfallen sie. Stellplatz und öffentliche Abfertigung zahlt die Firma an die Staatskasse des Staates der Anlage; so fließt das Geld über den Staatshaushalt zurück. Die öffentliche Abfertigung kostet je Behälter beim Abgang und bei der Ankunft, mit Wartezeit am Tor und Kränen, die die Firmen reihum bedienen.
- **Sturm (Spur H, 10.12.2026):** Ab `ship_slow_bft` fährt ein Schiff langsamer, ab `crane_stop_bft` beginnt kein Kran einen Hub und kein Schiff läuft aus. Das Wetter eines Schiffs wird in der ersten Hälfte der Fahrt vor dem Abfahrtshafen gelesen, in der zweiten vor dem Zielhafen.
- **Zoll je Behälter (Spur H, 10.12.2026):** Ein Behälter wird beim Eintritt in den Zielstaat als Ganzes vorgeführt: Seine Sendungen warten in der geteilten Schlange der Zollstelle, danach folgt einmal die Abfertigungszeit, dann sind alle zugleich frei. Der Träger zahlt die Summe der Gebühren an die Staatskasse; durchreisende Sendungen bekommen nur die kurze Kontrolle.

### Bahn

- Städte auf demselben Kontinent sind durch ein Schienennetz mit Bahnhöfen verbunden. Züge liegen zwischen LKW und Schiff: große Mengen, mittlere Geschwindigkeit, niedrige Kosten pro Sendung, aber gebunden an Fahrplan und Bahnhof.
- Der Spieler kauft Waggons und hängt sie zunächst an öffentliche Züge mit festem Fahrplan. Später kann er für viel Geld eigene Lokomotiven kaufen und Fahrpläne selbst festlegen. Jeder Waggon lässt sich im Raster-Editor einzeln ausbauen, wie ein Fahrzeug-Innenraum.
- **Bahnpost:** In Sortierwaggons sortiert Personal die Post während der Fahrt vor. Die Sendungen kommen nach Zustellbezirken geordnet an und sparen Zeit im Sortierzentrum am Ziel.
- Am Bahnhof braucht der Spieler eine Ladezone oder ein Sortierzentrum mit Gleisanschluss.
- Eigene Strecken und Bahnhöfe sind möglich, aber wie Häfen und Flughäfen extrem teuer.

### Frachtterminals (Keith, 07.12.2026)

- In öffentlichen Häfen, Flughäfen und Bahnhöfen kann der Spieler ein Frachtterminal kaufen. Dort werden ausschließlich seine eigenen Sendungen umgeschlagen.
- Ein gekauftes Terminal ist eine Fläche an der Anlage (Keith, 07.12.2026). Auf ihr platziert der Spieler Ausrüstung wie Ladekräne, Ladeflächen und Förderbänder selbst auf einem Raster von 8 × 8 m je Platz, im selben Raster-Editor wie Sortierzentren und Fahrzeuge. Die Fläche hat eine feste Größe in Plätzen; die gesetzte Ausrüstung bestimmt den Durchsatz des Terminals. Gleise, Kaimauer und Landebahnen gehören zur Anlage selbst.
- Ohne eigenes Terminal läuft der Umschlag über die öffentliche Abfertigung der Anlage. Sie wird mit allen anderen Firmen geteilt, ist langsamer und hat Wartezeiten, wenn viele Firmen gleichzeitig umschlagen.
- Wer einen eigenen Hafen, Flughafen oder Bahnhof baut, braucht dort kein gekauftes Terminal: Die ganze Anlage gehört ihm, und er belegt ihr Raster frei mit Ausrüstung.
- Datenmodell (vorgesehen, gebaut mit dem Fernverkehr): Verkehrsanlage (Art: Hafen, Flughafen, Bahnhof; Besitz: öffentlich oder Firma) mit öffentlicher Abfertigung und Terminal-Stellplätzen; Terminal (Firma, Anlage, Fläche in Plätzen zu 8 × 8 m); gesetzte Ausrüstung (Typ aus `content/` mit Größe in Plätzen und Durchsatz je Stunde, Position und Drehung auf dem Raster). Kauf und Ausrüstung laufen über Kommandos.

## Unternehmen

### Vertrauen der Staatspost

- Zu Beginn darf der Spieler nur in seiner Heimatstadt arbeiten und fährt Aufträge der Staatspost, etwa Zubringerfahrten vom Hafen oder Flughafen in die Stadt.
- Erfüllte Aufträge bringen Vertrauen, verpatzte kosten es.
- Vertrauensstufen schalten nacheinander frei: eigene Kunden, Nachbarstädte, Fernverkehr im Staat, Auslandsgeschäft. In jedem weiteren Staat beginnt das Vertrauen neu.

### Personal

- Fahrer, Sortierer, Filialkräfte und Disponenten sind Einwohner der Welt und werden auf dem Arbeitsmarkt der Stadt angeworben.
- Sie werden mit der Zeit besser.
- Die Konkurrenz kann sie mit höheren Löhnen und besseren Arbeitsbedingungen abwerben. Schlechte Bedingungen führen zu Kündigungen und Streiks.

**Schichten ohne Kleinarbeit:** Der Spieler legt pro Standort nur die Betriebszeiten fest (zum Beispiel 6 bis 22 Uhr) und wählt Lohnniveau und Arbeitsbedingungen. Das Spiel berechnet daraus den Personalbedarf, verteilt die Leute selbst auf Schichten und zeigt pro Standort eine Ampel für Unter- oder Überbesetzung. Auf Wunsch stellt es innerhalb eines Budgets automatisch ein. Einzelne Personen plant der Spieler nie. Nachtbetrieb kostet Zuschlag und erzeugt Lärm.

**Arbeitsbedingungen zum Bauen:** Der Spieler verbessert die Bedingungen an einem Standort, indem er dort Pausenräume, Kantinen, Umkleiden und Verschönerungen wie Pflanzen, Blumen und gute Beleuchtung einbaut. Diese Dinge belegen Platz im Bauraster und kosten Geld. Sie heben die Zufriedenheit, senken Kündigungen, Diebstahl und Streikgefahr und machen Abwerbung schwerer.

**Hand und Maschine:** Zu Beginn sortieren Arbeiter sichtbar an Handstationen. Gekaufte Maschinen ersetzen sie nach und nach. Entlassungen wirken auf die Wirtschaft der Stadt zurück.

### Finanzen

- Der ganze Planet nutzt eine fiktive Währung, Arbeitsname Coins. Einnahmen aus Porto, Zuschlägen und Verträgen. Ausgaben für Löhne, Fahrzeuge, Mieten, Pacht, Provisionen, Kraftstoff, Wartung, Strafen und Zinsen.
- Banken geben Kredite. Mit steigender Verschuldung steigen die Zinsen. Bis Kredite und Pleite gebaut sind, dürfen Firmen durch laufende Kosten ins Minus rutschen. Geldbeträge werden als "1.234,56 C" (Deutsch) und "1,234.56 C" (Englisch) angezeigt.
- Der Spieler wählt pro Staat für jede Paketstufe und jeden Zuschlag eine von mehreren festen Preisstufen (etwa günstig, normal, teuer) und kann so die Konkurrenz unterbieten, solange seine Kosten es tragen. Mit Firmen handelt er zusätzlich Verträge aus.

**Bilanz und Unternehmenswert (Keith, 07.12.2026; Ausgestaltung Vorschlag Claude):** Der Kontostand steht links oben im Firmenblock der Spielansicht. Ein Klick darauf öffnet die Bilanz: Kasse, Fahrzeuge zum Zeitwert, Vermögen, Schulden, Unternehmenswert und laufende Kosten pro Tag, darunter die Punktzahl der Rangliste mit ihren Teilen. Unternehmenswert = Eigenkapital der Bilanz = Kasse + Fahrzeuge zum Zeitwert − Schulden. Bis Kredite gebaut sind, ist ein negativer Kontostand die einzige Schuld. Fahrzeuge verlieren ihren Wert gleichmäßig über 1.825 Spieltage bis auf 10 % des Kaufpreises (`balance/economy.ron`). Ein Fahrzeugkauf ändert den Unternehmenswert am Kauftag also nicht, danach sinkt er mit dem Wertverlust. Abfrage `firm.balance_sheet`, nur für die eigene Firma sichtbar.

### Markentreue und Werbung

- Jeder Einwohner hat einen Treuewert pro Anbieter, der sich durch Erfahrung mit Zustellungen, Preise und Werbung verändert.
- Werbung ist nur, was in der Welt sichtbar ist: Fahrzeuge mit Logo, Plakate, Billboards, Shops und Packstationen.
- Jede Firma führt an Filialen, auf Fahrzeugen und auf der Kleidung ihrer Boten ihre Firmenfarbe oder zusätzlich ihr Logo (Keith, 10.12.2026). Logos sind Aufkleber auf den Modellen, nicht Teil der Textur. Die Staatspost jedes Staats trägt ihren eigenen Gelbton; Gelb ist den Staatsposten vorbehalten.
- Sie wirkt nur auf Einwohner, die wirklich daran vorbeikommen. Der Standort zählt.

### Neue Technik

- Es gibt keinen Forschungsbaum.
- Neue Fahrzeuge und Anlagen sind Produkte von Herstellern in der Spielwelt und werden mit Geld gekauft. Neu sind sie teuer und werden mit der Zeit günstiger.
- Wann etwas erscheint, hängt vom Wohlstand der Welt ab. Einzelnes braucht eine staatliche Genehmigung, die Vertrauen voraussetzt, zum Beispiel Drohnen.

## Wettbewerb und Mehrspieler

Bis zu 12 Firmen treten gegeneinander an, gesteuert von Menschen oder KI. Dazu kommt je Staat die Staatspost. Sie kann nicht gekauft werden. Wer ihren Markt übernehmen will, muss sie in den Ruin treiben. Ist die Staatspost eines Landes liquidiert, ist der Markt dort offen: Jedes Unternehmen kann die Zulassung für dieses Land einfach beim Staat kaufen, ohne vorher Vertrauen zu sammeln oder ein Abkommen zu schließen. Der Staat erwartet weiterhin, dass die Bevölkerung versorgt bleibt. Die Erwartung wächst mit dem Marktanteil: Ein kleiner Nischenanbieter darf sich auf wenige Orte beschränken, der Marktführer muss fast alle Einwohner erreichen. Bedient ein Unternehmen gemessen an seinem Marktanteil zu wenige Einwohner, verliert es dort Vertrauen. Fällt das Vertrauen zu tief, darf es in diesem Land nicht mehr tätig sein, und seine dortigen Unternehmensteile werden einem Konkurrenten zum Kauf angeboten. Im Heimatland kann die Zulassung nicht entzogen werden.

**Postzulassung in Ländern ohne Staatspost (Keith, 07.12.2026):** Die gekaufte Zulassung kann wieder verloren gehen, und ein Neukauf ist dann teurer.

- Verlustgründe (Vorschlag Claude): zu geringe Versorgung gemessen am Marktanteil (siehe oben), unbezahlte Zulassungsgebühr und wiederholte Qualitätsmängel, also zu viele verlorene, beschädigte oder verspätete Sendungen im Land über die letzten 30 Spieltage.
- Ablauf: Jeder Verstoß bringt zuerst eine Verwarnung mit Frist. Drei Verwarnungen in 90 Spieltagen oder eine Gebühr, die zwei Fälligkeiten in Folge offen bleibt, führen zum Entzug. Verwarnungen verfallen nach 90 Spieltagen.
- Folgen des Entzugs: Die Firma darf im Land keine neuen Sendungen mehr annehmen, laufende Sendungen werden noch zugestellt, und die Unternehmensteile im Land werden Konkurrenten zum Kauf angeboten. Ein Neukauf ist erst nach einer Sperrfrist möglich und kostet je früherem Entzug in diesem Land einen Aufschlag auf den Grundpreis.
- Alle Werte (Gebühr, Fristen, Schwellen, Sperrfrist, Aufschlag) stehen in `balance/`.
- Datenmodell (gebaut 07.12.2026): Zulassung (Firma, Staat, aktiv, gekauft am, nächste Fälligkeit, offene Gebühren in Folge, Verwarnungen mit Tag und Grund, Zahl früherer Entzüge, gesperrt bis), dazu die Liste offener Märkte. Kommando `license.buy`; Events `license.bought`, `license.warned` und `license.revoked`, jeweils mit Ursache; Abfrage `firm.licenses`. Preis und Gebühr gehen an die Staatskasse (Konto `country`). Die Gebühr wird nur abgebucht, wenn die Firma sie bezahlen kann, sonst gibt es eine Verwarnung. Startwerte in `balance/licenses.ron`: Grundpreis 25.000 Coins, Aufschlag 50 % je Entzug, Gebühr 500 Coins alle 7 Tage, Sperrfrist 30 Tage. Offen sind Märkte erst nach der Liquidation der Staatspost; das Setup `markets_test` öffnet sie für Tests von Anfang an. Versorgung und Qualität lösen Verwarnungen aus, sobald Sendungen und Vertrauen gebaut sind.

**Rangliste (Keith, 07.12.2026; Formel und Gewichte Vorschlag Claude, von Keith bestätigt am 08.12.2026):** Rechts oben stehen die besten drei Plätze und, wenn die eigene Firma nicht darunter ist, ihr eigener Platz darunter. Grundlage ist eine Punktzahl:

- Punkte = Unternehmenswert / 100 Coins + (Zugestellt × 10 + gezählter Umlauf × 5) × Tempo.
- **Zugestellt:** Sendungen, die in den letzten 30 Spieltagen zugestellt wurden. Das gleitende Fenster hält das Rennen offen: Wer nachlässt, fällt zurück, auch wenn er früher viel zugestellt hat.
- **Im Umlauf:** angenommene, noch nicht zugestellte Sendungen. Es zählen höchstens so viele, wie im Fenster zugestellt wurden. Wer Sendungen annimmt und liegen lässt, gewinnt damit nichts.
- **Tempo nach Strecke (Keith, 07.12.2026: durchschnittliche Zustellzeit nach Strecke):** Je Sendung gilt eine erwartete Zustellzeit von 4 Stunden plus der Strecke bei 30 km/h. Tempo = erwartete / tatsächliche Zustellzeit aller Sendungen im Fenster, begrenzt auf 50 bis 150 %. Ohne Zustellungen ist das Tempo 100 %. So zählt eine pünktliche Fernsendung so viel wie eine pünktliche Stadtsendung, und schnelle Firmen bekommen bis zu 50 % mehr Punkte für ihre Sendungen. Die Bilanz zeigt dazu die durchschnittliche Zustellzeit und die Zustellzeit je Kilometer.
- Gewichtung: 1 Punkt je 100 Coins Unternehmenswert. Eine Zustellung bringt damit so viel wie 1.000 Coins Unternehmenswert, weil die Rangliste Leistung belohnen soll und nicht nur angespartes Geld. Zum Start haben alle Firmen 500 Punkte aus dem Startkapital. Alle Werte stehen in `balance/ranking.ron`.
- Gleichstand: die niedrigere Firmennummer zuerst.
- Sichtbarkeit: Name, Platz und Punkte aller Firmen sind öffentlich, die Teile der Punktzahl nur für die eigene Firma. Abfrage `firm.ranking`.
- Stand 07.12.2026: Sendungen gibt es in der Simulation noch nicht. Die Zähler je Firma (`sim::score::FirmStats`) sind gebaut und gespeichert; der Sendungsbau ruft beim Annehmen `accepted` und beim Zustellen `delivered` auf. Bis dahin entscheidet nur der Unternehmenswert.

- **Sieg:** Die Partie läuft, bis alle konkurrierenden Unternehmen aufgekauft oder liquidiert und alle Staatsposten ruiniert sind. Im Einzelspiel kann danach endlos weitergespielt werden.
- **Pleite in Stufen:** Kreditlinie, steigende Zinsen, Insolvenz. Danach folgt ein Kaufangebot der Konkurrenz oder die Liquidation mit Versteigerung von Fahrzeugen, Grundstücken und Standorten. Ein Aktienmarkt ist eine spätere Erweiterung.
- **Game Over:** Wer pleite ist, kann der Firma eines anderen Spielers im Koop beitreten, wenn das bei Spielerstellung erlaubt wurde und der Spieler zustimmt. Sonst schaut er zu oder verlässt die Partie.
- **Koop:** Mehrere Spieler können von Anfang an gemeinsam eine Firma führen.
- **Tempo:** Ein Spieler schlägt eine Änderung vor, alle anderen erhalten eine Benachrichtigung. Schneller geht es nur einstimmig. Langsamer reicht eine einfache Mehrheit. Pause braucht alle Stimmen. Wer 30 Sekunden nicht reagiert, stimmt zu.
- **Verbindungsabbruch:** Eine KI führt die Firma vorsichtig weiter, bis der Spieler zurück ist. Partien lassen sich speichern und mit denselben Spielern fortsetzen.
- **KI-Konkurrenten:** Sie spielen nach denselben Regeln und über dieselben Kommandos wie Menschen, ohne Sondervorteile.

Bei Spielstart einstellbar: Startkapital, Wohlstand der Welt, Zahl und Stärke der KI-Firmen, Planetengröße, Koop-Beitritt nach Pleite.

## Spielverlauf und Endspiel

Die Partie beginnt als Aufbauspiel in einem wachsenden Markt und endet als Verdrängungskampf in einem gesättigten Markt. Die Mechaniken dieses Abschnitts sind Vorschläge von Claude.

### Natürliche Grenze des Wachstums

- **Land ist endlich.** Der Planet ist klein. Jede Stadt hat durch Küste, Berge und Nachbarstädte eine feste Höchstfläche und damit eine Höchstzahl an Wohnungen.
- **Wohlstand sättigt.** In der höchsten Schicht steigt die Zahl der Bestellungen pro Einwohner nicht weiter.
- **Folge:** Das Sendungsaufkommen der Welt flacht ab. Ab dann wächst ein Unternehmen nur noch, indem es anderen Kunden abnimmt. Preise fallen, Margen schrumpfen, schwache Firmen gehen unter.

### Skaleneffekte

- **Dichte:** Mehr Sendungen pro Straße bedeuten mehr Stopps pro Tour und geringere Kosten pro Sendung.
- **Große Anlagen:** Große Sortierzentren und teure Maschinen senken die Stückkosten, lohnen sich aber erst ab hohem Durchsatz.
- **Auslastung:** Volle LKW, Container und Flugzeuge sind pro Sendung viel günstiger als halb leere. Ein Container lohnt sich erst, wenn genug Pakete für dieselbe Strecke zusammenkommen.
- **Einkauf:** Mengenrabatte bei Fahrzeugen, Kraftstoff und Anlagen.

### Agilität als Gegengewicht

- **Fixkosten:** Große Anlagen und Flotten kosten auch bei sinkender Menge weiter. Wer Kunden verliert, rutscht schnell ins Minus.
- **Verwaltung:** Mit jedem Standort und jedem Staat steigen die Verwaltungskosten überproportional.
- **Trägheit:** Preisänderungen großer Unternehmen wirken erst nach einer Ankündigungsfrist, die mit der Kundenzahl wächst. Kleine reagieren sofort.
- **Versorgung****:** Wer in einem Land zu wenige Einwohner bedient, verliert Vertrauen beim Staat und am Ende die Zulassung. Große Anbieter müssen deshalb entscheiden, wie viele unrentable Orte sie mittragen. Kleine Firmen suchen sich die lohnenden Strecken und Nischen heraus, etwa Kühlware, Wertsendungen oder Express.
- **Umbau:** Große Anlagen umzubauen dauert und kostet Durchsatz. Kleine Standorte sind schnell umgestellt.

### Stellschrauben statt Kleinarbeit

- **Regeln statt Einzelbefehle:** Der Spieler stellt pro Standort, Stadt oder Staat Vorgaben ein, etwa Preisstufe, Lohnniveau, Betriebszeiten, Scan-Anteil und Wartungsintervall.
- **Delegieren:** Eingestellte Standortleiter und Disponenten führen Routen, Personal und Wartung nach diesen Vorgaben. Alles bleibt von Hand übersteuerbar.
- **Vorlagen:** Sortierzentren, Fahrzeug-Innenausbauten und Routen lassen sich als Bauplan speichern und kopieren.
- **Meldungen nach Ausnahme:** Eine Übersicht zeigt die größten Engpässe und Verlustbringer mit Ursache. Der Spieler greift dort ein, wo es brennt.
- **Grundsatz:** Was der Spieler zum dritten Mal von Hand tut, muss sich delegieren oder als Vorlage speichern lassen.

### Lange spannend bleiben

Ein Vorsprung darf sich nicht von selbst vergrößern. Dafür sorgen neben Fixkosten, Verwaltungskosten und Versorgungserwartung diese Vorschläge:

- **Jeder Staat ist ein Neuanfang.** Vertrauen, Markentreue und Standorte müssen in jedem Land neu erarbeitet werden. Geld allein kauft keinen Markt.
- **Gegner schließen sich zusammen.** Wird ein Unternehmen übermächtig, schließen schwächere KI-Firmen Abkommen untereinander oder fusionieren, statt einzeln unterzugehen.
- **Technik veraltet.** Hersteller bringen laufend bessere Fahrzeuge und Anlagen heraus. Wer früh groß gebaut hat, sitzt auf altem Bestand und muss neu investieren, während Nachzügler gleich das Neueste kaufen.
- **Die Staatspost wehrt sich.** Je stärker sie unter Druck gerät, desto eher erhält sie Staatshilfen und senkt Preise, bevor sie fällt.
- **Prüfung durch die Balancing-KI.** Sie misst in tausenden Partien, wie früh der spätere Sieger feststeht. Steht er zu früh fest, gilt das als Balancing-Fehler.

## Technik und Architektur

Das Spiel wird in Rust gebaut, mit einer gemeinsamen Simulations-Bibliothek für Client, Server und KI-Bots. Engine ist Bevy (Stand Dezember 2026: Version 0.20, noch vor 1.0) mit wgpu für Vulkan, Metal und DirectX.

| Baustein | Aufgabe |
| --- | --- |
| `sim` | Gesamte Spiellogik und Wirtschaft. Deterministisch, ohne Abhängigkeit von Bevy, Grafik oder Netzwerk. |
| `protocol` | Kommandos, Zustandsabfragen und Netzwerknachrichten als gemeinsame Datentypen. |
| `server` | Autoritativer Server. Nimmt Kommandos an, rechnet `sim`, verteilt Zustand. Läuft auch lokal im Einzelspiel. |
| `client` | Bevy-Anwendung: Darstellung, Kamera, Oberfläche, Ton. Schickt nur Kommandos. |
| `headless` | Programm ohne Fenster für Tests, Claude und die Balancing-KI. |
| `bots` | KI-Konkurrenten und lernende Balancing-Agenten. |

- **Determinismus:** Gleicher Startwert und gleiche Kommandos ergeben denselben Verlauf. Feste Zeitschritte, keine Gleitkomma-Abhängigkeit von der Plattform in der Spiellogik, eigener Zufallsgenerator.
- **Wiederverwendbare Engine (Keith, 08.12.2026):** Spielunabhängige Systeme wandern Schritt für Schritt in Crates unter `engine/`, die kein Parcel Planet kennen und in künftigen Spielen wiederverwendbar sind. Spielwerte kommen als Parameter herein, ein Wächter-Test verbietet Abhängigkeiten auf Spiel-Crates. Reihenfolge: Zufall und Kompass (`det`), Logs, Steuerschnittstelle und Übersetzung, Mesh-Baukasten aus procgen, Weltkugel, Stadtgenerierung, UI-Kit. Jeder Schritt erst, wenn der Thread im betroffenen Bereich ruht. Eigenes Repo erst, wenn ein zweites Spiel startet.
- **Kommandos:** Jede Spieleraktion ist ein Kommando. Die Oberfläche hat keinen anderen Weg in die Simulation.
- **Einwohner in großer Zahl:** Ereigniswarteschlange statt Berechnung pro Schritt, kompakte Datenhaltung, Ziel über 100.000 Einwohner. Der Lasttest des Fundaments bestätigt das: 100.000 Einwohner brauchen im Mittel unter 0,01 ms und höchstens 1 ms pro Tick bei einem Budget von 27,8 ms; 1 Million Einwohner brauchen im Mittel 0,06 ms, höchstens 24 ms und 82 MB (Bericht im Repo unter docs/berichte/lasttest-100k.md).
- **Planet:** Kugel aus sechs gewölbten Rasterflächen. Straßen, See- und Luftwege sind ein Netz auf der Kugel. Jedes Grundstück hat ein eigenes flaches Bauraster. Kugelkoordinaten gelten von Anfang an. Positionen werden als Würfelfläche plus ganze Meter auf dieser Fläche gespeichert. Wege innerhalb einer Stadt werden vorerst nach Manhattan-Abstand berechnet; später folgen sie dem Straßennetz.
- **Netzwerk:** Clients erhalten nur, was sie sehen und was ihre Firma betrifft. Speichern und Laden über Zustandsabbilder plus Kommandoverlauf.
- **Übersetzung:** Alle Texte liegen in Sprachdateien (Fluent). Zahlen, Währung und Datum werden je Sprache formatiert.
- **3D-Modelle:** Low-Poly-Modelle werden mit Tripo erzeugt (bis 08.12.2026 mit Meshy) und als glTF eingebunden; Häuser und Hallen baut der Code.
- **Hausbaukasten und Straßenbild (Keith, 10. und 11.12.2026):** Der Code zum Erzeugen von Häusern liegt in der Engine-Crate `engine/housekit`. Häuser sind als Daten beschrieben (`assets/pipeline/houses/`), die Spielwerte bleiben Daten des Spiels. Maßstab für Häuser ist das Referenzbild stadtbild/05-strasse-nah; die fünf Referenzhäuser daraus sind abgenommen (Runde 13). Das Kopfsteinpflaster hat große Steine (Muster `cobble_rows_large` auf `pavement_warm`). Das Umgebungslicht hat die Palettenfarbe `sky_lilac` #B4AEF0. Licht, Hauserzeugung und Techniken beschreibt der Leitfaden `docs/specs/darstellung-leitfaden.md`.

## Testschnittstelle, Logs und Balancing-KI

Claude muss das Spiel vollständig spielen und prüfen können. Dieselbe Schnittstelle nutzen die KI-Bots.

- **Betrieb ohne Fenster:** Partie mit Startwert anlegen, Kommandos senden, Zeit vorspulen, Zustand als JSON abfragen (Konto, Sendungen, Einwohner, Engpässe, Vertrauen).
- **Steuerung des Clients:** Der laufende Client nimmt dieselben Kommandos über eine lokale Schnittstelle an. Bedienelemente haben feste Namen, sodass Klicks gezielt ausgelöst und geprüft werden können.
- **Screenshots:** Auf Befehl speichert der Client ein Bild einer vorgegebenen Kameraposition, auch ohne sichtbares Fenster.
- **Logs:** Client, Server und Simulation schreiben maschinenlesbare Einträge mit Zeit, Spieltick, Stufe und System in Dateien. Die letzten Einträge und Fehler sind zusätzlich im laufenden Spiel abfragbar.
- **Absturzberichte:** Fehlermeldung, Aufrufkette, Startwert und Kommandoverlauf werden gespeichert, sodass jeder Absturz nachstellbar ist.
- **Selbstprüfungen:** Regeln wie "Geld entsteht nicht aus dem Nichts", "jede Sendung hat Absender, Empfänger und Ort" und "jeder Einwohner hat eine Wohnung" werden laufend geprüft. Verstöße werden als Fehler geloggt.
- **Aufgezeichnete Partien:** Startwert plus Kommandos dienen als automatische Tests.
- **Balancing-KI:** Lernende Agenten spielen tausende Partien ohne Grafik und melden Strategien, die immer oder nie gewinnen, sowie Wirtschaftsverläufe, die kippen.

Grenze: Regeln, Wirtschaft und Balancing sind so vollständig prüfbar. Bedienfluss und Spielspaß beurteilt weiterhin ein Mensch.

## Optik und Oberfläche

Der Stil ist Low-Poly mit warmen Farben, weichen Schatten und klaren Panels, eigenständig gestaltet.

- **Style- und Designguide (Keith, 10.12.2026):** Wie die Welt aussieht, legt der Guide https://claude.ai/artifact/ASqo19gR3knt5m9dut83fm fest: kräftiges Low-Poly mit flach schattierten Flächen, gesättigten warmen Farben, ohne Konturlinien, Schrift, Schmutz und Realismus, wie ein sauberes Spielzeugmodell im Mittagslicht. Maßstab sind die Referenzbilder `stadtbild/01-region-hamburg` und `stadtbild/03-altstadt`; je Thema nennt der Guide ein Vorbild und feste Regeln. Standardblick ist isometrisch aus 45 Grad, auch für die Startkamera der Stadtansicht. Mint-Kupferdächer gibt es nur bei Wahrzeichen und markierten Altstadtblöcken. Die Stadtansicht ist durchgehend scharf, ohne Tilt-Shift-Unschärfe.
- **Stadtbild nach den Referenzbildern (Keith, 10.12.2026):** Städte und Umland werden nach den Referenzbildern Altstadt, Industriegebiet, Vorort mit Dorfrand und Straße nah dargestellt, in drei Schritten: Darstellung, Umland, neue Stadtgenerierung (erst als 2D-Plan zur Abnahme). Entschieden ist:
  - Jedes Viertel bekommt eine eigene Richtung, 0 oder 45 Grad zum Bauraster. Die Stadt ist ein dichter Teppich ohne Ringe und ohne Schachbrett, der Umriss ist nicht rund.
  - Kanäle und eine Bahnlinie stehen schon im Stadtplan, vorerst ohne Spielfunktion.
  - Der Kanal läuft durch den Kern, mit Uferstraßen und kurzen Brücken. Wo die Bahnlinie die Hauptstraße kreuzt, steht ein Bahnhof. Kanal und Bahn werden später an Fluss oder Küste und an das Fernnetz angeschlossen (Keith, 10.12.2026). Kanal ab 8.000, Bahnlinie ab 12.000 Einwohnern.
  - Das Sortierzentrum der Staatspost gibt es ab 8.000 Einwohnern; seine Arbeitsplätze zählen zum Bedarf der Stadt.
  - Im Kern stehen 5 bis 7 Geschosse erst ab 15.000 Einwohnern, darunter 3 bis 4.
  - Jede Stadt ab 8.000 Einwohnern hat zum Start einen kleinen Standort der Staatspost mit Sortierung am Stadtrand.
  - Alle Häuser, Läden und Büros baut der Code. Fassaden sind nur weiß, creme, Ziegel und Ziegel dunkel, Dächer Terrakotta oder Schiefer, Hallendächer grau oder Schiefer. Nur Wahrzeichen behalten ein eigenes Modell (Tripo).
  - Laubbäume sind facettierte Kugeln auf einem Stamm in drei Größen, Nadelbäume Kegel. Hauptstraßen sind Alleen, andere Straßen haben einzelne Bäume mit Baumscheibe. Der Markt hat Stände, Schirme und einen Brunnen. Diese Teile entstehen per Code.
  - Das Licht ist sonniges Mittagslicht mit kurzen, weichen Schatten.
  - Zum Rand hin folgen Vororte, Gärten, Dörfer, Felder und Wald. Felder, Wald und Kleingärten sind Flächen aus der Simulation.
- **Straßenbahn (Keith, 10.12.2026):** Die Referenzbilder der Altstadt zeigen gelbe Straßenbahnen auf Gleisen in der Hauptstraße. Sie kommt später als öffentliches Verkehrsmittel neben dem Bus und wird jetzt nicht gebaut.
- **Bauen (Keith, 10.12.2026):** Wohnhäuser, Läden, Fabriken, Höfe und Wahrzeichen baut die Stadt selbst. Firmen bauen auf gekauftem Grund frei wie in Software Inc.: Wände ziehen (auf 1 m und 0, 45, 90 Grad), Räume mit Raumart, Etagen mit wählbarer Höhe, Tore, Höfe und Zäune, dazu Anlagen im Raster. Feste Gebäudetypen gibt es nicht; was ein Standort kann, folgt aus seinen Räumen und Anlagen. Gebäude lassen sich als Vorlage speichern, das Spiel bringt Vorlagen mit, und eine Annahmestelle lässt sich auf Knopfdruck ausstatten. Einzelheiten in `docs/specs/sendungskette.md`. Nicht baubar, aber als Standort oder Kunde wichtig: Supermarkt, Tankstelle, Bahnhofshalle, Tower, Rathaus, Kirche, Schule, Feuerwehr, Mühle, Molkerei, Sägewerk, Raffinerie, Stahlwerk.
- **Bauen im Spiel, umgesetzt (Spur K, 11.12.2026):** Jede Bauhandlung landet in einer Bausitzung je Standort; gezahlt wird erst beim Bestätigen, Abbrechen stellt den Stand davor her. Wände kosten nach echter Länge mal Höhe, Bauteile ihren Preis; ein Bauteil aus einer früheren Sitzung gibt beim Abriss die Hälfte zurück (`balance/build.ron`), Wände und Räume nichts. Eine Wand fällt nicht, solange in ihrem Raum Bauteile stehen. Eine Blaupause oder Vorlage kostet genau so viel wie derselbe Bau von Hand, auch gedreht und gespiegelt; Konflikte zeigt die Vorschau, eine Hülle mit offenem Raum wird abgelehnt. Ein gemieteter leerer Laden bekommt eine feste Hülle aus der Grundfläche des Hauses (vier Wände, eine Tür), in die nur Bauteile kommen. Die sieben Staatspost-Blaupausen (Postshop, Postfiliale, Zustellstützpunkte klein bis groß, Terminal, Auslandspoststelle) entstehen per Code und liegen als Text in `content/blueprints/plans/`. Nach dem Bestätigen meldet der Bau den Inhalt an das Standort-Register; daraus folgen Rollen und Stellen.

- **Kamera:** stufenloser Zoom vom Globus bis zur schrägen Stadtansicht, drehbar.
- **Sichtbare Welt:** Einwohner auf ihren Wegen, Fahrzeuge mit Firmenlogo, Schiffe, Flugzeuge am Himmel, Plakate und Billboards.
- **Karten-Einfärbungen:** Wohlstand, Versorgung, Lärm, Markentreue, Verkehr und Warenflüsse, damit die Wirtschaft verständlich bleibt.
- **Editoren:** Rasterbau für Sortierzentren mit Ebenenumschaltung, Raster-Editor für den Fahrzeug-Innenraum, Routenplaner mit Stoppliste auf der Karte.
- **Auswertungen:** Finanzen, Laufzeiten, Schadensquote, Vertrauen je Staat, Vergleich mit der Konkurrenz.
- **Einsicht:** Klick auf Haus, Firma oder Einwohner zeigt Bestellungen, Tagesplan und Gründe.
- **Erste Stadtansicht (07.12.2026):** Die 3D-Weltansicht des Clients zeigt eine Stadt der laufenden Partie: Gelände in Palettenfarben ohne Textur, Flüsse als bewegte Wasserfläche, Gebäude mit ihrer Modellvariante, Bäume und Steine als Instanzen, Einwohner zu Fuß sowie Autos und Busse auf ihren Wegen. Die Ansicht ändert nichts am Spielzustand, sie liest Abfragen und Events. Ihr Aussehen (Sonne, Himmelslicht, Straßenbreite, Kamera) steht in `crates/client/world-style.ron`, Farben nur als Paletten-IDs.
- **Stadtbild in der Stadtansicht (07.12.2026):** Die Ansicht zeichnet das Straßennetz der Simulation (`city.streets`): auf jedem Segment ein Straßenstück aus dem procgen-Baukasten, auf die Breite der Straßenklasse im Spiel verschmälert, an jedem Knoten eine Kreuzungsplatte für beliebige Winkel, Haltelinien an Einmündungen und Laternen an Straßen und Hauptstraßen. Häuser stehen auf ihren Grundstücken (`city.plots`) mit der Front zur Straße; Reihen- und Eckhäuser füllen die Grundstücksbreite. Offene Reihenenden ohne Eckhaus schließt eine glatte Brandwand mit Giebel in der Wandfarbe des Hauses. Jedes Grundstück zeigt den Hof, den das Spiel gewählt hat (`yard`), auf seinem wirklichen Umriss (`outline`), auch wenn es in Kurven auffächert. Ein Garten bekommt Rasen, einen Plattenweg zur Haustür und vorne einen niedrigen Zaun. Eine Garage steht neben dem Haus mit Einfahrt und Auto, wo Platz ist, sonst dahinter. Stellplätze sind Asphalt mit markierten Buchten und geparkten Autos, ein gepflasterter Hof bekommt Platten mit Fugen. Hecken und Lattenzäune laufen an Seiten und Rückseite der grünen Höfe entlang, an jeder gemeinsamen Grenze nur einmal und unterbrochen, wo ein Haus darauf steht. Keilspalten zwischen Reihenhäusern in geschwungenen Zeilen füllt eine Wand bis zur Traufe. Blöcke ohne Häuser (`city.blocks`) folgen ihrem Umriss: Der Markt ist gepflastert mit Brunnen, Parks bekommen Rasen, Wege von der Mitte, ab 3000 m² einen Teich und locker verteilte Bäume, kleine Grünflächen Rasen und einzelne Bäume. Auf Häusern, gepflasterten Höfen, Stellplätzen, Markt und Parks stehen keine Streuobjekte. Gezeichnet werden nur gebaute Straßen (`built`). Einwohner gehen und fahren den kürzesten Weg durch das Straßennetz. Ein Zentrum mit Reihenhäusern gibt es ab 1200 Einwohnern; zum Ansehen größerer Städte startet der Client mit `--citizens`.
- **Planeten-Minimap (07.12.2026, Wunsch von Keith):** Unten rechts zeigt ein Panel im UI-Stil den Planeten als kleine Kugel mit allen Städten als Punkte; die gezeigte Stadt ist größer und korallenrot, Hauptstädte etwas größer. Ziehen mit der Maus dreht die Kugel, ein Klick auf eine andere Stadt öffnet sie in der Stadtansicht (das laufende Spiel bleibt, nur die Ansicht wechselt), ein Klick auf Land oder Meer dreht die Kugel dorthin. Knöpfe: zurück zur gezeigten Stadt, näher, weiter, einklappen. Die Farben kommen aus der Palette des Planeten: Jedes Biom hat eine Farbe in `world-style.ron` (Ozean tiefes Wasser, See flaches Wasser, Eis Schnee, Hochgebirge Fels, Nadelwald, gemäßigt Wiese, trocken Sand, tropisch dunkles Laub). Die Kugel liest `world.globe` (Würfelgitter mit einem Buchstaben je Biom: o, l, i, a, b, t, d, r, dazu `height_dm` für leichtes Relief); ohne die Abfrage zeichnet sie Land um die Städte aus `city.list` und `country.list` als Platzhalter. Über die Testschnittstelle: `minimap.state`, `minimap.rotate`, `minimap.click`, die Knöpfe per `ui.click`, Bild per `screenshot` mit `target: minimap`.
- **Straßenraum, Tag und Nacht (07.12.2026, Wünsche von Keith):** Straßen behalten in Kurven ihre Breite: Segmente zwischen zwei Kreuzungen werden als ein Band mit Gehrung gezeichnet, scharfe Knicke als Bogen; Bordsteinecken an Kreuzungen sind mit 5 m Radius gerundet. Wo drei oder mehr Straßen zusammenkommen, liegen Zebrastreifen über jeder Straße (nicht über Wohnwegen), dahinter Haltelinien; ist eine Hauptstraße beteiligt, steht an jeder Zufahrt eine Ampel. Laternen stehen an allen gebauten Straßen, an Hauptstraßen beidseitig. Auf den Gehwegen stehen in lockerem Takt Bänke, Mülleimer, Briefkästen, Pflanzkübel, Telefonzellen, Fahrradständer und Litfaßsäulen, an Hauptstraßen Plakatwände. Litfaßsäulen und Plakatwände sind eigene Objekte mit Werbefläche, die später Firmen mieten können (Werbung als Spielmechanik). Gärten bekommen Beete, Sitzgruppen, Schuppen, Hundehütten, Büsche und Bäume, damit kein Rasen leer bleibt. Die Sonne folgt der Uhrzeit: Sie geht um 6 Uhr auf und um 20 Uhr unter; nachts dämmen Himmel und Umgebungslicht ab, und die Laternen leuchten mit einem Lichtkegel auf dem Boden. Auf der Minimap steht die Sonne über dem Ort, an dem Mittag ist, so dass die Tag-Nacht-Grenze sichtbar ist. Licht, Laternen und Himmel der Stadtansicht folgen der Ortszeit der gezeigten Stadt (`city.list` utc_offset_minutes, 08.12.2026), die Sonne der Minimap der Sonnenrichtung des Spiels (`world.summary` sun_dir). Testschnittstelle: `world.daylight` hält die Ansicht auf einer Uhrzeit, `world.stats` nennt Uhrzeit, Nacht und Werbeflächen.
- **Zufahrten, Höfe und Kreuzungen in der Stadtansicht (08.12.2026):** Die Ansicht zeichnet die Zufahrt, die das Spiel einem Grundstück gibt (`city.plots` access): bei `drive` einen 3 m breiten gepflasterten Fahrweg auf der freien Seite neben dem Haus bis hinter das Haus, bei `passage` eine dunkle Tordurchfahrt mitten in der Fassade des Reihenhauses mit Sturz und einem gepflasterten Weg durch zum Hof. Garagen und Stellplätze gibt es nur mit Zufahrt; ohne Zufahrt wird der Hof Garten (freistehend) oder Pflaster (Reihe). Grundstücke ohne Haus bekommen keinen Hof und zeigen das Gelände. Das gemeinsame Innere eines Wohnblocks (Land ohne Grundstück) ist im Kern ein gepflasterter Hof mit wenigen Bäumen, sonst Wiese mit Bäumen, die Abstand zu den Grundstücken halten. Straßen, die in Bögen an eine Kreuzung führen, enden genau auf dem Kreis der Kreuzungsfläche und laufen das letzte Stück gerade auf sie zu, so dass zwischen Straße und Kreuzung kein Boden durchscheint (Keith, 08.12.2026). Brandwände an offenen Reihenenden folgen dem Umriss der Seitenwand des Hausmodells, damit Flachdächer keinen Giebel bekommen. Straßenmöbel brauchen seit den schmaleren Straßen mindestens 1,4 m Gehweg, Plakatwände 1,45 m. Testschnittstelle: `camera.set` nimmt zum Preset Blickpunkt, Drehung, Neigung und Abstand; `world.stats` nennt Straßenmöbel, Werbeflächen und Grundstücke mit Fahrweg oder Tordurchfahrt.
- **Geparkte Autos, Wendekreise und Boden unter Straßen (08.12.2026):** Die Stadtansicht zeigt keine zufälligen Hofautos mehr, sondern genau die Autos, die das Spiel meldet (`city.cars`): Ein geparktes Auto steht auf einem freien Platz seines Gebäudes (Garageneinfahrt, Stellplatz) oder am Straßenrand davor, wenn das Grundstück keine Zufahrt oder keinen freien Platz hat; fährt sein Besitzer los, verschwindet es dort und fährt als Reisender mit demselben Modell und Lack. Blind endende Straßen enden in einem Wendekreis aus Asphalt mit umlaufendem Gehweg, der so weit zurückliegt, dass er nicht weiter über das Straßenende hinausreicht als die Straße selbst. Straßen, Kreuzungen, Höfe und Blockflächen werden vor dem Auflegen aufs Gelände dort unterteilt, wo sich der Boden unter einer Fläche biegt, damit kein Gelände durch die Fahrbahn scheint; auf ebenem Boden kommen keine Flächen dazu. Laternen stehen nie auf einer Fahrbahn: Eine Laterne, die auf eine andere Straße, eine Kreuzung oder einen Wendekreis fiele, entfällt (`world.stats` lamps_dropped, sonst leer). Testschnittstelle: `world.stats` nennt geparkte Autos und Autos ohne Platz, Ortszeit, blinde Straßenenden und entfallene Laternen.
- **Fahrende Autos nach Fahrplan (08.12.2026):** Fährt ein Auto los, fragt die Stadtansicht seine geplante Fahrt ab (`car.trip`) und bewegt es genau danach: aus dem Grundstück zur Spur, Stück für Stück über Spuren und durch Kreuzungen mit deren Tempo, am Ende eines Stücks wartend, bis es weiterfahren darf, und zuletzt ins Zielgrundstück. Autos ohne Straße am Grundstück fahren wie bisher entlang des Straßennetzes. `world.stats` prüft alle Punkte der geplanten Spuren und Kreuzungskurven gegen den gezeichneten Asphalt (lanes: Punkte, daneben, größte Abweichung).
- **Mindestbreite der Fahrbahn und Platz an der Kurve (08.12.2026):** Regel von Keith: Eine Straße ist mindestens so breit, dass ein Auto auf mindestens einer Spur fahren kann. Ist die Straße schmaler als ihre Klasse, behält sie ihre festen Spuren (siehe „Feste Spurbreiten“); nur wo selbst dafür kein schmaler Gehweg bleibt, fällt die Fahrbahn auf 6,0 m (zwei Spuren der schmalsten Breite, `road.min_carriageway`), die Gehwege geben nach bis 0,5 m (`road.min_sidewalk`); Wächter `narrow_streets_keep_room_for_a_car_each_way_and_narrow_their_sidewalks`. Flächen der Blöcke (Marktplatz, Höfe, Wiesen) folgen der ausgerundeten Bordsteinkante: Eine Blockecke, die jenseits einer Straßenkurve liegt, wird auf die Kurve zurückgeholt, statt als Keil in die Fahrbahn zu ragen. Querschnitt mit Parkstreifen (Wohnweg 4,0 + 2×2,5 = 9 m, Straße 6,0 + 2×2,0 Parkstreifen + 2×3,0 = 16 m, Hauptstraße 7,0 + 2×2,0 + 2×3,5 = 18 m) ist mit dem Verkehr-Thread abgestimmt und folgt, sobald die Sim die Breiten umstellt.
- **Feste Spurbreiten (08.12.2026):** Regel von Keith: Jede Straßenart hat eine feste Spurbreite, in die jedes Fahrzeug passt; nebeneinander fahrende Fahrzeuge berühren sich nie und fahren in der Mitte ihrer Spur. Für den Anfang hat jede Straße mindestens zwei Spuren, eine je Fahrtrichtung. Gewählt: Wohnweg 3,00 m, Straße 3,30 m (statt 3,25, damit 16 m in ganzen Dezimetern aufgehen), Hauptstraße und Landstraße 3,50 m, Autobahn 3,75 m, 20 cm Rand je Seite. Der breiteste Bus (2,6 m) passt in den Wohnweg. Querschnitt: Wohnweg 6,0/–/2,0 m, Straße 6,6/2,0/2,7 m, Hauptstraße 7,0/2,0/3,5 m; Werte in `balance/traffic.ron`, Wächter `vehicles_fit_their_lanes`.
- **Kleindetails im Straßenraum (08.12.2026, Keith):** Gullis im Rinnstein beidseits alle 40 m, runde Kanaldeckel in der Fahrspur alle 50 m, Verteilerkästen (grau oder grün) an etwa 60 % der Straßenenden hinten auf dem Gehweg, wo er mindestens 1,6 m breit ist. Bäume und Gartenteile auf der Straße entfallen (`in_street` in `world.stats`, aus main übernommen).
- **Straßenquerschnitt mit Parkstreifen (08.12.2026, Keith):** Gezeichnet wie mit dem Verkehr-Thread vereinbart: Wohnweg 10 m (Fahrbahn 4,0, Gehweg 3,0), Straße 16 m (Fahrbahn 6,0, Parkstreifen 2,0, Gehweg 3,0), Hauptstraße 18 m (Fahrbahn 7,0, Parkstreifen 2,0, Gehweg 3,5, eine Spur je Richtung). Parkstreifen liegen auf Fahrbahnhöhe zwischen Fahrbahn und Bordstein, mit Randlinie und Buchtstrichen alle 6 m; Gullis sitzen am Bordstein, Haltelinien reichen nur über die Fahrspur. Eine Straße deutlich schmaler als ihre Klasse (unter 90 %) verliert zuerst die Parkstreifen. Halb aufgesetztes Parken und Buchten folgen mit `city.parking`.
- **Geparkte Autos stehen in den Buchten (08.12.2026, Keith):** „die parkenden autos sollten dann auch in den markierungen stehen“. Ein Auto am Straßenrand steht mittig in einer gemalten Bucht, längs zur Fahrtrichtung seiner Seite, auch in Kurven; eine Bucht je Auto. Die Buchten rechnet `procgen::roads::parking_bays` mit derselben Rechnung wie die Markierung. In den ersten und letzten 5 m einer Straße (Zebrastreifen, Haltelinie) parkt niemand. Ein Haus bekommt die nächsten freien Buchten innerhalb von 25 m vor seiner Front. Wohnwege ohne Parkstreifen haben keine Randparkplätze (wie in der Sim); diese Autos warten auf Hof, Garage und Parkplätze aus `city.parking`. Selbstprüfung `world.stats` → `view.kerb_bays` (`overlapping` und `off_asphalt` sind 0).
- **Mittellinie und Parkbuchten wie die Simulation (08.12.2026, Keith):** „statt eine gestrichelte linie oder eine durchgezogene … gibt es immer 2 durchgezogene“. Die Mittellinie ist einfach: gestrichelt als Regel, durchgezogen 15 m vor jeder Kreuzung und in Kurven, die auf 30 m mehr als 30° drehen; auf Straßen mit zwei Spuren je Richtung durchgehend. Autos am Straßenrand stehen auf den Stellplätzen der Simulation (`city.parking`), die Buchtlinien liegen genau an deren Enden, an Einfahrten bleibt der Streifen frei. Autos in der Garage sieht man nicht.
- **Meer und Hafen in der Stadtansicht (07.12.2026):** Hat die Stadt einen Hafen (`port.list`), lädt die Ansicht das Gelände bis zur Reede davor mit (bei großer Fläche mit 8 statt 4 m Rasterweite). Das Wasser ist ein einziges feines Gitter, das der Kamera folgt (nah 1,5 m Maschen, nach außen gröber bis 7 km). Die Wellen sind eine physikalische Simulation nach Tessendorf (Keith, 07.12.2026: „richtige Wellen“): Aus einem JONSWAP-Spektrum, das Windstärke und Windrichtung am Hafen folgt (`weather.at`), rechnet `procgen::sea::Ocean` jedes Bild per FFT zwei Wellenfelder (1200 m und 140 m Kachel, je 128×128), deterministisch aus Startwert und Zeit. Sie gehen als Texturen mit Mip-Stufen an den Shader, der das Gitter damit verschiebt und aus ihren Neigungen die Normalen bildet; im flachen Wasser werden die Wellen kleiner. Schaumkronen entstehen, wo sich die Oberfläche zusammenschiebt (Jacobi-Determinante), dazu Farbe nach Wassertiefe, Licht durch dünne Kämme, eine graue Sturmtönung, Brandung an der Küste und eine Fresnel-Spiegelung des Himmels. Ändert sich der Wind, baut sich der neue Seegang über einige Sekunden auf. Echte Strömungssimulation gibt es nicht. An der Küste steht eine Kaimauer, auf der Reede ankern Containerschiff, Feeder, Schlepper und Fischkutter (Modelle der Asset-Pipeline). Jedes Schiff ist ein starrer Körper mit Masse und Trägheit, den der Auftrieb an zwölf Rumpfpunkten auf denselben Wellen hebt, stampfen und rollen lässt, gedämpft; das Wasser schneidet nie durch einen Rumpf. Die Stadtansicht hat warmes Mittagslicht und ist durchgehend scharf (die frühere Tilt-Shift-Unschärfe entfällt seit 10.12.2026).
- **Prozedurale Welt (Keith, 07.12.2026):** Straßen in vier Größen, Zäune, Hecken, Mauern, Masten, Laternen, Gleise, Felder, Bodendecke, Flüsse und Brücken, Baustellen und Gerüste, Verfall als Überlagerung, Pakete nach DIN-A-Maß und Container entstehen per Code aus dem Welt-Startwert, in Palettenfarben und im Low-Poly-Stil. Dazu kommen die Bodenflächen von Terminals, Bahnhöfen und Flughäfen auf dem 8-m-Raster. Für das Stadtbild entstehen außerdem per Code: Haltelinien, Abbiegepfeile, Parkbuchten und Parkplätze, das Fugenraster der Gehwegplatten, Ampeln an Kreuzungen, Rasen mit Kante, Gartenwege, Terrassen, Teiche und Pools, Füllwände für Keilspalten in geschwungenen Häuserzeilen in der Fassadenfarbe des Nachbarhauses, Dachränder, Klimageräte und Lüfter für Flachdächer sowie Schornsteine aus Ziegel oder Putz für Satteldächer (07.12.2026). Code-Teile haben harte Kanten ohne Fase: Laternen haben kräftige Masten und einen warmen Kopf, Container haben Trapez-Rippen und Türgriffe.
- **HUD (Keith, 07.12.2026, nach einer Vorlage von Keith, in eigener Gestaltung umgesetzt; Keith: „sieht gut aus“, 08.12.2026):** kräftige dunkle und helle Platten mit schräg angeschnittenen Enden, warme Akzente und große Symbole statt schwebender Karten. Links oben der Firmenblock mit rundem Abzeichen, Firmenname, Platz in der Rangliste mit Balken bis zum nächsten Platz und Kontostand (Klick öffnet die Bilanz). Rechts oben die Rangliste, später ergänzt um ein kontextabhängiges Info-Panel. Links unten die Uhr mit Wochentag und den Tempo-Knöpfen. Unten Mitte die Menüleiste mit runden Symbolknöpfen und darunter die Wochen-Zeitleiste, auf der ein Lieferwagen durch die Woche fährt. Palette, Nunito und Phosphor wie überall; Aufbau und IDs in `docs/specs/ui-designsystem.md`.
- **Einwohner auswählen und verfolgen (Keith, 09.12.2026):** Ein Klick auf eine Figur, ein fahrendes oder ein geparktes Auto wählt den Einwohner aus (ein Auto steht für seinen Besitzer). Ausgewählt heißt: ein Ring in Akzentfarbe am Boden, der langsam atmet, und eine Nadel über Kopf oder Dach. Rechts öffnet sich der Dialog „Einwohner“ mit Namen, Gesellschaftsschicht, was er gerade tut, wo er wohnt, wo er arbeitet, eigenem Auto, Paketen mit Firmen und Treue zu Lieferdiensten. „Kamera folgen“ hält die Kamera auf ihm, auch wenn er vom Gehweg ins Auto steigt; im Haus wartet sie an der Tür. Jede eigene Kamerabewegung beendet das Folgen, Esc, das Kreuz oder ein Klick ins Leere hebt die Auswahl auf. Namen sind sprachneutral (Vornamen in `content/worldgen`, Nachnamen aus den Städtesilben) und werden aus Startwert und Einwohner-ID gewürfelt, kosten also weder Speicher noch Spielstand; gerade IDs sind Frauen, passend zu den Figuren. Pakete und Treue zeigt der Dialog als „Noch keine Daten“, bis es Sendungen und Markentreue in der Simulation gibt; es werden keine Werte erfunden. Abfrage `citizen.profile`, Testschnittstelle `world.select`, `world.stats` → `selection`.
- **Anschriften und Hausbewohner (Keith, 09.12.2026):** Jede Straße einer Stadt hat einen Namen aus den Städtesilben, eindeutig in der Stadt; ein Straßenzug geht an einer Kreuzung geradeaus weiter (Knick unter 45°, gleiche Straßenart), sonst beginnt eine neue Straße. Die Endung folgt der Straßenart: Weg, Straße, Allee (englisch Lane, Street, Avenue). Hausnummern zählen vom Anfang der Straße, links ungerade, rechts gerade. Anschriften werden wie die Straßen beim Laden aus dem Startwert gebaut und nicht gespeichert. Der Einwohner-Dialog zeigt Zuhause und Arbeitsplatz als Anschrift („Kaloverstraße 12“, „Bäckerei, Hafenweg 3“). Ein Klick auf ein Haus umrandet es in Akzentfarbe und öffnet den Dialog „Gebäude“: Art, Anschrift, „Bewohner 3 von 4“ (bei Arbeitsstätten Beschäftigte) und die Namen, höchstens sechs, der Rest gezählt; ein Name wählt den Einwohner aus. Figuren und Autos gehen beim Klick vor Häusern. Abfrage `building.profile`, Testschnittstelle `world.select {building}`.
- **Wetter sichtbar (Keith, 07.12.2026):** Wolken ziehen mit dem Wind, Rauch steigt aus Schloten, Regen fällt je nach Niederschlag. Auf hoher See richtet sich der Seegang nach der Windstärke, mit sichtbaren Wellen und Schaumkronen im Sturm. Schiffe heben, stampfen und rollen physikalisch plausibel mit den Wellen: Kleine Boote werden stark bewegt. Große Containerschiffe schaukeln im Sturm ebenfalls sichtbar: Bei Windstärke 10 heben sie sich auf offener See um etwa 6 m und stampfen und rollen um 8 bis 9°. Dafür ist der Seegang für die Optik überhöht, mit 1,6-facher Wellenhöhe und langer Dünung (Keith, 07.12.2026, Werte in `assets/pipeline/procgen.ron`). Wind, Niederschlag und Stürme kommen aus der Simulation, die Darstellung zeigt sie nur.

## Bauabschnitte und Threads

Gebaut wird in Abschnitten, die jeweils spielbar und über die Testschnittstelle prüfbar sind.

1. **Fundament:** Projektstruktur, `sim` mit festem Zeitschritt, Kommandos, Betrieb ohne Fenster, Logs, Selbstprüfungen, Lasttest mit 100.000 Einwohnern.
2. **Erste spielbare Version:** Planet mit einer bespielbaren Heimatstadt, Einwohner mit Tagesplan und Bestellungen, ein Postwagen, Pakete und Briefe, Routenplanung, Aufträge der Staatspost, ein KI-Konkurrent.
3. **Betrieb:** Abholpunkte, Sortierzentrum mit Förderbändern, Fahrzeug-Innenausbau, Personal, Zusatzleistungen.
4. **Wirtschaft:** Firmen mit Lieferketten und Arbeitsplätzen, Händler mit Lager, Aufstieg zwischen Schichten, Stadtwachstum und Lärm.
5. **Region und Welt:** mehrere Städte, Staaten, Vertrauen, Zoll, Fernverkehr per LKW, Bahn, See und Luft, Schmuggel und Scanner.
6. **Wettbewerb:** Preise, Markentreue, Werbung, Kredite, Pleite, Übernahmen.
7. **Mehrspieler:** Server, bis 12 Spieler, Koop, Tempo-Abstimmung, Speichern, KI-Vertretung.
8. **Spätes Spiel und Balancing:** eigene Straßen, Häfen und Flughäfen, Flughäfen als Drehkreuze mit Luftfrachtcontainern (ULD), Disponenten, lernende Balancing-KI.

Eigene Threads pro System: Simulation und Wirtschaft, Spieldesign und Balancing, Planet und Darstellung, Oberfläche, 3D-Modelle mit Meshy, Animation, Netzwerk und Server, KI-Gegner und Balancing-KI, Testschnittstelle, Ton.

## Specs und Frameworks

Die Arbeitsaufträge für die Bau-Threads stehen in [Parcel Planet: Specs und Frameworks](https://claude.ai/artifact/NxVzdGeqsVDApCaPMjJXWz). Acht gemeinsame Frameworks halten das Spiel einheitlich:

- **Art-Style und Modell-Pipeline:** feste Palette mit 34 Farben (Salbeigrün und Tannengrün am 07.12.2026, Flieder und Rosa am 08.12.2026, Ziegel dunkel, Glas dunkel, Sandstein, Terrakotta hell, Gehweg warm und Himmelsflieder am 10.12.2026 ergänzt), 1 Einheit = 1 m, Pivot unten mittig, Polygonbudget je Kategorie, feste Prompt-Vorlage, automatische Prüfung jedes Modells. Die ersten 8 Modelle sind Stilanker.
- **UI-Designsystem:** eigenes UI-Kit auf Bevy UI mit Design-Tokens, festen IDs für jedes Bedienelement und Komponenten-Galerie.
- **Kommandos und Events:** einziger Weg in die Simulation, Grundlage für Netzwerk, KI, Replays und Tests.
- **Content-Daten:** Fahrzeuge, Waren, Gebäude, Bauteile und alle Balancing-Werte als RON-Dateien.
- **Raster-Editor:** ein Editor für Sortierzentren, Filialen, Fahrzeug-Innenräume, Waggons und Frachtterminals.
- **Testschnittstelle und Logs:** JSON-RPC für das Programm ohne Fenster und den Client, Screenshots, Fehlercodes, Absturzberichte.
- **Lokalisierung:** Fluent, ICU4X-Formate, Glossar, Pseudo-Sprache für Layout-Tests.
- **Animation und Audio-Stil:** beides nur über Events ausgelöst, passend zur warmen Optik.

Gebaut wird in drei Wellen. Erste Welle: Fundament, Testschnittstelle, 3D-Modelle mit Meshy, Oberfläche.

## Annahmen und offene Punkte

Diese Punkte sind Vorschläge von Claude und von Keith noch nicht ausdrücklich bestätigt.

- [ ] Rust mit Bevy als Stack.
- [ ] Neue Technik als kaufbare Produkte von Herstellern in der Welt, teils mit staatlicher Genehmigung.
- [ ] Die Gewichtsgrenzen der fünf Paketstufen.
- [ ] Bei Abwesenheit des Empfängers nur zweiter Versuch oder Abholung, keine Abgabe beim Nachbarn.
- [ ] Lagerhaltung und Versand für Händler als spätere Erweiterung.
- [ ] Schmuggler als eigene Akteure in der Welt, entdeckte Pakete bringen Vertrauen.
- [x] Erledigt: Über 100.000 einzeln simulierte Einwohner sind durch den Lasttest vom 07.12.2026 bestätigt.
- [ ] Ob Staaten über Staatspost, Vertrauen und Zoll hinaus weitere Wirkungen haben, etwa Steuern oder Gesetze.

- [ ] Die genaue Kurve, wie stark die Versorgungserwartung des Staates mit dem Marktanteil steigt (Balancing).
- [ ] Ob der Name Parcel Planet frei ist (Markenrecht, Domains, andere Spiele).
- [x] Erledigt: Das Konzept der Weltkugel hat Keith am 07.12.2026 freigegeben. Die neun Fragen hat er nicht einzeln beantwortet, deshalb gelten die Empfehlungen aus docs/konzepte/weltkugel.md.
- [ ] Straßen der Stadtansicht: Bis die Simulation ein Straßennetz hat, leitet der Client die Straßen aus dem 40-m-Raster der Baugrundstücke ab (Straße an jeder Grundstückskante) und baut sie aus dem procgen-Straßenbaukasten (Klasse in `world-style.ron`, vorerst „street“, 12 m). Wege der Einwohner laufen über diese Straßen, zu Fuß auf dem Gehweg.
- [x] Autos und Busse zeigen die Fahrzeugmodelle der Asset-Pipeline, Autos mit Lack je Einwohner, Busse in der Farbe des Betreibers.

- Die Specs hat Keith am 07.12.2026 abgenommen: Figuren leicht überzeichnet, Palette mit 24 Farben, Stilanker gibt Keith frei, Meshy Ultra, Schrift Nunito und Phosphor-Icons, erste Welle startet. Ton- und Musikquellen werden Keith vor der Verwendung mit Lizenz gezeigt.

