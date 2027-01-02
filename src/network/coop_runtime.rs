// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.

//! Connect already authenticated workers to the native game ticks. A guest
//! never simulates the world. No ordinary local game activates these paths.
use crate::prelude::*;
use super::{coop_worker::{HostWorker,GuestWorker},native_intent::RemotePermit,private_lobby::Admission,secure_lobby::{HostStream,GuestStream},world_frame_r8::Projection};
pub(super) struct HostPeer{
    worker:HostWorker,permit:RemotePermit,last_world:Option<(u16,u64,u32)>,
}
impl Game{
    // The listener must be deliberately created by the host lobby; no code in
    // the ordinary game binds anything. The first remote hero may join in town.
    #[allow(dead_code)]
    pub(super) fn network_open_lobby(&mut self,listener:std::net::TcpListener,address:std::net::SocketAddr,identity:super::private_lobby::BuildIdentity)->bool{
        if self.network.host_lobby.is_some()||self.network.host_peer.is_some()||self.network_guest_readonly()||self.network.pending_join.is_some(){return false;}
        let Ok(lobby)=super::lobby_worker::LobbyAcceptor::start(listener,address,identity)else{return false;};
        self.network.host_lobby=Some(lobby);self.network.lobby_error=false;true
    }
    #[allow(dead_code)]
    pub(super) fn network_private_invitation(&self)->Option<&str>{Some(self.network.host_lobby.as_ref()?.invitation())}
    #[allow(dead_code)]
    pub(super) fn network_join_lobby(&mut self,text:&str,class:u8,identity:super::private_lobby::BuildIdentity)->bool{
        if self.network.host_peer.is_some()||self.network.host_lobby.is_some()||self.network.pending_join.is_some()||self.network.guest_worker.is_some(){return false;}
        let Ok(join)=super::lobby_worker::PendingJoin::start_selected(text,identity,class)else{return false;};
        self.network.pending_join=Some(join);self.network.lobby_error=false;true
    }
    fn network_prepare_remote_hero(&mut self,admission:Admission)->bool{
        if admission.player!=1||admission.class>8{return false;}
        if self.remote_actor_valid(1){
            let actor=Character::nth(self.mem.u16(LOCAL_PLAYER_CHARACTER+2)as u32);
            return self.mem[actor.class()]==admission.class;
        }
        if self.network.has_remote_slot(1)||self.mem.u16(LOCAL_PLAYER_CHARACTER+2)<MAX_CHARACTER{return false;}
        let room=self.map.map_current_room;
        if room>=self.map.num_map_room||self.mem[MAP_ROOM_DATA+u32::from(room)*40+13]&MAP_ROOM_FLAG_TOWN==0{return false;}
        let local=self.mem.u16(LOCAL_PLAYER_CHARACTER);
        if local>=MAX_CHARACTER||self.object.main_character_on[usize::from(local)]==0{return false;}
        let [x,y,z]=self.mem.get(Character::nth(u32::from(local)).position());
        // Select a clear, flat nearby patch before invoking the native class
        // spawn. No guest-specified position, script, stats or items.
        let place=[[8.,8.],[8.,0.],[-8.,0.],[0.,8.],[0.,-8.],[-8.,-8.]].into_iter().find_map(|[dx,dy]|{
            let p=[x+dx,y+dy];
            let floor=self.room_heightmap_height(self.common.roombuffer,p[0],p[1]);
            let flat=(floor-z).abs()<1.2&&[-1.5,0.,1.5].into_iter().all(|a|[-1.5,0.,1.5].into_iter().all(|b|(self.room_heightmap_height(self.common.roombuffer,p[0]+a,p[1]+b)-floor).abs()<0.25));
            let clear=(0..MAX_CHARACTER as usize).filter(|&n|self.object.main_character_on[n]!=0).all(|n|{
                let [ax,ay,_]=self.mem.get(Character::nth(n as u32).position());
                (ax-p[0]).hypot(ay-p[1])>3.5
            });
            (flat&&clear).then_some([p[0],p[1],floor])
        });
        let Some([x,y,z])=place else{log!("ERROR: No clear town spawn for cooperative hero");return false;};
        let script=self.sdf_find_filetype("CPLAYER",SDF_FILE_IS_RUN);
        if script==NULL{return false;}
        self.object.global_spawn_class=admission.class;self.object.global_spawn_team=TEAM_GOOD;self.object.global_spawn_subtype=admission.profile.map_or(0,|p|p.colors[0]);
        let saved_seed=self.random.next_random;
        if let Some(p)=admission.profile{self.random.next_random=u16::from(p.seed);}
        let ptr=self.obj_spawn(CHARACTER,x,y,z,self.sdf_index_get_data(script),MAX_CHARACTER);
        let Some(actor)=Character::from_ptr(ptr)else{self.random.next_random=saved_seed;return false;};
        if let Some(p)=admission.profile{
            self.mem[actor.equip_colors(1)]=p.colors[1];
            self.run_script_function(self.sdf_index_get_data(script),FAST_FUNCTION_MODELSETUP,actor.ptr());
            self.mem.slice_mut(actor.name().ptr(),16).copy_from_slice(&p.name);
            self.random.next_random=saved_seed;
        }
        if self.mem[actor.class()]!=admission.class{log!("ERROR: Cooperative hero class mismatch");self.obj_destroy(actor.ptr());return false;}
        self.object.main_character_reserve_on[actor.number()as usize]=1;
        self.network_reserve_actor(1,actor);true
    }
    pub(crate) fn network_tick_lobby(&mut self){
        if let Some(join)=self.network.pending_join.take(){
            match join.poll(){
                None=>self.network.pending_join=Some(join),
                Some(Ok((stream,admission)))=>{if !self.network_attach_guest(stream,admission){self.network.lobby_error=true;}},
                Some(Err(_))=>self.network.lobby_error=true,
            }
        }
        if self.network.host_peer.is_some(){return;}
        let Some(lobby)=self.network.host_lobby.take()else{return;};
        if let Some((peer,generation))=self.network.accepted_peer{
            if !lobby.disconnected(peer,generation){self.network.host_lobby=Some(lobby);return;}
            self.network.accepted_peer=None;
        }
        if let Some(admitted)=lobby.take_admitted(){
            let peer=admitted.peer;let admission=admitted.admission;
            self.network.accepted_peer=Some((peer,admission.generation));
            if !self.network_prepare_remote_hero(admission)||!self.network_attach_host(admitted.stream,admission){self.network.lobby_error=true;}
        }
        self.network.host_lobby=Some(lobby);
    }

    // The host lobby must already have reserved and spawned the remote hero.
    #[allow(dead_code)]
    pub(super) fn network_attach_host(&mut self,stream:HostStream,admission:Admission)->bool{
        if self.network.host_peer.is_some()||self.network_guest_readonly(){return false;}
        if !self.remote_actor_valid(admission.player){return false;}
        let Ok(worker)=HostWorker::start(stream) else{return false;};
        let Some(permit)=self.network_admit_input(admission) else{return false;};
        if self.network.entity_ids.is_none(){self.network_start_entity_tracking();}
        self.network.world_outbox=None;
        self.network_publish_world_frame();
        self.network.host_peer=Some(HostPeer{worker,permit,last_world:None});
        true
    }
    #[allow(dead_code)]
    pub(super) fn network_attach_guest(&mut self,stream:GuestStream,admission:Admission)->bool{
        if self.network.host_peer.is_some()||self.network.guest_worker.is_some()||admission.player!=1||admission.generation==0{return false;}
        let Ok(worker)=GuestWorker::start(stream)else{return false;};
        self.network.guest_projection=Some(Projection::default());self.network.guest_camera=super::guest_camera::GuestCamera::default();self.network.guest_bag=super::guest_bag_ui::GuestBagUi::default();
        self.network.guest_input_sequence=0;self.network.guest_intent=None;
        self.network.guest_worker=Some(worker);true
    }
    // At the beginning of the host frame, apply only input from its bound peer
    // and replace, rather than pile up, older complete world frames.
    pub(crate) fn network_tick_host(&mut self){
        let Some(mut peer)=self.network.host_peer.take()else{return;};
        if !peer.worker.alive(){
            self.network_cancel_remote_control(peer.permit.player);
            self.network.input_gates[peer.permit.player]=None;
            return;
        }
        for _ in 0..8{let Some(input)=peer.worker.take_intent()else{break;};self.network_receive_native_intent(peer.permit,&input);}
        if let Some(stamp)=self.network_world_stamp(){
            if peer.last_world!=Some(stamp){
                if let Some((manifest,frame))=self.network_world_bytes(){
                    if peer.worker.offer_world(manifest,frame){peer.last_world=Some(stamp);}
                }
            }
        }
        self.network.host_peer=Some(peer);
    }
    pub(crate) fn network_tick_guest(&mut self){
        let Some(worker)=self.network.guest_worker.take()else{return;};
        if !worker.alive(){self.network.guest_intent=None;return;}
        if let Some((manifest,frame))=worker.take_world(){
            if !self.network_receive_guest_frame(&manifest,&frame){
                self.network.guest_intent=None;self.network.lobby_error=true;return;
            }
        }
        self.network_offer_guest_input(&worker);
        self.network.guest_worker=Some(worker);
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    use crate::{network::{private_lobby::{Lobby,BuildIdentity},secure_lobby::{SecureLobby,Invitation,accept_guest,join_guest}},world::test_room::TestRoom};
    use std::{net::{TcpListener,TcpStream,Ipv4Addr,SocketAddrV4},thread,time::{Duration,Instant}};
    #[test]
    fn native_profile_uses_seeded_class_stats_and_appearance_without_touching_host_rng(){
        use crate::network::private_lobby::HeroProfile;
        let profile=HeroProfile::new(73,[16,143],b"Jester").unwrap();
        let mut reference=TestRoom::new();
        reference.random.next_random=u16::from(profile.seed);
        reference.object.global_spawn_class=7;
        let preview=reference.spawn("CPLAYER",[0.,0.],TEAM_GOOD,profile.colors[0]);
        let expected=[reference.mem[preview.hits_max()],reference.mem[preview.mana_max()],reference.mem[preview.strength()],reference.mem[preview.dexterity()],reference.mem[preview.intelligence()]];
        let mut host=TestRoom::new();host.call("MAPGEN.SETUP",&[]);
        let town=host.file("TOWN000",SDF_FILE_IS_SRF)as i32;
        let n=(0..host.map.num_map_room as i32).find(|&i|host.map_get(i,MAP_ROOM_SRF)==Some(town)).unwrap();
        host.call("MAPGEN.SETCURRENTROOM",&[n]);
        for p in 0..4u32{host.mem.set_u16(LOCAL_PLAYER_CHARACTER+p*2,MAX_CHARACTER);}
        let local=host.spawn_player([0.,-8.],0);
        let z=host.room_heightmap_height(host.common.roombuffer,0.,-8.);
        host.mem.set(local.z(),z);
        let rng=host.random.next_random;let local_str=host.mem[local.strength()];
        let admission=Admission{player:1,generation:1,class:7,profile:Some(profile)};
        assert!(host.network_prepare_remote_hero(admission));
        let remote=Character::nth(u32::from(host.mem.u16(LOCAL_PLAYER_CHARACTER+2)));
        assert_eq!(host.mem[remote.class()],7);
        assert_eq!([host.mem[remote.hits_max()],host.mem[remote.mana_max()],host.mem[remote.strength()],host.mem[remote.dexterity()],host.mem[remote.intelligence()]],expected);
        assert_eq!([host.mem[remote.equip_colors(0)],host.mem[remote.equip_colors(1)]],profile.colors);
        assert_eq!(host.mem.slice(remote.name().ptr(),16),&profile.name);
        assert_eq!(host.random.next_random,rng);
        assert_eq!(host.mem[local.strength()],local_str);
        assert!(host.network_prepare_remote_hero(admission));
        assert_eq!(host.mem.u16(LOCAL_PLAYER_CHARACTER+2),remote.number());
    }
    #[test]
    #[ignore="explicit owner permission needed; local TLS only"]
    fn native_game_ticks_with_tls_workers(){
        assert_eq!(std::env::var_os("SOULFU_TEST_LOCAL_COOP").as_deref(),Some(std::ffi::OsStr::new("1")));
        let mut host=TestRoom::new();let mut guest=TestRoom::new();
        let local=host.spawn_player([0.,-8.],0);let remote=host.spawn_player([8.,0.],5);
        host.mem.set_u16(LOCAL_PLAYER_CHARACTER,local.number());host.reserve_remote_for_test(1,remote);
        host.call("MAPGEN.SETUP",&[]);
        let stairs=host.file("TOWNST0",SDF_FILE_IS_SRF)as i32;
        let room=(0..host.map.num_map_room as i32).find(|&i|host.map_get(i,MAP_ROOM_SRF)==Some(stairs)).unwrap();
        host.call("MAPGEN.SETCURRENTROOM",&[room]);
        let identity=BuildIdentity{executable:[1;32],archive:[2;32]};
        let(security,invite)=SecureLobby::new().unwrap();let bytes=invite.encode();
        let listener=TcpListener::bind(SocketAddrV4::new(Ipv4Addr::LOCALHOST,0)).unwrap();
        let addr=listener.local_addr().unwrap();assert!(addr.ip().is_loopback());
        let client=thread::spawn(move||{
            let s=TcpStream::connect_timeout(&addr,Duration::from_secs(2)).unwrap();s.set_nodelay(true).unwrap();
            join_guest(&Invitation::decode(&bytes).unwrap(),identity,s).unwrap()
        });
        let(s,peer)=listener.accept().unwrap();assert!(peer.ip().is_loopback());drop(listener);s.set_nodelay(true).unwrap();
        let(server,_,admission)=accept_guest(&security,&mut Lobby::new(identity),s).unwrap();
        let(client,guest_admission)=client.join().unwrap();assert_eq!(admission,guest_admission);
        assert!(host.network_attach_host(server,admission));assert!(guest.network_attach_guest(client,guest_admission));
        let until=Instant::now()+Duration::from_secs(3);
        while guest.network_guest_focus(1).is_none()&&Instant::now()<until{
            host.network_tick_host();guest.network_tick_guest();thread::sleep(Duration::from_millis(5));
        }
        let start=guest.network_guest_focus(1).expect("initial world");
        guest.input.player_device_type[0]=PLAYER_DEVICE_KEYBOARD;guest.input.mouse_keyboard_profile[0]=true;
        guest.display.map_side_xy=[1.,0.];guest.input.key_down[SCANCODE_D]=true;
        for _ in 0..60{
            guest.network_sample_guest_input();guest.network_tick_guest();host.network_tick_host();
            host.character_local_player_control();host.run(1);host.network_publish_world_frame();
            thread::sleep(Duration::from_millis(16));
        }
        guest.network_tick_guest();
        let end=guest.network_guest_focus(1).unwrap();
        assert_ne!(start,end);assert_eq!(guest.engine.main_game_frame,0);
        assert!(host.network.host_peer.is_some());assert!(guest.network.guest_worker.is_some());
        // Press and let go between transport polls: the host must see one
        // native press then one release, not lose a quick combat input.
        guest.input.key_down[SCANCODE_D]=false;
        // Set up the same native sword fixture used by the combat regressions.
        // The target is damaged only by the real player's input over TLS.
        let [x,y]=[8.,0.];
        host.mem[remote.strength()]=10;
        host.mem[remote.dexterity()]=20;
        host.mem[remote.mana_max()]=20;
        host.mem[remote.mana()]=1;
        host.mem[remote.action()]=ACTION_STAND;
        host.mem[remote.default_action()]=ACTION_STAND;
        host.mem.set(remote.position(),[x,y,0.]);
        host.mem.set(remote.spin(),16384);
        host.mem.set(remote.velocity(),[0.;3]);
        host.mem.set(remote.goto(),[x,y]);
        host.mem.set(remote.frame(),1);
        host.mem.set(remote.reload_right_timer(),0);
        host.mystic.forget(remote.number());
        host.equip(remote,1,144);
        let enemy=host.spawn("CPORC",[x,y+4.],TEAM_MONSTER,0);
        host.mem[enemy.hits()]=100;host.mem[enemy.hits_max()]=100;
        host.mem.set(enemy.owner(),MAX_CHARACTER);
        for kind in 0..7{host.mem[enemy.defense(kind)]=0;}
        let distance=host.mem.get(remote.box_size())+host.mem.get(enemy.box_size())+0.15;
        assert!(distance>2.4&&distance<=3.2);
        host.mem.set(enemy.position(),[x,y+distance,0.]);
        host.mem.set(enemy.velocity(),[0.;3]);
        host.mem.set(enemy.goto(),[x,y+distance]);
        host.mem.set(enemy.ai_timer(),500);
        host.character_bone_frame_all();
        let enemy_id=host.network.entity_ids.as_ref().unwrap().characters[enemy.number()as usize];
        assert_ne!(enemy_id,0);
        // Allow any previous walking sample to settle before the combat tap.
        for _ in 0..8{
            guest.network_sample_guest_input();guest.network_tick_guest();host.network_tick_host();
            host.character_local_player_control();
            thread::sleep(Duration::from_millis(16));
        }
        guest.input.mouse_down[2]=1;guest.input.mouse_pressed[2]=true;
        guest.network_sample_guest_input();
        guest.input.mouse_down[2]=0;guest.input.mouse_pressed[2]=false;
        guest.network_sample_guest_input();
        let mut presses=0;let mut releases=0;
        let mut was_held=false;
        for _ in 0..100{
            guest.network_tick_guest();host.network_tick_host();
            host.character_local_player_control();
            // Native control consumes the transient flags in this very call.
            let held=host.input.player_character_holds[1][1];
            presses+=u32::from(held&&!was_held);releases+=u32::from(!held&&was_held);was_held=held;
            host.run(1);host.network_publish_world_frame();
            guest.network_sample_guest_input();thread::sleep(Duration::from_millis(16));
        }
        assert_eq!((presses,releases),(1,1),"one quick tap survived the real TLS connection");
        let enemy_hp=host.mem[enemy.hits()];
        assert!(enemy_hp<100,"native sword did not damage target");
        assert_eq!(host.mystic_get(remote.number()as i32,1),1,"actual strike repeated");
        let until=Instant::now()+Duration::from_secs(2);
        while guest.network.guest_projection.as_ref().and_then(|p|p.test_actor_health(&guest,enemy_id))!=Some(enemy_hp)&&Instant::now()<until{
            host.network_tick_host();guest.network_tick_guest();thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(guest.network.guest_projection.as_ref().and_then(|p|p.test_actor_health(&guest,enemy_id)),Some(enemy_hp));
        assert_eq!(guest.engine.main_game_frame,0);
        println!("Quick combat tap: one native press/release, target HP 100 -> {enemy_hp}, guest replica matched");
        // A real inventory command from the guest is applied to its own hero
        // and the resulting equipment/bag state returns through the same TLS.
        assert!(guest.network_queue_bag_command(super::super::coop_bag::BagCommand{slot:243,action:8,target:0,expected:144,shop:0}));
        let until=Instant::now()+Duration::from_secs(3);
        while Instant::now()<until{
            guest.network_tick_guest();host.network_tick_host();host.character_local_player_control();
            host.run(1);host.network_publish_world_frame();
            guest.network_sample_guest_input();
            if guest.network_guest_inventory(1).is_some_and(|inv|inv[17]==0&&inv[..16].contains(&144)){break;}
            thread::sleep(Duration::from_millis(16));
        }
        assert_eq!(host.mem.item(remote.weapon(1)),0);
        assert!(guest.network_guest_inventory(1).is_some_and(|inv|inv[17]==0&&inv[..16].contains(&144)));
        println!("TLS inventory: guest unequipped its own sword, synchronized bag to guest");
        // On exit the guest stays readonly. Host releases the input immediately.
        guest.network.guest_worker=None;
        let until=Instant::now()+Duration::from_secs(2);
        while host.network.host_peer.is_some()&&Instant::now()<until{host.network_tick_host();thread::sleep(Duration::from_millis(5));}
        assert!(host.network.host_peer.is_none());assert_eq!(host.input.player_device_xy[1],[0.;2]);
        assert_eq!(host.input.player_character_holds[1],[false;4]);assert!(guest.network_guest_readonly());
        println!("Native engine ticks and TLS workers: {:?} -> {:?}; guest never simulates; disconnect clears remote input",start,end);
    }
    #[test]
    #[ignore="explicit owner permission needed; local TLS only"]
    fn native_private_invite_creates_and_resumes_selected_hero(){
        assert_eq!(std::env::var_os("SOULFU_TEST_LOCAL_COOP").as_deref(),Some(std::ffi::OsStr::new("1")));
        let mut host=TestRoom::new();let mut guest=TestRoom::new();
        host.call("MAPGEN.SETUP",&[]);
        let town=host.file("TOWN000",SDF_FILE_IS_SRF)as i32;
        let n=(0..host.map.num_map_room as i32).find(|&i|host.map_get(i,MAP_ROOM_SRF)==Some(town)).unwrap();
        host.call("MAPGEN.SETCURRENTROOM",&[n]);
        assert_ne!(host.mem[MAP_ROOM_DATA+n as u32*40+13]&MAP_ROOM_FLAG_TOWN,0,"must be the actual safe starting city");
        for p in 0..4u32{host.mem.set_u16(LOCAL_PLAYER_CHARACTER+p*2,MAX_CHARACTER);}
        let local=host.spawn_player([0.,-8.],0);
        let z=host.room_heightmap_height(host.common.roombuffer,0.,-8.);
        host.mem.set(local.z(),z);
        let identity=BuildIdentity{executable:[1;32],archive:[2;32]};
        let listener=TcpListener::bind(SocketAddrV4::new(Ipv4Addr::LOCALHOST,0)).unwrap();
        let addr=listener.local_addr().unwrap();assert!(addr.ip().is_loopback());
        assert!(host.network_open_lobby(listener,addr,identity));
        let invitation=host.network_private_invitation().unwrap().to_owned();
        assert!(!guest.network_join_lobby(&invitation,9,identity));
        let profile=super::super::private_lobby::HeroProfile::new(73,[16,143],b"Rune Knight").unwrap(); guest.network.pending_join=Some(super::super::lobby_worker::PendingJoin::start_profile(&invitation,identity,5,Some(profile)).unwrap());
        let until=Instant::now()+Duration::from_secs(4);
        while guest.network_guest_focus(1).is_none()&&Instant::now()<until{
            host.network_tick_host();host.network_tick_lobby();guest.network_tick_lobby();guest.network_tick_guest();
            if host.network.host_peer.is_some(){host.character_local_player_control();host.run(1);host.network_publish_world_frame();}
            if guest.network.lobby_error{break;}
            thread::sleep(Duration::from_millis(16));
        }
        assert!(!host.network.lobby_error&&!guest.network.lobby_error,"host error={} guest error={} slot={} map={} flags={} local={} pos={:?}",host.network.lobby_error,guest.network.lobby_error,host.mem.u16(LOCAL_PLAYER_CHARACTER+2),host.map.map_current_room,host.mem[MAP_ROOM_DATA+u32::from(host.map.map_current_room)*40+13],host.mem.u16(LOCAL_PLAYER_CHARACTER),host.mem.get(local.position()));
        println!("Host active={} guest active={} snapshot={} remote valid={} remote actor={} guest stamp={:?}",host.network.host_peer.is_some(),guest.network.guest_worker.is_some(),host.network_world_bytes().is_some(),host.remote_actor_valid(1),host.mem.u16(LOCAL_PLAYER_CHARACTER+2),guest.network_guest_stamp());
        assert!(guest.network_guest_focus(1).is_some());
        let n=host.mem.u16(LOCAL_PLAYER_CHARACTER+2);assert!(n<MAX_CHARACTER);
        let hero=Character::nth(u32::from(n));assert_eq!(host.mem[hero.class()],5);assert!(host.mem[hero.hits()]>0);assert_ne!(host.mem.item(hero.weapon(0)),0);assert_ne!(host.model_slot_get_ptr(hero.base_model().ptr()),NULL); assert_eq!(host.mem.slice(hero.name().ptr(),16),&profile.name); assert_eq!(guest.network_guest_stats(1).unwrap().name,profile.name);assert_eq!([host.mem[hero.equip_colors(0)],host.mem[hero.equip_colors(1)]],profile.colors);
        // Exercise a real stock marker and purchase over the authenticated channel.
        host.mem.set(hero.money(),341);
        host.mem.set(local.money(),777);
        for i in 0..16{host.mem.set_item(hero.item(i),0);}
        let [x,y,z]=host.mem.get(hero.position());
        let ps=host.file("PSHOP",SDF_FILE_IS_RUN);
        let marker=Particle::from_ptr(host.obj_spawn(PARTICLE,x,y,z,ps,MAX_PARTICLE)).unwrap();
        host.mem[marker.misc(7)]=0;host.mem.set(marker.flags(),0);
        let until=Instant::now()+Duration::from_secs(3);
        while guest.network_guest_shop(1).is_none()&&Instant::now()<until{
            host.network_tick_host();guest.network_tick_guest();
            host.character_local_player_control();host.run(1);host.network_publish_world_frame();
            thread::sleep(Duration::from_millis(16));
        }
        let (token,stock)=guest.network_guest_shop(1).expect("guest received native shop stock");
        assert_eq!(stock[0],34);
        assert!(guest.network_queue_bag_command(super::super::coop_bag::BagCommand{slot:140,action:0,target:0,expected:34,shop:token}));
        let until=Instant::now()+Duration::from_secs(3);
        while Instant::now()<until{
            guest.network_sample_guest_input();guest.network_tick_guest();host.network_tick_host();
            host.character_local_player_control();host.run(1);host.network_publish_world_frame();
            if guest.network_guest_stats(1).is_some_and(|s|s.gold==321)&&guest.network_guest_inventory(1).is_some_and(|i|i[..16].contains(&34)){break;}
            thread::sleep(Duration::from_millis(16));
        }
        assert_eq!(host.mem.get(hero.money()),321);
        assert_eq!(host.mem.get(local.money()),777);
        assert!(guest.network_guest_inventory(1).is_some_and(|i|i[..16].contains(&34)));
        assert_eq!(guest.network_guest_stats(1).unwrap().gold,321);
        println!("TLS shop: native potion purchased for 20, guest gold and bag synchronized");
        host.obj_destroy(marker.ptr());
        let old_stamp=guest.network_guest_stamp().unwrap();
        let old_pos=[host.mem.get(local.position()),host.mem.get(hero.position())];
        let items: [u16;16]=std::array::from_fn(|i|host.mem.item(hero.item(i as u32)));
        // Hold a real guest command from the old room to verify that a late
        // network packet cannot affect the new room.
        guest.input.player_device_type[0]=PLAYER_DEVICE_KEYBOARD;
        guest.input.mouse_keyboard_profile[0]=true;
        guest.input.key_down[SCANCODE_D]=true;
        guest.network_sample_guest_input();
        let delayed=guest.network_take_guest_intent().unwrap();
        guest.input.key_down[SCANCODE_D]=false;
        let permit=host.network.host_peer.as_ref().unwrap().permit;
        let from=i32::from(host.map.map_current_room);
        let next=(0..5).find_map(|door|{
            let dest=host.map_get(from|(door<<16),MAP_ROOM_NEXT_ROOM)?;
            (dest>=0&&dest<host.map.num_map_room as i32&&dest!=from).then_some(dest)
        }).expect("a genuine next room from the starting town");
        // Invoke the native door transition, not a synthetic map change.
        assert_eq!(host.call("CDOOR.CHANGEROOM",&[next,0]),1);
        assert_eq!(host.map.map_current_room as i32,next);
        assert!(host.remote_actor_valid(1));
        assert!(host.is_alive(local)&&host.is_alive(hero));
        assert_eq!(host.mem.u16(LOCAL_PLAYER_CHARACTER),local.number());
        assert_eq!(host.mem.u16(LOCAL_PLAYER_CHARACTER+2),hero.number());
        assert_eq!(host.mem.get(hero.money()),321);
        assert_eq!(std::array::from_fn::<_,16,_>(|i|host.mem.item(hero.item(i as u32))),items);
        assert!(!host.network_receive_native_intent(permit,&delayed));
        assert_eq!(host.input.player_character_holds[1],[false;4]);
        let until=Instant::now()+Duration::from_secs(4);
        while guest.network_guest_stamp().is_none_or(|(room,_)|i32::from(room)!=next)&&Instant::now()<until{
            host.network_tick_host();host.network_tick_lobby();guest.network_tick_lobby();guest.network_tick_guest();
            if guest.network.lobby_error{break;}
            host.character_local_player_control();host.run(1);host.network_publish_world_frame();
            thread::sleep(Duration::from_millis(16));
        }
        let new_stamp=guest.network_guest_stamp().expect("guest received new room");
        assert_eq!(i32::from(new_stamp.0),next);
        assert!(new_stamp.1>old_stamp.1);
        let new_pos=[host.mem.get(local.position()),host.mem.get(hero.position())];
        assert_ne!(old_pos,new_pos);
        assert!(guest.network_guest_focus(0).is_some()&&guest.network_guest_focus(1).is_some());
        let hud=guest.network_guest_stats(1).expect("authoritative guest HUD");
        assert_eq!((hud.hp,hud.hp_max,hud.mana,hud.mana_max,hud.gold,hud.xp),(host.mem[hero.hits()],host.mem[hero.hits_max()],host.mem[hero.mana()],host.mem[hero.mana_max()],321,host.mem.get(hero.experience())));
        println!("Actual native door through TLS {} -> {}: both heroes transported; old input rejected, inventory and gold retained",from,next);
        guest.network.guest_worker=None;
        let until=Instant::now()+Duration::from_secs(2);
        while host.network.accepted_peer.is_some()&&Instant::now()<until{host.network_tick_host();host.network_tick_lobby();thread::sleep(Duration::from_millis(5));}
        assert!(host.network.accepted_peer.is_none()&&host.network.host_peer.is_none());
        assert!(guest.network_join_lobby(&invitation,0,identity));
        let until=Instant::now()+Duration::from_secs(4);
        while guest.network.guest_worker.is_none()||host.network.host_peer.is_none(){
            assert!(Instant::now()<until,"reconnect timed out");
            host.network_tick_host();host.network_tick_lobby();guest.network_tick_lobby();guest.network_tick_guest();thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(host.mem.u16(LOCAL_PLAYER_CHARACTER+2),n);assert_eq!(host.mem[hero.class()],5);assert_eq!(host.mem.get(hero.money()),321);
        assert!(guest.network_guest_readonly());
        println!("Authenticated lobby created native selected class and reserved its gold and actor on reconnect");
    }

}