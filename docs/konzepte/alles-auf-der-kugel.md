# Konzept: Alles findet auf der Weltkugel statt

Stand 08.12.2026. Online führend: https://claude.ai/artifact/2K4h7Yp3umpbnxJpecKLLx

**Entscheidung (Keith, 08.12.2026):** „nein sie soll auch auf der weltkugel platz einnehmen. alles findet auf der weltkugel statt“. Städte, Grundstücke, Straßen und Fahrzeuge liegen sichtbar auf der Kugel und nehmen dort Platz ein. Es gibt keine getrennten flachen Welten mehr, zwischen denen man umschaltet.

## Kurzfassung

Es gibt nur noch einen Raum: den Planeten. Die Kamera fährt stufenlos vom Orbit bis auf die Straße. Jede Stadt liegt an ihrem Ort auf der Kugel, das Land dazwischen ist sichtbar, und Fernstraßen, Gleise, Schiffe und Flugzeuge bewegen sich über die Kugel.

Gerechnet wird weiter auf der flachen Karte jeder Stadt. Sie ist nur noch ein Messblatt, das auf der Kugel aufliegt, und für den Spieler unsichtbar. Der Client biegt jeden Punkt beim Zeichnen auf die Kugel.

## Stand heute

- Der Planet (350 km Radius) trägt Gelände, Staaten, Städte, Fernnetz. Das Gelände jeder Stadt ist schon ein Ausschnitt des Planeten, kein eigenes.
- Jede Stadt hat eine flache Karte von 16 × 16 km um ihre Mitte (`crates/planet/src/chart.rs`). Die Städte liegen mindestens 70 km auseinander, die Karten überlappen also nie.
- Der Client zeigt immer nur eine Stadt als flache Szene. Zur nächsten Stadt kommt man nur über einen Klick auf die Minimap, dann wird die Szene neu aufgebaut.
- Zwischen den Städten gibt es im Bild nichts: kein Land, keine Fernstraße, keinen Übergang.

## Warum weiter flach rechnen

| Abstand von der Stadtmitte | Kugel liegt unter der Ebene | Maßstabsfehler |
| --- | --- | --- |
| 1 km | 1,4 m | 0,001 % |
| 5 km | 36 m | 0,02 % |
| 8 km (Kartenrand) | 91 m | 0,05 % |

Die Ebene weicht also am Stadtrand sichtbar von der Kugel ab (bis 91 m Höhe), in den Maßen aber nicht. Deshalb gilt: Längen, Winkel, Bauraster, Wegsuche und Fahrzeiten rechnet die Simulation flach und in ganzen Zahlen wie bisher. Die Höhe über der Kugel und die Lage im Raum rechnet der Client beim Zeichnen um. Ein 2-m-Modul bleibt überall 2 m.

Die Alternative, alles direkt in Kugelkoordinaten zu rechnen, würde Stadtgenerierung, Verkehr, Bauraster und alle Spielstände neu verlangen und brächte dem Spieler nichts Sichtbares.

## Was sich ändert

| Bereich | Heute | Neu |
| --- | --- | --- |
| Raum im Client | eine flache Szene je Stadt | ein Planet; alles wird über `Chart::on_sphere` auf die Kugel gelegt, die Szene rechnet relativ zur Kamera, damit bei 350 km nichts zittert |
| Kamera | Stadtkamera, Minimap getrennt | eine Kamera vom Orbit bis zur Straße; „oben“ ist immer weg vom Planetenmittelpunkt |
| Stadtwechsel | Neuaufbau der Szene | hinfahren oder herauszoomen; Städte werden nach Abstand geladen und entladen |
| Land zwischen Städten | fehlt | Geländekacheln der Würfelkugel in Detailstufen, mit Wasser, Wald, Flüssen, Fernstraßen und Gleisen |
| Stadt aus der Ferne | fehlt | Umriss, Straßennetz und Dächer als vereinfachte Stufe, im Orbit Lichter und Name |
| Fernverkehr | nur Daten (`world.network`) | Fahrzeuge fahren sichtbar über die Kugel von Stadt zu Stadt |
| Simulation | Position = Stadtkarte + x, y | bleibt; neu sind Umrechnungen Karte ↔ Kugel und Positionen außerhalb von Städten (Abschnitt des Fernnetzes + Strecke) |
| Bauraster | flache Karte je Stadt und Baufeld | bleibt, die Karte ist nur noch Messblatt; Baufelder außerhalb bekommen ihre Karte wie geplant |
| Minimap | einzige Sicht auf die Kugel | bleibt als Übersicht und Sprungziel |

## Navigation

Vorgabe von Keith (08.12.2026, „so will ich das auch haben mit unserem spiel“): navigiert wird wie in Planetary Annihilation, ein Planet, auf dem man ohne Ladebild vom Orbit bis zum einzelnen Fahrzeug zoomt.

- **Zoom:** Mausrad stufenlos vom Orbit bis auf die Straße, zum Mauszeiger hin. Beim Heranfahren neigt sich die Kamera von senkrecht in die schräge Stadtansicht.
- **Drehen:** Ziehen mit der Maus dreht die Kugel unter dem Zeiger. Je näher die Kamera, desto langsamer, sodass der gegriffene Punkt unter dem Zeiger bleibt. Am Boden wird daraus das gewohnte Verschieben.
- **Pol-Sperre:** Norden bleibt oben, solange sie an ist (Standard). Ohne Sperre dreht die Kugel frei.
- **Strategische Symbole:** Beim Herauszoomen werden Fahrzeuge, Gebäude der Firma, Häfen, Bahnhöfe, Flughäfen und Übergänge zu Symbolen in fester Bildgröße; Städte zu Name und Lichtern.
- **Bild im Bild:** eine zweite kleine Kamera, die man auf einen Ort oder ein Fahrzeug heftet.
- **Springen:** Klick auf eine Meldung oder die Minimap fliegt die Kamera dorthin; gespeicherte Kamerapositionen auf Zifferntasten.

Zoom, Drehen und Pol-Sperre gehören zu Stufe 2, Symbole zu Stufe 3, Bild im Bild und Springen zu Stufe 4.

## Stufen

| Stufe | Inhalt | Bereich | Abnahme |
| --- | --- | --- | --- |
| 1 | Schnittstelle: Lage und Achsen jeder Stadtkarte auf der Kugel, Umrechnung Karte ↔ Kugel, Geländekacheln der Kugel in Detailstufen, Fußabdruck der Stadt als Fläche auf der Kugel | Weltkugel | Abfragen über die Testschnittstelle; Punkt hin und zurück auf 1 m gleich; Kacheln schließen ohne Naht an das Stadtgelände an |
| 2 | Die Stadt liegt gekrümmt auf der Kugel, Kamera stufenlos von der Straße bis in den Orbit, Planet ringsum sichtbar | Spielwelt darstellen | Bilder aus 200 m, 5 km, 50 km und 2.000 km Höhe derselben Fahrt, ohne Schnitt |
| 3 | Land zwischen den Städten mit Fernstraßen, Gleisen, Flüssen, Wald; Städte in der Ferne vereinfacht | Spielwelt darstellen, procgen | Flug von einer Stadt zur Nachbarstadt ohne Ladebild |
| 4 | Alle Städte gleichzeitig vorhanden, Laden nach Abstand; Stadtwechsel über die Minimap wird ein Kameraflug | Spielwelt darstellen, Stadtgenerierung | Speicher und Bildrate im Budget mit 24 Städten |
| 5 | Fernverkehr sichtbar auf der Kugel | Verkehr, Fundament | LKW fährt sichtbar von Stadt A über den Übergang nach Stadt B |

## Was das für die anderen Threads heißt

- **Stadtgenerierung:** nichts am Rechnen. Der Stadtumriss wird als Fläche auf der Kugel gemeldet, damit Umland und Fernstraßen daran anschließen.
- **Spielwelt darstellen:** größter Umbau. Jede Stelle, die heute `WorldFrame::to_scene` nutzt, legt den Punkt künftig auf die Kugel; „oben“ ist die Richtung vom Mittelpunkt weg statt +y.
- **Verkehr:** in der Stadt unverändert. Fahrten zwischen Städten bekommen eine Position auf dem Fernnetz.
- **Grundstückskauf:** unverändert, das Werkzeug arbeitet auf dem Messblatt der Stadt. Der Mauszeiger wird vom Client von der Kugel auf die Karte zurückgerechnet.
- **Bauraster:** bleibt wie beschlossen. Der Satz „eigene flache Karte“ meint ab jetzt das unsichtbare Messblatt, nicht eine eigene Welt.

## Fragen an Keith

1. **Flach rechnen, gekrümmt zeigen.** Die Simulation rechnet je Stadt weiter flach, der Client legt alles auf die Kugel. Empfehlung: ja. Du siehst davon nur die Kugel. Ruht seit dem 08.12.2026: Keith lässt ein Bauraster wie in Dyson Sphere Program planen, das entscheidet diesen Punkt.
2. **Eine Kamera vom Orbit bis zur Straße**, statt Stadtwechsel per Minimap. Entschieden: ja (Keith, 08.12.2026), die Minimap bleibt als Übersicht und Sprungziel.
3. **Planetengröße bleibt 350 km Radius.** Die Krümmung sieht man dann erst ab etwa 20 km Höhe, in der Stadt wirkt der Boden eben. Ein kleinerer Planet würde die Krümmung schon in der Stadt zeigen, aber alle Entfernungen und Fahrzeiten ändern. Empfehlung: 350 km behalten. Ruht seit dem 08.12.2026: Die Planetengröße wird mit dem Bauraster wie in Dyson Sphere Program geprüft.
4. **Land zwischen den Städten zuerst ohne Dörfer und Höfe:** Gelände, Wasser, Wald, Fernstraßen, Gleise. Dörfer und Erzeuger folgen mit dem Bauabschnitt Wirtschaft. Entschieden: ja (Keith, 08.12.2026).
5. **Simuliert werden weiter alle Städte, gezeichnet nur, was nah ist.** Ferne Städte erscheinen vereinfacht. Entschieden: ja (Keith, 08.12.2026), sonst reichen Bildrate und Speicher nicht.
6. **Reihenfolge:** erst die Stadt auf der Kugel mit stufenlosem Zoom (Stufen 1 und 2), dann das Land dazwischen, dann sichtbarer Fernverkehr. Entschieden: ja (Keith, 08.12.2026).
7. **Navigation wie in Planetary Annihilation:** entschieden von Keith am 08.12.2026, siehe Abschnitt Navigation. Die Pol-Sperre ist als Standard an (Keith, 08.12.2026).
