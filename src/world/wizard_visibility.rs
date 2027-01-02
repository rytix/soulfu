// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.

//! View-only collision avoidance in the twelve tall Wizard Tower rooms.
//! A cache of the native, rotated opaque triangles includes walls, balconies and upper floors.
//! The actual architecture, player collision, desired orbit and saved camera are untouched.

use std::collections::{HashMap, HashSet};

type Point = [f32; 3];
pub(crate) type TriangleKey = [u16; 3];
type WeldPoint = [i32; 3];

pub(crate) fn triangle_key(mut ids: TriangleKey) -> TriangleKey {
    ids.sort_unstable();
    ids
}

fn weld(p: Point) -> WeldPoint {
    p.map(|c| (c * 64.0).round() as i32)
}

fn representative(parents: &mut [usize], mut i: usize) -> usize {
    while parents[i] != i {
        parents[i] = parents[parents[i]];
        i = parents[i];
    }
    i
}
fn sub(a: Point, b: Point) -> Point {
    std::array::from_fn(|i| a[i] - b[i])
}
fn add(a: Point, b: Point) -> Point {
    std::array::from_fn(|i| a[i] + b[i])
}
fn mul(a: Point, s: f32) -> Point {
    a.map(|x| x * s)
}
fn dot(a: Point, b: Point) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: Point, b: Point) -> Point {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn length(a: Point) -> f32 {
    dot(a, a).sqrt()
}
fn unit(a: Point) -> Point {
    mul(a, 1.0 / length(a).max(0.0001))
}

#[derive(Clone, Copy)]
struct Bounds {
    low: Point,
    high: Point,
}
impl Bounds {
    fn empty() -> Self {
        Self { low: [f32::INFINITY; 3], high: [f32::NEG_INFINITY; 3] }
    }
    fn include(&mut self, p: Point) {
        for i in 0..3 {
            self.low[i] = self.low[i].min(p[i]);
            self.high[i] = self.high[i].max(p[i]);
        }
    }
    fn union(&mut self, b: Self) {
        self.include(b.low);
        self.include(b.high);
    }
    fn overlaps(self, other: Self, gap: f32) -> bool {
        (0..3).all(|i| self.low[i] <= other.high[i] + gap && other.low[i] <= self.high[i] + gap)
    }
    fn hit(self, from: Point, delta: Point, limit: f32) -> bool {
        let (mut near, mut far) = (0.0f32, limit);
        for i in 0..3 {
            if delta[i].abs() < 1e-6 {
                if from[i] < self.low[i] || from[i] > self.high[i] {
                    return false;
                }
            } else {
                let t0 = (self.low[i] - from[i]) / delta[i];
                let t1 = (self.high[i] - from[i]) / delta[i];
                near = near.max(t0.min(t1));
                far = far.min(t0.max(t1));
                if near > far {
                    return false;
                }
            }
        }
        true
    }
}

#[derive(Clone, Copy)]
struct Triangle {
    p: [Point; 3],
    bounds: Bounds,
    normal: Point,
    key: Option<TriangleKey>,
    panel: Option<usize>,
}
impl Triangle {
    fn new(p: [Point; 3]) -> Option<Self> {
        if p.iter().flatten().any(|v| !v.is_finite()) || length(cross(sub(p[1], p[0]), sub(p[2], p[0]))) < 0.001 {
            return None;
        }
        let mut bounds = Bounds::empty();
        for v in p {
            bounds.include(v);
        }
        Some(Self { p, bounds, normal: unit(cross(sub(p[1], p[0]), sub(p[2], p[0]))), key: None, panel: None })
    }
    fn intersection(self, from: Point, delta: Point) -> Option<f32> {
        self.intersection_min(from, delta, 0.015)
    }

    fn intersection_min(self, from: Point, delta: Point, min_t: f32) -> Option<f32> {
        let e1 = sub(self.p[1], self.p[0]);
        let e2 = sub(self.p[2], self.p[0]);
        let h = cross(delta, e2);
        let determinant = dot(e1, h);
        if determinant.abs() < 1e-5 {
            return None;
        }
        let inv = 1.0 / determinant;
        let offset = sub(from, self.p[0]);
        let u = dot(offset, h) * inv;
        if !(-0.0001..=1.0001).contains(&u) {
            return None;
        }
        let q = cross(offset, e1);
        let v = dot(delta, q) * inv;
        if v < -0.0001 || u + v > 1.0001 {
            return None;
        }
        let t = dot(e2, q) * inv;
        // Ignore contact immediately at the character, but not a nearby wall.
        (t > min_t && t < 1.0).then_some(t)
    }
}

struct Node {
    bounds: Bounds,
    start: usize,
    end: usize,
    children: Option<[usize; 2]>,
}

#[derive(Clone, Copy)]
struct LastView {
    desired: Point,
    rendered: Point,
}

pub(crate) struct TowerVisibility {
    triangles: Vec<Triangle>,
    nodes: Vec<Node>,
    last: [Option<LastView>; 5], // four split cameras and one shared camera
    cutaway: bool,
    panels: Vec<Vec<TriangleKey>>,
    panel_bounds: Vec<Bounds>,
    panel_normals: Vec<Point>,
    hidden: HashSet<TriangleKey>,
    linked_components: Vec<Vec<TriangleKey>>,
    linked_keys: HashSet<TriangleKey>,
    linked_hidden: HashSet<TriangleKey>,
}

impl TowerVisibility {
    /// Ordinary solid geometry for camera-only obstruction, with no cutaway tags.
    pub(crate) fn new(triangles: impl IntoIterator<Item = [Point; 3]>) -> Self {
        let mut this = Self {
            triangles: triangles.into_iter().filter_map(Triangle::new).collect(),
            nodes: vec![],
            last: [None; 5],
            cutaway: false,
            panels: vec![],
            panel_bounds: vec![],
            panel_normals: vec![],
            hidden: HashSet::new(),
            linked_components: vec![],
            linked_keys: HashSet::new(),
            linked_hidden: HashSet::new(),
        };
        if !this.triangles.is_empty() {
            this.build(0, this.triangles.len());
        }
        this
    }
    /// Weld adjacent, coplanar opaque wall triangles into individual panels.
    /// No collision or simulation data is changed.
    pub(crate) fn new_cutaway(triangles: impl IntoIterator<Item = (TriangleKey, [Point; 3])>) -> Self {
        let mut this = Self {
            triangles: triangles.into_iter().filter_map(|(key, p)| {
                let mut t = Triangle::new(p)?;
                t.key = Some(triangle_key(key));
                Some(t)
            }).collect(),
            nodes: vec![],
            last: [None; 5],
            cutaway: true,
            panels: vec![],
            panel_bounds: vec![],
            panel_normals: vec![],
            hidden: HashSet::new(),
            linked_components: vec![],
            linked_keys: HashSet::new(),
            linked_hidden: HashSet::new(),
        };
        let mut parents: Vec<_> = (0..this.triangles.len()).collect();
        let normals: Vec<_> = this.triangles.iter().map(|t| t.normal).collect();
        let mut edges: HashMap<[WeldPoint; 2], Vec<usize>> = HashMap::new();
        for (i, t) in this.triangles.iter().enumerate() {
            for edge in [[0, 1], [1, 2], [2, 0]] {
                let mut endpoints = edge.map(|v| weld(t.p[v]));
                endpoints.sort_unstable();
                let others = edges.entry(endpoints).or_default();
                for &j in others.iter() {
                    let vertical = normals[i][2].abs() < 0.45 && normals[j][2].abs() < 0.45;
                    let near_plane = dot(normals[i], sub(t.p[0], this.triangles[j].p[0])).abs() <= 0.20;
                    // Weld lightly faceted walls, not only one perfectly flat face. Guard
                    // the root normal to avoid chaining around an entire rounded room.
                    if (vertical && dot(normals[i], normals[j]).abs() >= 0.90)
                        || (near_plane && dot(normals[i], normals[j]).abs() >= 0.985)
                    {
                        let a = representative(&mut parents, i);
                        let b = representative(&mut parents, j);
                        if a != b && dot(normals[a], normals[b]).abs() >= 0.90 {
                            parents[a] = b;
                        }
                    }
                }
                others.push(i);
            }
        }
        let mut groups = HashMap::new();
        for (i, t) in this.triangles.iter_mut().enumerate() {
            let parent = representative(&mut parents, i);
            let group = *groups.entry(parent).or_insert_with(|| {
                this.panels.push(vec![]);
                this.panel_bounds.push(Bounds::empty());
                this.panel_normals.push(normals[parent]);
                this.panels.len() - 1
            });
            t.panel = Some(group);
            this.panel_bounds[group].union(t.bounds);
            if let Some(key) = t.key {
                this.panels[group].push(key);
            }
        }
        if !this.triangles.is_empty() {
            this.build(0, this.triangles.len());
        }
        this
    }

    /// Authored visual assemblies, not a geometry or collision union. A blocked
    /// arch/wall segment carries its cap, trim and backing in the same view.
    pub(crate) fn link_components(&mut self, mut components: Vec<Vec<TriangleKey>>) {
        for component in &mut components {
            for key in component.iter_mut() {
                *key = triangle_key(*key);
            }
            component.sort_unstable();
            component.dedup();
        }
        self.linked_keys = components.iter().flatten().copied().collect();
        self.linked_components = components;
    }

    pub(crate) fn hidden_component_triangle(&self, ids: TriangleKey) -> bool {
        self.linked_hidden.contains(&triangle_key(ids))
    }

    /// Geometry deliberately made cutaway-capable must not become solid camera blockers.
    pub(crate) fn is_linked_triangle(&self, ids: TriangleKey) -> bool {
        self.linked_keys.contains(&triangle_key(ids))
    }

    pub(crate) fn clear_cutaway(&mut self) {
        self.hidden.clear();
        self.linked_hidden.clear();
    }

    pub(crate) fn hidden(&self) -> &HashSet<TriangleKey> {
        &self.hidden
    }

    pub(crate) fn uses_cutaway(&self) -> bool {
        self.cutaway
    }

    fn trace_panels(
        &self,
        node: usize,
        from: Point,
        delta: Point,
        groups: &mut HashSet<usize>,
        linked_hits: &mut HashSet<TriangleKey>,
    ) {
        let n = &self.nodes[node];
        if !n.bounds.hit(from, delta, 1.0) {
            return;
        }
        if let Some(children) = n.children {
            self.trace_panels(children[0], from, delta, groups, linked_hits);
            self.trace_panels(children[1], from, delta, groups, linked_hits);
        } else {
            for triangle in &self.triangles[n.start..n.end] {
                if let Some(panel) = triangle.panel {
                    // Floors below a character must remain visible. A roof, overhang or
                    // elevated cap may be cut when the ray actually reaches it from below.
                    if triangle.bounds.hit(from, delta, 1.0)
                        && triangle.intersection(from, delta).is_some_and(|t| {
                            triangle.normal[2].abs() < 0.45 || delta[2] * t > 0.5
                        })
                    {
                        groups.insert(panel);
                        if let Some(key) = triangle.key.filter(|key| self.linked_keys.contains(key)) {
                            linked_hits.insert(key);
                        }
                    }
                }
            }
        }
    }

    /// Include nearby parallel relief/trim on the same wall shell. Query the
    /// BVH around the actually blocked panel, and do not recursively flood an
    /// entire room or merge an upper floor with its supporting walls.
    fn trace_shell(&self, node: usize, bounds: Bounds, normal: Point, groups: &mut HashSet<usize>) {
        let n = &self.nodes[node];
        const SHELL_GAP: f32 = 0.75;
        if !n.bounds.overlaps(bounds, SHELL_GAP) { return; }
        if let Some(children) = n.children {
            for child in children { self.trace_shell(child, bounds, normal, groups); }
        } else {
            for triangle in &self.triangles[n.start..n.end] {
                if let Some(panel) = triangle.panel {
                    if triangle.normal[2].abs() < 0.45
                        && dot(triangle.normal, normal).abs() >= 0.80
                        && triangle.bounds.overlaps(bounds, SHELL_GAP) {
                        groups.insert(panel);
                    }
                }
            }
        }
    }

    /// Keep the requested orbit exactly. Each view replaces the draw-only mask.
    pub(crate) fn resolve_cutaway(&mut self, desired: Point, focus: &[Point]) -> Point {
        self.clear_cutaway();
        if self.nodes.is_empty() {
            return desired;
        }
        let mut groups = HashSet::new();
        let mut linked_hits = HashSet::new();
        for &from in focus {
            let toward = sub(desired, from);
            let lateral = unit([toward[1], -toward[0], 0.0]);
            // Resolve a player-sized corridor rather than an isolated pencil-ray.
            // Extend the ray one foot to mask walls touching the near plane.
            let end = add(desired, mul(unit(toward), 1.0));
            for (dx, dz) in [(0.0, 0.0), (-1.5, 0.0), (1.5, 0.0), (0.0, -0.25), (0.0, 0.75)] {
                let start = add(add(from, mul(lateral, dx)), [0.0, 0.0, dz]);
                self.trace_panels(0, start, sub(end, start), &mut groups, &mut linked_hits);
            }
        }
        let hit_panels: Vec<_> = groups.iter().copied().collect();
        for panel in hit_panels {
            let normal = self.panel_normals[panel];
            if normal[2].abs() < 0.45 {
                self.trace_shell(0, self.panel_bounds[panel], normal, &mut groups);
            }
        }
        for panel in groups {
            // Generic coplanar welding and its bounding-box shell query
            // can span a complete long wall. It remains useful for ordinary
            // triangles, but must not partially cut an authored assembly.
            self.hidden.extend(
                self.panels[panel].iter().filter(|key| !self.linked_keys.contains(*key)).copied(),
            );
        }
        // Only a directly intersected triangle may activate an authored
        // assembly. A far panel sharing a weld, or nearby relief selected
        // merely by the expanded panel bounds, cannot hide another building.
        // Each linked assembly is now strictly all-or-none for this view.
        for component in &self.linked_components {
            if component.iter().any(|key| linked_hits.contains(key)) {
                self.linked_hidden.extend(component.iter().copied());
            }
        }
        self.hidden.extend(self.linked_hidden.iter().copied());
        desired
    }

    fn build(&mut self, start: usize, end: usize) -> usize {
        let mut bounds = Bounds::empty();
        for t in &self.triangles[start..end] {
            bounds.union(t.bounds);
        }
        let id = self.nodes.len();
        self.nodes.push(Node { bounds, start, end, children: None });
        if end - start > 12 {
            let extent = sub(bounds.high, bounds.low);
            let axis = (0..3).max_by(|&a, &b| extent[a].total_cmp(&extent[b])).unwrap_or(0);
            self.triangles[start..end].sort_unstable_by(|a, b| {
                (a.bounds.low[axis] + a.bounds.high[axis]).total_cmp(&(b.bounds.low[axis] + b.bounds.high[axis]))
            });
            let mid = (start + end) / 2;
            let left = self.build(start, mid);
            let right = self.build(mid, end);
            self.nodes[id].children = Some([left, right]);
        }
        id
    }

    fn hit_fraction(&self, from: Point, to: Point) -> Option<f32> {
        self.hit_fraction_min(from, to, 0.015)
    }
    fn hit_fraction_min(&self, from: Point, to: Point, min_t: f32) -> Option<f32> {
        if self.nodes.is_empty() {
            return None;
        }
        let delta = sub(to, from);
        let mut hit = 1.0f32;
        self.trace(0, from, delta, &mut hit, min_t);
        (hit < 1.0).then_some(hit)
    }
    fn trace(&self, node: usize, from: Point, delta: Point, hit: &mut f32, min_t: f32) {
        let n = &self.nodes[node];
        if !n.bounds.hit(from, delta, *hit) {
            return;
        }
        if let Some(children) = n.children {
            self.trace(children[0], from, delta, hit, min_t);
            self.trace(children[1], from, delta, hit, min_t);
        } else {
            for triangle in &self.triangles[n.start..n.end] {
                if !triangle.key.is_some_and(|key| self.hidden.contains(&key)) && triangle.bounds.hit(from, delta, *hit) {
                    if let Some(t) = triangle.intersection_min(from, delta, min_t) {
                        *hit = (*hit).min(t);
                    }
                }
            }
        }
    }

    fn visible(&self, target: Point, camera: Point) -> bool {
        self.hit_fraction(target, camera).is_none()
    }

    fn visible_count(&self, focus: &[Point], camera: Point) -> usize {
        focus.iter().filter(|&&p| self.visible(p, camera)).count()
    }

    /// City buildings shorten only the rendered camera boom, never its stored
    /// angle or zoom. A small corridor accounts for the near-frustum plane.
    /// Each viewport has its own return history; shorten immediately, extend smoothly.
    pub(crate) fn resolve_city_orbit(&mut self, target: Point, desired: Point, focus: &[Point], view: usize) -> Point {
        if self.nodes.is_empty() || focus.is_empty() {
            return desired;
        }
        // A shared/smoothed target can temporarily lie inside a house between
        // actual heroes. Use the closest actual focus only in that degenerate case.
        let anchor = if focus.iter().any(|&p| self.hit_fraction_min(p, target, 0.0005).is_none()) {
            target
        } else {
            *focus.iter().min_by(|a, b| length(sub(**a, target)).total_cmp(&length(sub(**b, target)))).unwrap()
        };
        let delta = sub(desired, anchor);
        let distance = length(delta);
        if distance < 0.01 {
            return desired;
        }
        let requested = unit(delta);
        let mut direction = requested;
        let mut clear = self.city_clear_distance(anchor, direction, distance);
        let minimum = distance.min(4.0);
        // Do not jam the rendered eye into the hero. In the uncommon case of
        // a facade immediately beside a player, use the first safe modestly
        // raised orbit. These are view-only alternatives, never input changes.
        if clear < minimum {
            let pitch = requested[2].atan2(requested[0].hypot(requested[1]));
            let yaw = requested[0].atan2(requested[1]);
            for (dy, dp) in [(0f32, 15f32), (0., 30.), (0., 50.), (-25., 30.),
                (25., 30.), (-60., 40.), (60., 40.), (180., 35.), (0., 80.)]
            {
                let y = yaw + dy.to_radians();
                let p = (pitch + dp.to_radians()).min(88f32.to_radians());
                let trial = [y.sin() * p.cos(), y.cos() * p.cos(), p.sin()];
                let stop = self.city_clear_distance(anchor, trial, distance);
                if stop >= minimum {
                    direction = trial;
                    clear = stop;
                    break;
                }
            }
            if clear < minimum {
                // A fully enclosed target may have no feasible orbit. Do not
                // force the eye inside the character in that situation.
                self.last[view.min(4)] = None;
                return desired;
            }
        }
        let view = view.min(4);
        let mut rendered_distance = clear;
        if let Some(old) = self.last[view] {
            let old_length = length(old.rendered);
            // The regular zoom already has inertia. Add an ease only after
            // correction, and only if the requested direction still agrees.
            if old_length + 0.02 < length(old.desired)
                && old_length < clear
                && dot(unit(old.desired), requested) > 0.94
                && dot(direction, requested) > 0.999
            {
                rendered_distance = (old_length + (clear - old_length) * 0.24).max(minimum).min(clear);
            }
        }
        let result = add(anchor, mul(direction, rendered_distance));
        self.last[view] = Some(LastView { desired: delta, rendered: sub(result, anchor) });
        if (rendered_distance - distance).abs() < 0.001 && dot(direction, requested) > 0.99999 {
            desired
        } else {
            result
        }
    }

    fn city_clear_distance(&self, anchor: Point, direction: Point, distance: f32) -> f32 {
        let lateral = unit([direction[1], -direction[0], 0.0]);
        let up = unit(cross(lateral, direction));
        let ray_distance = distance + 0.85;
        let mut clear = distance;
        for offset in [[0., 0., 0.], mul(lateral, 0.65), mul(lateral, -0.65), mul(up, 0.65), mul(up, -0.65)] {
            let from = add(anchor, offset);
            let end = add(from, mul(direction, ray_distance));
            if let Some(t) = self.hit_fraction_min(from, end, 0.0005) {
                clear = clear.min((t * ray_distance - 1.15).max(0.05));
            }
        }
        clear
    }

    #[cfg(test)]
    pub(crate) fn test_triangle_count(&self) -> usize {
        self.triangles.len()
    }

    /// Select a clear render location. Keep the ordinary camera if it works; try modest pitch
    /// changes at the requested distance before shortening, and small yaw offsets as a last resort.
    /// The stored desired orbit/zoom is left intact. Return smoothly when an occluder is gone;
    /// never interpolate through a wall.
    pub(crate) fn resolve(&mut self, target: Point, desired: Point, focus: &[Point], view: usize) -> Point {
        let delta = sub(desired, target);
        let distance = length(delta);
        if distance < 0.01 || focus.is_empty() {
            return desired;
        }
        let mut best = desired;
        let all = focus.len();
        let mut best_count = self.visible_count(focus, desired);
        if self.visible(target, desired) && best_count == all {
            return self.stabilize(target, desired, best, focus, view);
        }
        let mut best_score = f32::NEG_INFINITY;
        let horizontal = (delta[0] * delta[0] + delta[1] * delta[1]).sqrt();
        let pitch = delta[2].atan2(horizontal);
        let yaw = delta[0].atan2(delta[1]);
        for (d_yaw, d_pitch) in
            [(0.0f32, 0.0f32), (0., 10.), (0., 20.), (0., 30.), (-12., 10.), (12., 10.), (-24., 20.), (24., 20.)]
        {
            let p = (pitch + d_pitch.to_radians()).min(78.0f32.to_radians());
            let y = yaw + d_yaw.to_radians();
            let direction = [y.sin() * p.cos(), y.cos() * p.cos(), p.sin()];
            let end = add(target, mul(direction, distance));
            let stop = self.hit_fraction(target, end).map_or(distance, |t| (t * distance - 1.4).max(0.8));
            for length in [stop, stop * 0.85, stop * 0.70] {
                if length < 0.5 {
                    continue;
                }
                let candidate = add(target, mul(direction, length));
                if !self.visible(target, candidate) {
                    continue;
                }
                let count = self.visible_count(focus, candidate);
                // Visibility dominates. Then keep the original distance and angle as closely as possible.
                let minimum = (distance * 0.35).clamp(6., 12.);
                let cramped = (minimum - length).max(0.);
                let score = count as f32 * 1000. + length * 4. - d_pitch * 0.45 - d_yaw.abs() * 0.8 - cramped * 60.;
                if score > best_score {
                    best_score = score;
                    best = candidate;
                    best_count = count;
                }
                if count == all && length >= distance - 0.01 && d_yaw == 0.0 {
                    break;
                }
            }
        }
        if !best_score.is_finite() {
            // Degenerate case: target is too close to geometry. Avoid changing the simulation.
            return desired;
        }
        let stable = self.stabilize(target, desired, best, focus, view);
        if self.visible_count(focus, stable) < best_count {
            best
        } else {
            stable
        }
    }

    fn stabilize(&mut self, target: Point, desired: Point, best: Point, focus: &[Point], view: usize) -> Point {
        let view = view.min(4);
        let requested = sub(desired, target);
        let corrected = sub(best, target);
        let mut rendered = best;
        if let Some(old) = self.last[view] {
            // Preserve responsiveness for deliberate camera turns. A safe interpolation suppresses
            // zoom/pitch oscillation during movement along the edge of a balcony.
            if dot(unit(old.desired), unit(requested)) > 0.94 {
                let blended = add(target, add(mul(old.rendered, 0.72), mul(corrected, 0.28)));
                if self.visible(target, blended)
                    && self.visible_count(focus, blended) >= self.visible_count(focus, best)
                {
                    rendered = blended;
                }
            }
        }
        self.last[view] = Some(LastView { desired: requested, rendered: sub(rendered, target) });
        rendered
    }

    #[cfg(test)]
    pub(crate) fn test_linked_component_sizes(&self) -> Vec<usize> {
        self.linked_components.iter().map(Vec::len).collect()
    }

    #[cfg(test)]
    pub(crate) fn test_reset_history(&mut self) {
        self.last = [None; 5];
        self.clear_cutaway();
    }

    #[cfg(test)]
    pub(crate) fn test_visible(&self, a: Point, b: Point) -> bool {
        self.visible(a, b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn city_orbit_stops_before_wall_and_keeps_camera_outside_hero() {
        let wall = [[[-10., 7., -2.], [10., 7., -2.], [10., 7., 12.]],
                    [[-10., 7., -2.], [10., 7., 12.], [-10., 7., 12.]]];
        let mut cache = TowerVisibility::new(wall);
        let target = [0.,0.,4.];
        let desired = [0.,25.,12.];
        let first = cache.resolve_city_orbit(target,desired,&[target],4);
        assert!(length(sub(first,target)) >= 4. && first[1] < 7.);
        assert!(cache.visible(target,first));
        assert!(length(cross(sub(first,target),sub(desired,target))) < 0.01);
        let free = [0.,-25.,12.];
        assert_eq!(cache.resolve_city_orbit(target,free,&[target],0),free);
        assert_eq!(cache.resolve_city_orbit(target,free,&[target],4),free);
        let near = [0.,6.6,4.];
        let desired = [0.,24.,10.];
        let corrected = cache.resolve_city_orbit(near,desired,&[near],4);
        assert!(length(sub(corrected,near)) >= 4.);
        assert!(cache.visible(near,corrected));
    }

    #[test]
    fn wall_is_avoided_without_moving_the_requested_orbit() {
        let wall = [[[0., 6., -5.], [12., 6., -5.], [12., 6., 10.]], [[0., 6., -5.], [12., 6., 10.], [0., 6., 10.]]];
        let mut cache = TowerVisibility::new(wall);
        let target = [5., 0., 4.];
        let desired = [5., 20., 11.];
        assert!(!cache.visible(target, desired));
        let corrected = cache.resolve(target, desired, &[target, [6., 0., 2.]], 4);
        assert!(cache.visible(target, corrected));
        assert!(cache.visible([6., 0., 2.], corrected));
        assert_ne!(corrected, desired);
        assert!(length(sub(corrected, target)) <= length(sub(desired, target)) + 0.01);
    }

    #[test]
    fn unobstructed_view_is_exact_and_histories_are_independent() {
        let mut cache = TowerVisibility::new([
            [[0., 6., -5.], [12., 6., -5.], [12., 6., 10.]],
            [[0., 6., -5.], [12., 6., 10.], [0., 6., 10.]],
        ]);
        let a = [5., 0., 4.];
        let blocked = [5., 20., 11.];
        let _ = cache.resolve(a, blocked, &[a], 0);
        let b = [-20., 0., 4.];
        let clear = [-20., 20., 11.];
        assert_eq!(cache.resolve(b, clear, &[b], 1), clear);
        assert_eq!(cache.resolve(b, clear, &[b], 4), clear);
    }

    #[test]
    fn cutaway_keeps_orbit_and_hides_only_intervening_panels() {
        let mut cache = TowerVisibility::new_cutaway([
            ([0, 1, 2], [[0., 6., -5.], [12., 6., -5.], [12., 6., 10.]]),
            ([0, 2, 3], [[0., 6., -5.], [12., 6., 10.], [0., 6., 10.]]),
            ([4, 5, 6], [[20., 6., -5.], [32., 6., -5.], [32., 6., 10.]]),
            ([4, 6, 10], [[20., 6., -5.], [32., 6., 10.], [20., 6., 10.]]),
            ([7, 8, 9], [[0., 0., 0.], [12., 0., 0.], [12., 12., 0.]]),
        ]);
        let target = [5., 0., 3.];
        let desired = [5., 20., 9.];
        assert_eq!(cache.resolve_cutaway(desired, &[target]), desired);
        assert!(cache.hidden().contains(&[0, 1, 2]));
        assert!(cache.hidden().contains(&[0, 2, 3]));
        assert!(!cache.hidden().contains(&[4, 5, 6]));
        assert!(!cache.hidden().contains(&[7, 8, 9]));
        let clear = [-20., 20., 9.];
        assert_eq!(cache.resolve_cutaway(clear, &[[-20., 0., 3.]]), clear);
        assert!(cache.hidden().is_empty());
        assert_eq!(cache.resolve_cutaway(desired, &[target]), desired);
        assert_eq!(cache.hidden().len(), 2);
        assert!(cache.test_visible(target, desired));
        let other_target = [25., 0., 3.];
        let other_camera = [25., 20., 9.];
        assert_eq!(cache.resolve_cutaway(other_camera, &[other_target]), other_camera);
        assert!(cache.hidden().contains(&[4, 5, 6]));
        assert!(cache.hidden().contains(&[4, 6, 10]));
        assert!(!cache.hidden().contains(&[0, 1, 2]));
        assert_eq!(cache.resolve_cutaway([15., 20., 9.], &[target, other_target]), [15., 20., 9.]);
        assert!(cache.hidden().contains(&[0, 1, 2]));
        assert!(cache.hidden().contains(&[4, 5, 6]));
        assert!(cache.hidden().contains(&[4, 6, 10]));
        assert!(!cache.hidden().contains(&[7, 8, 9]));
    }

    #[test]
    fn native_triangles_include_upper_floor_and_decorative_wall() {
        let ceiling = [[[0., 0., 7.], [10., 0., 7.], [10., 10., 7.]], [[0., 0., 7.], [10., 10., 7.], [0., 10., 7.]]];
        let mut cache = TowerVisibility::new(ceiling);
        let a = [5., 4., 4.];
        let d = [5., 14., 14.];
        assert!(!cache.visible(a, d));
        let p = cache.resolve(a, d, &[a], 4);
        assert!(cache.visible(a, p));
    }
    #[test]
    fn cutaway_removes_overhead_caps_but_not_ground_or_far_wall() {
        let floor = [0,1,2];
        let roof = [3,4,5];
        let far = [6,7,8];
        let wall = [9,10,11];
        let mut cache = TowerVisibility::new_cutaway([
            (floor, [[-5.,0.,0.],[5.,0.,0.],[0.,12.,0.]]),
            (roof, [[-5.,2.,6.],[5.,2.,6.],[0.,12.,6.]]),
            (far, [[20.,0.,0.],[20.,20.,0.],[20.,0.,12.]]),
            (wall, [[-5.,8.,0.],[5.,8.,0.],[0.,8.,20.]]),
        ]);
        let focus = [[0.,0.,2.], [0.,0.,4.]];
        let camera = [0.,16.,12.];
        assert_eq!(cache.resolve_cutaway(camera, &focus), camera);
        assert!(cache.hidden().contains(&roof));
        assert!(cache.hidden().contains(&wall));
        assert!(!cache.hidden().contains(&floor));
        assert!(!cache.hidden().contains(&far));
        assert!(cache.test_visible(focus[0], camera));
        let clear = [0.,-16.,12.];
        assert_eq!(cache.resolve_cutaway(clear, &focus), clear);
        assert!(cache.hidden().is_empty());
    }

    #[test]
    fn linked_gate_removes_unhit_cap_backing_and_trim_only_for_blocked_view() {
        let gate = [0, 1, 2];
        let cap = [3, 4, 5];
        let backing = [6, 7, 8];
        let far = [9, 10, 11];
        let floor = [12, 13, 14];
        let mut cache = TowerVisibility::new_cutaway([
            (gate, [[-5., 6., 0.], [5., 6., 0.], [0., 6., 10.]]),
            (cap, [[-5., 6., 10.], [5., 6., 10.], [0., 8., 10.]]),
            (backing, [[4., 7., 0.], [5., 7., 0.], [5., 7., 10.]]),
            (far, [[20., 6., 0.], [30., 6., 0.], [25., 6., 10.]]),
            (floor, [[-6., 0., 0.], [6., 0., 0.], [0., 9., 0.]]),
        ]);
        cache.link_components(vec![vec![gate, cap, backing], vec![far]]);
        let desired = [0., 15., 5.];
        assert_eq!(cache.resolve_cutaway(desired, &[[0., 0., 2.]]), desired);
        for key in [gate, cap, backing] {
            assert!(cache.hidden().contains(&key));
            assert!(cache.hidden_component_triangle(key));
        }
        assert!(!cache.hidden().contains(&far));
        assert!(!cache.hidden().contains(&floor));
        let clear = [0., -15., 5.];
        assert_eq!(cache.resolve_cutaway(clear, &[[0., 0., 2.]]), clear);
        assert!(cache.hidden().is_empty());
        assert!(!cache.hidden_component_triangle(backing));
        let other = [25., 15., 5.];
        assert_eq!(cache.resolve_cutaway(other, &[[25., 0., 2.]]), other);
        assert!(cache.hidden().contains(&far));
        assert!(!cache.hidden().contains(&gate));
    }


    #[test]
    fn linked_components_need_direct_triangle_hits_even_when_one_panel_spans_them() {
        let local = [1, 2, 3];
        let bridge = [2, 3, 4];
        let far = [3, 4, 5];
        let local_cap = [6, 7, 8];
        let far_cap = [9, 10, 11];
        let mut cache = TowerVisibility::new_cutaway([
            (local, [[-2., 5., 0.], [2., 5., 0.], [2., 5., 8.]]),
            (bridge, [[2., 5., 0.], [2., 5., 8.], [30., 5., 8.]]),
            (far, [[2., 5., 8.], [30., 5., 8.], [30., 5., 0.]]),
            (local_cap, [[-2., 5., 8.], [2., 5., 8.], [0., 7., 8.]]),
            (far_cap, [[25., 5., 8.], [30., 5., 8.], [28., 7., 8.]]),
        ]);
        cache.link_components(vec![vec![local, local_cap], vec![far, far_cap]]);
        // Prove this is the regression: the geometric coplanar panel really
        // does contain both independently authored wall pieces.
        assert!(cache.panels.iter().any(|p| p.contains(&local) && p.contains(&far)));
        let desired = [0., 15., 5.];
        assert_eq!(cache.resolve_cutaway(desired, &[[0., 0., 2.]]), desired);
        assert!(cache.hidden_component_triangle(local));
        assert!(cache.hidden_component_triangle(local_cap));
        assert!(!cache.hidden().contains(&far));
        assert!(!cache.hidden().contains(&far_cap));
        // The unlinked shared wall continues to use the ordinary cutaway.
        assert!(cache.hidden().contains(&bridge));
        let other = [25., 15., 5.];
        assert_eq!(cache.resolve_cutaway(other, &[[25., 0., 2.]]), other);
        assert!(cache.hidden_component_triangle(far));
        assert!(cache.hidden_component_triangle(far_cap));
        assert!(!cache.hidden().contains(&local));
        assert!(!cache.hidden().contains(&local_cap));
    }
}
