//! Track G: lines and line trucks (`balance/lines.ron`).

use crate::ContentSet;
use crate::load::Ctx;
use serde::{Deserialize, Serialize};

pub const FILE: &str = "balance/lines.ron";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LinesBalance {
    /// Cut-off of a line before departure unless the line sets its own.
    pub line_cutoff_minutes: u16,
    /// Loading or unloading one roll cage at a gate.
    pub rollcage_load_seconds: u16,
    /// `unit.shortage` when fewer empty containers of a kind are left.
    pub units_low_threshold: u16,
    /// Time at a site between arrival and the shipments being ready.
    pub site_handling_minutes: u16,
    /// Roll cages unloaded and loaded at the far site of a round; sets the
    /// turn-round time of a line vehicle.
    pub turn_rollcages: u16,
}

pub(crate) fn load(ctx: &mut Ctx<'_>) -> LinesBalance {
    ctx.read_single(FILE).map(|(v, _)| v).unwrap_or_default()
}

pub(crate) fn validate(ctx: &mut Ctx<'_>, c: &ContentSet) {
    let b = &c.chain.lines;
    if b.line_cutoff_minutes == 0 || b.line_cutoff_minutes >= 24 * 60 {
        ctx.file_error(FILE, "line_cutoff_minutes", "between 1 and 1439 minutes");
    }
    if b.rollcage_load_seconds == 0 {
        ctx.file_error(FILE, "rollcage_load_seconds", "greater than 0");
    }
    if b.turn_rollcages == 0 {
        ctx.file_error(FILE, "turn_rollcages", "greater than 0");
    }
}
