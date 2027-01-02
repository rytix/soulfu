// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.

//! Guest projection pilot: build the actual room in a second Game without
//! spawning its gameplay objects, then place only approved visual replicas.
//! No guest movement, AI, damage, experience, saves or sockets are run.
use super::{Actor,GuestView, RoomManifest, WorldFrame};
#[cfg(test)]
use super::capture;
use super::super::until_0;
use crate::prelude::*;
use crate::world::room_build::RoomPlan;
#[cfg(test)]
use crate::world::test_room::TestRoom;
use std::{collections::BTreeMap,time::{Duration,Instant}};

// Render interpolation only. No guessed collisions, damage or host positions.
// Teleports and room changes snap instead of crossing walls.
#[derive(Clone,Copy)]
struct VisualMotion { from:[f32;3], to:[f32;3], started:Instant }
impl VisualMotion {
    const SPAN:Duration=Duration::from_millis(48);
    fn sample(self, now:Instant)->[f32;3] {
        let t=(now.saturating_duration_since(self.started).as_secs_f32()/Self::SPAN.as_secs_f32()).clamp(0.,1.);
        std::array::from_fn(|i|self.from[i]+(self.to[i]-self.from[i])*t)
    }
    fn next(previous:Option<Self>,to:[f32;3],now:Instant)->Self {
        let from=previous.map_or(to,|p|p.sample(now));
        let d: f32=(0..3).map(|i|(to[i]-from[i]).powi(2)).sum();
        Self{from:if d>36.{to}else{from},to,started:now}
    }
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct GuestStats {
    pub hp:u8, pub hp_max:u8, pub mana:u8, pub mana_max:u8, pub xp:u16, pub gold:u16, pub level:u8, pub points:u8, pub attributes:[u8;3], pub name:[u8;16],
}

#[cfg(test)]
#[test]
fn visual_motion_is_bounded_and_snaps_teleports(){
    let t=Instant::now();
    let first=VisualMotion::next(None,[0.,0.,0.],t);
    let next=VisualMotion::next(Some(first),[4.,0.,2.],t);
    assert_eq!(next.sample(t),[0.,0.,0.]);
    assert_eq!(next.sample(t+Duration::from_millis(24)),[2.,0.,1.]);
    assert_eq!(next.sample(t+Duration::from_millis(100)),[4.,0.,2.]);
    let replacement=VisualMotion::next(Some(next),[3.,2.,1.],t+Duration::from_millis(24));
    assert_eq!(replacement.from,[2.,0.,1.]);
    let teleport=VisualMotion::next(Some(next),[20.,0.,0.],t);
    assert_eq!(teleport.sample(t),[20.,0.,0.]);
}

#[derive(Default)]
pub(crate) struct Projection {
    view:GuestView, room:Option<RoomManifest>, actors:BTreeMap<u64,Character>, loot:BTreeMap<u64,Particle>,
    poisoned:bool,audio:super::super::coop_audio::GuestAudio, motion:BTreeMap<u64,VisualMotion>,
}
impl Projection {
    pub(crate) fn tamed_characters(&self)->Vec<Character>{if self.poisoned{return Vec::new();} self.view.frame.as_ref().map_or_else(Vec::new,|f|f.actors.iter().filter(|a|a.more&super::ACTOR_TAMED_VISUAL!=0&&a.hp>0).filter_map(|a|self.actors.get(&a.id).copied()).collect())}
    pub(crate) fn stamp(&self)->Option<(u16,u64)>{
        if self.poisoned{return None;}
        let f=self.view.frame.as_ref()?;Some((f.room,f.revision))
    }

    #[cfg(test)]
    pub(crate) fn test_actor_health(&self,game:&Game,id:u64)->Option<u8>{
        if self.poisoned{return None;}
        let actor=self.actors.get(&id)?;Some(game.mem[actor.hits()])
    }
    pub(crate) fn shop(&self,party:u8)->Option<(u64,[u16;6])>{
        if self.poisoned{return None;}
        let a=self.view.frame.as_ref()?.actors.iter().find(|a|a.party==party)?;
        (a.shop!=0).then_some((a.shop,a.stock))
    }
    pub(crate) fn ability(&self)->Option<(u8,[u8;3],[u16;9])>{
        if self.poisoned{return None;}
        let a=self.view.frame.as_ref()?.actors.iter().find(|a|a.party==1)?;
        Some((a.class,a.wheel,a.spells))
    }
    pub(crate) fn shelf(&self,party:u8)->u8{
        if self.poisoned{return 0;}
        self.view.frame.as_ref().and_then(|f|f.actors.iter().find(|a|a.party==party)).map_or(0,|a|a.shelf)
    }
    pub(crate) fn inventory(&self,party:u8)->Option<[u16;23]>{
        if self.poisoned{return None;}
        let a=self.view.frame.as_ref()?.actors.iter().find(|a|a.party==party)?;
        Some(std::array::from_fn(|i|if i<16{a.bag[i]}else{a.gear[i-16]}))
    }
    pub(crate) fn stats(&self,party:u8)->Option<GuestStats>{
        if self.poisoned{return None;}
        let a=self.view.frame.as_ref()?.actors.iter().find(|a|a.party==party)?;
        Some(GuestStats{hp:a.hp,hp_max:a.hp_max,mana:a.mana,mana_max:a.mana_max,xp:a.xp,gold:a.gold,level:a.progress[0],points:a.progress[1],attributes:[a.progress[2],a.progress[3],a.progress[4]],name:a.name})
    }

    pub(crate) fn camera_reference(&self)->Option<[u16;3]>{if self.poisoned{return None;}Some(self.room.as_ref()?.camera_reference)}
    pub(crate) fn room_is(&self,name:&[u8])->bool{!self.poisoned&&self.room.as_ref().is_some_and(|m|until_0(&m.srf)==name)}
    pub(crate) fn visual_focus(&self,game:&Game,party:u8)->Option<[f32;3]>{
        if self.poisoned{return None;}
        let id=self.view.frame.as_ref()?.actors.iter().find(|a|a.party==party)?.id;
        self.actors.get(&id).map(|a|game.mem.get(a.position()))
    }
    pub(crate) fn focus(&self, party:u8)->Option<[f32;3]> {
        if self.poisoned{return None;}
        let actor=self.view.frame.as_ref()?.actors.iter().find(|a|a.party==party)?;
        Some(actor.pos.map(|v|v as f32/100.))
    }

    // Only enter this path during drawing. Authoritative replica positions
    // are restored before inventory or input handling, and tests still see
    // exact positions received from the host.
    pub(crate) fn begin_visual(&self, guest:&mut Game, party:u8)->Option<[f32;3]> {
        if self.poisoned{return None;}
        let id=self.view.frame.as_ref()?.actors.iter().find(|a|a.party==party)?.id;
        let now=Instant::now();
        for (actor_id,actor) in &self.actors {
            if let Some(m)=self.motion.get(actor_id){guest.mem.set(actor.position(),m.sample(now));}
        }
        self.motion.get(&id).map(|motion|motion.sample(now))
    }
    pub(crate) fn end_visual(&self, guest:&mut Game) {
        for (id,actor) in &self.actors {
            if let Some(m)=self.motion.get(id){guest.mem.set(actor.position(),m.to);}
        }
    }

    pub(crate) fn show(&mut self, guest:&mut Game, manifest:&[u8], encoded:&[u8])->bool {
        if self.poisoned{return false;}
        let Some(m)=RoomManifest::decode(manifest) else{#[cfg(test)] eprintln!("Guest rejected room manifest");return false;};
        let Some(f)=WorldFrame::decode(encoded) else{#[cfg(test)] eprintln!("Guest rejected world frame");return false;};
        if f.room!=m.room||f.revision!=m.revision {return false;}
        if self.room.as_ref().is_some_and(|old|old.revision==m.revision&&old!=&m){return false;}
        // Actor scripts are just identity labels; neither Spawn nor ModelSetup
        // runs here. Verify every file ID and type against this same archive.
        let mut formats=BTreeMap::new();
        if f.actors.iter().any(|a| {
            let name=until_0(&a.script);
            let invalid=(name==b"CPLAYER" && a.class>8)
                || !name.starts_with(b"C") || guest.sdf_find_filetype(name,SDF_FILE_IS_RUN)==NULL
                || a.models.iter().any(|slot| {
                    !asset_id_ok(guest,slot[0],SDF_FILE_IS_RDY)
                        || slot[1..5].iter().any(|&n|!asset_id_ok(guest,n,SDF_FILE_IS_RGB))
                })||!model_contract(guest,a,&mut formats);
            #[cfg(test)] if invalid{eprintln!("Guest rejected actor {:?} class {}",String::from_utf8_lossy(name),a.class);for (i,slot) in a.models.iter().enumerate(){if !asset_id_ok(guest,slot[0],SDF_FILE_IS_RDY)||slot[1..5].iter().any(|&n|!asset_id_ok(guest,n,SDF_FILE_IS_RGB)){eprintln!("model slot {} {:?}",i,slot);}}}
            invalid
        }) {return false;}
        let srf_index=guest.sdf_find_filetype(until_0(&m.srf),SDF_FILE_IS_SRF);
        if srf_index==NULL{return false;}
        let srf=guest.sdf_index_get_data(srf_index);
        let walls=srf+guest.sdf_read_unsigned_int(srf+SRF_EXTERIOR_WALL_OFFSET);
        let count=guest.sdf_read_unsigned_short(walls);
        if m.doors.iter().any(|&d|d!=255&&u16::from(d)>=count){return false;}
        if f.loot.iter().any(|p|guest.sdf_find_filetype(until_0(&p.image),SDF_FILE_IS_RGB)==NULL||guest.sdf_find_filetype(until_0(&p.script),SDF_FILE_IS_RUN)==NULL){return false;}
        let wall_name=if m.wallset==0{"WALLSET0"}else{"WALLSET1"};
        let wall_index=guest.sdf_find_filetype(wall_name,SDF_FILE_IS_DDD);
        if wall_index==NULL{return false;}
        if !super::super::coop_audio::assets_ok(guest,f.music,&f.effects){return false;}
        if !self.view.accept(encoded){return false;}
        // Only preflight failure is recoverable. If allocation or local
        // construction unexpectedly fails mid-frame, never present that world.
        self.poisoned=true;
        if self.room.as_ref()!=Some(&m) {
            guest.obj_setup();self.actors.clear();self.loot.clear();self.motion.clear();
            let stack=guest.mem.enter();
            let doors=guest.mem.alloca(5);let defeated=guest.mem.alloca(8);
            for (i,x) in m.doors.iter().enumerate(){guest.mem[doors+i as u32]=*x;}
            for (i,x) in m.defeated.iter().enumerate(){guest.mem[defeated+i as u32]=*x;}
            let srf=guest.sdf_index_get_data(srf_index);
            let walls=guest.sdf_index_get_data(wall_index);
            guest.room_uncompress_view(RoomPlan{srf_file:srf,wall_file:walls,rotation:m.rotation,door_walls:doors,
                defeated_objects:defeated,seed:m.seed,object_group:m.seed});
            guest.mem.leave(stack);
            guest.map.map_current_room=m.room;
            guest.room.room_water_type=m.water;
            guest.room.room_water_level=f32::from(m.water_level)/100.;
            if !guest_texture_set(guest,srf,m.wallset) {return false;}
            if guest.object.main_character_on.iter().any(|&on|on!=0) {return false;}
            self.room=Some(m);
        }
        self.actors.retain(|id,actor|{
            if f.actors.iter().any(|a|a.id==*id){true}
            else {guest.obj_destroy(actor.ptr());false}
        });
        self.motion.retain(|id,_|self.actors.contains_key(id));
        let now=Instant::now();
        for a in &f.actors {
            let pos=a.pos.map(|v|v as f32/100.);
            self.motion.insert(a.id,VisualMotion::next(self.motion.get(&a.id).copied(),pos,now));
            let actor=if let Some(&ch)=self.actors.get(&a.id){ch}else{
                guest.object.global_spawn_class=a.class;
                guest.object.global_spawn_team=a.team;
                guest.object.global_spawn_subtype=a.colors[0];
                let index=guest.sdf_find_filetype(until_0(&a.script),SDF_FILE_IS_RUN);
                let run=guest.sdf_index_get_data(index);
                let Some(ch)=Character::from_ptr(guest.obj_spawn_replica(CHARACTER,pos,run)) else{return false;};
                self.actors.insert(a.id,ch);ch
            };
            guest.mem.set(actor.position(),pos);
            guest.mem.set(actor.goto(),[pos[0],pos[1]]);
            guest.mem.set(actor.spin(),a.spin);
            // Native host pose, including pitch and roll. Spin alone loses
            // orientation during attacks, falls and aerial transformations.
            let b=a.basis.map(|x|f32::from(x)/10000.);
            guest.mem.set(actor.side(),[b[0],b[1],b[2]]);
            guest.mem.set(actor.front(),[b[3],b[4],b[5]]);
            guest.mem.set(actor.up(),[b[6],b[7],b[8]]);
            let floor=guest.room_heightmap_height(guest.common.roombuffer,pos[0],pos[1]);
            guest.mem.set(actor.floor_z(),floor);
            guest.mem[actor.team()]=a.team; if a.party!=255{guest.mem.slice_mut(actor.name().ptr(),16).copy_from_slice(&a.name);}
            guest.mem[actor.alpha()]=a.alpha;
            guest.mem[actor.hits()]=a.hp;
            guest.mem[actor.mana()]=a.mana;guest.mem[actor.hits_max()]=a.hp_max;guest.mem[actor.mana_max()]=a.mana_max;
            guest.mem.set(actor.money(),a.gold);
            guest.mem.set(actor.experience(),a.xp);
            for i in 0..4u32 {guest.mem.set_item(actor.weapon(i),a.gear[i as usize]);}
            guest.mem.set_item(actor.helmet(),a.gear[4]);
            guest.mem.set_item(actor.body_armor(),a.gear[5]);
            guest.mem.set_item(actor.leg_armor(),a.gear[6]);
            for i in 0..2u32 {guest.mem[actor.equip_colors(i)]=a.colors[i as usize];}
            for i in 0..16u32 {guest.mem.set_item(actor.item(i),a.bag[i as usize]);}
            guest.mem[actor.class()]=a.class;
            guest.mem.set(actor.flags(),a.flags);
            guest.mem[actor.virtue_flags()]=a.virtue;
            guest.mem[actor.more_flags()]=a.more&(MORE_FLAG_DOOR|MORE_FLAG_NOSHADOW);
            guest.mem[actor.brightness()]=a.brightness;
            guest.mem[actor.height()]=a.height;
            guest.mem.set(actor.eye_frame(),a.eye);
            guest.mem.set(actor.mouth_frame(),a.mouth);
            guest.mem[actor.default_action()]=a.default_action;
            for (i,slot) in a.models.iter().enumerate() {
                for (j,n) in slot.iter().enumerate(){guest.mem.set_u32(actor.model(i as u32).ptr()+j as u32*4,*n);}
            }
            guest.mem[actor.action()]=a.action;
            guest.mem.set(actor.frame(),a.frame);
        }
        self.loot.retain(|id,part|{
            if f.loot.iter().any(|p|p.id==*id){true}else{guest.obj_destroy(part.ptr());false}
        });
        for p in &f.loot {
            let pos=p.pos.map(|v|v as f32/100.);
            let part=if let Some(&part)=self.loot.get(&p.id){part}else{
                let script=guest.sdf_find_filetype(until_0(&p.script),SDF_FILE_IS_RUN);
                let run=guest.sdf_index_get_data(script);
                let Some(part)=Particle::from_ptr(guest.obj_spawn_replica(PARTICLE,pos,run)) else{return false;};
                self.loot.insert(p.id,part);part
            };
            guest.mem.set(part.x(),pos[0]);guest.mem.set(part.y(),pos[1]);guest.mem.set(part.z(),pos[2]);
            let last=p.last.map(|v|v as f32/100.);
            guest.mem.set(part.last_x(),last[0]);guest.mem.set(part.last_y(),last[1]);guest.mem.set(part.last_z(),last[2]);
            let image=guest.sdf_index_get_data(guest.sdf_find_filetype(until_0(&p.image),SDF_FILE_IS_RGB));
            guest.model_slot_set_ptr(part.image().ptr(),image);
            guest.mem.set(part.width(),f32::from(p.width)/100.);guest.mem.set(part.length(),f32::from(p.length)/100.);
            guest.mem.set(part.spin(),p.spin);guest.mem.set(part.flags(),p.visual_flags);
            guest.mem[part.alpha()]=p.alpha;guest.mem[part.red()]=p.tint[0];guest.mem[part.green()]=p.tint[1];guest.mem[part.blue()]=p.tint[2];
            guest.mem[part.number_shown()]=p.amount;guest.mem.set_item(part.item(),p.item);
        }
        guest.character_bone_frame_all();
        if let Some(hero)=f.actors.iter().find(|a|a.party==1){self.audio.apply(guest,f.music,&f.effects,hero.pos.map(|v|v as f32/100.));}
        self.poisoned=false;
        true
    }
}

// Both base and attached models are local trusted assets, but the network can
// combine otherwise valid files in unsafe ways. Check every rendered LOD
// against the actual bone frame generated for the base, before mutating Game.
#[derive(Clone,Copy)]
struct ModelBounds{base_bones:u16,base_joints:u16,max_bones:u16,max_joints:u16}
fn local_model_file(game:&Game,id:u32)->Ptr{
    if id==0{NULL}else{game.sdf_get_file_data(id as i32-1)}
}
fn model_bounds(game:&Game,file:Ptr,frame:u16,cache:&mut BTreeMap<(Ptr,u16),Option<ModelBounds>>)->Option<ModelBounds>{
    if file==NULL||game.mem[file+3]==0||game.mem.u16(file+4)==0{return None;}
    let frame=if frame<game.mem.u16(file+4){frame}else{0};
    if let Some(cached)=cache.get(&(file,frame)){return *cached;}
    let mut result=None;
    for detail in 0..DETAIL_LEVEL_MAX as u8{
        let f=game.rdy_frame(file,frame,detail);
        if f.num_bone>256||f.num_joint>crate::graphics::render::MAX_JOINT
            ||f.num_vertex>crate::graphics::render::MAX_VERTEX||f.num_tex_vertex>crate::graphics::render::MAX_TEX_VERTEX{
            cache.insert((file,frame),None);return None;
        }
        let bounds=result.get_or_insert(ModelBounds{base_bones:f.num_bone,base_joints:f.num_joint,max_bones:0,max_joints:0});
        bounds.max_bones=bounds.max_bones.max(f.num_bone);bounds.max_joints=bounds.max_joints.max(f.num_joint);
    }
    cache.insert((file,frame),result);result
}
fn model_contract(game:&Game,a:&Actor,cache:&mut BTreeMap<(Ptr,u16),Option<ModelBounds>>)->bool{
    let file=local_model_file(game,a.models[0][0]);
    if file==NULL{return true;} // No base: native renderer skips every attachment.
    let Some(base)=model_bounds(game,file,a.frame,cache)else{return false;};
    let fits=|m:ModelBounds|m.max_bones<=base.base_bones&&m.max_joints<=base.base_joints;
    if !fits(base){return false;}
    for i in 1..=9{
        let file=local_model_file(game,a.models[i][0]);if file==NULL{continue;}
        let (file,frame)=match i{
            8=>match game.avatar_eye_model(file,a.models[i][5],a.eye){Some(eye)=>(eye,0),None=>(file,a.eye)},
            9=>(file,a.mouth),_=>(file,0),
        };
        if !model_bounds(game,file,frame,cache).is_some_and(fits){return false;}
    }
    // Independent weapon frames have their own scratch bone buffer, so they
    // need only the local renderer's normal limits, not the body skeleton.
    for i in 11..15{
        let file=local_model_file(game,a.models[i][0]);if file==NULL{continue;}
        for frame in 0..3{if model_bounds(game,file,frame,cache).is_none(){return false;}}
    }
    true
}
fn asset_id_ok(game:&Game,id:u32,kind:u8)->bool{
    if id==0{return true;}
    let n=id-1;
    if n>=game.datafile.sdf_num_files as u32{return false;}
    let index=game.datafile.sdf_index+n*16;
    game.mem[index+4]&15==kind && game.sdf_index_get_data(index)!=NULL
}

fn guest_texture_set(game: &mut Game, srf: Ptr, wallset: u8) -> bool {
    let Some(place)=crate::script::compiler::function_place(game,b"MAPGEN",b"TEXTURESET") else{return false;};
    let index=game.sdf_find_filetype("MAPGEN",SDF_FILE_IS_RUN);
    if index==NULL{return false;}
    let run=game.sdf_index_get_data(index);
    let stack=game.mem.enter();
    let args=game.mem.alloca(16);
    for (i,arg) in [srf as i32,i32::from(wallset),0].into_iter().enumerate(){game.mem.set_i32(args+i as u32*4,arg);}
    game.script.current_object_data=NULL;
    game.run_script(run+u32::from(place),run,3,args,0,NULL);
    game.mem.leave(stack);
    true
}
#[test]
fn native_guest_builds_same_room_and_places_host_actors_without_simulation(){
    let mut host=TestRoom::new();
    let make_picture=std::env::var_os("SOULFU_COOP_CAPTURE").is_some();
    if make_picture {prepare_guest_display(&mut host);}
    host.call("MAPGEN.SETUP",&[]);
    let target=host.file("CELLR000",SDF_FILE_IS_SRF) as i32;
    let n=(0..host.map.num_map_room as i32).find(|&i|host.map_get(i,MAP_ROOM_SRF)==Some(target)).unwrap();
    host.call("MAPGEN.SETCURRENTROOM",&[n]);host.obj_setup();
    // A level open patch of the actual loaded dungeon, rather than guessing
    // coordinates that can put the visual proof inside a wall.
    let center=(-40..=40).step_by(4).flat_map(|x|(-40..=40).step_by(4).map(move|y|[x as f32,y as f32]))
        .filter(|p|{
            let z=host.room_heightmap_height(host.common.roombuffer,p[0],p[1]);
            z.abs()<50. && [-6.,0.,6.].into_iter().all(|dx|[-6.,0.,6.].into_iter().all(|dy|
                (host.room_heightmap_height(host.common.roombuffer,p[0]+dx,p[1]+dy)-z).abs()<0.25))
        }).min_by(|a,b|a[0].hypot(a[1]).total_cmp(&b[0].hypot(b[1]))).expect("open native cellar patch");
    let local=host.spawn_player([center[0]-4.,center[1]-2.],4);
    let remote=host.spawn_player([center[0]+4.,center[1]-2.],5);
    host.mem.set_u16(LOCAL_PLAYER_CHARACTER,local.number());host.reserve_remote_for_test(1,remote);
    host.equip(remote,1,144);host.mem.set(remote.money(),321);
    let enemy=host.spawn("CPORC",[center[0],center[1]+4.],TEAM_MONSTER,0);
    let rat=host.spawn("CRAT",[center[0]-3.,center[1]+4.],TEAM_MONSTER,64);
    let crate_actor=host.spawn("CCRATE",[center[0]+3.,center[1]+4.],TEAM_NEUTRAL,0);
    for actor in [local, remote, enemy, rat, crate_actor] {
        let [x,y]=host.place(actor);
        let floor=host.room_heightmap_height(host.common.roombuffer,x,y);
        host.mem.set(actor.z(),floor);
        host.mem.set(actor.floor_z(),floor);
    }
    host.run(3);
    for actor in [local,remote,enemy,rat,crate_actor] {
        println!("Host actor {} native frame={} pos={:?}",actor.number(),host.mem.get(actor.frame()),host.mem.get(actor.position()));
    }
    host.mem[rat.stats_before(0)]=host.mem[rat.hits_max()];
    host.mem[rat.team()]=TEAM_GOOD;
    host.mem.set(rat.owner(),local.number());
    assert!(host.is_visible_companion(rat));
    host.network_track_existing_entities_for_test();
    let z=host.room_heightmap_height(host.common.roombuffer,center[0],center[1]);
    let talk_ptr=host.call_with_floats("PEXCLAIM.EFFECT",&[1],&[center[0],center[1],z+3.,2.]) as Ptr;
    let talk=Particle::from_ptr(talk_ptr).unwrap();
    let icon=host.file("=GHEART",SDF_FILE_IS_RGB);
    host.model_slot_set_ptr(talk.image().ptr(),icon);
    host.call_with_floats("PCOIN.EFFECT",&[10],&[center[0],center[1],z]);
    let coin=host.particles("PCOIN")[0];
    host.call_with_floats("PSPARK.EFFECT",&[3,1],&[center[0],center[1],z+3.]);
    let sparks=host.particles("PSPARK");
    assert!(!sparks.is_empty());
    let spark_ids:Vec<_>=sparks.iter().map(|p|host.network.entity_ids.as_ref().unwrap().particles[p.number()as usize]).collect();
    let coin_id=host.network.entity_ids.as_ref().unwrap().particles[coin.number()as usize];
    let m=RoomManifest::capture(&mut host).unwrap();
    let manifest=m.encode();assert_eq!(RoomManifest::decode(&manifest),Some(m.clone()));
    for n in 0..manifest.len(){assert!(RoomManifest::decode(&manifest[..n]).is_none());}
    let before=capture(&host).unwrap();
    host.network_publish_world_frame();
    let (published_manifest, published_snapshot) = host.network_world_bytes().expect("native host outbox");
    assert_eq!(published_manifest,manifest);
    assert_eq!(published_snapshot,before.encode().unwrap());
    let snapshot=published_snapshot.to_vec();
    // Reject non-existent wall indices and invalid water before room creation.
    let mut bad_room=m.clone();bad_room.water=255;
    assert!(RoomManifest::decode(&bad_room.encode()).is_none());
    let old_tick=host.engine.main_game_frame;
    host.engine.main_game_frame=old_tick - old_tick%3 + 1;
    host.network_publish_world_frame();
    assert_eq!(host.network_world_bytes().unwrap().1,snapshot);
    host.engine.main_game_frame=old_tick;
    if make_picture {capture_guest(&mut host,center,"host");}
    let mut guest=TestRoom::new();
    guest.network_publish_world_frame();
    assert!(guest.network_world_bytes().is_none(),"normal offline game must not publish");
    if make_picture {prepare_guest_display(&mut guest);}
    let guest_tick=guest.engine.main_game_frame;
    guest.network.guest_projection=Some(Projection::default());
    assert!(guest.network_receive_guest_frame(&manifest,&snapshot));
    let mut bad=before.clone();bad.tick+=1;
    let mut formats=BTreeMap::new();
    let actor=bad.actors.iter_mut().find(|a|a.party==1).unwrap();
    let small_id=before.actors.iter().filter(|a|a.models[0][0]!=0).min_by_key(|a|{
        let f=guest.rdy_frame(local_model_file(&guest,a.models[0][0]),a.frame,0);
        u32::from(f.num_bone)*24+u32::from(f.num_joint)*12
    }).unwrap().models[0][0];
    actor.models=[[0;6];15];actor.models[0][0]=small_id;actor.frame=0;
    let base=model_bounds(&guest,local_model_file(&guest,small_id),0,&mut formats).unwrap();
    let larger=(1..=guest.datafile.sdf_num_files as u32).find(|&id|{
        asset_id_ok(&guest,id,SDF_FILE_IS_RDY)&&model_bounds(&guest,local_model_file(&guest,id),0,&mut formats).is_some_and(|b|b.max_bones>base.base_bones||b.max_joints>base.base_joints)
    }).expect("larger genuine local model");
    actor.models[1][0]=larger;
    assert!(!guest.network_receive_guest_frame(&manifest,&bad.encode().unwrap()),"untrusted incompatible skeleton must be rejected");
    let projection=guest.network.guest_projection.as_ref().unwrap();
    assert_eq!(projection.actors.len(),5);
    let pet_id=host.network.entity_ids.as_ref().unwrap().characters[rat.number() as usize];
    assert_eq!(guest.tamed_marker_characters(),vec![projection.actors[&pet_id]]);
    assert_eq!(guest.talk_overlay_particles().len(),1);
    assert_eq!(projection.loot.len(),before.loot.len());
    let coin_proxy=projection.loot[&coin_id];
    let captured:Vec<_>=before.loot.iter().filter(|p|spark_ids.contains(&p.id)).collect();
    assert!(!captured.is_empty(),"native sparks captured");
    for p in captured{
        let replica=projection.loot[&p.id];
        assert_eq!(guest.mem[replica.alpha()],p.alpha);
        assert_eq!(guest.mem.get(replica.flags()),p.visual_flags);
        assert_eq!(guest.mem.get(replica.last_x()),p.last[0] as f32/100.);
        assert_eq!(guest.mem.get(replica.flags())&(PART_CHAR_COLLISION_ON|PART_WALL_COLLISION_ON|PART_GRAVITY_ON),0);
    }
    assert_eq!(guest.mem[coin_proxy.number_shown()],10);
    assert_eq!(guest.model_slot_get_ptr(coin_proxy.image().ptr()),guest.file("=COIN1",SDF_FILE_IS_RGB));
    assert_eq!(guest.mem.get(coin_proxy.flags())&PART_CHAR_COLLISION_ON,0,"guest must never collect it locally");
    for p in [[0.,0.],[-10.,-10.],[10.,10.],[20.,0.]]{
        let a=host.room_heightmap_height(host.common.roombuffer,p[0],p[1]);
        let b=guest.room_heightmap_height(guest.common.roombuffer,p[0],p[1]);
        assert!((a-b).abs()<0.001,"geometry differs at {p:?}: {a} != {b}");
    }
    for a in &before.actors {
        let proxy=projection.actors[&a.id];
        assert!(guest.is_alive(proxy));
        assert_eq!(guest.mem.get(proxy.position()).map(|v|(v*100.).round()as i32),a.pos);
        assert_ne!(guest.model_slot_get_ptr(proxy.base_model().ptr()),NULL);
        for (i,slot) in a.models.iter().enumerate(){
            for (j,n) in slot.iter().enumerate(){assert_eq!(guest.mem.u32(proxy.model(i as u32).ptr()+j as u32*4),*n);}
        }
        assert_eq!(guest.mem.item(proxy.weapon(1)),a.gear[1]);
        assert_eq!(guest.mem[proxy.hits()],a.hp);
        assert_eq!(guest.mem.get(proxy.frame()),a.frame);
        let basis=[guest.mem.get(proxy.side()),guest.mem.get(proxy.front()),guest.mem.get(proxy.up())].concat();
        assert!(basis.iter().zip(a.basis).all(|(x,y)|(*x-f32::from(y)/10000.).abs()<0.0002));
        assert!(!guest.is_local_player(proxy.number()as i32),"a visual replica must not be a guest simulation player");
    }
    let remote_view=before.actors.iter().find(|a|a.party==1).unwrap();
    let remote_proxy=projection.actors[&remote_view.id];
    assert_eq!(guest.mem.get(remote_proxy.money()),321);
    let enemy_id=host.network.entity_ids.as_ref().unwrap().characters[enemy.number() as usize];
    let enemy_proxy=projection.actors[&enemy_id];
    if make_picture {capture_guest(&mut guest,center,"guest");}
    host.obj_destroy(enemy.ptr());host.obj_destroy(coin.ptr());for spark in sparks{host.obj_destroy(spark.ptr());}host.run(1);
    host.engine.main_game_frame += (3 - host.engine.main_game_frame % 3) % 3;
    host.network_publish_world_frame();
    let after=capture(&host).unwrap().encode().unwrap();
    let (published_manifest,published_frame)=host.network_world_bytes().unwrap();
    assert_eq!(published_manifest,manifest);
    assert_eq!(published_frame,after);
    assert!(guest.network_receive_guest_frame(&manifest,&after));
    let projection=guest.network.guest_projection.as_ref().unwrap();
    assert!(!guest.is_alive(enemy_proxy)&&!projection.actors.contains_key(&enemy_id));
    assert!(!projection.loot.contains_key(&coin_id));assert!(spark_ids.iter().all(|id|!projection.loot.contains_key(id)));
    assert_eq!(guest.object.main_particle_on[coin_proxy.number() as usize],0);
    assert!(!guest.network_receive_guest_frame(&manifest,&snapshot)); // delayed packet cannot respawn enemy
    assert_eq!(guest.engine.main_game_frame,guest_tick,"guest simulation must never tick");
    host.network_room_boundary();
    assert!(host.network_world_bytes().is_none(),"stale room frame must be dropped");
    host.network_publish_world_frame();
    assert!(host.network_world_bytes().is_some());
    assert_ne!(host.network_world_bytes().unwrap().0,manifest);
    println!("Guest native room {:?}, 5 actors and native combat sparks projected; despawn respected; guest simulation ticks 0",std::str::from_utf8(until_0(&m.srf)).unwrap());
}

#[cfg(test)]
/// Native offscreen picture only, using the same window-free renderer used by
/// the existing graphics regression scenes. No guest gameplay frame is run.
fn prepare_guest_display(guest:&mut TestRoom){

    use crate::playtest;
    let folder=std::path::Path::new("target/online-guest-native-r14");
    std::fs::create_dir_all(folder).unwrap();
    let inputs=folder.join("inputs.txt");let frames=folder.join("frames.txt");
    std::fs::write(&inputs,"seed 5\n999 end\n").unwrap();
    playtest::start(inputs.to_str().unwrap(),frames.to_str().unwrap()).unwrap();
    assert!(playtest::active(),"refuse to open any visible game window");
    assert!(guest.display_setup((960,720),false));
    guest.display_load_all_textures();
    for i in 0..32 {
        let (a,b)=(guest.file(&format!("MPWAWA{i:02}"),SDF_FILE_IS_RGB),guest.file(&format!("MPSHIM{i:02}"),SDF_FILE_IS_RGB));
        guest.water.texture_water[i]=guest.mem.u32(a+2);guest.water.texture_shimmer[i]=guest.mem.u32(b+2);
    }
    playtest::stop_recording_for_benchmark();
    guest.platform.set_test_gpu_renderer(true);guest.display.line_mode=3;
    guest.engine.play_game_active=true;guest.display.volumetric_shadows_on=true;guest.input.mouse_is_elsewhere=true;
}
#[cfg(test)]
fn capture_guest(guest:&mut TestRoom,center:[f32;2],label:&str){
    use crate::graphics::{camera::Camera,gl,gpu::Gpu};
    use crate::playtest::drawing;
    let folder=std::path::Path::new("target/online-guest-native-r14");
    guest.character_bone_frame_all();
    let mut card=Gpu::without_window().unwrap();
    gl::skip(false);guest.mem.slice_mut(COLOR_TEMP,3).copy_from_slice(&[40,48,54]);
    display_zbuffer_write_on();guest.display_clear_buffers();
    let z=guest.room_heightmap_height(guest.common.roombuffer,center[0],center[1]);
    guest.display_look_from(&Camera{turn:[30000,8000],turn_add:[0;2],distance:28.,wanted_distance:28.,target:[center[0],center[1],z+2.]});
    display_texture_off();display_blend_off();display_shade_off();display_zbuffer_on();display_cull_on();
    guest.display.onscreen_draw_count=0;
    guest.draw_world();
    println!("Native guest render: camera {:?}, target {:?}, actors submitted {}",
        guest.mem.floats::<3>(CAMERA_XYZ),guest.mem.floats::<3>(TARGET_XYZ),guest.display.onscreen_draw_count);
    for i in 0..MAX_CHARACTER as u32 {
        if guest.object.main_character_on[i as usize]!=0 {
            let ch=Character::nth(i);
            println!("actor {} pos {:?} floor={} alpha={} frame={} model={} bones={} pass={}",
                i,guest.mem.get(ch.position()),guest.mem.get(ch.floor_z()),guest.mem[ch.alpha()],guest.mem.get(ch.frame()),
                guest.model_slot_get_ptr(ch.base_model().ptr()),guest.character.temp_character_bone_frame[i as usize],
                guest.character.character_draw_on_pass[i as usize]);
        }
    }
    let image=gl::frame(|frame|card.picture(frame)).unwrap();
    drawing::write_bmp(folder.join(format!("{label}-cellar.bmp")).to_str().unwrap(),960,&image).unwrap();
    guest.mem.slice_mut(COLOR_TEMP,3).copy_from_slice(&[40,48,54]);
    display_zbuffer_write_on();guest.display_clear_buffers();
    guest.display_look_from(&Camera{turn:[30000,8000],turn_add:[0;2],distance:28.,wanted_distance:28.,target:[center[0],center[1],z+2.]});
    guest.character_bone_frame_all();
    guest.display.drawing_world=true;
    guest.input.mouse_is_elsewhere=true;
    display_texture_on();display_blend_off();display_shade_off();display_zbuffer_on();display_cull_on();
    guest.character_draw_all_prime();
    guest.character_draw_all(false,false);guest.character_draw_all(true,false);
    guest.character_draw_all(false,true);
    let image=gl::frame(|frame|card.picture(frame)).unwrap();
    drawing::write_bmp(folder.join(format!("{label}-actors.bmp")).to_str().unwrap(),960,&image).unwrap();
}
#[test]
fn native_guest_full_campaign_room_and_door_transition_are_readonly() {
    let mut host=TestRoom::new();
    let local=host.spawn_player([0.,-8.],0);
    let remote=host.spawn_player([0.,8.],5);
    host.mem.set_u16(LOCAL_PLAYER_CHARACTER,local.number());
    host.input.player_device_controls_active[0]=1;
    host.reserve_remote_for_test(1,remote);
    host.call("MAPGEN.SETUP",&[]);
    let stairs=host.file("TOWNST0",SDF_FILE_IS_SRF) as i32;
    let cellar=host.file("CELLR000",SDF_FILE_IS_SRF) as i32;
    let from=(0..host.map.num_map_room as i32).find(|&i|host.map_get(i,MAP_ROOM_SRF)==Some(stairs)).unwrap();
    let next=(0..5).find_map(|door|{
        let n=host.map_get(from|(door<<16),MAP_ROOM_NEXT_ROOM)?;
        (n>=0 && n<host.map.num_map_room as i32 && host.map_get(n,MAP_ROOM_SRF)==Some(cellar)).then_some(n)
    }).unwrap();
    host.call("MAPGEN.SETCURRENTROOM",&[from]);
    host.network_track_existing_entities_for_test();
    host.run(3);host.network_publish_world_frame();
    let (m,f)=host.network_world_bytes().unwrap();
    let (m,f)=(m.to_vec(),f.to_vec());
    let mut guest=TestRoom::new();
    assert!(!guest.network_receive_guest_frame(&m,&f));
    guest.network.guest_projection=Some(Projection::default());
    assert!(guest.network_receive_guest_frame(&m,&f),"complete native room including doors");
    let first=WorldFrame::decode(&f).unwrap();
    assert!(first.actors.iter().any(|a|until_0(&a.script)==b"CDOOR"));
    assert_eq!(guest.object.main_character_on.iter().filter(|&&on|on!=0).count(),first.actors.len());
    let focus=guest.network_guest_focus(1).expect("camera follows assigned guest");
    assert_eq!(focus,first.actors.iter().find(|a|a.party==1).unwrap().pos.map(|v|v as f32/100.));
    assert!(guest.network_guest_readonly());
    let initial_ref=RoomManifest::decode(&m).unwrap().camera_reference;
    let mut bad_camera=m.clone();bad_camera[45..47].copy_from_slice(&0u16.to_le_bytes());
    assert!(RoomManifest::decode(&bad_camera).is_none());
    let visual=guest.network_guest_begin_visual(1).unwrap();
    let first_camera=guest.network_guest_camera(visual).unwrap();
    guest.network_guest_end_visual();
    assert_eq!(first_camera.turn,[initial_ref[0],initial_ref[1]]);
    assert_eq!(first_camera.target,[focus[0],focus[1],focus[2]+4.]);
    guest.network_guest_camera_scroll(-4.);
    let zoomed=guest.network_guest_camera(focus).unwrap();
    assert!(zoomed.wanted_distance>first_camera.wanted_distance,"guest zoom is independent");
    // A host's manual rotation must not force the guest camera to rotate.
    let mut host_view=host.shared_camera();host_view.turn[0]=host_view.turn[0].wrapping_add(4000);host.set_shared_camera(&host_view);
    assert_eq!(host.network.camera_reference,initial_ref);
    // Save/Load entry points must not touch even a test save for a guest.
    let save_slot=31415;
    assert!(!guest.save_exists(save_slot));
    guest.save_game(save_slot);
    assert!(!guest.save_exists(save_slot));
    let tick=guest.engine.main_game_frame;
    assert_eq!(host.call("CDOOR.CHANGEROOM",&[next,0]),1);
    host.run(3);host.network_publish_world_frame();
    let (m2,f2)=host.network_world_bytes().unwrap();
    let second=WorldFrame::decode(f2).unwrap();
    assert!(guest.network_receive_guest_frame(m2,f2),"guest must render full native Cellar");
    assert_eq!(guest.map.map_current_room,next as u16);
    let next_ref=RoomManifest::decode(m2).unwrap().camera_reference;
    let exact_guest=guest.network_guest_focus(1).unwrap();
    let visual=guest.network_guest_begin_visual(1).unwrap();
    let next_camera=guest.network_guest_camera(visual).unwrap();
    guest.network_guest_end_visual();
    assert_eq!(next_camera.turn[0],zoomed.turn[0].wrapping_add(next_ref[0].wrapping_sub(initial_ref[0])));
    assert_eq!(next_camera.target,[exact_guest[0],exact_guest[1],exact_guest[2]+4.]);
    assert!(next_camera.wanted_distance>first_camera.wanted_distance);
    assert_eq!(guest.object.main_character_on.iter().filter(|&&on|on!=0).count(),second.actors.len());
    assert!(!guest.network_receive_guest_frame(&m,&f));
    assert_eq!(guest.engine.main_game_frame,tick);
    println!("Full campaign guest room {} -> {}, actors {} -> {}, no save or guest simulation",from,next,first.actors.len(),second.actors.len());
}

#[test]
fn native_guest_resident_greeting_uses_own_snapshot_position_without_simulation(){
    let mut host=TestRoom::new();
    host.call("MAPGEN.SETUP",&[]);
    host.call("MAPGEN.SETCURRENTROOM",&[0]);host.obj_setup();
    let local=host.spawn_player([20.,20.],0);
    let remote=host.spawn_player([0.,0.],4);
    host.mem.set_u16(LOCAL_PLAYER_CHARACTER,local.number());host.reserve_remote_for_test(1,remote);
    let npc=host.spawn("CNKSMTH",[0.,4.],TEAM_NEUTRAL,0);
    let z=host.room_heightmap_height(host.common.roombuffer,0.,4.);
    host.mem.set(npc.z(),z);host.mem.set(remote.z(),z);
    host.character_bone_frame_all();host.network_track_existing_entities_for_test();
    host.network_publish_world_frame();
    let (m,f)=host.network_world_bytes().unwrap();
    let mut guest=TestRoom::new();guest.network.guest_projection=Some(Projection::default());
    assert!(guest.network_receive_guest_frame(m,f));
    let tick=guest.engine.main_game_frame;
    let windows=guest.object.main_used_window_count;
    let projection=guest.network.guest_projection.as_ref().unwrap();
    let id=host.network.entity_ids.as_ref().unwrap().characters[npc.number()as usize];
    let replica=projection.actors[&id];
    let pos=guest.mem.get(replica.position());
    guest.npc_speech_update_at(100);
    assert_eq!(guest.npc_speech_active_for_test(),vec![(replica,1)]);
    guest.npc_speech_update_at(5000);
    assert!(guest.npc_speech_active_for_test().is_empty());
    assert_eq!(guest.engine.main_game_frame,tick);
    assert_eq!(guest.object.main_used_window_count,windows);
    assert_eq!(guest.mem.get(replica.position()),pos);
}
