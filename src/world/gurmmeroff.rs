// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! One authoritative Gurmmeroff character and one synchronized native visual actor.
use crate::prelude::*;

/// The two approved meshes share an origin. The forebody reaches +8.2 ft and
/// its haunches reach -6.0 ft; the narrow, armored tail extends to -18.65 ft
/// and is not a second damage target. Keep movement on the native 4.5 ft hull.
pub(super) fn hurtbox_contact(offset: [f32; 3], front: [f32; 2], particle_radius: f32, frame: u16) -> bool {
    let length = front[X].hypot(front[Y]);
    if !length.is_finite() || length < 0.001 {
        return false;
    }
    let [fx, fy] = front.map(|value| value / length);
    let along = offset[X] * fx + offset[Y] * fy;
    let side = offset[X] * fy - offset[Y] * fx;
    let radius = particle_radius.max(0.0);
    let head = if (266..=281).contains(&frame) || (488..=515).contains(&frame) { 7.5 } else { 6.3 };
    [
        (-2.8, 3.8, 5.35, 0.0, 9.45),
        (3.0, 4.0, 5.25, 0.0, 11.45),
        (head, 2.25, 4.35, 3.8, 9.2),
    ]
    .iter()
    .any(|&(center, long, wide, low, high)| {
        offset[Z] + radius >= low && offset[Z] - radius <= high
            && ((along - center) / (long + radius)).powi(2)
                + (side / (wide + radius)).powi(2) <= 1.0
    })
}

impl Game {
    /// Run after character motion, collision and particle hit callbacks, before
    /// any viewport builds bone matrices. A rear actor can be in any slot:
    /// synchronization does not depend on the engine's character update order.
    pub(super) fn sync_gurmmeroff_parts(&mut self) {
        let front_index = self.sdf_find_filetype("CGURMFR", SDF_FILE_IS_RUN);
        let hind_index = self.sdf_find_filetype("CGURMHD", SDF_FILE_IS_RUN);
        if front_index == NULL || hind_index == NULL {
            return;
        }
        let front_script = self.sdf_index_get_data(front_index);
        let hind_script = self.sdf_index_get_data(hind_index);
        let mut seen = [false; MAX_CHARACTER as usize];
        for i in 0..MAX_CHARACTER as usize {
            if self.object.main_character_on[i] == 0 || self.object.main_character_script_start[i] != hind_script {
                continue;
            }
            let hind = Character::nth(i as u32);
            let owner = self.mem.get(hind.owner()) as usize;
            if owner >= MAX_CHARACTER as usize
                || self.object.main_character_on[owner] == 0
                || self.object.main_character_script_start[owner] != front_script
                || seen[owner]
            {
                self.obj_destroy(hind.ptr());
                continue;
            }
            seen[owner] = true;
            let front = Character::nth(owner as u32);
            let position = self.mem.get(front.position());
            self.mem.set(hind.position(), position);
            self.mem.set(hind.goto(), [position[X], position[Y]]);
            self.mem.set(hind.velocity(), [0.0; 3]);
            self.mem.set(hind.floor_z(), self.mem.get(front.floor_z()));
            self.mem.set(hind.spin(), self.mem.get(front.spin()));
            self.mem.set(hind.front(), self.mem.get(front.front()));
            self.mem.set(hind.side(), self.mem.get(front.side()));
            self.mem.set(hind.up(), self.mem.get(front.up()));
            self.mem.set(hind.frame(), self.mem.get(front.frame()));
            self.mem[hind.action()] = self.mem[front.action()];
            self.mem[hind.default_action()] = self.mem[front.default_action()];
            self.mem[hind.flatness()] = self.mem[front.flatness()];
            self.mem[hind.alpha()] = self.mem[front.alpha()];
            // Rear never acquires a second combat HP pool or an encounter entry.
            self.mem[hind.hits()] = 1;
            self.mem[hind.hits_max()] = 1;
        }
        // If an unexpected external removal loses the rear, fail closed: the
        // outstanding room controller may retry the complete boss, but never
        // let a half-body continue attacking or mark the fight defeated.
        for i in 0..MAX_CHARACTER as usize {
            if self.object.main_character_on[i] != 0
                && self.object.main_character_script_start[i] == front_script
                && !seen[i]
            {
                self.obj_destroy(Character::nth(i as u32).ptr());
            }
        }
    }

}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::test_room::TestRoom;

    fn actors(room: &TestRoom, name: &str) -> Vec<Character> {
        let script = room.file(name, SDF_FILE_IS_RUN);
        (0..MAX_CHARACTER as u32).map(Character::nth)
            .filter(|c| room.is_alive(*c) && room.object.main_character_script_start[c.number() as usize] == script)
            .collect()
    }

    fn party(room: &mut TestRoom, count: usize) -> Vec<Character> {
        let heroes: Vec<_> = (0..count).map(|i| room.spawn_player([18.0 + i as f32 * 2.0, 18.0], 0)).collect();
        for (i, h) in heroes.iter().enumerate() {
            room.mem.set_u16(LOCAL_PLAYER_CHARACTER + i as u32 * 2, h.number());
            room.input.player_device_type[i] = if i == 0 { PLAYER_DEVICE_KEYBOARD } else { PLAYER_DEVICE_JOYSTICK_1 + i as u8 - 1 };
            room.mem[h.hits_max()] = 100;
            room.mem[h.hits()] = 100;
            for kind in 0..7 {
                room.mem[h.defense(kind)] = 0;
            }
        }
        heroes
    }

    fn place(room: &mut TestRoom, ch: Character, [x, y]: [f32; 2]) {
        let floor = room.room_heightmap_height(room.common.roombuffer, x, y);
        room.mem.set_floats(ch.ptr(), &[x, y, floor, x, y]);
        room.mem.set(ch.velocity(), [0.0; 3]);
        room.mem.set(ch.invincible_timer(), 0);
    }

    fn assert_pair(room: &TestRoom, front: Character, hind: Character) {
        assert_eq!(room.mem.get(hind.owner()), front.number());
        assert_eq!(room.mem.get(hind.position()), room.mem.get(front.position()));
        assert_eq!(room.mem.get(hind.front()), room.mem.get(front.front()));
        assert_eq!(room.mem.get(hind.side()), room.mem.get(front.side()));
        assert_eq!(room.mem.get(hind.up()), room.mem.get(front.up()));
        assert_eq!(room.mem.get(hind.spin()), room.mem.get(front.spin()));
        assert_eq!(room.mem.get(hind.frame()), room.mem.get(front.frame()));
        assert_eq!(room.mem[hind.action()], room.mem[front.action()]);
        assert_eq!(room.mem[hind.team()], TEAM_NEUTRAL);
        assert_ne!(room.mem.get(hind.flags()) & CHAR_NO_COLLISION, 0);
        assert_eq!(room.mem[hind.hits()], 1);
    }

    fn ready(room: &mut TestRoom, front: Character) {
        room.mem.set(front.ai_timer(), 60000);
        for _ in 0..108 {
            if room.mem[front.ai_state()] == 1 {
                break;
            }
            room.run(1);
        }
        assert_eq!(room.mem[front.ai_state()], 1, "native entry clip");
        room.mem.set(front.ai_timer(), 60000);
        room.run(2);
        room.mem.set(front.second_event_timer(), 0);
        room.mem.set(front.spin(), 16384);
        room.mem.set(front.front(), [0.0, 1.0, 0.0]);
        room.mem.set(front.side(), [1.0, 0.0, 0.0]);
        room.character_bone_frame_all();
    }

    // Verified local Vorbis archive: native cue ID, RAW name, authored frame,
    // dispatch volume and final Ogg granule at 22050Hz mono.
    const GUR_AUDIO: [(i32,&str,u16,u8,u32);23] = [
        (1, "GURLIFT", 14, 175, 13230),
        (2, "GURLAND", 50, 205, 11025),
        (3, "GURROAR", 58, 215, 19845),
        (4, "GURSTPL", 185, 105, 6615),
        (5, "GURSTPR", 217, 105, 6615),
        (6, "GURBTCG", 266, 160, 5513),
        (7, "GURBITE", 276, 205, 7718),
        (8, "GURCLCG", 325, 155, 5513),
        (9, "GURCLAW", 339, 205, 8820),
        (10, "GURSWCG", 397, 165, 6615),
        (11, "GURSWEP", 416, 210, 8820),
        (12, "GURSWFL", 425, 135, 3969),
        (13, "GURRBR", 476, 165, 5513),
        (14, "GURRPUSH", 488, 190, 5513),
        (15, "GURRIMP", 506, 225, 11025),
        (16, "GURRBRK", 515, 165, 7718),
        (17, "GURHURT", 543, 125, 8820),
        (18, "GURSTNL", 590, 135, 4410),
        (19, "GURSTNR", 628, 135, 4410),
        (20, "GURDKNE", 676, 165, 6615),
        (21, "GURDBOD", 705, 210, 11025),
        (22, "GURDHEA", 722, 175, 6615),
        (23, "GURDSET", 747, 125, 6615),
    ];

    #[test]
    fn gurmmeroff_audio_all_23_native_raw_unique_gain_and_binding() {
        let mut room=TestRoom::new();
        let _=party(&mut room,1);
        let front=room.spawn("CGURMFR",[0.,0.],TEAM_MONSTER,0);
        let mut seen=std::collections::BTreeSet::new();
        for (id,name,_,volume,granule) in GUR_AUDIO {
            let file=room.file(name,SDF_FILE_IS_RAW);
            assert!(seen.insert(file),"{name} must resolve to one distinct native RAW");
            let samples=room.mem.u32(file);
            assert!(samples.abs_diff(granule)<=512,"{name} native decoded duration {samples}/{granule}");
            let peak=room.mem.slice(file+4,samples*2).as_chunks::<2>().0.iter()
                .map(|&x|i16::from_le_bytes(x).unsigned_abs()).max().unwrap();
            assert!((100..24576).contains(&peak),"{name} native PCM peak {peak}, no clipping");
            room.sound.take_test_played();
            room.sound.stop_sounds();
            let _=crate::sound::trace_test_effects(true);
            assert_eq!(room.call_for(front,"GURSFX.PLAY",&[id]),1);
            let effects=crate::sound::trace_test_effects(false);
            assert_eq!(effects,[(front.ptr(),file,256,((u16::from(volume)*255)>>8) as u8)]);
            assert_eq!(room.sound.take_test_played(),[file]);
        }
    }

    fn gur_timeline(room:&mut TestRoom,front:Character,hind:Character,ticks:u32)->Vec<(u16,i32)> {
        let files=GUR_AUDIO.iter().map(|&(id,name,_,_,_)|(id,room.file(name,SDF_FILE_IS_RAW))).collect::<Vec<_>>();
        room.sound.take_test_played();
        room.sound.stop_sounds();
        let mut heard=vec![];
        for _ in 0..ticks {
            if !room.is_alive(front) {break;}
            let frame=room.mem.get(front.frame());
            room.run(1);
            if room.is_alive(front){assert_pair(room,front,hind);}
            for played in room.sound.take_test_played() {
                if let Some((id,_))=files.iter().find(|(_,file)|*file==played){heard.push((frame,*id));}
            }
            room.sound.stop_sounds();
        }
        heard
    }
    fn check_gur_timeline(heard:&[(u16,i32)],expected:&[i32]) {
        assert_eq!(heard.iter().map(|&(_,id)|id).collect::<Vec<_>>(),expected,"native paired cue sequence {heard:?}");
        for &(frame,id) in heard {
            let expected_frame=GUR_AUDIO.iter().find(|e|e.0==id).unwrap().2;
            assert!(frame.abs_diff(expected_frame)<=2,"Gurm cue {id} native frame {frame}, authored {expected_frame}");
        }
    }
    #[test]
    fn gurmmeroff_audio_native_entry_four_attacks_and_death_once() {
        let mut room=TestRoom::new();
        let kind=room.room.room_water_type;
        let floor=room.room_heightmap_height(room.common.roombuffer,0.,0.);
        room.set_water(kind,floor-3.0);
        let heroes=party(&mut room,1);
        place(&mut room,heroes[0],[40.,40.]);
        let front=room.spawn("CGURMFR",[0.,0.],TEAM_MONSTER,0);
        let hind=actors(&room,"CGURMHD")[0];
        room.mem.set(front.ai_timer(),60000);
        let entry=gur_timeline(&mut room,front,hind,62);
        check_gur_timeline(&entry,&[1,2,3]);
        ready(&mut room,front);
        for (attack,expected) in [(1,&[6,7][..]),(2,&[8,9][..]),(3,&[10,11,12][..]),(4,&[13,14,15,16][..])] {
            place(&mut room,front,[0.,0.]);
            room.mem.set(front.spin(),16384);
            room.mem.set(front.front(),[0.,1.,0.]);
            room.mem.set(front.side(),[1.,0.,0.]);
            room.character_bone_frame_all();
            room.mem.set(front.second_event_timer(),0);
            room.mem.set(front.ai_timer(),60000);
            assert_eq!(room.call_for(front,"CGURMFR.START",&[attack]),1);
            let heard=gur_timeline(&mut room,front,hind,110);
            check_gur_timeline(&heard,expected);
        }
        room.mem.set(front.invincible_timer(),0);
        room.damage_character(front.number(),0,32000,0,TEAM_GOOD);
        let death=gur_timeline(&mut room,front,hind,125);
        check_gur_timeline(&death,&[20,21,22,23]);
        assert!(!room.is_alive(front) && !room.is_alive(hind));
    }

    #[test]
    fn gurmmeroff_native_pair_never_desynchronizes_and_falls_together() {
        for count in [1, 2, 3, 4] {
            let mut room = TestRoom::new();
            let _heroes = party(&mut room, count);
            let front = room.spawn("CGURMFR", [0.0, 0.0], TEAM_MONSTER, 0);
            assert_eq!(room.mem[front.hits_max()] as usize, 42 + (count - 1) * 21);
            assert_eq!(actors(&room, "CGURMHD").len(), 1);
            let hind = actors(&room, "CGURMHD")[0];
            assert_eq!(room.model_slot_get_ptr(front.base_model().ptr()), room.file("GURFORE", SDF_FILE_IS_RDY));
            assert_eq!(room.model_slot_get_ptr(hind.base_model().ptr()), room.file("GURHIND", SDF_FILE_IS_RDY));
            room.mem.set(front.ai_timer(), 60000);
            for _ in 0..102 {
                room.run(1);
                assert_pair(&room, front, hind);
            }
            ready(&mut room, front);
            // The sync runs after native movement/collisions, not a stale script tick.
            place(&mut room, front, [3.0, -4.0]);
            room.mem.set(front.spin(), 32768);
            room.run(1);
            assert_pair(&room, front, hind);
            room.mem.set(front.invincible_timer(), 0);
            room.damage_character(front.number(), 0, 32000, 0, TEAM_GOOD);
            assert_eq!(room.mem[front.hits()], 0);
            assert_eq!(room.mem[front.ai_state()], 2);
            for _ in 0..60 {
                room.run(1);
                assert!(room.is_alive(front) && room.is_alive(hind));
                assert_pair(&room, front, hind);
            }
            for _ in 0..65 {
                room.run(1);
                assert_eq!(room.is_alive(front), room.is_alive(hind), "no orphan body");
                if !room.is_alive(front) {
                    break;
                }
            }
            assert!(!room.is_alive(front) && !room.is_alive(hind));
        }
    }

    #[test]
    fn gurmmeroff_fore_and_hind_hits_share_only_the_primary_hp() {
        let mut room = TestRoom::new();
        for (offset, hit) in [
            ([0.0, 7.4, 6.0], true), ([0.0, -4.5, 4.0], true),
            ([0.0, -15.0, 4.0], false), ([7.2, 0.0, 5.0], false),
        ] {
            room.obj_setup();
            let hero = party(&mut room, 1)[0];
            let front = room.spawn("CGURMFR", [0.0, 0.0], TEAM_MONSTER, 0);
            let hind = actors(&room, "CGURMHD")[0];
            ready(&mut room, front);
            room.mem[hero.dexterity()] = 50;
            let hp = room.mem[front.hits()];
            let script = room.file("PARROW", SDF_FILE_IS_RUN);
            room.object.global_spawn_team = TEAM_GOOD;
            room.object.global_spawn_owner = hero.number();
            room.object.global_spawn_target = MAX_CHARACTER;
            let z = room.mem.get(front.z()) + offset[Z];
            let p = Particle::from_ptr(room.obj_spawn(PARTICLE, offset[X], offset[Y], z, script, MAX_PARTICLE)).unwrap();
            room.mem.set(p.width(), 0.3);
            room.mem.set(p.flags(), PART_CHAR_COLLISION_ON | PART_SPIN_ON);
            room.mem.set(p.velocity_x(), 0.0);
            room.mem.set(p.velocity_y(), 0.0);
            room.mem.set(p.velocity_z(), 0.0);
            room.character_collide_all();
            room.particle_update_all();
            assert_eq!(room.mem[front.hits()] < hp, hit, "{offset:?}");
            assert_eq!(room.mem[hind.hits()], 1);
            assert_eq!(room.mem.get(front.box_size()), 4.5);
        }
    }

    #[test]
    fn gurmmeroff_actual_bite_claw_tail_contacts_and_safe_lanes() {
        for (attack, frame, point, safe, damage) in [
            (1, 276, [0.0, 9.2], [-9.0, 0.0], 4),
            (2, 339, [-1.95, 7.4], [8.0, 7.4], 5),
            (3, 416, [9.47, -1.44], [-10.0, -1.44], 5),
        ] {
            let mut room = TestRoom::new();
            let heroes = party(&mut room, 2);
            let front = room.spawn("CGURMFR", [0.0, 0.0], TEAM_MONSTER, 0);
            let hind = actors(&room, "CGURMHD")[0];
            ready(&mut room, front);
            place(&mut room, heroes[0], point);
            place(&mut room, heroes[1], safe);
            room.mem.set(front.reload_right_timer(), 60000); // Isolate authored contact from body pressure.
            assert_eq!(room.call_for(front, "CGURMFR.START", &[attack]), 1);
            let mut contacts = Vec::new();
            for _ in 0..90 {
                let f = room.mem.get(front.frame());
                let before = room.mem[heroes[0].hits()];
                room.run(1);
                assert_pair(&room, front, hind);
                if room.mem[heroes[0].hits()] < before {
                    contacts.push((f, before-room.mem[heroes[0].hits()]));
                }
            }
            assert!(contacts.len() == 1 && (frame-1..=frame).contains(&contacts[0].0) && contacts[0].1 == damage, "single authored contact: {contacts:?}");
            assert_eq!(room.mem[heroes[1].hits()], 100);
        }
    }

    #[test]
    fn gurmmeroff_rush_has_warned_travel_one_impact_and_side_escape() {
        let mut room = TestRoom::new();
        // ARENA000 nominal water is only 0.196ft below its zero floor.
        // Make this isolated attack fixture genuinely dry, as required by
        // the real sewer court clearance; actual collision and attack unchanged.
        let kind = room.room.room_water_type;
        let ground = room.room_heightmap_height(room.common.roombuffer, 0., 0.);
        room.set_water(kind, ground - 3.0);
        assert!(ground > room.room.room_water_level + 0.3);
        let heroes = party(&mut room, 2);
        let front = room.spawn("CGURMFR", [0.0, 0.0], TEAM_MONSTER, 0);
        let hind = actors(&room, "CGURMHD")[0];
        ready(&mut room, front);
        room.mem.set(front.reload_right_timer(), 60000);
        place(&mut room, heroes[0], [0.0, 15.5]);
        place(&mut room, heroes[1], [8.0, 15.5]);
        let start = room.place(front);
        assert_eq!(room.call_for(front, "CGURMFR.START", &[4]), 1);
        assert!(!room.particles("PJWARN").is_empty());
        // Exercise the real periodic AI while armed: it must not overwrite
        // the rush's fixed goal with a stationary recovery goal.
        room.mem.set(front.ai_timer(), 1);
        let mut contact = Vec::new();
        let mut travel = 0.0f32;
        for _ in 0..95 {
            let frame = room.mem.get(front.frame());
            let before = room.mem[heroes[0].hits()];
            room.run(1);
            assert_pair(&room, front, hind);
            let p = room.place(front);
            let distance = (p[X]-start[X]).hypot(p[Y]-start[Y]);
            if (503..=507).contains(&frame) {
                println!("rush frame={frame} waist={p:?} heading={:?} hero={:?} hp={} armed={}",
                    room.mem.get(front.front()), room.place(heroes[0]),
                    room.mem[heroes[0].hits()], room.mem[front.charge()]);
            }
            if (461..488).contains(&frame) {
                assert!(distance < 0.5, "stationary warned windup");
            }
            if (488..=506).contains(&frame) {
                travel = travel.max(distance);
            }
            if room.mem[heroes[0].hits()] < before {
                contact.push((frame, before - room.mem[heroes[0].hits()]));
            }
        }
        assert!(travel > 5.0, "{travel}: real body translation");
        assert!(contact.len() == 1 && (505..=506).contains(&contact[0].0) && contact[0].1 == 6, "{contact:?}");
        assert_eq!(room.mem[heroes[1].hits()], 100);
    }

    #[test]
    fn gurmmeroff_real_sewer_wooden_deck_descend_climb_and_no_water_entry() {
        let mut room=TestRoom::new();
        room.call("MAPGEN.SETUP",&[]);
        let heroes=party(&mut room,1);
        let file=room.file("SEWERBS0",SDF_FILE_IS_SRF);
        let number=(0..room.map.num_map_room).find(|&n|
            room.map_get(n as i32,crate::world::map::MAP_ROOM_SRF)==Some(file as i32)).unwrap();
        let previous=crate::world::forest_tests::neighbors(&room,number as i32)[0];
        room.call("MAPGEN.SETCURRENTROOM",&[previous]);
        room.call("CDOOR.CHANGEROOM",&[number as i32,0]);
        assert_eq!(room.map.map_current_room,number);
        let rot=room.mem.u16(MAP_ROOM_DATA+u32::from(number)*40+8);
        let a=f32::from(rot)*std::f32::consts::TAU/65536.0;
        let (sin,cos)=a.sin_cos();
        let world=|[x,y]:[f32;2]|[x*cos-y*sin,x*sin+y*cos];
        let floor=|room:&TestRoom,p:[f32;2]|room.room_heightmap_height(room.common.roombuffer,p[X],p[Y]);
        let high=world([-12.0,-20.0]);
        let low=world([1.8,-20.0]);
        let bank=floor(&room,high);
        let deck=floor(&room,low);
        assert!(bank-deck>1.5 && bank-deck<1.75,"authored deck seam {bank} -> {deck}");
        assert!(deck>room.room.room_water_level+0.3);
        // Actual collision samples sixteen points around the 4.5ft hull.
        // At this authored location all sixteen are on the wooden deck,
        // unlike x2.2 where an articulated foot hangs over the canal.
        for i in (0..room.common.sine_table.len()).step_by(256) {
            let p=[low[X]+4.5*room.common.sine_table[i],low[Y]+4.5*room.common.cosine_table[i]];
            assert!((floor(&room,p)-deck).abs()<0.1,"entire native hull on the deck: {p:?}");
        }
        // Keep the real room, props, doors, and original trap controller.
        // Controlled spawn isolates the path from the separately tested native
        // boss entry and from random attack choice, not from room collision.
        let hero=heroes[0];
        let hero_p=world([-16.0,-34.0]);
        place(&mut room,hero,hero_p);
        let hero_floor=floor(&room,hero_p);
        room.mem.set(hero.floor_z(),hero_floor);
        room.mem[hero.action()]=ACTION_STAND;
        room.mem[hero.default_action()]=ACTION_STAND;
        room.mem[hero.button_flags()]=0;
        room.mem.set(hero.ai_timer(),60000);
        // The entry event explicitly schedules one AI tick. Keep the player
        // unacquirable only during the controlled entry (native mixed-horde
        // pursuit separately tests real targets), not during the path itself.
        room.mem.set(hero.invincible_timer(),60000);
        let front=room.spawn("CGURMFR",high,TEAM_MONSTER,0);
        place(&mut room,front,high);
        room.mem.set(front.floor_z(),bank);
        let hind=actors(&room,"CGURMHD")[0];
        ready(&mut room,front);
        // Wait for the actual authored entry animation to finish. Do not
        // set ACTION_STAND, frame, position, or a fake walking velocity.
        for _ in 0..90 {
            if room.mem[front.action()]==ACTION_STAND && room.mem[front.charge()]!=1 {break;}
            room.call_for(front,"CFOREST.STOP",&[]);
            room.run(1);
        }
        assert_eq!(room.mem[front.action()],ACTION_STAND,"entry must finish before walking");
        room.mem.set(front.ai_timer(),60000);
        room.mem.set(front.second_event_timer(),0);
        room.mem.set(hero.invincible_timer(),600);
        room.mem.set(front.spin(),rot);
        // The bone-frame helper does not guarantee the native direction
        // fields were recomputed after this controlled initial spin.
        room.mem.set(front.front(),[cos,sin,0.0]);
        room.mem.set(front.side(),[sin,-cos,0.0]);
        room.character_bone_frame_all();
        // Validate the precise landing and its reverse heading using the
        // actual authored body and typed native floating script arguments.
        for direction in [-1.0f32,1.0] {
            let pose=[low[X],low[Y],deck,cos*direction,sin*direction];
            assert_eq!(room.call_for_with_floats(front,"GURBOSS.SAFEPOSE",&[],&pose),1,"safe narrow deck in both directions");
        }
        println!("deck fixture start rot={rot} pos={:?} z={} front={:?} action={} ai={} props={:?}",
            room.place(front),room.mem.get(front.z()),room.mem.get(front.front()),room.mem[front.action()],
            room.mem.get(front.ai_timer()), ["CCRATE","CBARREL","CCHEST","CLIZZER"].into_iter()
                .flat_map(|s|actors(&room,s).into_iter().map(move |a|(s,a))).map(|(s,a)|(s,room.place(a),room.mem.get(a.z()))).collect::<Vec<_>>());
        let chests=actors(&room,"CCHEST").len();
        let props=actors(&room,"CCRATE").len()+actors(&room,"CBARREL").len();
        assert!(chests>=2 && props>0);
        // Actual script leg planning and native movement, no position writes
        // after the intro. The deck is wide enough here for all four feet.
        for (leg,local) in [[-7.2,-20.],[-2.6,-20.],[1.8,-20.],[-3.,-20.],[-7.5,-20.],[-12.,-20.]].into_iter().enumerate() {
            let target=world(local);
            let start=room.place(front);
            let initial=room.call_for_with_floats(front,"CGURMFR.TRYGOAL",&[],&target);
            println!("deck leg {leg} initial={initial} start={start:?} target={target:?} z={} goto={:?} action={} hp={}",
                room.mem.get(front.z()),room.mem.get(front.goto()),room.mem[front.action()],room.mem[front.hits()]);
            assert_eq!(initial,1,"walk leg {leg} {start:?} -> {target:?}");
            // Prove that the real script consumed the two float arguments.
            // The previous fixture accidentally sent integer bit patterns,
            // so the actor walked toward the origin rather than the deck.
            let delta=[target[X]-start[X],target[Y]-start[Y]];
            let len=delta[X].hypot(delta[Y]);
            let committed=room.mem.get(front.goto());
            let expected=[start[X]+delta[X]*len.min(5.0)/len,start[Y]+delta[Y]*len.min(5.0)/len];
            assert!((committed[X]-expected[X]).hypot(committed[Y]-expected[Y])<0.06,
                "native float goal must match the deck route: {committed:?} vs {expected:?}");
            for tick in 0..160 {
                let before=room.place(front);
                let committed=room.mem.get(front.goto());
                let committed_distance=(before[X]-committed[X]).hypot(before[Y]-committed[Y]);
                if tick>0 && tick%25==0 && (before[X]-target[X]).hypot(before[Y]-target[Y])>0.12 {
                    let dx=target[X]-before[X];
                    let dy=target[Y]-before[Y];
                    let d=dx.hypot(dy);
                    let heading=[dx/d,dy/d];
                    let distance=d.min(5.0);
                    let z=room.mem.get(front.z());
                    let pose=|p:[f32;2]|[p[X],p[Y],z,heading[X],heading[Y]];
                    let mut checks=Vec::new();
                    for i in 0..=3 {
                        let p=[before[X]+heading[X]*distance*i as f32/3.0,before[Y]+heading[Y]*distance*i as f32/3.0];
                        let ok=room.call_for_with_floats(front,"GURBOSS.SAFEPOSE",&[],&pose(p));
                        let body=room.call_for_with_floats(front,"GURBOSS.BODYCLEAR",&[],&pose(p)[..3]);
                        checks.push((p,floor(&room,p),ok,body));
                    }
                    let candidate=[before[X]+heading[X]*distance,before[Y]+heading[Y]*distance];
                    let walk_clear=room.call_for_with_floats(front,"GURBOSS.WALKLEG",&[],&candidate);
                    let previous_goal=room.mem.get(front.goto());
                    // Never overwrite a still-active committed leg during rotation,
                    // hit reaction or dynamic collision. The normal mover must
                    // finish that leg; a stalled body fails the final distance
                    // assertion with the detailed physical trace below.
                    let ready_for_next=committed_distance<=0.12 && room.mem[front.charge()]!=1
                        && room.call_for(front,"CFOREST.CANTHINK",&[])!=0;
                    let accepted=if ready_for_next {room.call_for_with_floats(front,"CGURMFR.TRYGOAL",&[],&target)} else {-1};
                    println!("deck retry leg={leg} tick={tick} accepted={accepted} pos={before:?} z={z} heading={heading:?} current_front={:?} prev_goal={previous_goal:?} next_goal={:?} action={} default={} frame={} ai={} charge={} walk_clear={walk_clear} checks={checks:?}",
                        room.mem.get(front.front()),room.mem.get(front.goto()),room.mem[front.action()],room.mem[front.default_action()],
                        room.mem.get(front.frame()),room.mem.get(front.ai_timer()),room.mem[front.charge()]);
                    if accepted==0 {assert_eq!(room.mem.get(front.goto()),previous_goal,"rejected route changed the goal");}
                    if ready_for_next {
                        assert_eq!(accepted,1,"continue native leg {leg}");
                        let actual=room.mem.get(front.goto());
                        assert!((actual[X]-candidate[X]).hypot(actual[Y]-candidate[Y])<0.06,"retry must commit the real requested float goal");
                    }
                }
                room.run(1);
                assert!(room.is_alive(front));
                assert_pair(&room,front,hind);
                assert_eq!(room.map.map_current_room,number);
                let here=room.place(front);
                if tick%10==0 {
                    println!("deck leg={leg} tick={tick} pos={here:?} z={} floor={} v={:?} heading={:?} goto={:?} action={} default={} frame={} ai={} hp={}",
                        room.mem.get(front.z()),floor(&room,here),room.mem.get(front.velocity()),room.mem.get(front.front()),
                        room.mem.get(front.goto()),room.mem[front.action()],room.mem[front.default_action()],room.mem.get(front.frame()),
                        room.mem.get(front.ai_timer()),room.mem[front.hits()]);
                }
                assert!((here[X]-before[X]).hypot(here[Y]-before[Y])<1.5);
                assert!(floor(&room,here)>room.room.room_water_level+0.3);
                if (here[X]-target[X]).hypot(here[Y]-target[Y])<0.12 {break;}
            }
            let here=room.place(front);
            assert!((here[X]-target[X]).hypot(here[Y]-target[Y])<0.12,"native walk leg {leg}: {start:?} -> {here:?}, goal {target:?}");
            if leg==2 || leg==5 {
                room.run(35); // allow the native gravity/step integrator to settle
                let expected=if leg==2 {deck} else {bank};
                let actual=room.mem.get(front.z());
                assert!((actual-expected).abs()<0.65,"body actually descends/climbs: leg {leg}, z {actual}, expected {expected}");
                assert_pair(&room,front,hind);
            }
        }
        let water=world([13.0,-20.0]);
        assert!(floor(&room,water)<room.room.room_water_level);
        let pose=[water[X],water[Y],bank,cos,sin];
        assert_eq!(room.call_for_with_floats(front,"GURBOSS.SAFEPOSE",&[],&pose),0,"open water still forbidden");
        let west=world([-27.0,-12.0]);
        assert!(floor(&room,west)>room.room.room_water_level+0.3);
        assert_eq!(room.call_with_floats("GURBOSS.COURTCONTAINS",&[],&west),1,"connected western deck allowed");
        assert_eq!(actors(&room,"CCHEST").len(),chests);
        assert_eq!(actors(&room,"CCRATE").len()+actors(&room,"CBARREL").len(),props);
    }
    #[test]
    fn gurmmeroff_real_sewer_mixed_horde_pursuit_and_one_reward() {
        for count in [1usize,2,4] {
            let mut room=TestRoom::new();
            room.call("MAPGEN.SETUP",&[]);
            let heroes=party(&mut room,count);
            let file=room.file("SEWERBS0",SDF_FILE_IS_SRF);
            let number=(0..room.map.num_map_room).find(|&n|
                room.map_get(n as i32,crate::world::map::MAP_ROOM_SRF)==Some(file as i32)).unwrap();
            let previous=crate::world::forest_tests::neighbors(&room,number as i32)[0];
            room.call("MAPGEN.SETCURRENTROOM",&[previous]);
            room.call("CDOOR.CHANGEROOM",&[number as i32,0]);
            assert_eq!(room.map.map_current_room,number);
            for (slot, &hero) in heroes.iter().enumerate() {
                assert!(room.is_alive(hero) && room.mem[hero.hits()] > 0);
                assert_eq!(room.mem.u16(LOCAL_PLAYER_CHARACTER + slot as u32 * 2), hero.number());
            }
            let chests=actors(&room,"CCHEST").len();
            let doors=actors(&room,"CDOOR").len();
            assert!(chests>=2 && doors==1);
            let lizard_script=room.file("CLIZZER",SDF_FILE_IS_RUN);
            let mut ids:Vec<_>=(0..MAX_CHARACTER as u32).map(Character::nth)
                .filter(|c| {
                    let i=c.number() as usize;
                    (room.is_alive(*c)||room.object.main_character_reserve_on[i]==255)
                        && room.object.main_character_script_start[i]==lizard_script
                }).map(|c|room.mem[c.room_object()]).collect();
            ids.sort_unstable();
            assert_eq!(ids,[1,4],"outer original native horde actors, source IDs preserved");
            assert_eq!(room.call("GURBOSS.SPAWNBOSS",&[]),0,"no boss before authentic trap");
            let rot=room.mem.u16(MAP_ROOM_DATA+u32::from(number)*40+8);
            let a=f32::from(rot)*std::f32::consts::TAU/65536.0;
            let (sin,cos)=a.sin_cos();
            let world=|[x,y]:[f32;2]|[x*cos-y*sin,x*sin+y*cos];
            let hold=|room:&mut TestRoom,ch:Character,p:[f32;2]|{
                place(room,ch,p);
                let floor=room.room_heightmap_height(room.common.roombuffer,p[X],p[Y]);
                assert!(floor>room.room.room_water_level+0.3 && floor<4.0,"valid dry hero ground: {p:?} z={floor}");
                room.mem.set(ch.floor_z(),floor);
                room.mem[ch.action()]=ACTION_STAND;
                room.mem[ch.default_action()]=ACTION_STAND;
                room.mem[ch.button_flags()]=0;
                for button in 0..4 { room.mem[ch.button_timer(button)]=0; }
                room.mem.set(ch.ai_timer(),60000);
                // Native AcquireTarget ignores intimer >= 1000; preserve
                // protection in the ordinary targetable range instead.
                room.mem.set(ch.invincible_timer(),600);
            };
            // Genuine local players enter the original PTRAP radius; no
            // deletion of enemies, no simulated trigger, no fabricated boss.
            for (slot,&hero) in heroes.iter().enumerate(){
                let p=world([-8.0+slot as f32*2.5,-33.0]);
                hold(&mut room,hero,p);
            }
            for _ in 0..240 {
                room.run(1);
                if actors(&room,"CGURMFR").len()==1 && actors(&room,"CLIZZER").len()==2 {break;}
            }
            assert_eq!(room.call("GURBOSS.ENCOUNTERSTARTED",&[]),1);
            let lizards=actors(&room,"CLIZZER");
            assert_eq!(lizards.len(),2);
            assert!(lizards.iter().all(|&c|room.mem[c.team()]==TEAM_MONSTER));
            let front=actors(&room,"CGURMFR")[0];
            let hind=actors(&room,"CGURMHD")[0];
            room.mem.set(front.ai_timer(),60000);
            for _ in 0..108 {
                room.run(1);
                assert_pair(&room,front,hind);
                if room.mem[front.ai_state()]==1{break;}
            }
            assert_eq!(room.mem[front.ai_state()],1,"native entry, genuine mixed room");
            assert_eq!(room.call("GURBOSS.GUARDED",&[number as i32]),1);
            assert_eq!(actors(&room,"CCHEST").len(),chests);
            assert_eq!(actors(&room,"CDOOR").len(),doors);
            let special=actors(&room,"CCHEST").into_iter().find(|&c|
                room.mem[c.equip_colors(0)]>>6==3).expect("original metal reward");
            room.mem.set(heroes[0].ai_timer(),0);
            assert_eq!(room.call_for(special,"CCHEST.UNLOCKEFFECT",&[special.ptr() as i32,heroes[0].ptr() as i32,0]),0);
            // Two far-apart authored dry court locations. The actual native
            // boss must chase across terrain, not merely turn or teleport.
            let targets=[world([-22.0,-30.0]),world([12.0,-34.0])];
            let mut order=[0usize,1];
            let initial=room.place(front);
            let dist=|p:[f32;2],q:[f32;2]|(p[X]-q[X]).hypot(p[Y]-q[Y]);
            if dist(initial,targets[0])<dist(initial,targets[1]){order.swap(0,1);}
            for (leg,side) in order.into_iter().enumerate() {
                let target=targets[side];
                for (slot,&hero) in heroes.iter().enumerate(){
                    let offset=world([slot as f32*1.8,0.0]);
                    hold(&mut room,hero,[target[X]+offset[X],target[Y]+offset[Y]]);
                }
                room.mem.set(front.ai_timer(),1);
                room.mem.set(front.second_event_timer(),0);
                let start=room.place(front);
                // The second relocation must genuinely be outside bite range.
                // Finishing the first leg at an arbitrary 6ft made the four-
                // player second target less than 13ft away (already in combat).
                assert!(dist(start,target)>18.0,"pursuit leg {leg} starts at true distance {:?}",dist(start,target));
                let mut moved=0.0f32;
                let mut nearest=dist(start,target);
                let mut acquired=false;
                for tick in 0..540 {
                    for (slot, &hero) in heroes.iter().enumerate() {
                        assert!(room.is_alive(hero) && room.mem[hero.hits()] > 0, "local hero {slot} lost");
                        assert_eq!(room.mem.u16(LOCAL_PLAYER_CHARACTER + slot as u32 * 2),hero.number());
                        room.mem.set(hero.invincible_timer(),600);
                    }
                    let before=room.place(front);
                    room.run(1);
                    assert_eq!(room.map.map_current_room,number);
                    assert!(room.is_alive(front));
                    acquired |= heroes.iter().any(|h|room.mem.get(front.target())==h.number());
                    if tick%90==0 {
                        let hp: Vec<_> = heroes.iter().map(|h|(room.mem[h.hits()],room.mem[h.hits_max()])).collect();
                        println!("mixed sewer count={count} tick={tick} target={} pos={:?} goto={:?} heading={:?} action={} mode={} clock={} ai={} charge={} acquired={acquired} hp={hp:?}",
                            room.mem.get(front.target()),room.place(front),room.mem.get(front.goto()),room.mem.get(front.front()),
                            room.mem[front.action()],room.mem[front.ai_mode()],room.mem.get(front.second_event_timer()),
                            room.mem.get(front.ai_timer()),room.mem[front.charge()]);
                    }
                    assert_pair(&room,front,hind);
                    let p=room.place(front);
                    let z=room.mem.get(front.z());
                    let floor=room.room_heightmap_height(room.common.roombuffer,p[X],p[Y]);
                    assert!(floor>room.room.room_water_level+0.3 && floor<4.0,"never enters water/void: {p:?} floor={floor}");
                    assert!((z-floor).abs()<3.0);
                    assert!(dist(p,before)<1.5,"no teleport during pursuit");
                    moved=moved.max(dist(start,p));
                    nearest=nearest.min(dist(p,target));
                    if acquired && moved>6.0 && nearest<dist(start,target)-3.0 && (leg!=0 || dist(p,target)<14.0){break;}
                }
                assert!(acquired && moved>6.0 && nearest<dist(start,target)-3.0 && (leg!=0 || dist(room.place(front),target)<14.0),
                    "native mixed sewer pursuit count={count}, leg={leg}, target={target:?}, start={start:?}, end={:?}, moved={moved}, nearest={nearest}, acquired={acquired}",room.place(front));
            }
            let victory = room.file("VICTORY", SDF_FILE_IS_MUS as u8);
            crate::sound::trace_test_music(true);
            // Kill the boss first: the remaining original horde still locks
            // treasure and the completion bit prevents a second boss.
            room.mem.set(front.invincible_timer(),0);
            room.damage_character(front.number(),0,32000,0,TEAM_GOOD);
            room.run(125);
            assert!(!room.is_alive(front)&&!room.is_alive(hind));
            assert_eq!(room.call("GURBOSS.BOSSDEFEATED",&[number as i32]),1);
            assert_eq!(room.call("GURBOSS.GUARDED",&[number as i32]),1);
            assert!(!crate::sound::trace_test_music(true).iter().any(|e| e.0 == victory));
            assert_eq!(room.call("GURBOSS.SPAWNBOSS",&[]),0);
            room.mem.set(heroes[0].ai_timer(),0);
            assert_eq!(room.call_for(special,"CCHEST.UNLOCKEFFECT",&[special.ptr() as i32,heroes[0].ptr() as i32,0]),0);
            for lizard in lizards {
                assert!(room.is_alive(lizard));
                room.mem.set(lizard.invincible_timer(),0);
                room.damage_character(lizard.number(),0,32000,0,TEAM_GOOD);
            }
            room.run(180);
            assert_eq!(room.call("GURBOSS.HORDECLEAR",&[]),1);
            assert_eq!(room.call("GURBOSS.GUARDED",&[number as i32]),0);
            assert_eq!(crate::sound::trace_test_music(true).iter().filter(|e| e.0 == victory).count(),1);
            room.mem.set(heroes[0].ai_timer(),0);
            assert_eq!(room.call_for(special,"CCHEST.UNLOCKEFFECT",&[special.ptr() as i32,heroes[0].ptr() as i32,0]),1,
                "original reward opens only once after both parts of encounter");
            assert_eq!(room.mem[special.room_object()],255);
            room.call("CDOOR.CHANGEROOM",&[previous,0]);
            assert_eq!(room.map.map_current_room,previous as u16);
            room.call("CDOOR.CHANGEROOM",&[number as i32,0]);
            assert_eq!(room.map.map_current_room,number);
            assert_eq!(room.call("GURBOSS.SPAWNBOSS",&[]),0);
            assert!(actors(&room,"CGURMFR").is_empty()&&actors(&room,"CGURMHD").is_empty());
            assert!(actors(&room,"CCHEST").len()<chests,"claimed chest not repeated");
            assert_eq!(actors(&room,"CDOOR").len(),doors);
            room.run(30);
            assert!(!crate::sound::trace_test_music(false).iter().any(|e| e.0 == victory));
        }
    }
    // Drive the genuine native authored contact callbacks with the same frame
    // flags used by the animation. No test-side shake request. Replaying a
    // spent contact must not restart it; one party shares the same event.
    #[test]
    fn boss_heavy_impact_camera_shake_matches_strong_native_cannon_once() {
        for count in [1,2,4] {
            let mut room=TestRoom::new();
            let heroes=party(&mut room,count);
            for &h in &heroes { place(&mut room,h,[20.,20.]); }
            for (script,callback,args,action,attack,state,heavy) in [
                ("CKRATK","CELLBOSS.FRAME",vec![1],ACTION_THRUST_LEFT,3,1,true),
                ("CKRATK","CELLBOSS.FRAME",vec![1],ACTION_BASH_LEFT,1,1,false),
                ("CKGRAVE","CELLBOSS.FRAME",vec![2],ACTION_BASH_LEFT,1,1,true),
                ("CKGRAVE","CELLBOSS.FRAME",vec![2],ACTION_SLASH_RIGHT,2,1,false),
                ("CGURMFR","CGURMFR.FRAMEEVENT",vec![],ACTION_SLASH_RIGHT,3,1,true),
                ("CGURMFR","CGURMFR.FRAMEEVENT",vec![],ACTION_BASH_LEFT,1,1,false),
                ("CJROOTBS","CJROOTBS.FRAMEEVENT",vec![],ACTION_BASH_LEFT,1,2,true),
                ("CJROOTBS","CJROOTBS.FRAMEEVENT",vec![],ACTION_SLASH_RIGHT,3,2,true),
                ("CJROOTBS","CJROOTBS.FRAMEEVENT",vec![],ACTION_BASH_RIGHT as u8,2,2,false),
                ("CDWBRUTE","DWBRFITE.FRAMEEVENT",vec![],ACTION_BASH_RIGHT as u8,1,0,true),
                ("CDWBRUTE","DWBRFITE.FRAMEEVENT",vec![],ACTION_SLASH_RIGHT,2,0,false),
                ("CWTSENT","CWTSENT.FRAMEEVENT",vec![],ACTION_BASH_RIGHT as u8,1,1,true),
                ("CWTSENT","CWTSENT.FRAMEEVENT",vec![],ACTION_SPECIAL_2 as u8,3,1,true),
                ("CWTSENT","CWTSENT.FRAMEEVENT",vec![],ACTION_SLASH_RIGHT,2,1,false),
                ("CWTMAGUS","CWTMAGUS.FRAMEEVENT",vec![],ACTION_SPECIAL_1 as u8,2,1,true),
            ] {
                let b=room.spawn(script,[0.,0.],TEAM_MONSTER,0);
                room.mem[b.hits()]=room.mem[b.hits_max()].max(1);
                room.mem[b.ai_state()]=state;
                room.mem[b.ai_mode()]=attack;
                room.mem[b.action()]=action;
                room.mem[b.default_action()]=ACTION_STAND;
                room.mem[b.charge()]=1;
                room.mem.set(b.petrify_timer(),0);
                room.mem.set(b.invincible_timer(),0);
                room.mem[b.event()]=1;
                room.display.screen_shake_timer=0;
                room.display.screen_shake_amount=0.;
                room.call_for(b,callback,&args);
                assert_eq!(room.display.screen_shake_timer,0,"{script} windup");
                room.mem[b.event()]=8;
                room.call_for(b,callback,&args);
                assert_eq!(room.mem[b.charge()],2,"{script} action spent");
                assert_eq!(room.display.screen_shake_timer,if heavy {16}else{0},"{script} attack {attack}");
                if heavy { assert!((room.display.screen_shake_amount-0.005).abs()<0.00001); }
                room.display.screen_shake_timer=0;
                room.call_for(b,callback,&args);
                assert_eq!(room.display.screen_shake_timer,0,"{script} spent contact");
                for part in actors(&room,"CGURMHD") {room.obj_destroy(part.ptr());}
                room.obj_destroy(b.ptr());
            }
            let jag=room.spawn("CSOVJAG",[0.,0.],TEAM_MONSTER,0);
            room.mem[jag.ai_state()]=2;
            room.mem[jag.action()]=ACTION_BASH_LEFT;
            room.mem[jag.default_action()]=ACTION_STAND;
            room.mem[jag.charge()]=1;
            room.display.screen_shake_timer=0;
            room.call_for(jag,"CSOVJAG.LAND",&[]);
            assert_eq!(room.mem[jag.charge()],2);
            assert_eq!(room.display.screen_shake_timer,16);
            room.display.screen_shake_timer=0;
            room.call_for(jag,"CSOVJAG.LAND",&[]);
            assert_eq!(room.display.screen_shake_timer,0);
            room.obj_destroy(jag.ptr());
            for (script,kind,mode,contact,heavy) in [
                ("CDTOMB",1,2,42,true),("CDTOMB",1,3,42,true),("CDTOMB",1,4,42,false),
                ("CDWEAVE",0,4,36,true),("CDWEAVE",0,5,36,true),("CDWEAVE",0,2,36,false),
            ] {
                let b=room.spawn(script,[0.,0.],TEAM_MONSTER,0);
                room.mem[b.ai_state()]=mode;
                room.mem[b.charge()]=1;
                room.mem.set(b.reload_right_timer(),60);
                room.mem.set(b.third_event_timer(),contact+1);
                room.display.screen_shake_timer=0;
                room.call_for(b,"CDSBOSS.REFRESH",&[kind]);
                assert_eq!(room.display.screen_shake_timer,0);
                room.mem.set(b.third_event_timer(),contact);
                room.call_for(b,"CDSBOSS.REFRESH",&[kind]);
                assert_eq!(room.mem[b.charge()],2);
                assert_eq!(room.display.screen_shake_timer,if heavy {16}else{0});
                room.display.screen_shake_timer=0;
                room.call_for(b,"CDSBOSS.REFRESH",&[kind]);
                assert_eq!(room.display.screen_shake_timer,0);
                room.obj_destroy(b.ptr());
            }
        }
    }

}