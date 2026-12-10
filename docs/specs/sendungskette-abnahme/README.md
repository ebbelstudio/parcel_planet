# Abnahmekriterien der Sendungskette

Stand 10.12.2026. Zu jeder Spur des Parallelplans in `docs/specs/sendungskette.md` steht hier eine Datei mit prüfbaren Abnahmekriterien. Wer eine Spur baut, liest die Spec und seine Datei; die Datei nennt je Kriterium Ausgangslage, Handlung, erwartetes Ergebnis, Prüfweg und Teststufe.

| Spur | Datei | Kriterien |
| --- | --- | --- |
| 0 Vertrag | `spur-0.md` | 84 |
| A Sendung und Anlass | `spur-a.md` | 86 |
| B Annahme und Standorte | `spur-b.md` | 92 |
| C Touren und Zustellung | `spur-c.md` | 94 |
| D Bandrechnung | `spur-d.md` | 68 |
| E Sortierung und Behälter | `spur-e.md` | 80 |
| F Fahrpläne und Leitwege | `spur-f.md` | 68 |
| G Linien und Netz | `spur-g.md` | 77 |
| H Fernverkehr und Zoll | `spur-h.md` | 75 |
| I Zusammenarbeit | `spur-i.md` | 77 |
| J Freies Bauen, Logik | `spur-j.md` | 100 |
| K Bauen im Spiel | `spur-k.md` | 107 |
| L Baumodus im Client | `spur-l.md` | 87 |
| M Hülle und Bauteile per Code | `spur-m.md` | 93 |
| N Darstellung der Kette | `spur-n.md` | 98 |
| O Staatspost | `spur-o.md` | 78 |
| P Stadtflächen | `spur-p.md` | 61 |
| Q Tripo-Modelle | `spur-q.md` | 65 |
| R Referenzbilder | `spur-r.md` | 70 |
| S Verprobung | `spur-s.md` | 79 |

Zusammen 1.639 Kriterien.

## Regeln

- Ein Wert oder Name mit dem Wort VORSCHLAG ist nicht entschieden. Er gilt, bis Keith die Rückfrage beantwortet hat oder Spur 0 den Namen im Vertrag festlegt; danach wird die Datei der Spur nachgezogen.
- Die Fragen aller Spuren stehen gesammelt in `rueckfragen.md`. Keith hat am 10.12.2026 alle 126 wie empfohlen entschieden; ein VORSCHLAG zu einer dieser Fragen gilt damit als entschieden. Die Datei der Spur nennt unter „Rückfragen an Keith“ die Optionen ausführlich.
- Prüfen dieselbe Mechanik zwei Dateien (die Spur selbst und die Verprobung in `spur-s.md`), gilt bei Abweichung die Datei der liefernden Spur.
- Welches Referenzbild zu welchem sichtbaren Ding gehört und welche Bilder noch fehlen, steht in `spur-r.md` (Bestandsaufnahme und Motive). Die Dateinamen dort gelten für alle Spuren; abweichende Vorschläge in anderen Dateien sind überholt.
- Die Kriterien sind aus der Spec abgeleitet und noch nicht gegen Code geprüft, weil der Vertrag aus Spur 0 noch nicht gebaut ist.
