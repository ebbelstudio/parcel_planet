//! Selecting a shipment and following it with the camera (criteria N-65 to
//! N-76). The shipment is marked where it is drawn: in a figure's hands or on
//! a doorstep. Following keeps the city camera on it through every change of
//! place; at each change the camera goes to the distance of the new kind of
//! place (`follow_distance_m` in `chain-style.ron`), and a distance the
//! player zoomed to holds until the next change (Keith, 10.12.2026).

use bevy::prelude::*;
use serde_json::{Value, json};
use ui_kit::tokens::ColorToken;
use ui_kit::widgets::Theme;
use ui_kit::widgets::theme::color;

use super::super::camera::{CityCamera, Following};
use super::super::select::Selection;
use super::{ChainView, Want};

/// Kind of place for the camera distance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// Carried, on a doorstep, in a store: street distance.
    Carry,
    /// In a vehicle or a container on land.
    Drive,
    /// On a ship at sea; comes with the ship's place in `voyage.list`.
    #[allow(dead_code)]
    Sea,
}

impl Reach {
    pub fn of(at: &protocol::chain::Place) -> Self {
        use protocol::chain::Place;
        match at {
            Place::Vehicle(_) | Place::Unit(_) => Reach::Drive,
            _ => Reach::Carry,
        }
    }

    pub fn distance_m(self, style: &super::style::ChainStyle) -> f32 {
        let f = style.follow_distance_m;
        match self {
            Reach::Carry => f.carry,
            Reach::Drive => f.drive,
            Reach::Sea => f.sea,
        }
    }

    fn key(self) -> &'static str {
        match self {
            Reach::Carry => "carry",
            Reach::Drive => "drive",
            Reach::Sea => "sea",
        }
    }
}

/// The selected shipment.
#[derive(Resource, Default, Debug)]
pub struct ParcelSelection {
    pub parcel: Option<u64>,
    pub follow: bool,
    /// Place of the shipment when the camera last set its distance.
    placed: Option<protocol::chain::Place>,
    /// The shipment reached its end (delivered, lost, seized): the camera stays.
    pub ended: bool,
}

/// The entity drawn for a shipment, if any.
fn drawn_entity(chain: &ChainView, parcel: u64) -> Option<Entity> {
    chain.shown.iter().find(|s| s.parcel == parcel).map(|s| s.mesh)
}

fn row_of(chain: &ChainView, parcel: u64) -> Option<&protocol::chain::ParcelRow> {
    chain.wants.iter().find(|w| super::parcel_of(w) == parcel).map(|w| match w {
        Want::InHand { row, .. } | Want::Doorstep { row, .. } | Want::Undrawn { row, .. } => row,
    })
}

/// `world.select {parcel, follow?}`.
pub fn select(world: &mut World, parcel: u64, follow: Option<bool>) -> Result<Value, String> {
    let chain = world.get_resource::<ChainView>().ok_or("world.select needs the world view")?;
    let row = row_of(chain, parcel).cloned().ok_or_else(|| format!("no shipment {parcel} in the chain view"))?;
    let marked = drawn_entity(chain, parcel).is_some();
    // one selection at a time: a shipment replaces a citizen or a building
    if let Some(mut sel) = world.get_resource_mut::<Selection>() {
        sel.clear();
    }
    let mut sel = world.get_resource_or_init::<ParcelSelection>();
    if sel.parcel != Some(parcel) {
        *sel = ParcelSelection { parcel: Some(parcel), ..default() };
    }
    if let Some(f) = follow {
        sel.follow = f;
        sel.placed = None;
    }
    let follow = sel.follow;
    Ok(json!({"parcel": parcel, "row": row, "marked": marked, "follow": follow}))
}

/// Clears the shipment selection (`world.select {}` or another pick).
pub fn clear(world: &mut World) {
    if let Some(mut sel) = world.get_resource_mut::<ParcelSelection>() {
        *sel = ParcelSelection::default();
    }
}

/// Keeps the camera on the selected shipment and ends following on input,
/// as for citizens.
pub fn keep(
    mut commands: Commands,
    chain: Option<Res<ChainView>>,
    sel: Option<ResMut<ParcelSelection>>,
    citizen: Res<Selection>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    mut cams: Query<(Entity, &mut CityCamera, Option<&Following>)>,
) {
    let (Some(chain), Some(mut sel)) = (chain, sel) else { return };
    let Some(parcel) = sel.parcel else { return };
    if citizen.any() {
        // a citizen or a house was picked meanwhile
        *sel = ParcelSelection::default();
        return;
    }
    let Ok((cam_entity, mut cam, following)) = cams.single_mut() else { return };
    if keys.just_pressed(KeyCode::Escape) {
        *sel = ParcelSelection::default();
        if following.is_some() {
            commands.entity(cam_entity).remove::<Following>();
        }
        return;
    }
    let row = row_of(&chain, parcel);
    sel.ended = row.is_none_or(|r| {
        use protocol::chain::ParcelStatus as S;
        matches!(r.state, S::Delivered | S::Lost | S::Seized | S::Returned) && !matches!(r.at, protocol::chain::Place::Doorstep(_))
    });
    if !sel.follow {
        return;
    }
    let manual = keys.get_pressed().any(|k| *k != KeyCode::Escape) || buttons.get_pressed().next().is_some();
    if manual || sel.ended {
        sel.follow = false;
        if following.is_some() {
            commands.entity(cam_entity).remove::<Following>();
        }
        return;
    }
    let Some(row) = row else { return };
    let Some(target) = drawn_entity(&chain, parcel) else {
        return; // not drawn (inside, closed): the camera waits where it is
    };
    if following.map(|f| f.0) != Some(target) {
        commands.entity(cam_entity).insert(Following(target));
    }
    if sel.placed != Some(row.at) {
        sel.placed = Some(row.at);
        cam.distance_m = Reach::of(&row.at).distance_m(&chain.style);
    }
}

/// A ring at the selected shipment.
pub fn draw(chain: Option<Res<ChainView>>, sel: Option<Res<ParcelSelection>>, things: Query<&GlobalTransform>, theme: Res<Theme>, mut gizmos: Gizmos) {
    let (Some(chain), Some(sel)) = (chain, sel) else { return };
    let Some(e) = sel.parcel.and_then(|p| drawn_entity(&chain, p)) else { return };
    let Ok(g) = things.get(e) else { return };
    let accent = color(theme.tokens.color(ColorToken::AccentPrimary));
    let flat = Quat::from_rotation_arc(Vec3::Z, Vec3::Y);
    gizmos.circle(Isometry3d::new(g.translation(), flat), chain.style.ring_m, accent);
}

/// The selection part of `world.chain`.
pub fn report(world: &mut World) -> Value {
    let Some(sel) = world.get_resource::<ParcelSelection>() else { return Value::Null };
    let Some(parcel) = sel.parcel else { return Value::Null };
    let chain = world.resource::<ChainView>();
    let target = drawn_entity(chain, parcel);
    let reach = row_of(chain, parcel).map(|r| Reach::of(&r.at).key());
    let (follow, ended) = (sel.follow, sel.ended);
    let mut q = world.query::<&Following>();
    let on = q.iter(world).next().map(|f| f.0);
    json!({
        "parcel": parcel,
        "follow": follow,
        "ended": ended,
        "marked": target.is_some(),
        "camera_on_marked": target.is_some() && on == target,
        "reach": reach,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocol::chain::Place;

    // N-71: the camera distance follows the kind of place (80 m, 600 m, 8 km)
    #[test]
    fn the_follow_distance_comes_from_the_kind_of_place() {
        let world = super::super::super::style::WorldStyle::builtin().expect("world style");
        let style = super::super::style::ChainStyle::builtin(&world.view_ranges).expect("chain style");
        let f = style.follow_distance_m;
        assert_eq!(Reach::of(&Place::Citizen(protocol::ids::CitizenId(1))).distance_m(&style), f.carry);
        assert_eq!(Reach::of(&Place::Doorstep(protocol::ids::BuildingId(1))).distance_m(&style), f.carry);
        assert_eq!(Reach::of(&Place::Vehicle(protocol::ids::VehicleId(1))).distance_m(&style), f.drive);
        assert!(f.carry < f.drive && f.drive < f.sea);
    }
}
