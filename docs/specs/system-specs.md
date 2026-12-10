# System-Specs

Jeder Bau-Thread bekommt diesen Abschnitt plus die Framework-Specs, die er nutzt, plus das Design-Dokument. Ein Thread ist fertig, wenn seine Abnahme über die Testschnittstelle nachweisbar ist, nicht wenn der Code geschrieben ist.

## 1. Fundament (erste Welle)

- **Ziel:** lauffähiges Gerüst, auf dem alle anderen aufbauen.
- **Liefert:** Cargo-Workspace mit den Crates `sim`, `protocol`, `grid`, `l10n`, `content`, `server`, `client`, `headless`, `bots`, `tools`; fester Zeitschritt; deterministischer Zufall; Kommandos, Events, Abfragen; Content-Laden mit Prüfung; Lokalisierung; Logs, Absturzberichte, Selbstprüfungen; Build für Windows, macOS und Linux.
- **Lasttest:** 100.000 Einwohner mit Tagesplan über Ereigniswarteschlange, Messung von Tickdauer und Speicher. Ergebnis vom 07.12.2026: 100.000 Einwohner im Mittel unter 0,01 ms pro Tick, Spitze unter 1 ms (Budget 27,8 ms); 1 Million im Mittel 0,06 ms, Spitze 24 ms, 82 MB. Ziel bestätigt. Ein Tick sind 10 Sekunden Spielzeit.
- **Frameworks:** Kommandos und Events, Content-Daten, Lokalisierung, Testschnittstelle.
- **Abnahme:** Replay identisch auf zwei Betriebssystemen; Lasttest-Bericht; Claude bedient `pp-headless` selbstständig.

## 2. Testschnittstelle (erste Welle, eng mit 1)

- **Ziel:** Claude und Bots können alles auslösen und auslesen.
- **Liefert:** `pp-headless`, `pp-cli`, Steuerport im Client, Screenshots ohne Fenster, Referenzbild-Vergleich.
- **Abnahme:** siehe `testschnittstelle-und-logs.md`.

## 3. 3D-Modelle mit Meshy (erste Welle)

- **Ziel:** einheitliche Modelle, die zur Welt passen.
- **Liefert:** Pipeline-Skripte (Meshy-Aufrufe, Blender-Nachbearbeitung, Prüfung, Kontaktblatt), Vorlagen je Kategorie, die 8 Stilanker, danach die Modelle für die erste spielbare Version.
- **Abnahme:** Stilanker von Keith freigegeben; jedes Modell besteht die automatische Prüfung.

## 4. Oberfläche (erste Welle)

- **Ziel:** UI-Kit und Komponenten-Galerie, bevor Bildschirme entstehen.
- **Liefert:** `ui_kit` mit Tokens und allen Komponenten, Galerie-Bildschirm, UI-Baum für die Testschnittstelle; danach Hauptbildschirm, Inspektor, Finanzen, Routenplaner.
- **Abnahme:** siehe `ui-designsystem.md`.

## 5. Planet und Darstellung (zweite Welle)

- **Ziel:** Globus mit stufenlosem Zoom bis zur Stadt.
- **Liefert:** Kugel nach `weltkugel.md` (echte Kugel mit 350 km Radius, Vierbaum je Würfelseite, fünf Zoomstufen), Gelände, Wasser, Wolken, Übergang Globus zu Schrägansicht, Straßennetz auf der Kugel, Licht nach Art-Style, Tag und Nacht, Karten-Einfärbungen, Detailstufen.
- **Abnahme:** Screenshots aller benannten Kameras; 60 Bilder pro Sekunde mit einer Stadt im Lasttest.

## 6. Simulation und Wirtschaft (zweite Welle)

- **Ziel:** die Welt aus Einwohnern, Firmen, Händlern und Behörden, aus der Sendungen entstehen.
- **Liefert:** Weltgenerierung aus Startwert nach `weltkugel.md` (Städte nach `stadtgenerierung.md`), Einwohner mit Tagesplan und Verkehrsmittel nach Wohlstand (zu Fuß, öffentlicher Bus, eigenes Auto, beides belastet die Straßen), Bestellungen nach Wohlstand, Firmen mit Lieferketten, Händler mit Lager, Staatspost als Grundversorgung, Vertrauen, Markentreue. Stadtwachstum über Baustellen, die Gebäude und Straßen in Stufen errichten; Straßen in mehreren Größen mit eigener Kapazität; Verfall von Gebäuden und Straßen je Gebiet bei zu wenig Zustellungen oder fehlender Arbeit und Instandsetzung, sobald das Gebiet wieder beliefert wird und die Einwohner Arbeit finden.
- **Abnahme:** jede Sendung hat eine abfragbare Ursache; Geldmenge bleibt erhalten; Wirtschaft wächst bei guter Versorgung und schrumpft bei schlechter (Messreihe über 30 Spieltage).

## 7. Sortierzentren und Förderbänder (zweite Welle)

- **Ziel:** freies Bauen der Hülle, Raster-Editor für die Anlagen und Bandsimulation (`sendungskette.md`).
- **Liefert:** Crate `grid`, Editor im Client, Bauteile als Daten, Durchsatz- und Fehlerberechnung, Vorlagen.
- **Abnahme:** siehe `raster-editor.md`.

## 8. Fahrzeuge und Routen (zweite Welle)

- **Ziel:** Fahrzeuge kaufen, ausbauen, fahren lassen.
- **Liefert:** Fahrzeuge als dauerhafte Objekte mit Gebrauchtmarkt, Innenausbau über den Raster-Editor, Routenplaner mit Stoppliste, Verkehr mit Stau, Tanken, Wartung und Pannen mit Automatik nach `fuhrpark.md`.
- **Abnahme:** ein Postwagen stellt nach Route zu, Ausbau verändert Stopps pro Schicht messbar.

## 9. Netzwerk und Server (dritte Welle)

- **Ziel:** bis 12 Firmen über einen autoritativen Server.
- **Liefert:** Server, Sichtbarkeitsfilter, Abstimmungen über Tempo, Wiederverbinden mit KI-Vertretung, Speichern mit allen Spielern.
- **Abnahme:** 12 Bot-Clients spielen 2 Spielstunden ohne Abweichung der Prüfsummen.

## 10. KI-Gegner und Balancing-KI (dritte Welle)

- **Ziel:** faire Gegner und automatische Suche nach Balancing-Fehlern.
- **Liefert:** Bot-Framework über die Testschnittstelle, KI-Firmen mit Stärkestufen, lernende Agenten, Berichte über dominante Strategien und den Zeitpunkt, ab dem der Sieger feststeht.
- **Abnahme:** 1.000 Partien ohne Fenster über Nacht mit Bericht.

## 11. Animation und 12. Ton

Starten, sobald Fundament, Darstellung und erste Modelle stehen. Specs siehe `animation.md` und `audio-stil.md`.

## Spieldesign und Balancing

Läuft dauerhaft neben allem: pflegt das Design-Dokument, die Werte in `balance/` und wertet Berichte der Balancing-KI aus.
