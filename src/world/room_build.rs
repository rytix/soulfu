// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Builds a room that can be played from its file (.SRF).
//!
//! The file has the floor, and where the walls and objects are.  These come from other files (.DDD), so
//! they're added to the vertices, the texture vertices and the triangles of the floor.  Each of these
//! three has all of its data in one place, so everything is gone through three times.
//!
//! Then come the light, the strips of triangles that are drawn, the map of how high the floor is, the
//! waypoints, and the characters and particles that are in the room.

#[path = "tower_cutaway.rs"]
mod tower_cutaway;
use crate::prelude::*;
use crate::world::forest_look::{CITY, CITY_GATES};
use std::collections::hash_map::{Entry, HashMap};

const ROOM_CEILING_Z: f32 = 20.0;
/// Don't allow short walls...
const MINIMUM_WALL_LENGTH: f32 = 0.2500;
/// The wall's model goes from -16 to 16
const WALL_MODEL_LENGTH: f32 = 32.0;
/// What's farther away is at one of the ends of the wall's model
const WALL_MODEL_END: f32 = 15.90;
const MAX_WALL_MODEL_VERTEX: usize = 128;
const MAX_WALL_END: usize = 128;
/// Square of the actual distance...
const WALL_END_DISTANCE_TOLERANCE: f32 = 100.0;

// A vertex has its position, its normal, how bright it is and its light
const VERTEX_SIZE: u32 = 26;
const VERTEX_NORMAL: u32 = 12;
const VERTEX_BRIGHTNESS: u32 = 24;
const VERTEX_LIGHT: u32 = 25;

// A texture vertex has the same, but its position is in the texture
const TEX_VERTEX_SIZE: u32 = 22;
const TEX_VERTEX_NORMAL: u32 = 8;
const TEX_VERTEX_BRIGHTNESS: u32 = 20;
const TEX_VERTEX_LIGHT: u32 = 21;

// A triangle before it's part of a strip, for `ddd_create_strip()`.  First comes the number of neighbors.
const TRIANGLE_SIZE: u32 = 32;
const TRIANGLE_NEIGHBORS: u32 = 2;
const TRIANGLE_VERTICES: u32 = 18;
const TRIANGLE_TEX_VERTICES: u32 = 24;
const TRIANGLE_USED: u32 = 31;
const MAX_NEIGHBOR: u16 = 8;
const NO_NEIGHBOR: u16 = 65535;

/// What to build a room from.
#[derive(Clone, Copy)]
pub struct RoomPlan {
    pub srf_file: Ptr,
    /// The .DDD file of the walls and doors
    pub wall_file: Ptr,
    pub rotation: u16,
    /// Which walls have a door, 5 bytes.  Every possible door is there if it's NULL.
    pub door_walls: Ptr,
    /// One bit for each character that doesn't come back, 8 bytes.  May be NULL.
    pub defeated_objects: Ptr,
    pub seed: u16,
    pub object_group: u16,
}

/// A room that's being built.
struct RoomBuild {
    plan: RoomPlan,
    /// Which room of the Forest it is
    forest: Option<usize>,
    fortress_cutaway: bool,
    tower_boundary_cutaway: bool,
    fortress_wall_parts: Vec<(u16, super::wizard_visibility::TriangleKey)>,
    buffer: Ptr,
    /// Where the next data goes
    write: Ptr,
    vertices: Ptr,
    num_vertex: u16,
    tex_vertices: Ptr,
    num_tex_vertex: u16,
    /// These are replaced by the strips
    triangles: Ptr,
    num_triangle: u16,
    textures: Ptr,
}

/// One of the models of a .DDD file.
struct RoomModel {
    scale: f32,
    vertices: Ptr,
    num_vertex: u16,
    tex_vertices: Ptr,
    num_tex_vertex: u16,
    textures: Vec<ModelTexture>,
    /// Where the next model of the file starts
    end: Ptr,
}

struct ModelTexture {
    number: usize,
    flags: u8,
    triangles: Ptr,
    num_triangle: u16,
}

struct ModelTriangle {
    vertices: [u16; 3],
    tex_vertices: [u16; 3],
}

/// A model that's one of the objects of the room.
struct RoomObject {
    model: RoomModel,
    place: RoomPlace,
    /// The room's texture for each one of the model
    textures: [u8; 4],
}

/// An exterior wall, between two vertices of the floor.
struct Wall {
    number: u16,
    num_wall: u16,
    from: [f32; 3],
    to: [f32; 3],
    length: f32,
    normal: [f32; 3],
    model: RoomModel,
    /// Where the texture starts, and its size.  It fits all the way around the room.
    texture_offset: f32,
    texture_scale: f32,
}

/// A vertex at the end of a wall, that should be shared with the wall beside it.
struct WallEnd {
    vertex: u16,
    wall: u16,
    model_xyz: [f32; 3],
}

/// Which vertex of the room a vertex of the wall's model is.
#[derive(Clone, Copy, Default)]
struct WallVertex {
    vertex: u16,
    /// 0 is where the wall starts, and 1 is where it ends
    percent: f32,
}

fn minus(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[X] - b[X], a[Y] - b[Y], a[Z] - b[Z]]
}

fn dot([ax, ay, az]: [f32; 3], [bx, by, bz]: [f32; 3]) -> f32 {
    ax * bx + ay * by + az * bz
}

fn cross([ax, ay, az]: [f32; 3], [bx, by, bz]: [f32; 3]) -> [f32; 3] {
    [ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx]
}

fn length(vector: [f32; 3]) -> f32 {
    sqrt(dot(vector, vector))
}

/// Makes the vector 1 long, if it isn't too short.
fn unit(vector: [f32; 3]) -> [f32; 3] {
    let length = length(vector);
    if length > 0.0001 {
        vector.map(|i| i / length)
    } else {
        vector
    }
}

impl Game {
    /// This function converts a .SRF room file into something useable in the game...  It goes into the
    /// roombuffer, and the characters and particles of the room are spawned.
    pub fn room_uncompress(&mut self, plan: RoomPlan) {
        self.room_uncompress_mode(plan, true);
    }

    pub(crate) fn room_uncompress_view(&mut self, plan: RoomPlan) {
        self.room_uncompress_mode(plan, false);
    }

    fn room_uncompress_mode(&mut self, plan: RoomPlan, spawn_objects: bool) {
        // The dice of the game shouldn't depend on the room
        let old_random = self.random.next_random;

        let buffer = self.common.roombuffer;
        let mine = self.sdf_find_filetype("MINESTN0", SDF_FILE_IS_SRF);
        let textures = self.room_plan_part(plan, SRF_TEXTURE_OFFSET);
        let fortress_cutaway = mine != NULL && self.sdf_index_get_data(mine) == plan.srf_file
            && self.sdf_read_unsigned_short(self.room_plan_part(plan, SRF_VERTEX_OFFSET))
                == super::fortress_visibility::SOURCE_VERTICES
            && self.mem.slice(textures + 32 + 18 * 8, 8) == b"MPZVEIN\0"
            && self.mem.slice(textures + 32 + 29 * 8, 8) == b"MPZSHOR\0"
            && self.mem.slice(textures + 32 + 6 * 8, 8) == b"MPZPAVE\0";
        let tower_boundary_cutaway = tower_cutaway::known_room(self, plan.srf_file);
        let mut build = RoomBuild {
            plan,
            forest: self.forest_room_number(plan.srf_file),
            fortress_cutaway,
            tower_boundary_cutaway,
            fortress_wall_parts: vec![],
            buffer,
            write: buffer + 96,
            vertices: NULL,
            num_vertex: 0,
            tex_vertices: NULL,
            num_tex_vertex: 0,
            triangles: NULL,
            num_triangle: 0,
            textures: NULL,
        };
        self.room_build_header(&build);
        self.room_build_vertices(&mut build);
        self.room_build_tex_vertices(&mut build);
        self.room_build_triangles(&mut build);
        self.room.castle_portals = self.castle_portals_for_room(plan);
        self.room_build_neighbors(&build);
        self.room_build_normals(&build);
        self.room_build_light(&build);
        // These rooms have authored sandstone openings. The original CDOOR
        // remains the transition actor; its open-door model is not drawn.
        self.room.desert_passages = (0..17)
            .map(|n| format!("DESERT{n:02}"))
            .chain(["DESTOWN0", "DESEXIT0", "DESSHRN0"].into_iter().map(str::to_owned))
            .any(|name| {
                let index = self.sdf_find_filetype(&name, SDF_FILE_IS_SRF);
                index != NULL && self.sdf_index_get_data(index) == plan.srf_file
            });
        let approach = self.sdf_find_filetype("WIZAPP0", SDF_FILE_IS_SRF);
        self.room.wizard_approach_portals = approach != NULL && self.sdf_index_get_data(approach) == plan.srf_file;
        let final_arena = self.sdf_find_filetype("WIZBOSS1", SDF_FILE_IS_SRF);
        self.room.wizard_abyss_portal = final_arena != NULL && self.sdf_index_get_data(final_arena) == plan.srf_file;
        self.room.wizard_abyss_images = if self.room.wizard_abyss_portal {
            std::array::from_fn(|frame| {
                let file = self.sdf_find_filetype(format!("WTAP{frame:03}"), SDF_FILE_IS_RGB);
                if file == NULL {
                    0
                } else {
                    self.mem.u32(self.sdf_index_get_data(file) + 2)
                }
            })
        } else {
            [0; 32]
        };
        self.room.forest = build.forest.map(|number| {
            let num_vertex = self.mem.u16(build.vertices - 2);
            self.forest_look_new(number, plan.srf_file, plan.door_walls, build.vertices, num_vertex, plan.rotation)
        });
        self.room_build_strips(&mut build);
        self.room_build_textures(&mut build);
        let mine = self.sdf_find_filetype("MINESTN0", SDF_FILE_IS_SRF);
        let fortress = mine != NULL && self.sdf_index_get_data(mine) == plan.srf_file;
        let tower = [
            "WIZAPP0", "WIZTWN0", "WIZSCR00", "WIZLAB00", "WIZRUN00", "WIZBOSS0", "WIZCITY0", "WIZARC00", "WIZAVY00",
            "WIZREL00", "WIZAST00", "WIZBOSS1", "MINESTN0",
        ]
        .iter()
        .any(|name| {
            let file = self.sdf_find_filetype(name, SDF_FILE_IS_SRF);
            file != NULL && self.sdf_index_get_data(file) == plan.srf_file
        });
        let oasis = self.sdf_find_filetype("DESTOWN0", SDF_FILE_IS_SRF);
        let oasis = oasis != NULL && self.sdf_index_get_data(oasis) == plan.srf_file;
        let detailed_desert = self.sdf_find_filetype("DESERT15", SDF_FILE_IS_SRF);
        let common_desert_gate = self.room.desert_passages && !oasis
            && (detailed_desert == NULL || self.sdf_index_get_data(detailed_desert) != plan.srf_file);
        let throne_file = self.sdf_find_filetype("ABYSSF0", SDF_FILE_IS_SRF);
        let hollow_throne = throne_file != NULL && self.sdf_index_get_data(throne_file) == plan.srf_file;
        self.room.wizard_camera = if tower || oasis || common_desert_gate || hollow_throne {
            let visible = self.room_tagged_triangles(
                &build,
                ROOM_TEXTURE_FLAG_NODRAW | ROOM_TEXTURE_FLAG_ALPHATRANS | ROOM_TEXTURE_FLAG_PAPERDOLL,
            );
            let mut components = if build.fortress_cutaway {
                super::fortress_visibility::components(&visible, &build.fortress_wall_parts, |id| {
                    self.mem.floats::<3>(build.vertices + u32::from(id) * VERTEX_SIZE)
                })
            } else if oasis || common_desert_gate {
                self.desert_cutaway_components(&build, oasis)
            } else {
                vec![]
            };
            if build.tower_boundary_cutaway {
                components.extend(tower_cutaway::for_room(self, plan.srf_file));
                components.extend(tower_cutaway::generated_components(&build.fortress_wall_parts));
            }
            if hollow_throne {
                components.extend(self.hollow_throne_cutaway_components(&build));
            }
            let linked_keys: std::collections::HashSet<_> = components.iter().flatten().copied().collect();
            let corners = visible.into_iter()
                .filter(|&(texture, tri)| {
                    if linked_keys.contains(&crate::world::wizard_visibility::triangle_key(tri)) {
                        return true;
                    }
                    // The Fortress cutaway is only the exact outside boundary.
                    // Generic coplanar fallback used to erase independent lift
                    // and interior building faces while their shadows remained.
                    if fortress {
                        return false;
                    }
                    // Ordinary desert rooms cut only the authored arch, not the dunes or cliffs.
                    // In ABYSSF0, only the linked crown/wing architecture can disappear.
                    // Oasis is a closed authored boundary only; unrelated
                    // houses, pillars and interior props must never cut away.
                    if oasis || common_desert_gate || hollow_throne || build.tower_boundary_cutaway {
                        return false;
                    }
                    let flags = self.mem[build.textures + u32::from(texture) * 8 + 4];
                    crate::world::room::cutaway_material(flags)
                })
                .map(|(_, tri)| (tri, tri.map(|v| self.mem.floats::<3>(build.vertices + u32::from(v) * VERTEX_SIZE))));
            let mut cache = crate::world::wizard_visibility::TowerVisibility::new_cutaway(corners);
            cache.link_components(components);
            Some(cache)
        } else {
            None
        };
        self.room.city_camera = self.city_camera_obstacles(&build);
        self.room.dense_city = self.dense_city_cache(
            plan.srf_file,
            build.num_triangle,
            build.vertices,
            build.tex_vertices,
            build.triangles,
        );
        if self.room.forest.as_ref().is_some_and(|f| f.is_city()) {
            let rendered = self.room_strip_triangles(&build, ROOM_TEXTURE_FLAG_NODRAW);
            let count = self.mem.u16(build.vertices - 2) as usize;
            let strip_locations = self.room_strips(build.triangles);
            let strip_groups = self.forest_strip_groups(build.vertices, &strip_locations);
            let look = self.room.forest.as_mut().unwrap();
            look.set_visible_vertices(&rendered, count);
            look.strip_locations = strip_locations;
            look.strip_groups = strip_groups;
        }
        self.room.desert_backdrop = self.room.desert_passages
            || ["DESBOSS0", "DESBOSS1"].into_iter().any(|name| {
                let index = self.sdf_find_filetype(name, SDF_FILE_IS_SRF);
                index != NULL && self.sdf_index_get_data(index) == plan.srf_file
            });
        self.room.desert_strips = if self.room.desert_backdrop { self.room_strips(build.triangles) } else { vec![] };
        self.room.desert_contact_shadows = ["DESERT15", "DESTOWN0", "DESBOSS1"].into_iter().any(|name| {
            let index = self.sdf_find_filetype(name, SDF_FILE_IS_SRF);
            index != NULL && self.sdf_index_get_data(index) == plan.srf_file
        });
        self.room.forest_mesh = None;
        self.room.resident_volume = None;
        self.room_build_heightmap(&mut build);
        if self.room.forest.as_ref().is_some_and(|f| f.is_city()) {
            let floor = self.room_strip_triangles(&build, ROOM_TEXTURE_FLAG_NODRAW | ROOM_TEXTURE_FLAG_NOHEIGHT);
            self.forest_build_tree_shadows(build.vertices, &floor);
        }
        self.room_build_waypoints(&mut build);
        if spawn_objects { self.room_spawn_all(plan); }
        self.room_build_edge_lines(&mut build);

        self.random.next_random = old_random;
    }

    fn room_build_header(&mut self, build: &RoomBuild) {
        let (buffer, srf_file) = (build.buffer, build.plan.srf_file);

        // The name, which should have an end
        self.mem.copy(buffer, srf_file, 32);
        self.mem[buffer + 31] = 0;

        // Room flags, water type, water level and metal box item
        self.mem.copy(buffer + 32, srf_file + 32, 4);
        self.room.room_water_type = self.mem[srf_file + 33];
        self.room.room_water_level = self.mem[srf_file + 34] as f32 * 100.0 / 255.0 - 50.0;
        // The well stays dry until the party restores the shrine. The authored
        // floor and pool remain exactly the same; only the water is absent.
        let oasis = self.sdf_find_filetype("DESTOWN0", SDF_FILE_IS_SRF);
        if build.plan.door_walls != NULL
            && oasis != NULL
            && self.sdf_index_get_data(oasis) == srf_file
            && !self.desert_oasis_restored()
        {
            self.room.room_water_type = WATER_TYPE_SAND + 1;
            self.room.room_water_level = -50.0;
            self.mem[buffer + 33] = self.room.room_water_type;
            self.mem[buffer + 34] = 0;
        }
        // Its high byte is after the name, which is never that long
        self.room.room_metal_box_item = u16::from_le_bytes([self.mem[srf_file + 35], self.mem[srf_file + 31]]);
        self.water_drown_delay_setup();

        // The 4 monster types...  0 is the default, which is another random monster for each room...
        for i in 36..40 {
            self.mem[buffer + i] = match self.mem[srf_file + i] {
                0 => self.random_number().max(1),
                monster => monster - 1,
            };
        }
    }

    /// Authored architecture only. The cache uses real rotated room triangles,
    /// not gameplay colliders or approximate solid boxes. Match named source
    /// materials and the building districts; exclude border/cutaway triangles
    /// and small props, leaves, signs, glass, doors, roads and terrain.
    fn city_camera_obstacles(&self, build: &RoomBuild) -> Option<super::wizard_visibility::TowerVisibility> {
        use super::wizard_visibility::TowerVisibility;
        let city = ["TOWN000", "ELFTWN0", "CAVESTN0", "DESTOWN0", "MINESTN0", "WIZCITY0"]
            .iter().position(|name| {
                let file = self.sdf_find_filetype(name, SDF_FILE_IS_SRF);
                file != NULL && self.sdf_index_get_data(file) == build.plan.srf_file
            })?;
        // These are districts in source (unrotated) space, not camera volumes.
        // They reject perimeter towers and low decorative geometry while
        // preserving real openings and the shape of the individual buildings.
        let (materials, regions, floor): (&[(u8, &str, bool)], &[[f32; 4]], f32) = match city {
            0 => (&[(3,"MPKCMIX",true),(9,"MPKCLIME",true),(11,"MPKCBASE",false),
                    (16,"MPKCOAK",true),(19,"MPKCROOF",true),(23,"MPKCIRON",true)],
                  &[[-66.,-44.,-44.,31.],[-44.,-24.,-44.,-15.],[-26.,12.,-75.,-45.],
                    [19.,42.,-58.,-33.],[-25.,8.,39.,75.],[58.,74.,14.,32.],[-76.,-60.,-6.,31.]], 0.),
            1 => (&[(3,"MPFIVOR",false),(4,"MPFMOSS",false),(6,"MPFROOF",true)],
                  &[[-47.,43.,-46.,49.]], 0.),
            2 => (&[(3,"MPZPAVE",true),(8,"MPZPAVE",true),(9,"MPZWOOD",false),
                    (10,"MPZIRON",true),(13,"MPZJADE",false),(18,"MPZGILT",true),(26,"MPZCOPR",true)],
                  &[[-51.,51.,-46.,46.]], 0.3),
            3 => (&[(13,"MPZLIME",false),(14,"MPZLIME",true),(15,"MPZDSUN",true),(16,"MPZJADE",true)],
                  &[[-47.,48.,-20.,83.]], 0.),
            4 => (&[(6,"MPZPAVE",true),(7,"MPZSTAR",true),(8,"MPZCOAL",true),
                    (9,"MPZDSUN",true),(21,"MPZPAVE",true),(24,"MPZEDGE",false)],
                  &[[-41.,52.,-43.,47.]], -14.55),
            _ => (&[(1,"MPZWOOD",false),(2,"MPZARC",false),(3,"MPZPAVE",true),
                    (7,"MPZWINE",false),(16,"MPZVIO",false),(17,"MPZVIO",false),(18,"MPZROOF",true)],
                  &[[-67.,68.,-52.,49.]], -8.),
        };
        let source = self.room_plan_part(build.plan, SRF_VERTEX_OFFSET);
        let source_count = self.sdf_read_unsigned_short(source);
        let textures = self.room_plan_part(build.plan, SRF_TEXTURE_OFFSET);
        let mut read = self.room_plan_part(build.plan, SRF_TRIANGLE_OFFSET);
        let mut result = vec![];
        for slot in 0..MAX_ROOM_TEXTURE as u8 {
            let count = self.sdf_read_unsigned_short(read);
            read += 2;
            let texture = self.mem.slice(textures + 32 + u32::from(slot) * 8, 8);
            let selected = materials.iter().find(|&&(s, name, _)| {
                s == slot && texture.starts_with(name.as_bytes()) &&
                    (name.len() == 8 || texture[name.len()] == 0)
            });
            let flags = self.mem[textures + u32::from(slot)];
            if let Some(&(_, _, roofs)) = selected.filter(|_| flags & (ROOM_TEXTURE_FLAG_NODRAW |
                ROOM_TEXTURE_FLAG_ALPHATRANS | ROOM_TEXTURE_FLAG_PAPERDOLL) == 0)
            {
                for i in 0..u32::from(count) {
                    let ids = self.room_model_triangle(read + i * 12).vertices;
                    if ids.iter().any(|&v| v >= source_count)
                        || self.room.wizard_camera.as_ref().is_some_and(|cache| cache.is_linked_triangle(ids))
                    {
                        continue;
                    }
                    let p = ids.map(|v| self.srf_xyz(source + 2 + u32::from(v) * 6));
                    if !regions.iter().any(|r| p.iter().all(|v| v[0] >= r[0] && v[0] <= r[1]
                        && v[1] >= r[2] && v[1] <= r[3]))
                    {
                        continue;
                    }
                    let low: [f32; 3] = std::array::from_fn(|i| p.iter().map(|v| v[i]).fold(f32::INFINITY, f32::min));
                    let high: [f32; 3] = std::array::from_fn(|i| p.iter().map(|v| v[i]).fold(f32::NEG_INFINITY, f32::max));
                    let [dx,dy,dz] = minus(high, low);
                    let cross = cross(minus(p[1],p[0]), minus(p[2],p[0]));
                    let area2 = length(cross);
                    if area2 < 4.0 || high[2] < floor + 3.5 {
                        continue; // Never turn small decorative trim into an invisible camera wall.
                    }
                    let wall = dz >= 2.5 && dx.max(dy) >= 2.5 && cross[2].abs() / area2 < 0.85;
                    let roof = roofs && low[2] > floor + 5.0 && dx >= 2.5 && dy >= 2.5;
                    if wall || roof {
                        result.push(ids.map(|v| self.mem.floats::<3>(build.vertices + u32::from(v) * VERTEX_SIZE)));
                    }
                }
            }
            read += u32::from(count) * 12;
        }
        (!result.is_empty()).then(|| TowerVisibility::new(result))
    }

    /// The next data is one of the parts that the header knows of.
    fn room_build_start(&mut self, build: &RoomBuild, offset: u32) {
        self.mem.set_u32(build.buffer + offset, build.write - build.buffer);
    }

    /// Where a part of the room's file is.
    fn room_plan_part(&self, plan: RoomPlan, offset: u32) -> Ptr {
        plan.srf_file + self.sdf_read_unsigned_int(plan.srf_file + offset)
    }
}

// ---- vertices and triangles

impl Game {
    /// The Cave transition's two rock jambs are four distinct slot-28
    /// components. Their inner surfaces intrude into the 12.2ft black
    /// opening. Widen the visible and physical corridor together, leaving
    /// the exterior rock edge, z, y, UV, graph and fallback asset unchanged.
    fn forest_cave_jambs(&self, build: &RoomBuild) -> Option<[(u16, u16, f32, f32); 4]> {
        if build.forest != Some(17) || build.plan.door_walls==NULL
            || !self.mem.slice(build.plan.door_walls,5).contains(&31) {return None;}
        let source=self.room_plan_part(build.plan,SRF_VERTEX_OFFSET);
        if self.sdf_read_unsigned_short(source)!=18662 {return None;}
        let ranges=[(13099u16,13120u16),(13121,13142),(13157,13178),(13179,13200)];
        let mut counts=[0u16;4];
        let mut seen=[[false;22];4];
        let mut read=self.room_plan_part(build.plan,SRF_TRIANGLE_OFFSET);
        // Verify all four exact isolated rock components before deforming:
        // 22 vertices and 35 faces each, exclusively in native material28.
        for slot in 0..MAX_ROOM_TEXTURE {
            let n=self.sdf_read_unsigned_short(read);
            for i in 0..u32::from(n) {
                let ids=[0,4,8].map(|k|self.sdf_read_unsigned_short(read+2+i*12+k));
                for (j,&(first,last)) in ranges.iter().enumerate() {
                    let inside=ids.map(|id| id>=first && id<=last);
                    if inside.iter().any(|&yes|yes) {
                        if slot!=28 || !inside.iter().all(|&yes|yes) {return None;}
                        counts[j]+=1;
                        for id in ids {seen[j][usize::from(id-first)]=true;}
                    }
                }
            }
            read+=2+u32::from(n)*12;
        }
        if counts!=[35;4] || seen.iter().flatten().any(|&yes|!yes) {return None;}
        let mut result=[(0,0,0.0,0.0);4];
        for (j,(first,last)) in ranges.into_iter().enumerate() {
            let mut inner=f32::INFINITY;
            let mut outer=0.0f32;
            for i in first..=last {
                let [x,y,z]=self.srf_xyz(source+2+u32::from(i)*6);
                if y<25.0 || y>36.0 || z<0.0 || z>13.0 ||
                    (j<2 && x<0.0) || (j>=2 && x>0.0) {return None;}
                inner=inner.min(x.abs());
                outer=outer.max(x.abs());
            }
            if inner>=6.15 || outer<10.0 || outer>15.0 {return None;}
            result[j]=(first,last,inner,outer);
        }
        Some(result)
    }

    fn room_build_vertices(&mut self, build: &mut RoomBuild) {
        self.room_build_start(build, SRF_VERTEX_OFFSET);
        // How many there are comes first
        build.write += 2;
        build.vertices = build.write;

        let read = self.room_plan_part(build.plan, SRF_VERTEX_OFFSET);
        let place = RoomPlace::new([0.0; 3], build.plan.rotation);
        let cave_jambs=self.forest_cave_jambs(build);
        for i in 0..self.sdf_read_unsigned_short(read) as u32 {
            let [mut x, y, z] = self.srf_xyz(read + 2 + i * 6);
            if let Some((_,_,inner,outer))=cave_jambs.as_ref().and_then(|jambs|
                jambs.iter().find(|&&(first,last,_,_)|i>=u32::from(first)&&i<=u32::from(last))) {
                // Affine compression preserves the actual rock shape and
                // outer edge. The new innermost edge 6.15ft is outside the
                // source portal's 6.109ft half-width, with no hidden wall.
                let amount=(x.abs()-inner)/(outer-inner);
                x=x.signum()*(6.15+amount*(outer-6.15));
            }
            let [x, y] = place.turn([x, y]);
            self.room_build_vertex(build, [x, y, z], 255);
        }
        let mut ends = vec![];
        for wall in self.room_walls(build) {
            self.room_build_wall_vertices(build, &wall, &mut ends, true);
        }
        for object in self.room_objects(build.plan) {
            for i in 0..object.model.num_vertex {
                let xyz = object.place.apply(self.room_model_vertex(&object.model, i));
                self.room_build_vertex(build, xyz, 255);
            }
        }
        self.mem.set_u16(build.vertices - 2, build.num_vertex);
    }

    fn room_build_tex_vertices(&mut self, build: &mut RoomBuild) {
        self.room_build_start(build, SRF_TEX_VERTEX_OFFSET);
        build.write += 2;
        build.tex_vertices = build.write;

        let read = self.room_plan_part(build.plan, SRF_TEX_VERTEX_OFFSET);
        let num_tex_vertex = self.sdf_read_unsigned_short(read);
        self.room_build_tex_vertex_list(build, read + 2, num_tex_vertex);
        for wall in self.room_walls(build) {
            // Their positions are changed later, with the triangles
            self.room_build_tex_vertex_list(build, wall.model.tex_vertices, wall.model.num_tex_vertex);
        }
        for object in self.room_objects(build.plan) {
            self.room_build_tex_vertex_list(build, object.model.tex_vertices, object.model.num_tex_vertex);
        }
        self.mem.set_u16(build.tex_vertices - 2, build.num_tex_vertex);
    }

    /// Returns the authored passage vertex range and which of those gates
    /// actually have a neighbor in this particular generated layout.
    fn desert_passage_visibility(&self, build: &RoomBuild) -> Option<(u16, Vec<bool>)> {
        if build.plan.door_walls == NULL {
            return None; // Authoring preview shows every potential gate.
        }
        let matches_room = |name: &str| {
            let index = self.sdf_find_filetype(name, SDF_FILE_IS_SRF);
            index != NULL && self.sdf_index_get_data(index) == build.plan.srf_file
        };
        let detailed = matches_room("DESERT15");
        let common = (0..17)
            .filter(|&n| n != 15)
            .map(|n| format!("DESERT{n:02}"))
            .chain(["DESSHRN0", "DESEXIT0"].into_iter().map(str::to_owned))
            .any(|name| matches_room(&name));
        if !detailed && !common {
            return None;
        }
        let walls = self.room_plan_part(build.plan, SRF_EXTERIOR_WALL_OFFSET);
        let count = self.sdf_read_unsigned_short(walls);
        let connected = self.mem.slice(build.plan.door_walls, 5);
        let visible: Vec<_> = (0..count)
            .filter(|&wall| self.mem[walls + 4 + wall as u32 * 3] & 15 == 5)
            .map(|wall| connected.iter().any(|&used| used as u16 == wall))
            .collect();
        // The detailed room's original approved gate ranges predate its other
        // decorative meshes. The common rooms append exactly 48 vertices per gate.
        let first = if detailed {
            21700
        } else {
            let num_vertex = self.sdf_read_unsigned_short(self.room_plan_part(build.plan, SRF_VERTEX_OFFSET));
            num_vertex.checked_sub((visible.len() * 48) as u16)?
        };
        Some((first, visible))
    }

    /// ABYSSF0's north crown is one multi-layer sculpted composition.
    /// Its six separate wing pillars can be cut independently; the other
    /// six perimeter decorations and the arena floor are not candidates.
    fn hollow_throne_cutaway_components(&self, build: &RoomBuild) -> Vec<Vec<[u16; 3]>> {
        use crate::world::wizard_visibility::triangle_key;
        let vertices = self.room_plan_part(build.plan, SRF_VERTEX_OFFSET);
        let textures = self.room_plan_part(build.plan, SRF_TEXTURE_OFFSET);
        // Fail closed if the authored asset changes, rather than assigning
        // old source vertex IDs to a different room's geometry.
        if self.sdf_read_unsigned_short(vertices) != 1836
            || self.mem.slice(textures + 32 + 8 * 8, 8) != b"MPA11ROC"
            || self.mem.slice(textures + 32 + 9 * 8, 8) != b"MPA03EST"
            || self.mem.slice(textures + 32 + 10 * 8, 8) != b"MPHKCROW"
            || self.mem.slice(textures + 32 + 11 * 8, 8) != b"MPHKSEAL"
            || !(8..=11).all(|slot| self.mem[textures + slot] == 2)
        {
            return vec![];
        }
        let mut result = vec![vec![]; 7];
        let mut read = self.room_plan_part(build.plan, SRF_TRIANGLE_OFFSET);
        for slot in 0..MAX_ROOM_TEXTURE {
            let count = self.sdf_read_unsigned_short(read);
            read += 2;
            for _ in 0..count {
                let tri = triangle_key(self.room_model_triangle(read).vertices);
                read += 12;
                if !matches!(slot, 8 | 9 | 10 | 11) {
                    continue;
                }
                let core = tri.iter().all(|&v| matches!(v, 1307..=1490 | 1551..=1734 | 1795..=1835));
                if core {
                    result[0].push(tri);
                    continue;
                }
                for (i, first) in [1491, 1511, 1531, 1735, 1755, 1775].into_iter().enumerate() {
                    if tri.iter().all(|v| (first..=first+19).contains(v)) {
                        result[i+1].push(tri);
                    }
                }
            }
        }
        if result[0].len() != 656 || result[1..].iter().any(|group| group.len() != 34) {
            return vec![];
        }
        result
    }

    /// Authored gate parts have independent texture flags. Group the actual
    /// source vertices (unchanged by room rotation), never nearby shop masks.
    fn desert_cutaway_components(&self, build: &RoomBuild, oasis: bool) -> Vec<Vec<[u16; 3]>> {
        use crate::world::wizard_visibility::triangle_key;
        let vertex_count = self.sdf_read_unsigned_short(self.room_plan_part(build.plan, SRF_VERTEX_OFFSET));
        let mut result = vec![];
        let mut read = self.room_plan_part(build.plan, SRF_TRIANGLE_OFFSET);
        if oasis {
            // Oasis retains its physical source geometry but draws the 67
            // inward-facing wall planes only. Former caps remain in NODRAW
            // slot5; the south gate retains all 79 authored faces.
            if vertex_count != 10012 {
                return result;
            }
            let (mut walls, mut caps, mut gate) = (vec![], vec![], vec![]);
            for slot in 0..MAX_ROOM_TEXTURE {
                let count = self.sdf_read_unsigned_short(read);
                read += 2;
                for _ in 0..count {
                    let tri = triangle_key(self.room_model_triangle(read).vertices);
                    read += 12;
                    if tri.iter().all(|id| (9303..=9506).contains(id)) {
                        if slot == 21 {
                            walls.push(tri);
                        } else if slot == 5 {
                            caps.push(tri);
                        }
                    } else if matches!(slot, 14 | 15 | 25 | 26 | 28 | 29)
                        && tri.iter().all(|id| (9507..=9579).contains(id))
                    {
                        gate.push(tri);
                    }
                }
            }
            if walls.len() == 134 && caps.len() == 134 {
                for (wall, cap) in walls.chunks_exact(2).zip(caps.chunks_exact(2)) {
                    let side: std::collections::HashSet<_> = wall.iter().flatten().copied().collect();
                    let top: std::collections::HashSet<_> = cap.iter().flatten().copied().collect();
                    if side.intersection(&top).count() == 2 {
                        result.push(wall.to_vec());
                    }
                }
            }
            if gate.len() == 79 {
                result.push(gate);
            }
            return result;
        }
        // The common rooms append exactly 48 vertices per potential passage.
        // Only actual strip triangles of active passages can start a cutaway.
        let walls = self.room_plan_part(build.plan, SRF_EXTERIOR_WALL_OFFSET);
        let count = self.sdf_read_unsigned_short(walls);
        let gate_count = (0..count).filter(|&wall| self.mem[walls + 4 + u32::from(wall) * 3] & 15 == 5).count();
        let Some(first) = vertex_count.checked_sub((gate_count * 48) as u16) else {
            return result;
        };
        let texture = self.room_plan_part(build.plan, SRF_TEXTURE_OFFSET);
        if self.mem.slice(texture + 32 + 18 * 8, 8) != b"DSCLIF\0\0" {
            return result;
        }
        result = vec![vec![]; gate_count];
        for slot in 0..MAX_ROOM_TEXTURE {
            let count = self.sdf_read_unsigned_short(read);
            read += 2;
            for _ in 0..count {
                let tri = triangle_key(self.room_model_triangle(read).vertices);
                read += 12;
                if !matches!(slot, 18 | 20 | 21 | 24 | 27) {
                    continue;
                }
                let own = tri.map(|v| v.checked_sub(first).map(|v| usize::from(v / 48)));
                let Some(gate) = own.iter().flatten().next().copied() else {
                    continue;
                };
                if own.iter().flatten().all(|&id| id == gate)
                    && (slot == 18 || own.iter().all(Option::is_some))
                {
                    if let Some(group) = result.get_mut(gate) {
                        group.push(tri);
                    }
                }
            }
        }
        result.retain(|group| group.len() == 71);
        result
    }

    fn room_build_triangles(&mut self, build: &mut RoomBuild) {
        self.room_build_start(build, SRF_TRIANGLE_OFFSET);
        build.write += 2;
        build.triangles = build.write;

        let passages = self.desert_passage_visibility(build);
        let room_textures = self.room_plan_part(build.plan, SRF_TEXTURE_OFFSET);
        let authored_perimeter = self.mem[room_textures + 18]
            == ROOM_TEXTURE_FLAG_NOLINE | ROOM_TEXTURE_FLAG_NOHEIGHT | ROOM_TEXTURE_FLAG_NOSHADOW
            && self.mem.slice(room_textures + 32 + 18 * 8, 8) == b"DSCLIF\0\0";
        let mut read = self.room_plan_part(build.plan, SRF_TRIANGLE_OFFSET);
        for texture in 0..MAX_ROOM_TEXTURE as u8 {
            let num_triangle = self.sdf_read_unsigned_short(read);
            read += 2;
            for _ in 0..num_triangle {
                let ModelTriangle { vertices, tex_vertices } = self.room_model_triangle(read);
                // Native solid walls close unused connections. Do not draw an
                // illusory black entrance in front of that generated solid wall.
                let visible = passages.as_ref().is_none_or(|(first, gates)| {
                    let group = vertices.map(|vertex| vertex.checked_sub(*first).map(|v| v / 48));
                    // The small joining faces share one or two portal vertices
                    // and the existing wall endpoints. Unused passages keep
                    // their native solid wall, without a floating rock shoulder.
                    if texture == 18 && authored_perimeter {
                        if let Some(gate) = group.iter().flatten().next() {
                            if group.iter().flatten().all(|g| g == gate) {
                                return gates.get(*gate as usize).copied().unwrap_or(true);
                            }
                        }
                        return true;
                    }
                    if ![20, 21, 24, 27].contains(&texture) {
                        return true;
                    }
                    if let Some(gate) = group[0] {
                        if group.iter().all(|&g| g == Some(gate)) {
                            return gates.get(gate as usize).copied().unwrap_or(true);
                        }
                    }
                    true
                });
                if visible {
                    self.room_build_triangle(build, vertices, tex_vertices, texture);
                }
                read += 12;
            }
        }

        // Counts the vertices of the walls and objects again, to know which ones each of them has
        build.num_vertex = self.sdf_read_unsigned_short(self.room_plan_part(build.plan, SRF_VERTEX_OFFSET));
        build.num_tex_vertex = self.sdf_read_unsigned_short(self.room_plan_part(build.plan, SRF_TEX_VERTEX_OFFSET));
        let mut ends = vec![];
        for wall in self.room_walls(build) {
            let vertices = self.room_build_wall_vertices(build, &wall, &mut ends, false);
            self.room_build_wall_triangles(build, &wall, vertices);
            build.num_tex_vertex += wall.model.num_tex_vertex;
        }
        for object in self.room_objects(build.plan) {
            for texture in &object.model.textures {
                for i in 0..texture.num_triangle as u32 {
                    let triangle = self.room_model_triangle(texture.triangles + i * 12);
                    let vertices = triangle.vertices.map(|vertex| vertex + build.num_vertex);
                    let tex_vertices = triangle.tex_vertices.map(|vertex| vertex + build.num_tex_vertex);
                    self.room_build_triangle(build, vertices, tex_vertices, object.textures[texture.number]);
                }
            }
            build.num_vertex += object.model.num_vertex;
            build.num_tex_vertex += object.model.num_tex_vertex;
        }
        self.mem.set_u16(build.triangles - 2, build.num_triangle);
    }

    fn room_build_vertex(&mut self, build: &mut RoomBuild, [x, y, z]: [f32; 3], brightness: u8) {
        self.mem.set_floats(build.write, &[x, y, z, 0.0, 0.0, 0.0]);
        self.mem[build.write + VERTEX_BRIGHTNESS] = brightness;
        self.mem[build.write + VERTEX_LIGHT] = brightness;
        build.write += VERTEX_SIZE;
        build.num_vertex += 1;
    }

    /// Copies texture vertices from a file.
    fn room_build_tex_vertex_list(&mut self, build: &mut RoomBuild, read: Ptr, num_tex_vertex: u16) {
        for i in 0..num_tex_vertex as u32 {
            let [x, y] = self.srf_xy(read + i * 4);
            self.mem.set_floats(build.write, &[x, y, 0.0, 0.0, 0.0]);
            self.mem[build.write + TEX_VERTEX_BRIGHTNESS] = 255;
            self.mem[build.write + TEX_VERTEX_LIGHT] = 0;
            build.write += TEX_VERTEX_SIZE;
            build.num_tex_vertex += 1;
        }
    }

    fn room_build_triangle(&mut self, build: &mut RoomBuild, vertices: [u16; 3], tex_vertices: [u16; 3], texture: u8) {
        let [a, b, c] = vertices;
        let [ta, tb, tc] = tex_vertices;
        let mut values = [NO_NEIGHBOR; 15];
        values[0] = 0; // Number of neighbors
        values[9..].copy_from_slice(&[a, b, c, ta, tb, tc]);
        for value in values {
            self.mem.set_u16(build.write, value);
            build.write += 2;
        }
        self.mem[build.write] = texture;
        self.mem[build.write + 1] = 0; // Not used in a strip yet
        build.write += 2;
        build.num_triangle += 1;
    }
}

// ---- models

impl Game {
    /// Finds one of the models of a .DDD file.
    fn room_find_model(&self, file: Ptr, number: u8) -> Option<RoomModel> {
        let scale = self.sdf_read_unsigned_short(file) as f32 / DDD_SCALE_WEIGHT;
        let flags = self.sdf_read_unsigned_short(file + 2);
        if number >= self.mem[file + 5] {
            return None;
        }
        let has_external_bones = flags & DDD_EXTERNAL_BONE_FRAMES != 0;
        let mut model = self.room_read_model(file + if has_external_bones { 20 } else { 12 }, scale);
        for _ in 0..number {
            model = self.room_read_model(model.end, scale);
        }
        Some(model)
    }

    fn room_read_model(&self, read: Ptr, scale: f32) -> RoomModel {
        let [num_vertex, num_tex_vertex, num_joint, num_bone] =
            [0, 2, 4, 6].map(|i| self.sdf_read_unsigned_short(read + i));
        let vertices = read + 8;
        let tex_vertices = vertices + num_vertex as u32 * 9;
        let mut end = tex_vertices + num_tex_vertex as u32 * 4;
        let mut textures = vec![];
        for number in 0..MAX_DDD_TEXTURE as usize {
            if self.mem[end] == 0 {
                // This texture is off
                end += 1;
            } else {
                let num_triangle = self.sdf_read_unsigned_short(end + 3);
                textures.push(ModelTexture { number, flags: self.mem[end + 1], triangles: end + 5, num_triangle });
                end += 5 + num_triangle as u32 * 12;
            }
        }
        end += num_joint as u32 + num_bone as u32 * 5;
        RoomModel { scale, vertices, num_vertex, tex_vertices, num_tex_vertex, textures, end }
    }

    fn room_model_vertex(&self, model: &RoomModel, number: u16) -> [f32; 3] {
        let read = model.vertices + number as u32 * 9;
        [0, 2, 4].map(|i| self.sdf_read_unsigned_short(read + i) as i16 as f32 * model.scale)
    }

    /// The rooms have their triangles like this too.
    fn room_model_triangle(&self, read: Ptr) -> ModelTriangle {
        ModelTriangle {
            vertices: [0, 4, 8].map(|i| self.sdf_read_unsigned_short(read + i)),
            tex_vertices: [2, 6, 10].map(|i| self.sdf_read_unsigned_short(read + i)),
        }
    }

    /// The objects of the room that are models (.DDD).  The other ones are characters and particles.
    fn room_objects(&mut self, plan: RoomPlan) -> Vec<RoomObject> {
        let mut objects = vec![];
        let mut read = self.room_plan_part(plan, SRF_OBJECT_GROUP_OFFSET);
        let num_group = self.sdf_read_unsigned_short(read);
        read += 2;
        if num_group == 0 {
            return objects;
        }
        for _ in 0..plan.object_group % num_group {
            read += 2 + self.sdf_read_unsigned_short(read) as u32 * 22;
        }

        let room = RoomPlace::new([0.0; 3], plan.rotation);
        let num_object = self.sdf_read_unsigned_short(read) as u32;
        for object in (0..num_object).map(|i| read + 2 + i * 22) {
            // Make sure that the filename has an end...
            self.mem[object + 12] = 0;
            let Some(name) = self.mem.cstr(object).strip_suffix(b".DDD") else {
                continue;
            };
            let index = self.sdf_find_filetype(name, SDF_FILE_IS_DDD);
            if index != NULL {
                if let Some(model) = self.room_find_model(self.sdf_index_get_data(index), 0) {
                    let xyz = room.apply(self.srf_xyz(object + 16));
                    let rotation = plan.rotation + ((self.mem[object + 15] as u16) << 8);
                    let [a, b] = [self.mem[object + 13], self.mem[object + 14]];
                    objects.push(RoomObject {
                        model,
                        place: RoomPlace::new(xyz, rotation),
                        textures: [a >> 4, a & 15, b >> 4, b & 15].map(|texture| 16 + texture),
                    });
                }
            }
        }
        objects
    }
}

// ---- walls

impl Wall {
    /// Where a vertex of the wall's model is in the room, and how far along the wall.
    fn place(&self, [x, y, z]: [f32; 3]) -> ([f32; 3], f32) {
        // Do special thing to keep the door size consistant despite length of wall segment...
        // Is the vertex in the middle area of the model (area used for door)?
        let x = if x > -8.10 && x < 8.10 { x * (WALL_MODEL_LENGTH / self.length) } else { x };
        let x = x + 16.0;
        let percent = x * (1.0 / WALL_MODEL_LENGTH);

        // High vertices in wall become our ceiling vertices...  The other ones are skewed according to the
        // start and stop positions of the wall...
        let floor_z = self.to[Z] * percent + self.from[Z] * (1.0 - percent);
        let z = if z > 15.90 { ROOM_CEILING_Z } else { z + floor_z };

        let [along_x, along_y, _] = minus(self.to, self.from).map(|i| i * (1.0 / WALL_MODEL_LENGTH));
        let x_in_room = x * along_x - y * self.normal[X] + self.from[X];
        let y_in_room = x * along_y - y * self.normal[Y] + self.from[Y];
        ([x_in_room, y_in_room, z], percent)
    }

    fn is_beside(&self, wall: u16) -> bool {
        let [this, wall, num_wall] = [self.number, wall, self.num_wall].map(|i| i as i32);
        wall == (this + 1) % num_wall || (wall + 1) % num_wall == this
    }
}

impl Game {
    /// Finds the exterior walls.  Their models depend on the doors.
    fn room_walls(&self, build: &RoomBuild) -> Vec<Wall> {
        let plan = build.plan;
        let read = self.room_plan_part(plan, SRF_EXTERIOR_WALL_OFFSET);
        let num_wall = self.sdf_read_unsigned_short(read);
        let num_vertex = self.sdf_read_unsigned_short(self.room_plan_part(plan, SRF_VERTEX_OFFSET));

        // Each wall ends at its own vertex, and starts at the one of the wall before
        let vertex_of = |i: u16| self.sdf_read_unsigned_short(read + 2 + i as u32 * 3);
        let ends: Vec<[u16; 2]> =
            (0..num_wall).map(|i| [vertex_of(if i > 0 { i - 1 } else { num_wall - 1 }), vertex_of(i)]).collect();
        let xyz = |vertex: u16| self.mem.floats::<3>(build.vertices + vertex as u32 * VERTEX_SIZE);
        let flat_length = |[from, to]: [u16; 2]| {
            let [x, y, _] = minus(xyz(to), xyz(from));
            length([x, y, 0.0])
        };

        // Makes the texture a bit smaller, so that it fits all the way around the room
        let mut perimeter = 0.1;
        for ends in &ends {
            perimeter += flat_length(*ends);
        }
        let num_repeat = ((perimeter * WALL_TEXTURE_SCALE) as i32 as u16 + 1) as f32;

        let mut walls = vec![];
        let mut distance = 0.0;
        for (number, [from, to]) in (0..num_wall).zip(ends) {
            let texture_offset = num_repeat * (distance / perimeter);
            let length = flat_length([from, to]);
            distance += length;

            if from >= num_vertex || to >= num_vertex {
                log!("ERROR:    Room_walls():  Invalid vertex ({} or {}) (num vertex is {})", to, from, num_vertex);
                continue;
            }
            // The castle already has a finished arch and approach here.
            let castle_gate = self.is_castle_town(plan.srf_file)
                && self.mem[read + 4 + number as u32 * 3] & 15 >= ROOM_WALL_FLAG_LOW_DOOR;
            let wizard_gate = [
                "WIZAPP0", "WIZTWN0", "WIZSCR00", "WIZLAB00", "WIZRUN00", "WIZBOSS0", "WIZCITY0", "WIZARC00",
                "WIZAVY00", "WIZREL00", "WIZAST00", "WIZBOSS1",
            ]
            .iter()
            .any(|name| {
                let file = self.sdf_find_filetype(name, SDF_FILE_IS_SRF);
                file != NULL && self.sdf_index_get_data(file) == plan.srf_file
            }) && self.mem[read + 4 + number as u32 * 3] & 15 >= ROOM_WALL_FLAG_LOW_DOOR;
            if length < MINIMUM_WALL_LENGTH
                || build.forest == Some(CITY) && CITY_GATES.contains(&number)
                || castle_gate
                || wizard_gate
            {
                continue;
            }
            let number_of_model = self.room_wall_model(plan, number, self.mem[read + 4 + number as u32 * 3]);
            let model = match self.room_find_model(plan.wall_file, number_of_model) {
                Some(model) if (model.num_vertex as usize) < MAX_WALL_MODEL_VERTEX => model,
                _ => {
                    log!("ERROR:    Room_walls():  Model {} is missing or too big", number_of_model);
                    continue;
                }
            };
            walls.push(Wall {
                number,
                num_wall,
                from: xyz(from),
                to: xyz(to),
                length,
                normal: unit(cross(minus(xyz(to), xyz(from)), [0.0, 0.0, 1.0])),
                model,
                texture_offset: texture_offset - texture_offset as i32 as u16 as f32,
                texture_scale: num_repeat / perimeter,
            });
        }
        walls
    }

    /// Which model of the wall file is used for a wall.
    fn room_wall_model(&self, plan: RoomPlan, wall: u16, flags: u8) -> u8 {
        let is_door = plan.door_walls == NULL || self.mem.slice(plan.door_walls, 5).iter().any(|i| *i as u16 == wall);
        match flags & 15 {
            ROOM_WALL_FLAG_LOW_NO_TRIM_WALL => 1,
            ROOM_WALL_FLAG_LOW_NO_WALL => 2,
            ROOM_WALL_FLAG_LOW_SECRET_DOOR if is_door => 4,
            ROOM_WALL_FLAG_LOW_DOOR.. if is_door => 3,
            _ => 0,
        }
    }

    /// Adds the vertices of a wall, or only counts them again if they aren't new.  The walls share the
    /// vertices at their ends, so `ends` has those that still wait for the wall beside them.
    fn room_build_wall_vertices(
        &mut self,
        build: &mut RoomBuild,
        wall: &Wall,
        ends: &mut Vec<WallEnd>,
        is_new: bool,
    ) -> [WallVertex; MAX_WALL_MODEL_VERTEX] {
        let mut vertices = [WallVertex::default(); MAX_WALL_MODEL_VERTEX];
        for i in 0..wall.model.num_vertex {
            let mut model_xyz = self.room_model_vertex(&wall.model, i);
            let is_end = model_xyz[X] < -WALL_MODEL_END || model_xyz[X] > WALL_MODEL_END;
            if is_end {
                model_xyz[X] = if model_xyz[X] < 0.0 { -16.0 } else { 16.0 };
            }
            let (xyz, percent) = wall.place(model_xyz);
            let shared = if is_end { self.room_find_wall_end(build, wall, ends, model_xyz, xyz) } else { None };
            let vertex = if let Some(end) = shared {
                let vertex = ends.remove(end).vertex;
                if is_new {
                    // Both walls meet in the middle
                    let data = build.vertices + vertex as u32 * VERTEX_SIZE;
                    let old_xyz = self.mem.floats::<3>(data);
                    self.mem.set_floats(data, &[X, Y, Z].map(|i| (old_xyz[i] + xyz[i]) * 0.5));
                }
                vertex
            } else {
                let vertex = build.num_vertex;
                if is_new {
                    // Fade out room exits...
                    let [_, y, _] = model_xyz;
                    let brightness = if y < -3.0 { (255.0 + (y + 3.0) * 32.0) as u8 } else { 255 };
                    self.room_build_vertex(build, xyz, brightness);
                } else {
                    build.num_vertex += 1;
                }
                if is_end && ends.len() < MAX_WALL_END {
                    ends.push(WallEnd { vertex, wall: wall.number, model_xyz });
                }
                vertex
            };
            vertices[i as usize] = WallVertex { vertex, percent };
        }
        vertices
    }

    /// Finds the vertex of a wall beside this one that's the same as this vertex.
    fn room_find_wall_end(
        &self,
        build: &RoomBuild,
        wall: &Wall,
        ends: &[WallEnd],
        model_xyz: [f32; 3],
        xyz: [f32; 3],
    ) -> Option<usize> {
        let mut best = None;
        let mut best_distance = WALL_END_DISTANCE_TOLERANCE;
        for (i, end) in ends.iter().enumerate() {
            if wall.is_beside(end.wall) {
                // It's at the same place of the model, but at the other end
                let [x, y, z] = end.model_xyz;
                let offset = minus(model_xyz, [-x, y, z]);
                if dot(offset, offset) < 0.01 {
                    let offset = minus(xyz, self.mem.floats(build.vertices + end.vertex as u32 * VERTEX_SIZE));
                    let distance = dot(offset, offset);
                    if distance < best_distance {
                        best_distance = distance;
                        best = Some(i);
                    }
                }
            }
        }
        best
    }

    /// Adds the triangles of a wall, and puts its texture vertices where the texture should be.
    fn room_build_wall_triangles(
        &mut self,
        build: &mut RoomBuild,
        wall: &Wall,
        wall_vertices: [WallVertex; MAX_WALL_MODEL_VERTEX],
    ) {
        let angle = build.plan.rotation as f32 * (-2.0 * PI / 65536.0);
        let (sine, cosine) = (sin(angle), cos(angle));
        let room_textures = self.room_plan_part(build.plan, SRF_TEXTURE_OFFSET);
        let wall_data = self.room_plan_part(build.plan, SRF_EXTERIOR_WALL_OFFSET);
        // Slot 18 is the authored visual-only sandstone perimeter. At an
        // active passage its rock frame supplies the border, so the generic
        // rectangular WALLSET0 trim must not float above it. Keep texture 0,
        // the original doorway floor. At unused gates the native solid wall
        // is still rendered with its sandstone materials in slots 1 and 2.
        let authored = self.mem[room_textures + 18]
            == ROOM_TEXTURE_FLAG_NOLINE | ROOM_TEXTURE_FLAG_NOHEIGHT | ROOM_TEXTURE_FLAG_NOSHADOW
            && self.mem.slice(room_textures + 32 + 18 * 8, 8) == b"DSCLIF\0\0";
        let passage = self.mem[wall_data + 4 + wall.number as u32 * 3] & 15 == ROOM_WALL_FLAG_LOW_PASSAGE;
        let connected = build.plan.door_walls == NULL
            || self.mem.slice(build.plan.door_walls, 5).iter().any(|&used| used as u16 == wall.number);
        for texture in &wall.model.textures {
            if authored && passage && connected && [1, 2].contains(&texture.number) {
                continue;
            }
            // MPZDRAIN is a painted rectangle, not actual gate geometry.
            // Keep it on solid walls only; the active gate actor supplies the
            // real passage or shutter. Alias 26 has the original slot 1
            // flags (unlike slot 4), preserving the native heightmap rules.
            let gate_kind = self.mem[wall_data + 4 + wall.number as u32 * 3] & 15;
            let sewer_grate = connected
                && matches!(gate_kind, ROOM_WALL_FLAG_LOW_PASSAGE | ROOM_WALL_FLAG_LOW_SHUTTER)
                && self.mem.slice(room_textures + 32 + 8, 8) == b"MPZDRAIN"
                && self.mem.slice(room_textures + 32 + 26 * 8, 8) == b"MPZMOSS\0"
                && self.mem[room_textures + 26] == self.mem[room_textures + 1];
            let room_texture = if sewer_grate && texture.number == 1 {
                26
            } else if texture.flags & RENDER_PAPER_FLAG != 0 {
                28
            } else if texture.number == 0 && wall.to[Z] < -3.0 && wall.from[Z] < -3.0 {
                // Funky thing for making lower level doors use Floor2...
                7
            } else {
                texture.number as u8
            };
            for i in 0..texture.num_triangle as u32 {
                let triangle = self.room_model_triangle(texture.triangles + i * 12);
                let vertices = triangle.vertices.map(|vertex| wall_vertices[vertex as usize]);
                let tex_vertices = triangle.tex_vertices.map(|vertex| vertex + build.num_tex_vertex);
                let ids = vertices.map(|i| i.vertex);
                if build.fortress_cutaway && !matches!(room_texture, 7 | 28) {
                    // The WALLSET0 tunnel cap/jamb/backing belongs to the
                    // same authored perimeter segment. Slot 7 is its floor.
                    build.fortress_wall_parts.push((wall.number, ids));
                } else if build.tower_boundary_cutaway && passage && !matches!(room_texture, 0 | 7 | 28) {
                    // Only generated native passage architecture; the floor
                    // and all actual portal actors remain independent.
                    build.fortress_wall_parts.push((wall.number, ids));
                }
                self.room_build_triangle(build, ids, tex_vertices, room_texture);

                for (WallVertex { vertex, percent }, tex_vertex) in vertices.into_iter().zip(tex_vertices) {
                    let [x, y, z] = self.mem.floats(build.vertices + vertex as u32 * VERTEX_SIZE);
                    let tex_xy = build.tex_vertices + tex_vertex as u32 * TEX_VERTEX_SIZE;
                    if texture.flags & RENDER_LIGHT_FLAG != 0 {
                        // Goes around the room
                        let left = wall.length * percent * wall.texture_scale + wall.texture_offset;
                        self.mem.set_f32(tex_xy, left);
                    }
                    if texture.flags & RENDER_COLOR_FLAG != 0 {
                        self.mem.set_f32(tex_xy + 4, z * -WALL_TEXTURE_SCALE);
                    }
                    if texture.flags & RENDER_NOCULL_FLAG != 0 {
                        // Like the floor, which has its texture before the room is turned
                        let [x, y] = [x * WALL_TEXTURE_SCALE, y * WALL_TEXTURE_SCALE];
                        self.mem.set_floats(tex_xy, &[cosine * x - sine * y, sine * x + cosine * y]);
                    }
                }
            }
        }
    }
}

// ---- light

impl Game {
    /// Finds out which triangles are beside each other, for the strips.
    fn room_build_neighbors(&mut self, build: &RoomBuild) {
        let triangles: Vec<[u16; 3]> =
            (0..build.num_triangle).map(|i| self.room_build_corners(build, i, TRIANGLE_VERTICES)).collect();
        // The triangles before this one, for each of the vertices that they have
        let mut before = vec![vec![]; build.num_vertex as usize];
        for (i, this) in (0..).zip(&triangles) {
            let mut others: Vec<u16> =
                this.iter().filter_map(|vertex| before.get(*vertex as usize)).flatten().copied().collect();
            others.sort_unstable();
            others.dedup();
            for j in others {
                if triangles[j as usize].iter().filter(|vertex| this.contains(vertex)).count() > 1 {
                    self.room_build_neighbor(build, j, i);
                    self.room_build_neighbor(build, i, j);
                }
            }
            for vertex in this {
                if let Some(before) = before.get_mut(*vertex as usize) {
                    before.push(i);
                }
            }
        }
    }

    fn room_build_neighbor(&mut self, build: &RoomBuild, triangle: u16, neighbor: u16) {
        let data = build.triangles + triangle as u32 * TRIANGLE_SIZE;
        let num_neighbor = self.mem.u16(data);
        if num_neighbor < MAX_NEIGHBOR {
            self.mem.set_u16(data + TRIANGLE_NEIGHBORS + num_neighbor as u32 * 2, neighbor);
            self.mem.set_u16(data, num_neighbor + 1);
        }
    }

    /// The vertices or the texture vertices of a triangle.
    fn room_build_corners(&self, build: &RoomBuild, triangle: u16, offset: u32) -> [u16; 3] {
        let data = build.triangles + triangle as u32 * TRIANGLE_SIZE + offset;
        [0, 2, 4].map(|i| self.mem.u16(data + i))
    }

    /// The normal of a vertex comes from all of the triangles that have it.
    fn room_build_normals(&mut self, build: &RoomBuild) {
        for i in 0..build.num_triangle {
            let vertices = self
                .room_build_corners(build, i, TRIANGLE_VERTICES)
                .map(|vertex| build.vertices + vertex as u32 * VERTEX_SIZE);
            let tex_vertices = self
                .room_build_corners(build, i, TRIANGLE_TEX_VERTICES)
                .map(|vertex| build.tex_vertices + vertex as u32 * TEX_VERTEX_SIZE);
            let [a, b, c] = vertices.map(|vertex| self.mem.floats::<3>(vertex));
            let normal = unit(cross(minus(b, a), minus(c, b)));

            // A texture vertex is as dark as the darkest of its vertices
            for (vertex, tex_vertex) in vertices.into_iter().zip(tex_vertices) {
                let brightness = self.mem[vertex + VERTEX_BRIGHTNESS];
                if brightness < self.mem[tex_vertex + TEX_VERTEX_BRIGHTNESS] {
                    self.mem[tex_vertex + TEX_VERTEX_BRIGHTNESS] = brightness;
                }
            }
            for data in
                vertices.map(|i| i + VERTEX_NORMAL).into_iter().chain(tex_vertices.map(|i| i + TEX_VERTEX_NORMAL))
            {
                let old = self.mem.floats::<3>(data);
                self.mem.set_floats(data, &[X, Y, Z].map(|i| old[i] + normal[i]));
            }
        }

        for vertex in (0..build.num_vertex as u32).map(|i| build.vertices + i * VERTEX_SIZE) {
            self.mem.set_floats(vertex + VERTEX_NORMAL, &unit(self.mem.floats(vertex + VERTEX_NORMAL)));

            // If vertex is below pit level, paint it black...
            let [_, _, z] = self.mem.floats(vertex);
            let brightness = self.mem[vertex + VERTEX_BRIGHTNESS];
            if z < ROOM_PIT_LOW_LEVEL {
                self.mem[vertex + VERTEX_BRIGHTNESS] = 0;
            } else if z < ROOM_PIT_HIGH_LEVEL {
                let darker = (0.0625 * (ROOM_PIT_HIGH_LEVEL - z) * brightness as f32) as i32 as u8;
                self.mem[vertex + VERTEX_BRIGHTNESS] = brightness - darker;
            }
        }
        for tex_vertex in (0..build.num_tex_vertex as u32).map(|i| build.tex_vertices + i * TEX_VERTEX_SIZE) {
            self.mem.set_floats(tex_vertex + TEX_VERTEX_NORMAL, &unit(self.mem.floats(tex_vertex + TEX_VERTEX_NORMAL)));
        }
    }

    /// This function figgers out the final lighting values for an uncompressed room...
    fn room_build_light(&mut self, build: &RoomBuild) {
        let ambient = 0.25 * 255.0;
        let direction = [1.0, 0.5, -1.0];
        let distance = length(direction);
        let light = direction.map(|i| i * (255.0 - ambient) / -distance);
        let shade = |normal: [f32; 3]| {
            let shade = (255.0 - ambient + dot(light, normal)) * 0.5 + ambient;
            shade.max(0.0).min(255.0)
        };

        // Only for those that were added.  The walls may have counted others the second time, if they're odd
        let [num_vertex, num_tex_vertex] = [build.vertices, build.tex_vertices].map(|i| self.mem.u16(i - 2) as u32);
        for vertex in (0..num_vertex).map(|i| build.vertices + i * VERTEX_SIZE) {
            let light = ((shade(self.mem.floats(vertex + VERTEX_NORMAL)) + 255.0) * 0.5) as i32;
            self.mem[vertex + VERTEX_LIGHT] = ((light * self.mem[vertex + VERTEX_BRIGHTNESS] as i32) >> 8) as u8;
        }
        for tex_vertex in (0..num_tex_vertex).map(|i| build.tex_vertices + i * TEX_VERTEX_SIZE) {
            let light = shade(self.mem.floats(tex_vertex + TEX_VERTEX_NORMAL)) as i32;
            let light = (light * self.mem[tex_vertex + TEX_VERTEX_BRIGHTNESS] as i32) >> 8;
            self.mem[tex_vertex + TEX_VERTEX_LIGHT] = ((light + 255) >> 1) as u8;
        }
    }
}

// ---- what's made from the triangles

impl Game {
    /// Joins the triangles in strips, which take the place of the triangles.  Each texture has the number
    /// of its strips, and each strip has the number of its vertices.  These are pairs of a vertex and a
    /// texture vertex.
    fn room_build_strips(&mut self, build: &mut RoomBuild) {
        // In the third buffer, each strip starts with an 'S' and the number of its texture
        let mut write = self.common.thirdbuffer;
        self.ddd_start_strips(build.triangles, build.num_triangle);
        for i in 0..build.num_triangle {
            while self.mem[build.triangles + i as u32 * TRIANGLE_SIZE + TRIANGLE_USED] & USED_PERMANENT == 0 {
                write = self.ddd_create_strip(build.triangles, write, i, build.num_triangle);
            }
        }

        // They aren't counted anymore
        build.triangles -= 2;
        build.write = build.triangles;
        for texture in 0..MAX_ROOM_TEXTURE as u8 {
            let count = build.write;
            build.write += 2;
            let mut num_strip = 0;
            let mut read = self.common.thirdbuffer;
            while self.mem[read] == b'S' {
                let size = 2 + self.mem.u16(read + 2) as u32 * 4;
                if self.mem[read + 1] == texture {
                    self.mem.copy(build.write, read + 2, size);
                    build.write += size;
                    num_strip += 1;
                }
                read += 2 + size;
            }
            self.mem.set_u16(count, num_strip);
        }
    }

    /// The triangles of all strips, without the textures that have one of these flags.  The last two
    /// textures are reserved for water.
    fn room_strip_triangles(&self, build: &RoomBuild, flags: u8) -> Vec<[u16; 3]> {
        self.room_tagged_triangles(build, flags).into_iter().map(|(_, tri)| tri).collect()
    }

    fn room_tagged_triangles(&self, build: &RoomBuild, flags: u8) -> Vec<(u8, [u16; 3])> {
        let mut triangles = vec![];
        let mut read = build.triangles;
        for texture in 0..MAX_ROOM_TEXTURE as u32 - 2 {
            let is_skipped = self.mem[build.textures + texture * 8 + 4] & flags != 0;
            let num_strip = self.mem.u16(read);
            read += 2;
            for _ in 0..num_strip {
                let num_vertex = self.mem.u16(read);
                read += 2;
                let mut triangle = [0; 3];
                for i in 0..num_vertex as usize {
                    // Each vertex takes the place of the oldest one
                    triangle[i % 3] = self.mem.u16(read);
                    read += 4;
                    if i > 1 && !is_skipped {
                        triangles.push((texture as u8, triangle));
                    }
                }
            }
        }
        triangles
    }

    /// Each texture has 8 bytes: the first ones are for the display, and the fifth one has its flags.
    fn room_build_textures(&mut self, build: &mut RoomBuild) {
        self.room_build_start(build, SRF_TEXTURE_OFFSET);
        build.textures = build.write;
        let read = self.room_plan_part(build.plan, SRF_TEXTURE_OFFSET);
        for i in 0..MAX_ROOM_TEXTURE as u32 {
            self.mem.fill(build.write, 0, 8);
            self.mem[build.write + 4] = self.mem[read + i];
            build.write += 8;
        }
    }

    /// Forest gate roofs are decoration, not solid floor. Native SRF slot
    /// 11 mixes tree-owned trunks and a separate 76-face unowned overhead
    /// arch per ordinary gate. Their projected height used to become an
    /// invisible 11â€“12ft wall across the black aperture. Use the exact
    /// source aperture (slot 25), actual graph edge, owner and height:
    /// never discard low side roots (slot 12), low tree trunks, inactive or
    /// unidentified gates, city arches, or non-Forest collision.
    fn forest_active_gate_roofs(&self,build:&RoomBuild) -> std::collections::HashSet<[u16;3]> {
        let mut result=std::collections::HashSet::new();
        if build.forest.is_none() || build.forest==Some(CITY) || build.plan.door_walls==NULL {return result;}
        let Some(look)=self.room.forest.as_ref() else{return result;};
        let source=self.room_plan_part(build.plan,SRF_VERTEX_OFFSET);
        let nv=self.sdf_read_unsigned_short(source);
        let xyz=|id:u16| (id<nv).then(||self.srf_xyz(source+2+u32::from(id)*6));
        let walls=self.room_plan_part(build.plan,SRF_EXTERIOR_WALL_OFFSET);
        let nw=u32::from(self.sdf_read_unsigned_short(walls));
        if nw==0{return result;}
        let connected=self.mem.slice(build.plan.door_walls,5);
        let gates:Vec<_>=(0..nw.min(255)).filter_map(|i|{
            if self.mem[walls+4+i*3]&15<ROOM_WALL_FLAG_LOW_DOOR{return None;}
            let previous=(i+nw-1)%nw;
            let a=xyz(self.sdf_read_unsigned_short(walls+2+previous*3))?;
            let b=xyz(self.sdf_read_unsigned_short(walls+2+i*3))?;
            let mid=std::array::from_fn::<_,3,_>(|k|(a[k]+b[k])*0.5);
            Some((mid,connected.contains(&(i as u8))))
        }).collect();
        let triangles=self.room_plan_part(build.plan,SRF_TRIANGLE_OFFSET);
        let slot_data=|slot:u8|{
            let mut at=triangles;
            for _ in 0..slot{at+=2+u32::from(self.sdf_read_unsigned_short(at))*12;}
            (at+2,u32::from(self.sdf_read_unsigned_short(at)))
        };
        let triangle=|at:Ptr|[0,4,8].map(|k|self.sdf_read_unsigned_short(at+k));
        let (apertures,n)=slot_data(25);
        let apertures:Vec<_>=(0..n/27).filter_map(|i|{
            let start=apertures+i*27*12;
            let first=triangle(start);
            let last=triangle(start+15*12);
            let (left,left_out,right_out,right)=(xyz(first[0])?,xyz(first[1])?,xyz(last[1])?,xyz(last[2])?);
            let base:[f32;3]=std::array::from_fn(|k|(left[k]+right[k])*0.5);
            let out=[(left_out[X]+right_out[X])*0.5-base[X],(left_out[Y]+right_out[Y])*0.5-base[Y]];
            let depth=out[X].hypot(out[Y]);
            let half=(left[X]-right[X]).hypot(left[Y]-right[Y])*0.5;
            if depth<0.5 || half<1.5{return None;}
            let distance=|wall:&([f32;3],bool)|(wall.0[X]-base[X]).hypot(wall.0[Y]-base[Y]);
            let gate=gates.iter().min_by(|a,b|distance(a).total_cmp(&distance(b)))?;
            if distance(gate)>5.0{return None;}
            Some((base,out.map(|p|p/depth),depth,half,gate.1))
        }).collect();
        let (roof,n)=slot_data(11);
        for i in 0..n {
            let mut ids=triangle(roof+i*12);
            if ids.iter().any(|&v|v>=nv){continue;}
            let owners=ids.map(|v|look.vertex_owner(v));
            // A mixed-owner face cannot safely be classified. True branches
            // require a tighter corridor and ample overhead clearance.
            if owners.iter().any(|&owner|owner!=owners[0]){continue;}
            let [Some(a),Some(b),Some(c)]=ids.map(xyz) else {continue;};
            let points=[a,b,c];
            let mut matching=apertures.iter().filter(|(base,out,depth,half,_)|{
                let coordinates=points.map(|p|{
                    let dx=p[X]-base[X];let dy=p[Y]-base[Y];
                    [-out[Y]*dx+out[X]*dy,out[X]*dx+out[Y]*dy,p[Z]-base[Z]]
                });
                if owners[0]==0 {
                    coordinates.iter().all(|p|p[X].abs()<=half*2.30+0.001 &&
                        p[Y].abs()<=depth*3.60+0.001 && p[Z]>=3.0)
                } else {
                    // Only high single-tree branch faces contained in the
                    // entrance envelope and overlapping its aperture corridor.
                    // Preserve the actual lower trunk, roots and terrain.
                    coordinates.iter().all(|p|p[X].abs()<=*half+1.5 &&
                        p[Y]>=-7.0 && p[Y]<=*depth+1.0 && p[Z]>=8.0)
                        && coordinates.iter().any(|p|p[X]>=-*half)
                        && coordinates.iter().any(|p|p[X]<=*half)
                        && coordinates.iter().any(|p|p[Y]>=-5.5)
                        && coordinates.iter().any(|p|p[Y]<=*depth)
                }
            });
            let Some(gate)=matching.next() else{continue;};
            if matching.next().is_some()||!gate.4{continue;}
            ids.sort_unstable();
            result.insert(ids);
        }
        result
    }

    fn room_build_heightmap(&mut self, build: &mut RoomBuild) {
        self.room_build_start(build, SRF_HEIGHTMAP_OFFSET);
        let heightmap = build.write;
        self.room_heightmap_clear(heightmap);
        build.write += (ROOM_HEIGHTMAP_SIZE * ROOM_HEIGHTMAP_SIZE * 2) as u32;
        // A fortress has a covered passage on either side. Its lintels are high
        // enough to walk beneath, and must not become an invisible floor.
        let dwarf_city = self.sdf_find_filetype("MINESTN0", SDF_FILE_IS_SRF);
        let dwarf_city = dwarf_city != NULL && self.sdf_index_get_data(dwarf_city) == build.plan.srf_file;
        let srf_vertices = self.room_plan_part(build.plan, SRF_VERTEX_OFFSET);
        let srf_count = self.sdf_read_unsigned_short(srf_vertices);
        let forest_roofs=self.forest_active_gate_roofs(build);
        for triangle in self.room_strip_triangles(build, ROOM_TEXTURE_FLAG_NOHEIGHT) {
            if !forest_roofs.is_empty() {
                let mut ids=triangle;
                ids.sort_unstable();
                if forest_roofs.contains(&ids){continue;}
            }
            if dwarf_city && triangle.iter().all(|&vertex| vertex < srf_count) {
                let corners = triangle.map(|vertex| self.srf_xyz(srf_vertices + 2 + vertex as u32 * 6));
                if dwarf_lintel(corners) {
                    continue;
                }
            }
            if self.room.forest.as_ref().is_some_and(|forest| forest.tree_triangle(triangle)) {
                continue;
            }
            let [a, b, c] = triangle.map(|vertex| build.vertices + vertex as u32 * VERTEX_SIZE);
            self.room_heightmap_triangle(heightmap, a, b, c);
        }
        self.guardian_stair_landing_seams(build,heightmap,srf_vertices,srf_count);
        self.guardian_central_inlay_cells(build,heightmap,srf_vertices,srf_count);
    }

    // Dense central inlay micro-triangles can disappear when all three
    // vertices round to a single row. The native missing-cell sentinel
    // then looks like an 80ft wall to the Guardian's 3.1ft probe.
    // Reconstruct only UNFILLED cells covered by actual low court triangles.
    fn guardian_central_inlay_cells(&mut self, build:&RoomBuild, heightmap:Ptr, source:Ptr, count:u16) {
        if build.forest!=Some(15) || count!=27513 {return;}
        // Exact source triangle covering the observed missing cell.
        let expected=[(24596,[-2.80859375,-8.796875,0.2578125]),
            (24594,[-3.0078125,-8.9609375,0.25390625]),
            (24595,[-2.765625,-9.1328125,0.2578125])];
        if expected.iter().any(|&(id,p)|self.srf_xyz(source+2+id*6)!=p){return;}
        let material=self.room_plan_part(build.plan,SRF_TEXTURE_OFFSET);
        let slots=[(9u32,b"MPFPAVE\0",1586u16),(19,b"MPFROOF\0",720),(20,b"MPFSUN\0\0",1011),(22,b"MPFMOSS\0",1468)];
        if slots.iter().any(|&(slot,name,_)| self.mem[material+slot]!=5 ||
            self.mem.slice(material+32+slot*8,8)!=name) {return;}
        let mut read=self.room_plan_part(build.plan,SRF_TRIANGLE_OFFSET);
        let mut offsets=Vec::new();
        for slot in 0..MAX_ROOM_TEXTURE as u32 {
            let n=self.sdf_read_unsigned_short(read);
            if let Some(&(_,_,expected))=slots.iter().find(|&&(s,_,_)|s==slot) {
                if n!=expected {return;}
                offsets.push((read+2,n));
            }
            read+=2+u32::from(n)*12;
        }
        let turn=RoomPlace::new([0.0;3],build.plan.rotation);
        let inverse=RoomPlace::new([0.0;3],build.plan.rotation.wrapping_neg());
        let half=(ROOM_HEIGHTMAP_SIZE>>1) as f32;
        let grid=|p:f32|p*ROOM_HEIGHTMAP_PRECISION+half;
        let mut filled:HashMap<Ptr,i16>=HashMap::new();
        for (at,n) in offsets {
            for i in 0..u32::from(n) {
                let ids=self.room_model_triangle(at+i*12).vertices;
                if ids.iter().any(|&id|id>=count){continue;}
                let p=ids.map(|id|self.srf_xyz(source+2+u32::from(id)*6));
                if p.iter().any(|v|v[Z] < -0.5 || v[Z]>1.0) ||
                    !p.iter().any(|v|v[X].abs()<=13.0 && v[Y].abs()<=15.0){continue;}
                let [a,b,c]=p.map(|p|turn.apply(p));
                let u=[b[X]-a[X],b[Y]-a[Y]];
                let v=[c[X]-a[X],c[Y]-a[Y]];
                let det=u[X]*v[Y]-u[Y]*v[X];
                if det.abs()<0.000001 {continue;}
                let corners=[a,b,c];
                let bounds=|axis:usize| {
                    let lo=corners.iter().map(|p|grid(p[axis])).fold(f32::INFINITY,f32::min).floor() as i32;
                    let hi=corners.iter().map(|p|grid(p[axis])).fold(f32::NEG_INFINITY,f32::max).ceil() as i32;
                    lo.clamp(0,ROOM_HEIGHTMAP_SIZE-1)..=hi.clamp(0,ROOM_HEIGHTMAP_SIZE-1)
                };
                for gy in bounds(Y) {
                    for gx in bounds(X) {
                        let cell=heightmap+2*(gy as u32*ROOM_HEIGHTMAP_SIZE as u32+gx as u32);
                        if self.mem.i16(cell)!=32767 {continue;}
                        let world=[(gx as f32-half)/ROOM_HEIGHTMAP_PRECISION,(gy as f32-half)/ROOM_HEIGHTMAP_PRECISION];
                        let local=inverse.turn(world);
                        if local[X].abs()>12.0 || local[Y].abs()>14.0 {continue;}
                        let r=[world[X]-a[X],world[Y]-a[Y]];
                        let l=(r[X]*v[Y]-r[Y]*v[X])/det;
                        let k=(u[X]*r[Y]-u[Y]*r[X])/det;
                        if l < -0.00001 || k < -0.00001 || l+k>1.00001 {continue;}
                        let z=a[Z]+l*(b[Z]-a[Z])+k*(c[Z]-a[Z]);
                        let z=(z*16384.0/ROOM_HEIGHTMAP_Z) as i16;
                        filled.entry(cell).and_modify(|old|*old=(*old).max(z)).or_insert(z);
                    }
                }
            }
        }
        for (cell,z) in filled {
            if self.mem.i16(cell)==32767 {self.mem.set_i16(cell,z);}
        }
    }

    // The real JUNGBOS1 top treads and upper platforms touch exactly at
    // local Y=13, Z=6. Rotated integer triangle rasterization can omit a
    // single row there, exposing the lower ground 5.7ft beneath them.
    // Reconstruct only the true continuous top surface in that seam strip.
    fn guardian_stair_landing_seams(&mut self, build:&RoomBuild, heightmap:Ptr, source:Ptr, count:u16) {
        if build.forest != Some(15) || count!=27513 { return; }
        // Authenticate the authored seam vertices, not an arbitrary map
        // rectangle. Both landings cover the full 8.5ft-wide final tread.
        let expected=[
            (17778,[-23.25,12.4609375,6.0]),(17779,[-14.75,12.4609375,6.0]),
            (17780,[-14.75,13.0,6.0]),(17781,[-23.25,13.0,6.0]),
            (18045,[14.75,12.4609375,6.0]),(18046,[23.25,12.4609375,6.0]),
            (18047,[23.25,13.0,6.0]),(18048,[14.75,13.0,6.0]),
            (17688,[-27.2890625,13.0,6.0]),(17687,[-10.7109375,13.0,6.0]),
            (17701,[-19.0,22.0,6.0]),(17955,[10.7109375,13.0,6.0]),
            (17954,[27.2890625,13.0,6.0]),(17968,[19.0,22.0,6.0]),
        ];
        if expected.iter().any(|&(id,p)| self.srf_xyz(source+2+id*6)!=p) { return; }
        let turn=RoomPlace::new([0.0;3],build.plan.rotation);
        let inverse=RoomPlace::new([0.0;3],build.plan.rotation.wrapping_neg());
        let half=(ROOM_HEIGHTMAP_SIZE>>1) as f32;
        let grid=|p:f32| p*ROOM_HEIGHTMAP_PRECISION+half;
        // Actual flat top tread begins Y=12.4609375; the platform extends
        // well beyond Y=13.35. This band does not flatten earlier steps,
        // leave the authored width, or alter columns, doors or other floors.
        let z=(6.0*16384.0/ROOM_HEIGHTMAP_Z) as i16;
        for side in [-1.0f32,1.0] {
            let corners=[[side*14.75,12.65],[side*23.25,12.65],
                [side*14.75,13.35],[side*23.25,13.35]].map(|p|turn.turn(p));
            let bounds=|axis:usize| {
                let lo=corners.iter().map(|p|grid(p[axis])).fold(f32::INFINITY,f32::min).floor() as i32;
                let hi=corners.iter().map(|p|grid(p[axis])).fold(f32::NEG_INFINITY,f32::max).ceil() as i32;
                lo.clamp(0,ROOM_HEIGHTMAP_SIZE-1)..=hi.clamp(0,ROOM_HEIGHTMAP_SIZE-1)
            };
            for gy in bounds(Y) {
                for gx in bounds(X) {
                    let world=[(gx as f32-half)/ROOM_HEIGHTMAP_PRECISION,(gy as f32-half)/ROOM_HEIGHTMAP_PRECISION];
                    let [x,y]=inverse.turn(world);
                    if x*side <14.75 || x*side>23.25 || !(12.65..=13.35).contains(&y) { continue; }
                    let cell=heightmap+2*(gy as u32*ROOM_HEIGHTMAP_SIZE as u32+gx as u32);
                    let old=self.mem.i16(cell);
                    // Fill only missing low samples; preserve all valid
                    // upper surface and any genuinely taller obstacle.
                    if old<z || old==32767 {
                        self.mem.set_i16(cell,z);
                    }
                }
            }
        }
    }

    /// The waypoints, and then the next one on the way from each of them to each other.
    fn room_build_waypoints(&mut self, build: &mut RoomBuild) {
        self.room_build_start(build, SRF_WAYPOINT_OFFSET);
        let mut read = self.room_plan_part(build.plan, SRF_WAYPOINT_OFFSET);
        let num_waypoint = self.mem[read];
        self.mem[build.write] = num_waypoint;
        self.mem[build.write + 1] = 0;
        read += 2;
        build.write += 2;
        let place = RoomPlace::new([0.0; 3], build.plan.rotation);
        for _ in 0..num_waypoint {
            self.mem.set_floats(build.write, &place.turn(self.srf_xy(read)));
            read += 4;
            build.write += 8;
        }
        let size = num_waypoint as u32 * num_waypoint as u32;
        self.mem.copy(build.write, read, size);
        build.write += size;
    }

    /// DESBOSS0's 14 authored columns are stacks of disconnected capped boxes.
    /// In stencil volumes each separate cap extrudes another side and the
    /// unpaired bottom edges are discarded. Build a closed low-poly shadow
    /// proxy from the actual stone base/capital corners. The visible mesh,
    /// material/UV indices and heightmap have already been built unchanged.
    fn desert_pillar_shadow_proxy(&self, build: &RoomBuild, triangles: &mut Vec<[u16;3]>) {
        let index=self.sdf_find_filetype("DESBOSS0",SDF_FILE_IS_SRF);
        if index==NULL || self.sdf_index_get_data(index)!=build.plan.srf_file {return;}
        let vertices=self.room_plan_part(build.plan,SRF_VERTEX_OFFSET);
        if self.sdf_read_unsigned_short(vertices)!=801 || build.num_vertex<787 {return;}
        let mut hash=0xcbf29ce484222325u64;
        hash=desert_shadow_hash(hash,self.mem.slice(vertices+2+291*6,496*6));
        if hash!=0x9968c94108cc8ac1 {return;}
        let textures=self.room_plan_part(build.plan,SRF_TEXTURE_OFFSET);
        for (slot,name,flag) in [(8u32,b"MPZLIME\0",0u8),(9,b"MPZBLUF\0",1),
            (10,b"MPZCELL\0",5),(11,b"MPZCRAG\0",0),(13,b"MPZMOZA\0",1)] {
            if self.mem.slice(textures+32+slot*8,8)!=name || self.mem[textures+slot]!=flag {return;}
        }
        // Authenticate source geometry/UV ownership before changing any shadow.
        let mut source=self.room_plan_part(build.plan,SRF_TRIANGLE_OFFSET);
        let mut counts=[0usize;14];
        hash=0xcbf29ce484222325;
        for slot in 0..MAX_ROOM_TEXTURE as u32 {
            let count=self.sdf_read_unsigned_short(source) as u32;
            source+=2;
            for _ in 0..count {
                let ids=[0,4,8].map(|offset| self.sdf_read_unsigned_short(source+offset));
                if let Some(group)=ids.iter().find_map(|&id|desert_shadow_pillar(id)) {
                    if !ids.iter().all(|&id|desert_shadow_pillar(id)==Some(group)) {return;}
                    counts[group]+=1;
                    hash=desert_shadow_hash(hash,&[slot as u8]);
                    hash=desert_shadow_hash(hash,self.mem.slice(source,12));
                }
                source+=12;
            }
        }
        if counts!=DESERT_PILLAR_FACES || hash!=0x55facfcd34146a96 {return;}
        // Verify the native strip builder really supplied those same isolated
        // shadow-casting components. Fail closed instead of dropping a changed
        // pillar or a generated structure that unexpectedly shares its IDs.
        counts=[0;14];
        for tri in triangles.iter() {
            if let Some(group)=tri.iter().find_map(|&id|desert_shadow_pillar(id)) {
                if !tri.iter().all(|&id|desert_shadow_pillar(id)==Some(group)) {return;}
                counts[group]+=1;
            }
        }
        if counts!=DESERT_PILLAR_FACES {return;}
        triangles.retain(|tri|tri.iter().all(|&id|desert_shadow_pillar(id).is_none()));
        for group in 0..14 {triangles.extend(desert_shadow_prism(group));}
    }

    /// The four Magic City shops have disconnected open wall shells and roofs.
    /// The original roof geometry and lower stone shells remain rendered, but
    /// their intersecting, incomplete stencils become one closed gable caster
    /// per building. Only the exact current source is eligible.
    fn wizard_city_building_shadow_proxy(&self, build:&RoomBuild, triangles:&mut Vec<[u16;3]>) {
        let index=self.sdf_find_filetype("WIZCITY0",SDF_FILE_IS_SRF);
        if index==NULL || self.sdf_index_get_data(index)!=build.plan.srf_file {return;}
        if desert_shadow_hash(0xcbf29ce484222325,self.sdf_file(index))!=0x4cc0cc502da93423 {return;}
        if build.num_vertex<10938 {return;}
        let cutaway= tower_cutaway::for_room(self,build.plan.srf_file).into_iter().flatten()
            .collect::<std::collections::HashSet<_>>();
        let mut counts=[0usize;4];
        for tri in triangles.iter() {
            if let Some(group)=tri.iter().find_map(|&id|wizard_city_shadow_building(id)) {
                if !tri.iter().all(|&id|wizard_city_shadow_building(id)==Some(group))
                    || cutaway.contains(&crate::world::wizard_visibility::triangle_key(*tri)) {return;}
                counts[group]+=1;
            }
        }
        // Strict membership: all and only the shadow-casting lower shells and
        // roof faces. Never replace linked cutaway walls or room props.
        if counts!=WIZARD_CITY_SHOP_CASTER_FACES {return;}
        triangles.retain(|tri|tri.iter().all(|&id|wizard_city_shadow_building(id).is_none()));
        for group in 0..4 {triangles.extend(wizard_city_shadow_gable(group));}
    }

    /// The edges of the triangles, for the volumetric shadows.
    fn room_build_edge_lines(&mut self, build: &mut RoomBuild) {
        self.room_build_start(build, SRF_EDGE_LINE_OFFSET);
        self.mem.set_u16(build.write, 0);
        if !self.display.volumetric_shadows_on {
            return;
        }
        let mut triangles = self.room_strip_triangles(build, ROOM_TEXTURE_FLAG_NODRAW | ROOM_TEXTURE_FLAG_NOSHADOW);
        if let Some(look) = self.room.forest.as_ref() {
            // Same rule as the Elf city for the two JUNGLE02 bridge trees:
            // no dangling canopy shadow volumes on a walkable deck.
            // The trees themselves remain opaque and fully drawn.
            triangles.retain(|triangle| !(look.is_city() && look.tree_triangle(*triangle))
                && !look.bridge_bank_tree_triangle(*triangle));
        }
        if let Some(look)=self.room.forest.as_ref().filter(|f|f.has_art()) {
            triangles.retain(|tri|!look.replaced_triangle(*tri));
        }
        self.desert_pillar_shadow_proxy(build, &mut triangles);
        self.wizard_city_building_shadow_proxy(build, &mut triangles);
        let lines = edge_lines(&triangles);
        self.mem.set_u16(build.write, lines.len() as u16);
        for (i, line) in (0..).zip(&lines) {
            for (j, vertex) in (0..).zip(line) {
                self.mem.set_u16(build.write + 2 + i * 8 + j * 2, *vertex);
            }
        }

        // The shadows end below the lowest place of the room
        let mut lowest = 0.0;
        for i in 0..build.num_vertex as u32 {
            let [_, _, z] = self.mem.floats(build.vertices + i * VERTEX_SIZE);
            if z < lowest {
                lowest = z;
            }
        }
        self.mem.set_f32(GLOBAL_VOLUMETRIC_SHADOW_VECTOR_XYZZ + 12, lowest - 0.1);
    }

    /// This function clears out the heightmap to all 32767 (very high)...
    fn room_heightmap_clear(&mut self, mut heightmap_data: Ptr) {
        for _y in 0..ROOM_HEIGHTMAP_SIZE as u16 {
            for _x in 0..ROOM_HEIGHTMAP_SIZE as u16 {
                self.mem.set_i16(heightmap_data, 32767);
                heightmap_data += 2;
            }
        }
    }

    /// This function draws a triangle into the heightmap, given three in-room vertex coordinates...
    /// Coordinates are converted into heightmap coordinates, then drawn with a z-buffer type
    /// thing (so only the highest value is in the final heightmap)...
    fn room_heightmap_triangle(&mut self, heightmap_data: Ptr, fa_xyz: Ptr, fb_xyz: Ptr, fc_xyz: Ptr) {
        // Sort the vertices by increasing y value...
        let mut a_order: u8 = 0;
        let mut b_order: u8 = 0;
        let mut c_order: u8 = 0;
        if self.mem.f32(fb_xyz + 4) < self.mem.f32(fa_xyz + 4) {
            a_order += 1;
        } else {
            b_order += 1;
        }
        if self.mem.f32(fc_xyz + 4) < self.mem.f32(fa_xyz + 4) {
            a_order += 1;
        } else {
            c_order += 1;
        }
        if self.mem.f32(fc_xyz + 4) < self.mem.f32(fb_xyz + 4) {
            b_order += 1;
        } else {
            c_order += 1;
        }
        let mut vertex_xyz: [[i16; 3]; 3] = [[0; 3]; 3];

        // Convert room coordinates into heightmap coordinates...
        vertex_xyz[a_order as usize][X] =
            (self.mem.f32(fa_xyz) * ROOM_HEIGHTMAP_PRECISION + (ROOM_HEIGHTMAP_SIZE >> 1) as f32) as i32 as i16;
        vertex_xyz[a_order as usize][Y] =
            (self.mem.f32(fa_xyz + 4) * ROOM_HEIGHTMAP_PRECISION + (ROOM_HEIGHTMAP_SIZE >> 1) as f32) as i32 as i16;
        vertex_xyz[a_order as usize][Z] = (self.mem.f32(fa_xyz + 8) * 16384.0 / ROOM_HEIGHTMAP_Z) as i32 as i16;
        vertex_xyz[b_order as usize][X] =
            (self.mem.f32(fb_xyz) * ROOM_HEIGHTMAP_PRECISION + (ROOM_HEIGHTMAP_SIZE >> 1) as f32) as i32 as i16;
        vertex_xyz[b_order as usize][Y] =
            (self.mem.f32(fb_xyz + 4) * ROOM_HEIGHTMAP_PRECISION + (ROOM_HEIGHTMAP_SIZE >> 1) as f32) as i32 as i16;
        vertex_xyz[b_order as usize][Z] = (self.mem.f32(fb_xyz + 8) * 16384.0 / ROOM_HEIGHTMAP_Z) as i32 as i16;
        vertex_xyz[c_order as usize][X] =
            (self.mem.f32(fc_xyz) * ROOM_HEIGHTMAP_PRECISION + (ROOM_HEIGHTMAP_SIZE >> 1) as f32) as i32 as i16;
        vertex_xyz[c_order as usize][Y] =
            (self.mem.f32(fc_xyz + 4) * ROOM_HEIGHTMAP_PRECISION + (ROOM_HEIGHTMAP_SIZE >> 1) as f32) as i32 as i16;
        vertex_xyz[c_order as usize][Z] = (self.mem.f32(fc_xyz + 8) * 16384.0 / ROOM_HEIGHTMAP_Z) as i32 as i16;

        // Draw the triangle in two sections...
        let mut y = vertex_xyz[0][Y];
        let full_size = vertex_xyz[2][Y] - vertex_xyz[0][Y];

        // First section...
        let mut section_size = vertex_xyz[1][Y] - vertex_xyz[0][Y];
        let mut x: i16;
        while y < vertex_xyz[1][Y] {
            if y > ROOM_HEIGHTMAP_BORDER && y < ROOM_HEIGHTMAP_SIZE as i16 - ROOM_HEIGHTMAP_BORDER - 1 {
                let mut left_x = ((y as i32 - vertex_xyz[0][Y] as i32)
                    * (vertex_xyz[1][X] as i32 - vertex_xyz[0][X] as i32)
                    / section_size as i32) as i16
                    + vertex_xyz[0][X];
                let mut right_x = ((y as i32 - vertex_xyz[0][Y] as i32)
                    * (vertex_xyz[2][X] as i32 - vertex_xyz[0][X] as i32)
                    / full_size as i32) as i16
                    + vertex_xyz[0][X];
                let mut left_z = ((y as i32 - vertex_xyz[0][Y] as i32)
                    * (vertex_xyz[1][Z] as i32 - vertex_xyz[0][Z] as i32)
                    / section_size as i32) as i16
                    + vertex_xyz[0][Z];
                let mut right_z = ((y as i32 - vertex_xyz[0][Y] as i32)
                    * (vertex_xyz[2][Z] as i32 - vertex_xyz[0][Z] as i32)
                    / full_size as i32) as i16
                    + vertex_xyz[0][Z];
                if right_x < left_x {
                    x = left_x;
                    left_x = right_x;
                    right_x = x;
                    std::mem::swap(&mut left_z, &mut right_z);
                }
                x = left_x;
                let x_size = right_x - left_x;
                let mut x_count: i16 = 0;
                let z_size = right_z - left_z;
                let mut read = heightmap_data + y as u32 * ROOM_HEIGHTMAP_SIZE as u32 * 2 + x as u32 * 2;
                while x < right_x {
                    if x > ROOM_HEIGHTMAP_BORDER && x < ROOM_HEIGHTMAP_SIZE as i16 - ROOM_HEIGHTMAP_BORDER - 1 {
                        let z = (x_count as i32 * z_size as i32 / x_size as i32) as i16 + left_z;
                        self.mem.set_i16(
                            read,
                            if z > self.mem.i16(read) || self.mem.i16(read) == 32767 { z } else { self.mem.i16(read) },
                        );
                    }
                    read += 2;
                    x += 1;
                    x_count += 1;
                }
                // Draw one extra to help fill in gaps...
                self.mem.set_i16(
                    read,
                    if right_z > self.mem.i16(read) || self.mem.i16(read) == 32767 {
                        right_z
                    } else {
                        self.mem.i16(read)
                    },
                );
            }
            y += 1;
        }

        // Second section...
        section_size = vertex_xyz[2][Y] - vertex_xyz[1][Y];
        while y < vertex_xyz[2][Y] {
            if y > ROOM_HEIGHTMAP_BORDER && y < ROOM_HEIGHTMAP_SIZE as i16 - ROOM_HEIGHTMAP_BORDER - 1 {
                let mut left_x = ((y as i32 - vertex_xyz[1][Y] as i32)
                    * (vertex_xyz[2][X] as i32 - vertex_xyz[1][X] as i32)
                    / section_size as i32) as i16
                    + vertex_xyz[1][X];
                let mut right_x = ((y as i32 - vertex_xyz[0][Y] as i32)
                    * (vertex_xyz[2][X] as i32 - vertex_xyz[0][X] as i32)
                    / full_size as i32) as i16
                    + vertex_xyz[0][X];
                let mut left_z = ((y as i32 - vertex_xyz[1][Y] as i32)
                    * (vertex_xyz[2][Z] as i32 - vertex_xyz[1][Z] as i32)
                    / section_size as i32) as i16
                    + vertex_xyz[1][Z];
                let mut right_z = ((y as i32 - vertex_xyz[0][Y] as i32)
                    * (vertex_xyz[2][Z] as i32 - vertex_xyz[0][Z] as i32)
                    / full_size as i32) as i16
                    + vertex_xyz[0][Z];
                if right_x < left_x {
                    x = left_x;
                    left_x = right_x;
                    right_x = x;
                    std::mem::swap(&mut left_z, &mut right_z);
                }
                x = left_x;
                let x_size = right_x - left_x;
                let mut x_count: i16 = 0;
                let z_size = right_z - left_z;
                let mut read = heightmap_data + y as u32 * ROOM_HEIGHTMAP_SIZE as u32 * 2 + x as u32 * 2;
                while x < right_x {
                    if x > ROOM_HEIGHTMAP_BORDER && x < ROOM_HEIGHTMAP_SIZE as i16 - ROOM_HEIGHTMAP_BORDER - 1 {
                        let z = (x_count as i32 * z_size as i32 / x_size as i32) as i16 + left_z;
                        self.mem.set_i16(
                            read,
                            if z > self.mem.i16(read) || self.mem.i16(read) == 32767 { z } else { self.mem.i16(read) },
                        );
                    }
                    read += 2;
                    x += 1;
                    x_count += 1;
                }
                // Draw one extra to help fill in gaps...
                self.mem.set_i16(
                    read,
                    if right_z > self.mem.i16(read) || self.mem.i16(read) == 32767 {
                        right_z
                    } else {
                        self.mem.i16(read)
                    },
                );
            }
            y += 1;
        }
    }
}

// Exact authored DESBOSS0 ranges: eight compound columns, four door pilasters,
// and two tapered obelisks. Their collision/render meshes remain intact.
const DESERT_PILLAR_FACES:[usize;14]=[60,60,60,60,60,60,60,60,20,20,20,20,30,30];
fn desert_shadow_hash(seed:u64,bytes:&[u8])->u64 {
    bytes.iter().fold(seed,|state,&b|(state^u64::from(b)).wrapping_mul(0x100000001b3))
}
fn desert_shadow_pillar(id:u16)->Option<usize> {
    match id {
        291..=674=>Some(usize::from((id-291)/48)),
        675..=738=>Some(8+usize::from((id-675)/16)),
        739..=786=>Some(12+usize::from((id-739)/24)),
        _=>None,
    }
}
fn desert_shadow_prism(group:usize)->Vec<[u16;3]> {
    let (first,rings):(u16,&[[u16;4]])=match group {
        0..=7=>(291+group as u16*48,&[[0,1,4,6],[43,42,45,47]]),
        8..=11=>(675+(group as u16-8)*16,&[[0,1,4,6],[11,10,13,15]]),
        12..=13=>(739+(group as u16-12)*24,&[[0,1,4,6],[11,10,13,15],[19,18,21,23]]),
        _=>return vec![],
    };
    // Each ring is counterclockwise when seen from above; cap and side
    // winding is consistent, including the small upper shaft of the obelisks.
    let rings=rings.iter().map(|ring|ring.map(|i|first+i)).collect::<Vec<_>>();
    let [a,b,c,d]=rings[0];
    let [e,f,g,h]=*rings.last().unwrap();
    let mut triangles=vec![[a,c,b],[a,d,c],[e,f,g],[e,g,h]];
    for pair in rings.windows(2) {
        let [a,b]=[pair[0],pair[1]];
        for i in 0..4 {
            let j=(i+1)%4;
            triangles.extend([[a[i],a[j],b[j]],[a[i],b[j],b[i]]]);
        }
    }
    triangles
}

// Lower wall skins plus independently authored open roofs. Other decorations
// use distinct IDs, including the upper facade and the black doorway meshes.
const WIZARD_CITY_SHOP_CASTER_FACES:[usize;4]=[84,84,64,84];
fn wizard_city_shadow_building(id:u16)->Option<usize> {
    match id {
        1556..=1571|2063..=2068|2482..=2523=>Some(0),
        2579..=2594|3022..=3027|3441..=3482=>Some(1),
        3562..=3577|3989..=3994|4432..=4461=>Some(2),
        4510..=4525|5009..=5014|5452..=5493=>Some(3),
        _=>None,
    }
}
fn wizard_city_shadow_gable(group:usize)->Vec<[u16;3]> {
    // Measured original base footprint corners, roof eaves and true ridge.
    // The upper shop has a curved higher crown, so retain its four ridge points.
    let (a,e,r):([u16;4],[u16;4],&[u16])=match group {
        0=>([1556,1561,2063,2065],[2482,2518,2523,2493],&[2500,2505]),
        1=>([2579,2584,3022,3024],[3441,3477,3482,3452],&[3459,3464]),
        2=>([3562,3567,3989,3991],[4432,4456,4461,4443],&[4444,4449]),
        3=>([4510,4515,5009,5011],[5452,5488,5493,5463],&[5470,5471,5474,5475]),
        _=>return vec![],
    };
    let mut faces=vec![[a[0],a[2],a[1]],[a[0],a[3],a[2]]];
    for i in 0..4 {
        let j=(i+1)%4;
        faces.extend([[a[i],a[j],e[j]],[a[i],e[j],e[i]]]);
    }
    let last=r.len()-1;
    faces.extend([[e[0],e[1],r[0]],[e[2],e[3],r[last]],
                  [e[1],e[2],r[last]],[e[3],e[0],r[0]]]);
    for k in (1..r.len()).rev() {faces.push([e[1],r[k],r[k-1]]);}
    for k in 0..last {faces.push([e[3],r[k],r[k+1]]);}
    faces
}

/// The edges of triangles, each with the third vertex of the triangles on both of its sides.  It's the same
/// one twice where there's only one triangle.
fn edge_lines(triangles: &[[u16; 3]]) -> Vec<[u16; 4]> {
    let mut lines: Vec<[u16; 4]> = vec![];
    let mut known: HashMap<[u16; 2], usize> = HashMap::new();
    for [a, b, c] in triangles.iter().copied() {
        for [from, to, third] in [[a, b, c], [b, c, a], [c, a, b]] {
            match known.entry([from.min(to), from.max(to)]) {
                Entry::Occupied(line) => lines[*line.get()][3] = third,
                // They're counted with 16 bits
                Entry::Vacant(line) if lines.len() < u16::MAX as usize => {
                    line.insert(lines.len());
                    lines.push([from, to, third, third]);
                }
                Entry::Vacant(_) => {}
            }
        }
    }
    lines
}

/// Only the original room's high arch faces over its two railway passages.
/// Use unrotated coordinates, so the test also works when the campaign turns the room.
fn dwarf_lintel(corners: [[f32; 3]; 3]) -> bool {
    let min = |axis: usize| corners.iter().map(|corner| corner[axis]).fold(f32::INFINITY, f32::min);
    let max = |axis: usize| corners.iter().map(|corner| corner[axis]).fold(f32::NEG_INFINITY, f32::max);
    min(Z) > -9.5
        && max(X) >= 0.0
        && min(X) <= 12.0
        && ((min(Y) < -28.0 && max(Y) > -38.0) || (min(Y) < 38.0 && max(Y) > 28.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mirage_arena_pillars_have_sealed_shadow_silhouettes_without_render_or_floor_changes() {
        use crate::world::test_room::TestRoom;
        let mut room=TestRoom::new();
        let srf=room.file("DESBOSS0",SDF_FILE_IS_SRF);
        let walls=room.file("WALLSET0",SDF_FILE_IS_DDD);
        for rotation in [0u16,16384,32768,49152] {
            let plan=RoomPlan{srf_file:srf,wall_file:walls,rotation,door_walls:NULL,defeated_objects:NULL,seed:3,object_group:0};
            room.obj_setup();
            room.display.volumetric_shadows_on=false;
            room.room_uncompress(plan);
            let buffer=room.common.roombuffer;
            let geometry_start=room.mem.u32(buffer+SRF_VERTEX_OFFSET);
            let geometry_end=room.mem.u32(buffer+SRF_TEXTURE_OFFSET)+MAX_ROOM_TEXTURE as u32*8;
            let geometry=room.mem.slice(buffer+geometry_start,geometry_end-geometry_start).to_vec();
            let heights=room.mem.u32(buffer+SRF_HEIGHTMAP_OFFSET);
            let height_bytes=(ROOM_HEIGHTMAP_SIZE as u32)*(ROOM_HEIGHTMAP_SIZE as u32)*2;
            let floor=room.mem.slice(buffer+heights,height_bytes).to_vec();
            room.obj_setup();
            room.display.volumetric_shadows_on=true;
            room.room_uncompress(plan);
            assert_eq!(room.mem.slice(buffer+geometry_start,geometry_end-geometry_start),geometry,"visible vertices, UV, strips and materials unchanged");
            assert_eq!(room.mem.slice(buffer+heights,height_bytes),floor,"entire native physical floor identical");
            let texture_data=buffer+room.mem.u32(buffer+SRF_TEXTURE_OFFSET);
            let strip_data=buffer+room.mem.u32(buffer+SRF_TRIANGLE_OFFSET);
            let mut surface=[0usize;14];
            let mut ordinary=Vec::new();
            for (slot,mut read) in room.room_strips(strip_data) {
                let skipped=room.mem[texture_data+u32::from(slot)*8+4]&(ROOM_TEXTURE_FLAG_NODRAW|ROOM_TEXTURE_FLAG_NOSHADOW)!=0;
                let n=room.mem.u16(read); read+=2;
                for _ in 0..n {
                    let count=room.mem.u16(read);read+=2;
                    let mut tri=[0;3];
                    for v in 0..usize::from(count) {
                        tri[v%3]=room.mem.u16(read); read+=4;
                        if v<2 || skipped {continue;}
                        if let Some(group)=tri.iter().find_map(|&id|desert_shadow_pillar(id)) {
                            assert!(tri.iter().all(|&id|desert_shadow_pillar(id)==Some(group)));
                            surface[group]+=1;
                        } else {ordinary.push(tri);}
                    }
                }
            }
            assert_eq!(surface,DESERT_PILLAR_FACES,"all 620 genuine source pillar faces still drawn");
            let edges=buffer+room.mem.u32(buffer+SRF_EDGE_LINE_OFFSET);
            let actual=(0..u32::from(room.mem.u16(edges))).map(|i|[0,2,4,6].map(|j|room.mem.u16(edges+2+i*8+j))).collect::<Vec<_>>();
            let other=actual.iter().copied().filter(|e|e.iter().all(|&id|desert_shadow_pillar(id).is_none())).collect::<Vec<_>>();
            assert_eq!(other,edge_lines(&ordinary),"nonpillar room shadow edges exact");
            let vertex=buffer+geometry_start+2;
            let light:[f32;4]=room.mem.floats(GLOBAL_VOLUMETRIC_SHADOW_VECTOR_XYZZ);
            let light=[light[0],light[1],light[2]];
            for group in 0..14 {
                let lines=actual.iter().copied().filter(|e|desert_shadow_pillar(e[0])==Some(group)).collect::<Vec<_>>();
                let proxy=desert_shadow_prism(group);
                let mut winding=std::collections::BTreeMap::<(u16,u16),usize>::new();
                for [a,b,c] in proxy.iter().copied() {
                    for edge in [(a,b),(b,c),(c,a)] {*winding.entry(edge).or_default()+=1;}
                }
                assert!(winding.iter().all(|(&(a,b),&count)|count==1 && winding.get(&(b,a))==Some(&1)));
                assert_eq!(lines,edge_lines(&proxy));
                assert_eq!(lines.len(),if group<12 {18}else{30});
                assert!(lines.iter().all(|e|e[2]!=e[3]&&e.iter().all(|&id|desert_shadow_pillar(id)==Some(group))));
                // This is the exact native light-plane silhouette criterion.
                // A sealed tapered proxy has one connected six-edge loop,
                // never the disconnected slices from stacked caps.
                let mut graph=std::collections::BTreeMap::<u16,Vec<u16>>::new();
                for e in lines {
                    let [a,b,c,d]=e.map(|id|room.mem.floats::<3>(vertex+u32::from(id)*VERTEX_SIZE));
                    let plane=cross(minus(b,a),light);
                    if (dot(minus(c,a),plane)>0.)==(dot(minus(d,a),plane)>0.) {
                        graph.entry(e[0]).or_default().push(e[1]);
                        graph.entry(e[1]).or_default().push(e[0]);
                    }
                }
                assert_eq!(graph.len(),6,"group {group} actual silhouette, spin {rotation}");
                assert!(graph.values().all(|neighbors|neighbors.len()==2));
                let mut seen=std::collections::BTreeSet::new();
                let mut pending=vec![*graph.keys().next().unwrap()];
                while let Some(id)=pending.pop() {
                    if seen.insert(id) {pending.extend(graph[&id].iter().copied());}
                }
                assert_eq!(seen.len(),graph.len(),"one closed coherent caster");
            }
        }
    }

    #[test]
    fn wizard_city_shop_buildings_have_sealed_shadow_silhouettes_without_render_or_floor_changes() {
        use crate::world::test_room::TestRoom;
        let mut room=TestRoom::new();
        let srf=room.file("WIZCITY0",SDF_FILE_IS_SRF);
        let walls=room.file("WALLSET0",SDF_FILE_IS_DDD);
        for rotation in [0u16,16384,32768,49152] {
            let plan=RoomPlan{srf_file:srf,wall_file:walls,rotation,door_walls:NULL,defeated_objects:NULL,seed:3,object_group:0};
            room.obj_setup();
            room.display.volumetric_shadows_on=false;
            room.room_uncompress(plan);
            let buffer=room.common.roombuffer;
            let geometry_start=room.mem.u32(buffer+SRF_VERTEX_OFFSET);
            let geometry_end=room.mem.u32(buffer+SRF_TEXTURE_OFFSET)+MAX_ROOM_TEXTURE as u32*8;
            let geometry=room.mem.slice(buffer+geometry_start,geometry_end-geometry_start).to_vec();
            let heights=room.mem.u32(buffer+SRF_HEIGHTMAP_OFFSET);
            let height_bytes=(ROOM_HEIGHTMAP_SIZE as u32)*(ROOM_HEIGHTMAP_SIZE as u32)*2;
            let floor=room.mem.slice(buffer+heights,height_bytes).to_vec();
            room.obj_setup();
            room.display.volumetric_shadows_on=true;
            room.room_uncompress(plan);
            assert_eq!(room.mem.slice(buffer+geometry_start,geometry_end-geometry_start),geometry,"visible vertices, UV, strips and materials unchanged");
            assert_eq!(room.mem.slice(buffer+heights,height_bytes),floor,"entire native physical floor identical");
            let texture_data=buffer+room.mem.u32(buffer+SRF_TEXTURE_OFFSET);
            let strip_data=buffer+room.mem.u32(buffer+SRF_TRIANGLE_OFFSET);
            let mut surface=[0usize;4];
            let mut ordinary=Vec::new();
            for (slot,mut read) in room.room_strips(strip_data) {
                let skipped=room.mem[texture_data+u32::from(slot)*8+4]&(ROOM_TEXTURE_FLAG_NODRAW|ROOM_TEXTURE_FLAG_NOSHADOW)!=0;
                let n=room.mem.u16(read); read+=2;
                for _ in 0..n {
                    let count=room.mem.u16(read);read+=2;
                    let mut tri=[0;3];
                    for v in 0..usize::from(count) {
                        tri[v%3]=room.mem.u16(read); read+=4;
                        if v<2 || skipped {continue;}
                        if let Some(group)=tri.iter().find_map(|&id|wizard_city_shadow_building(id)) {
                            assert!(tri.iter().all(|&id|wizard_city_shadow_building(id)==Some(group)));
                            surface[group]+=1;
                        } else {ordinary.push(tri);}
                    }
                }
            }
            assert_eq!(surface,WIZARD_CITY_SHOP_CASTER_FACES,"all 316 genuine source shop caster faces still drawn");
            let edges=buffer+room.mem.u32(buffer+SRF_EDGE_LINE_OFFSET);
            let actual=(0..u32::from(room.mem.u16(edges))).map(|i|[0,2,4,6].map(|j|room.mem.u16(edges+2+i*8+j))).collect::<Vec<_>>();
            let other=actual.iter().copied().filter(|e|e.iter().all(|&id|wizard_city_shadow_building(id).is_none())).collect::<Vec<_>>();
            assert_eq!(other,edge_lines(&ordinary),"all unrelated perimeter and furnishing shadow edges exact");
            let vertex=buffer+geometry_start+2;
            let light:[f32;4]=room.mem.floats(GLOBAL_VOLUMETRIC_SHADOW_VECTOR_XYZZ);
            let light=[light[0],light[1],light[2]];
            for group in 0..4 {
                let lines=actual.iter().copied().filter(|e|wizard_city_shadow_building(e[0])==Some(group)).collect::<Vec<_>>();
                let proxy=wizard_city_shadow_gable(group);
                let mut winding=std::collections::BTreeMap::<(u16,u16),usize>::new();
                for [a,b,c] in proxy.iter().copied() {
                    for edge in [(a,b),(b,c),(c,a)] {*winding.entry(edge).or_default()+=1;}
                }
                assert!(winding.iter().all(|(&(a,b),&count)|count==1 && winding.get(&(b,a))==Some(&1)));
                assert_eq!(lines,edge_lines(&proxy));
                assert_eq!(lines.len(),if group<3 {24}else{30});
                assert!(lines.iter().all(|e|e[2]!=e[3]&&e.iter().all(|&id|wizard_city_shadow_building(id)==Some(group))));
                // This is the exact native light-plane silhouette criterion.
                // A sealed gabled building has one connected seven-edge loop,
                // never the disconnected slices from open shells and roofs.
                let mut graph=std::collections::BTreeMap::<u16,Vec<u16>>::new();
                for e in lines {
                    let [a,b,c,d]=e.map(|id|room.mem.floats::<3>(vertex+u32::from(id)*VERTEX_SIZE));
                    let plane=cross(minus(b,a),light);
                    if (dot(minus(c,a),plane)>0.)==(dot(minus(d,a),plane)>0.) {
                        graph.entry(e[0]).or_default().push(e[1]);
                        graph.entry(e[1]).or_default().push(e[0]);
                    }
                }
                assert_eq!(graph.len(),7,"group {group} actual silhouette, spin {rotation}");
                assert!(graph.values().all(|neighbors|neighbors.len()==2));
                let mut seen=std::collections::BTreeSet::new();
                let mut pending=vec![*graph.keys().next().unwrap()];
                while let Some(id)=pending.pop() {
                    if seen.insert(id) {pending.extend(graph[&id].iter().copied());}
                }
                assert_eq!(seen.len(),graph.len(),"one closed coherent caster");
            }
        }
    }

    #[test]
    fn edges_know_the_triangles_on_both_sides() {
        let square = [[0, 1, 2], [2, 1, 3]];
        assert_eq!(edge_lines(&square), [[0, 1, 2, 2], [1, 2, 0, 3], [2, 0, 1, 1], [1, 3, 2, 2], [3, 2, 1, 1]]);
        assert_eq!(edge_lines(&[]), [[0; 4]; 0]);
    }

    #[test]
    fn there_are_not_more_edges_than_can_be_counted() {
        let apart: Vec<[u16; 3]> = (0..21844).map(|i| [i * 3, i * 3 + 1, i * 3 + 2]).collect();
        assert_eq!(edge_lines(&apart).len(), 65532);
        let fan: Vec<[u16; 3]> = (1..65535).map(|i| [0, i, i + 1]).collect();
        assert_eq!(edge_lines(&fan).len(), 65535);
    }
}

#[cfg(test)]
mod hollow_throne_cutaway_tests {
    use super::*;
    use crate::{graphics::camera::Camera, world::{test_room::TestRoom, wizard_visibility::triangle_key}};
    use std::collections::HashSet;

    #[test]
    fn hollow_throne_native_linked_crown_cuts_per_view_and_restores_in_opposite_camera() {
        let mut room = TestRoom::new();
        let file = room.file("ABYSSF0", SDF_FILE_IS_SRF);
        let walls = room.file("WALLSET0", SDF_FILE_IS_DDD);
        room.obj_setup();
        room.map_enter_room(file, walls, -1);
        assert!(room.room.wizard_camera.as_ref().unwrap().uses_cutaway());

        // Read the actual source mesh, independent of the component builder.
        let mut read = file + room.sdf_read_unsigned_int(file + SRF_TRIANGLE_OFFSET);
        let mut core = HashSet::new();
        let mut wings: [HashSet<[u16;3]>;6] = std::array::from_fn(|_| HashSet::new());
        let mut protected = HashSet::new();
        for slot in 0..MAX_ROOM_TEXTURE {
            let count = room.sdf_read_unsigned_short(read);
            read += 2;
            for _ in 0..count {
                let ids = triangle_key([0,4,8].map(|offset| room.sdf_read_unsigned_short(read+offset)));
                read += 12;
                if ids.iter().all(|&v| matches!(v,1307..=1490 | 1551..=1734 | 1795..=1835)) {
                    assert!(matches!(slot,8|10|11));
                    core.insert(ids);
                } else if let Some(i) = [1491,1511,1531,1735,1755,1775].into_iter().position(|first|
                    ids.iter().all(|v| (first..=first+19).contains(v))) {
                    wings[i].insert(ids);
                } else {
                    protected.insert(ids);
                }
            }
        }
        assert_eq!(core.len(),656);
        assert!(wings.iter().all(|group| group.len()==34));
        assert!(protected.len() > 2000);
        // Check that the authored source faces still exist in the built native
        // strips; the cutaway must operate on render keys, not alternate geometry.
        let triangle_ptr = room.common.roombuffer + room.mem.u32(room.common.roombuffer + SRF_TRIANGLE_OFFSET);
        let mut rendered = HashSet::new();
        for (_, mut p) in room.room_strips(triangle_ptr) {
            let count = room.mem.u16(p);
            p += 2;
            for _ in 0..count {
                let n = u32::from(room.mem.u16(p));
                p += 2;
                for i in 2..n {
                    rendered.insert(triangle_key([i-2,i-1,i].map(|corner| room.mem.u16(p+4*corner))));
                }
                p += 4*n;
            }
        }
        assert!(core.is_subset(&rendered));
        assert!(wings.iter().all(|group| group.is_subset(&rendered)));
        let floor_points = [[0.,24.],[0.,-10.],[-18.,25.],[18.,25.],[0.,0.]];
        let height_before = floor_points.map(|[x,y]| room.room_heightmap_height(room.common.roombuffer,x,y));

        // Actual camera dispatch with two local players watching opposite
        // sides. The first view cuts the entire crown, the second sees it.
        let first = room.spawn_player([0.,24.], 0);
        room.object.global_spawn_class = 0;
        let second = room.spawn("CPLAYER", [0.,-10.], TEAM_GOOD, 0);
        room.mem.set_u16(LOCAL_PLAYER_CHARACTER+2, second.number());
        room.input.player_device_type = [PLAYER_DEVICE_KEYBOARD,PLAYER_DEVICE_JOYSTICK_1,0,0];
        room.mem.set(first.z(),height_before[0]);
        room.mem.set(second.z(),height_before[1]);
        room.engine.play_game_active = true;
        let north = Camera { turn:[0,6500],turn_add:[0;2],distance:45.,wanted_distance:45.,
            target:[0.,24.,height_before[0]+1.2] };
        let south = Camera { turn:[32768,6500],turn_add:[0;2],distance:35.,wanted_distance:35.,
            target:[0.,-10.,height_before[1]+1.2] };
        for shown in [Some(0), None, Some(1), Some(0)] {
            room.split.shown = shown;
            let camera = if shown == Some(1) { &south } else { &north };
            room.set_shared_camera(camera);
            assert_eq!(room.mem.floats::<3>(CAMERA_XYZ), camera.place(),"requested orbit stays exact");
            let cache = room.room.wizard_camera.as_ref().unwrap();
            assert!(cache.hidden().is_disjoint(&protected),"floor and unrelated architecture stays drawn");
            if shown == Some(1) {
                assert!(core.is_disjoint(cache.hidden()),"opposite split camera sees whole throne");
            } else {
                assert!(core.is_subset(cache.hidden()),"every crown/trim/seal face hidden as one assembly");
                assert!(core.iter().all(|&ids| cache.hidden_component_triangle(ids)));
            }
        }
        room.split.shown = None;
        // A ray into the left middle pillar must hide it, not the rest of
        // the throne. This checks the exact independent authored grouping.
        let cache = room.room.wizard_camera.as_mut().unwrap();
        let desired = [-18.,60.,16.];
        assert_eq!(cache.resolve_cutaway(desired,&[[-18.,25.,3.]]),desired);
        assert!(wings[1].is_subset(cache.hidden()));
        assert!(core.is_disjoint(cache.hidden()));
        assert!(wings[4].is_disjoint(cache.hidden()));
        assert!(protected.is_disjoint(cache.hidden()));
        let clear = [0.,-20.,14.];
        assert_eq!(cache.resolve_cutaway(clear,&[[0.,24.,3.]]),clear);
        assert!(cache.hidden().is_empty());
        assert_eq!(height_before, floor_points.map(|[x,y]|
            room.room_heightmap_height(room.common.roombuffer,x,y)));
    }
}
