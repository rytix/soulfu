// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Invert the real rendered projection, not an approximate camera orbit.

#[derive(Clone, Copy)]
pub(super) struct Projection {
    inverse: [[f64; 4]; 4],
    room: u16,
    view: Option<usize>,
    size: [f32; 2],
}

fn invert(matrix: [f32; 16]) -> Option<[[f64; 4]; 4]> {
    let mut work = [[0.0f64; 8]; 4];
    for row in 0..4 {
        for column in 0..4 {
            work[row][column] = f64::from(matrix[column * 4 + row]);
        }
        work[row][4 + row] = 1.0;
    }
    if !work.iter().flatten().all(|value| value.is_finite()) {
        return None;
    }
    for column in 0..4 {
        let pivot = (column..4).max_by(|a, b| work[*a][column].abs().total_cmp(&work[*b][column].abs()))?;
        if work[pivot][column].abs() < 1.0e-10 {
            return None;
        }
        work.swap(column, pivot);
        let divisor = work[column][column];
        for value in &mut work[column] {
            *value /= divisor;
        }
        let normalized = work[column];
        for (row, values) in work.iter_mut().enumerate() {
            if row != column {
                let amount = values[column];
                for (value, normal) in values.iter_mut().zip(normalized) {
                    *value -= amount * normal;
                }
            }
        }
    }
    Some(std::array::from_fn(|row| std::array::from_fn(|column| work[row][column + 4])))
}

impl Projection {
    pub(super) fn new(matrix: [f32; 16], room: u16, view: Option<usize>, size: [f32; 2]) -> Option<Self> {
        if size.iter().any(|side| !side.is_finite() || *side <= 0.0) {
            return None;
        }
        Some(Self { inverse: invert(matrix)?, room, view, size })
    }

    pub(super) fn matches(&self, room: u16, view: Option<usize>, size: [f32; 2]) -> bool {
        self.room == room && self.view == view && self.size == size
    }

    pub(super) fn ray(&self, [x, y]: [f32; 2]) -> Option<Ray> {
        if !x.is_finite() || !y.is_finite() || x < 0.0 || y < 0.0 || x >= self.size[0] || y >= self.size[1] {
            return None;
        }
        let clip = [2.0 * x / self.size[0] - 1.0, 1.0 - 2.0 * y / self.size[1]];
        let unproject = |z: f64| -> Option<[f32; 3]> {
            let v = [f64::from(clip[0]), f64::from(clip[1]), z, 1.0];
            let p: [f64; 4] = std::array::from_fn(|i| self.inverse[i].iter().zip(v).map(|(a, b)| a * b).sum());
            if p[3].abs() < 1.0e-10 || !p.iter().all(|v| v.is_finite()) {
                return None;
            }
            Some(std::array::from_fn(|i| (p[i] / p[3]) as f32))
        };
        let from = unproject(-1.0)?;
        let to = unproject(1.0)?;
        Some(Ray { from, to })
    }
}

pub(super) struct Ray {
    from: [f32; 3],
    to: [f32; 3],
}

impl Ray {
    pub(super) fn first_floor(&self, height: impl Fn(f32, f32) -> Option<f32>) -> Option<[f32; 2]> {
        let dir: [f32; 3] = std::array::from_fn(|i| self.to[i] - self.from[i]);
        let length = dir[0].hypot(dir[1]).hypot(dir[2]);
        if !length.is_finite() || !(0.01..=1000.0).contains(&length) {
            return None;
        }
        // Sample at half a native heightmap cell. Stop at the nearest solid
        // surface, never at a floor hidden behind a cliff/wall.
        let steps = (length * 8.0).ceil() as usize;
        let point = |t: f32| -> [f32; 3] { std::array::from_fn(|i| self.from[i] + dir[i] * t) };
        let difference = |p: [f32; 3]| height(p[0], p[1]).map(|z| p[2] - z);
        let mut previous = difference(self.from);
        for step in 1..=steps {
            let t = step as f32 / steps as f32;
            let next = difference(point(t));
            if next.is_some_and(|value| value <= 0.0) {
                if !previous.is_some_and(|value| value >= 0.0) {
                    // Ray entered a solid cell from outside terrain already below
                    // its surface. Don't claim a walkable floor behind that edge.
                    return None;
                }
                let (mut lo, mut hi) = ((step - 1) as f32 / steps as f32, t);
                for _ in 0..9 {
                    let middle = (lo + hi) * 0.5;
                    if difference(point(middle)).is_some_and(|value| value <= 0.0) {
                        hi = middle;
                    } else {
                        lo = middle;
                    }
                }
                let p = point(hi);
                // A step discontinuity is a wall face rather than a floor.
                return difference(p).filter(|gap| gap.abs() < 0.5).map(|_| [p[0], p[1]]);
            }
            previous = next;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_ray_inverse_preserves_native_clip_y_and_rejects_stale_views() {
        let matrix = [1.,0.,0.,0., 0.,1.,0.,0., 0.,0.,-1.,0., 0.,0.,0.,1.];
        let projection = Projection::new(matrix, 7, Some(0), [200., 300.]).unwrap();
        let ray = projection.ray([150., 75.]).unwrap();
        let point = ray.first_floor(|_, _| Some(0.)).unwrap();
        assert!((point[0] - 0.5).abs() < 0.001 && (point[1] - 0.5).abs() < 0.001);
        assert!(!projection.matches(8, Some(0), [200., 300.]));
        assert!(!projection.matches(7, None, [200., 300.]));
        assert!(!projection.matches(7, Some(0), [400., 300.]));
        assert!(projection.ray([200., 75.]).is_none());
        assert!(Projection::new([0.; 16], 7, None, [400., 300.]).is_none());
    }

    #[test]
    fn cursor_ray_prefers_raised_floor_and_rejects_a_wall() {
        let ray = Ray { from: [0.0, 0.0, 12.0], to: [12.0, 0.0, -12.0] };
        let flat = ray.first_floor(|_, _| Some(0.0)).unwrap();
        assert!((flat[0] - 6.0).abs() < 0.01);
        let raised = ray.first_floor(|_, _| Some(4.0)).unwrap();
        assert!((raised[0] - 4.0).abs() < 0.01);
        assert!(ray.first_floor(|x, _| Some(if x < 3.0 { 0.0 } else { 10.0 })).is_none());
        assert!(ray.first_floor(|_, _| None).is_none());
    }
}
