// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! What looks different in the rooms of the Forest.
//!
//! They have many more triangles than other rooms, so only those that can be seen are drawn.  Trees between
//! the camera and what it looks at are left out, the gates that lead nowhere are overgrown, and the edges of
//! stones have lines.
//!
//! `JNGOCCnn.DAT` has the trees of a room, and `JNGEDGnn.DAT` the edges.  Both have the numbers of vertices of
//! the room, so they have to change with it.

use crate::prelude::*;
use crate::world::character::WAY_OUT;
#[path = "forest_r1.rs"]
mod forest_r1;
use forest_r1::ForestArt;

/// The rooms.  The place in this list is the number of their other files.
const ROOMS: [&str; 18] = [
    "ELFTWN0", "JUNGLE00", "JUNGLE01", "JUNGLE02", "JUNGLE03", "JUNGLE04", "JUNGLE05", "JUNGLE06", "JUNGLE07",
    "JUNGLE08", "JUNGLE09", "JUNGLE10", "JUNGLE11", "JUNGLE12", "JUNGBOS0", "JUNGBOS1", "JUNGSHRN", "JUNGCAV0",
];
pub const CITY: usize = 0;
/// These have green water.
const GREEN_WATER: [usize; 8] = [CITY, 3, 4, 5, 6, 9, 12, 16];

/// The city's gates are part of the room, so these walls have no model.
pub const CITY_GATES: [u16; 2] = [13, 55];

/// Bytes for a vertex of a room: its place comes first, and then its normal.
const VERTEX_SIZE: u32 = 26;

// ---- trees

/// A part of a tree, which is a cylinder.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Trunk {
    middle: [f32; 2],
    low: f32,
    high: f32,
    radius: f32,
}

/// Trees that are only close to the line are in the way too, so that players see what's around them.
const TRUNK_MARGIN: f32 = 3.0;
const TRUNK_END_MARGIN: f32 = 0.65;
/// What's next to the camera or to what it looks at isn't in the way.
const VIEW_PART: [f32; 2] = [0.015, 0.975];

impl Trunk {
    /// TRUE if it's between the camera and what it looks at.
    fn is_between(&self, camera: [f32; 3], target: [f32; 3]) -> bool {
        let way: [f32; 3] = std::array::from_fn(|i| target[i] - camera[i]);
        let [mut first, mut last] = VIEW_PART;

        // Seen from above, it's a circle
        let (x, y) = (camera[X] - self.middle[X], camera[Y] - self.middle[Y]);
        let a = way[X] * way[X] + way[Y] * way[Y];
        let b = x * way[X] + y * way[Y];
        let c = x * x + y * y - self.radius * self.radius;
        if a < 0.00001 {
            if c > 0.0 {
                return false;
            }
        } else {
            let square = b * b - a * c;
            if square < 0.0 {
                return false;
            }
            first = first.max((-b - sqrt(square)) / a);
            last = last.min((-b + sqrt(square)) / a);
        }

        if way[Z].abs() < 0.00001 {
            return first <= last && (self.low..=self.high).contains(&camera[Z]);
        }
        let [low, high] = [self.low, self.high].map(|height| (height - camera[Z]) / way[Z]);
        first.max(low.min(high)) <= last.min(low.max(high))
    }
}

/// The trees of a room.
#[derive(Debug, Default, PartialEq)]
struct Trees {
    trees: Vec<Vec<Trunk>>,
    /// Only the trees of the closed forest border may disappear.
    perimeter: Vec<bool>,
    /// Which tree each vertex belongs to.  0 is for none of them, and the first one has 1.
    owners: Vec<u8>,
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes([*bytes.get(at)?, *bytes.get(at + 1)?]))
}

/// Small geometric tolerance for trunks touching the real SRF exterior wall.
/// The camera intersection margin is separate; don't classify inner trees by it.
const PERIMETER_TREE_MARGIN: f32 = 1.0;

/// An outer-wall tree is outside the playable polygon, or its actual trunk
/// contacts the perimeter. Internal trees never disappear, even on the camera ray.
fn tree_on_perimeter(trunk: &Trunk, perimeter: &[[f32; 2]]) -> bool {
    if perimeter.len() < 3 {
        return false;
    }
    let [x, y] = trunk.middle;
    let extent = (trunk.radius - TRUNK_MARGIN).max(0.0) + PERIMETER_TREE_MARGIN;
    let mut inside = false;
    for (i, &[ax, ay]) in perimeter.iter().enumerate() {
        let [bx, by] = perimeter[(i + 1) % perimeter.len()];
        let [dx, dy] = [bx - ax, by - ay];
        let length2 = dx * dx + dy * dy;
        if length2 > 0.00001 {
            let t = (((x - ax) * dx + (y - ay) * dy) / length2).clamp(0.0, 1.0);
            let [px, py] = [x - ax - t * dx, y - ay - t * dy];
            if px * px + py * py <= extent * extent {
                return true;
            }
        }
        if (ay > y) != (by > y) && x < ax + (y - ay) * dx / dy {
            inside = !inside;
        }
    }
    !inside
}

impl Trees {
    fn classify_perimeter(&mut self, perimeter: &[[f32; 2]]) {
        self.perimeter =
            self.trees.iter().map(|tree| tree.first().is_some_and(|base| tree_on_perimeter(base, perimeter))).collect();
    }
    /// Reads the file: `JTO1`, the number of vertices, the number of trees, a byte that isn't used, 3 parts of
    /// 14 bytes for each tree, and then a byte for each vertex.
    ///
    /// The parts have 4 vertices around their middle, one at their lower end, one at their upper end, and then
    /// their radius in 1/256 feet.
    fn read(file: &[u8], place: &impl Fn(u16) -> Option<[f32; 3]>) -> Option<Trees> {
        let rest = file.strip_prefix(b"JTO1")?;
        let num_vertex = u16_at(rest, 0)? as usize;
        let num_tree = *rest.get(2)? as usize;
        let trunks = rest.get(4..4 + num_tree * 42)?;
        let owners = rest.get(4 + num_tree * 42..)?;
        if owners.len() != num_vertex || owners.iter().any(|owner| *owner as usize > num_tree) {
            return None;
        }
        let trunk = |bytes: &[u8]| {
            let vertex = |i: usize| place(u16_at(bytes, i * 2)?);
            let around = [vertex(0)?, vertex(1)?, vertex(2)?, vertex(3)?];
            Some(Trunk {
                middle: [X, Y].map(|axis| around.iter().map(|xyz| xyz[axis]).sum::<f32>() * 0.25),
                low: vertex(4)?[Z] - TRUNK_END_MARGIN,
                high: vertex(5)?[Z] + TRUNK_END_MARGIN,
                radius: u16_at(bytes, 12)? as f32 / 256.0,
            })
        };
        let trees = trunks.chunks(42).map(|tree| {
            let parts = tree.chunks(14).map(trunk).collect::<Option<Vec<Trunk>>>()?;
            let parts = parts.into_iter().filter(|part| part.radius > 0.0);
            Some(parts.map(|part| Trunk { radius: part.radius + TRUNK_MARGIN, ..part }).collect())
        });
        Some(Trees { trees: trees.collect::<Option<_>>()?, perimeter: vec![true; num_tree], owners: owners.to_vec() })
    }

    /// Finds the vertices of the trees that are in the way.  Nothing if there aren't any.
    fn hidden_vertices(&self, camera: [f32; 3], target: [f32; 3]) -> Vec<bool> {
        let is_hidden = |(index, tree): (usize, &Vec<Trunk>)| {
            self.perimeter.get(index).copied().unwrap_or(false)
                && tree.iter().any(|trunk| trunk.is_between(camera, target))
        };
        let mut hidden = vec![false];
        hidden.extend(self.trees.iter().enumerate().map(is_hidden));
        if !hidden.contains(&true) {
            return vec![];
        }
        self.owners.iter().map(|owner| hidden[*owner as usize]).collect()
    }
}

// ---- gates that lead nowhere

/// A triangle of the leaves, with a place and a place on the texture for each corner.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Leaf {
    color: [u8; 3],
    corners: [([f32; 3], [f32; 2]); 3],
}

/// The triangles of a gate in the file of its room, and the 9 of them that fill the hole.
const GATE_TRIANGLES: usize = 27;
const GATE_FILLING: usize = 16;
/// How far the leaves are in front of the hole.
const GATE_DEPTH: f32 = 0.09;
const FILLING_COLOR: [u8; 3] = [112, 130, 103];
/// How large the leaves are on the filling
const FILLING_SCALE: f32 = 0.32;
/// Wall and gate belong together if they aren't farther apart than this.
const GATE_DISTANCE: f32 = 5.0;

// Draw-only panels share the authored perimeter material. They never enter
// room strips, collision, heightmap, graph or save data.
#[derive(Clone, Copy)]
struct GateWall {
    id: u8,
    ends: [[f32; 3]; 2],
}
impl GateWall {
    fn center(self) -> [f32; 2] {
        [X,Y].map(|axis| (self.ends[0][axis] + self.ends[1][axis]) * 0.5)
    }
}
#[derive(Clone, Copy)]
struct GatePanel {
    xyz: [[f32; 3]; 4],
    uv: [[f32; 2]; 4],
}
/// Exact source triangles and edges of unused gate art, never collision.
#[derive(Default)]
struct GateCover {
    triangles: std::collections::HashSet<[u16;3]>,
    edges: std::collections::HashSet<[u16;2]>,
}
impl GateCover {
    fn insert(&mut self, mut ids:[u16;3]) {
        for mut edge in [[ids[0],ids[1]],[ids[1],ids[2]],[ids[2],ids[0]]] {
            edge.sort_unstable();
            self.edges.insert(edge);
        }
        ids.sort_unstable();
        self.triangles.insert(ids);
    }
    fn contains(&self,mut ids:[u16;3]) -> bool {
        ids.sort_unstable();
        if ids[0]==ids[1] || ids[1]==ids[2] {
            self.edges.contains(&[ids[0],ids[2]])
        } else {self.triangles.contains(&ids)}
    }
}
struct Gate {
    /// The middle, on the ground
    base: [f32; 3],
    /// Where it leads to, out of the room
    out: [f32; 2],
    half_width: f32,
    tunnel_depth:f32,
    height: f32,
    filling: Vec<[[f32; 3]; 3]>,
}

/// The bushes in front of a gate: how far to the side, how far out, and how high the middle is, and then the
/// size to these sides.  Widths are for half a gate, and heights for the height of a gate.
const BUSHES: [([f32; 3], [f32; 3], i32); 5] = [
    ([-0.60, 0.35, 0.25], [0.50, 1.22, 0.29], 3),
    ([0.56, 0.40, 0.28], [0.51, 1.14, 0.32], 7),
    ([0.00, 0.52, 0.20], [0.54, 1.42, 0.24], 11),
    ([-0.31, 0.92, 0.61], [0.47, 0.86, 0.27], 13),
    ([0.34, 1.04, 0.65], [0.46, 0.87, 0.29], 17),
];
const BUSH_SIDES: i32 = 7;

impl Gate {
    /// Makes one from its triangles.  Nothing if it doesn't look like a gate.
    fn new(triangles: &[[[f32; 3]; 3]; GATE_TRIANGLES]) -> Option<Gate> {
        let middle = |a: [f32; 3], b: [f32; 3]| -> [f32; 3] { std::array::from_fn(|i| (a[i] + b[i]) * 0.5) };
        let [left, left_out, _] = triangles[0];
        let [_, right_out, right] = triangles[GATE_FILLING - 1];
        let (base, outside) = (middle(left, right), middle(left_out, right_out));
        let out = [outside[X] - base[X], outside[Y] - base[Y]];
        let length = out[X].hypot(out[Y]);
        if length < 0.5 {
            return None;
        }
        let out = out.map(|i| i / length);
        let forward = |[x, y, z]: [f32; 3]| [x - GATE_DEPTH * out[X], y - GATE_DEPTH * out[Y], z];
        let filling: Vec<_> = triangles[GATE_FILLING..][..9].iter().map(|corners| corners.map(forward)).collect();
        let height = filling.iter().flatten().map(|corner| corner[Z] - base[Z]).fold(0.0, f32::max);
        let half_width = (right[X] - left[X]).hypot(right[Y] - left[Y]) * 0.5;
        (half_width > 1.5 && height > 2.0).then_some(Gate { base, out, half_width, tunnel_depth:length, height, filling })
    }

    /// The place that's so far to the side, out and up.
    fn place(&self, [aside, out, up]: [f32; 3]) -> [f32; 3] {
        let [x, y] = self.out;
        [self.base[X] - y * aside + x * out, self.base[Y] + x * aside + y * out, self.base[Z] + up]
    }

    /// Project the actual exterior edge into this gate's side/out coordinates.
    fn local_xy(&self, p: [f32; 3]) -> [f32; 2] {
        let [dx,dy] = [p[X]-self.base[X],p[Y]-self.base[Y]];
        [-self.out[Y]*dx+self.out[X]*dy,self.out[X]*dx+self.out[Y]*dy]
    }

    /// Audited native portal envelope: all non-city portal-only materials
    /// fit this prism. Nonportal bark is excluded by tree owner or distance.
    fn contains_arch_triangle(&self, xyz:[[f32;3];3]) -> bool {
        xyz.iter().all(|&p|{
            let [aside,out]=self.local_xy(p);
            aside.abs()<=self.half_width*2.30+0.001 &&
                out.abs()<=self.tunnel_depth*3.60+0.001
        })
    }

    /// The authored perimeter omitted the entire door-capable edge; most
    /// Forest apertures are narrower than that edge. Close only its flanks
    /// for real connections. For unused connections, a continuous panel
    /// covers the full omitted edge. City apertures exactly equal their edge
    /// widths and are deliberately handled by their original stone mesh.
    fn wall_panels(&self, wall: GateWall, connected: bool) -> Vec<GatePanel> {
        let mut sides=wall.ends.map(|p| self.local_xy(p)[0]);
        sides.sort_by(f32::total_cmp);
        let outer=[sides[0]-0.35,sides[1]+0.35];
        let mut spans=Vec::new();
        if connected {
            if sides[0] < -self.half_width-0.15 { spans.push([outer[0],-self.half_width]); }
            if sides[1] > self.half_width+0.15 { spans.push([self.half_width,outer[1]]); }
        } else {
            spans.push(outer);
        }
        let lower=wall.ends.iter().map(|p|p[Z]-self.base[Z]).fold(0.0,f32::min)-0.45;
        let top=(self.height+3.3).max(11.0);
        let depth=wall.ends.iter().map(|p|self.local_xy(*p)[1]).sum::<f32>()*0.5+0.10;
        let ridge=|aside:f32|top+0.32*sin(aside*0.75);
        let mut panels=Vec::new();
        for [a,b] in spans {
            let sections=((b-a)/3.8).ceil().max(1.0) as usize;
            for section in 0..sections {
                let l=a+(b-a)*(section as f32/sections as f32);
                let r=a+(b-a)*((section+1) as f32/sections as f32);
                let local=[[l,depth,lower],[r,depth,lower],[r,depth,ridge(r)],[l,depth,ridge(l)]];
                let xyz=local.map(|p|self.place(p));
                let uv=local.map(|[aside,_,z]|[aside/9.0,1.0-z/12.0]);
                panels.push(GatePanel{xyz,uv});
            }
        }
        panels
    }

    /// Fills it with leaves.  Each gate looks a bit different.
    fn overgrown(&self, number: i32) -> Vec<Leaf> {
        let on_texture = |[x, y, z]: [f32; 3]| {
            let aside = (y - self.base[Y]) * self.out[X] - (x - self.base[X]) * self.out[Y];
            [aside * FILLING_SCALE, (z - self.base[Z]) * FILLING_SCALE]
        };
        let filling = self
            .filling
            .iter()
            .map(|corners| Leaf { color: FILLING_COLOR, corners: corners.map(|corner| (corner, on_texture(corner))) });
        let bushes = BUSHES.iter().flat_map(|(middle, size, shape)| {
            let scale = |[aside, out, up]: [f32; 3]| [aside * self.half_width, out, up * self.height];
            self.bush(scale(*middle), scale(*size), shape + number)
        });
        filling.chain(bushes).collect()
    }

    /// A bush with a point at the top and at the bottom.
    fn bush(&self, [aside, out, up]: [f32; 3], [wide, deep, high]: [f32; 3], shape: i32) -> Vec<Leaf> {
        let side = |i: i32| {
            let angle = (i as f32 + shape as f32 * 0.21) * 2.0 * PI / BUSH_SIDES as f32;
            let size = 1.0 + 0.09 * sin((i + shape) as f32 * 2.36);
            let place = [
                aside + wide * cos(angle) * size,
                out + deep * sin(angle) * size,
                up + 0.10 * high * sin(i as f32 * 1.9 + shape as f32),
            ];
            (angle, self.place(place))
        };
        let top = self.place([aside + 0.12 * wide, out, up + high]);
        let bottom = self.place([aside, out, up - high]);
        let mut leaves = vec![];
        for i in 0..BUSH_SIDES {
            let ((angle, a), (_, b)) = (side(i), side(i + 1));
            let light = 185.0 + 25.0 * sin(angle + 0.8);
            let color = |[r, g, b]: [f32; 3]| [r, g, b].map(|part| (light * part) as u8);
            let (a, b) = ((a, [0.0, 0.5]), (b, [1.0, 0.5]));
            leaves.push(Leaf { color: color([1.0, 1.0, 0.94]), corners: [(top, [0.5, 1.0]), a, b] });
            leaves.push(Leaf { color: color([0.75, 0.75, 0.67]), corners: [(bottom, [0.5, 0.0]), b, a] });
        }
        leaves
    }
}

// ---- the room

/// A contiguous run of strips, in the original drawing order. Its world-space
/// bounds let the renderer reject a whole run without touching the corners.
pub(super) struct StripGroup {
    pub(super) start: Ptr,
    pub(super) count: u16,
    pub(super) bounds: [[f32; 3]; 2],
}

/// Upright physical boundary on the native SRF perimeter, not on the
/// sloped foliage mesh which R1 replaced for drawing.
#[derive(Clone, Copy, Debug)]
struct BorderEdge {
    id: u8,
    from: [f32; 2],
    to: [f32; 2],
    inward: [f32; 2],
}
impl BorderEdge {
    fn push(&self, old: [f32; 2], next: [f32; 2], radius: f32) -> Option<(f32, [f32; 2])> {
        let d=[X,Y].map(|i|self.to[i]-self.from[i]);
        let l2=d[X]*d[X]+d[Y]*d[Y];
        if l2<0.00001{return None;}
        let toward=(next[X]-old[X])*self.inward[X]+(next[Y]-old[Y])*self.inward[Y];
        // Inward retreat must always remain possible.
        if toward>=-0.00001{return None;}
        let t=(((next[X]-self.from[X])*d[X]+(next[Y]-self.from[Y])*d[Y])/l2).clamp(0.,1.);
        let near=[X,Y].map(|i|self.from[i]+t*d[i]);
        let distance=(next[X]-near[X]).hypot(next[Y]-near[Y]);
        (distance<radius).then_some((radius-distance,self.inward))
    }
}

pub struct ForestLook {
    border: Vec<BorderEdge>,
    art: Option<ForestArt>,
    closed_art:Option<std::sync::Arc<GateCover>>,
    number: usize,
    rotation: u16,
    trees: Trees,
    tree_bounds: Vec<Option<[[f32; 3]; 2]>>,
    visible_vertices: Option<Vec<bool>>,
    pub(super) strip_locations: Vec<(u8, Ptr)>,
    pub(super) strip_groups: Vec<Vec<StripGroup>>,
    tree_shadows: Vec<(usize, Vec<Vec<[f32; 3]>>)>,
    edges: Vec<[u16; 2]>,
    /// In the gates that lead nowhere
    leaves: Vec<Leaf>,
}

/// How much of a strip of triangles is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shown {
    All,
    /// Only those that aren't hidden
    Some,
    Nothing,
}

/// What can be seen of the room from one camera.
pub struct ForestView {
    replaced: Option<std::sync::Arc<[u8]>>,
    closed_art:Option<std::sync::Arc<GateCover>>,
    is_city: bool,
    /// The sides of the screen that each vertex is out of, one bit for each
    outside: Vec<u8>,
    /// Vertices of the trees that are in the way.  Empty if there's none.
    hidden: Vec<bool>,
    /// Perimeter cards use explicit edges rather than expanded backsides.
    perimeter_vertices: Vec<bool>,
    /// Contiguous visible runs in the same material and strip order as before.
    visible_groups: Vec<Vec<(Ptr, u16)>>,
}

/// Outlines are a bit outside of the triangles, so there's some space around the screen.
const SCREEN_MARGIN: f32 = 1.1;

/// Finds the sides of the screen that something is out of.
fn sides_outside(matrix: &[f32; 16], [x, y, z]: [f32; 3]) -> u8 {
    let [across, up, w] = [0, 1, 3].map(|i| matrix[i] * x + matrix[i + 4] * y + matrix[i + 8] * z + matrix[i + 12]);
    let end = w * SCREEN_MARGIN;
    let sides = [across < -end, across > end, up < -end, up > end, w < 0.0];
    sides.iter().rev().fold(0, |bits, side| bits << 1 | *side as u8)
}

/// All eight corners have to be beyond the same clipping plane before an
/// entire tree can be rejected. Its silhouette is otherwise unchanged.
pub(super) fn bounds_outside(matrix: &[f32; 16], [low, high]: [[f32; 3]; 2]) -> u8 {
    (0..8).fold(u8::MAX, |sides, corner| {
        let point = std::array::from_fn(|axis| if corner & (1 << axis) == 0 { low[axis] } else { high[axis] });
        sides & sides_outside(matrix, point)
    })
}

fn owned_tree_bounds(trees: &Trees, place: &impl Fn(u16) -> Option<[f32; 3]>) -> Vec<Option<[[f32; 3]; 2]>> {
    let mut bounds: Vec<Option<[[f32; 3]; 2]>> = vec![None; trees.trees.len() + 1];
    for (vertex, &owner) in trees.owners.iter().enumerate().filter(|(_, owner)| **owner != 0) {
        let Some(point) = place(vertex as u16) else { continue };
        let slot = &mut bounds[owner as usize];
        match slot {
            Some([low, high]) => {
                for axis in 0..3 {
                    low[axis] = f32::min(low[axis], point[axis]);
                    high[axis] = f32::max(high[axis], point[axis]);
                }
            }
            None => *slot = Some([point, point]),
        }
    }
    bounds
}
impl ForestView {
    pub(super) fn has_art(&self) -> bool { self.replaced.is_some() }
    pub(super) fn replaced_triangle(&self, ids:[u16;3]) -> bool {
        if self.closed_art.as_ref().is_some_and(|cover|cover.contains(ids)){return true;}
        self.replaced.as_ref().is_some_and(|owners| {
            let owner=|id:u16|owners.get(id as usize).copied().unwrap_or(0);
            let a=owner(ids[0]);a!=0 && owner(ids[1])==a && owner(ids[2])==a
        })
    }
    pub(super) fn is_elf_city(&self) -> bool {
        self.is_city
    }
    pub(super) fn is_tree(&self, texture: u8) -> bool {
        match self.is_city {
            true => matches!(texture, 8..=13 | 23),
            false => matches!(texture, 11..=17),
        }
    }

    /// The native grass and cave-floor drawings keep the Forest palette.
    pub(super) fn material_tint(&self, texture: u8, color: [u8; 3]) -> [u8; 3] {
        if !self.is_city {
            return color;
        }
        let tint = if (self.is_city && texture == 0) || (!self.is_city && texture == 7) {
            [210, 229, 192]
        } else if (self.is_city && texture == 1) || (!self.is_city && matches!(texture, 0 | 8)) {
            [218, 178, 153]
        } else {
            return color;
        };
        std::array::from_fn(|i| ((u16::from(color[i]) * tint[i]) / 255) as u8)
    }

    /// The old stone textures use broad blocks instead of tiny repeated bricks.
    pub(super) fn material_uv(&self, texture: u8, uv: [f32; 2]) -> [f32; 2] {
        if !self.is_city {
            return uv;
        }
        let scale = if self.is_city {
            match texture {
                2..=7 | 22 => 0.44,
                8 | 9 | 21 => 0.72,
                0 | 1 => 0.8,
                _ => 1.0,
            }
        } else {
            match texture {
                4..=6 | 9 | 10 | 26..=28 => 0.48,
                11 | 12 | 24 => 0.72,
                7 | 8 | 0 => 0.8,
                _ => 1.0,
            }
        };
        uv.map(|v| v * scale)
    }

    pub(super) fn has_outline(&self, mut vertices: impl Iterator<Item = u16>) -> bool {
        vertices.any(|vertex| !self.perimeter_vertices.get(vertex as usize).copied().unwrap_or(false))
    }

    pub(super) fn visible_groups(&self, texture: u8) -> Option<&[(Ptr, u16)]> {
        self.visible_groups.get(texture as usize).map(Vec::as_slice)
    }

    pub fn is_hidden(&self, vertex: u16) -> bool {
        self.hidden.get(vertex as usize).is_some_and(|hidden| *hidden)
    }

    pub fn shown(&self, texture: u8, strip: impl Iterator<Item = u16> + Clone) -> Shown {
        let tree = self.is_tree(texture) && !self.hidden.is_empty();
        let (mut sides, mut any_hidden, mut all_hidden) = (u8::MAX, false, true);
        for vertex in strip {
            sides &= self.outside.get(vertex as usize).copied().unwrap_or(0);
            if tree {
                let hidden = self.is_hidden(vertex);
                any_hidden |= hidden;
                all_hidden &= hidden;
            }
        }
        if sides != 0 || (tree && all_hidden) {
            Shown::Nothing
        } else if tree && any_hidden {
            Shown::Some
        } else {
            Shown::All
        }
    }
}

impl ForestLook {
    pub(super) fn replaced_triangle(&self, ids:[u16;3]) -> bool {
        if self.closed_art.as_ref().is_some_and(|cover|cover.contains(ids)){return true;}
        self.art.as_ref().is_some_and(|a| {
            let owner=|id:u16|a.replaced.get(id as usize).copied().unwrap_or(0);
            let x=owner(ids[0]);x!=0&&owner(ids[1])==x&&owner(ids[2])==x
        })
    }
    pub(super) fn has_art(&self)->bool{self.art.is_some()}
    /// Tree mesh is decorative. Its slanted roots and branches are not terrain.
    /// The owner table is indexed by the original vertex numbers.
    pub(super) fn tree_triangle(&self, triangle: [u16; 3]) -> bool {
        // These two trees straddle the JUNGLE02 bridge bank. Their canopy
        // must not become a 9-12ft walkable floor above the roots and deck.
        // Keep their actual trunk collision, as in the Elf city.
        if self.bridge_bank_tree_triangle(triangle) { return true; }
        if !self.is_city() {
            // Only the authenticated draw-replaced owner mesh loses its
            // invisible sloped collision. Classic fallback and actual
            // interior trees keep original native heightmap geometry.
            return self.art.as_ref().is_some_and(|art|{
                let owner=|i:u16|art.replaced.get(i as usize).copied().unwrap_or(0);
                let first=owner(triangle[0]);
                first!=0 && triangle[1..].iter().all(|&i|owner(i)==first)
            });
        }
        let owner = |i: u16| self.trees.owners.get(i as usize).copied().unwrap_or(0);
        let first = owner(triangle[0]);
        first != 0 && triangle[1..].iter().all(|&i| owner(i) == first)
    }

    fn bridge_bank_tree(&self, owner: u8) -> bool {
        self.number == 3 && self.trees.trees.len() == 133 && matches!(owner,130|131)
    }

    pub(super) fn bridge_bank_tree_triangle(&self, triangle: [u16;3]) -> bool {
        let owner=|id:u16|self.trees.owners.get(id as usize).copied().unwrap_or(0);
        let first=owner(triangle[0]);
        self.bridge_bank_tree(first) && triangle[1..].iter().all(|&id|owner(id)==first)
    }

    /// Each tree has one physical column at the base. The added radius used for
    /// hiding a tree from a camera is deliberately not part of its collision.
    pub(super) fn pillars(&self) -> impl Iterator<Item = ([f32; 2], f32)> + '_ {
        self.trees
            .trees
            .iter()
            .enumerate()
            .filter(|(index, _)| (self.is_city() && !self.trees.perimeter.get(*index).copied().unwrap_or(false))
                || self.bridge_bank_tree((*index+1) as u8))
            .filter_map(|(_, tree)| tree.first())
            .map(|trunk| (trunk.middle, (trunk.radius - TRUNK_MARGIN).max(0.15)))
    }
    /// An upright column pushes things sideways at any height; it never raises
    /// their floor. Use the combined radius for characters or pushable objects.
    pub(super) fn pillar_push(&self, [x, y]: [f32; 2], size: f32) -> Option<[f32; 2]> {
        let mut best = None;
        let mut deepest = 0.0;
        for ([cx, cy], radius) in self.pillars() {
            let [dx, dy] = [x - cx, y - cy];
            let limit = radius + size;
            let squared = dx * dx + dy * dy;
            if squared < limit * limit {
                let distance = squared.sqrt();
                let overlap = limit - distance;
                if overlap > deepest {
                    deepest = overlap;
                    best = Some(if distance > 0.001 { [dx / distance, dy / distance] } else { [1.0, 0.0] });
                }
            }
        }
        best
    }

    // JUNGBOS1 has two 8.5ft-wide, 13-step stairs. A Guardian's
    // 3.1ft wall probe reaches nearly six legal treads ahead, so the
    // stock 1.75ft wall rule mistakes the stairs for an invisible wall.
    // Only the two authored stair lanes qualify. The actual probe must
    // be on the same measured stair elevation, not a pillar or ledge.
    pub(super) fn guardian_stair_probe(&self, center:[f32;2], probe:[f32;2], center_floor:f32, floor:f32)->bool {
        if self.number != 15 { return false; }
        let inv = crate::world::room::RoomPlace::new([0.0;3], self.rotation.wrapping_neg());
        let [cx,cy] = inv.turn(center);
        let [px,py] = inv.turn(probe);
        let in_lane = |x:f32,y:f32| (14.78..=23.22).contains(&x.abs()) && (4.0..=15.0).contains(&y);
        if cx.signum() != px.signum() || !in_lane(cx,cy) || !in_lane(px,py) || py <= cy {
            return false;
        }
        let stair = |y:f32| if y < 6.0 { 0.2 } else { (0.66 + ((y-6.0)*13.0/7.0).floor()*0.445).min(6.0) };
        // Actual rasterized floor, not the animated body's temporarily
        // lagging Z. The 0.25ft native grid may move a sample onto an
        // adjoining tread; two 0.445ft treads plus quantization fit 0.95.
        (center_floor-stair(cy)).abs() <= 0.95 && (floor-stair(py)).abs() <= 0.95
    }

    pub(super) fn has_border(&self)->bool{!self.border.is_empty()}

    pub(super) fn border_push(&self,old:[f32;2],next:[f32;2],radius:f32)->Option<[f32;2]>{
        self.border.iter().filter_map(|e|e.push(old,next,radius))
            .max_by(|a,b|a.0.total_cmp(&b.0)).map(|(_,normal)|normal)
    }

    pub(super) fn vertex_owner(&self, id: u16) -> u8 {
        self.trees.owners.get(id as usize).copied().unwrap_or(0)
    }

    /// Only the dense forest rooms require static GPU meshes.
    pub(crate) fn uses_resident_mesh(&self) -> bool {
        matches!(self.number, 1..=13 | 15)
    }

    /// Same per-camera occlusion used by visible tree triangles, for the room shadow pass.
    pub(crate) fn shadow_hidden_vertices(&self, camera: [f32; 3], target: [f32; 3]) -> Vec<bool> {
        self.trees.hidden_vertices(camera, target)
    }
    pub(crate) fn uses_contact_shadows(&self) -> bool {
        self.is_city()
    }
    pub(super) fn set_visible_vertices(&mut self, triangles: &[[u16; 3]], count: usize) {
        let mut used = vec![false; count];
        for &v in triangles.iter().flatten().chain(self.edges.iter().flatten()) {
            if let Some(active) = used.get_mut(v as usize) {
                *active = true;
            }
        }
        self.visible_vertices = Some(used);
    }
    pub fn is_city(&self) -> bool {
        self.number == CITY
    }

    /// How far characters go into a gate before they leave the room.
    pub fn way_out(&self) -> f32 {
        // There's not much ground behind the gates of the city
        if self.is_city() {
            2.5
        } else {
            WAY_OUT
        }
    }

    /// The colors of the lower and the upper layer of the water, if it isn't blue.
    pub fn water(&self) -> Option<[[u8; 3]; 2]> {
        GREEN_WATER.contains(&self.number).then_some([[11, 85, 63], [20, 124, 91]])
    }

    /// The texture of the leaves in the gates.
    fn leaf_texture(&self) -> u8 {
        if self.is_city() {
            11
        } else {
            14
        }
    }

    /// The texture that has the triangles of the gates.
    fn gate_texture(number: usize) -> u8 {
        if number == CITY {
            28
        } else {
            25
        }
    }
}

/// How wide the lines at the edges are, for a height of 1.0 of the screen.
const EDGE_WIDTH: f32 = 0.0042;
/// How far they are in front of the edge, so that they aren't half inside of it
const EDGE_FORWARD: f32 = 0.009;

fn minus(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| a[i] - b[i])
}

/// The corners of a line that's turned to the camera, with a width for a distance of 1.0.
fn edge_corners(edge: [[f32; 3]; 2], camera: [f32; 3], width: f32) -> [[f32; 3]; 4] {
    let length = |[x, y, z]: [f32; 3]| sqrt(x * x + y * y + z * z) + 0.0001;
    let [[ax, ay, az], [bx, by, bz]] = [minus(edge[1], edge[0]), minus(camera, edge[0])];
    let aside = [ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx];
    let aside = aside.map(|i| i / length(aside));
    let [[a, b], [c, d]] = edge.map(|end| {
        let to_camera = minus(camera, end);
        let distance = length(to_camera);
        let place = |side: f32| {
            let far = side * width * distance * 0.5;
            std::array::from_fn(|i| end[i] + to_camera[i] * EDGE_FORWARD / distance + aside[i] * far)
        };
        [place(-1.0), place(1.0)]
    });
    [a, b, d, c]
}

/// The first matrix is what happens last.
pub(super) fn multiplied(last: &[f32; 16], first: &[f32; 16]) -> [f32; 16] {
    std::array::from_fn(|i| (0..4).map(|k| last[k * 4 + i % 4] * first[i / 4 * 4 + k]).sum())
}

impl Game {
    /// The JUNGLE02 bridge joins two banks through one narrow authored deck.
    /// Special routing is for ordinary, unowned hostile ground fauna only.
    pub(super) fn forest_bridge_hunter_rotation(&self,ch:Character)->Option<u16> {
        let look=self.room.forest.as_ref()?;
        let script=self.mem.slice(MAIN_CHARACTER_SCRIPT_NAME+ch.number() as u32*8,8);
        (look.number==3 && look.trees.trees.len()==133
            && matches!(script,b"CJPFROG\0"|b"CJPJAG\0\0"|b"CJPMONK\0"|b"CJPTATU\0"|b"CJPCENT\0")
            && self.mem[ch.hits()]!=0 && matches!(self.mem[ch.team()],TEAM_MONSTER|TEAM_EVIL)
            && self.mem.get(ch.owner())>=MAX_CHARACTER && self.mem.get(ch.mount())>=MAX_CHARACTER
            && self.mem.get(ch.rider())>=MAX_CHARACTER && !self.tame_holding(ch)).then_some(look.rotation)
    }

    pub(super) fn forest_bridge_crossing(&self,ch:Character,from:[f32;2],to:[f32;2])
        ->Option<(u16,[f32;2],[f32;2])> {
        let rotation=self.forest_bridge_hunter_rotation(ch)?;
        let inv=crate::world::room::RoomPlace::new([0.;3],rotation.wrapping_neg());
        let a=inv.turn(from);let b=inv.turn(to);
        (a[0].abs()<=32.0 && a[1].abs()<=12.0 && b[0].abs()<=32.0 && b[1].abs()<=10.0
            && (a[0]*b[0]<0.0 || a[0].abs()<15.5 || b[0].abs()<15.5)).then_some((rotation,a,b))
    }

    /// Actual graph waypoints x=-13 and +13 can skip the near bank when
    /// approached diagonally. Align on the safe bank at x=+/-16,y=0 first,
    /// then cross the real deck. Every center and hull shoulder sample must
    /// have real dry terrain and ordinary climb/drop clearance.
    pub(super) fn forest_bridge_route_waypoint(&self,ch:Character,from:[f32;2],to:[f32;2])->Option<[f32;2]> {
        let (rotation,a,b)=self.forest_bridge_crossing(ch,from,to)?;
        let transform=crate::world::room::RoomPlace::new([0.;3],rotation);
        let near=[a[0].signum()*16.0,0.0];
        let far=[b[0].signum()*16.0,0.0];
        let waypoint=if a[0].abs()>=15.5 && (a[0]-near[0]).hypot(a[1])>1.25 {
            near
        } else if b[0].abs()>=15.5 {
            far
        } else {
            [b[0],b[1].clamp(-2.5,2.5)]
        };
        let distance=(waypoint[0]-a[0]).hypot(waypoint[1]-a[1]);
        if distance<0.5 {return None;}
        let steps=(distance*2.0).ceil().clamp(1.0,100.0) as usize;
        let dir=[(waypoint[0]-a[0])/distance,(waypoint[1]-a[1])/distance];
        let radius=self.mem.get(ch.box_size());let shoulder=radius*0.65;
        let sample=|q:[f32;2]| {let p=transform.turn(q);self.room_heightmap_height(self.common.roombuffer,p[0],p[1])};
        let water=self.room.room_water_level;
        let mut last=sample(a);
        if last<=water || last>75.0 {return None;}
        for i in 1..=steps {
            let t=i as f32/steps as f32;
            let q=[a[0]+(waypoint[0]-a[0])*t,a[1]+(waypoint[1]-a[1])*t];
            let z=sample(q);
            if z<=water || z>75.0 || z>last+1.5 || z<last-2.5 {return None;}
            for side in [-1.0,1.0] {
                let beside=sample([q[0]-dir[1]*shoulder*side,q[1]+dir[0]*shoulder*side]);
                if beside<=water || beside>z+1.5 || beside<z-2.5 {return None;}
            }
            if self.room.forest.as_ref()?.pillar_push(transform.turn(q),radius).is_some() {return None;}
            last=z;
        }
        Some(transform.turn(waypoint))
    }

    /// Which room of the Forest it is, if it's one.
    pub fn forest_room_number(&self, srf_file: Ptr) -> Option<usize> {
        let index = self.sdf_find_index_by_data(srf_file) as u32;
        if index >= self.datafile.sdf_num_files as u32 {
            return None;
        }
        let name = self.mem.slice(self.datafile.sdf_index + index * 16 + 8, 8);
        ROOMS.iter().position(|room| name.starts_with(room.as_bytes()) && name[room.len()..].iter().all(|i| *i == 0))
    }

    /// Prepares everything while the room is built.  It needs the final places of the vertices, and the
    /// triangles of the file.
    pub fn forest_look_new(
        &self,
        number: usize,
        srf_file: Ptr,
        door_walls: Ptr,
        vertices: Ptr,
        num_vertex: u16,
        rotation: u16,
    ) -> ForestLook {
        let place =
            |vertex: u16| (vertex < num_vertex).then(|| self.mem.floats::<3>(vertices + vertex as u32 * VERTEX_SIZE));
        let trees = self.forest_file("JNGOCC", number).and_then(|file| {
            let trees = Trees::read(file, &place);
            if trees.is_none() {
                log!("ERROR:  JNGOCC{number:02}.DAT doesn't fit to {}.SRF", ROOMS[number]);
            }
            trees
        });
        // Not every room has edges
        let edges = self.forest_file("JNGEDG", number).map_or(vec![], |file| {
            let edge = |[a, b, c, d]: &[u8; 4]| [u16::from_be_bytes([*a, *b]), u16::from_be_bytes([*c, *d])];
            let edges = file.get(2..).unwrap_or(&[]).as_chunks().0.iter().map(edge);
            edges.filter(|edge| edge.iter().all(|vertex| *vertex < num_vertex)).collect()
        });
        let gates = self.forest_matched_gates(number,srf_file,&place);
        let connected=|wall: u8|door_walls==NULL || self.mem.slice(door_walls,5).contains(&wall);
        let leaves = (0..).zip(gates.iter().filter(|(_,wall)|!connected(wall.id)))
            .flat_map(|(i,(gate,_))|gate.overgrown(i)).collect();
        let mut trees = trees.unwrap_or_default();
        let walls = srf_file + self.sdf_read_unsigned_int(srf_file + SRF_EXTERIOR_WALL_OFFSET);
        let count = self.sdf_read_unsigned_short(walls) as u32;
        let perimeter = (0..count)
            .map(|wall| place(self.sdf_read_unsigned_short(walls + 2 + wall * 3)).map(|[x, y, _]| [x, y]))
            .collect::<Option<Vec<_>>>()
            .unwrap_or_default();
        let tree_bounds = if number == CITY {
            trees.classify_perimeter(&perimeter);
            owned_tree_bounds(&trees, &place)
        } else {
            Vec::new()
        };
        let idx=self.sdf_find_filetype(ROOMS[number],SDF_FILE_IS_SRF);
        let art=if idx!=NULL {
            self.forest_file("JNGOCC",number).and_then(|occ|ForestArt::load(self,number,self.sdf_file(idx),occ,&trees.owners,rotation))
        }else{None};
        let art=art.map(|art| {
            if number==CITY {return art;}
            let panels=gates.iter().flat_map(|(gate,wall)|gate.wall_panels(*wall,connected(wall.id))).collect();
            art.with_gate_panels(panels)
        });
        let closed_art=if art.is_some() && number!=CITY && door_walls!=NULL {
            self.forest_gate_cover(srf_file,&gates,&place,&trees.owners,&connected).map(std::sync::Arc::new)
        }else{None};
        // Use native polygon boundaries only when the R1 checksum-backed
        // replacement exists. Leave connected doors completely open.
        let mut border=Vec::new();
        if art.is_some() && number!=CITY && perimeter.len()==count as usize && count>=3 {
            let area=(0..perimeter.len()).map(|i|{
                let a=perimeter[(i+perimeter.len()-1)%perimeter.len()];let b=perimeter[i];
                a[X]*b[Y]-b[X]*a[Y]
            }).sum::<f32>();
            let sign=area.signum();
            for i in 0..count {
                if self.mem[walls+4+3*i]&15>=ROOM_WALL_FLAG_LOW_DOOR && connected(i as u8){continue;}
                let from=perimeter[(i as usize+perimeter.len()-1)%perimeter.len()];let to=perimeter[i as usize];
                let dx=to[X]-from[X];let dy=to[Y]-from[Y];let len=dx.hypot(dy);
                if len>0.001 && area.abs()>0.001{
                    border.push(BorderEdge{id:i as u8,from,to,inward:[-dy/len*sign,dx/len*sign]});
                }
            }
        }
        ForestLook {
            border,
            art,
            closed_art,
            number,
            rotation,
            trees,
            tree_bounds,
            edges,
            leaves,
            tree_shadows: Vec::new(),
            visible_vertices: None,
            strip_locations: Vec::new(),
            strip_groups: Vec::new(),
        }
    }

    fn forest_file(&self, name: &str, number: usize) -> Option<&[u8]> {
        let index = self.sdf_find_filetype(&*format!("{name}{number:02}"), SDF_FILE_IS_DAT);
        if index == NULL {
            return None;
        }
        let size = self.sdf_read_unsigned_int(index + 4) & 0x00FFFFFF;
        Some(self.mem.slice(self.sdf_index_get_data(index), size))
    }

    /// Match each authored gate aperture to its real native graph-capable
    /// exterior edge. The same matching serves camouflage and true jambs.
    fn forest_matched_gates(
        &self,
        number: usize,
        srf_file: Ptr,
        place: &impl Fn(u16) -> Option<[f32; 3]>,
    ) -> Vec<(Gate, GateWall)> {
        let mut read = srf_file + self.sdf_read_unsigned_int(srf_file + SRF_TRIANGLE_OFFSET);
        for _ in 0..ForestLook::gate_texture(number) {
            read += 2 + self.sdf_read_unsigned_short(read) as u32 * 12;
        }
        let count = self.sdf_read_unsigned_short(read) as u32;
        let corner = |at: u32| place(self.sdf_read_unsigned_short(at)).unwrap_or_default();
        let triangles: Vec<_> =
            (0..count).map(|i| [0, 4, 8].map(|corner_at| corner(read + 2 + i * 12 + corner_at))).collect();

        let walls = self.forest_gate_walls(srf_file,place);
        triangles.as_chunks().0.iter().filter_map(Gate::new).filter_map(|gate|{
            let distance=|wall:&GateWall|{
                let [x,y]=wall.center();
                (x-gate.base[X]).hypot(y-gate.base[Y])
            };
            let wall=walls.iter().min_by(|a,b|distance(a).total_cmp(&distance(b)))?;
            (distance(wall)<=GATE_DISTANCE).then_some((gate,*wall))
        }).collect()
    }

    /// Match every candidate decoration triangle against *all* gates and
    /// require uniqueness. The graph decides camouflage (not lock state).
    fn forest_gate_cover(
        &self,srf_file:Ptr,gates:&[(Gate,GateWall)],
        place:&impl Fn(u16)->Option<[f32;3]>,owners:&[u8],
        connected:&impl Fn(u8)->bool,
    ) -> Option<GateCover> {
        let closed:Vec<bool>=gates.iter().map(|(_,wall)|!connected(wall.id)).collect();
        if !closed.iter().any(|&v|v) {return None;}
        let mut black=vec![0;gates.len()];
        let mut cover=GateCover::default();
        let mut read=srf_file+self.sdf_read_unsigned_int(srf_file+SRF_TRIANGLE_OFFSET);
        for slot in 0..MAX_ROOM_TEXTURE as u8 {
            let n=self.sdf_read_unsigned_short(read) as u32;
            if matches!(slot,11|12|21|23|24|25) {
                for i in 0..n {
                    let ids=[0,4,8].map(|c|self.sdf_read_unsigned_short(read+2+i*12+c));
                    if ids.iter().any(|&v|owners.get(v as usize)!=Some(&0)) {continue;}
                    let [Some(a),Some(b),Some(c)]=ids.map(place) else{continue;};
                    let xyz=[a,b,c];
                    let mut matches=gates.iter().enumerate().filter(|(_, (gate,_))|gate.contains_arch_triangle(xyz));
                    let Some((g,_))=matches.next() else{continue;};
                    if matches.next().is_some() || !closed[g] {continue;}
                    if slot==25 {black[g]+=1;}
                    cover.insert(ids);
                }
            }
            read+=2+n*12;
        }
        // An unknown or altered aperture falls back to the old native
        // leaf-filled model rather than partially hiding a real gate.
        closed.iter().enumerate().all(|(i,&closed)|!closed||black[i]==GATE_TRIANGLES)
            .then_some(cover)
    }

    /// The numbers of the walls that can have a door, and their middles.
    #[cfg(test)]
    fn forest_doors(&self, srf_file: Ptr, place: &impl Fn(u16) -> Option<[f32; 3]>) -> Vec<(u8, [f32; 2])> {
        self.forest_gate_walls(srf_file,place).into_iter().map(|wall|(wall.id,wall.center())).collect()
    }

    fn forest_gate_walls(&self, srf_file: Ptr, place: &impl Fn(u16) -> Option<[f32; 3]>) -> Vec<GateWall> {
        let walls = srf_file + self.sdf_read_unsigned_int(srf_file + SRF_EXTERIOR_WALL_OFFSET);
        let count = self.sdf_read_unsigned_short(walls) as u32;
        let end = |wall: u32| place(self.sdf_read_unsigned_short(walls + 2 + wall * 3));
        let door = |wall: u32| {
            if self.mem[walls + 4 + wall * 3] & 15 < ROOM_WALL_FLAG_LOW_DOOR {
                return None;
            }
            let (from, to) = (end((wall + count - 1) % count)?, end(wall)?);
            Some(GateWall{id:wall as u8,ends:[from,to]})
        };
        (0..count.min(255)).filter_map(door).collect()
    }

    /// Finds out what the current camera sees.
    /// Build small contiguous groups once, without reordering authored geometry.
    pub(super) fn forest_strip_groups(&self, vertices: Ptr, strips: &[(u8, Ptr)]) -> Vec<Vec<StripGroup>> {
        const GROUP_STRIPS: u16 = 24;
        let mut groups: Vec<Vec<StripGroup>> = (0..MAX_ROOM_TEXTURE).map(|_| Vec::new()).collect();
        for &(texture, address) in strips {
            let mut left = self.mem.u16(address);
            let mut read = address + 2;
            while left > 0 {
                let count = left.min(GROUP_STRIPS);
                let start = read;
                let mut low = [f32::INFINITY; 3];
                let mut high = [f32::NEG_INFINITY; 3];
                for _ in 0..count {
                    let num = self.mem.u16(read);
                    read += 2;
                    for i in 0..num as u32 {
                        let id = self.mem.u16(read + i * 4);
                        let point = self.mem.floats::<3>(vertices + id as u32 * VERTEX_SIZE);
                        for k in 0..3 {
                            low[k] = low[k].min(point[k]);
                            high[k] = high[k].max(point[k]);
                        }
                    }
                    read += num as u32 * 4;
                }
                groups[texture as usize].push(StripGroup { start, count, bounds: [low, high] });
                left -= count;
            }
        }
        groups
    }

    pub fn forest_view(&self, look: &ForestLook, vertices: Ptr, num_vertex: u16) -> ForestView {
        let matrix = multiplied(&gl::get_matrix(gl::PROJECTION_MATRIX), &gl::get_matrix(gl::MODELVIEW_MATRIX));
        let place = |i: u16| self.mem.floats::<3>(vertices + i as u32 * VERTEX_SIZE);
        ForestView {
            replaced: look.art.as_ref().map(|a|a.replaced.clone()),
            closed_art:look.closed_art.clone(),
            is_city: look.is_city(),
            perimeter_vertices: if !look.is_city() {
                Vec::new()
            } else {
                look.trees
                    .owners
                    .iter()
                    .map(|&owner| owner != 0 && look.trees.perimeter.get(owner as usize - 1).copied().unwrap_or(false))
                    .collect()
            },
            outside: {
                let bounds: Vec<_> = look
                    .tree_bounds
                    .iter()
                    .map(|bounds| bounds.map_or(0, |bounds| bounds_outside(&matrix, bounds)))
                    .collect();
                (0..num_vertex)
                    .map(|i| {
                        if look
                            .visible_vertices
                            .as_ref()
                            .is_some_and(|used| !used.get(i as usize).copied().unwrap_or(true))
                        {
                            return 0;
                        }
                        let owner = look.trees.owners.get(i as usize).copied().unwrap_or(0) as usize;
                        let sides = bounds.get(owner).copied().unwrap_or(0);
                        if sides != 0 {
                            sides
                        } else {
                            sides_outside(&matrix, place(i))
                        }
                    })
                    .collect()
            },
            hidden: look.shadow_hidden_vertices(self.mem.floats(CAMERA_XYZ), self.mem.floats(TARGET_XYZ)),
            visible_groups: look
                .strip_groups
                .iter()
                .map(|groups| {
                    groups
                        .iter()
                        .filter(|group| bounds_outside(&matrix, group.bounds) == 0)
                        .map(|group| (group.start, group.count))
                        .collect()
                })
                .collect(),
        }
    }

    /// Draws the leaves in the gates that lead nowhere.
    /// Bake small contact-shadow footprints once when the room is loaded.
    /// Reject cliffs, invalid heights, and underwater samples instead of floating them.
    pub(crate) fn forest_build_tree_shadows(&mut self, vertices: Ptr, floor: &[[u16; 3]]) {
        let Some(look) = self.room.forest.as_ref() else {
            return;
        };
        // Use actual floor triangles, not branches or the top of a collider.
        // Sample only non-tree geometry so shadows actually land on the ground.
        let ground_triangles: Vec<[[f32; 3]; 3]> = floor
            .iter()
            .filter(|t| !look.tree_triangle(**t))
            .map(|t| t.map(|v| self.mem.floats(vertices + v as u32 * VERTEX_SIZE)))
            .collect();
        let shadow = |(index, tree): (usize, &Vec<Trunk>)| {
            let trunk = tree.first()?;
            let [x, y] = trunk.middle;
            let base = trunk.low + TRUNK_END_MARGIN;
            let radius = ((trunk.radius - TRUNK_MARGIN) * 1.5 + 0.35).clamp(0.5, 3.0);
            let circle: [[f32; 2]; 8] = std::array::from_fn(|i| {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                [x + radius * a.cos(), y + radius * a.sin()]
            });
            // Clip the contact octagon against the actual floor triangles. At a
            // cliff/border only the supported part survives; never draw into air.
            let mut clipped = Vec::new();
            for triangle @ [a, b, c] in &ground_triangles {
                if triangle.iter().all(|p| p[X] < x - radius)
                    || triangle.iter().all(|p| p[X] > x + radius)
                    || triangle.iter().all(|p| p[Y] < y - radius)
                    || triangle.iter().all(|p| p[Y] > y + radius)
                {
                    continue;
                }
                let dx = b[X] - a[X];
                let dy = b[Y] - a[Y];
                let dz = b[Z] - a[Z];
                let ex = c[X] - a[X];
                let ey = c[Y] - a[Y];
                let ez = c[Z] - a[Z];
                let det = dx * ey - dy * ex;
                let nx = dy * ez - dz * ey;
                let ny = dz * ex - dx * ez;
                if det.abs() < 0.001 || nx * nx + ny * ny > det * det {
                    continue;
                }
                let mut polygon = triangle.to_vec();
                for i in 0..8 {
                    let [ax, ay] = circle[i];
                    let [bx, by] = circle[(i + 1) % 8];
                    let side = |p: [f32; 3]| (bx - ax) * (p[Y] - ay) - (by - ay) * (p[X] - ax);
                    let old = std::mem::take(&mut polygon);
                    if old.is_empty() {
                        break;
                    }
                    let mut prev = *old.last().unwrap();
                    let mut sp = side(prev);
                    for curr in old {
                        let sc = side(curr);
                        if (sc >= 0.0) != (sp >= 0.0) {
                            let t = sp / (sp - sc);
                            polygon.push(std::array::from_fn(|axis| prev[axis] + t * (curr[axis] - prev[axis])));
                        }
                        if sc >= 0.0 {
                            polygon.push(curr);
                        }
                        prev = curr;
                        sp = sc;
                    }
                }
                if polygon.len() < 3
                    || polygon.iter().any(|p| (p[Z] - base).abs() > 3.0 || p[Z] < self.room.room_water_level)
                {
                    continue;
                }
                for p in &mut polygon {
                    p[Z] += 0.055;
                }
                clipped.push(polygon);
            }
            (!clipped.is_empty()).then_some((index, clipped))
        };
        let shadows = look
            .trees
            .trees
            .iter()
            .enumerate()
            .filter(|(index, _)| !look.trees.perimeter[*index] && !look.art.as_ref().is_some_and(|art|art.replaced.contains(&((*index+1) as u8))))
            .filter_map(shadow)
            .collect();
        self.room.forest.as_mut().unwrap().tree_shadows = shadows;
    }

    /// Native lightweight ground contact shadows; does not affect characters or terrain volumes.
    pub(crate) fn forest_draw_tree_shadows(&mut self) {
        if self.display.fast_and_ugly_active != 0 || !self.display.volumetric_shadows_on {
            return;
        }
        let Some(look) = self.room.forest.as_ref() else {
            return;
        };
        if look.tree_shadows.is_empty() {
            return;
        }
        let camera = self.mem.floats(CAMERA_XYZ);
        let target = self.mem.floats(TARGET_XYZ);
        display_texture_off();
        display_shade_off();
        display_blend_trans();
        display_zbuffer_on();
        display_zbuffer_write_off();
        display_cull_off();
        self.mem[COLOR_TEMP] = 0;
        self.mem[COLOR_TEMP + 1] = 0;
        self.mem[COLOR_TEMP + 2] = 0;
        self.mem[COLOR_TEMP + 3] = 88;
        self.display_color_alpha(COLOR_TEMP);
        for (index, polygons) in &look.tree_shadows {
            if look.trees.perimeter[*index] && look.trees.trees[*index].iter().any(|t| t.is_between(camera, target)) {
                continue;
            }
            for points in polygons {
                display_start_fan();
                for [x, y, z] in points {
                    display_vertex_xyz(*x, *y, *z);
                }
                display_end();
            }
        }
        display_zbuffer_write_on();
        display_cull_on();
        display_texture_on();
        display_blend_off();
    }

    pub(super) fn forest_art_visibility(&self, look: &ForestLook) -> Vec<Vec<bool>> {
        look.art.as_ref().map_or_else(Vec::new, |art| art.visibility(self))
    }

    pub(super) fn forest_art_draw(&self, look:&ForestLook, visible:&[Vec<bool>], outline:bool,size:f32,light:crate::world::room_light::RoomLight) {
        if let Some(art)=&look.art {art.draw(self,visible,outline,size,light);}
    }

    pub fn forest_draw_gates(&mut self, look: &ForestLook, texture_data: Ptr) {
        if look.leaves.is_empty() || look.closed_art.is_some() {
            return;
        }
        display_cull_off();
        display_pick_texture(self.mem.u32(texture_data + look.leaf_texture() as u32 * 8));
        for leaf in &look.leaves {
            let [r, g, b] = leaf.color;
            gl::color3ub(r, g, b);
            display_start_fan();
            for ([x, y, z], [s, t]) in leaf.corners {
                display_texpos_xy(s, t);
                display_vertex_xyz(x, y, z);
            }
            display_end();
        }
        display_cull_on();
    }

    /// Draws black lines at the edges.
    pub fn forest_draw_edges(&mut self, look: &ForestLook, view: &ForestView, vertices: Ptr) {
        let camera = self.mem.floats(CAMERA_XYZ);
        let width = EDGE_WIDTH * 2.0 * self.display.screen_frustum_y / ZNEAR;
        display_cull_off();
        display_zbuffer_write_off();
        gl::color3ub(0, 0, 0);
        gl::begin(gl::QUADS);
        for edge in &look.edges {
            if view.replaced_triangle([edge[0],edge[1],edge[1]]) {continue;}
            // Vegetation card outlines must disappear with their own hidden tree.
            if (look.is_city() && edge.iter().all(|&vertex| view.is_hidden(vertex)))
                || view.shown(u8::MAX, edge.iter().copied()) == Shown::Nothing
            {
                continue;
            }
            let tree = edge.iter().all(|&vertex| look.trees.owners.get(vertex as usize).copied().unwrap_or(0) != 0);
            let edge = edge.map(|vertex| self.mem.floats(vertices + vertex as u32 * VERTEX_SIZE));

            // Cards have delicate silhouettes; the broad terrain contour remains native.
            let width = if look.is_city() && tree { width * 0.72 } else { width };
            for [x, y, z] in edge_corners(edge, camera, width) {
                display_vertex_xyz(x, y, z);
            }
        }
        display_end();
        display_zbuffer_write_on();
        display_cull_on();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::test_room::TestRoom;

    const TRUNK: Trunk = Trunk { middle: [10.0, 0.0], low: 0.0, high: 20.0, radius: 2.0 };

    #[test]
    fn trees_between_the_camera_and_its_target_are_hidden() {
        assert!(TRUNK.is_between([0.0, 0.0, 10.0], [20.0, 0.0, 0.0]));
        // Beside it, above it, and behind both ends
        assert!(!TRUNK.is_between([0.0, 5.0, 10.0], [20.0, 5.0, 0.0]));
        assert!(!TRUNK.is_between([0.0, 0.0, 50.0], [20.0, 0.0, 40.0]));
        assert!(!TRUNK.is_between([0.0, 0.0, 10.0], [7.0, 0.0, 0.0]));
        assert!(!TRUNK.is_between([13.0, 0.0, 10.0], [30.0, 0.0, 0.0]));
        // From straight above
        assert!(TRUNK.is_between([10.0, 1.0, 50.0], [10.0, 1.0, 1.0]));
        assert!(!TRUNK.is_between([10.0, 3.0, 50.0], [10.0, 3.0, 1.0]));
        // Without a change in height
        assert!(TRUNK.is_between([0.0, 0.0, 5.0], [20.0, 0.0, 5.0]));
        assert!(!TRUNK.is_between([0.0, 0.0, 25.0], [20.0, 0.0, 25.0]));
    }

    #[test]
    fn files_of_trees_have_to_fit() {
        let place = |vertex: u16| (vertex < 6).then_some([vertex as f32, 0.0, vertex as f32 * 10.0]);
        let mut file = b"JTO1\x00\x03\x01\x00".to_vec();
        for radius in [256u16, 0, 0] {
            for number in [0, 1, 2, 3, 4, 5, radius] {
                file.extend(number.to_be_bytes());
            }
        }
        file.extend([0, 1, 1]);
        let trees = Trees::read(&file, &place).unwrap();
        assert_eq!(trees.owners, [0, 1, 1]);
        assert_eq!(trees.trees, [[Trunk { middle: [1.5, 0.0], low: 39.35, high: 50.65, radius: 1.0 + TRUNK_MARGIN }]]);
        assert_eq!(trees.hidden_vertices([-10.0, 0.0, 45.0], [10.0, 0.0, 45.0]), [false, true, true]);
        assert_eq!(trees.hidden_vertices([-10.0, 0.0, 5.0], [10.0, 0.0, 5.0]), [false; 0]);

        assert_eq!(Trees::read(&file[..file.len() - 1], &place), None);
        assert_eq!(Trees::read(b"", &place), None);
        *file.last_mut().unwrap() = 2;
        assert_eq!(Trees::read(&file, &place), None);
    }

    #[test]
    fn only_what_can_be_seen_is_drawn() {
        let view = ForestView {
            replaced: None,
            closed_art:None,
            is_city: false,
            outside: vec![0, 1, 1, 3, 2],
            hidden: vec![false, true, true, true, false],
            perimeter_vertices: vec![],
            visible_groups: vec![],
        };
        let shown = |texture: u8, strip: &[u16]| view.shown(texture, strip.iter().copied());
        assert_eq!(shown(0, &[1, 2, 3]), Shown::Nothing);
        assert_eq!(shown(0, &[1, 2, 4]), Shown::All);
        assert_eq!(shown(11, &[0, 1, 4]), Shown::Some);
        // The ground stays, even if it has the same vertices
        assert_eq!(shown(7, &[0, 1, 4]), Shown::All);
        let view = ForestView { outside: vec![0; 5], ..view };
        assert_eq!(view.shown(11, [1, 2, 3].into_iter()), Shown::Nothing);
    }

    #[test]
    fn the_sides_of_the_screen_are_known() {
        let mut matrix = [0.0; 16];
        (matrix[0], matrix[5], matrix[15]) = (1.0, 1.0, 1.0);
        assert_eq!(sides_outside(&matrix, [0.0, 0.0, 0.0]), 0);
        assert_eq!(sides_outside(&matrix, [-2.0, 0.0, 0.0]), 1);
        assert_eq!(sides_outside(&matrix, [2.0, 2.0, 0.0]), 2 | 8);
        assert_eq!(sides_outside(&matrix, [0.0, -2.0, 0.0]), 4);
    }

    #[test]
    fn edges_are_turned_to_the_camera() {
        let corners = edge_corners([[0.0, 0.0, 0.0], [0.0, 0.0, 10.0]], [0.0, -10.0, 0.0], 0.1);
        assert!(corners.iter().all(|[_, y, _]| *y < 0.0 && *y > -0.1));
        assert!((corners[0][X] - corners[1][X]).abs() > 0.9 && (corners[2][X] - corners[3][X]).abs() > 0.9);
        assert_eq!(corners.map(|[_, _, z]| z > 5.0), [false, false, true, true]);
    }

    /// Every room, with its first door wall used by a door, or none of them.
    #[test]
    fn all_rooms_have_their_files() {
        let mut room = TestRoom::new();
        let walls = room.file("WALLSET0", SDF_FILE_IS_RDY);
        for (number, name) in ROOMS.iter().enumerate() {
            let srf = room.file(name, SDF_FILE_IS_SRF);
            assert_eq!(room.forest_room_number(srf), Some(number));
            let vertices = srf + room.sdf_read_unsigned_int(srf + SRF_VERTEX_OFFSET) + 2;
            let place = |vertex: u16| Some(room.srf_xyz(vertices + vertex as u32 * 6));
            let doors = room.forest_doors(srf, &place);
            assert!(doors.len() > 1, "{name}");

            room.map_clear();
            assert!(room.map_add_room(srf, 0.0, 0.0, 9000, 0, 0, 3, MAP_ROOM_FLAG_OUTSIDE, 0, 11, 65535, 0));
            room.map_enter_room(srf, walls, 0);
            let closed = room.room.forest.as_ref().unwrap().leaves.len();
            assert!(!room.room.forest.as_ref().unwrap().trees.trees.is_empty(), "{name}");
            room.mem[MAP_ROOM_DATA + 24] = doors[0].0;
            room.map_enter_room(srf, walls, 0);
            let one_open = room.room.forest.as_ref().unwrap().leaves.len();
            assert_eq!(one_open / (doors.len() - 1), closed / doors.len(), "{name}: {closed} {one_open}");
            assert!(one_open < closed && one_open > 0);
        }
        let arena = room.file("ARENA000", SDF_FILE_IS_SRF);
        room.map_enter_room(arena, walls, -1);
        assert!(room.room.forest.is_none());
    }

    #[test]
    fn forest_r1_perimeter_blocks_exit_but_not_actual_gates() {
        use crate::world::room::ROOM_HEIGHTMAP_Z;
        let mut room=TestRoom::new();
        let walls=room.file("WALLSET0",SDF_FILE_IS_DDD);
        for (number,name) in ROOMS.iter().enumerate() {
            room.obj_setup();room.map_clear();
            let srf=room.file(name,SDF_FILE_IS_SRF);
            assert!(room.map_add_room(srf,0.,0.,0,0,0,3,MAP_ROOM_FLAG_OUTSIDE,0,11,65535,0));
            room.map.map_current_room=0;
            let wall=srf+room.sdf_read_unsigned_int(srf+SRF_EXTERIOR_WALL_OFFSET);
            let count=room.sdf_read_unsigned_short(wall) as usize;
            let gates:Vec<_>=(0..count).filter(|i|room.mem[wall+4+3*(*i as u32)]&15>=ROOM_WALL_FLAG_LOW_DOOR).collect();
            room.mem.fill(MAP_ROOM_DATA+24,255,5);
            room.map_enter_room(srf,walls,0);
            let look=room.room.forest.as_ref().unwrap();
            if number==CITY {
                assert!(look.border.is_empty(),"{name}: city collision unchanged");continue;
            }
            let closed=look.border.clone();
            assert_eq!(closed.len(),count,"{name}: all closed perimeter edges");
            for edge in &closed {
                let mid=[X,Y].map(|i|(edge.from[i]+edge.to[i])*0.5);
                let p=[X,Y].map(|i|mid[i]+edge.inward[i]*2.);
                let q=[X,Y].map(|i|mid[i]+edge.inward[i]*0.4);
                assert!(edge.push(p,q,1.).is_some(),"{name} edge {} outward",edge.id);
                assert!(edge.push(q,p,1.).is_none(),"{name} edge {} retreat",edge.id);
            }
            // Native controls on a supported gentle approach to an ordinary
            // exterior: don't move a player into an arbitrary pond/cliff.
            let edge=closed.iter().filter(|e|!gates.contains(&(e.id as usize))).find(|edge|{
                let mid=[X,Y].map(|i|(edge.from[i]+edge.to[i])*0.5);
                let hs=[2.,3.,4.,5.,6.].map(|d|{
                    let p=[X,Y].map(|i|mid[i]+edge.inward[i]*d);
                    room.room_heightmap_height(room.common.roombuffer,p[X],p[Y])
                });
                hs.iter().all(|h|h.abs()<ROOM_HEIGHTMAP_Z && (h-hs[2]).abs()<0.75)
            }).copied().unwrap_or_else(||panic!("{name}: no supported perimeter test approach"));
            room.obj_setup();
            let mid=[X,Y].map(|i|(edge.from[i]+edge.to[i])*0.5);
            let start=[X,Y].map(|i|mid[i]+edge.inward[i]*5.);
            let z=room.room_heightmap_height(room.common.roombuffer,start[X],start[Y]);
            let hero=room.spawn_player(start,0);
            room.mem.set_floats(hero.ptr(),&[start[X],start[Y],z,start[X],start[Y]]);
            room.mem.set(hero.floor_z(),z);
            let signed=|p:[f32;2]|(p[X]-mid[X])*edge.inward[X]+(p[Y]-mid[Y])*edge.inward[Y];
            let mut nearest=5f32;
            for _ in 0..100 {
                room.point(edge.inward.map(|v|-v));room.play(1);
                let p=room.place(hero);nearest=nearest.min(signed(p));
                assert!(signed(p)>-0.1,"{name}: crossed foliage boundary");
                let floor=room.room_heightmap_height(room.common.roombuffer,p[X],p[Y]);
                assert!(room.mem.get(hero.z())<=floor+1.5,"{name}: feet above actual terrain");
            }
            assert!(nearest<4.5,"{name}: player never reached perimeter approach");
            let before=signed(room.place(hero));
            for _ in 0..60 {room.point(edge.inward);room.play(1);}
            room.point([0.;2]);
            assert!(signed(room.place(hero))>before+0.5,"{name}: cannot retreat");
            // Open all actual links in the fixture and check both directions
            // through the full playable lateral lane of every aperture.
            room.obj_setup();room.mem.fill(MAP_ROOM_DATA+24,255,5);
            assert!(gates.len()<=5);
            for (i,&gate) in gates.iter().enumerate(){room.mem[MAP_ROOM_DATA+24+i as u32]=gate as u8;}
            room.map_enter_room(srf,walls,0);
            let look=room.room.forest.as_ref().unwrap();
            assert_eq!(look.border.len(),count-gates.len(),"{name}: gate edges not removed");
            for gate in gates {
                let edge=closed.iter().find(|e|e.id as usize==gate).unwrap();
                assert!(!look.border.iter().any(|e|e.id==edge.id),"{name}: live aperture blocked");
                let mid=[X,Y].map(|i|(edge.from[i]+edge.to[i])*0.5);
                let dx=edge.to[X]-edge.from[X];let dy=edge.to[Y]-edge.from[Y];let len=dx.hypot(dy);
                for side in [-4.1f32,0.,4.1] {
                    let center=[mid[X]+dx/len*side,mid[Y]+dy/len*side];
                    let inside=[X,Y].map(|i|center[i]+edge.inward[i]*0.4);
                    let outside=[X,Y].map(|i|center[i]-edge.inward[i]*0.4);
                    assert!(look.border_push(inside,outside,1.).is_none(),"{name}: exit side {side}");
                    assert!(look.border_push(outside,inside,1.).is_none(),"{name}: entry side {side}");
                }
            }
        }
    }

    #[test]
    fn forest_gate_seams_leave_all_live_apertures_clear() {
        let mut room=TestRoom::new();
        for (number,name) in ROOMS.iter().enumerate() {
            let srf=room.file(name,SDF_FILE_IS_SRF);
            let vertices=srf+room.sdf_read_unsigned_int(srf+SRF_VERTEX_OFFSET)+2;
            let place=|v:u16|Some(room.srf_xyz(vertices+u32::from(v)*6));
            let native=room.forest_gate_walls(srf,&place);
            let matched=room.forest_matched_gates(number,srf,&place);
            assert_eq!(matched.len(),native.len(),"{name}");
            let mut ids=std::collections::HashSet::new();
            for (gate,wall) in matched {
                assert!(ids.insert(wall.id),"{name}: duplicate matching");
                let [x,y]=wall.center();
                assert!((x-gate.base[X]).hypot(y-gate.base[Y])<0.10,"{name}: gate center");
                if number==CITY {continue;}
                let seams=gate.wall_panels(wall,true);
                assert!(!seams.is_empty(),"{name}: real jamb missing");
                for p in seams {
                    let sides=p.xyz.map(|v|gate.local_xy(v)[0]);
                    assert!(sides.iter().all(|x|*x>=gate.half_width-0.001)
                        || sides.iter().all(|x|*x<=-gate.half_width+0.001),"{name}: overlaps live aperture");
                }
                let closed=gate.wall_panels(wall,false);
                assert!(closed.iter().any(|p|{
                    let sides=p.xyz.map(|v|gate.local_xy(v)[0]);
                    sides.iter().any(|&x|x<=0.001)&&sides.iter().any(|&x|x>=-0.001)
                }),"{name}: full panel must cover the unused center");
            }
        }
    }

    #[test]
    fn forest_unused_arch_mask_is_unique_and_keeps_live_gate_faces() {
        let mut room=TestRoom::new();
        for (number,name) in ROOMS.iter().enumerate().skip(1) {
            let srf=room.file(name,SDF_FILE_IS_SRF);
            let vertices=srf+room.sdf_read_unsigned_int(srf+SRF_VERTEX_OFFSET)+2;
            let place=|v:u16|Some(room.srf_xyz(vertices+u32::from(v)*6));
            let gates=room.forest_matched_gates(number,srf,&place);
            let occ=room.forest_file("JNGOCC",number).unwrap();
            let trees=Trees::read(occ,&place).unwrap();
            assert!(!gates.is_empty());
            for (closed,(gate,wall)) in gates.iter().enumerate() {
                let cover=room.forest_gate_cover(srf,&gates,&place,&trees.owners,&|id|id!=wall.id)
                    .expect("complete native unused gate cover");
                assert!(cover.triangles.len()>=GATE_TRIANGLES,"{name}");
                assert!(cover.triangles.iter().all(|tri|gate.contains_arch_triangle(tri.map(|v|place(v).unwrap()))),"{name} exact gate");
                for (i,(other,_)) in gates.iter().enumerate() {
                    if i==closed{continue;}
                    assert!(cover.triangles.iter().all(|tri|{
                        !other.contains_arch_triangle(tri.map(|v|place(v).unwrap()))
                    }),"{name} live art was masked");
                }
                assert!(cover.triangles.iter().all(|tri|tri.iter().all(|&v|trees.owners[v as usize]==0)));
            }
            assert!(room.forest_gate_cover(srf,&gates,&place,&trees.owners,&|_|true).is_none());
        }
    }

    #[test]
    fn elf_city_perimeter_only_hides_and_shadows_are_grounded() {
        let mut room = TestRoom::new();
        room.display.volumetric_shadows_on = true;
        let srf = room.file("ELFTWN0", SDF_FILE_IS_SRF);
        let walls = room.file("WALLSET0", SDF_FILE_IS_RDY);
        room.map_enter_room(srf, walls, -1);
        let look = room.room.forest.as_ref().unwrap();
        assert!(look.uses_contact_shadows());
        let border = look.trees.perimeter.iter().position(|p| *p).unwrap();
        let inside = look.trees.perimeter.iter().position(|p| !*p).unwrap();
        let tree = &look.trees.trees[border][0];
        let [x, y] = tree.middle;
        let z = (tree.low + tree.high) * 0.5;
        let hidden = look.shadow_hidden_vertices([x - 20.0, y, z], [x + 20.0, y, z]);
        assert!(look
            .trees
            .owners
            .iter()
            .enumerate()
            .any(|(i, &o)| o as usize == border + 1 && hidden.get(i) == Some(&true)));
        let tree = &look.trees.trees[inside][0];
        let [x, y] = tree.middle;
        let z = (tree.low + tree.high) * 0.5;
        let hidden = look.shadow_hidden_vertices([x - 20.0, y, z], [x + 20.0, y, z]);
        assert!(!look
            .trees
            .owners
            .iter()
            .enumerate()
            .any(|(i, &o)| o as usize == inside + 1 && hidden.get(i) == Some(&true)));
        assert!(!look.tree_shadows.is_empty());
        assert!(look.tree_shadows.iter().all(|(idx, p)| !look.trees.perimeter[*idx] && !p.is_empty()));
        let original = room.file("JUNGLE00", SDF_FILE_IS_SRF);
        room.map_enter_room(original, walls, -1);
        let look = room.room.forest.as_ref().unwrap();
        assert!(!look.uses_contact_shadows() && look.tree_shadows.is_empty() && look.pillars().next().is_none());
    }
}
