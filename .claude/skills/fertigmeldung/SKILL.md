---
name: fertigmeldung
description: Nutzen, wenn eine Aufgabe in Parcel Planet abgeschlossen wird und die Abschlussmeldung an Keith geschrieben wird. Trigger: fertig, Abschluss, Fertigmeldung, Ergebnis melden, Merge.
---

# Fertigmeldung

Jede Abschlussmeldung enthält:

1. **Ergebnis** in einem Satz, ohne Chat verständlich.
2. **Geprüft** als Liste aus Befehl und Ergebnis, z. B. `scripts/test-changed.sh`: 60 Tests grün (Crates sim, server, guards). Einen Teillauf nie als vollen Lauf ausgeben. (nur Absprache)
3. **Nicht geprüft** mit Grund, z. B. zweites Betriebssystem nicht verfügbar. (nur Absprache)
4. **Pflicht-Prüfung aus `CLAUDE.md`:** Worktree, bestehender Code, Tests, Performance und Speicher (Zahlen aus `pp-loadtest` oder `perf.stats` vorher/nachher), Spielmechanik. (nur Absprache)
5. **Neue Entscheidungen**, die ins Design-Dokument gehören. (nur Absprache)
6. `git status` und Branch, und ob der Branch über `scripts/merge-to-main.sh` in main ist. (Wächter: `scripts/githooks/reference-transaction`)
7. **Feature-Register:** neues Feature in `docs/features.md` eingetragen, mit Wächter-Test. (Wächter: `features_register_is_valid`)
