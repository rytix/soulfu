// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Authored visual assemblies in the current Dwarven Fortress. The room
//! mesh, navigation, collision and all actual door/quest state are untouched.

use super::wizard_visibility::{triangle_key, TriangleKey};
use std::collections::{HashMap, HashSet};

pub(super) const SOURCE_VERTICES: u16 = 15400;
const GROUPS: usize = 16;

/// Only the outer map-defining wall segments may visually cut away.
/// This exact source ownership excludes the independent lift, railings,
/// central rampart, gate halls, corner buildings, shops and all their trim.
/// The physical geometry and exterior wall/portal construction are unchanged.
fn owner(id: u16) -> Option<usize> {
    Some(match id {
        11615..=12025 => 0,
        8451..=8843 | 12103..=12118 => 1,
        8844..=8956 => 2,
        8957..=9076 => 3,
        9077..=9450 => 4,
        9451..=9605 => 5,
        9606..=9718 => 6,
        9719..=10127 => 7,
        10128..=10233 => 8,
        10234..=10361 | 12119..=12134 => 9,
        10362..=10746 => 10,
        10747..=10859 => 11,
        10860..=10972 => 12,
        10973..=11388 => 13,
        11389..=11501 => 14,
        11502..=11614 => 15,
        _ => return None,
    })
}

fn authored_group(ids: TriangleKey) -> Option<usize> {
    let group = owner(ids[0])?;
    ids[1..].iter().all(|&id| owner(id) == Some(group)).then_some(group)
}

fn is_ground(points: [[f32; 3]; 3]) -> bool {
    let low = points.iter().map(|p| p[2]).fold(f32::INFINITY, f32::min);
    let high = points.iter().map(|p| p[2]).fold(f32::NEG_INFINITY, f32::max);
    // The original courtyard/tunnel floor lies around -14.55ft. Leave it
    // visible; a thin vertical skirt is still part of the removable shell.
    high <= -14.0 && high - low <= 0.12
}

/// Generated WALLSET0 material faces carry their exact original wall number
/// from room construction. In particular, the active tunnel's model and
/// authored rock jambs disappear together; no guess from a bounding box is
/// needed. Source IDs keep the assignment under any room rotation.
pub(super) fn components(
    visible: &[(u8, TriangleKey)],
    generated: &[(u16, TriangleKey)],
    xyz: impl Fn(u16) -> [f32; 3],
) -> Vec<Vec<TriangleKey>> {
    let generated: HashMap<_, _> = generated.iter()
        .filter(|(wall, _)| *wall < 16)
        .map(|&(wall, ids)| (triangle_key(ids), usize::from(wall)))
        .collect();
    let mut groups: [HashSet<TriangleKey>; GROUPS] = std::array::from_fn(|_| HashSet::new());
    for &(_, ids) in visible {
        let key = triangle_key(ids);
        if let Some(group) = authored_group(ids).or_else(|| generated.get(&key).copied()) {
            if key[0] != key[1] && key[1] != key[2] && !is_ground(ids.map(&xyz)) {
                groups[group].insert(key);
            }
        }
    }
    groups.into_iter().map(|group| {
        let mut keys: Vec<_> = group.into_iter().collect();
        keys.sort_unstable();
        keys
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::camera::Camera;
    use crate::prelude::*;
    use crate::world::test_room::TestRoom;

    fn source_groups(room: &TestRoom, file: Ptr) -> Vec<Vec<TriangleKey>> {
        let vertices = file + room.sdf_read_unsigned_int(file + SRF_VERTEX_OFFSET);
        assert_eq!(room.sdf_read_unsigned_short(vertices), SOURCE_VERTICES);
        let mut triangles = file + room.sdf_read_unsigned_int(file + SRF_TRIANGLE_OFFSET);
        let textures = file + room.sdf_read_unsigned_int(file + SRF_TEXTURE_OFFSET);
        let mut visible = vec![];
        for slot in 0..32u8 {
            let count = room.sdf_read_unsigned_short(triangles);
            triangles += 2;
            for i in 0..u32::from(count) {
                let ids = [0, 4, 8].map(|k| room.sdf_read_unsigned_short(triangles + i * 12 + k));
                if slot < 30 && room.mem[textures + u32::from(slot)] & (8 | 16 | 64) == 0 {
                    visible.push((slot, ids));
                }
            }
            triangles += u32::from(count) * 12;
        }
        components(&visible, &[], |id| room.srf_xyz(vertices + 2 + u32::from(id) * 6))
    }

    #[test]
    fn fortress_source_groups_cover_complete_authored_shells_without_floor() {
        let room = TestRoom::new();
        let source = source_groups(&room, room.file("MINESTN0", SDF_FILE_IS_SRF));
        assert_eq!(source.iter().map(Vec::len).collect::<Vec<_>>(), [
            497, 506, 89, 74, 468, 145, 87, 499, 54, 103, 507, 87, 64, 495, 95, 64,
        ]);
        let all: HashSet<_> = source[..GROUPS].iter().flatten().copied().collect();
        assert_eq!(all.len(), 3834, "full disjoint native exterior shell ownership");
        assert!(all.iter().all(|key| key.iter().all(|&id| owner(id).is_some())));
        for group in &source[..GROUPS] {
            assert!(group.iter().all(|&key| authored_group(key).is_some()));
        }
        // The main courtyard, tracks, actual stair landing and elevation
        // transition are deliberately not members of any linked shell.
        for id in [0, 46, 136, 388, 1660, 2730, 3800, 4942, 5692, 6636, 6991, 7305, 7999, 15204, 15207] {
            assert!(owner(id).is_none());
        }
        // Synthetic generated arch key is linked to the exact native exterior
        // segment, while a ground triangle there remains untouched.
        let generated = [(1, [SOURCE_VERTICES, SOURCE_VERTICES+1, SOURCE_VERTICES+2]), (1, [SOURCE_VERTICES+3, SOURCE_VERTICES+4, SOURCE_VERTICES+5])];
        let linked = components(
            &[(1, generated[0].1), (7, generated[1].1)],
            &generated,
            |id| [f32::from(id - SOURCE_VERTICES), 0.0, if id < SOURCE_VERTICES+3 { -5.0 } else { -14.55 }],
        );
        assert_eq!(linked[1], vec![generated[0].1]);
    }

    /// Every visible source face not part of the exact exterior components
    /// is protected, including the source lift and its metal railing.
    fn protected_source(room:&TestRoom,file:Ptr,source:&[Vec<TriangleKey>])->HashSet<TriangleKey> {
        let exterior:HashSet<_>=source.iter().flatten().copied().collect();
        let mut read=file+room.sdf_read_unsigned_int(file+SRF_TRIANGLE_OFFSET);
        let textures=file+room.sdf_read_unsigned_int(file+SRF_TEXTURE_OFFSET);
        let mut protected=HashSet::new();
        let mut lift=HashSet::new();
        let mut masonry=HashSet::new();
        for slot in 0..32u32 {
            let count=room.sdf_read_unsigned_short(read);read+=2;
            for _ in 0..count {
                let ids=[0,4,8].map(|k|room.sdf_read_unsigned_short(read+k));read+=12;
                if slot>=30 || room.mem[textures+slot]&(8|16|64)!=0 {continue;}
                let key=triangle_key(ids);
                if !exterior.contains(&key){protected.insert(key);}
                // R7 stairs append only new, independent masonry vertices.
                if ids.iter().any(|id|*id>=15220) {
                    assert!(ids.iter().all(|id|(15220..SOURCE_VERTICES).contains(id)));
                    assert!(matches!(slot,7|8));
                    masonry.insert(key);
                }
                if (slot==14&&ids.iter().all(|id|(46..=89).contains(id))) ||
                   (matches!(slot,4|5)&&ids.iter().all(|id|(136..=190).contains(id))) {
                    lift.insert(key);
                }
            }
        }
        assert_eq!(lift.len(),144,"actual steel lift railing and surrounding masonry");
        assert_eq!(masonry.len(),348,"all new physical stair cavity faces");
        assert!(masonry.is_subset(&protected),"new solid staircase closure never cut away");
        assert!(lift.is_subset(&protected));
        assert!(protected.len()>6000,"all independent interior geometry protected");
        protected
    }

    #[test]
    fn fortress_inner_rampart_has_all_caps_trim_and_faces_per_camera() {
        let mut room=TestRoom::new();
        let file=room.file("MINESTN0",SDF_FILE_IS_SRF);
        let source=source_groups(&room,file);
        let protected=protected_source(&room,file,&source);
        assert!(protected.iter().any(|ids|ids.iter().any(|id|(388..=1659).contains(id))));
        let walls=room.file("WALLSET0",SDF_FILE_IS_DDD);
        room.map_enter_room(file,walls,-1);
        let buffer=room.common.roombuffer;
        let floor_before=room.room_heightmap_height(buffer,-12.,-10.);
        // Test around the actual central lift and every side of the inner
        // rampart. Nearby props should obstruct naturally, not vanish.
        for center in [[0.,0.],[-35.,0.],[0.,-36.],[45.,0.],[0.,36.],[-20.,-24.],[28.,24.]] {
            for yaw in (0..65536u32).step_by(4096) {
                let angle=yaw as f32*std::f32::consts::TAU/65536.0;
                let focus=[center[0],center[1],-8.];
                let desired=[center[0]+15.0*angle.sin(),center[1]+15.0*angle.cos(),-2.];
                let cache=room.room.wizard_camera.as_mut().unwrap();
                assert_eq!(cache.resolve_cutaway(desired,&[focus]),desired);
                assert!(cache.hidden().is_disjoint(&protected),"inner structure vanished");
                for group in &source {
                    let n=group.iter().filter(|&&key|cache.hidden_component_triangle(key)).count();
                    assert!(n==0||n==group.len(),"fragmented exterior");
                }
            }
        }
        assert_eq!(room.room_heightmap_height(buffer,-12.,-10.),floor_before);
    }

    #[test]
    fn fortress_real_split_cameras_hide_whole_gate_and_cave_components() {
        let mut room = TestRoom::new();
        room.engine.play_game_active = true;
        let file = room.file("MINESTN0", SDF_FILE_IS_SRF);
        let source = source_groups(&room, file);
        let protected=protected_source(&room,file,&source);
        let walls = room.file("WALLSET0", SDF_FILE_IS_DDD);
        room.map_enter_room(file, walls, -1);
        let positions=[[-1.0,-43.0],[20.0,-50.0],[-12.0,-10.0],[12.0,10.0]];
        let mut heroes=vec![];
        for (i,xy) in positions.into_iter().enumerate() {
            let hero=room.spawn_player(xy,i as u8);
            let floor=room.room_heightmap_height(room.common.roombuffer,xy[0],xy[1]);
            assert!(floor.abs()<79.0);
            room.mem.set(hero.z(),floor);room.mem.set(hero.floor_z(),floor);
            heroes.push((hero,xy,floor));
        }
        for (i,&(hero,_,_)) in heroes.iter().enumerate() {
            room.mem.set_u16(LOCAL_PLAYER_CHARACTER+i as u32*2,hero.number());
        }
        let mut cave_seen=false;
        let mut generated_seen=false;
        for count in [1usize,2,4] {
            for i in 0..4 {
                room.input.player_device_type[i]=if i<count {PLAYER_DEVICE_KEYBOARD+i as u8}else{0};
            }
            for (view,&(_,[x,y],floor)) in heroes.iter().enumerate().take(count) {
                room.split.shown=if count==1 {None}else{Some(view)};
                for yaw in (0..=57344u16).step_by(4096) {
                    for pitch in [1800,4500,8000] {
                        let camera=Camera{turn:[yaw,pitch],turn_add:[0;2],distance:35.0,
                            wanted_distance:35.0,target:[x,y,floor+3.2]};
                        room.set_shared_camera(&camera);
                        assert_eq!(room.mem.floats::<3>(CAMERA_XYZ),camera.place());
                        let cache=room.room.wizard_camera.as_ref().unwrap();
                        assert!(cache.hidden().is_disjoint(&protected),"actual {count}p view {view}: lift or other interior prop hidden");
                        for (group,keys) in source.iter().enumerate() {
                            let touched=keys.iter().filter(|&&key|cache.hidden_component_triangle(key)).count();
                            assert!(touched==0||touched==keys.len(),"fragmented exterior {group} in {count}p view {view}");
                        }
                        if source[1].iter().any(|&key|cache.hidden_component_triangle(key)) {
                            cave_seen=true;
                            generated_seen|=cache.hidden().iter().any(|&key|
                                key.iter().all(|&id|id>=SOURCE_VERTICES)&&cache.hidden_component_triangle(key));
                        }
                        if view<2 {assert!(source[9].iter().all(|&key|!cache.hidden_component_triangle(key)));}
                    }
                }
            }
        }
        assert!(cave_seen,"actual outer cave/tunnel wall cutaway");
        assert!(generated_seen,"generated exterior tunnel shell joins correct source group");
        for (_, [x,y], floor) in heroes {
            assert_eq!(room.room_heightmap_height(room.common.roombuffer,x,y),floor);
        }
    }
}
