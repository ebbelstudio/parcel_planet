# Spur A der Sendungskette: Sendung und Anlass (parcel.rs, demand.rs).
# Spec docs/specs/sendungskette.md, Abschnitt Parallelplan. Alle Schlüssel beginnen mit chain-a-.
# Nur Spur A schreibt in diese Datei.

## Anlässe
chain-a-occasion-order = Bestellung
chain-a-occasion-return = Retoure
chain-a-occasion-gift = Geschenk
chain-a-occasion-private_mail = Privater Brief
chain-a-occasion-invoice = Rechnung
chain-a-occasion-notice = Bescheid
chain-a-occasion-restock = Nachschub

## Zustände der Sendung
chain-a-state-created = Erstellt
chain-a-state-accepted = Angenommen
chain-a-state-in_transit = Unterwegs
chain-a-state-at_customs = Beim Zoll
chain-a-state-out_for_delivery = In Zustellung
chain-a-state-delivered = Zugestellt
chain-a-state-returned = Zurück an der Annahmestelle
chain-a-state-lost = Verloren
chain-a-state-seized = Beschlagnahmt

## Etikett
chain-a-label-printed = Gedruckt
chain-a-label-handwritten = Handschriftlich
chain-a-label-damaged = Beschädigt

## Zustand der Ware
chain-a-condition-intact = Unversehrt
chain-a-condition-damaged = Beschädigt
chain-a-condition-spoiled = Verdorben

## Anlässe ohne Sendung
chain-a-lapsed-no_route = Kein Zustellweg
chain-a-lapsed-no_money = Kein Geld fürs Porto
