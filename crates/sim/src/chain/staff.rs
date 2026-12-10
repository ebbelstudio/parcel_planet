//! Track B (Spur B), section S2: posts and shifts staffed by citizens.
//!
//! Owned by track B. Only this file, its data and its texts change when
//! the track fills its bodies; names and fields are the contract of track 0
//! (`protocol::chain::OWNERS`, `docs/katalog.md`).
//!
//! Every counter gives one post per shift; the shifts cover the opening
//! hours of the site, each at most `shift_minutes` of `balance/citizens.ron`
//! long (B-71). Posts are numbered in order: counter by counter, shift by
//! shift. Staff are real citizens of the city who were out of work; the
//! simulation picks them (Keith 10.12.2026, question B 12), the firm pays
//! their wage every day. At a rented counter the operator's own staff serve
//! and the firm hires nobody (B-14, B-15).
//!
//! Interfaces for the other tracks: `post_rows` (posts with shift and
//! citizen), `staffed_now` (counters served at a tick), `employer`.

use super::site::{self, Ground, rules};
use super::{Cx, Out};
use crate::citizens::{NO_BUILDING, State as CitizenState};
use crate::game::Game;
use crate::invariants::InvariantViolation;
use protocol::chain::{PostRow, Shift};
use protocol::{
    Account, Cause, Cents, CitizenId, Event, EventId, MoneyReason, PostId, Reject, RejectCode,
    SiteId, Tick,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Save format of this track's state. Raise it by one whenever
/// `StaffState` changes shape; the save format of the game follows.
pub const FORMAT: u16 = 1;

/// State of track B. Part of the save game and the checksum.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StaffState {
    /// Who holds a post, by `post_key(site, post)`.
    pub posts: BTreeMap<u64, CitizenId>,
    /// Where a citizen works, by citizen: the reverse of `posts`.
    pub jobs: BTreeMap<CitizenId, (SiteId, PostId)>,
}

fn post_key(site: SiteId, post: PostId) -> u64 {
    (u64::from(site.0) << 32) | u64::from(post.0)
}

/// The shifts that cover opening hours: each window split into pieces of
/// at most `shift_minutes`, rounded up (B-71).
pub fn shifts_for(hours: &[Shift], shift_minutes: u16) -> Vec<Shift> {
    let len = shift_minutes.max(1);
    let mut out = Vec::new();
    for h in hours {
        let mut start = h.start_minute;
        let mut left = h.minutes;
        while left > 0 {
            let minutes = left.min(len);
            out.push(Shift {
                start_minute: start % 1440,
                minutes,
                weekdays: h.weekdays,
            });
            start += minutes;
            left -= minutes;
        }
    }
    out
}

/// Posts of a site: (post, shift), first counter by counter, then one
/// driver post per delivery vehicle (track C, C-18), each shift by shift.
pub fn posts(g: &Game, id: SiteId) -> Vec<(PostId, Shift)> {
    let Some(s) = site::site(g, id) else {
        return Vec::new();
    };
    let shifts = shifts_for(&s.hours, shift_minutes(g));
    let seats = u32::from(s.contents.counters) + u32::from(s.contents.delivery_vehicles);
    (0..seats)
        .flat_map(|_| shifts.iter().copied())
        .enumerate()
        .map(|(i, sh)| (PostId(i as u32), sh))
        .collect()
}

/// What a post is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PostKind {
    Counter,
    Driver,
}

/// Number of counter posts of a site; the driver posts follow them.
fn counter_posts(g: &Game, id: SiteId) -> u32 {
    site::site(g, id).map_or(0, |s| {
        u32::from(s.contents.counters) * shifts_for(&s.hours, shift_minutes(g)).len() as u32
    })
}

/// Whether a post of a site is a counter or a driver post.
pub fn post_kind(g: &Game, id: SiteId, post: PostId) -> PostKind {
    if post.0 < counter_posts(g, id) {
        PostKind::Counter
    } else {
        PostKind::Driver
    }
}

/// Drivers of a site whose shift runs at `tick`, in order of their posts
/// (track C, C-18 to C-22). Whether a driver is in the depot or on tour is
/// track C's business.
pub fn drivers_on_shift(g: &Game, id: SiteId, tick: Tick) -> Vec<CitizenId> {
    let Some(city) = site::city_of(g, id) else {
        return Vec::new();
    };
    let first = counter_posts(g, id);
    post_rows(g, id)
        .into_iter()
        .filter(|r| r.post.0 >= first && site::hours_cover(g, city, &[r.shift], tick))
        .filter_map(|r| r.citizen)
        .collect()
}

/// Tick at which the running shift of `citizen` at site `id` ends, or
/// `None` if the citizen has no post there or the shift does not run now.
pub fn shift_end(g: &Game, id: SiteId, citizen: CitizenId, tick: Tick) -> Option<Tick> {
    let city = site::city_of(g, id)?;
    let row = post_rows(g, id)
        .into_iter()
        .find(|r| r.citizen == Some(citizen) && site::hours_cover(g, city, &[r.shift], tick))?;
    let now = g.local.time(&g.rules.clock, city.index(), tick);
    let minute = u64::from(now.hour) * 60 + u64::from(now.minute);
    let start = u64::from(row.shift.start_minute);
    // minutes since the shift started, also past midnight
    let since = (minute + 1440 - start) % 1440;
    let left = u64::from(row.shift.minutes).saturating_sub(since);
    Some(Tick(tick.0 + g.rules.clock.minutes_to_ticks(left)))
}

fn shift_minutes(g: &Game) -> u16 {
    g.content.balance.citizens.shift_minutes.min(1440) as u16
}

/// Posts with their shift and who holds them. At a rented counter the
/// operator's staff hold the posts: the citizens who work in the building.
pub fn post_rows(g: &Game, id: SiteId) -> Vec<PostRow> {
    let operator_staff = match site::site(g, id).map(|s| s.ground) {
        Some(Ground::RentedCounter { building }) => workers_of(g, building.0),
        _ => Vec::new(),
    };
    let st = &g.state.chain.staff;
    let first = counter_posts(g, id);
    posts(g, id)
        .into_iter()
        .enumerate()
        .map(|(i, (post, shift))| PostRow {
            post,
            part: None,
            shift,
            citizen: if operator_staff.is_empty() || post.0 >= first {
                st.posts.get(&post_key(id, post)).copied()
            } else {
                Some(operator_staff[i % operator_staff.len()])
            },
        })
        .collect()
}

fn workers_of(g: &Game, building: u32) -> Vec<CitizenId> {
    let c = &g.state.citizens;
    (0..c.len() as u32)
        .filter(|&i| c.work[i as usize] == building)
        .map(CitizenId)
        .collect()
}

/// The site a citizen works at, if any.
pub fn employer(g: &Game, citizen: CitizenId) -> Option<(SiteId, PostId)> {
    g.state.chain.staff.jobs.get(&citizen).copied()
}

/// Counters served at `tick`: posts whose shift runs now and whose holder
/// is at work in the site. A post nobody holds serves nobody (B-68); a new
/// hire serves from their first arrival (B-69).
pub fn staffed_now(g: &Game, id: SiteId, tick: Tick) -> u16 {
    let Some(s) = site::site(g, id) else {
        return 0;
    };
    let building = site::building_of(g, id).map(|b| b.0);
    let c = &g.state.citizens;
    let first = counter_posts(g, id);
    let served = post_rows(g, id)
        .into_iter()
        .filter(|row| row.post.0 < first)
        .filter(|row| site::hours_cover(g, s.city, &[row.shift], tick))
        .filter(|row| {
            row.citizen.is_some_and(|who| {
                let i = who.index();
                match building {
                    Some(b) => {
                        CitizenState::from_u8(c.state[i]) == CitizenState::AtWork
                            && c.location[i] == b
                    }
                    // own lots have no building yet: the hire is there in
                    // their shift until track K gives the site a workplace
                    None => true,
                }
            })
        })
        .count();
    served.min(usize::from(s.contents.counters)) as u16
}

/// After the posts of a site changed (hours, counters): whoever holds a
/// post that is gone is out of work again.
pub(crate) fn fit_posts(g: &mut Game, id: SiteId) {
    let count = posts(g, id).len() as u32;
    let gone: Vec<(PostId, CitizenId)> = g
        .state
        .chain
        .staff
        .jobs
        .iter()
        .filter(|(_, (s, p))| *s == id && p.0 >= count)
        .map(|(&c, &(_, p))| (p, c))
        .collect();
    for (post, citizen) in gone {
        release(g, id, post, citizen);
    }
}

fn release(g: &mut Game, site: SiteId, post: PostId, citizen: CitizenId) {
    let st = &mut g.state.chain.staff;
    st.posts.remove(&post_key(site, post));
    st.jobs.remove(&citizen);
    if let Some(b) = site::building_of(g, site)
        && g.state.citizens.work[citizen.index()] == b.0
    {
        set_job(g, citizen, None);
    }
}

/// Give a citizen work in a building or none, keeping the worker count of
/// the buildings in step (`building.capacity_respected`).
pub(crate) fn set_job(g: &mut Game, citizen: CitizenId, building: Option<u32>) {
    if let Some(old) = g.state.citizens.work_of(citizen.0)
        && let Some(b) = g.state.buildings.get_mut(old as usize)
    {
        b.workers = b.workers.saturating_sub(1);
    }
    if let Some(new) = building
        && let Some(b) = g.state.buildings.get_mut(new as usize)
    {
        b.workers += 1;
    }
    g.state.citizens.set_work(citizen.0, building);
}

/// Free workplaces of a building (its jobs less its workers).
fn free_jobs(g: &Game, building: u32) -> u32 {
    let b = &g.state.buildings[building as usize];
    let ty = g
        .content
        .buildings
        .values()
        .nth(usize::from(b.type_index))
        .expect("type index");
    ty.jobs.saturating_sub(b.workers)
}

/// A site closes: all its staff are out of work.
pub(crate) fn release_site(g: &mut Game, id: SiteId, _cause: &Cause, _out: &mut Out) {
    let held: Vec<(PostId, CitizenId)> = g
        .state
        .chain
        .staff
        .jobs
        .iter()
        .filter(|(_, (s, _))| *s == id)
        .map(|(&c, &(_, p))| (p, c))
        .collect();
    for (post, citizen) in held {
        release(g, id, post, citizen);
    }
}

/// Every tick.
pub(crate) fn step(_g: &mut Game, _tick: Tick, _out: &mut Out) {}

/// At the start of each day, after `day.started` (`day_event`): one wage
/// per hired citizen from the firm (B-70).
pub(crate) fn start_day(g: &mut Game, _tick: Tick, day_event: EventId, out: &mut Out) {
    let wage = Cents(rules().counter_wage_cents_per_day);
    let due: Vec<(CitizenId, SiteId)> = g
        .state
        .chain
        .staff
        .jobs
        .iter()
        .map(|(&c, &(s, _))| (c, s))
        .collect();
    for (citizen, id) in due {
        let Some(firm) = site::site(g, id).map(|s| s.firm) else {
            continue;
        };
        let ev = site::book(
            g,
            Account::Firm(firm),
            Account::Citizen(citizen),
            wage,
            MoneyReason::Wage,
        );
        out.push((Cause::Event { id: day_event }, ev));
    }
}

/// Self-checks of this track (codes in `crate::invariants::RULES`): one job
/// per citizen and one citizen per post (B-66).
pub(crate) fn check(g: &Game, out: &mut Vec<InvariantViolation>) {
    let st = &g.state.chain.staff;
    let mut bad = Vec::new();
    if st.posts.len() != st.jobs.len() {
        bad.push(format!(
            "{} posts held but {} citizens hired",
            st.posts.len(),
            st.jobs.len()
        ));
    }
    for (&citizen, &(site_id, post)) in &st.jobs {
        if st.posts.get(&post_key(site_id, post)) != Some(&citizen) {
            bad.push(format!("citizen {} holds a post that names someone else", citizen.0));
        }
        if site::site(g, site_id).is_none() {
            bad.push(format!("citizen {} works at closed site {}", citizen.0, site_id.0));
        }
        if let Some(b) = site::building_of(g, site_id)
            && g.state.citizens.work[citizen.index()] != b.0
        {
            bad.push(format!("citizen {} is hired but works elsewhere", citizen.0));
        }
    }
    for msg in bad {
        g.violation(out, "E-SIM-0120", "staff.one_job_one_post", msg);
    }
}

/// `staff.hire`: the simulation fills the post with the citizen of the
/// site's city with the lowest id who has no work (question B 12; the
/// command will name a count with the contract amendment of track 0).
pub(crate) fn cmd_staff_hire(
    g: &mut Game,
    cx: &mut Cx,
    id: SiteId,
    post: PostId,
    _shift: Shift,
) -> Result<(), Reject> {
    let s = match site::site(g, id) {
        Some(s) if s.firm == cx.firm => s,
        Some(_) => {
            return Err(Reject::new(RejectCode::UnknownSite)
                .arg("site", i64::from(id.0))
                .arg("why", "not_your_site"));
        }
        None => return Err(Reject::new(RejectCode::UnknownSite).arg("site", i64::from(id.0))),
    };
    if matches!(s.ground, Ground::RentedCounter { .. }) {
        return Err(Reject::new(RejectCode::StaffHirePostTaken)
            .arg("site", i64::from(id.0))
            .arg("why", "operator_post"));
    }
    let city = s.city;
    if !posts(g, id).iter().any(|(p, _)| *p == post) {
        return Err(Reject::new(RejectCode::StaffHirePostTaken)
            .arg("post", i64::from(post.0))
            .arg("why", "unknown_post"));
    }
    if g.state.chain.staff.posts.contains_key(&post_key(id, post)) {
        return Err(Reject::new(RejectCode::StaffHirePostTaken).arg("post", i64::from(post.0)));
    }
    if let Some(b) = site::building_of(g, id)
        && free_jobs(g, b.0) == 0
    {
        return Err(Reject::new(RejectCode::StaffHirePostTaken)
            .arg("site", i64::from(id.0))
            .arg("why", "no_workplace"));
    }
    let Some(citizen) = applicant(g, city) else {
        return Err(Reject::new(RejectCode::StaffHirePostTaken)
            .arg("site", i64::from(id.0))
            .arg("why", "no_applicant"));
    };
    let st = &mut g.state.chain.staff;
    st.posts.insert(post_key(id, post), citizen);
    st.jobs.insert(citizen, (id, post));
    if let Some(b) = site::building_of(g, id) {
        set_job(g, citizen, Some(b.0));
    }
    cx.emit(Event::StaffHired {
        site: id,
        post,
        citizen,
    });
    Ok(())
}

/// The citizen of `city` with the lowest id who has no work.
fn applicant(g: &Game, city: protocol::CityId) -> Option<CitizenId> {
    let c = &g.state.citizens;
    let jobs = &g.state.chain.staff.jobs;
    (0..c.len() as u32)
        .map(CitizenId)
        .find(|who| {
            let i = who.index();
            c.city[i] == city.0 && c.work[i] == NO_BUILDING && !jobs.contains_key(who)
        })
}

// Events of this track: `staff.hired`.

#[cfg(test)]
mod tests {
    use super::*;

    fn s(start_minute: u16, minutes: u16) -> Shift {
        Shift {
            start_minute,
            minutes,
            weekdays: 0x1f,
        }
    }

    #[test]
    fn b71_shifts_cover_the_hours_rounded_up() {
        assert_eq!(shifts_for(&[s(360, 480)], 480), vec![s(360, 480)]);
        assert_eq!(shifts_for(&[s(360, 720)], 480), vec![s(360, 480), s(840, 240)]);
        assert_eq!(
            shifts_for(&[s(360, 960)], 480),
            vec![s(360, 480), s(840, 480)]
        );
        assert_eq!(shifts_for(&[s(1200, 480)], 300), vec![s(1200, 300), s(60, 180)]);
    }
}
