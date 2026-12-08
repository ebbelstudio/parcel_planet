---
name: oberflaeche
description: Nutzen, wenn an der Spieloberfläche gearbeitet wird, an UI-Kit, Design-Tokens, Komponenten, Bildschirmen, Komponenten-Galerie, UI-IDs, UI-Texten oder Screenshots des Clients. Trigger: UI, Oberfläche, Button, Panel, Dialog, Toast, Tooltip, Token, Farbe, Schrift, Icon, Galerie, ui.tree, ui.click, pp-client.
---

# Oberfläche

Spec: `docs/specs/ui-designsystem.md`. Code: `engine/ui_kit/` (Kit, Engine-Crate ohne Spielwissen), `crates/client/` (pp-client).

## Regeln

- Farben, Abstände, Radien, Schriftgrößen, Dauern nur aus `crates/client/tokens.ron` (Firmenfarben heißen im Kit `ColorToken::Team`, Staatsfarben `ColorToken::Region`), im Code über `Tokens`/`Styled`. (Test: `crates/guards/tests/ui.rs` no_hard_coded_colors_or_texts, nur Farben und Text-Literale)
- Sichtbare Texte nur als Schlüssel `ui-…` in `locales/de/ui.ftl` und `locales/en/ui.ftl`, nie als String im Code. (Test: guards.rs used_text_keys_exist_in_all_languages, every_ui_text_has_both_languages)
- Kleinste Schrift 14 px bei 100 %, Text auf Flächen mindestens 4,5:1 Kontrast. (Test: `engine/ui_kit/src/tokens.rs` validate, `crates/client/src/tokens.rs` body_text_is_readable)
- Jedes bedienbare Element hat eine `UiId` `<bildschirm>.<bereich>.<element>`, Listen hängen Schlüssel an. Fehlt sie, loggt der Entwicklermodus E-UI-0001. (Test: model.rs tree_reports_missing_and_duplicate_ids; Laufzeit: dev_checks)
- Bedienelemente ändern keinen Spielzustand: sie tragen ein `Intent` (Spielkommando als JSON oder Client-Kommando wie `ui.open`); der Client schickt es weiter (`crates/client/src/intents.rs`). (Wächter: guards client_does_not_depend_on_sim)
- Status nie nur über Farbe: `status_light` und `toast` zeigen immer Icon und Text. (nur Absprache)
- Neue Komponenten nur im Kit (`engine/ui_kit/src/widgets/build.rs`) und immer mit Eintrag in der Galerie (`crates/client/src/gallery.rs`). (nur Absprache)
- Texteingaben über `text_input` (`engine/ui_kit/src/widgets/input.rs`) auf Bevys `TextInput`: Zeichensatz und Höchstlänge im `InputSpec`; Text, der nicht passt, wird mit E-UI-0025 abgelehnt. Code setzt Text mit `UiSetText`, der UI-Baum zeigt den getippten Text statt des Platzhalters. (Test: input.rs spec_checks_chars_and_length; Durchlauf per `--input type`)
- Bevy-Features nur im Workspace-`Cargo.toml` festlegen, nie je Crate: jede Abweichung baut Bevy ein weiteres Mal. (nur Absprache)

## Prüfen ohne Fenster-Bedienung

```
cargo run -p client -- --lang qps --input '{"action":"click","id":"gallery.buttons.primary"}' --ui-tree /tmp/tree.json --screenshot /tmp/g.png --exit
```

Screenshots nur mit sichtbarem Fenster: `--hidden` zusammen mit `--screenshot` lehnt der Client mit E-CLIENT-0006 ab, weil macOS ein verstecktes Fenster nicht zeichnet. (Test: `rejects_screenshot_of_hidden_window`)

- `--input` nimmt ein `UiInput` als JSON (`click`, `hover`, `type`, `set_value`), mehrfach erlaubt.
- Bei gesperrtem Bildschirm zeichnet macOS kein Fenster: `--screenshot` lehnt dann mit E-CLIENT-0007 ab, UI-Baum und Eingaben funktionieren weiter. Ein Versuch mit einer Kamera, die die Oberfläche in ein Bild zeichnet, lieferte bei gesperrtem Bildschirm ebenfalls nur Schwarz (07.12.).
- `--ui-tree` schreibt den UI-Baum (ID, Komponente, Text-Schlüssel, Text, sichtbar, aktiv, Wert, Position, abgeschnitten).
- Das Log nennt je Bedienung das Intent und am Ende mittlere und langsamste Bildzeit.
- Für den Steuerport (`ui.tree`, `ui.click`, `screenshot`): `ui_kit::widgets::tree::ui_tree(world)`, `UiInputMsg` schreiben, `request_screenshot` in `crates/client/src/script.rs`.
