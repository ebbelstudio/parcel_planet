# Straßenbild Runde 7 gegen Vorlage 05: Unterschiede, Techniken, Pflaster-Rezept

Stand 10.12.2026. Untersuchung im Auftrag von Keith, durchgeführt mit dem Modell Fable nur durch Lesen der Bilder (die Platte des Macs war voll, nichts gerendert oder gemessen). Maße am Bild abgeschätzt, etwa ±20 %. Hex-Werte stammen aus `strassenbild-plastizitaet.md` und der Abhakliste Runde 6. Ergänzt den Bericht `strassenbild-plastizitaet.md`.

Grundlage unter `referenzen/` im Hauptordner: Vorlage `stadtbild/05-strasse-nah.jpg`, Nachbau `haeuser/vergleich/strasse-runde-7.png`, Felder `runde-7-feld-XY.png`, Nahvergleiche `runde-7-nah-{pflaster,cafe,autos,laibungen,tuer}.png`, fünf `plastik-pflaster-*`-Bilder. Nicht angesehen: Nahvergleiche Markise, Bäume, Laternen, `runde-6-nah-*`, `abhakliste-runde-5.md`, `plastik-pflaster-fern-400m-mipmaps.png`.

## Kurzfassung

Die größten Abweichungen sind das Pflaster (zu hell, Schachbrett, falsche Flächen), die Fahrbahn ohne Pflasterband, die Figuren mit Riesenkopf, die Straßenbahn und die milchig-lila Schaufenster. Für das Pflaster reicht Mustertextur plus Normal Map; Parallax und Geometrie lohnen bei unserer Kamera nicht. Der größte Gewinn beim Pflaster kommt aus Helligkeit, Tonstreuung, unterbrochenen Fugen, Bogenführung und der richtigen Flächenverteilung, nicht aus der Höhe.

## 1. Unterschiede je Feld

`feld-XY`: X = Spalte, Y = Zeile (11 oben links). W: H hoch, M mittel, G gering.

### Spalte 1

| Feld | Vorlage | Nachbau | W |
| --- | --- | --- | --- |
| 11 | Schieferdach mit helleren graubraunen Teilflächen | einheitlich dunkles Marineblau | M |
| 11 | Backstein mit einzelnen Steinen, leichte Tonstreuung | rote Fläche mit durchgehenden Querlinien, wirkt wie Holzverschalung | H |
| 11 | Giebelfenster klein, dunkel, ohne weißen Rahmen | große Fenster mit weißem Rahmen und Kreuz | G |
| 11 | Baum oben links, linkes Dach nur als Ecke | orange Dachfläche mit Gaube füllt halbes Feld | M |
| 12 | linkes Haus cremegelb, flache sandfarbene Faschen, kein Gesims zwischen den Geschossen | rosa-weiß, kräftige weiße Gesimsbänder, vorstehende Sohlbänke | H |
| 12 | Fenster fast quadratisch, dunkelbraunes T-Kreuz, Glas blaugrau | schmal und hoch, Glas schwarzblau, Sprossen unsichtbar | H |
| 12 | Regenrinne und graues Fallrohr an der Hausfuge | fehlt | G |
| 12 | Backsteinhaus: ein Bogen oben an der Lisene, Maueranker, weiße Fensterkreuze | dunkler breiter Bogen über jedem Fenster, keine Anker | M |
| 13 | Erdgeschoss links: zwei große dunkle Schaufenster | Tür und Nische, keine Ladenzone | M |
| 13 | Bäckerei: Hängeschild mit Brotrelief, große Brote auf Schrägen, Einblick | leerer Schildkasten, winzige Laibe, Scheibe bläulich-milchig | H |
| 13 | Bote: Mütze, Paket auf der Schulter, Kopf etwa 1/7 der Höhe | Kopf etwa 1/4, Paket vor dem Bauch | H |
| 14 | glatter Gehweg bis zum Bordstein, großer Bordsteinradius | Pflasterstreifen quer über den Gehweg, enge Ecke | H |
| 14 | Seitenstraße graues Pflaster, Reihen im Bogen, dunkle Fugenstriche | fast gehweghell, gerade Reihen, braune Steine in Schachbrettgruppen | H |
| 14 | Lieferwagen: zwei offene Hecktüren, Laderaum mit Kartons | eine Tür als Platte, Laderaum schwarz | M |
| 14 | Laterne mit gelbem Glas, Poller mit gelbem Ring | Laternenkopf dunkel, Poller ohne Ring | G |

### Spalte 2

| Feld | Vorlage | Nachbau | W |
| --- | --- | --- | --- |
| 21 | weißes Haus mit Schweifgiebel, graue Gaube | gerade Traufe, keine Gaube | M |
| 21 | Fassade warmweiß, Schatten grau-violett | Fassade lila, Schatten kräftig violett | H |
| 21 | breite zwei- und dreiteilige Fenster | schmalere Fenster mit dicken weißen Rahmen | M |
| 22 | Erker mit Fenstern auf drei Seiten | Seiten nur dunkle Schlitze | M |
| 22 | volle Blumenkästen gelb/rot | spärlicher, eher rosa | G |
| 22 | Markise mit Volant und dunkler Unterseite | flacher, Unterseite kaum abgesetzt | M |
| 23 | Café: vier Gäste an zwei Tischen, Holzstühle mit Armlehne, dunkler Raum mit Tischen | eine Sitzende, dünne dunkle Stühle, Raum nicht erkennbar | H |
| 23 | Radfahrer fährt | Figur steht neben dem Rad mit schwarzem Klumpen (Modellfehler) | M |
| 23 | Paketstation etwa drei Module, grauer Deckel | schmaler, etwa zwei Module | G |
| 24 | Baumscheibe dunkles Gitter mit Erde | orange-braunes Gitter | M |
| 24 | Bordstein hell, Pflasterband, Gleise als dunkle Doppelrille | dicker grauer Bordstein, Asphalt, dünne blaue Linien | H |
| 24 | Passantin mit normalen Proportionen | großer Kopf, steife Pose | H |

### Spalte 3

| Feld | Vorlage | Nachbau | W |
| --- | --- | --- | --- |
| 31 | rotes Haus 2 glatt, gedeckt rotbraun, dunkle Rahmen mit Kreuz | kräftiges Orangerot, Sprossen unsichtbar, Laibungen schwarz | H |
| 31 | Balkon weißes Haus: Stäbe mit Blumenkästen | weiße Balustrade, weniger Kästen | M |
| 31 | Balkon rotes Haus feines dunkles Eisen | passt, aber breiter und weiter auskragend | G |
| 32 | Laden: klare Scheibe, Boden sichtbar, oranger Kastenausleger, Holztür | lila-milchige Scheibe, dunkle Tür | H |
| 32 | Bote in Blau, schreitend | Chibi-Proportion | H |
| 33 | Krone groß, gelbgrün | etwa 15 % kleiner, blaugrün, Stamm länger | M |
| 33 | Räder kräftig | dünn, blass | G |
| 33 | Mülleimer dunkelgrau | grün | G |
| 34 | Pflasterband am Bordstein, Rillenschienen, gepflasterte Bucht | Asphalt, Linien statt Schienen | H |
| 34 | Auto kantig, flache Farben, in der Bucht | rundes, sattblaues Auto, steht auf dem Gleis | H |

### Spalte 4

| Feld | Vorlage | Nachbau | W |
| --- | --- | --- | --- |
| 41 | cremefarbenes Haus ohne Geschossgesimse, sandfarbene Faschen | beige Gesimsbänder je Geschoss | M |
| 41 | Apothekenkreuz als plastischer Ausleger | flaches Kreuz in der Scheibe | M |
| 41 | Schaufenster dunkles Glas mit Rahmen | helllila, milchig | H |
| 42 | zwei kantige Autos schräg in der Bucht | ein Tripo-Transporter längs | H |
| 43 | Tram: hellgraues Dach mit Aufbauten, Drahtbügel, sauberes Gelb | schwarzes Dach, verschmiertes Gelb, flache Tafel, großer Faltenbalg | H |
| 44 | orange Dächer mit Gauben, Pflaster jenseits der Gleise | violette Wandscheibe ohne Dach, Asphalt | M |

### Ganzes Bild

- Nachbau weich und unscharf, Vorlage mit harten klaren Kanten (vermutlich Entrauscher oder Schärfentiefe im Render).
- Mehr Violett auf besonnten hellen Flächen im Nachbau.
- Kontaktschatten in der Vorlage unter Stühlen und Rädern kompakter.

## 2. Technik je Unterschied

| Unterschied | Technik | Warum |
| --- | --- | --- |
| Backstein als Querlinien | Mustertextur Läuferverband, schwache Normal Map | Vorlage zeigt Tonstreuung je Stein |
| Rotes Haus 2 | gedecktere Palettenfarbe, kein Muster | Vorlage dort glatt |
| Dächer | Teilflächen und First in zweitem Ton; Muster höchstens 5 % Kontrast | Vorlage zeigt Flächen, keine Ziegel |
| Sprossen unsichtbar | Glas heller blaugrau mit Verlauf; Sprossen 4 bis 5 cm, 2 cm vor dem Glas | dunkel auf dunkel hebt sich nicht ab |
| Laibungen zu schwarz | 12 bis 15 cm tief, Laibung in Fassadenfarbe, Abdunklung nur oben | Vorlage zeigt schmalen weichen Schatten |
| Gesimsbänder, Faschen | flache Fasche (3 cm vor, 12 cm breit, sandfarben), Gesims nur über dem Erdgeschoss | Fassadenregel |
| Milchige Schaufenster | dunkles teiltransparentes Glas statt hellem Lila, innen heller Boden und warme Rückwand, Schrägstreifen | milchig entsteht aus hellem deckendem Glas plus violettem Himmelslicht |
| Bäckereiauslage | Laibe 30 bis 40 cm, drei schräge Bretter, Relief am Schild | Laibe sind unter 2 Pixel |
| Café | flacher Raum 2 m tief mit Tischen, Volant, Unterseite dunkler | Geometrie fehlt |
| Figuren | bessere Modelle: Kopf 1/7, Sitzclip je Stuhl, Radfahrpose, Paket auf der Schulter | keine Texturtechnik hilft |
| Tram, Autos | flache Farbflächen statt Tripo-Textur, kantig, Drahtbügel als Geometrie | Verschmierung kommt aus der Textur |
| Parkposition | zwei Autos schräg in gepflasterter Bucht, keins auf dem Gleis | Szene |
| Fahrbahn | Pflasterband, glattes Gleisbett, Rillenschiene als 6 cm dunkle Doppelfläche | Flächen reichen, keine Höhe nötig |
| Bordstein | 15 cm, hell, 2 cm Fase, dunkle Rinne, Radius etwa 8 m | lange helle Kante, Fase lohnt |
| Kleinteile | Baumscheibe dunkel, Poller mit gelbem Ring, gelbes Laternenglas, grauer Mülleimer | Palettenfarbe |
| Bäume | Krone etwa 5 m, gelbgrüner, Unterseite dunkler | |
| Lila Stich, Unschärfe | Himmelslicht schwächer oder weniger gesättigt, Sonne wärmer, ohne Schärfentiefe | Licht |

### Wo Höhenkarte und Normal Map sichtbar werden

Maßstab: 16 m etwa 113 px/m, 43 m (Vorlage) 42 px/m, 130 m 14 px/m, 400 m 5 px/m.

| Fläche | Sichtbar? |
| --- | --- |
| Kopfsteinpflaster | bis etwa 30 m als helle und dunkle Steinkante, bei 43 m nur leichte Streuung, ab 100 m nichts |
| Backstein | schwach bis 25 m; Fuge 1 cm ist bei 43 m 0,4 Pixel, die Mustertextur trägt, Normal Map kann entfallen |
| Dachziegel | lohnt eher (steile Fläche zur Sonne), aber sehr schwach halten, Vorlage zeigt glatte Dächer |
| Putz, Gehweg, Asphalt, Glas, Markise | nein |
| Parallax | nirgends sichtbar |

Kosten Normal Map: 0 Dreiecke, je Muster 512² zweikanalig etwa 700 KB mit Mipmaps, Tangenten im Mesh (16 Byte je Vertex).

## 3. Kopfsteinpflaster

### Vorlage

- Steine länglich, leicht trapezförmig, Ecken leicht gerundet; etwa 0,35 bis 0,45 m lang, Reihen 0,22 bis 0,28 m.
- Reihen versetzt, unregelmäßig (ein Drittel bis halber Stein), Längen streuen.
- Wichtigster Befund: Die dunklen Längsfugen sind keine durchgehenden Linien, sondern kurze blauviolette Striche; je Stein ist ein Teil der Längsfuge dunkel, der Rest nur leicht dunkler. Breite 2 bis 3 cm. Querfugen fast unsichtbar.
- Enge Tonstreuung, vier bis fünf Grau-Rosa-Töne, kein dunkler Einzelstein; Fläche 15 bis 20 % dunkler und grauer als der Gehweg.
- Keine Wölbung, keine Lichtkante, kein doppelter Umriss.
- Reihen folgen dem Bordsteinbogen als Ringe.
- Bordstein etwa 15 cm hell, darunter dunkle Linie, dann erste Reihe parallel.
- Zwischen Bordstein und Gleisbett ein bis zwei Reihen größerer Platten (etwa 0,5 × 0,3 m); Gleisbett glatt grau-mauve, Schienen dunkle Doppelrillen; jenseits drei bis vier Reihen helleres Pflaster.
- Parkstreifen: Pflaster dunkler als der Gehweg, Reihen längs.

### Vergleich

- Runde 7: fast gehweghell, braune Schachbrettflecken, gleichmäßige Fugen, gerade Reihen, Pflaster auch auf dem Gehweg, kein Band an den Gleisen.
- Probe Textur plus Normal Map: Form, Verband, Streuung gut; aber jeder Stein rundum gleich umrandet, nah doppelter Umriss durch die Fase, zu rosig und hell, exakt rechteckig.
- Parallax: nicht von der Normal Map zu unterscheiden.
- Geometrie: harte Stufen, wirkt wie Betonpflaster, zerfällt bei 130 m.

### Bewertung

| Variante | Urteil |
| --- | --- |
| Mustertextur allein | trägt ab etwa 30 m das ganze Bild; Pflicht |
| plus Normal Map | Gewinn nur unter 30 m; billig, also ja |
| Parallax | nein |
| echte Geometrie | nein |
| Mischung nah/fern | keine Geometriestufe; nur Überblenden in den Mittelton |
| Decals für den Bogen | nein; Bogen über UV-Führung |

### Rezept (Vorschlag, nicht gerendert)

- Kachel 2,88 m, 512 Pixel, nahtlos; 12 Reihen zu 0,24 m; je Reihe 7 bis 8 Steine mit 0,32 bis 0,46 m; Reihenversatz zufällig 30 bis 55 % der Steinlänge.
- Form: jede Steinecke ±12 mm längs verschoben (leichte Trapeze), Eckradius 2 cm.
- Fugen: längs 24 mm, quer 8 mm.
- Helligkeit: Steine 0,94, 0,97, 1,00, 1,02, 1,04, dazu ±2 % je Stein. Längsfuge je Stein in zwei Abschnitte: 40 bis 70 % der Steinlänge mit 0,30, der Rest 0,78. Querfuge 0,88. Keine dunklen Einzelsteine.
- Palettenfarbe grauer als `pavement_warm`, Mittelwert 15 bis 20 % unter dem Gehweg; vorher mit Pixelwerkzeug messen.
- Höhe für die Normal Map: Oberseite plan, Kantenrundung 11 mm breit als Viertelkreis auf −8 mm (längs) bzw. −3 mm (quer), Fugensohle flach, je Stein ±1,5 % Neigung; keine Farbmischung in der Fase; Normal Map per Sobel, je Mip-Stufe neu normiert.
- UV gerade: u längs der Straße, 1 Einheit = 2,88 m; Streifenbreiten Vielfache von 0,24 m.
- UV im Bogen: u = Bogenlänge, v = Abstand vom Bordstein; Ringe zu 1,44 m (6 Reihen), jeder mit eigenem mittlerem Radius (Verzerrung unter ±8 % bei 8 m Innenradius); Segmente alle 7,5°, Viertelbogen mit vier Ringen 96 Dreiecke.
- Ränder: Bordstein 15 cm mit 2 cm Fase, 3 cm Rinne in Fugenhelligkeit; Band am Gleis aus derselben Kachel um 1,4 gestreckt, 0,48 bis 0,72 m breit; Gleisbett glatt, Schienen zwei 6 cm dunkle Streifen mit 3 cm Abstand.
- Filterung: Mipmaps bis 1 Pixel, trilinear, anisotrop 16-fach; Normal-Stärke ab 60 m auf 0 bei 120 m; Albedo 150 bis 250 m in den Mittelton.
- Kosten: 2 Dreiecke je Fläche, 350 KB Helligkeit plus 700 KB Normal Map einmal für das Spiel.

### Sichtbarkeit

| Abstand | Sichtbar |
| --- | --- |
| 16 m | Stein 45 × 27 px: Normal Map als weiche Kante, Neigung als Helligkeit |
| 43 m | Stein 17 × 7 px: nur Verband, Streuung und unterbrochene Fugen |
| 130 m | nur Reihenstreifung und Mittelton |
| 400 m | einfarbig |

## 4. Die 15 wichtigsten Schritte

1. Pflaster nach Rezept: dunkler und grauer als der Gehweg, keine dunklen Einzelsteine, unterbrochene Längsfugen. (Stadtbild)
2. Flächen wie die Vorlage: glatter Gehweg, Pflaster nur in Seitenstraße, Parkbucht und Band am Gleis; Bordsteinbogen etwa 8 m mit Ring-UV. (Stadtbild; Szene)
3. Licht: weniger violettes Himmelslicht, scharfer Render; Client-Licht kalibrieren. (Licht/Zoom)
4. Figuren: Kopf 1/7, alle Café-Stühle besetzt, Radfahrpose. (Asset)
5. Schaufenster klar statt milchig. (Häuser)
6. Straßenbahn mit flachen Farbflächen, hellgraues Dach, Drahtbügel. (Asset)
7. Backstein-Mustertextur; rotes Haus 2 glatt und gedeckter. (Stadtbild, Zuweisung Häuser)
8. Fenster: Glas heller blaugrau mit Verlauf, Sprossen in der Farbe der Vorlage (weiß im Backsteinhaus, dunkelbraun in den Putzhäusern), Laibung flacher. (Häuser)
9. Gleisbett mit Rillenschienen, Pflasterband, Bordstein mit Fase und Rinne. (Stadtbild)
10. Autos kantig, zwei schräg in der Bucht, keines auf dem Gleis; Lieferwagen mit Laderaum. (Asset; Szene)
11. Putzhäuser links und rechts: Gesimsbänder weg, sandfarbene Faschen, Cremegelb, Ladenzone links. (Häuser)
12. Café-Raum unter der Markise, Volant, Holzstühle; Bäckerei mit großen Laiben und Reliefschild. (Häuser)
13. Vertex-AO unter Gesimsen, Balkonen, Markise, in Laibungsecken; Kontaktschatten im Client. (Häuser; Licht/Zoom)
14. Bäume größer und gelbgrüner, dunkle Baumscheibe, gelbes Laternenglas, Poller mit Ring, grauer Mülleimer. (Stadtbild)
15. Details: Schweifgiebel, Erkerfenster, Apothekenkreuz als Ausleger, Dachteilflächen, Häuser gegenüber mit Dach. (Häuser)
