// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

use crate::graphics::gl;
use crate::prelude::*;
use crate::world::forest_look::{
    bounds_outside, multiplied, ForestLook, ForestView, Shown, StripGroup, CITY, CITY_GATES,
};
use crate::world::room_build::RoomPlan;
use crate::world::room_light::RoomLight;
use crate::world::wizard_visibility::{triangle_key, TriangleKey};

pub const ROOM_CEILING_BUMP_Z: f32 = 18.0;
pub const ROOM_HEIGHTMAP_Z: f32 = 40.0;
pub const ROOM_HEIGHTMAP_SCALE: f32 = 0.00244140625; // ROOM_HEIGHTMAP_Z / 16384...  for the heightmap return function...
pub const ROOM_HEIGHTMAP_SIZE: i32 = 1024; // Heightmap is 2048x2048, 16 values per square foot
pub const ROOM_HEIGHTMAP_PRECISION: f32 = 4.0; // Each foot of room is sampled this many times (square for a square foot)
pub const ROOM_HEIGHTMAP_BIAS: f32 = 0.125; // Should be 0.5/precision...  Used to help out with rounding...
pub const ROOM_HEIGHTMAP_BORDER: i16 = 64; // Size of border on any side...
pub const ROOM_PIT_HIGH_LEVEL: f32 = -14.0;
pub const ROOM_PIT_HURT_LEVEL: f32 = -28.0;
pub const ROOM_PIT_LOW_LEVEL: f32 = -30.0;
pub const ONE_OVER_512: f32 = 0.001953125;
pub const ONE_OVER_256: f32 = 0.00390625;
pub const MAX_ROOM_TEXTURE: u16 = 32;
pub const WALL_TEXTURE_SCALE: f32 = 0.050; // Wall texture repeats every 20ft...
pub const ROOM_WALL_FLAG_LOW_NORMAL_WALL: u8 = 0;
pub const ROOM_WALL_FLAG_LOW_NO_TRIM_WALL: u8 = 1;
pub const ROOM_WALL_FLAG_LOW_NO_WALL: u8 = 2;
pub const ROOM_WALL_FLAG_LOW_DOOR: u8 = 3;
pub const ROOM_WALL_FLAG_LOW_SHUTTER: u8 = 4;
pub const ROOM_WALL_FLAG_LOW_PASSAGE: u8 = 5;
pub const ROOM_WALL_FLAG_LOW_BOSS_DOOR: u8 = 6;
pub const ROOM_WALL_FLAG_LOW_CRACKED_DOOR: u8 = 7;
pub const ROOM_WALL_FLAG_LOW_SECRET_DOOR: u8 = 8;
pub const ROOM_TEXTURE_FLAG_NOLINE: u8 = 1;
pub const ROOM_TEXTURE_FLAG_NOHEIGHT: u8 = 2;
pub const ROOM_TEXTURE_FLAG_FLOORTEX: u8 = 4;
pub const ROOM_TEXTURE_FLAG_NODRAW: u8 = 8;
pub const ROOM_TEXTURE_FLAG_ALPHATRANS: u8 = 16;
pub const ROOM_TEXTURE_FLAG_NOSHADOW: u8 = 32;
pub const ROOM_TEXTURE_FLAG_PAPERDOLL: u8 = 64;
pub const ROOM_TEXTURE_FLAG_SMOOTH: u8 = 128;

pub(super) fn cutaway_material(flags: u8) -> bool {
    let portal_mask = ROOM_TEXTURE_FLAG_NOLINE | ROOM_TEXTURE_FLAG_NOHEIGHT | ROOM_TEXTURE_FLAG_NOSHADOW;
    flags & (ROOM_TEXTURE_FLAG_NODRAW | ROOM_TEXTURE_FLAG_ALPHATRANS | ROOM_TEXTURE_FLAG_PAPERDOLL) == 0
        && flags & portal_mask != portal_mask
}
pub const SCREEN_FORE_SCALE: f32 = -ZNEAR;
pub const ROOM_WORKMODE_VERTEX: u8 = 0;
pub const ROOM_WORKMODE_WAYPOINT: u8 = 1;
pub const ROOM_WORKMODE_BRIDGE: u8 = 2;
pub const ROOM_WORKMODE_OBJECT: u8 = 3;

/// Visual opening only, fitted to the inner face of the native authored gate.
/// The original transition actor and heightmap do not use this polygon.
#[derive(Clone, Copy)]
pub(super) struct CastlePortal {
    pub(super) center: [f32; 3],
    pub(super) opening: [[f32; 3]; 19],
}

pub struct RoomState {
    pub global_room_changed: bool,
    pub global_room_active_group: u16,
    pub plopping_bridge: bool,
    pub room_select_num: u16,
    pub room_select_list: [u16; 8192],
    pub room_select_index: u16,
    pub room_select_flag: [u16; 8192],
    pub room_select_axes: [u8; 8192],
    pub room_autotrim_select_count: [u16; 3],
    pub room_waypoint_traversed: [u8; 128],
    pub room_waypoint_initial: [u8; 128],
    pub room_waypoint_distance: [f32; 128],
    pub global_new_tex_vertex: u16,
    pub autotrim_length: f32,
    pub autotrim_offset: f32,
    pub autotrim_scaling: f32,
    pub global_room_active_object: u16,
    pub global_room_active_object_data: Ptr,
    pub num_room_copy_vertex: u32,
    pub num_room_copy_triangle: u32,
    pub room_copy_vertex_original: [u16; 5000],
    pub room_copy_triangle_texture: [u16; 5000],
    pub room_editor_texture: [u32; 32],
    /// = WATER_TYPE_WATER;
    pub room_water_type: u8,
    /// = 0;
    pub room_metal_box_item: u16,
    /// = -2.0f;
    pub room_water_level: f32,
    /// If the room belongs to the Forest
    pub forest: Option<ForestLook>,
    pub(crate) desert_passages: bool,
    // The two authored Castle Town entrances, for the open-door visual pass only.
    pub(super) castle_portals: Vec<CastlePortal>,
    /// WIZAPP0 supplies its own rock mouth and masonry portal. Only the actor art is redundant.
    pub(crate) wizard_approach_portals: bool,
    pub(crate) wizard_abyss_portal: bool,
    pub(crate) wizard_abyss_images: [u32; 32],
    pub(crate) wizard_camera: Option<crate::world::wizard_visibility::TowerVisibility>,
    /// Opaque city buildings cast a view-only collision, separate from cutaway walls.
    pub(crate) city_camera: Option<crate::world::wizard_visibility::TowerVisibility>,
    pub(crate) desert_backdrop: bool,
    pub(crate) desert_contact_shadows: bool,
    pub(super) desert_strips: Vec<(u8, Ptr)>,
    pub(super) dense_city: Option<DenseCityLook>,
    pub(super) forest_mesh: Option<ForestMesh>,
    pub(crate) resident_volume: Option<([f32; 4], std::sync::Arc<Vec<crate::graphics::raster::ResidentVertex>>)>,
}

impl RoomState {
    pub(crate) fn uses_dense_city_shadows(&self) -> bool {
        self.dense_city.is_some()
    }
}

pub(super) struct DenseCityLook {
    strips: Vec<(u8, Ptr)>,
    groups: Vec<Vec<StripGroup>>,
    corners: std::collections::HashMap<Ptr, Vec<DenseCorner>>,
    depth_prepass: bool,
    is_gnome_town: bool,
    is_castle_town: bool,
}

/// Immutable native strips, retaining the original vertex IDs for forest visibility.
pub(super) struct ForestStripCache {
    ids: Vec<u16>,
    triangles: Vec<(u16, DenseCorner)>,
    owners: Vec<u8>,
}
pub(super) struct ForestMesh {
    strips: Vec<Vec<ForestStripCache>>,
    resident: Vec<std::cell::RefCell<Option<ResidentTexture>>>,
    uniform_owners: Vec<bool>,
}
struct ResidentTexture {
    light: RoomLight,
    vertices: std::sync::Arc<Vec<crate::graphics::raster::ResidentVertex>>,
    representatives: Vec<(u8, u16)>,
}

/// One immutable corner from the assembled room, with the same UV and lighting
/// values the ordinary strip drawing path reads from the room buffer each frame.
struct DenseCorner {
    id: u16,
    xyz: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
    smooth_light: u8,
    flat_light: u8,
}

impl DenseCorner {
    fn color(&self, layer: RoomLayer, flags: u8, light: RoomLight) -> [u8; 3] {
        let brightness = if flags & ROOM_TEXTURE_FLAG_SMOOTH != 0 { self.smooth_light } else { self.flat_light };
        match layer {
            RoomLayer::Solid if flags & ROOM_TEXTURE_FLAG_PAPERDOLL != 0 => [((brightness as u16 + 255) >> 1) as u8; 3],
            RoomLayer::Solid => light.color(brightness, self.xyz[2]),
            _ => [brightness; 3],
        }
    }
}

impl DenseCityLook {
    /// GPU drawing in the Gnome town is faster without submitting the opaque mesh twice.
    /// The software renderer still benefits from the depth summary, including GPU fallback.
    fn uses_depth_prepass(&self, gpu_active: bool) -> bool {
        self.depth_prepass && !(self.is_gnome_town && gpu_active)
    }

    // All six native world axes are bounded by the unit vertex normals; the
    // expanded silhouette can extend by at most line_size on each dimension.
    // Extra epsilon also protects exact clip-plane contacts.
    fn visible(&self, line_size: f32) -> Vec<Vec<(Ptr, u16)>> {
        let matrix = multiplied(&gl::get_matrix(gl::PROJECTION_MATRIX), &gl::get_matrix(gl::MODELVIEW_MATRIX));
        let margin = line_size.abs() + 0.1;
        self.groups
            .iter()
            .map(|groups| {
                groups
                    .iter()
                    .filter(|group| {
                        let [a, b] = group.bounds;
                        bounds_outside(&matrix, [a.map(|v| v - margin), b.map(|v| v + margin)]) == 0
                    })
                    .map(|group| (group.start, group.count))
                    .collect()
            })
            .collect()
    }
}

/// What's drawn with the triangles of a room.
#[derive(Clone, Copy, PartialEq)]
enum RoomLayer {
    Solid,
    Transparent,
    Outline,
}

impl RoomLayer {
    /// TRUE for textures with triangles in this layer.
    fn has(self, flags: u8) -> bool {
        let is_transparent = flags & ROOM_TEXTURE_FLAG_ALPHATRANS != 0;
        flags & ROOM_TEXTURE_FLAG_NODRAW == 0
            && match self {
                RoomLayer::Solid => !is_transparent,
                RoomLayer::Transparent => is_transparent,
                RoomLayer::Outline => flags & ROOM_TEXTURE_FLAG_NOLINE == 0,
            }
    }
}

/// The parts of an uncompressed room, while it's drawn.
struct RoomDrawing<'a> {
    vertices: Ptr,
    tex_vertices: Ptr,
    triangles: Ptr,
    textures: Ptr,
    light: RoomLight,
    forest: Option<ForestView>,
    dense_city: Option<Vec<Vec<(Ptr, u16)>>>,
    dense_mesh: Option<&'a DenseCityLook>,
    forest_mesh: Option<&'a ForestMesh>,
    cutaway: Option<&'a std::collections::HashSet<TriangleKey>>,
    line_size: f32,
    line_xyz: Ptr,
}

impl RoomDrawing<'_> {
    fn hides(&self, ids: TriangleKey) -> bool {
        self.cutaway.is_some_and(|mask| mask.contains(&triangle_key(ids)))
    }

    fn visible_corners<'b>(&'b self, corners: &'b [DenseCorner]) -> impl Iterator<Item = &'b DenseCorner> + 'b {
        corners.chunks_exact(3).filter(move |tri| !self.hides([tri[0].id, tri[1].id, tri[2].id])).flatten()
    }

    fn outline_size(&self, texture: u8, z: f32) -> f32 {
        if self.dense_mesh.is_some_and(|mesh| mesh.is_castle_town) {
            self.line_size * castle_outline_scale(texture, z)
        } else {
            self.line_size
        }
    }
}

/// The Castle's detailed trim is narrower than the default expanded back shell.
/// Preserve the stone battlement silhouette, while keeping the small props inked
/// instead of letting an expanded face extend beyond their thin geometry.
fn castle_outline_scale(texture: u8, z: f32) -> f32 {
    match texture {
        15 | 16 | 19 | 23 | 24 | 28 | 29 => 0.27,
        11 => 0.45,
        4 | 5 | 25 => 0.35 + 0.65 * ((z - 2.0) / 3.0).clamp(0.0, 1.0),
        _ => 1.0,
    }
}

/// How far from the second gate of the city the players are, and how much to the side.
const CITY_PILLAR: [f32; 2] = [3.5, 2.8];
/// The Forest has stronger outlines.
const FOREST_LINE_SCALE: f32 = 1.25;

/// Where a compressed room is drawn: it's turned around its center, and then moved.
#[derive(Clone, Copy)]
pub struct RoomPlace {
    xyz: [f32; 3],
    pub rotation: u16,
    sine: f32,
    cosine: f32,
}

impl RoomPlace {
    pub fn new(xyz: [f32; 3], rotation: u16) -> Self {
        let angle = rotation as f32 * (2.0 * PI / 65536.0);
        RoomPlace { xyz, rotation, sine: sin(angle), cosine: cos(angle) }
    }

    pub fn apply(&self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        let [x, y] = self.apply_flat([x, y]);
        [x, y, z + self.xyz[Z]]
    }

    /// For what has no height
    pub fn apply_flat(&self, xy: [f32; 2]) -> [f32; 2] {
        let [x, y] = self.turn(xy);
        [x + self.xyz[X], y + self.xyz[Y]]
    }

    /// Only turns it around the center of the room
    pub fn turn(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        [self.cosine * x - self.sine * y, self.sine * x + self.cosine * y]
    }
}

impl Default for RoomState {
    fn default() -> Self {
        Self {
            global_room_changed: false,
            global_room_active_group: 0,
            plopping_bridge: false,
            room_select_num: 0,
            room_select_list: [0; 8192],
            room_select_index: 0,
            room_select_flag: [0; 8192],
            room_select_axes: [0; 8192],
            room_autotrim_select_count: [0; 3],
            room_waypoint_traversed: [0; 128],
            room_waypoint_initial: [0; 128],
            room_waypoint_distance: [0.0; 128],
            global_new_tex_vertex: 0,
            autotrim_length: 0.0,
            autotrim_offset: 0.0,
            autotrim_scaling: WALL_TEXTURE_SCALE,
            global_room_active_object: 0,
            global_room_active_object_data: NULL,
            num_room_copy_vertex: 0,
            num_room_copy_triangle: 0,
            room_copy_vertex_original: [0; 5000],
            room_copy_triangle_texture: [0; 5000],
            room_editor_texture: [0; 32],
            room_water_type: WATER_TYPE_WATER,
            room_metal_box_item: 0,
            room_water_level: -2.0,
            forest: None,
            desert_passages: false,
            castle_portals: vec![],
            wizard_approach_portals: false,
            wizard_abyss_portal: false,
            wizard_abyss_images: [0; 32],
            wizard_camera: None,
            city_camera: None,
            desert_backdrop: false,
            desert_contact_shadows: false,
            desert_strips: vec![],
            dense_city: None,
            forest_mesh: None,
            resident_volume: None,
        }
    }
}

impl Game {
    /// float room_heightmap_height(unsigned char* data, float fx, float fy)
    /// {
    /// //  This function returns the height of the room at the desired xy position...
    /// //      data is the start of the uncompressed room data...
    /// signed short x, y, z;
    /// signed short* heightmap_data;
    /// // Read the room header to find where our heightmap data is...
    /// heightmap_data = ((signed short*) (data + (*((unsigned int*) (data+SRF_HEIGHTMAP_OFFSET)))));
    /// // Offset into the heightmap...
    /// x = (((signed short) ((fx*ROOM_HEIGHTMAP_PRECISION) + (ROOM_HEIGHTMAP_SIZE>>1))) & (ROOM_HEIGHTMAP_SIZE-1));
    /// y = (((signed short) ((fy*ROOM_HEIGHTMAP_PRECISION) + (ROOM_HEIGHTMAP_SIZE>>1))) & (ROOM_HEIGHTMAP_SIZE-1));
    /// // Read the value...
    /// z = (*(heightmap_data+(y*ROOM_HEIGHTMAP_SIZE)+x));
    /// // Convert the value (signed short) into our final height value (float)
    /// return (z*ROOM_HEIGHTMAP_SCALE);
    /// }
    /// Wrapper for macro above...  So I can call in weird places...
    pub fn room_heightmap_height_slow(&self, data: Ptr, x: f32, y: f32) -> f32 {
        self.room_heightmap_height(data, x, y)
    }

    /// This function spawns all of the characters & particles in the room...
    /// Doors too...
    pub fn room_spawn_all(&mut self, plan: RoomPlan) {
        let RoomPlan { srf_file, rotation, door_walls, defeated_objects, seed, mut object_group, .. } = plan;

        // Make sure we don't break things...
        let old_object_data = self.script.current_object_data;
        let old_object_item = self.script.current_object_item;

        // Find the rotation info...
        let x: f32 = 0.0;
        let y: f32 = 0.0;
        let z: f32 = 0.0;
        let angle = rotation as f32 * (2.0 * PI / 65536.0);
        let sine = sin(angle);
        let cosine = cos(angle);

        // Read the object group data...
        let mut object_group_data = srf_file + self.sdf_read_unsigned_int(srf_file + SRF_OBJECT_GROUP_OFFSET);
        let num_group = self.sdf_read_unsigned_short(object_group_data);
        object_group_data += 2;
        let mut num_object: u16;
        let mut script: Ptr;
        let mut temp_xyz: [f32; 3] = [0.0; 3];
        let mut vertex_xyz: [f32; 3] = [0.0; 3];
        // The Gurmmeroff arena retains the two outer native lizards.
        // Skip only the two inner records, keeping all source IDs and
        // native PTRAP/reward/chest semantics unchanged.
        let gurmmeroff_horde=self.sdf_find_filetype("SEWERBS0",SDF_FILE_IS_SRF);
        let gurmmeroff_horde=gurmmeroff_horde!=NULL &&
            self.sdf_index_get_data(gurmmeroff_horde)==srf_file && num_group==1;
        // Gravekeeper remains concurrent with a smaller original horde.
        // Keep the four authored barrel successors and two original zombies;
        // source object IDs and room layout remain identical for old saves.
        let gravekeeper_horde = self.sdf_find_filetype("CELLRBS1", SDF_FILE_IS_SRF);
        let gravekeeper_horde = gravekeeper_horde != NULL
            && self.sdf_index_get_data(gravekeeper_horde) == srf_file;
        if num_group > 0 {
            // Make sure the object group is valid...
            object_group %= num_group;

            // Skip through data to get to the current group...
            for _i in 0..object_group {
                num_object = self.sdf_read_unsigned_short(object_group_data);
                object_group_data += 2;
                object_group_data += 22 * num_object as u32;
            }

            // Spawn each object...
            let mut object_number: u8 = 0;
            num_object = self.sdf_read_unsigned_short(object_group_data);
            object_group_data += 2;
            for i in 0..num_object {
                // Seed the random number generator...
                self.random.next_random = seed + i;

                // Check the object's percent chance of spawning...
                let chance = self.random_number();
                if chance <= ((self.mem[object_group_data + 13] & 240) as i32 * 255 / 240) as u8 {
                    // Check this object's name, and make sure it's null terminated...
                    self.mem[object_group_data + 12] = 0;
                    let length = self.mem.strlen(object_group_data) as u16;
                    if length > 4 {
                        // Is it a .RUN or .SRC file?
                        if ((self.mem[object_group_data + (length as u32 - 1)] == b'N'
                            && self.mem[object_group_data + (length as u32 - 2)] == b'U'
                            && self.mem[object_group_data + (length as u32 - 3)] == b'R')
                            || (self.mem[object_group_data + (length as u32 - 1)] == b'C'
                                && self.mem[object_group_data + (length as u32 - 2)] == b'R'
                                && self.mem[object_group_data + (length as u32 - 3)] == b'S'))
                            && self.mem[object_group_data + (length as u32 - 4)] == b'.'
                        {
                            // Yup, but is it a particle or a character?  Check prefix...
                            let mut type_ = CHARACTER;
                            if self.mem[object_group_data] == b'P' {
                                type_ = PARTICLE;
                            }

                            // Find the spawn coordinates...
                            {
                                temp_xyz[X] =
                                    self.sdf_read_unsigned_short(object_group_data + 16) as i16 as f32 * ONE_OVER_256;
                                temp_xyz[Y] =
                                    self.sdf_read_unsigned_short(object_group_data + 18) as i16 as f32 * ONE_OVER_256;
                                temp_xyz[Z] =
                                    self.sdf_read_unsigned_short(object_group_data + 20) as i16 as f32 * ONE_OVER_256;
                                vertex_xyz[X] = cosine * temp_xyz[X] - sine * temp_xyz[Y] + x;
                                vertex_xyz[Y] = sine * temp_xyz[X] + cosine * temp_xyz[Y] + y;
                                vertex_xyz[Z] = temp_xyz[Z] + z;
                            }

                            // Find the file...
                            self.mem[object_group_data + (length as u32 - 4)] = 0;
                            script = self.sdf_find_filetype(object_group_data, SDF_FILE_IS_RUN);
                            self.mem[object_group_data + (length as u32 - 4)] = b'.';
                            if script != NULL {
                                script = self.sdf_index_get_data(script);
                                self.object.global_spawn_team = self.mem[object_group_data + 14];

                                if type_ == CHARACTER {
                                    // Determine subtype of character (particles don't have subtypes...  but misc7 is set after spawning for 'em...)
                                    self.object.global_spawn_subtype = self.mem[object_group_data + 13] & 15;
                                    match self.object.global_spawn_subtype {
                                        0 => {
                                            // Default...
                                            self.object.global_spawn_subtype = self.random_number();
                                            self.object.global_spawn_subtype &= 63;
                                        }
                                        1 => {
                                            // Captain...
                                            self.object.global_spawn_subtype = self.random_number();
                                            self.object.global_spawn_subtype =
                                                self.object.global_spawn_subtype & 63 | 64;
                                        }
                                        2 => {
                                            // Super Captain...
                                            self.object.global_spawn_subtype = self.random_number();
                                            self.object.global_spawn_subtype =
                                                self.object.global_spawn_subtype & 63 | 128;
                                        }
                                        3 => {
                                            // Random...
                                            self.object.global_spawn_subtype = self.random_number();
                                        }
                                        4 => {
                                            // Subtype 0...
                                            self.object.global_spawn_subtype = 0;
                                        }
                                        5 => {
                                            // Subtype 1...
                                            self.object.global_spawn_subtype = 64;
                                        }
                                        6 => {
                                            // Subtype 2...
                                            self.object.global_spawn_subtype = 128;
                                        }
                                        7 => {
                                            // Subtype 3...
                                            self.object.global_spawn_subtype = 192;
                                        }
                                        _ => {
                                            // Cases 8-15...  For specifying eqcol01 more precisely...
                                            self.object.global_spawn_subtype =
                                                (self.object.global_spawn_subtype - 8) << 5;
                                        }
                                    }
                                }

                                // Stuff for remembering which objects to spawn on room re-entry...
                                let mut do_spawn: u8 = 1;
                                if defeated_objects != NULL && type_ == CHARACTER && object_number < 64 {
                                    do_spawn = self.mem[defeated_objects + (object_number >> 3) as u32];
                                    do_spawn = ((do_spawn >> (object_number & 7)) + 1) & 1;
                                }

                                if type_==CHARACTER {
                                    do_spawn=self.abyss_gate_spawn(object_number,do_spawn);
                                    self.object.global_spawn_subtype=self.abyss_devourer_subtype(object_number,self.object.global_spawn_subtype);
                                }
                                if gurmmeroff_horde && num_object==36 && matches!(i,8|9)
                                    && self.mem.slice(object_group_data,11)==b"CLIZZER.RUN" {
                                    do_spawn=0;
                                }
                                if gravekeeper_horde && type_ == CHARACTER
                                    && matches!(object_number, 17..=23)
                                    && self.mem.slice(object_group_data, 10) == b"CZOMBI.RUN"
                                {
                                    do_spawn = 0;
                                }
                                if do_spawn != 0 {
                                    let child_data = self.obj_spawn(
                                        type_,
                                        vertex_xyz[X],
                                        vertex_xyz[Y],
                                        vertex_xyz[Z],
                                        script,
                                        65535,
                                    );
                                    if child_data != NULL {
                                        // Set the current frame to be the first frame of the stand action...
                                        if let Some(ch) = Character::from_ptr(child_data) {
                                            let mut model_data = self.model_slot_get_ptr(ch.base_model().ptr());
                                            if model_data != NULL {
                                                model_data += 8;
                                                self.mem.set(ch.frame(), self.mem.u16(model_data));
                                            }
                                            // Set the aitimer
                                            self.mem.set(ch.ai_timer(), 1);

                                            // Set the object number...
                                            self.mem[ch.room_object()] = object_number;
                                        } else if let Some(part) = Particle::from_ptr(child_data) {
                                            // Set misc7 for particles...
                                            self.mem[part.misc(7)] = self.mem[object_group_data + 13] & 15;
                                        }

                                        // Set the facing too...
                                        self.mem.set(
                                            Object::at(child_data).spin(),
                                            ((self.mem[object_group_data + 15] as u16) << 8) + rotation + 16384,
                                        );
                                    }
                                }
                                object_number += 1;
                            }
                        }
                    }
                }
                object_group_data += 22;
            }
        }

        // Spawn all of the doors...
        let mut read = srf_file + self.sdf_read_unsigned_int(srf_file + SRF_EXTERIOR_WALL_OFFSET);
        let num_exterior_wall = self.sdf_read_unsigned_short(read);
        read += 2;
        let mut vertex = self.sdf_read_unsigned_short(read + 3 * num_exterior_wall as u32 - 3);
        let mut vertex_data = srf_file + self.sdf_read_unsigned_int(srf_file + SRF_VERTEX_OFFSET);
        let num_vertex = self.sdf_read_unsigned_short(vertex_data);
        vertex_data += 2;
        script = self.sdf_find_filetype("CDOOR", SDF_FILE_IS_RUN);
        let mut found_door: bool;
        let mut last_vertex_xyz: [f32; 3] = [0.0; 3];
        let mut center_xyz: [f32; 3] = [0.0; 3];
        let mut perp_xyz: [f32; 3] = [0.0; 3];
        if script != NULL {
            script = self.sdf_index_get_data(script);
            for i in 0..num_exterior_wall {
                // Seed the random number generator...
                self.random.next_random = seed + i;

                let last_vertex = vertex;
                vertex = self.sdf_read_unsigned_short(read);
                read += 2;
                let door_flags = self.mem[read] & 15;
                read += 1;

                // Check the wall list to see if there's a door in this segment...
                let mut door_wall: u8 = 15;
                if door_walls != NULL {
                    found_door = false;
                    for j in 0..5u16 {
                        if self.mem[door_walls + j as u32] as u16 == i {
                            found_door = true;
                            door_wall = j as u8;
                        }
                    }
                } else {
                    found_door = true;
                }

                // Does this wall segment have a door hole cut in it?
                if door_flags >= ROOM_WALL_FLAG_LOW_DOOR && found_door {
                    // Yup, so find the midpoint of the wall segment...
                    if vertex < num_vertex && last_vertex < num_vertex {
                        {
                            temp_xyz[X] = self.sdf_read_unsigned_short(vertex_data + last_vertex as u32 * 6) as i16
                                as f32
                                * ONE_OVER_256;
                            temp_xyz[Y] = self.sdf_read_unsigned_short(vertex_data + last_vertex as u32 * 6 + 2) as i16
                                as f32
                                * ONE_OVER_256;
                            temp_xyz[Z] = self.sdf_read_unsigned_short(vertex_data + last_vertex as u32 * 6 + 4) as i16
                                as f32
                                * ONE_OVER_256;
                            vertex_xyz[X] = cosine * temp_xyz[X] - sine * temp_xyz[Y] + x;
                            vertex_xyz[Y] = sine * temp_xyz[X] + cosine * temp_xyz[Y] + y;
                            vertex_xyz[Z] = temp_xyz[Z] + z;
                        }
                        last_vertex_xyz[X] = vertex_xyz[X];
                        last_vertex_xyz[Y] = vertex_xyz[Y];
                        last_vertex_xyz[Z] = vertex_xyz[Z];
                        {
                            temp_xyz[X] = self.sdf_read_unsigned_short(vertex_data + vertex as u32 * 6) as i16 as f32
                                * ONE_OVER_256;
                            temp_xyz[Y] = self.sdf_read_unsigned_short(vertex_data + vertex as u32 * 6 + 2) as i16
                                as f32
                                * ONE_OVER_256;
                            temp_xyz[Z] = self.sdf_read_unsigned_short(vertex_data + vertex as u32 * 6 + 4) as i16
                                as f32
                                * ONE_OVER_256;
                            vertex_xyz[X] = cosine * temp_xyz[X] - sine * temp_xyz[Y] + x;
                            vertex_xyz[Y] = sine * temp_xyz[X] + cosine * temp_xyz[Y] + y;
                            vertex_xyz[Z] = temp_xyz[Z] + z;
                        }
                        center_xyz[X] = (last_vertex_xyz[X] + vertex_xyz[X]) * 0.5;
                        center_xyz[Y] = (last_vertex_xyz[Y] + vertex_xyz[Y]) * 0.5;
                        center_xyz[Z] = (last_vertex_xyz[Z] + vertex_xyz[Z]) * 0.5;
                        temp_xyz[X] = vertex_xyz[X] - last_vertex_xyz[X];
                        temp_xyz[Y] = vertex_xyz[Y] - last_vertex_xyz[Y];
                        perp_xyz[X] = -temp_xyz[Y];
                        perp_xyz[Y] = temp_xyz[X];
                        let perp_distance = sqrt(perp_xyz[X] * perp_xyz[X] + perp_xyz[Y] * perp_xyz[Y]) + 0.00000001;
                        perp_xyz[X] /= perp_distance;
                        perp_xyz[Y] /= perp_distance;
                        perp_xyz[X] *= -0.9;
                        perp_xyz[Y] *= -0.9;
                        center_xyz[X] += perp_xyz[X];
                        center_xyz[Y] += perp_xyz[Y];

                        self.object.global_spawn_team = TEAM_NEUTRAL;
                        self.object.global_spawn_subtype = 0;
                        if door_flags == ROOM_WALL_FLAG_LOW_DOOR {
                            self.object.global_spawn_subtype = 64;
                        }
                        if door_flags == ROOM_WALL_FLAG_LOW_SHUTTER {
                            self.object.global_spawn_subtype = 128;
                        }
                        self.object.global_spawn_subtype |= door_wall;
                        let child_data =
                            self.obj_spawn(CHARACTER, center_xyz[X], center_xyz[Y], center_xyz[Z], script, 65535);
                        if let Some(ch) = Character::from_ptr(child_data) {
                            // Set the current frame to be the first frame of the stand action...
                            let mut model_data = self.model_slot_get_ptr(ch.base_model().ptr());
                            if model_data != NULL {
                                model_data += 8;
                                self.mem.set(ch.frame(), self.mem.u16(model_data));
                            }
                            // Set the aitimer
                            self.mem.set(ch.ai_timer(), 1);

                            // Set the facing too...
                            self.mem.set(
                                ch.spin(),
                                (f64::atan2(temp_xyz[Y] as f64, temp_xyz[X] as f64) * 10430.37835047) as i32 as i16
                                    as u16
                                    + 16384,
                            );
                        }
                    }
                }
            }
        }

        // Make sure we don't break things...
        self.script.current_object_data = old_object_data;
        self.script.current_object_item = old_object_item;
    }

    /// This function modifies the object defeated list to randomly restock one fourth of
    /// the monsters in the room...  Does not restock neutral and good characters...
    pub fn room_restock_monsters(
        &mut self,
        srf_file: Ptr,
        object_defeated_list: Ptr,
        _difficulty: u8,
        seed: u16,
        mut object_group: u16,
    ) {
        let old_random = self.random.next_random;

        // Read the object group data...
        let mut object_group_data = srf_file + self.sdf_read_unsigned_int(srf_file + SRF_OBJECT_GROUP_OFFSET);
        let num_group = self.sdf_read_unsigned_short(object_group_data);
        object_group_data += 2;
        let mut num_object: u16;
        if num_group > 0 {
            // Make sure the object group is valid...
            object_group %= num_group;

            // Skip through data to get to the current group...
            for _i in 0..object_group {
                num_object = self.sdf_read_unsigned_short(object_group_data);
                object_group_data += 2;
                object_group_data += 22 * num_object as u32;
            }

            // Search for the object to restock...
            let mut object_number: u8 = 0;
            num_object = self.sdf_read_unsigned_short(object_group_data);
            object_group_data += 2;
            for i in 0..num_object {
                // Seed the random number generator...
                // Check the object's percent chance of spawning...
                self.random.next_random = old_random + i;
                let restock_chance = self.random_number();
                self.random.next_random = seed + i;
                let chance = self.random_number();
                if chance <= ((self.mem[object_group_data + 13] & 240) as i32 * 255 / 240) as u8 {
                    // Check this object's name, and make sure it's null terminated...
                    self.mem[object_group_data + 12] = 0;
                    let length = self.mem.strlen(object_group_data) as u16;
                    if length > 4 {
                        // Is it a .RUN or .SRC file?
                        if ((self.mem[object_group_data + (length as u32 - 1)] == b'N'
                            && self.mem[object_group_data + (length as u32 - 2)] == b'U'
                            && self.mem[object_group_data + (length as u32 - 3)] == b'R')
                            || (self.mem[object_group_data + (length as u32 - 1)] == b'C'
                                && self.mem[object_group_data + (length as u32 - 2)] == b'R'
                                && self.mem[object_group_data + (length as u32 - 3)] == b'S'))
                            && self.mem[object_group_data + (length as u32 - 4)] == b'.'
                        {
                            // Yup, but is it a particle or a character?  Check prefix...
                            let mut type_ = CHARACTER;
                            if self.mem[object_group_data] == b'P' {
                                type_ = PARTICLE;
                            }

                            // Find the file...
                            self.mem[object_group_data + (length as u32 - 4)] = 0;
                            let mut script = self.sdf_find_filetype(object_group_data, SDF_FILE_IS_RUN);
                            self.mem[object_group_data + (length as u32 - 4)] = b'.';
                            if script != NULL {
                                script = self.sdf_index_get_data(script);
                                if type_ == CHARACTER
                                    && self.mem[object_group_data + 14] != TEAM_NEUTRAL
                                    && self.mem[object_group_data + 14] != TEAM_GOOD
                                    && object_defeated_list != NULL
                                    && object_number < 64
                                    && restock_chance < 64
                                {
                                    // Clear out the object defeated bit for this character...
                                    let temp = !((1 << (object_number & 7)) as u8);
                                    self.mem[object_defeated_list + (object_number >> 3) as u32] &= temp;
                                }
                                object_number += 1;
                            }
                        }
                    }
                }
                object_group_data += 22;
            }
        }

        self.random.next_random = old_random + 1;
    }

    /// This function finds the center xyz position of a given wall...  Returns TRUE if it worked
    /// and fills in the values of center_xyz[]...  Returns FALSE if it failed...
    pub fn room_find_wall_center(
        &mut self,
        data: Ptr,
        rotation: u16,
        mut wall: u16,
        center_xyz: Ptr,
        offset_xyz: Ptr,
        mut normal_add: f32,
    ) -> bool {
        let door = wall;
        // Generate the rotation information...
        let angle = rotation as f32 * (2.0 * PI / 65536.0);
        let sine = sin(angle);
        let cosine = cos(angle);
        let x = self.mem.f32(offset_xyz);
        let y = self.mem.f32(offset_xyz + 4);
        let z = self.mem.f32(offset_xyz + 8);

        // Start to read the SRF file...
        let mut vertex_data = data + self.sdf_read_unsigned_int(data + SRF_VERTEX_OFFSET);
        vertex_data += 2;
        let mut exterior_wall_data = data + self.sdf_read_unsigned_int(data + SRF_EXTERIOR_WALL_OFFSET);
        let num_exterior_wall = self.sdf_read_unsigned_short(exterior_wall_data);
        exterior_wall_data += 2;
        let mut temp_xyz: [f32; 3] = [0.0; 3];
        let mut vertex_xyz: [f32; 3] = [0.0; 3];
        let mut side_xy: [f32; 2] = [0.0; 2];
        let last_vertex: u16;
        if wall < num_exterior_wall {
            let vertex = self.sdf_read_unsigned_short(exterior_wall_data + 3 * wall as u32);
            if wall == 0 {
                last_vertex = self.sdf_read_unsigned_short(exterior_wall_data + 3 * num_exterior_wall as u32 - 3);
            } else {
                wall -= 1;
                last_vertex = self.sdf_read_unsigned_short(exterior_wall_data + 3 * wall as u32);
            }
            {
                temp_xyz[X] =
                    self.sdf_read_unsigned_short(vertex_data + last_vertex as u32 * 6) as i16 as f32 * ONE_OVER_256;
                temp_xyz[Y] =
                    self.sdf_read_unsigned_short(vertex_data + last_vertex as u32 * 6 + 2) as i16 as f32 * ONE_OVER_256;
                temp_xyz[Z] =
                    self.sdf_read_unsigned_short(vertex_data + last_vertex as u32 * 6 + 4) as i16 as f32 * ONE_OVER_256;
                vertex_xyz[X] = cosine * temp_xyz[X] - sine * temp_xyz[Y] + x;
                vertex_xyz[Y] = sine * temp_xyz[X] + cosine * temp_xyz[Y] + y;
                vertex_xyz[Z] = temp_xyz[Z] + z;
            }
            self.mem.set_f32(center_xyz, vertex_xyz[X]);
            self.mem.set_f32(center_xyz + 4, vertex_xyz[Y]);
            self.mem.set_f32(center_xyz + 8, vertex_xyz[Z]);
            {
                temp_xyz[X] =
                    self.sdf_read_unsigned_short(vertex_data + vertex as u32 * 6) as i16 as f32 * ONE_OVER_256;
                temp_xyz[Y] =
                    self.sdf_read_unsigned_short(vertex_data + vertex as u32 * 6 + 2) as i16 as f32 * ONE_OVER_256;
                temp_xyz[Z] =
                    self.sdf_read_unsigned_short(vertex_data + vertex as u32 * 6 + 4) as i16 as f32 * ONE_OVER_256;
                vertex_xyz[X] = cosine * temp_xyz[X] - sine * temp_xyz[Y] + x;
                vertex_xyz[Y] = sine * temp_xyz[X] + cosine * temp_xyz[Y] + y;
                vertex_xyz[Z] = temp_xyz[Z] + z;
            }
            if normal_add > 0.001 {
                side_xy[X] = vertex_xyz[Y] - self.mem.f32(center_xyz + 4);
                side_xy[Y] = -(vertex_xyz[X] - self.mem.f32(center_xyz));
                let distance = sqrt(side_xy[X] * side_xy[X] + side_xy[Y] * side_xy[Y]) + 0.0000001;
                normal_add /= distance;
                self.mem.set_f32(center_xyz, self.mem.f32(center_xyz) + vertex_xyz[X]);
                self.mem.set_f32(center_xyz + 4, self.mem.f32(center_xyz + 4) + vertex_xyz[Y]);
                self.mem.set_f32(center_xyz + 8, self.mem.f32(center_xyz + 8) + vertex_xyz[Z]);
                self.mem.set_f32(center_xyz, self.mem.f32(center_xyz) * 0.5);
                self.mem.set_f32(center_xyz + 4, self.mem.f32(center_xyz + 4) * 0.5);
                self.mem.set_f32(center_xyz + 8, self.mem.f32(center_xyz + 8) * 0.5);
                let forest = self.forest_room_number(data);
                if forest == Some(CITY) && door == CITY_GATES[1] && normal_add * distance > 1.0 {
                    // There's a pillar in the way
                    normal_add = normal_add.min(CITY_PILLAR[0] / distance);
                    let aside = CITY_PILLAR[1] / distance;
                    self.mem.set_f32(center_xyz, self.mem.f32(center_xyz) - side_xy[Y] * aside);
                    self.mem.set_f32(center_xyz + 4, self.mem.f32(center_xyz + 4) + side_xy[X] * aside);
                }
                let desert_edge = (0..17)
                    .map(|n| format!("DESERT{n:02}"))
                    .chain(["DESBOSS0", "DESBOSS1", "DESTOWN0", "DESSHRN0", "DESEXIT0"].into_iter().map(str::to_owned))
                    .any(|name| {
                        let index = self.sdf_find_filetype(&name, SDF_FILE_IS_SRF);
                        index != NULL && self.sdf_index_get_data(index) == data
                    });
                let wizard_edge = [
                    "WIZAPP0", "WIZTWN0", "WIZSCR00", "WIZLAB00", "WIZRUN00", "WIZBOSS0", "WIZCITY0", "WIZARC00",
                    "WIZAVY00", "WIZREL00", "WIZAST00", "WIZBOSS1",
                ]
                .iter()
                .any(|name| {
                    let index = self.sdf_find_filetype(name, SDF_FILE_IS_SRF);
                    index != NULL && self.sdf_index_get_data(index) == data
                });
                if forest.is_some() || self.is_castle_town(data) || desert_edge || wizard_edge {
                    // The gates are at the edge of the room, and the way is inside of it
                    normal_add = -normal_add;
                }
                self.mem.set_f32(center_xyz, self.mem.f32(center_xyz) + (side_xy[X] * normal_add));
                self.mem.set_f32(center_xyz + 4, self.mem.f32(center_xyz + 4) + (side_xy[Y] * normal_add));
                self.map.map_room_door_spin =
                    (f64::atan2(side_xy[Y] as f64, side_xy[X] as f64) * 10430.37835047) as i32 as i16 as u16 + 32768;
                return true;
            }
            self.mem.set_f32(center_xyz, self.mem.f32(center_xyz) + vertex_xyz[X]);
            self.mem.set_f32(center_xyz + 4, self.mem.f32(center_xyz + 4) + vertex_xyz[Y]);
            self.mem.set_f32(center_xyz + 8, self.mem.f32(center_xyz + 8) + vertex_xyz[Z]);
            self.mem.set_f32(center_xyz, self.mem.f32(center_xyz) * 0.5);
            self.mem.set_f32(center_xyz + 4, self.mem.f32(center_xyz + 4) * 0.5);
            self.mem.set_f32(center_xyz + 8, self.mem.f32(center_xyz + 8) * 0.5);
            return true;
        }
        self.mem.set_f32(center_xyz, x);
        self.mem.set_f32(center_xyz + 4, y);
        self.mem.set_f32(center_xyz + 8, z);
        false
    }

    /// This function returns the best wall for sticking a door in for a given SRF file and
    /// a direction out of the room...  Walls_to_not_use is a list of 5 walls that already
    /// have doors in 'em...   Returns 255 if there weren't any good walls...  vector_xy should
    /// be of unit length...
    pub fn room_find_best_wall(
        &self,
        data: Ptr,
        allow_bottom_doors: bool,
        rotation: u16,
        vector_xy: Ptr,
        walls_to_not_use: Ptr,
    ) -> u8 {
        // Generate the rotation information...
        let angle = rotation as f32 * (2.0 * PI / 65536.0);
        let sine = sin(angle);
        let cosine = cos(angle);
        let x: f32 = 0.0;
        let y: f32 = 0.0;
        let z: f32 = 0.0;

        // Start to read the SRF file...
        let mut vertex_data = data + self.sdf_read_unsigned_int(data + SRF_VERTEX_OFFSET);
        vertex_data += 2;
        let mut exterior_wall_data = data + self.sdf_read_unsigned_int(data + SRF_EXTERIOR_WALL_OFFSET);
        let num_exterior_wall = self.sdf_read_unsigned_short(exterior_wall_data);
        exterior_wall_data += 2;
        let mut read = exterior_wall_data;

        // Go through each wall segment...
        let mut best_wall: u16 = 255;
        let mut best_dot: f32 = 0.707;
        let mut vertex = self.sdf_read_unsigned_short(read + 3 * num_exterior_wall as u32 - 3);
        let mut temp_xyz: [f32; 3] = [0.0; 3];
        let mut vertex_xyz: [f32; 3] = [0.0; 3];
        let mut last_vertex_xyz: [f32; 3] = [0.0; 3];
        let mut wall_xy: [f32; 2] = [0.0; 2];
        let mut side_xy: [f32; 2] = [0.0; 2];
        for i in 0..num_exterior_wall {
            let last_vertex = vertex;
            vertex = self.sdf_read_unsigned_short(read);
            read += 2;
            let door_flags = self.mem[read];
            read += 1;

            if door_flags & 15 >= ROOM_WALL_FLAG_LOW_DOOR {
                // Flagged as possible door...  Make sure it's not in our do-not-use list...
                let mut keep_going = true;
                for j in 0..5u16 {
                    if i == self.mem[walls_to_not_use + j as u32] as u16 {
                        keep_going = false;
                    }
                }
                if keep_going {
                    // Check the dot product, of the wall side normal & the supplied vector to
                    // see if this is the best wall...
                    {
                        temp_xyz[X] = self.sdf_read_unsigned_short(vertex_data + last_vertex as u32 * 6) as i16 as f32
                            * ONE_OVER_256;
                        temp_xyz[Y] = self.sdf_read_unsigned_short(vertex_data + last_vertex as u32 * 6 + 2) as i16
                            as f32
                            * ONE_OVER_256;
                        temp_xyz[Z] = self.sdf_read_unsigned_short(vertex_data + last_vertex as u32 * 6 + 4) as i16
                            as f32
                            * ONE_OVER_256;
                        vertex_xyz[X] = cosine * temp_xyz[X] - sine * temp_xyz[Y] + x;
                        vertex_xyz[Y] = sine * temp_xyz[X] + cosine * temp_xyz[Y] + y;
                        vertex_xyz[Z] = temp_xyz[Z] + z;
                    }
                    last_vertex_xyz[X] = vertex_xyz[X];
                    last_vertex_xyz[Y] = vertex_xyz[Y];
                    last_vertex_xyz[Z] = vertex_xyz[Z];
                    {
                        temp_xyz[X] =
                            self.sdf_read_unsigned_short(vertex_data + vertex as u32 * 6) as i16 as f32 * ONE_OVER_256;
                        temp_xyz[Y] = self.sdf_read_unsigned_short(vertex_data + vertex as u32 * 6 + 2) as i16 as f32
                            * ONE_OVER_256;
                        temp_xyz[Z] = self.sdf_read_unsigned_short(vertex_data + vertex as u32 * 6 + 4) as i16 as f32
                            * ONE_OVER_256;
                        vertex_xyz[X] = cosine * temp_xyz[X] - sine * temp_xyz[Y] + x;
                        vertex_xyz[Y] = sine * temp_xyz[X] + cosine * temp_xyz[Y] + y;
                        vertex_xyz[Z] = temp_xyz[Z] + z;
                    }
                    wall_xy[X] = vertex_xyz[X] - last_vertex_xyz[X];
                    wall_xy[Y] = vertex_xyz[Y] - last_vertex_xyz[Y];
                    side_xy[X] = wall_xy[Y];
                    side_xy[Y] = -wall_xy[X];
                    let distance = sqrt(side_xy[X] * side_xy[X] + side_xy[Y] * side_xy[Y]) + 0.000001;
                    side_xy[X] /= distance;
                    side_xy[Y] /= distance;
                    let dot = side_xy[X] * self.mem.f32(vector_xy) + side_xy[Y] * self.mem.f32(vector_xy + 4);
                    if dot > best_dot && ((vertex_xyz[Z] > -1.0 && last_vertex_xyz[Z] > -1.0) || allow_bottom_doors) {
                        best_wall = i;
                        best_dot = dot;
                    }
                }
            }
        }
        if best_wall < 255 {
            return best_wall as u8;
        }
        255
    }

    /// The place of something in a compressed (.SRF) room, which is written in 1/256 feet.
    pub fn srf_xyz(&self, at: Ptr) -> [f32; 3] {
        [at, at + 2, at + 4].map(|at| self.sdf_read_unsigned_short(at) as i16 as f32 * ONE_OVER_256)
    }

    /// Like [`Game::srf_xyz`], for what has no height...  Also the texture vertices.
    pub fn srf_xy(&self, at: Ptr) -> [f32; 2] {
        [at, at + 2].map(|at| self.sdf_read_unsigned_short(at) as i16 as f32 * ONE_OVER_256)
    }

    /// This function draws a compressed (.SRF) room...  Used for the minimap, and also for
    /// the room editor tool.
    pub fn room_draw_srf(&mut self, x: f32, y: f32, z: f32, data: Ptr, color_rgb: Ptr, rotation: u16, mode: u8) {
        let place = RoomPlace::new([x, y, z], rotation);
        self.display_color(color_rgb);
        if mode & 240 == ROOM_MODE_MINIMAP {
            // Draw the minimap geometry...
            let minimap_data = data + self.sdf_read_unsigned_int(data + SRF_MINIMAP_OFFSET);
            let vertex_data = data + self.sdf_read_unsigned_int(data + SRF_VERTEX_OFFSET) + 2;
            for i in 0..self.sdf_read_unsigned_short(minimap_data) as u32 {
                let triangle = minimap_data + 2 + i * 6;
                display_start_fan();
                for corner in [triangle, triangle + 2, triangle + 4] {
                    let vertex = vertex_data + self.sdf_read_unsigned_short(corner) as u32 * 6;
                    let [x, y, z] = place.apply(self.srf_xyz(vertex));
                    display_vertex_xyz(x, y, z);
                }
                display_end();
            }
        }
        if DEVTOOL {
            self.room_editor_draw(data, place, color_rgb, mode);
        }
    }

    /// The rebuilt castle has its own arches over the two exterior gates.
    pub(super) fn is_castle_town(&self, srf_file: Ptr) -> bool {
        let castle = self.sdf_find_filetype("TOWN000", SDF_FILE_IS_SRF);
        castle != NULL && self.sdf_index_get_data(castle) == srf_file
    }

    // The redesigns have many thousands of static triangles. Cache only these
    // three actual SRF IDs; ordinary campaign rooms never enter this path.
    pub(super) fn dense_city_cache(
        &self,
        srf_file: Ptr,
        num_triangle: u16,
        vertices: Ptr,
        tex_vertices: Ptr,
        triangles: Ptr,
    ) -> Option<DenseCityLook> {
        #[cfg(test)]
        if std::env::var_os("DENSE_CITY_BASELINE").is_some() {
            return None;
        }
        if num_triangle < 4000
            || !["TOWN000", "CAVESTN0", "MINESTN0"].iter().any(|name| {
                let index = self.sdf_find_filetype(name, SDF_FILE_IS_SRF);
                index != NULL && self.sdf_index_get_data(index) == srf_file
            })
        {
            return None;
        }
        let strips = self.room_strips(triangles);
        let groups = self.forest_strip_groups(vertices, &strips);
        let mut corners = std::collections::HashMap::new();
        for group in groups.iter().flatten() {
            let mut read = group.start;
            let mut target = Vec::new();
            for _ in 0..group.count {
                let count = self.mem.u16(read) as u32;
                read += 2;
                for i in 2..count {
                    for corner in [i - 2 + i % 2, i - 1 - i % 2, i] {
                        let pair = read + corner * 4;
                        let vertex = vertices + self.mem.u16(pair) as u32 * 26;
                        let tex = tex_vertices + self.mem.u16(pair + 2) as u32 * 22;
                        let smooth_light = self.mem[vertex + 25];
                        let flat_light = ((smooth_light as u16 * self.mem[tex + 21] as u16) >> 8) as u8;
                        target.push(DenseCorner {
                            id: self.mem.u16(pair),
                            xyz: self.mem.floats(vertex),
                            normal: self.mem.floats(vertex + 12),
                            uv: self.mem.floats(tex),
                            smooth_light,
                            flat_light,
                        });
                    }
                }
                read += count * 4;
            }
            corners.insert(group.start, target);
        }
        let castle = self.sdf_find_filetype("TOWN000", SDF_FILE_IS_SRF);
        let is_castle_town = castle != NULL && self.sdf_index_get_data(castle) == srf_file;
        let depth_prepass = !is_castle_town;
        let gnome = self.sdf_find_filetype("CAVESTN0", SDF_FILE_IS_SRF);
        let is_gnome_town = gnome != NULL && self.sdf_index_get_data(gnome) == srf_file;
        Some(DenseCityLook { strips, groups, corners, depth_prepass, is_gnome_town, is_castle_town })
    }

    /// Fit the black opening to the exact rear arch border from Castle Town's
    /// authored geometry. Keep the stone tunnel visible from the city side.
    pub(super) fn castle_portals_for_room(&self, plan: RoomPlan) -> Vec<CastlePortal> {
        if !self.is_castle_town(plan.srf_file) {
            return vec![];
        }
        let file = plan.srf_file;
        let vertices = file + self.sdf_read_unsigned_int(file + SRF_VERTEX_OFFSET);
        let walls = file + self.sdf_read_unsigned_int(file + SRF_EXTERIOR_WALL_OFFSET);
        let textures = file + self.sdf_read_unsigned_int(file + SRF_TEXTURE_OFFSET);
        // An edited map must not accidentally use coordinates from this layout.
        if self.sdf_read_unsigned_short(vertices) != 46878
            || self.sdf_read_unsigned_short(walls) != 16
            || self.mem.slice(textures + 32 + 25 * 8, 8) != b"MPKCWALL"
            || [3, 7].iter().any(|&wall| self.mem[walls + 4 + wall * 3] & 15 != ROOM_WALL_FLAG_LOW_BOSS_DOOR)
        {
            return vec![];
        }
        let place = RoomPlace::new([0.0; 3], plan.rotation);
        let vertex = |id: u16| self.srf_xyz(vertices + 2 + u32::from(id) * 6);
        let mut result = Vec::with_capacity(2);
        for (wall, edge) in [
            (3u32, [36611u16, 36612, 36621, 36629, 36637, 36645, 36653, 36661, 36669,
                36677, 36685, 36693, 36701, 36709, 36717, 36725, 36731]),
            (7u32, [37753u16, 37754, 37763, 37771, 37779, 37787, 37795, 37803, 37811,
                37819, 37827, 37835, 37843, 37851, 37859, 37867, 37873]),
        ] {
            let a = vertex(self.sdf_read_unsigned_short(walls + 2 + (wall - 1) * 3));
            let b = vertex(self.sdf_read_unsigned_short(walls + 2 + wall * 3));
            let center = std::array::from_fn(|i| (a[i] + b[i]) / 2.0);
            let dx = b[0] - a[0];
            let dy = b[1] - a[1];
            let length = dx.hypot(dy);
            if length < 10.0 {
                return vec![];
            }
            // +normal faces the city. The rear trim, after the visible tunnel,
            // is at -4.88 feet. Move the polygon 0.04 feet farther outside.
            let normal = [-dy / length, dx / length];
            let depth = |p: [f32; 3]| (p[0] - center[0]) * normal[0] + (p[1] - center[1]) * normal[1];
            if edge.iter().any(|&i| (depth(vertex(i)) + 4.88).abs() > 0.02) {
                return vec![];
            }
            let mut source = [[0.0; 3]; 19];
            for (i, id) in edge.iter().enumerate() {
                source[i + 2] = vertex(*id);
            }
            source[0] = [source[18][0], source[18][1], 0.0];
            source[1] = [source[2][0], source[2][1], 0.0];
            let opening = source.map(|p| place.apply([p[0] - normal[0] * 0.04, p[1] - normal[1] * 0.04, p[2]]));
            result.push(CastlePortal { center: place.apply(center), opening });
        }
        result
    }

    pub(super) fn castle_open_portal(&self, ch: Character) -> Option<CastlePortal> {
        if self.room.castle_portals.is_empty() || self.mem[ch.default_action()] != ACTION_KNOCK_OUT {
            return None;
        }
        let model = self.model_slot_get_ptr(ch.base_model().ptr());
        let open = self.sdf_find_filetype("OPENDOOR", SDF_FILE_IS_RDY);
        let shutter = self.sdf_find_filetype("SHUTDOOR", SDF_FILE_IS_RDY);
        // An arena shutter remains the ordinary visible actor until fully raised.
        if !(open != NULL && model == self.sdf_index_get_data(open)
            || shutter != NULL && model == self.sdf_index_get_data(shutter) && self.mem.get(ch.frame()) == 28)
        {
            return None;
        }
        let x = self.mem.get(ch.x());
        let y = self.mem.get(ch.y());
        self.room.castle_portals.iter().copied().find(|p| (x - p.center[0]).hypot(y - p.center[1]) < 7.0)
    }

    pub(super) fn castle_draw_open_portal(&mut self, ch: Character) -> bool {
        let Some(portal) = self.castle_open_portal(ch) else { return false; };
        // Rendering only: not a hitbox, heightmap, or transition position.
        // Depth testing keeps the approaching character and stone jambs visible.
        gl::draw_black_portal(portal.opening);
        true
    }

    /// The optimized path is limited to dense forest rooms on a working GPU.
    /// Recorded tests keep the original path.
    pub(crate) fn uses_resident_forest(&self) -> bool {
        #[cfg(test)]
        if std::env::var_os("FOREST_PRODUCTION_BASELINE").is_some() {
            return false;
        }
        self.platform.uses_gpu_renderer()
            && !crate::playtest::active()
            && self.room.forest.as_ref().is_some_and(ForestLook::uses_resident_mesh)
    }

    /// This function draws an uncompressed room...  Last two textures are used for water...  Drawn later...
    pub fn room_draw(&mut self, data: Ptr) {
        let stack = self.mem.enter();
        let vertices = data + self.mem.u32(data + SRF_VERTEX_OFFSET) + 2;
        let resident = self.uses_resident_forest();
        if resident && self.room.forest_mesh.is_none() {
            self.room.forest_mesh = Some(self.forest_mesh_cache(
                vertices,
                data + self.mem.u32(data + SRF_TEX_VERTEX_OFFSET) + 2,
                data + self.mem.u32(data + SRF_TRIANGLE_OFFSET),
            ));
        }
        let forest = self.room.forest.take();
        let dense_city = self.room.dense_city.take();
        let forest_mesh = self.room.forest_mesh.take();
        let camera = self.room.wizard_camera.take();
        let line_size = (self.display.camera_distance + 60.0) * ROOM_LINE_SIZE;
        let mut drawing = RoomDrawing {
            vertices,
            tex_vertices: data + self.mem.u32(data + SRF_TEX_VERTEX_OFFSET) + 2,
            triangles: data + self.mem.u32(data + SRF_TRIANGLE_OFFSET),
            textures: data + self.mem.u32(data + SRF_TEXTURE_OFFSET),
            light: self.room_light(),
            forest: forest.as_ref().map(|look| self.forest_view(look, vertices, self.mem.u16(vertices - 2))),
            dense_city: dense_city.as_ref().map(|look| look.visible(line_size)),
            dense_mesh: dense_city.as_ref(),
            forest_mesh: forest_mesh.as_ref().filter(|_| resident),
            cutaway: camera.as_ref().map(|cache| cache.hidden()).filter(|mask| !mask.is_empty()),
            line_size,
            line_xyz: self.mem.alloca(12), // [f32; 3]
        };

        // Setup some basic display stuff...
        display_blend_off();
        display_zbuffer_on();
        display_paperdoll_off();
        display_shade_on();
        display_texture_on();

        let mut strips = forest.as_ref().filter(|look| !look.strip_locations.is_empty()).map_or_else(
            || {
                if self.room.desert_strips.is_empty() {
                    dense_city.as_ref().map_or_else(|| self.room_strips(drawing.triangles), |look| look.strips.clone())
                } else {
                    self.room.desert_strips.clone()
                }
            },
            |look| look.strip_locations.clone(),
        );
        if forest.is_some() {
            strips.reverse();
        }
        // Depth-only pass for dense city scenery. This does not change the
        // later texture order, equal-depth ties, or any transparent material.
        if drawing.dense_mesh.is_some_and(|mesh| mesh.uses_depth_prepass(self.platform.uses_gpu_renderer()))
            && !crate::playtest::active()
        {
            #[cfg(test)]
            let depth_pass = std::env::var_os("DENSE_NO_DEPTH_PASS").is_none();
            #[cfg(not(test))]
            let depth_pass = true;
            if depth_pass {
                self.dense_city_depth(&drawing, &strips);
            }
        }
        let art_visibility = forest.as_ref().map(|look| self.forest_art_visibility(look)).unwrap_or_default();
        self.room_draw_layer(&drawing, RoomLayer::Solid, &strips);
        if let Some(look) = &forest {
            self.forest_art_draw(look,&art_visibility,false,line_size,drawing.light);
            self.forest_draw_gates(look, drawing.textures);
        }
        self.room_draw_layer(&drawing, RoomLayer::Transparent, &strips);

        // Check user flag for whether or not we should draw room outline...  In the Forest, the outlines of
        // characters are enough for that, because its textures don't have lines of their own like the others
        if self.display.line_mode & 2 != 0 || (forest.is_some() && self.display.line_mode & 1 != 0) {
            display_blend_off();
            display_shade_off();
            display_texture_off();
            display_cull_frontface();
            self.display_color(BLACK);
            if forest.as_ref().is_some_and(|f| !f.is_city()) {
                drawing.line_size *= FOREST_LINE_SCALE;
            }
            self.room_draw_layer(&drawing, RoomLayer::Outline, &strips);
            if let Some(look)=&forest {self.forest_art_draw(look,&art_visibility,true,drawing.line_size,drawing.light);}
            display_cull_on();
            if let (Some(look), Some(view)) = (&forest, &drawing.forest) {
                self.forest_draw_edges(look, view, vertices);
            }
        }
        display_shade_off();
        self.room.forest = forest;
        self.room.dense_city = dense_city;
        self.room.forest_mesh = forest_mesh;
        self.room.wizard_camera = camera;
        self.mem.leave(stack);
    }

    /// Finds the strips of each texture, except for the last two.
    pub(super) fn room_strips(&self, triangles: Ptr) -> Vec<(u8, Ptr)> {
        let mut read = triangles;
        let mut strips = vec![];
        for texture in 0..MAX_ROOM_TEXTURE as u8 - 2 {
            strips.push((texture, read));
            let num_strip = self.mem.u16(read);
            read += 2;
            for _ in 0..num_strip {
                read += 2 + self.mem.u16(read) as u32 * 4;
            }
        }
        strips
    }

    /// Pre-fill the nearest opaque surface depth, so obscured texture work is skipped.
    fn dense_city_depth(&self, drawing: &RoomDrawing<'_>, strips: &[(u8, Ptr)]) {
        let Some(mesh) = drawing.dense_mesh else {
            return;
        };
        let Some(visible) = &drawing.dense_city else {
            return;
        };
        gl::color_mask(false, false, false, false);
        display_texture_off();
        display_shade_off();
        gl::begin(gl::TRIANGLES);
        for &(texture, _) in strips {
            let flags = self.mem[drawing.textures + texture as u32 * 8 + 4];
            if !RoomLayer::Solid.has(flags) || flags & ROOM_TEXTURE_FLAG_PAPERDOLL != 0 {
                continue;
            }
            for &(start, _) in &visible[texture as usize] {
                let corners = &mesh.corners[&start];
                if drawing.cutaway.is_some() {
                    gl::vertex_positions(drawing.visible_corners(corners).map(|corner| corner.xyz));
                } else {
                    gl::vertex_positions(corners.iter().map(|corner| corner.xyz));
                }
            }
        }
        gl::end();
        gl::summarize_depth();
        gl::color_mask(true, true, true, true);
        display_texture_on();
        display_shade_on();
    }

    /// Cache original strips in their original order, including their provoking corners.
    pub(super) fn forest_mesh_cache(&self, vertices: Ptr, tex_vertices: Ptr, triangles: Ptr) -> ForestMesh {
        let strips: Vec<Vec<ForestStripCache>> = self
            .room_strips(triangles)
            .iter()
            .map(|&(_, mut read)| {
                let count = self.mem.u16(read);
                read += 2;
                let mut strips = Vec::with_capacity(count as usize);
                for _ in 0..count {
                    let num = self.mem.u16(read) as u32;
                    read += 2;
                    let ids = (0..num).map(|i| self.mem.u16(read + i * 4)).collect();
                    let mut corners = Vec::with_capacity(num.saturating_sub(2) as usize * 3);
                    for i in 2..num {
                        for k in [i - 2 + i % 2, i - 1 - i % 2, i] {
                            let pair = read + k * 4;
                            let id = self.mem.u16(pair);
                            let vertex = vertices + id as u32 * 26;
                            let tex = tex_vertices + self.mem.u16(pair + 2) as u32 * 22;
                            let smooth_light = self.mem[vertex + 25];
                            corners.push((
                                id,
                                DenseCorner {
                                    id,
                                    xyz: self.mem.floats(vertex),
                                    normal: self.mem.floats(vertex + 12),
                                    uv: self.mem.floats(tex),
                                    smooth_light,
                                    flat_light: ((smooth_light as u16 * self.mem[tex + 21] as u16) >> 8) as u8,
                                },
                            ));
                        }
                    }
                    read += num * 4;
                    if let Some(look)=self.room.forest.as_ref().filter(|f|f.has_art()) {
                        let mut kept = Vec::new();
                        let mut original = corners.into_iter();
                        while let (Some(a), Some(b), Some(c)) = (original.next(), original.next(), original.next()) {
                            if !look.replaced_triangle([a.0, b.0, c.0]) {
                                kept.extend([a, b, c]);
                            }
                        }
                        corners = kept;
                    }
                    let owners = corners
                        .iter()
                        .map(|(id, _)| self.room.forest.as_ref().map_or(0, |look| look.vertex_owner(*id)))
                        .collect();
                    strips.push(ForestStripCache { ids, triangles: corners, owners });
                }
                strips
            })
            .collect();
        let resident = (0..strips.len()).map(|_| std::cell::RefCell::new(None)).collect();
        let uniform_owners = strips
            .iter()
            .map(|material| {
                material.iter().all(|strip| {
                    strip.owners.as_chunks::<3>().0.iter().all(|owners| owners.iter().all(|owner| *owner == owners[0]))
                })
            })
            .collect();
        ForestMesh { strips, resident, uniform_owners }
    }

    fn draw_resident_forest(
        &mut self,
        drawing: &RoomDrawing<'_>,
        layer: RoomLayer,
        texture: u8,
        flags: u8,
        mesh: &ForestMesh,
        view: &ForestView,
    ) {
        use crate::graphics::raster::ResidentVertex;
        let mut cached = mesh.resident[texture as usize].borrow_mut();
        if cached.as_ref().is_none_or(|c| c.light != drawing.light) {
            let mut vertices = Vec::new();
            let mut representatives = [None; 256];
            for strip in &mesh.strips[texture as usize] {
                for (tri, owners) in strip.triangles.as_chunks::<3>().0.iter().zip(strip.owners.as_chunks::<3>().0) {
                    let owner =
                        if view.is_tree(texture) && owners.iter().all(|&v| v == owners[0]) { owners[0] } else { 0 };
                    if owner != 0 {
                        representatives[owner as usize] = Some(tri[0].0);
                    }
                    for (_, corner) in tri {
                        let rgb = view.material_tint(texture, corner.color(RoomLayer::Solid, flags, drawing.light));
                        vertices.push(ResidentVertex {
                            xyz: corner.xyz,
                            normal: corner.normal,
                            uv: view.material_uv(texture, corner.uv),
                            color: [rgb[0], rgb[1], rgb[2], 255].map(|v| v as f32 / 255.0),
                            owner: owner as u32,
                        });
                    }
                }
            }
            let representatives =
                representatives.into_iter().enumerate().filter_map(|(i, id)| id.map(|id| (i as u8, id))).collect();
            *cached = Some(ResidentTexture {
                light: drawing.light,
                vertices: std::sync::Arc::new(vertices),
                representatives,
            });
        }
        let cached = cached.as_ref().unwrap();
        let mut hidden = [0u32; 8];
        for &(owner, id) in &cached.representatives {
            if view.is_hidden(id) {
                hidden[owner as usize / 32] |= 1u32 << (owner % 32);
            }
        }
        if let Some(last) = cached
            .vertices
            .iter()
            .rev()
            .find(|v| layer != RoomLayer::Outline && hidden[v.owner as usize / 32] & (1 << (v.owner % 32)) == 0)
        {
            self.mem
                .slice_mut(COLOR_TEMP, 3)
                .copy_from_slice(&last.color[..3].iter().map(|v| (v * 255.0).round() as u8).collect::<Vec<_>>());
        }
        gl::resident_triangles(cached.vertices.clone(), hidden, drawing.line_size, layer == RoomLayer::Outline, false);
    }

    fn draw_cached_forest_layer(
        &mut self,
        drawing: &RoomDrawing<'_>,
        layer: RoomLayer,
        texture: u8,
        flags: u8,
        strips: &[ForestStripCache],
        view: &ForestView,
    ) {
        let mut visible = Vec::new();
        for strip in strips {
            if layer == RoomLayer::Outline && !view.has_outline(strip.ids.iter().copied()) {
                continue;
            }
            match view.shown(texture, strip.ids.iter().copied()) {
                Shown::Nothing => continue,
                Shown::All => visible.extend(strip.triangles.iter()),
                Shown::Some => {
                    for tri in strip.triangles.as_chunks::<3>().0 {
                        if !tri.iter().all(|(id, _)| view.is_hidden(*id)) {
                            visible.extend(tri.iter());
                        }
                    }
                }
            }
        }
        if visible.is_empty() {
            return;
        }
        let color = |corner: &DenseCorner| view.material_tint(texture, corner.color(layer, flags, drawing.light));
        gl::begin(gl::TRIANGLES);
        if layer == RoomLayer::Outline {
            gl::vertex_positions(
                visible
                    .iter()
                    .map(|(_, corner)| std::array::from_fn(|i| corner.xyz[i] + corner.normal[i] * drawing.line_size)),
            );
        } else {
            gl::colored_tex_vertices(
                visible.iter().map(|(_, corner)| (corner.xyz, view.material_uv(texture, corner.uv), color(corner))),
            );
            self.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&color(&visible.last().unwrap().1));
        }
        display_end();
    }

    /// Draws the triangle strips of all textures that belong to a layer.
    fn room_draw_layer(&mut self, drawing: &RoomDrawing<'_>, layer: RoomLayer, strips: &[(u8, Ptr)]) {
        for &(texture, mut read) in strips {
            let num_strip = self.mem.u16(read);
            read += 2;
            let texture_data = drawing.textures + texture as u32 * 8;
            let flags = self.mem[texture_data + 4];
            let is_drawn = num_strip > 0 && layer.has(flags);
            // Each texture already has its own strip address. No need to scan
            // triangles from materials that cannot be drawn in this pass.
            if !is_drawn {
                continue;
            }
            if is_drawn && layer != RoomLayer::Outline {
                let fallback = self.mem.u32(texture_data);
                // WIZBOSS1 material 9 is the final portal only. All views use the same
                // simulation frame; an incomplete asset falls back to its native texture.
                let animation = if self.room.wizard_abyss_portal && texture == 9 {
                    self.room.wizard_abyss_images[((self.engine.main_game_frame / 3) & 31) as usize]
                } else {
                    0
                };
                display_pick_texture(self.localized_signage_texture(if animation != 0 { animation } else { fallback }));
            }
            if is_drawn && layer == RoomLayer::Transparent {
                display_blend_trans();
                display_zbuffer_write_off();
            }
            let is_paperdoll = layer == RoomLayer::Solid && flags & ROOM_TEXTURE_FLAG_PAPERDOLL != 0;
            if is_drawn && is_paperdoll {
                display_paperdoll_on();
            }
            // Authored forest meshes have many isolated triangles. Submit a run
            // of these together, with the same order, winding and per-corner data.
            // Other rooms and longer strips use the existing drawing path.
            let mut batch = false;
            let original = [(read, num_strip)];
            let groups = drawing
                .forest
                .as_ref()
                .filter(|view| view.is_elf_city() && !crate::playtest::active())
                .and_then(|view| view.visible_groups(texture))
                .or_else(|| {
                    drawing.dense_city.as_ref().and_then(|groups| groups.get(texture as usize).map(Vec::as_slice))
                })
                .unwrap_or(&original);
            if let (Some(mesh), Some(view)) =
                (drawing.forest_mesh.filter(|_| !crate::playtest::active()), drawing.forest.as_ref())
            {
                let resident = matches!(layer, RoomLayer::Solid | RoomLayer::Outline)
                    && (!view.is_tree(texture) || mesh.uniform_owners[texture as usize]);
                if resident {
                    self.draw_resident_forest(drawing, layer, texture, flags, mesh, view);
                } else {
                    self.draw_cached_forest_layer(drawing, layer, texture, flags, &mesh.strips[texture as usize], view);
                }
            } else if let Some(mesh) = drawing.dense_mesh.filter(|_| !crate::playtest::active()) {
                // Cache preserves the exact strip winding, including the provoking last corner.
                // Submit each texture in a single stream and keep vertex access contiguous.
                gl::begin(gl::TRIANGLES);
                for &(start, _) in groups {
                    let corners = &mesh.corners[&start];
                    if drawing.cutaway.is_some() {
                        let visible = || drawing.visible_corners(corners);
                        if layer == RoomLayer::Outline {
                            gl::vertex_positions(visible().map(|corner| {
                                std::array::from_fn(|i| corner.xyz[i] + corner.normal[i] * drawing.outline_size(texture, corner.xyz[2]))
                            }));
                        } else {
                            gl::colored_tex_vertices(visible().map(|corner| (corner.xyz, corner.uv, corner.color(layer, flags, drawing.light))));
                            if let Some(last) = visible().last() {
                                self.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&last.color(layer, flags, drawing.light));
                            }
                        }
                    } else if layer == RoomLayer::Outline {
                        gl::vertex_positions(corners.iter().map(|corner| {
                            std::array::from_fn(|i| {
                                corner.xyz[i] + corner.normal[i] * drawing.outline_size(texture, corner.xyz[2])
                            })
                        }));
                    } else {
                        gl::colored_tex_vertices(
                            corners
                                .iter()
                                .map(|corner| (corner.xyz, corner.uv, corner.color(layer, flags, drawing.light))),
                        );
                        if let Some(last) = corners.last() {
                            self.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&last.color(layer, flags, drawing.light));
                        }
                    }
                }
                batch = true;
            } else {
                for &(mut read, num_strip) in groups {
                    for _ in 0..num_strip {
                        let num_vertex = self.mem.u16(read);
                        read += 2;
                        if is_drawn {
                            if let Some(view)=drawing.forest.as_ref().filter(|v|v.has_art()) {
                                if !batch {gl::begin(gl::TRIANGLES);batch=true;}
                                for i in 2..u32::from(num_vertex) {
                                    let corners=[i-2+i%2,i-1-i%2,i].map(|k|read+k*4);
                                    let ids=corners.map(|k|self.mem.u16(k));
                                    if view.replaced_triangle(ids)||view.shown(texture,ids.into_iter())==Shown::Nothing
                                        || (layer==RoomLayer::Outline&&!view.has_outline(ids.into_iter())) {continue;}
                                    for corner in corners {self.room_draw_corner(drawing,layer,texture,flags,corner);}
                                }
                            } else if (drawing.cutaway.is_some()) || (drawing.dense_city.is_some() && (3..=6).contains(&num_vertex)) {
                                if !batch {
                                    gl::begin(gl::TRIANGLES);
                                    batch = true;
                                }
                                for i in 2..num_vertex as u32 {
                                    let corners = [i - 2 + i % 2, i - 1 - i % 2, i].map(|corner| read + corner * 4);
                                    if drawing.hides(corners.map(|corner| self.mem.u16(corner))) {
                                        continue;
                                    }
                                    for corner in corners {
                                        self.room_draw_corner(drawing, layer, texture, flags, corner);
                                    }
                                }
                            } else if let Some(view) =
                                drawing.forest.as_ref().filter(|view| view.is_elf_city() && num_vertex == 3)
                            {
                                let corners = [read, read + 4, read + 8];
                                let shown = view.shown(texture, corners.into_iter().map(|corner| self.mem.u16(corner)));
                                let outline = layer != RoomLayer::Outline
                                    || view.has_outline(corners.into_iter().map(|corner| self.mem.u16(corner)));
                                if shown != Shown::Nothing && outline {
                                    if !batch {
                                        crate::graphics::gl::begin(crate::graphics::gl::TRIANGLES);
                                        batch = true;
                                    }
                                    for corner in corners {
                                        self.room_draw_corner(drawing, layer, texture, flags, corner);
                                    }
                                }
                            } else {
                                if batch {
                                    display_end();
                                    batch = false;
                                }
                                self.room_draw_strip(drawing, layer, texture, flags, read, num_vertex);
                            }
                        }
                        read += num_vertex as u32 * 4;
                    }
                }
            }
            if batch {
                display_end();
            }
            if is_drawn && is_paperdoll {
                display_paperdoll_off();
            }
            if is_drawn && layer == RoomLayer::Transparent {
                display_blend_off();
                display_zbuffer_write_on();
            }
        }
    }

    fn room_draw_strip(
        &mut self,
        drawing: &RoomDrawing<'_>,
        layer: RoomLayer,
        texture: u8,
        flags: u8,
        strip: Ptr,
        num_vertex: u16,
    ) {
        let corners = (0..num_vertex as u32).map(|i| strip + i * 4);
        if layer == RoomLayer::Outline
            && drawing
                .forest
                .as_ref()
                .is_some_and(|view| !view.has_outline(corners.clone().map(|corner| self.mem.u16(corner))))
        {
            return;
        }
        let shown = drawing.forest.as_ref().map_or(Shown::All, |view| {
            let vertices = corners.clone().map(|corner| self.mem.u16(corner));
            view.shown(texture, vertices)
        });
        match shown {
            Shown::Nothing => {}
            Shown::All => {
                display_start_strip();
                for corner in corners {
                    self.room_draw_corner(drawing, layer, texture, flags, corner);
                }
                display_end();
            }
            Shown::Some => {
                for i in 2..num_vertex as u32 {
                    // Every other one is the other way around
                    let triangle = [i - 2 + i % 2, i - 1 - i % 2, i].map(|corner| strip + corner * 4);
                    let is_hidden = |corner: &Ptr| {
                        drawing.forest.as_ref().is_some_and(|view| view.is_hidden(self.mem.u16(*corner)))
                    };
                    if triangle.iter().all(is_hidden) {
                        continue;
                    }
                    display_start_fan();
                    for corner in triangle {
                        self.room_draw_corner(drawing, layer, texture, flags, corner);
                    }
                    display_end();
                }
            }
        }
    }

    /// Draws a pair of a vertex and a tex vertex.
    fn room_draw_corner(&mut self, drawing: &RoomDrawing<'_>, layer: RoomLayer, texture: u8, flags: u8, corner: Ptr) {
        let vertex = drawing.vertices + self.mem.u16(corner) as u32 * 26;
        if layer == RoomLayer::Outline {
            // A bit larger, and only the back of it can be seen
            if drawing.dense_city.is_some() {
                let [x, y, z] = std::array::from_fn(|i| {
                    self.mem.f32(vertex + i as u32 * 4)
                        + self.mem.f32(vertex + 12 + i as u32 * 4)
                            * drawing.outline_size(texture, self.mem.f32(vertex + 8))
                });
                gl::vertex3f(x, y, z);
                return;
            }
            for i in [0, 4, 8] {
                let place = self.mem.f32(vertex + i) + self.mem.f32(vertex + 12 + i) * drawing.line_size;
                self.mem.set_f32(drawing.line_xyz + i, place);
            }
            self.display_vertex(drawing.line_xyz);
            return;
        }
        let tex_vertex = drawing.tex_vertices + self.mem.u16(corner + 2) as u32 * 22;

        // Determine final light intensity...
        let light = if flags & ROOM_TEXTURE_FLAG_SMOOTH != 0 {
            self.mem[vertex + 25]
        } else {
            ((self.mem[vertex + 25] as i32 * self.mem[tex_vertex + 21] as i32) >> 8) as u8
        };
        let color = match layer {
            RoomLayer::Solid if flags & ROOM_TEXTURE_FLAG_PAPERDOLL != 0 => [((light as i32 + 255) >> 1) as u8; 3],
            RoomLayer::Solid => drawing.light.color(light, self.mem.f32(vertex + 8)),
            _ => [light; 3],
        };
        let color = drawing.forest.as_ref().map_or(color, |view| view.material_tint(texture, color));
        self.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&color);
        if let Some(view) = drawing.forest.as_ref().filter(|view| view.is_elf_city()) {
            crate::graphics::gl::colored_tex_vertex(
                self.mem.floats(vertex),
                view.material_uv(texture, self.mem.floats(tex_vertex)),
                color,
            );
        } else if drawing.dense_city.is_some() {
            gl::colored_tex_vertex(self.mem.floats(vertex), self.mem.floats(tex_vertex), color);
        } else {
            self.display_color(COLOR_TEMP);
            self.display_texpos(tex_vertex);
            self.display_vertex(vertex);
        }
    }

    /// This function searches the waypoints of an uncompress'd room (data) for the
    /// best path from the from_xy location to the to_xy location...  The next
    /// waypoint's location (or to_xy if that's better) is written into write_xy...
    /// Returns TRUE if a path was found, FALSE if not...
    pub fn room_findpath(&mut self, data: Ptr, from_xy: Ptr, to_xy: Ptr, write_xy: Ptr, ch: Character) -> bool {
        if let Some(found) = self.dwarf_siege_findpath(data, from_xy, to_xy, write_xy, ch) {
            return found;
        }
        if let Some(next)=self.forest_bridge_route_waypoint(ch,self.mem.floats(from_xy),self.mem.floats(to_xy)) {
            self.mem.set_floats(write_xy,&next);
            return true;
        }
        let mut return_code = true;
        let mut waypoint_data = data + self.mem.u32(data + SRF_WAYPOINT_OFFSET);
        let num_waypoint = self.mem[waypoint_data];
        waypoint_data += 2;
        let mut disx: f32;
        let mut disy: f32;
        let mut distance: f32;
        if num_waypoint > 0 {
            let waypoint_xy_start = waypoint_data;
            waypoint_data += (num_waypoint as u32) << 3;

            // Find our to_waypoint...
            let mut best_distance: f32 = 9999999.0;
            let mut to_waypoint: u8 = 0;
            let mut waypoint_xy = waypoint_xy_start;
            for i in 0..num_waypoint {
                disx = self.mem.f32(waypoint_xy) - self.mem.f32(to_xy);
                disy = self.mem.f32(waypoint_xy + 4) - self.mem.f32(to_xy + 4);
                distance = disx * disx + disy * disy;
                if distance < best_distance {
                    best_distance = distance;
                    to_waypoint = i;
                }
                waypoint_xy += 8;
            }

            // Is our from spot closer to the target than our final waypoint?
            disx = self.mem.f32(to_xy) - self.mem.f32(from_xy);
            disy = self.mem.f32(to_xy + 4) - self.mem.f32(from_xy + 4);
            distance = disx * disx + disy * disy;
            if distance < best_distance {
                // Looks better just to go straight to our target...
                self.mem.set_f32(write_xy, self.mem.f32(to_xy));
                self.mem.set_f32(write_xy + 4, self.mem.f32(to_xy + 4));
            } else {
                // Find our from_waypoint...
                best_distance = 9999999.0;
                let mut from_waypoint: u8 = 0;
                waypoint_xy = waypoint_xy_start;
                for i in 0..num_waypoint {
                    disx = self.mem.f32(waypoint_xy) - self.mem.f32(from_xy);
                    disy = self.mem.f32(waypoint_xy + 4) - self.mem.f32(from_xy + 4);
                    distance = disx * disx + disy * disy;
                    if distance < best_distance {
                        best_distance = distance;
                        from_waypoint = i;
                    }
                    waypoint_xy += 8;
                }

                // Check old character data...
                if from_waypoint == self.mem[ch.next_waypoint()] && best_distance > 25.0 {
                    // Hasn't gotten close enough to next waypoint yet, so retain last waypoint as our starting point...
                    from_waypoint = self.mem[ch.last_waypoint()];
                }

                if from_waypoint == to_waypoint {
                    // Looks like we're really close...  Just go 'fer the target...
                    self.mem.set_f32(write_xy, self.mem.f32(to_xy));
                    self.mem.set_f32(write_xy + 4, self.mem.f32(to_xy + 4));
                } else {
                    // Use the look up table we computed (when the SRF file was created) to find the next waypoint,
                    // given the from and to waypoint...
                    waypoint_data += from_waypoint as u32 * num_waypoint as u32 + to_waypoint as u32;
                    to_waypoint = self.mem[waypoint_data]; // Our new waypoint...
                    if from_waypoint == to_waypoint {
                        // Hmm...  That shouldn't happen, should it?
                        // Means that we're trying to get to a waypoint on a seperate chain...
                        return_code = false;
                    }
                    waypoint_xy = waypoint_xy_start + ((to_waypoint as u32) << 1) * 4;
                    self.mem.set_f32(write_xy, self.mem.f32(waypoint_xy));
                    self.mem.set_f32(write_xy + 4, self.mem.f32(waypoint_xy + 4));

                    // Record new character data...
                    self.mem[ch.last_waypoint()] = from_waypoint;
                    self.mem[ch.next_waypoint()] = to_waypoint;
                }
            }
        } else {
            // No waypoint data...  We'll just have to give 'em the to_xy...
            self.mem.set_f32(write_xy, self.mem.f32(to_xy));
            self.mem.set_f32(write_xy + 4, self.mem.f32(to_xy + 4));
        }
        return_code
    }

    pub fn room_heightmap_height(&self, data: Ptr, fx: f32, fy: f32) -> f32 {
        self.mem.i16(
            data + self.mem.u32(data + SRF_HEIGHTMAP_OFFSET)
                + (((fy + ROOM_HEIGHTMAP_BIAS) * ROOM_HEIGHTMAP_PRECISION + (ROOM_HEIGHTMAP_SIZE >> 1) as f32) as i32
                    as i16 as u32
                    & (ROOM_HEIGHTMAP_SIZE as u32 - 1))
                    * ROOM_HEIGHTMAP_SIZE as u32
                    * 2
                + (((fx + ROOM_HEIGHTMAP_BIAS) * ROOM_HEIGHTMAP_PRECISION + (ROOM_HEIGHTMAP_SIZE >> 1) as f32) as i32
                    as i16 as u32
                    & (ROOM_HEIGHTMAP_SIZE as u32 - 1))
                    * 2,
        ) as f32
            * ROOM_HEIGHTMAP_SCALE
    }
}

// ---- what the scripts ask for

impl Game {
    /// Sets one of the 32 textures being used by the currently running room, or by the room editor...
    /// Can change textures while running, but that'd be weird...
    pub fn room_set_texture(&mut self, texture: i32, rgb_file: Ptr, for_editor: bool) {
        if rgb_file == NULL {
            return;
        }
        let texture = texture as u32 & 31;
        let image = self.mem.u32(rgb_file + 2);
        if !for_editor {
            let textures = self.common.roombuffer + self.mem.u32(self.common.roombuffer + SRF_TEXTURE_OFFSET);
            self.mem.set_u32(textures + texture * 8, image);
        } else if DEVTOOL {
            self.room.room_editor_texture[texture as usize] = image;
        }
    }
}

#[cfg(test)]
#[test]
fn dense_city_depth_policy() {
    let mesh = |depth_prepass, is_gnome_town| DenseCityLook {
        strips: Vec::new(),
        groups: Vec::new(),
        corners: std::collections::HashMap::new(),
        depth_prepass,
        is_gnome_town,
        is_castle_town: !depth_prepass,
    };
    let castle = mesh(false, false);
    let gnome = mesh(true, true);
    let dwarf = mesh(true, false);
    // Castle and Dwarf keep their measured policies in both backends.
    assert!(!castle.uses_depth_prepass(false));
    assert!(!castle.uses_depth_prepass(true));
    assert!(dwarf.uses_depth_prepass(false));
    assert!(dwarf.uses_depth_prepass(true));
    // Headless memory drawing and graphics-card drawing use different depth policies.
    let mut platform = crate::platform::Platform::default();
    assert!(gnome.uses_depth_prepass(platform.uses_gpu_renderer()));
    platform.set_test_gpu_renderer(true);
    assert!(!gnome.uses_depth_prepass(platform.uses_gpu_renderer()));
    platform.set_test_gpu_renderer(false);
    assert!(gnome.uses_depth_prepass(platform.uses_gpu_renderer()));
    assert!(!gnome.uses_depth_prepass(true));
}

#[cfg(test)]
#[test]
fn castle_outlines_keep_silhouette_without_expanding_small_props() {
    for material in [15, 16, 19, 23, 24, 28, 29] {
        assert_eq!(castle_outline_scale(material, 0.0), 0.27);
        assert_eq!(castle_outline_scale(material, 24.0), 0.27);
    }
    assert_eq!(castle_outline_scale(4, 16.0), 1.0);
    assert_eq!(castle_outline_scale(25, 1.0), 0.35);
    assert_eq!(castle_outline_scale(3, 1.0), 1.0);
}

#[test]
fn wall_cutaway_material_protects_portal_and_translucent_materials() {
    assert!(cutaway_material(ROOM_TEXTURE_FLAG_SMOOTH));
    assert!(cutaway_material(ROOM_TEXTURE_FLAG_FLOORTEX)); // geometry, not the texture determines a floor
    assert!(!cutaway_material(35)); // black portal interior
    assert!(!cutaway_material(ROOM_TEXTURE_FLAG_NODRAW));
    assert!(!cutaway_material(ROOM_TEXTURE_FLAG_ALPHATRANS));
    assert!(!cutaway_material(ROOM_TEXTURE_FLAG_PAPERDOLL));
}

#[test]
fn wall_cutaway_filters_complete_triangles_in_the_dense_draw_batches() {
    let mask = std::collections::HashSet::from([[1, 2, 3]]);
    let drawing = RoomDrawing {
        vertices: NULL, tex_vertices: NULL, triangles: NULL, textures: NULL,
        light: RoomLight::White, forest: None, dense_city: None, dense_mesh: None,
        forest_mesh: None, cutaway: Some(&mask), line_size: 0., line_xyz: NULL,
    };
    let corners = [3, 2, 1, 4, 5, 6].map(|id| DenseCorner {
        id, xyz: [id as f32, 0., 0.], normal: [0., 1., 0.], uv: [0.; 2],
        smooth_light: 128, flat_light: 128,
    });
    // This iterator is used by depth, solid and outline drawing, with identical membership.
    let visible: Vec<_> = drawing.visible_corners(&corners).map(|c| c.id).collect();
    assert_eq!(visible, vec![4, 5, 6]);
    assert!(drawing.hides([3, 1, 2])); // ordinary native strip path uses the same key
    assert!(!drawing.hides([4, 5, 6]));
}
