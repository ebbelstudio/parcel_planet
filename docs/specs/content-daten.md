# Content-Daten

Alles, was es im Spiel gibt, ist als Datendatei beschrieben und nicht im Code: Fahrzeuge, Waren, Gebäude, Bauteile, Leistungen, Branchen und alle Balancing-Werte. Neue Inhalte brauchen damit keinen Programmierer, und die Balancing-KI kann Werte ändern, ohne Code anzufassen. Zuständig: Thread "Fundament" baut das Framework, jeder System-Thread füllt seine Daten.

## Format und Ablage

Format ist RON (Rusts eigenes, gut lesbares Datenformat). Jede Datei beschreibt einen oder mehrere Einträge eines Typs.

| Ordner | Inhalt |
| --- | --- |
| `content/goods/` | Warengruppen mit Eigenschaften (zerbrechlich, gekühlt, Wert) |
| `content/parcels/` | Briefgröße, Paketstufen XS bis XL, Zusatzleistungen |
| `content/terrain/`, `content/biomes/`, `content/resources/`, `content/industries/` | Bodentypen mit Textur, Biome (Gelände, Streuobjekte, Ressourcen), Ressourcen, Industrien |
| `content/vehicles/` | Fahrzeugmodelle: Hersteller, Kapazität, Innenraster, Kosten, Verbrauch mit Tank oder Akku, Wartungsintervall und Wartungskosten, Erscheinen |
| `content/buildings/` | Wohnhäuser, Läden, Firmen, Behörden, Abholpunkte |
| `content/grid_parts/` | Bauteile für Raster-Editoren mit Aufgabe, Größe, Durchsatz, Personal und Kosten: Teleskopband, Förderband, Scanner mit Fehlerquote je Etikettart, Weiche, Nachkontrolle, Hochband mit Rutschen, Wendelförderer; Zapfsäule, Ladepunkte und Werkstattplatz (`fleet.ron`, Durchsatz in Fahrzeugen je Tag); später Regale, Kühlfächer, Pausenräume |
| `content/industries/` | Branchen mit Standortfaktoren (Ressourcen) und den Warengruppen, die sie als Pakete verschicken; Arbeitsplätze folgen mit der Wirtschaft. Rohstoffe werden nie transportiert, Sendungen sind nur Briefe und Pakete |
| `content/manufacturers/` | Hersteller in der Welt und ihre Produktlinien |
| `content/worldgen/` | Parameter der Planeten- und Stadterzeugung |
| `balance/` | alle Zahlenwerte des Balancings, getrennt von den Inhalten |

## Regeln für Einträge

- Jeder Eintrag hat eine `id` aus Kleinbuchstaben und Unterstrich, eindeutig je Typ, nie umbenannt. Gelöschte IDs bleiben als Verweis auf einen Nachfolger stehen, damit alte Spielstände laden.
- Texte stehen nie in Datendateien, nur Text-Schlüssel (`name_key`, `desc_key`).
- Modelle werden über die Asset-ID verknüpft (`model: "veh_postvan_a"`), Icons über Icon-Namen aus dem UI-Kit.
  Die Datei liegt nach Art-Style-Spec unter assets/models/<Präfix>/<ID>_v<NN>.glb (Präfix = Teil der ID vor dem
  ersten Unterstrich); die höchste Version gilt. Gebäudetypen haben eine Variantenliste (`models: [...]`),
  die Darstellung wählt je Gebäude fest eine Variante (Gebäude-ID modulo Anzahl), die Simulation speichert dafür nichts. Fehlende Modelle sind Warnungen, mit `strict_assets` Fehler. Die Grundfläche eines Gebäudetyps muss jede Variante fassen; die Maße kommen aus der .meta.ron-Datei der Asset-Pipeline (`check.size_m`).
- Daten enthalten keine Kommazahlen, Bruchteile werden in kleineren Einheiten angegeben (`cell_mm: 500` statt 0,5 m). Zahlen haben Einheiten im Feldnamen: `capacity_l`, `speed_kmh`, `price_cents`, `weight_kg`, `duration_ticks`.
- Geld ist die fiktive Planetenwährung Coins und wird als ganze Zahl in Hundertsteln gespeichert, nie als Kommazahl (Determinismus). Feldnamen behalten das Suffix `_cents`.
- Bauteile beschreiben Grundfläche, Ebenen, Anschlüsse und Eigenschaften für den Raster-Editor (siehe `raster-editor.md`).

## Beispiel

```
Vehicle(
    id: "postvan_a",
    name_key: "vehicle-postvan-a-name",
    manufacturer: "karlsen_motors",
    model: "veh_postvan_a",
    class: Van,
    interior_grid: (w: 6, h: 3, levels: 1, cell_mm: 500),
    speed_kmh: 70,
    fuel: Diesel(l_per_100km: 9, tank_l: 60),
    price_cents: 1_800_000,
    maintenance_cents_per_day: 2_500,
    service_interval_km: 15_000,
    service_cents: 40_000,
    available: (min_world_wealth: 0),
)
```

## Laden und Prüfen

- Beim Start werden alle Dateien gegen ein Schema geprüft: Pflichtfelder, Wertebereiche, Verweise auf existierende IDs, Asset vorhanden, Text-Schlüssel in allen Sprachen vorhanden.
- Das Prüfprogramm `content-check` läuft ohne Spiel und im Build. Jeder Fehler nennt Datei, Zeile, Eintrag und Feld.
- Im Entwicklermodus werden geänderte Dateien im laufenden Spiel neu geladen.
- Eine Partie speichert die Prüfsumme ihrer Daten. So ist klar, mit welchem Balancing-Stand ein Replay lief.

## Balancing-Werte

- Alle Stellschrauben stehen in `balance/`, je System eine Datei: Wirtschaft, Löhne, Preise, Vertrauen, Treue, Verkehr, Verlust, Kredite, Fuhrpark (`balance/fleet.ron`: Kraftstoff, Wartung, Pannen, siehe `fuhrpark.md`).
- Die Balancing-KI startet Partien mit abgewandelten Werten und vergleicht Ergebnisse. Jede Abwandlung wird als eigene Datei mit Bezug auf den Ausgangsstand gespeichert.
- Spielstart-Einstellungen (Startkapital, Wohlstand, KI-Stärke, Planetengröße) sind ebenfalls Datensätze, keine Sonderlogik.

## Abnahme

- Das Spiel startet nur mit fehlerfreien Daten. `content-check` meldet absichtlich kaputte Testdateien korrekt.
- Ein neuer Fahrzeugtyp lässt sich ohne Code-Änderung hinzufügen und erscheint im Kaufmenü.
- Alle Werte aus dem Design-Dokument (Paketstufen, Zusatzleistungen, Warengruppen) liegen als Daten vor.
- Paketmaße (`size_mm`, B × H × T in mm) folgen dem DIN-A-Prinzip: zwei Pakete einer Stufe ergeben die nächste, jede Kante teilt das Rasterfeld jedes Fahrzeugs, Briefe sind flach (T = 0). `content-check` lehnt Abweichungen ab (Test: `syntax_error_and_range_errors_are_reported`).
