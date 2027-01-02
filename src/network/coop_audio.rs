// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.

//! Synchronize references to the identical local sound archive, never audio data.
use crate::prelude::*;
use std::collections::VecDeque;
pub(super) const MAX_EFFECTS:usize=48;
pub(super) const EFFECT_BYTES:usize=29;
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub(super) struct Music{pub id:u64,pub file:u32,pub start:u16,pub mode:u8}
impl Music{
    pub(super) fn valid(self)->bool{self.mode<=2&&self.start<=3600&&((self.mode==0&&self.file==0)||(self.mode>0&&self.file!=0&&self.id!=0))}
    pub(super) fn encode(self)->[u8;15]{let mut b=[0;15];b[..8].copy_from_slice(&self.id.to_le_bytes());b[8..12].copy_from_slice(&self.file.to_le_bytes());b[12..14].copy_from_slice(&self.start.to_le_bytes());b[14]=self.mode;b}
    pub(super) fn decode(b:[u8;15])->Self{Self{id:u64::from_le_bytes(b[..8].try_into().unwrap()),file:u32::from_le_bytes(b[8..12].try_into().unwrap()),start:u16::from_le_bytes(b[12..14].try_into().unwrap()),mode:b[14]}}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) struct Effect{pub id:u64,file:u32,pitch:u16,volume:u8,pan:u8,spatial:u8,pos:[i32;3]}
impl Effect{
    pub(super) fn valid(self)->bool{self.id!=0&&self.file!=0&&(1..=4096).contains(&self.pitch)&&self.spatial<=1&&self.pos.iter().all(|&v|(-409600..=409600).contains(&v))&&(self.spatial!=0||self.pos==[0;3])}
    pub(super) fn encode(self)->[u8;EFFECT_BYTES]{
        let mut b=[0;EFFECT_BYTES];b[..8].copy_from_slice(&self.id.to_le_bytes());b[8..12].copy_from_slice(&self.file.to_le_bytes());b[12..14].copy_from_slice(&self.pitch.to_le_bytes());b[14..17].copy_from_slice(&[self.volume,self.pan,self.spatial]);
        for (i,p) in self.pos.into_iter().enumerate(){b[17+4*i..21+4*i].copy_from_slice(&p.to_le_bytes());}b
    }
    pub(super) fn decode(b:[u8;EFFECT_BYTES])->Self{
        Self{id:u64::from_le_bytes(b[..8].try_into().unwrap()),file:u32::from_le_bytes(b[8..12].try_into().unwrap()),pitch:u16::from_le_bytes(b[12..14].try_into().unwrap()),volume:b[14],pan:b[15],spatial:b[16],pos:std::array::from_fn(|i|i32::from_le_bytes(b[17+4*i..21+4*i].try_into().unwrap()))}
    }
}
#[derive(Default)]
pub(super) struct HostAudio{pub music:Music,sequence:u64,events:VecDeque<(u64,u32,Effect)>}
impl HostAudio{
    pub(super) fn recent(&self,revision:u64,tick:u32)->Vec<Effect>{
        self.events.iter().filter(|&&(r,t,_)|r==revision&&tick.wrapping_sub(t)<=30).map(|&(_,_,e)|e).collect()
    }
}
fn asset_id(game:&Game,file:Ptr,kind:u8)->Option<u32>{
    let n=game.sdf_find_index_by_data(file);if !(0..game.datafile.sdf_num_files).contains(&n){return None;}
    let index=game.datafile.sdf_index+n as u32*16;
    (game.mem[index+4]&15==kind).then_some(n as u32+1)
}
fn asset(game:&Game,id:u32,kind:u8)->Option<Ptr>{
    if id==0||id>game.datafile.sdf_num_files as u32{return None;}
    let index=game.datafile.sdf_index+(id-1)*16;
    (game.mem[index+4]&15==kind).then(||game.sdf_index_get_data(index)).filter(|&p|p!=NULL)
}
pub(super) fn assets_ok(game:&Game,music:Music,effects:&[Effect])->bool{
    (music.file==0||asset(game,music.file,SDF_FILE_IS_MUS as u8).is_some())&&effects.iter().all(|e|asset(game,e.file,SDF_FILE_IS_RAW).is_some())
}
impl Game{
    pub(crate) fn network_note_music(&mut self,file:Ptr,start:u16,mode:u8){
        let mode=mode.min(2);let file=if mode==0||file==NULL{0}else{match asset_id(self,file,SDF_FILE_IS_MUS as u8){Some(id)=>id,None=>return}};
        let mode=if file==0{0}else{mode};let start=if mode==0{0}else{start.min(3600)};
        let old=self.network.audio.music;
        if mode!=1&&(old.file,old.start,old.mode)==(file,start,mode){return;}
        self.network.audio.music=Music{id:old.id.saturating_add(1),file,start,mode};
    }
    pub(crate) fn network_note_effect(&mut self,file:Ptr,pitch:u16,volume:u8,pan:u8,pos:Option<[f32;3]>){
        if self.network.entity_ids.is_none()||file==NULL||volume<=2{return;}
        let Some(file)=asset_id(self,file,SDF_FILE_IS_RAW)else{return;};
        let spatial=u8::from(pos.is_some());let pos=pos.unwrap_or([0.;3]);
        if pos.iter().any(|v|!v.is_finite()||v.abs()>4096.){return;}
        let Some(id)=self.network.audio.sequence.checked_add(1)else{return;};
        let effect=Effect{id,file,pitch,volume,pan,spatial,pos:pos.map(|v|(v*100.).round()as i32)};
        if !effect.valid(){return;}
        self.network.audio.sequence=id;let events=&mut self.network.audio.events;
        if events.len()>=MAX_EFFECTS{events.pop_front();}events.push_back((self.network.room_revision,self.engine.main_game_frame,effect));
    }
}
#[derive(Default)]
pub(super) struct GuestAudio{music:Option<Music>,last:u64}
impl GuestAudio{
    pub(super) fn apply(&mut self,game:&mut Game,music:Music,effects:&[Effect],focus:[f32;3]){
        if self.music.is_none_or(|m|music.id>m.id){
            let file=asset(game,music.file,SDF_FILE_IS_MUS as u8).unwrap_or(NULL);
            game.play_music(file,music.start,music.mode);self.music=Some(music);
        }
        let mut played=0;
        for &e in effects{
            if e.id<=self.last{continue;}
            self.last=e.id;
            if played>=16{continue;}
            let Some(file)=asset(game,e.file,SDF_FILE_IS_RAW)else{continue;};
            let (volume,pan)=if e.spatial!=0{
                let offset=std::array::from_fn::<_,3,_>(|i|e.pos[i]as f32/100.-focus[i]);
                let dist=offset.iter().map(|v|v*v).sum::<f32>().max(1.);
                let side=game.display.map_side_xy;
                ((f32::from(e.volume)*2500./dist).clamp(0.,f32::from(e.volume))as u8,(128.+5.*(side[0]*offset[0]+side[1]*offset[1])).clamp(0.,255.)as u8)
            }else{(e.volume,e.pan)};
            game.play_mega_sound(file,e.pitch,volume,pan,NULL);played+=1;
        }
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    use crate::world::test_room::TestRoom;
    #[test]
    fn cooperative_audio_uses_local_assets_and_deduplicates(){
        let mut host=TestRoom::new();let mut guest=TestRoom::new();
        host.network_track_existing_entities_for_test();
        let sound=host.file("SHOPGEN",SDF_FILE_IS_RAW);
        host.play_mega_sound(sound,256,100,128,NULL);
        let events=host.network.audio.recent(host.network.room_revision,host.engine.main_game_frame);
        assert_eq!(events.len(),1);
        assert_eq!(Effect::decode(events[0].encode()),events[0]);
        let track=host.file("HKBATTLE",SDF_FILE_IS_MUS as u8);
        host.sound.music_volume=0;host.play_music(track,0,2);
        let music=host.network.audio.music;
        assert_ne!(music.file,0);assert_eq!(Music::decode(music.encode()),music);
        assert!(host.sound.test_music_selection().is_none());
        assert!(assets_ok(&guest,music,&events));
        crate::sound::trace_test_effects(true);
        let mut player=GuestAudio::default();
        player.apply(&mut guest,music,&events,[0.;3]);player.apply(&mut guest,music,&events,[0.;3]);
        let track=guest.file("HKBATTLE",SDF_FILE_IS_MUS as u8);
        assert_eq!(guest.sound.test_music_selection(),Some((track,0,2)));
        let played=crate::sound::trace_test_effects(false);
        assert_eq!(played.len(),1);assert_eq!(played[0].1,guest.file("SHOPGEN",SDF_FILE_IS_RAW));
        let mut wrong=events.clone();wrong[0].file=u32::MAX;assert!(!assets_ok(&guest,music,&wrong));
        assert!(host.network.audio.recent(host.network.room_revision+1,host.engine.main_game_frame).is_empty());
    }
}