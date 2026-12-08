# Stadtmuster aus OpenStreetMap

Werkzeuge zum Bericht `docs/berichte/stadtmuster-osm.md`. Daten: © OpenStreetMap-Mitwirkende, ODbL 1.0, über download.geofabrik.de. Sie liegen lokal in `data/city-samples/` im Hauptordner und gehen nie ins Git.

Einmal einrichten: `python3 -m venv data/city-samples/.venv`, dann darin `pip install shapely numpy osmium matplotlib`.

| Schritt | Aufruf (mit dem Python der Umgebung) |
| --- | --- |
| Orte laden und ausschneiden | `fetch.py <daten>` (Regionen und Anzahl in `regions.json`, drei Extrakte gleichzeitig, Extrakt wird danach gelöscht) |
| Jeden Ort messen | `analyze.py <daten>` |
| Zusammenfassen | `aggregate.py <daten> <daten>/summary.json` |
| Tabellen des Berichts | `report.py <daten>/summary.json` |
| Schwarzpläne zeichnen | `plot.py <daten> bild.png 400 <Teil des Dateinamens> ...` |
| Generator messen und vergleichen | `measure-generator.sh <daten> [bild.png] [small_town town ...]` |

`measure-generator.sh` ruft den Test `dump_city_samples` in `crates/sim/tests/town.rs` auf, der erzeugte Städte ins Format der Stichproben schreibt, und stellt ihre Kennzahlen neben die echter Orte.

## Ganze Städte

Zum Bericht `docs/berichte/stadtmuster-ganze-staedte.md`. Braucht zusätzlich einen Geofabrik-Extrakt je Stadt (von Hand laden, danach löschen).

| Schritt | Aufruf |
| --- | --- |
| Stadt ausschneiden | `city_full.py <extrakt.osm.pbf> <stadt.json.gz> <Name> <admin_level> <lat> <lon> <radius_km>` |
| Flurstücke laden | `alkis.py <stadt.json.gz> <stadt.parcels.json.gz> <nrw oder hessen oder berlin> [Gemeinde]` |
| Messen und Karte zeichnen | `city_full_analyze.py <stadt.json.gz> <stadt.metrics.json> [karte.png oder -] [stadt.parcels.json.gz]` |

Kontrollbild der Grundstückslagen: Umgebungsvariable `CITY_DEBUG="x,y,halbe Kantenlänge,bild.png"` (Meter um die Stadtmitte) beim Messen setzen. Die Katasterdienste liefern keine Eigentümerdaten. Lizenzen stehen im Kopf von `alkis.py`.

## Gewerbe, Industrie und Märkte

Zum Bericht `docs/berichte/stadtmuster-gewerbe.md`. Baut auf den Dateien aus „Ganze Städte“ auf und braucht denselben Geofabrik-Extrakt noch einmal.

| Schritt | Aufruf |
| --- | --- |
| Nutzung, Läden und Parkplätze ausschneiden | `city_trade.py <extrakt.osm.pbf> <stadt.json.gz> <stadt.trade.json.gz>` |
| Messen und Karte zeichnen | `city_trade_analyze.py <stadt.json.gz> <stadt.trade.json.gz> <stadt.trade.metrics.json> [stadt.parcels.json.gz oder -] [karte.png]` |
