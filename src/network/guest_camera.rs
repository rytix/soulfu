// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.

//! Guest camera is entirely local. No camera command changes host gameplay.
use crate::prelude::*;
use crate::graphics::camera::{Camera,Goal};
use crate::platform::input::MAX_JOYSTICK_BUTTON;

pub(super) struct GuestCamera{
    camera:Camera,
    room:Option<(u16,u64)>,
    room_yaw:Option<u16>,
    anchor:Option<[f32;2]>,
}
impl Default for GuestCamera{
    fn default()->Self{Self{camera:Camera{turn:[32000,MIN_CAMERA_Y],turn_add:[0;2],distance:30.,wanted_distance:30.,target:[0.;3]},room:None,room_yaw:None,anchor:None}}
}
impl GuestCamera{
    fn follow(&mut self,stamp:(u16,u64),reference:[u16;3],target:[f32;3],elapsed:u32)->Camera{
        if self.room!=Some(stamp){
            self.camera.target=target;
            // Match the native host's view on first room, but only apply the
            // native door rotation delta thereafter. Guest controls stay local.
            if let Some(previous)=self.room_yaw {
                self.camera.turn[0]=self.camera.turn[0].wrapping_add(reference[0].wrapping_sub(previous));
            } else {
                self.camera.turn=[reference[0],reference[1].clamp(MIN_CAMERA_Y,MAX_CAMERA_Y)];
                let zoom=(f32::from(reference[2])/100.).clamp(MIN_CAMERA_DISTANCE,MAX_CAMERA_DISTANCE);
                self.camera.distance=zoom;self.camera.wanted_distance=zoom;
            }
            self.room_yaw=Some(reference[0]);
            self.camera.turn_add=[0;2];
            self.anchor=None;
            self.room=Some(stamp);
        }
        self.camera.follow(Goal{place:target,extra_distance:0.},((elapsed/16).saturating_sub(1)).min(3)as u16,[0.78,0.88]);
        self.camera
    }
    fn drag(&mut self,pos:[f32;2],down:bool,focused:bool)->Option<[f32;2]>{
        if !down||!focused||!pos.iter().all(|x|x.is_finite()){
            self.anchor=None;return None;
        }
        let Some(anchor)=self.anchor else{self.anchor=Some(pos);return None;};
        let delta=[(pos[0]-anchor[0]).clamp(-60.,60.),(anchor[1]-pos[1]).clamp(-60.,60.)];
        self.camera.rotate(delta);
        Some(anchor)
    }
    fn buttons(&mut self,[nearer,farther,left,right]:[bool;4],elapsed:u32){
        let frames=(elapsed as f32/16.).clamp(0.,4.);
        self.camera.zoom(CAMERA_ZOOM_RATE*frames*(i32::from(farther)-i32::from(nearer))as f32);
        self.camera.rotate([3.*frames*(i32::from(left)-i32::from(right))as f32,0.]);
    }
}
impl Game{
    pub(crate) fn network_note_room_camera_turn(&mut self,by:u16){
        if self.network.entity_ids.is_some() && !self.network_guest_readonly(){
            self.network.camera_reference[0]=self.network.camera_reference[0].wrapping_add(by);
        }
    }
    pub(crate) fn network_guest_camera_scroll(&mut self,lines:f32){
        if lines.is_finite(){self.network.guest_camera.camera.zoom(-2.*CAMERA_ZOOM_RATE*lines.clamp(-8.,8.));}
    }
    pub(crate) fn network_guest_camera(&mut self,mut target:[f32;3])->Option<Camera>{
        let stamp=self.network_guest_stamp()?;
        let reference=self.network_guest_camera_reference()?;
        target[2]+=4.;
        Some(self.network.guest_camera.follow(stamp,reference,target,self.common.timer_end_length.min(64)))
    }
    pub(crate) fn network_guest_camera_controls(&mut self){
        let focus=self.input.network_input_focused();
        let wheel=self.network_guest_ability().is_some_and(|(_,w,_)|w[0]>0);
        let pos=[self.input.mouse_x,self.input.mouse_y];
        let keyboard=self.input.player_device_type[0]==PLAYER_DEVICE_KEYBOARD;
        let down=keyboard&&self.input.mouse_down[1]!=0&&!wheel;
        self.input.mouse_camera_active=down&&focus;
        if let Some([x,y])=self.network.guest_camera.drag(pos,down,focus){
            self.warp_mouse(x,y);self.input.mouse_x=x;self.input.mouse_y=y;
        }
        if !focus||wheel{return;}
        let ways=if keyboard{
            let k=|n| self.input.key_down[n];
            [k(SCANCODE_KP_PLUS)||k(SCANCODE_EQUALS),k(SCANCODE_KP_MINUS)||k(SCANCODE_MINUS),k(SCANCODE_KP_7)||(self.input.mouse_keyboard_profile[0]&&k(SCANCODE_Q)),k(SCANCODE_KP_9)||(self.input.mouse_keyboard_profile[0]&&k(SCANCODE_E))]
        }else if self.input.player_device_type[0]>=PLAYER_DEVICE_JOYSTICK_1{
            let joy=usize::from(self.input.player_device_type[0]-PLAYER_DEVICE_JOYSTICK_1);
            if joy>=self.input.joystick_button_down.len(){return;}
            [PLAYER_DEVICE_BUTTON_MOVE_UP,PLAYER_DEVICE_BUTTON_MOVE_DOWN,PLAYER_DEVICE_BUTTON_MOVE_LEFT,PLAYER_DEVICE_BUTTON_MOVE_RIGHT].map(|way|{
                let b=self.input.player_device_button[0][way];
                b<MAX_JOYSTICK_BUTTON&&self.input.joystick_button_down[joy][usize::from(b)]
            })
        }else{return;};
        self.network.guest_camera.buttons(ways,self.common.timer_end_length.min(64));
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn guest_camera_keeps_local_orientation_and_snaps_on_room_change(){
        let mut c=GuestCamera::default();let reference=[12000,8000,3500];let first=c.follow((1,0),reference,[1.,2.,3.],16);
        assert_eq!(first.target,[1.,2.,3.]);assert_eq!(first.turn,[12000,8000]);assert_eq!(first.distance,35.);
        assert!(c.drag([100.,100.],false,true).is_none());
        assert!(c.drag([100.,100.],true,true).is_none());
        assert_eq!(c.drag([120.,90.],true,true),Some([100.,100.]));
        let turned=c.follow((1,0),reference,[1.,2.,3.],16);assert_ne!(turned.turn,first.turn);
        assert!(c.drag([120.,90.],true,false).is_none());
        assert!(c.drag([500.,500.],true,true).is_none());
        let next=c.follow((2,1),[28400,8000,3500],[20.,-30.,7.],16);
        assert_eq!(next.target,[20.,-30.,7.]);assert_eq!(next.turn,[turned.turn[0].wrapping_add(16400),turned.turn[1]]);
        assert_eq!(c.anchor,None);
    }
}
