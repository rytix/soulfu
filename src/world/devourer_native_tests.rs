// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under GNU General Public License, version 3 or later. See main.rs.

//! Actual final encounter, native trap, phase damage, pair death, retreat and saves.
use super::test_room::TestRoom;
use crate::prelude::*;
use super::experience::{EXPERIENCE_GET_LEVEL_BASE, EXPERIENCE_GET_SCORE_XP};

// Native physical edge damage kind, matching legacy weapon dispatch.
const DAMAGE_EDGE: i32 = 0;

fn record(number:u16)->Ptr {MAP_ROOM_DATA+u32::from(number)*40}
fn actors(r:&TestRoom,name:&str)->Vec<Character>{
    let file=r.file(name,SDF_FILE_IS_RUN);
    (0..MAX_CHARACTER as u32).map(Character::nth).filter(|&c|r.is_alive(c)
        && r.object.main_character_script_start[c.number() as usize]==file).collect()
}
fn living(r:&TestRoom)->Vec<Character>{
    actors(r,"CDEVOUR").into_iter().filter(|&c|r.mem[c.hits()]>0).collect()
}
fn put(r:&mut TestRoom,c:Character,p:[f32;2]){
    let z=r.room_heightmap_height(r.common.roombuffer,p[X],p[Y]);
    r.mem.set_floats(c.ptr(),&[p[X],p[Y],z,p[X],p[Y]]);
    r.mem.set(c.floor_z(),z);
    r.mem.set(c.velocity(),[0.0;3]);
}
fn direction(r:&mut TestRoom,destination:u16){
    assert_eq!(r.call("CDOOR.CHANGEROOM",&[destination as i32,0]),1);
    assert_eq!(r.map.map_current_room,destination);
    r.run(20);
}
fn wait_active(r:&mut TestRoom,n:usize)->Vec<Character>{
    for _ in 0..360 {
        let v=living(r);
        if v.len()==n && v.iter().all(|&c|r.mem[c.ai_state()]==1){return v;}
        r.run(1);
    }
    panic!("expected {n} native active aspects, got {:?}",living(r).iter().map(|&c|(r.mem[c.equip_colors(0)]>>6,r.mem[c.ai_state()],r.mem[c.hits()],r.mem[c.chosen()])).collect::<Vec<_>>());
}
fn wake(r:&mut TestRoom,hero:Character,n:usize)->Vec<Character>{
    assert!(living(r).is_empty(),"actors must await actual trap");
    assert!(r.encounter_boss_health().is_empty());
    let trap=r.particles("PTRAP")[0];
    let old=r.place(hero);
    let point=[r.mem.get(trap.x()),r.mem.get(trap.y())];
    put(r,hero,point);
    r.run(12);
    put(r,hero,old);
    wait_active(r,n)
}
fn hit(r:&mut TestRoom,hero:Character,enemy:Character){
    r.damage_character_by(hero.number() as i32,enemy.number() as i32,(DAMAGE_EDGE<<16)|(255<<8));
}
fn phase(r:&TestRoom,c:Character)->u8{r.mem[c.equip_colors(0)]>>6}

#[test]
fn devourer_only_new_campaigns_opt_in_and_arena_geometry_is_exact() {
    let mut r=TestRoom::new();
    r.call("MAPGEN.SETUP",&[]);
    let old=r.file("BOSS000",SDF_FILE_IS_SRF);
    let new=r.file("ABYDEV0",SDF_FILE_IS_SRF);
    let last=r.map.num_map_room-3;
    assert_eq!(r.model_slot_get_ptr(record(last)),old,"legacy fallback");
    let group=r.sdf_read_unsigned_int(old+SRF_OBJECT_GROUP_OFFSET);
    assert_eq!(group,r.sdf_read_unsigned_int(new+SRF_OBJECT_GROUP_OFFSET));
    assert_eq!(r.mem.slice(old+32,group-32),r.mem.slice(new+32,group-32),"approved arena geometry unchanged");
    for id in 0..16u32 {
        let at=group+4+id*22;
        if !matches!(id,7|8){assert_eq!(r.mem.slice(old+at,22),r.mem.slice(new+at,22));}
        else{assert_eq!(r.mem.slice(new+at,12),b"CDEVOUR.RUN\0");}
    }
    r.map.devourer_test_enabled=true;
    for seed in 0..24 {
        r.engine.main_video_frame=1800+seed*79;
        r.call("MAPGEN.SETUP",&[]);
        let last=r.map.num_map_room-3;
        assert_eq!(r.model_slot_get_ptr(record(last)),new);
        assert_eq!(r.abyss_twin_mask(last),Some(0));
        assert_eq!(r.model_slot_get_ptr(record(last+1)),r.file("ABYSSH0",SDF_FILE_IS_SRF));
        assert_eq!(r.model_slot_get_ptr(record(last+2)),r.file("ABYSSF0",SDF_FILE_IS_SRF));
        for name in ["UPPERBS0","UPPERBS1","LOWERBS0","MINESBS0"] {
            let original=r.file(name,SDF_FILE_IS_SRF);
            assert!((0..last).any(|n|r.model_slot_get_ptr(record(n))==original),"{name} classic dragon room retained");
        }
    }
}

#[test]
fn devourer_real_native_split_and_two_defeat_masks_for_one_two_four_players(){
    for count in [1usize,2,4] {
        let mut r=TestRoom::new();
        r.map.devourer_test_enabled=true;
        r.call("MAPGEN.SETUP",&[]);
        let number=r.map.num_map_room-3;
        let shrine=number+1;
        let throne=number+2;
        assert_eq!(r.model_slot_get_ptr(record(number)),r.file("ABYDEV0",SDF_FILE_IS_SRF));
        let outside=(0..5u32).map(|d|r.mem.u16(record(number)+14+d*2)).find(|&n|n<number).unwrap();
        r.call("MAPGEN.SETCURRENTROOM",&[outside as i32]);
        let hero=r.spawn_player([0.0,0.0],0);
        let mut party=vec![hero];
        for slot in 1..count {
            r.object.global_spawn_class=(slot+1) as u8;
            let ch=r.spawn("CPLAYER",[slot as f32*4.0,0.0],TEAM_GOOD,0);
            r.mem.set_u16(LOCAL_PLAYER_CHARACTER+slot as u32*2,ch.number());
            r.input.player_device_type[slot]=PLAYER_DEVICE_KEYBOARD;
            r.object.main_character_reserve_on[ch.number() as usize]=1;
            party.push(ch);
        }
        for &c in &party{
            // TestRoom spawns the native CPLAYER directly, skipping the
            // campaign creation menu that starts hero progression. A level-0
            // fixture cannot learn XP. Use a legal pre-final-boss level with
            // its native level base and room for both real awards.
            assert!(r.is_local_player(c.number() as i32));
            r.mem[c.level()]=8;
            let base=r.give_experience(c.number() as i32,EXPERIENCE_GET_LEVEL_BASE,0,false);
            assert_eq!(base,5700);
            r.mem.set(c.experience(),base as u16);
            r.mem[c.hits_max()]=200;
            r.mem[c.hits()]=200;
            r.mem.set(c.invincible_timer(),65535);
        }
        let victory = r.file("VICTORY", SDF_FILE_IS_MUS as u8);
        crate::sound::trace_test_music(true);
        direction(&mut r,number);
        r.run(60);
        assert!(actors(&r,"CCHEST").is_empty() && actors(&r,"CABYPORT").is_empty());
        assert_eq!(r.call("CDOOR.CHANGEROOM",&[shrine as i32,0]),0,"no premature portal");
        let parent=wake(&mut r,hero,1)[0];
        assert_eq!(phase(&r,parent),0);
        assert_eq!(r.mem[parent.room_object()],7);
        assert_eq!(r.encounter_boss_health()[0].0,17);
        let initial=r.mem[parent.hits_max()];
        let threshold=initial.div_ceil(2);
        let xp=r.give_experience(hero.number() as i32,EXPERIENCE_GET_SCORE_XP,0,false);
        // Multiple real native hit dispatches, no synthetic phase flag.
        for &c in &party{hit(&mut r,c,parent);}
        assert_eq!(r.mem[parent.hits()],threshold);
        assert_eq!(r.abyss_twin_mask(number),Some(0));
        assert_eq!(r.give_experience(hero.number() as i32,EXPERIENCE_GET_SCORE_XP,0,false),xp);
        let split=wait_active(&mut r,2);
        assert!(split.contains(&parent),"unified logical actor must survive split");
        let green=split.iter().copied().find(|&c|phase(&r,c)==1).unwrap();
        let violet=split.iter().copied().find(|&c|phase(&r,c)==2).unwrap();
        assert_eq!(green,parent);
        assert_eq!((r.mem[green.room_object()],r.mem[violet.room_object()]),(7,8));
        assert_eq!(u16::from(r.mem[green.hits()])+u16::from(r.mem[violet.hits()]),u16::from(threshold));
        assert_eq!(r.mem.get(green.experience_given()),117);
        assert_eq!(r.mem.get(violet.experience_given()),117);
        let labels:Vec<_>=r.encounter_boss_health().iter().map(|(label,_)|*label).collect();
        assert_eq!(labels,[18,19]);
        assert!(actors(&r,"CCHEST").is_empty() && actors(&r,"CABYPORT").is_empty());
        // A retreat before either dies must not persist an invented defeat.
        if count==1 {
            direction(&mut r,outside);
            assert_eq!(r.abyss_twin_mask(number),Some(0));
            direction(&mut r,number);
            r.run(60);
            let whole=wake(&mut r,hero,1)[0];
            assert_eq!(phase(&r,whole),0);
            hit(&mut r,hero,whole);
            let _=wait_active(&mut r,2);
        }
        let current=living(&r);
        let first_phase=if count==2{2}else{1};
        let first=current.iter().copied().find(|&c|phase(&r,c)==first_phase).unwrap();
        hit(&mut r,hero,first);
        r.run(15);
        let mask=if first_phase==1{1}else{2};
        assert_eq!(r.abyss_twin_mask(number),Some(mask));
        assert!(actors(&r,"CCHEST").is_empty()&&actors(&r,"CABYPORT").is_empty());
        assert_eq!(r.call("CDOOR.CHANGEROOM",&[shrine as i32,0]),0);
        let xp_after_first=r.give_experience(hero.number() as i32,EXPERIENCE_GET_SCORE_XP,0,false);
        // STANDARD gives the killer ceil(117/2) plus the enemy-team share
        // floor(117/2), each rounded independently by the native hero INT.
        let int=i32::from(r.mem[hero.intelligence()].min(50));
        let learned=|amount:i32|(amount*(35+int)+25)/50;
        let expected_award=learned(59)+learned(58);
        assert_eq!(xp_after_first,xp+expected_award,"first actual death must grant its exact native reward once");
        // The native map remembers precisely the killed aspect and never
        // recreates Unified or either rewarded aspect after a retreat.
        direction(&mut r,outside);
        direction(&mut r,number);
        r.run(60);
        let survivor=wake(&mut r,hero,1)[0];
        assert_eq!(phase(&r,survivor),3-first_phase);
        assert_eq!(r.mem[survivor.room_object()],if first_phase==1{8}else{7});
        assert_eq!(r.abyss_twin_mask(number),Some(mask));
        assert_eq!(r.give_experience(hero.number() as i32,EXPERIENCE_GET_SCORE_XP,0,false),xp_after_first,"retreat/reentry cannot repeat rewards");
        assert!(!crate::sound::trace_test_music(true).iter().any(|e| e.0 == victory), "no split/partial victory music");
        // wake() deliberately returns the hero to the original entrance.
        // That ordinary retrograde CDOOR has collision radius 7 and opens
        // when the last aspect dies. A stationary fixture there can actually
        // activate that door, which is not a forced victory portal. Put all
        // local heroes on authentic interior floor, away from BOTH entrances,
        // before observing the unforced victory period.
        let turn=f32::from(r.mem.u16(record(number)+8))*std::f32::consts::TAU/65536.0;
        let (sin,cos)=turn.sin_cos();
        let rotate=|x:f32,y:f32|[x*cos-y*sin,x*sin+y*cos];
        let future_portal=rotate(68.3359375,-1.76953125);
        let doors:Vec<_>=actors(&r,"CDOOR").iter().map(|&ch|(r.place(ch),r.mem.get(ch.box_size()))).collect();
        assert!(!doors.is_empty(),"actual original rear door");
        let distance=|a:[f32;2],b:[f32;2]|(a[X]-b[X]).hypot(a[Y]-b[Y]);
        let mut parked=Vec::new();
        for &hero in &party {
            let radius=r.mem.get(hero.box_size()).max(1.0);
            let floor=|p:[f32;2]|r.room_heightmap_height(r.common.roombuffer,p[X],p[Y]);
            let point=(52..=66).step_by(2).flat_map(|x|(-16..=16).step_by(2).map(move |y|rotate(x as f32,y as f32)))
                .find(|&p|{
                    let z=floor(p);
                    (-2.0..=2.0).contains(&z)
                        && distance(p,future_portal)>8.0+radius
                        && doors.iter().all(|&(door,dr)|distance(p,door)>dr+radius+4.0)
                        && parked.iter().all(|&other|distance(p,other)>4.5)
                        && (0..8).all(|i|{
                            let a=i as f32*std::f32::consts::TAU/8.0;
                            (floor([p[X]+radius*a.cos(),p[Y]+radius*a.sin()])-z).abs()<0.8
                        })
                }).expect("real flat interior floor clear of both actual exits");
            put(&mut r,hero,point);
            parked.push(point);
        }
        hit(&mut r,hero,survivor);
        let xp_after_second=r.give_experience(hero.number() as i32,EXPERIENCE_GET_SCORE_XP,0,false);
        assert_eq!(xp_after_second,xp_after_first+expected_award,"second actual death must grant exactly one native reward");
        for tick in 0..200 {
            r.run(1);
            assert_eq!(r.map.map_current_room,number,"victory never forces portal: party {count}, tick {tick}, rear destination {outside}");
            if tick==79 {
                assert_eq!(r.give_experience(hero.number() as i32,EXPERIENCE_GET_SCORE_XP,0,false),xp_after_second,"death animation and reward spawning do not grant XP again");
                assert_eq!(r.abyss_twin_mask(number),Some(3));
            }
        }
        assert_eq!(crate::sound::trace_test_music(true).iter().filter(|e| e.0 == victory).count(), 1);
        assert_eq!(r.map.map_current_room,number,"victory never forces portal");
        assert!(living(&r).is_empty());
        let chests=actors(&r,"CCHEST");
        assert_eq!(chests.len(),8);
        let mut ids:Vec<_>=chests.iter().map(|&c|r.mem[c.room_object()]).collect();
        ids.sort_unstable();
        assert_eq!(ids,[3,4,5,6,9,10,11,12]);
        let portal=actors(&r,"CABYPORT");
        assert_eq!(portal.len(),1);
        let claimed=chests.into_iter().find(|&c|r.mem[c.room_object()]==3).unwrap();
        r.mem.set(hero.ai_timer(),0);
        assert_eq!(r.call_for(claimed,"CCHEST.UNLOCKEFFECT",&[claimed.ptr() as i32,hero.ptr() as i32,0]),1);
        // The native chest script independently rewards opening at level >=5.
        let xp_after_chest=r.give_experience(hero.number() as i32,EXPERIENCE_GET_SCORE_XP,0,false);
        assert_eq!(xp_after_chest,xp_after_second+learned(15),"only the native chest reward");
        assert_eq!(r.mem[record(shrine)+13]&MAP_ROOM_FLAG_VISITED,0);
        assert_eq!(r.mem[record(throne)+13]&MAP_ROOM_FLAG_VISITED,0);
        // Native MAPGEN.RewardExplorers rewards first visits separately.
        let shrine_exploration=learned(24+3*r.call("MAPGEN.GETPROGRESSIONLEVEL",&[shrine as i32]));
        let throne_exploration=learned(24+3*r.call("MAPGEN.GETPROGRESSIONLEVEL",&[throne as i32]));
        let point=r.place(portal[0]);
        put(&mut r,hero,point);
        r.run(12);
        assert_eq!(r.map.map_current_room,shrine);
        assert_eq!(r.give_experience(hero.number() as i32,EXPERIENCE_GET_SCORE_XP,0,false),xp_after_chest+shrine_exploration,"one native shrine discovery reward");
        assert_eq!(r.map_get(0,MAP_ROOM_LAST_TOWN),Some(shrine as i32));
        for &c in &party{assert!(r.is_alive(c)&&r.is_local_player(c.number() as i32));}
        direction(&mut r,throne);
        assert_eq!(r.give_experience(hero.number() as i32,EXPERIENCE_GET_SCORE_XP,0,false),xp_after_chest+shrine_exploration+throne_exploration,"one native throne discovery reward");
        assert_eq!(r.call("CDOOR.CHANGEROOM",&[shrine as i32,0]),0);
        assert_eq!(r.call("CDOOR.CHANGEROOM",&[shrine as i32,1]),1);
        direction(&mut r,number);
        assert_eq!(actors(&r,"CCHEST").len(),7);
        assert!(living(&r).is_empty());
        let xp_final=r.give_experience(hero.number() as i32,EXPERIENCE_GET_SCORE_XP,0,false);
        assert_eq!(xp_final,xp_after_chest+shrine_exploration+throne_exploration,"revisiting completed rooms cannot repeat either boss or discovery awards");
        r.run(40);
        assert_eq!(r.give_experience(hero.number() as i32,EXPERIENCE_GET_SCORE_XP,0,false),xp_final);
        assert!(!crate::sound::trace_test_music(false).iter().any(|e| e.0 == victory), "no revisit cue");
        let path=std::env::temp_dir().join(format!("soulfu-devourer-native-{}-{count}.dat",std::process::id()));
        let name=path.to_str().unwrap();
        let file=r.fopen(name,"wb");
        assert_ne!(file,NULL);
        r.save_campaign_data(file,0);
        r.files.close(file);
        let file=r.fopen(name,"rb");
        r.load_campaign_data(file,0);
        r.files.close(file);
        std::fs::remove_file(path).unwrap();
        assert_eq!(r.give_experience(hero.number() as i32,EXPERIENCE_GET_SCORE_XP,0,false),xp_final,"save/load preserves authentic accumulated XP");
        assert_eq!(r.model_slot_get_ptr(record(number)),r.file("ABYDEV0",SDF_FILE_IS_SRF));
        assert_eq!(r.abyss_twin_mask(number),Some(3));
        assert_eq!(actors(&r,"CCHEST").len(),7);
        assert!(living(&r).is_empty());
    }
}

#[test]
fn devourer_split_waits_atomically_for_native_character_capacity() {
    let mut r=TestRoom::new();
    r.map.devourer_test_enabled=true;
    r.call("MAPGEN.SETUP",&[]);
    let number=r.map.num_map_room-3;
    let outside=(0..5u32).map(|d|r.mem.u16(record(number)+14+d*2)).find(|&n|n<number).unwrap();
    r.call("MAPGEN.SETCURRENTROOM",&[outside as i32]);
    let hero=r.spawn_player([0.0,0.0],0);
    r.mem[hero.hits_max()]=200;
    r.mem[hero.hits()]=200;
    r.mem.set(hero.invincible_timer(),65535);
    direction(&mut r,number);
    r.run(60);
    let parent=wake(&mut r,hero,1)[0];
    let hp=r.mem[parent.hits_max()].div_ceil(2);
    // Test allocator exhaustion without creating fake hostile actors or
    // marking either boss defeated. Preserve every genuinely allocated slot.
    let free:Vec<_>=(0..MAX_CHARACTER as usize).filter(|&i|r.object.main_character_on[i]==0
        && r.object.main_character_reserve_on[i]==0).collect();
    assert!(free.len()>1);
    let count=r.object.main_unused_character_count;
    for &i in &free{r.object.main_character_reserve_on[i]=1;}
    r.object.main_unused_character_count=0;
    hit(&mut r,hero,parent);
    for _ in 0..180{
        if r.mem[parent.chosen()]==1{break;}
        r.run(1);
    }
    assert_eq!(r.mem[parent.chosen()],1,"actual split animation event");
    r.run(20);
    assert_eq!(phase(&r,parent),0);
    assert_eq!(r.mem[parent.hits()],hp);
    assert_eq!(r.abyss_twin_mask(number),Some(0));
    assert!(actors(&r,"CCHEST").is_empty()&&actors(&r,"CABYPORT").is_empty());
    for &i in &free{r.object.main_character_reserve_on[i]=0;}
    r.object.main_unused_character_count=count;
    let aspects=wait_active(&mut r,2);
    assert!(aspects.contains(&parent));
    assert_eq!(aspects.iter().map(|&c|u16::from(r.mem[c.hits()])).sum::<u16>(),u16::from(hp));
    assert_eq!(r.abyss_twin_mask(number),Some(0));
}
