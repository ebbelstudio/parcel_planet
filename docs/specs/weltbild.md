# Weltbild: wie die Welt von Parcel Planet aussieht

Stand 10.12.2026, Entwurf zur Abnahme durch Keith. Diese Spec ist die eine Stelle, die beschreibt, wie die ganze Welt aussieht: Planet, Naturräume, Wildnis, Land, Dörfer, Städte, Industrie, Logistik, Wasser und Zoomstufen. Sie fasst zusammen, was bis zum 10.12.2026 entschieden ist, und nennt je Thema die Spec, in der die Einzelheiten stehen.

Wo diese Spec einer älteren Stelle widerspricht, gilt diese Spec. Die überholten Stellen stehen am Ende unter „Überholte Aussagen“ und werden nach Keiths Freigabe entfernt. Was hier als Vorschlag markiert ist, hat Keith noch nicht entschieden; die Fragen dazu stehen unter „Offene Fragen“.

| Thema | Einzelheiten in |
| --- | --- |
| Bildsprache, Referenzbilder, Verbotsliste | Style- und Designguide https://claude.ai/artifact/ASqo19gR3knt5m9dut83fm |
| Kamera, Zoombereiche, Sichtweiten | `docs/specs/zoomstufen-und-kamera.md` |
| Planet aus dem Startwert, Staaten, Fernnetz | `docs/specs/weltkugel.md` |
| Bauraster | `docs/konzepte/bauraster.md` |
| Stadtplan | `docs/specs/stadtgenerierung.md` (wird nach dem neuen 2D-Plan nachgezogen) |
| Palette, Modelle, Tripo | `docs/specs/art-style-und-modell-pipeline.md` |
| Tag und Nacht | `docs/specs/ortszeit.md` |

## Grundsätze

1. **Ein Raum.** Es gibt nur den Planeten. Städte, Land, Straßen, Fahrzeuge und Anlagen liegen sichtbar auf der Kugel, ohne Ladebild und ohne getrennte Karten (Keith, 08.12.2026).
2. **Ein Stil.** Kräftiges Low-Poly: ebene Flächen mit harten Kanten, jede Fläche eine Farbe, gesättigte warme Farben, keine Konturlinien, keine Schrift, kein Schmutz, kein Realismus. Die Welt wirkt wie ein sauberes Spielzeugmodell im Mittagslicht (Keith, 10.12.2026).
3. **Zwei Stilanker.** Maßstab für alles sind die Bilder stadtbild/01-region-hamburg und stadtbild/03-altstadt unter referenzen/. Jedes Thema hat dazu ein eigenes Vorbild (Tabelle „Vorbilder“).
4. **Ein verdecktes Raster.** Alles Gebaute folgt dem Bauraster der Kugel in den Richtungen 0, 90 und 45 Grad und wirkt trotzdem gewachsen. In der Wildnis folgt nichts sichtbar dem Raster.
5. **Wildnis gibt es wirklich.** Weite Teile des Planeten zeigen keine Spur von Menschen (Keith, 10.12.2026). Kulturland liegt nur als Saum um Städte, Dörfer und Fernstraßen.
6. **Nichts ist bloße Kulisse, was Spielwirkung hat.** Felder, Wald, Kleingärten, Höfe, Straßen und jedes Auto kennt die Simulation. Reine Kulisse sind nur die Dinge der Liste „Kulisse“.
7. **Gleiche Farbe in jedem Abstand.** Die grobe Fassung einer Sache hat die Farbe, die die feine aus der Ferne ergibt. Nichts springt, jeder Wechsel blendet über.
8. **Häuser und Hallen baut der Code, geformte Einzelstücke liefert Tripo.** Meshy wird nicht mehr genutzt (Keith, 08.12. und 10.12.2026).
9. **Die Logistik ist sichtbar.** Fahrzeuge in Firmenfarben, Packstationen, Filialen, Höfe und Terminals gehören in jedes Bild einer Stadt.
10. **Kamera in 45 Grad, durchgehend scharf.** Nahtloser Zoom vom Orbit bis auf die Straße, mit WASD um den ganzen Planeten. Keine Tilt-Shift-Unschärfe, kein Dunst, kein Nebel.

## Vorbilder

Alle Bilder liegen unter referenzen/ im Hauptordner und nicht in git.

| Raum | Vorbild | Blick |
| --- | --- | --- |
| Planet | zoom/01-planet | Orbit |
| Region gemäßigt | stadtbild/01-region-hamburg, zoom/02-2km, zoom/03-8km | Region |
| Region nordisch, trocken, tropisch, Gebirge | zoom/04 bis zoom/07 | Region, 8 km |
| Altstadt und Kern | stadtbild/03-altstadt | Stadt |
| Straße nah | stadtbild/05-strasse-nah | Straße |
| Vorort | stadtbild/04-vorort | Stadt |
| Dorf und Hof | stadtbild/06-dorf-bauernhof | Stadt |
| Industriegebiet | stadtbild/02-industriegebiet | Stadt |
| Feldflur, Forst, Flusstal, Almtal, Küste mit Fischerhafen | landschaft/01, 02, 11, 12, 13 | Kulturland |
| Wilder Fluss, Hochgebirge, wilde Küste, nordische Wildnis, Trockenland, Tropenküste, Polareis, See und Moor | landschaft/03 bis 10 | Wildnis |
| Bäume, Büsche, Felsen und Totholz je Biom | landschaft/14 bis 18 | Objektblatt |
| Bauteile, Sortierzentrum innen | logistik/01, 02 | Schnitt, 16:9 |
| Containerhafen, Frachtflughafen, Güterbahnhof | logistik/03, 04, 05 | Stadt |
| Fahrzeuge, Figuren | fahrzeuge/01, 02, pops/01 | Objektblatt |

## Planet

- **Größe:** echte Kugel mit 350.141 m Radius, Umfang rund 2.200 km. Ein Flugzeug mit 100 km/h umrundet sie in etwa einem Spieltag. In Städten ist 1 Einheit 1 m.
- **Land und Meer:** rund 32 Prozent Land auf zwei oder drei Kontinenten mit Inseln, der Rest ist Ozean. Die Kontinente sind erfunden, die Erde kommt nicht vor.
- **Pole:** Ab 75,7 Grad Breite liegt Eis. Dort wird nicht gebaut, die Kamera kommt bis 85 Grad.
- **Staaten:** sechs Staaten mit je vier Städten, also 24 Städte. Jeder Staat hat ein Leitbiom. Land ohne Staat ist Wildnis.
- **Aus dem Orbit** (zoom/01): facettierter Ozean in tiefem Blau, türkises Flachwasser an den Küsten, Kontinente in Biomfarben, Gebirge als rotbraune Ketten mit weißen Gipfeln, weiße Eiskappen, flache weiße Wolkenschollen, schmaler blauer Atmosphärensaum, dunkles All mit wenigen matten Sternen. Städte sind Terrakotta-Flecken, auf der Nachtseite warme Lichtpunkte.
- **Sonne:** Der Planet dreht sich einmal je Spieltag. Die Tag-Nacht-Grenze ist aus dem Orbit als weiche Kante zu sehen, jede Stadt lebt nach ihrer Ortszeit.

## Raster und Richtungen

Die ganze Kugel trägt ein Bauraster nach Dyson Sphere Program: Zeilen von 2 m, Breitenbänder mit fester Spaltenzahl, Nähte dazwischen. Die Maßkette ist 1 m, 2 m, 8 m und 32 m.

| Was | Richtungen | Regel |
| --- | --- | --- |
| Stadtstraßen, Grundstücke, Häuser, Hallen | 0, 90, 45 Grad | Jedes Viertel hat eine eigene Richtung, 0 oder 45 Grad (Keith, 10.12.2026). Ecken werden als Bogen gezeichnet. |
| Fernstraßen, Gleise | zusätzlich 1:2 und 1:3 | dürfen Nähte kreuzen |
| Feldgrenzen, Feldwege, Hecken, Schneisen, Deiche, Kanäle | 0, 90, 45 Grad | Felder sind Rechtecke, Trapeze und Dreiecke |
| Flüsse, Küsten, Waldränder, Höhenlinien, alles in der Wildnis | frei | folgt nie sichtbar dem Raster |

Das Raster ist nur im Baumodus zu sehen. Gebäude und Grundstücke überdecken keine Naht und liegen nie auf Eis.

## Naturräume

Sechs Biome folgen aus Temperatur, Regen und Höhe. Jedes hat einen eigenen Farbklang, eigene Pflanzen und eigene Vorbilder. Biomgrenzen sind über 2 bis 5 km verzahnt, im Bild steht nie eine gerade Kante.

| Biom | Farbklang | Gelände und Wasser | Pflanzen | Wildnis | Kulturland |
| --- | --- | --- | --- | --- | --- |
| Gemäßigt | Wiesengrün, Laubgrün, Salbei | sanfte Hügel, viele Flüsse, Seen, Moore | Laubkugeln, einzelne Tannenkegel, Schilf | landschaft/03, 05, 10 | landschaft/01, 02, 11, 13 |
| Nordisch | Tannengrün, Blaugrün, Birkengelbgrün, Moosocker | Granitbuckel, lange Seen, Stromschnellen, Hochmoor, Schneereste | Fichtenkegel, Birken mit weißem Stamm | landschaft/06 | zoom/04 |
| Trocken | Sand, Weizengelb, Creme, Terrakotta nur im Fels | Tafelberge mit Farbbändern, Canyon, Sicheldünen, Trockenbett, Salzpfanne, Oase | Schirmbäume, Sukkulenten, Kakteen, grüner Saum am Bach | landschaft/07 | zoom/05 |
| Tropisch | Smaragd bis Laubgrün, kleine Blütenakzente | Vulkankegel, Wasserfälle, Lagune mit Riff | Kronendach in drei Grüntönen, Urwaldriesen, Palmen, Mangroven | landschaft/08 | zoom/06 |
| Gebirge | Schiefergrau, rotbrauner Fels, Schneeweiß | Höhenstufen, Gletscher, Bergsee, Schuttfächer | Tannenwald bis zur Baumgrenze, darüber Matten | landschaft/04 | landschaft/12, zoom/07 |
| Eis | Weiß, blasses Eisblau, Türkis | Schelfeiskante, Packeis, Eisberge, dunkle Felsgrate | keine | landschaft/09 | keines, unbewohnt |

Regeln für alle Naturräume:

- **Wald ist Masse.** Kronen stehen dicht an dicht und bilden eine geschlossene, erhöhte Fläche. Der Rand ist gezackt und hat Büsche davor. Totholz, Schonung und Sturmlücke machen die Fläche unruhig. Einzelbäume stehen nur in Feldflur, Parks und an Straßen.
- **Bäume sind Vielflächner.** Laubbäume sind facettierte Kugeln auf einem Stamm in drei Größen, Nadelbäume gestapelte Kegel, Birken schlanke Kugeln auf weißem Stamm, Schirmbäume flache Scheiben, Palmen geknickte Flächen.
- **Wasser liegt tiefer als das Land.** Flüsse haben ein Bett mit Prallhang außen und heller Kiesbank innen, dazu Inseln, Altarme und einen Auensaum.
- **Ufer wechseln.** Auf kurzer Strecke folgen Schilf, Sand, Fels und überhängende Bäume; an der Küste Steilwand, Bucht, Düne und Lagune.
- **Gebirge zeigt Höhenstufen:** Talwiese, Tannenwald, Baumgrenze als klare Linie, Matten, Schutt, Fels, Schnee in großen ebenen Facetten. Die höchsten Berge sind 2.500 m hoch.
- **Tiere beleben die Fläche:** kleine Gruppen je Biom, maßstäblich und sparsam (Rehe, Störche, Steinböcke, Elche, Antilopen, Papageien, Robben). Sie sind Kulisse.

### Regionsansichten und Naturobjekte

Die vier Regionsansichten zoom/04 bis zoom/07 zeigen je Biom eine Region aus 8 km mit genau einer kleinen Stadt, sonst Wildnis. Fünf Objektblätter zeigen die einzelnen Naturobjekte; sie sind die Vorlage für die Code-Modelle und die Assetliste.

| Blatt | Biom | Bäume | Kleinpflanzen | Felsen und Totholz |
| --- | --- | --- | --- | --- |
| landschaft/14 | Gemäßigt | Eiche, Buche, Pappel, Linde, Birke, Weide, Apfelbaum, Fichte, Kiefer, Herbstbaum | Büsche, Hecke, Schilf, Gras, Blumen, Farn | Findlinge, Kiesel, Stamm, Stumpf, Holzstapel, Biberdamm |
| landschaft/15 | Nordisch | Fichten, Tanne, Kiefer, Lärche, Birken, Schneefichte, toter Baum, Eberesche | Wacholder, Heide, Beerenstrauch, Rentiermoos, Wollgras, Schilf | Granitblöcke mit Moos und Schnee, Stamm, Stumpf, Treibholz |
| landschaft/16 | Trocken | Schirmakazie, Flaschenbaum, Zypresse, Olive, Pinie, toter Baum, Dattelpalme | Kakteen (Säule, Kugel, Feige), Agave, Yucca, Trockenbüsche, Steppengras, Steppenläufer, Dornbusch | Sandsteinsäule, Tafelfels, Sandblöcke, Geröll, Totholz |
| landschaft/17 | Tropisch | Kokospalme, Fächerpalme, Urwaldriese mit Brettwurzeln, Bananenstaude, Mangrove, Bambus, Baumfarn, Blütenbaum, Lianenbaum, Papaya | Dschungelbüsche, Hibiskus, Taro, Elefantengras | Vulkanfels, Moosfels, Strandstein, Koralle, Palmstamm, Kokosnüsse, Treibholz |
| landschaft/18 | Gebirge und Eis | Bergfichte, Zirbe, Lärche, Wetterkiefer, Latsche, Schneefichte | Alpenrose, Enzian, Edelweiß, Berggras, Moos | Felsnadel, Felsplatte, Blöcke, Geröll, Schneefels, Wasserfallstufe; Eisberg, Eisscholle, Gletscherblock, Schneewehe, Eissplitter |

- **Bäume sind wenige große Facettenkörper:** Laubkronen aus ein bis fünf Vielflächnern, Nadelbäume als gestapelte Kegel, Stämme kurz und einfarbig.
- **Kleinpflanzen dürfen feiner sein,** bleiben aber einfarbig je Blatt und ohne Textur.
- **Felsen tragen die Biomfarbe:** grau im gemäßigten und nordischen Raum, Terrakotta und Sand im Trockenen, dunkel im Tropischen, Schiefergrau und Rotbraun im Gebirge.
- **Nicht übernommen wird:** die runden Bewässerungsfelder in zoom/05 (Felder bleiben eckig und folgen dem Raster) und die schwarze Kiefer in Blatt 14 (Kiefern sind dunkelgrün).

## Die Folge der Räume

Von der Stadtmitte nach außen folgen die Räume in dieser Reihenfolge. Die Dichte fällt stufenweise, nicht in Ringen: Dichte Bebauung streckt sich entlang der Hauptstraßen und am Wasser.

| Raum | Was dort steht | Vorbild |
| --- | --- | --- |
| Kern | Blockrand Wand an Wand mit grünen Höfen, Markt, Rathaus, Kirche, Läden im Erdgeschoss | stadtbild/03 |
| Blockrandviertel und Reihenhäuser | geschlossene Zeilen, kleine Gärten, Alleen | stadtbild/01 |
| Vorort | Zeilen mit Balkonen, Reihenhäuser, Einzelhäuser mit Hecke, Supermarkt, Schule, Sportplatz | stadtbild/04 |
| Gewerbe und Industrie | Hallen auf umzäunten Rechteckgrundstücken, nie neben Wohnhäusern | stadtbild/02 |
| Stadtrand | Kleingärten, Sportplatz, Friedhof, Gärtnerei, Sortierzentrum der Staatspost, einzelne Höfe | stadtbild/01 |
| Feldflur | Felder mit Hecken und Feldwegen, Höfe, Landstraßen mit Allee, Bäche | landschaft/01 |
| Dörfer und Erzeuger | kleine Orte, Mühle, Molkerei, Sägewerk im Kulturland | stadtbild/06 |
| Forst | Wald mit Schneisen, Schonung, Forsthaus, Hochsitz | landschaft/02 |
| Wildnis | keine Wege, Zäune, Felder oder Häuser | landschaft/03 bis 10 |

Vorschlag für die Breite des Kulturlands (Frage 2): um eine Stadt 4 bis 10 km je nach Einwohnerzahl, um ein Dorf 1,5 km, beidseits einer Fernstraße 500 m. Alles Übrige ist Wildnis; das sind etwa zwei Drittel des Landes.

## Wildnis

- Keine Spur von Menschen: keine Wege, Zäune, Felder, Häuser, Masten oder Grenzsteine. Das Raster ist nirgends zu erkennen.
- Jedes Biom hat mindestens ein Wildnis-Vorbild (Tabelle „Naturräume“). Polkappen, Hochgebirge, Wüsten und ferne Inseln sind immer Wildnis.
- Fernstraßen und Gleise dürfen Wildnis durchqueren. Sie bringen dann nur ihren eigenen Saum mit: Böschung, Brücken, Leitplanken, an Staatsrändern einen Kontrollpunkt.
- In der Wildnis wird nicht gebaut, bis der Spieler dort ein Grundstück kauft. Wildnis hat keine Staatspost und keine Zustellung.

## Ländlicher Raum

- **Feldflur** (landschaft/01): Felder verschiedener Größe, mit dem Abstand zur Stadt größer. Farben nur Wiesengrün, Salbei, Weizengelb und Sand. Kein brauner Acker, kein Zitronengelb, kein Braun-Orange; offener Boden ist heller Sand. Furchen als Streifen in zwei Tönen gibt es nur unter 250 m Abstand.
- **Dazwischen:** Hecken mit Einzelbäumen, Koppeln mit Zaun, sandfarbene Feldwege, Landstraße mit Allee, Bach mit Schilf und kleinen Brücken, Obstwiese, Teich.
- **Höfe:** Wohnhaus, Scheune, Stall, Silos, Traktor, Gewächshaus um einen sandfarbenen Hof. Sie stehen einzeln in der Flur und direkt hinter den Dorfgärten.
- **Forst** (landschaft/02): dichtes Kronendach, Schneisen in den Rasterrichtungen, Schonung in Reihen, Lichtung mit Hochsitz, Forsthaus, Holzlagerplatz, Waldteich.
- **Flusstal und Küste** (landschaft/11, 13): Deich, Steinbogenbrücke, Fachwerkbrücke der Bahn, Bootssteg, Weinberg und Obstwiese am Hang; Leuchtturm, Strand mit Buhnen, Seedeich mit Schafen, kleiner Fischerhafen.
- **Almtal** (landschaft/12): Passstraße mit Kehren, Bahnviadukt, Weiler mit Kapelle, Heustadel, Alm mit Vieh.
- **Erzeuger:** Mühle, Molkerei, Sägewerk, Ziegelei, Bergwerk stehen dort, wo ihr Rohstoff vorkommt, und hängen an einer Landstraße. Sie sind Standorte und Kunden. Rohstoffe werden nie transportiert.
- **Bauten auf dem Land sind klein und selten.** Brücke, Mühle, Leuchtturm, Hochsitz, Almhütte und Forsthaus stehen einzeln und im selben Maßstab wie die Stadt.
- **Felder, Wald, Hecken, Feldwege und Kleingärten sind Flächen der Simulation** (Keith, 09.12. und 10.12.2026). Geplante, noch unbebaute Blöcke einer Stadt sehen wie Feldflur aus; ihre künftigen Straßen sind schon Feldwege.

### Kulisse

Diese Dinge sind zu sehen, haben aber keine Spielwirkung und sind nicht baubar: Seilbahn, Stausee und Windräder (Keith, 10.12.2026); als Vorschlag dazu Frachtkahn, Seilfähre, Fischkutter am Fischerhafen, Lawinengalerie und alle Tiere (Frage 6).

## Dörfer

- **Drei Formen**, gewählt nach Gelände: Straßendorf (zwei Zeilen an einer Straße), Angerdorf (Straße teilt sich um eine Grünfläche mit Teich), Haufendorf (kurze Gassen um die Kirche).
- **Was dazugehört:** Kirche oder Kapelle mit mintgrünem Turmhelm, Feuerwehr, Dorfladen, Höfe mit großen Grundstücken, Obstwiesen. Die Felder beginnen direkt hinter den Gärten.
- **Häuser:** ein bis zwei Geschosse, Satteldach in Terrakotta, Wände in Weiß, Creme und Ziegel.
- **Lage:** im Kulturland an Landstraße, Bach oder Kreuzung. Eingemeindete Orte liegen als kleine dichte Inseln mit eigenem Markt im Stadtteppich.
- Vorschlag (Frage 3): Dörfer sind echte Orte mit Einwohnern, die Pakete bekommen, 6 bis 10 je Staat mit 80 bis 600 Einwohnern. Sie kommen mit dem Bauabschnitt Wirtschaft.

## Städte

- **Form:** ein dichter Teppich ohne Ringe und ohne Schachbrett, der Umriss ist nicht rund. Jedes Viertel hat seine eigene Richtung.
- **Kern** (stadtbild/03): Blockrand mit grünen Höfen. Epochen stehen Wand an Wand: Putz in Weiß und Creme, roter und dunkler Backstein, Flachdachbau der 50er, Glasbau mit Staffelgeschoss. Im Kern stehen 5 bis 7 Geschosse erst ab 15.000 Einwohnern, darunter 3 bis 4. Zum Rand werden die Häuser niedriger und die Grundstücke größer.
- **Farben der Häuser:** Wände nur Weiß, Creme, Ziegel und Ziegel dunkel. Dächer Terrakotta oder Schiefer. Mint-Kupfer nur auf Wahrzeichen und zwei bis drei markierten Altstadtblöcken, nie verstreut.
- **Fassaden sind nie flach.** Fensterrahmen, Gesimse, Balkone, Blumenkästen und Markisen sind Geometrie, auch auf der Hofseite. Glas ist dunkles Blaugrau ohne Spiegelung.
- **Wahrzeichen:** Rathaus und Kirche am Markt ab 4.000 Einwohnern, dazu Bahnhofshalle, Speicher, Tower. Nur Wahrzeichen sind Modelle (Tripo).
- **Markt:** gepflastert, mit Standreihen und Schirmen um den Brunnen.
- **Straßenraum** (stadtbild/05): Erdgeschoss mit Läden, Markisen in Firmenfarben, Cafétische, Packstation, Fahrradbügel, Poller, Laternen, Baumscheiben. Figuren tragen Pakete. Hauptstraßen sind Alleen mit einem Baum alle 10 m auf beiden Seiten, Nebenstraßen haben Bäume alle 12 m im Wechsel.
- **Straßenbreiten:** Wohnweg 10 m, Straße 16 m, Hauptstraße 18 m von Grenze zu Grenze.
- **Grün:** Parks in der Form ihres Blocks (ein Park je 2.500 Einwohner), Höfe, Kirchplatz, Kleingärten am Rand. In geschlossenen Blöcken gibt es keine herrenlose Fläche.
- **Wasser in der Stadt:** Kanäle mit Kaimauer und kleinen Brücken sowie eine Bahntrasse liegen schon im Stadtplan, vorerst ohne Spielfunktion (Keith, 10.12.2026).
- **Vorort** (stadtbild/04): Zeilen mit Balkonen, Reihenhäuser, Einzelhäuser mit Hecke, Schuppen, Trampolin und Pool, Supermarkt mit Parkplatz, Schule, Sportplatz, Spielplatz. Außenbezirke sind verästelt mit Stichstraßen und Wendekreisen.
- **Wachstum und Verfall sind sichtbar:** Baustellen mit Gerüst am Rand, Verfall als dunklere Palettenstufe mit Brettern und Unkraut. Schmutz als Stilmittel gibt es nicht.
- **Öffentlicher Verkehr:** Busse mit Haltestellen. Die Straßenbahn aus den Referenzbildern kommt später (Keith, 10.12.2026).
- **Stadt je Biom:** Vorschlag (Frage 1): überall dieselben vier Wandfarben und zwei Dachfarben; das Biom ändert nur die Mischung, die Dachform und die Bäume an der Straße.

| Biom | Wände überwiegend | Dächer | Straßenbäume |
| --- | --- | --- | --- |
| Gemäßigt | Ziegel, Creme, Weiß | Terrakotta, Schiefer auf Altbauten | Laubkugeln |
| Nordisch | Ziegel dunkel, Ziegel | Schiefer, steiler | Birken, Fichten |
| Trocken | Weiß, Creme | Terrakotta, flach geneigt oder Flachdach | Schirmbäume, Palmen |
| Tropisch | Weiß, Creme | Terrakotta mit weitem Überstand | Palmen, blühende Kronen |
| Gebirge | Creme, Weiß | Schiefer, weit ausladend | Tannenkegel |

## Industrie- und Gewerbegebiete

- Nie neben Wohnhäusern: abgeschirmt durch Baumstreifen und Lärmschutzwand, an einer Hauptstraße bei der Hälfte bis zwei Dritteln des Stadtradius oder am Anschluss der Fernstraße.
- Rechteckige, umzäunte Grundstücke quer zur Straße mit Schiebetor oder Schranke, große Werke mit Pförtnerhaus. Hallen stehen parallel zur Straße.
- Hallen in klein, mittel und groß: helle Wände, Dach in Schiefer, Beton oder Metall, Sockel, Plattenfugen, Farbband unter der Dachkante, Solardächer, Dachlüfter, Silos, bei Fabriken ein Schornstein mit Rauch im Wind.
- Höfe sind genutzt: Lkw und Lieferwagen an Rampen, Auflieger, Container in Palettentönen, Gitterboxen, Paletten, Mulden.
- Vor jeder Halle ein Grasstreifen mit Baumreihe. Breite Straßen mit Wendehammer und Lkw-Parkstreifen, Gleisanschluss, Tankstelle.

## Logistikanlagen

| Anlage | Aussehen | Wo | Wem |
| --- | --- | --- | --- |
| Sortierzentrum der Staatspost | realistisch klein: eine lange Halle mit Torreihe, Hof mit Aufliegern, 1 bis 2 Blöcke | genau eines je Stadt, am Stadtrand (Keith, 10.12.2026) | Staatspost |
| Sortierhalle des Spielers | Halle in Rasterlänge mit Torreihe, Hochregallager als eigener hoher Block, Bürotrakt mit Leitstand, Pförtnerhaus, Lkw-Hof, Fuhrparkhof | eigenes Grundstück | Spieler |
| Zustellstützpunkt | kleine Halle mit 4 bis 8 Toren | Stadtrand, Gewerbegebiet | Spieler |
| Filiale | Laden im Erdgeschoss mit Markise in der Firmenfarbe | Häuserzeile | Spieler |
| Packstation | Wand mit 1 bis 4 Modulen | Gehweg, Supermarkt-Parkplatz | Spieler |
| Hafen | Kai mit Portalkränen, Containerstapel, Bahnumschlag, Zollhof mit Schranken und Flaggen, Backsteinspeicher; Schiffe kurz und spielzeughaft, Container in echter Größe | jede Stadt mit Meer in 5 km, mindestens einer je Staat | öffentlich, Terminals kaufbar |
| Güterbahnhof | Gleisharfe mit bunten Waggons, Portalkran, Lokschuppen, Umschlaghalle mit Lkw-Toren | an der Stammstrecke, mindestens drei Bahnhöfe je Staat | öffentlich, Terminals kaufbar |
| Flughafen | Vorfeld, Tower, Frachthalle mit Torreihe, Hangars, Parkplätze | 5 bis 10 km vor der Stadt, 6 bis 10 je Planet | öffentlich, Terminals kaufbar |
| Grenzübergang | Zollstation mit zwei bis vier Spuren, Schlagbaum, Flaggen, Parkstreifen, Auslandspostamt | ein bis drei je Landgrenze | Staat |

- Innenräume zeigt eine Schnittansicht in 16:9: Bänder, Wendel, Rutschen und Tore klar getrennt, Büro, Leitstand, Pausenraum und Technik sichtbar (logistik/01, 02).
- Fahrzeuge tragen eine klare Lackfarbe, Lieferwagen und Lkw die Farbe ihrer Firma: Koralle, Himmelblau, Senf, Grün, Flieder, Rosa. Die Staatspost fährt in der Kennfarbe ihres Staats.
- Die vollständige Liste der baubaren Gebäude steht im Design-Dokument unter „Baubare Gebäude“.

## Verkehrswege

- **Fernstraßen** verbinden alle Städte einer Landmasse und laufen an den Städten vorbei, Zufahrten zweigen ab. Die Schnellstraße hat zwei Spuren je Richtung, keine achtspurigen Trassen. Am Anschluss liegen Gewerbe und Sortierzentrum.
- **Bahn:** je Staat eine Stammstrecke, große Bögen, höchstens 2,5 Prozent Steigung, Viadukte und Fachwerkbrücken.
- **Brücken** queren Flüsse an schmalen Stellen: Steinbogen auf dem Land, Stahl oder Beton an Fernstraßen.
- **Seewege und Flüge** sind ab dem Bereich Region als feine Linien mit Schiffen samt Kielwasser und Flugzeugen samt Kondensstreifen zu sehen.
- **Grenzen** sind am Boden nie eine gemalte Linie: Zollstation, Grenzsteine im Umkreis von Wegen, Flaggen an Brückenköpfen, in der Wildnis nichts.

## Wasser

- **Zwei Töne:** tiefes Blau in der Mitte, Türkis im Flachen, dazu ein schmaler heller Schaumsaum am Ufer. Kein Glanz, keine Spiegelung.
- **Meer:** Schelf von 3 km bis 50 m Tiefe, Strand, Flachufer oder Kliff je nach Neigung. Seegang folgt dem Wind; Schiffe heben, stampfen und rollen sichtbar.
- **Flüsse:** vom Bach (4 m breit) bis zum Strom (120 m), immer eingeschnitten, mit eigener Wasserfläche unter der Uferkante. Sie enden im Meer oder in einem See.
- **Seen, Moore, Teiche:** ebene Fläche mit Schilfgürtel, Seerosen, Sandstrand oder Felsufer.
- **Kanäle und Hafenbecken:** gerade Kanten in den Rasterrichtungen mit Kaimauer.
- **Je Abstand:** bewegte Wellen und Schaum bis 2,5 km, ruhende Facetten in zwei Tönen mit Brandungssaum bis 8 km, darüber tiefes Blau mit türkisem Flachwasser.

## Himmel, Licht und Wetter

- **Licht:** sonniger Mittag als Maßstab. Warmes Sonnenlicht von links oben, kühles Himmelslicht in den Schattenseiten, Schatten weich, kurz und warm violett-braun, nie schwarz.
- **Tag und Nacht** laufen nach der Ortszeit des Blickpunkts. Nachts leuchten Laternen und Fenster, Städte sind aus der Ferne warme Lichtfelder. Vorschlag (Frage 5): Die Nacht ist ein tiefes Blau und bleibt lesbar, Abnahmebilder entstehen immer am Mittag.
- **Kein Dunst und kein Nebel.** Nur ein schmaler Verlauf ins Himmelblau im letzten Drittel vor dem Horizont und der Atmosphärensaum aus dem All.
- **Wolken:** kantige weiße Klumpen auf 2.000 m, Unterseite kühl getönt, bei Sturm schiefergrau, nie lila. Sie werfen Schatten, lösen sich nahe der Kamera auf und bedecken höchstens 40 Prozent des Bildes.
- **Wetter** kommt aus der Simulation: Wolken ziehen mit dem Wind, Rauch steigt aus Schloten, Regen fällt, Schaumkronen im Sturm.

## Die Welt je Zoombereich

Der Zoom ist stufenlos; die fünf Bereiche sind Namen für Abschnitte des Kameraabstands. Maße, Sichtweiten und Steuerung stehen in `docs/specs/zoomstufen-und-kamera.md`.

| Bereich | Abstand | Neigung | Stadt | Land und Natur | Wasser und Himmel |
| --- | --- | --- | --- | --- | --- |
| Straße `street` | 15 bis 250 m | 45 Grad | Fassaden mit Fenstern und Markisen, Figuren mit Paketen, Möbel, Pflaster und Plattenfugen als Muster | Grasbüschel, Blumen, Ackerfurchen, einzelne Kronen | Wellen, Schaum am Ufer |
| Stadt `city` | 250 m bis 2,5 km | 45 Grad | Blöcke, Dächer, Höfe, Alleen, Verkehr als Ganzes | Felder einfarbig, Bäume als einfache Kronen | Wellen, nur Wolkenschatten |
| Region `region` | 2,5 bis 40 km | 45 auf 75 Grad | Dachteppich, ab 8 km ein Körper je Block in Dachfarbe, Wahrzeichen bleiben | Felder als Flickenteppich, Wald als erhabene Fläche mit gezackter Kante, Gebirge als kantige Rücken | Facetten in zwei Tönen, kantige Wolken mit Schatten |
| Kontinent `continent` | 40 bis 400 km | 75 auf 89 Grad | Terrakotta-Fleck im Umriss der Stadt, Name, Symbole | Biomfarben mit weichen Grenzen, Fernstraßen und Gleise als Linien, Staatsgrenzen | tiefes Blau, türkise Küsten, Wolkenfelder |
| Orbit `orbit` | 400 bis 1.100 km | senkrecht | Fleck, nachts Lichter | Kontinente, Gebirgsketten, Eiskappen | facettierter Ozean, Atmosphärensaum, Sterne |

- Ab 3 km werden eigene Fahrzeuge und Gebäude sowie Häfen, Bahnhöfe und Flughäfen zu Symbolen fester Bildgröße; fremde Autos und Figuren verschwinden.
- Stadtnamen erscheinen ab 15 km, Staatsnamen und Grenzen ab 60 km.
- Mit R und F kippt der Spieler bis 20 Grad und sieht den Horizont (zoom/02, zoom/03).

## Wer baut was

| Entsteht per | Was |
| --- | --- |
| Code | Gelände, Felder, Wald und alle Bäume, Felsen, Schilf, Straßen, Gleise, Kai, Brücken, Hauskörper, Dächer, Fenster, Hallen, Scheunen, Heustadel, Hochsitz, Stege, Container, Pakete, Förderbänder, Zäune, Hecken, Laternen, Poller, Bänke, Marktstände, Brunnen, Wolken, Wasser |
| Tripo | Fahrzeuge, Schiffe, Züge, Flugzeuge, Figuren, Wahrzeichen, Kräne, Geräte, Schmuckteile der Fassaden, geformte Straßenmöbel, Windmühle, Wassermühle, Leuchtturm, Almhütte |

- Alle Farben kommen aus der festen Palette mit 32 Farben. Fahrzeuge haben ein Lackmaterial, das je Exemplar gefärbt wird.
- Jedes Modell liegt als GLB vor, nachbearbeitete zusätzlich als Blender-Datei. Per Code gebaute Teile werden als GLB exportiert.
- Jede Tripo-Charge braucht Keiths Freigabe mit Kosten. Bis ein Modell geliefert ist, steht an seiner Stelle ein Kasten in Zielgröße.
- Die Farbklänge der Biome nennen Töne, die es in der Palette nicht gibt (Weizengelb, Blaugrün, Birkengelbgrün, Moosocker, Smaragd, Eisblau, rotbrauner Fels). Vorschlag (Frage 7): eine eigene Landschaftspalette nur für Boden und Flächen.

## Daten und Zuständigkeit

Jede Fläche außerhalb von Gebäuden hat eine Art. Die Simulation liefert die Flächen als Vielecke mit Art; die Darstellung wählt daraus Farbe, Muster und Bewuchs. Diese Namen sind für alle Threads verbindlich:

| Gruppe | Arten |
| --- | --- |
| Kulturland | Feld (vier Farben), Wiese, Koppel, Obstwiese, Weinberg, Kleingarten, Forst, Schonung, Park |
| Natur | Laubwald, Nadelwald, Tropenwald, Mangrove, Heide, Moor, Steppe, Düne, Strand, Kies, Fels, Schutt, Matte, Schnee, Eis, Salzpfanne |
| Wasser | Meer, See, Fluss, Bach, Kanal, Hafenbecken, Teich, Schilfgürtel |
| Gebaut | Fahrbahn, Gehweg, Platz, Hof, Parkplatz, Kai, Gleisbett, Vorfeld |

| Thread | Verantwortet |
| --- | --- |
| Zoomstufen und Kamera | Kamera, Sichtweiten, Himmel, Wolken, Symbole und Namen |
| Städte und Landschaft | Darstellung der Städte, einfache Fassungen, Blockkörper, Stadtfleck, Umland, neuer Stadtplan |
| Ländliche Räume und Natur | Referenzbilder und Regeln für Biome, Wildnis, Kulturland, Objektblätter |
| Tripo-Assetliste | Modelle, Stilblock, Löschliste, Chargen |
| Weltbild (diese Spec) | Zusammenhalt: Widersprüche zwischen den Specs auflösen und hier festhalten |

## Abnahme

1. Je Vorbild der Tabelle „Vorbilder“ ein Bild aus dem Spiel im selben Blick, nebeneinander gelegt.
2. Sechs Bilder einer Kamerafahrt aus 60 m, 500 m, 5 km, 30 km, 200 km und 1.000 km ohne sichtbaren Sprung in Farbe oder Form.
3. Je Biom ein Bild einer Stadt, einer Kulturlandschaft und einer Wildnis; in der Wildnis ist kein Weg, Zaun, Feld oder Haus zu sehen.
4. Kein Bild verstößt gegen die Verbotsliste des Styleguides.
5. In jeder Stadt steht genau ein Sortierzentrum der Staatspost; kein Industrieblock grenzt an einen Wohnblock.

## Offene Fragen an Keith

| Nr. | Frage | Empfehlung |
| --- | --- | --- |
| 1 | Sehen Städte in jedem Biom gleich aus? | Dieselben vier Wandfarben und zwei Dachfarben überall. Das Biom ändert nur Mischung, Dachform und Straßenbäume (Tabelle unter „Städte“). Bunte mediterrane Fassaden entfallen. |
| 2 | Wie viel Land ist Kulturland? | 4 bis 10 km um Städte, 1,5 km um Dörfer, 500 m beidseits der Fernstraßen. Der Rest, etwa zwei Drittel des Landes, ist Wildnis. |
| 3 | Sind Dörfer echte Orte mit Einwohnern? | Ja, 6 bis 10 je Staat mit 80 bis 600 Einwohnern, gebaut mit dem Bauabschnitt Wirtschaft. Landzustellung wird so zur eigenen Aufgabe. |
| 4 | Bleibt die Ringstraße ab 6.000 Einwohnern? | Nein als Pflicht. Große Städte ab 15.000 Einwohnern dürfen einen unregelmäßigen Grünzug auf Teilen eines alten Walls haben. Entschieden wird am 2D-Plan der neuen Stadtgenerierung. |
| 5 | Wie sieht die Nacht aus? | Tag und Nacht bleiben. Die Nacht ist ein tiefes Blau mit warmen Lichtern und bleibt lesbar; Abnahmebilder entstehen am Mittag. |
| 6 | Was ist reine Kulisse? | Zusätzlich zu Seilbahn, Stausee und Windrädern auch Frachtkahn, Seilfähre, Fischkutter, Lawinengalerie und alle Tiere. Tunnel gibt es vorerst nicht. |
| 7 | Woher kommen die Bodenfarben der Biome? | Eine eigene Landschaftspalette mit höchstens 12 Tönen, nur für Boden und Flächen. Modelle bleiben bei den 32 Farben. |
| 8 | Was geschieht mit überholten Stellen in den Konzepten? | Konzepte bleiben als Verlauf erhalten und bekommen oben einen Hinweis, was überholt ist. In Specs und Design-Dokument wird wirklich gelöscht. |

## Überholte Aussagen

Diese Stellen widersprechen dem Weltbild. Sie werden erst nach Keiths Freigabe entfernt oder ersetzt.

| Nr. | Wo | Überholte Aussage | Es gilt |
| --- | --- | --- | --- |
| 1 | Design-Dokument, Spielwelt | „Meer, Küsten und Häfen (07.12.2026)“: Staaten als Landstreifen, 60 km auseinander | Kontinente der Weltkugel; die Sätze zu Hafen, Schelf und Sturm bleiben |
| 2 | Design-Dokument, Spielwelt | „Bauraster (Keith, 08.12.2026)“: Raster folgt der Straße wie in Manor Lords, eigene Karte je Baufeld, Meshy-Gebäude | Kugelraster nach Dyson Sphere Program |
| 3 | Design-Dokument, Spielwelt | „Zoom bis in den Orbit, erster Schritt“: Zoom bis 2.500 km, ab 2,5 km senkrecht | Zoomstufen und Kamera |
| 4 | Design-Dokument, Spielwelt | „Stadtbild: europäisch gewachsen (07.12.2026)“: erster Generator mit Ringstraße, Wachstum in Ringen von 100 m, Park je 6.000 Einwohner | Stadtbild nach den Referenzbildern |
| 5 | Design-Dokument, Spielwelt und Spec Stadtgenerierung | Straßen sind freie Kurven und schwingen, „kein Raster“ | Richtungen 0, 90 und 45 Grad im Kugelraster, Ecken als Bogen |
| 6 | Design-Dokument, Spec und Konzept Stadtgenerierung | Fassadenfamilien Klinker, Putz und Mediterran, bunte Uferzeilen, Feld `facade` an Modellen | vier Wandfarben, zwei Dachfarben (Frage 1) |
| 7 | Design-Dokument, Weltkugel | „Jede Stadt liegt auf einer eigenen flachen Karte“, „Es gilt eine Weltzeit für alle Städte“, „Bergwerke, Höfe und Dörfer bekommen eigene kleine Karten“ | ein Raum auf der Kugel, Ortszeit je Stadt |
| 8 | Design-Dokument, Optik | „Erste Stadtansicht“: sechs überblendete Bodentexturen, Nebel; „warmes, tiefes Licht“ beim Hafen; Nebel bei Tag und Nacht | Palettenfarben ohne Textur, kein Nebel, Mittagslicht |
| 9 | Design-Dokument, Optik | Reihenhaus-Modelle, Brandwände wegen zackiger Modelle, „Meshy liefert Gebäude nur im fertigen Zustand“, „Code-Teile folgen dem Stil der Meshy-Modelle“ mit Fase | Häuser und Hallen per Code, harte Kanten |
| 10 | Design-Dokument, Spielwelt | Zollstation als Meshy-Modell `bld_customs_station_a`; Minimap mit „Pastellfläche“ bleibt, nur das Modell entfällt | Zollstation per Code oder Tripo |
| 11 | Design-Dokument, erste Zeile der Spielwelt | „15 bis 25 Städte“ | 24 Städte in sechs Staaten |
| 12 | Spec Weltkugel | Zeilen „Tageszeit“, „Ländliche Erzeuger und Dörfer“ (eigene Karten), „Koordinaten im Spiel“ (Nummer der Stadtkarte) | Ortszeit, ein Raum |
| 13 | Spec System-Specs, Abschnitt 5 | Kugel mit 150 km Radius | 350 km |
| 14 | Spec Art-Style | „Leicht überzeichnet, gedrungen und rundlich“; Fase an Code-Teilen; modularer Meshy-Baukasten mit Wandmodulen; „Code-Häuser und Meshy-Häuser gemischt“; Sonderbauten und Hallen als Meshy-Modelle; Abschnitt „Meshy-Pipeline“ mit Reihenhäusern, Terminals und Geräten als Meshy-Modellen; Stadtparzellen in Vielfachen von 4 m; Sprites für die Globusansicht; „Putz Pfirsich“ und „Erde: Äcker“ als Verwendung | Aufteilung Code und Tripo, neuer Stilblock, Budgets der Assetliste |
| 15 | Spec Stadtgenerierung | Ziel „kein Raster“, Ring ab 6.000 Einwohnern, Kreisplätze, Fassaden je Biom, rund 10 fehlende Hausmodelle | neuer 2D-Plan des Threads Städte und Landschaft |
| 16 | Konzept Weltkugel und Konzept Staaten | Tabellen der Zoomstufen nach Kamerahöhe (5 bis 30 km, 70 bis 350 km), Stadtabstände 30 bis 60 km, eigene Karte je Grenzübergang, Zollstation je Fassadenfamilie | Zoomstufen und Kamera, Spec Weltkugel |
| 17 | Konzept Stadtgenerierung | Ring auf der Stadtmauer, Kreisplätze, Fassadenfamilien, Formenkanon mit Fase neben Meshy-Häusern | wie Nr. 15 |
| 18 | Plan Hausbaukasten (online) | Wandmodule, Fenster und Türen über Meshy oder Tripo, 76 Module | Wände und Fenster per Code, Tripo nur für Schmuckteile |
| 19 | Fehlende Spielelemente (online) | Prompt mit „many mint-green copper roofs“, „miniature diorama look“, mehreren großen Sortierzentren; Liste „nicht im Spiel“: Straßenbahn, Schule, Windräder | Mint nur auf Wahrzeichen, ein kleines Sortierzentrum, Straßenbahn später, Schule im Vorort, Windräder als Kulisse |
| 20 | Styleguide (online) | „Die 28 festen Palettenfarben“; Kern pauschal mit 5 bis 7 Geschossen | 29 Farben; 5 bis 7 Geschosse erst ab 15.000 Einwohnern |
