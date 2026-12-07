# Lokalisierung

Alle Texte liegen in Fluent-Dateien, Zahlen, Geld und Datum laufen über zentrale Formatierer. Deutsch und Englisch sind von Anfang an vollständig. Das Framework ist die Crate `l10n` und wird von `sim` (Ablehnungen, Ereignisgründe), `client` und Werkzeugen gemeinsam genutzt. Zuständig: Thread "Fundament", danach pflegt jeder Thread seine Texte.

## Dateien

- `locales/<sprache>/<bereich>.ftl`, zum Beispiel `locales/de/finance.ftl`, `locales/en/vehicles.ftl`.
- Schlüssel: Kleinbuchstaben mit Bindestrich, beginnend mit dem Bereich: `finance-price-tier-cheap`, `vehicle-postvan-a-name`, `reject-vehicle-buy-insufficient-funds`.
- Mehrzahl, Geschlecht und Varianten löst Fluent in der Sprachdatei, nicht der Code.
- Kommentare in der deutschen Datei erklären Übersetzern den Zusammenhang und die maximale Länge.

## Formate

- Zahlen, Geld, Prozent, Datum, Uhrzeit und Dauer über ICU4X je Sprache.
- Spielzeit hat einen eigenen Formatierer (Wochentag, Tag, Uhrzeit der Spielwelt).
- Maßeinheiten metrisch in allen Sprachen. Geld in Coins mit Zeichen C: "1.234,56 C" auf Deutsch, "1,234.56 C" auf Englisch.

## Generierte Namen

Städte, Staaten, Firmen und Einwohner bekommen Namen aus einem sprachneutralen Silbengenerator. Sie werden nicht übersetzt und sind in jeder Sprache gleich. Spielernamen und Vorlagen-Namen sind freie Eingaben.

## Prüfungen im Build

- Jeder Schlüssel existiert in allen Sprachen, kein Schlüssel ist ungenutzt.
- Alle in Code und Daten verwendeten Schlüssel existieren.
- Keine Zeichenkette in sichtbaren Texten des Codes außerhalb von `l10n` (Lint).
- Pseudo-Sprache `qps`: alle Texte um 40 Prozent verlängert und mit Akzenten versehen, für Layout-Tests im Screenshot-Vergleich.

## Glossar

Feste Übersetzungen der Kernbegriffe, damit alle Threads gleich schreiben. Wird erweitert, nie stillschweigend geändert.

| Deutsch | Englisch |
| --- | --- |
| Sendung | shipment |
| Paket | parcel |
| Brief | letter |
| Staatspost | state post |
| Paketdienst, Unternehmen | carrier, company |
| Sortierzentrum | sorting center |
| Abholpunkt | pickup point |
| Packstation | parcel locker |
| Partner-Shop | partner shop |
| Filiale | branch |
| Vertrauen | trust |
| Markentreue | brand loyalty |
| Zustellung | delivery |
| Abkommen | agreement |
| Exklusivvertrag | exclusive contract |
| Zusatzleistung | add-on service |

## Abnahme

- Umschalten der Sprache im laufenden Spiel ohne Neustart.
- Screenshot-Satz der Komponenten-Galerie in Deutsch, Englisch und `qps` ohne abgeschnittene Texte.
- Die Build-Prüfung schlägt bei einem fehlenden englischen Schlüssel fehl.
