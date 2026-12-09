# Konzept Grundstückskauf

Stand 08.12.2026. Vorgaben von Keith (08.12.2026), eingetragen im Design-Dokument unter „Grundstücke kaufen“.

## Vorgaben

- Eigenes Werkzeug: Der Spieler zieht ein Rechteck auf.
- Liegt dort eine Straße, schmiegt sich das Rechteck an die Straße an, sonst an das Gelände.
- Kein Grundstück im Wasser.
- Ein Grundstück liegt immer ganz in einem Staat, nie über eine Grenze oder im staatenlosen Land (Keith, 08.12.2026). So umgeht niemand mit Halle, Förderband oder Privatstraße über die Grenze den Zoll.
- Eigene Formen: weitere Rechtecke neben dem Hauptrechteck markieren, sie schließen an.
- Dialog rechts mit Preis und Eignung (Hafen, Flughafen …), Kauf erst nach Bestätigung.
- Später Pflichtgebäude je Anlagentyp, z. B. Frachtflughafen: Tower, Landebahn, Terminal.

## Ablauf

1. Werkzeug „Grundstück kaufen“ in der Leiste wählen. Linke Maus zieht jetzt ein Rechteck statt die Kamera zu schieben.
2. Die Kanten rasten auf Zeilen und Spalten des Kugelrasters ein (Bauraster, 09.12.2026). Ein Grundstück dreht sich nie; Straßen liegen nach der Umstellung selbst auf Rasterlinien, darum liegt ein Grundstück von selbst parallel zu ihnen.
3. Mit gedrückter Umschalttaste zieht der Spieler weitere Rechtecke. Sie liegen im selben Raster wie das Hauptrechteck und müssen an einer Kante anliegen.
4. Felder im Wasser, auf Straßen, auf Grundstücken der Stadt oder auf fremden Grundstücken färben sich rot. Solange ein Feld rot ist, ist Kaufen gesperrt.
5. Rechts steht der Dialog: Fläche, Bodenpreis, geschätzte Planierkosten, Staat, Zufahrt, Eignung je Anlagentyp mit dem Grund, falls nicht geeignet. „Kaufen“ schickt das Kommando `lot.buy`.

## Technik

- Ein Grundstück gehört zu einer Stadt. Seine Rechtecke stehen in ganzen Metern östlich und nördlich des Rasterursprungs der Stadt (`Land::origin`), also in Zeilen und Spalten des Kugelrasters. Jedes Rechteck und das ganze Grundstück liegen in einem Band: keine Naht, kein Eis (`check_rect`, Ablehnungen `lot.buy.seam` und `lot.buy.ice`). Darin baut später der Raster-Editor.
- `lot.preview` (Abfrage) rechnet Felder, Preis, Eignung und Probleme. Client und `pp-headless` benutzen dieselbe Abfrage. `lot.buy` (Kommando) prüft alles erneut und bucht den Preis an die Staatskasse.
- Grundsteuer (Keith 09.12.2026, gegen das Aufkaufen der ganzen Karte): Jeden Tag geht ein Teil des Kaufpreises an den Staat des Grundstücks (`tax_ppm_per_day`, rund 2 % im Jahr). Dazu kommt ein Aufschlag je km², den die Firma insgesamt besitzt (`tax_extra_ppm_per_km2`): Wer viel Land hortet, zahlt für jeden Quadratmeter mehr. Wie die Wartung darf die Steuer eine Firma ins Minus bringen. Der Dialog zeigt die Steuer je Tag (`tax_cents_per_day`). Bebauungspflicht und Obergrenze sind noch nicht entschieden.
- Prüfungen: jedes Feld auf Wasser, Straße, Stadtgrundstück, fremdes Grundstück, innerhalb der Stadtkarte, ein Staat.
- Preis: Fläche × Bodenwert je m² (aus `balance/land.ron`, teurer nahe der Stadtmitte und an der Straße) plus geschätzte Planierkosten aus dem Höhenunterschied. Planiert wird erst beim Bauen.
- Eignung: je Anlagentyp in `content/sites/` Mindestlänge, Mindestbreite, größter Höhenunterschied, Uferkante zum Meer, Zufahrt. Die Pflichtgebäude kommen später in dieselben Dateien.

## Stufen

| Stufe | Inhalt |
| --- | --- |
| 1 | Abfrage `lot.preview`, Kommando `lot.buy`, Werte in `balance/land.ron` und `content/sites/`, Tests über die Testschnittstelle |
| 2 | Werkzeug und Kaufdialog im Client, Overlay der Felder |
| 3 | Pflichtgebäude je Anlagentyp (Tower, Landebahn, Terminal …) |
| 4 | Bebaute Stadtgrundstücke kaufen oder mieten (Gebäude mitkaufen oder abreißen) |
| 5 | Grundstücke außerhalb der 16 × 16 km um jede Stadt (Baufeld-Karten, Weltkugel Stufe 4) |
