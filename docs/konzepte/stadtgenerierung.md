# Stadtgenerierung: Konzept und Algorithmus

> **Teilweise überholt (10.12.2026).** Dieses Konzept bleibt als Verlauf stehen. Nicht mehr gültig sind Straßen ohne Raster, Ring auf der Stadtmauer, Kreisplätze, Fassadenfamilien und der Formenkanon mit Fase neben Meshy-Häusern. Es gilt `docs/specs/weltbild.md`.

Stand: 07.12.2026. Status: von Keith am 07.12.2026 freigegeben, die Empfehlungen zu den neun Fragen gelten als seine Antworten; Arbeitsauftrag in `docs/specs/stadtgenerierung.md`. Führend ist das Online-Dokument https://claude.ai/artifact/NXBqaXJKqx4BXcBRbqEhW9, diese Datei ist der Abzug davon. Planbilder liegen in `docs/konzepte/bilder/`, die Wegwerf-Skizze in `tools/prototypes/stadtkonzept/skizze.py`.

## Kurzfassung

Städte entstehen künftig vom Gelände her und in Blöcken: erst die Wege, dann ein Netz, das brauchbare Blöcke ergibt, dann Häuserzeilen, die jeden Block lückenlos umschließen. Der erste Generator stempelt dagegen Rechtecke an wachsende Straßen und kann deshalb weder geschlossene Zeilen noch Höfe, Plätze oder Uferbögen liefern.

Die wichtigsten Entscheidungen:

- **Gerüst aus billigsten Wegen:** Hauptstraßen suchen ihren Weg über das Gelände, umgehen Hügel, queren den Fluss an der schmalsten Stelle und gabeln sich am Markt.
- **Nebennetz aus einem Richtungsfeld:** Ufer, Höhenlinien, Hauptstraßen und Plätze geben die Straßenrichtung vor. Daraus entstehen Uferzeilen, Hangzeilen und Ringe um Plätze von selbst, mit echten Bögen statt Knicken.
- **Der Block ist die Grundeinheit:** Jede Fläche zwischen Straßen wird vollständig in Parzellen und Hof oder Garten geteilt. Häuser stehen auch in der Kurve Haus an Haus; Keile schließt die vorhandene Füllwand.
- **Fünf Stadttypen aus Daten:** Dorf, Kleinstadt und Stadt als Größen, Hafen und Hang als Merkmale der Lage.
- **Zonen nach Weg statt Luftlinie:** Dichte Bebauung zieht sich entlang der Hauptstraßen und am Wasser, zum Rand hin werden die Grundstücke größer und grüner.
- **Wachstum als Reihenfolge:** Der Plan steht fest, Baustellen und Verfall bewegen nur Zustände. Geplante Blöcke sehen bis zur Bebauung wie Felder mit Feldwegen aus, das ergibt den weichen Stadtrand.
- **Ein Stil:** Fassadenfamilien Klinker, Putz und mediterran je Biom und Viertel, alle erzeugten Teile aus einer Palette und einem Formenkanon.

Eine Prototyp-Skizze belegt, dass Richtungsfeld und Blockumlauf das Zielbild tragen. Umgesetzt wird nach Freigabe in sieben Stufen durch den Fundament-Thread; neun Fragen an Keith stehen am Ende.

## Bewertung des bestehenden Generators

Der Generator in main (`crates/sim/src/streets.rs`, Stand da370fa) ist ein brauchbares technisches Fundament, erzeugt aber noch kein europäisches Stadtbild. Sein Kernproblem: Er kennt keine Blöcke. Straßen wachsen als Linien, und Grundstücke werden als Rechtecke an den Straßenrand gestempelt. Alles, was Keith sich wünscht (Haus an Haus, viele Häuser pro Block, Höfe, Plätze, Uferzeilen), ist aber eine Eigenschaft des Blocks.

Grundlage der Bewertung: der Quelltext, die Werte in `content/worldgen/default.ron` und sechs ausgegebene Stadtpläne (Test `dump_city_plans`, Startwert 5, Städte mit 1.800 bis 7.300 Einwohnern). Eine Stadt mit mehr als 7.300 Einwohnern habe ich nicht angesehen.

Seit der Bewertung ist in main ein weiterer Stand dazugekommen (d335561): Reihenhäuser und Eckhäuser füllen die Zentrumsparzellen, Rathaus und Kirche stehen am Markt, und die Blöcke im Zentrum sind länger. Das verbessert die Zeilen, ändert aber nichts am Befund, weil die Parzellen weiter gestempelt werden.

![Ist-Stand: Stadt mit 7.272 Einwohnern aus dem bestehenden Generator](bilder/ist-generator-stadt-7272.png)

*Ist-Stand: Stadt mit 7.272 Einwohnern aus dem bestehenden Generator (Startwert 5).*

### Was bleibt

- Ganzzahlig in Dezimetern, deterministisch, eigener Zufallsstrom je Stadt.
- Schnell: Die ganze Welt mit 100.000 Einwohnern in 20 Städten entsteht in 266 ms (Lasttest-Bericht vom 07.12.2026).
- Straßen schließen sich zu Maschen statt zu Sackgassen-Bäumen (Anschlussregeln nach Parish und Müller).
- Brücken über Flüsse, Abstand zu Wasser und Küste, Straßenklassen Gasse, Straße, Hauptstraße.
- Grundstücke mit Vorgarten, Hausfenster, Doppelhaushälften, Eckparzellen und Reserve für Wachstum.
- Abfragen `city.streets` und `city.plots`, Gebäude sind fest an Grundstücke gebunden.

### Was dem Zielbild im Weg steht

| Befund | So sieht es im Plan aus | Ursache |
| --- | --- | --- |
| Keine Blöcke | Häuserzeilen im Zentrum sind Bruchstücke von 2 bis 5 Häusern, dazwischen Lücken, Keile und ungenutzte Blockinnenflächen | Rechtecke werden entlang der Straße gestempelt, wer zuerst kommt, gewinnt (`cut_plots`, `plot_fits`) |
| Kurven zerreißen die Zeile | Gerade dort, wo eine Straße schwingt, fächern die Rechtecke auf oder fallen weg | Jede Parzelle richtet sich einzeln am Straßenstück aus, es gibt keine Regel für Keile |
| Knicke statt Kurven | Straßen sind Linienzüge aus 30-m-Stücken mit Knicken bis 24 Grad | Es gibt keine Bögen; der Straßenbaukasten in procgen arbeitet aber mit Geraden und Bögen mit Radius |
| Gelände nur lokal | Hauptstraßen sind fast gerade Speichen, sie umgehen keinen Hügel | Die Kosten gelten nur für den nächsten Schritt, es gibt keine Wegsuche über die ganze Strecke |
| Zentrum als Kreisscheibe | Dichte Bebauung endet an einer Kreislinie bei 35 % des Radius | Zone ist nur „zentral ja/nein“ nach Luftlinie |
| Platz als Kreisverkehr | Ein Kreis von 22 m Radius mit Achteck-Ring, alle Hauptstraßen starten dort | Der Platz ist kein Block mit Platzwänden, Kirche und Rathaus haben keine eigenen Grundstücke am Platz |
| Parks als Kreise | Ein runder Fleck neben der Stadt | Park ist ein Kreis mit Zufallslage, kein Block im Netz |
| Wachstum in Kreisringen | Die Stadt wächst als Scheibe, unabhängig von Straßen, Hang und Ufer | Stufe = Luftlinie zur Mitte in 100-m-Bändern |
| Kein Weiterwachsen | Ist die Reserve verbraucht, gibt es keinen Platz mehr | Der Plan wird einmal für einen festen Radius erzeugt; reicht er nicht, wird bis zu zehnmal komplett neu und größer gewürfelt |
| Viele Stummel | Gassen enden frei, Kreuzungen liegen teils 8 m auseinander, spitze Winkel | Keine Regeln für Mindestwinkel und Knotenabstand |
| Ein Stadttyp | Dorf, Hafenstadt und Hangstadt unterscheiden sich nur in der Größe | Einziger Schalter ist die Schwelle von 4.000 Einwohnern |
| Nutzung ohne Lage | Die dichtesten Gebäude nehmen die Grundstücke nächst der Mitte, auch Werkstätten und Büros | Zuteilung nach Dichte, nicht nach Zone, Straße oder Nachbarschaft |

### Folgerung

Die Straßen-Wachstumsregeln nachzuschärfen reicht nicht. Das Zielkonzept dreht die Reihenfolge um: erst das Gelände lesen, dann ein Netz legen, das Blöcke mit brauchbarer Form erzeugt, dann die Blöcke lückenlos in Parzellen teilen. Aus dem bestehenden Code bleiben die Ganzzahl-Geometrie, das Suchraster, die Anschlussregeln, die Hausplatzierung und die Tests.

## Recherche: wie gewachsene Städte ihre Straßen anlegen

Gewachsene Städte folgen keinem Plan, aber wenigen festen Gewohnheiten. Jede davon lässt sich als Regel in den Generator übernehmen.

| Beobachtung an gewachsenen Städten | Regel im Generator |
| --- | --- |
| Die Wege sind älter als die Häuser. Eine Stadt entsteht an einem Übergang: Furt, Brücke, Hafen, Wegekreuz, Hangfuß. | Zuerst die Fernwege über das Gelände legen, dann den Kern an ihren Treffpunkt setzen, nicht umgekehrt. |
| Wege nehmen den bequemsten Verlauf: am Hang entlang der Höhenlinie, im Tal am Fluss, über den Fluss an der schmalsten Stelle und im rechten Winkel. | Hauptwege als billigster Weg mit Kosten für Steigung, Kurve und Brücke (Galin). |
| Trampelpfade bündeln sich: Wer in dieselbe Richtung will, nutzt den vorhandenen Weg mit. So entstehen Gabelungen vor der Stadt statt eines Sterns in der Mitte. | Vorhandene Wege sind bei der Wegsuche billiger (Emilien: Wiederverwendung von Straßen). |
| Der Markt ist eine Aufweitung der Hauptstraße oder das Dreieck an einer Gabelung. Kirche und Rathaus stehen am Rand des Platzes. | Plätze sind Blöcke oder Straßenaufweitungen mit Platzwänden, keine Kreise. |
| Jede neue Straße schließt eine neue Stelle auf kürzestem Weg an das Netz an. Das ergibt Einmündungen im rechten Winkel und leichte Bögen (Barthelemy und Flammini). | Nebenstraßen münden als T ein. Vierarmige Kreuzungen bleiben selten, gegenüberliegende Einmündungen sind versetzt. |
| Parzellen sind schmale, tiefe Streifen mit dem Haus an der Straße (in England burgage plot). Wächst die Stadt, werden sie geteilt und nach hinten bebaut. | Schmale Fronten von 6 bis 10 m im Kern, Hof oder Garten dahinter, spätere Verdichtung auf derselben Parzelle. |
| Im dichten Kern stehen die Häuser geschlossen um einen gemeinsamen Hof (Blockrandbebauung). | Der Block wird am Rand lückenlos bebaut, die Mitte bleibt Hof. |
| Wachstum läuft zuerst entlang der Ausfallstraßen, dann füllen sich die Zwickel. | Wachstumsreihenfolge nach Weg über das Netz und Lage an der Hauptstraße, nicht nach Luftlinie. |
| Am Wasser läuft eine Uferstraße mit Häuserzeile parallel zum Ufer, Gassen stehen senkrecht dazu. | Ufer und Küste geben dem Netz die Richtung vor (Chen: Randfeld). |
| Am Hang laufen Straßen auf den Höhenlinien, verbunden durch kurze steile Gassen und Treppen. Häuser stehen in Terrassen. | Die Höhenlinie gibt die Richtung vor (Chen: Höhenfeld), Querverbindungen dürfen steil und schmal sein. |
| Dörfer haben wenige Grundformen: Straßendorf (zwei Zeilen an einer Straße), Angerdorf (um eine Grünfläche mit Teich), Haufendorf (dicht und unregelmäßig). | Dorfformen als eigene Stadttypen mit eigenen Werten. |

### Algorithmen im Vergleich

| Verfahren | Idee | Stärke | Schwäche für unser Ziel | Rolle im Zielkonzept |
| --- | --- | --- | --- | --- |
| [Parish und Müller 2001](https://cgl.ethz.ch/Downloads/Publications/Papers/2001/p_Par01.pdf) | Straßen wachsen Stück für Stück, globale Ziele schlagen vor, lokale Regeln korrigieren | Schließt Maschen, einfach, schnell | Blockformen sind Zufall, Winkel beliebig | Anschlussregeln bleiben (kreuzen, an Knoten anschließen, einmünden) |
| [Chen u. a. 2008](https://www.sci.utah.edu/~chengu/street_sig08/street_project.htm) | Ein Richtungsfeld gibt an jedem Punkt zwei senkrechte Straßenrichtungen vor. Straßen sind Stromlinien. Das Feld entsteht aus Mustern (radial um einen Punkt), Ufern, Höhenlinien und Rauschen | Blöcke werden fast immer vierseitig mit geschwungenen Seiten: ideal für Häuserzeilen. Ufer-, Hang- und Kreisplatz-Muster fallen direkt heraus | Rein angewendet wirkt es wie eine geplante Vorstadt | Kern des Nebenstraßennetzes |
| Galin u. a. 2010/2011 | Straße als billigster Weg mit Kosten für Steigung, Krümmung, Wasser | Straßen umgehen Hügel und suchen Brückenstellen | Nur für einzelne Trassen | Hauptstraßen und Wege ins Umland |
| [Emilien u. a. 2012](https://perso.liris.cnrs.fr/egalin/Articles/2012-villages.pdf) | Dörfer: Häuser suchen sich Plätze nach Interessenkarten (Nähe zu Nachbarn, Kirche, Straße, Wasser, passende Hangneigung), jede neue Stelle wird ans Netz angeschlossen, Wege werden wiederverwendet | Genau unser Fall „Dorf im Gelände“, erklärt Fischerdorf und Bergweiler | Für große Städte zu locker | Standortwahl des Kerns, Dörfer, Höfe im Umland |
| [Barthelemy und Flammini 2008](https://arxiv.org/abs/0708.4360) | Neue Zentren werden auf kürzestem Weg ans Netz angeschlossen | Erzeugt die typischen T-Einmündungen und Bögen ohne Plan | Keine Geländeregeln, keine Hierarchie | Regel für Einmündungen und für das Auffüllen des Kerns |
| Vanegas u. a. 2012 | Blöcke in Parzellen teilen: am Rand entlang (jede Parzelle hat Straßenfront) oder durch wiederholtes Halbieren | Lückenlose Parzellen mit garantiertem Straßenzugang | Nichts Wesentliches | Parzellierung |
| Weber u. a. 2009, Beneš u. a. 2014 | Stadt wächst über die Zeit, Verkehr zwischen Kernen treibt neue Straßen | Passt zu sichtbarem Wachstum | Aufwendige Verkehrssimulation | Nur das Prinzip: Wachstum als Reihenfolge über einem stabilen Plan |
| [Townscaper](https://boristhebrave.com/docs/sylves/1/articles/tutorials/townscaper.html) (Stålberg) | Unregelmäßiges, entspanntes Viereck-Raster | Sehr charmant | Raster kennt weder Gelände noch Hauptstraßen | Nicht verwendet |
| [Watabou](https://watabou.itch.io/medieval-fantasy-city-generator) | Stadt aus Voronoi-Vierteln | Hübsche Mittelalter-Karten | Laut Autor bewusst willkürlich, Zellen folgen keinem Gelände | Nur die Idee der Viertel |

Geprüft habe ich im Volltext Parish und Müller, Chen, Emilien und Barthelemy. Galin, Vanegas, Weber und Beneš konnte ich heute nicht öffnen; ihre Beschreibung stammt aus den Zusammenfassungen und aus meinem Wissen über die Arbeiten.

### Schluss aus der Recherche

Kein einzelnes Verfahren liefert das Zielbild. Das Konzept kombiniert drei: billigste Wege für das Gerüst, ein Richtungsfeld für das Nebennetz und blockweise Parzellierung. Das Richtungsfeld ist die wichtigste Neuerung. Die drei Motive aus Keiths Vorbildern (Häuserzeile im Uferbogen, Ring um den Brunnen, Terrassen am Hang) sind genau seine drei Grundmuster.

## Ablauf und Stadttypen

Eine Stadt entsteht in neun Schritten. Jeder Schritt ist eine reine Funktion aus Startwert, Standort und Werten in `content/worldgen`, rechnet ganzzahlig in Dezimetern und hat einen eigenen Zufallsstrom.

1. **Standortkarte:** Raster mit 16 m Zellen um die Stadt: Höhe, Neigung, Abstand zu Wasser und Küste, Baugrund ja oder nein.
2. **Typ und Anker:** Stadttyp bestimmen, Marktpunkt, Brückenstelle, Hafenpunkt und Kirchhügel festlegen.
3. **Gerüst:** Hauptstraßen als billigste Wege vom Markt zu den Ausgängen, dazu Uferstraße und Ring.
4. **Richtungsfeld:** Aus Gerüst, Ufer, Höhenlinien, Plätzen und Rauschen.
5. **Nebennetz:** Straßen und Gassen als Stromlinien des Feldes, mit Anschluss- und Abbruchregeln, geglättet zu Geraden und Bögen.
6. **Blöcke:** Flächen zwischen den Straßen finden, einstufen, zu große teilen, zu kleine zu Plätzen machen, Parks und Sonderblöcke wählen.
7. **Parzellen:** Jeden Block lückenlos teilen, passend zu seiner Zone.
8. **Belegung:** Gebäudetyp, Modell und Fassadenfamilie je Parzelle.
9. **Reihenfolge und Umland:** Wachstumsrang je Straße und Parzelle, Felder, Höfe und Wege vor der Stadt.

### Stadttypen

Ein Stadttyp ist eine Größenklasse plus Lagemerkmale. Hafenstadt und Hangstadt sind also keine eigenen Größen, sondern Merkmale, die zu jeder Klasse dazukommen können. Die Typen stehen als Daten in `content/worldgen/town_types.ron`.

| Typ | Wann | Gerüst | Kern | Zonen | Besonderes |
| --- | --- | --- | --- | --- | --- |
| Dorf | unter 1.500 Einwohner | Eine Durchgangsstraße, höchstens ein Abzweig | Kein geschlossener Kern. Form aus dem Startwert: Straßendorf (zwei Zeilen an der Straße), Angerdorf (Straße teilt sich um eine Grünfläche mit Teich) oder Haufendorf (kurze krumme Gassen um die Kirche) | Dorfkern mit Höfen und kleinen Häusern, sonst Einzelhäuser mit großem Garten | Kirche oder Kapelle, Dorfladen, Felder beginnen direkt hinter den Gärten |
| Kleinstadt | 1.500 bis 6.000 | Zwei bis vier Hauptstraßen, die sich am Markt gabeln | Marktplatz als Aufweitung oder Dreieck, zwei bis sechs geschlossene Blöcke | Kern, Reihenhausring, Vorstadt mit Gärten | Rathaus und Kirche am Markt, ein Park |
| Stadt | über 6.000 | Drei bis sechs Hauptstraßen, Ringstraße auf der Linie der alten Stadtmauer | Unregelmäßige Altstadt innerhalb des Rings, dichte Blockränder außen davor | Altstadt, Blockrandviertel, Reihenhausring, Vorstadt, Gewerbe am Rand | Grünanlage auf Teilen des Rings, Kreisplätze wo Hauptstraßen den Ring kreuzen, mehrere Plätze und Parks |
| Hafenstadt (Merkmal) | Hafen vorhanden oder Küste näher als 600 m am Markt | Uferstraße parallel zur Kaikante, Hauptstraße vom Markt zum Hafen | Markt rückt zum Wasser, Kern streckt sich am Ufer entlang | Hafenviertel mit Speichern und Arbeiterhäusern, bunte Uferzeile | Gassen senkrecht zum Wasser, Platz am Kai, Hafenbecken bleibt frei für das Frachtterminal |
| Hangstadt (Merkmal) | Mittlere Neigung im Baugebiet über 8 % | Hauptstraße steigt in Kehren, Straßen folgen den Höhenlinien | Kern auf einem Absatz oder Sattel, Kirche am höchsten Punkt | Zeilen nur auf einer Straßenseite oder gestuft, Gärten als Terrassen | Treppenwege als Abkürzung, Stützmauern, Aussichtsplatz |

Ein weiteres Merkmal ist die Flussquerung: Liegt ein Fluss im Baugebiet, sucht das Gerüst die schmalste Stelle für die Brücke, und beide Ufer bekommen eine Uferstraße.

### Zonen

Die Zone einer Parzelle hängt nicht von der Luftlinie zur Mitte ab, sondern vom Lagewert: dem Weg über das Straßennetz zum Markt, verkürzt an Hauptstraßen und Uferstraßen. Dadurch streckt sich dichte Bebauung fingerförmig entlang der Hauptstraßen und am Wasser, wie in echten Städten.

| Zone | Bebauung | Grundstück | Grün |
| --- | --- | --- | --- |
| Kern | Geschlossene Zeile, 3 bis 5 Geschosse, Läden im Erdgeschoss an Markt und Hauptstraße | 6 bis 10 m breit, 16 bis 22 m tief, Haus an der Gehwegkante | Gemeinsamer Hof, einzelne Bäume, Plätze |
| Ring | Reihenhäuser in Gruppen von 4 bis 8, dazwischen Durchgänge | 6 bis 8 m breit, 24 bis 30 m tief, Vorgarten 2 bis 4 m | Schmaler Garten hinter jedem Haus |
| Vorstadt | Doppelhäuser und freistehende Häuser | 12 bis 22 m breit, 26 bis 36 m tief, Vorgarten 4 bis 6 m | Garten mit Rasen, Terrasse, Schuppen, Hecke |
| Dorf | Höfe und kleine Häuser, locker und leicht verdreht | 16 bis 30 m breit, tief bis zum Feld | Obstwiese, Gemüsegarten |
| Gewerbe | Werkstätten, Lager, Fabriken | Große Parzellen an Hauptstraße, Bahn oder Hafen | Wenig, Baumreihe zur Straße |
| Hafen | Speicher, Hafenbüro, Arbeiterzeilen | Wie Kern, aber einfacher | Kaum |

## Netzaufbau

Das Netz entsteht in zwei Ebenen: ein Gerüst aus wenigen Hauptstraßen, die das Gelände lesen, und ein Nebennetz, das sich an Gerüst, Ufer und Hang ausrichtet. Kurven sind echte Bögen mit Radius, keine Knicke.

### Standortkarte und Anker

```
standortkarte(stadt):
  raster = Quadrat um die Stadtmitte, Kante 2 × Ausbauradius + 400 m, Zellen 16 m
  je Zelle: hoehe_dm, neigung_promille, abstand_wasser_m, abstand_kueste_m
  baugrund = kein Wasser, Uferabstand eingehalten, neigung <= 250 ‰

anker(stadt, karte):
  bruecke = schmalste Flussstelle im Umkreis von 400 m um die Mitte, beide Ufer Baugrund
  hafen   = gespeicherter Hafenpunkt der Stadt (falls vorhanden)
  markt   = beste Zelle im Umkreis von 300 m nach Punkten:
            + flach, + trocken, + nah an bruecke oder hafen (60 bis 150 m, nicht direkt daran),
            + viel Baugrund im Umkreis von 200 m
  kirche  = höchste flache Stelle im Umkreis von 120 m um den markt
```

Der Markt wandert also von der abstrakten Stadtmitte an die Stelle, an der eine Stadt wirklich entstanden wäre. Die Stadtmitte der Simulation (Koordinate der Stadt) bleibt unverändert.

### Gerüst: Hauptstraßen als billigste Wege

```
geruest(stadt, karte, anker):
  ziele = Richtungen zu den Nachbarstädten und zum Hafen (wie heute `towards`),
          aufgefüllt bis zur Zahl des Stadttyps in die größten Lücken
  für jedes ziel, nächstes zuerst:
    ausgang = Punkt auf dem Rand der Standortkarte in Richtung ziel
    weg = billigster_weg(markt, ausgang)        # A* auf dem 16-m-Raster, 16 Richtungen
    netz += weg

  kosten je Schritt = länge × (1 + neigung² × hang_faktor)
                    + richtungswechsel × kurven_faktor
                    + brücke: nur senkrecht zum Fluss, nur bis bridge_max_m, hoher Festpreis
                    × 0,4 wenn die Zelle schon eine Straße trägt   # Wege bündeln sich
  verboten: Meer, neigung über der Grenze der Straßenklasse (Hauptstraße 8 %)

  uferstrasse: wo Fluss oder Küste im Baugebiet liegen, eine Straße im festen Abstand
               zur Uferkante (Kaibreite 6 bis 12 m), auf beiden Flussufern
  ring (nur Typ Stadt): geschlossene Straße im Abstand kern_radius um den Markt,
               als billigster Rundweg durch 8 Stützpunkte, weicht Wasser und Steilhang aus
  kreisplatz: wo eine Hauptstraße den Ring kreuzt und außerhalb des Kerns an Knoten
               mit 4 Armen, wenn 16 m Radius frei sind; höchstens so viele wie der Typ erlaubt
```

Weil vorhandene Straßen billiger sind, laufen zwei Fernwege ein Stück gemeinsam und gabeln sich erst vor der Stadt. Am Markt treffen sich deshalb zwei oder drei Straßen in einer Gabel, kein Stern aus sechs Speichen.

### Richtungsfeld

Das Feld gibt an jedem Punkt eine Hauptrichtung vor; die zweite Straßenrichtung steht senkrecht darauf. Es ist die gewichtete Summe aus Grundmustern (nach Chen u. a.), gespeichert als zwei Ganzzahlen je Rasterzelle.

| Grundmuster | Richtung | Gewicht | Ergibt |
| --- | --- | --- | --- |
| Hauptstraße | parallel zur nächsten Hauptstraße | stark, fällt über 150 m ab | Parallelstraßen und rechtwinklige Einmündungen |
| Ufer | parallel zur Uferlinie | stark, fällt über 200 m ab | Uferzeilen, Gassen senkrecht zum Wasser |
| Höhenlinie | quer zum Gefälle | wächst mit der Neigung | Hangzeilen, Straßen ohne Steigung |
| Platz | Kreise um den Platz | sehr stark, fällt über 90 m ab | Platzwand, sternförmige Zufahrten |
| Ring | parallel zum Ring | mittel | Altstadtgassen folgen der Mauerlinie |
| Rauschen | Drehung um bis zu ±12 Grad, im Kern ±20 Grad | weiche Felder von 300 m | Leichtes Schwingen, nichts ist ganz gerade |

```
richtungsfeld(p):
  (a, b) = Σ gewicht_i(p) × (cos 2θ_i(p), sin 2θ_i(p))     # Summe in Festkomma
  θ = ½ × winkel(a, b) + rauschen(p)
```

### Nebennetz: Stromlinien mit Regeln

```
nebennetz(stadt, feld, geruest):
  warteschlange = Startpunkte entlang aller Gerüststraßen, sortiert nach Lagewert
  solange Startpunkte da sind:
    (p, familie) = nächster Startpunkt           # familie: längs oder quer zum Feld
    wenn eine Straße derselben Familie näher ist als abstand(familie, zone(p)): weiter
    linie = verfolge(p, familie)
    netz += linie
    neue Startpunkte: seitlich im Blockabstand und auf der Linie für die Querfamilie

verfolge(p, familie):
  gehe in 8-m-Schritten der Feldrichtung nach, in beide Richtungen, bis:
    - Wasser, Steilhang oder Ausbaurand erreicht ist
    - eine Straße derselben Familie näher kommt als 55 % des Blockabstands
        → an ihrem nächsten Punkt anschließen (Y-Einmündung)
    - die gezogene Länge der Linie erreicht ist (Kern 120 bis 260 m, außen 180 bis 450 m)
        → später bis zur letzten Kreuzung zurückschneiden (T-Einmündung)
    - ein Platz erreicht ist → am Platzrand enden

nachbearbeitung:
  Schnittpunkte aller Linien zu Knoten machen
  Stummel entfernen, bis kein Knoten mit nur einer Straße bleibt (außer gewollte Wohnhöfe)
  Knoten, die näher als 24 m beieinanderliegen, zusammenlegen
  Einmündungen unter 60 Grad auf den letzten 12 m senkrecht einschwenken
  jede Straße zwischen zwei Knoten in Geraden und Kreisbögen zerlegen
    (Mindestradius: Hauptstraße 60 m, Straße 25 m, Gasse 12 m)
  Klasse: Gerüst = Hauptstraße; Nebennetz = Straße; im Kern und als Blockteiler = Gasse
```

Blockabstände je Zone (Mitte zu Mitte der Straßen):

| Zone | Längsfamilie (Blocktiefe) | Querfamilie (Blocklänge) |
| --- | --- | --- |
| Kern | 46 bis 56 m | 70 bis 110 m |
| Ring | 60 bis 70 m | 90 bis 130 m |
| Vorstadt | 70 bis 84 m | 110 bis 160 m |

Die Blocktiefe ergibt sich aus zwei Parzellentiefen plus Straße. So passt in jeden Block genau eine Doppelreihe Grundstücke, und es bleibt kein unbebautes Hinterland.

### Sonderformen

- **Plätze:** Der Markt ist ein eigener Block mit unregelmäßigem Umriss (Aufweitung der Hauptstraße oder Dreieck an der Gabel), 30 bis 60 m groß. Kleine Restblöcke unter 600 m² werden zu Plätzchen mit Baum, Brunnen oder Bank. Am Brückenkopf und am Kai entsteht je ein Uferplatz.
- **Kreisplätze:** Runde Plätze mit Grün oder Brunnen in der Mitte, nur außerhalb des Kerns und am Ring.
- **Uferzeilen:** Die Uferstraße hat Häuser nur auf der Landseite. Die Zeile folgt dem Uferbogen, zur Wasserseite liegen Kai, Bäume und Bänke.
- **Hangzeilen:** Ab 8 % Neigung folgen die Straßen den Höhenlinien, ab 15 % stehen Häuser nur auf der Bergseite, die Talseite bekommt Stützmauer und Geländer. Querverbindungen steiler als 18 % werden Treppenwege, die kein Fahrzeug nutzen kann. Jedes Grundstück bleibt über eine befahrbare Straße erreichbar.
- **Dörfer:** Kein Stromliniennetz. Die Durchgangsstraße kommt aus dem Gerüst, dazu höchstens drei kurze Gassen. Das Angerdorf teilt die Straße auf 80 bis 150 m Länge um eine Grünfläche.

## Blöcke und Parzellen

Der Block ist die neue Grundeinheit. Jede Fläche zwischen Straßen wird als Vieleck erfasst, eingestuft und vollständig aufgeteilt: in Parzellen am Rand und ein Blockinneres. Es bleibt keine Fläche ohne Bestimmung.

### Blöcke finden und einstufen

```
bloecke(netz):
  flaechen = alle geschlossenen Umläufe des Straßennetzes (jede Straßenseite gehört zu genau einer Fläche)
  je fläche:
    block = fläche, nach innen versetzt um halbe Straßenbreite + Gehweg
    messe: größe, tiefe (kleinste Breite), frontlängen je Seite mit Straßenklasse, zone, neigung

  einstufen in dieser Reihenfolge:
    wasser        → liegt überwiegend im Fluss oder Meer: bleibt frei
    markt         → enthält den Marktpunkt
    plätzchen     → kleiner als 600 m² oder schmaler als 14 m
    sonderblock   → Kirche, Rathaus, Schule, Bahnhof: je ein passender Block nahe am Anker
    park          → nach Punkten (siehe Parks), Zahl nach Stadttyp und Einwohnern
    gewerbe       → am Rand, an Hauptstraße, Bahn oder Hafen, flach, groß
    wohnblock     → alles andere, Bauweise nach Zone

  nachteilen:
    block tiefer als 2 × Parzellentiefe + 24 m:
      Kern      → bleibt, das Innere wird Hof mit Hinterhäusern und Werkstätten, Zugang über Durchgang
      Ring      → Gasse längs durch die Mitte, es entstehen zwei Blöcke
      Vorstadt  → Wohnhof: kurze Stichstraße mit Wendeplatz und 4 bis 8 Grundstücken
    block schmaler als 2 × Haustiefe + 8 m:
      → einseitige Zeile an der höherrangigen Straße, zur anderen Seite Gartenmauer
```

### Parzellen am Blockrand

Die Parzellen entstehen durch einen Umlauf um den Block. Der Umlauf arbeitet auf der Bauflucht, also der Linie, auf der die Hausfronten stehen.

```
parzellieren(block, zone):
  flucht = Blockrand, nach innen versetzt um den Vorgarten der Zone (Kern: 0)
  ecken  = Stellen, an denen die Flucht um mehr als 45 Grad abknickt

  # 1. Ecken zuerst
  je ecke:
    60 bis 120 Grad und geschlossene Bauweise → Eckparzelle 12 × 12 m (Eckhaus)
    spitzer                                    → kleiner Vorplatz mit Baum, Zeile beginnt dahinter
    stumpfer                                   → keine Ecke, Zeile läuft durch
    offene Bauweise                            → Eckgrundstück mit Garten zu beiden Straßen

  # 2. Seiten zwischen den Ecken füllen
  je seite der länge L:
    geschlossen: wähle Breiten aus {6, 8, 10} m so, dass ihre Summe L trifft
                 (jede gerade Länge ab 6 m ist darstellbar; Rest unter 2 m wird Durchgang
                 oder verteilt sich als Fuge von höchstens 20 cm je Haus)
                 alle 40 bis 70 m ein Durchgang von 3 m zum Hof, falls der Hof genutzt wird
    Reihe:       Gruppen von 4 bis 8 Häusern, dazwischen 3 bis 4 m Durchgang
    offen:       Breiten aus {12 … 22} m, 30 % als Doppelhaus-Paar, Rest verteilt sich auf die Seitenabstände

  # 3. Tiefe
  je parzelle:
    tiefe = kleiner Wert aus Höchsttiefe der Zone und halber freier Tiefe des Blocks an dieser Stelle
    seitengrenzen stehen senkrecht auf der Flucht, hintere Grenze parallel zur Front
  blockinneres = Block ohne alle Parzellen → Hof (Kern), Gartenland (Ring) oder entfällt (Vorstadt)
```

### Häuser in der Kurve

Reihenhäuser sind Rechtecke, eine geschwungene Straße ist es nicht. Die Regel dafür ist der Kern des Wunsches „Haus an Haus“:

- Jedes Haus steht als Sehne auf der Bauflucht: Seine beiden vorderen Ecken liegen auf der Linie.
- Biegt die Straße vom Block weg, berühren sich die Häuser vorn, und hinten öffnet sich ein Keil. Der Keil liegt im Hof und stört nicht.
- Biegt die Straße zum Block hin, würden sich die Häuser hinten überschneiden. Dann berühren sie sich hinten, und vorn öffnet sich ein Keil. Diesen Keil schließt die Füllwand aus procgen (`gap_filler`) in der Fassadenfarbe des Nachbarn.
- Grenze: Der Keil darf an der Front höchstens 1,5 m breit sein. Bei 8 m Hausbreite und 12 m Tiefe entspricht das einem Bogenradius von etwa 65 m. Wird die Kurve enger, nimmt der Umlauf 6 m breite Häuser (bis etwa 48 m Radius), danach setzt er einen Durchgang oder ein Plätzchen und beginnt eine neue Zeile.

### Daten je Parzelle

Parzellen sind Vierecke statt Rechtecke mit Winkel. Je Parzelle: vier Eckpunkte, Frontkante, Block, Zone, Bauweise (geschlossen, Reihe, Doppel, frei, Ecke, Sonder), Baufenster (wo das Haus steht), Nachbarn links und rechts, offene Seitenwände, Wachstumsrang und Zustand. Die Felder `attached`, `corner`, `open_left` und `open_right` aus dem aktuellen Stand bleiben erhalten.

### Was der Prototyp dazu zeigt

Eine Wegwerf-Skizze in Python (`tools/prototypes/stadtkonzept/skizze.py`) setzt Richtungsfeld, Stromlinien, Blocksuche und den Umlauf vereinfacht um, auf einem erfundenen Gelände mit Fluss und Hügel. Ergebnis für Startwert 7: 96 Blöcke, 6 Plätze, 3 Parks, 500 Häuser in geschlossener Zeile, 71 T-Einmündungen und 72 Kreuzungen. Uferzeilen, der Ring um den Markt, geschlossene Blockränder mit Hof und Hangstraßen auf den Höhenlinien entstehen ohne Sonderregeln.

![Wegwerf-Skizze, Startwert 7](bilder/skizze-seed7.png)

![Ausschnitt um den Markt](bilder/skizze-seed7-kern.png)

*Wegwerf-Skizze, Startwert 7, auf erfundenem Gelände: Gesamtplan und Ausschnitt um den Markt.*

Die Skizze zeigt auch die Grenzen des reinen Feldes, die das Konzept deshalb anders löst:

- Hauptstraßen aus dem Feld schlängeln sich ziellos. Im Konzept kommen sie aus der Wegsuche.
- Am Stadtrand entstehen zu viele vierarmige Kreuzungen und ein Vorstadt-Raster. Im Konzept begrenzen Linienlänge und Versatz der Startpunkte die Kreuzungen, Zielwert im Kern höchstens 25 %.
- Sehr große Blöcke bleiben innen leer. Im Konzept werden sie nachgeteilt.
- Der Markt ist ein Kreis. Im Konzept ist er ein Block mit eigenem Umriss.
- Ecken sind in der Skizze nicht sauber gelöst, weil sie keine Eckparzellen kennt.

## Gebäudewahl und Stileinheit

Welches Gebäude auf eine Parzelle kommt, entscheidet die Lage, nicht mehr die Dichte allein. Die Bauweise der Parzelle legt die Form fest (Reihe, Ecke, frei, Sonder), die Zone die Größe, der Wohnwert den Wohlstand und die Straße die Nutzung.

```
belegen(stadt, parzellen, bedarf):
  # bedarf = Wohnungen je Wohlstand, Läden, Arbeitsplätze (wie heute aus Einwohnerzahl und balance)
  wohnwert(p) = + Park, Ufer, Aussicht am Hang, Marktnähe
                − Gewerbe, Hafenbetrieb, Bahn, Hauptstraßenlärm

  1. Sonderbauten: Rathaus und Kirche am Markt, Bahnhof, Hafenbauten, Schule
  2. Läden: Erdgeschoss-Läden an Markt, Hauptstraße und Eckparzellen des Kerns,
     Kiosk und Dorfladen an Plätzchen, Markt- und Apothekenbauten nach Einwohnerzahl
  3. Arbeit: Büros in Kern und Ring an der Hauptstraße; Werkstatt, Lager, Fabrik in Gewerbeblöcken
  4. Wohnen: je Parzelle der Gebäudetyp, dessen Grundriss zur Parzellenbreite und Bauweise passt;
     reich bei hohem Wohnwert, arm bei niedrigem, Mitte dazwischen;
     bis der Bedarf gedeckt ist, in der Reihenfolge des Wachstumsrangs
  5. Rest bleibt freie Parzelle (Reserve)
```

| Bauweise | Gebäudetypen im Bestand | Modelle |
| --- | --- | --- |
| Geschlossene Zeile | `home_row_*` mit 6, 8, 10 m Breite, 12 m Tiefe | `bld_row_poor/mid/rich_a` bis `f` |
| Ecke | `home_corner_mid`, `home_corner_rich` | `bld_row_corner_*`, 12 × 12 m |
| Reihe mit Garten | `home_row_*` der schmalen Breiten | wie Zeile, zweigeschossige Varianten bevorzugt |
| Doppelhaus, frei | `home_house_*` | `bld_house_poor/mid/rich_a` bis `f`, 8 × 8 m |
| Laden, Büro, Gewerbe | `shop_*`, `work_*` | `bld_shop_*`, `bld_office_*`, `bld_workshop_*`, `bld_warehouse_*`, `bld_factory_*` |
| Sonder | `civic_townhall`, `civic_church` | `bld_townhall_*`, `bld_church_a` |

Fehlende Modelle für das Zielbild: Reihenhaus mit zwei Geschossen und Vorgarten für den Ring, Doppelhaushälfte, Bauernhof für das Dorf (`bld_farm_*` ist vorhanden, aber als Erzeuger gedacht), Eckhaus für arme Viertel, Speicher für das Hafenviertel.

### Fassadenfamilien

Jede Stadt bekommt eine Fassadenmischung aus ihrem Biom, jedes Viertel einen Schwerpunkt daraus. So wirkt eine Stadt aus einem Guss und trotzdem nicht einfarbig.

| Familie | Aussehen | Schwerpunkt |
| --- | --- | --- |
| Klinker | roter und dunkler Backstein, weiße Fenster, Giebel zur Straße | nordisch, gemäßigt an der Küste, Hafen- und Arbeiterviertel |
| Putz | Creme, Sand, helles Grau, Satteldach in Ziegelrot | gemäßigt, Gebirge, Ring und Vorstadt |
| Mediterran | Koralle, Ocker, Türkis, Pfirsich, Fensterläden, flaches Ziegeldach | trocken, tropisch, Uferzeilen überall |

```
fassade(parzelle):
  mischung = Biom der Stadt (z. B. gemäßigt: 50 % Klinker, 40 % Putz, 10 % mediterran)
  viertel  = Schwerpunkt je Blockgruppe aus dem Startwert, verschoben um die Mischung
  modell   = zufällig aus den Modellen des Gebäudetyps mit dieser Familie,
             nie zweimal dasselbe Modell nebeneinander
```

Dafür braucht jedes Hausmodell ein Feld `facade` in seinen Metadaten. Heute sind die Familien nur am Text des Meshy-Prompts erkennbar: Unter den 18 Reihenhäusern sind Klinker, Putz und mediterrane Varianten bunt gemischt.

### Stileinheit der erzeugten Teile

Alles, was der Algorithmus erzeugt, kommt aus einem Baukasten mit denselben Farben und Formen wie die Modelle:

- **Eine Palette:** Füllwände, Gartenmauern, Hofpflaster, Kaimauern, Stützmauern und Treppen nehmen ihre Farbe aus der Palette der Stadt, Füllwände die Fassadenfarbe des Nachbarhauses (so steht es schon im Design-Dokument).
- **Ein Formenkanon:** Fase an Kanten, kräftige Proportionen, keine dünnen Linien. Neue procgen-Teile kommen erst ins Spiel, wenn sie im Kontaktblatt neben den Meshy-Häusern bestehen.
- **Feste Maße:** Alle Hausbreiten sind Vielfache von 2 m, die Tiefe ist 12 m in der Zeile, die Gehwegbreite je Straßenklasse fest. Der Generator erzeugt nur Parzellen, für die es ein Modell gibt, und skaliert nie ein Modell.
- **Ein Prüfbild:** Je Stadttyp und Biom ein festes Referenzbild im nächtlichen Screenshot-Vergleich. Stilbrüche fallen dort auf, nicht erst im Spiel.

## Parks, Plätze und kleine Details

Parks liegen dort, wo eine Stadt schlecht bauen kann oder wo sie sich zeigen will, und sie haben die Form ihres Blocks statt eines Kreises.

```
parks(stadt, bloecke):
  zahl = 1 je 6.000 Einwohner (wie heute), mindestens 1 ab Kleinstadt
  punkte(block) = + liegt am Ufer (Uferwiese)
                  + steiler Rest oder Kuppe (Aussichtspark)
                  + liegt auf dem Ring (Wallanlage, nur Typ Stadt)
                  + Abstand zum nächsten Park über 300 m
                  + Größe 3.000 bis 12.000 m²
                  − Lage im Kern (dort Plätze statt Parks)
  wähle die besten Blöcke; ein Park bekommt Wege zwischen seinen Eingängen,
  Baumgruppen, Wiese, Teich oder Spielplatz nach Größe
```

| Fläche | Ausstattung aus Bestand | Regel |
| --- | --- | --- |
| Marktplatz | Pflaster mit Fugenraster, Brunnen (`prop_fountain_a`), Bänke, Laternen, Markise an Läden | Brunnen nie in der Mitte der Fahrspur, Platzwände geschlossen, Kirche und Rathaus an zwei Seiten |
| Plätzchen | ein Baum, Bank, Briefkasten oder Telefonzelle | je Plätzchen ein Hauptmotiv |
| Kreisplatz | Rasen mit Kante, Blumenbeet oder Brunnen | nur außerhalb des Kerns |
| Park | Rasen, Gartenweg, Teich, Pavillon, Spielplatz, Bänke | Wege verbinden die Eingänge auf kurzem Weg |
| Hof im Kern | Hofpflaster, Schuppen, Mülltonnen, einzelner Baum, Parkbuchten | Zugang über Durchgang |
| Garten | Rasen, Terrasse, Gartenweg, Schuppen, Teich oder Pool, Hecke oder Zaun, Hundehütte | Ausstattung nach Wohlstand, Zaunart einheitlich je Straße |
| Straße | Laternen im festen Abstand, Baumreihe an Hauptstraßen und am Ring, Parkbuchten, Haltelinien, Ampeln nur an Hauptstraßen-Kreuzungen, Bushaltestelle | Abstände je Straßenklasse in `procgen.ron` |
| Ufer | Kaimauer, Poller, Bänke, Baumreihe, Treppe zum Wasser | nur an der Uferstraße |

Details entstehen nicht in der Simulation. Der Client leitet sie aus Parzelle, Block und Straße ab, mit einem Schlüssel aus Startwert und Kennung. Zwei Ausnahmen gehören in die Simulation, weil sie Spielwirkung haben: Briefkästen und Paketstationen (Abholpunkte) sowie Parkbuchten, falls Zusteller später Halteplätze brauchen.

Detailbudget: Je Parzelle höchstens 6 Kleinteile, je 100 m Straße höchstens 12. Details erscheinen erst in der Nahsicht.

## Wachstum über Baustellen und Verfall

Der Plan einer Stadt ist stabil, ihr Zustand ändert sich. Der Generator legt den Plan für die Ausbaustufe an (rund das 1,6-Fache der Parzellen, die die Stadt zu Beginn braucht) und gibt jeder Straße und Parzelle einen Wachstumsrang. Die Simulation bewegt danach nur noch Zustände.

### Wachstumsrang

```
rang(stadt, netz, parzellen):
  lagewert = kürzester Weg über das Netz vom Markt (Dijkstra),
             Hauptstraße und Uferstraße zählen 0,6-fach, Steigung zählt mehrfach
  rang(straße)   = Reihenfolge, in der Dijkstra sie erreicht
  rang(parzelle) = rang ihrer Straße, innerhalb der Straße vom Markt weg
```

Weil der Rang dem kürzesten Weg folgt, ist jede Straße an eine früher gebaute angeschlossen. Die Stadt wächst zuerst entlang der Ausfallstraßen und am Ufer, dann füllen sich die Zwickel. Das ersetzt die Kreisringe von 100 m.

### Zustände

| Objekt | Zustände | Bild |
| --- | --- | --- |
| Straße | geplant, im Bau, gebaut, verfallen | geplant: Feldweg; im Bau: Absperrung und Schotter; verfallen: Risse, Schlaglöcher |
| Parzelle | frei, Baustelle (Erdarbeiten, Rohbau, Gerüst), bewohnt, Verfall Stufe 1 bis 3, leer, Abriss | Baustelle und Gerüst aus `procgen::site`, Verfall als Überlagerung |

```
täglich je stadt:
  bedarf = Zuzug aus Versorgung, Arbeit, Lärm (Design-Dokument, Städte)
  wenn bedarf > 0:
    kandidaten = freie Parzellen an gebauten Straßen, in Vierteln mit guter Versorgung
    wähle nach kleinstem rang, höchstens (1 + einwohner / 2000) Baustellen gleichzeitig
    fehlt eine Straße: zuerst Straßenbaustelle, 30 m je Spieltag
    Parzelle → Baustelle; nach 3 bis 6 Spieltagen → bewohnt, Einwohner ziehen ein
  je viertel mit schlechter Versorgung oder ohne Arbeit:
    Gebäude altern eine Stufe je Woche, vom Viertelrand her, nicht verstreut
    Stufe 3 und leer seit 30 Tagen → Abriss → freie Parzelle
  je viertel, das wieder versorgt wird:
    Gerüst an den verfallenen Häusern, eine Stufe zurück je Woche
```

Ein Viertel ist eine Gruppe benachbarter Blöcke mit 200 bis 400 Einwohnern. Verfall und Aufschwung laufen viertelweise, damit sie auf der Karte als Flächen lesbar sind.

### Weiterwachsen über den Plan hinaus

Sind 85 % der Parzellen bebaut, bekommt die Stadt einen Erweiterungsring: Die Standortkarte wächst um 250 m, die Hauptstraßen werden verlängert, und das Nebennetz wird von den offenen Straßenenden aus weiterverfolgt. Der Bestand bleibt unverändert, weil das Richtungsfeld überall definiert ist und das Rauschen aus der Koordinate kommt statt aus der Reihenfolge der Zufallszahlen. Der neue Ring hängt nur von Startwert, Stadt und Ringnummer ab.

### Verdichtung (zweite Ausbaustufe)

Wächst die Stadt, wandern die Zonengrenzen nach außen. Blöcke, die dadurch in eine dichtere Zone fallen, werden blockweise neu parzelliert und über Baustellen umgebaut: aus Gartenparzellen werden Reihenhäuser, aus Reihen geschlossene Zeilen. Das entspricht der echten Entwicklung schmaler Stadtparzellen und sorgt dafür, dass sich auch das Zentrum im späten Spiel noch verändert. Für die erste Umsetzung ist das nicht nötig.

## Übergang ins Umland

Die Stadt hat keinen Rand, sondern läuft aus. Der wichtigste Kniff: Geplante, noch unbebaute Blöcke sehen wie Umland aus. Ihre künftigen Straßen sind schon als Feldwege da, ihre Flächen sind Felder, Wiesen oder Kleingärten. Wächst die Stadt, wird aus dem Feldweg eine Straße und aus dem Feld eine Baustelle. So haben auch echte Städte ihre Feldwege geerbt.

| Gürtel | Abstand zum letzten Haus | Inhalt |
| --- | --- | --- |
| Ortsrand | 0 bis 80 m | Einseitig bebaute Straßen, Gärten grenzen mit Hecke oder Zaun an Wiese, Obstbäume, Schuppen |
| Stadtrandnutzung | bis 300 m | Kleingärten, Sportplatz, Friedhof, Gärtnerei, einzelne Höfe und Gewerbe an der Ausfallstraße |
| Feldflur | bis 800 m | Felder als Streifen quer zu den Feldwegen, ausgerichtet am selben Richtungsfeld wie die Straßen; Größe wächst mit dem Abstand |
| Landschaft | darüber | Bodendecke und Streuobjekte des Bioms, Wald, Landstraße zur Nachbarstadt |

- **Ausfallstraßen** laufen als Landstraße weiter, die ersten 300 m mit Baumreihe. An ihnen stehen vereinzelte Häuser, deren Abstand nach außen wächst.
- **Felder** erzeugt procgen (Felder und Bodendecke gibt es schon). Weil sie am Richtungsfeld hängen, setzen sie die Linien der Stadt fort, und Ufer und Hang prägen auch die Flur.
- **Dörfer und Höfe zwischen den Städten** entstehen nach dem Verfahren von Emilien: Standorte nach Punkten für Wasser, Straße, Hangneigung und Nachbarn, Anschluss an die nächste Landstraße. Das gehört zur Weltkugel und zum Fernverkehr und ist hier nur als Schnittstelle vorgesehen.
- **Hafen:** Das Hafenbecken und die Fläche des späteren Frachtterminals bleiben als Sonderblock frei.

## Determinismus aus dem Startwert

Derselbe Startwert ergibt auf jedem Rechner dieselbe Stadt, Punkt für Punkt. Dafür gelten sieben Regeln, alle mit Wächter.

| Regel | Wächter |
| --- | --- |
| Nur Ganzzahlen: Lage in Dezimetern, Richtungen als Festkomma-Vektoren, Winkel über eine Tabelle mit 4.096 Schritten je Umdrehung (die heutige Grad-Tabelle ist für Stromlinien zu grob) | bestehender Wächter gegen Gleitkomma in `sim` |
| Eigener Zufallsstrom je Stadt und je Schritt (Gerüst, Feld, Nebennetz, Parzellen, Belegung). Eine Änderung an den Parks verschiebt keine Straße | Test: Schritt austauschen, Ergebnis der anderen Schritte bleibt gleich |
| Ortsgebundenes Rauschen kommt aus der Koordinate, nicht aus der Zugreihenfolge. Nur so bleibt der Bestand beim Erweiterungsring unverändert | Test: Stadt mit und ohne Ring vergleichen |
| Feste Reihenfolgen: sortierte Listen statt ungeordneter Mengen, bei Gleichstand entscheidet die Kennung (auch in der Wegsuche) | Test: zweimal erzeugen, Prüfsumme vergleichen (gibt es schon) |
| Städte dürfen parallel entstehen, werden aber in Stadtreihenfolge zusammengeführt | Test: ein Kern gegen viele Kerne |
| Der fertige Plan wird im Spielstand gespeichert, mit Versionsnummer des Generators. Ein Spielstand bleibt gültig, wenn der Generator sich später ändert | Test: alter Spielstand lädt mit neuem Generator |
| Je Stadttyp eine Referenz-Prüfsumme; sie ändert sich nur bewusst | bestehende Prüfsumme `GOLDEN` |

Der Plan wird gespeichert statt neu berechnet, weil Spieler später eigene Straßen bauen und weil Wachstum und Verdichtung den Plan verändern.

## Leistung bei 100.000 Einwohnern

Die Stadtgenerierung kostet nur beim Erzeugen der Welt Zeit, im laufenden Spiel fast nichts. Gemessen ist nur der heutige Stand; die Werte für das Zielkonzept sind Schätzungen und werden mit dem Lasttest geprüft.

| Größe | Heute (gemessen) | Ziel (Budget) |
| --- | --- | --- |
| Welt erzeugen, 100.000 Einwohner, 20 Städte | 266 ms | höchstens 600 ms auf einem Kern, höchstens 200 ms mit parallelen Städten |
| Gebäude | 10.959 | gleich |
| Tickdauer durch Städte | 0 | 0; Wachstum prüft einmal je Spieltag und Stadt |
| Spielstand | 1,9 MB | höchstens 4 MB |
| Speicher für Pläne | in 7,6 MB Simulation enthalten | höchstens 3 MB zusätzlich |

Woher die Schätzung kommt, für die größte Stadt mit etwa 20.000 Einwohnern:

- Standortkarte 3 × 3 km mit 16-m-Zellen: 35.000 Zellen, ein Geländeabruf je Zelle.
- Wegsuche: höchstens 6 Hauptstraßen, je höchstens 35.000 Zellen.
- Nebennetz: rund 40 km Straße in 8-m-Schritten, also 5.000 Schritte mit Nachbarsuche im Raster.
- Blöcke und Parzellen: rund 600 Blöcke, 4.000 Parzellen, jede Prüfung nur gegen den eigenen Block.
- Die Python-Skizze braucht für 2.266 Häuser 4,7 Sekunden ohne jede Optimierung. Kompilierter Ganzzahl-Code ist dafür erfahrungsgemäß 50- bis 100-mal schneller.

Regeln, damit es so bleibt:

- Kein Neuwürfeln: Der Plan entsteht in einem Durchlauf. Die Welt sagt genug Bauland zu, und fehlende Fläche löst einen Erweiterungsring aus statt eines Neustarts.
- Alle Nachbarschaftsfragen laufen über ein Suchraster (gibt es schon), nie über alle Objekte.
- Abfragen liefern Ausschnitte: `city.streets`, `city.blocks` und `city.plots` nehmen eine Kachel oder ein Rechteck und eine Revisionsnummer und liefern nur, was sich seitdem geändert hat.
- Der Client baut je Kachel von 128 m ein gemeinsames Netz für Straßen, Boden und Gartenflächen, zeichnet Häuser als Instanzen je Modell und zeigt Details nur in der Nahsicht. In der Fernsicht wird jeder Block zu einem einzigen einfachen Körper in Dachfarbe, auf dem Globus zu einer Farbfläche.
- Zeitlimits in den Tests: Dorf 5 ms, Kleinstadt 20 ms, Stadt mit 20.000 Einwohnern 120 ms. Der Gegenlauf mit 1.000.000 Einwohnern bleibt im Lasttest.

## Schnittstellen

Der Generator ist ein eigenes Modul der Simulation (`engine/townkit/src/town/`, ein Untermodul je Schritt). Er bekommt einen Bauplatz von der Welt, liefert einen Plan an die Simulation und über Abfragen an Client und Testschnittstelle. procgen und Client rechnen nie selbst am Plan.

### Von der Welt zur Stadt

Abgestimmt mit dem Vorschlag des Weltkugel-Konzepts (Stand 07.12.2026, noch nicht beschlossen):

| Die Welt liefert | Verwendung |
| --- | --- |
| Flache Karte in Metern, Norden oben; die Stadt sieht weder Kugel noch Würfelseiten | Alle Koordinaten des Plans, ganzzahlig in Dezimetern |
| Ziel-Einwohner und Zufallsstrom | Stadttyp, Ausbaustufe |
| Gelände: Punktabfrage und 16-m-Raster für Höhe, Boden, Neigung, Wasser | Standortkarte |
| Küste, Flüsse (mit Breite), Seen als Linienzüge | Ufer im Richtungsfeld, Uferstraßen, Brückenstelle |
| Zufahrten für Fernstraßen mit Randpunkt, Richtung, Klasse, Zielstadt | Ziele des Gerüsts |
| Gleis als Linienzug durch die Karte | Die Stadt setzt den Bahnhof daran |
| Uferabschnitt für den Hafen | Hafenviertel, freier Sonderblock für das Frachtterminal |
| Biom, Klima, Windrichtung | Fassadenmischung, Gewerbe auf der windabgewandten Seite |
| Zusage: genug Bauland | Kein Neuwürfeln |

| Die Stadt liefert |  |
| --- | --- |
| Straßen, Blöcke, Parzellen | in Kartenkoordinaten |
| Marktpunkt | darf bis 300 m von der Stadtkoordinate abweichen |
| Anschlusspunkte für Zufahrten, Bahnhof, Hafengelände |  |
| Umriss der geplanten Stadtfläche samt Umlandgürtel | damit Welt-Elemente nichts überschneiden |
| Eingeebnete Flächen als Vielecke mit Zielhöhe | Straßenbänder, Plätze, Terrassen |

Meine Vorschläge dazu an den Weltkugel-Thread: Die Stadt rechnet nur in einem Baufenster, dessen Radius aus der Ziel-Einwohnerzahl folgt (rund 2 bis 3 km), nicht auf der ganzen Karte von 4 bis 8 km. Zufahrten werden am Rand des Baufensters übergeben. Das Gleis legt die Welt, den Bahnhof setzt die Stadt.

### Abfragen und Ereignisse

| Abfrage | Inhalt |
| --- | --- |
| `city.plan` | Stadttyp, Merkmale, Anker (Markt, Kirche, Brücke, Hafen), Zonengrenzen, Generator-Version, Revision |
| `city.streets` | Knoten; Straßen als Folge von Geraden und Bögen mit Klasse, Zustand, Rang und Merkmalen (Brücke, Ufer, Ring, Treppe, Feldweg) |
| `city.blocks` | Umriss, Art (Wohnblock, Markt, Plätzchen, Park, Gewerbe, Sonder, Wasser), Zone, Nutzung des Inneren |
| `city.plots` | Viereck, Frontkante, Block, Bauweise, Baufenster, Nachbarn, offene Seiten, Fassadenfamilie, Zustand, Rang, Gebäude |

`city.streets` und `city.plots` gibt es schon; sie bekommen die neuen Felder. Ereignisse mit Ursache: `PlotStateChanged`, `StreetStateChanged`, `CityExtended`. Zur Prüfung ohne Fenster kommt `city.plan_svg` dazu: der Plan einer Stadt als Bild, so wie heute der Test `dump_city_plans`.

### Was procgen dafür braucht

| Baustein | Stand | Nötig |
| --- | --- | --- |
| Straße gerade, Bogen mit Radius, Übergang | vorhanden | Feldweg als weitere Klasse |
| Kreuzung | vorhanden mit festen Armen | Arme in beliebigem Winkel, drei bis fünf Arme, Kreisplatz |
| Füllwand für Keile | vorhanden | unverändert |
| Rasen, Terrasse, Teich, Gartenweg | vorhanden als Rechteck | Flächen für beliebige Vielecke (Hof, Platz, Park, Garten) |
| Zäune, Hecken, Mauern entlang einer Linie | vorhanden | Stützmauer mit Geländer |
| Kaimauer | vorhanden für Terminals | entlang eines Uferbogens |
| Baustelle, Gerüst, Verfall | vorhanden | Straßenbaustelle entlang einer Linie |
| Treppenweg | fehlt | neu |

### Selbstprüfungen

Die Simulation prüft nach dem Erzeugen und im Test: Jedes Gebäude steht auf einer Parzelle. Parzellen überschneiden sich nicht und liegen nicht im Wasser. Jede bebaute Parzelle ist über gebaute, befahrbare Straßen mit dem Markt verbunden. Häuser einer geschlossenen Zeile berühren sich (Fuge höchstens 20 cm, sonst Füllwand). Knoten liegen mindestens 24 m auseinander. Im Kern sind höchstens 25 % der Knoten vierarmig und mindestens 85 % der Blockränder bebaubar.

## Umsetzungsschritte und Abnahme

Die Umsetzung läuft in sieben Stufen. Jede Stufe ist für sich spielbar und über die Testschnittstelle abnehmbar. Stufe 1 bringt den größten sichtbaren Gewinn und funktioniert schon auf dem heutigen Straßennetz. Keith hat das Konzept am 07.12.2026 freigegeben.

| Stufe | Inhalt | Wer | Abnahme über die Testschnittstelle |
| --- | --- | --- | --- |
| 1 | Blöcke finden, Umlauf-Parzellierung mit Eckparzellen und Kurvenregel, Parzellen als Vierecke, `city.blocks` | Fundament | Im Kern sind mindestens 85 % der Blockränder bebaubar; keine Überschneidung; Fugen in Zeilen höchstens 20 cm |
| 2 | Straßen als Geraden und Bögen, Knotenregeln (24 m Abstand, 60 Grad), Stummel entfernen | Fundament, procgen für freie Kreuzungen | Kein Knoten näher als 24 m; Mindestradien eingehalten; höchstens 2 % Sackgassen |
| 3 | Standortkarte, Anker, Gerüst per Wegsuche, Uferstraßen, Brücke an der schmalsten Stelle | Fundament, abgestimmt mit Weltkugel | Hauptstraßen bleiben unter 8 % Steigung; Markt liegt trocken und flach; ein Durchlauf ohne Neuwürfeln |
| 4 | Richtungsfeld und Stromlinien-Nebennetz ersetzen das Straßenwachstum | Fundament | Im Kern höchstens 25 % vierarmige Knoten; Blocktiefen im Sollbereich; Zeitlimits je Stadttyp |
| 5 | Stadttypen, Zonen nach Lagewert, Belegung nach Lage, Fassadenfamilien | Fundament, 3D für Modell-Metadaten und fehlende Modelle | Jeder Typ aus Daten erzeugbar; kein Gewerbe am Markt; Nachbarhäuser nie mit demselben Modell |
| 6 | Wachstumsrang, Zustände, Straßen- und Hausbaustellen, Verfall je Viertel, Erweiterungsring | Fundament, Client für die Darstellung | Stadt wächst von 2.000 auf 10.000 Einwohner ohne Fehler der Selbstprüfungen; Bestand bleibt beim Ring gleich; Replay stimmt |
| 7 | Umland, Parks nach Punkten, Details, Hangzeilen mit Treppen, Ring und Kreisplätze, Dörfer | Fundament, procgen, Client | Referenzbilder je Stadttyp und Biom im nächtlichen Vergleich |

Der Test `dump_city_plans` bleibt das Werkzeug für den Blick mit dem Auge und wird zur Abfrage `city.plan_svg`.

## Offene Fragen an Keith

1. **Richtungswechsel freigeben?** Das Straßenwachstum aus dem ersten Generator wird durch Gerüst, Richtungsfeld und blockweise Parzellierung ersetzt. Empfehlung: ja, in den sieben Stufen oben, beginnend mit Blöcken und Parzellen.
2. **Ringstraße für Städte über 6.000 Einwohner?** Eine geschlossene Straße auf der Linie einer früheren Stadtmauer, teils mit Grünanlage, ohne sichtbare Mauer. Du hast gesagt, es muss keine Altstadt sein. Empfehlung: ja, weil der Ring europäischen Städten sofort ihr Gesicht gibt und Kreisplätze und Parks einen natürlichen Ort bekommen.
3. **Treppenwege in Hangstädten?** Kurze, steile Verbindungen, die kein Fahrzeug nutzen kann. Empfehlung: ja als Stadtbild, aber zunächst ohne Spielwirkung. Jedes Grundstück bleibt über eine befahrbare Straße erreichbar. Ob Zusteller später zu Fuß abkürzen, entscheidet das Gamedesign.
4. **Kreisplätze statt Ampeln?** Empfehlung: Ampeln nur, wo sich zwei Hauptstraßen kreuzen; außerhalb des Kerns Kreisplätze, im Kern einfache Einmündungen ohne beides.
5. **Fassadenmischung je Biom?** Vorschlag: nordisch überwiegend Klinker, gemäßigt Klinker und Putz, Gebirge Putz, trocken und tropisch bunt mediterran; Uferzeilen dürfen in jedem Biom bunt sein. Empfehlung: so starten und am Referenzbild nachjustieren.
6. **Fehlende Modelle beauftragen?** Zweigeschossiges Reihenhaus mit Vorgarten, Doppelhaushälfte, Dorfhof, einfaches Eckhaus, Speicher fürs Hafenviertel, dazu das Feld `facade` an allen Hausmodellen. Empfehlung: ja, rund 10 Modelle über den 3D-Thread, vor Stufe 5.
7. **Alle drei Dorfformen?** Straßendorf, Angerdorf und Haufendorf. Empfehlung: ja, die Form wählt der Startwert passend zum Gelände.
8. **Verdichtung im späten Spiel?** Blöcke werden bei Wachstum blockweise dichter umgebaut. Empfehlung: als zweite Ausbaustufe nach Stufe 7 einplanen, jetzt nur die Daten dafür vorsehen.
9. **Stadtgröße im Bild?** Heute kommen auf 100.000 Einwohner knapp 11.000 Gebäude; eine Stadt mit 7.000 Einwohnern hat rund 1.000 Häuser und etwa 500 m Radius. Empfehlung: so lassen und erst nach Stufe 5 am Bild entscheiden, ob Städte größer wirken sollen.

## Quellen

Im Volltext gelesen:

- Parish, Müller: [Procedural Modeling of Cities](https://cgl.ethz.ch/Downloads/Publications/Papers/2001/p_Par01.pdf), SIGGRAPH 2001.
- Chen, Esch, Wonka, Müller, Zhang: [Interactive Procedural Street Modeling](https://web.engr.oregonstate.edu/~zhange/images/street_sig08.pdf), ACM Transactions on Graphics 27(3), 2008. [Projektseite](https://www.sci.utah.edu/~chengu/street_sig08/street_project.htm).
- Emilien, Bernhardt, Peytavie, Cani, Galin: [Procedural Generation of Villages on Arbitrary Terrains](https://perso.liris.cnrs.fr/egalin/Articles/2012-villages.pdf), The Visual Computer 28, 2012.
- Barthelemy, Flammini: [Modeling urban street patterns](https://arxiv.org/abs/0708.4360), Physical Review Letters 100, 2008.
- [Townscaper Grid](https://boristhebrave.com/docs/sylves/1/articles/tutorials/townscaper.html), Anleitung zum unregelmäßigen Raster nach Oskar Stålberg.
- Watabou: [Medieval Fantasy City Generator](https://watabou.itch.io/medieval-fantasy-city-generator).
- Wikipedia: [Burgage](https://en.wikipedia.org/wiki/Burgage), [Urban morphology](https://en.wikipedia.org/wiki/Urban_morphology), [Desire path](https://en.wikipedia.org/wiki/Desire_path), [Blockrandbebauung](https://de.wikipedia.org/wiki/Blockrandbebauung), [Dorf](https://de.wikipedia.org/wiki/Dorf) (Dorfformen).

Nur Titel und Zusammenfassung geprüft, Inhalt aus meinem Wissen:

- Runions, Lane, Prusinkiewicz: [Modeling Trees with a Space Colonization Algorithm](https://algorithmicbotany.org/papers/colonization.egwnp2007.html), 2007 (Grundlage der Anschlussregel bei Barthelemy).
- Vanegas, Kelly, Weber, Halatsch, Aliaga, Müller: [Procedural Generation of Parcels in Urban Modeling](https://www.cs.purdue.edu/cgvlab/papers/aliaga/eg2012.pdf), Computer Graphics Forum 31, 2012.
- Galin, Peytavie, Guérin, Beneš: Authoring Hierarchical Road Networks, 2011.
- Weber, Müller, Wonka, Gross: Interactive Geometric Simulation of 4D Cities, 2009.
- Beneš, Wilkie, Křivánek: Procedural Modelling of Urban Road Networks, 2014.

Projektintern: `crates/sim/src/streets.rs`, `content/worldgen/default.ron`, `docs/berichte/lasttest-100k.md`, Keiths Referenzbilder vom 07.12.2026 (Town to City und zwei amerikanische Gegenbeispiele).
