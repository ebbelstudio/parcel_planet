# Audio-Stil

Der Klang ist warm, akustisch und leicht verspielt, passend zur Optik. Töne werden ausschließlich von Events ausgelöst. Zuständig: Thread "Ton", startet erst nach der ersten spielbaren Version.

## Stil

- **Musik:** ruhige, freundliche Stücke mit Marimba, Gitarre oder Ukulele, Klavier und leichtem Schlagwerk. Ruhiger in der Globusansicht, belebter in der Stadt. Nachts reduziert. Keine Texte.
- **Umgebung je Zoomstufe:** Globus mit Wind und leisem Rauschen; Stadt mit Verkehr, Vögeln, Stimmengewirr; Sortierzentrum mit Bandgeräuschen und Scannerpiepen.
- **Geräusche:** kurz und weich, eher Holz und Pappe als Metall. Paket abgelegt, Stempel, Klingel, Motor, Tür.
- **Oberfläche:** leise, hölzerne Klicks; positive Meldung mit hellem Ton, Warnung mit tieferem Ton, nie schrill.

## Technik

- Vier Busse mit eigener Lautstärke: Musik, Umgebung, Geräusche, Oberfläche.
- Geräusche in der Welt sind räumlich und werden nach Abstand und Zoom ausgedünnt; höchstens 32 gleichzeitige Stimmen.
- Zuordnung Event zu Ton steht als Datendatei `content/audio/events.ron`, nicht im Code.
- Dateien als OGG Vorbis, 48 kHz. Musik auf einheitliche Lautheit normiert.
- Benennung: `<bus>_<ereignis>_<variante>.ogg`, zum Beispiel `sfx_parcel_drop_a.ogg`.

## Herkunft

Nur Material mit Lizenz, die zu einem möglichen Open-Source-Spiel passt (eigene Aufnahmen, CC0 oder klar lizenziert). Regel von Keith: Vor der Verwendung wird ihm jede Datei mit Quelle und Lizenz gezeigt, erst nach seiner Zustimmung kommt sie ins Spiel. Jede Datei hat einen Herkunftseintrag in `assets/audio/CREDITS.ron`.

## Abnahme

- Jedes Event mit Ton ist ohne Ton-Dateien testbar (Platzhalter-Ton und Logeintrag).
- Lautstärke je Bus einstellbar und gespeichert.
