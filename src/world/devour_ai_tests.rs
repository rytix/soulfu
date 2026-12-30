// Actual decoded Devourer banks, native animation contacts, and locomotion.
use super::test_room::TestRoom;
use crate::prelude::*;

const FORMS:[(&str,u8,u16,u16,u16,u8,f32);3]=[
    ("AVDWHOLE",0,454,359,395,8,1.95),
    ("AVDRED",64,429,338,374,7,1.75),
    ("AVDVEIL",128,442,351,387,6,1.25),
];

#[test]
fn devourer_real_banks_and_all_authored_contact_flags() {
    let mut room=TestRoom::new();
    let _hero=room.victim([0.,20.]);
    let expected:[&[(u16,u8,u8)];3]=[
        &[(109,6,1),(129,6,4),(146,10,8),(179,11,8),(208,12,1),(226,12,8),(263,13,8),(308,14,8),(373,31,1),(430,32,2),(441,33,1)],
        &[(99,6,1),(119,6,4),(136,10,8),(162,11,8),(191,12,1),(209,12,8),(236,13,8),(245,13,8),(287,14,8),(352,31,1),(387,32,1),(416,33,1)],
        &[(117,6,1),(137,6,4),(154,10,8),(186,11,8),(215,12,1),(233,12,8),(269,13,8),(303,14,8),(365,31,1),(400,32,1),(429,33,1)],
    ];
    let atlas=room.file("AVDVEIN",SDF_FILE_IS_RGB);
    for (i,(name,subtype,frames,intro,split,height,hull)) in FORMS.into_iter().enumerate() {
        let ch=room.spawn("CDEVOUR",[i as f32*12.,0.],TEAM_MONSTER,subtype);
        assert_eq!(room.mem[ch.equip_colors(0)],subtype,"raw native spawn subtype");
        assert_eq!(room.call_for(ch,"CDEVOUR.DEVOURFORM",&[]),i as i32,"native shifted subtype helper");
        let model=room.file(name,SDF_FILE_IS_RDY);
        assert_eq!(room.model_slot_get_ptr(ch.base_model().ptr()),model);
        assert_eq!(room.model_slot_texture(ch.base_model().ptr(),0),atlas);
        assert_eq!(room.model_slot_texture(ch.base_model().ptr(),1),atlas);
        assert_eq!(room.mem.u16(model+4),frames);
        assert_eq!(room.mem.u16(model+6+31*2),intro);
        assert_eq!(room.mem.u16(model+6+32*2),split);
        let table=model+6+256+MAX_DDD_SHADOW_TEXTURE+room.mem[model+3] as u32*20*DETAIL_LEVEL_MAX;
        let mut events=Vec::new();
        for frame in 0..frames {
            let data=room.mem.u32(table+frame as u32*4);
            if room.mem[data+1]&15!=0 {events.push((frame,room.mem[data],room.mem[data+1]&15));}
        }
        assert_eq!(events,expected[i]);
        assert_eq!(room.mem[ch.height()],height);
        assert_eq!(room.mem.get(ch.box_size()),hull);
    }
}

fn wait_active(room:&mut TestRoom,boss:Character) {
    for _ in 0..120 {
        if room.mem[boss.ai_state()]==1 {return;}
        room.run(1);
    }
    panic!("Devourer must finish its real authored appearance");
}

#[test]
fn devourer_native_sweep_contact_occurs_once_on_authored_frame_and_misses_outside() {
    let mut room=TestRoom::new();
    for (i,(_,subtype,_,_,_,_,_)) in FORMS.into_iter().enumerate() {
        for miss in [false,true] {
            room.obj_setup();
            let player=room.victim([0.,18.]);
            let boss=room.spawn("CDEVOUR",[0.,0.],TEAM_MONSTER,subtype);
            wait_active(&mut room,boss);
            room.mem.set(boss.ai_timer(),60000);
            room.mem.set(boss.second_event_timer(),0);
            room.mem.set(boss.reload_right_timer(),60000);
            room.mem.set(boss.target(),player.number());
            let f=room.mem.get(boss.front()); let s=room.mem.get(boss.side());
            let center=room.place(boss); let distance=if miss {11.} else {4.};
            let [x,y]=[center[X]+1.2*s[X]+distance*f[X],center[Y]+1.2*s[Y]+distance*f[Y]];
            let floor=room.room_heightmap_height(room.common.roombuffer,x,y);
            room.mem.set_floats(player.ptr(),&[x,y,floor,x,y]);
            room.mem.set_floats(player.velocity_x().ptr(),&[0.;3]);
            room.mem.set(player.invincible_timer(),0);
            assert_eq!(room.call_for(boss,"CDEVOUR.START",&[10]),1);
            let impact=[146u16,136,154][i]; let mut contacts=Vec::new();
            for _ in 0..42 {
                let before=room.hits_lost(player); let frame=room.mem.get(boss.frame());
                room.run(1);
                if room.hits_lost(player)>before {contacts.push(frame);}
            }
            if miss {assert!(contacts.is_empty(),"outside marked circle remains safe: {i}");}
            else {assert_eq!(contacts,vec![impact],"the actual one authored sweep contact: {i}");}
        }
    }
}

#[test]
fn devourer_native_recovery_keeps_pursuing_a_moving_hero() {
    let mut room=TestRoom::new();
    for (_,subtype,_,_,_,_,_) in FORMS {
        room.obj_setup();
        let player=room.victim([0.,20.]);
        let boss=room.spawn("CDEVOUR",[0.,0.],TEAM_MONSTER,subtype);
        wait_active(&mut room,boss);
        let start=room.place(boss);
        room.mem.set(boss.second_event_timer(),90);
        room.mem.set(boss.ai_timer(),1);
        room.run(35);
        let end=room.place(boss);
        assert!((end[X]-start[X]).hypot(end[Y]-start[Y])>1.5,"{subtype}: actual moving recovery {start:?}->{end:?}");
        assert!(room.distance(boss,player)<20.,"{subtype}: pressure a distant living hero");
    }
}

#[test]
fn devourer_native_split_vfx_is_cosmetic_and_has_one_aura_per_living_aspect() {
    let mut room=TestRoom::new();
    room.map.devourer_test_enabled=true;
    room.call("MAPGEN.SETUP",&[]);
    let number=room.map.num_map_room-3;
    let record=MAP_ROOM_DATA+u32::from(number)*40;
    let outside=(0..5u32).map(|d|room.mem.u16(record+14+d*2)).find(|&n|n<number).unwrap();
    room.call("MAPGEN.SETCURRENTROOM",&[outside as i32]);
    let hero=room.victim([0.,0.]);
    room.mem.set(hero.invincible_timer(),65535);
    assert_eq!(room.call("CDOOR.CHANGEROOM",&[number as i32,0]),1);
    assert_eq!(room.map.map_current_room,number);
    room.run(80);
    fn put(room:&mut TestRoom,ch:Character,p:[f32;2]) {
        let z=room.room_heightmap_height(room.common.roombuffer,p[X],p[Y]);
        room.mem.set_floats(ch.ptr(),&[p[X],p[Y],z,p[X],p[Y]]);
        room.mem.set(ch.floor_z(),z);
        room.mem.set(ch.velocity(),[0.;3]);
    }
    let safe=room.place(hero);
    let trigger=room.particles("PTRAP")[0];
    let trigger_at=[room.mem.get(trigger.x()),room.mem.get(trigger.y())];
    put(&mut room,hero,trigger_at);
    room.run(12);
    put(&mut room,hero,safe);
    let script=room.file("CDEVOUR",SDF_FILE_IS_RUN);
    fn actors(room:&TestRoom,script:Ptr)->Vec<Character>{
        (0..MAX_CHARACTER as u32).map(Character::nth).filter(|&c|room.is_alive(c)
            && room.object.main_character_script_start[c.number() as usize]==script
            && room.mem[c.hits()]>0).collect()
    }
    let mut parent=None;
    for _ in 0..240 {
        if let Some(boss)=actors(&room,script).into_iter().find(|&c|room.mem[c.ai_state()]==1){parent=Some(boss);break;}
        room.run(1);
    }
    let parent=parent.expect("actual trap and unified arrival");
    let aura=room.particles("PDEVVFX");
    assert_eq!(aura.len(),1);
    assert_eq!(room.mem[aura[0].misc(1)],10);
    assert_eq!(room.mem.get(aura[0].owner()),parent.number());
    room.mem.set(parent.ai_timer(),60000);
    room.mem.set(hero.invincible_timer(),0);
    let hero_hits=room.mem[hero.hits()];
    let hp=room.mem[parent.hits_max()].div_ceil(2);
    room.damage_character_by(hero.number() as i32,parent.number() as i32,255<<8);
    assert_eq!(room.mem[parent.hits()],hp);
    let mut groups=std::collections::BTreeSet::new();
    let mut arrived=false;
    for _ in 0..120 {
        let particles=room.particles("PDEVVFX");
        assert!(particles.len()<=4,"only short-lived split effects and bounded aura instances");
        for p in particles {
            assert_eq!(room.mem.get(p.flags())&(PART_CHAR_COLLISION_ON|PART_WALL_COLLISION_ON),0);
            groups.insert(room.mem[p.misc(1)]);
        }
        let split=actors(&room,script);
        assert_eq!(split.iter().map(|&c|u16::from(room.mem[c.hits()])).sum::<u16>(),u16::from(hp));
        assert_eq!(room.mem[hero.hits()],hero_hits,"cosmetic split cannot damage hero");
        if split.len()==2 && split.iter().all(|&c|room.mem[c.ai_state()]==1){
            for c in split {room.mem.set(c.ai_timer(),60000);}
            arrived=true;
            break;
        }
        room.run(1);
    }
    assert!(arrived,"native actual split must complete");
    assert!([14u8,15,16].iter().all(|g|groups.contains(g)),"actual split visuals: {groups:?}");
    room.run(40);
    let mut auras=room.particles("PDEVVFX");
    auras.sort_by_key(|p|room.mem[p.misc(1)]);
    assert_eq!(auras.iter().map(|p|room.mem[p.misc(1)]).collect::<Vec<_>>(),vec![11,12]);
    for p in auras {
        assert_eq!(room.mem.get(p.flags())&(PART_CHAR_COLLISION_ON|PART_WALL_COLLISION_ON),0);
        let owner=Character::nth(room.mem.get(p.owner()) as u32);
        assert_eq!(room.mem[p.misc(5)],room.mem[owner.equip_colors(0)]>>6);
        assert!(room.is_alive(owner));
    }
    assert_eq!(room.mem[hero.hits()],hero_hits);
    assert_eq!(actors(&room,script).iter().map(|&c|u16::from(room.mem[c.hits()])).sum::<u16>(),u16::from(hp));
}
