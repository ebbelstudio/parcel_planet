//! Window-free model of the UI: component kinds, what a control does when it
//! is used (an intent, i.e. a command), the input the test interface sends,
//! the UI tree it reads back, and the value logic of controls.

use crate::id::UiId;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// All components of the kit (spec table "Komponenten").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComponentKind {
    Screen,
    Button,
    IconButton,
    Toggle,
    Checkbox,
    SegmentedControl,
    Segment,
    Slider,
    NumberInput,
    Dropdown,
    TextInput,
    Tabs,
    Tab,
    Panel,
    Dialog,
    Toast,
    Tooltip,
    DataTable,
    Chart,
    KpiTile,
    StatusLight,
    ProgressBar,
    ContextMenu,
    InspectorCard,
    BuildPalette,
    MoneyLabel,
    DateTimeLabel,
    OverlayLegend,
    Label,
}

impl ComponentKind {
    /// Controls a player can operate; these must carry a `UiId`.
    pub fn is_interactive(self) -> bool {
        matches!(
            self,
            Self::Button
                | Self::IconButton
                | Self::Toggle
                | Self::Checkbox
                | Self::Segment
                | Self::Slider
                | Self::NumberInput
                | Self::Dropdown
                | Self::TextInput
                | Self::Tab
                | Self::ContextMenu
                | Self::BuildPalette
        )
    }
}

/// What using a control asks for. The UI never changes game state itself:
/// game intents become commands for `sim`, client intents are display
/// actions (`ui.open`, `camera.preset`, `overlay.show`, ...).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Intent {
    /// A game command as JSON in the protocol format (`{"name": "price.set_tier", ...}`).
    /// For value controls the client puts the new value under `value_field`.
    Game {
        command: Value,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        value_field: Option<String>,
    },
    /// A client command such as `ui.open` with its arguments.
    Client {
        name: String,
        #[serde(default)]
        args: Value,
    },
    /// Purely local to the kit (open a tab, close a toast).
    Local,
}

/// Input from the mouse, the keyboard or the control port, addressed by id.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum UiInput {
    Click {
        id: UiId,
    },
    Hover {
        id: UiId,
    },
    Type {
        id: UiId,
        text: String,
    },
    /// Set a value control directly (slider, number input, toggle 0/1).
    SetValue {
        id: UiId,
        value: i64,
    },
}

impl UiInput {
    pub fn id(&self) -> &UiId {
        match self {
            UiInput::Click { id }
            | UiInput::Hover { id }
            | UiInput::Type { id, .. }
            | UiInput::SetValue { id, .. } => id,
        }
    }
}

/// Emitted when a control was used. The client turns it into a command.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UiActivated {
    pub id: UiId,
    pub intent: Intent,
    /// New value for value controls.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<i64>,
    /// New text of a text input.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

impl UiActivated {
    /// The game command to send, with the value filled in.
    pub fn game_command(&self) -> Option<Value> {
        let Intent::Game {
            command,
            value_field,
        } = &self.intent
        else {
            return None;
        };
        let mut command = command.clone();
        if let (Some(field), Some(value), Some(obj)) =
            (value_field, self.value, command.as_object_mut())
        {
            obj.insert(field.clone(), Value::from(value));
        }
        Some(command)
    }
}

/// Screen rectangle in logical pixels, origin top left.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn area(&self) -> f32 {
        self.w.max(0.0) * self.h.max(0.0)
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
}

/// One element of the UI tree.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UiNode {
    pub id: Option<UiId>,
    pub component: ComponentKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    pub visible: bool,
    pub enabled: bool,
    pub rect: Rect,
    /// Current value of value controls (toggle 0/1, slider, selected index).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<i64>,
    /// Whether the text is cut off (layout test with the pseudo language).
    #[serde(default)]
    pub clipped: bool,
}

/// The whole UI as the test interface sees it (`ui.tree`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct UiTree {
    pub language: String,
    pub scale: f32,
    pub viewport: Rect,
    pub nodes: Vec<UiNode>,
}

/// Problems the dev mode reports (codes `E-UI-xxxx`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TreeIssue {
    pub code: &'static str,
    pub message: String,
}

impl UiTree {
    pub fn find(&self, id: &str) -> Option<&UiNode> {
        self.nodes
            .iter()
            .find(|n| n.id.as_ref().is_some_and(|i| i.as_str() == id))
    }

    /// Checks of the dev mode: interactive elements without id, duplicate ids,
    /// clipped texts.
    pub fn issues(&self) -> Vec<TreeIssue> {
        let mut issues = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for n in &self.nodes {
            match &n.id {
                None if n.component.is_interactive() => issues.push(TreeIssue {
                    code: "E-UI-0001",
                    message: format!(
                        "interactive {:?} without ui id (text key {:?})",
                        n.component, n.text_key
                    ),
                }),
                Some(id) if !seen.insert(id.as_str()) => issues.push(TreeIssue {
                    code: "E-UI-0002",
                    message: format!("duplicate ui id {id}"),
                }),
                _ => {}
            }
            if n.visible && n.clipped {
                issues.push(TreeIssue {
                    code: "E-UI-0003",
                    message: format!(
                        "text clipped in {}",
                        n.id.as_ref().map_or("?", |i| i.as_str())
                    ),
                });
            }
        }
        issues
    }

    /// Share of the viewport covered by panels and dialogs (spec: at most 40 %).
    /// Overlaps are counted once by sampling a coarse grid.
    pub fn panel_coverage(&self) -> f32 {
        let rects: Vec<Rect> = self
            .nodes
            .iter()
            .filter(|n| {
                n.visible && matches!(n.component, ComponentKind::Panel | ComponentKind::Dialog)
            })
            .map(|n| n.rect)
            .collect();
        coverage(self.viewport, &rects)
    }
}

/// Share of `viewport` covered by the union of `rects`, sampled on a 96x54 grid.
pub fn coverage(viewport: Rect, rects: &[Rect]) -> f32 {
    if viewport.area() <= 0.0 || rects.is_empty() {
        return 0.0;
    }
    let (cols, rows) = (96u32, 54u32);
    let mut hit = 0u32;
    for r in 0..rows {
        for c in 0..cols {
            let x = viewport.x + (c as f32 + 0.5) * viewport.w / cols as f32;
            let y = viewport.y + (r as f32 + 0.5) * viewport.h / rows as f32;
            if rects.iter().any(|rc| rc.contains(x, y)) {
                hit += 1;
            }
        }
    }
    hit as f32 / (cols * rows) as f32
}

/// Integer range of a slider or number input. Values snap to `step`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RangeModel {
    pub min: i64,
    pub max: i64,
    pub step: i64,
    pub value: i64,
}

impl RangeModel {
    pub fn new(min: i64, max: i64, step: i64, value: i64) -> Self {
        let (min, max) = if min <= max { (min, max) } else { (max, min) };
        let mut m = Self {
            min,
            max,
            step: step.max(1),
            value: min,
        };
        m.set(value);
        m
    }

    /// Set a value, clamped and snapped to the step grid from `min`.
    pub fn set(&mut self, value: i64) -> i64 {
        let clamped = value.clamp(self.min, self.max);
        let steps = (clamped - self.min + self.step / 2) / self.step;
        self.value = (self.min + steps * self.step).min(self.max);
        self.value
    }

    /// Position 0..=1 for drawing.
    pub fn fraction(&self) -> f32 {
        if self.max == self.min {
            0.0
        } else {
            (self.value - self.min) as f32 / (self.max - self.min) as f32
        }
    }

    /// Value at a fraction of the track (pointer drag).
    pub fn set_fraction(&mut self, f: f32) -> i64 {
        let f = if f.is_finite() {
            f.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let raw = self.min as f64 + f64::from(f) * (self.max - self.min) as f64;
        self.set(raw.round() as i64)
    }

    pub fn nudge(&mut self, steps: i64) -> i64 {
        self.set(self.value.saturating_add(steps.saturating_mul(self.step)))
    }

    /// Parse typed input. Group separators of any language are ignored.
    pub fn parse_input(&mut self, text: &str) -> Option<i64> {
        let digits: String = text
            .chars()
            .filter(|c| c.is_ascii_digit() || *c == '-')
            .collect();
        let v = digits.parse::<i64>().ok()?;
        Some(self.set(v))
    }
}

/// One-of-many choice: segmented control, tabs, dropdown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChoiceModel {
    pub count: usize,
    pub selected: usize,
}

impl ChoiceModel {
    pub fn new(count: usize, selected: usize) -> Self {
        Self {
            count,
            selected: selected.min(count.saturating_sub(1)),
        }
    }

    pub fn select(&mut self, index: usize) -> bool {
        if index < self.count && index != self.selected {
            self.selected = index;
            true
        } else {
            false
        }
    }
}

/// Which rows of a long table are drawn: only the visible ones plus a margin.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RowWindow {
    pub first: usize,
    pub count: usize,
}

pub fn visible_rows(
    total: usize,
    scroll_px: f32,
    viewport_px: f32,
    row_px: f32,
    margin: usize,
) -> RowWindow {
    if total == 0 || row_px <= 0.0 || viewport_px <= 0.0 {
        return RowWindow { first: 0, count: 0 };
    }
    let first = ((scroll_px.max(0.0) / row_px) as usize)
        .min(total - 1)
        .saturating_sub(margin);
    let shown = (viewport_px / row_px).ceil() as usize + 2 * margin + 1;
    RowWindow {
        first,
        count: shown.min(total - first),
    }
}

/// Sort rows by one column, stable, with integer or text keys.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SortKey {
    Int(i64),
    Text(String),
}

pub fn sorted_order(keys: &[SortKey], descending: bool) -> Vec<usize> {
    let mut order: Vec<usize> = (0..keys.len()).collect();
    order.sort_by(|&a, &b| {
        let o = keys[a].cmp(&keys[b]);
        if descending { o.reverse() } else { o }
    });
    order
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::ui_id;

    #[test]
    fn range_clamps_and_snaps() {
        let mut r = RangeModel::new(0, 100, 5, 42);
        assert_eq!(r.value, 40);
        assert_eq!(r.set(200), 100);
        assert_eq!(r.set(-3), 0);
        assert_eq!(r.nudge(3), 15);
        assert_eq!(r.set_fraction(0.5), 50);
        assert_eq!(r.parse_input("abc"), None);
        let mut big = RangeModel::new(0, 10_000, 5, 0);
        assert_eq!(big.parse_input("1.005"), Some(1005));
        assert_eq!(big.parse_input("1,005"), Some(1005));
        assert_eq!(r.parse_input("abc"), None);
        assert_eq!(RangeModel::new(10, 0, 0, 5).value, 5);
    }

    #[test]
    fn choice_ignores_out_of_range() {
        let mut c = ChoiceModel::new(3, 9);
        assert_eq!(c.selected, 2);
        assert!(!c.select(3));
        assert!(c.select(0));
        assert!(!c.select(0));
    }

    #[test]
    fn only_visible_rows_are_drawn() {
        let w = visible_rows(100_000, 32_000.0, 320.0, 32.0, 2);
        assert_eq!(w.first, 998);
        assert!(w.count <= 15);
        assert_eq!(
            visible_rows(3, 0.0, 320.0, 32.0, 2),
            RowWindow { first: 0, count: 3 }
        );
        assert_eq!(visible_rows(0, 0.0, 320.0, 32.0, 2).count, 0);
    }

    #[test]
    fn sorting_is_stable() {
        let keys = vec![
            SortKey::Int(3),
            SortKey::Int(1),
            SortKey::Int(3),
            SortKey::Int(2),
        ];
        assert_eq!(sorted_order(&keys, false), vec![1, 3, 0, 2]);
        assert_eq!(sorted_order(&keys, true), vec![0, 2, 3, 1]);
    }

    #[test]
    fn value_goes_into_command() {
        let a = UiActivated {
            id: ui_id("staff.wages.level"),
            intent: Intent::Game {
                command: serde_json::json!({"name": "staff.set_wage_level", "firm": 1}),
                value_field: Some("level".into()),
            },
            value: Some(3),
            text: None,
        };
        assert_eq!(a.game_command().unwrap()["level"], 3);
        let local = UiActivated {
            intent: Intent::Local,
            ..a
        };
        assert!(local.game_command().is_none());
    }

    fn node(id: Option<&str>, component: ComponentKind, rect: Rect) -> UiNode {
        UiNode {
            id: id.map(ui_id),
            component,
            text_key: None,
            text: None,
            visible: true,
            enabled: true,
            rect,
            value: None,
            clipped: false,
        }
    }

    #[test]
    fn tree_reports_missing_and_duplicate_ids() {
        let r = Rect::default();
        let tree = UiTree {
            nodes: vec![
                node(None, ComponentKind::Button, r),
                node(None, ComponentKind::Label, r),
                node(Some("a.b.c"), ComponentKind::Toggle, r),
                node(Some("a.b.c"), ComponentKind::Toggle, r),
            ],
            ..Default::default()
        };
        let codes: Vec<_> = tree.issues().iter().map(|i| i.code).collect();
        assert_eq!(codes, vec!["E-UI-0001", "E-UI-0002"]);
        assert!(tree.find("a.b.c").is_some());
    }

    #[test]
    fn coverage_counts_overlap_once() {
        let vp = Rect {
            x: 0.0,
            y: 0.0,
            w: 1920.0,
            h: 1080.0,
        };
        let left = Rect {
            x: 0.0,
            y: 0.0,
            w: 960.0,
            h: 1080.0,
        };
        assert!((coverage(vp, &[left, left]) - 0.5).abs() < 0.02);
        let tree = UiTree {
            viewport: vp,
            nodes: vec![node(Some("a.b.panel"), ComponentKind::Panel, left)],
            ..Default::default()
        };
        assert!(tree.panel_coverage() > 0.4);
    }
}
