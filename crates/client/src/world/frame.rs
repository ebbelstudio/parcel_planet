//! Placement of face coordinates in the 3D scene.
//!
//! The simulation stores every position as a cube face plus whole metres on
//! that face (design: planet of six curved grid faces). The city view shows
//! one face around one city flat: scene X is face x, scene -Z is face y,
//! scene Y is height, all in metres, origin at the city centre. The globe view
//! later replaces this mapping with the curved one; everything else keeps
//! talking in face coordinates.

use super::terrain::HeightGrid;
use bevy::prelude::*;

#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorldFrame {
    pub face: u8,
    pub cx: i64,
    pub cy: i64,
}

impl WorldFrame {
    pub fn to_scene(&self, x: f64, y: f64, height: f32) -> Vec3 {
        Vec3::new((x - self.cx as f64) as f32, height, -((y - self.cy as f64) as f32))
    }

    pub fn to_face(&self, p: Vec3) -> (f64, f64) {
        (f64::from(p.x) + self.cx as f64, -f64::from(p.z) + self.cy as f64)
    }

    /// Scene point of grid sample (i, j) at a given height.
    pub fn grid_point(&self, grid: &HeightGrid, i: usize, j: usize, height: f32) -> Vec3 {
        self.to_scene(
            (grid.x0 + i as i64 * grid.step) as f64,
            (grid.y0 + j as i64 * grid.step) as f64,
            height,
        )
    }

    /// Rotation about +Y that turns a model's front (+Z) to face direction (dx, dy).
    pub fn facing(dx: f32, dy: f32) -> Quat {
        // Face +y is scene -Z.
        Quat::from_rotation_y(f32::atan2(dx, -dy))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn face_and_scene_round_trip() {
        let f = WorldFrame { face: 2, cx: 25_000, cy: 0 };
        let p = f.to_scene(25_010.0, 30.0, 2.0);
        assert_eq!(p, Vec3::new(10.0, 2.0, -30.0));
        assert_eq!(f.to_face(p), (25_010.0, 30.0));
    }

    #[test]
    fn facing_turns_front_towards_direction() {
        let front = Vec3::Z;
        let east = WorldFrame::facing(1.0, 0.0) * front;
        assert!((east - Vec3::X).length() < 1e-5);
        let north = WorldFrame::facing(0.0, 1.0) * front;
        assert!((north - Vec3::NEG_Z).length() < 1e-5);
    }
}
