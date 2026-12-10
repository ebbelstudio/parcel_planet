//! How far each class of object is drawn.
//!
//! A game names its classes (trees, cars, buildings) in a data file and
//! gives each a row of distances to the camera: up to the first the full
//! object is drawn, from there to the second its first simpler stand-in, and
//! so on; beyond the last distance nothing of the class is left. This crate
//! turns the table into Bevy's [`VisibilityRange`], which fades objects in
//! and out with a dither pattern instead of popping, tags the entities with
//! their class and counts per class what is drawn right now.
//!
//! Distances are measured from the camera to the object, never to a fixed
//! place of the world, so the same table works wherever the camera flies.

use std::collections::BTreeMap;

use bevy::camera::visibility::VisibilityRange;
use bevy::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

/// The table of all classes, loaded from the game's data.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Resource)]
#[serde(deny_unknown_fields)]
pub struct ViewRanges {
    /// Share of a distance over which a change fades (0.15: an object that
    /// ends at 600 m fades between 600 and 690 m).
    pub fade_share: f32,
    /// Per class the distances in metres where one detail step ends and the
    /// next begins, rising.
    pub classes: BTreeMap<String, Vec<f32>>,
}

/// Which detail step of a class an entity is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Step {
    /// Step `n` of the class: 0 is the full object, drawn from the camera to
    /// the first distance; step 1 is drawn from the first to the second.
    At(u8),
    /// The full object where no stand-in is built yet: it stays up to the
    /// class's last distance, so nothing vanishes early.
    Whole,
}

/// Class of a drawn entity (index into the sorted class names) and its step.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ViewClass {
    pub class: u16,
    pub step: Step,
}

/// What a game puts on a mesh entity to draw it by its class's distances. A
/// visibility range does not pass down a hierarchy: whoever spawns the mesh
/// children of a model puts the tag on each of them.
pub type Tag = (ViewClass, VisibilityRange);

impl ViewRanges {
    /// Faults of the table, for the game's data check.
    pub fn check(&self) -> Result<(), String> {
        if !(0.0..=1.0).contains(&self.fade_share) {
            return Err(format!("view_ranges: fade_share {} is not between 0 and 1", self.fade_share));
        }
        for (name, steps) in &self.classes {
            if steps.is_empty() || steps.len() > usize::from(u8::MAX) {
                return Err(format!("view_ranges: {name}: needs 1 to 255 distances"));
            }
            let mut last = 0.0;
            for &m in steps {
                // a step must be longer than the fade into it
                if m.is_nan() || m <= last * (1.0 + self.fade_share) {
                    return Err(format!("view_ranges: {name}: {m} must lie beyond {last} and its fade"));
                }
                last = m;
            }
        }
        Ok(())
    }

    fn index(&self, class: &str) -> Option<(u16, &[f32])> {
        let i = self.classes.keys().position(|k| k == class)?;
        Some((u16::try_from(i).ok()?, &self.classes[class]))
    }

    /// Distances between which `step` of `class` is drawn at all: it starts
    /// to fade in at `.0` and is gone at `.1`.
    pub fn span(&self, class: &str, step: Step) -> Option<(f32, f32)> {
        let (_, steps) = self.index(class)?;
        let end = |m: f32| m * (1.0 + self.fade_share);
        match step {
            Step::Whole => Some((0.0, end(*steps.last()?))),
            Step::At(n) => {
                let n = usize::from(n);
                let from = if n == 0 { 0.0 } else { *steps.get(n - 1)? };
                Some((from, end(*steps.get(n)?)))
            }
        }
    }

    /// The components for a mesh entity of `class`; `None` for a class or a
    /// step the table does not have.
    pub fn tag(&self, class: &str, step: Step) -> Option<Tag> {
        let (i, _) = self.index(class)?;
        let (from, gone) = self.span(class, step)?;
        let share = 1.0 + self.fade_share;
        let range = VisibilityRange {
            start_margin: from..from * share,
            end_margin: gone / share..gone,
            use_aabb: false,
        };
        Some((ViewClass { class: i, step }, range))
    }

    /// Per class its distances, how many tagged meshes exist and how many
    /// the cameras draw this frame, in all and per detail step (`whole`
    /// counts the full objects that stand in for every step).
    pub fn tally(&self, world: &mut World) -> Value {
        // per class: [meshes, drawn] in all, of whole objects, per step
        let mut all = vec![[0u32; 2]; self.classes.len()];
        let mut whole = all.clone();
        let mut steps: Vec<Vec<[u32; 2]>> = self.classes.values().map(|s| vec![[0; 2]; s.len()]).collect();
        let mut q = world.query_filtered::<(&ViewClass, &ViewVisibility), With<Mesh3d>>();
        for (c, seen) in q.iter(world) {
            let i = usize::from(c.class);
            let Some(row) = all.get_mut(i) else { continue };
            let slot = match c.step {
                Step::Whole => Some(&mut whole[i]),
                Step::At(n) => steps[i].get_mut(usize::from(n)),
            };
            for n in std::iter::once(row).chain(slot) {
                n[0] += 1;
                n[1] += u32::from(seen.get());
            }
        }
        let classes: serde_json::Map<String, Value> = self
            .classes
            .iter()
            .enumerate()
            .map(|(i, (name, m))| {
                let per: Vec<Value> = steps[i].iter().map(|n| json!({"meshes": n[0], "drawn": n[1]})).collect();
                (
                    name.clone(),
                    json!({
                        "steps_m": m,
                        "meshes": all[i][0],
                        "drawn": all[i][1],
                        "whole": {"meshes": whole[i][0], "drawn": whole[i][1]},
                        "steps": per,
                    }),
                )
            })
            .collect();
        json!({"fade_share": self.fade_share, "classes": classes})
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> ViewRanges {
        ViewRanges {
            fade_share: 0.25,
            classes: [("cars".to_owned(), vec![800.0, 3000.0]), ("props".to_owned(), vec![200.0])].into(),
        }
    }

    #[test]
    fn a_step_fades_out_over_its_share_and_the_next_takes_over() {
        let t = table();
        let (class, full) = t.tag("cars", Step::At(0)).unwrap();
        assert_eq!(class, ViewClass { class: 0, step: Step::At(0) });
        assert_eq!(full.end_margin, 800.0..1000.0);
        assert_eq!(full.start_margin, 0.0..0.0);
        // the stand-in fades in exactly where the full object fades out
        let (_, simple) = t.tag("cars", Step::At(1)).unwrap();
        assert_eq!(simple.start_margin, full.end_margin);
        assert_eq!(simple.end_margin, 3000.0..3750.0);
        assert_eq!(t.span("cars", Step::At(1)), Some((800.0, 3750.0)));
    }

    #[test]
    fn without_a_stand_in_the_whole_object_stays_to_the_last_distance() {
        let t = table();
        assert_eq!(t.tag("cars", Step::Whole).unwrap().1.end_margin, 3000.0..3750.0);
        assert_eq!(t.tag("props", Step::Whole).unwrap().1.end_margin, 200.0..250.0);
        assert!(t.tag("props", Step::At(1)).is_none());
        assert!(t.tag("ufos", Step::At(0)).is_none());
    }

    #[test]
    fn faulty_tables_are_refused() {
        assert!(table().check().is_ok());
        let mut t = table();
        // a step shorter than the fade into it
        t.classes.insert("x".to_owned(), vec![100.0, 110.0]);
        assert!(t.check().unwrap_err().contains("x"));
        t.classes.insert("x".to_owned(), vec![]);
        assert!(t.check().is_err());
        t.classes.remove("x");
        t.fade_share = 2.0;
        assert!(t.check().is_err());
    }

    #[test]
    fn the_tally_counts_meshes_per_class_and_what_is_drawn() {
        let t = table();
        let mut world = World::new();
        let (class, range) = t.tag("cars", Step::At(0)).unwrap();
        world.spawn((class, range.clone(), Mesh3d::default(), ViewVisibility::VISIBLE));
        world.spawn((class, range.clone(), Mesh3d::default(), ViewVisibility::HIDDEN));
        let (whole, range) = t.tag("cars", Step::Whole).unwrap();
        world.spawn((whole, range.clone(), Mesh3d::default(), ViewVisibility::VISIBLE));
        // an entity without a mesh is not counted
        world.spawn((whole, range, ViewVisibility::VISIBLE));
        let v = t.tally(&mut world);
        let cars = &v["classes"]["cars"];
        assert_eq!((cars["meshes"].as_u64(), cars["drawn"].as_u64()), (Some(3), Some(2)));
        assert_eq!(cars["steps"][0], json!({"meshes": 2, "drawn": 1}));
        assert_eq!(cars["whole"], json!({"meshes": 1, "drawn": 1}));
        assert_eq!(v["classes"]["props"]["meshes"], 0);
        assert_eq!(cars["steps_m"], json!([800.0, 3000.0]));
    }
}
