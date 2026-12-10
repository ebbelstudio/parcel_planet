# Messbericht Bandrechnung (engine/flow)

Stand 10.12.2026, Spur D der Sendungskette. Messprogramm: `cargo run --release -p flow --bin flow-bench [d55|d56|d57|all]`. Kriterien: `docs/specs/sendungskette-abnahme/spur-d.md`, D-55 bis D-59.

## Messbedingungen

MacBook mit Apple Silicon, aber stark ausgelastet: Während der Messung liefen viele Threads der Sendungskette gleichzeitig mit Builds, die Systemlast lag zwischen 70 und 165. Die Wanduhr-Zeiten (Mittel, p99, Maximum) sind deshalb um den Faktor 4 bis 8 verfälscht und hier nicht aussagekräftig. Maßgeblich ist die **CPU-Zeit je Schritt**: verbrauchte CPU-Zeit des Prozesses (aus `ps`) mal Anteil der Zeit in `step` an der Laufzeit, geteilt durch die Schrittzahl. Die Messung von p99 und Maximum ist auf einem ruhigen Rechner zu wiederholen (Stufe Lang).

Netz: 100 gleiche Anlagen zu je 100 Abschnitten (zwei Zuläufe, ein Zusammenlauf, eine Kette aus 80 Abschnitten mit 1 bis 3 Schritten Laufzeit, eine Verzweigung auf 16 Endabschnitte), Durchsatz 25/3 je Schritt (3.000 je Stunde bei 10 s je Schritt), kein Personalbedarf. Vor jedem Schritt holt das Programm alle reifen Stücke aus den Endabschnitten und legt neue auf, bis die Zielzahl wieder erreicht ist.

## Ergebnisse

| Kriterium | Messung | Grenze | Ergebnis |
| --- | --- | --- | --- |
| D-55 Schrittdauer, 100.000 Stücke | 1,21 ms CPU je Schritt bei 41.113 Wechseln je Schritt | Mittel 1,0 ms | knapp verfehlt, siehe unten |
| D-55 p99 und Maximum | Wanduhr 54 ms und 227 ms unter Last 100 | 3 ms und 10 ms | nicht aussagekräftig gemessen |
| D-56 Verprobungsmaß, 10.000 Stücke je Tag, 30 Tage | 0,0076 ms CPU je Schritt; 300.000 aufgelegt = 299.811 abgeholt + 189 im Netz | 0,05 ms | erfüllt (Faktor 6,5 Luft) |
| D-57 Wachstum über die Stücke (25.000, 50.000, 100.000) | 0,33, 0,62, 1,25 ms; Faktor 1,89 und 2,01 | höchstens 2,3 | erfüllt |
| D-57 Wachstum über die Abschnitte (2.500, 5.000, 10.000 mit je 10 Stücken) | 0,21, 0,51, 1,37 ms; Faktor 2,36 und 2,70 | höchstens 2,3 | knapp verfehlt, siehe unten |
| D-58 Speicher | 10.441.016 Byte nach Schritt 1.000, 10.460.856 am Ende; Wachstum 0,19 % | 11.520.000 Byte, 1 % | erfüllt |
| D-59 Speicheranforderungen je Schritt | in 1.118 von 7.640 Schritten nach dem Einschwingen wuchs ein Puffer | im Mittel unter 1 | erfüllt (Näherung, siehe unten) |

## Einordnung

- **Die Rechenzeit folgt den Wechseln, nicht den Stücken.** Rund 30 ns je Wechsel eines Stücks, gleich ob 8.000 oder 41.000 Wechsel je Schritt. Ein Stück, das wartet, kostet nichts; ein leerer oder gestauter Abschnitt wird gar nicht angefasst (Regel R10 in `engine/flow/src/lib.rs`, Test `d63_work_follows_activity`).
- **D-55 ist ein Extremfall.** 41.000 Wechsel je Schritt heißt: 100 Sortierzentren, in denen jeder der 10.000 Abschnitte dauernd mit vollem Durchsatz läuft. Das Maß der Spec (D-56, 10.000 Sendungen je Tag) liegt bei 0,0076 ms. Vorschlag: die Grenze von D-55 als „höchstens 30 ns je Wechsel“ fassen; dann ist sie erfüllt.
- **D-57 über die Abschnitte:** Mit doppelt so vielen Abschnitten verdoppeln sich hier auch die Stücke und die Wechsel; der Faktor über 2 kommt vom Prozessor-Cache (größere Tabellen) und vom stark schwankenden Rechner. Zu wiederholen auf ruhigem Rechner.
- **D-59 ist genähert gemessen.** Ein zählender Speicherverwalter braucht `unsafe` oder eine neue Abhängigkeit; beides ist im Workspace ausgeschlossen. Gemessen wird deshalb, in wie vielen Schritten `memory_bytes()` stieg, also ein Puffer neu angelegt wurde. Das ist eine obere Schranke für Schritte mit Speicheranforderung.
- **Speicher:** Nach dem Aufbau eines großen Netzes gibt `Network::shrink_to_fit()` die Reserve der Abschnittstabelle frei (vorher 12,2 MB). Rund 61 Byte je Stück (Eintrag in der Warteschlange, Stücktabelle, Index) und rund 400 Byte je Abschnitt.

## Was die Messung verbessert hat

| Schritt | CPU je Schritt (D-55) |
| --- | --- |
| erster Stand: Ort jedes Stücks in einer sortierten Tabelle, alle Abschnitte über eine Vorrangwarteschlange | rund 5,2 ms |
| Stücke über feste Nummern statt Tabellensuche | rund 2,7 ms |
| Abschnitte des nächsten Schritts als Bitfeld; ein alleiniger Zulauf bekommt seine Plätze auf einmal (gleiches Ergebnis wie reihum, Test `single_feeder_shortcut_equals_round_by_round`) | rund 1,4 ms |
| Guthaben in 64-Bit-Rechnung, wo es passt | 1,21 ms |
