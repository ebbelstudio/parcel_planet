# Sendungskette: vom Absender bis zur Haustür

Stand 10.12.2026, von Keith am 10.12.2026 entschieden. Diese Spec ist die eine Stelle, die beschreibt, wie eine Sendung entsteht, angenommen, sortiert, befördert, verzollt und zugestellt wird, wer das tut und woran man es im Spiel sieht. Sie gilt für die Staatspost, für den Spieler und für jede KI-Firma gleich.

Wo diese Spec einer älteren Stelle widerspricht, gilt diese Spec. Die überholten Stellen hat Keith am 10.12.2026 zum Entfernen freigegeben; was entfernt wurde, steht am Ende unter „Bereinigt am 10.12.2026“.

| Thema | Einzelheiten in |
| --- | --- |
| Sendungsarten, Stufen, Zusatzleistungen | Design-Dokument, „Sendungen und Leistungen“ |
| Anlagen im Raster, Bänder, Vorlagen | `docs/specs/raster-editor.md` |
| Fahrzeuge, Tanken, Wartung | `docs/specs/fuhrpark.md` |
| Fahren, Parken, Gehen | `docs/specs/strassenverkehr.md`, `parken.md`, `fussgaenger.md` |
| Staaten, Postbezirke, Grenzen, Zoll, Zulassung | `docs/konzepte/staaten-und-verkehrsnetze.md`, `crates/sim/src/customs.rs`, `crates/sim/src/license.rs` |
| Aussehen der Logistikanlagen | `docs/specs/weltbild.md`, „Logistikanlagen“ |
| Grundstücke kaufen | `docs/konzepte/grundstueckskauf.md` |
| Ortszeit, Öffnungszeiten, Schichten | `docs/specs/ortszeit.md` |

## Grundsätze

1. **Die Staatspost ist eine Firma wie jede andere** (Keith, 10.12.2026). Sie benutzt dieselben Bausteine, dieselben Kommandos und zahlt dieselben Kosten wie der Spieler. Es gibt keinen Sondercode und keine Abkürzung für sie. Das Ziel des Spielers ist, sie in den Bankrott zu treiben und ihren Markt zu übernehmen.
2. **Keine Sendung ohne Ursache.** Jede Sendung hat einen bestimmten Absender, einen bestimmten Empfänger und einen Anlass. Nichts entsteht durch Zufall.
3. **Jede Station ist echte Mechanik.** Eine Sendung ist zu jeder Zeit an genau einem Ort: bei einem Einwohner, in einem Lager, in einer Anlage, in einem Behälter, in einem Fahrzeug oder vor einer Tür. Was man sieht, ist der Zustand der Simulation.
4. **Nur Briefe und Pakete.** Container, Rollbehälter, Paletten und Briefkisten sind Behälter der Firma, nie Kundengut.
5. **Gebäude haben keinen Typ** (Keith, 10.12.2026). Eine Firma kauft ein Grundstück und baut frei. Was ein Gebäude kann, folgt allein aus seinen Räumen und Anlagen.
6. **Langsam ist, wer selten fährt.** Laufzeiten folgen aus Fahrplan, Flotte, Personal und Anlagen, nie aus einer Strafzahl.
7. **Personal sind Einwohner.** Jede Stelle an Schalter, Band, Tor, Kran und Lenkrad ist ein Arbeitsplatz für einen bestimmten Einwohner mit Schicht.
8. **Vorgaben statt Einzelbefehle.** Der Spieler legt Netz, Fahrplan und Regeln fest; Disponenten führen sie aus. Alles ist von Hand übersteuerbar.
9. **Alles ist ohne Fenster prüfbar.** Jede Station meldet ein Event mit Ursache, jede Sendung lässt sich lückenlos abfragen.

## Begriffe

| Begriff | Bedeutung |
| --- | --- |
| Sendung | ein Brief oder ein Paket der Stufen XS bis XL mit Absender, Empfänger, Anlass und Dienst |
| Dienst | die Firma, die die Sendung angenommen hat und dem Absender gegenüber haftet |
| Träger | die Firma, die die Sendung gerade in der Hand hat; nach einer Übergabe ein anderer als der Dienst |
| Standort | ein Grundstück oder eine gemietete Fläche einer Firma mit Räumen und Anlagen |
| Rolle | was ein Standort kann, abgeleitet aus seinem Inhalt: Annahme, Sortierung, Zustellung, Umschlag |
| Behälter | Briefkiste, Rollbehälter, Palette, Container, später Luftfrachtcontainer |
| Strecke | eine Fahrt eines Fahrzeugs zwischen zwei Standorten nach Fahrplan oder Auftrag |
| Leitweg | die Folge von Standorten und Strecken, über die eine Firma eine Sendung zu ihrem Ziel bringt |
| Schluss | die Uhrzeit, bis zu der eine Sendung an einem Standort sein muss, um die nächste Abfahrt zu erreichen |

## Die Kette im Überblick

| Nr. | Station | Wer | Ort | Event |
| --- | --- | --- | --- | --- |
| 1 | Anlass und Wahl des Dienstes | Absender | Wohnung, Betrieb, Behörde | `parcel.created` |
| 2 | Einlieferung | Absender zu Fuß oder mit Auto, oder Abholung an der Rampe | Annahmestelle, Briefkasten, Rampe | `parcel.accepted` |
| 3 | Abholtour | Fahrer mit Postauto | Annahmestellen, Briefkästen, Betriebe | `tour.stop_done`, `parcel.collected` |
| 4 | Abgangssortierung | Personal und Anlagen | Standort mit Sortierung | `parcel.sorted` |
| 5 | Linienfahrt | Fahrer mit Lkw | zwischen Standorten | `line.departed`, `line.arrived` |
| 6 | Bündeln für die Ferne | Personal | Standort am Hafen, Bahnhof, Flughafen oder Übergang | `unit.closed` |
| 7 | Umschlag und Fernstrecke | Kran, Schiff, Zug, Flugzeug, Lkw | Terminal, Seeweg, Gleis, Luft, Fernstraße | `unit.loaded`, `unit.unloaded` |
| 8 | Zoll | Staat | Übergang, Zielhafen, Zielbahnhof, Zielflughafen | `customs.cleared`, `customs.seized` |
| 9 | Eingangssortierung und Verteilung | Personal und Anlagen | Standorte im Zielstaat | `parcel.sorted` |
| 10 | Zustelltour | Fahrer mit Transporter | Zustellbezirk | `tour.stop_done` |
| 11 | Zustellung | Fahrer zu Fuß | Haustür, Hausbriefkasten, Rampe | `parcel.delivered` |
| 12 | Wirkung | Empfänger und Absender | | `loyalty.changed` |

Eine Sendung in derselben Stadt überspringt die Stationen 5 bis 9. Eine Sendung im selben Staat überspringt 6 bis 8.

## Firmen und die Staatspost

- Jeder Staat hat genau eine Staatspost. Sie ist eine Firma mit Konto, Preisen, Fuhrpark, Personal, Standorten und Fahrplan und wird von derselben KI geführt wie jede KI-Firma, mit einem eigenen, trägen Profil.
- **Start** (Keith, 10.12.2026): Die Staatspost beginnt in ihrem Staat mit einem fertigen Netz und einem Startkapital. Das Netz entsteht bei der Weltgenerierung aus Blaupausen, die über dieselben Baukommandos gesetzt werden wie Bauten des Spielers. Danach zahlt sie Löhne, Kraftstoff, Wartung, Miete und Grundsteuer wie alle.
- **Startnetz je Staat:** in jeder Stadt ab 8.000 Einwohnern ein Standort mit Sortierung am Stadtrand; in kleineren Städten und später in Dörfern ein kleiner Standort für die Zustellung; ein Postschalter je rund 1.500 Einwohner in gemieteten Flächen; ein Postamt am Markt ab 4.000 Einwohnern; Briefkästen an der Straße; ein Terminal an jedem Hafen des Staats mit Auslandsverkehr; ein Auslandspostamt an jedem Übergang, Hafen, Bahnhof mit Auslandsverkehr und Flughafen.
- **Postgelb:** Die Staatspost jedes Staats hat ihren eigenen Gelbton (Keith, 10.12.2026). Fahrzeuge, Briefkästen, Markisen und Schilder tragen ihn. Die Gelbtöne stehen je Staat in den Daten und sind den Staatsposten vorbehalten; andere Firmen wählen ihre Firmenfarbe außerhalb von Gelb (Vorschlag für den Spieler: Koralle).
- **Auftritt jeder Firma** (Keith, 10.12.2026): Jede Firma zeigt sich in der Welt in ihrer Firmenfarbe oder zusätzlich mit ihrem Logo, und zwar an Filialen und anderen Standorten (Markise, Schild, Farbband), auf Fahrzeugen und auf der Kleidung der Boten und des Personals. Die Firma wählt je Firma einmal: nur Farbe oder Farbe mit Logo. Farbe färbt benannte Farbmaterialien um; Logo und Schrift liegen als Aufkleber auf den Modellen und nie in der Textur, damit ein Modell für alle Firmen reicht. Die Firmenfarbe soll überall sichtbar sein (Keith, 10.12.2026): Bei großen Standorten wie Sortierzentren kann die Firma das ganze Gebäude oder nur das Dach in ihre Farbe setzen, statt nur das Farbband; an der Einfahrt steht auf Wunsch eine Fahne in Firmenfarbe mit Logo. Wand- und Dachflächen der Hülle sind dafür einfärbbar, die Fahne ist ein setzbares Bauteil.
- **Staatshilfe:** Die Staatspost bekommt erst kurz vor der Pleite Geld vom Staat und senkt dann Preise (Design-Dokument, „Die Staatspost wehrt sich“). Vorher gibt es keinen Zuschuss.
- **Ende:** Ist die Staatspost liquidiert, werden ihre Standorte, Fahrzeuge und Mietverträge versteigert, ihr Personal wird arbeitslos, und der Markt ist offen (Zulassung nach `license.rs`).
- **Fahrplan der Staatspost** (Startwerte, alle in `balance/state_post.ron`):

| Was | Wert |
| --- | --- |
| Leerung von Schaltern und Briefkästen | einmal am Tag, nachmittags |
| Abholung an Rampen | einmal am Tag |
| Sortierung | eine Nachtschicht |
| Linien-Lkw je Strecke | eine Fahrt am Tag, nachts |
| Zustellung | eine Tour je Bezirk am Tag, nicht am Sonntag |
| Preisstufe | teuer |

Daraus folgen etwa 2 bis 3 Tage in der Stadt, 3 bis 5 Tage im Inland und 8 bis 14 Tage ins Ausland. Die Zahlen sind ein Messergebnis der Verprobung und kein Sollwert im Code.

## Die Sendung

| Feld | Inhalt |
| --- | --- |
| `id` | `ParcelId` |
| `tier` | Brief, XS, S, M, L, XL |
| `add_ons` | Express, Zerbrechlich, Gekühlt, Wertsendung |
| `sender`, `recipient` | je Einwohner, Betrieb oder Behörde mit Anschrift und Postleitzahl |
| `cause` | Anlass mit Verweis: Bestellung, Retoure, Geschenk, privater Brief, Rechnung, Bescheid, Nachschub |
| `label` | gedruckt, handschriftlich oder beschädigt |
| `service` | die Firma, die angenommen hat |
| `carrier` | die Firma, die sie gerade hat |
| `at` | Ort: Einwohner, Lager eines Standorts, Bauteil einer Anlage, Behälter, Fahrzeug, Türschwelle, Hausbriefkasten |
| `route` | Leitweg mit nächstem Ziel und nächstem Schluss |
| `condition` | heil, beschädigt, verdorben |
| `trace` | alle Stationen mit Tick, Ort, Träger und Ursache |

Zustände: `created`, `accepted`, `in_transit`, `at_customs`, `out_for_delivery`, `delivered`, `returned`, `lost`, `seized`. Jeder Wechsel ist ein Event mit Ursache.

Selbstprüfungen der Simulation:

- Jede Sendung ist an genau einem Ort.
- Keine Sendung entsteht oder verschwindet ohne Event.
- Die Zahl der Sendungen in einem Behälter, Fahrzeug oder Lager übersteigt nie dessen Platz.
- Porto, Gebühren, Provisionen und Strafen sind Buchungen zwischen zwei Konten; die Geldmenge bleibt erhalten.

## Wie Sendungen entstehen

| Absender | Anlass | Etikett | Einlieferung |
| --- | --- | --- | --- |
| Einwohner | Geschenk oder Brief an einen bestimmten anderen Einwohner, Retoure einer Bestellung | handschriftlich, bei Retouren das gedruckte Etikett des Händlers | zu Fuß oder mit dem Auto zur Annahmestelle, Brief in den Briefkasten |
| Laden ohne Rampe | Bestellung eines Einwohners | gedruckt | ein Angestellter bringt die Pakete zur Annahmestelle |
| Online-Händler, Fabrik, Großhandel | Bestellung eines Einwohners, Nachschub eines Händlers, Vorprodukte | gedruckt | Abholung an der Rampe nach Vertrag |
| Behörde, Bank, Firma | Rechnung, Bescheid, Mahnung, Wahlunterlagen | gedruckt | Briefkisten, Abholung oder Einlieferung am Schalter |

- Ein Einwohner bestellt nach Wohlstand und Bedarf bei einem bestimmten Händler. Der Händler hat ein Lager. Bis die Wirtschaft mit Lagerbestand gebaut ist, gilt jedes Lager als gefüllt; die Ursache bleibt die Bestellung dieses Einwohners.
- Geschenke und private Briefe gehen an Einwohner, zu denen der Absender eine Beziehung hat: frühere Nachbarn, Kollegen, Verwandte in einer anderen Stadt oder einem anderen Staat. Die Weltgenerierung gibt jedem Einwohner drei bis sechs Kontakte: die meisten in der eigenen Stadt, einige im Staat, selten einen im Ausland. Ein Umzug erzeugt neue Fernkontakte (Keith, 10.12.2026).
- Die Mengen je Einwohner und Tag stehen in `balance/demand.ron`.

### Wahl des Dienstes

Der Absender wählt je Sendung unter den Diensten, die sein Ziel erreichen, nach Preis, Ruf, eigener Treue und dem Umweg zur nächsten Annahmestelle auf seinen Wegen. Betriebe mit Vertrag nehmen ihren Vertragspartner. Erreicht kein Dienst das Ziel, entsteht die Sendung nicht, und der Anlass wird als „kein Zustellweg“ gezählt.

## Annahme

Drei Wege zu einer Annahmestelle, für jede Firma gleich (Keith, 10.12.2026):

| Weg | Was die Firma tut | Kosten | Grenzen |
| --- | --- | --- | --- |
| Postschalter mieten | Fläche in einem Kiosk oder Laden im Erdgeschoss mieten | Provision je Sendung an den Betreiber | Öffnungszeiten des Betreibers, kleines Lager, Personal des Betreibers |
| Leeren Laden mieten | einen nicht vermieteten Laden mieten und als Postshop einrichten | Miete je Tag, eigenes Personal, Einrichtung | Fläche des Ladens |
| Grundstück kaufen und bauen | Postshop oder größeren Standort frei bauen | Kaufpreis, Baukosten, Grundsteuer | Bauraster, Zufahrt |

- **Schalter:** ein Bauteil mit einer Stelle. Er bedient einen Kunden nach dem anderen; die Bedienzeit hängt an Stufe und Zusatzleistungen. Wartende stehen in einer Schlange. Wer zu lange wartet, geht und verliert Treue.
- **Lager der Annahmestelle:** Regalplätze in Zellen wie im Fahrzeug. Ist das Lager voll, lehnt der Schalter ab (`parcel.accept.rejected`, Grund `store_full`). Der Absender versucht es bei der nächsten Annahmestelle oder einem anderen Dienst.
- **Lage zählt:** Eine Annahmestelle nutzt nur, wer sie auf seinen Wegen erreicht. Bauen darf man sie überall, auf freiem Land kommt aber niemand vorbei, und sie verdient nichts.
- **Geschlossen:** Kommt ein Einwohner außerhalb der Öffnungszeit, kehrt er um und plant den Gang neu.
- **Briefkasten:** steht auf dem Gehweg, nimmt nur Briefe, hat ein Fassungsvermögen und eine Leerungszeit. Ein voller Briefkasten nimmt nichts mehr an.
- **Packstation:** Wand mit Fächern, rund um die Uhr, Fächer je Stufe begrenzt. Sie dient der Annahme und der Abholung.
- **Rampe:** Betriebe mit Vertrag stellen ihre Sendungen in Rollbehältern bereit. Die Abholtour hat dort einen Stopp mit Zeitfenster.
- **Porto** wird bei der Annahme vom Absender an den Dienst gebucht. Preise je Stufe und Zusatzleistung stehen in `balance/prices.ron`, jede Firma wählt ihre Preisstufe.
- **Weg des Einwohners:** Er nimmt das Paket aus der Wohnung mit, öffnet die Haustür, geht nach `fussgaenger.md` oder fährt mit seinem Auto, betritt die Annahmestelle, stellt sich an, gibt ab und geht weiter zu seinem nächsten Tagesziel. Figuren tragen das Paket sichtbar in seiner Stufe.

## Freies Bauen

Vorbild ist der Baumodus von Software Inc. (Keith, 10.12.2026): Wände werden einzeln gezogen, Räume entstehen aus geschlossenen Wandzügen, es gibt Etagen und Raumstile.

- **Grundstück:** gekauft nach `docs/konzepte/grundstueckskauf.md`. Gebaut wird nur auf eigenem Grund oder in gemieteter Fläche.
- **Wände:** Der Spieler zieht Wandstücke von Punkt zu Punkt. Punkte rasten auf 1 m ein, Richtungen auf 0, 45 und 90 Grad zum Bauraster. Freie Winkel gibt es nicht.
- **Räume:** Ein geschlossener Wandzug ist ein Raum. Der Raum bekommt eine Raumart mit Stil: Halle, Lager, Schalterraum, Büro, Pausenraum, Werkstatt, Technik, Kühlraum, gesicherter Raum. Fläche und Kosten stehen beim Ziehen an der Wand.
- **Etagen:** bis vier Etagen. Die Höhe ist je Etage wählbar (Keith, 10.12.2026): Standard 3 m wie bei den Häusern der Stadt, für Hallen und Hochregallager in Schritten von 1 m bis 12 m. Die Ebenen der Anlagen aus dem Raster-Editor (2,5 m) liegen innerhalb einer Etage; eine 6 m hohe Halle fasst zwei Bandebenen. Treppen und Aufzüge verbinden Ebenen für Personal, Wendelförderer für Sendungen.
- **Öffnungen:** Tür, Fenster, Rolltor, Ladetor mit Rampe, Schaufenster. Ein Ladetor braucht außen eine Andockfläche mit Zufahrt.
- **Außenflächen:** Hof, Stellplätze, Zufahrt, Zaun, Schranke, Pförtnerhaus, Containerstellfläche, Gleisanschluss.
- **Dach:** entsteht von selbst aus dem Umriss (Flachdach oder flaches Satteldach), Solardach und Lüfter sind Bauteile.
- **Anlagen:** In Räumen und auf Höfen setzt der Raster-Editor die Bauteile aus `content/grid_parts/`: Schalter, Regale, Bänder, Scanner, Weichen, Rutschen, Nachkontrolle, Zapfsäulen, Kräne. Der Raster-Editor bleibt, wie er ist; neu ist nur, dass der Spieler die Hülle selbst zieht.
- **Aussehen:** Die Hülle baut der Code aus dem Hallen- und Hausbaukasten in `crates/procgen`: helle Wände, Sockel, Farbband in der Firmenfarbe unter der Dachkante. Kein Gebäude der Logistik ist ein fertiges Modell.
- **Rollen aus dem Inhalt:**

| Rolle | Entsteht aus |
| --- | --- |
| Annahme | Schalter mit Kundentür, oder Packstation, oder Briefkasten |
| Sortierung | Entladestelle, Scanner und mindestens zwei Ziele |
| Zustellung | Ladetor oder Stellplatz mit Beladestelle und Zustellfahrzeug |
| Umschlag | Kran oder Ladefläche an Kai, Gleis oder Vorfeld |
| Fuhrpark | Stellplätze, Zapfsäule, Ladepunkt, Werkstattplatz |
| Briefbearbeitung | Brieflinie mit Sortierfächern |

Ein Standort kann mehrere Rollen haben. Ein Briefzentrum ist ein Standort, der nur Briefe bearbeitet; Briefe dürfen aber auch im selben Standort wie Pakete laufen (Keith, 10.12.2026).

- **Prüfung:** Der Editor meldet Räume ohne Tür, Stellen ohne Weg für Personal, Ladetore ohne Zufahrt und Anlagen in ungeeigneten Räumen, je mit Code und Text-Schlüssel.
- **Kommandos:** `build.wall`, `build.remove_wall`, `build.room_kind`, `build.opening`, `build.floor`, `build.yard`, `build.floor_height`, `site.auto_fit` (Filiale automatisch ausstatten), dazu die `grid.*`-Kommandos für Anlagen. Baukosten werden beim Bestätigen gebucht.
- **Blaupausen:** Hülle und Anlagen eines Standorts lassen sich zusammen als Blaupause speichern und einfügen (`engine/blueprint`). Das Startnetz der Staatspost besteht aus solchen Blaupausen in `content/blueprints/`.
- **Vorlagen** (Keith, 10.12.2026): Das Spiel bringt fertige Gebäude als Vorlagen mit, etwa Postshop, Filiale, kleine Zustellhalle und Fuhrparkhof. Jedes eigene Gebäude lässt sich mit Hülle und Anlagen als Vorlage speichern und auf einem anderen Grundstück wieder einfügen. Passt eine Vorlage nicht ganz, zeigt der Editor die Konflikte.
- **Miete:** Ein gemieteter Laden hat nur das Erdgeschoss und ist so groß, wie der Laden eben ist. Die Hülle ist fest; nur Anlagen werden gesetzt.
- **„Filiale automatisch ausstatten“:** Ein Knopf richtet eine Annahmestelle von selbst ein, im gemieteten Laden wie im selbst gebauten Raum: Schalter, Regale und Wartebereich passend zur Fläche. Das Ergebnis lässt sich danach von Hand ändern. Für Standorte mit Sortierung gibt es diesen Knopf nicht; dort plant der Spieler selbst oder nutzt eine Vorlage.

## Sortierung

Der Weg durch einen Standort mit Sortierung nach den Anlagen aus `raster-editor.md`:

1. **Andocken:** Das Fahrzeug fährt an ein freies Ladetor. Ist keines frei, wartet es auf dem Hof.
2. **Entladen:** Das Teleskopband fährt in den Laderaum, Personal legt Sendungen auf. Rollbehälter werden geschoben und am Band entleert, Container wie ein Laderaum entladen.
3. **Lesen:** Der Scanner liest das Ziel. Ob er scheitert, folgt aus Scanner, Etikettart und Paketnummer.
4. **Nachkontrolle:** Nicht gelesene Sendungen laufen zum Arbeitsplatz und kommen mit lesbarem Ziel zurück aufs Band.
5. **Zielrutsche:** Das Hochband wirft jede Sendung in die Rutsche ihres nächsten Ziels.
6. **Sammeln:** Unter jeder Rutsche steht ein Behälter. Ein voller Behälter wird geschlossen und zum Tor seiner Strecke gebracht.
7. **Beladen:** Am Tor werden die Behälter in das Fahrzeug der Strecke geladen.

- **Sortierplan:** Jede Rutsche hat ein Ziel: ein eigener Zustellbezirk, ein anderer Standort, ein Zielstaat oder „Rest“. Den Plan stellt der Disponent aus dem Leitwegnetz der Firma auf; der Spieler kann ihn ändern. Gibt es weniger Rutschen als Ziele, läuft der Rest zu einer zweiten Runde oder zum nächsten Standort, der feiner sortiert.
- **Feinsortierung für die Zustellung:** Am Standort der Zustellung werden die Sendungen eines Bezirks in Tourfolge gebracht. Ohne diese Stufe sucht der Fahrer an jedem Stopp länger.
- **Schicht:** Sortiert wird nur, wenn die Stellen besetzt sind. Unbesetzte Stellen senken den Durchsatz anteilig.
- **Schluss:** Was bei der Abfahrt einer Strecke nicht im Behälter ist, wartet auf die nächste Abfahrt.
- **Fehlsortierung:** Entsteht aus Bauqualität und Überlast einer Weiche. Die Sendung fährt zum falschen Standort, wird dort gelesen und läuft zurück. Sie geht nicht verloren, sie kommt später.
- **Briefe:** Briefkisten werden an der Brieflinie geleert, Briefe laufen durch einen Briefsortierer in Fächer je Ziel und reisen wieder in Briefkisten. Eine Briefkiste belegt den Platz eines Pakets der Stufe M.
- **Rechnung:** Bänder werden als Abschnitte mit Warteschlangen gerechnet. Für jede Sendung steht fest, wann sie welches Bauteil erreicht. Ein Standort, den niemand ansieht, rechnet dieselben Zeiten ohne Darstellung.

## Behälter

| Behälter | Fasst | Benutzt von |
| --- | --- | --- |
| Briefkiste | Briefe | Briefkasten, Brieflinie, Zustellung |
| Rollbehälter | Pakete und Briefkisten, 1 × 1 m Stellfläche | Annahmestelle, Rutsche, Lkw, Transporter |
| Container (20 Fuß) | Pakete lose gestapelt oder Rollbehälter | Lkw mit Containerauflieger, Schiff, Bahn |
| Luftfrachtcontainer | später | Flugzeug |

- Ein Behälter hat einen Inhalt in Zellen, ein Ziel und einen Träger. Er ist offen, geschlossen, verladen oder leer.
- Ein Container wird je Zielstaat oder Zielstandort gepackt und geschlossen, wenn er voll ist oder der Schluss der Abfahrt erreicht ist. Ein halb leerer Container fährt mit, kostet aber denselben Stellplatz.
- Leere Behälter sind Gegenstände und müssen zurück. Der Disponent plant das von selbst (Keith, 10.12.2026): Jede Linie nimmt auf der Rückfahrt leere Rollbehälter mit, und leere Container fahren mit dem nächsten Schiff oder Lkw dorthin, wo sie fehlen. Der Spieler sieht nur eine Meldung, wenn an einem Standort Behälter knapp werden; dann stauen sich die Rutschen.

## Leitwege

- Jede Firma hat ein Netz aus Standorten und Strecken mit Fahrplan. Daraus rechnet die Simulation je Standort eine Tabelle: Zielpostleitzahl, nächster Standort, nächste Abfahrt.
- Eine Sendung folgt dem Weg mit der frühesten Ankunft, Express zuerst. Der Spieler kann je Verbindung ein Verkehrsmittel vorgeben.
- Postleitzahlen (Staat, Bezirk, Viertel) kommen aus den Postbezirken des Staatenkonzepts.
- **Ins Ausland gibt es vier Wege** (Keith, 10.12.2026): Lkw über einen Grenzübergang, Bahn über einen Bahnübergang, Schiff zwischen Häfen, Flugzeug zwischen Flughäfen. Ein Staat ohne Landgrenze zum Absenderstaat ist nur per Schiff oder Flugzeug erreichbar. Welche Wege es zwischen zwei Staaten gibt, folgt aus dem Fernnetz der Welt.
- Jede Firma stellt je Verbindung oder Staatenpaar ein, ob der schnellste oder der billigste Weg gilt. Die KI der Staatspost stellt „billigster“ ein und schickt nur Express per Flugzeug.
- Hat eine Firma zu einem Ziel keinen Weg und kein Abkommen, lehnt sie die Annahme ab (`parcel.accept.rejected`, Grund `no_route`).

## Transporte

| Strecke | Fahrzeug | Lädt | Besonderheit |
| --- | --- | --- | --- |
| Abholtour | Postauto, Kastenwagen | lose Pakete, Briefkisten, Rollbehälter | Stoppliste, Fahrer trägt vom Schalter zum Wagen |
| Linie | Lkw mit Kofferauflieger | Rollbehälter | Fahrplan mit Abfahrt und Schluss |
| Containerfahrt | Zugmaschine mit Containerauflieger | ein Container | zwischen Standort und Terminal |
| See | Containerschiff, Feeder | 16 oder 8 Container | öffentliche Reederei mit festem Fahrplan |
| Bahn | öffentlicher Zug, eigene Waggons | Container, Rollbehälter | Stammstrecke, Fahrplan |
| Luft | Frachtflugzeug | Rollbehälter, später Luftfrachtcontainer | teuer, schnell |
| Zustelltour | Transporter, Postauto | Pakete in Tourfolge, Briefkisten | Stoppliste |

- **Laderaum:** Jedes Fahrzeug hat einen Innenraum im 0,5-m-Raster. Geladen wird nur, was hineinpasst. Der Rest bleibt stehen und zählt als „nicht mitgenommen“. Der Laderaum eines Lieferwagens ist begehbar (Keith, 10.12.2026): Am Stopp steigt der Bote durch Hecktür oder Schiebetür ein, holt die Sendung vom Regal und steigt wieder aus. Das Heraussuchen kostet Zeit und dauert länger, je voller und ungeordneter der Laderaum ist. Spur C rechnet diese Zeit, Spur N zeigt den Boten beim Einsteigen und im Laderaum, die Modelle mit begehbarem Laderaum und Türen kommen von W4.
- **Fahrer:** ein Einwohner mit Schicht. Er beginnt am Standort seines Fahrzeugs, fährt nach `strassenverkehr.md`, parkt nach `parken.md` und geht die letzten Meter zu Fuß. Endet seine Schicht vor dem Ende der Tour, kehrt er um; der Rest der Tour fällt aus.
- **Stopp:** Halten, Aussteigen, Hecktür öffnen, Sendungen tragen, je Gang so viele, wie eine Figur tragen kann, oder ein Rollbehälter über die Rampe. Die Dauer folgt aus der Menge.
- **Öffentliche Reederei, Bahn und Fluglinie:** fahren nach festem Fahrplan, auch halb leer. Jede Firma bucht Stellplätze. Ist das Schiff voll, bleibt der Container bis zur nächsten Abfahrt auf der Stellfläche. Eigene Schiffe, Züge und Flugzeuge kommen später.
- **Terminal:** eine Fläche am Hafen, Bahnhof oder Flughafen mit Stellfläche, Kran oder Ladegerät und Tor. Der Lkw fährt durch das Tor, ein Gerät hebt den Container auf die Stellfläche, der Kai-Kran hebt ihn aufs Schiff. Jeder Hub dauert seine Zeit und braucht einen Kranführer. Ohne eigenes Terminal läuft der Umschlag über die öffentliche Abfertigung mit Wartezeit.
- **Wetter:** Sturm verzögert Schiffe und sperrt Kräne ab einer Windstärke aus `balance/`.
- **Panne, Tanken, Wartung:** nach `fuhrpark.md`. Ein liegengebliebenes Fahrzeug hält seine Ladung fest, bis ein Ersatzfahrzeug umlädt.

## Zoll

Die Regeln liegen in `crates/sim/src/customs.rs` und werden hier angeschlossen:

- Verzollt wird einmal je Sendung beim Eintritt in den Zielstaat: der Lkw am Grenzübergang, Bahn, Schiff und Flugzeug am Ziel.
- Ein Container wird als Ganzes vorgeführt. Die Wartezeit folgt aus der Zahl der Sendungen darin und dem Durchsatz der Zollstelle, die Gebühr aus den Stufen. Die Gebühr zahlt der Träger an die Staatskasse.
- Durchfahrt durch einen dritten Staat kostet nur die kurze Kontrolle.
- Ein Teil der Sendungen wird auf Schmuggel geprüft. Ein Fund ist `customs.seized`; die Sendung endet dort.
- Im Inland gibt es nie Zoll.

## Zustellung

- Der Disponent teilt das Gebiet eines Standorts in Zustellbezirke und baut je Bezirk und Tag eine Tour aus den Sendungen, die bis zum Schluss am Morgen da sind.
- Briefe und Pakete fahren in derselben Tour (Keith, 10.12.2026).
- Der Fahrer hält, nimmt die Sendungen des Stopps und geht zur Tür.

| Fall | Was geschieht |
| --- | --- |
| Brief | in den Hausbriefkasten, ohne Klingeln |
| Paket, Empfänger zu Hause | Klingeln, Tür geht auf, Übergabe |
| Paket, niemand zu Hause | das Paket wird vor die Tür gelegt (Keith, 10.12.2026); das gilt für alle Firmen |
| Wertsendung, niemand zu Hause | geht zurück zur nächsten Annahmestelle des Dienstes; der Empfänger wird benachrichtigt und holt sie ab |
| Betrieb mit Rampe | Übergabe an der Rampe in der Öffnungszeit, sonst am nächsten Tag |
| Gewählte Packstation oder Annahmestelle | Einlegen ins Fach oder Lager, der Empfänger holt ab |

- **Vor der Tür:** Das Paket liegt sichtbar auf der Schwelle, bis der Empfänger heimkommt und es hineinnimmt. Bis dahin kann es ein bestimmter Einwohner stehlen, der vorbeigeht. Ob er es tut, folgt aus seiner Lage (arm, arbeitslos) und einem festen Wurf über Einwohner und Paket. Regen beschädigt Pakete, die lange liegen. Der Dienst haftet dem Absender; ein Diebstahl kostet Erstattung und Treue.
- **Einen zweiten Zustellversuch gibt es nicht** (Keith, 10.12.2026). Das Paket liegt vor der Tür.
- **Wirkung:** Der Empfänger ändert seine Treue zum Dienst nach Laufzeit gegenüber seiner Erwartung, Zustand und Art der Zustellung. Der Absender ändert sie ebenfalls. Die Zähler der Rangliste (`FirmStats`) werden bei Annahme und Zustellung geführt.
- **Retoure:** eine neue Sendung mit dem Anlass „Retoure“. Der Einwohner bringt sie mit dem beiliegenden Etikett des Händlers zu einer Annahmestelle des Dienstes, den der Händler vorgibt; sie läuft durch dieselbe Kette zurück zum Händler.

## Zusammenarbeit zwischen Firmen

- **Aufträge der Staatspost** (Keith, 10.12.2026): Jede Strecke der Kette kann die Staatspost als Auftrag ausschreiben: Abholtour, Linie, Containerfahrt zum Hafen, Zustelltour. Der Auftrag nennt Strecke, Zeitfenster, Menge, Vergütung und Vertragsstrafe. Wer ihn annimmt, wird für diese Strecke Träger. Erfüllte Aufträge bringen Vertrauen im Staat. So beginnt der Spieler als Subunternehmer.
- **Übergabe an die Staatspost:** Jede Firma kann Sendungen an einem Schalter, einem Standort oder einem Auslandspostamt der Staatspost einliefern und zahlt deren Porto. Mit einem Abkommen gilt ein fester Satz je Sendung. Dasselbe gilt zwischen zwei beliebigen Firmen.
- **Ohne Zulassung im Zielstaat** übergibt die Firma am Auslandspostamt an die Staatspost oder an einen Partner mit Abkommen (`handover.done`). In einem Staat ohne Staatspost und ohne Partner gibt es keinen Zustellweg.
- Der Dienst bleibt dem Absender gegenüber verantwortlich. Verliert oder verspätet der Träger die Sendung, zahlt er dem Dienst die vereinbarte Strafe.

## Geld

| Buchung | Von | An |
| --- | --- | --- |
| Porto | Absender | Dienst |
| Provision je Sendung | Dienst | Betreiber des Kiosks |
| Miete, Grundsteuer | Firma | Vermieter, Staat |
| Löhne | Firma | Einwohner |
| Stellplatz auf Schiff, Zug, Flug | Firma | Reederei, Bahn, Fluglinie |
| Umschlag ohne eigenes Terminal | Firma | Betreiber der Anlage |
| Zollgebühr | Träger | Staat |
| Vergütung eines Auftrags, Übergabegebühr | Auftraggeber | Träger |
| Erstattung bei Verlust oder Schaden | Dienst | Absender |

## Kommandos, Events und Abfragen

Neue Namen, alle nach `kommandos-und-events.md` und im Katalog `docs/katalog.md` einzutragen.

| Art | Namen |
| --- | --- |
| Kommandos | `build.*` (siehe „Freies Bauen“), `site.rent`, `site.close`, `route.set` (Stoppliste einer Tour), `line.set` (Strecke mit Fahrplan), `sortplan.set`, `slot.book` (Stellplatz auf Schiff, Zug, Flug), `contract.offer`, `contract.accept`, `handover.agree`, `staff.hire` |
| Events | `parcel.created`, `parcel.accepted`, `parcel.accept.rejected`, `parcel.collected`, `parcel.scanned`, `parcel.missorted`, `parcel.sorted`, `parcel.delivered`, `parcel.dropped`, `parcel.stolen`, `parcel.damaged`, `parcel.returned`, `unit.closed`, `unit.loaded`, `unit.unloaded`, `tour.started`, `tour.stop_done`, `tour.ended`, `line.departed`, `line.arrived`, `voyage.departed`, `voyage.arrived`, `customs.cleared`, `customs.seized`, `handover.done`, `loyalty.changed` |
| Abfragen | `parcel.trace` (alle Stationen einer Sendung), `parcel.list` (Filter nach Ort, Zustand, Dienst), `site.info` (Rollen, Lager, Stellen, Durchsatz, Rückstau), `site.sortplan`, `firm.network` (Standorte, Strecken, Fahrpläne), `route.table` (Leitwege eines Standorts), `tour.info`, `unit.info`, `voyage.list`, `citizen.parcels`, `chain.stats` (Laufzeiten, Rückstände, Verluste je Firma und Staat) |

## Daten

| Datei | Inhalt |
| --- | --- |
| `content/grid_parts/` | neu: Schalter, Regal, Packstationsmodul, Briefkasten, Brieflinie, Briefsortierer, Rollbehälterplatz, Containerstellplatz, Kai-Kran, Portalkran, Ladegerät für Container |
| `content/rooms/` | Raumarten mit Kosten je m², Stil und erlaubten Anlagen |
| `content/walls/` | Wandarten und Öffnungen mit Kosten je Meter |
| `content/units/` | Behälter mit Innenmaß und Leergewicht |
| `content/blueprints/` | Standorte der Staatspost in drei Größen, Postshop, Postamt, Terminal, Auslandspostamt |
| `content/vehicles/` | Kastenwagen, Zugmaschine, Kofferauflieger, Containerauflieger mit Laderaum |
| `balance/demand.ron` | Sendungen je Einwohner, Betrieb und Behörde nach Wohlstand und Anlass |
| `balance/state_post.ron` | Fahrplan, Startkapital, Dichte der Schalter und Briefkästen, Schwelle für Staatshilfe |
| `balance/delivery.ron` | Bedien- und Tragezeiten, Diebstahl, Regenschaden, Erwartung an Laufzeiten |
| `balance/shipping.ron` | Fahrpläne und Preise der öffentlichen Reederei, Bahn und Fluglinie |
| `locales/` | alle Namen, Gründe und Meldungen in Deutsch und Englisch |

## Was man sieht

| Station | Bild | Entsteht per |
| --- | --- | --- |
| Einlieferung | Einwohner mit Paket auf dem Gehweg, Schlange am Schalter, Briefkasten in Kennfarbe, Markise in Firmenfarbe | Figuren Tripo, Rest Code |
| Abholung | Postauto am Parkstand, Fahrer trägt Pakete, Hecktür offen | Fahrzeug Tripo, Pakete Code |
| Standort innen | Schnittansicht: Teleskopband im Auflieger, Pakete auf Bändern, Scanner, Rutschen, Rollbehälter, Personal an den Plätzen (logistik/02) | Code, Geräte Tripo |
| Hof | Lkw an der Torreihe, Auflieger, Container in Palettentönen | Code, Fahrzeuge Tripo |
| Hafen | Lkw am Terminaltor, Gerät hebt Container, Kai-Kran lädt, Stapel auf der Stellfläche, Schiff mit sichtbarer Ladung (logistik/03) | Kai und Container Code, Kran, Gerät, Schiff Tripo |
| Seeweg | Schiff mit Kielwasser und Seegang, ab Region als Symbol auf der Linie | Tripo, Wasser Code |
| Zoll | Zollhof mit Schranke und Flaggen, wartende Container oder Lkw | Code |
| Zustellung | Transporter am Bordstein, Fahrer an der Tür, Paket auf der Schwelle, Brief im Hausbriefkasten | Code, Fahrzeug Tripo |

- Alle Bewegungen spielt die Darstellung aus den Plänen der Simulation ab; sie erfindet nichts.
- Aussehen, Symbole, Sichtweiten und Kamera stehen in `weltbild.md` und `zoomstufen-und-kamera.md` und werden hier nicht neu geregelt.
- Ein Klick auf eine Sendung, einen Behälter oder ein Fahrzeug zeigt Inhalt, Ziel und Verlauf. Das Verfolgen mit der Kamera nutzt die vorhandene Auswahl von Einwohnern und Autos.

## Welt, Kamera und Referenzbilder

Wie der Planet, die Städte und das Land aussehen, wie gezoomt wird und was in welchem Abstand zu sehen ist, steht in `weltbild.md` und `zoomstufen-und-kamera.md` und ist teils gebaut. Diese Spec regelt nichts davon neu. Sie legt nur fest, an welchem Referenzbild sich jede Station der Kette messen lässt und wie man einer Sendung mit der Kamera folgt.

- **Ein Raum, ein Zoom:** Die ganze Kette spielt auf der Kugel. Die Kamera fährt ohne Schnitt vom Orbit bis auf 15 m an die Straße und gleitet mit WASD um den Planeten (in main).
- **Keine Fototexturen:** Flächen sind einfarbig aus der Palette. Muster wie Pflaster, Plattenfugen und Furchen entstehen per Code in zwei Tönen und nur unter 250 m. Aus den Referenzbildern werden keine Texturen geschnitten; sie sind das Vorbild für Form, Farbe und Dichte, an dem jedes Bild aus dem Spiel gemessen wird.
- **Abnahme am Bild:** Zu jeder Station entsteht ein Bild aus dem Spiel im selben Blick wie ihr Referenzbild und wird daneben gelegt.

Alle Dateien liegen in referenzen/ (JPG) und referenzen/originale/ (PNG), und sind von Keith am 10.12.2026 abgenommen. Die abgenommenen Szenen bleiben in 1K (Keith, 10.12.2026), neue Szenen entstehen in 2K, Blätter mit 1024 px.

| Station | Referenzbild | Zoombereich | Stand |
| --- | --- | --- | --- |
| Einwohner mit Paket, Packstation, Zustellwagen mit offener Hecktür | stadtbild/05-strasse-nah | Straße | passt |
| Postschalter im Kiosk mit Schlange | stadtbild/07-postschalter-kiosk | Straße | passt (Staatspost gelb) |
| Postshop im Laden | stadtbild/08-postshop-laden, innen logistik/06-annahme-innen | Straße | passt |
| Postamt im Altbau am Markt | stadtbild/10-postamt-am-markt | Straße, Stadt | passt |
| Briefkasten und Abholung am Gehweg | stadtbild/09-briefkasten-abholung | Straße | passt |
| Abholung an der Händlerrampe | stadtbild/13-rampe-abholung | Straße | passt (Hochdach-Wagen) |
| Zustellung an der Tür, Paket auf der Schwelle | stadtbild/11-zustellung-tuer-schwelle, Regen stadtbild/12-schwelle-regen | Straße | passt |
| Standort innen als Schnitt | logistik/02-sortierzentrum-innen | Straße, Stadt | passt; die Räume im Schnitt sind zugleich das Vorbild für das freie Bauen |
| Entladen am Tor mit Teleskopband | logistik/07-entladen-teleskopband | Straße | passt; Band eher Rollenband |
| Sortierlinie nah | logistik/08-sortierlinie-nah | Straße | passt |
| Brieflinie | logistik/09-brieflinie | Straße | passt |
| Raumarten im Schnitt | logistik/18-raumarten | Straße | passt |
| Bauteile der Anlagen | logistik/19-huelle-oeffnungen-etagen, logistik/22-behaelter-und-pakete, logistik/23-annahme-bauteile (Blätter); logistik/01-bauteile ist ein Gebäudeschnitt | Straße | passt |
| Packen eines Containers am Tor | logistik/10-container-packen | Straße | passt |
| Zustellhalle bei einer Kleinstadt | logistik/11-zustellhalle-kleinstadt | Stadt | passt |
| Hof und Torreihe im Gewerbegebiet | stadtbild/02-industriegebiet, nah logistik/20-hof-fuhrpark | Stadt | passt |
| Firmenauftritt | logistik/21-firmenauftritt | Straße | passt |
| Hafen mit Kränen, Stellfläche, Bahnumschlag, Zollhof | logistik/03-containerhafen | Stadt | passt als Gesamtbild; Schiffe länger als im Spiel |
| Terminaltor mit Lkw und Ladegerät | logistik/12-terminaltor-ladegeraet | Straße, Stadt | passt |
| Kai-Kran lädt das Schiff, nah | logistik/13-kaikran-schiff-nah | Stadt | passt; Drehkran statt Containerbrücke |
| Entladen im Zielhafen mit Zollhof | logistik/14-zielhafen-zollhof | Stadt | passt; Schiff trägt mehr als 8 Container |
| Grenzübergang und Auslandspostamt | logistik/15-grenzuebergang | Stadt | passt; zwei Gelbtöne |
| Güterbahnhof nah | logistik/16-bahnterminal-nah (Fernblick logistik/05-gueterbahnhof) | Stadt | passt |
| Frachtflughafen nah | logistik/17-luftfracht-nah (Fernblick logistik/04-frachtflughafen) | Stadt | passt |
| Störfälle: Panne, Sturm auf See | logistik/24-panne-umladen, logistik/25-sturm-auf-see | Stadt, Region | passt |
| Fahrzeuge mit Laderaum, begehbare Lieferwagen | fahrzeuge/03-strassenfahrzeuge-laderaum, fahrzeuge/05-lieferwagen-begehbar | Straße | passt |
| Fernverkehr und Umschlaggeräte | fahrzeuge/04-fernverkehr-und-geraete | Straße, Stadt | passt; Schiffe etwas voller |
| Figuren mit Paket und Personal | pops/02-figuren-mit-paket-und-personal, Grundhaltung pops/03-figuren-grundhaltung | Straße | passt (Stil wie stadtbild/05) |
| Schiff auf See, Lkw auf Fernstraße | zoom/02-2km, zoom/03-8km | Region | passt als Landschaft; Lkw kaum erkennbar |
| Standorte, Häfen, Routen als Symbole | zoom/08-symbole-region | Region | passt (kleine halbtransparente blaue Ringe) |
| Seewege, Flüge, Fernstraßen als Linien | zoom/09-linien-kontinent | Kontinent, Orbit | passt (blau, halbtransparent); zoom/01-planet ohne Symbole |
| Baumodus mit Wänden und Raumstilen | oberflaeche/01-baumodus-waende | Straße | passt |
| Baumodus mit Prüfung und Vorlagen | oberflaeche/02-baumodus-pruefung | Straße | passt |
| Einer Sendung folgen | oberflaeche/03-sendung-folgen | Straße | passt |

- **Was man je Abstand von der Kette sieht** (nach den Sichtweiten in `zoomstufen-und-kamera.md`): Pakete in der Hand, auf Bändern und auf der Schwelle bis 250 m; Figuren bis 400 m; Briefkästen und Packstationen bis 600 m; Postautos und Transporter bis 800 m, als Kasten bis 3 km; Lkw, Züge, Schiffe und Flugzeuge bis 3 km, einfach bis 15 km; ab 3 km eigene Fahrzeuge und Standorte als Symbole fester Größe, Seewege und Flüge als feine Linien.
- **Einer Sendung folgen:** Ein Klick auf eine Sendung, ihren Behälter oder ihr Fahrzeug wählt sie aus; „Folgen“ hält die Kamera daran fest. Wechselt die Sendung den Ort (vom Einwohner ins Lager, in den Rollbehälter, in den Lkw, in den Container, aufs Schiff), wechselt die Kamera mit und passt den Abstand an: Straße beim Tragen, Stadt beim Fahren, Region auf See. Das baut auf der vorhandenen Auswahl und Verfolgung von Einwohnern und Autos auf. Die Zeitleiste der Sendung (`parcel.trace`) springt auf Wunsch zu jeder früheren Station.
- **Bild im Bild:** Eine zweite kleine Kamera kann einer Sendung folgen, während der Spieler anderswo baut.

## Verprobung

Ein Paket und ein Brief werden von Tür zu Tür verfolgt. Jede Station ist über die Testschnittstelle nachgewiesen und als Replay gespeichert.

### Hauptlauf

| Nr. | Station | Was bewiesen wird |
| --- | --- | --- |
| 0 | Bauen | Die Staatspost baut Postshop, Standort mit Sortierung, Standort für die Zustellung und Hafenterminal aus Blaupausen über dieselben Kommandos wie der Spieler und zahlt dieselben Kosten. |
| 1 | Anlass | Ein bestimmter Einwohner hat einen Grund und wählt den Dienst nach Preis, Ruf und Weg. |
| 2 | Weg zum Schalter | Tür, Gehweg, Ampel, Öffnungszeit. Vor geschlossenem Kiosk kehrt er um und kommt wieder. |
| 3 | Annahme | Schlange, Bezahlung, handschriftliches Etikett. Volles Lager lehnt ab. Der Brief geht in den Briefkasten mit Leerungszeit. |
| 4 | Abholtour | Postauto mit echtem Laderaum, Fahrer mit Schicht, Parken, Tragen. Was nicht passt, bleibt. Stau verspätet die Tour. |
| 5 | Abgangssortierung | Andocken, Teleskopband, Scanner scheitert am Handetikett, Nachkontrolle, Rutsche je Ziel. Unbesetzte Stelle staut. Verpasster Schluss kostet einen Tag. |
| 6 | Linie | Fahrt zum Standort der Hafenstadt, zweite Sortierung, Packen des Containers je Zielstaat. |
| 7 | Hafen | Zugmaschine mit Container zum Terminal, Stellfläche, Kran lädt aufs Schiff. Volles Schiff lässt den Container stehen. |
| 8 | Seeweg | Schiff auf dem Seeweg, Seegang, eine Sturmzelle verzögert die Ankunft. |
| 9 | Zielhafen | Entladen, Zoll einmal mit Wartezeit und Gebühr, Lkw zum Standort, Entladen am Tor. |
| 10 | Zielstaat | Sortierung, Linie zum Standort bei der Kleinstadt, Tourfolge, Beladen am Morgen. |
| 11 | Zustellung | Übergabe an der Tür, Ablegen vor der Tür, Brief im Hausbriefkasten, Treue ändert sich. |

### Varianten

1. Lkw über den Grenzübergang mit Zoll am Übergang.
2. Bahn mit Container auf der Stammstrecke.
3. Flugzeug als Express.
4. Inselstaat: nur Schiff und Flug werden angeboten.
5. Online-Händler an Endkunde: gedrucktes Etikett, Abholung an der Rampe.
6. Firma an Firma und Retoure zurück.
7. Der Spieler fährt die Containerfahrt zum Hafen als Auftrag der Staatspost.
8. Der Spieler nimmt ein Paket an und übergibt es am Auslandspostamt an die Staatspost.
9. Briefe über ein eigenes Briefzentrum.
10. Postshop im gemieteten leeren Laden und Postshop auf gekauftem Grundstück.

### Störfälle

1. Fehlsortierung in die falsche Stadt mit Rückweg.
2. Beschädigtes Etikett.
3. Panne des Linien-Lkw mit Umladen.
4. Fehlender Arbeiter in der Nachtschicht.
5. Überfüllter Kiosk und voller Briefkasten.
6. Diebstahl vor der Tür.
7. Zielstaat ohne Staatspost: Ablehnung „kein Zustellweg“.
8. Pleite der Staatspost mitten im Lauf: Keine Sendung bleibt liegen, ohne dass ein Event sagt, was mit ihr geschieht.

### Nachweis

- `parcel.trace` zeigt für das verfolgte Paket und den Brief jede Station mit Zeit, Ort, Träger und Ursache.
- Lasttest mit 10.000 Sendungen je Tag über zwei Staaten und 30 Spieltage: Tickdauer und Speicher über `perf.stats`, vorher und nachher.
- Selbstprüfungen ohne Fund: jede Sendung an genau einem Ort, keine aus dem Nichts, Geldmenge erhalten.
- Das Replay läuft zweimal mit gleicher Prüfsumme.
- Eine Bilderfolge von rund 25 Aufnahmen zeigt das Paket an jeder Station, am Mittag aufgenommen.
- Messreihe der Laufzeiten der Staatspost: Stadt, Inland, Ausland je Weg.

## Bauabschnitte

| Abschnitt | Inhalt | Bereich | Abnahme |
| --- | --- | --- | --- |
| S1 | Sendung, Anlass, Dienstwahl, Annahme am Schalter und Briefkasten, `parcel.trace` | Simulation | Hauptlauf 1 bis 3 |
| S2 | Standorte, Rollen, Mieten von Schalter und Laden, Personal als Einwohner | Simulation | Variante 10 |
| S3 | Touren mit Laderaum, Fahrer, Tragen, Zustellung, Ablegen, Diebstahl | Simulation, Fahrzeuge | Hauptlauf 4 und 11 in einer Stadt |
| S4 | Sortierung als Abschnitte mit Warteschlangen, Sortierplan, Behälter, Brieflinie | Sortierzentren | Hauptlauf 5 |
| S5 | Leitwege, Linien mit Fahrplan, zweite Stadt, Standort bei der Kleinstadt | Simulation | Hauptlauf 6 und 10 im Inland |
| S6 | Container, Terminal, öffentliche Reederei, Zoll angeschlossen | Simulation | Hauptlauf 7 bis 9 |
| S7 | Straße, Bahn, Flug ins Ausland, Auslandspostamt, Übergaben, Aufträge | Simulation | Varianten 1 bis 4, 7, 8 |
| S8 | Staatspost als KI-Firma mit Startnetz aus Blaupausen, Staatshilfe, Liquidation | KI, Weltgenerierung | Störfall 8, Messreihe |
| B1 | Freies Bauen: Wände, Räume, Etagen, Öffnungen, Prüfung, Blaupausen mit Hülle | Editor | Station 0 per Kommandos |
| B2 | Baumodus im Client: Wand ziehen, Raumstile, Kostenanzeige | Oberfläche | Bildvergleich mit dem Vorbild |
| D1 | Darstellung je Station: Figuren mit Paket, Schalter, Tragen, Schnittansicht, Hafen, Schwelle | Client, procgen, Animation | Bilderfolge |
| M1 | Modelle und Bauteile: Liste unten | Tripo, procgen | Kontaktblatt |
| R1 | Referenzbilder je Station (Firefly) | Referenzen | von Keith abgenommen |

Reihenfolge: S1, S2 und B1 zuerst und gleichzeitig; danach S3 und S4; dann S5, S6, S7; S8 zuletzt. D1, M1 und R1 laufen daneben.

### Parallelplan

Keith, 10.12.2026: Die Arbeit ist so geschnitten, dass viele Threads gleichzeitig bauen können. Der Plan verfeinert die Reihenfolge oben. Umgesetzt wird von Opus-Modellen.

**Regeln**

1. **Erst der Vertrag, dann alle zugleich.** Ein einziger kurzer Thread (Spur 0) legt alles an, was sonst jede Spur anfassen müsste, und bringt es nach main. Danach starten alle Spuren gleichzeitig.
2. **Jede Spur hat eigene Dateien.** Keine Spur ändert eine Datei einer anderen Spur. Braucht sie dort etwas, bittet sie den Besitzer über den Koordinator.
3. **Jede Spur hat einen eigenen Worktree und Branch.** Ein gemeinsamer Worktree oder Branch für mehrere Threads lohnt nicht: Das Merge-Tor lässt ohnehin nur einen Merge zur Zeit zu, und getrennte Bäume vermeiden veraltete Builds. Ausnahme: Zwei Threads derselben Spur dürfen nacheinander denselben Branch benutzen.
4. **Klein und oft mergen.** Jede Spur bringt mindestens einmal am Tag einen grünen Stand nach main, auch wenn die Funktion noch hinter ihrer Schnittstelle leer ist.
5. **Gegen Schnittstellen bauen, nicht auf Nachbarn warten.** Jede Spur testet mit einer Testwelt aus `content/setups/`, die ihr fertige Eingaben liefert: Die Sortierung bekommt Sendungen aus einem Spielstand, nicht aus der Annahme.
6. **Der Golden-Wert der Simulation** wird nach jedem Merge neu berechnet (Skill `zusammenfuehren`), nie von einer Seite übernommen.

**Spur 0: Vertrag (ein Thread, zuerst, kurz)**

| Was | Wo |
| --- | --- |
| IDs und Datentypen: Sendung, Standort, Behälter, Tour, Linie, Fahrt, Auftrag | `crates/protocol/src/ids.rs`, neues Modul `chain.rs` |
| alle Kommandos, Events, Ablehnungen und Abfragen dieser Spec als Namen mit Feldern, noch ohne Wirkung | `command.rs`, `event.rs`, `reject.rs`, `catalog.rs`, `docs/katalog.md` |
| Modulgerüst `crates/sim/src/chain/` mit einer Datei je Spur und den Schnittstellen zwischen ihnen | `mod.rs`, eine leere Datei je Spur |
| ein einziger Einhängepunkt in Tick, Kommandos und Abfragen, der an die Module verteilt | `game.rs`, `query.rs`, `crates/headless/src/game.rs` |
| leere Datendateien mit Schema und Prüfung | `content/`, `balance/` nach Abschnitt „Daten“ |
| eine Sprachdatei je Spur | `locales/de/chain_<spur>.ftl`, `locales/en/chain_<spur>.ftl` |
| Gerüst der neuen Engine-Crates mit öffentlicher Schnittstelle | `engine/buildkit`, `engine/flow`, `engine/timetable` |
| Testwelten: eine Stadt, zwei Städte, zwei Staaten mit Hafen | `content/setups/chain_*.ron` |

Nach Spur 0 fasst keine Spur `game.rs`, `query.rs`, `command.rs`, `event.rs` oder `catalog.rs` mehr an, außer um einen Rumpf in der eigenen Datei zu füllen. Fehlt ein Name, ergänzt ihn der Thread der Spur 0.

**Spuren, alle gleichzeitig nach Spur 0**

| Spur | Inhalt | Eigene Dateien | Testet mit | Abschnitt |
| --- | --- | --- | --- | --- |
| A Sendung und Anlass | Sendung, Anlass, Beziehungen, Dienstwahl, `parcel.trace`, Selbstprüfungen | `sim/chain/parcel.rs`, `demand.rs`, `balance/demand.ron` | Stadt mit 300 Einwohnern | S1 |
| B Annahme und Standorte | Standort, Rollen, Mieten, Schalter, Lager, Briefkasten, Packstation, Stellen | `sim/chain/site.rs`, `counter.rs`, `staff.rs` | vorgegebene Sendungen | S1, S2 |
| C Touren und Zustellung | Stoppliste, Laderaum, Fahrer, Tragen, Tür, Schwelle, Diebstahl, Treue | `sim/chain/tour.rs`, `delivery.rs`, `balance/delivery.ron` | Spielstand mit gefülltem Standort | S3 |
| D Bandrechnung | Abschnitte mit Warteschlangen, Durchsatz, Personalanteil, spielfrei | `engine/flow` | eigene Tests | S4 |
| E Sortierung und Behälter | Sortierplan, Scannerfehler, Nachkontrolle, Rutschen, Behälter, Brieflinie; nutzt D | `sim/chain/sorting.rs`, `units.rs`, `content/units/` | Spielstand mit 500 Sendungen am Tor | S4 |
| F Fahrpläne und Leitwege | Fahrplan, Leitwegtabelle, früheste Ankunft, spielfrei | `engine/timetable` | eigene Tests | S5 |
| G Linien und Netz | Strecken, Schluss, Linien-Lkw, Netz der Firma; nutzt F | `sim/chain/line.rs`, `network.rs` | zwei Städte | S5 |
| H Fernverkehr und Zoll | Container, Terminal, Reederei, Bahn, Flug, Zoll anschließen, Auslandspostamt | `sim/chain/terminal.rs`, `voyage.rs`, `border.rs`, `balance/shipping.ron` | zwei Staaten mit Hafen | S6, S7 |
| I Zusammenarbeit | Aufträge, Übergaben, Abkommen, Haftung | `sim/chain/contract.rs`, `handover.rs` | zwei Firmen in einer Stadt | S7 |
| J Freies Bauen, Logik | Wände, Räume, Etagen, Öffnungen, Raumerkennung, Prüfung, spielfrei | `engine/buildkit`, `content/rooms/`, `content/walls/` | eigene Tests | B1 |
| K Bauen im Spiel | `build.*`-Kommandos, Kosten, Rollen aus Inhalt, Blaupausen mit Hülle; nutzt J | `sim/chain/build.rs`, `content/blueprints/` | leeres Grundstück | B1 |
| L Baumodus im Client | Wand ziehen, Raumstile, Etagen, Kostenanzeige, Prüfmarken | `crates/client/src/build/` | Kommandos aus Spur 0 | B2 |
| M Hülle und Bauteile per Code | Gebäudehülle aus Wandzügen, Schalter, Regale, Briefkasten, Rollbehälter, Briefkiste, Brieflinie, offener Container | `crates/procgen/src/site/`, Galerie | Kontaktblatt | M1 |
| N Darstellung der Kette | Paket in der Hand, Schlange, Tragen, Schwelle, Schnittansicht, Hafen, Folgen einer Sendung | `crates/client/src/world/chain/` | Abfragen aus Spur 0 mit Testdaten | D1 |
| O Staatspost | KI-Profil, Startnetz aus Blaupausen in der Weltgenerierung, Fahrplan, Staatshilfe, Liquidation | `sim/chain/state_post.rs`, `crates/bots`, `balance/state_post.ron` | ein Staat | S8 |
| P Stadtflächen | mietbare Läden mit Kennzeichen leer oder vermietet, Standplätze für Briefkästen, Grundstück fürs Postamt, Terminalflächen am Hafen | Stadtgenerierung (Thread Städte und Landschaft) | `city.plots` | |
| Q Tripo-Modelle | Liste aus „Neue Modelle“, Kosten an Keith | Assetliste-Thread | Kontaktblatt | M1 |
| R Referenzbilder | die fehlenden Bilder aus „Welt, Kamera und Referenzbilder“ | referenzen/ | Abnahme durch Keith | R1 |
| S Verprobung | Szenario-Skripte je Station, Variante und Störfall, Replays, Lasttest, Bilderfolge; meldet Lücken an die Spuren | `scripts/chain/`, `crates/sim/tests/chain_*.rs`, `docs/berichte/` | alle Testwelten | Verprobung |

**Spuren der Welt, laufen schon**

Stadt und Weltdarstellung gehören zum Masterplan (Keith, 10.12.2026), damit am Ende alles zusammenpasst. Ihr Inhalt steht in den eigenen Specs und wird hier nicht wiederholt. Diese Spuren laufen bereits als Threads und brauchen Spur 0 nicht.

| Spur | Thread | Inhalt | Eigene Dateien | Führende Spec und Abnahme | Liefert an |
| --- | --- | --- | --- | --- | --- |
| W1 Stadt | Städte und Landschaft wie die Referenzbilder darstellen | Stadtgenerierung, Bäume, Pflaster, Mustertextur; enthält Spur P | Stadtanlage: `engine/townkit/src/town`, Städte in `crates/sim/src/world.rs`. Stadtbild im Client unter `crates/client/src/world`: streets.rs, furniture.rs, plots.rs, code_models.rs, Stadtteil von mod.rs, Abschnitt furniture in `world-style.ron`. Bausteine in `engine/meshkit/src`: roads.rs, paving.rs, town.rs, linear.rs, pattern.rs (Mustertextur, dazu die Musterstellen in mesh.rs und glb.rs), nature.rs. Geteilt: `assets/pipeline/procgen.ron` (Schlüssel road., paving., street., tree., pattern.) und die Palette mit W4 (die Palette führt W4). street.rs in `crates/procgen/src` gehört W4; W1 ruft dort nur post_lantern, bicycle, bike_rack, cafe_table, cafe_chair, a_board, pot_plant und parcel_locker auf, Namen und Signaturen bleiben, Änderungen meldet W4 vorher bei W1. Nicht W1: Häuser (W2), Verkehr in `engine/townkit`, Kugelansicht und Kamera (W3), Gelände und Planetenkacheln | `stadtgenerierung.md`, `weltbild.md` (Stadt); Abnahme am Stadtbild der Referenzen | B und O (Läden, Standplätze, Grundstücke), N |
| W2 Häuser | Häuser per Code nach Tripo-Vorlagen nachbauen | Hausbibliothek; danach die Hülle aus Wandzügen für Spur M | Hausbibliothek in `crates/procgen`, `assets/pipeline/houses`, die house-Werte in `procgen.ron`, Unterbefehle houses und props von `pp-procgen`, Markisen, Ladenschilder, Balkongitter, Auslagen; nicht `engine/meshkit`, Palette oder `world-style.ron`. Nach der Abnahme ziehen Fassade, Dach, Fenster und Geländer nach `engine/meshkit` um | `weltbild.md` (Gebäude); Abnahme: Straßenbild stadtbild/05 mit Spielmodellen nachgestellt und von Keith bestätigt | M, L, N |
| W3 Zoom und Kamera | Nahtlosen Zoom und Planetenkamera festlegen | Licht, Zoombänder, Sichtweiten, Kamera, Verfolgen | `engine/orbitcam`, `engine/viewrange`, in `crates/client/src/world` die Dateien camera.rs, globe_view.rs, sky.rs, clouds.rs und map_marks.rs, von `crates/client/world-style.ron` nur die Abschnitte camera, globe.bands, globe.sky, globe.marks, view_ranges, view_models, clouds und die Lichtwerte; die Datei teilen sich alle Welt-Spuren. Nicht W3: planet_tiles.rs, terrain.rs, sea.rs, minimap.rs | `zoomstufen-und-kamera.md`; Abnahme: Kamerafahrt von der Straße bis zum Orbit ohne sichtbare Sprünge der Detailstufen, Bildrate je Zoomband, Schluss-Kamerafahrt der Kette | N (Folgen einer Sendung, Bild im Bild) |
| W4 Modelle | Tripo-Assetliste erstellen und Modelle ausmisten | Fahrzeuge, Figuren, Möbel; enthält Spur Q und den Firmenauftritt der Modelle | `tools/asset-pipeline`, `assets/pipeline/models`, die Dateien tripo, palette, style, doors, animation und kit unter `assets/pipeline`, `assets/models` (veh, chr, prop, bld ohne Hausbibliothek), `assets/anim`, in `crates/procgen/src` die Dateien street.rs (Straßenmöbel), post.rs (Schalter, Regal, Briefkästen, Brieftablett) und cargo.rs (offener Container) mit ihren Abschnitten in `procgen.ron`; nicht `engine/meshkit`, nicht die Welt im Client | `art-style-und-modell-pipeline.md`; Abnahme je Kontaktblatt durch Keith | C, H, N |
| W5 Land und Natur | Ländliche Räume und Natur gestalten | Bildvorlagen und Gestaltungsregeln für Felder, Wälder, Flüsse, Küsten, Gebirge, Wildnis und Dörfer; kein Code | keine Dateien im Code; eigen sind die Referenzen landschaft/01 bis 18 und zoom/04 bis 07 und der Abschnitt „Landschaft und Natur“ im Styleguide. Naturbausteine im Code gehören W1. Soll W5 später Dörfer oder Landstraßen bauen, braucht das eine eigene Zuteilung | `weltbild.md` (Land und Natur); Abnahme an den Regionsansichten zoom/04 bis zoom/07 | G und H (Strecken über Land), später Dörfer |

Regeln zwischen Welt und Kette: Die Kette liest die Stadt nur über Abfragen (`city.plots`, `city.streets`) und baut nichts in den Dateien der Welt-Spuren. Neue Bilder der Kette fügt N als eigene Objektklassen in die Sichtweiten-Tabelle von W3 ein, über den Besitzer. Gemeinsame Schlussabnahme: der Hauptlauf der Verprobung als Kamerafahrt, vom Einwohner mit Paket auf der Straße über Hafen und Schiff bis zur Haustür im anderen Staat, in jeder Zoomstufe im Stil der Referenzbilder.

Die Palette (`assets/pipeline/palette.json`) gehört W4. Wer eine neue Farbe braucht, meldet sie dort an; die Farben 30 bis 33 des Stadtbild-Threads bleiben. Schalter, Regal, Briefkästen, Brieftablett und der offene Container aus Spur M entstehen bei W4 in post.rs und cargo.rs; Spur M baut nur, was dort fehlt (Rollbehälter, Briefkiste, Brieflinie, Fahne), in `crates/procgen/src/site/`.

**Firmenauftritt je Spur:** M gibt Hülle (Wand- und Dachflächen einzeln einfärbbar), Schildern, Markisen, Briefkästen und Behältern ein Farbmaterial für die Firmenfarbe und Flächen für Logo-Aufkleber und baut die Fahne an der Einfahrt als Bauteil. N färbt Standorte, Fahrzeuge und Kleidung je Firma um und setzt die Aufkleber. Q und die Figuren-Nachbearbeitung im Asset-Thread liefern Fahrzeuge und Boten mit eigenem Farbmaterial für Kleidung und Lack und mit Aufkleberflächen.

**Abhängigkeiten, die bleiben**

- E braucht die Schnittstelle von D, G die von F, K die von J. Die Schnittstellen stehen nach Spur 0 fest; die Spuren bauen zugleich und stecken am Ende zusammen.
- O setzt Startnetze erst, wenn K Blaupausen einfügen kann. Bis dahin baut O Fahrplan und Profil gegen ein von Hand gesetztes Netz.
- S läuft von Anfang an mit und schaltet Stationen frei, sobald die Spuren sie liefern. Die volle Kette von Tür zu Tür ist das letzte Stück.
- M teilt sich: Die Bauteile (Schalter, Regale, Briefkasten, Rollbehälter, Briefkiste, Brieflinie, offener Container) starten sofort. Die Hülle aus Wandzügen baut der Häuser-Thread, sobald Keith die Häuser abgenommen hat, zusammen mit dem Umzug des Baukastens nach `engine/meshkit` (Aufwand 2 bis 3 Arbeitstage). Es fehlen dort noch: ein Einstieg für Wandzüge auf dem 1-m-Raster mit Höhe und Geschossen, Ecken mit Gehrung oder Pfeiler und Abschlüsse an offenen Enden, ein Flachdach mit Attika über beliebigen Vielecken, Achsenteilung und Ladenfront je Wandstück. Bis dahin zeigen L und N die Hülle als einfache Wandkörper in Zielgröße.

Gleichzeitig arbeiten damit nach Spur 0 bis zu 19 Threads, davon 15 am Code.

### Abnahmekriterien je Spur

Zu jeder Spur gibt es eine Datei mit prüfbaren Abnahmekriterien unter `docs/specs/sendungskette-abnahme/` (`spur-0.md`, `spur-a.md` bis `spur-s.md`, zusammen 1.639 Kriterien; Übersicht in der Datei README.md dort). Jedes Kriterium nennt Ausgangslage, Handlung, erwartetes Ergebnis, Prüfweg und Teststufe. Wer eine Spur baut, liest diese Spec und die Datei seiner Spur; eine Spur ist abgenommen, wenn alle ihre Kriterien nachgewiesen sind.

Werte und Namen, die dort als VORSCHLAG markiert sind, sind nicht entschieden. Die offenen Fragen aller Spuren stehen mit Empfehlung in `docs/specs/sendungskette-abnahme/rueckfragen.md` und liegen Keith seit dem 10.12.2026 vor; was er entscheidet, wird hier und in der Datei der Spur nachgezogen.

### Neue Modelle und Bauteile

| Per | Was |
| --- | --- |
| Tripo (Freigabe mit Kosten durch Keith) | Kofferauflieger, Containerauflieger, Containerschiff und Feeder, Kai-Containerkran, Portalkran, Ladegerät für Container, Güterwagen für Container, Frachtflugzeug, Handwagen, Hubwagen |
| Code | Schalter, Regale, Briefkasten, Hausbriefkasten, Packstationsmodul, Rollbehälter, Briefkiste, Brieflinie, Container mit offener Tür, Wände, Tore, Rampen, Zaun, Schranke, Stellflächen |

Was davon schon in der Tripo-Assetliste steht, klärt der Thread der Assetliste; doppelt wird nichts erzeugt.

### Referenzbilder

Je ein Bild im Stil des Styleguides: Postschalter im Kiosk mit Schlange; Postshop im Laden; Briefkasten und Abholung am Gehweg; Entladen am Tor mit Teleskopband; Packen eines Containers am Tor; Terminaltor mit Lkw und Ladegerät; Kai-Kran lädt das Schiff, nah; Entladen im Zielhafen mit Zollhof; kleiner Standort bei einer Kleinstadt am Morgen; Zustellung an der Tür mit Paket auf der Schwelle; Baumodus mit gezogenen Wänden und Raumstilen. Vorhandene Vorbilder: logistik/01 bis 05 und stadtbild/05.

Keith, 10.12.2026: Für alles, was dargestellt wird, entsteht ein Referenzbild, nicht nur je Station. Die Bestandsaufnahme steht in `docs/specs/sendungskette-abnahme/spur-r.md`: 53 sichtbare Dinge der Spec mit dem vorhandenen Bild und einem Urteil, ob es das Ding wirklich zeigt, dazu die Liste der 35 neuen Motive mit Dateiname, Kamera, Stilreferenz und Merkmalliste (die elf Motive oben und 24 weitere: Blätter für Bauteile, Behälter, Fahrzeuge, Figuren und Firmenauftritt, Nahszenen, Störfälle, ferne Zoomstufen, Oberfläche). Die Dateinamen dort gelten für alle Spuren. Alle 35 Motive sind am 10.12.2026 erzeugt und in referenzen/ abgelegt; die Tabelle unter „Welt, Kamera und Referenzbilder“ ist berichtigt. Die Prompts stehen in referenzen/prompts-sendungskette.md.

## Engine oder Spiel

Entschieden von Keith am 10.12.2026:

| Teil | Wohin |
| --- | --- |
| Freies Bauen (Wände, Räume, Etagen, Öffnungen, Raumerkennung) | Engine, neuer Crate `engine/buildkit` neben `engine/grid` und `engine/blueprint`; kennt keine Post |
| Bänder als Abschnitte mit Warteschlangen | Engine, neuer Crate `engine/flow` |
| Fahrpläne und Leitwegtabellen | Engine, neuer Crate `engine/timetable` |
| Sendung, Anlass, Dienst, Zoll, Staatspost, Aufträge | Spiel, `crates/sim` |

Die drei Crates legt Spur 0 an.

## Entscheidungen vom 10.12.2026

| Frage | Entscheidung von Keith |
| --- | --- |
| Wo gibt ein Einwohner ab? | Schalter im Kiosk oder Laden mieten, leeren Laden mieten oder Grundstück kaufen und bauen; Briefkästen an der Straße |
| Welche Gebäudetypen gibt es? | keine festen; frei bauen wie in Software Inc., die Rolle folgt aus dem Inhalt |
| Wie baut die Staatspost? | wie jede Firma, mit denselben Bausteinen und Kosten; sie startet mit einem fertigen Netz und Startkapital |
| Wer arbeitet dort? | echte Einwohner |
| Warum ist die Staatspost langsam? | dünner Fahrplan, keine Strafzahl |
| Wem gehören die Schiffe? | vorerst einer öffentlichen Reederei mit Fahrplan |
| Wie geht es ins Ausland? | Straße, Schiene, Schiff oder Flugzeug; Inselstaaten nur Schiff oder Flugzeug |
| Wie werden Briefe zugestellt? | zusammen mit Paketen; Briefe dürfen in einem eigenen Standort bearbeitet werden |
| Niemand zu Hause? | Paket vor die Tür, für alle Firmen; kein zweiter Versuch; Wertsendungen gehen zum Schalter |
| Firmen und Online-Händler? | Abholung an der Rampe, kleine Läden bringen selbst; Retouren laufen zurück |
| Rolle des Spielers? | Die Staatspost kann jede Strecke als Auftrag vergeben, der Spieler kann Sendungen an sie übergeben |
| Wände | rasten auf 1 m und 0, 45, 90 Grad |
| Höhe einer Etage | Standard 3 m, je Etage wählbar bis 12 m |
| Gemietete Läden | nur Erdgeschoss, Größe des Ladens, automatisch ausstattbar |
| Vorlagen | mitgelieferte Gebäude und eigene, auch für Filialen |
| Kontakte der Einwohner | drei bis sechs je Einwohner |
| Leere Behälter | plant der Disponent in die Rückfahrten ein |
| Dörfer | Annahme und Zustellung erst mit dem Bauabschnitt Wirtschaft |
| Engine | freies Bauen, Bandrechnung, Fahrpläne und Leitwege als Engine-Crates |

## Entscheidungen zu den Abnahmekriterien (10.12.2026)

Aus den Abnahmekriterien der Spuren (`docs/specs/sendungskette-abnahme/`) sind 126 Rückfragen entstanden. Keith hat am 10.12.2026 alle wie empfohlen entschieden. Der volle Wortlaut steht nummeriert in `docs/specs/sendungskette-abnahme/rueckfragen.md`; wo ein Abschnitt dieser Spec noch anders klingt, gilt die Entscheidung dort. Die Nummern in Klammern verweisen darauf. Die wichtigsten:

**Sendung und Annahme**

- Sieben Anlässe: Bestellung, Retoure, Geschenk, privater Brief, Rechnung, Bescheid, Nachschub; „Vertrag“ entfällt. Zuerst gebaut werden Geschenk, privater Brief, Bestellung beim Laden, Retoure und Behördenpost, Nachschub kommt mit der Wirtschaft (1, 2).
- Bei einer Bestellung wählt der Händler den Dienst nach Preis und Ruf; das Porto der Retoure zahlt der Händler (3, 7). Niemand rutscht durch Porto ins Minus; ein Anlass ohne Zustellweg verfällt und wird als Marktlücke gezählt (6, 8).
- Neues Event `parcel.lost`; ein gestohlenes Paket endet als verloren mit Ort „beim Dieb“. Zugestellte Sendungen bleiben 30 Spieltage abfragbar (9, 10).
- Briefkästen und Packstationen stehen auf festen Standplätzen im Straßenraum (rund einer je 400 Einwohner), gemietet über `site.rent` mit Pacht an die Stadt (12). Ein Schalter je Kiosk, wer zuerst mietet, hat ihn (14). Öffnungszeiten über `site.set_hours` (13).
- Wertsendungen nur am besetzten Schalter; Lagerfrist bei Abholung 7 Spieltage, dann zurück an den Absender (19, 20). Personal stellt man je Standort als Zahl ein, die Simulation wählt die Einwohner (22).
- Läden: „vermietet“ heißt mit Betreiber (Schalter mietbar), „leer“ ohne Betreiber (ganzer Laden mietbar); rund 8 Prozent stehen leer, mindestens einer je Stadt (24, 25). Die Stadtgenerierung legt kaufbare Baulücken an belebten Straßen an (27). Je Hafen zwei Terminalflächen von mindestens 120 × 80 m (26).

**Touren und Zustellung**

- Touren zählen voll in Straßenzeit, Bezirke werden entsprechend klein; Spur C misst die Stopps je Schicht und legt Keith die Zahl vor, bevor der Faktor endgültig steht (29).
- Es stehlen nie: Bewohner desselben Hauses, Absender, Empfänger, der Fahrer der Tour (31). Im Mehrfamilienhaus ist die Schwelle die Haustür des Gebäudes (32).
- „Kein zweiter Versuch“ gilt nur für Wohnungen; Betriebe und Packstationen werden täglich neu eingeplant, nach 5 Tagen geht die Sendung zurück (33). Die Laufzeit endet beim Ablegen, „zugestellt“ und Treue folgen beim Hineinnehmen (34).
- Der Zustellwagen parkt wie alle Autos, ohne Sonderrecht (35).

**Sortierung und Behälter**

- Behälter kommen mit dem Gebauten: Jeder Rollbehälterplatz und Containerstellplatz bringt beim Bau einen Behälter mit, der im Baupreis steckt (40).
- Standorte rechnen immer dieselbe Rechnung je Stück, ob jemand hinsieht oder nicht (43). Jedes Stück zählt auf dem Band 1 (44).
- Fehlsortierung entsteht vorerst nur aus Überlast einer Weiche (39). Die Nachkontrolle klebt ein neues gedrucktes Etikett (37). Briefe können am Briefsortierer scheitern und gehen dann an einen Handsortierplatz (41).

**Linien, Leitwege, Fernverkehr**

- Jede Firma stellt je Verbindung oder Staatenpaar ein, ob der schnellste oder der billigste Weg gilt; die KI der Staatspost stellt „billigster“ ein. Einen Sonderweg für die Staatspost gibt es nicht (53).
- Express wird bei knappem Platz zuerst verladen und darf teurere Verkehrsmittel nutzen; einen späteren Schluss bekommt er nicht (48).
- Linien fahren immer nach Fahrplan, auch leer; eine Strecke ist ein Umlauf hin und zurück mit einem Fahrzeug (50, 51). Der Schluss ist je Abfahrt einstellbar (45).
- Container sind überall 20 Fuß lang: Schiff mit 16 Plätzen, Auflieger und Güterwagen mit zwei Plätzen (62). Ladegerät ist der Reachstacker (63).
- Stellplätze werden je Abfahrt gebucht und bei Buchung bezahlt; leere Container zahlen den vollen Stellplatz (58, 60). Vorerst nur Stellplätze im öffentlichen Zug und die öffentliche Zollstelle (59, 61).
- Schmuggelfunde gibt es im normalen Spiel erst mit dem Bauabschnitt Schmuggel; bis dahin kostet die Prüfung nur Zeit (57).

**Zusammenarbeit und Staatspost**

- Ohne Abkommen zählt nur die Staatspost als fremder Zustellweg, und der Spieler schaltet das je Zielgebiet ein (73).
- Aufträge: drei Strafen (Nichtantritt oder Verspätung, je verlorene, je beschädigte Sendung), Laufzeit in Tagen, Obergrenze offener Aufträge wächst mit dem Vertrauen (Start: zwei), Weitervergabe erlaubt (65, 66, 68, 72). Vertrauen entsteht nur aus Aufträgen der Staatspost (69).
- Öffentlich ist, was man in der Welt sieht; Fahrpläne, Lager, Personal, Sortierplan und Vertragsbeträge sind privat (74).
- Pleite gilt für alle Firmen gleich: Konto 7 Tage in Folge negativ (77). Danach Abwicklung: keine Annahme mehr, die Staatspost stellt noch 3 Tage zu, der Rest geht an die Absender zurück, erstattet wird aus der Staatskasse (78). Versteigerung über 3 Spieltage, ein Los je Standort, Fahrzeug und Mietvertrag (79).
- Staatshilfe: fester Betrag aus der Staatskasse, höchstens zweimal im Abstand von mindestens 30 Tagen, je Hilfe eine Preisstufe tiefer (76). Die Staatspost schreibt immer einen festen Anteil ihrer Strecken aus, mindestens eine in jeder Stadt mit dem Sitz einer anderen Firma (80).

**Freies Bauen**

- Gebaut wird in einer Bausitzung mit Entwurf: Kosten erst beim Bestätigen (`build.confirm`), Abbrechen verwirft alles (82). Wände kosten nach echter Länge und Höhe (84). Planierkosten einmal je Grundstück (87).
- Räume messen bis zur Wandachse; obere Etagen nur innerhalb des Umrisses darunter; Öffnungen vorerst nur in geraden Wänden (92, 93, 94).
- Passt eine Vorlage nicht ganz, zeigt der Editor die Konflikte und baut auf Knopfdruck den passenden Teil der Anlagen; bliebe ein Raum offen, wird abgelehnt (89). Eigene Vorlagen liegen im Spielstand und als Datei für jede Partie (90).
- Der Baumodus bringt Werkzeuge für Türen, Tore und Höfe mit, zieht Wände Klick für Klick oder als Rechteck, und die Zeit läuft weiter (97, 98, 101).

**Darstellung, Leistung, Referenzbilder**

- Schnittansicht von selbst unter 250 m über einem eigenen Standort; fremde Dächer bleiben zu (102). Folgen einer Sendung mit 80 m beim Tragen, 600 m beim Fahren, 8 km auf See (103). Ein Bild im Bild zugleich (108).
- Firmenfarbe am Gebäude über drei Schalter Farbband, Wand, Dach (111). Fahne: Mast 7 m, Tuch 2,4 × 1,5 m (112). Container in gemischten Palettentönen mit Farbband und Logo (105).
- Grenzwerte im Lasttest mit 10.000 Sendungen je Tag: Tickdauer im 99. Perzentil höchstens 10 Prozent des Budgets von 27,8 ms, längster Tick höchstens das Budget, Speicher höchstens 300 MB mehr; je Spur höchstens 5 Prozent mehr mittlere Tickdauer (118).
- 35 neue Referenzbilder; Logos als Zeichen ohne Buchstaben; in den Bildern Staatspost Senfgelb und Spieler Koralle (119, 120, 121).

## Bereinigt am 10.12.2026

Keith hat die Streichliste am 10.12.2026 freigegeben. Entfernt oder ersetzt wurden:

| Wo | Was entfernt oder ersetzt wurde |
| --- | --- |
| Design-Dokument, „Baubare Gebäude“ | feste Gebäudetypen Filiale, Zustellstützpunkt, Sortierhalle in Rasterlänge, Hochregallager, Bürotrakt; jetzt freies Bauen mit Räumen und Anlagen |
| Design-Dokument, „Leistungen des Spielers“ | zweiter Zustellversuch; jetzt Paket vor die Tür |
| Design-Dokument, „Abholpunkte“ | drei feste Arten; jetzt drei Wege zur Annahmestelle |
| Design-Dokument, Sätze zur Staatspost | Staatspost als Sonderfall, der „langsam und teuer übernimmt“; jetzt Firma mit dünnem Fahrplan |
| Weltbild, „Logistikanlagen“ und Abnahme Punkt 5 | Sortierhalle, Zustellstützpunkt und Filiale als eigene Typen; „genau ein Sortierzentrum je Stadt“ als Weltregel |
| System-Specs Abschnitt 7, Raster-Editor „Einsatzorte“ | Raster-Editor als einziger Weg zu bauen; Filiale als eigener Einsatzort |
| Staatenkonzept | bleibt als Verlauf stehen und trägt oben einen Hinweis zum Auslandspostamt |
