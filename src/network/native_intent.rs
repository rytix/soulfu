// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.

//! Native cooperative input. The sender's identity is provided by the eventual
//! authenticated transport; a packet cannot select a player or set its state.
use crate::prelude::*;
use super::coop_bag::BagCommand;
use crate::platform::input::{MAX_KEY,MAX_JOYSTICK,MAX_JOYSTICK_BUTTON};
pub(super) const BYTES:usize=47;
const MAX_JUMP:u64=64;
const TIMEOUT:u32=12;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) struct NativeIntent {
    room:u16,revision:u64,sequence:u64,axes:[i8;2],wheel_aim:[i8;2],pointer_mode:u8,pointer:[i16;2],held:u8,pressed:u8,cancel:bool,bag:Option<BagCommand>,
}
impl NativeIntent {
    fn encode(self)->[u8;BYTES]{
        let mut b=[0;BYTES];b[..4].copy_from_slice(b"SFI7");
        b[4..6].copy_from_slice(&self.room.to_le_bytes());
        b[6..14].copy_from_slice(&self.revision.to_le_bytes());
        b[14..22].copy_from_slice(&self.sequence.to_le_bytes());
        b[22]=self.axes[0] as u8;b[23]=self.axes[1] as u8;b[24]=self.held;b[25]=self.pressed;b[26]=u8::from(self.cancel);if let Some(bag)=self.bag{b[27..40].copy_from_slice(&bag.encode());}b[40]=self.wheel_aim[0]as u8;b[41]=self.wheel_aim[1]as u8;b[42]=self.pointer_mode;b[43..45].copy_from_slice(&self.pointer[0].to_le_bytes());b[45..47].copy_from_slice(&self.pointer[1].to_le_bytes());b
    }
    fn decode(b:&[u8])->Option<Self>{
        if b.len()!=BYTES||b.get(..4)?!=b"SFI7"{return None;}
        let x=Self{room:u16::from_le_bytes(b[4..6].try_into().ok()?),
            revision:u64::from_le_bytes(b[6..14].try_into().ok()?),
            sequence:u64::from_le_bytes(b[14..22].try_into().ok()?),
            axes:[b[22] as i8,b[23] as i8],held:b[24],pressed:b[25],cancel:match b[26]{0=>false,1=>true,_=>return None},bag:BagCommand::decode(b[27..40].try_into().ok()?)?,wheel_aim:[b[40]as i8,b[41]as i8],pointer_mode:b[42],pointer:[i16::from_le_bytes(b[43..45].try_into().ok()?),i16::from_le_bytes(b[45..47].try_into().ok()?)]};
        (x.sequence>0&&x.axes.iter().all(|v|(-1..=1).contains(v))&&x.wheel_aim.iter().all(|v|(-100..=100).contains(v))&&x.pointer_mode<=2&&(x.pointer_mode==1||x.pointer==[0;2])&&(x.held|x.pressed)&!15==0&&(!(x.cancel||x.bag.is_some())||x.axes==[0;2]&&x.wheel_aim==[0;2]&&x.pointer_mode==0&&x.held==0&&x.pressed==0)&&(!x.cancel||x.bag.is_none())).then_some(x)
    }
    // Keep transient press/release gestures until successfully enqueued. A
    // focus cancellation wins until sent; never merge across a room boundary.
    fn merge(mut self,previous:Option<Self>)->Self{
        if let Some(old)=previous.filter(|p|p.room==self.room&&p.revision==self.revision){
            if old.cancel{return old;}
            if !self.cancel{
                if old.bag.is_some(){return old;}
                if self.bag.is_none(){self.pressed|=old.pressed|(old.held&!self.held);}
            }
        }
        self
    }
}
#[derive(Clone,Copy)]
pub(super) struct InputGate {generation:u64,sequence:u64,received:Option<u32>}
impl InputGate {
    pub(super) fn expired(&self,tick:u32)->bool{
        self.received.is_some_and(|last|tick.wrapping_sub(last)>TIMEOUT)
    }
    pub(super) fn cancel(&mut self){self.received=None;}
}
/// Connection handle is allocated locally after authentication, never decoded
/// from an incoming message. Tests use a trusted in-process channel.
#[derive(Clone,Copy)]
pub(crate) struct RemotePermit {pub(super) player:usize,generation:u64}

impl Game {
    pub(super) fn network_admit_input(&mut self,admission:super::private_lobby::Admission)->Option<RemotePermit>{
        let player=admission.player;
        if !self.remote_actor_valid(player)||admission.generation==0{return None;}
        self.network_cancel_remote_control(player);
        self.network.input_gates[player]=Some(InputGate{generation:admission.generation,sequence:0,received:None});
        Some(RemotePermit{player,generation:admission.generation})
    }
    // Only a successfully enqueued sample consumes a sequence number.
    pub(super) fn network_offer_guest_input(&mut self,worker:&super::coop_worker::GuestWorker)->bool{
        let Some(mut pending)=self.network.guest_intent else{return false;};
        if self.network_guest_stamp()!=Some((pending.room,pending.revision)){self.network.guest_intent=None;return false;}
        let Some(next)=self.network.guest_input_sequence.checked_add(1) else{return false;};
        pending.sequence=next;
        if !worker.offer_intent(pending.encode()){return false;}
        self.network.guest_intent=None;self.network.guest_input_sequence=next;true
    }
    #[cfg(test)]
    pub(super) fn network_test_permit(&mut self,player:usize,generation:u64)->RemotePermit{
        assert!(self.remote_actor_valid(player));assert_ne!(generation,0);
        self.network.input_gates[player]=Some(InputGate{generation,sequence:0,received:None});
        RemotePermit{player,generation}
    }

    #[allow(dead_code)]
    pub(crate) fn network_receive_native_intent(&mut self,permit:RemotePermit,bytes:&[u8])->bool {
        let Some(input)=NativeIntent::decode(bytes) else{return false;};
        let player=permit.player;
        if !self.remote_actor_valid(player)||input.room!=self.map.map_current_room||input.revision!=self.network.room_revision {
            return false;
        }
        let Some(gate)=self.network.input_gates.get_mut(player).and_then(Option::as_mut) else{return false;};
        if gate.generation!=permit.generation||input.sequence<=gate.sequence||input.sequence-gate.sequence>MAX_JUMP{return false;}
        gate.sequence=input.sequence;gate.received=Some(self.engine.main_game_frame);
        if input.cancel { self.network_cancel_remote_control(player);return true; }
        if let Some(bag)=input.bag{self.network_cancel_remote_control(player);return self.network_apply_bag_command(player,bag);}
        let slot=self.network.remote_slots[player].as_mut().unwrap();
        slot.axes=input.axes;slot.wheel_aim=input.wheel_aim;slot.pointer_mode=input.pointer_mode;slot.pointer=input.pointer;slot.pulse|=input.pressed|(input.held&!slot.held);slot.held=input.held;true
    }

    /// Sample only physical controls. No game character or ability script runs
    /// on the guest. Translate guest camera-relative movement into world axes.
    pub(crate) fn network_sample_guest_input(&mut self) {
        let Some((room,revision))=self.network_guest_stamp() else{return;};
        if self.network_guest_bag_open(){
            let cancel=!self.input.network_input_focused();
            self.network.guest_intent=Some(NativeIntent{room,revision,sequence:0,axes:[0;2],wheel_aim:[0;2],pointer_mode:0,pointer:[0;2],held:0,pressed:0,cancel,bag:None}.merge(self.network.guest_intent));return;
        }
        let device=self.input.player_device_type[0];
        let bindings=self.input.effective_bindings(0);
        let mut axes=[0.;2];let mut held=0u8;let mut pressed=0u8;
        if device==PLAYER_DEVICE_KEYBOARD {
            let key=|n:usize|self.input.key_down[(bindings[n]%MAX_KEY)as usize];
            axes=[i32::from(key(PLAYER_DEVICE_BUTTON_MOVE_RIGHT))as f32-i32::from(key(PLAYER_DEVICE_BUTTON_MOVE_LEFT))as f32,
                i32::from(key(PLAYER_DEVICE_BUTTON_MOVE_DOWN))as f32-i32::from(key(PLAYER_DEVICE_BUTTON_MOVE_UP))as f32];
            for i in 0..4 {
                let down=match (self.input.mouse_keyboard_profile[0],i){
                    (true,0)=>self.input.mouse_down[0]!=0,(true,1)=>self.input.mouse_down[2]!=0,_=>key(i),
                };
                held|=u8::from(down)<<i;
                let edge=match (self.input.mouse_keyboard_profile[0],i){
                    (true,0)=>self.input.mouse_pressed[0],(true,1)=>self.input.mouse_pressed[2],_=>self.input.key_pressed[(bindings[i]%MAX_KEY)as usize],
                };
                pressed|=u8::from(edge)<<i;
            }
        } else if device>PLAYER_DEVICE_KEYBOARD {
            let j=(usize::from(device)-2)%usize::from(MAX_JOYSTICK);
            axes=[self.input.joystick_position_xy[j][0],self.input.joystick_position_xy[j][1]];
            for i in 0..4{
                if bindings[i]<MAX_JOYSTICK_BUTTON {
                    held|=u8::from(self.input.joystick_button_down[j][usize::from(bindings[i])])<<i;
                    pressed|=u8::from(self.input.joystick_button_pressed[j][usize::from(bindings[i])])<<i;
                }
            }
        }
        let cancel=!self.input.network_input_focused();
        if cancel {axes=[0.;2];held=0;pressed=0;}
                let wheel_aim=if !cancel&&device==PLAYER_DEVICE_KEYBOARD&&axes==[0.;2]&&self.network_guest_ability().is_some_and(|(_,w,_)|w[0]!=0){
            super::guest_ability_ui::mouse_aim([self.input.mouse_x,self.input.mouse_y])
        }else{axes.map(|v|(v.clamp(-1.,1.)*100.).round()as i8)};
        let (pointer_mode,pointer)=if !cancel&&device==PLAYER_DEVICE_KEYBOARD&&self.input.mouse_keyboard_profile[0]{
            if self.network_guest_ability().is_some_and(|(_,w,_)|w[0]!=0){(2,[0;2])}
            else if let Some(point)=self.mouse_floor_target(0){
                if point.iter().all(|v|v.is_finite()&&v.abs()<327.){(1,point.map(|v|(v*100.).round()as i16))}else{(2,[0;2])}
            }else{(2,[0;2])}
        }else{(0,[0;2])};
        let side=self.display.map_side_xy;
        let world=[axes[0]*side[0]-axes[1]*side[1],axes[0]*side[1]+axes[1]*side[0]];
        let axes=world.map(|v|if v>0.25{1}else if v< -0.25{-1}else{0});
        // Sampling may happen faster than the connection sends. Only assign
        // a sequence when the transport consumes the newest input.
        self.network.guest_intent=Some(NativeIntent{room,revision,sequence:0,axes,wheel_aim,pointer_mode,pointer,held,pressed,cancel,bag:None}.merge(self.network.guest_intent));
    }

    pub(super) fn network_cancel_guest_sample(&mut self){
        if let Some((room,revision))=self.network_guest_stamp(){self.network.guest_intent=Some(NativeIntent{room,revision,sequence:0,axes:[0;2],wheel_aim:[0;2],pointer_mode:0,pointer:[0;2],held:0,pressed:0,cancel:true,bag:None});}
    }
    pub(super) fn network_queue_bag_command(&mut self,bag:BagCommand)->bool{
        if !bag.valid()||!self.input.network_input_focused()||self.network.guest_intent.is_some_and(|p|p.bag.is_some()||p.cancel){return false;}
        let Some((room,revision))=self.network_guest_stamp()else{return false;};
        self.network.guest_intent=Some(NativeIntent{room,revision,sequence:0,axes:[0;2],wheel_aim:[0;2],pointer_mode:0,pointer:[0;2],held:0,pressed:0,cancel:false,bag:Some(bag)});true
    }

    #[allow(dead_code)]
    pub(crate) fn network_take_guest_intent(&mut self)->Option<[u8;BYTES]>{
        let mut pending=self.network.guest_intent.take()?;
        if self.network_guest_stamp()!=Some((pending.room,pending.revision)){return None;}
        pending.sequence=self.network.guest_input_sequence.checked_add(1)?;
        self.network.guest_input_sequence=pending.sequence;
        Some(pending.encode())
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::world::test_room::TestRoom;
    #[test]
    fn remote_wheel_direction_is_not_rotated_by_host_or_guest_camera(){
        let mut room=TestRoom::new();
        let local=room.spawn_player([-12.,0.],0);let hero=room.spawn_player([12.,0.],5);
        room.mem.set_u16(LOCAL_PLAYER_CHARACTER,local.number());
        room.reserve_remote_for_test(1,hero);
        let permit=room.network_test_permit(1,1);
        let n=i32::from(hero.number());room.wheel_set(n,0,16);
        let sample=NativeIntent{room:0,revision:0,sequence:1,axes:[-1,0],wheel_aim:[38,-92],pointer_mode:0,pointer:[0;2],held:2,pressed:2,cancel:false,bag:None};
        assert!(room.network_receive_native_intent(permit,&sample.encode()));
        assert_eq!(room.network_remote_control(1),Some(true));
        room.display.map_side_xy=[0.,1.];
        assert!(room.wheel_update(1,hero));
        assert_eq!(room.wheel_get(n,1),2);
        let invalid=NativeIntent{sequence:2,wheel_aim:[101,0],..sample};
        assert!(NativeIntent::decode(&invalid.encode()).is_none());
        room.network_cancel_remote_control(1);
        assert_eq!(room.network_remote_wheel_aim(1),Some([0.;2]));
    }
    #[test]
    fn remote_wizard_can_hold_staff_and_book_with_native_controls(){
        let mut room=TestRoom::new();
        let host=room.spawn_player([-12.,0.],0);let wizard=room.spawn_player([12.,0.],1);
        room.mem.set_u16(LOCAL_PLAYER_CHARACTER,host.number());
        room.reserve_remote_for_test(1,wizard);
        let permit=room.network_test_permit(1,1);
        room.equip(wizard,0,365);room.equip(wizard,1,360);
        let n=i32::from(wizard.number());
        assert!(room.arcane_set(n,2,232));assert!(room.arcane_set(n,10,232));
        room.mem[wizard.hits()]=10;room.mem[wizard.action()]=ACTION_STAND;room.mem[wizard.intelligence()]=50;room.mem[wizard.mana_max()]=50;room.mem[wizard.mana()]=50;
        let mut sequence=0;
        let mut tick=|room:&mut TestRoom,held:u8,aim:[i8;2]|{
            sequence+=1;
            let input=NativeIntent{room:0,revision:0,sequence,axes:[0;2],wheel_aim:aim,pointer_mode:0,pointer:[0;2],held,pressed:0,cancel:false,bag:None};
            assert!(room.network_receive_native_intent(permit,&input.encode()));
            room.character_local_player_control();
            room.run(1);
        };
        for _ in 0..32{tick(&mut room,2,[0;2]);}
        assert_eq!(room.arcane_get(n,5),1,"staff long hold must toggle magical mode");
        tick(&mut room,0,[0;2]);
        assert_eq!(room.arcane_get(n,5),1);
        // Book favorite wheel must open when outside magical mode.
        for _ in 0..32{tick(&mut room,2,[0;2]);}
        tick(&mut room,0,[0;2]);assert_eq!(room.arcane_get(n,5),0);
        for _ in 0..17{tick(&mut room,1,[0,-100]);}
        assert_eq!(room.wheel_get(n,0),5);
        assert_eq!(room.wheel_get(n,1),1);
        tick(&mut room,0,[0,-100]);assert_eq!(room.wheel_get(n,0),0);
        assert_eq!(room.arcane_get(n,15),232);
        assert_eq!(room.input.player_device_type[1],PLAYER_DEVICE_NONE);
    }
    #[test]
    fn remote_pointer_reuses_native_floor_and_never_reads_host_cursor(){
        let mut room=TestRoom::new();
        let local=room.spawn_player([-12.,0.],0);let hero=room.spawn_player([8.,0.],0);
        room.mem.set_u16(LOCAL_PLAYER_CHARACTER,local.number());room.reserve_remote_for_test(1,hero);
        let permit=room.network_test_permit(1,1);
        let input=NativeIntent{room:0,revision:0,sequence:1,axes:[0;2],wheel_aim:[0;2],pointer_mode:1,pointer:[800,500],held:0,pressed:0,cancel:false,bag:None};
        room.set_floor(0.,|x,y|x.abs()<20.&&y.abs()<20.);
        assert!(room.network_receive_native_intent(permit,&input.encode()));
        assert!(room.effective_mouse_profile(1));
        assert_eq!(room.mouse_floor_target(1),Some([8.,5.]));
        room.input.mouse_x=129.;room.input.mouse_y=199.;
        assert_eq!(room.mouse_floor_target(1),Some([8.,5.]));
        let invalid=NativeIntent{sequence:2,pointer:[32767,32767],..input};
        assert!(room.network_receive_native_intent(permit,&invalid.encode()));
        assert_eq!(room.mouse_floor_target(1),None);
        room.network_cancel_remote_control(1);
        assert_eq!(room.mouse_floor_target(1),None);
        assert!(!room.effective_mouse_profile(1));
    }
    #[test]
    fn guest_tap_survives_busy_mailbox_and_cancel_wins(){
        let sample=NativeIntent{room:1,revision:9,sequence:0,axes:[0;2],wheel_aim:[0;2],pointer_mode:0,pointer:[0;2],held:2,pressed:2,cancel:false,bag:None};
        let release=NativeIntent{held:0,pressed:0,..sample};
        let sent=release.merge(Some(sample));
        assert_eq!((sent.held,sent.pressed),(0,2));
        assert_eq!(NativeIntent::decode(&NativeIntent{sequence:1,..sent}.encode()).unwrap().pressed,2);
        let cancel=NativeIntent{cancel:true,held:0,pressed:0,..sample};
        assert_eq!(cancel.merge(Some(sent)),cancel);
        assert_eq!(sample.merge(Some(cancel)),cancel);
        let new_room=NativeIntent{revision:10,..release};
        assert_eq!(new_room.merge(Some(sent)).pressed,0);
        let invalid=NativeIntent{sequence:1,pressed:16,..release};
        assert!(NativeIntent::decode(&invalid.encode()).is_none());
    }
    #[test]
    fn authenticated_guest_bag_uses_native_rules_and_cannot_touch_host(){
        let mut room=TestRoom::new();
        let local=room.spawn_player([-12.,0.],0);let remote=room.spawn_player([12.,0.],0);
        room.mem.set_u16(LOCAL_PLAYER_CHARACTER,local.number());room.reserve_remote_for_test(1,remote);
        let permit=room.network_test_permit(1,1);
        for stat in [remote.strength(),remote.dexterity(),remote.intelligence(),remote.mana(),remote.mana_max()]{room.mem[stat]=50;}
        for i in 0..16{room.mem.set_item(remote.item(i),0);}
        room.mem.set_item(remote.weapon(1),0);room.mem.set_item(remote.item(0),144);
        room.mem.set_item(local.item(0),34);room.mem.set_item(remote.item(1),34);
        let windows=room.object.main_used_window_count;
        let send=|seq,slot,action,target,expected|NativeIntent{room:0,revision:0,sequence:seq,axes:[0;2],wheel_aim:[0;2],pointer_mode:0,pointer:[0;2],held:0,pressed:0,cancel:false,
            bag:Some(BagCommand{slot,action,target,expected,shop:0})}.encode();
        let wrong=send(1,224,4,0,34);assert!(!room.network_receive_native_intent(permit,&wrong));
        assert_eq!(room.mem.item(remote.item(0)),144);
        let equip=send(2,224,4,0,144);
        assert!(room.network_receive_native_intent(permit,&equip),"native equipment action");
        assert_eq!((room.mem.item(remote.item(0)),room.mem.item(remote.weapon(1))),(0,144));
        assert!(!room.network_receive_native_intent(permit,&equip));
        let hostile=send(3,140,2,0,34);assert!(!room.network_receive_native_intent(permit,&hostile));
        assert!(room.network_receive_native_intent(permit,&send(3,243,8,0,144)));
        assert_eq!(room.mem.item(remote.weapon(1)),0);
        assert_eq!(room.mem.item(remote.item(0)),144);
        room.mem[remote.hits_max()]=20;room.mem[remote.hits()]=5;
        assert!(room.network_receive_native_intent(permit,&send(4,225,2,0,34)));
        assert_eq!(room.mem.item(remote.item(1)),0);assert!(room.mem[remote.hits()]>5);
        assert!(room.network_receive_native_intent(permit,&send(5,224,9,239,144)));
        assert_eq!(room.mem.item(remote.item(15)),144);
        assert_eq!(room.mem.item(local.item(0)),34);
        assert_eq!(room.object.main_used_window_count,windows);
        room.mem[remote.stat_points()]=2;room.mem[remote.strength()]=12;
        let old=room.mem[local.strength()];
        let point=send(6,2,11,0,2);assert!(room.network_receive_native_intent(permit,&point));
        assert_eq!((room.mem[remote.strength()],room.mem[remote.stat_points()]),(13,1));
        assert!(!room.network_receive_native_intent(permit,&point));
        assert!(!room.network_receive_native_intent(permit,&send(7,3,11,0,2)));
        assert!(!room.network_receive_native_intent(permit,&send(8,4,11,0,1)),"capped intelligence");
        assert!(room.network_receive_native_intent(permit,&send(9,0,11,0,1)));
        assert_eq!((room.mem[remote.hits_max()],room.mem[remote.stat_points()]),(21,0));
        assert!(!room.network_receive_native_intent(permit,&send(10,2,11,0,1)));
        assert_eq!(room.mem[local.strength()],old);
        println!("Guest bag: native equip/unequip/potion/move, spend points, stale values/replays rejected, host untouched");
    }
    #[test]
    fn native_guest_keyboard_drives_host_and_returns_world_state(){
        let mut host=TestRoom::new();
        let local=host.spawn_player([-12.,-8.],0);
        let remote=host.spawn_player([12.,8.],0);
        host.mem.set_u16(LOCAL_PLAYER_CHARACTER,local.number());
        host.reserve_remote_for_test(1,remote);
        host.network_test_permit(1,1);
        host.call("MAPGEN.SETUP",&[]);
        let entrance=host.file("CELLR000",SDF_FILE_IS_SRF)as i32;
        let n=(0..host.map.num_map_room as i32).find(|&i|host.map_get(i,MAP_ROOM_SRF)==Some(entrance)).unwrap();
        host.call("MAPGEN.SETCURRENTROOM",&[n]);host.obj_setup();
        // Explicit isolated arena space for input, not for campaign coverage.
        let local=host.spawn_player([-10.,-8.],0);
        let remote=host.spawn_player([8.,0.],0);
        host.mem.set_u16(LOCAL_PLAYER_CHARACTER,local.number());
        host.reserve_remote_for_test(1,remote);
        let permit=host.network_test_permit(1,2);
        host.network_track_existing_entities_for_test();
        host.network_publish_world_frame();
        let mut guest=TestRoom::new();
        guest.network.guest_projection=Some(super::super::world_frame_r8::Projection::default());
        let (m,f)=host.network_world_bytes().unwrap();
        assert!(guest.network_receive_guest_frame(m,f));
        guest.input.player_device_type[0]=PLAYER_DEVICE_KEYBOARD;
        guest.input.mouse_keyboard_profile[0]=true;
        guest.display.map_side_xy=[1.,0.];
        guest.input.key_down[SCANCODE_D]=true;
        let start=guest.network_guest_focus(1).unwrap();
        let guest_tick=guest.engine.main_game_frame;
        let mut first=None;
        // Many drawn frames before any transfer must not consume sequence IDs.
        for _ in 0..100{guest.network_sample_guest_input();}
        let first_sample=guest.network_take_guest_intent().unwrap();
        assert_eq!(NativeIntent::decode(&first_sample).unwrap().sequence,1);
        assert!(host.network_receive_native_intent(permit,&first_sample));
        for tick in 0..30{
            guest.network_sample_guest_input();
            let bytes=guest.network_take_guest_intent().unwrap();
            if tick==0{
                first=Some(bytes);
                for n in 0..BYTES{assert!(NativeIntent::decode(&bytes[..n]).is_none());}
                let other=RemotePermit{player:permit.player,generation:permit.generation-1};
                assert!(!host.network_receive_native_intent(other,&bytes));
            }
            assert!(host.network_receive_native_intent(permit,&bytes));
            assert!(!host.network_receive_native_intent(permit,&bytes));
            host.character_local_player_control();
            host.run(1);host.network_publish_world_frame();
            if host.engine.main_game_frame.is_multiple_of(3){
                let(m,f)=host.network_world_bytes().unwrap();assert!(guest.network_receive_guest_frame(m,f));
            }
        }
        let end=guest.network_guest_focus(1).unwrap();
        assert!(end[0]>start[0]+0.5,"host movement must appear in guest world");
        assert_eq!(guest.engine.main_game_frame,guest_tick);
        assert!(!host.network_receive_native_intent(permit,&first.unwrap()));
        // Physical controller input uses its configured binding and camera.
        guest.input.player_device_type[0]=2;
        guest.input.player_device_button[0][0]=5;
        guest.input.joystick_button_down[0][5]=true;
        guest.input.joystick_position_xy[0][0]=-1.;
        guest.network_sample_guest_input();
        let gamepad=guest.network_take_guest_intent().unwrap();
        let decoded=NativeIntent::decode(&gamepad).unwrap();
        assert_eq!((decoded.axes,decoded.held),([-1,0],1));
        assert!(host.network_receive_native_intent(permit,&gamepad));
        host.character_local_player_control();
        // If the transport drops, clear holds without executing a release attack.
        for _ in 0..16{host.character_local_player_control();host.run(1);}
        assert_eq!(host.input.player_device_xy[1],[0.;2]);
        assert_eq!(host.input.player_character_holds[1],[false;4]);
        println!("Native keyboard to host to guest: {:?} -> {:?}, guest ticks 0",start,end);
    }
}