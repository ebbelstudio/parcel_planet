//! Doors of vehicle models (spec `docs/specs/animation.md`, Fahrzeuge): the
//! asset pipeline cuts each door into a node of its own, pivoted on the hinge
//! (`assets/pipeline/doors.json`). A vehicle with a [`CarDoor`] swings its
//! door parts out by that share of their opening angle; the view sets it
//! while a citizen boards or alights (`anim::door_open`).

use super::models::{ModelSpawned, WantsModel};
use bevy::prelude::*;
use std::path::Path;

/// How far the doors of a vehicle stand open: 0 shut, 1 fully open.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct CarDoor {
    pub open: f32,
}

/// A door part of a vehicle model: the glTF node it hangs on and its rotation
/// when shut.
#[derive(Component, Clone, Debug)]
pub struct DoorLeaf {
    pub node: String,
    pub rest: Quat,
}

/// Node name prefix of door parts (asset pipeline, `doors.json`).
pub const DOOR_NODE_PREFIX: &str = "door_";

#[derive(Clone, Debug, serde::Deserialize)]
struct DoorEntry {
    node: String,
    side: f32,
    open_deg: f32,
}

#[derive(Clone, Debug, serde::Deserialize)]
struct VehicleDoors {
    prefix: String,
    doors: Vec<DoorEntry>,
}

/// The door plan of the asset pipeline: which side each door hangs on and
/// how far it opens.
#[derive(Resource, Clone, Debug, Default, serde::Deserialize)]
pub struct DoorPlan {
    vehicles: Vec<VehicleDoors>,
}

impl DoorPlan {
    pub fn load(root: &Path) -> Result<Self, String> {
        let path = root.join("assets/pipeline/doors.json");
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Rotation of a door node of a model, `open` of the way out. Doors swing
    /// about the hinge's vertical axis, their back edge outward.
    pub fn swing(&self, model: &str, node: &str, open: f32) -> Option<Quat> {
        let door = self
            .vehicles
            .iter()
            .filter(|v| model.starts_with(&v.prefix))
            .flat_map(|v| &v.doors)
            .find(|d| d.node == node)?;
        Some(Quat::from_rotation_y(-door.side * door.open_deg.to_radians() * open.clamp(0.0, 1.0)))
    }
}

/// Turns the door parts of vehicles whose [`CarDoor`] changed, and of door
/// parts that just appeared under a vehicle with a [`CarDoor`].
pub fn swing_doors(
    plan: Option<Res<DoorPlan>>,
    vehicles: Query<(Ref<CarDoor>, &WantsModel, &Children), With<ModelSpawned>>,
    mut leaves: Query<(Ref<DoorLeaf>, &mut Transform)>,
) {
    let Some(plan) = plan else { return };
    for (door, want, children) in &vehicles {
        let mut leaf_iter = leaves.iter_many_mut(children);
        while let Some(found) = leaf_iter.fetch_next() {
            let Ok((leaf, mut transform)) = found else { continue };
            if !door.is_changed() && !leaf.is_added() {
                continue;
            }
            if let Some(turn) = plan.swing(&want.id, &leaf.node, door.open) {
                transform.rotation = leaf.rest * turn;
            }
        }
    }
}

pub struct DoorPlugin {
    pub root: std::path::PathBuf,
}

impl Plugin for DoorPlugin {
    fn build(&self, app: &mut App) {
        match DoorPlan::load(&self.root) {
            Ok(plan) => {
                app.insert_resource(plan);
            }
            Err(err) => error!(system = "client", code = "E-CLIENT-0013", error = %err, "door plan missing"),
        }
        app.add_systems(PostUpdate, swing_doors.before(TransformSystems::Propagate));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    #[test]
    fn car_doors_swing_out_on_the_drivers_side() {
        let plan = DoorPlan::load(&root()).unwrap();
        let shut = plan.swing("veh_car_mid_a", "door_fl", 0.0).unwrap();
        assert!(shut.angle_between(Quat::IDENTITY) < 1e-4);
        let open = plan.swing("veh_car_mid_a", "door_fl", 1.0).unwrap();
        // the back edge of the door (towards -z) moves out to the driver's side (+x)
        let back_edge = open * Vec3::new(0.0, 0.0, -1.0);
        assert!(back_edge.x > 0.8, "{back_edge}");
        assert!(plan.swing("veh_truck_a", "door_fl", 1.0).is_none());
        assert!(plan.swing("veh_car_mid_a", "door_rr", 1.0).is_none());
    }

    #[test]
    fn every_car_model_has_the_doors_of_the_plan() {
        let plan = DoorPlan::load(&root()).unwrap();
        let dir = root().join("assets/models/veh");
        let mut cars = 0;
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if !name.ends_with(".glb") {
                continue;
            }
            for v in plan.vehicles.iter().filter(|v| name.starts_with(&v.prefix)) {
                let bytes = std::fs::read(&path).unwrap();
                for d in &v.doors {
                    assert!(bytes.windows(d.node.len()).any(|w| w == d.node.as_bytes()), "{name} has no node {}", d.node);
                }
                cars += 1;
            }
        }
        assert!(cars >= 9, "only {cars} car models");
    }
}
