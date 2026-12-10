//! Cities, buildings and world generation.

use crate::citizens::Citizens;
use crate::land::{Land, biome_id};
use crate::rng::Rng;
use crate::terrain::{Coast, DIRS, Terrain};
use crate::town::{self, CityStreets, RoadClass};
use content::{BuildingForm, BuildingKind, ContentSet, Setup, StreetGen, Wealth, WorldGen};
use protocol::ids::{BiomeId, BuildingTypeId, CityId, CountryId, IndustryId, PortId};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Position on the planet: the flat chart of a city (`face` is the index of
/// the city) plus metres east and north of the city's anchor. The planet
/// maps charts to the sphere (`crate::land`); the simulation only needs
/// distances within a city.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldPos {
    pub face: u8,
    pub x_m: i32,
    pub y_m: i32,
}

impl WorldPos {
    /// Manhattan distance in metres (same chart; trips between cities come
    /// with long-distance traffic later).
    pub fn manhattan_m(self, other: WorldPos) -> u64 {
        u64::from(self.x_m.abs_diff(other.x_m)) + u64::from(self.y_m.abs_diff(other.y_m))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct City {
    pub id: CityId,
    pub country: CountryId,
    pub name: String,
    pub center: WorldPos,
    pub population: u32,
    /// Trips started today per travel mode (walk, bus, car).
    pub trips_today: [u32; 3],
    pub trips_yesterday: [u32; 3],
    pub shop_visits_today: u32,
    pub shop_visits_yesterday: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Building {
    /// Index into the sorted building types of the content set.
    pub type_index: u16,
    pub kind: BuildingKind,
    pub city: CityId,
    /// Centre of the house.
    pub pos: WorldPos,
    /// Plot of the house in its city's street layout.
    pub plot: u32,
    pub residents: u32,
    pub workers: u32,
    /// Nearest shop in the same city (for errands).
    pub nearest_shop: u32,
}

/// A country (Staat) of the planet with the biome around its capital, its
/// resources and one industry that works there with a bonus.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Country {
    pub id: CountryId,
    pub name: String,
    pub biome: BiomeId,
    pub favoured_industry: IndustryId,
}

/// A piece of a river near a city: a line of points (metres, on the city's
/// chart) from one coarse cell of the planet to the next downstream.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct River {
    pub city: CityId,
    pub face: u8,
    pub width_m: u32,
    pub points: Vec<(i32, i32)>,
    /// Bounding box of the points (min x, min y, max x, max y).
    pub bbox: (i32, i32, i32, i32),
}

/// A sea port: a place on the shore of a coastal city where ships load.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Port {
    pub id: PortId,
    pub city: CityId,
    pub country: CountryId,
    /// Last land point before the sea.
    pub pos: WorldPos,
    /// Compass direction from the port out to sea, degrees clockwise from north.
    pub sea_dir_deg: u16,
    /// Distance from the city centre to the shore.
    pub coast_m: u32,
}

/// Generated world before simulation starts.
pub struct GeneratedWorld {
    pub countries: Vec<Country>,
    pub rivers: Vec<River>,
    pub ports: Vec<Port>,
    pub streets: Vec<CityStreets>,
    pub cities: Vec<City>,
    pub buildings: Vec<Building>,
    pub citizens: Citizens,
    pub land: Arc<Land>,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum WorldError {
    #[error("city {city} needs {buildings} buildings and found no room for them")]
    CityTooLarge { city: CityId, buildings: usize },
    #[error("the setup wants {wanted} cities, the planet has {found} towns")]
    TooFewTowns { wanted: u16, found: u16 },
}

/// A planned building: type index, kind, residents cap, jobs cap.
type Planned = (u16, BuildingKind, u32, u32);

/// Put every planned building on a plot: plots nearest the centre first.
/// Detached plots take the densest building type that still has buildings
/// left and fits. Attached plots of the centre turn a planned home into a
/// row or corner house of the same wealth that fills the plot width; flats
/// lost that way come back as extra small homes on free detached plots. Landmarks go on the plots at the square; those that
/// find none are left out. Returns the final plan with the plot of each
/// building, or None if some planned building found no plot.
/// A building in a row may be this much narrower than its plot.
const ROW_SLACK_DM: u32 = 20;

/// Storeys from the range of the type, fixed by where the plot lies.
fn storeys(t: &content::Building, plot: u32) -> u8 {
    let (lo, hi) = t.storeys;
    let pick = (u64::from(plot).wrapping_mul(0xD6E8_FEB8_6659_FD93) >> 40) % u64::from(hi - lo + 1);
    lo + pick as u8
}

/// A fixed number below 1000 for `n`, evenly spread.
fn permille_roll(n: u64) -> u64 {
    (n.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40) % 1000
}

/// What a building of this type makes of a ground floor.
fn ground_use(t: &content::Building) -> content::GroundUse {
    t.ground.unwrap_or(match t.kind {
        BuildingKind::Shop => content::GroundUse::Shop,
        _ => content::GroundUse::Home,
    })
}

/// Size of a hall on its plot in decimetres: as large as the plot lets it
/// be, but no larger than leaves a drive beside it to the yard and, behind
/// it, room for a lorry to turn and back up to the gates (Keith,
/// 08.12.2026). For that it shrinks down to its least size; where even
/// that leaves too little room, the yard is smaller and the view gives the
/// hall no docks there.
fn hall_size(
    plot: &town::Plot,
    t: &content::Building,
    p: &content::StreetGen,
    module_dm: u32,
) -> (u32, u32) {
    let (fw, fd) = t.footprint_m;
    let (mw, md) = plot.house_max_dm;
    let trade = t.hall.expect("a hall");
    let (w, d) = ((fw * 10).min(mw), (fd * 10).min(md));
    let least = |full: u32, at_most: u32| (full * p.hall_min_permille / 100).min(at_most);
    let drive = 2 * p.hall_drive_m * 10;
    let apron = p.hall_apron_m(trade) * 10;
    // Whole modules of the building grid, like the plot it stands on:
    // down, but never below the least size.
    let whole = |v: u32, least: u32| {
        let down = v / module_dm * module_dm;
        if down >= least {
            down
        } else {
            v.div_ceil(module_dm) * module_dm
        }
    };
    (
        whole(
            w.min(plot.width_dm.saturating_sub(drive)).max(least(fw, w)),
            least(fw, w),
        ),
        whole(
            d.min(reach_dm(plot).saturating_sub(plot.front_dm + apron))
                .max(least(fd, d)),
            least(fd, d),
        ),
    )
}

/// How far a plot reaches back from the street: its shorter side (a hall's
/// plot runs on to the middle of the block behind its front rectangle).
fn reach_dm(plot: &town::Plot) -> u32 {
    let o = plot.outline;
    let side = |a: (i16, i16), b: (i16, i16)| {
        let (dx, dy) = (
            i64::from(b.0) - i64::from(a.0),
            i64::from(b.1) - i64::from(a.1),
        );
        (dx * dx + dy * dy).isqrt()
    };
    side(o[0], o[3])
        .min(side(o[1], o[2]))
        .max(i64::from(plot.depth_dm)) as u32
}

/// Parking spaces in the yard of a business: those its customers and
/// staff need, as far as the yard beside the house has room.
fn wanted_stalls(t: &content::Building, p: &content::StreetGen) -> u32 {
    t.customer_stalls + t.jobs * p.staff_stall_permille / 1000
}

fn stalls(plot: &town::Plot, t: &content::Building, p: &content::StreetGen, drive: bool) -> u16 {
    let Some(house) = plot.house else {
        return 0;
    };
    let room_dm2 = if plot.hall_yard.is_some() {
        // Before a hall and beside it: lorries turn in the yard behind.
        plot.width_dm * plot.front_dm
            + plot.width_dm.saturating_sub(house.width_dm) * house.depth_dm
    } else if drive {
        (plot.width_dm * plot.depth_dm).saturating_sub(house.width_dm * house.depth_dm)
    } else {
        plot.width_dm * plot.front_dm
    };
    wanted_stalls(t, p)
        .min(room_dm2 / 100 / p.stall_m2.max(1))
        .min(u32::from(u16::MAX)) as u16
}

/// Which building types are blocks of flats: homes of detached form with
/// more residents than the smallest such home of their wealth.
fn flat_types(content: &ContentSet, type_ids: &[&BuildingTypeId]) -> Vec<bool> {
    let ty = |ti: usize| &content.buildings[type_ids[ti]];
    let house =
        |t: &content::Building| t.kind == BuildingKind::Home && t.form == BuildingForm::Detached;
    (0..type_ids.len())
        .map(|ti| {
            let t = ty(ti);
            house(t)
                && (0..type_ids.len())
                    .map(ty)
                    .any(|h| house(h) && h.wealth == t.wealth && h.residents < t.residents)
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
/// A station stands no farther from its line than this, where a plot is free.
const STATION_BESIDE_DM: i64 = 1000;

/// Where the railway line of a town crosses a main road, nearest the
/// middle; without such a crossing the point of the line nearest the
/// middle. None in a town without a line.
fn station_site(layout: &CityStreets) -> Option<(i64, i64)> {
    let m = layout.nodes.first().map_or((0, 0), |n| (i64::from(n.x_dm), i64::from(n.y_dm)));
    let near = |q: &(i64, i64)| (q.0 - m.0).pow(2) + (q.1 - m.1).pow(2);
    let rail: Vec<[(i64, i64); 2]> = layout
        .rails
        .iter()
        .flat_map(|r| r.pts.windows(2).map(|w| [(i64::from(w[0].0), i64::from(w[0].1)), (i64::from(w[1].0), i64::from(w[1].1))]))
        .collect();
    let cross = |[a, b]: [(i64, i64); 2], [c, d]: [(i64, i64); 2]| -> Option<(i64, i64)> {
        let (r, s) = ((b.0 - a.0, b.1 - a.1), (d.0 - c.0, d.1 - c.1));
        let den = r.0 * s.1 - r.1 * s.0;
        if den == 0 {
            return None;
        }
        let (t, u) = ((c.0 - a.0) * s.1 - (c.1 - a.1) * s.0, (c.0 - a.0) * r.1 - (c.1 - a.1) * r.0);
        let within = |v: i64| if den > 0 { (0..=den).contains(&v) } else { (den..=0).contains(&v) };
        (within(t) && within(u)).then(|| (a.0 + r.0 * t / den, a.1 + r.1 * t / den))
    };
    let roads = layout.segments.iter().filter(|s| s.class == RoadClass::Main).map(|s| {
        let (a, b) = (layout.nodes[s.a as usize], layout.nodes[s.b as usize]);
        [(i64::from(a.x_dm), i64::from(a.y_dm)), (i64::from(b.x_dm), i64::from(b.y_dm))]
    });
    let crossings: Vec<(i64, i64)> = roads.flat_map(|road| rail.iter().filter_map(move |&r| cross(r, road))).collect();
    crossings.iter().min_by_key(|q| (near(q), **q)).copied().or_else(|| {
        // (the ends of its stretches and their middles are near enough)
        rail.iter().flat_map(|&[a, b]| [a, ((a.0 + b.0) / 2, (a.1 + b.1) / 2), b]).min_by_key(|q| (near(q), *q))
    })
}

#[allow(clippy::too_many_arguments)]
fn assign_plots(
    content: &ContentSet,
    streets: &StreetGen,
    type_ids: &[&BuildingTypeId],
    by_density: &[u16],
    planned: &[Planned],
    landmarks: &[u16],
    layout: &mut CityStreets,
    first_building: u32,
    module_dm: u32,
    population: u32,
    station: Option<u16>,
) -> Option<(Vec<Planned>, Vec<u32>)> {
    let ty = |ti: u16| &content.buildings[type_ids[ti as usize]];
    let mut planned = planned.to_vec();
    let mut queues: Vec<Vec<usize>> = vec![Vec::new(); type_ids.len()];
    for (i, p) in planned.iter().enumerate().rev() {
        queues[p.0 as usize].push(i);
    }
    // Row and corner types, and detached homes from the fewest flats up.
    let of_form = |form: BuildingForm| -> Vec<u16> {
        (0..type_ids.len() as u16)
            .filter(|&ti| ty(ti).form == form)
            .collect()
    };
    let (rows, corners) = (of_form(BuildingForm::Row), of_form(BuildingForm::Corner));
    let mut small_homes: Vec<u16> = (0..type_ids.len() as u16)
        .filter(|&ti| ty(ti).kind == BuildingKind::Home && ty(ti).form == BuildingForm::Detached)
        .collect();
    small_homes.sort_by_key(|&ti| (ty(ti).residents, ti));
    // A block of flats holds more people than the smallest free-standing
    // home of its wealth. It belongs into a row; the edge of town is for
    // single-family houses (Keith 08.12.2026).
    let flats = flat_types(content, type_ids);

    let (cx, cy) = layout
        .square
        .map(|s| (i64::from(s.x_dm), i64::from(s.y_dm)))
        .unwrap_or_else(|| {
            layout
                .nodes
                .first()
                .map_or((0, 0), |n| (i64::from(n.x_dm), i64::from(n.y_dm)))
        });
    let mut order: Vec<(i64, u32)> = layout
        .plots
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let (dx, dy) = (i64::from(p.x_dm) - cx, i64::from(p.y_dm) - cy);
            (dx * dx + dy * dy, i as u32)
        })
        .collect();
    order.sort_unstable();
    // Zones: estates take no homes. What belongs into an estate goes there
    // first; trade that finds no room there stands in town as before,
    // industry never does.
    let zones: Vec<content::Zone> = layout
        .plots
        .iter()
        .map(|p| {
            p.block
                .map_or(content::Zone::Housing, |b| layout.blocks[b as usize].zone)
        })
        .collect();
    // Rounds over the plots of the estates: what belongs to the zone, then
    // what belongs into any estate (the estates fill up before a business
    // of theirs stands in town), then with the town whatever is left.
    let allowed = |ti: u16, zone: content::Zone, round: usize| {
        let t = ty(ti);
        match zone {
            content::Zone::Industry | content::Zone::Trade => {
                t.kind != BuildingKind::Home
                    && match round {
                        0 => t.zone.is_some_and(|z| z <= zone),
                        1 => t.zone.is_some(),
                        _ => true,
                    }
            }
            // (A hall stands in an estate only.)
            _ => t.zone != Some(content::Zone::Industry) && t.hall.is_none(),
        }
    };
    // In the estates the largest plots come first, for the largest halls.
    let mut estate_first: Vec<(i64, u32)> = order
        .iter()
        .copied()
        .filter(|&(_, pi)| zones[pi as usize] >= content::Zone::Trade)
        .collect();
    estate_first.sort_by_key(|&(d, pi)| {
        let (mw, md) = layout.plots[pi as usize].house_max_dm;
        (std::cmp::Reverse(u64::from(mw) * u64::from(md)), d, pi)
    });
    let firsts = estate_first.len();
    let order: Vec<(i64, u32)> = estate_first
        .iter()
        .copied()
        .chain(estate_first.iter().copied())
        .chain(order)
        .collect();
    let mut placed = vec![u32::MAX; planned.len()];
    let mut left = planned.len();
    let mut lost = [0u32; 3];
    for (n, &(_, pi)) in order.iter().enumerate() {
        if left == 0 {
            break;
        }
        let round = n.checked_div(firsts).map_or(2, |r| r.min(2));
        if n == firsts {
            // A hall that found no plot in the estate (a town without
            // one, or with blocks too shallow) becomes ordinary buildings
            // of its kind, those with the most jobs.
            for ti in 0..queues.len() {
                let t = ty(ti as u16);
                if t.hall.is_none() || queues[ti].is_empty() {
                    continue;
                }
                let sub = (0..type_ids.len() as u16)
                    .filter(|&s| {
                        let o = ty(s);
                        o.hall.is_none() && o.kind == t.kind && o.form == BuildingForm::Detached
                    })
                    .max_by_key(|&s| (ty(s).jobs, std::cmp::Reverse(s)));
                let Some(sub) = sub else {
                    continue;
                };
                // (As many of them as hold its jobs: no job is lost.)
                let jobs = ty(sub).jobs.max(1);
                for i in std::mem::take(&mut queues[ti]) {
                    let kind = planned[i].1;
                    planned[i] = (sub, kind, 0, jobs);
                    queues[sub as usize].push(i);
                    for _ in 1..t.jobs.div_ceil(jobs) {
                        queues[sub as usize].push(planned.len());
                        planned.push((sub, kind, 0, jobs));
                        placed.push(u32::MAX);
                        left += 1;
                    }
                }
            }
        }
        let busy = {
            let p = &layout.plots[pi as usize];
            layout.segments[p.segment as usize].class == RoadClass::Main || p.stage == 0
        };
        let zone = zones[pi as usize];
        let plot = &mut layout.plots[pi as usize];
        if plot.landmark
            || plot.building.is_some()
            || (plot.attached && zone >= content::Zone::Trade)
        {
            continue;
        }
        let (mw, md) = plot.house_max_dm;
        let court = plot.front_dm;
        let fits = |ti: u16, exact: bool| {
            let (fw, fd) = ty(ti).footprint_m;
            if ty(ti).hall.is_some() {
                // A car park needs its room before the door.
                if court < ty(ti).forecourt_m * 10 {
                    return false;
                }
                // A hall is built as large as the plot lets it.
                let least = streets.hall_min_permille;
                return mw * 100 >= fw * least && md * 100 >= fd * least;
            }
            (if exact { fw * 10 == mw } else { fw * 10 <= mw }) && fd * 10 <= md
        };
        let mut ground: Option<u16> = None;
        let (i, ti) = if plot.attached {
            let kinds = if plot.corner { &corners } else { &rows };
            let n = kinds.len().max(1);
            // Vary the type along the street; the first that takes a
            // planned home of its wealth without losing flats wins.
            let found = (0..kinds.len()).find_map(|k| {
                let ti = kinds[(pi as usize + k) % n];
                let t = ty(ti);
                if !fits(ti, !plot.corner) {
                    return None;
                }
                small_homes
                    .iter()
                    .find(|&&h| ty(h).wealth == t.wealth && !queues[h as usize].is_empty())
                    .map(|&h| (h, ti))
            });
            // A corner plot too small or too skewed for a corner house
            // takes a row house instead.
            let found = found.or_else(|| {
                rows.iter().filter(|_| plot.corner).find_map(|&ti| {
                    let t = ty(ti);
                    if !fits(ti, false) {
                        return None;
                    }
                    small_homes
                        .iter()
                        .find(|&&h| ty(h).wealth == t.wealth && !queues[h as usize].is_empty())
                        .map(|&h| (h, ti))
                })
            });
            // Shops and workshops stand in the row as well: first choice
            // on main roads and around the market, elsewhere where no
            // home is left for the plot.
            let rank = |ti: u16| match ty(ti).kind {
                BuildingKind::Shop if busy => 0,
                _ if flats[ti as usize] => 1,
                _ => 2,
            };
            let trade = by_density
                .iter()
                .copied()
                .filter(|&ti| {
                    let t = ty(ti);
                    // Only a block of flats takes a corner of the rows.
                    (!plot.corner || flats[ti as usize])
                        && allowed(ti, zone, round)
                        && t.form == BuildingForm::Detached
                        && !queues[ti as usize].is_empty()
                        && fits(ti, false)
                        // A shop in a row is as wide as its plot: no kiosk
                        // alone on the ground of a town house.
                        && t.footprint_m.0 * 10 + ROW_SLACK_DM >= mw
                })
                // Shops first on busy streets, then blocks of flats, then
                // the widest.
                .min_by_key(|&ti| (rank(ti), std::cmp::Reverse(ty(ti).footprint_m.0)));
            // A shop, kiosk or small workshop moves into the ground floor
            // of a house with flats above (Keith 08.12.2026) instead of
            // taking a plot of its own, where a home stands on the plot.
            let flat = by_density
                .iter()
                .copied()
                .filter(|&ti| {
                    flats[ti as usize]
                        && !queues[ti as usize].is_empty()
                        && fits(ti, false)
                        && ty(ti).footprint_m.0 * 10 + ROW_SLACK_DM >= mw
                })
                .min_by_key(|&ti| std::cmp::Reverse(ty(ti).footprint_m.0));
            // A row plot that nothing fits exactly, and that no flats or
            // trade take, gets the widest row house that fits: the house
            // fills the plot, and no gap stays in the row.
            let found = found.or_else(|| {
                rows.iter()
                    .copied()
                    .filter(|&ti| trade.is_none() && !plot.corner && fits(ti, false))
                    .filter_map(|ti| {
                        small_homes
                            .iter()
                            .find(|&&h| {
                                ty(h).wealth == ty(ti).wealth && !queues[h as usize].is_empty()
                            })
                            .map(|&h| (h, ti))
                    })
                    .max_by_key(|&(_, ti)| ty(ti).footprint_m.0)
            });
            let share = if busy {
                streets.ground_trade_busy_permille
            } else {
                streets.ground_trade_permille
            };
            let roll = permille_roll(u64::from(pi));
            let tenant =
                (roll < u64::from(share) && !plot.corner && (found.is_some() || flat.is_some()))
                    .then(|| {
                        by_density
                            .iter()
                            .copied()
                            .filter(|&ti| {
                                let t = ty(ti);
                                let moves_in = t.kind == BuildingKind::Shop || t.ground.is_some();
                                moves_in
                                    && t.hall.is_none()
                                    && t.form == BuildingForm::Detached
                                    && !queues[ti as usize].is_empty()
                                    && fits(ti, false)
                            })
                            .min_by_key(|&ti| std::cmp::Reverse(ty(ti).footprint_m.0))
                    })
                    .flatten();
            let trade = if tenant.is_some() { flat } else { trade };
            // A block of flats fills its plot in the row just as well as
            // row houses do (closed streets, Keith 08.12.2026); workshops,
            // offices and large houses come where no home is left.
            let choice = match (found, trade) {
                (_, Some(ti)) if rank(ti) < 2 || found.is_none() => {
                    (queues[ti as usize].pop().expect("checked non-empty"), ti)
                }
                (Some((h, ti)), _) => {
                    let i = queues[h as usize].pop().expect("checked non-empty");
                    let (had, has) = (ty(h).residents, ty(ti).residents);
                    if had > has {
                        lost[ty(ti).wealth.map_or(0, Wealth::index)] += had - has;
                    }
                    planned[i] = (ti, BuildingKind::Home, has, 0);
                    (i, ti)
                }
                (None, _) => continue,
            };
            // Only under a house with flats above.
            ground = tenant.filter(|_| ty(choice.1).storeys.1 >= 2);
            choice
        } else {
            // The widest building that fits takes the plot, so that small
            // plots stay free for small houses and none stays empty; among
            // equals the denser type stands nearer the centre.
            // Flats stand free only where nothing else is left to build.
            let Some(ti) = by_density
                .iter()
                .copied()
                .filter(|&ti| {
                    !queues[ti as usize].is_empty() && fits(ti, false) && allowed(ti, zone, round)
                })
                .min_by_key(|&ti| {
                    let (fw, fd) = ty(ti).footprint_m;
                    // (In an estate what covers most of the plot.)
                    let size = if zone >= content::Zone::Trade {
                        (fw * 10).min(mw) * (fd * 10).min(md)
                    } else {
                        fw
                    };
                    (
                        flats[ti as usize],
                        std::cmp::Reverse(size),
                        std::cmp::Reverse(fw * fd),
                    )
                })
            else {
                continue;
            };
            (queues[ti as usize].pop().expect("checked non-empty"), ti)
        };
        let (fw, fd) = ty(ti).footprint_m;
        // Attached houses fill the plot width so that rows close up.
        let w = if plot.attached { mw } else { fw * 10 };
        if let Some(trade) = ty(ti).hall {
            // A hall is as large as the plot lets it be, and has a yard
            // to load in: a supermarket faces its car park, its gates are
            // at the back.
            town::place_house(plot, hall_size(plot, ty(ti), streets, module_dm));
            plot.yard = town::Yard::Paved;
            plot.hall_yard = Some(match trade {
                content::HallTrade::Market => content::HallYard::Front,
                _ => content::HallYard::Back,
            });
        } else {
            town::place_house(plot, (w, fd * 10));
            town::settle_yard(plot, streets);
            // A yard to work in, not a garden, in an estate and around
            // a workshop anywhere.
            let works = ty(ti).ground == Some(content::GroundUse::Workshop);
            if (zone >= content::Zone::Trade || works) && plot.yard == town::Yard::Garden {
                plot.yard = town::Yard::Paved;
            }
        }
        // A business on a plot of its own lets staff and customers park
        // in its yard; without a drive past the house only before it.
        let parks = plot.yard != town::Yard::Garden || ty(ti).customer_stalls > 0;
        if !plot.attached && ty(ti).kind != BuildingKind::Home && parks {
            let hall = plot.hall_yard.is_some();
            let drive = hall || town::drive_fits(plot, streets);
            plot.stalls = stalls(plot, ty(ti), streets, drive);
            if plot.stalls > 0 && drive && !hall {
                plot.yard = town::Yard::Parking;
                plot.access = town::Access::Drive;
            }
        }
        plot.building = Some(first_building + i as u32);
        plot.storeys = storeys(ty(ti), pi);
        plot.ground_use = ground_use(ty(ti));
        placed[i] = pi;
        left -= 1;
        if let Some(gi) = ground {
            let j = queues[gi as usize].pop().expect("checked non-empty");
            plot.storeys = plot.storeys.max(2);
            plot.ground_use = ground_use(ty(gi));
            plot.ground_building = Some(first_building + j as u32);
            placed[j] = pi;
            left -= 1;
        }
    }
    if left > 0 {
        return None;
    }
    // Make up for lost flats with the smallest homes of each wealth level,
    // on the free detached plots nearest the centre.
    let free: Vec<u32> = order
        .iter()
        .map(|&(_, pi)| pi)
        .filter(|&pi| {
            let p = &layout.plots[pi as usize];
            !p.attached
                && !p.landmark
                && p.building.is_none()
                && zones[pi as usize] < content::Zone::Trade
        })
        .collect();
    let mut free = free.into_iter();
    for wealth in Wealth::ALL {
        let Some(&h) = small_homes.iter().find(|&&h| ty(h).wealth == Some(wealth)) else {
            continue;
        };
        let (fw, fd) = ty(h).footprint_m;
        while lost[wealth.index()] > 0 {
            let pi = free.find(|&pi| {
                let (mw, md) = layout.plots[pi as usize].house_max_dm;
                fw * 10 <= mw && fd * 10 <= md
            })?;
            let plot = &mut layout.plots[pi as usize];
            town::place_house(plot, (fw * 10, fd * 10));
            town::settle_yard(plot, streets);
            plot.building = Some(first_building + planned.len() as u32);
            plot.storeys = storeys(ty(h), pi);
            planned.push((h, BuildingKind::Home, ty(h).residents, 0));
            placed.push(pi);
            lost[wealth.index()] = lost[wealth.index()].saturating_sub(ty(h).residents);
        }
    }
    for &ti in landmarks {
        let t = ty(ti);
        let (fw, fd) = t.footprint_m;
        let Some(&(_, pi)) = order.iter().find(|&&(_, pi)| {
            let p = &layout.plots[pi as usize];
            p.landmark
                && p.building.is_none()
                && fw * 10 <= p.house_max_dm.0
                && fd * 10 <= p.house_max_dm.1
        }) else {
            continue;
        };
        let plot = &mut layout.plots[pi as usize];
        town::place_house(plot, (fw * 10, fd * 10));
        town::settle_yard(plot, streets);
        plot.building = Some(first_building + planned.len() as u32);
        plot.storeys = storeys(t, pi);
        planned.push((ti, t.kind, t.residents, t.jobs));
        placed.push(pi);
    }
    // No corner of a block stays empty: where no house fits, the corner
    // is a small paved square, with the smallest shop if it has room.
    let stand = (0..type_ids.len() as u16)
        .filter(|&ti| ty(ti).kind == BuildingKind::Shop && ty(ti).hall.is_none())
        .min_by_key(|&ti| (ty(ti).footprint_m.0 * ty(ti).footprint_m.1, ti));
    for pi in 0..layout.plots.len() as u32 {
        let plot = &mut layout.plots[pi as usize];
        if !plot.corner || plot.building.is_some() {
            continue;
        }
        plot.yard = town::Yard::Paved;
        let Some(ti) = stand else { continue };
        let (fw, fd) = ty(ti).footprint_m;
        let (mw, md) = plot.house_max_dm;
        if fw * 10 > mw || fd * 10 > md {
            continue;
        }
        town::place_house(plot, (fw * 10, fd * 10));
        plot.building = Some(first_building + planned.len() as u32);
        plot.storeys = ty(ti).storeys.0;
        plot.ground_use = ground_use(ty(ti));
        planned.push((ti, ty(ti).kind, 0, ty(ti).jobs));
        placed.push(pi);
    }
    // Towards the middle the town is sealed: yards are paved there, even
    // around homes, and gardens grow more frequent outwards.
    let (m, core) = (layout.nodes[0], i64::from(layout.centre_radius_dm).max(1));
    for (pi, plot) in layout.plots.iter_mut().enumerate() {
        if plot.building.is_none() || plot.landmark || plot.yard != town::Yard::Garden {
            continue;
        }
        let (dx, dy) = (i64::from(plot.x_dm - m.x_dm), i64::from(plot.y_dm - m.y_dm));
        let far = (dx * dx + dy * dy).isqrt() * 1000 / core;
        let rings = &streets.centre.sealed_rings;
        // (Beyond the rows a house stands in its garden, however near the
        // middle: no more of them are paved than at the edge of town.)
        let edge = rings.last().map_or(0, |r| r.1);
        if let Some(&(_, paved)) = rings.iter().find(|&&(to, _)| far <= i64::from(to))
            && permille_roll(pi as u64 ^ 0x5EA1)
                < u64::from(if plot.central { paved } else { paved.min(edge) })
        {
            plot.yard = town::Yard::Paved;
        }
    }
    // Houses in rows are higher towards the middle of the town.
    for plot in &mut layout.plots {
        if plot.building.is_none() || !plot.attached || plot.landmark || plot.storeys < 2 {
            continue;
        }
        let (dx, dy) = (i64::from(plot.x_dm - m.x_dm), i64::from(plot.y_dm - m.y_dm));
        let far = (dx * dx + dy * dy).isqrt() * 1000 / core;
        // A small town stays low: no storeys on top, rows up to its limit.
        let (small_below, small_max) = streets.centre.small_town_storeys;
        if population < small_below {
            if small_max > 0 {
                plot.storeys = plot.storeys.min(small_max);
            }
            continue;
        }
        let rings = &streets.centre.storey_rings;
        if let Some(&(_, extra)) = rings.iter().find(|&&(to, _)| far <= i64::from(to)) {
            plot.storeys += extra;
        }
    }
    // The station stands on a plot the town left free, beside the line
    // and nearest to where it crosses a main road. It comes on top of
    // what the town needs, so the town is laid out the same without it.
    if let Some(ti) = station
        && let Some(at) = station_site(layout)
    {
        let (fw, fd) = ty(ti).footprint_m;
        let plot = (0..layout.plots.len() as u32)
            .filter(|&pi| {
                let p = &layout.plots[pi as usize];
                let (mw, md) = p.house_max_dm;
                !p.landmark && !p.attached && p.building.is_none() && zones[pi as usize] < content::Zone::Trade && fw * 10 <= mw && fd * 10 <= md
            })
            // (beside the line first, then near the crossing)
            .min_by_key(|&pi| {
                let p = &layout.plots[pi as usize];
                let q = (i64::from(p.x_dm), i64::from(p.y_dm));
                let (dx, dy) = (q.0 - at.0, q.1 - at.1);
                let off = layout
                    .rails
                    .iter()
                    .flat_map(|r| r.pts.windows(2))
                    .map(|w| {
                        let (a, b) = ((i64::from(w[0].0), i64::from(w[0].1)), (i64::from(w[1].0), i64::from(w[1].1)));
                        let (r, v) = ((b.0 - a.0, b.1 - a.1), (q.0 - a.0, q.1 - a.1));
                        let t = (v.0 * r.0 + v.1 * r.1).clamp(0, r.0 * r.0 + r.1 * r.1);
                        let len2 = (r.0 * r.0 + r.1 * r.1).max(1);
                        let (ex, ey) = (v.0 - r.0 * t / len2, v.1 - r.1 * t / len2);
                        ex * ex + ey * ey
                    })
                    .min()
                    .unwrap_or(0);
                (off > STATION_BESIDE_DM * STATION_BESIDE_DM, dx * dx + dy * dy, pi)
            });
        if let Some(pi) = plot {
            let plot = &mut layout.plots[pi as usize];
            town::place_house(plot, (fw * 10, fd * 10));
            town::settle_yard(plot, streets);
            plot.building = Some(first_building + planned.len() as u32);
            plot.storeys = storeys(ty(ti), pi);
            plot.ground_use = ground_use(ty(ti));
            // (Its staff belongs to the railway, which does not run yet:
            // no citizen of the town works there.)
            planned.push((ti, ty(ti).kind, 0, 0));
            placed.push(pi);
        }
    }
    town::mark_row_ends(layout);
    Some((planned, placed))
}

/// Generate a name from language-neutral syllables.
pub fn generate_name(rng: &mut Rng, wg: &WorldGen) -> String {
    let n = rng.range_inclusive(
        u64::from(wg.name_syllables_min),
        u64::from(wg.name_syllables_max),
    );
    let mut name = String::new();
    for _ in 0..n {
        name.push_str(&wg.syllables[rng.below(wg.syllables.len() as u64) as usize]);
    }
    let mut chars = name.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().chain(chars).collect(),
        None => name,
    }
}

/// River pieces of a city's chart as the game keeps them.
fn rivers_of(land: &Land, city: CityId) -> Vec<River> {
    land.charts[city.index()]
        .rivers()
        .iter()
        .filter(|c| c.line.len() >= 2)
        .map(|c| {
            let points: Vec<(i32, i32)> = c
                .line
                .iter()
                .map(|p| (p.x_dm.div_euclid(10), p.y_dm.div_euclid(10)))
                .collect();
            let bbox = points.iter().fold(
                (i32::MAX, i32::MAX, i32::MIN, i32::MIN),
                |(a, b, c, d), &(x, y)| (a.min(x), b.min(y), c.max(x), d.max(y)),
            );
            River {
                city,
                face: city.0 as u8,
                width_m: (u32::from(*c.width_dm.iter().max().expect("points")) / 10).max(1),
                points,
                bbox,
            }
        })
        .collect()
}

/// Ports: every city with the sea within `port_max_coast_m` of its centre
/// gets one on the nearest shore; a country without such a city gets one at
/// its city nearest the sea, if any of its cities sees the sea at all.
fn place_ports(land: &Land, o: &content::OceanGen, city_country: &[CountryId]) -> Vec<Port> {
    let step = i64::from(o.port_step_m);
    let shores: Vec<Option<(i64, usize, WorldPos)>> = (0..city_country.len())
        .map(|ci| {
            let face = ci as u8;
            let limit = land.half_m(face);
            (0..DIRS.len())
                .filter_map(|d| {
                    let (dx, dy) = DIRS[d];
                    let at = |k: i64| (dx * k * step / 1000, dy * k * step / 1000);
                    (1..=limit / step)
                        .find(|&k| {
                            let (x, y) = at(k);
                            land.is_sea(face, x, y)
                        })
                        .map(|k| {
                            let (x, y) = at(k - 1);
                            let pos = WorldPos {
                                face,
                                x_m: x as i32,
                                y_m: y as i32,
                            };
                            ((k - 1) * step, d, pos)
                        })
                })
                .min_by_key(|&(dist, d, _)| (dist, d))
        })
        .collect();
    let mut ports: Vec<Port> = Vec::new();
    let mut push = |ci: usize, (dist, d, pos): (i64, usize, WorldPos)| {
        ports.push(Port {
            id: PortId(ports.len() as u16),
            city: CityId(ci as u16),
            country: city_country[ci],
            pos,
            // DIRS start east and turn counter-clockwise.
            sea_dir_deg: ((90 + 360 - d * 45 / 2) % 360) as u16,
            coast_m: dist as u32,
        });
    };
    let mut served: Vec<CountryId> = Vec::new();
    for (ci, shore) in shores.iter().enumerate() {
        if let Some(s) = shore.filter(|s| s.0 <= i64::from(o.port_max_coast_m)) {
            push(ci, s);
            served.push(city_country[ci]);
        }
    }
    let mut countries: Vec<CountryId> = city_country.to_vec();
    countries.sort();
    countries.dedup();
    for country in countries.into_iter().filter(|c| !served.contains(c)) {
        let best = (0..city_country.len())
            .filter(|&ci| city_country[ci] == country)
            .filter_map(|ci| shores[ci].map(|s| (s.0, ci, s)))
            .min_by_key(|&(dist, ci, _)| (dist, ci));
        if let Some((_, ci, s)) = best {
            push(ci, s);
        }
    }
    ports.sort_by_key(|p| (p.city, p.pos.x_m, p.pos.y_m));
    for (i, p) in ports.iter_mut().enumerate() {
        p.id = PortId(i as u16);
    }
    ports
}

pub fn generate(
    seed: u64,
    content: &ContentSet,
    setup: &Setup,
    cities: u16,
    population: u32,
) -> Result<GeneratedWorld, WorldError> {
    let wg = &content.worldgen[&setup.worldgen];
    let balance = &content.balance.citizens;
    let type_ids: Vec<&BuildingTypeId> = content.buildings.keys().collect();
    let type_index = |id: &BuildingTypeId| {
        type_ids
            .iter()
            .position(|t| *t == id)
            .expect("validated reference") as u16
    };

    let mut rng = Rng::stream(seed, 1);
    let cities = cities.max(1);

    let land = Arc::new(Land::build(
        seed,
        content,
        &setup.worldgen,
        &setup.planet,
        cities,
        setup.countries,
        None,
    )?);
    let planet = &land.world;

    // Distribute population by the weight the planet gives each town.
    let weights: Vec<u64> = land
        .towns
        .iter()
        .map(|&t| u64::from(planet.cities[t as usize].share_permille.max(1)))
        .collect();
    let total_w: u64 = weights.iter().sum();
    let mut pops: Vec<u32> = weights
        .iter()
        .map(|w| (u64::from(population) * w / total_w) as u32)
        .collect();
    let assigned: u32 = pops.iter().sum();
    pops[0] += population - assigned;

    // Countries of the planet that have a city in this game, in the order
    // their first city appears.
    let mut planet_countries: Vec<u8> = Vec::new();
    let city_country: Vec<CountryId> = land
        .towns
        .iter()
        .map(|&t| {
            let pc = planet.cities[t as usize].country;
            let idx = planet_countries
                .iter()
                .position(|c| *c == pc)
                .unwrap_or_else(|| {
                    planet_countries.push(pc);
                    planet_countries.len() - 1
                });
            CountryId(idx as u16)
        })
        .collect();
    let countries: Vec<Country> = planet_countries
        .iter()
        .enumerate()
        .map(|(i, &pc)| {
            let biome: BiomeId = biome_id(planet.lead_biome[usize::from(pc)]);
            let resources = &content.biomes[&biome].resources;
            let workable: Vec<&IndustryId> = content
                .industries
                .values()
                .filter(|ind| ind.inputs.iter().all(|r| resources.contains(r)))
                .map(|ind| &ind.id)
                .collect();
            let favoured = workable[rng.below(workable.len() as u64) as usize].clone();
            Country {
                id: CountryId(i as u16),
                name: generate_name(&mut rng, wg),
                biome,
                favoured_industry: favoured,
            }
        })
        .collect();
    // Every city is the anchor of its own chart.
    let centres: Vec<WorldPos> = (0..cities)
        .map(|ci| WorldPos {
            face: ci as u8,
            x_m: 0,
            y_m: 0,
        })
        .collect();
    let ports = place_ports(&land, &wg.ocean, &city_country);
    let mut rivers: Vec<River> = Vec::new();

    // Names and rivers first: the streets need the terrain of all cities.
    let mut out_cities: Vec<City> = Vec::with_capacity(cities as usize);
    for (ci, &pop) in pops.iter().enumerate() {
        let id = CityId(ci as u16);
        rivers.extend(rivers_of(&land, id));
        out_cities.push(City {
            id,
            country: city_country[ci],
            name: generate_name(&mut rng, wg),
            center: centres[ci],
            population: pop,
            trips_today: [0; 3],
            trips_yesterday: [0; 3],
            shop_visits_today: 0,
            shop_visits_yesterday: 0,
        });
    }
    let terrain = Terrain {
        seed,
        content,
        params: &wg.terrain,
        weather: &wg.weather,
        coast: Coast::new(&land, &wg.ocean),
        cities: &out_cities,
        countries: &countries,
        rivers: &rivers,
        land: &land,
    };

    let mut buildings: Vec<Building> = Vec::new();
    let mut citizens = Citizens::with_capacity(population as usize);
    let mut all_streets: Vec<CityStreets> = Vec::with_capacity(cities as usize);
    // Building types, densest first: they take the plots nearest the centre.
    let mut by_density: Vec<u16> = (0..type_ids.len() as u16).collect();
    by_density.sort_by_key(|&ti| {
        let b = &content.buildings[type_ids[ti as usize]];
        let area = u64::from(b.footprint_m.0) * u64::from(b.footprint_m.1);
        (
            std::cmp::Reverse(u64::from(b.residents + b.jobs) * 1_000_000 / area.max(1)),
            ti,
        )
    });

    for (ci, &pop) in pops.iter().enumerate() {
        let id = CityId(ci as u16);
        let center = centres[ci];

        // Decide the buildings of this city.
        let employed = (u64::from(pop) * u64::from(balance.employed_permille) / 1000) as u32;
        let mut planned: Vec<Planned> = Vec::new();
        // Citizens per wealth level; the rounding rest goes to the poor.
        let mut per_class: [u32; 3] = std::array::from_fn(|c| {
            (u64::from(pop) * u64::from(balance.class_share_permille[c]) / 1000) as u32
        });
        per_class[0] += pop - per_class.iter().sum::<u32>();
        for wealth in Wealth::ALL {
            let homes: Vec<(BuildingTypeId, u32)> = wg
                .homes
                .iter()
                .filter(|(bt, _)| content.buildings[bt].wealth == Some(wealth))
                .cloned()
                .collect();
            let mut flats = 0u32;
            while flats < per_class[wealth.index()] {
                let (bt, _) = &homes[rng.weighted(&homes)];
                let b = &content.buildings[bt];
                flats += b.residents;
                planned.push((type_index(bt), b.kind, b.residents, 0));
            }
        }
        // Some types come with the size of the town only.
        let for_town = |list: &[(BuildingTypeId, u32)]| -> Vec<(BuildingTypeId, u32)> {
            let fit: Vec<_> = list
                .iter()
                .filter(|(bt, _)| content.buildings[bt].min_population <= pop)
                .cloned()
                .collect();
            if fit.is_empty() { list.to_vec() } else { fit }
        };
        let (shop_types, work_types) = (for_town(&wg.shops), for_town(&wg.workplaces));
        let shops = (pop / wg.citizens_per_shop).max(1);
        // One sorting centre of the state post per town: its jobs count
        // towards the work the town needs.
        let sorting = wg.sorting_centre.as_ref().filter(|bt| content.buildings[*bt].min_population <= pop);
        let mut jobs = sorting.map_or(0, |bt| content.buildings[bt].jobs);
        for _ in 0..shops {
            let (bt, _) = &shop_types[rng.weighted(&shop_types)];
            let b = &content.buildings[bt];
            jobs += b.jobs;
            planned.push((type_index(bt), b.kind, 0, b.jobs));
        }
        while jobs < employed {
            let (bt, _) = &work_types[rng.weighted(&work_types)];
            let b = &content.buildings[bt];
            jobs += b.jobs;
            planned.push((type_index(bt), b.kind, 0, b.jobs));
        }
        rng.shuffle(&mut planned);
        // One station per town with a railway line.
        let station = wg.station.as_ref().filter(|_| wg.streets.made.rail.min_population <= pop);
        if let Some(bt) = sorting {
            let b = &content.buildings[bt];
            planned.push((type_index(bt), b.kind, 0, b.jobs));
        }

        // Streets and plots, laid out again larger until every building fits.
        // The first main roads follow the long-distance roads and lead to the port.
        let mut towards = land.road_headings(ci);
        towards.truncate(2);
        if let Some(p) = ports.iter().find(|p| p.city.index() == ci) {
            towards.push(i64::from(p.sea_dir_deg));
        }
        let st = &wg.streets;
        let need = planned.len() as u64 * u64::from(st.area_per_building_m2);
        let mut radius =
            ((need * 1000 / 3142).isqrt() * u64::from(st.reserve_permille) / 1000).max(100);
        let first = buildings.len() as u32;
        let landmarks: Vec<u16> = if pop >= st.centre.min_population {
            wg.landmarks
                .iter()
                .filter(|(_, min)| pop >= *min)
                .map(|(bt, _)| type_index(bt))
                .collect()
        } else {
            Vec::new()
        };
        let estate_fronts: Vec<u32> = planned
            .iter()
            .map(|p| &content.buildings[type_ids[p.0 as usize]])
            .filter(|b| b.zone.is_some() && b.hall.is_none())
            .map(|b| b.footprint_m.0 + 2 * st.plots.side_min_m + 2)
            .collect();
        // The plot of a hall: land to its sides, a forecourt before it
        // and a yard behind it; the largest first.
        let hall_plot = |b: &content::Building| {
            let (fw, fd) = b.footprint_m;
            let side = fw * st.hall_margin_permille.0 / 1000;
            let extra = fd * st.hall_margin_permille.1 / 1000;
            let front = b.forecourt_m + extra / 3;
            let back = extra - extra / 3;
            let least = fd * st.hall_min_permille / 1000;
            town::HallPlot {
                width_m: fw + 2 * side,
                depth_m: front + fd + back,
                depth_min_m: front + least + back,
                front_m: front,
                side_m: side,
                back_m: back,
            }
        };
        let mut hall_plots: Vec<town::HallPlot> = planned
            .iter()
            .map(|p| &content.buildings[type_ids[p.0 as usize]])
            .filter(|b| b.hall.is_some())
            .map(hall_plot)
            .collect();
        hall_plots.sort_by_key(|h| std::cmp::Reverse((h.width_m * h.depth_m, h.width_m)));
        // Row plots as wide as what will stand in the rows: flats, shops
        // and offices as they are, small homes as the row houses of
        // their wealth.
        let flats = flat_types(content, &type_ids);
        let (row_lo, row_hi) = st
            .centre
            .plots
            .widths_m
            .iter()
            .fold((u32::MAX, 0), |(lo, hi), &w| (lo.min(w), hi.max(w)));
        // What every planned building asks for: a plot in a row, a plot
        // with a garden where the rows end, or both.
        let mut owed = [0i64; 3];
        let asks: Vec<town::PlotAsk> = planned
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                let t = &content.buildings[type_ids[p.0 as usize]];
                if t.form != BuildingForm::Detached || t.hall.is_some() || t.zone.is_some() {
                    return None;
                }
                // (Two metres more than the house and its side gardens.)
                let garden_m = t.footprint_m.0.max(8) + 2 * st.plots.side_min_m + 2;
                if t.kind == BuildingKind::Home && !flats[p.0 as usize] {
                    let rows: Vec<&content::Building> = type_ids
                        .iter()
                        .map(|id| &content.buildings[*id])
                        .filter(|r| r.form == BuildingForm::Row && r.wealth == t.wealth)
                        .collect();
                    if rows.is_empty() {
                        return Some(town::PlotAsk { row_m: 0, garden_m });
                    }
                    // A row house holds more people than the house it
                    // stands in for: fewer plots than small homes.
                    let owed = &mut owed[t.wealth.map_or(0, Wealth::index)];
                    *owed += i64::from(t.residents);
                    if *owed <= 0 {
                        return None;
                    }
                    let row = rows[i % rows.len()];
                    *owed -= i64::from(row.residents);
                    return Some(town::PlotAsk {
                        row_m: row.footprint_m.0,
                        garden_m,
                    });
                }
                // A business that will move into a ground floor asks for
                // no plot of its own: as many as homes on busy streets
                // take one in.
                let moves_in = t.kind == BuildingKind::Shop || t.ground.is_some();
                if moves_in && permille_roll(i as u64) < u64::from(st.ground_trade_busy_permille) {
                    return None;
                }
                let w = t.footprint_m.0;
                Some(town::PlotAsk {
                    row_m: if (row_lo..=row_hi).contains(&w) { w } else { 0 },
                    garden_m,
                })
            })
            .collect();
        // Land for the trade and the industrial estate, from the buildings
        // that belong there.
        let estate_m2 = |zone: content::Zone| -> u64 {
            planned
                .iter()
                .map(|p| &content.buildings[type_ids[p.0 as usize]])
                .filter(|b| b.zone == Some(zone))
                .map(|b| {
                    if b.hall.is_some() {
                        let h = hall_plot(b);
                        u64::from(h.width_m * h.depth_m)
                    } else {
                        let w = b.footprint_m.0 + 2 * st.plots.side_min_m + 2;
                        // (Its plot reaches the middle of a deep block.)
                        u64::from(w * st.plots.depth_m * 2)
                    }
                })
                .sum::<u64>()
                * u64::from(st.zone_plot_permille)
                / 1000
        };
        let estates_m2 = (
            estate_m2(content::Zone::Industry),
            estate_m2(content::Zone::Trade),
        );
        let (mut streets, planned, placed) = 'attempts: {
            for attempt in 0..st.max_attempts {
                let mut srng = Rng::stream(seed, 0x5EED_0000 + ci as u64 * 64 + u64::from(attempt));
                // The core of rows grows with the town: rows reach far
                // beyond half the radius (whole towns measured, 08.12.2026).
                let core_radius = if pop >= st.centre.min_population {
                    radius * u64::from(st.centre.radius_permille) / 1000
                } else {
                    0
                };
                let (south, north) = land.seam_rows(center.face);
                let row = i64::from(land.grid.row_dm());
                let site = town::Site {
                    city: id.0,
                    face: center.face,
                    // (The origin lies on the lower edge of its row.)
                    seams_dm: (-i64::from(south) * row, (i64::from(north) + 1) * row),
                    centre_m: (center.x_m, center.y_m),
                    population: pop,
                    radius_m: radius as u32,
                    core_radius_m: core_radius as u32,
                    towards: &towards,
                    landmarks: landmarks.len() as u8,
                    asks: &asks,
                    estate_fronts_m: &estate_fronts,
                    module_m: wg.build_grid.module_m,
                    estates_m2,
                    hall_plots: &hall_plots,
                };
                let near_rivers = crate::terrain::rivers_near(terrain.rivers, site.face, site.centre_m, site.radius_m);
                let near = Terrain { rivers: &near_rivers, coast: terrain.coast, ..terrain };
                let ground = crate::terrain::TownGround { t: &near, streets: st };
                let mut layout = town::generate(&ground, st, &mut srng, &site);
                if let Some((plan, placed)) = assign_plots(
                    content,
                    st,
                    &type_ids,
                    &by_density,
                    &planned,
                    &landmarks,
                    &mut layout,
                    first,
                    wg.build_grid.module_m.max(1) * 10,
                    pop,
                    station.map(type_index),
                ) {
                    break 'attempts (layout, plan, placed);
                }
                radius = radius * u64::from(st.grow_permille) / 1000;
            }
            return Err(WorldError::CityTooLarge {
                city: id,
                buildings: planned.len(),
            });
        };
        town::mark_built(&mut streets);

        for (offset, (ti, kind, _, _)) in planned.iter().enumerate() {
            let plot = placed[offset];
            let house = streets.plots[plot as usize]
                .house
                .expect("assigned plots have a house");
            buildings.push(Building {
                type_index: *ti,
                kind: *kind,
                city: id,
                pos: WorldPos {
                    face: center.face,
                    x_m: house.x_dm.div_euclid(10),
                    y_m: house.y_dm.div_euclid(10),
                },
                plot,
                residents: 0,
                workers: 0,
                nearest_shop: 0,
            });
        }
        all_streets.push(streets);
        let last = buildings.len() as u32;

        // Nearest shop per building.
        let shop_ids: Vec<u32> = (first..last)
            .filter(|&b| buildings[b as usize].kind == BuildingKind::Shop)
            .collect();
        for b in first..last {
            let pos = buildings[b as usize].pos;
            let nearest = shop_ids
                .iter()
                .copied()
                .min_by_key(|&s| (pos.manhattan_m(buildings[s as usize].pos), s))
                .expect("every city has a shop");
            buildings[b as usize].nearest_shop = nearest;
        }

        // Citizens: homes of their wealth level in order, jobs from shuffled slots.
        let mut home_slots: [Vec<u32>; 3] = Default::default();
        let mut job_slots: Vec<u32> = Vec::with_capacity(jobs as usize);
        for (offset, (ti, _, res, jb)) in planned.iter().enumerate() {
            let b = first + offset as u32;
            if let Some(w) = content.buildings[type_ids[*ti as usize]].wealth {
                home_slots[w.index()].extend(std::iter::repeat_n(b, *res as usize));
            }
            job_slots.extend(std::iter::repeat_n(b, *jb as usize));
        }
        rng.shuffle(&mut job_slots);
        let first_citizen = citizens.len() as u32;
        for wealth in Wealth::ALL {
            let class = wealth.index();
            for &home in &home_slots[class][..per_class[class] as usize] {
                buildings[home as usize].residents += 1;
                citizens.push(
                    home,
                    None,
                    class as u8,
                    balance.start_wealth_cents[class],
                    id,
                );
            }
        }
        // The first `employed` citizens of a shuffled order get a job.
        let mut order: Vec<u32> = (first_citizen..first_citizen + pop).collect();
        rng.shuffle(&mut order);
        for (n, &c) in order.iter().take(employed as usize).enumerate() {
            let w = job_slots[n];
            buildings[w as usize].workers += 1;
            citizens.set_work(c, Some(w));
        }
    }

    Ok(GeneratedWorld {
        countries,
        rivers,
        ports,
        streets: all_streets,
        cities: out_cities,
        buildings,
        citizens,
        land,
    })
}
