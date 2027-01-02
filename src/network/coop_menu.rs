// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.

//! Private cooperative menu work. Default QA binds only localhost; expensive hashing
//! and joining run off the game thread. Clipboard access is explicit only.
use crate::prelude::*;
use std::{io,net::{Ipv4Addr,SocketAddrV4,TcpListener},path::Path,sync::mpsc::{self,Receiver,TryRecvError},thread};
use super::{lobby_worker::{LobbyAcceptor,PendingJoin},secure_lobby::build_identity,private_lobby::{HeroProfile,BuildIdentity},p2p_transport::{Session as P2pSession,Event as P2pEvent,valid_offer,valid_answer_text},invite_clipboard,direct_endpoint::{DirectEndpoint,direct_enabled,invitation_allowed}};

fn prepare_host(root:&Path,p2p:bool)->io::Result<Prepared>{
    let identity=build_identity(&std::env::current_exe()?,&root.join("datafile.sdf"))?;
    if !p2p { if let Some(endpoint)=DirectEndpoint::from_env()?{
        let listener=TcpListener::bind(endpoint.bind)?;
        if listener.local_addr()?!=endpoint.bind{return Err(io::Error::new(io::ErrorKind::PermissionDenied,"unexpected direct bind"));}
        return Ok(Prepared::Host(LobbyAcceptor::start(listener,endpoint.advertised,identity)?));
    }}
    let listener=TcpListener::bind(SocketAddrV4::new(Ipv4Addr::LOCALHOST,0))?;
    let addr=listener.local_addr()?;
    if !addr.ip().is_loopback(){return Err(io::Error::new(io::ErrorKind::PermissionDenied,"local test only"));}
    let lobby=LobbyAcceptor::start(listener,addr,identity)?;
    if p2p { let session=P2pSession::host(lobby.invitation().to_owned())?;Ok(Prepared::P2pHost(lobby,session)) }else{Ok(Prepared::Host(lobby))}
}
fn prepare_guest(root:&Path,code:&str,class:u8,profile:Option<HeroProfile>)->io::Result<Prepared>{
    let identity=build_identity(&std::env::current_exe()?,&root.join("datafile.sdf"))?;
    if valid_offer(code){return Ok(Prepared::P2pGuest(P2pSession::guest(code.to_owned())?,identity,class,profile));}
    if !invitation_allowed(code,direct_enabled()){return Err(io::Error::new(io::ErrorKind::PermissionDenied,"local test only"));}
    Ok(Prepared::Guest(PendingJoin::start_profile(code,identity,class,profile)?))
}
pub(super) enum Prepared{Host(LobbyAcceptor),Guest(PendingJoin),P2pHost(LobbyAcceptor,P2pSession),P2pGuest(P2pSession,BuildIdentity,u8,Option<HeroProfile>)}
pub(super) struct MenuWork(Receiver<io::Result<Prepared>>);
impl MenuWork{
    fn start(run:impl FnOnce()->io::Result<Prepared>+Send+'static)->io::Result<Self>{
        let(send,receive)=mpsc::sync_channel(1);
        thread::Builder::new().name("soulfu-coop-menu-preparation".into()).spawn(move||{let _=send.try_send(run());})?;
        Ok(Self(receive))
    }
    fn host(p2p:bool)->io::Result<Self>{let root=std::env::current_dir()?;Self::start(move||prepare_host(&root,p2p))}
    fn guest(code:String,class:u8,profile:Option<HeroProfile>)->io::Result<Self>{let root=std::env::current_dir()?;Self::start(move||prepare_guest(&root,&code,class,profile))}
    fn poll(&self)->Option<io::Result<Prepared>>{
        match self.0.try_recv(){Ok(result)=>Some(result),Err(TryRecvError::Empty)=>None,Err(TryRecvError::Disconnected)=>Some(Err(io::Error::other("private connection preparation ended")))}
    }
}
fn invite_character(key:u8)->bool{key.is_ascii_alphanumeric()||matches!(key,b'-'|b'_')}
#[derive(Default)]
pub(super) struct MenuSession{
    pub(super) armed:bool,
    work:Option<MenuWork>,
    code:Option<String>, draft:String, selecting:bool,
    copied:bool, customizing:bool, initial_class:u8,
    failed:bool,
    p2p_mode:bool, p2p_host:bool, p2p:Option<P2pSession>, p2p_out:Option<String>,
    p2p_profile:Option<(BuildIdentity,u8,Option<HeroProfile>)>, answer_editing:bool, answer_failed:bool,
    p2p_connecting:bool,
}
impl Game{
    /// Subcommand values are intentionally separate from old network scripts.
    pub(crate) fn network_coop_menu_set(&mut self,command:i32,value:i32)->bool{
        match command{
            100=>{
                if self.network.host_lobby.is_some()||self.network_guest_readonly()||self.network.menu.work.is_some()||self.network.pending_join.is_some()||self.network.menu.p2p.is_some(){return false;}
                let p2p=self.network.menu.p2p_mode;self.network.menu=MenuSession::default();self.network.menu.p2p_mode=p2p;self.network.menu.armed=true;true
            },
            // Explicit paste button: never poll clipboard automatically.
            101=>{
                if self.network.host_lobby.is_some()||self.network.menu.work.is_some()||self.network.pending_join.is_some()||self.network.menu.p2p.is_some(){return false;}
                let Ok(code)=invite_clipboard::paste()else{self.network.menu.failed=true;return false;};
                self.network_accept_pasted_code(&code)
            },
            // Join with the selected class only after parsing a pasted code.
            102=>{
                if !(0..=8).contains(&value)||self.network.host_lobby.is_some()||self.network.menu.work.is_some()||self.network.pending_join.is_some()||self.network.menu.p2p.is_some()||self.network.guest_worker.is_some(){return false;}
                let Some(code)=self.network.menu.code.clone()else{self.network.menu.failed=true;return false;};
                let Ok(work)=MenuWork::guest(code,value as u8,None)else{self.network.menu.failed=true;return false;};
                self.network.menu.failed=false;self.network.menu.work=Some(work);true
            },
            103=>{self.network_reset_coop();true},
            // Explicit copy button: the credential never enters game scripts or logs.
            104=>{
                let Some(lobby)=self.network.host_lobby.as_ref()else{return false;};
                if self.network.menu.p2p_host&&self.network.menu.p2p.is_none(){
                    match P2pSession::host(lobby.invitation().to_owned()){
                        Ok(s)=>{self.network.menu.p2p=Some(s);self.network.menu.p2p_out=None;self.network.menu.failed=false;self.network.menu.copied=false;return true;},
                        Err(_)=>{self.network.menu.failed=true;return false;}
                    }
                }
                let code=if self.network.menu.p2p_host{let Some(c)=self.network.menu.p2p_out.as_deref()else{return false;};c}else{lobby.invitation()};
                if invite_clipboard::copy(code).is_err(){self.network.menu.failed=true;return false;}
                self.network.menu.copied=true;self.network.menu.failed=false;true
            },
            // Native editable invitation field. This is drawn only by WCOOP.
            105=>{self.window_coop_invite_field(value as Ptr);true},
            106=>{
                if !(0..=8).contains(&value)||self.network.host_lobby.is_some()||self.network.menu.work.is_some()||self.network.pending_join.is_some()||self.network.menu.p2p.is_some()||self.network.guest_worker.is_some()||self.network.menu.code.is_none(){
                    self.network.menu.failed=true;return false;
                }
                self.network.menu.initial_class=value as u8;self.network.menu.customizing=true;self.network.menu.failed=false;true
            },
            109=>{self.network.menu.customizing=false;self.network.menu.failed=false;true},
            // Optional native Internet mode, distinct from local or manual direct mode.
            110=>{if self.network.host_lobby.is_some()||self.network.menu.work.is_some()||self.network.pending_join.is_some()||self.network.menu.p2p.is_some(){return false;}self.network.menu.p2p_mode=!self.network.menu.p2p_mode;true},
            111=>{if self.network.menu.p2p_host{return false;}let Some(c)=self.network.menu.p2p_out.as_deref()else{return false;};let ok=invite_clipboard::copy(c).is_ok();self.network.menu.copied=ok;ok},
            112=>{if !self.network.menu.p2p_host||self.network.menu.p2p_out.is_none()||self.network.menu.p2p_connecting{return false;}self.network.menu.answer_editing=true;self.network.menu.answer_failed=false;self.network.menu.draft.clear();self.network.menu.selecting=false;true},
            113=>{if !self.network.menu.answer_editing||!valid_answer_text(&self.network.menu.draft){self.network.menu.answer_failed=true;return false;}let Some(session)=self.network.menu.p2p.as_ref()else{return false;};if !session.submit_answer(self.network.menu.draft.clone()){self.network.menu.answer_failed=true;return false;}self.network.menu.p2p_connecting=true;self.network.menu.answer_failed=false;true},
            114=>{self.network.menu.answer_editing=false;self.network.menu.draft.clear();self.network.menu.selecting=false;true},
            _=>false,
        }
    }
    pub(crate) fn network_coop_submit_profile(&mut self,packed:i32,name:Ptr)->bool{
        if !self.network.menu.customizing||self.network.menu.work.is_some()||self.network.pending_join.is_some()||self.network.menu.p2p.is_some()||self.network.guest_worker.is_some()||self.network.host_lobby.is_some(){return false;}
        let Some(win)=Window::from_ptr(self.script.current_object_data)else{return false;};
        // Only the 16-byte native name of the character creation window.
        if name!=win.character_name().ptr(){return false;}
        let bytes=self.mem.slice(name,16);let Some(end)=bytes.iter().position(|&b|b==0)else{return false;};
        let [class,seed,c0,c1]=packed.to_le_bytes();
        let Some(profile)=HeroProfile::new(seed,[c0,c1],&bytes[..end])else{self.network.menu.failed=true;return false;};
        if class>8{self.network.menu.failed=true;return false;}
        let Some(code)=self.network.menu.code.clone()else{self.network.menu.failed=true;return false;};
        let Ok(work)=MenuWork::guest(code,class,Some(profile))else{self.network.menu.failed=true;return false;};
        self.network.menu.customizing=false;self.network.menu.failed=false;self.network.menu.work=Some(work);true
    }
    fn update_invite_draft(&mut self){
        if self.network.menu.answer_editing{self.network.menu.answer_failed=false;return;}
        let p2p=valid_offer(&self.network.menu.draft);
        self.network.menu.code=(p2p||invitation_allowed(&self.network.menu.draft,direct_enabled())).then(||self.network.menu.draft.clone());
        if p2p{self.network.menu.p2p_mode=true;}
        self.network.menu.failed=false;
    }
    fn network_accept_pasted_code(&mut self,code:&str)->bool{
        let code=code.trim();
        if code.len()>super::compact_invite::MAX_CODE||!code.bytes().all(invite_character){
            self.network.menu.failed=true;return false;
        }
        self.network.menu.draft=code.to_owned();self.network.menu.selecting=false;self.update_invite_draft();
        if self.network.menu.answer_editing{valid_answer_text(&self.network.menu.draft)}else{self.network.menu.code.is_some()}
    }
    pub(crate) fn network_invite_draft(&self)->&str{&self.network.menu.draft}
    pub(crate) fn network_invite_select_all(&mut self){self.network.menu.selecting=true;}
    pub(crate) fn network_invite_unselect(&mut self){self.network.menu.selecting=false;}
    pub(crate) fn network_invite_paste(&mut self){
        match invite_clipboard::paste(){Ok(code)=>{self.network_accept_pasted_code(&code);},Err(_)=>self.network.menu.failed=true}
    }
    pub(crate) fn network_invite_key(&mut self,key:u8){
        if key==8||key==127||invite_character(key){
            if self.network.menu.selecting{self.network.menu.draft.clear();self.network.menu.selecting=false;}
            else if key==8||key==127{self.network.menu.draft.pop();}
            if invite_character(key)&&self.network.menu.draft.len()<super::compact_invite::MAX_CODE{self.network.menu.draft.push(char::from(key));}
            self.update_invite_draft();
        }
    }
    pub(crate) fn network_coop_menu_get(&self,query:i32)->i32{
        match query{
            100=>{
                if self.network.menu.failed||self.network.lobby_error{return 4;}
                if self.network_guest_readonly(){return if self.network.guest_worker.is_some(){6}else{7};}
                if self.network.host_peer.is_some(){return 3;}
                if self.network.host_lobby.is_some(){return 2;}
                if self.network.pending_join.is_some()||self.network.menu.p2p.is_some(){return 5;}
                if self.network.menu.armed||self.network.menu.work.is_some(){return 1;}
                0
            },
            101=>i32::from(self.network.menu.code.is_some()),
            102=>if self.network.menu.p2p_host{self.network.menu.p2p_out.as_ref().map_or(0,|c|c.len()as i32)}else{self.network.host_lobby.as_ref().map_or(0,|lobby|lobby.invitation().len()as i32)},
            103=>i32::from(self.network.menu.copied), 104=>i32::from(direct_enabled()), 106=>i32::from(self.network.menu.customizing),107=>i32::from(self.network.menu.initial_class),
            110=>i32::from(self.network.menu.p2p_mode),
            111=>i32::from(!self.network.menu.p2p_host&&self.network.menu.p2p_out.is_some()),
            112=>i32::from(self.network.menu.p2p_host&&self.network.menu.p2p_out.is_some()&&!self.network.menu.p2p_connecting),
            113=>i32::from(self.network.menu.answer_editing&&valid_answer_text(&self.network.menu.draft)),
            114=>i32::from(self.network.menu.answer_failed),
            115=>i32::from(self.network.menu.p2p_connecting),
            116=>i32::from(self.network.menu.p2p_host&&self.network.menu.p2p.is_none()),
            _=>0,
        }
    }
    fn network_host_ready(&self)->bool{
        // native SYS_STARTGAME sets play_game_active. The legacy
        // main_game_active flag is never set in the Rust engine.
        let room=self.map.map_current_room;let local=self.mem.u16(LOCAL_PLAYER_CHARACTER);
        self.network.menu.armed&&self.engine.play_game_active&&
            room<self.map.num_map_room&&self.mem[MAP_ROOM_DATA+u32::from(room)*40+13]&MAP_ROOM_FLAG_TOWN!=0&&
            local<MAX_CHARACTER&&self.object.main_character_on[usize::from(local)]!=0&&
            self.mem[Character::nth(u32::from(local)).hits()]>0
    }
    pub(crate) fn network_tick_coop_menu(&mut self){
        if self.network_host_ready(){
            self.network.menu.armed=false;
            match MenuWork::host(self.network.menu.p2p_mode){Ok(work)=>self.network.menu.work=Some(work),Err(_)=>self.network.menu.failed=true}
        }
        if let Some(work)=self.network.menu.work.take(){
            match work.poll(){
                None=>self.network.menu.work=Some(work),
                Some(Ok(Prepared::Host(lobby)))=>self.network.host_lobby=Some(lobby),
                Some(Ok(Prepared::Guest(join)))=>self.network.pending_join=Some(join),
                Some(Ok(Prepared::P2pHost(lobby,session)))=>{self.network.host_lobby=Some(lobby);self.network.menu.p2p_host=true;self.network.menu.p2p=Some(session);},
                Some(Ok(Prepared::P2pGuest(session,identity,class,profile)))=>{self.network.menu.p2p_host=false;self.network.menu.p2p_mode=true;self.network.menu.p2p_profile=Some((identity,class,profile));self.network.menu.p2p=Some(session);},
                Some(Err(_))=>self.network.menu.failed=true,
            }
        }
        self.network_tick_p2p();
    }
    fn network_tick_p2p(&mut self){
        let Some(session)=self.network.menu.p2p.take()else{return;};
        let mut closed=false;
        while let Some(event)=session.poll(){match event{
            P2pEvent::Offer(code)|P2pEvent::Answer(code)=>{self.network.menu.p2p_out=Some(code);self.network.menu.copied=false;self.network.menu.p2p_connecting=false;},
            P2pEvent::InvalidAnswer=>{self.network.menu.answer_failed=true;self.network.menu.p2p_connecting=false;},
            P2pEvent::InnerReady(code)=>{if let Some((identity,class,profile))=self.network.menu.p2p_profile.take(){match PendingJoin::start_profile(&code,identity,class,profile){Ok(j)=>self.network.pending_join=Some(j),Err(_)=>{self.network.menu.failed=true;closed=true;}}}else{self.network.menu.failed=true;closed=true;}},
            P2pEvent::Connected=>{self.network.menu.p2p_out=None;self.network.menu.p2p_connecting=true;self.network.menu.answer_editing=false;},
            P2pEvent::Failed=>{self.network.menu.failed=true;closed=true;},
            P2pEvent::Ended=>{closed=true;},
        }}
        if !closed&&session.alive(){self.network.menu.p2p=Some(session);}else{self.network.menu.p2p_out=None;self.network.menu.p2p_profile=None;self.network.menu.p2p_connecting=false;self.network.menu.answer_editing=false;if self.network.menu.p2p_host&&self.network.host_peer.is_none(){self.network.menu.copied=false;}}
    }
    pub(crate) fn network_reset_coop(&mut self){
        self.network.host_peer=None;self.network.guest_worker=None;self.network.host_lobby=None;self.network.pending_join=None;
        self.network.accepted_peer=None;self.network.lobby_error=false;self.network.menu=MenuSession::default();
        self.network.guest_projection=None;self.network.guest_camera=super::guest_camera::GuestCamera::default();self.network.guest_bag=super::guest_bag_ui::GuestBagUi::default();self.network.remote_shop=None;self.network.guest_intent=None;self.network.guest_input_sequence=0;
        self.network.world_outbox=None;self.network.entity_ids=None;
        for p in 0..MAX_LOCAL_PLAYER as usize{
            if self.network.has_remote_slot(p){
                self.network_cancel_remote_control(p);
                self.network.remote_slots[p]=None;self.network.input_gates[p]=None;
                self.mem.set_u16(LOCAL_PLAYER_CHARACTER+2*p as u32,MAX_CHARACTER);
            }
        }
    }
    pub(crate) fn network_exit_guest(&mut self){
        if !self.network_guest_readonly(){return;}
        self.network_reset_coop();
        self.obj_setup();
        self.engine.play_game_active=false;self.engine.main_game_active=false;self.engine.pause_active=0;
        for p in 0..MAX_LOCAL_PLAYER as u32{self.mem.set_u16(LOCAL_PLAYER_CHARACTER+2*p,MAX_CHARACTER);}
        let script=self.sdf_find_filetype("WMAIN",SDF_FILE_IS_RUN);
        if script!=NULL{self.obj_spawn(WINDOW,200.,150.,1.,self.sdf_index_get_data(script),MAX_WINDOW as u16);}
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::world::test_room::TestRoom;
    #[test]
    fn real_started_town_arms_lobby_without_unused_legacy_flag(){
        let mut room=TestRoom::new();
        room.call("MAPGEN.SETUP",&[]);
        let town=room.file("TOWN000",SDF_FILE_IS_SRF)as i32;
        let n=(0..room.map.num_map_room as i32).find(|&i|room.map_get(i,MAP_ROOM_SRF)==Some(town)).unwrap();
        room.call("MAPGEN.SETCURRENTROOM",&[n]);
        room.mem.set_u16(LOCAL_PLAYER_CHARACTER,MAX_CHARACTER);
        assert!(room.network_coop_menu_set(100,0));
        assert!(!room.network_host_ready());
        room.start_game();assert!(!room.network_host_ready());
        let hero=room.spawn_player([0.,-8.],0);
        assert!(!room.engine.main_game_active);
        assert!(room.network_host_ready());
        room.mem[hero.hits()]=0;assert!(!room.network_host_ready());
    }
    #[test]
    fn native_guest_creation_preview_does_not_start_local_campaign(){
        let mut room=TestRoom::new();room.call("MAPGEN.SETUP",&[]);
        room.call("MAPGEN.SETCURRENTROOM",&[0]);
        let code=super::super::compact_invite::format("127.0.0.1:42773".parse().unwrap(),&[1;48]).unwrap();
        assert!(room.network_accept_pasted_code(&code));
        assert!(room.network_coop_menu_set(106,7));
        let run=room.file("WSPAWN",SDF_FILE_IS_RUN);
        let win=Window::from_ptr(room.obj_spawn(WINDOW,100.,80.,0.,run,MAX_WINDOW as u16)).unwrap();
        assert_eq!(room.mem.get(win.stat(13))>>8,7);
        assert!(!room.mem.cstr(win.character_name().ptr()).is_empty());
        assert!(!room.engine.play_game_active);
        assert!(room.network.menu.customizing);
        assert!(room.network_coop_menu_set(109,0));
        assert!(!room.network.menu.customizing);assert_eq!(room.network_coop_menu_get(101),1);
    }
    #[test]
    fn editable_invite_field_is_bounded_and_requires_valid_code(){
        let mut room=Game::default();
        let code=super::super::compact_invite::format("127.0.0.1:42773".parse().unwrap(),&[1;48]).unwrap();
        for &key in code.as_bytes(){room.network_invite_key(key);}
        assert_eq!(room.network_invite_draft(),code);
        assert_eq!(room.network_coop_menu_get(101),1);
        room.network_invite_key(8);assert_eq!(room.network_coop_menu_get(101),0);
        room.network_invite_key(*code.as_bytes().last().unwrap());
        assert_eq!(room.network_coop_menu_get(101),1);
        room.network_invite_select_all();room.network_invite_key(b'A');
        assert_eq!(room.network_invite_draft(),"A");
        for _ in 0..256{room.network_invite_key(b'x');}
        assert_eq!(room.network_invite_draft().len(),super::super::compact_invite::MAX_CODE);
        room.network_invite_key(b' ');assert_eq!(room.network_invite_draft().len(),super::super::compact_invite::MAX_CODE);
    }
}
