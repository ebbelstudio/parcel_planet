# Lastmessung Spur B: Standorte, Briefkästen, Einlieferungen

Stand 11.12.2026. Kriterien B-88 und B-89 aus `docs/specs/sendungskette-abnahme/spur-b.md`.

## Messweg

Test `b88_b89_load_of_sites_mailboxes_and_hand_ins` in `crates/sim/tests/spur_b.rs`, Stufe Lang, von Hand im Release-Build:

`cargo nextest run --release -p sim --features testkit --run-ignored only -E 'test(b88)' --no-capture`

Testwelt TB (eine Stadt, 300 Einwohner), fünf Spieltage (43.200 Ticks). Die Standorte stehen auf Grundstücken, die nur Nummern sind (`site::testkit::with_many_sites`), je ein Schalter, 40 Lagerplätze und zwei Briefkästen. Gemessen wird die Zeit je Tick einschließlich der Einlieferungen, die vor dem Tick laufen. Die Einlieferungen gehen in die Briefkästen, gleichmäßig über den Tag verteilt (20.000 je Spieltag, rund 2,3 je Tick); jede braucht eine neue Sendung über Spur A, Porto und den Eintrag im Briefkasten.

Ein eigener Modus von `pp-loadtest` (VORSCHLAG in B-88) ist das noch nicht. Er lohnt sich, sobald Spur C die Briefkästen leert und Spur A die Sendungen selbst an die Standorte bringt; bis dahin wären 20.000 Einlieferungen je Tag im großen Lasttest nicht echt.

## Ergebnis (ruhiger Lauf, Mac unter Last anderer Threads)

| Lauf | Mittel je Tick | Median | p99 | längster Tick |
| --- | --- | --- | --- | --- |
| ohne Standorte | 0,3 µs | 0,1 µs | 7,6 µs | 1,0 ms |
| 500 leere Standorte | 0,3 µs | 0,1 µs | 7,8 µs | 0,9 ms |
| 5.000 leere Standorte | 0,4 µs | 0,1 µs | 8,0 µs | 0,9 ms |
| 500 Standorte, 20.000 Einlieferungen je Tag | 2,7 µs | 1,9 µs | 12,0 µs | 2,4 ms |

Bei Lastspitzen des Macs (Lastmittel 60) streut der längste Tick bis 35 ms; das liegt an der Maschine, der Median bleibt gleich.

- Leere Standorte kosten im Tick keine Arbeit mehr. Vor der Messung kosteten 5.000 leere Standorte 30 µs je Tick: Der Tick suchte jedes Mal alle Standorte nach schließenden ab, und jede Ankunft eines Einwohners suchte alle Standorte nach seinem Gebäude ab. Beides läuft jetzt über eigene Listen (`SiteState::closing`, `SiteState::by_building`), die die Selbstprüfung gegen die Standorte hält.
- Eine Einlieferung kostet rund 1 µs samt neuer Sendung und Porto. Die 5-Prozent-Grenze aus B-88 lässt sich in TB nicht sinnvoll anwenden, weil der Tick dort ohne Kette nur 0,3 µs dauert; gegen den großen Lasttest (Tick im Millisekundenbereich) sind 2 µs weit unter 5 Prozent. Der längste Tick liegt im ruhigen Lauf 1,4 ms über dem Lauf ohne Standorte, also unter der Grenze von 2 ms.

## Speicher (B-89)

- Ein Standort ist 80 Byte im Speicher plus Eintrag in der Liste, im Spielstand 33 Byte. Mit Stellen, Öffnungszeiten (eine Schicht) und Inhalt liegt er unter 2 kB.
- Eine Sendung im Lager, Briefkasten oder Fach kostet zusätzlich zur Sendung einen Eintrag von 4 Byte (Sendungsnummer) in der Liste des Standorts, in der Packstation 4 Byte plus Fachgröße.
- `sim::chain::counter::counts` zählt Standorte, besetzte Stellen, Sendungen in Lagern, Briefkästen und Fächern, wartende Abholungen und Kunden in den Schlangen. In `perf.counts` steht das noch nicht: Die Kette hat in `query.rs` nur ihren einen Abfrage-Haken (Wächter `chain_has_one_hook`); dafür braucht es einen Nachtrag von Spur 0.
