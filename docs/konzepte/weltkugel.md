# Parcel Planet: Konzept Weltkugel

> **Teilweise überholt (10.12.2026).** Dieses Konzept bleibt als Verlauf stehen. Nicht mehr gültig sind die Tabellen der Zoomstufen nach Kamerahöhe und die Stadtabstände von 30 bis 60 km. Es gilt `docs/specs/weltbild.md`.

Stand 07.12.2026. Status: von Keith am 07.12.2026 freigegeben. Die verbindliche Spec ist `../specs/weltkugel.md`.

Online-Fassung: https://claude.ai/artifact/4SN971HM3DqbKGXdE4tVGo

## Kurzfassung

Der Planet wird eine echte Kugel mit 350 km Radius, auf der Kontinente, Klima, Staaten, Städte und Verkehrswege in dieser Reihenfolge aus dem Startwert entstehen. Die wichtigsten Entscheidungen:

- **Größe:** Radius 350 km, Umfang 2.199 km, Oberfläche rund 1,54 Mio. km², davon etwa 32 % Land. Innerhalb der Städte gilt weiter 1 Einheit = 1 m.
- **Aufteilung:** Die Würfelkugel bleibt, bekommt aber feste Maße, eine gleichwinklige Abbildung und eine Nachbarschaftstabelle für alle 12 Kanten und 8 Ecken. Alle Felder werden im Raum abgetastet und sind dadurch von selbst nahtlos.
- **Zwei Ebenen:** Ein Grobraster mit rund 393.000 Zellen von etwa 2,1 km trägt Platten, Höhen, Klima, Flüsse und Staaten. Das feine Gelände bleibt eine reine Funktion aus Grobraster und Rauschen und wird nicht gespeichert.
- **Gelände:** Plattentektonik light erzeugt Kontinente und Gebirge, eine vereinfachte Flusserosion schneidet Täler, Flüsse laufen bergab bis ins Meer oder in einen See.
- **Klima:** Temperatur aus Breitengrad, Höhe und Meeresnähe, Regen aus Windgürteln mit Regenschatten. Daraus folgen die Biome.
- **Staaten:** Sechs Staaten wachsen von ihren Hauptstädten aus und enden an Gebirgskämmen, großen Flüssen und Küsten. Jeder Staat hat ein Leitbiom statt eines einzigen Bioms.
- **Städte:** Jede Stadt liegt auf einer eigenen flachen Karte in echten Metern. Das ist die Schnittstelle zur Stadtgenerierung.
- **Fernverkehr:** Straßen und Gleise suchen sich den billigsten Weg durch Täler und über Pässe, Seewege bündeln sich zu Schifffahrtslinien, Flüge folgen Großkreisen.
- **Darstellung:** Ein Vierbaum je Würfelseite liefert fünf Zoomstufen vom Orbit bis zur Straße. Die Abflachung beim Heranzoomen ergibt sich aus der echten Kugel von selbst.

## Bewertung des Ist-Stands

Der Stand in main ist ein brauchbares Gerüst für eine einzelne Stadt, aber noch kein Planet. Was fehlt oder nicht trägt:

| Punkt | Ist-Stand | Problem |
| --- | --- | --- |
| Planetengröße | Eine Würfelseite hat keine Kantenlänge, es gibt keinen Radius. | Die sechs Seiten sind sechs unendliche Ebenen. Entfernungen zwischen Seiten sind nicht definiert. |
| Lage der Städte | Stadt i liegt auf Seite i mod 6, in einem festen Gitter mit 25 km und 60 km Abstand. | Jede Welt hat dieselbe Anordnung. Der Startwert ändert nur Namen, Biome und Küstenform. |
| Staaten | Landstreifen von rund 14 km Breite um die gerade Linie durch die Städte. | Jeder Staat ist eine eigene Insel. Es gibt keine Kontinente, keine Landgrenzen, keinen Zoll an Straßen und keine Bahn zwischen Staaten. |
| Biome | Biom des Staates, dessen Stadt auf der Seite am nächsten liegt. | Tropen können 60 km neben Nadelwald liegen. Breitengrad, Höhe und Meer spielen keine Rolle. Auch das Meer hat ein Biom. |
| Gelände | Hügelrauschen je Seite, die Seite geht als Salz in das Rauschen ein. | An jeder Würfelkante springt das Gelände. Es gibt keine Gebirgszüge und keine Täler. |
| Flüsse | Zufallsweg von 8 km Länge neben jeder Stadt. | Flüsse folgen nicht dem Gefälle, haben keine Quelle und münden nicht sicher ins Meer. Seen fehlen. |
| Häfen | Nächstes Ufer im Umkreis von 5 km. | Ob die Stelle als Hafen taugt (Bucht, Tiefe), wird nicht geprüft. |
| Wetter | Regionen und Sturmbahnen je Seite, Stürme ziehen geradlinig. | Stürme enden an der Kante. Windrichtung hat keinen Bezug zum Klima. |
| Entfernungen | Manhattan-Abstand auf einer Seite. | Für Fernverkehr unbrauchbar. |

Was bleibt, weil es sich bewährt hat:

- Das Gelände ist eine reine Funktion und wird nicht gespeichert.
- Die Simulation rechnet nur mit ganzen Zahlen.
- Alle Werte stehen in content/worldgen und content/biomes.
- Der Meeresspiegel liegt bei Höhe 0, Häfen stehen im Spielstand.
- Die Biom-Dateien mit Streuobjekten, Windbereich und Regenneigung werden weiterverwendet.
- Der Straßen- und Grundstücksgenerator der Städte bleibt und bekommt nur andere Eingaben.

## Planetengröße und Maßstab

Der Radius ist 350 km. Keith hat das am 07.12.2026 entschieden: Ein Flugzeug soll mit 100 km/h etwa einen Spieltag für eine Umrundung brauchen und das schnellste Verkehrsmittel bleiben. Die erste Fassung dieses Konzepts hatte 150 km empfohlen; damit wäre das Flugzeug bei einem Tag je Umrundung langsamer als ein LKW gewesen. Die Klimagürtel sind jetzt rund 150 km breit, eine Stadt ist aus dem Orbit noch etwa 4 Pixel groß.

| Größe | Wert bei Radius 350 km |
| --- | --- |
| Umfang | 2.199 km |
| Weiteste Entfernung (halber Umfang) | 471 km |
| Oberfläche | rund 1,54 Mio. km² |
| Land bei 32 % | rund 493.000 km² |
| Kante einer Würfelseite | 549,8 km |
| Staat | bis 40.000 km² bebaubare Fläche, der Rest ist Wildnis |
| Abstand der Städte im Staat | 70 bis 160 km |
| Abstand der Hauptstädte | mindestens 200 km |
| Höchste Berge | 2.500 m |

Begründung (die Werte der ersten Fassung für 150 km stehen in der Versionsgeschichte):

- **Flächenbedarf:** Eine Stadt mit 10.000 Einwohnern belegt etwa 3 km². Sechs Staaten mit je bis zu 40.000 km² bebaubarer Fläche belegen höchstens die Hälfte der rund 493.000 km² Land, der Rest ist Wildnis und Raum für Fernverkehr.
- **Krümmung:** Aus 2 km Höhe liegt der Horizont 37 km entfernt, die Krümmung ist in jeder Fernsicht sichtbar. In einer Stadt fällt der Boden 2 km von der Mitte nur um 6 m ab, die Stadt wirkt flach.
- **Sichtbarkeit:** Füllt der Planet den Bildschirm, ist eine Stadt von 3 km Breite etwa 4 Pixel groß. Städte brauchen in der Orbitansicht deshalb ein Symbol oder einen Lichtfleck.
- **Berge:** 2.500 m sind 0,7 % des Radius. Auf der Erde sind es 0,14 %. Gebirge sind dadurch schon aus dem Orbit als Relief zu sehen, was zum stilisierten Planeten passt.

Reisezeiten bei reiner Fahrt. Eine Spielstunde dauert bei Normaltempo 30 Sekunden.

| Strecke | Entfernung | Fahrzeug und Tempo | Spielzeit | Echtzeit bei Normaltempo |
| --- | --- | --- | --- | --- |
| Nachbarstadt im Staat | 100 km | LKW, 70 km/h | 1 h 25 min | 43 s |
| Quer durch einen Staat | 250 km | LKW, 70 km/h | 3 h 35 min | 1 min 47 s |
| Quer über einen Kontinent | 700 km | Zug, 80 km/h | 8 h 45 min | 4 min 23 s |
| Quer über einen Kontinent | 700 km | LKW, 70 km/h | 10 h | 5 min |
| Nachbarkontinent über See | 600 km | Schiff, 25 km/h | 24 h | 12 min |
| Weitester Seeweg mit Umwegen | 1.400 km | Schiff, 25 km/h | 56 h | 28 min |
| Weitester Flug | 1.100 km | Flugzeug, 100 km/h | 11 h | 5 min 30 s |

Die Tempi für Schiff und Flugzeug sind bewusst niedriger als in der Wirklichkeit, so wie die Schiffe bewusst kürzer sind. Zusammen mit Fahrplan, Umschlag und Zoll ergeben sich die Laufzeitklassen des Spiels: am selben Tag im Staat, am nächsten Tag auf dem Kontinent und per Luft, zwei bis drei Tage über See. Alle Tempi sind Werte in content/vehicles.

Der Radius ist ein Wert in content/worldgen, alle anderen Maße leiten sich daraus ab. Für schnelle Tests gibt es einen Miniplaneten mit 25 km Radius und zwei Städten.

## Kugelaufteilung und nahtlose Kanten

Die Würfelkugel mit sechs Seiten bleibt, weil sie zum bestehenden Code passt und jede Zelle mit ganzen Zahlen in konstanter Zeit findet. Sie bekommt vier Ergänzungen.

1. **Feste Maße.** Jede Seite hat eine Kantenlänge von einem Viertel des Umfangs. Eine globale Position ist die Seite plus zwei ganze Zahlen mit 2²² Schritten je Kante, also rund 6 cm Auflösung.
2. **Gleichwinklige Abbildung.** Die Seitenkoordinate wird als Winkel gelesen und über den Tangens auf den Würfel gelegt. Die größte Zelle ist dann 1,41-mal so groß wie die kleinste. Bei der einfachen Abbildung wäre es das 5,2-Fache. Der Tangens kommt aus einer Tabelle mit ganzen Zahlen.
3. **Nachbarschaftstabelle.** Eine Tabelle mit 24 Einträgen sagt für jede Seite und Kante, welche Seite anschließt und wie die Achsen dort gedreht sind. Jede Nachbarabfrage läuft über diese eine Funktion. An den acht Ecken treffen drei statt vier Zellen zusammen, dort fehlt ein Diagonalnachbar.
4. **Felder im Raum.** Rauschen wird nicht mehr je Seite berechnet, sondern am Punkt im Raum. Zwei Punkte, die auf der Kugel nebeneinander liegen, bekommen ähnliche Werte, egal auf welcher Seite sie liegen.

Die Pole liegen in der Mitte von zwei gegenüberliegenden Seiten. Die acht Ecken liegen dadurch auf etwa 35° Breite.

Verworfene Alternativen:

| Aufteilung | Grund für die Ablehnung |
| --- | --- |
| Längen- und Breitengrade | Die Zellen werden zu den Polen hin beliebig schmal, die Pole selbst sind Sonderfälle. |
| Sechseckkugel aus dem Ikosaeder | Zwölf Fünfecke und aufwendige Adressierung. Lohnt nur, wenn das Spiel auf Kacheln stattfindet, und das tut es nicht. |
| Zufällige Punkte mit Voronoi-Zellen | Organische Zellen, aber die Dreiecksvermessung braucht Gleitkomma mit heiklen Vergleichen. Das gefährdet gleiche Welten auf allen Plattformen. |

Neben der globalen Position gibt es die **lokale Karte**: eine flache Ebene in echten Metern, die an einem Ankerpunkt die Kugel berührt und nach Norden ausgerichtet ist. Jede Stadt und jede Anlage außerhalb (Flughafen, Bergwerk, Dorf) hat eine solche Karte. Bis 10 km vom Anker ist der Längenfehler kleiner als 0,1 %. Eine Stadt darf damit auch auf einer Würfelkante oder Ecke liegen, ohne dass der Stadtgenerator etwas davon merkt. Gebäude, Grundstücke und Einwohner speichern ihre Position als Karte plus Meter, so wie heute Seite plus Meter.

Strecken zwischen Karten laufen nur über das Fernverkehrsnetz. Die Länge einer Strecke ist die Summe ihrer kurzen Sehnen im Raum.

Nachweise für nahtlose Kanten:

- Die Nachbarschaft ist symmetrisch: Wer von A nach B geht und zurück, landet wieder in A, für alle Randzellen.
- Der Höhenunterschied zwischen Nachbarzellen ist über Kanten hinweg nicht größer als im Inneren der Seiten.
- Eine Wegsuche findet Routen, die jede der 12 Kanten kreuzen und an jeder der 8 Ecken vorbeiführen.
- Flüsse, Staatsgrenzen, Straßen und Sturmbahnen dürfen Kanten kreuzen. Ein Testplanet erzwingt je einen Fall.

## Gelände: Kontinente, Gebirge, Flüsse und Seen

Das Gelände entsteht in zwei Ebenen. Das Grobraster hat 256 × 256 Zellen je Seite, also 393.216 Zellen von 0,65 bis 0,92 km Kantenlänge. Es wird beim Start der Partie einmal berechnet und im Arbeitsspeicher gehalten. Das feine Gelände ist wie bisher eine reine Funktion des Ortes.

**Platten.** 10 bis 14 Startpunkte werden mit Mindestabstand auf der Kugel verteilt. Von ihnen aus wachsen die Platten über eine Warteschlange mit verrauschten Kosten, sodass die Ränder unregelmäßig werden. Platten werden der Größe nach zu Kontinentalplatten erklärt, bis der Landanteil erreicht ist. Jede Platte dreht sich um eine eigene Achse durch den Planetenmittelpunkt.

**Plattenränder.** An jeder Grenze zwischen zwei Platten ergibt die Differenz der Bewegungen, ob die Platten zusammenstoßen, auseinanderdriften oder aneinander vorbeigleiten:

| Rand | Ergebnis |
| --- | --- |
| Kontinent stößt auf Kontinent | Hochgebirge auf beiden Seiten |
| Ozean stößt auf Kontinent | Küstengebirge an Land, Tiefseegraben davor |
| Ozean stößt auf Ozean | Inselbogen |
| Kontinent reißt auseinander | Grabenbruch mit länglichem See |
| Ozean reißt auseinander | flacher Rücken unter Wasser |
| Platten gleiten vorbei | Hügelkette |

**Höhen.** Die Grundhöhe kommt von der Plattenart. Die Hebung fällt mit dem Abstand zum Plattenrand ab. Dazu kommen verzerrtes Rauschen im Raum für das Innere der Kontinente und die Küstenform sowie zwei bis fünf Vulkaninseln. Der Meeresspiegel wird danach so gelegt, dass der Landanteil genau stimmt.

**Erosion und Flüsse.** Auf dem Grobraster laufen diese Schritte:

1. Senken werden gefüllt, sodass jede Landzelle einen Abfluss hat. Große Senken in feuchtem Klima bleiben als Seen mit Auslauf erhalten.
2. Jede Zelle entwässert in ihren tiefsten Nachbarn.
3. Der Regen aus dem Klimaschritt wird flussabwärts aufsummiert.
4. Wo viel Wasser bei viel Gefälle fließt, wird Höhe abgetragen. Acht Durchläufe schneiden Täler und lassen Kämme stehen.
5. Zellen mit genug Abfluss sind Flüsse. Sie werden von der Mündung aufwärts als Linienzüge mit Breite gespeichert. Je Kontinent bleiben die größten Flusssysteme.

Flüsse sind damit Teil der Welt und nicht mehr Teil der Stadt. Im feinen Gelände bekommen sie Mäander, senken ihr Bett ab und behalten ihre Ufer wie bisher.

**Feines Gelände.** Die Höhe an einem Punkt ist die geglättete Grobhöhe plus Detailrauschen, dessen Stärke vom Biom und von der Hangneigung abhängt, minus Flussbett. Küste, Strand und Schelf folgen aus der Höhe relativ zum Meeresspiegel und nicht mehr aus dem Abstand zur Städtelinie.

### Flüsse und Ufer als Form im Gelände

Vorgabe von Keith (07.12.2026): Flüsse und Uferbereiche sollen auf der Karte physisch sichtbar sein und nicht nur ein bisschen Textur.

- **Flussbett:** Jeder Fluss ist ein Linienzug mit Breite, Tiefe und Wasserspiegel je Stützpunkt. Das feine Gelände zieht entlang des Linienzugs ein Trapezprofil ab: Sohle, zwei Böschungen, Uferkante. Die Wasserfläche ist ein eigenes Band unter der Uferkante. Breite und Tiefe wachsen mit der Wurzel der Wassermenge, vom Bach (4 m breit, 0,5 m tief) bis zum Strom (120 m breit, 5 m tief).
- **Aue:** Neben dem Bett liegt ein flacher Streifen in der zwei- bis vierfachen Flussbreite, im Gebirge schmal, in der Ebene breit. Er ist feucht, trägt Auwald oder Wiese und gilt für Städte nur eingeschränkt als bebaubar.
- **Mäander:** In flachem Gelände schwingt der Linienzug seitlich aus, im Gebirge bleibt er gestreckt. Die Schwingung kommt aus Rauschen entlang der Lauflänge und ist damit deterministisch.
- **Ufer von Meer und Seen:** Die Uferzone wird nach Neigung geformt. Flach: Strand mit sanftem Übergang unter Wasser. Mittel: Flachufer mit Schilfgürtel. Steil: Kliff mit Felsfuß. Unter Wasser fällt der Grund als Schelf weiter ab, damit Häfen Tiefe haben.
- **Eine Quelle für alle:** Die Höhenabfrage der Welt enthält Bett und Ufer bereits. Straßen, Brücken, Stadtgenerator und Darstellung fragen dieselbe Funktion, deshalb passt eine Brücke immer zur Uferkante. Die fertigen Flussbänder und Brücken aus `crates/procgen` zeichnen das Wasser und die Bauwerke.
- **Prüfung:** Der Wasserspiegel liegt überall unter beiden Uferkanten und steigt flussabwärts nie an.

## Klima und Biome

Das Klima wird je Grobzelle aus Breitengrad, Höhe und Meeresnähe berechnet. Das Biom folgt aus Temperatur und Regen.

- **Temperatur:** am Äquator warm, zu den Polen kälter, je 1.000 m Höhe 6,5 °C weniger. An der Küste gemildert, im Inneren der Kontinente extremer.
- **Wind:** drei Gürtel je Halbkugel. Bis 30° Breite Ostwind, bis 60° Westwind, darüber wieder Ostwind.
- **Regen:** Die Luft nimmt über dem Meer Feuchte auf und zieht mit dem Wind über das Land. Steigt das Gelände, regnet sie stärker ab. Hinter dem Gebirge liegt ein Regenschatten. Am Äquator regnet es zusätzlich, um 30° Breite liegt ein Trockengürtel.

| Biom | Bedingung | Bewohnbar |
| --- | --- | --- |
| Tropisch | warm und feucht | ja |
| Trocken | wenig Regen | ja |
| Gemäßigt | mild, mittlerer Regen | ja |
| Nordisch | kühl | ja |
| Gebirge | oberhalb der Baumgrenze, die zum Pol hin sinkt | in Tälern |
| Eis | sehr kalt, Polkappen und Gletscher | nein |

Die fünf bewohnbaren Biome sind die bestehenden. Neu ist nur Eis als unbewohnte Fläche. Biomgrenzen werden im feinen Gelände über 2 bis 5 km mit Rauschen verzahnt, damit keine Kante im Bild steht.

Das Wetter nutzt dasselbe Klima: Der übliche Wind kommt aus dem Windgürtel, die Regenneigung aus dem Biom der Zelle. Sturmzellen ziehen auf Großkreisen über das Meer und kreuzen Würfelkanten ohne Sonderfall.

## Staaten, Städte und Ressourcen

Staaten entstehen aus der Landschaft: Zuerst werden die besten Siedlungsplätze gesucht, dann wachsen die Staaten von ihren Hauptstädten bis an natürliche Grenzen.

**Eignung.** Jede Landzelle bekommt einen Wert für Besiedlung: flach, mildes Klima, nah an Fluss oder Küste, kein Eis, kein Hochgebirge.

**Hauptstädte.** Sechs Hauptstädte werden mit mindestens 200 km Abstand gewählt. Zuerst wird für jedes der fünf bewohnbaren Biome der beste Platz gesucht, die sechste Hauptstadt nimmt den besten übrigen Platz. So kommt jedes Biom mindestens einmal als Leitbiom vor.

**Grenzen.** Alle Staaten wachsen gleichzeitig von ihrer Hauptstadt aus. Der Weg in die nächste Zelle kostet mehr, je steiler es ist, und viel mehr über einen großen Fluss oder eine Meerenge. Jeder Staat wächst, bis er seine Zielgröße an besiedelbarem Land hat. Grenzen liegen dadurch auf Gebirgskämmen, an Flüssen und an Küsten. Land, das kein Staat erreicht, bleibt Wildnis ohne Staatspost: Polkappen, Hochgebirge, Wüsten und ferne Inseln.

**Leitbiom.** Ein Staat hat ein Leitbiom, das den größten Teil seiner Fläche prägt, und darf kleinere Zonen anderer Biome enthalten. Ein gemäßigter Staat kann also einen Gebirgszug an der Grenze haben.

**Städte.** Je Staat werden vier Städte gesetzt. Die Hauptstadt steht schon. Jede weitere Stadt nimmt den Platz mit der höchsten Eignung, der 30 bis 60 km von den vorhandenen Städten entfernt liegt. Mindestens eine Stadt je Staat liegt an einer geschützten Bucht und bekommt einen Hafen. Jeder Platz muss genug flaches Land für die Stadt samt Reserve haben, sonst wird er verworfen.

**Einwohner.** Innerhalb eines Staates sinkt die Größe mit dem Rang: Die Hauptstadt ist am größten, die vierte Stadt am kleinsten. Die Summe ist für alle Staaten gleich, wie es das Design verlangt.

**Rohstoffe als Standortfaktoren.** Vorkommen folgen aus Geologie und Klima statt aus einer festen Liste je Biom. Sie legen nur fest, wo welche Industrie sitzt:

| Rohstoff | Wo die Industrie dazu sitzt |
| --- | --- |
| Erz | an Gebirgen aus Plattenkollision |
| Stein | Hügel und Bergland |
| Öl | flache Becken und Schelf, vor allem im Trockenen |
| Sand | Küsten, Flussläufe, Wüste |
| Ton | Flussniederungen |
| Holz | bewaldete Zonen: gemäßigt, nordisch, tropisch |
| Getreide | gemäßigte Ebenen mit mittlerem Regen |
| Milch | Weideland: gemäßigt und Gebirgstäler |
| Obst | warm und feucht |

Ein Staat hat die Ressourcen, die auf seinem Gebiet vorkommen. Seine bevorzugte Industrie wird wie bisher aus den Industrien gewählt, deren Rohstoffe er selbst hat. Erzeuger stehen an den Vorkommen im Umland und sind über Landstraßen angebunden. Rohstoffe sind nur Standortfaktoren: Sie bestimmen, welche Industrie wo sitzt und welche Sendungen sie verschickt. Rohstoffe werden nie als Fracht bewegt. Sendungen sind ausschließlich Pakete und Briefe. Container sind nur ein Hilfsmittel, um Pakete gebündelt effizienter zu transportieren (Keith, 07.12.2026).

**Gültigkeit.** Eine Welt wird nur angenommen, wenn alle Bedingungen erfüllt sind. Sonst wird mit demselben Startwert und dem nächsten Versuchszähler neu erzeugt.

- Zwei oder drei Kontinente tragen Staaten.
- Mindestens zwei Staaten teilen eine Landgrenze, mindestens ein Staat ist nur über See und Luft erreichbar.
- Jedes der fünf Biome ist Leitbiom mindestens eines Staates.
- Jeder Staat hat mindestens einen Hafen, mindestens zwei Ressourcen und eine passende Industrie.
- Jede Ressource kommt in mindestens einem Staat vor, keine in allen.
- Besiedelbares Land und Einwohner der Staaten weichen höchstens 15 % voneinander ab.

## Fernverkehrsachsen und Häfen

Die Verkehrswege entstehen aus dem Gelände: Eine Wegsuche findet den billigsten Weg, und weil vorhandene Trassen billiger sind als neue, bündeln sich die Wege zu Achsen.

| Verkehr | Netz | Kosten der Wegsuche | Knoten |
| --- | --- | --- | --- |
| Straße | Alle Städte eines Kontinents sind verbunden. Zuerst das kürzeste Gesamtnetz, dann zusätzliche Strecken, wo der Umweg mehr als 50 % beträgt. | Länge, Steigung im Quadrat, Brücken über Flüsse, Rabatt auf vorhandenen Straßen | Stadtzufahrten, Grenzübergänge mit Zoll |
| Bahn | Städte ab einer Mindestgröße, dünner als die Straße, ein bis zwei Ringschlüsse je Kontinent | wie Straße, aber höchstens 2,5 % Steigung und große Bögen | Bahnhöfe |
| See | Verbindungen zwischen allen Häfen über tiefes Wasser | Länge, Abstand zur Küste, kein Eis, Rabatt auf vorhandenen Linien | Häfen |
| Luft | Großkreise zwischen Flughäfen, kein Netz nötig | keine | Flughäfen |

- **Zweck:** Auf allen Achsen reisen nur Pakete und Briefe. Im Fernverkehr werden sie in Containern gebündelt. Häfen, Bahnhöfe und Flughäfen sind die Orte, an denen diese Bündel umgeschlagen werden.
- **Natürliche Achsen:** Küstenebenen, Flusstäler und Pässe ergeben sich aus der Wegsuche. Der tiefste Sattel zwischen zwei Tälern wird zum Pass, eine Meerenge zur Schifffahrtsstraße.
- **Häfen:** Eine Küstenzelle taugt als Hafen, wenn das Wasser davor tief genug ist und im Umkreis von 3 km viel Land liegt, die Stelle also in einer Bucht oder Flussmündung geschützt ist.
- **Flughäfen:** Hauptstädte und große Städte bekommen einen Flughafen 5 bis 10 km außerhalb auf flachem Land. Die Bahn liegt in der üblichen Windrichtung. Der Abstand begrenzt den Lärm in der Stadt.
- **Grenzübergänge:** Nur der LKW verzollt am Grenzübergang der Straße; je Landgrenze gibt es ein bis drei feste Übergänge. Bahn, Schiff und Flugzeug verzollen am Ziel, also im Zielbahnhof, Hafen oder Flughafen (Keith, 07.12.2026, Staatenkonzept Frage 7).
- **Simulation:** Ein Fahrzeug im Fernverkehr ist ein Ereignis mit Abfahrt und Ankunft auf einer Strecke bekannter Länge. Es kostet keine Rechenzeit je Tick. Die Darstellung errechnet seine Position auf der Strecke.

## Darstellung von Orbit bis Straße

Jede Würfelseite ist ein Vierbaum aus Geländestücken mit 64 × 64 Feldern, die sich beim Heranzoomen vierteln. Von der ganzen Seite bis zu 1,8 m Feldgröße sind es elf Stufen.

| Zoomstufe | Kamerahöhe | Sichtbar |
| --- | --- | --- |
| Orbit | über 350 km | Globus mit Biomfarben und Relief, Wolken, Lichtsaum der Atmosphäre, Staatsgrenzen und Namen, Schiffs- und Fluglinien, Städte als helle Flecken |
| Kontinent | 70 bis 350 km | Flüsse als Bänder, Straßen und Gleise als Linien, Stadtflächen, Symbole für Häfen und Flughäfen |
| Region | 5 bis 30 km | feines Gelände, Wald als Baumgruppen, Felder, Straßen mit Breite, Städte als vereinfachte Blöcke |
| Stadt | 300 m bis 5 km | einzelne Gebäude, Straßen aus dem Baukasten, Streuobjekte, Fahrzeuge |
| Straße | unter 300 m | Einwohner, Markierungen, Laternen, alle Details |

- **Abflachen ohne Trick:** Weil der Planet eine echte Kugel ist, sieht er aus der Nähe von selbst flach aus. Die Kamera wechselt nur stufenlos von der Sicht auf den Planetenmittelpunkt zur schrägen Sicht mit dem örtlichen Lot als Oben.
- **Genauigkeit:** Bei 350 km Abstand vom Mittelpunkt löst eine einfache Gleitkommazahl nur 3 cm auf, was in Bewegung als Zittern sichtbar wäre. Die Darstellung rechnet deshalb relativ zur Kamera. Die Positionen selbst bleiben ganze Zahlen.
- **Geländestücke:** Arbeiter-Threads berechnen sie aus der Geländefunktion, ein Zwischenspeicher hält die zuletzt gebrauchten. Übergänge zwischen Stufen werden überblendet.
- **Städte in der Ferne:** Je Häuserblock ein zusammengefasstes Modell, darüber nur noch die Stadtfläche als Textur.
- **Karten-Einfärbungen:** Wohlstand, Versorgung und die anderen Einfärbungen kommen als Textur je Geländestück aus Abfragen an die Simulation.
- **Wasser:** Das Meer ist eine Kugelschale auf Höhe 0. Küstenabstand und Tiefe liefert die Welt, die Optik gehört dem Wasser-Thread.

## Determinismus und Leistung

Gleicher Startwert, gleicher Generatorstand und gleiche Inhalte ergeben auf jedem Rechner dieselbe Welt, Bit für Bit.

- **Nur ganze Zahlen:** Winkel, Tangens, Wurzel und Rauschen laufen über Tabellen und Ganzzahlrechnung, wie im Rest der Simulation.
- **Eigener Zufallsstrom je Schritt:** Platten, Höhen, Klima, Staaten, Städte und Verkehr ziehen aus getrennten Strömen. Eine Änderung an einem Schritt verschiebt die anderen nicht.
- **Feste Reihenfolge:** Zellen werden nach Nummer bearbeitet, Warteschlangen lösen Gleichstände über die Zellnummer. Parallel laufen nur Schritte, deren Ergebnis nicht von der Reihenfolge abhängt.
- **Versuchszähler:** Erfüllt eine Welt die Gültigkeitsbedingungen nicht, zählt der Generator den Versuch hoch. Der Zähler steht im Log.
- **Generatorstand:** Der Spielstand speichert den Startwert und eine Prüfsumme des Planeten; der Planet wird beim Laden neu erzeugt. Der Stadtplan liegt dagegen im Spielstand und wird nicht neu berechnet. Passt die Prüfsumme beim Laden nicht, meldet das Spiel den Fehler, statt eine andere Welt zu zeigen.
- **Prüfung:** Feste Prüfsummen für zehn Startwerte laufen auf macOS, Linux und Windows.

Leistungsziele. Die Werte sind Schätzungen und werden mit dem Prototyp gemessen.

| Größe | Ziel |
| --- | --- |
| Grobraster erzeugen, Standardplanet | unter 2 s auf einem Kern |
| Miniplanet für Tests (25 km Radius, 40 × 40 Zellen je Seite) | unter 50 ms |
| Arbeitsspeicher des Grobrasters | unter 8 MB |
| Geländeabfrage an einem Punkt | unter 200 ns |
| Höhenraster eines Baufensters (16 m Raster, 6 × 6 km) | unter 0,5 MB, bei Bedarf berechnet |
| Tickdauer der Simulation | unverändert, Fernverkehr läuft über Ereignisse |
| Sichtbare Geländestücke | höchstens 400, zusammen unter 1,5 Millionen Dreiecke |

Neue Abfragen der Testschnittstelle: Übersicht der Welt mit Radius, Landanteil, Staaten und Gültigkeitsprüfung; Ausschnitt des Grobrasters; Route und Länge zwischen zwei Städten je Verkehrsart. Neue Selbstprüfungen: Jeder Fluss endet im Meer oder in einem See; jede Stadt liegt auf Land mit zulässiger Neigung; jeder Staat hat einen Hafen; alle Städte eines Kontinents sind über Straßen verbunden.

## Schnittstelle zur Stadtgenerierung

Die Welt übergibt jeder Stadt einen Bauplatz mit flacher Karte, die Stadt gibt ihr Straßennetz und ihre Anschlusspunkte zurück. Der Stadtgenerator sieht nie die Kugel. Die Schnittstelle ist mit dem [Konzept der Stadtgenerierung](https://claude.ai/artifact/NXBqaXJKqx4BXcBRbqEhW9) abgestimmt (07.12.2026).

Grundlagen:

- **Koordinaten:** ganzzahlige Dezimeter auf der Karte. Die Umrechnung zwischen Karte und Welt ist eine Funktion der Welt.
- **Karte und Baufenster:** Die Karte ist der Koordinatenraum mit 4 bis 8 km Radius. Gerechnet wird nur im Baufenster, dessen Radius aus der Ziel-Einwohnerzahl folgt (etwa 2 bis 3 km). Die Formel steht in content/worldgen, damit Welt und Stadt denselben Wert nutzen.
- **Wachstum:** Wächst die Stadt, fordert sie einen Erweiterungsring von 250 m an. Die Welt füllt das Raster dafür nach und setzt die Zufahrten nach außen fort.

Die Welt liefert je Stadt:

| Angabe | Inhalt |
| --- | --- |
| Stammdaten | Nummer, Name, Staat, Hauptstadt ja oder nein, Ziel-Einwohnerzahl, eigener Zufallsstrom |
| Karte | Anker auf der Kugel (Stadtkoordinate), Nordrichtung, Radius der Karte, Radius des Baufensters |
| Gelände | Höhenraster mit 16 m, nur im Baufenster gefüllt, dazu eine Punktabfrage für Höhe, Bodentyp und Neigung |
| Wasser | Küstenlinie, Flüsse und Seen als Linienzüge. Flusslinien tragen die Breite je Stützpunkt und die Fließrichtung. Wasserkanten werden nur aus diesen Linienzügen abgeleitet, nicht aus dem Raster. |
| Zufahrten | Für jede Fernstraße: Punkt am Rand des Baufensters, Richtung, Klasse und Zielstadt. Die Strecke bis zur Nachbarstadt gehört der Welt. |
| Gleis | Linienzug des Gleises durch die Karte |
| Hafen | Uferabschnitt für die Kaimauer und Richtung zur See, falls die Stadt einen Hafen hat |
| Umfeld | Biom, Temperatur, Regen und übliche Windrichtung |
| Zusage | Die bebaubare Fläche im Baufenster ist mindestens das 1,6-Fache des Bedarfs. Bebaubar heißt: Neigung bis 25 %, trocken, mit Uferabstand. |

Die Stadt gibt zurück:

| Angabe | Inhalt |
| --- | --- |
| Straßen und Grundstücke | wie heute, in Dezimetern der Karte |
| Marktpunkt | Der Markt darf bis zu 300 m von der Stadtkoordinate abrücken |
| Anschlusspunkte | Wo die Hauptstraßen die Zufahrten aufnehmen und wo das Hafengelände liegt |
| Bahnhof | Bahnhofsblock und Anschlusspunkt. Die Stadt setzt den Bahnhof an das Gleis der Welt, auf ein gerades, flaches Stück von mindestens 300 m, 400 bis 900 m vom Markt entfernt. |
| Stadtfläche | Umriss der geplanten Stadt samt Umlandgürtel, damit Fernstraßen außen herumgeführt und ferne Ansichten gezeichnet werden können |
| Geländeänderungen | Eingeebnete Flächen als Vielecke mit Zielhöhe. Die Welt legt sie als Überlagerung auf das Gelände, auch für den Client. |

Regeln:

- Die Stadt hängt nur von ihrem Bauplatz und den Inhalten ab. Städte können deshalb parallel und in beliebiger Reihenfolge erzeugt werden.
- Die Stadt ändert kein Gelände außerhalb ihrer Karte.
- Die Hauptstraßen laufen zu den Zufahrten, nicht mehr zu den zwei nächsten Städten.
- Die Welt führt das Gleis so durch die Karte, dass im Abstand von 400 bis 900 m zur Stadtkoordinate ein gerades, flaches Stück von mindestens 300 m liegt.
- Dörfer und Einzelhöfe zwischen den Städten gehören zur Welt.
- Ablauf: Welt bis zu den Bauplätzen, dann alle Städte, dann schließt die Welt die Fernwege an die Anschlusspunkte an.

## Algorithmus in Pseudocode

```text
erzeuge_welt(startwert, inhalte, einstellung):
    für versuch in 0..16:
        welt = versuche(startwert, versuch, inhalte, einstellung)
        wenn gültig(welt): gib welt zurück
    Fehler "keine gültige Welt"

versuche(startwert, versuch, inhalte, einstellung):
    z = zufallsströme(startwert, versuch)          # ein Strom je Schritt
    raster = grobraster(seiten = 6, zellen = 256)

    # 1 Platten
    keime = punkte_mit_mindestabstand(z.platten, anzahl = 10..14)
    platte[] = wachse_gleichzeitig(keime, kosten = 1 + rauschen)
    art[] = größte Platten zu Kontinent, bis Flächenanteil >= landanteil
    drehung[] = zufällige Achse und Geschwindigkeit je Platte

    # 2 Höhen
    für jede Grenzzelle c mit Nachbar n auf anderer Platte:
        druck = (bewegung(n) - bewegung(c)) · richtung(c -> n)
        hebung[c] = tabelle(art[c], art[n], druck)
    abstand[] = breitensuche_von(Grenzzellen)
    höhe[] = grundhöhe(art) + hebung_der_nächsten_grenze * abfall(abstand)
           + rauschen_im_raum(z.höhen) + vulkaninseln(z.höhen)
    meeresspiegel = quantil(höhe, 1 - landanteil);  höhe -= meeresspiegel

    # 3 Klima
    für jede Zelle:
        temperatur = warm_am_äquator(breite) - 6,5 °C je 1000 m + meereseinfluss
        wind = gürtel(breite)
    feuchte[] = 0
    wiederhole 24-mal, Zellen in Windrichtung:
        feuchte[c] = feuchte[luv(c)] + (Meer ? verdunstung : 0)
        regen[c] = feuchte[c] * (grundanteil + steigung_gegen_wind(c))
        feuchte[c] -= regen[c]

    # 4 Wasser und Erosion
    wiederhole 8-mal:
        fülle_senken(höhe)                          # jede Zelle hat Abfluss
        ziel[c] = tiefster Nachbar
        abfluss[] = summiere regen flussabwärts
        höhe[c] -= k * wurzel(abfluss[c]) * gefälle(c)
    seen = große gefüllte Senken in feuchtem Klima
    flüsse = verfolge von Mündungen aufwärts, wo abfluss > schwelle
    biom[] = tabelle(temperatur, regen, höhe)

    # 5 Staaten und Städte
    eignung[] = flach * klima * (nah an Fluss oder Küste)
    hauptstädte = je Biom bester Platz, dann beste übrige; Abstand >= 200 km
    staat[] = wachse_gleichzeitig(hauptstädte,
                  kosten = 1 + steigung + fluss + meerenge,
                  halt bei zielgröße an besiedelbarem Land)
    für jeden Staat, bis 4 Städte:
        platz = beste eignung im Staat, 30..60 km von Städten, genug Bauland
        hafen = beste geschützte Bucht in Reichweite, falls vorhanden
    einwohner = rangfolge je Staat, Summe je Staat gleich
    vorkommen = geologie(platten, höhe) + klima(biom);  erzeuger an Vorkommen

    # 6 Verkehr
    straßen = kürzestes Gesamtnetz je Kontinent + Abkürzungen bei Umweg > 50 %
              jede Strecke = wegsuche(kosten = länge + steigung² + brücke - bestand)
    gleise  = wie Straßen, dünner, Steigung <= 2,5 %
    seewege = wegsuche über tiefes Wasser zwischen Häfen, mit Rabatt auf Bestand
    flughäfen = flaches Land 5..10 km vor großen Städten

    # 7 Städte und Anschluss
    für jede Stadt (parallel): plan = stadtgenerator(bauplatz(stadt))
    schließe Fernwege an die Anschlusspunkte der Pläne an
    gib welt zurück

gelände_an(punkt):                                   # reine Funktion
    grob = glätte(höhe der 4 nächsten Grobzellen)
    fein = rauschen_im_raum(punkt) * stärke(biom, neigung)
    bett = flussbett(nächster Fluss) + änderungen der Stadt
    gib höhe = grob + fein - bett, boden = tabelle(biom, höhe, neigung, ufer)
```

## Umsetzungsstufen

Jede Stufe ist über die Testschnittstelle prüfbar und lässt das Spiel lauffähig.

1. **Prototyp des Grobrasters.** Ein eigenständiger Generator für die Schritte 1 bis 5 mit Kartenbild als Ausgabe. Zehn Startwerte werden als Bilder vorgelegt, Erzeugungszeit und Gültigkeitsquote gemessen. Erst danach wird das Spiel angefasst.
2. **Kugelkoordinaten.** Globale Position, Nachbarschaftstabelle, Tangenstabelle, Rauschen im Raum, lokale Karte. Die bestehende Position aus Seite und Metern wird zur Position aus Karte und Metern.
3. **Gelände.** Die Geländefunktion liest Grobraster und Flüsse der Welt. Der Küstenstreifen entlang der Städtelinie und die Zufallsflüsse je Stadt entfallen.
4. **Staaten, Städte, Ressourcen.** Die neue Platzierung ersetzt das Gitter. Die Einstellungen für Standard, Test und Lasttest werden angepasst, Replays und Spielstände der Tests neu aufgezeichnet.
5. **Fernverkehrsnetz.** Straßen, Gleise, Seewege, Häfen, Flughäfen und Grenzübergänge samt Abfragen.
6. **Darstellung.** Vierbaum, Kamera und Zoomstufen im Client.
7. **Wetter auf der Kugel.** Windgürtel und Sturmbahnen auf Großkreisen.

## Fragen an Keith und ihre Antworten

Keith hat das Konzept am 07.12.2026 freigegeben, ohne die Fragen einzeln zu beantworten. Deshalb gilt bei jeder Frage die Empfehlung, bis Keith etwas anderes sagt.

1. **Planetengröße.** Soll der Standardplanet 150 km Radius haben, mit bewusst langsamen Schiffen (20 km/h) und Flugzeugen (350 km/h)? Empfehlung war: ja. **Antwort von Keith (07.12.2026): Radius 350 km, Flugzeug 100 km/h**, damit eine Umrundung etwa einen Spieltag dauert und das Flugzeug das schnellste Verkehrsmittel bleibt.
2. **Leitbiom statt ein Biom je Staat.** Darf ein Staat neben seinem Leitbiom kleinere Zonen anderer Biome haben? Empfehlung: ja. Sonst lassen sich Biome nicht aus dem Klima ableiten, und Gebirge an Grenzen wären unmöglich.
3. **Zahl der Staaten und Städte.** Sechs Staaten mit je vier Städten auf zwei oder drei Kontinenten, davon mindestens ein Inselstaat? Empfehlung: ja. Das ergibt 24 Städte, Platz für 12 Spieler und sowohl Landgrenzen als auch reine Seeverbindungen.
4. **Wildnis.** Darf es Land ohne Staat geben (Polkappen, Hochgebirge, Wüste)? Empfehlung: ja. Die Staaten bleiben dadurch gleich groß, und die Welt wirkt natürlicher.
5. **Ressourcen aus Geologie und Klima.** Sollen Vorkommen aus Gebirgen, Becken und Klima folgen statt aus einer festen Liste je Biom? Empfehlung: ja, mit der Zusage, dass jede Ressource mindestens einmal vorkommt.
6. **Tageszeit.** Eine Weltzeit für alle Städte oder Zeitzonen je Staat? Empfehlung: zuerst eine Weltzeit, mit einer Beleuchtung der Orbitansicht, die nur Optik ist. Zeitzonen wären reizvoll für den Nachtflug, verdoppeln aber den Aufwand bei Tagesplänen und Fahrplänen.
7. **Welt im Spielstand.** Reicht es, Startwert, Versuchszähler, Generatorstand und Prüfsumme zu speichern? Empfehlung: ja. Ein Spielstand aus einem älteren Generatorstand lädt dann nur mit dem dazu passenden Spiel. **Stand der Umsetzung (07.12.2026):** Die Welt kommt aus dem Startwert, der Stadtplan liegt im Spielstand.
8. **Ländliche Erzeuger und Dörfer.** Sollen Bergwerke, Höfe und Dörfer eigene kleine Karten im Umland bekommen? Empfehlung: ja, aber erst mit dem Bauabschnitt Wirtschaft.
9. **Prototyp zuerst.** Soll als Erstes der Prototyp des Grobrasters mit zehn Kartenbildern gebaut werden, bevor das Spiel angefasst wird? Empfehlung: ja. Erst die Bilder zeigen, ob Kontinente, Staaten und Flüsse so aussehen wie gewünscht.

## Quellen

Die Quellen wurden per Websuche bestätigt, aber nicht im Volltext neu geprüft. Die Zahlen zu Reisezeiten, Flächen und Leistung sind eigene Rechnungen und Schätzungen.

- Plattentektonik auf der Kugel: Red Blob Games, [Planet generation](https://www.redblobgames.com/x/1843-planet-generation), 2018. Vorbild dafür: Experilous, Procedural Planet Generation, 2014.
- Hebung und Flusserosion: Cordonnier u. a., [Large Scale Terrain Generation from Tectonic Uplift and Fluvial Erosion](https://www.cs.purdue.edu/homes/bbenes/papers/Cordonier16CGF.pdf), Eurographics 2016.
- Senken füllen: Barnes, Lehman, Mulla, [Priority-Flood](https://arxiv.org/abs/1511.04463), Computers & Geosciences 2014.
- Verzerrung der Würfelabbildungen (5,20 linear, 1,41 Tangens, 2,08 quadratisch): Google S2, Tabelle im Quelltext, zum Beispiel [gis-tools, s2/coords.rs](https://docs.rs/gis-tools/latest/src/gistools/geometry/s2/coords.rs.html).
- Gleichwinklige Würfelkugel: Ronchi, Iacono, Paolucci, The Cubed Sphere, Journal of Computational Physics 124, 1996.
- Staatsgrenzen, die an Kämmen und Flüssen enden, und Städte nach Eignung: Martin O'Leary, [Generating fantasy maps](https://github.com/mewo2/terrain), 2016; Azgaar, [Fantasy Map Generator](https://github.com/Azgaar/Fantasy-Map-Generator).
- Straßen als billigster Weg mit Steigung, Flüssen und Brücken: Galin u. a., [Procedural Generation of Roads](https://perso.liris.cnrs.fr/egalin/Articles/2010-roads.pdf), Eurographics 2010; Galin u. a., [Authoring Hierarchical Road Networks](https://www.cs.purdue.edu/homes/bbenes/papers/Galin11CGF.pdf), 2011.
- Geländestücke mit stufenlosem Übergang: Strugar, [CDLOD](https://github.com/fstrugar/CDLOD), 2010.
- Rechnen relativ zur Kamera in Bevy: [big_space](https://github.com/aevyrie/big_space). Die Suche zeigt Unterstützung bis Bevy 0.17. Für Bevy 0.20 ist das vor der Umsetzung zu prüfen, sonst wird die Verschiebung selbst gebaut.
