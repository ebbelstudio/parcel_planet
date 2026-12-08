#!/usr/bin/env python3
"""Print the tables of docs/berichte/stadtmuster-osm.md from summary.json as Markdown.

Usage: report.py <summary.json> [group]      (group: all or north_west)
"""
import json
import sys

BANDS = ["0-150", "150-300", "300-500", "500-800", "800-1200", "1200-2000"]
CLASSES = [("village", "Dorf"), ("small_town", "Kleinstadt"), ("town", "Mittelstadt"), ("city", "Stadt"), ("big_city", "Großstadt")]
TISSUES = [("closed", "geschlossen"), ("rows", "Zeilen"), ("open", "offen")]


def main():
    summary = json.load(open(sys.argv[1]))
    group = sys.argv[2] if len(sys.argv) > 2 else "all"
    groups = summary["groups"]

    def value(cls, stat, digits=0, scale=1.0, spread=False):
        entry = groups.get("%s/%s" % (group, cls), {}).get("stats", {}).get(stat)
        if entry is None:
            return "–"
        text = "%.*f" % (digits, entry["median"] * scale)
        if spread:
            text += " (%.*f–%.*f)" % (digits, entry["q1"] * scale, digits, entry["q3"] * scale)
        return text.replace(".", ",")

    def mean(cls, stat, digits=0, scale=1.0):
        entry = groups.get("%s/%s" % (group, cls), {}).get("stats", {}).get(stat)
        return "–" if entry is None else ("%.*f" % (digits, entry["mean"] * scale)).replace(".", ",")

    def table(title, header, rows):
        print("\n**%s**\n" % title)
        print("| " + " | ".join(header) + " |")
        print("|" + " --- |" * len(header))
        for row in rows:
            print("| " + " | ".join(row) + " |")

    table("Stichprobe", ["Klasse", "Einwohner", "Fenster-Radius", "Orte", "davon mit Gebäuden"], [
        [label, span, radius, str(groups.get("%s/%s" % (group, cls), {}).get("samples", 0)), str(groups.get("%s/%s" % (group, cls), {}).get("buildings_mapped", 0))]
        for (cls, label), span, radius in zip(CLASSES + [("any", "alle")], ["300–2.000", "2.000–10.000", "10.000–50.000", "50.000–200.000", "über 200.000", ""], ["700 m", "1.000 m", "1.300 m", "1.600 m", "2.000 m", ""])
    ])

    table("Netz je Größenklasse", ["Klasse", "Straße km/km²", "Anteil Hauptstraßen %", "Ausfallstraßen", "Ordnung der Richtungen", "Splitterflächen %"], [
        [label, value(cls, "street_km_per_km2", 1, spread=True), value(cls, "length_share.main", 0, 100), value(cls, "main_arms", 0, spread=True),
         value(cls, "orientation_order", 2, spread=True), value(cls, "sliver_share", 0, 100)]
        for cls, label in CLASSES + [("any", "alle")]
    ])

    table("Knoten und Abschnitte nach Abstand vom Zentrum (alle Klassen)", [
        "Abstand m", "Sackgassen %", "3 Arme %", "4 Arme %", "T-Form %", "kleinster Winkel p10/p50", "4 Arme rechtwinklig %",
        "Abschnitt m p10/p50/p90", "gerade %", "Krümmung °/100 m p50/p90"], [
        [band, value("any", "net.dead_end_share|" + band, 0, 100), value("any", "net.three_share|" + band, 0, 100), value("any", "net.four_share|" + band, 0, 100),
         value("any", "net.t_share|" + band, 0, 100), value("any", "net.three_min_angle.p10|" + band) + "/" + value("any", "net.three_min_angle.p50|" + band),
         value("any", "net.four_right_share|" + band, 0, 100),
         "/".join(value("any", "net.length.p%d|%s" % (p, band)) for p in (10, 50, 90)), value("any", "net.straight_share|" + band, 0, 100),
         value("any", "net.turn_per_100m.p50|" + band) + "/" + value("any", "net.turn_per_100m.p90|" + band)]
        for band in BANDS
    ])

    table("Knoten im Kern (0–300 m) je Größenklasse", ["Klasse", "Sackgassen % 0–150/150–300", "4 Arme % 0–150/150–300", "T-Form %", "Abschnitt m p50 0–150/150–300", "gerade %"], [
        [label, value(cls, "net.dead_end_share|0-150", 0, 100) + "/" + value(cls, "net.dead_end_share|150-300", 0, 100),
         value(cls, "net.four_share|0-150", 0, 100) + "/" + value(cls, "net.four_share|150-300", 0, 100), value(cls, "net.t_share|150-300", 0, 100),
         value(cls, "net.length.p50|0-150") + "/" + value(cls, "net.length.p50|150-300"), value(cls, "net.straight_share|150-300", 0, 100)]
        for cls, label in CLASSES
    ])

    def block_row(key):
        return ["/".join(value("any", "block|%s.area.p%d" % (key, p)) for p in (10, 50, 90)),
                "/".join(value("any", "block|%s.short.p%d" % (key, p)) for p in (10, 50, 90)),
                "/".join(value("any", "block|%s.long.p%d" % (key, p)) for p in (10, 50, 90)),
                value("any", "block|%s.elongation.p50" % key, 1), value("any", "block|%s.rect.p50" % key, 2),
                "/".join(value("any", "block|%s.corners_%s" % (key, c), 0, 100) for c in ("3", "4", "5", "6plus")),
                "/".join(value("any", "block|%s.corner_angle.p%d" % (key, p)) for p in (10, 50, 90)),
                value("any", "block|%s.corner_right" % key, 0, 100), value("any", "block|%s.corner_sharp" % key, 0, 100)]

    header = ["", "Fläche m² p10/p50/p90", "Tiefe m p10/p50/p90", "Länge m p10/p50/p90", "Länge:Tiefe", "Rechteck-Füllung", "Ecken 3/4/5/6+ %", "Eckwinkel p10/p50/p90", "Ecken 75–105° %", "Ecken unter 60° %"]
    table("Blöcke nach Bebauungsart", header, [[label] + block_row(key) for key, label in TISSUES])
    table("Blöcke nach Abstand vom Zentrum", header, [[band] + block_row(band) for band in BANDS])
    table("Blockfläche (Median, m²) je Klasse und Abstand", ["Klasse"] + BANDS, [
        [label] + [value(cls, "block|%s.area.p50" % band) for band in BANDS] for cls, label in CLASSES])
    table("Blocktiefe (Median der kurzen Seite, m) je Klasse und Abstand", ["Klasse"] + BANDS, [
        [label] + [value(cls, "block|%s.short.p50" % band) for band in BANDS] for cls, label in CLASSES])

    def built_row(cls, key):
        return ["/".join(value(cls, "built|%s.coverage.p%d" % (key, p), 0, 100) for p in (10, 50, 90)),
                value(cls, "built|%s.front_share.p10" % key, 0, 100) + "/" + value(cls, "built|%s.front_share.p50" % key, 0, 100),
                value(cls, "built|%s.closed_ring" % key, 0, 100), value(cls, "built|%s.facade_m.p50" % key, 1),
                value(cls, "built|%s.corner_built" % key, 0, 100), value(cls, "built|%s.corner_dist.p50" % key, 1),
                "/".join(value(cls, "built|%s.court_width.p%d" % (key, p)) for p in (10, 50, 90)), value(cls, "built|%s.court_area.p50" % key),
                value(cls, "built|%s.free_share.p50" % key, 0, 100), value(cls, "built|%s.gaps_per_km" % key, 1), value(cls, "built|%s.gap_m.p50" % key),
                value(cls, "built|%s.buildings_per_100m.p50" % key, 1), value(cls, "built|%s.service_any" % key, 0, 100), mean(cls, "built|%s.passage_any" % key, 1, 100)]

    header = ["", "überbaut % p10/p50/p90", "Rand bebaut % p10/p50", "Blöcke ganz geschlossen %", "Straßenmitte bis Fassade m", "Ecken bebaut %", "Ecke bis Haus m",
              "Hofbreite m p10/p50/p90", "größter Hof m²", "frei im Inneren %", "Lücken je km Rand", "Lücke m", "Häuser je 100 m Rand", "Blöcke mit Zufahrt %", "mit Durchfahrt % (Mittel)"]
    table("Bebaute Blöcke nach Bebauungsart", header, [[label] + built_row("any", key) for key, label in TISSUES])
    table("Bebaute Blöcke nach Abstand vom Zentrum", header, [[band] + built_row("any", band) for band in BANDS])
    table("Geschlossene Blöcke je Größenklasse", header, [[label] + built_row(cls, "closed") for cls, label in CLASSES])

    def building_row(cls, key):
        return ["/".join(value(cls, "bld|%s.area.p%d" % (key, p)) for p in (10, 50, 90)), value(cls, "bld|%s.attached" % key, 0, 100),
                value(cls, "bld|%s.mid_row" % key, 0, 100), value(cls, "bld|%s.semi" % key, 0, 100),
                value(cls, "bld|%s.row_len.p50" % key) + "/" + value(cls, "bld|%s.row_len.p90" % key),
                "/".join(value(cls, "bld|%s.att_width.p%d" % (key, p), 1) for p in (10, 25, 50, 75, 90)),
                "/".join(value(cls, "bld|%s.att_depth.p%d" % (key, p), 1) for p in (25, 50, 75)),
                "/".join(value(cls, "bld|%s.det_width.p%d" % (key, p), 1) for p in (25, 50, 75)),
                "/".join(value(cls, "bld|%s.det_depth.p%d" % (key, p), 1) for p in (25, 50, 75)),
                value(cls, "bld|%s.att_facade.p50" % key, 1) + "/" + value(cls, "bld|%s.det_facade.p50" % key, 1),
                value(cls, "bld|%s.aux_per_main" % key, 2), value(cls, "bld|%s.rear" % key, 0, 100)]

    header = ["", "Grundfläche m² p10/p50/p90", "angebaut %", "beidseitig angebaut %", "Doppelhaus %", "Zeilenlänge Häuser p50/p90",
              "Breite angebaut m p10/p25/p50/p75/p90", "Tiefe angebaut m p25/p50/p75", "Breite frei m p25/p50/p75", "Tiefe frei m p25/p50/p75",
              "Straßenmitte bis Fassade m angebaut/frei", "Nebengebäude je Haus", "Hinterhäuser %"]
    table("Gebäude nach Bebauungsart des Blocks", header, [[label] + building_row("any", key) for key, label in TISSUES])
    table("Gebäude nach Abstand vom Zentrum", header, [[band] + building_row("any", band) for band in BANDS])
    table("Gebäude in geschlossenen Blöcken je Größenklasse", header, [[label] + building_row(cls, "closed") for cls, label in CLASSES])

    for stat, title, scale in (("tissue.closed", "Anteil geschlossener Blöcke %", 100), ("tissue.rows", "Anteil Zeilen-Blöcke %", 100), ("tissue.open", "Anteil offener Blöcke %", 100),
                               ("ring_coverage", "Überbauter Anteil der gesamten Fläche %", 100), ("empty.area_share", "Blockfläche ohne Gebäude %", 100)):
        table(title + " je Klasse und Abstand", ["Klasse"] + BANDS, [[label] + [value(cls, "%s|%s" % (stat, band), 0, scale) for band in BANDS] for cls, label in CLASSES])

    uses = ["park", "green", "sport", "cemetery", "farmland", "wood", "water", "parking", "commercial", "railway", "allotments", "brownfield", "residential", "square", "unknown"]
    table("Was auf Blöcken ohne Gebäude liegt (Mittel über alle Orte, % der Blockfläche des Rings)", ["Abstand"] + uses, [
        [band] + [mean("any", "empty.use.%s|%s" % (use, band), 1, 100) for use in uses] for band in BANDS])

    table("Plätze, Kirchen, Parks je Größenklasse", [
        "Klasse", "Platz bis 150 m % (Mittel)", "Platz bis 300 m %", "größter Platz im Kern m²", "Plätze im Kern", "Kirche: nächste m", "Kirchen im Fenster", "Kirchen je 1.000 Einw.",
        "Kirche am Platz %", "Rathaus m", "Bahnhof vorhanden %", "Bahnhof m", "Friedhof m", "Parks je km²", "Park m² p50", "Parkanteil %", "Fluss/Kanal bis 400 m %"], [
        [label, mean(cls, "square.within_150m", 0, 100), mean(cls, "square.within_300m", 0, 100), value(cls, "square.area_largest_central", spread=True), value(cls, "square.count_central"),
         value(cls, "church.nearest_m", spread=True), value(cls, "church.count"), value(cls, "church.per_1000", 2), mean(cls, "church.at_square", 0, 100), value(cls, "townhall.nearest_m"),
         mean(cls, "station.present", 0, 100), value(cls, "station.nearest_m"), value(cls, "cemetery.nearest_m"), value(cls, "park.per_km2", 1), value(cls, "park.area.p50"),
         mean(cls, "park.area_share", 1, 100), mean(cls, "river.near", 0, 100)]
        for cls, label in CLASSES
    ])

    table("Ortsrand und Dichte (nur Orte, deren Rand im Fenster liegt)", ["Klasse", "Orte", "bebauter Radius m", "Einwohner je Hauptgebäude", "Einwohner je ha"], [
        [label, str(groups.get("%s/%s" % (group, cls), {}).get("stats", {}).get("built_edge_m", {}).get("n", 0)), value(cls, "built_edge_m", spread=True),
         value(cls, "people_per_building", 1, spread=True), value(cls, "people_per_ha", 0, spread=True)]
        for cls, label in CLASSES
    ])


if __name__ == "__main__":
    main()
