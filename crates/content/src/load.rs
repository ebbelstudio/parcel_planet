//! Reading and validating the RON files.

use crate::types::*;
use crate::{ContentSet, Loaded};
use protocol::ids::is_valid_content_id;
use serde::de::DeserializeOwned;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};

mod building;

/// Options for loading.
#[derive(Clone, Debug, Default)]
pub struct LoadOptions {
    /// Treat a missing 3D model file as an error instead of a warning.
    /// Off until the asset pipeline delivers models.
    pub strict_assets: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

/// One problem in the data, with file, line, entry and field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContentError {
    pub severity: Severity,
    /// Path relative to the data root, e.g. `content/vehicles/postvan.ron`.
    pub file: PathBuf,
    pub line: Option<usize>,
    pub entry: Option<String>,
    pub field: Option<String>,
    pub message: String,
}

impl fmt::Display for ContentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sev = match self.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        write!(f, "{sev}: {}", self.file.display())?;
        if let Some(line) = self.line {
            write!(f, ":{line}")?;
        }
        match (&self.entry, &self.field) {
            (Some(e), Some(fl)) => write!(f, ": entry {e}, field {fl}")?,
            (Some(e), None) => write!(f, ": entry {e}")?,
            (None, Some(fl)) => write!(f, ": field {fl}")?,
            (None, None) => {}
        }
        write!(f, ": {}", self.message)
    }
}

struct Source {
    rel: PathBuf,
    text: String,
}

pub(crate) struct Ctx<'a> {
    root: &'a Path,
    options: &'a LoadOptions,
    sources: Vec<Source>,
    issues: Vec<ContentError>,
    /// (kind, id) -> source index.
    origin: BTreeMap<(&'static str, String), usize>,
}

impl Ctx<'_> {
    fn issue(
        &mut self,
        severity: Severity,
        src: Option<usize>,
        entry: Option<&str>,
        field: Option<&str>,
        message: String,
    ) {
        let (file, line) = match src {
            Some(i) => {
                let s = &self.sources[i];
                (s.rel.clone(), locate(&s.text, entry, field))
            }
            None => (PathBuf::new(), None),
        };
        self.issues.push(ContentError {
            severity,
            file,
            line,
            entry: entry.map(str::to_string),
            field: field.map(str::to_string),
            message,
        });
    }

    /// Report an error for an entry of `kind`.
    pub(crate) fn entry_error(
        &mut self,
        kind: &'static str,
        id: &str,
        field: &str,
        message: impl Into<String>,
    ) {
        let src = self.origin.get(&(kind, id.to_string())).copied();
        self.issue(Severity::Error, src, Some(id), Some(field), message.into());
    }

    fn entry_warning(
        &mut self,
        kind: &'static str,
        id: &str,
        field: &str,
        message: impl Into<String>,
    ) {
        let src = self.origin.get(&(kind, id.to_string())).copied();
        self.issue(
            Severity::Warning,
            src,
            Some(id),
            Some(field),
            message.into(),
        );
    }

    fn add_source(&mut self, path: &Path) -> Option<usize> {
        let rel = path.strip_prefix(self.root).unwrap_or(path).to_path_buf();
        match std::fs::read_to_string(path) {
            Ok(text) => {
                self.sources.push(Source { rel, text });
                Some(self.sources.len() - 1)
            }
            Err(e) => {
                self.issues.push(ContentError {
                    severity: Severity::Error,
                    file: rel,
                    line: None,
                    entry: None,
                    field: None,
                    message: format!("cannot read file: {e}"),
                });
                None
            }
        }
    }

    /// Parse every `.ron` file in `dir` as a list of entries or a single entry.
    pub(crate) fn read_entries<T: DeserializeOwned>(&mut self, dir: &str) -> Vec<(T, usize)> {
        let mut out = Vec::new();
        let full = self.root.join(dir);
        let Ok(read) = std::fs::read_dir(&full) else {
            self.issues.push(ContentError {
                severity: Severity::Error,
                file: PathBuf::from(dir),
                line: None,
                entry: None,
                field: None,
                message: "folder is missing".into(),
            });
            return out;
        };
        let mut paths: Vec<PathBuf> = read
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|e| e == "ron"))
            .collect();
        paths.sort();
        for path in paths {
            let Some(src) = self.add_source(&path) else {
                continue;
            };
            let text = &self.sources[src].text;
            match ron::from_str::<Vec<T>>(text) {
                Ok(list) => out.extend(list.into_iter().map(|t| (t, src))),
                Err(list_err) => match ron::from_str::<T>(text) {
                    Ok(single) => out.push((single, src)),
                    Err(single_err) => {
                        // Report the error of the form the file most likely uses.
                        let err = if text.trim_start().starts_with('[') {
                            list_err
                        } else {
                            single_err
                        };
                        let rel = self.sources[src].rel.clone();
                        self.issues.push(ContentError {
                            severity: Severity::Error,
                            file: rel,
                            line: Some(err.span.start.line),
                            entry: None,
                            field: None,
                            message: err.code.to_string(),
                        });
                    }
                },
            }
        }
        out
    }

    /// Report an error for a field of a single-file balance (`file` as
    /// given to `read_single`).
    pub(crate) fn file_error(&mut self, file: &str, field: &str, message: impl Into<String>) {
        let src = self
            .sources
            .iter()
            .position(|s| s.rel == std::path::Path::new(file));
        self.issue(Severity::Error, src, None, Some(field), message.into());
    }

    /// The text of an optional file below the root, counted in the
    /// content checksum when it exists.
    pub(crate) fn read_optional_text(&mut self, file: &str) -> Option<String> {
        let path = self.root.join(file);
        if !path.is_file() {
            return None;
        }
        let src = self.add_source(&path)?;
        Some(self.sources[src].text.clone())
    }

    pub(crate) fn read_single<T: DeserializeOwned>(&mut self, file: &str) -> Option<(T, usize)> {
        let src = self.add_source(&self.root.join(file))?;
        match ron::from_str::<T>(&self.sources[src].text) {
            Ok(v) => Some((v, src)),
            Err(err) => {
                let rel = self.sources[src].rel.clone();
                self.issues.push(ContentError {
                    severity: Severity::Error,
                    file: rel,
                    line: Some(err.span.start.line),
                    entry: None,
                    field: None,
                    message: err.code.to_string(),
                });
                None
            }
        }
    }

    /// Build a map by id, checking the id rule and uniqueness.
    pub(crate) fn index<K: Ord + Clone + fmt::Display, T>(
        &mut self,
        kind: &'static str,
        entries: Vec<(T, usize)>,
        key: impl Fn(&T) -> K,
    ) -> BTreeMap<K, T> {
        let mut map = BTreeMap::new();
        for (entry, src) in entries {
            let k = key(&entry);
            let id = k.to_string();
            if !is_valid_content_id(&id) {
                self.issue(
                    Severity::Error,
                    Some(src),
                    Some(&id),
                    Some("id"),
                    "id must use a-z, 0-9 and _ only".into(),
                );
            }
            if map.contains_key(&k) {
                self.issue(
                    Severity::Error,
                    Some(src),
                    Some(&id),
                    Some("id"),
                    format!("duplicate {kind} id"),
                );
                continue;
            }
            self.origin.insert((kind, id), src);
            map.insert(k, entry);
        }
        map
    }
}

/// Find the line of an entry (`id: "<entry>"`) and, after it, of a field.
fn locate(text: &str, entry: Option<&str>, field: Option<&str>) -> Option<usize> {
    let lines: Vec<&str> = text.lines().collect();
    let start = match entry {
        Some(id) => {
            let needle = format!("\"{id}\"");
            lines
                .iter()
                .position(|l| l.contains("id:") && l.contains(&needle))?
        }
        None => 0,
    };
    if let Some(field) = field.filter(|f| *f != "id") {
        let needle = format!("{field}:");
        for (i, line) in lines.iter().enumerate().skip(start) {
            if i > start && entry.is_some() && line.trim_start().starts_with("id:") {
                break;
            }
            if line.trim_start().starts_with(&needle) {
                return Some(i + 1);
            }
        }
    }
    Some(start + 1)
}

fn is_valid_text_key(key: &str) -> bool {
    let mut chars = key.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_lowercase())
        && key
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !key.ends_with('-')
        && !key.contains("--")
}

pub(crate) fn load(root: &Path, options: &LoadOptions) -> Result<Loaded, Vec<ContentError>> {
    let mut ctx = Ctx {
        root,
        options,
        sources: Vec::new(),
        issues: Vec::new(),
        origin: BTreeMap::new(),
    };

    let goods = ctx.read_entries::<GoodsGroup>("content/goods");
    let goods = ctx.index("goods", goods, |g| g.id.clone());
    let tiers = ctx.read_entries::<ParcelTier>("content/parcels/tiers");
    let parcel_tiers = ctx.index("parcel_tier", tiers, |t| t.id.clone());
    let add_ons = ctx.read_entries::<AddOn>("content/parcels/add_ons");
    let add_ons = ctx.index("add_on", add_ons, |a| a.id.clone());
    let price_tiers = ctx.read_entries::<PriceTier>("content/parcels/price_tiers");
    let price_tiers = ctx.index("price_tier", price_tiers, |t| t.id.clone());
    let manufacturers = ctx.read_entries::<Manufacturer>("content/manufacturers");
    let manufacturers = ctx.index("manufacturer", manufacturers, |m| m.id.clone());
    let vehicles = ctx.read_entries::<Vehicle>("content/vehicles");
    let vehicles = ctx.index("vehicle", vehicles, |v| v.id.clone());
    let buildings = ctx.read_entries::<Building>("content/buildings");
    let buildings = ctx.index("building", buildings, |b| b.id.clone());
    let worldgen = ctx.read_entries::<WorldGen>("content/worldgen");
    let worldgen = ctx.index("worldgen", worldgen, |w| w.id.clone());
    let setups = ctx.read_entries::<Setup>("content/setups");
    let setups = ctx.index("setup", setups, |s| s.id.clone());
    let grounds = ctx.read_entries::<GroundType>("content/terrain");
    let grounds = ctx.index("ground", grounds, |g| g.ground.as_str().to_string());
    let grounds: BTreeMap<Ground, GroundType> =
        grounds.into_values().map(|g| (g.ground, g)).collect();
    let biomes = ctx.read_entries::<Biome>("content/biomes");
    let biomes = ctx.index("biome", biomes, |b| b.id.clone());
    let resources = ctx.read_entries::<Resource>("content/resources");
    let resources = ctx.index("resource", resources, |r| r.id.clone());
    let industries = ctx.read_entries::<Industry>("content/industries");
    let industries = ctx.index("industry", industries, |i| i.id.clone());
    let grid_parts = ctx.read_entries::<GridPart>("content/grid_parts");
    let grid_parts = ctx.index("grid_part", grid_parts, |p| p.id.clone());
    let standard_plots = ctx.read_entries::<StandardPlot>("content/standard_plots");
    let standard_plots = ctx.index("standard_plot", standard_plots, |p| p.id.clone());
    let building = building::read(&mut ctx);

    let time = ctx.read_single::<TimeBalance>("balance/time.ron");
    let citizens = ctx.read_single::<CitizenBalance>("balance/citizens.ron");
    let prices = ctx.read_single::<PriceBalance>("balance/prices.ron");
    let economy = ctx.read_single::<EconomyBalance>("balance/economy.ron");
    let licenses = ctx.read_single::<LicenseBalance>("balance/licenses.ron");
    let customs = ctx.read_single::<CustomsBalance>("balance/customs.ron");
    let ranking = ctx.read_single::<RankingBalance>("balance/ranking.ron");
    let fleet = ctx.read_single::<FleetBalance>("balance/fleet.ron");
    let traffic = ctx.read_single::<TrafficBalance>("balance/traffic.ron");
    let land = ctx.read_single::<LandBalance>("balance/land.ron");

    let chain = crate::chain::load(&mut ctx);
    let (
        Some((time, time_src)),
        Some((citizens, cit_src)),
        Some((prices, price_src)),
        Some((economy, _)),
        Some((licenses, _)),
        Some((customs, _)),
        Some((ranking, _)),
        Some((fleet, _)),
        Some((traffic, _)),
        Some((land, _)),
    ) = (
        time, citizens, prices, economy, licenses, customs, ranking, fleet, traffic, land,
    )
    else {
        return Err(ctx.issues);
    };
    let content = ContentSet {
        goods,
        parcel_tiers,
        add_ons,
        price_tiers,
        manufacturers,
        vehicles,
        buildings,
        worldgen,
        setups,
        grounds,
        biomes,
        resources,
        industries,
        grid_parts,
        standard_plots,
        chain,
        building,
        balance: Balance {
            time,
            citizens,
            prices,
            economy,
            licenses,
            customs,
            ranking,
            fleet,
            traffic,
            land,
        },
    };
    validate(&mut ctx, &content, [time_src, cit_src, price_src]);
    crate::chain::validate(&mut ctx, &content);

    let (errors, warnings): (Vec<_>, Vec<_>) = ctx
        .issues
        .into_iter()
        .partition(|i| i.severity == Severity::Error);
    if errors.is_empty() {
        Ok(Loaded { content, warnings })
    } else {
        Err(errors)
    }
}

fn validate_ranking(ctx: &mut Ctx<'_>, c: &ContentSet) {
    let r = &c.balance.ranking;
    let checks: [(&str, bool, &str); 4] = [
        (
            "value_cents_per_point",
            r.value_cents_per_point > 0,
            "must be greater than 0",
        ),
        (
            "window_days",
            r.window_days > 0 && r.expected_speed_kmh > 0,
            "window and reference speed must be greater than 0",
        ),
        (
            "pace_min_permille",
            r.pace_min_permille > 0 && r.pace_min_permille <= r.pace_max_permille,
            "needs 0 < pace_min_permille <= pace_max_permille",
        ),
        (
            "delivered_points",
            r.delivered_points >= 0 && r.in_transit_points >= 0,
            "points must not be negative",
        ),
    ];
    for (field, ok, msg) in checks {
        if !ok {
            ctx.entry_error("balance", "ranking", field, msg);
        }
    }
    let e = &c.balance.economy;
    if e.vehicle_writeoff_days == 0 || e.vehicle_residual_permille > 1000 {
        ctx.entry_error(
            "balance",
            "economy",
            "vehicle_writeoff_days",
            "write-off needs at least one day and a residual of at most 1000 permille",
        );
    }
}

fn validate_land(ctx: &mut Ctx<'_>, l: &LandBalance) {
    let mut err = |field: &str, msg: &str| ctx.entry_error("balance", "land", field, msg);
    if l.fine_m == 0 || l.cell_m == 0 || !l.cell_m.is_multiple_of(l.fine_m) {
        err("cell_m", "cell_m must be a whole multiple of fine_m, both above 0");
    }
    if l.min_side_m == 0 || l.min_side_m > l.max_side_m || !l.min_side_m.is_multiple_of(l.fine_m.max(1)) {
        err("min_side_m", "needs 0 < min_side_m <= max_side_m, in whole fine_m");
    }
    if l.max_rects == 0 || l.sample_m == 0 {
        err("max_rects", "max_rects and sample_m must be greater than 0");
    }
    if l.price_cents_per_m2 <= 0 || l.levelling_cents_per_m3 < 0 || l.centre_radius_m == 0 {
        err("price_cents_per_m2", "prices must be positive and centre_radius_m above 0");
    }
    if l.tax_ppm_per_day < 0 || l.tax_extra_ppm_per_km2 < 0 {
        err("tax_ppm_per_day", "land tax rates must not be negative");
    }
    let mut seen = std::collections::BTreeSet::new();
    for s in &l.sites {
        if !seen.insert(s.id.as_str()) {
            err("sites", &format!("site {} appears twice", s.id));
        }
        if !is_valid_text_key(&s.name_key) || !protocol::ids::is_valid_content_id(&s.id) {
            err("sites", &format!("site {}: id or name_key is not valid", s.id));
        }
        if s.min_width_m > s.min_length_m || s.min_length_m > l.max_side_m {
            err("sites", &format!("site {}: needs min_width_m <= min_length_m <= max_side_m", s.id));
        }
    }
}

fn validate(ctx: &mut Ctx<'_>, c: &ContentSet, balance_src: [usize; 3]) {
    validate_grid_parts(ctx, c);
    validate_standard_plots(ctx, c);
    building::validate(ctx, c);
    validate_ranking(ctx, c);
    validate_fleet(ctx, &c.balance.fleet);
    validate_traffic(ctx, &c.balance.traffic);
    validate_customs(ctx, c);
    validate_land(ctx, &c.balance.land);
    let l = &c.balance.licenses;
    if l.base_price_cents <= 0 || l.fee_cents < 0 {
        ctx.entry_error(
            "balance",
            "licenses",
            "base_price_cents",
            "prices must be positive",
        );
    }
    if [
        l.fee_interval_days,
        l.missed_fees_to_revoke,
        l.warnings_to_revoke,
        l.warning_days,
    ]
    .contains(&0)
    {
        ctx.entry_error(
            "balance",
            "licenses",
            "fee_interval_days",
            "intervals, limits and the warning period must be greater than 0",
        );
    }
    let key = |ctx: &mut Ctx<'_>, kind: &'static str, id: &str, field: &str, k: &str| {
        if !is_valid_text_key(k) {
            ctx.entry_error(
                kind,
                id,
                field,
                format!("text key {k:?} must use a-z, 0-9 and - only"),
            );
        }
    };

    for g in c.goods.values() {
        key(ctx, "goods", g.id.as_str(), "name_key", &g.name_key);
        key(ctx, "goods", g.id.as_str(), "desc_key", &g.desc_key);
        for t in &g.typical_tiers {
            if !c.parcel_tiers.contains_key(t) {
                ctx.entry_error(
                    "goods",
                    g.id.as_str(),
                    "typical_tiers",
                    format!("unknown parcel tier {t}"),
                );
            }
        }
    }

    let mut orders = BTreeSet::new();
    for t in c.parcel_tiers.values() {
        key(ctx, "parcel_tier", t.id.as_str(), "name_key", &t.name_key);
        key(
            ctx,
            "parcel_tier",
            t.id.as_str(),
            "example_key",
            &t.example_key,
        );
        if t.max_weight_g == 0 {
            ctx.entry_error(
                "parcel_tier",
                t.id.as_str(),
                "max_weight_g",
                "must be greater than 0",
            );
        }
        if !orders.insert(t.order) {
            ctx.entry_error("parcel_tier", t.id.as_str(), "order", "order is used twice");
        }
        let size = t.size_mm;
        let flat_ok = size.w > 0 && size.h > 0 && size.d == 0;
        let solid_ok = size.dims().iter().all(|&d| d > 0);
        match t.kind {
            ShipmentKind::Letter if !flat_ok => ctx.entry_error(
                "parcel_tier",
                t.id.as_str(),
                "size_mm",
                "a letter is flat: w and h greater than 0, d = 0",
            ),
            ShipmentKind::Parcel if !solid_ok => ctx.entry_error(
                "parcel_tier",
                t.id.as_str(),
                "size_mm",
                "all sizes must be greater than 0",
            ),
            _ => {}
        }
    }

    // Parcels stack without gaps: every edge divides each vehicle's grid
    // cell, and two parcels of one tier make the next (A-series rule).
    let mut parcels: Vec<&ParcelTier> = c
        .parcel_tiers
        .values()
        .filter(|t| t.kind == ShipmentKind::Parcel)
        .collect();
    parcels.sort_by_key(|t| t.order);
    for t in &parcels {
        for v in c.vehicles.values() {
            let cell = v.interior_grid.cell_mm;
            if cell > 0
                && t.size_mm
                    .dims()
                    .iter()
                    .any(|&d| d > cell || d == 0 || cell % d != 0)
            {
                ctx.entry_error(
                    "parcel_tier",
                    t.id.as_str(),
                    "size_mm",
                    format!(
                        "every edge must divide the {cell} mm grid cell of vehicle {}",
                        v.id.as_str()
                    ),
                );
            }
        }
    }
    for pair in parcels.windows(2) {
        let (small, big) = (pair[0], pair[1]);
        if small.size_mm.volume_mm3() * 2 != big.size_mm.volume_mm3() {
            ctx.entry_error(
                "parcel_tier",
                big.id.as_str(),
                "size_mm",
                format!(
                    "must hold exactly two parcels of tier {} (A-series rule)",
                    small.id.as_str()
                ),
            );
        }
    }

    for a in c.add_ons.values() {
        key(ctx, "add_on", a.id.as_str(), "name_key", &a.name_key);
        key(ctx, "add_on", a.id.as_str(), "desc_key", &a.desc_key);
        if a.applies_to.is_empty() {
            ctx.entry_error(
                "add_on",
                a.id.as_str(),
                "applies_to",
                "must name at least one shipment kind",
            );
        }
    }

    for t in c.price_tiers.values() {
        key(ctx, "price_tier", t.id.as_str(), "name_key", &t.name_key);
    }
    for m in c.manufacturers.values() {
        key(ctx, "manufacturer", m.id.as_str(), "name_key", &m.name_key);
    }

    // Planes are the fastest means of transport (Keith, 07.12.2026): every
    // other vehicle is slower than the slowest plane.
    let slowest_plane = c
        .vehicles
        .values()
        .filter(|v| v.class == VehicleClass::Plane)
        .map(|v| v.speed_kmh)
        .min();
    if let Some(plane) = slowest_plane {
        for v in c
            .vehicles
            .values()
            .filter(|v| v.class != VehicleClass::Plane)
        {
            if v.speed_kmh >= plane {
                ctx.entry_error(
                    "vehicle",
                    v.id.as_str(),
                    "speed_kmh",
                    format!("must be below the slowest plane ({plane} km/h)"),
                );
            }
        }
    }

    for v in c.vehicles.values() {
        let id = v.id.as_str();
        key(ctx, "vehicle", id, "name_key", &v.name_key);
        if !c.manufacturers.contains_key(&v.manufacturer) {
            ctx.entry_error(
                "vehicle",
                id,
                "manufacturer",
                format!("unknown manufacturer {}", v.manufacturer),
            );
        }
        if v.price_cents <= 0 {
            ctx.entry_error("vehicle", id, "price_cents", "must be greater than 0");
        }
        if v.maintenance_cents_per_day < 0 {
            ctx.entry_error(
                "vehicle",
                id,
                "maintenance_cents_per_day",
                "must not be negative",
            );
        }
        if v.speed_kmh == 0 {
            ctx.entry_error("vehicle", id, "speed_kmh", "must be greater than 0");
        }
        if v.fuel.range_km() == 0 {
            ctx.entry_error(
                "vehicle",
                id,
                "fuel",
                "consumption and tank or battery must be greater than 0",
            );
        }
        if v.service_interval_km == 0 || v.service_cents <= 0 {
            ctx.entry_error(
                "vehicle",
                id,
                "service_interval_km",
                "service interval and service costs must be greater than 0",
            );
        }
        let g = v.interior_grid;
        if g.w == 0 || g.h == 0 || g.levels == 0 || g.cell_mm == 0 {
            ctx.entry_error(
                "vehicle",
                id,
                "interior_grid",
                "all sizes must be greater than 0",
            );
        }
        check_asset(ctx, "vehicle", id, "model", &v.model);
        match (v.class, v.containers) {
            (VehicleClass::Ship, None) => ctx.entry_error(
                "vehicle",
                id,
                "containers",
                "a ship needs its container load",
            ),
            (VehicleClass::Ship, Some(load)) if load.capacity() == 0 => ctx.entry_error(
                "vehicle",
                id,
                "containers",
                "bays, rows and tiers must be greater than 0",
            ),
            (class, Some(_)) if class != VehicleClass::Ship => ctx.entry_error(
                "vehicle",
                id,
                "containers",
                "only ships carry containers on deck",
            ),
            _ => {}
        }
    }

    for b in c.buildings.values() {
        let id = b.id.as_str();
        key(ctx, "building", id, "name_key", &b.name_key);
        if b.kind == BuildingKind::Home && b.residents == 0 {
            ctx.entry_error(
                "building",
                id,
                "residents",
                "a home needs at least 1 resident",
            );
        }
        if matches!(b.kind, BuildingKind::Workplace | BuildingKind::Shop) && b.jobs == 0 {
            ctx.entry_error(
                "building",
                id,
                "jobs",
                "a workplace or shop needs at least 1 job",
            );
        }
        if b.footprint_m.0 == 0 || b.footprint_m.1 == 0 {
            ctx.entry_error("building", id, "footprint_m", "must be greater than 0");
        }
        if b.storeys.0 == 0 || b.storeys.0 > b.storeys.1 {
            ctx.entry_error("building", id, "storeys", "needs 1 <= fewest <= most");
        }
        if b.zone
            .is_some_and(|z| z < Zone::Trade || b.kind == BuildingKind::Home)
        {
            ctx.entry_error(
                "building",
                id,
                "zone",
                "is trade or industry, for workplaces and shops",
            );
        }
        if b.ground.is_some() && b.kind == BuildingKind::Home {
            ctx.entry_error("building", id, "ground", "is for shops and workplaces only");
        }
        match (b.kind, b.wealth) {
            (BuildingKind::Home, None) => {
                ctx.entry_error("building", id, "wealth", "a home needs a wealth level")
            }
            (kind, Some(_)) if kind != BuildingKind::Home => {
                ctx.entry_error("building", id, "wealth", "only homes have a wealth level")
            }
            _ => {}
        }
        // Only landmarks are models; houses, shops and halls are built by code.
        if b.models.is_empty() && b.form == BuildingForm::Landmark {
            ctx.entry_error("building", id, "models", "a landmark needs at least one model");
        }
        if b.hall.is_some() && (b.zone.is_none() || b.form != BuildingForm::Detached) {
            ctx.entry_error(
                "building",
                id,
                "hall",
                "a hall stands free in an estate: needs a zone",
            );
        }
        if b.forecourt_m > 0 && b.hall.is_none() {
            ctx.entry_error("building", id, "forecourt_m", "only halls have a forecourt");
        }
        match b.form {
            BuildingForm::Row | BuildingForm::Corner if b.kind != BuildingKind::Home => {
                ctx.entry_error("building", id, "form", "row and corner houses are homes")
            }
            BuildingForm::Landmark if b.kind == BuildingKind::Home => {
                ctx.entry_error("building", id, "form", "a landmark is not a home")
            }
            _ => {}
        }
        let mut seen = BTreeSet::new();
        for m in &b.models {
            if !seen.insert(m) {
                ctx.entry_error(
                    "building",
                    id,
                    "models",
                    format!("model {m} is listed twice"),
                );
            }
            // The plot must hold every variant, or neighbours overlap.
            let size = check_asset(ctx, "building", id, "models", m)
                .and_then(|f| crate::assets::model_size_m(&f));
            if let Some((x, _, z)) = size {
                let (w, d) = b.footprint_m;
                if f64::from(w) < x || f64::from(d) < z {
                    ctx.entry_error(
                        "building",
                        id,
                        "footprint_m",
                        format!("model {m} is {x} × {z} m and does not fit ({w}, {d})"),
                    );
                }
            }
        }
    }

    for w in c.worldgen.values() {
        let id = w.id.as_str();
        if w.syllables.len() < 4 {
            ctx.entry_error("worldgen", id, "syllables", "needs at least 4 syllables");
        }
        if w.name_syllables_min == 0 || w.name_syllables_min > w.name_syllables_max {
            ctx.entry_error(
                "worldgen",
                id,
                "name_syllables_min",
                "must be at least 1 and not above name_syllables_max",
            );
        }
        if w.given_names.female.is_empty() || w.given_names.male.is_empty() {
            ctx.entry_error("worldgen", id, "given_names", "needs female and male names");
        }
        validate_streets(ctx, id, &w.streets);
        let g = w.build_grid;
        if g.fine_m == 0 || g.module_m % g.fine_m != 0 || g.coarse_m % g.module_m.max(1) != 0 {
            ctx.entry_error(
                "worldgen",
                id,
                "build_grid",
                "fine_m must be above 0 and divide module_m, module_m must divide coarse_m",
            );
        }
        if w.citizens_per_shop == 0 {
            ctx.entry_error(
                "worldgen",
                id,
                "citizens_per_shop",
                "must be greater than 0",
            );
        }
        // Citizens live in homes of their own wealth level, so every level
        // with a share needs at least one home type.
        let shares = c.balance.citizens.class_share_permille;
        for wealth in Wealth::ALL {
            let has_home = w.homes.iter().any(|(bt, _)| {
                c.buildings
                    .get(bt)
                    .is_some_and(|b| b.wealth == Some(wealth))
            });
            if shares[wealth.index()] > 0 && !has_home {
                ctx.entry_error(
                    "worldgen",
                    id,
                    "homes",
                    format!("needs a home for wealth level {wealth:?}"),
                );
            }
        }
        for (bt, _) in &w.landmarks {
            if c.buildings.get(bt).map(|b| b.form) != Some(BuildingForm::Landmark) {
                ctx.entry_error(
                    "worldgen",
                    id,
                    "landmarks",
                    format!("{bt} is not a building type of form Landmark"),
                );
            }
        }
        if let Some(bt) = &w.sorting_centre
            && c.buildings.get(bt).is_none_or(|b| b.hall.is_none() || b.zone.is_none())
        {
            ctx.entry_error("worldgen", id, "sorting_centre", format!("{bt} is not a hall of an estate"));
        }
        if let Some(bt) = &w.station
            && c.buildings.get(bt).is_none_or(|b| b.hall.is_some() || b.form != BuildingForm::Detached)
        {
            ctx.entry_error("worldgen", id, "station", format!("{bt} is not a detached building"));
        }
        for (bt, _) in w.homes.iter().chain(&w.workplaces).chain(&w.shops) {
            if c.buildings
                .get(bt)
                .is_some_and(|b| b.form != BuildingForm::Detached)
            {
                ctx.entry_error(
                    "worldgen",
                    id,
                    "homes",
                    format!(
                        "{bt} is not detached: row, corner and landmark types are placed by plot"
                    ),
                );
            }
        }
        for (field, list, kind) in [
            ("homes", &w.homes, BuildingKind::Home),
            ("workplaces", &w.workplaces, BuildingKind::Workplace),
            ("shops", &w.shops, BuildingKind::Shop),
        ] {
            if list.is_empty() {
                ctx.entry_error("worldgen", id, field, "needs at least one building type");
            }
            for (bt, weight) in list {
                match c.buildings.get(bt) {
                    None => ctx.entry_error(
                        "worldgen",
                        id,
                        field,
                        format!("unknown building type {bt}"),
                    ),
                    Some(b) if b.kind != kind => ctx.entry_error(
                        "worldgen",
                        id,
                        field,
                        format!("building type {bt} is a {:?}, not a {kind:?}", b.kind),
                    ),
                    _ => {}
                }
                if *weight == 0 {
                    ctx.entry_error(
                        "worldgen",
                        id,
                        field,
                        format!("weight of {bt} must be greater than 0"),
                    );
                }
            }
        }
    }

    for s in c.setups.values() {
        let id = s.id.as_str();
        key(ctx, "setup", id, "name_key", &s.name_key);
        if !c.worldgen.contains_key(&s.worldgen) {
            ctx.entry_error(
                "setup",
                id,
                "worldgen",
                format!("unknown worldgen {}", s.worldgen),
            );
        }
        match c
            .worldgen
            .get(&s.worldgen)
            .map(|w| w.planets.get(&s.planet))
        {
            Some(None) => {
                ctx.entry_error(
                    "setup",
                    id,
                    "planet",
                    format!("unknown planet {}", s.planet),
                );
            }
            Some(Some(pl)) if s.countries.is_some_and(|n| n == 0 || u32::from(n) > pl.countries) => {
                ctx.entry_error(
                    "setup",
                    id,
                    "countries",
                    format!("planet {} has {} countries", s.planet, pl.countries),
                );
            }
            Some(Some(pl))
                if u32::from(s.cities)
                    > s.countries.map_or(pl.countries, u32::from) * pl.cities_per_country =>
            {
                ctx.entry_error(
                    "setup",
                    id,
                    "cities",
                    format!(
                        "planet {} has only {} towns",
                        s.planet,
                        pl.countries * pl.cities_per_country
                    ),
                );
            }
            _ => {}
        }
        if s.cities == 0 {
            ctx.entry_error("setup", id, "cities", "must be at least 1");
        }
        if s.citizens == 0 {
            ctx.entry_error("setup", id, "citizens", "must be at least 1");
        }
        if s.start_capital_cents < 0 {
            ctx.entry_error("setup", id, "start_capital_cents", "must not be negative");
        }
    }

    validate_terrain(ctx, c);
    validate_balance(ctx, c, balance_src);
}

/// Grid editor parts: roles, sizes, staff and scanner read values.
fn validate_standard_plots(ctx: &mut Ctx<'_>, c: &ContentSet) {
    for p in c.standard_plots.values() {
        let id = p.id.as_str();
        if !is_valid_text_key(&p.name_key) {
            ctx.entry_error("standard_plot", id, "name_key", "text key must use a-z, 0-9 and - only");
        }
        if p.cols == 0 || p.rows == 0 {
            ctx.entry_error("standard_plot", id, "cols", "cols and rows must be above 0");
        }
    }
}

fn validate_grid_parts(ctx: &mut Ctx<'_>, c: &ContentSet) {
    for p in c.grid_parts.values() {
        let id = p.id.as_str();
        for (field, k) in [("name_key", &p.name_key), ("desc_key", &p.desc_key)] {
            if !is_valid_text_key(k) {
                ctx.entry_error(
                    "grid_part",
                    id,
                    field,
                    format!("text key {k:?} must use a-z, 0-9 and - only"),
                );
            }
        }
        if p.sites.is_empty() {
            ctx.entry_error("grid_part", id, "sites", "needs at least one site");
        }
        if p.size_cells.0 == 0 || p.size_cells.1 == 0 || p.levels == 0 {
            ctx.entry_error(
                "grid_part",
                id,
                "size_cells",
                "size and levels must be at least 1",
            );
        }
        if p.role.serves_vehicles() {
            if p.vehicles_per_day == 0 || p.throughput_per_hour != 0 {
                ctx.entry_error(
                    "grid_part",
                    id,
                    "vehicles_per_day",
                    "parts for vehicles count vehicles per day, not parcels per hour",
                );
            }
            if !p
                .sites
                .iter()
                .all(|s| matches!(s, GridSite::SortCentre | GridSite::FleetYard))
            {
                ctx.entry_error(
                    "grid_part",
                    id,
                    "sites",
                    "parts for vehicles belong in sort centres and fleet yards",
                );
            }
        } else if p.throughput_per_hour == 0 || p.vehicles_per_day != 0 {
            ctx.entry_error(
                "grid_part",
                id,
                "throughput_per_hour",
                "parts for parcels count parcels per hour, at least 1",
            );
        }
        if p.price_cents < 0 || p.upkeep_cents_per_day < 0 {
            ctx.entry_error("grid_part", id, "price_cents", "costs must not be negative");
        }
        let needs_staff = matches!(
            p.role,
            GridRole::Unload | GridRole::ManualCheck | GridRole::ServiceBay
        );
        if needs_staff && p.staff == 0 {
            ctx.entry_error(
                "grid_part",
                id,
                "staff",
                "unloading, manual checks and service bays need staff",
            );
        }
        // A letter sorter reads like a scanner and drops into compartments
        // like a chute sorter (track E, open question 41).
        let sorts = matches!(p.role, GridRole::ChuteSorter | GridRole::LetterSorter);
        let reads = matches!(p.role, GridRole::Scanner | GridRole::LetterSorter);
        if sorts != (p.chutes > 0) {
            ctx.entry_error(
                "grid_part",
                id,
                "chutes",
                "only chute and letter sorters have chutes, and at least one",
            );
        }
        match (&p.scanner, reads) {
            (None, true) => ctx.entry_error(
                "grid_part",
                id,
                "scanner",
                "a scanner needs its read values",
            ),
            (Some(_), false) => {
                ctx.entry_error("grid_part", id, "scanner", "only scanners and letter sorters have read values")
            }
            (Some(s), true) => {
                let all = [
                    s.fail_printed_permille,
                    s.fail_handwritten_permille,
                    s.fail_damaged_permille,
                ];
                if all.iter().any(|&v| v > 1000) {
                    ctx.entry_error(
                        "grid_part",
                        id,
                        "scanner",
                        "failure rates are permille, at most 1000",
                    );
                }
                if s.fail_printed_permille > s.fail_handwritten_permille
                    || s.fail_handwritten_permille > s.fail_damaged_permille
                {
                    ctx.entry_error(
                        "grid_part",
                        id,
                        "scanner",
                        "printed labels must read best, damaged labels worst",
                    );
                }
            }
            (None, false) => {}
        }
    }
}

fn validate_customs(ctx: &mut Ctx<'_>, c: &ContentSet) {
    let b = &c.balance.customs;
    let mut err = |field: &str, msg: String| ctx.entry_error("balance", "customs", field, msg);
    let times = [b.road_minutes, b.rail_minutes, b.sea_minutes, b.air_minutes];
    if b.transit_check_minutes == 0 || times.iter().any(|&t| t <= b.transit_check_minutes) {
        err(
            "transit_check_minutes",
            "a transit check must take time and be shorter than every clearance".into(),
        );
    }
    if b.road_minutes >= b.rail_minutes.min(b.air_minutes)
        || b.sea_minutes <= b.rail_minutes.max(b.air_minutes)
    {
        err(
            "road_minutes",
            "the road crossing must be the fastest post and the harbour the slowest".into(),
        );
    }
    if b.trusted_time_permille == 0 || b.trusted_time_permille >= 1000 {
        err("trusted_time_permille", "must be between 1 and 999".into());
    }
    if [
        b.road_per_hour,
        b.rail_per_hour,
        b.sea_per_hour,
        b.air_per_hour,
    ]
    .contains(&0)
    {
        err(
            "road_per_hour",
            "every post needs a throughput above 0".into(),
        );
    }
    if b.country_rate_min_permille == 0 || b.country_rate_min_permille > b.country_rate_max_permille
    {
        err(
            "country_rate_min_permille",
            "needs 0 < country_rate_min_permille <= country_rate_max_permille".into(),
        );
    }
    if b.inspect_permille > 1000 {
        err("inspect_permille", "must be at most 1000".into());
    }
    // Exactly one positive fee per tier, never falling with the size.
    let mut tiers: Vec<_> = c.parcel_tiers.values().collect();
    tiers.sort_by_key(|t| t.order);
    let mut last = 0;
    for t in tiers {
        let mut fees = b
            .fee_cents
            .iter()
            .filter(|(id, _)| *id == t.id)
            .map(|(_, v)| *v);
        match (fees.next(), fees.next()) {
            (Some(fee), None) if fee > 0 && fee >= last => last = fee,
            (Some(_), None) => err(
                "fee_cents",
                format!(
                    "the fee of parcel tier {} must be positive and not below a smaller tier",
                    t.id
                ),
            ),
            _ => err(
                "fee_cents",
                format!("parcel tier {} needs exactly one fee", t.id),
            ),
        }
    }
    for (id, _) in &b.fee_cents {
        if !c.parcel_tiers.contains_key(id) {
            err("fee_cents", format!("unknown parcel tier {id}"));
        }
    }
}

fn validate_traffic(ctx: &mut Ctx<'_>, t: &TrafficBalance) {
    let mut err = |field: &str, msg: &str| ctx.entry_error("balance", "traffic", field, msg);
    let (l, s, m) = t.speed_kmh;
    if l == 0 || l > s || s > m || m > 200 {
        err(
            "speed_kmh",
            "speeds must be positive, rise with the road class and stay below 200",
        );
    }
    if t.junction_speed_kmh == 0 || t.junction_speed_kmh > l {
        err(
            "junction_speed_kmh",
            "must be positive and at most the speed on a lane",
        );
    }
    if t.car_length_dm < 20 || t.gap_dm == 0 {
        err(
            "car_length_dm",
            "a car is at least 2 m long and keeps a gap",
        );
    }
    if t.queue_gap_dm == 0 || t.queue_gap_dm > t.gap_dm {
        err(
            "queue_gap_dm",
            "a queue keeps a gap, at most the gap while driving",
        );
    }
    let l = t.lane_width_cm;
    if l.0 > l.1 || l.1 > l.2 || l.2 > t.country_lane_width_cm || t.country_lane_width_cm > t.motorway_lane_width_cm {
        err("lane_width_cm", "lanes widen with the road class, up to the motorway");
    }
    if [l.0, l.1, l.2].iter().any(|w| !(w * 2).is_multiple_of(10)) {
        err("lane_width_cm", "two lanes make a carriageway of whole decimetres");
    }
    if l.0 < t.car_width_dm * 10 + 2 * t.lane_margin_cm {
        err("lane_width_cm", "a car fits in the narrowest lane with its margin on both sides");
    }
    if t.bay_dm < t.car_length_dm + 10 {
        err("bay_dm", "a bay is longer than a car");
    }
    if t.bus_bay_dm == 0 || t.bus_bay_min_way_dm < 2 * t.bus_bay_dm || t.bus_stop_gap_dm < t.bus_bay_min_way_dm {
        err("bus_bay_min_way_dm", "a main road with a bus bay is at least twice as long as the bay");
    }
    let s = t.sidewalk_dm;
    if s.0 == 0 || s.1 == 0 || s.2 == 0 {
        err("sidewalk_dm", "every road class has sidewalks");
    }
    if t.crossing_dm == 0 || t.stop_line_dm <= t.crossing_dm {
        err("stop_line_dm", "the stop line lies behind the crossing");
    }
    if t.signal_clear_ms == 0 || t.signal_clear_ms > t.signal_car_green_ms {
        err("signal_clear_ms", "a clearance after green, shorter than the green");
    }
    if t.bus_interval_minutes == 0 || t.bus_service_hours.0 >= t.bus_service_hours.1 || t.bus_service_hours.1 > 24 {
        err("bus_interval_minutes", "buses run at an interval within service hours of one day");
    }
    if t.bus_cells == 0 || t.bus_stop_spacing_dm.0 >= t.bus_stop_spacing_dm.1 {
        err("bus_cells", "a bus takes a cell or more; stops lie between two distances");
    }
    if t.signal_car_green_ms < 5000 || t.signal_walk_green_ms < 5000 {
        err("signal_car_green_ms", "green phases last at least 5 s");
    }
    if t.street_slowdown == 0 || t.street_slowdown > 1000 {
        err("street_slowdown", "must be between 1 and 1000");
    }
}

fn validate_fleet(ctx: &mut Ctx<'_>, f: &FleetBalance) {
    let mut err = |field: &str, msg: &str| ctx.entry_error("balance", "fleet", field, msg);
    if f.diesel_cents_per_l <= 0 || f.power_cents_per_kwh <= 0 {
        err("diesel_cents_per_l", "fuel prices must be positive");
    }
    if f.own_fuel_discount_permille >= 1000 {
        err("own_fuel_discount_permille", "must be below 1000");
    }
    if f.own_service_minutes >= f.public_service_minutes {
        err(
            "own_service_minutes",
            "an own service bay must be faster than a public workshop",
        );
    }
    if f.range_reserve_permille >= f.default_refuel_below_permille
        || f.default_refuel_below_permille >= 1000
    {
        err(
            "default_refuel_below_permille",
            "must lie between the range reserve and a full tank",
        );
    }
    let (lo, hi) = (
        f.service_interval_min_permille,
        f.service_interval_max_permille,
    );
    if lo == 0 || lo > 1000 || hi < 1000 {
        err(
            "service_interval_min_permille",
            "the manufacturer's interval (1000) must lie within min and max",
        );
    }
    if f.tow_base_cents < 0 || f.tow_cents_per_km < 0 {
        err("tow_base_cents", "costs must not be negative");
    }
    if f.repair_permille_of_service < 1000 {
        err(
            "repair_permille_of_service",
            "a repair after a breakdown costs at least a service",
        );
    }
}

fn check_asset(
    ctx: &mut Ctx<'_>,
    kind: &'static str,
    id: &str,
    field: &str,
    model: &str,
) -> Option<crate::assets::ModelFile> {
    if !is_valid_content_id(model) {
        ctx.entry_error(
            kind,
            id,
            field,
            format!("asset id {model:?} must use a-z, 0-9 and _ only"),
        );
        return None;
    }
    let found = crate::assets::resolve_model(ctx.root, model);
    if found.is_none() {
        let dir = crate::assets::model_dir(model);
        let msg = format!("3D model {}/{model}_v*.glb is missing", dir.display());
        if ctx.options.strict_assets {
            ctx.entry_error(kind, id, field, msg);
        } else {
            ctx.entry_warning(kind, id, field, msg);
        }
    }
    found
}

fn validate_terrain(ctx: &mut Ctx<'_>, c: &ContentSet) {
    for ground in Ground::ALL {
        match c.grounds.get(&ground) {
            None => ctx.issue(
                Severity::Error,
                None,
                Some(ground.as_str()),
                Some("ground"),
                format!("content/terrain needs an entry for ground {ground:?}"),
            ),
            Some(g) => {
                let id = ground.as_str();
                let texture = ctx
                    .root
                    .join("assets/terrain")
                    .join(format!("{}.png", g.texture));
                if !is_valid_content_id(&g.texture) {
                    ctx.entry_error(
                        "ground",
                        id,
                        "texture",
                        "texture name must use a-z, 0-9 and _ only",
                    );
                } else if !texture.exists() {
                    let msg = format!("texture assets/terrain/{}.png is missing", g.texture);
                    if ctx.options.strict_assets {
                        ctx.entry_error("ground", id, "texture", msg);
                    } else {
                        ctx.entry_warning("ground", id, "texture", msg);
                    }
                }
            }
        }
    }

    for r in c.resources.values() {
        check_asset(ctx, "resource", r.id.as_str(), "model", &r.model);
    }

    for i in c.industries.values() {
        let id = i.id.as_str();
        if i.inputs.is_empty() {
            ctx.entry_error("industry", id, "inputs", "needs at least one resource");
        }
        for r in &i.inputs {
            if !c.resources.contains_key(r) {
                ctx.entry_error("industry", id, "inputs", format!("unknown resource {r}"));
            }
        }
        if i.ships.is_empty() {
            ctx.entry_error("industry", id, "ships", "needs at least one goods group");
        }
        for g in &i.ships {
            if !c.goods.contains_key(g) {
                ctx.entry_error("industry", id, "ships", format!("unknown goods group {g}"));
            }
        }
    }

    for b in c.biomes.values() {
        let id = b.id.as_str();
        if b.snow_above_dm.is_some_and(|snow| snow <= b.rock_above_dm) {
            ctx.entry_error("biome", id, "snow_above_dm", "must be above rock_above_dm");
        }
        if b.soil_permille > 1000 || b.bank_sand_permille > 1000 {
            ctx.entry_error(
                "biome",
                id,
                "soil_permille",
                "shares are at most 1000 permille",
            );
        }
        if b.wind_bft.0 > b.wind_bft.1 || b.wind_bft.1 > 12 {
            ctx.entry_error(
                "biome",
                id,
                "wind_bft",
                "Beaufort range must rise and stay within 0 to 12",
            );
        }
        if b.rain_permille > 1000 {
            ctx.entry_error("biome", id, "rain_permille", "is at most 1000");
        }
        if b.resources.is_empty() {
            ctx.entry_error("biome", id, "resources", "needs at least one resource");
        }
        for r in &b.resources {
            if !c.resources.contains_key(r) {
                ctx.entry_error("biome", id, "resources", format!("unknown resource {r}"));
            }
        }
        // Every country gets a favoured industry that can work with its own
        // resources, so a biome needs at least one such industry.
        let workable = c
            .industries
            .values()
            .any(|i| i.inputs.iter().all(|r| b.resources.contains(r)));
        if !workable {
            ctx.entry_error(
                "biome",
                id,
                "resources",
                "no industry can work with these resources alone",
            );
        }
        let mut seen = BTreeSet::new();
        for (ground, list) in &b.scatter {
            if !seen.insert(*ground) {
                ctx.entry_error(
                    "biome",
                    id,
                    "scatter",
                    format!("ground {ground:?} is listed twice"),
                );
            }
            for sc in list {
                if sc.per_hectare == 0 {
                    ctx.entry_error(
                        "biome",
                        id,
                        "scatter",
                        format!("density of {} must be greater than 0", sc.model),
                    );
                }
                check_asset(ctx, "biome", id, "scatter", &sc.model);
            }
        }
    }

    for w in c.worldgen.values() {
        let id = w.id.as_str();
        let t = &w.terrain;
        if w.planets.is_empty() {
            ctx.entry_error("worldgen", id, "planets", "needs at least one planet");
        }
        for (name, pl) in &w.planets {
            let n = &pl.network;
            if [n.road_kmh, n.rail_kmh, n.sea_kmh, n.air_kmh].contains(&0)
                || n.airport_ring_m.0 > n.airport_ring_m.1
                || n.lane_reuse_permille == 0
                || n.lane_reuse_permille > 1000
                || n.shallow_cost_permille < 1000
            {
                ctx.entry_error(
                    "worldgen",
                    id,
                    "planets",
                    format!(
                        "planet {name}: network speeds greater than 0, airport ring rising, lane reuse 1 to 1000, shallow cost at least 1000"
                    ),
                );
            }
            for problem in pl.grid_params().problems() {
                ctx.entry_error(
                    "worldgen",
                    id,
                    "planets",
                    format!("planet {name}: grid: {problem}"),
                );
            }
            if pl.grid.module_m != w.build_grid.module_m {
                ctx.entry_error(
                    "worldgen",
                    id,
                    "planets",
                    format!("planet {name}: grid.module_m must equal build_grid.module_m"),
                );
            }
            let towns = u64::from(pl.countries) * u64::from(pl.cities_per_country);
            if pl.radius_m < 1000
                || pl.cells < 4
                || pl.cells % 2 != 0
                || pl.land_permille == 0
                || pl.land_permille >= 1000
                || pl.plates < 2
                || pl.plates > 250
                || pl.countries == 0
                || pl.countries > 250
                || pl.cities_per_country == 0
                || towns > 255
                || pl.city_spacing_m.0 == 0
                || pl.city_spacing_m.0 > pl.city_spacing_m.1
                || pl.peak_dm == 0
                || pl.attempts == 0
            {
                ctx.entry_error(
                    "worldgen",
                    id,
                    "planets",
                    format!(
                        "planet {name}: radius at least 1000 m, cells even and at least 4, land share below 1000, 2 to 250 plates, 1 to 250 countries, at most 255 towns, town spacing rising, peak and attempts greater than 0"
                    ),
                );
            }
        }
        for b in ["temperate", "boreal", "arid", "tropical", "alpine"] {
            if !c.biomes.keys().any(|k| k.as_str() == b) {
                ctx.entry_error(
                    "worldgen",
                    id,
                    "planets",
                    format!("the planet needs the biome {b} in content/biomes"),
                );
            }
        }
        let f = &t.fine;
        if f.node_m == 0
            || f.half_m < 4 * f.node_m
            || f.coast_cell_m < 2
            || f.shore_band_permille == 0
            || f.coast_swing_permille + f.shore_band_permille > 850
            || f.beach_below_dm >= f.cliff_above_dm
            || f.river_width_dm.0 == 0
            || f.river_width_dm.0 > f.river_width_dm.1
            || f.river_width_dm.1 > 60_000
            || f.river_depth_dm.0 > f.river_depth_dm.1
            || f.valley_m == 0
            || f.bank_slope_m == 0
            || f.centre_pad_m == 0
            || f.river_jitter_permille > 450
        {
            ctx.entry_error(
                "worldgen",
                id,
                "terrain",
                "fine: sizes greater than 0, half_m at least four nodes, coast swing plus shore band at most 850 permille (the town centre stays dry), beach below cliff, river limits rising, jitter at most 450",
            );
        }
        let cells = [
            t.hill_cell_m,
            t.bump_cell_m,
            t.soil_cell_m,
            t.scatter_cell_m,
        ];
        if cells.contains(&0) {
            ctx.entry_error(
                "worldgen",
                id,
                "terrain",
                "cell sizes must be greater than 0",
            );
        }
        let wt = &w.weather;
        let ranges = [wt.storm_radius_m, wt.storm_speed_kmh, wt.storm_hours];
        if wt.region_cell_m == 0
            || wt.change_minutes == 0
            || wt.storm_bft > 12
            || ranges.iter().any(|r| r.0 == 0 || r.0 > r.1)
        {
            ctx.entry_error(
                "worldgen",
                id,
                "weather",
                "sizes and ranges must be greater than 0 and rising, storm_bft at most 12",
            );
        }
        let o = &w.ocean;
        if o.port_step_m == 0 {
            ctx.entry_error(
                "worldgen",
                id,
                "ocean",
                "port_step_m must be greater than 0",
            );
        }
        if wt.storm_bft.saturating_add(wt.sea_wind_bonus_bft) > 12 || wt.sea_wind_bonus_bft > 3 {
            ctx.entry_error("worldgen", id, "weather", "sea_wind_bonus_bft is at most 3");
        }
    }
}

fn validate_streets(ctx: &mut Ctx<'_>, id: &str, st: &StreetGen) {
    let mut bad: Vec<&str> = Vec::new();
    let ranges = [st.park_radius_m];
    if ranges.iter().any(|r| r.0 == 0 || r.0 > r.1) {
        bad.push("ranges must start above 0 and rise");
    }
    let sizes = [
        st.cell_m,
        st.junction_min_m,
        st.stage_m,
        st.area_per_building_m2,
        st.citizens_per_park,
        st.max_attempts,
        st.dead_end_min_m,
        st.drive_m,
        st.passage_house_m,
        st.centre.exit_m,
        st.centre.landmark_plot_m.0,
        st.centre.landmark_plot_m.1,
    ];
    if sizes.contains(&0) {
        bad.push("steps, sizes and limits must be greater than 0");
    }
    let (l, s, m) = st.width_m;
    if l == 0 || l > s || s > m {
        bad.push("width_m must rise from lane to main road");
    }
    if st.reserve_permille < 1000 || st.grow_permille <= 1000 {
        bad.push("reserve_permille must be at least 1000, grow_permille above 1000");
    }
    if st.centre.edge_swing_permille > 400 {
        bad.push("edge_swing_permille is at most 400");
    }
    if st.centre.radius_permille > 1000
        || st.edge_noise_permille > 500
    {
        bad.push("shares are at most 1000 per mille, edge_noise_permille at most 500");
    }
    let n = &st.net;
    let pairs = [
        n.depth_m.0,
        n.depth_m.1,
        n.block_m.0,
        n.block_m.1,
        n.estate_depth_m.0,
        n.estate_depth_m.1,
        n.estate_block_m.0,
        n.estate_block_m.1,
    ];
    if pairs.iter().any(|r| r.0 == 0 || r.0 > r.1) || st.junction_apart_m == 0 || n.gap_max_m == 0 {
        bad.push("net measures must start above 0 and rise");
    }
    if n.court_percent + n.merge_percent > 100 || n.square_side_m.0 > n.square_side_m.1 {
        bad.push("court_percent and merge_percent are shares of a hundred, square_side_m must rise");
    }
    if st.turn_square_m < l || !(st.turn_square_m - l).is_multiple_of(4) {
        bad.push("turn_square_m is the lane's width plus whole cells of 2 m on both sides");
    }
    if n.diagonals.0 > n.diagonals.1 || n.diagonals.1 > 4 {
        bad.push("diagonals must rise and are at most 4, one for each quarter");
    }
    for style in [&st.centre.plots, &st.plots] {
        let narrowest = style.widths_m.iter().min().copied().unwrap_or(0);
        if narrowest == 0
            || style.block_m.0 == 0
            || style.block_m.0 > style.block_m.1
            || style.front_m.0 > style.front_m.1
            || style.front_m.1 + style.back_min_m >= style.depth_min_m
            || style.depth_min_m > style.depth_m
            || style.depth_m > style.depth_max_m
            || 2 * style.side_min_m >= narrowest
            || style.pair_permille > 1000
            || style.townhouse_permille > 1000
            || style.wide_permille > 1000
            || style.shed_permille + style.rear_house_permille > 1000
            || style.strip_min_m >= style.depth_min_m
            || style.yard_permille.0 + style.yard_permille.1 + style.yard_permille.2 > 1000
        {
            bad.push("plot styles need widths above twice the side garden, gardens shallower than the plot and rising ranges");
        }
    }
    for msg in bad {
        ctx.entry_error("worldgen", id, "streets", msg);
    }
}

fn validate_balance(ctx: &mut Ctx<'_>, c: &ContentSet, [time_src, cit_src, price_src]: [usize; 3]) {
    let err = |ctx: &mut Ctx<'_>, src: usize, field: &str, msg: String| {
        ctx.issue(Severity::Error, Some(src), None, Some(field), msg);
    };
    let t = &c.balance.time;
    if t.seconds_per_tick == 0 || 86_400 % t.seconds_per_tick != 0 {
        err(
            ctx,
            time_src,
            "seconds_per_tick",
            "must divide 86400 (one day) without remainder".into(),
        );
    }
    if t.days_per_week == 0 {
        err(ctx, time_src, "days_per_week", "must be at least 1".into());
    }
    if t.workdays.iter().any(|d| *d >= t.days_per_week) {
        err(
            ctx,
            time_src,
            "workdays",
            "every workday must be below days_per_week".into(),
        );
    }
    if t.speeds_ticks_per_second.len() != 3
        || t.speeds_ticks_per_second.windows(2).any(|w| w[0] >= w[1])
    {
        err(
            ctx,
            time_src,
            "speeds_ticks_per_second",
            "needs exactly 3 rising values".into(),
        );
    }
    if t.day_start_hour >= 24 {
        err(ctx, time_src, "day_start_hour", "must be below 24".into());
    }
    if t.time_zone_step_minutes == 0 || 1440 % t.time_zone_step_minutes != 0 {
        err(
            ctx,
            time_src,
            "time_zone_step_minutes",
            "must divide a day (1440 minutes)".into(),
        );
    }

    let b = &c.balance.citizens;
    if b.class_share_permille.iter().sum::<u32>() != 1000 {
        err(
            ctx,
            cit_src,
            "class_share_permille",
            "shares must add up to 1000".into(),
        );
    }
    for (field, v) in [
        ("employed_permille", b.employed_permille),
        (
            "shopping_permille",
            *b.shopping_permille.iter().max().unwrap_or(&0),
        ),
    ] {
        if v > 1000 {
            err(ctx, cit_src, field, "must not exceed 1000".into());
        }
    }
    if b.travel_mode.iter().any(|m| *m > 1) {
        err(
            ctx,
            cit_src,
            "travel_mode",
            "use 0 (walk) or 1 (bus); only car owners drive".into(),
        );
    }
    if b.car_owner_permille.iter().any(|m| *m > 1000) {
        err(
            ctx,
            cit_src,
            "car_owner_permille",
            "shares are permille, at most 1000".into(),
        );
    }
    if b.walk_speed_kmh == 0 || b.bus_speed_kmh == 0 || b.car_speed_kmh == 0 {
        err(
            ctx,
            cit_src,
            "walk_speed_kmh",
            "speeds must be greater than 0".into(),
        );
    }
    if b.work_start_earliest_minute + b.work_start_spread_minutes + b.shift_minutes >= 24 * 60 {
        err(
            ctx,
            cit_src,
            "shift_minutes",
            "work must end before midnight".into(),
        );
    }
    if b.errand_earliest_minute + b.errand_spread_minutes >= 24 * 60 {
        err(
            ctx,
            cit_src,
            "errand_spread_minutes",
            "errands must start before midnight".into(),
        );
    }
    if b.start_wealth_cents.iter().any(|w| *w < 0) {
        err(
            ctx,
            cit_src,
            "start_wealth_cents",
            "must not be negative".into(),
        );
    }

    let p = &c.balance.prices;
    if !c.price_tiers.contains_key(&p.default_tier) {
        err(
            ctx,
            price_src,
            "default_tier",
            format!("unknown price tier {}", p.default_tier),
        );
    }
    for tier in c.price_tiers.keys() {
        if !p.tier_factor_permille.iter().any(|(t, _)| t == tier) {
            err(
                ctx,
                price_src,
                "tier_factor_permille",
                format!("price tier {tier} has no factor"),
            );
        }
    }
    for tier in c.parcel_tiers.keys() {
        if !p.base_price_cents.iter().any(|(t, v)| t == tier && *v > 0) {
            err(
                ctx,
                price_src,
                "base_price_cents",
                format!("parcel tier {tier} has no positive base price"),
            );
        }
    }
    for addon in c.add_ons.keys() {
        if !p
            .addon_surcharge_cents
            .iter()
            .any(|(a, v)| a == addon && *v >= 0)
        {
            err(
                ctx,
                price_src,
                "addon_surcharge_cents",
                format!("add-on {addon} has no surcharge"),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locate_finds_entry_and_field() {
        let text = "[\n  Vehicle(\n    id: \"a\",\n    price_cents: 1,\n  ),\n  Vehicle(\n    id: \"b\",\n    price_cents: 0,\n  ),\n]";
        assert_eq!(locate(text, Some("b"), Some("price_cents")), Some(8));
        assert_eq!(locate(text, Some("a"), None), Some(3));
        assert_eq!(locate(text, None, Some("price_cents")), Some(4));
    }

    #[test]
    fn text_key_rule() {
        assert!(is_valid_text_key("vehicle-postvan-a-name"));
        assert!(!is_valid_text_key("Vehicle-name"));
        assert!(!is_valid_text_key("vehicle_name"));
        assert!(!is_valid_text_key("vehicle--name"));
    }
}
