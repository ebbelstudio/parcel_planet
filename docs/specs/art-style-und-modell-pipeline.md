# Art-Style und Modell-Pipeline

Jedes 3D-Modell durchläuft dieselbe feste Pipeline: Tripo erzeugt die Rohform (bis 08.12.2026 Meshy, dessen Modelle bleiben), ein automatischer Nachbearbeitungsschritt zwingt es auf Palette, Maßstab und Pivot, eine Prüfung entscheidet über die Aufnahme. Kein Modell kommt ohne diese Prüfung ins Spiel. Zuständig: Thread "3D-Modelle mit Meshy".

## Stilregeln

- **Low-Poly mit flachen Flächen.** Klare, kantige Grundformen, jede Fläche eine Farbe, keine Fototexturen, kein Rauschen, keine feinen Details.
- **Leicht überzeichnet.** Gebäude und Fahrzeuge etwas gedrungen und rundlich, Figuren mit großem Kopf (Kopf zu Körper 1 zu 4,5). Eigene Formensprache, keine Nachbildung bestehender Spiele.
- **Warme Farben aus der festen Palette.** Kein reines Schwarz und kein reines Weiß. Schattenfarbe ist ein warmes Violett-Braun.
- **Kein Text und keine Logos auf Modellen.** Schilder, Beschriftungen und Firmenlogos kommen zur Laufzeit als Aufkleber auf Andockpunkte, damit sie übersetzbar und pro Firma färbbar bleiben.
- **Lesbar aus der Schrägansicht.** Jedes Modell muss aus 45 Grad von oben (Keith, 10.12.2026; vorher 35 Grad) und aus 150 m Kameraabstand an seiner Silhouette erkennbar sein.
- **Licht macht die Stimmung, nicht die Textur.** Keine eingebackenen Schatten oder Glanzlichter. Die Engine liefert warmes Sonnenlicht, kühles Himmelslicht, weiche Schatten und leichte Umgebungsverdeckung.
- **Zustände für Gebäude und Straßen.** Jedes Gebäude zeigt fünf Zustände: Baustelle mit Fundament, Baustelle mit Rohbau und Gerüst, fertig, leicht verfallen (abgeblätterte Farbe, Bretter vor Fenstern), stark verfallen (Unkraut, Efeu, Schutt). Meshy liefert nur den Zustand „fertig“. Die anderen vier und die Instandsetzung mit Gerüst erzeugt `crates/procgen` als Überlagerung aus der Bounding Box des Gebäudes (Keith, 07.12.2026). Verfall dunkelt die Farben des Modells um ein oder zwei Stufen auf dunklere Palettenwerte ab (Tabelle `darker` in `assets/pipeline/procgen.ron`). Neue Farben entstehen dabei nicht. Straßen sind ein Baukasten in vier Breiten (Wohnweg, Straße, Hauptstraße, große Hauptstraße mit Grünstreifen) mit Kreuzungen, Kurven, Enden und Übergängen, jeweils als Baustelle, fertig und abgenutzt in zwei Stufen (Flicken, Schlaglöcher, Risse, Unkraut). Auch sie entstehen per Code.
- **Per Code statt Meshy (Keith, 07.12.2026).** Was festen Regeln folgt, erzeugt `crates/procgen` im selben Stil (flache Flächen, nur Palettenfarben, Pivot unten mittig): Straßen, Zäune, Hecken und Mauern, Strommasten, Laternen, Gleise und Weichen, Felder, Bodendecke, Flüsse und Brücken, Baustellen, Gerüste und Verfall, Pakete und Container, Ladeflächen, Kaimauern, Bahnsteige, Start- und Landebahnen, Rollwege und Vorfeld, Wolken, Rauch und Regen sowie Seegang. Für das Stadtbild kommen Fahrbahnmarkierungen (Haltelinien, Pfeile, Parkbuchten, Parkplätze), Gehwegfugen, Ampeln, Gartenteile (Rasen, Wege, Terrassen, Teiche, Pools), Füllwände für Keilspalten, Dachränder, Dachgeräte und Schornsteine hinzu. Für einen einheitlichen Stil bekommen freistehende Kästen eine Fase (`bevel.wall`), wie die abgeschrägten Kanten der Meshy-Modelle. Teile, die an Nachbarteile stoßen (Straßen, Kai, Bahnsteige), bleiben ohne Fase, damit keine Rillen entstehen. Pakete übernehmen die Stufendetails der Meshy-Pakete (07.12.2026). Blumen baut die Asset-Pipeline ebenfalls per Code (`nat_flower_*`). Fahrzeuge, Figuren und Sonderbauten wie Hallen, Kräne, Bahnhof, Tower und Hangar bleiben Meshy-Modelle.
- **Gebäudebaukasten (Keith, 08.12.2026).** Wohnhäuser, Wohnhäuser mit Laden im Erdgeschoss und einzelne Läden entstehen zusätzlich per Code (`crates/procgen`, Modul `building`), freistehend und als geschlossene Zeile in jeder Grundstücksbreite und -tiefe. Angebaute Seiten sind glatte Brandwände ohne Überstand. Eckhäuser bekommen an der zweiten Straße eine zweite geschmückte Fassade, bei Läden läuft das Schaufenster um die Ecke. Je Haus würfelt der Baukasten aus Startwert und Hausschlüssel: Geschosse, Dachform (traufständig, giebelständig, Treppengiebel, Mansarde, Walm, flach), Klinker oder farbigen Putz, Fensterform, Fensterläden, Blumenkästen, Gesimse, Zahnfries, Ecksteine, Balkone, französische Balkone, Erker, Gauben, Schornsteine, Schaufenster, Schildband und Markise. Fassaden sind nie flach (Keith: Ornamente und Balkone). Läden tragen die Andockpunkte `socket_sign`, `socket_partner_1` und `socket_partner_2`, jedes Haus `socket_door` und `socket_mailbox`. Auch die Hofseite ist ausgestattet (Keith, 08.12.2026: nichts Flaches, auch dort Balkone und Blumenkästen): gerahmte Fenster, Blumenkästen, eigene Balkone, Hintertür mit Vordach. Schuppen im Hof entstehen ebenfalls per Code, Hinterhäuser sind gewöhnliche Häuser auf kleiner Grundfläche. Budget: Wohnhäuser bis 2.600 (mehr als die 2.000 der Tabelle, weil zwei Seiten geschmückt sind), Läden und große Häuser bis 4.000, Eckhäuser bis 4.800 Dreiecke. Vergleich mit den Meshy-Reihenhäusern: `assets/contact-sheets/sheet_2026-12-08_buildingkit_meshy-und-code.png`. Freistehende Wohnhäuser, etwa Einfamilienhäuser am Ortsrand, haben in der Regel ein Satteldach mit Giebel und nur selten ein Flachdach (Keith, 08.12.2026). In der Stadt werden Code-Häuser und Meshy-Häuser gemischt (Keith, 08.12.2026); Sonderbauten bleiben Meshy.
- **Hallen für Gewerbe und Industrie (Keith, 08.12.2026).** Werkstätten, Lagerhallen, Fabriken und Supermärkte in klein, mittel und groß entstehen ebenfalls per Code (`crates/procgen`, Modul `industry`), in beliebiger Breite und Tiefe und im Stil der Wohnhäuser: Sockel, Plattenfugen, Pfeiler, Farbband unter der Dachkante; Flachdach mit Attika, Lichtbändern und Lüftungsgeräten, Sheddach mit verglasten Zähnen, flaches Satteldach oder Tonnendach. Der Körper ist keine scharfkantige Kiste: gefaste Ecken, dicker Sockel, dicker farbiger Dachrand, Blechrippen als Relief, dicke Rahmen (Keith, 08.12.2026). Die Straßenseite trägt Büroteil, Eingang und Firmenschild, die Hofseite Ladetore auf Lkw-Höhe (Rampe mit Vordach und Paletten oder Torabdichtungen), ebenerdige Rolltore und Lüftungsgitter. Fabriken haben einen Schornstein, Supermärkte eine Glasfront mit Eingangsportal und Vordach. Budget 1.500, 3.000 und 4.500 Dreiecke je Größe.
- **Modularer Meshy-Baukasten (Keith, 08.12.2026).** Die per Code gezeichneten Häuser werden durch einen Baukasten aus Meshy-Modulen ersetzt: Wandmodule 2 m breit und 3 m hoch (Erdgeschoss mit Gewerbe 4 m), Drehpunkt unten Mitte auf der Wandebene, plane Seitenkanten, Farbrollen statt fester Farben, Zusammenbau per Regeln im Code. Erdgeschosse mehrstöckiger Häuser können Laden, Kiosk oder kleine Werkstatt enthalten. Jedes Modul wird in Blender auf Rastermaß gebracht. Die Code-Häuser bleiben im Spiel, bis der Ersatz steht. Plan mit Modulliste, Stufen und Credits: https://claude.ai/artifact/Ua7QZpDvv8NwEEnErGXWE9
- **Stand Stufe 0 des Baukastens (08.12.2026).** Der Zusammenbau steht (`crates/procgen`, Modul `modkit`): Ein Haus ist eine Liste von Modulen auf dem Raster, mit Laden, Kiosk oder Werkstatt im Erdgeschoss. Wohnmodule unter einem 4 m hohen Erdgeschoss tragen ein 1 m hohes Schildband. Das Werkstatttor ist zwei Zellen breit. Dach, Seitenwände und glatte Wandzellen baut weiter der Code. Für die 12 Module der Stufe 1 gibt es Vorlagen (`bld_kit_*`), Platzhalter in gleicher Größe und das Blender-Skript `tools/asset-pipeline/blender/kit_fit.py`, das ein Meshy-Modul ins Raster bringt. Bestellt ist noch kein Modul. **Entfallen am 10.12.2026 (Keith):** Häuser baut jetzt die Hausbibliothek in `crates/procgen/src/building/` aus Beschreibungen nach den Referenzhäusern; der Modulbaukasten `modkit` ist gelöscht, Tripo-Module werden nicht bestellt.
- **Baukasten auf dem Kugelraster (09.12.2026).** Die 2-m-Zelle des Baukastens ist die Zelle des Baurasters (`docs/konzepte/bauraster.md`). Grundflächen von Häusern sind Rechtecke ganzer Zellen (Breite und Tiefe in Zellen). Weil eine Zelle Ost-West je nach Breitengrad 1,90 bis 2,10 m misst, wird ein Haus auf den Nennzellen geplant und als Ganzes um den Faktor seiner Rasterzeile gedehnt: entlang der Straße, wenn die Straße Ost-West läuft, sonst in der Tiefe. Module, Türblätter und Code-Teile bekommen dieselbe Dehnung, Höhen bleiben. Runde Formen fallen bei höchstens 5 % nicht auf und werden mitgedehnt, bis ein Modul sichtbar leidet.
- **Dreiecksbudget der Module (Keith, 08.12.2026).** Ein Wandmodul darf bis 1.500 Dreiecke haben, Balkon, Gesims und Gaube bis 1.200 (Keith, 08.12.2026, nach der ersten Tripo-Charge; vorher 400). Bei 400 zerreißen die runden Formen, das zeigten die Probe und die Aufsätze. Die per Code gebauten Platzhalter (höchstens 100 Dreiecke je Modul, ein ganzes Haus unter 4.000, mit sechs Geschossen oder über 14 m Breite unter 5.600) bleiben als Fernstufe: Nah zeichnet die Stadtansicht die Module als Instanzen, weit weg das zusammengesetzte Platzhalter-Haus. Glas und Türen dürfen bis 15 cm hinter der Wandfläche liegen.
- **Tripo-Probe und Budget der Wandmodule (Keith, 08.12.2026).** Ein Probemodul (Fenster mit Läden) über Tripo: Text direkt in Smart Mesh traf Form und Farben schlecht; ein Konzeptbild aus der Meshy-Pipeline, daraus Tripo HD (Image to Model, 15 Tripo-Credits) traf das Konzept fast genau. Auf 400 Dreiecke dezimiert zerfiel es, mit 1.500 blieb es sauber. Deshalb haben Wandmodule ein Budget von 1.500 Dreiecken, Überlagerungen und Gauben bleiben bei 400. Fensterglas und Türblätter dürfen bis 15 cm hinter der Wandfläche liegen (`recess_m` in `assets/pipeline/kit.json`). Bilder: `assets/contact-sheets/sheet_2026-12-08_tripo-probe_*.png`.
- **Nur noch Tripo (Keith, 08.12.2026).** Meshy-Credits sind aufgebraucht und werden nicht nachgekauft. Alle neuen Modelle entstehen über Tripo; bestehende Meshy-Modelle bleiben im Spiel. Das gilt auch für den Hausbaukasten: Wo dieser Abschnitt „Meshy-Module“ sagt, sind ab jetzt Tripo-Module gemeint.
- **Erste Tripo-Charge des Hausbaukastens (08.12.2026).** Alle 12 Module direkt aus Text über Tripo HD (Text to Model, 15 Credits je Modell, 3 Module wiederholt). Die 9 Wandmodule sind mit 1.500 Dreiecken brauchbar: Stil und Farben passen, typische Fehler sind ein zusätzliches Fenster oder eine Dachkante. Die Aufsätze (Balkon, Gesims, Gaube) zerfallen bei 400 Dreiecken, bei 1.200 sind Balkon und Gaube erkennbar. Keith hob deshalb das Budget der Aufsätze auf 1.200 an; das Gesims ist so einfach, dass es besser per Code entsteht. Bilder: `assets/contact-sheets/sheet_2026-12-08_tripo-kit_*.png`. Werkzeug: `pp-assets tripo-prompt`, `tripo-import`, `kit`, Einstellungen in `assets/pipeline/tripo.json`.
- **Blender-Regel (Keith, 08.12.2026).** Jedes Modell liegt in einem Format vor, das Blender öffnet: GLB, nachbearbeitete Modelle zusätzlich als Blender-Datei.

## Referenzbilder und Styleguide

Wie Parcel Planet aussieht, legt der Style- und Designguide fest: https://claude.ai/artifact/ASqo19gR3knt5m9dut83fm. Maßstab sind die Stilanker `stadtbild/01-region-hamburg` und `stadtbild/03-altstadt`; jedes neue Referenzbild und jedes Modell wird an ihnen gemessen. Der Guide nennt je Thema (Altstadt, Vorort, Dorf, Industrie, Sortierzentrum, Hafen, Flughafen, Güterbahnhof, Fahrzeuge, Figuren, Zoomstufen) ein Vorbild unter den Referenzbildern, die Verbotsliste und die Firefly-Arbeitsweise. Die Bilder liegen auf Keiths Mac im Hauptordner unter referenzen/ und nicht in git (siehe CLAUDE.md).

Entscheidungen von Keith (10.12.2026):

- 45 Grad ist der Standardwinkel für Referenzbilder, Startkamera der Stadtansicht und Lesbarkeitsprüfung der Modelle.
- Dunkler Backstein bekommt die Palettenfarbe „Ziegel dunkel“ #8E4A3A, nur für Wände.
- Mint steht auf Dächern nur bei Wahrzeichen (Rathaus, Kirche) und markierten Altstadtblöcken.
- Keine Schrift, keine Konturlinien, kein Schmutz, kein Voxel-Look, keine echten Automarken.

## Palette

32 feste Farben (Salbeigrün und Tannengrün am 07.12.2026, Flieder und Rosa am 08.12.2026 von Keith ergänzt, damit sich die sechs Staatsfarben klar unterscheiden; Ziegel dunkel am 10.12.2026 nach den Referenzbildern der Altstadt; Glas dunkel, Sandstein und Terrakotta hell am 10.12.2026 für die Code-Häuser nach den Referenzhäusern). Modelle verwenden nur diese Farben. Die Nachbearbeitung setzt jede Texturfarbe auf den nächsten Palettenwert.

| Gruppe | Name | Hex | Verwendung |
| --- | --- | --- | --- |
| Natur | Wiese | #8DBF5A | Gras, Parks |
| Natur | Laub dunkel | #5E9A47 | Bäume, Hecken |
| Natur | Salbeigrün | #A3B58A | Blätter, Kakteen, ruhige Flächen |
| Natur | Tannengrün | #3D6B4C | Nadelbäume, Schatten im Laub |
| Natur | Sand | #E8CF94 | Strand, Wege |
| Natur | Erde | #B98A5E | Äcker, Baustellen |
| Natur | Fels | #9C8F86 | Berge, Steine |
| Natur | Wasser flach | #5EC4C9 | Küste, Flüsse |
| Natur | Wasser tief | #2F7FA6 | Ozean |
| Natur | Schnee | #F4F1EA | Polkappen, Gipfel |
| Bau | Putz Creme | #F3E6CF | Hauswände |
| Bau | Putz Pfirsich | #F2B98B | Hauswände |
| Bau | Ziegel | #C8664B | Wände, Schornsteine |
| Bau | Ziegel dunkel | #8E4A3A | nur Wände: dunkler, braunroter Backstein |
| Bau | Dach Terrakotta | #B5523B | Dächer |
| Bau | Dach Schiefer | #5D6A7A | Dächer, Industrie |
| Bau | Holz | #A4704A | Türen, Paletten, Regale |
| Bau | Beton | #C9C3B8 | Gehwege, Hallen |
| Bau | Asphalt | #4A4A52 | Straßen, Reifen |
| Bau | Glas | #9FD3E6 | Fenster |
| Bau | Glas dunkel | #3E4A66 | Fensterscheiben der Wohn- und Geschäftshäuser |
| Bau | Sandstein | #D8BE9C | Sockel, Ladeneinfassungen, Gesimse, Fensterbänke |
| Bau | Terrakotta hell | #E2865C | Ziegeldächer der Altstadthäuser |
| Bau | Metall | #8C96A0 | Förderbänder, Container |
| Akzent | Senfgelb | #F2B33D | Hervorhebung, Briefkästen |
| Akzent | Koralle | #EE6C4D | Hervorhebung, Markisen |
| Akzent | Mint | #7FD1AE | Hervorhebung, Läden; auf Dächern nur bei Wahrzeichen und markierten Altstadtblöcken (Kupferdach) |
| Akzent | Himmelblau | #6BA8E0 | Hervorhebung, Behörden |
| Akzent | Flieder | #A88BD0 | Staats- und Firmenfarbe |
| Akzent | Rosa | #E78FB3 | Staats- und Firmenfarbe |
| Grund | Schatten | #3B2F3A | dunkelste Farbe, Fugen |
| Grund | Licht | #FFF8EC | hellste Farbe |

Dazu kommen zwei Firmenfarben-Plätze `firm_primary` und `firm_secondary`. Sie werden zur Laufzeit mit der Farbe der jeweiligen Firma gefüllt. Fahrzeuge, Shops, Packstationen, Plakate und Arbeitskleidung müssen diese beiden Materialien enthalten. Die 12 Firmenfarben legt das UI-Designsystem fest.

## Maßstab, Ausrichtung, Pivot

- 1 Einheit = 1 Meter. Oben ist +Y. Die Vorderseite zeigt nach +Z (glTF-Standard). Die Engine rechnet beim Laden auf ihre Konvention um.
- Reale Maße mit Überzeichnung: Figur 1,7 m, Postwagen 4,5 × 1,9 × 2,2 m, Standard-Container 6 × 2,4 × 2,6 m.
- Pivot unten mittig auf dem Boden. Fahrzeuge: Mitte zwischen den Achsen auf Bodenhöhe. Gebäude: Mitte der Grundfläche.
- Gebäude und Anlagen belegen ganze Rasterzellen: Bauraster 1 m, Stadtparzellen in Vielfachen von 4 m, Fahrzeug-Innenraster 0,5 m.

## Polygonbudget

Obergrenzen in Dreiecken für die höchste Detailstufe. Die Engine erzeugt zwei weitere Stufen mit etwa 50 und 15 Prozent; für die Globusansicht gibt es Platzhalter-Kästen oder Sprites.

| Kategorie | Kürzel | Dreiecke | Beispiel |
| --- | --- | --- | --- |
| Figuren | chr | 800 bis 1.500 | Einwohner, Fahrer |
| Kleine Fahrzeuge | veh | 800 bis 2.000 | Postwagen, Transporter, Privatautos |
| Große Fahrzeuge | veh | 2.000 bis 4.000 | LKW, Waggon, Lok, Stadtbus |
| Schiffe, Flugzeuge | veh | 3.000 bis 6.000 | Containerschiff, Frachtflugzeug |
| Wohnhäuser | bld | 500 bis 2.000 | Reihenhaus, Wohnblock |
| Firmen, Behörden | bld | 1.000 bis 4.000 | Fabrik, Rathaus, Hafenkran |
| Anlagenteile | conv | 100 bis 800 | Förderband-Kachel, Weiche, Scanner |
| Innenausbau | int | 50 bis 400 | Regal, Kühlfach, Pausenraum-Tisch |
| Requisiten | prop | 50 bis 400 | Paket, Briefkasten, Laterne |
| Natur | nat | 100 bis 600 | Baum, Fels |

## Datei, Benennung, Aufbau

- Format: glTF binär (`.glb`), eine Datei pro Modell, Textur eingebettet, höchstens 512 × 512 Pixel, nur Grundfarbe. Rauheit fest 0,85 und Metall 0, Ausnahmen über Materialnamen (`glass`, `metal`).
- Dateiname: `<kürzel>_<objekt>_<variante>_v<nummer>.glb`, nur Kleinbuchstaben, Ziffern und Unterstrich, englische Objektnamen. Beispiel: `veh_postvan_a_v01.glb`. Der Dateiname ohne Versionsnummer ist die Asset-ID, auf die die Content-Daten verweisen.
- Ablage: `assets/models/<kürzel>/`. Daneben liegt `<name>.meta.ron` mit Prompt, Meshy-Task-IDs, Modellversion, Datum, Prüfergebnis und Freigabe.
- Bewegliche Teile sind eigene, benannte Knoten: `wheel_fl`, `wheel_fr`, `wheel_rl`, `wheel_rr`, `door_rear`, `door_side`, `propeller`, `crane_arm`.
- Andockpunkte sind leere Knoten mit Präfix `socket_`: `socket_logo_left`, `socket_logo_right`, `socket_sign`, `socket_driver`, `socket_cargo`, `socket_belt_in`, `socket_belt_out`.

## Meshy-Pipeline

Meshy ist als MCP-Server im Asset-Thread eingebunden. Stand der Meshy-API am 07.12.2026: Das alte Modell `lowpoly` ist seit 30.10.2026 abgeschaltet, `meshy-7` als Geometriemodell endet am 31.12.2026. Für Spielmodelle empfiehlt Meshy das Smart-Topology-Modell `meshy-t2.5` mit Ziel-Polygonzahl ([Text to 3D](https://docs.meshy.ai/api/text-to-3d), [API-Übersicht](https://docs.meshy.ai/api/v2/llms.txt)).

1. **Konzeptbild:** Text to Image mit der festen Prompt-Vorlage unten.
2. **Stil angleichen:** Image to Image mit dem Konzeptbild und bis zu vier freigegebenen Stilanker-Bildern als Referenz.
3. **3D-Modell:** Image to 3D mit `ai_model: meshy-t2.5`, `target_polycount` aus dem Polygonbudget, Textur an. Figuren zusätzlich mit `pose_mode: a-pose`.
4. **Nachbearbeitung (automatisch, Node-Skript mit gltf-transform, ohne Fenster):** auf Zielmaße skalieren, Pivot setzen, nach +Z ausrichten, Normalen flach, Texturfarben auf Palette setzen, Textur auf 512 Pixel, Knoten und Materialien umbenennen, Firmenfarben-Materialien zuweisen, glb exportieren. Entscheidung 07.12.2026: Node statt Blender, weil Blender nicht installiert ist und das Skript ohne App und schneller läuft. Werkzeug: `tools/asset-pipeline`.
5. **Prüfung:** automatisch nach den Regeln unten, dann Vorschaubild auf das Kontaktblatt.
6. **Figuren:** nach der Freigabe Rigging über Meshy; Animationen siehe `animation.md`.

Alle Parameter stehen in einer Vorlagendatei je Kategorie im Repo, nicht im Kopf des Threads. Meshy löscht Tasks nach 3 Tagen, deshalb lädt die Pipeline Ergebnisse sofort herunter.

Umsetzung (Stand 07.12.2026):

- Vorlagen: `assets/pipeline/style.json` (fester Stilteil, Meshy-Parameter, Nachbearbeitung), `assets/pipeline/categories/` (Zusatz, Budget, Pflicht-Knoten, Andockpunkte je Kürzel), `assets/pipeline/models/` (Objektteil, Zielmaße, Polygonziel je Modell), `assets/pipeline/palette.json`.
- Meshy wird über die REST-API v2 angesprochen. Der Schlüssel liegt nur im macOS-Schlüsselbund (Dienst `meshy-api-key`) und wird zur Laufzeit gelesen.
- Zielmaße: Achsen ohne Vorgabe bleiben frei. `fit_axis: "box"` bringt jede vorgegebene Achse genau auf ihr Maß (z. B. Grundfläche eines Gebäudes auf das Raster). Die Stauchung zwischen den Achsen ist auf den Faktor `max_axis_stretch` begrenzt.
- Meshy liefert blassere Farben als das Konzeptbild. Vor der Palettenzuordnung wird die Sättigung deshalb um `chroma_boost` angehoben.
- Rohdaten von Meshy (Konzeptbild, Roh-glb, Task-Protokoll) liegen lokal unter `assets/raw/` und nicht im Repo.
- Meshy-Kennzeichnungen in den Dateien bleiben erhalten (Nutzungsbedingungen vom 04.12.2026).
- Stapelbare Modelle (`"stackable": true`, alle Pakete) haben nahezu flache Ober- und Unterseiten (höchstens 6 Prozent der Höhe Wölbung über mindestens 70 Prozent der Grundfläche) und genaue Maße auf einem 0,125-m-Raster, damit sie das 0,5-m-Innenraster füllen. Paketstufen nach dem DIN-A-Prinzip (zwei Pakete ergeben die nächste Stufe): XS 0,25 × 0,125 × 0,25 m, S 0,25 × 0,25 × 0,25 m, M 0,5 × 0,25 × 0,25 m, L 0,5 × 0,25 × 0,5 m, XL 0,5 × 0,5 × 0,5 m (Breite × Höhe × Tiefe). Das Kontaktblatt zeigt einen Stapeltest.
- Aufkleber statt Text im Modell: Pakete haben die Andockpunkte `socket_label_top`, `socket_label_front` und `socket_label_right`. Das Spiel legt dort Aufkleber aus `assets/decals/` an (128 px, nur Palettenfarben, Quellen als SVG in `assets/decals/src/`, erzeugt mit `pp-assets decals`). Oben klebt immer der Versandschein `shipping_label`, vorn und rechts das Zeichen der Zusatzleistung: zerbrechlich `fragile` mit `this_side_up` (Pfeile „oben“), gekühlt `cooled`, Express `express`, Wert `value`. Das Kontaktblatt zeigt eine Reihe je Leistung. Welche Leistung welches Zeichen bekommt, legen die Spieldaten fest.
- Farbkorrektur je Modell: Färbt Meshy wiederholt eine Fläche falsch (helle Wände als Schiefergrau), tauscht `palette_remap` in der Modellvorlage nach dem Einrasten eine ganze Palettenfarbe gegen eine andere.
- Briefkästen: Jedes Wohnhaus hat den Andockpunkt `socket_mailbox` vorn rechts am Boden. Dort steht ein Hausbriefkasten (`prop_mailbox_a`, `prop_mailbox_b`), bei Wohnblöcken die Briefkastenanlage `prop_mailbox_bank_a`. Er nimmt nur Briefe an, nie Pakete (Keith, 07.12.2026). Öffentliche Einwurfbriefkästen `prop_postbox_a` bis `c` tragen die Firmenfarben der Firma, die sie leert.
- Blumen aus Code (Keith, 07.12.2026): Blumen entstehen nicht in Meshy, sondern in `tools/asset-pipeline/src/procedural.mjs` aus wenigen Flächen. Eine Vorlage mit dem Feld `procedural` nennt Form (`tulip`, `daisy`, `spike`, `sun`), Anzahl, Höhen, Startwert und Farben, optional einen Behälter (`bed` Hochbeet, `pot` Blumentopf). Das Modell hat die Materialien `base` (Stiel, Blätter), `petal` (Blüte), `center` und bei Behältern `container` und `soil`. Das Spiel färbt `petal` je Exemplar mit einer Farbe aus `petal_colors` der Vorlage ein; die erste ist die Grundfarbe im Modell. Gleiche Vorlage ergibt dieselbe Datei. Modelle: `nat_flower_tulip_a`, `nat_flower_daisy_a`, `nat_flower_spike_a`, `nat_flower_sun_a`, `nat_flower_tropical_b`, `prop_flowerbed_a`, `prop_planter_a`.
- Telefonzellen `prop_phonebooth_a` (klassisch) und `prop_phonebooth_c` (Wandtelefon an Säule) tragen `firm_primary`, damit eine Telefonfirma sie einfärben kann.
- Frachtterminals (Keith, 07.12.2026): Ein gekauftes Terminal im Hafen, Bahnhof oder Flughafen ist eine Fläche mit 8-m-Plätzen. Kräne und Ausstattung sind einzelne Modelle, die der Spieler dort auf ganze Plätze setzt. Diese Modelle haben `fit_axis: "within"`: Sie werden gleichmäßig skaliert, passen in ihre Grundfläche und füllen sie auf mindestens einer Achse. Belegte Plätze: Abfertigungshallen `bld_terminal_port_a`, `bld_terminal_rail_a`, `bld_terminal_air_a` 2×2, Kai-Containerkran `bld_port_crane_a` 2×2 an Land (der Ausleger ragt übers Wasser, er steht deshalb immer an der Kaimauer), Bahn-Portalkran `bld_crane_gantry_a` 2×1, Hafen-Mobilkran `bld_crane_mobile_a` 1×1, Laderampe `prop_loading_ramp_a` und Palettenregal `prop_pallet_rack_a` je 1×1. Für eigene Häfen, Bahnhöfe und Flughäfen: Bahnhof `bld_station_a` 2×1, Bahnhofshalle `bld_station_b` 3×2, Tower `bld_tower_a` 1×1, Hangar `bld_hangar_a` 3×3. Prellbock, Signal, Windsack und Pistenlicht sind Zubehör für Gleise und Pisten und belegen keinen Platz. Bodenflächen (Ladeflächen, Kai, Gleise, Bahnsteige, Pisten, Rollwege, Vorfeld) entstehen per Code.
- Europäische Reihenhäuser (Keith, 07.12.2026: europäisch, Haus an Haus, auch Klinker und bunte südeuropäische Fassaden): `bld_row_<wohlstand>_a` bis `f` mit festen Breiten von 6, 8 oder 10 m und 12 m Tiefe, die Front zeigt nach +Z. Vorlagen mit `terraced: true` bekommen bei der Nachbearbeitung flache Brandwände bei x = ±Breite/2, damit Häuser lückenlos aneinanderstehen. Die Prüfung verlangt, dass beide Seiten zu mindestens 45 % flach sind. Die Varianten `e` und `f` haben einen Laden im Erdgeschoss. Eckhäuser `bld_row_corner_mid_a` und `bld_row_corner_rich_a` sind 12 × 12 m groß, mit Straßenseiten an +Z und +X. Dazu kommen Kirche `bld_church_a` und Rathaus `bld_townhall_d`.
- Schiffe (Keith, 07.12.2026): einfach und spielzeughaft, im verkürzten Maßstab. Container behalten ihre echte Größe. Das Containerschiff `veh_ship_container_a` trägt 16 Vierzig-Fuß-Container (2 lang × 4 breit × 2 hoch), das Feederschiff `veh_ship_feeder_a` trägt 8. Schiffe haben einen eigenen Prompt-Zusatz ohne Räder.
- Anlagen im Verteilzentrum (Keith, 07.12.2026, Referenzbilder: Entladen per Teleskopband, Scanner, Weichen, Hochband mit Rutschen, Wendel): Alles, was am 1-m-Raster hängt und in der Länge wächst, entsteht per Code in `crates/procgen` (Modul `conveyor`) im Look der Meshy-Kachel `conv_belt_straight_a`. Dazu gehören gerades Band, Steigung, Kurve, Weiche mit Schwenkarm, Hochband mit einer Zielrutsche je Zelle, Wendelförderer (3 × 3 Zellen, eine Umdrehung je Ebene), Teleskopband mit ausfahrbaren Teilstücken, Laufsteg und Treppe. Eine Ebene ist 2,5 m hoch, die Bandoberkante liegt 0,55 m über dem Boden der Ebene, Steigungen sind höchstens 0,4 m pro Meter steil. Die Bandbewegung zeigen Mitnehmerleisten, die stufenlos aus Zeit und Bandgeschwindigkeit entstehen. Meshy liefert die Einzelgeräte Scannertor `conv_scanner_gate_a` (2 × 1 Zellen, mit eigenem Bandstück), Nachkontrollplatz `conv_check_desk_a` (2 × 2) und Ladetor `conv_dock_door_a` (4 × 4, Wandmodul). Schaltschrank und Rollbehälter entstehen ebenfalls per Code, weil Meshy sie hinten hohl und mit verschmiertem Drahtgitter lieferte.
- Ausnahmen je Modell stehen in der Vorlage und werden im `_doc` begründet: `max_axis_stretch`, `stack_cap_band`, `palette_remap`.
- Partner-Shops: Läden und Kioske haben die Andockpunkte `socket_partner_1` und `socket_partner_2`. Dort hängt das Partnerschild `prop_partner_sign_a` des eingemieteten Paketdienstes in dessen Firmenfarben mit Logo als Aufkleber. Die Markise ist `firm_primary`, damit eine eigene Filiale die Firmenfarbe trägt.
- Vielfalt: Jedes Gebäude bekommt Varianten (`_a`, `_b`, …), erzeugt in Serie nach der Freigabe der Stilanker.

## Prompt-Vorlage

Der Prompt besteht aus dem Objektteil und einem festen Stilteil. Nur der Objektteil ändert sich. Der Stilteil wird nie umformuliert, Änderungen daran gehen über eine Entscheidung von Keith und gelten dann für alle Modelle.

```
OBJEKT: {objekt auf Englisch}, {2 bis 4 prägende Merkmale}, {Kategorie-Zusatz}

STIL (fest, seit 10.12.2026): low-poly 3D game asset, flat shaded faces with hard edges, every face one solid colour, clean crisp geometry, realistic proportions made slightly compact like a neat toy model, saturated warm colours, dark blue-grey window glass, no outlines, no text, no letters, no logos, no dirt, no rust, no noise, no photo texture, no baked shadows, no reflections, single object centered, plain light grey background, soft even lighting, isometric view from 45 degrees above
```

Kategorie-Zusätze:

| Kürzel | Zusatz |
| --- | --- |
| chr | full body character, A-pose, big head, simple clothing in plain colors, friendly face without detailed features |
| veh | vehicle side panels plain and empty for a decal, visible separate wheels |
| bld | small footprint building, flat walls with simple windows, clear roof shape, ground floor entrance |
| conv | modular industrial machine part, square footprint, belt surface on top |
| int | small interior furniture piece, boxy, fits on a 0.5 m grid |
| prop | small single prop, very simple silhouette |
| nat | stylized nature element, faceted shapes |

Beispiel Postwagen: `small boxy delivery van, high roof, sliding side door, short hood, vehicle side panels plain and empty for a decal, visible separate wheels` plus Stilteil.

## Prüfung und Freigabe

Ein Modell wird nur übernommen, wenn alle Punkte erfüllt sind:

- Dreiecke innerhalb des Budgets der Kategorie.
- Außenmaße innerhalb von 15 Prozent der Zielmaße der Kategorie.
- Pivot unten mittig, Vorderseite +Z.
- Mindestens 95 Prozent der Texturpixel liegen nach der Nachbearbeitung genau auf Palettenfarben.
- Pflicht-Knoten und Pflicht-Materialien der Kategorie vorhanden.
- Name, Ablage und Metadatei korrekt.

Die Pipeline rendert jedes Modell aus der Standardkamera neben die Stilanker auf ein Kontaktblatt. Die 8 Modelle der Stilprobe sind die **Stilanker** (Postwagen, Kleinwagen, Sattelzugmaschine, Kurier, Rathaus, Altbau-Fenstermodul, Hafenkran, Packstation; Keith 10.12.2026, vorher Postwagen, Wohnhaus, Laden, Einwohnerin, Einwohner, Paket M, Förderband-Kachel, Baum). Der alte Stilblock erzeugte den Pastell- und Knubbel-Look und wurde am 10.12.2026 ersetzt; Assetliste und Löschliste: https://claude.ai/artifact/Wm19zut1ykDXG8JXCwDJ7r. Keith gibt sie frei. Danach gibt der Asset-Thread neue Modelle selbst frei, solange sie die Prüfung bestehen, und legt Keith pro Woche ein Kontaktblatt vor.
