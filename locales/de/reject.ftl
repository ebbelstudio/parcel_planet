# Texte für abgelehnte Kommandos. Kurz, max. 80 Zeichen, sachlich.

reject-command-unsupported-version = Dieses Kommando stammt aus einer anderen Spielversion.
reject-command-unknown-firm = Dieses Unternehmen gibt es nicht.
reject-vehicle-buy-unknown-model = Dieses Fahrzeugmodell gibt es nicht.
reject-vehicle-buy-not-available = Dieses Fahrzeug wird noch nicht angeboten.
# $needed und $available sind formatierte Geldbeträge.
reject-vehicle-buy-insufficient-funds = Nicht genug Geld: { $needed } nötig, { $available } verfügbar.
reject-price-set-tier-unknown-service = Diese Leistung gibt es nicht.
reject-price-set-tier-unknown-tier = Diese Preisstufe gibt es nicht.
reject-license-buy-unknown-country = Diesen Staat gibt es nicht.
reject-license-buy-home-country = Im Heimatland hat das Unternehmen die Zulassung schon.
reject-license-buy-market-closed = Hier arbeitet noch die Staatspost, eine Zulassung gibt es nicht.
reject-license-buy-already-licensed = Das Unternehmen hat hier schon eine Zulassung.
# $day ist der erste Spieltag, an dem der Kauf wieder möglich ist.
reject-license-buy-locked = Die Zulassung wurde entzogen. Neukauf ab Tag { $day }.
# $needed und $available sind formatierte Geldbeträge.
reject-license-buy-insufficient-funds = Nicht genug Geld: { $needed } nötig, { $available } verfügbar.
# Grundstückskauf (Werkzeug „Grundstück kaufen“). $x und $y sind Meter auf der Stadtkarte, $problems die Zahl der Problemstellen.
reject-lot-buy-unknown-city = Diese Stadt gibt es nicht.
reject-lot-buy-bad-shape = Die Fläche passt nicht: Rechtecke zu klein, zu groß, überlappend oder nicht aneinander.
reject-lot-buy-outside-map = Die Fläche reicht über das Gebiet hinaus, in dem gebaut werden kann.
reject-lot-buy-seam = Die Fläche liegt über einer Naht des Baurasters. Ein Grundstück liegt ganz in einem Band.
reject-lot-buy-ice = Ein Teil der Fläche liegt auf dem Eis der Polkappe.
reject-lot-buy-water = Ein Teil der Fläche liegt im Wasser.
reject-lot-buy-blocked = Auf der Fläche liegen Straßen, Grundstücke der Stadt oder ein anderes Grundstück.
reject-lot-buy-no-country = Die Fläche liegt im Niemandsland oder in mehr als einem Staat.
reject-lot-buy-no-license = In diesem Staat darf das Unternehmen ohne Zulassung kein Land kaufen.
# $needed und $available sind formatierte Geldbeträge.
reject-lot-buy-insufficient-funds = Nicht genug Geld: { $needed } nötig, { $available } verfügbar.

# Sendungskette (Spur 0). $needed und $available sind formatierte Geldbeträge.
reject-command-not-implemented = Diese Aktion gibt es im Spiel noch nicht.
reject-command-unknown-site = Diesen Standort gibt es nicht.
reject-command-unknown-room = Diesen Raum gibt es nicht.
reject-command-unknown-wall = Dieses Wandstück gibt es nicht.
reject-command-unknown-tour = Diese Tour gibt es nicht.
reject-command-unknown-line = Diese Linie gibt es nicht.
reject-command-unknown-voyage = Diese Fahrt gibt es nicht.
reject-command-unknown-contract = Diesen Auftrag gibt es nicht.
reject-command-unknown-partner = Diese Firma gibt es nicht.
reject-command-unknown-part = Dieses Bauteil gibt es nicht.
reject-command-unknown-lot = Dieses Grundstück gibt es nicht.
reject-command-not-owner = Das gehört einem anderen Unternehmen.
reject-build-wall-bad-angle = Wände laufen nur in 0, 45 oder 90 Grad zum Bauraster.
reject-build-wall-zero-length = Anfang und Ende der Wand liegen auf demselben Punkt.
reject-build-wall-not-own-ground = Gebaut wird nur auf eigenem Grund oder in gemieteter Fläche.
reject-build-wall-rented-hull = Die Hülle eines gemieteten Ladens lässt sich nicht ändern.
reject-build-wall-unknown-kind = Diese Wandart gibt es nicht.
reject-build-wall-insufficient-funds = Nicht genug Geld: { $needed } nötig, { $available } verfügbar.
reject-build-remove-wall-rented-hull = Die Hülle eines gemieteten Ladens lässt sich nicht ändern.
reject-build-room-kind-unknown-kind = Diese Raumart gibt es nicht.
reject-build-room-kind-insufficient-funds = Nicht genug Geld: { $needed } nötig, { $available } verfügbar.
reject-build-opening-outside-wall = Die Öffnung passt nicht in das Wandstück.
reject-build-opening-unknown-kind = Diese Öffnung gibt es nicht.
reject-build-opening-rented-hull = Die Hülle eines gemieteten Ladens lässt sich nicht ändern.
reject-build-opening-insufficient-funds = Nicht genug Geld: { $needed } nötig, { $available } verfügbar.
reject-build-floor-too-many-floors = Mehr als { $max } Etagen sind nicht möglich.
reject-build-floor-rented-hull = Ein gemieteter Laden hat nur das Erdgeschoss.
reject-build-floor-insufficient-funds = Nicht genug Geld: { $needed } nötig, { $available } verfügbar.
reject-build-floor-height-out-of-range = Eine Etage ist { $min } bis { $max } m hoch.
reject-build-yard-not-own-ground = Gebaut wird nur auf eigenem Grund.
reject-build-yard-unknown-kind = Diese Außenfläche gibt es nicht.
reject-build-yard-insufficient-funds = Nicht genug Geld: { $needed } nötig, { $available } verfügbar.
reject-site-auto-fit-has-sorting = Standorte mit Sortierung werden nicht automatisch ausgestattet.
reject-site-rent-not-for-rent = Diese Fläche ist nicht zu mieten.
reject-site-rent-insufficient-funds = Nicht genug Geld: { $needed } nötig, { $available } verfügbar.
reject-line-set-same-site = Start und Ziel einer Linie sind derselbe Standort.
reject-sortplan-set-unknown-chute = Diese Rutsche gibt es an diesem Standort nicht.
reject-slot-book-no-free-slot = Auf dieser Fahrt ist kein Stellplatz mehr frei.
reject-slot-book-insufficient-funds = Nicht genug Geld: { $needed } nötig, { $available } verfügbar.
reject-contract-offer-bad-window = Das Zeitfenster des Auftrags ist leer.
reject-contract-accept-not-open = Dieser Auftrag ist nicht mehr offen.
reject-handover-agree-self = Ein Abkommen braucht eine andere Firma.
reject-staff-hire-post-taken = Diese Stelle ist in dieser Schicht schon besetzt.
reject-staff-hire-insufficient-funds = Nicht genug Geld: { $needed } nötig, { $available } verfügbar.
reject-grid-place-unknown-part = Dieses Bauteil gibt es nicht.
reject-grid-place-blocked = Hier ist kein Platz für das Bauteil.
reject-grid-place-wrong-room = Dieses Bauteil passt nicht in diese Raumart.
reject-grid-place-insufficient-funds = Nicht genug Geld: { $needed } nötig, { $available } verfügbar.
reject-grid-apply-blueprint-unknown-blueprint = Diese Vorlage gibt es nicht.
reject-build-confirm-no-draft = Für diesen Standort gibt es keinen Entwurf.
reject-build-confirm-insufficient-funds = Nicht genug Geld für den Entwurf: { $needed } nötig, { $available } verfügbar.
reject-site-set-hours-bad-hours = Diese Öffnungszeiten passen nicht in den Tag.
