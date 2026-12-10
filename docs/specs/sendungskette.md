# Sendungskette: vom Absender bis zur Haustür

Stand 10.12.2026, von Keith am 10.12.2026 entschieden. Diese Spec ist die eine Stelle, die beschreibt, wie eine Sendung entsteht, angenommen, sortiert, befördert, verzollt und zugestellt wird, wer das tut und woran man es im Spiel sieht. Sie gilt für die Staatspost, für den Spieler und für jede KI-Firma gleich.

Wo diese Spec einer älteren Stelle widerspricht, gilt diese Spec. Was dadurch überholt ist, steht am Ende unter „Überholt durch diese Spec“ und wird erst nach Keiths Freigabe entfernt.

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
- **Kennfarbe:** Fahrzeuge, Briefkästen, Markisen und Schilder tragen die Kennfarbe des Staats.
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
| `cause` | Anlass mit Verweis: Bestellung, Retoure, Geschenk, Rechnung, Bescheid, Nachschub, Vertrag |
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
| Einwohner | Geschenk oder Brief an einen bestimmten anderen Einwohner, Retoure einer Bestellung | handschriftlich | zu Fuß oder mit dem Auto zur Annahmestelle, Brief in den Briefkasten |
| Laden ohne Rampe | Bestellung eines Einwohners | gedruckt | ein Angestellter bringt die Pakete zur Annahmestelle |
| Online-Händler, Fabrik, Großhandel | Bestellung eines Einwohners, Nachschub eines Händlers, Vorprodukte | gedruckt | Abholung an der Rampe nach Vertrag |
| Behörde, Bank, Firma | Rechnung, Bescheid, Mahnung, Wahlunterlagen | gedruckt | Briefkisten, Abholung oder Einlieferung am Schalter |

- Ein Einwohner bestellt nach Wohlstand und Bedarf bei einem bestimmten Händler. Der Händler hat ein Lager. Bis die Wirtschaft mit Lagerbestand gebaut ist, gilt jedes Lager als gefüllt; die Ursache bleibt die Bestellung dieses Einwohners.
- Geschenke und private Briefe gehen an Einwohner, zu denen der Absender eine Beziehung hat: frühere Nachbarn, Kollegen, Verwandte in einer anderen Stadt oder einem anderen Staat. Die Beziehungen legt die Weltgenerierung an.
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
- **Etagen:** bis vier Ebenen, Höhe wie im Raster-Editor. Hallen dürfen über mehrere Ebenen offen sein. Treppen und Aufzüge verbinden Ebenen für Personal, Wendelförderer für Sendungen.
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
- **Kommandos:** `build.wall`, `build.remove_wall`, `build.room_kind`, `build.opening`, `build.floor`, `build.yard`, dazu die `grid.*`-Kommandos für Anlagen. Baukosten werden beim Bestätigen gebucht.
- **Blaupausen:** Hülle und Anlagen eines Standorts lassen sich zusammen als Blaupause speichern und einfügen (`engine/blueprint`). Das Startnetz der Staatspost besteht aus solchen Blaupausen in `content/blueprints/`.
- **Miete:** In gemieteten Läden ist die Hülle fest; nur Anlagen werden gesetzt.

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
- Leere Behälter sind Gegenstände und müssen zurück. Fehlen an einem Standort Behälter, stauen sich die Rutschen.

## Leitwege

- Jede Firma hat ein Netz aus Standorten und Strecken mit Fahrplan. Daraus rechnet die Simulation je Standort eine Tabelle: Zielpostleitzahl, nächster Standort, nächste Abfahrt.
- Eine Sendung folgt dem Weg mit der frühesten Ankunft, Express zuerst. Der Spieler kann je Verbindung ein Verkehrsmittel vorgeben.
- Postleitzahlen (Staat, Bezirk, Viertel) kommen aus den Postbezirken des Staatenkonzepts.
- **Ins Ausland gibt es vier Wege** (Keith, 10.12.2026): Lkw über einen Grenzübergang, Bahn über einen Bahnübergang, Schiff zwischen Häfen, Flugzeug zwischen Flughäfen. Ein Staat ohne Landgrenze zum Absenderstaat ist nur per Schiff oder Flugzeug erreichbar. Welche Wege es zwischen zwei Staaten gibt, folgt aus dem Fernnetz der Welt.
- Die Staatspost wählt je Staatenpaar den billigsten vorhandenen Weg und schickt nur Express per Flugzeug.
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

- **Laderaum:** Jedes Fahrzeug hat einen Innenraum im 0,5-m-Raster. Geladen wird nur, was hineinpasst. Der Rest bleibt stehen und zählt als „nicht mitgenommen“.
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
- **Zweiter Versuch** ist eine Regel, die eine Firma einschalten kann: Statt abzulegen nimmt der Fahrer das Paket wieder mit. Das kostet eine weitere Fahrt und spart Diebstahl. Die Staatspost legt immer ab.
- **Wirkung:** Der Empfänger ändert seine Treue zum Dienst nach Laufzeit gegenüber seiner Erwartung, Zustand und Art der Zustellung. Der Absender ändert sie ebenfalls. Die Zähler der Rangliste (`FirmStats`) werden bei Annahme und Zustellung geführt.
- **Retoure:** eine neue Sendung mit dem Anlass „Retoure“, die denselben Weg zurück nimmt.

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

### Neue Modelle und Bauteile

| Per | Was |
| --- | --- |
| Tripo (Freigabe mit Kosten durch Keith) | Kofferauflieger, Containerauflieger, Containerschiff und Feeder, Kai-Containerkran, Portalkran, Ladegerät für Container, Güterwagen für Container, Frachtflugzeug, Handwagen, Hubwagen |
| Code | Schalter, Regale, Briefkasten, Hausbriefkasten, Packstationsmodul, Rollbehälter, Briefkiste, Brieflinie, Container mit offener Tür, Wände, Tore, Rampen, Zaun, Schranke, Stellflächen |

Was davon schon in der Tripo-Assetliste steht, klärt der Thread der Assetliste; doppelt wird nichts erzeugt.

### Referenzbilder

Je ein Bild im Stil des Styleguides: Postschalter im Kiosk mit Schlange; Postshop im Laden; Briefkasten und Abholung am Gehweg; Entladen am Tor mit Teleskopband; Packen eines Containers am Tor; Terminaltor mit Lkw und Ladegerät; Kai-Kran lädt das Schiff, nah; Entladen im Zielhafen mit Zollhof; kleiner Standort bei einer Kleinstadt am Morgen; Zustellung an der Tür mit Paket auf der Schwelle; Baumodus mit gezogenen Wänden und Raumstilen. Vorhandene Vorbilder: logistik/01 bis 05 und stadtbild/05.

## Engine oder Spiel

| Teil | Vorschlag |
| --- | --- |
| Freies Bauen (Wände, Räume, Etagen, Öffnungen, Raumerkennung) | Engine, neuer Crate neben `engine/grid` und `engine/blueprint`; kennt keine Post |
| Bänder als Abschnitte mit Warteschlangen | Engine, zusammen mit dem Editor-Crate |
| Fahrpläne, Leitwegtabellen, Laderaum im Raster | Engine, soweit sie keine Sendung kennen |
| Sendung, Anlass, Dienst, Zoll, Staatspost, Aufträge | Spiel, `crates/sim` |

Die Entscheidung trifft Keith je Teil, bevor der Bau beginnt.

## Offene Punkte

- Höhe einer Ebene: Hallen und Anlagen rechnen mit 2,5 m, Wohnhäuser mit 3 m. Für frei gebaute Gebäude muss eine Höhe gelten.
- Ob gemietete Läden mehr als eine Ebene haben dürfen.
- Wie Beziehungen zwischen Einwohnern verschiedener Staaten angelegt werden und wie viele es sind (Balancing).
- Ob leere Behälter von selbst zurücklaufen oder der Spieler Rückfahrten planen muss. Vorschlag: Der Disponent plant sie in die Linien ein.
- Dörfer bekommen Zustellung mit dem Bauabschnitt Wirtschaft.

## Überholt durch diese Spec

Diese Stellen widersprechen den Entscheidungen vom 10.12.2026. Sie bleiben stehen, bis Keith die Liste freigegeben hat.

| Wo | Was überholt ist | Ersatz |
| --- | --- | --- |
| Design-Dokument, „Baubare Gebäude“ | feste Gebäudetypen: Filiale, Zustellstützpunkt, Sortierhalle in Rasterlänge, Hochregallager, Bürotrakt | freies Bauen, Rollen aus dem Inhalt |
| Design-Dokument, „Leistungen des Spielers“ | zweiter Zustellversuch oder Abholung, wenn niemand zu Hause ist | Paket vor die Tür, zweiter Versuch als Regel |
| Design-Dokument, „Abholpunkte“ | drei feste Arten Partner-Shop, Packstation, eigene Filiale | drei Wege zur Annahmestelle |
| Design-Dokument, „Wo kein Unternehmen liefert, übernimmt die Staatspost langsam und teuer“ und ähnliche Sätze | Staatspost als Sonderfall | Staatspost als Firma mit dünnem Fahrplan |
| Weltbild, Tabelle „Logistikanlagen“ | Zeilen Sortierhalle des Spielers, Zustellstützpunkt, Filiale als eigene Typen; „genau ein Sortierzentrum je Stadt“ als Regel der Welt | Standorte der Firmen; das Startnetz der Staatspost hat einen Standort mit Sortierung je Stadt ab 8.000 Einwohnern |
| Weltbild, Abnahme Punkt 5 | „In jeder Stadt steht genau ein Sortierzentrum der Staatspost“ | gilt für den Start ab 8.000 Einwohnern |
| System-Specs, Abschnitt 7 | Raster-Editor als einziger Weg zu bauen | Hülle frei, Anlagen im Raster |
| Raster-Editor, „Einsatzorte“ | Filiale mit einer Ebene als eigener Einsatzort | Raum mit Schalter |
| Staatenkonzept | „Auslandspostamt“ als eigenes Gebäude der Welt | Standort der Staatspost aus Blaupause |
