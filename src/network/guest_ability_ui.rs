// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.

//! Draw the authenticated hero's native ability choices, without running guest gameplay.
use crate::prelude::*;
use crate::script::system::{SYS_ITEMREGISTRYICON,SYS_ITEMREGISTRYNAME};
const CENTER:[f32;2]=[82.,113.];
fn socket(i:u8,count:u8)->[f32;2]{
    let angle=f32::from(i-1)*2.*PI/f32::from(count);
    let radius=if count==16{60.}else{44.};
    [CENTER[0]+radius*angle.sin(),CENTER[1]-radius*angle.cos()]
}
pub(super) fn mouse_aim(pos:[f32;2])->[i8;2]{
    let delta=[pos[0]-CENTER[0],pos[1]-CENTER[1]];
    let length=(delta[0]*delta[0]+delta[1]*delta[1]).sqrt();
    if length<12.||!length.is_finite(){return [0;2];}
    delta.map(|v|(100.*v/length).round().clamp(-100.,100.)as i8)
}
fn icon(class:u8,i:u8)->Option<String>{
    match class{
        2=>Some(format!("=RITE{i}")),3=>Some(format!("=INV{i}")),8=>Some(format!("=SHAPE{i}")),
        7=>["=HBRET","=HBBOX","=HBVAN","=HBJMP"].get(usize::from(i.checked_sub(1)?)).map(|x|x.to_string()),
        5=>["=ONCHANT","=OFBRAND","=OIBRAND","=OPORTAL","=TWS4"].get(usize::from(i.checked_sub(1)?)).map(|x|x.to_string()),
        _=>None,
    }
}
impl Game{
    fn network_draw_ability_icon(&mut self,center:[f32;2],radius:f32,class:u8,i:u8,item:u16){
        let tex=if class==1{
            self.item_registry_get(SYS_ITEMREGISTRYICON,i32::from(item))as Ptr
        }else if let Some(name)=icon(class,i){
            let index=self.sdf_find_filetype(name.as_str(),SDF_FILE_IS_RGB);
            if index==NULL{NULL}else{self.sdf_index_get_data(index)}
        }else{NULL};
        if tex>1{
            display_texture_on();self.display_color(WHITE);
            display_image(center[0]-radius,center[1]-radius,center[0]+radius,center[1]+radius,self.mem.u32(tex+2));
        }
    }
    pub(crate) fn network_draw_guest_ability(&mut self){
        if self.network_guest_bag_open(){return;}
        let Some((class,[count,picked,mage],spells))=self.network_guest_ability()else{return;};
        if count==0&&mage==0&&class!=7{return;}
        self.gl_load_matrix(WINDOW_CAMERA_MATRIX);display_zbuffer_off();display_cull_off();display_texture_off();display_blend_trans();
        if count>0{
            // The compact panel does not cover the center of the battlefield.
            self.display_rectangle([16,7,4,215],[5.,47.,159.,185.]);
            for i in 1..=count{
                let [x,y]=socket(i,count);let radius=if count==16{9.}else{13.};
                display_texture_off();self.display_rectangle(if picked==i{[197,145,68,255]}else{[72,48,31,225]},[x-radius-1.,y-radius-1.,x+radius+1.,y+radius+1.]);
                self.network_draw_ability_icon([x,y],radius,class,i,if class==1{spells[usize::from(i-1)]}else{0});
                if class==7 && spells[usize::from(i-1)]>0 {display_texture_off();self.display_rectangle([0,0,0,145],[x-radius,y-radius,x+radius,y+radius]);display_texture_on();display_pick_texture(self.display.texture_ascii);self.display_color(WHITE);self.display_string(format!("{}s",spells[usize::from(i-1)]).as_bytes(),x-8.,y-2.,7.);}
            }
            if picked>0{
                let label=if class==1{
                    if self.system_get(SYS_ITEMREGISTRYNAME,i32::from(spells[usize::from(picked-1)]),0)!=0{NAME_STRING}else{BAD_STRING}
                }else{self.network_guest_label(match class{2=>110,3=>130,5=>100,7=>160,8=>120,_=>0}+i32::from(picked))};
                display_texture_on();display_pick_texture(self.display.texture_ascii);self.display_color(WHITE);
                let scale=(146./self.mem.strlen(label).max(1)as f32).min(8.);
                self.display_string(label,9.,177.,scale);
            }
            display_texture_on();display_pick_texture(self.display.texture_ascii);self.display_color(WHITE);
            self.display_string(CURSOR_NORMAL,self.input.mouse_x,self.input.mouse_y,10.);
        }else if class==7{
            let selected=spells[4].clamp(1,3) as u8;
            self.display_rectangle([16,7,4,190],[5.,47.,68.,79.]);
            for (i,art) in [selected,4].into_iter().enumerate() {
                let x=20.+30.*i as f32;self.network_draw_ability_icon([x,61.],11.,7,art,0);
                let left=spells[usize::from(art-1)];if left>0 {display_texture_off();self.display_rectangle([0,0,0,125],[x-11.,50.,x+11.,72.]);display_texture_on();display_pick_texture(self.display.texture_ascii);self.display_color(WHITE);self.display_string(format!("{left}s").as_bytes(),x-8.,58.,7.);}
            }
        }else if mage!=0{
            self.display_rectangle([16,7,4,215],[5.,47.,120.,88.]);
            display_texture_on();display_pick_texture(self.display.texture_ascii);self.display_color(WHITE);
            let label=self.network_guest_label(150);
            self.display_string(label,9.,50.,(105./self.mem.strlen(label).max(1)as f32).min(7.));
            for (i,item) in spells[5..].iter().copied().enumerate(){
                let center=[18.+28.*i as f32,71.];
                self.network_draw_ability_icon(center,10.,1,0,item);
            }
        }
        display_texture_off();display_blend_off();display_cull_on();display_zbuffer_on();
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn guest_mouse_ability_layout_matches_native_radial_directions(){
        assert_eq!(mouse_aim(CENTER),[0;2]);
        for count in [5,6,16]{
            for i in 1..=count{
                let point=socket(i,count);
                let [x,y]=mouse_aim(point).map(f32::from);
                let sector=(x.atan2(-y)/(2.*PI)*f32::from(count)+0.5).floor().rem_euclid(f32::from(count))as u8+1;
                assert_eq!(sector,i);assert!(point[0]>=20.&&point[0]<=144.&&point[1]>=52.&&point[1]<=174.);
            }
        }
    }
}