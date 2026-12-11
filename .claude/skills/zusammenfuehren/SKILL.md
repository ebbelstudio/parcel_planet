---
name: zusammenfuehren
description: Nutzen, wenn ein Branch nach main soll, main in einen Branch gemergt wird, ein Merge-Konflikt aufgelöst wird oder ein Feature fertig ist und ins Feature-Register gehört. Trigger: Merge, mergen, nach main, Konflikt, Fast-Forward, Feature-Register, features.md, Dropped, Test change, main gesperrt.
---

# Zusammenführen nach main

Viele Threads arbeiten parallel. Damit keiner die Features eines anderen still zurückdreht, gilt:

- main bewegt sich nur über das Merge-Tor: im eigenen Worktree, alles committet, `scripts/merge-to-main.sh`. Kein `git merge` im Hauptordner, kein Commit auf main. (Wächter: `scripts/githooks/reference-transaction`, eingerichtet mit `scripts/install-hooks.sh`)
- Das Tor holt main in den Branch, prüft verlorene Zeilen und geänderte Tests (`scripts/merge_check.py`), lässt Tests, clippy und content-check laufen und spult main vor. Zwei Tore laufen nie gleichzeitig. (Wächter: `merge_gate_is_wired`)
- Sammel-Merge: Ist das Tor belegt, kommt der Branch in die Warteschlange (pp-merge-queue im git-Ordner), und sein target wird gelöscht. Wer die Sperre hält, nimmt alle Wartenden mit (`scripts/merge_batch.py`): ein Build und ein Testlauf für alle im Integrations-Worktree .worktrees/integration, dessen target das Aufräumen stehen lässt, damit jeder Sammel-Merge nur das Geänderte übersetzt, bei einem Fehler Halbierung bis zum schuldigen Branch. Wartende rufen das Tor nach ein paar Minuten erneut auf; es meldet dann „already in main“ oder den Grund, warum der Branch herausgenommen wurde. (Wächter: `merge_gate_is_wired`)
- Konflikt: `git merge main` im Worktree, beide Seiten behalten. Was du von main bewusst weglässt, begründest du in der Merge-Nachricht mit einer Zeile `Dropped: <Grund>`. Sonst hält das Tor an. (Wächter: `scripts/merge_check.py`)
- Eine bestehende Testzeile ändern oder löschen braucht eine Zeile `Test change: <Grund>` in einem Commit des Branches; neue Tests brauchen nichts. Nie einen Test anpassen, nur damit er grün wird. (Wächter: `scripts/merge_check.py`)
- Der GOLDEN-Wert in `crates/sim/tests/game.rs` wird bei einem Konflikt nie von einer Seite übernommen, sondern nach dem Merge neu berechnet. (nur Absprache)
- Ein fertiges Feature bekommt einen Eintrag in `docs/features.md` mit Dateien, „Darf nicht kaputtgehen“ und mindestens einem Wächter-Test. Ändert dein Branch Dateien eines Features, nennt das Tor es: lies den Eintrag und lass dessen Tests grün. (Wächter: `features_register_is_valid`)
- Nur Keith darf main für einen Befehl entsperren: `PP_MAIN_UNLOCK="<Grund>" git ...`, protokolliert in pp-main-unlock.log im git-Ordner. Ein Thread tut das nie. (nur Absprache)
- Nach dem Merge den eigenen Worktree mit `git worktree remove` entfernen. Was git ignoriert, sichert das Aufräumen vorher in den Ordner .worktree-archive; Meshy-Rohdaten liegen ohnehin im Hauptordner. (Wächter: `scripts/clean-targets.sh`)
