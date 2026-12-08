//! House doors that open (spec `docs/specs/animation.md`, Fahrzeuge und
//! Anlagen): code-built houses keep their body in the merged chunk mesh, the
//! leaf at `socket_door` becomes an entity of its own. While a citizen steps
//! out of or into a building (`exit`, `enter` of `citizen.walk`), its door
//! swings by [`anim::door_open`].

use super::agents::Walker;
use super::anim;
use super::streets;
use super::{GameLink, WorldMaterials};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use procgen::building::{DoorLeaf, House};
use procgen::mesh::Place;
use procgen::Kit;

/// A door leaf of a house in the view.
#[derive(Component, Clone, Debug)]
pub struct HouseDoor {
    pub building: u64,
    pub door: u32,
    /// Where the house stands in the scene.
    house: Transform,
    hinge: Vec3,
    yaw: f32,
    open_yaw: f32,
}

impl HouseDoor {
    /// Transform of the leaf, `open` from 0 (shut) to 1.
    pub fn transform(&self, open: f32) -> Transform {
        let leaf = Transform::from_translation(self.hinge).with_rotation(Quat::from_rotation_y(self.yaw + self.open_yaw * open.clamp(0.0, 1.0)));
        self.house * leaf
    }
}

/// Door leaves of the view by building and door number (0 = the main door
/// at `socket_door`, as `citizen.walk` names it).
#[derive(Resource, Default)]
pub struct HouseDoors {
    pub by_door: HashMap<(u64, u32), Entity>,
}

/// The parts of a house for the view: the body with every door that does not
/// open merged in shut, and the leaves that open, with their door number.
/// Only houses that are buildings of the game have doors that open.
pub fn split(house: &House, building: Option<u64>) -> (procgen::Mesh, Vec<(u32, &DoorLeaf)>) {
    let mut body = house.body.clone();
    let mut opening = Vec::new();
    for leaf in &house.doors {
        if leaf.main && building.is_some() && opening.is_empty() {
            opening.push((0, leaf));
        } else {
            body.extend_placed(&leaf.mesh, &leaf.place(0.0));
        }
    }
    (body, opening)
}

/// Puts a code-built house into the view: its body into `chunk` (merged with
/// the other houses of the chunk), its main door as an entity of its own.
#[allow(clippy::too_many_arguments)]
pub fn place_house(world: &mut World, chunk: &mut procgen::Mesh, kit: &Kit, house: &House, building: Option<u64>, at: Vec3, yaw: f32) {
    let (body, leaves) = split(house, building);
    chunk.extend_placed(&body, &Place::at([at.x, at.y, at.z]).yaw(yaw));
    let Some(building) = building else { return };
    if leaves.is_empty() {
        return;
    }
    let material = world.resource::<WorldMaterials>().road.clone();
    let house_at = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw));
    for (door, leaf) in leaves {
        let mesh = world.resource_mut::<Assets<Mesh>>().add(streets::to_bevy(&leaf.mesh, kit));
        let part = HouseDoor { building, door, house: house_at, hinge: Vec3::from(leaf.hinge), yaw: leaf.yaw, open_yaw: leaf.open_yaw };
        let entity = world.spawn((Mesh3d(mesh), MeshMaterial3d(material.clone()), part.transform(0.0), part, Name::new(format!("door {building}/{door}")))).id();
        world.get_resource_or_init::<HouseDoors>().by_door.insert((building, door), entity);
    }
}

/// Swings the doors that citizens step through and shuts those they left.
pub fn open_house_doors(
    link: Res<GameLink>,
    doors: Option<Res<HouseDoors>>,
    walkers: Query<&Walker>,
    mut leaves: Query<(&HouseDoor, &mut Transform)>,
    mut open: Local<HashMap<Entity, f32>>,
) {
    let Some(doors) = doors else { return };
    let now_ms = link.now() * f64::from(link.seconds_per_tick) * 1000.0;
    let mut now: HashMap<Entity, f32> = HashMap::default();
    for w in &walkers {
        let pose = w.walk.at(now_ms);
        let leg = &w.walk.legs[pose.leg];
        let Some(&entity) = leg.building.and_then(|b| doors.by_door.get(&(b, leg.door.unwrap_or(0)))) else { continue };
        let share = anim::door_open(&leg.kind, pose.ms_in_leg as f32, pose.leg_ms as f32);
        if share > 0.0 {
            let o = now.entry(entity).or_insert(0.0);
            *o = o.max(share);
        }
    }
    for (&entity, &was) in open.iter() {
        if !now.contains_key(&entity) && was > 0.0 {
            if let Ok((door, mut t)) = leaves.get_mut(entity) {
                *t = door.transform(0.0);
            }
        }
    }
    for (&entity, &share) in now.iter() {
        if open.get(&entity) != Some(&share) {
            if let Ok((door, mut t)) = leaves.get_mut(entity) {
                *t = door.transform(share);
            }
        }
    }
    *open = now;
}

/// For `world.stats`: door leaves in the view and how many stand open.
pub fn stats(world: &mut World) -> serde_json::Value {
    let leaves = world.get_resource::<HouseDoors>().map_or(0, |d| d.by_door.len());
    let mut q = world.query::<(&HouseDoor, &Transform)>();
    let open = q.iter(world).filter(|(d, t)| t.rotation.angle_between(d.transform(0.0).rotation) > 0.01).count();
    serde_json::json!({ "leaves": leaves, "open": open })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leaf(main: bool) -> DoorLeaf {
        let mut mesh = procgen::Mesh::new();
        mesh.positions = vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 2.0, 0.0]];
        mesh.normals = vec![[0.0, 0.0, 1.0]; 3];
        mesh.colors = vec![0; 3];
        DoorLeaf { mesh, hinge: [2.0, 0.0, 3.0], yaw: 0.0, open_yaw: 1.5, main }
    }

    #[test]
    fn only_the_main_door_of_a_game_building_opens() {
        let house = House { body: procgen::Mesh::new(), doors: vec![leaf(false), leaf(true)] };
        let (body, opening) = split(&house, Some(7));
        assert_eq!(opening.len(), 1);
        assert!(opening[0].1.main && opening[0].0 == 0);
        assert_eq!(body.positions.len(), 3, "the other door stays in the body");
        let (body, opening) = split(&house, None);
        assert!(opening.is_empty());
        assert_eq!(body.positions.len(), 6);
    }

    #[test]
    fn an_open_door_turns_about_its_hinge_in_the_house_frame() {
        let l = leaf(true);
        let house = Transform::from_xyz(10.0, 0.0, 0.0).with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2));
        let d = HouseDoor { building: 1, door: 0, house, hinge: Vec3::from(l.hinge), yaw: l.yaw, open_yaw: l.open_yaw };
        // the shut leaf sits where procgen puts it in a merged house
        let shut = d.transform(0.0);
        let mut merged = procgen::Mesh::new();
        merged.extend_placed(&l.mesh, &l.place(0.0));
        let mut placed = procgen::Mesh::new();
        placed.extend_placed(&merged, &Place::at([10.0, 0.0, 0.0]).yaw(std::f32::consts::FRAC_PI_2));
        for (p, q) in l.mesh.positions.iter().zip(&placed.positions) {
            assert!(shut.transform_point(Vec3::from(*p)).distance(Vec3::from(*q)) < 1e-4);
        }
        // opening moves the free edge, not the hinge
        let open = d.transform(1.0);
        assert!(open.transform_point(Vec3::ZERO).distance(shut.transform_point(Vec3::ZERO)) < 1e-4);
        assert!(open.transform_point(Vec3::X).distance(shut.transform_point(Vec3::X)) > 0.5);
    }
}
