# UI-Designsystem

Die gesamte Oberfläche wird aus einem eigenen UI-Kit gebaut, der Crate `ui_kit`. Bildschirme setzen nur Komponenten aus diesem Kit zusammen und legen keine eigenen Farben, Abstände oder Schriften fest. Zuständig: Thread "Oberfläche".

## Technische Basis

- Grundlage ist Bevy UI mit den Verhaltens-Widgets ohne Optik aus `bevy_ui_widgets` (Bevy 0.20 vom 08.10.2026 bringt dort unter anderem Tabs, Listen, Dropdowns und Zahleneingaben, [Release-Notes](https://bevy.org/news/bevy-0-20/)). Das Kit legt darüber die eigene Optik.
- Bevys Feathers-Widgets sind für Editor-Werkzeuge gedacht. Wir nutzen sie nur für interne Entwicklerwerkzeuge, nicht für die Spieloberfläche.
- Die Oberfläche liest Zustand über Abfragen und schreibt ausschließlich über Kommandos (siehe `kommandos-und-events.md`). Kein Bildschirm verändert Spielzustand direkt.
- Jede Komponente ist ohne Fenster prüfbar: Sie hat eine feste ID, einen Text-Schlüssel und meldet ihren Zustand an den UI-Baum der Testschnittstelle.

## Design-Tokens

Tokens sind benannte Werte in einer Datei `crates/client/tokens.ron`; das UI-Kit (`engine/ui_kit`) bekommt sie vom Spiel. Komponenten verwenden nur Tokens, nie feste Werte.

| Gruppe | Tokens | Werte |
| --- | --- | --- |
| Fläche | `surface.base`, `surface.raised`, `surface.sunken`, `surface.overlay` | #FFF8EC, #FFFFFF mit 6 % Wärme, #F3E6CF, Schatten 60 % |
| Text | `text.primary`, `text.secondary`, `text.inverse` | #3B2F3A, #6E5F68, #FFF8EC |
| Akzent | `accent.primary`, `accent.secondary` | Koralle #EE6C4D, Senfgelb #F2B33D |
| Status | `status.ok`, `status.warn`, `status.error`, `status.info` | Mint, Senfgelb, Ziegel, Himmelblau aus der Art-Palette |
| Firmen | `firm.1` bis `firm.12` | 12 gut unterscheidbare Firmenfarben, vom Asset-Thread mit dem UI-Thread festgelegt |
| Abstand | `space.1` bis `space.8` | 4, 8, 12, 16, 24, 32, 48, 64 px |
| Radius | `radius.s`, `radius.m`, `radius.l` | 6, 10, 16 px |
| Schrift | `font.xs` bis `font.xxl` | 0,75 / 0,875 / 1 / 1,25 / 1,5 / 2 rem |
| Schatten | `shadow.panel`, `shadow.popup` | weich, warm getönt, kein Schwarz |
| Bewegung | `motion.fast`, `motion.normal` | 120 ms, 220 ms, sanftes Abbremsen |

- **Schrift:** eine runde, gut lesbare Sans mit offener Lizenz und großem Zeichensatz (Vorschlag: Nunito, Latein und Kyrillisch). Zahlen immer mit fester Ziffernbreite.
- **Icons:** ein einziges Icon-Set mit offener Lizenz (Vorschlag: Phosphor). Keine Icons aus anderen Quellen mischen.
- **Skalierung:** UI-Größe einstellbar von 75 bis 200 Prozent. Kleinste Schrift bei 100 Prozent und 1080p: 14 px.
- **Farbe allein reicht nie:** Status hat immer Icon und Text dazu, damit Farbenblinde alles lesen können.

## Komponenten

| Komponente | Zweck im Spiel |
| --- | --- |
| Button, IconButton | Primär, sekundär, dezent, gefährlich |
| Toggle, Checkbox | Einstellungen, Filter |
| SegmentedControl | Preisstufen günstig, normal, teuer; Ebenen im Raster-Editor |
| Slider, NumberInput | Lohnniveau, Scan-Anteil, Budget |
| Dropdown, TextInput | Auswahl, Namen für Vorlagen |
| Tabs | Unterseiten in Panels |
| Panel | verschiebbares, andockbares Fenster mit Kopfzeile |
| Dialog | Bestätigungen, Tempo-Abstimmung |
| Toast | Meldungen nach Ausnahme, mit Sprung zur Ursache |
| Tooltip mit Erklärung | jede Zahl erklärt auf Wunsch, woraus sie entsteht |
| DataTable | sortierbar, filterbar, nur sichtbare Zeilen werden gezeichnet |
| Chart | Linie und Balken für Finanzen, Laufzeiten, Vertrauen |
| KpiTile | Kennzahl mit Trend |
| StatusLight | Ampel für Besetzung und Engpässe |
| ProgressBar | Auslastung, Bauzeit |
| ContextMenu | Rechtsklick auf Weltobjekte |
| InspectorCard | Haus, Firma, Einwohner, Fahrzeug, Sendung |
| BuildPalette | Bauteile für den Raster-Editor nach Kategorien |
| MoneyLabel, DateTimeLabel | formatierte Beträge, Spielzeit |
| OverlayLegend | Legende der Karten-Einfärbungen |

Neue Komponenten entstehen nur im Kit, mit Beispielseite in der Komponenten-Galerie (eigener Bildschirm im Entwicklermodus, auch als Screenshot-Test).

## Bildschirmaufbau

- **HUD-Stil (Keith, 07.12.):** kräftige Platten mit schräg angeschnittenen Enden statt schwebender Karten: dunkle Platten (`text_primary`) für Namen und Überschriften, helle (`surface_base`) für Inhalt, die Akzentplatte (`accent_secondary`) für die Uhr. Runde Abzeichen und runde Symbolknöpfe mit großen Phosphor-Symbolen. Maße in den Tokens unter `hud` (Plattenhöhe, Abzeichen, Knopf, Schräge in Grad, Breite der Zeitleiste); Bausteine im Kit: `hud_plate`, `hud_slant`, `hud_badge`, `hud_button`, `hud_pill`, `hud_text`, Beispiele in der Galerie (`gallery.hud.*`).
- **Links oben:** Firmenblock. Rundes Abzeichen in der Firmenfarbe, auf der dunklen Platte der Firmenname (`hud.company.name`) und der Kontostand als gelbe Pille mit Münzen-Symbol (`hud.company.balance`, Betrag `hud.company.balance_amount`); ein Klick darauf öffnet die Bilanz (`hud.balance_sheet.panel`) direkt unter dem Block. Darunter auf heller Platte der Platz in der Rangliste (`hud.company.place`) mit Balken bis zum nächsten Platz (`hud.company.place_progress`).
- **Rechts oben:** Rangliste (`hud.ranking.card`): Plätze 1 bis 3 (`hud.ranking.place_1` bis `place_3`) und der eigene Platz (`hud.ranking.own`) mit Abstand zum Platz davor (`hud.ranking.gap`), wenn er nicht darunter ist; die eigene Zeile ist fett, ein Punkt in der Firmenfarbe steht vor jedem Namen. Später kommt hier das kontextabhängige Info-Panel dazu.
- **Rechts unten:** Minikarte (`hud.minimap.panel`) im selben Stil wie die Rangliste: dunkle Titelplatte mit Flagge in der Staatsfarbe und Land der gezeigten Stadt (`hud.minimap.country`), darunter auf heller Platte der Globus (`hud.minimap.globe`, einklappbar) und runde Knöpfe für Zur Stadt, Näher, Weiter weg, Fernverkehrsnetz (hervorgehoben, solange es sichtbar ist) und Einklappen.
- **Links unten:** Uhr auf der Akzentplatte: Uhrzeit groß (`hud.clock.time`), Wochentag und Spieltag (`hud.clock.day`), Tempo-Knöpfe Pause und drei Stufen (`hud.clock.pause`, `hud.clock.speed_1` bis `speed_3`); das laufende Tempo ist der hervorgehobene Knopf. Die Uhrzeit ist die Ortszeit der angesehenen Stadt mit Stadtname und Zeitzone (`hud.clock.zone`) und Sonne oder Mond (`hud.clock.sky`, Grenzen aus `daylight` in `crates/client/world-style.ron`), darunter klein die Weltzeit (`hud.clock.world`, `ortszeit.md`).
- **Unten Mitte:** Menüleiste mit runden Symbolknöpfen (`hud.menu.*`: Bauen, Routen, Personal, Finanzen, Verträge, Karten-Einfärbungen, Welt); noch nicht gebaute Bereiche sind gesperrt und sagen das im Tooltip. Darunter die Wochen-Zeitleiste (`hud.timeline.track`) mit Tagespunkten, Wochentagen und einem Lieferwagen, der durch die Woche fährt.
- **Rechts:** Inspektor für das ausgewählte Objekt.
- **Unten:** kontextabhängige Leiste, etwa Bauteile im Raster-Editor oder die Stoppliste im Routenplaner.
- **Mitte:** frei für die Welt. Panels überdecken höchstens 40 Prozent der Fläche.

## Feste IDs

- Jedes bedienbare Element hat eine `UiId` aus Punkt-getrennten Teilen: `<bildschirm>.<bereich>.<element>`, bei Listen mit Schlüssel: `finance.prices.state_2.parcel_m.tier`.
- IDs ändern sich nie, wenn sich Text, Sprache oder Layout ändern.
- Im Entwicklermodus ist ein bedienbares Element ohne ID ein Fehler im Log.
- Der UI-Baum ist jederzeit als JSON abrufbar: ID, Komponente, Text-Schlüssel, angezeigter Text, sichtbar, aktiv, Position.

## Text und Übersetzung

- Komponenten bekommen Text-Schlüssel und Argumente, nie fertige Texte.
- Layouts vertragen 40 Prozent längere Texte ohne Abschneiden. Geprüft wird mit der Pseudo-Sprache aus `lokalisierung.md`.
- Kein Text in Bildern oder Icons.
- Zahlen, Geld und Datum laufen immer über die Formatierer des Lokalisierungs-Frameworks.

## Abnahme

- Komponenten-Galerie mit allen Komponenten in allen Zuständen, je ein Screenshot in Deutsch, Englisch und Pseudo-Sprache.
- Jede Komponente per Testschnittstelle klickbar und auslesbar.
- Keine fest codierte Farbe, Größe oder Zeichenkette außerhalb der Token- und Sprachdateien (automatische Prüfung im Build).

## Entscheidungen beim Bau (07.12.2026, Thread Oberfläche)

- **Schriftgrößen in px statt rem:** `font.xs` bis `font.xxl` = 14 / 16 / 18 / 22 / 28 / 36 px bei 100 %. Die rem-Stufen der Tabelle hätten bei 16 px Grundgröße 12 px als kleinste Schrift ergeben, die Regel verlangt 14 px.
- **Zusätzliche Tokens:** `border` (#E3D3B8) für Linien, Schienen von Schiebern und Fortschrittsbalken, `focus_ring` (Himmelblau), Zustände `hover_mix`, `pressed_mix`, `disabled_alpha` sowie feste Steuergrößen unter `size` und Bildschirmmaße unter `layout`.
- **Firmenfarben vorläufig:** 12 Farben aus der Palette plus Pflaume und Rosa, bis der Asset-Thread sie bestätigt.
- **Ziffern fester Breite** über das OpenType-Merkmal `tnum` bei allen Beträgen, Zahlen und Uhrzeiten.
- **Werte in Bedienelementen sind ganze Zahlen** (Schieber, Zahleneingabe, Auswahlindex, Fortschritt in Promille).
- **Steuerung ohne Steuerport:** `pp-client` nimmt `--input`, `--ui-tree`, `--screenshot`, `--exit`. Der Steuerport der Testschnittstelle nutzt dieselben Bausteine.
- **Seed im Neues-Spiel-Dialog (Keith, 07.12.):** Das Seed-Feld ist anfangs leer und zeigt „zufällig“; dann wählt der Client beim Start `GameSettings::random_seed()`. Der Würfel-Knopf trägt einen neuen Zufallsseed ins Feld ein. Ein eingetippter Seed (nur Ziffern, bis u64) baut genau diese Welt. Der Seed der laufenden Welt steht als reine Ziffernfolge ohne Tausenderpunkte in der Anzeige (`hud.world.seed`), damit er sich kopieren und wieder eintippen lässt; der Knopf daneben kopiert ihn in die Zwischenablage.
- **Texteingabe auf Bevys `TextInput`** (Bevy 0.20) mit Zeichenfilter, Höchstlänge und eigenem Platzhalter. Die Zwischenablage braucht das Bevy-Feature `system_clipboard`.
