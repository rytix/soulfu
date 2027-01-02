// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.

//! Read-only guest inventory. Only a validated slot/action request leaves the guest.
use crate::prelude::*;
use crate::platform::input::{MAX_KEY,MAX_JOYSTICK_BUTTON};
use crate::script::system::{SYS_ITEMREGISTRYICON,SYS_ITEMREGISTRYNAME,SYS_ITEMREGISTRYPRICE};
use super::coop_bag::BagCommand;

const SLOT_COUNT:usize=23;
const ACTION_COUNT:usize=8;
fn slot(i:usize)->u8{if i<16{224+i as u8}else{242+(i-16)as u8}}
#[derive(Default)]
pub(super) struct GuestBagUi{
    open:bool,selected:usize,action:Option<usize>,moving:Option<(u8,u16)>,room:Option<(u16,u64)>,stick:[i8;2],shop:u64,stock:[u16;6],shelf:u8,selling:Option<(u8,u16)>,points:u8,
}
impl GuestBagUi{
    // Shop proximity changes the catalogue, not whether the player opened the bag.
    fn sync_shop(&mut self,stamp:(u16,u64),token:u64,stock:[u16;6],shelf:u8)->bool{
        if self.shop!=token{
            let open=self.open;
            *self=Self{open,room:Some(stamp),shop:token,stock,shelf,selected:if open&&token!=0{SLOT_COUNT}else{0},..Self::default()};
            return open;
        }
        if self.stock!=stock{self.action=None;}
        self.stock=stock;self.shelf=shelf;false
    }
    fn toggle(&mut self,stamp:(u16,u64),token:u64,stock:[u16;6],shelf:u8){
        let open=!self.open;
        *self=Self{open,room:Some(stamp),shop:token,stock,shelf,selected:if open&&token!=0{SLOT_COUNT}else{0},..Self::default()};
    }
    fn back(&mut self){
        if self.selling.take().is_some(){return;} if self.moving.take().is_some(){return;}
        if self.action.take().is_none(){self.open=false;}
    }
    fn move_selection(&mut self,delta:i32){
        if let Some(a)=self.action.as_mut(){*a=(*a as i32+delta.signum()).rem_euclid(if self.shop==0&&self.selected==SLOT_COUNT{5}else if self.selected>=SLOT_COUNT{if self.shelf!=0{2}else{1}}else if self.shop!=0{9}else{8})as usize;}
        else{self.selected=(self.selected as i32+delta).rem_euclid((SLOT_COUNT+if self.shop!=0{6}else{1})as i32)as usize;}
    }
    fn is_status(&self)->bool{self.shop==0&&self.selected==SLOT_COUNT}
    fn area_status(origin:[f32;2])->[f32;4]{let [x,y]=origin;[x+111.,y+158.,x+217.,y+175.]}
    fn pick_slot(&mut self,items:[u16;SLOT_COUNT])->Option<BagCommand>{
        if self.is_status(){self.moving=None;self.action=Some(0);return None;}
                if self.selected>=SLOT_COUNT{
            self.moving=None;
            if self.shop!=0&&(self.stock[self.selected-SLOT_COUNT]!=0||self.shelf!=0){self.action=Some(0);}
            return None;
        }
        let target=slot(self.selected);
        if let Some((source,expected))=self.moving.take(){
            let cmd=BagCommand{slot:source,action:9,target,expected,shop:0};
            return cmd.valid().then_some(cmd);
        }
        if items[self.selected]!=0{self.action=Some(0);}
        None
    }
    fn pick_action(&mut self,items:[u16;SLOT_COUNT])->Option<BagCommand>{
                let index=self.action.take()?;
        if self.is_status(){
            self.action=Some(index);
            let cmd=BagCommand{slot:index as u8,action:11,target:0,expected:u16::from(self.points),shop:0};
            return cmd.valid().then_some(cmd);
        }
        if self.selected>=SLOT_COUNT{
            if index==1&&self.shelf!=0{
                let cmd=BagCommand{slot:140,action:10,target:0,expected:self.stock[0],shop:self.shop};
                return cmd.valid().then_some(cmd);
            }
            let i=self.selected-SLOT_COUNT;
            let cmd=BagCommand{slot:140+i as u8,action:0,target:0,expected:self.stock[i],shop:self.shop};
            return cmd.valid().then_some(cmd);
        }
        if index==8{
            if self.shop!=0&&items[self.selected]!=0{
                self.selling=Some((slot(self.selected),items[self.selected]));
            }
            return None;
        }
        let action=index as u8+2;
        let source=slot(self.selected);let expected=items[self.selected];
        if action==9{
            if self.selected<16&&expected!=0{self.moving=Some((source,expected));}
            return None;
        }
        let cmd=BagCommand{slot:source,action,target:0,expected,shop:0};
        cmd.valid().then_some(cmd)
    }
    fn confirm_sale(&mut self,items:[u16;SLOT_COUNT])->Option<BagCommand>{
        let (source,expected)=self.selling.take()?;
        let i=(0..SLOT_COUNT).find(|&i|slot(i)==source)?;
        let cmd=BagCommand{slot:source,action:1,target:0,expected,shop:self.shop};
        (items[i]==expected&&cmd.valid()).then_some(cmd)
    }
    fn area_stock(origin:[f32;2],i:usize)->[f32;4]{
        let x=origin[0]+8.+35.*i as f32;let y=origin[1]-34.;
        [x,y,x+32.,y+24.]
    }
    fn area_slot(origin:[f32;2],i:usize)->[f32;4]{
        let (idx,row)=if i<16{(i,i/4)}else{(i-16,(i-16)/4+5)};
        let x=origin[0]+8.+(idx%4) as f32*24.;
        let y=origin[1]+25.+row as f32*24.;
        [x,y,x+22.,y+22.]
    }
    fn area_action(origin:[f32;2],i:usize)->[f32;4]{
        let x=origin[0]+111.;let y=origin[1]+25.+i as f32*16.;
        [x,y,x+106.,y+14.]
    }
}
fn inside(pos:[f32;2],area:[f32;4])->bool{pos[0]>=area[0]&&pos[0]<area[2]&&pos[1]>=area[1]&&pos[1]<area[3]}
impl Game{
    pub(crate) fn network_guest_bag_open(&self)->bool{self.network.guest_bag.open}
    fn network_guest_bag_origin(&self)->[f32;2]{[(self.display.virtual_x-225.)*0.5,(self.display.virtual_y-207.)*0.5+if self.network.guest_bag.shop!=0{29.}else{0.}]}
    // True means the input belongs to the bag; Escape closes it first.
    pub(crate) fn network_guest_bag_tick(&mut self)->bool{
        let Some(stamp)=self.network_guest_stamp()else{self.network.guest_bag=GuestBagUi::default();return false;};
        if self.network_coop_menu_get(100)!=6{self.network.guest_bag=GuestBagUi::default();return false;}
        if self.network.guest_bag.room!=Some(stamp){
            self.network.guest_bag=GuestBagUi{room:Some(stamp),..GuestBagUi::default()};
        }
        if !self.input.network_input_focused(){return self.network.guest_bag.open;}
        let Some(items)=self.network_guest_inventory(1)else{return false;};
                let (token,stock)=self.network_guest_shop(1).unwrap_or((0,[0;6]));let shelf=self.network_guest_shelf(1);
        if self.network.guest_bag.sync_shop(stamp,token,stock,shelf){
            self.network_cancel_guest_sample();
        }
        let dev=self.input.player_device_type[0];
        let bindings=self.input.effective_bindings(0);
        let key=|k:usize|self.input.key_pressed[k];
        let [mut toggle,mut back,mut confirm,mut up,mut down,mut left,mut right]=[false,key(SCANCODE_ESCAPE),key(SCANCODE_RETURN),key(SCANCODE_UP),key(SCANCODE_DOWN),key(SCANCODE_LEFT),key(SCANCODE_RIGHT)];
        if dev==PLAYER_DEVICE_KEYBOARD{
            toggle=key((bindings[PLAYER_DEVICE_BUTTON_ITEMS]%MAX_KEY)as usize);
            if self.input.mouse_keyboard_profile[0]{up|=key(SCANCODE_W);down|=key(SCANCODE_S);left|=key(SCANCODE_A);right|=key(SCANCODE_D);}
        }else if dev>=PLAYER_DEVICE_JOYSTICK_1{
            let j=usize::from(dev-PLAYER_DEVICE_JOYSTICK_1);
            if j<self.input.joystick_button_pressed.len(){
                let p=&self.input.joystick_button_pressed[j];
                let b=bindings[PLAYER_DEVICE_BUTTON_ITEMS];toggle=b<MAX_JOYSTICK_BUTTON&&p[b as usize];
                confirm|=p[1];back|=p[2];up|=p[20];down|=p[21];left|=p[22];right|=p[23];
                let old=self.network.guest_bag.stick;
                let stick=self.input.joystick_position_xy[j][..2].iter().map(|&v|if v>0.55{1}else if v< -0.55{-1}else{0}).collect::<Vec<_>>();
                if stick[0]!=old[0]{left|=stick[0]<0;right|=stick[0]>0;}
                if stick[1]!=old[1]{up|=stick[1]<0;down|=stick[1]>0;}
                self.network.guest_bag.stick=[stick[0],stick[1]];
            }
        }
        if toggle{
            self.network.guest_bag.toggle(stamp,token,stock,shelf);
            self.network_cancel_guest_sample();
            return true;
        }
        if !self.network.guest_bag.open{return false;}
        if back{self.network.guest_bag.back();self.network_cancel_guest_sample();return true;}
        let origin=self.network_guest_bag_origin();
        let click=self.input.mouse_pressed[0];
        let pos=[self.input.mouse_x,self.input.mouse_y];
        let points=self.network_guest_stats(1).map_or(0,|s|s.points);let ui=&mut self.network.guest_bag;ui.points=points;
        let mut command=None;
                if ui.selling.is_some(){
            if confirm||click&&inside(pos,GuestBagUi::area_action(origin,8)){command=ui.confirm_sale(items);}
        }else if click{
            if token==0&&inside(pos,GuestBagUi::area_status(origin)){
                ui.selected=SLOT_COUNT;ui.action=Some(0);ui.moving=None;return true;
            }
            if ui.is_status(){
                if let Some(i)=(0..5).find(|&i|inside(pos,GuestBagUi::area_action(origin,i))){
                    ui.action=Some(i);if let Some(cmd)=ui.pick_action(items){self.network_queue_bag_command(cmd);}return true;
                }
            }
            if token!=0{
                if let Some(i)=(0..6).find(|&i|inside(pos,GuestBagUi::area_stock(origin,i))){
                    ui.selected=SLOT_COUNT+i;ui.action=None;ui.pick_slot(items);return true;
                }
            }
            if let Some(index)=(0..SLOT_COUNT).find(|&i|inside(pos,GuestBagUi::area_slot(origin,i))){
                if ui.selected!=index{ui.action=None;} ui.selected=index;command=ui.pick_slot(items);
            }else if let Some(index)=(0..if ui.selected>=SLOT_COUNT{if shelf!=0{2}else{1}}else if token!=0{9}else{ACTION_COUNT}).find(|&i|inside(pos,GuestBagUi::area_action(origin,i))){
                if !ui.is_status()&&ui.moving.is_none()&&(ui.selected>=SLOT_COUNT||items[ui.selected]!=0){ui.action=Some(index);command=ui.pick_action(items);}
            }
        }else{
            if up{ui.move_selection(-4);}else if down{ui.move_selection(4);}else if left{ui.move_selection(-1);}else if right{ui.move_selection(1);}
            if confirm{command=if ui.action.is_some(){ui.pick_action(items)}else{ui.pick_slot(items)};}
        }
        if let Some(cmd)=command{self.network_queue_bag_command(cmd);}
        true
    }

    pub(crate) fn network_draw_guest_bag(&mut self){
        if !self.network.guest_bag.open{return;}
        let Some(items)=self.network_guest_inventory(1)else{return;};
        let origin=self.network_guest_bag_origin();let [x,y]=origin;
        self.gl_load_matrix(WINDOW_CAMERA_MATRIX);display_zbuffer_off();display_cull_off();display_texture_off();display_blend_trans();
        self.display_rectangle([16,7,4,242],[x,y,x+225.,y+207.]);
                let sel=self.network.guest_bag.selected;let action=self.network.guest_bag.action;
        let shop=self.network.guest_bag.shop;let stock=self.network.guest_bag.stock;let selling=self.network.guest_bag.selling.is_some();
        if shop!=0{
            display_texture_off();self.display_rectangle([16,7,4,242],[x,y-58.,x+225.,y]);
            display_texture_on();display_pick_texture(self.display.texture_ascii);self.display_color(WHITE);
            let label=self.network_guest_label(23);self.display_string(label,x+8.,y-51.,9.);
            for (i,item) in stock.into_iter().enumerate(){
                let rect=GuestBagUi::area_stock(origin,i);
                display_texture_off();self.display_rectangle(if sel==SLOT_COUNT+i{[159,112,55,255]}else{[62,41,28,255]},rect);
                if item==0{continue;}
                let icon=self.item_registry_get(SYS_ITEMREGISTRYICON,i32::from(item))as Ptr;
                if icon>1{display_texture_on();self.display_color(WHITE);display_image(rect[0]+4.,rect[1]+1.,rect[0]+26.,rect[3]-1.,self.mem.u32(icon+2));}
                let price=self.item_registry_get(SYS_ITEMREGISTRYPRICE,i32::from(item));
                if price>=0{
                    display_texture_on();display_pick_texture(self.display.texture_ascii);self.display_color(WHITE);
                    let label=format!("${price}");self.display_string(label.as_bytes(),rect[0],rect[3]+1.,6.);
                }
            }
        }
        for i in 0..SLOT_COUNT{
            let rect=GuestBagUi::area_slot(origin,i);
            display_texture_off();self.display_rectangle(if i==sel{[159,112,55,255]}else{[62,41,28,255]},rect);
            let item=items[i];
            if item==0{continue;}
            let icon=self.item_registry_get(SYS_ITEMREGISTRYICON,i32::from(item))as Ptr;
            if icon>1{display_texture_on();self.display_color(WHITE);display_image(rect[0]+1.,rect[1]+1.,rect[2]-1.,rect[3]-1.,self.mem.u32(icon+2));}
        }
        let status=self.network.guest_bag.is_status();
        if status{
            if let Some(s)=self.network_guest_stats(1){
                let values=[s.hp_max,s.mana_max,s.attributes[0],s.attributes[1],s.attributes[2]];
                for i in 0..5{
                    let rect=GuestBagUi::area_action(origin,i);
                    display_texture_off();self.display_rectangle(if action==Some(i){[159,112,55,255]}else{[62,41,28,255]},rect);
                    display_texture_on();display_pick_texture(self.display.texture_ascii);self.display_color(WHITE);
                    let label=self.network_guest_label([0,1,32,33,34][i]);let scale=(66./self.mem.strlen(label).max(1)as f32).min(8.);
                    self.display_string(label,rect[0]+3.,rect[1]+1.,scale);
                    self.display_string(format!("{} +",values[i]).as_bytes(),rect[0]+70.,rect[1]+1.,7.);
                }
                let label=self.network_guest_label(31);self.display_string(label,x+111.,y+118.,7.);
                self.display_string(format!("{}",s.level).as_bytes(),x+199.,y+118.,7.);
                let label=self.network_guest_label(30);self.display_string(label,x+111.,y+134.,7.);
                self.display_string(format!("{}",s.points).as_bytes(),x+199.,y+134.,7.);
            }
        }else{
        for i in 0..if sel>=SLOT_COUNT{if self.network.guest_bag.shelf!=0{2}else{1}}else if shop!=0{9}else{ACTION_COUNT}{
            let rect=GuestBagUi::area_action(origin,i);
            display_texture_off();self.display_rectangle(if action==Some(i)||selling&&i==8{[159,112,55,255]}else{[62,41,28,255]},rect);
            display_texture_on();display_pick_texture(self.display.texture_ascii);self.display_color(WHITE);
            let label=self.network_guest_label(if sel>=SLOT_COUNT{if i==1{24+i32::from(self.network.guest_bag.shelf)}else{21}}else if i==8{22}else{12+i as i32});
            let scale=(101./self.mem.strlen(label).max(1)as f32).min(8.);
            self.display_string(label,rect[0]+3.,rect[1]+1.,scale);
        }
        display_texture_on();display_pick_texture(self.display.texture_ascii);self.display_color(WHITE);
        }
        if shop==0{
            let rect=GuestBagUi::area_status(origin);
            display_texture_off();self.display_rectangle(if status{[159,112,55,255]}else{[62,41,28,255]},rect);
            display_texture_on();display_pick_texture(self.display.texture_ascii);self.display_color(WHITE);
            let label=self.network_guest_label(30);self.display_string(label,rect[0]+3.,rect[1]+2.,8.);
            let n=self.network_guest_stats(1).map_or(0,|s|s.points);
            self.display_string(format!("{n}").as_bytes(),rect[2]-25.,rect[1]+2.,8.);
        }
        let title=self.network_guest_label(10);self.display_string(title,x+8.,y+7.,10.);
        let equipment=self.network_guest_label(11);self.display_string(equipment,x+8.,y+132.,7.);
        if self.network.guest_bag.moving.is_some(){let label=self.network_guest_label(20);self.display_string(label,x+111.,y+180.,7.);}
        if selling{
            let label=self.network_guest_label(24);
            let scale=(106./self.mem.strlen(label).max(1)as f32).min(6.);
            self.display_string(label,x+111.,y+176.,scale);
        }
        if shop!=0&&sel<SLOT_COUNT&&items[sel]!=0{
            let item=items[sel];
            let price=self.item_registry_get(SYS_ITEMREGISTRYPRICE,i32::from(item));
            if price>=0{
                let sale=if item==46{price}else{price>>1};
                let label=format!("${sale}");
                self.display_string(label.as_bytes(),x+111.,y+184.,7.);
            }
        }
        let selected_item=if sel<SLOT_COUNT{items[sel]}else if status{0}else{stock[sel-SLOT_COUNT]};
        if selected_item!=0&&self.system_get(SYS_ITEMREGISTRYNAME,i32::from(selected_item),0)!=0{
            let scale=(210./self.mem.strlen(NAME_STRING).max(1)as f32).min(8.);
            self.display_string(NAME_STRING,x+8.,y+194.,scale);
        }
        self.display_string(CURSOR_NORMAL,self.input.mouse_x,self.input.mouse_y,10.);
        display_texture_off();display_blend_off();display_cull_on();display_zbuffer_on();
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn guest_shop_opens_only_on_inventory_button_and_preserves_manual_close(){
        let mut ui=GuestBagUi::default();
        let stamp=(7,11);
        let stock=[34,0,0,0,0,0];
        assert!(!ui.sync_shop(stamp,9,stock,0));
        assert!(!ui.open);assert_eq!(ui.shop,9);
        assert!(!ui.sync_shop(stamp,9,stock,0));assert!(!ui.open);
        ui.toggle(stamp,9,stock,0);
        assert!(ui.open);assert_eq!(ui.selected,SLOT_COUNT);
        ui.action=Some(0);ui.toggle(stamp,9,stock,0);
        assert!(!ui.open);assert!(ui.action.is_none());
        assert!(!ui.sync_shop(stamp,0,[0;6],0));assert!(!ui.open);
        assert!(!ui.sync_shop(stamp,10,stock,0));assert!(!ui.open);
        ui.toggle(stamp,10,stock,0);assert!(ui.open);
        assert!(ui.sync_shop(stamp,0,[0;6],0));assert!(ui.open);assert_eq!(ui.selected,0);
    }
    #[test]
    fn guest_shop_requires_selection_and_explicit_sale_confirmation(){
        let mut ui=GuestBagUi{open:true,shop:7,stock:[34,0,0,0,0,0],selected:SLOT_COUNT,..GuestBagUi::default()};
        let mut items=[0;SLOT_COUNT];items[0]=144;
        assert!(ui.pick_slot(items).is_none());
        assert_eq!(ui.pick_action(items),Some(BagCommand{slot:140,action:0,target:0,expected:34,shop:7}));
        ui.selected=0;ui.action=Some(8);
        assert!(ui.pick_action(items).is_none());
        assert!(ui.selling.is_some());
        ui.back();assert!(ui.confirm_sale(items).is_none());
        ui.action=Some(8);ui.pick_action(items);items[0]=145;assert!(ui.confirm_sale(items).is_none());
        ui.action=Some(8);ui.pick_action(items);
        assert_eq!(ui.confirm_sale(items),Some(BagCommand{slot:224,action:1,target:0,expected:145,shop:7}));
        for i in 0..6{let a=GuestBagUi::area_stock([0.,58.],i);assert!(a[0]>=0.&&a[1]>=0.&&a[2]<=225.&&a[3]<=58.);}
    }
    #[test]
    fn guest_status_uses_native_point_command_and_keyboard_focus(){
        let mut ui=GuestBagUi{open:true,points:2,..GuestBagUi::default()};
        ui.move_selection(-1);assert!(ui.is_status());
        let items=[0;SLOT_COUNT];assert!(ui.pick_slot(items).is_none());
        ui.move_selection(-1);assert_eq!(ui.action,Some(4));
        assert_eq!(ui.pick_action(items),Some(BagCommand{slot:4,action:11,target:0,expected:2,shop:0}));
        ui.points=0;assert!(ui.pick_action(items).is_none());
        ui.back();ui.move_selection(1);assert_eq!(ui.selected,0);
    }
    #[test]
    fn guest_bag_selection_moves_existing_item_and_layout_is_bounded(){
        let mut ui=GuestBagUi{open:true,..GuestBagUi::default()};let mut items=[0;SLOT_COUNT];items[0]=144;
        assert!(ui.pick_slot(items).is_none());assert_eq!(ui.action,Some(0));
        ui.action=Some(2);assert_eq!(ui.pick_action(items),Some(BagCommand{slot:224,action:4,target:0,expected:144,shop:0}));
        ui.action=Some(7);assert!(ui.pick_action(items).is_none());ui.selected=15;
        assert_eq!(ui.pick_slot(items),Some(BagCommand{slot:224,action:9,target:239,expected:144,shop:0}));
        for n in 0..SLOT_COUNT{let a=GuestBagUi::area_slot([0.;2],n);assert!(a[0]>=0.&&a[1]>=0.&&a[2]<=225.&&a[3]<=194.);}
        for n in 0..ACTION_COUNT{let a=GuestBagUi::area_action([0.;2],n);assert!(a[0]>=0.&&a[1]>=0.&&a[2]<=225.&&a[3]<=207.);}
    }
}
