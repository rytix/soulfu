// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.

//! A native shop marker near the authenticated hero authorizes its current
//! catalogue only. The guest cannot supply a shop's merchandise or prices.
use crate::prelude::*;

#[derive(Clone,Copy)]
pub(super) struct RemoteShop{
    pub token:u64,pub revision:u64,pub kind:u8,pub items:[u16;6],pub shelf:u8,
}
impl Game{
    fn network_near_shop(&self)->Option<(u64,u8)>{
        if !self.remote_actor_valid(1){return None;}
        let hero=Character::nth(u32::from(self.mem.u16(LOCAL_PLAYER_CHARACTER+2)));
        if self.mem[hero.hits()]==0{return None;}
        let index=self.sdf_find_filetype("PSHOP",SDF_FILE_IS_RUN);
        if index==NULL{return None;}
        let script=self.sdf_index_get_data(index);
        let ids=self.network.entity_ids.as_ref()?;
        let [x,y,z]=self.mem.get(hero.position());
        (0..MAX_PARTICLE as usize).filter_map(|n|{
            if self.object.main_particle_on[n]==0||self.object.main_particle_script_start[n]!=script{return None;}
            let p=Particle::nth(n as u32);let kind=self.mem[p.misc(7)];
            // Pet, squire and companion shops use a separate contract.
            if kind>=11&&kind!=12&&kind!=13{return None;}
            let dx=self.mem.get(p.x())-x;let dy=self.mem.get(p.y())-y;let dz=z-self.mem.get(p.z());
            let d=dx*dx+dy*dy;
            let door=self.mem.get(p.flags())&PART_CHAR_COLLISION_ON==0;
            let near=if door{d<12.25&&dz> -1.&&dz<1.65}else{d<25.&&dz< -2.5&&dz> -12.};
            let token=ids.particles[n];
            (near&&token!=0).then_some((d,token,kind))
        }).min_by(|a,b|a.0.total_cmp(&b.0)).map(|(_,token,kind)|(token,kind))
    }
    pub(super) fn network_next_remote_shelf(&mut self,stock:RemoteShop)->bool{
        if stock.shelf==0{return false;}
        let Some(place)=crate::script::compiler::function_place(self,b"WCOOPINV",b"NEXTSHELF")else{return false;};
        let index=self.sdf_find_filetype("WCOOPINV",SDF_FILE_IS_RUN);if index==NULL{return false;}
        let run=self.sdf_index_get_data(index);
        let old=self.script.current_object_data;
        let Some(win)=Window::from_ptr(self.obj_spawn(WINDOW,0.,0.,0.,run,MAX_WINDOW as u16))else{return false;};
        self.mem.set(win.binding(),self.mem.u16(LOCAL_PLAYER_CHARACTER+2));
        for (i,item) in stock.items.into_iter().enumerate(){self.mem.set_item(win.shop_item(i as u32),item);}
        let stack=self.mem.enter();let args=self.mem.alloca(4);self.mem.set_i32(args,i32::from(stock.kind));
        self.script.current_object_data=win.ptr();
        let ok=self.run_script(run+u32::from(place),run,1,args,0,NULL)&&self.script.return_int!=0;
        let items=std::array::from_fn(|i|self.mem.item(win.shop_item(i as u32)));
        self.mem.leave(stack);self.obj_destroy(win.ptr());self.script.current_object_data=old;
        if !ok||items[0]==0{return false;}
        self.network.remote_shop=Some(RemoteShop{items,..stock});true
    }
    pub(super) fn network_refresh_remote_shop(&mut self){
        let Some((token,kind))=self.network_near_shop()else{self.network.remote_shop=None;return;};
        let revision=self.network.room_revision;
        if self.network.remote_shop.is_some_and(|s|s.token==token&&s.revision==revision&&s.kind==kind){return;}
        self.network.remote_shop=None;
        let Some(place)=crate::script::compiler::function_place(self,b"WCOOPINV",b"LOADSTOCK")else{return;};
        let index=self.sdf_find_filetype("WCOOPINV",SDF_FILE_IS_RUN);if index==NULL{return;}
        let run=self.sdf_index_get_data(index);
        let old=self.script.current_object_data;
        let Some(win)=Window::from_ptr(self.obj_spawn(WINDOW,0.,0.,0.,run,MAX_WINDOW as u16))else{return;};
        self.mem.set(win.binding(),self.mem.u16(LOCAL_PLAYER_CHARACTER+2));
        let stack=self.mem.enter();let args=self.mem.alloca(4);self.mem.set_i32(args,i32::from(kind));
        self.script.current_object_data=win.ptr();
        let ok=self.run_script(run+u32::from(place),run,1,args,0,NULL);let result=self.script.return_int;
        let items=std::array::from_fn(|i|self.mem.item(win.shop_item(i as u32)));
        self.mem.leave(stack);self.obj_destroy(win.ptr());self.script.current_object_data=old;
        if ok&&(1..=4).contains(&result)&&items.iter().any(|&i|i!=0){self.network.remote_shop=Some(RemoteShop{token,revision,kind,items,shelf:(result-1)as u8});}
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::world::test_room::TestRoom;
    use super::super::coop_bag::BagCommand;
    #[test]
    fn remote_shop_purchase_uses_native_stock_price_and_proximity(){
        let mut room=TestRoom::new();room.call("MAPGEN.SETUP",&[]);
        let town=room.file("TOWN000",SDF_FILE_IS_SRF)as i32;
        let n=(0..room.map.num_map_room as i32).find(|&i|room.map_get(i,MAP_ROOM_SRF)==Some(town)).unwrap();
        room.call("MAPGEN.SETCURRENTROOM",&[n]);room.obj_setup();
        let local=room.spawn_player([-12.,0.],0);let hero=room.spawn_player([8.,0.],0);
        room.mem.set_u16(LOCAL_PLAYER_CHARACTER,local.number());room.reserve_remote_for_test(1,hero);
        for i in 0..16{room.mem.set_item(hero.item(i),0);}
        room.mem.set(hero.money(),500);room.mem.set(local.money(),777);
        room.network_track_existing_entities_for_test();
        let ps=room.file("PSHOP",SDF_FILE_IS_RUN);
        let p=Particle::from_ptr(room.obj_spawn(PARTICLE,8.,0.,0.,ps,MAX_PARTICLE)).unwrap();
        room.mem[p.misc(7)]=0;room.mem.set(p.flags(),0);
        room.mem.set(hero.position(),[8.,0.,0.]);
        room.network_refresh_remote_shop();
        let stock=room.network.remote_shop.expect("native general store stock");
        assert_eq!(stock.items[0],34);assert_eq!(stock.shelf,0);
        assert!(!room.network_apply_bag_command(1,BagCommand{slot:140,action:10,target:0,expected:34,shop:stock.token}));
        let price=room.item_registry_get(crate::script::system::SYS_ITEMREGISTRYPRICE,34);
        assert!(price>0&&price<500);
        let cmd=BagCommand{slot:140,action:0,target:0,expected:34,shop:stock.token};
        assert!(!room.network_apply_bag_command(1,BagCommand{shop:stock.token+1,..cmd}));
        assert!(!room.network_apply_bag_command(1,BagCommand{expected:144,..cmd}));
        assert!(room.network_apply_bag_command(1,cmd));
        assert_eq!(room.mem.item(hero.item(0)),34);
        assert_eq!(room.mem.get(hero.money()),(500-price)as u16);
        assert_eq!(room.mem.get(local.money()),777);
        room.mem.set(hero.position(),[30.,0.,0.]);
        assert!(!room.network_apply_bag_command(1,cmd));
        assert!(room.network.remote_shop.is_none());
        println!("Native shop bought potion for {price} gold; wrong stock, marker and distance rejected");
        room.mem.set(hero.position(),[8.,0.,0.]);
        room.mem[hero.class()]=5;
        room.mem[p.misc(7)]=3;
        room.network_refresh_remote_shop();
        let magic=room.network.remote_shop.expect("native mystic shop");
        assert_eq!(magic.shelf,2);
        let next=BagCommand{slot:140,action:10,target:0,expected:magic.items[0],shop:magic.token};
        assert!(room.network_apply_bag_command(1,next));
        let second=room.network.remote_shop.unwrap();assert_ne!(second.items,magic.items);
        assert!(!room.network_apply_bag_command(1,next),"stale shelf selection");
        assert!(room.network_apply_bag_command(1,BagCommand{expected:second.items[0],..next}));
        assert_eq!(room.network.remote_shop.unwrap().items,magic.items);
        println!("Native Mystic shelf cycle preserves original offers and rejects stale commands");
    }
}
