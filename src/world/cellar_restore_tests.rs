// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.
//! Approved Cellar art and native encounter regression, without game windows.
use crate::world::test_room::TestRoom;
use crate::prelude::*;

const BOSSES: [(&str, &str, &str, u32, u32); 2] =
    [("CKRATK", "K3KING", "CELLRBS0", 40, 10), ("CKGRAVE", "K3GRAV", "CELLRBS1", 46, 11)];
fn party(r: &mut TestRoom, n: u32) -> Vec<Character> {
    let heroes: Vec<_> = (0..n).map(|i| r.spawn_player([22. + i as f32 * 2., 18.], 0)).collect();
    for (i, h) in heroes.iter().enumerate() {
        r.mem.set_u16(LOCAL_PLAYER_CHARACTER + i as u32 * 2, h.number());
        r.input.player_device_type[i] = PLAYER_DEVICE_KEYBOARD;
        r.mem[h.hits_max()] = 200;
        r.mem[h.hits()] = 200;
    }
    heroes
}
fn place(r: &mut TestRoom, h: Character, x: f32, y: f32) {
    let z = r.room_heightmap_height(r.common.roombuffer, x, y);
    r.mem.set_floats(h.ptr(), &[x, y, z, x, y]);
    r.mem.set(h.floor_z(), z);
    r.mem.set_floats(h.velocity_x().ptr(), &[0.; 3]);
    r.mem.set(h.invincible_timer(), 0);
}
fn ready(r: &mut TestRoom, b: Character) {
    for _ in 0..75 {
        if r.mem[b.ai_state()] == 1 {
            break;
        }
        r.run(1);
    }
    assert_eq!(r.mem[b.ai_state()], 1, "entry finished f{} action{}", r.mem.get(b.frame()), r.mem[b.action()]);
    r.mem.set(b.ai_timer(), 65535);
    r.run(5);
    r.mem.set(b.second_event_timer(), 0);
    r.mem.set(b.spin(), 16384);
    r.character_bone_frame_all();
}
fn model(r: &TestRoom, h: Character, slot: u32) -> Ptr {
    r.model_slot_get_ptr(h.model(slot).ptr())
}
#[test]
fn ratking_native_body_contact_uses_real_hull_and_one_classic_cooldown() {
    for count in [1u32,2,4] {
        let mut r=TestRoom::new();
        let heroes=party(&mut r,count);
        for (i,&h) in heroes.iter().enumerate(){
            r.input.player_device_type[i]=if i==0{PLAYER_DEVICE_KEYBOARD}else{PLAYER_DEVICE_JOYSTICK_1+i as u8-1};
            for kind in 0..7 {r.mem[h.defense(kind)]=0;}
        }
        let boss=r.spawn("CKRATK",[0.,0.],TEAM_MONSTER,0);
        let original_hp=r.mem[boss.hits_max()];
        let hp:Vec<_>=heroes.iter().map(|h|r.mem[h.hits()]).collect();
        let far=|r:&mut TestRoom|{
            for (i,&h) in heroes.iter().enumerate(){place(r,h,12.+i as f32*4.,12.);}
        };
        let contact=|r:&mut TestRoom,h:Character|{
            far(r);
            place(r,boss,0.,0.);
            let radius=r.mem.get(boss.box_size())+r.mem.get(h.box_size());
            place(r,h,radius*0.65,0.);
            r.mem.set(h.no_collision_timer(),0);
            r.mem.set(h.damage_timer(),0);
            r.mem[h.action()]=ACTION_STAND;
            r.mem[h.default_action()]=ACTION_STAND;
            r.character_collide_all();
        };
        // Actual entry state and real overlap, no scripted contact.
        contact(&mut r,heroes[0]);
        assert_eq!(r.mem[heroes[0].hits()],hp[0]);
        assert_eq!(r.damage.hostile_contact_last[boss.number() as usize],None);
        far(&mut r);
        ready(&mut r,boss);
        assert_eq!(r.mem.get(boss.box_size()),1.65);
        assert_eq!(r.mem[boss.height()],5);
        assert_eq!(r.mem[boss.hits_max()],original_hp);
        r.character_collide_all();
        assert!(heroes.iter().enumerate().all(|(i,h)|r.mem[h.hits()]==hp[i]));
        // Native jump-over height exclusion, even with horizontal overlap.
        place(&mut r,heroes[0],0.,0.);
        let jump_z=r.mem.get(boss.z())+6.0;
        r.mem.set(heroes[0].z(),jump_z);
        r.character_collide_all();
        assert_eq!(r.mem[heroes[0].hits()],hp[0]);
        // One ready, living hostile touches one actual player. No hull or
        // damage changes, only the inherited boss contact convention.
        contact(&mut r,heroes[0]);
        assert_eq!(r.mem[heroes[0].hits()],hp[0]-2);
        assert_eq!(r.damage.global_attacker,boss.number());
        assert_eq!(r.mem[heroes[0].hits_tapped()],0);
        let start=r.engine.main_game_frame;
        assert_eq!(r.damage.hostile_contact_last[boss.number() as usize],Some(start));
        for &h in &heroes {contact(&mut r,h);}
        assert!(heroes.iter().enumerate().all(|(i,h)|r.mem[h.hits()]==hp[i]-if i==0{2}else{0}));
        // Different player slots do not bypass this attacker cooldown.
        r.engine.main_game_frame=start.wrapping_add(59);
        contact(&mut r,heroes[count as usize-1]);
        assert!(heroes.iter().enumerate().all(|(i,h)|r.mem[h.hits()]==hp[i]-if i==0{2}else{0}));
        r.engine.main_game_frame=start.wrapping_add(60);
        contact(&mut r,heroes[count as usize-1]);
        for (i,h) in heroes.iter().enumerate(){
            assert_eq!(r.mem[h.hits()],hp[i]-if i==0{2}else{0}-if i==count as usize-1{2}else{0});
        }
        // The same overlap cannot stack an authored attack, hit allies or
        // hurt after death. All original attack / fall scripts remain native.
        let remaining:Vec<_>=heroes.iter().map(|h|r.mem[h.hits()]).collect();
        r.engine.main_game_frame=start.wrapping_add(120);
        r.mem[boss.action()]=ACTION_BASH_LEFT;
        contact(&mut r,heroes[0]);
        r.mem[boss.action()]=ACTION_STAND;
        r.mem[boss.team()]=TEAM_GOOD;
        contact(&mut r,heroes[0]);
        r.mem[boss.team()]=TEAM_MONSTER;
        r.mem.set(boss.invincible_timer(),0);
        r.damage_character(boss.number(),0,1000,0,TEAM_GOOD);
        assert_eq!(r.mem[boss.hits()],0);
        contact(&mut r,heroes[0]);
        assert!(heroes.iter().enumerate().all(|(i,h)|r.mem[h.hits()]==remaining[i]));
    }
}

#[test]
fn cellar_boss_entry_and_scaled_hp() {
    for count in [1, 2, 3, 4] {
        for (script, name, _, hp, _extra) in BOSSES {
            let mut r = TestRoom::new();
            let heroes = party(&mut r, count);
            let b = r.spawn(script, [0., 0.], TEAM_MONSTER, 0);
            assert_eq!(r.mem[b.hits_max()] as u32, (hp*(100+50*(count-1))+50)/100);
            assert_eq!(model(&r, b, 0), r.file(name, SDF_FILE_IS_RDY));
            assert_eq!(r.mem.get(b.experience_given()), 0);
            assert_eq!(r.mem[b.keys()], 0);
            ready(&mut r, b);
            assert!(heroes.iter().all(|h| r.mem[h.hits()] == 200));
        }
    }
}
#[test]
fn cellar_boss_contact_on_artist_frames() {
    for (kind, (script, _, _, _, _)) in BOSSES.into_iter().enumerate() {
        let mut r = TestRoom::new();
        let heroes = party(&mut r, 2);
        let b = r.spawn(script, [0., 0.], TEAM_MONSTER, 0);
        ready(&mut r, b);
        let hits = if kind == 0 { [302, 353, 405] } else { [303, 347, 404] };
        let points =
            if kind == 0 { [[0.1, 3.63], [0., 3.5], [-1.2, 2.6]] } else { [[-2.1, 3.48], [0., 4.], [-1.68, 2.0]] };
        for attack in 1..=3 {
            place(&mut r, b, 0., 0.);
            r.mem.set(b.spin(), 16384);
            r.character_bone_frame_all();
            place(&mut r, heroes[0], points[attack - 1][0], points[attack - 1][1]);
            place(&mut r, heroes[1], -10., 10.);
            r.mem[heroes[0].hits()] = 200;
            r.mem[heroes[1].hits()] = 200;
            r.mem.set(b.second_event_timer(), 0);
            assert_eq!(r.call_for(b, &format!("{script}.START"), &[attack as i32]), 1);
            let mut damaged = vec![];
            for _ in 0..100 {
                let f = r.mem.get(b.frame());
                let hp = r.mem[heroes[0].hits()];
                r.run(1);
                if r.mem[heroes[0].hits()] < hp {
                    damaged.push(f);
                }
            }
            eprintln!("{script} attack{attack}: {damaged:?}");
            assert_eq!(damaged, vec![hits[attack - 1]]);
            assert_eq!(r.mem[heroes[1].hits()], 200);
        }
    }
}
#[test]
fn cellar_boss_ai_and_stagger_cancel() {
    for (script, _, _, _, _) in BOSSES {
        let mut r = TestRoom::new();
        let h = party(&mut r, 1)[0];
        let b = r.spawn(script, [0., 0.], TEAM_MONSTER, 0);
        ready(&mut r, b);
        place(&mut r, h, 0., 4.);
        r.mem.set(b.ai_timer(), 1);
        r.run(20);
        assert!(
            matches!(r.mem[b.action()], ACTION_BASH_LEFT | ACTION_SLASH_RIGHT | ACTION_THRUST_LEFT),
            "{script} AI action {}",
            r.mem[b.action()]
        );
        r.mem.set(b.ai_timer(), 65535);
        r.mem.set(b.invincible_timer(), 0);
        r.damage_character(b.number(), 0, 1, 0, TEAM_GOOD);
        r.run(100);
        assert_eq!(r.mem[h.hits()], 200, "stagger canceled the attack");
    }
}
fn enter(r: &mut TestRoom, room_name: &str) -> (i32, i32) {
    r.call("MAPGEN.SETUP", &[]);
    let f = r.file(room_name, SDF_FILE_IS_SRF);
    let room = (0..r.map.num_map_room as i32).find(|&i| r.map_get(i, MAP_ROOM_SRF) == Some(f as i32)).unwrap();
    let map = MAP_ROOM_DATA + room as u32 * 40;
    let from = (0..5).map(|i| r.mem.u16(map + 14 + i * 2) as i32).find(|&i| i < r.map.num_map_room as i32).unwrap();
    r.call("MAPGEN.SETCURRENTROOM", &[from]);
    r.call("CDOOR.CHANGEROOM", &[room, 0]);
    assert_eq!(r.map_get(0, MAP_ROOM_CURRENT), Some(room));
    (room, from)
}
fn actors(r: &TestRoom, script: &str) -> Vec<Character> {
    let file = r.file(script, SDF_FILE_IS_RUN);
    (0..MAX_CHARACTER as u32)
        .filter(|&i| {
            r.object.main_character_on[i as usize] != 0 && r.object.main_character_script_start[i as usize] == file
        })
        .map(Character::nth)
        .collect()
}
fn horde_slots(r: &TestRoom,script: &str) -> Vec<Character> {
    let name=if script=="CKRATK" {"CRAT"} else {"CZOMBI"};
    actors(r,name).into_iter().filter(|a|matches!(r.mem[a.team()],TEAM_MONSTER|TEAM_EVIL)).collect()
}
fn horde_actors(r: &TestRoom,script: &str) -> Vec<Character> {
    horde_slots(r,script).into_iter().filter(|a|r.mem[a.hits()]>0).collect()
}
fn combat_traps(r:&TestRoom)->Vec<Particle> {
    r.particles("PTRAP").into_iter().filter(|p|r.mem[p.team()]!=TEAM_GOOD && !matches!(r.mem[p.misc(7)],1|2|6)).collect()
}
fn stationary(r:&mut TestRoom,hero:Character,p:[f32;2]) {
    place(r,hero,p[0],p[1]);
    r.mem[hero.action()]=ACTION_STAND;
    r.mem[hero.default_action()]=ACTION_STAND;
    r.mem.set(hero.ai_timer(),60000);
    r.mem.set(hero.invincible_timer(),600);
}
// Trigger original authored traps from safe floor points. Don't kill the
// roster just to summon its boss: both must be live together.
fn activate_horde(r: &mut TestRoom,h: Character,boss:&str) {
    let encounter=r.map.map_current_room;
    let doors=actors(r,"CDOOR");
    let mut occupied=Vec::<[f32;2]>::new();
    for slot in 0..4 {
        let index=r.mem.u16(LOCAL_PLAYER_CHARACTER+slot*2);
        if index>=MAX_CHARACTER {continue;}
        let hero=Character::nth(index as u32);
        if !r.is_alive(hero) {continue;}
        let p=(-7..=7).flat_map(|i|(-7..=7).map(move|j|[i as f32*3.,j as f32*3.]))
            .find(|&[x,y]| {
                let z=r.room_heightmap_height(r.common.roombuffer,x,y);
                z.abs()<79. && doors.iter().all(|&d| {
                    let [dx,dy]=r.place(d);(x-dx).hypot(y-dy)>9.
                }) && occupied.iter().all(|&[px,py]|(x-px).hypot(y-py)>3.5)
                && [[1.,0.],[-1.,0.],[0.,1.],[0.,-1.]].iter().all(|&[ox,oy]|
                    (r.room_heightmap_height(r.common.roombuffer,x+ox,y+oy)-z).abs()<1.0)
            }).expect("native stationary floor away from the retreat");
        stationary(r,hero,p);
        occupied.push(p);
    }
    // Authored native groups: 10 rats; 9 zombies plus all four guaranteed
    // barrel-trap zombies. Wait for the actual release/controller lifetime.
    let expected=if boss=="CKRATK" {10} else {13};
    for _ in 0..18 {
        for p in r.particles("PTRAP") {
            if !r.particles("PTRAP").contains(&p) || matches!(r.mem[p.misc(7)],1|2|6) {continue;}
            let xy=r.mem.floats::<3>(p.ptr());
            let at=[0.,2.,4.,6.,8.].into_iter().flat_map(|radius|(0..16).map(move|k|{
                let a=k as f32*std::f32::consts::TAU/16.;
                [xy[0]+radius*a.cos(),xy[1]+radius*a.sin()]
            })).find(|&[x,y]| {
                let z=r.room_heightmap_height(r.common.roombuffer,x,y);
                z.abs()<79. && doors.iter().all(|&d| {
                    let [dx,dy]=r.place(d);(x-dx).hypot(y-dy)>8.
                })
            }).expect("native trap trigger away from doors");
            stationary(r,h,at);
            r.run(40);
            assert_eq!(r.map.map_current_room,encounter,"horde fixture must stay in room");
        }
        r.run(25);
        assert_eq!(r.map.map_current_room,encounter);
        r.encounter_sync();
        let live=horde_actors(r,boss);
        if let Some(wave)=r.encounter_wave_health() {
            let kings=actors(r,boss);
            if kings.len()==1 && live.len()==expected && combat_traps(r).is_empty() && wave.remaining==live.len() {
                assert_eq!(wave.count,live.len(),"original horde only, not the boss");
                assert_eq!(wave.hp,live.iter().map(|a|u32::from(r.mem[a.hits()])).sum::<u32>());
                let bars=r.encounter_boss_health();
                assert_eq!(bars.len(),1);
                assert_eq!(bars[0].0,if boss=="CKRATK" {15} else {16});
                assert_eq!(bars[0].1.count,1);
                assert_eq!(bars[0].1.max,u32::from(r.mem[kings[0].hits_max()]));
                return;
            }
        }
    }
    panic!("native concurrent encounter {boss} not active: boss {} horde {}/{} traps {:?}",actors(r,boss).len(),horde_actors(r,boss).len(),expected,combat_traps(r).iter().map(|p|(r.mem[p.misc(7)],r.mem[p.misc(5)],r.mem[p.misc(6)])).collect::<Vec<_>>());
}
fn kill_original_horde(r:&mut TestRoom,boss:&str) {
    let room=r.map.map_current_room;
    let expected=if boss=="CKRATK" {10} else {13};
    assert!(combat_traps(r).is_empty(),"all authentic trap releases finished before combat clear");
    assert_eq!(horde_slots(r,boss).len(),expected,"complete original roster before defeat");
    // Native CZOMBI secondary timer may regenerate one HP during the
    // first lethal knock-down, before STANDARD reports the actual fall.
    // Finish any recovering original zombie by genuine subsequent damage;
    // never delete, suppress timers, heal heroes or alter enemy state.
    for round in 0..30 {
        let live=horde_actors(r,boss);
        if horde_slots(r,boss).is_empty(){break;}
        for a in live {
            r.mem.set(a.invincible_timer(),0);
            r.damage_character(a.number(),0,1000,0,TEAM_GOOD);
        }
        // A real newly knocked-out original mob still owns its native slot.
        // A zero-HP frame is not permission to take a guarded reward.
        if !horde_slots(r,boss).is_empty() {
            assert_eq!(r.call("CELLBOSS.HORDECLEAR",&[]),0);
            if r.call("CELLBOSS.BOSSFALLEN",&[room as i32])==1 {
                assert_eq!(r.call("CELLBOSS.GUARDED",&[room as i32]),1);
            }
        }
        r.run(12);
        assert_eq!(r.map.map_current_room,room);
        assert!(combat_traps(r).is_empty(),"no further trap spawn after complete original roster");
        let remaining=horde_slots(r,boss).iter().map(|a|(a.number(),r.mem[a.hits()],r.mem[a.action()],r.mem[a.default_action()],r.mem.get(a.second_event_timer()))).collect::<Vec<_>>();
        if round==0 || round%5==4 {println!("{boss} original horde finishing tick {} remaining {remaining:?}",round*12+12);}
    }
    assert!(horde_slots(r,boss).is_empty(),"{boss}: all original horde actors must finish their native fall and disposal; remaining {:?}",horde_slots(r,boss).iter().map(|a|(a.number(),r.mem[a.hits()],r.mem[a.action()])).collect::<Vec<_>>());
    r.run(100);
    assert_eq!(r.map.map_current_room,room);
    assert!(horde_slots(r,boss).is_empty(),"no revived or respawned original actors");
    r.encounter_sync();
    assert_eq!(r.encounter_wave_health().unwrap().remaining,0);
}
#[test]
fn cellar_testgame_selects_the_two_original_horde_rooms() {
    let mut r = TestRoom::new();
    r.call("MAPGEN.SETUP", &[]);
    // Isolated Cellar uses 21-22. Integrating after Tower requires remapping to 33-34.
    for (scenario, name) in [(33, "CELLRBS0"), (34, "CELLRBS1")] {
        let room = r.call("WTEST.PICKROOM", &[scenario]);
        assert!((0..r.map.num_map_room as i32).contains(&room));
        assert_eq!(r.map_get(room, MAP_ROOM_SRF), Some(r.file(name, SDF_FILE_IS_SRF) as i32));
        assert_eq!(r.call("WTEST.ISFITTING", &[room, scenario]), 1);
    }
    for (scenario, name) in [(18, "DESBOSS0"), (19, "DESBOSS1")] {
        let room = r.call("WTEST.PICKROOM", &[scenario]);
        assert_eq!(r.map_get(room, MAP_ROOM_SRF), Some(r.file(name, SDF_FILE_IS_SRF) as i32));
    }
}

#[test]
fn cellar_real_horde_boss_reward_gates_reentry() {
    for count in [1,2,4] {
        for (script,_,room_name,hp,_extra) in BOSSES {
            let mut r=TestRoom::new();
            let heroes=party(&mut r,count);
            let h=heroes[0];
            let victory = r.file("VICTORY", SDF_FILE_IS_MUS as u8);
            crate::sound::trace_test_music(true);
            let (room,from)=enter(&mut r,room_name);
            assert_eq!(r.call("CELLBOSS.GUARDED",&[room]),1);
            let map=MAP_ROOM_DATA+room as u32*40;
            let exits:Vec<_>=(0..5).map(|i|r.mem.u16(map+14+i*2) as i32)
                .filter(|&i|i>room && i<r.map.num_map_room as i32).collect();
            for exit in exits {
                assert_eq!(r.call("CDOOR.CHANGEROOM",&[exit,0]),0,"forward gate stays closed");
                assert_eq!(r.map_get(0,MAP_ROOM_CURRENT),Some(room));
            }
            let reward=*actors(&r,"CCHEST").iter().find(|&&a|r.mem[a.equip_colors(0)]>>6==3).expect("original reward chest");
            r.mem[h.keys()]=10;
            r.mem.set(h.ai_timer(),0);
            assert_eq!(r.call_for(reward,"CCHEST.UNLOCKEFFECT",&[reward.ptr() as i32,h.ptr() as i32,0]),0);
            assert_eq!(r.mem[h.keys()],10);
            activate_horde(&mut r,h,script);
            let boss=actors(&r,script);
            assert_eq!(boss.len(),1,"actual boss together with original monsters");
            let b=boss[0];
            assert_eq!(r.mem[b.hits_max()] as u32,(hp*(100+50*(count-1))+50)/100);
            assert_eq!(r.mem.get(b.experience_given()),0);
            ready(&mut r,b);
            if count==2 {
                // Horde-first: the still-living boss continues to guard.
                kill_original_horde(&mut r,script);
                assert!(r.is_alive(b)&&r.mem[b.hits()]>0);
                assert_eq!(r.call("CELLBOSS.GUARDED",&[room]),1);
            }
            r.mem.set(b.invincible_timer(),0);
            r.damage_character(b.number(),0,1000,0,TEAM_GOOD);
            r.run(30);
            assert_eq!(r.call("CELLBOSS.GUARDED",&[room]),1,"reward stays locked through the authored collapse");
            assert!(!crate::sound::trace_test_music(true).iter().any(|e| e.0 == victory));
            r.run(60);
            assert!(actors(&r,script).is_empty());
            assert_eq!(r.call("CELLBOSS.BOSSFALLEN",&[room]),1);
            if count!=2 {
                // Boss-first: no second boss, no chest, no exit until the
                // original native horde is also defeated.
                assert!(!horde_actors(&r,script).is_empty());
                assert_eq!(r.call("CELLBOSS.GUARDED",&[room]),1);
                r.mem.set(h.ai_timer(),0);
                assert_eq!(r.call_for(reward,"CCHEST.UNLOCKEFFECT",&[reward.ptr() as i32,h.ptr() as i32,0]),0);
                assert_eq!(r.call("CELLBOSS.SPAWNBOSS",&[]),0);
                assert!(!crate::sound::trace_test_music(true).iter().any(|e| e.0 == victory));
                kill_original_horde(&mut r,script);
            }
            assert_eq!(r.call("CELLBOSS.GUARDED",&[room]),0);
            r.run(20);
            assert_eq!(crate::sound::trace_test_music(true).iter().filter(|e| e.0 == victory).count(),1);
            assert!(actors(&r,script).is_empty());
            assert_eq!(r.call("CELLBOSS.SPAWNBOSS",&[]),0);
            r.mem.set(h.ai_timer(),0);
            assert_eq!(r.call_for(reward,"CCHEST.UNLOCKEFFECT",&[reward.ptr() as i32,h.ptr() as i32,0]),1,"original reward unlocked");
            assert_ne!(r.mem[reward.equip_colors(0)]>>6,3);
            assert_eq!(r.call("CDOOR.CHANGEROOM",&[from,1]),1);
            assert_eq!(r.call("CDOOR.CHANGEROOM",&[room,0]),1);
            // PTRAP is authored every time a room is built. A completed
            // room still creates its empty trap controller until the real
            // initial Refresh detects that no source actors/barrels remain.
            // Verify that no original actor or boss can actually respawn
            // during this bounded native cleanup; the reward stays claimed.
            for tick in 0..120 {
                assert_eq!(r.map_get(0,MAP_ROOM_CURRENT),Some(room));
                assert!(actors(&r,script).is_empty(),"{script} respawned at tick {tick}");
                assert!(horde_slots(&r,script).is_empty(),"original horde respawned at tick {tick}: {:?}",horde_slots(&r,script).iter().map(|a|(a.number(),r.mem[a.hits()],r.mem[a.room_object()])).collect::<Vec<_>>());
                assert!(actors(&r,"CCHEST").iter().all(|&a|r.mem[a.equip_colors(0)]>>6!=3),"cannot farm native reward at tick {tick}");
                if r.call("CELLBOSS.GUARDED",&[room])==0 {break;}
                r.run(1);
            }
            assert_eq!(r.call("CELLBOSS.BOSSFALLEN",&[room]),1);
            assert!(combat_traps(&r).is_empty(),"completed-room empty trap did not retire");
            assert_eq!(r.call("CELLBOSS.GUARDED",&[room]),0);
            assert!(actors(&r,"CCHEST").iter().all(|&a|r.mem[a.equip_colors(0)]>>6!=3),"cannot farm native reward");
            r.run(20);
            assert!(!crate::sound::trace_test_music(false).iter().any(|e| e.0 == victory));
        }
    }
}


#[test]
fn gravekeeper_unfinished_original_barrel_zombie_survives_retreat_and_reward_once() {
    let mut r=TestRoom::new();
    let h=party(&mut r,1)[0];
    let (room,from)=enter(&mut r,"CELLRBS1");
    activate_horde(&mut r,h,"CKGRAVE");
    let barrel_ids=[4u8,13,14,15];
    let mut original_ids=horde_slots(&r,"CKGRAVE").iter().map(|a|r.mem[a.room_object()]).collect::<Vec<_>>();
    original_ids.sort_unstable();
    let expected=barrel_ids.into_iter().chain(16u8..=24).collect::<Vec<_>>();
    assert_eq!(original_ids,expected,"all 13 original identities, including four barrel successors");
    let keep=barrel_ids[0];
    let finish_others=|r:&mut TestRoom,keep:Option<u8>| {
        for _ in 0..35 {
            let enemies=horde_slots(r,"CKGRAVE").into_iter().filter(|a|Some(r.mem[a.room_object()])!=keep).collect::<Vec<_>>();
            if enemies.is_empty(){break;}
            r.mem.set(h.invincible_timer(),600);
            for a in enemies {
                if r.mem[a.hits()]>0 {
                    r.mem.set(a.invincible_timer(),0);
                    r.damage_character(a.number(),0,1000,0,TEAM_GOOD);
                }
            }
            r.run(12);
            assert_eq!(r.map_get(0,MAP_ROOM_CURRENT),Some(room));
        }
        assert!(horde_slots(r,"CKGRAVE").into_iter().all(|a|Some(r.mem[a.room_object()])==keep));
    };
    let b=actors(&r,"CKGRAVE")[0];
    ready(&mut r,b);
    r.mem.set(b.invincible_timer(),0);
    r.damage_character(b.number(),0,1000,0,TEAM_GOOD);
    r.run(90);
    assert!(actors(&r,"CKGRAVE").is_empty());
    assert_eq!(r.call("CELLBOSS.BOSSFALLEN",&[room]),1);
    finish_others(&mut r,Some(keep));
    let rest=horde_slots(&r,"CKGRAVE");
    assert_eq!(rest.len(),1);
    assert_eq!(r.mem[rest[0].room_object()],keep);
    assert!(r.mem[rest[0].hits()]>0,"the remaining barrel zombie must actually be alive");
    assert_eq!(r.call("CELLBOSS.GUARDED",&[room]),1);
    let reward=*actors(&r,"CCHEST").iter().find(|&&a|r.mem[a.equip_colors(0)]>>6==3).unwrap();
    r.mem[h.keys()]=10;
    r.mem.set(h.ai_timer(),0);
    assert_eq!(r.call_for(reward,"CCHEST.UNLOCKEFFECT",&[reward.ptr() as i32,h.ptr() as i32,0]),0);
    assert_eq!(r.call("CDOOR.CHANGEROOM",&[from,1]),1);
    assert_eq!(r.map_get(0,MAP_ROOM_CURRENT),Some(from));
    for id in expected {
        assert_eq!(r.map_get(room|(i32::from(id)<<16),MAP_ROOM_DEFEATED_CHARACTER),Some(i32::from(id!=keep)),"persisted source {id}");
    }
    assert_eq!(r.call("CDOOR.CHANGEROOM",&[room,0]),1);
    assert_eq!(r.map_get(0,MAP_ROOM_CURRENT),Some(room));
    assert!(actors(&r,"CKGRAVE").is_empty());
    assert!(horde_slots(&r,"CKGRAVE").is_empty());
    let source=actors(&r,"CBARREL").into_iter().filter(|a|r.mem[a.hits()]>5).map(|a|r.mem[a.room_object()]).collect::<Vec<_>>();
    assert_eq!(source,[keep],"only the live successor reconstructs from its original barrel");
    assert_eq!(r.call("CELLBOSS.GUARDED",&[room]),1);
    // Real proximity to the original barrel trap, never forcing its state.
    let trap=combat_traps(&r).into_iter().find(|p|r.mem[p.misc(7)]==5).expect("native barrel trap");
    let xy=r.mem.floats::<3>(trap.ptr());
    let doors=actors(&r,"CDOOR");
    let at=[0.,2.,4.,6.,8.].into_iter().flat_map(|radius|(0..16).map(move|k|{
        let a=k as f32*std::f32::consts::TAU/16.;
        [xy[0]+radius*a.cos(),xy[1]+radius*a.sin()]
    })).find(|&[x,y]|{
        r.room_heightmap_height(r.common.roombuffer,x,y).abs()<79. && doors.iter().all(|d| {
            let [dx,dy]=r.place(*d);(x-dx).hypot(y-dy)>8.
        })
    }).expect("safe native barrel trap trigger");
    stationary(&mut r,h,at);
    for _ in 0..240 {
        assert_eq!(r.map_get(0,MAP_ROOM_CURRENT),Some(room));
        assert!(actors(&r,"CKGRAVE").is_empty());
        let live=horde_slots(&r,"CKGRAVE");
        assert!(live.len()<=1 && live.iter().all(|a|r.mem[a.room_object()]==keep));
        if live.len()==1 && combat_traps(&r).is_empty(){break;}
        r.mem.set(h.invincible_timer(),600);
        r.run(1);
    }
    let live=horde_slots(&r,"CKGRAVE");
    assert_eq!(live.len(),1);
    assert_eq!(r.mem[live[0].room_object()],keep);
    assert!(r.mem[live[0].hits()]>0 && combat_traps(&r).is_empty());
    assert_eq!(r.call("CELLBOSS.GUARDED",&[room]),1);
    let reward=*actors(&r,"CCHEST").iter().find(|&&a|r.mem[a.equip_colors(0)]>>6==3).unwrap();
    r.mem[h.keys()]=10;
    r.mem.set(h.ai_timer(),0);
    assert_eq!(r.call_for(reward,"CCHEST.UNLOCKEFFECT",&[reward.ptr() as i32,h.ptr() as i32,0]),0);
    finish_others(&mut r,None);
    assert!(horde_slots(&r,"CKGRAVE").is_empty());
    assert_eq!(r.call("CELLBOSS.GUARDED",&[room]),0);
    assert_eq!(r.call_for(reward,"CCHEST.UNLOCKEFFECT",&[reward.ptr() as i32,h.ptr() as i32,0]),1);
    assert_ne!(r.mem[reward.equip_colors(0)]>>6,3);
    assert_eq!(r.call("CDOOR.CHANGEROOM",&[from,1]),1);
    assert_eq!(r.map_get(room|(i32::from(keep)<<16),MAP_ROOM_DEFEATED_CHARACTER),Some(1));
    assert_eq!(r.call("CDOOR.CHANGEROOM",&[room,0]),1);
    for _ in 0..120 {
        assert_eq!(r.map_get(0,MAP_ROOM_CURRENT),Some(room));
        assert!(actors(&r,"CKGRAVE").is_empty() && horde_slots(&r,"CKGRAVE").is_empty());
        assert!(actors(&r,"CBARREL").into_iter().all(|a|r.mem[a.hits()]<=5));
        assert!(actors(&r,"CCHEST").into_iter().all(|a|r.mem[a.equip_colors(0)]>>6!=3));
        if r.call("CELLBOSS.GUARDED",&[room])==0 {break;}
        r.run(1);
    }
    assert!(combat_traps(&r).is_empty());
    assert_eq!(r.call("CELLBOSS.GUARDED",&[room]),0);
}

#[test]
fn cellar_ratking_partial_retreat_persists_fall_but_guards_remaining_horde() {
    let mut r=TestRoom::new();
    let h=party(&mut r,1)[0];
    let (room,from)=enter(&mut r,"CELLRBS0");
    activate_horde(&mut r,h,"CKRATK");
    let boss=actors(&r,"CKRATK")[0];
    ready(&mut r,boss);
    r.mem.set(boss.invincible_timer(),0);
    r.damage_character(boss.number(),0,1000,0,TEAM_GOOD);
    r.run(90);
    assert!(actors(&r,"CKRATK").is_empty());
    assert_eq!(r.call("CELLBOSS.BOSSFALLEN",&[room]),1);
    assert_eq!(r.call("CELLBOSS.GUARDED",&[room]),1);
    assert_eq!(r.call("CDOOR.CHANGEROOM",&[from,1]),1);
    assert_eq!(r.call("CDOOR.CHANGEROOM",&[room,0]),1);
    assert_eq!(r.map_get(0,MAP_ROOM_CURRENT),Some(room));
    assert_eq!(r.call("CELLBOSS.BOSSFALLEN",&[room]),1);
    assert_eq!(r.call("CELLBOSS.GUARDED",&[room]),1);
    assert_eq!(r.call("CELLBOSS.SPAWNBOSS",&[]),0);
    assert!(actors(&r,"CKRATK").is_empty());
    assert!(!horde_actors(&r,"CKRATK").is_empty());
}

#[test]
fn cellar_boss_walk_speed_matches_original_rat_and_outpaces_ordinary_undead() {
    for (boss_name,mob_name,min_ratio,max_ratio) in [
        ("CKRATK","CRAT",0.95f32,1.35f32),
        ("CKGRAVE","CZOMBI",1.3f32,2.4f32),
    ] {
        let mut r=TestRoom::new();
        let hero=party(&mut r,1)[0];
        stationary(&mut r,hero,[22.,18.]);
        let boss=r.spawn(boss_name,[-6.,-10.],TEAM_MONSTER,0);
        ready(&mut r,boss);
        let mob=r.spawn(mob_name,[6.,-10.],TEAM_MONSTER,0);
        for (a,x) in [(boss,-6.),(mob,6.)] {
            place(&mut r,a,x,-10.);
            r.mem.set(a.ai_timer(),60000);
            r.mem.set(a.spin(),16384);
            r.mem[a.action()]=ACTION_WALK;
            r.mem[a.default_action()]=ACTION_WALK;
            let flags=r.mem.get(a.flags());
            r.mem.set(a.flags(),flags & !(CHAR_FINISH_ACTION|CHAR_NO_COLLISION));
            r.mem[a.alpha()]=255;
            let model=r.model_slot_get_ptr(a.base_model().ptr());
            let frame=r.mem.u16(model+6+2*u32::from(ACTION_WALK));
            r.mem.set(a.frame(),frame);
            r.mem.set(a.goto(),[x,22.]);
        }
        r.run(50);
        let boss_travel=r.place(boss)[Y]+10.;
        let mob_travel=r.place(mob)[Y]+10.;
        assert!(mob_travel>2.0,"baseline actually moved: {mob_name} {mob_travel}");
        let ratio=boss_travel/mob_travel;
        assert!((min_ratio..=max_ratio).contains(&ratio),"{boss_name} travel={boss_travel}, {mob_name}={mob_travel}, ratio={ratio}");
    }
}

const AUDIO: [(i32, i32, &str, u8, u32); 24] = [
    (1, 1, "CKRKEENT", 170, 22050),
    (1, 2, "CKRKST01", 105, 5513),
    (1, 3, "CKRKST02", 105, 5513),
    (1, 4, "CKRKBWND", 140, 8820),
    (1, 5, "CKRKBIT", 175, 6615),
    (1, 6, "CKRKTWND", 140, 8820),
    (1, 7, "CKRKTAIL", 185, 8820),
    (1, 8, "CKRKLEAP", 145, 8820),
    (1, 9, "CKRKLAND", 185, 8820),
    (1, 10, "CKRKHURT", 140, 6615),
    (1, 11, "CKRKSTUN", 140, 6615),
    (1, 12, "CKRKDEAD", 180, 26460),
    (2, 1, "CKGRENTR", 170, 26460),
    (2, 2, "CKGRST01", 105, 5513),
    (2, 3, "CKGRST02", 105, 5513),
    (2, 4, "CKGRDWND", 140, 8820),
    (2, 5, "CKGRSPAD", 185, 11025),
    (2, 6, "CKGRSWND", 140, 8820),
    (2, 7, "CKGRSWEP", 185, 8820),
    (2, 8, "CKGRSHWN", 140, 8820),
    (2, 9, "CKGRSHIT", 185, 8820),
    (2, 10, "CKGRHURT", 140, 6615),
    (2, 11, "CKGRSTUN", 140, 6615),
    (2, 12, "CKGRDEAD", 180, 26460),
];
fn cues(r: &TestRoom, kind: i32) -> Vec<(i32, Ptr)> {
    AUDIO.iter().filter(|c| c.0 == kind).map(|&(_, id, name, _, _)| (id, r.file(name, SDF_FILE_IS_RAW))).collect()
}
fn take_cues(r: &mut TestRoom, files: &[(i32, Ptr)]) -> Vec<i32> {
    let heard = r
        .sound
        .take_test_played()
        .iter()
        .filter_map(|p| files.iter().find(|(_, f)| f == p).map(|(id, _)| *id))
        .collect();
    r.sound.stop_sounds();
    heard
}
fn cue_timeline(r: &mut TestRoom, b: Character, files: &[(i32, Ptr)], ticks: u32) -> Vec<(u16, i32)> {
    let mut heard = vec![];
    for _ in 0..ticks {
        let f = r.mem.get(b.frame());
        r.run(1);
        heard.extend(take_cues(r, files).into_iter().map(|id| (f, id)));
    }
    heard
}
#[test]
fn cellar_audio_all_native_raw_and_gain() {
    let mut r = TestRoom::new();
    let b = r.spawn("CKRATK", [0., 0.], TEAM_MONSTER, 0);
    for (kind, id, name, volume, granule) in AUDIO {
        let file = r.file(name, SDF_FILE_IS_RAW);
        let samples = r.mem.u32(file);
        assert!(samples.abs_diff(granule) <= 512, "{name} granule {samples}/{granule}");
        let peak = r
            .mem
            .slice(file + 4, samples * 2)
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&x| i16::from_le_bytes(x).unsigned_abs())
            .max()
            .unwrap();
        assert!((100..23594).contains(&peak));
        r.sound.take_test_played();
        r.sound.stop_sounds();
        let _ = crate::sound::trace_test_effects(true);
        assert_eq!(r.call_for(b, "CELLSFX.PLAY", &[kind, id]), 1);
        let effects = crate::sound::trace_test_effects(false);
        assert_eq!(effects, [(b.ptr(), file, 256, ((u16::from(volume) * 255) >> 8) as u8)]);
        assert_eq!(r.sound.take_test_played(), [file]);
    }
}
#[test]
fn cellar_audio_timeline_native() {
    for (i, (script, _, _, _, _)) in BOSSES.into_iter().enumerate() {
        let mut r = TestRoom::new();
        let h = party(&mut r, 1)[0];
        // Keep the player out of the 30-foot AI acquisition radius during the entrance.
        // This tests the isolated entrance and then the separately initiated walk.
        place(&mut r, h, 45., 45.);
        let b = r.spawn(script, [0., 0.], TEAM_MONSTER, 0);
        let files = cues(&r, (i + 1) as i32);
        assert_eq!(take_cues(&mut r, &files), [1]);
        ready(&mut r, b);
        let ending = take_cues(&mut r, &files);
        eprintln!("{script} entry end cues {ending:?} frame{} action{}", r.mem.get(b.frame()), r.mem[b.action()]);
        assert!(ending.is_empty());
        r.mem.set(b.goto(), [0., 10.]);
        let heard = cue_timeline(&mut r, b, &files, 80);
        eprintln!("{script} footsteps {heard:?}");
        assert!(heard.iter().any(|&(_, cue)| cue == 2));
        assert!(heard.iter().any(|&(_, cue)| cue == 3));
        let expected = if i == 0 { [(290, 302), (338, 353), (389, 405)] } else { [(290, 303), (338, 347), (391, 404)] };
        for (j, (windup, impact)) in expected.into_iter().enumerate() {
            place(&mut r, b, 0., 0.);
            r.mem.set(b.spin(), 16384);
            r.character_bone_frame_all();
            place(&mut r, h, 0., 3.9);
            r.mem[h.hits()] = 200;
            r.mem.set(b.second_event_timer(), 0);
            let _ = take_cues(&mut r, &files);
            assert_eq!(r.call_for(b, &format!("{script}.START"), &[(j + 1) as i32]), 1);
            let heard = cue_timeline(&mut r, b, &files, 100);
            assert_eq!(heard, [(windup, (j * 2 + 4) as i32), (impact, (j * 2 + 5) as i32)], "{script} attack timing");
        }
        r.mem.set(b.invincible_timer(), 0);
        r.mem.set(b.damage_timer(), 0);
        r.damage_character(b.number(), 0, 1, 0, TEAM_GOOD);
        let heard = cue_timeline(&mut r, b, &files, 50);
        eprintln!("{script} hurt {heard:?}");
        assert_eq!(heard.iter().filter(|(_, id)| *id == 10).count(), 1);
        r.mem.set(b.second_event_timer(), 0);
        r.mem.set(b.invincible_timer(), 0);
        assert_eq!(r.call_for(b, &format!("{script}.START"), &[2]), 1);
        r.run(10);
        let _ = take_cues(&mut r, &files);
        r.damage_character(b.number(), 0, 1, 0, TEAM_GOOD);
        let heard = cue_timeline(&mut r, b, &files, 110);
        eprintln!("{script} stagger {heard:?}");
        assert_eq!(heard.iter().filter(|(_, id)| *id == 11).count(), 1);
        assert!(heard.iter().all(|(_, id)| *id != 7));
        r.mem.set(b.invincible_timer(), 0);
        r.damage_character(b.number(), 0, 1000, 0, TEAM_GOOD);
        let heard = cue_timeline(&mut r, b, &files, 70);
        assert_eq!(heard, [(477, 12)]);
        assert!(!r.is_alive(b));
    }
}


// The actual authored platform and basin have ordinary low steps, not
// pits; both bosses must walk through them without losing their hulls.
#[test]
fn cellar_boss_native_platform_and_basin_pursuit_both_directions() {
    for (name,script,outer,inner) in [
        ("CELLRBS0","CKRATK",[11.0,-2.0],[-3.0,-2.0]),
        ("CELLRBS1","CKGRAVE",[26.0,14.59],[10.0,14.59]),
    ] {
        for reverse in [false,true] {
            let mut r=TestRoom::new();
            let hero=party(&mut r,1)[0];
            let (number,_)=enter(&mut r,name);
            let angle=r.map_get(number,MAP_ROOM_ROTATION).unwrap() as f32 * (2.0*PI/65536.0);
            let (sin,cos)=angle.sin_cos();
            let rotate=|p:[f32;2]| [p[0]*cos-p[1]*sin,p[0]*sin+p[1]*cos];
            let (start,goal)=if reverse {(rotate(inner),rotate(outer))} else {(rotate(outer),rotate(inner))};
            let hf=|r:&TestRoom,p:[f32;2]|r.room_heightmap_height(r.common.roombuffer,p[0],p[1]);
            let from_z=hf(&r,start);let to_z=hf(&r,goal);
            assert!((from_z-to_z).abs()>1.0,"actual native distinct levels {name}: {from_z}->{to_z}");
            // Isolate traversal from trap releases, retaining all physical
            // neutral/chest/pillar objects and the native map geometry.
            for a in horde_slots(&r,script) {r.obj_destroy(a.ptr());}
            for p in combat_traps(&r){r.obj_destroy(p.ptr());}
            for b in actors(&r,script){r.obj_destroy(b.ptr());}
            stationary(&mut r,hero,goal);
            let boss=r.spawn(script,start,TEAM_MONSTER,0);
            ready(&mut r,boss);
            place(&mut r,boss,start[0],start[1]);
            stationary(&mut r,hero,goal);
            r.mem.set(boss.ai_timer(),1);
            r.mem.set(boss.second_event_timer(),220); // only isolate pathing from attack windup
            let hull=r.mem.get(boss.box_size());
            let initial=(start[0]-goal[0]).hypot(start[1]-goal[1]);
            let mut crossed=false;let mut closest=initial;
            for _ in 0..210 {
                r.run(1);
                let p=r.place(boss);
                let z=hf(&r,p);
                let d=(p[0]-goal[0]).hypot(p[1]-goal[1]);
                closest=closest.min(d);
                assert!(z>-8.0 && z<4.0,"no wall, pillar or pit traversal: {name} {p:?} z={z}");
                assert_eq!(r.mem.get(boss.box_size()),hull);
                if (z-to_z).abs()<0.25 && d<initial-3.0 { crossed=true;break; }
            }
            assert!(crossed,"{name} reverse={reverse}: native boss must cross real step; from_z={from_z}, to_z={to_z}, closest={closest}, final={:?}",r.place(boss));
            assert!(r.is_alive(boss));
        }
    }
}

#[test]
fn gravekeeper_original_undead_wave_has_one_rubble_cue_without_ambient_overlap() {
    let mut r=TestRoom::new();
    let h=party(&mut r,1)[0];
    let (room,_)=enter(&mut r,"CELLRBS1");
    let rubble=r.file("-STATU03",SDF_FILE_IS_RAW);
    let brains=r.file("ZOMBI0",SDF_FILE_IS_RAW);
    let voice=r.file("ZOMBI1",SDF_FILE_IS_RAW);
    let entrance=r.file("CKGRENTR",SDF_FILE_IS_RAW);
    let swipe=r.file("SWIPE",SDF_FILE_IS_RAW);
    let _=crate::sound::trace_test_effects(true);
    let doors=actors(&r,"CDOOR");
    let trap=combat_traps(&r).into_iter().find(|p|matches!(r.mem[p.misc(7)],0|7|8)).expect("authored undead wave trap");
    let xy=r.mem.floats::<3>(trap.ptr());
    let at=[0.,2.,4.,6.,8.].into_iter().flat_map(|radius|(0..16).map(move|k|{
        let a=k as f32*std::f32::consts::TAU/16.;
        [xy[0]+radius*a.cos(),xy[1]+radius*a.sin()]
    })).find(|&[x,y]|r.room_heightmap_height(r.common.roombuffer,x,y).abs()<79.
        && doors.iter().all(|&d|{let [dx,dy]=r.place(d);(x-dx).hypot(y-dy)>8.}))
        .expect("real safe trigger position");
    stationary(&mut r,h,at);
    let mut active=None;
    for _ in 0..240 {
        r.run(1);
        if r.particles("PTRAP").contains(&trap) && r.mem[trap.misc(5)]!=0 && r.mem[trap.misc(4)]==0 {
            if let Some(z)=horde_actors(&r,"CKGRAVE").into_iter().find(|&z|r.mem[z.equip_colors(0)]>>6<2
                && r.mem[z.equip_colors(0)]&8!=0 && r.mem[z.default_action()]!=ACTION_SPECIAL_0 as u8
                && r.mem[z.default_action()]!=ACTION_KNOCK_OUT) {active=Some(z);break;}
        }
    }
    let z=active.expect("real active zombie during native wave release");
    let mut events=crate::sound::trace_test_effects(false);
    assert_eq!(r.call("CELLSFX.WAVEVOICEALLOWED",&[z.ptr() as i32]),0);
    r.mem.set(z.ai_timer(),60000);
    r.mem[z.hits()]-=1;
    let injured=r.mem[z.hits()];
    r.mem.set(z.second_event_timer(),1);
    let _=crate::sound::trace_test_effects(true);
    r.run(1);
    let silent=crate::sound::trace_test_effects(false);
    assert_eq!(r.mem[z.hits()],injured+1,"native regeneration unchanged during silence");
    assert!((300..=1100).contains(&r.mem.get(z.second_event_timer())),"original randomized timer unchanged");
    assert!(!silent.iter().any(|e|e.0==z.ptr()&&(e.1==brains||e.1==voice)),"no ambient brains during release");
    events.extend(silent);
    r.mem[z.action()]=ACTION_BASH_LEFT;
    r.mem[z.event()]=8;
    let _=crate::sound::trace_test_effects(true);
    r.run_function(z,FAST_FUNCTION_FRAMEEVENT);
    let combat=crate::sound::trace_test_effects(false);
    assert_eq!(combat.iter().filter(|e|e.0==z.ptr()&&e.1==swipe).count(),1,"actual individually authored combat sound remains");
    r.mem[z.action()]=ACTION_STAND;
    r.mem[z.default_action()]=ACTION_STAND;
    events.extend(combat);
    let _=crate::sound::trace_test_effects(true);
    activate_horde(&mut r,h,"CKGRAVE");
    events.extend(crate::sound::trace_test_effects(false));
    assert_eq!(r.map.map_current_room,room as u16);
    assert_eq!(horde_actors(&r,"CKGRAVE").len(),13);
    assert_eq!(events.iter().filter(|e|e.1==rubble).count(),1,"one synchronized rubble cue for the original spawn controller");
    assert_eq!(events.iter().filter(|e|e.1==entrance).count(),1,"original boss entrance remains exactly once");
    assert_eq!(r.call("CELLSFX.WAVEVOICEALLOWED",&[z.ptr() as i32]),1);
    r.mem[z.default_action()]=ACTION_STAND;
    r.mem[z.event()]=EVENT_SECONDARY_TIMER;
    let _=crate::sound::trace_test_effects(true);
    r.run_function(z,FAST_FUNCTION_EVENT);
    let resumed=crate::sound::trace_test_effects(false);
    assert_eq!(resumed.iter().filter(|e|e.0==z.ptr()&&e.1==brains).count(),1,"individual ambient voice resumes when release ends");
    let mut ordinary=TestRoom::new();
    let z=ordinary.spawn("CZOMBI",[0.,0.],TEAM_MONSTER,0);
    assert_eq!(ordinary.call("CELLSFX.WAVEVOICEALLOWED",&[z.ptr() as i32]),1,"ordinary zombie outside this room remains unchanged");
}
