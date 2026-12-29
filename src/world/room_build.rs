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
        // The dice of the game shouldn't depend on the room
        let old_random = self.random.next_random;

        let buffer = self.common.roombuffer;
        let mut build = RoomBuild {
            plan,
            forest: self.forest_room_number(plan.srf_file),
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
        self.room.wizard_camera = if tower || oasis {
            let visible = self.room_tagged_triangles(
                &build,
                ROOM_TEXTURE_FLAG_NODRAW | ROOM_TEXTURE_FLAG_ALPHATRANS | ROOM_TEXTURE_FLAG_PAPERDOLL,
            );
            let corners = visible.into_iter()
                .filter(|&(texture, _)| {
                    let flags = self.mem[build.textures + u32::from(texture) * 8 + 4];
                    // In the fortress, flags 35 also describe carved facade trim,
                    // not only black doors. Keep actual door/portal slots protected.
                    crate::world::room::cutaway_material(flags)
                        || (fortress && matches!(texture, 9 | 12 | 13 | 24))
                })
                .map(|(_, tri)| (tri, tri.map(|v| self.mem.floats::<3>(build.vertices + u32::from(v) * VERTEX_SIZE))));
            Some(crate::world::wizard_visibility::TowerVisibility::new_cutaway(corners))
        } else {
            None
        };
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
        self.room_spawn_all(plan);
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
    fn room_build_vertices(&mut self, build: &mut RoomBuild) {
        self.room_build_start(build, SRF_VERTEX_OFFSET);
        // How many there are comes first
        build.write += 2;
        build.vertices = build.write;

        let read = self.room_plan_part(build.plan, SRF_VERTEX_OFFSET);
        let place = RoomPlace::new([0.0; 3], build.plan.rotation);
        for i in 0..self.sdf_read_unsigned_short(read) as u32 {
            let [x, y, z] = self.srf_xyz(read + 2 + i * 6);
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
            let sewer_grate = passage && connected
                && self.mem.slice(room_textures + 32 + 8, 8) == b"MPZDRAIN"
                && self.mem.slice(room_textures + 32 + 4 * 8, 8) == b"MPZMOSS\0";
            let room_texture = if sewer_grate && texture.number == 1 {
                4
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
                self.room_build_triangle(build, vertices.map(|i| i.vertex), tex_vertices, room_texture);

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
    /// invisible 11–12ft wall across the black aperture. Use the exact
    /// source aperture (slot 25), actual graph edge, owner and height:
    /// never discard low side roots (slot 12), tree trunks, inactive or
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
            if ids.iter().any(|&v|v>=nv||look.vertex_owner(v)!=0){continue;}
            let [Some(a),Some(b),Some(c)]=ids.map(xyz) else {continue;};
            let points=[a,b,c];
            let mut matching=apertures.iter().filter(|(base,out,depth,half,_)|{
                points.iter().all(|p|{
                    let dx=p[X]-base[X];let dy=p[Y]-base[Y];
                    let side=-out[Y]*dx+out[X]*dy;
                    let forward=out[X]*dx+out[Y]*dy;
                    side.abs()<=half*2.30+0.001 && forward.abs()<=depth*3.60+0.001 &&
                        p[Z]>=base[Z]+3.0
                })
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

    /// The edges of the triangles, for the volumetric shadows.
    fn room_build_edge_lines(&mut self, build: &mut RoomBuild) {
        self.room_build_start(build, SRF_EDGE_LINE_OFFSET);
        self.mem.set_u16(build.write, 0);
        if !self.display.volumetric_shadows_on {
            return;
        }
        let mut triangles = self.room_strip_triangles(build, ROOM_TEXTURE_FLAG_NODRAW | ROOM_TEXTURE_FLAG_NOSHADOW);
        if let Some(look) = self.room.forest.as_ref().filter(|f| f.is_city()) {
            triangles.retain(|triangle| !look.tree_triangle(*triangle));
        }
        if let Some(look)=self.room.forest.as_ref().filter(|f|f.has_art()) {
            triangles.retain(|tri|!look.replaced_triangle(*tri));
        }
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
