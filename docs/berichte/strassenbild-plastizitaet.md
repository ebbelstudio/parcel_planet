# Straßenbild gegen Referenz 05: Unterschiede, Plastizität, Kopfsteinpflaster

Stand 10.12.2026. Untersuchung ohne Umbau am Spiel. Vorlage: `referenzen/stadtbild/05-strasse-nah.jpg`. Nachbau: `referenzen/haeuser/vergleich/strasse-runde-7.jpg` (Blender, Häuser-Thread). Spiel: eigener Client-Screenshot `plastik-client-strasse.png`. Alle Bilder dieses Berichts liegen im Hauptordner unter `referenzen/haeuser/vergleich/` und beginnen mit `plastik-`.

## Kurzfassung

1. Der größte Unterschied zwischen Spiel und Vorlage ist nicht die Geometrie, sondern die Belichtung im Client. Sonne und Umgebungslicht sind zusammen etwa sechsmal so hell, wie der Bildschirm darstellen kann. Das Tonemapping drückt alles in ein blasses Beige, Schatten sind kaum zu sehen, Farben verlieren Sättigung. Mit kalibriertem Licht (warme Sonne, violettes Himmelslicht, helle Flächen knapp unter Weiß) entsteht der Look der Vorlage ohne jede Textur. Beleg: `plastik-licht-tonemapping.png`.
2. Die Umgebungsverdeckung (SSAO) ist an, wirkt in Bevy aber nur auf das Umgebungslicht, nicht auf Sonnenlicht. In der Sonne bleibt sie deshalb unsichtbar. Kontaktschatten und Kantenabdunklung müssen anders entstehen: Bevys Kontaktschatten für die Kamera und gebackene Verdeckung in den Vertexfarben der Code-Modelle.
3. Kopfsteinpflaster: Mustertextur plus Normal Map aus demselben Code ist der richtige Weg. Parallax bringt bei unseren Kameraabständen nichts Sichtbares. Echte Geometrie sieht nur ganz nah besser aus, flimmert beim Herauszoomen fünfmal so stark wie die Textur und kostet rund 115 Dreiecke je Quadratmeter. Beleg: `plastik-pflaster-ausschnitte.png`, `plastik-pflaster-fern-130m-mipmaps.png`.
4. Texturen ohne Mipmaps flimmern genauso stark wie Geometrie. Bevy erzeugt für Bilder aus Code keine Mipmaps von selbst, sie müssen mitgeliefert werden.
5. Die Stilregel bleibt gewahrt: Alle Muster entstehen per Code aus Palettenfarben, keine Fototextur.

## Bilder

| Datei | Zeigt |
| --- | --- |
| `plastik-client-strasse.png` | Ladenstraße im Client, Kamera 33° wie die Vorlage |
| `plastik-licht-tonemapping.png` | dieselbe Probe viermal: oben links kalibriertes Licht mit TonyMcMapface, oben rechts kalibriertes Licht ohne Tonemapping, unten links kalibriertes Licht mit AgX, unten rechts Lichtwerte des Clients mit TonyMcMapface |
| `plastik-pflaster-referenz-gegen-probe.png` | oben Vorlage, unten Probe (Textur plus Normal Map) im gleichen Maßstab |
| `plastik-pflaster-varianten-nah.png` | Streifen von links oben nach rechts unten: glatte Fläche, nur Mustertextur, plus Normal Map, plus Parallax, echte Geometrie |
| `plastik-pflaster-ausschnitte.png` | Ausschnitte dreifach vergrößert: oben links nur Textur, oben rechts plus Normal Map, unten links plus Parallax, unten rechts Geometrie |
| `plastik-pflaster-varianten-referenzabstand.png` | dieselben Streifen im Abstand der Vorlage (43 m) |
| `plastik-pflaster-fern-130m-mipmaps.png` | 130 m Abstand: links mit Mipmaps, rechts ohne |
| `plastik-pflaster-fern-400m-mipmaps.png` | 400 m Abstand: links mit Mipmaps, rechts ohne |

Die Probe ist ein kleines Programm im Renderer des Spiels (Bevy 0.20.1, SSAO an, SMAA, Schattenkaskaden): `tools/pflaster-probe/`. Es gehört nicht zum Workspace und baut in einen eigenen Ordner.

## Unterschiede Vorlage gegen Spiel, nach Sichtbarkeit

| Rang | Unterschied | Ursache | Bereich |
| --- | --- | --- | --- |
| 1 | Client wirkt blass und flach, Schatten kaum sichtbar, Vorlage hat kräftige violette Schatten und satte Farben | Sonne 12 500 lx und Umgebungslicht 3000 bei Standardbelichtung: besonnte Flächen liegen beim 6-Fachen von Weiß, Schatten beim 3-Fachen; Tonemapping staucht beides zusammen. Vorlage: Schatten hat 20 % der Helligkeit in Rot und Grün, 46 % in Blau | Zoom-Thread (Licht) |
| 2 | Keine Kontaktschatten und keine dunklen Innenkanten in der Sonne | SSAO wirkt nur auf Umgebungslicht; Kontaktschatten nicht eingeschaltet; keine gebackene Verdeckung | Zoom-Thread (Kamera), Stadtbild und Häuser (Vertexfarben) |
| 3 | Fahrbahn im Client ist dunkler Asphalt mit weißen Linien, Vorlage hat helles Pflaster, helle glatte Fahrbahn, Gleise | Straßen im Client kennen nur Asphalt; Belag je Straßenart fehlt | Stadtbild |
| 4 | Pflaster im Nachbau ist ein Schachbrett aus hellen und dunklen Quadraten, Vorlage zeigt ruhige Reihen länglicher Steine mit dunklen Längsfugen | `meshkit::paving::cobbles` legt Quadrate und streut dunkle Steine | Stadtbild |
| 5 | Backstein ist eine rote Fläche mit Querlinien, Vorlage zeigt Steine mit leichter Tonstreuung | Mustertextur für Backstein fehlt noch | Stadtbild (Muster), Häuser (Zuweisung) |
| 6 | Harte Kanten überall, Vorlage hat leicht gerundete Kanten an Bordstein, Sohlbänken, Gesimsen, Fahrzeugen | Code-Modelle ohne Fase | Häuser, Stadtbild |
| 7 | Weißes Haus wirkt lila statt warmweiß, cremefarbenes Haus rosa | Im Blender-Nachbau zu viel violettes Himmelslicht auf besonnten Flächen; im Client umgekehrt alles beige | Zoom-Thread, Häuser (Farbwahl) |
| 8 | Glas ist eine dunkle Fläche, Vorlage zeigt blauen Verlauf mit hellem Schrägstreifen | Glasmaterial ohne Verlauf und ohne Spiegelung | Häuser |
| 9 | Baumkronen kleiner und stumpfer, Stämme länger; Vorlage: Krone etwa 5 m, gelbgrün, Facetten deutlich heller und dunkler | Kronengröße und Farbe im Code-Baum; Facetten brauchen Lichtkontrast aus Punkt 1 | Stadtbild |
| 10 | Figuren 15 % kleiner, große Köpfe, T-Haltung, keine Sitzenden | Modelle und Posen | Asset |
| 11 | Straßenbahn verschmiert, Lieferwagen als Pickup, Autos rund statt kantig | Tripo-Modelle und Texturen | Asset |
| 12 | Balkone weiß und kräftig, Vorlage dunkles feines Eisen; Erdgeschoss des linken Hauses ohne Ladenzone; Café-Innenraum fehlt | Fassadenregeln | Häuser |
| 13 | Bordstein ohne dunkle Rinne, Bordsteinbogen zu eng (3 m statt etwa 8 m) | Straßenbaukasten | Stadtbild |
| 14 | Schattenkanten: Vorlage weich mit wenigen Zentimetern Übergang, Client hart oder gar nicht sichtbar | Schattenkarte 2048 über bis zu 900 m, kein weicher Schatten | Zoom-Thread |
| 15 | Bildausschnitt: Nachbau etwa 10 % weiter weg, Baumstreifen und Fahrbahn breiter als in der Vorlage | Szenenmaße | Häuser (Szene) |

Die Einzelabweichungen je Bildfeld stehen in den Abhaklisten des Häuser-Threads (`abhakliste-runde-5.md` und folgende). Diese Tabelle ordnet sie nach Wirkung.

## Licht: Messung und Vorschlag

Bevy rechnet mit Standardbelichtung EV 9,7, das ist Faktor 1/998. Daraus folgt für eine waagrechte Fläche:

| | Sonne | Umgebung | Besonnt | Schatten |
| --- | --- | --- | --- | --- |
| Client heute (12 500 lx bei 48°, 3000) | 2,96 × Farbe | 3,0 × Farbe | 6,0 × Farbe | 3,0 × Farbe |
| Probe (3800 lx `#FFE8CC` bei 50°, 470 `#B3B3FF`) | 0,93 × Farbe | 0,47 × Farbe, violett | etwa 1,0 bis 1,2 × Farbe | 0,2 bis 0,47 × Farbe |

Gemessen in der Probe auf hellem Boden `#E6D5CF`: Client-Werte ergeben `#EDE1D3` und fast keinen Schatten. Kalibriertes Licht ohne Tonemapping ergibt `#F3CEBE` (Vorlage `#E3C9BB`) mit violettem Schatten. Dasselbe Licht mit TonyMcMapface ergibt `#C3ABA0`, mit AgX `#C3B8B2`: beide dunkeln ab und nehmen Sättigung.

Vorschlag an den Zoom-Thread:

- Lichtmenge so wählen, dass eine besonnte helle Fläche bei 0,9 bis 1,0 landet. Entweder Sonne und Umgebung senken oder die Belichtung der Kamera anheben, das Verhältnis Sonne zu Umgebung etwa 2 zu 1 mit violettem Umgebungslicht.
- Tonemapping für den Tag: ohne (Palettenfarben bleiben, wie sie in der Palette stehen) oder eine sehr flache Kurve. Vorher prüfen: Glanzlichter auf dem Wasser, Lampen bei Nacht, Signallichter. Wenn die ausbrennen, TonyMcMapface behalten und das Licht um etwa ein Drittel heller einstellen als in der Probe.
- Kontaktschatten der Kamera einschalten (Bevy 0.20 bringt sie mit, braucht nur die ohnehin vorhandene Tiefenvorstufe). Das ersetzt die in der Sonne unsichtbare SSAO an Stellen, wo Dinge den Boden berühren.
- Weiche Schattenkante: `soft_shadow_size` der Sonne prüfen. Erste Kaskade enger an die Kamera legen, damit im Straßenzoom ein Schattenpixel unter 5 cm bleibt.
- Blender-Vergleich: `street_scene.py` rendert schon mit Farbansicht „Standard", das entspricht „ohne Tonemapping". Client und Blender passen erst zusammen, wenn der Client dieselbe Wahl trifft.

## Techniken für Plastizität

Kosten gelten für unsere Verhältnisse: Kamera 16 m bis mehrere hundert Meter, flache Palettenfarben, Code-Modelle mit Vertexfarben. Bildraten habe ich nicht gemessen, weil der Mac während der Untersuchung durch andere Builds voll ausgelastet war (Last über 150).

| Technik | Wirkung | Dreiecke | Speicher | Bildrate | Aufwand | GLB-Export | Urteil |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Licht kalibrieren, Tonemapping wählen | sehr groß, trifft jede Fläche | 0 | 0 | 0 | klein | Blender mit Ansicht „Standard" | zuerst |
| Kontaktschatten der Kamera | groß an Boden und Sockeln | 0 | 0 | gering, je Lichtpixel einige Tiefenabfragen | klein | nicht nötig, Blender macht es selbst | ja |
| Vertex-AO: Verdeckung in die Vertexfarbe backen (Laibungen, unter Gesimsen, Wandfuß, Innenecken) | groß, wirkt auch in der Sonne | 0, wenn die Flächen an der Kante schon geteilt sind, sonst ein Streifen je Kante | 0 | 0 | mittel, einmal im Mesh-Baukasten | `COLOR_0`, Blender zeigt es | ja |
| Fasen an sichtbaren Kanten (Bordstein, Sohlbank, Gesims) | mittel, Glanzkante und weicher Übergang | 2 bis 4 je Kantenmeter | 0 | 0 | mittel | ja | nur an großen, hellen Kanten |
| Mustertextur per Code (Helligkeit mal Palettenfarbe) | groß auf Boden, Backstein, Dach | 0 | 256² Grau mit Mipmaps 87 KB, 512² 350 KB je Muster | eine Texturabfrage | läuft im Stadtbild-Thread | Bild im GLB eingebettet | ja |
| Normal Map aus demselben Mustercode | mittel: Fase und Neigung der Steine reagieren auf die Sonne | 0 | 512² zweikanalig 700 KB | eine weitere Abfrage, Tangenten im Mesh | klein, wenn das Muster eine Höhe liefert | `normalTexture`, Blender kann es | ja, für Pflaster, Backstein, Dachziegel |
| Parallax (Höhenkarte) | bei 16 m und 12 mm Fugentiefe nicht sichtbar | 0 | 512² einkanalig 350 KB | 4 bis 16 Abfragen je Pixel zusätzlich | klein | kein glTF-Standard | nein |
| Echte Geometrie je Stein oder Ziegel | nur unter 20 m besser als Normal Map | Pflaster 115 je m², eine Straße 7 × 100 m rund 80 000 | Vertexdaten | Flimmern in der Ferne, braucht zweite Detailstufe | groß | ja | nein für Flächen, ja für Einzelstücke wie Baumscheibe |
| Detailtextur (zweite feine Lage) | klein, wirkt wie Fotorauschen | 0 | wie Mustertextur | eine Abfrage, eigenes Material nötig | mittel | kein glTF-Standard | nein, widerspricht der Stilregel |
| Trim Sheet (ein Atlas mit Profilstreifen für Gesimse, Rahmen, Bänder) | mittel, lohnt bei vielen wiederkehrenden Profilen | 0 | ein Atlas 1024² etwa 1,4 MB | 0 | groß, alle Fassaden brauchen UVs | ja | zurückstellen; Gesimse sind bei uns Geometrie mit Fase, das reicht |
| Decals (Kanaldeckel, Flecken, Markierungen als aufgelegte Flächen) | klein bis mittel | 2 je Stück | gering | gering | vorhanden als aufgelegte Flächen | ja, als Flächen | so weitermachen, keine Projektions-Decals |
| Interior Mapping für Schaufenster | mittel | 0 | eine kleine Raumtextur | eigener Shader | groß | nicht exportierbar | nein; der echte flache Ladenraum des Häuser-Threads ist besser und exportierbar |
| Gebackene AO-Textur (Lightmap) | groß | 0 | je Modell eigene Textur | 0 | groß, braucht eindeutige UVs | ja | nein, Vertex-AO deckt es ab |
| Größere, weichere Schatten (Kaskaden, weiche Kante) | mittel | 0 | Schattenkarten wie heute | gering bis mittel | klein | Blender eigenes Licht | ja, mit dem Lichtpaket |

## Kopfsteinpflaster: der Weg

### Was die Vorlage zeigt

- Längliche Steine in Reihen längs der Straße, in der Seitenstraße dem Bordsteinbogen folgend. Der Häuser-Thread hat 0,30 bis 0,40 m Länge und 0,20 bis 0,30 m Reihenabstand gemessen.
- Reihen gegeneinander versetzt, Steinlängen leicht verschieden.
- Fugen längs der Reihen dunkel blauviolett und 2 bis 3 cm breit, Querfugen schmal und blass.
- Steine in vier bis fünf eng beieinander liegenden graurosa Tönen, kein dunkler Einzelstein.
- Flach. Die Plastizität kommt aus der Fuge und einer schmalen Fase, nicht aus einer Wölbung.

### Rezept (so gebaut in der Probe)

- Kachel 2,56 m, 512 Pixel, 11 Reihen zu 0,233 m, je Reihe 7 bis 8 Steine mit 0,30 bis 0,40 m Länge. Jede Reihe beginnt an einem eigenen Versatz. Die Kachel schließt an allen Rändern nahtlos an.
- Längsfuge 24 mm, Querfuge 8 mm, Ecken mit 3 cm Radius, Fase 24 mm breit.
- Farbe: fünf Steintöne `#C2B2B4`, `#CCBBBB`, `#BAABAE`, `#C8B6B5`, `#BFAFB0`, je Stein noch ±3 % Helligkeit, Fuge `#4A4468`. In der Fase mischt die Farbe 28 % zur Fugenfarbe (gebackene Kantenabdunklung).
- Höhe: Stein 12 mm über der Fuge, je Stein bis ±2,5 % geneigt. Aus der Höhe entsteht die Normal Map. Die Neigung lässt jeden Stein im Sonnenlicht etwas anders aufleuchten.
- UV: u längs der Straße, v quer. Auf einem Bogen folgt u der Bordsteinlinie, dann laufen die Reihen von selbst um die Kurve.
- Mipmaps bis 1 Pixel, lineare Filterung zwischen den Stufen, anisotrope Filterung 16-fach. Normal Map beim Verkleinern neu normieren.

Für das Format des Stadtbild-Threads (`engine/meshkit/src/pattern.rs`: Helligkeit mal Palettenfarbe) heißt das: Die Steintöne werden Helligkeitsstufen 0,94 bis 1,03, die Fuge etwa 0,28. Der violette Ton der Fuge kommt dann aus dem Himmelslicht, weil die Fuge im Schatten liegt. Die Kachel braucht zusätzlich eine Höhe je Pixel, aus der die Normal Map gerechnet wird.

Abweichungen der heutigen Werte in `assets/pipeline/procgen.ron` (Branch des Stadtbild-Threads): `pattern.cobble_rows` hat 1,44 m Kachel mit 4 × 6 gleich langen Steinen. Das sind nur 24 Steine und wiederholt sich sichtbar. Besser 2,56 bis 2,88 m mit verschieden langen Steinen. Die Töne 0,95, 0,88, 0,82 streuen stärker als die Vorlage.

### Messung

Flimmermaß: Kamera um einen halben Pixel seitlich verschoben, mittlerer Helligkeitsunterschied der beiden Bilder auf dem Streifen (0 bis 255), Abstand 130 m.

| Variante | mit Mipmaps | ohne Mipmaps |
| --- | --- | --- |
| glatte Fläche | 0 | 0 |
| nur Mustertextur | 3 | 12 |
| plus Normal Map | 4 | 17 |
| echte Geometrie | 17 | 17 |

- Nah (16 m, näher geht die Kamera kaum): Textur allein liest sich als sauberes, aber flaches Muster. Mit Normal Map bekommt jeder Stein eine helle und eine dunkle Kante. Parallax ist davon nicht zu unterscheiden. Geometrie hat schärfere Fasen und Treppchen an den Fugen.
- Abstand der Vorlage (43 m): Textur und Normal Map sind fast gleich, beide treffen die Vorlage. Geometrie zeigt erste dunkle Sprenkel.
- 130 m: Mit Mipmaps wird die Textur zu einer ruhigen Fläche mit schwacher Körnung. Eine leichte Streifung im Takt der Kachel ist zu sehen. Geometrie und Texturen ohne Mipmaps zerfallen in Sprenkel.
- 400 m: Mit Mipmaps eine glatte Fläche im Mittelton, ohne Mipmaps Rauschen.
- Dreiecke: Geometrie 11 482 auf 100 m² (10 je Stein). Textur 2 auf denselben 100 m².

### Empfehlung

- Mustertextur plus Normal Map auf zwei Dreiecken je Fläche, eine Kachel für alle Pflasterflächen.
- Gegen die Kachelwiederholung beim Herauszoomen: Kachel ab 2,5 m, geringe Tonstreuung, und ab etwa 150 m die Fläche in den Mittelton der Kachel überblenden (`Tile::mean` gibt es dafür schon).
- Keine Geometrie-Nahstufe. Der Gewinn unter 20 m ist klein, der Wechsel der Stufen wäre sichtbar.
- Bögen (Segmentbogenpflaster) nur als zweite Kachel für Plätze. Die Vorlage zeigt Reihen.

## Empfehlung je Fläche

| Fläche | Empfehlung | Bereich |
| --- | --- | --- |
| Kopfsteinpflaster | Mustertextur plus Normal Map nach dem Rezept oben | Stadtbild |
| Gehweg | glatte Fläche in warmem Ton wie in der Vorlage, keine Fugen im Straßenzoom; Bordstein mit Fase und dunkler Rinne als Geometrie | Stadtbild |
| Fahrbahn, Asphalt | glatt; Markierungen als aufgelegte Flächen wie heute; Belag je Straßenart wählbar (Asphalt, helle Fahrbahn, Pflaster) | Stadtbild |
| Backstein | Mustertextur Läuferverband (Stein 24 × 7 cm, Fuge 1 cm, Töne ±4 %) plus schwache Normal Map; Lisenen und Bögen bleiben Geometrie in dunklerem Ton | Stadtbild (Muster), Häuser |
| Putz | ohne Muster; Plastizität über Vertex-AO unter Gesimsen, in Laibungen und am Sockel sowie über das Licht | Häuser |
| Dach Ziegel | Vorlage zeigt glatte Dachflächen mit First und Grat; Mustertextur Ziegelreihen sehr schwach (Kontrast unter 5 %) plus Normal Map, damit die Fläche in der Sonne lebt; First als Geometrie | Stadtbild (Muster), Häuser |
| Dach Schiefer | wie Ziegel, Rautenmuster, noch schwächer | Stadtbild (Muster), Häuser |
| Glas | dunkler Blauton mit Verlauf von oben nach unten über die Vertexfarbe, dazu ein heller Schrägstreifen als aufgelegte Fläche; Rauheit niedrig, damit die Sonne einen Glanz setzt; keine echte Spiegelung | Häuser |
| Schaufenster | echter flacher Ladenraum hinter Glas (gibt es seit Runde 5), innen heller Boden und warme Rückwand, damit er nicht im Schatten versinkt | Häuser |
| Markise | Geometrie mit Volant wie jetzt; Streifen über Vertexfarben; Unterseite dunkler backen | Häuser |
| Bäume | Facettenkugel bleibt; Krone auf etwa 5 m, Ton gelbgrüner; Facetten leben vom Lichtkontrast; Unterseite der Krone über Vertexfarbe abdunkeln | Stadtbild |
| Figuren | keine Textur-Tricks; Größe, Kopf, Posen korrigieren; Kontaktschatten am Boden kommen von der Kamera | Asset |
| Fahrzeuge | klare Farbflächen statt weicher Textur; Fenster als dunkle Flächen mit Glanz; Kanten mit Fase | Asset |
| Möbel, Laternen, Poller | Geometrie wie jetzt, Kontaktschatten von der Kamera | Stadtbild, Asset |

## Arbeitspakete je Bereich

**Zoom-Thread (Licht, `crates/client/world-style.ron`, Kamera)**

1. Licht kalibrieren: besonnte helle Fläche bei 0,9 bis 1,0, Schatten bei 20 % in Rot und Grün und 46 % in Blau, Sonne warm, Umgebung violett. Startwerte aus der Probe: Sonne 3800 lx `#FFE8CC`, Umgebung 470 `#B3B3FF`.
2. Tonemapping für den Tag entscheiden (ohne oder flache Kurve), Wasser und Nacht gegenprüfen.
3. Kontaktschatten der Kamera einschalten, weiche Schattenkante prüfen, erste Schattenkaskade im Straßenzoom enger.
4. Abnahme: Client-Screenshot der Ladenstraße neben der Vorlage, Farbwerte Gehweg besonnt und im Schatten gemessen.

**Stadtbild-Thread (`engine/meshkit`)**

1. `pattern.cobble_rows` nach dem Rezept: längliche, verschieden lange Steine, breite dunkle Längsfuge, schmale Querfuge, Kachel ab 2,5 m, enge Tonstreuung.
2. Muster um eine Höhe je Pixel erweitern, Normal Map daraus, Tangenten und `normalTexture` im GLB-Export.
3. Im Client: Mipmaps der Kachel hochladen, anisotrope Filterung, ab etwa 150 m in den Mittelton überblenden.
4. Belag je Straßenart, Bordstein mit Fase und Rinne, größerer Bordsteinradius an Einmündungen.
5. Muster Backstein, Dachziegel, Schiefer. Vertex-AO als Funktion im Mesh-Baukasten, die Häuser und Stadtdetails nutzen können.
6. Bäume: Kronengröße, Farbton, abgedunkelte Unterseite.

**Häuser-Thread (`crates/procgen/src/building`)**

1. Backstein- und Dachmuster zuweisen, sobald sie da sind.
2. Vertex-AO in Laibungen, unter Gesimsen und Balkonen, am Sockel.
3. Glas mit Verlauf und Schrägstreifen, Ladenraum heller.
4. Fasen an Sohlbänken und Gesimsen, Balkone als dunkles Eisen.

**Asset-Thread (Fahrzeuge, Figuren)**

1. Figuren: Größe, Kopf, Sitz- und Tragehaltung.
2. Fahrzeuge: klare Farbflächen, kantige Formen nach der Vorlage, Straßenbahn neu.

## Geprüft und nicht geprüft

Geprüft:

- Client-Screenshot über den Steuerport des vorhandenen Builds (`pp-client --citizens 20000`, `camera.set`, `screenshot`), Datenstand 3d187f3.
- Probe in Bevy 0.20.1 gebaut und ausgeführt, fünf Läufe (kalibriertes Licht ohne Tonemapping, mit TonyMcMapface, mit AgX, Client-Licht, ohne Mipmaps), je vier Abstände.
- Im Bevy-Quelltext nachgelesen: SSAO wirkt nur auf indirektes Licht (`pbr_fragment.wesl`, `pbr_functions.wesl`), Bilder aus Code haben eine Mip-Stufe, Parallax und Kontaktschatten sind vorhanden.

Nicht geprüft:

- Bildrate und Speicher der Varianten (Mac ausgelastet). Die Speicherwerte sind gerechnet.
- Kontaktschatten und weiche Schatten im Bild (nur im Quelltext gefunden).
- Tonemapping „ohne" im echten Client bei Wasser und Nacht.
- Backstein-, Dach- und Glasvorschläge sind aus der Vorlage abgeleitet, nicht gerendert.
- Kein Umbau am Spiel, deshalb keine Tests und kein Lasttest.
