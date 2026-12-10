# Parcel Planet: Specs und Frameworks

Stand 07.12.2026. Quelle und führende Fassung: https://claude.ai/artifact/NxVzdGeqsVDApCaPMjJXWz

Diese Specs übersetzen das Design-Dokument (`../design-dokument.md`) in Arbeitsaufträge für einzelne Bau-Threads. Jede Datei ist eine eigenständige Spec. Alle Threads halten sich an dieselben Frameworks, damit Optik, Bedienung und Technik einheitlich bleiben. Die Arbeitsregeln für Agenten stehen in `../../CLAUDE.md`.

## Frameworks

| Framework | Was es einheitlich macht | Nutzer | Gebaut von | Datei |
| --- | --- | --- | --- | --- |
| Art-Style und Modell-Pipeline | Optik aller Modelle: Palette, Maßstab, Pivot, feste Prompt-Vorlage, automatische Prüfung | Modelle, Darstellung, Animation | 3D-Modelle | `art-style-und-modell-pipeline.md` |
| UI-Designsystem | Bedienung und Aussehen aller Bildschirme, feste IDs | alle Bildschirme | Oberfläche | `ui-designsystem.md` |
| Kommandos und Events | einziger Weg in die Simulation; Grundlage für Netzwerk, KI, Replays, Tests | alle | Fundament | `kommandos-und-events.md` |
| Content-Daten | Fahrzeuge, Waren, Gebäude, Bauteile, Balancing als Datendateien | alle Spielsysteme, Balancing-KI | Fundament | `content-daten.md` |
| Raster-Editor | ein Editor für Sortierzentren, Fahrzeuge, Waggons, Filialen, Frachtterminals | Sortierzentren, Fahrzeuge | Sortierzentren | `raster-editor.md` |
| Testschnittstelle und Logs | Claude bedient und prüft alles, Fehler sind jederzeit lesbar | Claude, Tests, Bots | Testschnittstelle | `testschnittstelle-und-logs.md` |
| Lokalisierung | alle Texte und Formate, Glossar | alle | Fundament | `lokalisierung.md` |
| Weltbild | wie die ganze Welt aussieht: Planet, Naturräume, Wildnis, Land, Dörfer, Städte, Industrie, Logistik, Wasser, Zoombereiche; löst Widersprüche zwischen den Specs auf | Darstellung, Stadtgenerierung, Modelle, Simulation | Weltbild | `weltbild.md` |
| Weltkugel | Maße, Kugelaufteilung, Gelände, Klima, Staaten, Fernverkehr und die Schnittstelle zur Stadtgenerierung | Simulation, Darstellung, Stadtgenerierung | Weltkugel | `weltkugel.md` |
| Ortszeit | Weltzeit, Zeitzonen je Stadt, Sonnenrichtung; Tagesablauf, Öffnungszeiten, Schichten nach Ortszeit | Simulation, Oberfläche, Darstellung | Fundament | `ortszeit.md` |
| Straßenverkehr | Spuren rechts, Kreuzungen, Wendekreise, Routen (A*), Zeitfenster ohne Durchfahren, Abfragen für die Darstellung | Simulation, Darstellung | Fundament | `strassenverkehr.md` |
| Parken | Stellplätze im Parkstreifen, auf Parkplätzen und in Garagen, Busbuchten, Belegung, Weg zum Stellplatz | Simulation, Darstellung | Fundament | `parken.md` |
| Fußgänger | Gehwege, Zebrastreifen, Ampelphasen, Wege mit Abschnitten (Tür, Gehen, Warten, Queren, Ein- und Aussteigen), Straßenzeit | Simulation, Darstellung | Fundament | `fussgaenger.md` |
| Sendungskette | Weg jeder Sendung vom Absender bis zur Haustür: Annahme, freies Bauen, Sortierung, Leitwege, Transporte, Zoll, Zustellung; Staatspost als Firma wie jede andere; Verprobung | Simulation, Sortierzentren, Fahrzeuge, Oberfläche, Darstellung | Sendungskette | `sendungskette.md` |
| Stadtgenerierung | Stadtplan aus dem Startwert: Netz, Blöcke, Parzellen, Belegung, Wachstum; Abfragen `city.*` | Simulation, Darstellung, procgen | Stadtgenerierung | `stadtgenerierung.md` |
| Animation und Audio-Stil | Bewegung und Klang passend zur Optik, beides nur über Events | Darstellung, Ton | Animation, Ton | `animation.md`, `audio-stil.md` |

So greifen sie ineinander: Oberfläche, KI und Tests schicken Kommandos an die Simulation. Die Simulation liest ihre Inhalte aus den Content-Daten und meldet Events. Oberfläche, Animation, Ton und Logs reagieren nur auf diese Events. Texte kommen immer aus der Lokalisierung, Modelle immer aus der Modell-Pipeline.

## Bau-Threads

Gebaut wird in drei Wellen. Die Kurz-Specs je Thread stehen in `system-specs.md`.

| Welle | Thread | Erhält diese Specs |
| --- | --- | --- |
| 1 | Fundament | Kommandos und Events, Content-Daten, Lokalisierung, Testschnittstelle und Logs |
| 1 | Testschnittstelle | Testschnittstelle und Logs, Kommandos und Events |
| 1 | 3D-Modelle mit Meshy | Art-Style und Modell-Pipeline, Content-Daten |
| 1 | Oberfläche | UI-Designsystem, Lokalisierung, Testschnittstelle und Logs |
| 2 | Planet und Darstellung | Art-Style und Modell-Pipeline, Animation, Testschnittstelle und Logs |
| 2 | Simulation und Wirtschaft | Kommandos und Events, Content-Daten |
| 2 | Sortierzentren und Förderbänder | Raster-Editor, Content-Daten, UI-Designsystem |
| 2 | Fahrzeuge und Routen | Raster-Editor, Content-Daten, Fuhrpark (`fuhrpark.md`), Animation |
| 3 | Netzwerk und Server | Kommandos und Events, Testschnittstelle und Logs |
| 3 | KI-Gegner und Balancing-KI | Kommandos und Events, Content-Daten, Testschnittstelle und Logs |
| 3 | Animation, Ton | Animation, Audio-Stil |
| dauerhaft | Spieldesign und Balancing | alle |

## Gemeinsame Konventionen

- **Repo:** ein einziges Repository mit Cargo-Workspace. Code, Daten, Sprachdateien, Assets und Pipeline-Skripte liegen zusammen.
- **Sprache im Code:** Bezeichner, Kommentare und Commit-Nachrichten auf Englisch. Specs und Design-Dokument auf Deutsch.
- **Rust:** aktuelle stabile Version, Edition 2024, `rustfmt` und `clippy` ohne Warnungen. In `sim` keine Gleitkommazahlen in der Spiellogik, sondern Festkomma oder ganze Zahlen.
- **IDs:** eigene Typen je Objektart (`FirmId`, `ParcelId`, `CitizenId`), nie nackte Zahlen. Inhalts-IDs als Text aus Kleinbuchstaben und Unterstrich.
- **Einheiten:** Meter, Kilogramm, Liter, Ticks; Geld in ganzen Hundertsteln der Planetenwährung Coins.
- **Keine festen Texte, Farben, Zahlen im Code:** Texte in Lokalisierung, Farben und Abstände in UI-Tokens, Spielwerte in Content-Daten.
- **Fertig heißt:** Abnahme der Spec über die Testschnittstelle nachgewiesen, Tests grün, Logs ohne Fehler, neue Entscheidungen im Design-Dokument eingetragen.
- **Entscheidungen:** Ändert ein Thread etwas an einem Framework, wird die Spec angepasst und alle betroffenen Threads benachrichtigt.
- **Pflicht-Prüfung und schnelle Tests:** siehe `CLAUDE.md`.

## Entscheidungen von Keith (07.12.2026)

1. Figuren-Proportionen: leicht überzeichnet mit großem Kopf.
2. Palette: die 24 Farben gelten (seit 07.12.2026: 26, mit Salbeigrün und Tannengrün), Nachschärfen nach den Stilankern.
3. Stilanker: Keith gibt die ersten 8 Modelle selbst frei, danach wöchentliches Kontaktblatt.
4. Meshy-Tarif: Meshy Ultra. Der Asset-Thread prüft die Nutzungsrechte für ein mögliches Open-Source-Spiel vor der Serienproduktion.
5. Währung: eine fiktive Planetenwährung, Arbeitsname "Coins", intern in ganzen Hundertsteln gespeichert.
6. Schrift und Icons: Nunito und Phosphor-Icons.
7. Musik und Geräusche: Vor der Verwendung jeder Datei wird Keith die Quelle mit Lizenz gezeigt. Erst nach seiner Zustimmung kommt sie ins Spiel.
8. Start: Die erste Welle startet mit Fundament, Testschnittstelle, 3D-Modellen und Oberfläche.
9. Repository: https://github.com/ebbelstudio/parcel_planet, lokal in Keiths Ordner `parcel planet`.
