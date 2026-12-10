# Raster-Editor

Ein einziger Raster-Editor dient für alles, was der Spieler auf einem Raster baut: Sortierzentren, Fahrzeug-Innenräume, Waggons, Filialen, Frachtterminals und die Räume für Arbeitsbedingungen. Bedienung, Regeln und Vorlagen sind überall gleich. Seit dem 10.12.2026 zieht der Spieler die Hülle eines Gebäudes frei (Wände, Räume, Etagen; `sendungskette.md`, „Freies Bauen“); der Raster-Editor setzt die Anlagen in diese Räume und auf die Höfe. Feste Gebäudetypen gibt es nicht. Die Logik bekommt einen eigenen Crate `editor` engine-unabhängig neben `sim`, die Darstellung im Client. Der Name `grid` ist seit 08.12.2026 vergeben: `engine/grid` ist das globale Bauraster der Kugel (`docs/konzepte/bauraster.md`), auf dem der Editor aufsetzt. Zuständig: Thread "Sortierzentren und Förderbänder", der Fahrzeug-Thread nutzt ihn.

## Einsatzorte

| Einsatz | Zelle | Ebenen | Besonderheit |
| --- | --- | --- | --- |
| Sortierzentrum | 1 m | bis 4, je 2,5 m hoch | Förderbänder, Ladezonen, Straßenelemente, Gleisanschluss |
| Annahmestelle (Raum mit Schalter, gemieteter Laden) | 1 m | 1 | Schalter, Regale, Packstation-Fächer; auf Knopfdruck automatisch ausstattbar |
| Fahrzeug-Innenraum | 0,5 m | 1 bis 2 | Regale, Paletten, Kühlfächer, gesicherte Fächer |
| Waggon | 0,5 m | 1 bis 2 | zusätzlich Sortierplätze für Bahnpost |
| Fuhrparkhof | 1 m | 1 | Stellplätze, Zapfsäulen, Ladepunkte, Werkstattplätze für eigene Fahrzeuge (`fuhrpark.md`) |
| Frachtterminal (Hafen, Bahnhof, Flughafen) | 8 m | 1 | Ladekräne, Ladeflächen, Förderbänder; am Flughafen später Packplätze für Luftfrachtcontainer (ULD) und Umschlag als Drehkreuz; feste Fläche je gekauftem Terminal, bei eigener Anlage die ganze Anlage |

## Bauteile

Jedes Bauteil kommt aus `content/grid_parts/` und beschreibt:

- Grundfläche in Zellen und Höhe in Ebenen, erlaubte Einsatzorte.
- Anschlüsse mit Richtung und Art: Band rein, Band raus, Laderampe, Gleis, Tür.
- Eigenschaften als Markierungen: `cooling`, `secure`, `fragile_safe`, `noise:3`, `comfort:2`.
- Durchsatz, Geschwindigkeit, Strombedarf, Personalbedarf, Kosten.

### Anlagen im Sortierzentrum (Keith, 07.12.2026)

Grundausstattung in `content/grid_parts/sort_centre.ron`. Jedes Bauteil hat eine Aufgabe (`role`), Größe, Durchsatz je Stunde bei vollem Personal, Personal, Kaufpreis und Unterhalt pro Tag.

| Aufgabe | Bauteile | Besonderheit |
| --- | --- | --- |
| `Unload` | Teleskopband | am Tor, Personal legt Pakete aus LKW oder Container aufs Band |
| `Belt` | Förderband | trägt Pakete weiter |
| `Scanner` | Etikettenscanner, Lesetunnel | liest das Ziel; Fehlerquote je Etikettart (gedruckt, handschriftlich, beschädigt) in Promille |
| `Diverter` | Weiche | teilt nach Scan-Ergebnis, nicht erkannte Pakete auf ein eigenes Band |
| `ManualCheck` | Nachkontrolle | Personal liest nicht erkannte Pakete von Hand, Durchsatz je Person |
| `ChuteSorter` | Hochband mit Rutschen | eine Rutsche je Ziel (`chutes`), zwei Ebenen hoch |
| `Spiral` | Wendelförderer | verbindet Ebenen |

- Ob ein Scanner ein Paket erkennt, folgt aus der Fehlerquote zur Etikettart des Pakets und einem deterministischen Wurf über die Paketnummer. Gedruckte Etiketten kommen von Firmen, handschriftliche von Haushalten, beschädigte aus grober Behandlung.
- Nicht erkannte Pakete ohne erreichbare Nachkontrolle sind ein Prüfungsfehler im Editor („Abweisband ohne Ziel“).
- Fehlt Personal, sinkt der Durchsatz anteilig.
- Maße im Sortierzentrum (07.12.2026, wie `crates/procgen/src/conveyor.rs` und `assets/pipeline/procgen.ron`): Zelle 1 m, Ebene 2,5 m, Bandoberkante auf Ebene n bei n × 2,5 m + 0,55 m. Das Hochband hat eine Rutsche je Zelle Länge, der Wendelförderer belegt 3 × 3 Zellen, das Teleskopband einen Sockel von 4 Zellen.

### Anlagen für Fahrzeuge (Keith, 07.12.2026)

In `content/grid_parts/fleet.ron`, baubar im Sortierzentrum und auf dem Fuhrparkhof (`FleetYard`). Sie zählen Fahrzeuge je Tag (`vehicles_per_day`), nicht Pakete je Stunde.

| Aufgabe | Bauteile | Besonderheit |
| --- | --- | --- |
| `FuelPump` | Zapfsäule | Tanken zum Großhandelspreis beim Beladen, kein Umweg |
| `Charger` | Ladepunkt, Schnellladesäule | Ladepunkt über Nacht, Schnellladesäule auch zwischen Touren |
| `ServiceBay` | Werkstattplatz | Wartung und Reparatur, braucht Mechaniker, zwei Ebenen hoch (Hebebühne) |

- Zapfsäule und Ladepunkte brauchen eine Zufahrt von der Straße. Fehlt sie, ist das ein Prüfungsfehler („Anlage ohne Zufahrt“).
- Stellplätze für den Fuhrparkhof folgen mit dem Fahrzeug-Thread.

## Bedienung

- Platzieren, Drehen in 90-Grad-Schritten, Verschieben, Entfernen, Linien ziehen (Förderbänder folgen dem Mauszug), Rechteck-Auswahl, Kopieren, Ebene wechseln.
- Rückgängig und Wiederholen ohne Grenze innerhalb einer Bausitzung.
- Jede Aktion ist ein Kommando: `grid.place`, `grid.remove`, `grid.rotate`, `grid.move`, `grid.draw_line`, `grid.apply_blueprint`. Damit ist der Editor vollständig testbar und netzwerkfähig.
- Baukosten werden beim Bestätigen gebucht, nicht pro Klick. Vor dem Bestätigen zeigt der Editor Kosten und Änderung des Durchsatzes.

## Regeln und Prüfung

- Der Editor prüft laufend und markiert Probleme direkt am Bauteil: offene Bandenden, Kreisläufe ohne Ausgang, Zerbrechliches auf schnellen Bändern oder Rutschen, Gekühltes außerhalb von Kühlzonen, Wertsendungen außerhalb gesicherter Bereiche, fehlende Wege für Personal.
- Jedes Problem hat einen Code und einen Text-Schlüssel und ist über die Testschnittstelle abrufbar.
- Die Prüfregeln stehen als Daten bei den Bauteilen, nicht als Sonderfälle im Code.

## Vorlagen

- Jeder Aufbau oder Ausschnitt lässt sich als Vorlage speichern, benennen und auf ein anderes Grundstück oder Fahrzeug gleichen Typs anwenden. Das erfüllt die Regel aus dem Design: Was der Spieler zum dritten Mal tut, wird zur Vorlage.
- Passt eine Vorlage nicht vollständig, zeigt der Editor die Konflikte und baut auf Knopfdruck den passenden Teil der Anlagen; nur er wird bezahlt.
- Vorlagen sind Datendateien und lassen sich in Tests direkt laden.
- Format (09.12.2026): Vorlagen und `grid.apply_blueprint` nutzen das gemeinsame Blaupausen-Format aus `engine/blueprint` (Bereiche in Zellen des Kugelrasters mit Ankerzeile und Spaltenzahl, Bauteile in 1-m-Schritten mit Drehung und Spiegelung, Text mit Prüfsumme). Prüfen vor dem Einfügen: Abfrage `blueprint.check`; eine Vorlage aus einem Grundstück: `blueprint.lots`; Standardparzellen: `blueprint.parcels` aus `content/standard_plots/`. Einfügen und Rückgängig als Kommandos kommen mit dem Editor-Thread.

## Simulation der Bänder

- Förderbänder werden wie in Factorio als Abschnitte mit Warteschlangen berechnet, nicht pro Paket mit Physik.
- Sichtbare Pakete auf Bändern sind reine Darstellung und folgen den Abschnitten. Zentren, die niemand ansieht, rechnen dieselbe Rechnung je Stück (Keith, 10.12.2026).
- Fehlsortierung, Beschädigung und Diebstahl entstehen aus Bauqualität und Personal, nie zufällig ohne Ursache.

## Abnahme

- Ein Testzentrum mit 200 Bauteilen wird per Kommandos gebaut, geprüft und als Vorlage gespeichert und geladen.
- Derselbe Editor baut einen Postwagen-Innenraum ohne eigenen Sondercode.
- Durchsatz eines Testzentrums ist bei gleichem Startwert in jedem Lauf identisch.
- Ein Testzentrum mit Teleskopband, Etikettenscanner, Weiche, Nachkontrolle und Hochband mit Rutschen sortiert eine Testmenge mit festem Anteil handschriftlicher Etiketten. Die Zahl der Pakete in der Nachkontrolle entspricht der Fehlerquote, und alle Pakete landen am Ende in der richtigen Rutsche.
