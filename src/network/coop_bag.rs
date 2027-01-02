// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.

//! A remote bag command selects the authenticated hero's own existing item.
//! Native WBAG/WSTATUS validate restrictions, slot exchange and consumables.
use crate::prelude::*;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) struct BagCommand{
    pub slot:u8,pub action:u8,pub target:u8,pub expected:u16,pub shop:u64,
}
fn player_slot(s:u8)->bool{(224..=239).contains(&s)||(242..=248).contains(&s)}
impl BagCommand{
    pub(super) fn valid(self)->bool{
        (1..=4095).contains(&self.expected)
            && match self.action{
                0=>(140..=145).contains(&self.slot)&&self.target==0&&self.shop!=0,
                1=>player_slot(self.slot)&&self.target==0&&self.shop!=0,
                2..=8=>player_slot(self.slot)&&self.target==0&&self.shop==0,
                9=>(224..=239).contains(&self.slot)&&(224..=239).contains(&self.target)&&self.slot!=self.target&&self.shop==0,
                10=>self.slot==140&&self.target==0&&self.shop!=0, 11=>self.slot<5&&self.target==0&&self.shop==0&&self.expected<=100,
                _=>false,
            }
    }
    pub(super) fn encode(self)->[u8;13]{
        let b=self.expected.to_le_bytes();let mut out=[0;13];out[..5].copy_from_slice(&[self.slot,self.action,self.target,b[0],b[1]]);out[5..].copy_from_slice(&self.shop.to_le_bytes());out
    }
    pub(super) fn decode(b:[u8;13])->Option<Option<Self>>{
        if b==[0;13]{return Some(None);}
        let x=Self{slot:b[0],action:b[1],target:b[2],expected:u16::from_le_bytes([b[3],b[4]]),shop:u64::from_le_bytes(b[5..].try_into().ok()?)};
        x.valid().then_some(Some(x))
    }
}
impl Game{
    pub(super) fn network_apply_bag_command(&mut self,player:usize,cmd:BagCommand)->bool{
        if !cmd.valid()||!self.remote_actor_valid(player){return false;}
        let ch=Character::nth(u32::from(self.mem.u16(LOCAL_PLAYER_CHARACTER+player as u32*2)));
        if self.mem[ch.hits()]==0{return false;}
        let stock=if cmd.shop!=0{
            self.network_refresh_remote_shop();
            let Some(stock)=self.network.remote_shop.filter(|s|s.token==cmd.shop&&s.revision==self.network.room_revision)else{return false;};
            if cmd.action==0&&stock.items[usize::from(cmd.slot-140)]!=cmd.expected{return false;}
            if cmd.action==10{
                return stock.items[0]==cmd.expected&&self.network_next_remote_shelf(stock);
            }
            Some(stock.items)
        }else{None};
        let Some(place)=crate::script::compiler::function_place(self,b"WCOOPINV",b"APPLY")else{return false;};
        let index=self.sdf_find_filetype("WCOOPINV",SDF_FILE_IS_RUN);
        if index==NULL{return false;}
        let run=self.sdf_index_get_data(index);
        // This scratch context is allocated and destroyed synchronously. It never
        // gets Refresh or draws a window, and does not toggle any local input.
        let old=self.script.current_object_data;
        let Some(win)=Window::from_ptr(self.obj_spawn(WINDOW,0.,0.,0.,run,MAX_WINDOW as u16))else{return false;};
        self.mem.set(win.binding(),ch.number());
        if let Some(items)=stock{for (i,item) in items.into_iter().enumerate(){self.mem.set_item(win.shop_item(i as u32),item);}}
        let stack=self.mem.enter();let args=self.mem.alloca(20);
        for (i,n) in [i32::from(cmd.slot),i32::from(cmd.action),i32::from(cmd.target),i32::from(cmd.expected),i32::from(stock.is_some())].into_iter().enumerate(){self.mem.set_i32(args+i as u32*4,n);}
        self.script.current_object_data=win.ptr();
        let int=self.run_script(run+u32::from(place),run,5,args,0,NULL);
        let applied=int&&self.script.return_int!=0;
        self.mem.leave(stack);self.obj_destroy(win.ptr());self.script.current_object_data=old;
        applied
    }
}
