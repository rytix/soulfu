// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.

//! Native host view and read-only receiver probe. No sockets, authentication,
//! gameplay callbacks, raw local pointers or client-side resource mutations.
use super::until_0;use super::coop_audio::{Music,Effect,MAX_EFFECTS,EFFECT_BYTES};
use crate::prelude::*;
#[cfg(test)]
use crate::world::test_room::TestRoom;
use std::collections::BTreeSet;
#[path = "guest_world_r9.rs"]
mod guest_world_r9;
pub(crate) use guest_world_r9::{Projection,GuestStats};

const HEADER: usize = 43;
pub(super) const MANIFEST_BYTES:usize=49;
const ACTOR: usize = 545; // Native visual state, stats and shop catalogue
const LOOT: usize = 64; // Particle also carries the previous point for trails.
pub(super) const MAX_BYTES: usize = HEADER + MAX_CHARACTER as usize * ACTOR + MAX_PARTICLE as usize * LOOT+MAX_EFFECTS*EFFECT_BYTES;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Actor {
    id: u64, script: [u8;8], pos: [i32;3], team: u8, class: u8,
    action: u8, alpha: u8, spin: u16, frame: u16, hp: u8, mana: u8, hp_max: u8, mana_max: u8,
    gear: [u16;7], colors: [u8;2], party: u8, gold: u16, xp: u16, progress:[u8;5], name:[u8;16],
    bag: [u16;16], shop:u64,stock:[u16;6],shelf:u8,wheel:[u8;3],spells:[u16;9],
    // The agreed identical archive gives these file IDs their meaning. They
    // are file numbers + 1, not process pointers, validated by local file type.
    models: [[u32;6];15],
    flags: u16, more: u8, virtue: u8, brightness: u8, height: u8,
    eye: u16, mouth: u16, default_action: u8,
    basis: [i16;9],
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Loot {
    id: u64, script: [u8;8], pos: [i32;3], last:[i32;3], amount: u8, item: u16, alpha: u8, reserved: u8,
    image: [u8;8], width: u16, length: u16, spin: u16, visual_flags: u16, tint: [u8;3],
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct WorldFrame { room: u16, revision: u64, tick: u64, actors: Vec<Actor>, loot: Vec<Loot>,music:Music,effects:Vec<Effect> }

fn wheel_ok(a:&Actor)->bool{
    let [count,picked,mage]=a.wheel;
    if a.party!=1{return a.wheel==[0;3]&&a.spells==[0;9];}
    let expected=match a.class{1|5|8=>5,2=>6,3=>16,7=>3,_=>0};
    (count==0||count==expected)&&picked<=count&&mage<=1
        && if a.class==1{a.spells.iter().all(|&i|i==0||(232..=255).contains(&i)||(355..=357).contains(&i)||(370..=375).contains(&i))}else if a.class==7 {mage==0 && a.spells[..4].iter().zip([5,12,15,10]).all(|(&actual,max)|actual<=max) && (1..=3).contains(&a.spells[4]) && a.spells[5..]==[0;4]}else{mage==0&&a.spells==[0;9]}
}

fn quantize(v: f32) -> Option<i32> {
    if !v.is_finite() || v.abs() > 4096. { return None; }
    Some((v * 100.).round() as i32)
}
fn triple(x: f32, y: f32, z: f32) -> Option<[i32;3]> { Some([quantize(x)?,quantize(y)?,quantize(z)?]) }

fn image_name(room: &Game, data: Ptr) -> Option<[u8;8]> {
    let n=room.sdf_find_index_by_data(data);
    if !(0..room.datafile.sdf_num_files).contains(&n) {return None;}
    let entry=room.datafile.sdf_index+n as u32*16;
    if room.mem[entry+4]&15!=SDF_FILE_IS_RGB{return None;}
    room.mem.slice(entry+8,8).try_into().ok()
}

fn image_ok(name: &[u8;8]) -> bool {
    let raw=until_0(name);
    let core=raw.strip_prefix(b"=").unwrap_or(raw);
    !core.is_empty()&&core.iter().all(|b|b.is_ascii_alphanumeric()||*b==b'_')
        && name[raw.len()..].iter().all(|&b|b==0)
}

fn size(v:f32)->Option<u16>{(v.is_finite()&&(0.01..=100.).contains(&v)).then(||(v*100.).round()as u16)}
const ACTOR_TAMED_VISUAL: u8 = 1; // Wire-only flag, never copied into native more_flags.
const VISUAL_FLAGS: u16 = PART_SPIN_ON|PART_FLAT_ON|PART_FIT_LENGTH_ON|PART_LIGHT_ON|PART_NUMBER_ON|PART_AFTER_WATER;
const LOOT_SCRIPTS:&[&str]=&["PCOIN","PKEY","PHEART","PDROP"];
// Only locally known sprite producers, never inventory/trigger/AI scripts or 3D thrown weapons.
const EFFECT_SCRIPTS:&[&str]=&["AIMING","PSPARK","PSMOKE","PNUMBER","PEMBER","PDUST","PBLUR","PFLASH","PEXPLODE","PARROW","PFIRBALL","PICEBALL","PMISSILE","PPSNBALL","PACDBALL","PFRGSPIT","PBEAM","PDEVSHOT","PDEVVFX","PDEVWARN","PHKFANG","PHKMARK","PWTBOLT","PWTMARK","PWTORB","PWTWAVE","PFOREST","PDRUFX","PDSFX","PHOLY","PENCHANT","PSANCT","PBLESS","PELECTRO","PRIPPLE","PSPLASH","PHBDAGR","PEXCLAIM"];
fn talk_image(name:&[u8])->bool{matches!(name,b"=ASK"|b"=CHARGE"|b"=FOLLOW"|b"=STAND"|b"=THROUGH"|b"=GHEART")} fn particle_kind(name:&[u8])->Option<u8>{
    if LOOT_SCRIPTS.iter().any(|s|s.as_bytes()==name){Some(0)}
    else if EFFECT_SCRIPTS.iter().any(|s|s.as_bytes()==name){Some(1)}else{None}
}

fn display_name(input:&[u8])->[u8;16]{
    let mut out=[0;16];
    for (i,b) in input.iter().copied().take(15).take_while(|&b|b!=0).enumerate(){
        out[i]=if b.is_ascii_alphanumeric()||matches!(b,b' '|b'-'|b'\''|b'?'){b}else{b'?'};
    }
    out
}
fn name_ok(name:&[u8;16],party:u8)->bool{
    (party!=255||*name==[0;16])&&display_name(name)==*name
}
#[test]
fn party_names_are_bounded_and_never_contain_control_glyphs(){
    assert_eq!(&display_name(b"Rune Knight")[..11],b"Rune Knight");
    assert_eq!(display_name(b"A\x01B")[1],b'?');
    assert!(!name_ok(&[1;16],1));assert!(!name_ok(&[b'A';16],1));
    assert!(!name_ok(&display_name(b"Mob"),255));
    assert!(name_ok(&display_name(b"Rune Knight"),1));
}

fn capture(room: &Game) -> Option<WorldFrame> {
    let ids = room.network.entity_ids.as_ref()?;
    let mut actors = Vec::new(); let mut loot = Vec::new();
    for i in 0..MAX_CHARACTER as usize {
        if room.object.main_character_on[i] == 0 { continue; }
        let ch = Character::nth(i as u32);
        let party = room.character_player(i as i32).filter(|&p| room.campaign_slot_active(p));
        actors.push(Actor {
            id: ids.characters[i], script: room.mem.slice(MAIN_CHARACTER_SCRIPT_NAME + i as u32 * 8,8).try_into().ok()?,
            pos: triple(room.mem.get(ch.x()),room.mem.get(ch.y()),room.mem.get(ch.z()))?,
            team: room.mem[ch.team()], class: room.mem[ch.class()],
            action: room.mem[ch.action()], alpha: room.shape_visible_alpha(ch),
            spin: room.mem.get(ch.spin()), frame: room.mem.get(ch.frame()),
            hp: room.mem[ch.hits()], mana: room.mem[ch.mana()], hp_max: room.mem[ch.hits_max()], mana_max: room.mem[ch.mana_max()],
            gear: [room.mem.item(ch.weapon(0)),room.mem.item(ch.weapon(1)),room.mem.item(ch.weapon(2)),room.mem.item(ch.weapon(3)),
                room.mem.item(ch.helmet()),room.mem.item(ch.body_armor()),room.mem.item(ch.leg_armor())],
            colors: [room.mem[ch.equip_colors(0)],room.mem[ch.equip_colors(1)]],
            party: party.map_or(255, |p| p as u8), name:party.map_or([0;16],|_|display_name(room.mem.slice(ch.name().ptr(),16))),
            gold: party.map_or(0, |_| room.mem.get(ch.money())),
            xp: party.map_or(0, |_| room.mem.get(ch.experience())), progress:party.map_or([0;5], |_| [room.mem[ch.level()],room.mem[ch.stat_points()],room.mem[ch.strength()],room.mem[ch.dexterity()],room.mem[ch.intelligence()]]),
            bag: std::array::from_fn(|n| party.map_or(0, |_| room.mem.item(ch.item(n as u32)))),
            shop:if party==Some(1){room.network.remote_shop.map_or(0,|s|s.token)}else{0},
            stock:if party==Some(1){room.network.remote_shop.map_or([0;6],|s|s.items)}else{[0;6]},
            shelf:if party==Some(1){room.network.remote_shop.map_or(0,|s|s.shelf)}else{0},
            wheel:if party==Some(1){
                let n=i32::from(ch.number());
                let expected=match room.mem[ch.class()]{1|5|8=>5,2=>6,3=>16,7=>3,_=>0};
                let count=if room.wheel_get(n,7)==0&&room.wheel_get(n,0)==expected{expected as u8}else{0};
                [count,if count>0{room.wheel_get(n,1)as u8}else{0},room.arcane_get(n,5)as u8]
            }else{[0;3]},
            spells:std::array::from_fn(|i|if party==Some(1){if room.mem[ch.class()]==7 {match i {0..=3=>((room.hubbin_cooldown(i32::from(ch.number()),i as i32+1)+59)/60) as u16,4=>u16::from(room.hubbin_selection(ch)),_=>0}}else{room.arcane_get(i32::from(ch.number()),10+i as i32)as u16}}else{0}),
            models: std::array::from_fn(|n|if (11..=12).contains(&n) && room.hubbin_hand_hidden(ch,(n-11) as u32) {[0;6]}else{std::array::from_fn(|i|room.mem.u32(ch.model(n as u32).ptr()+i as u32*4))}),
            flags: room.mem.get(ch.flags())&CHAR_FUZZY_ON,
            more: (room.mem[ch.more_flags()]&(MORE_FLAG_DOOR|MORE_FLAG_NOSHADOW)) | if room.is_visible_companion(ch){ACTOR_TAMED_VISUAL}else{0},
            virtue: room.mem[ch.virtue_flags()]&VIRTUE_FLAG_AFTER_WATER,
            brightness: room.mem[ch.brightness()],height: room.mem[ch.height()],
            eye:room.mem.get(ch.eye_frame()),mouth:room.mem.get(ch.mouth_frame()),default_action:room.mem[ch.default_action()],
            basis: {
                let mut b=[0i16;9];let (side,front,up)=(room.mem.get(ch.side()),room.mem.get(ch.front()),room.mem.get(ch.up()));
                for (i,x) in side.into_iter().chain(front).chain(up).enumerate(){
                    if !x.is_finite()||x.abs()>3.0{#[cfg(test)] eprintln!("Host basis invalid for actor {} value={}",ch.number(),x);return None;}
                    b[i]=(x*10000.).round() as i16;
                }
                b
            },
        });
    }
    let loot_scripts:Vec<_>=LOOT_SCRIPTS.iter().chain(EFFECT_SCRIPTS.iter()).map(|&name| {
        let index=room.sdf_find_filetype(name,SDF_FILE_IS_RUN);
        (name,if index==NULL{NULL}else{room.sdf_index_get_data(index)})
    }).collect();
    for i in 0..MAX_PARTICLE as usize {
        if room.object.main_particle_on[i] == 0 { continue; }
        let p = Particle::nth(i as u32);
        // The live particle script pointer is authoritative. MAIN_PARTICLE_SCRIPT_NAME
        // is populated for save recording, not every native spawn.
        let source = room.object.main_particle_script_start[i];
        let kind = loot_scripts.iter()
            .find_map(|&(name, ptr)| (ptr != NULL && ptr == source).then_some(name));
        let Some(kind) = kind else { continue; };
        let mut script = [0u8; 8];
        script[..kind.len()].copy_from_slice(kind.as_bytes());
        let Some(reserved)=particle_kind(until_0(&script))else{continue;};
        let image_data=room.model_slot_get_ptr(p.image().ptr());
        if image_data==NULL {continue;}
        // A malformed or expired visual is not allowed to stall the world stream.
        let Some(image)=image_name(room,image_data)else{continue;};
        if kind=="PEXCLAIM"&&!talk_image(until_0(&image)){continue;}
        let Some(pos)=triple(room.mem.get(p.x()),room.mem.get(p.y()),room.mem.get(p.z()))else{continue;};
        let visual_flags=room.mem.get(p.flags())&VISUAL_FLAGS;
        let last=if visual_flags&PART_SPIN_ON!=0{pos}else{
            let Some(last)=triple(room.mem.get(p.last_x()),room.mem.get(p.last_y()),room.mem.get(p.last_z()))else{continue;};last
        };
        let (Some(width),Some(length))=(size(room.mem.get(p.width())),size(room.mem.get(p.length())))else{continue;};
        let alpha=room.mem[p.alpha()];if alpha==0{continue;}
        if visual_flags&PART_NUMBER_ON!=0&&until_0(&image)!=b"=ASCII"{continue;}
        if pos.iter().zip(last).any(|(a,b)|(*a-b).abs()>51200){continue;}
        loot.push(Loot {
            id:ids.particles[i],script,pos,last,amount:room.mem[p.number_shown()],
            item:if reserved==0{room.mem.item(p.item())}else{0},alpha,reserved,image,width,length,
            spin:room.mem.get(p.spin()),visual_flags,tint:[room.mem[p.red()],room.mem[p.green()],room.mem[p.blue()]],
        });
    }
    let frame = WorldFrame { room: room.map.map_current_room, revision: room.network.room_revision,
        tick: u64::from(room.engine.main_game_frame), actors, loot,music:room.network.audio.music,effects:room.network.audio.recent(room.network.room_revision,room.engine.main_game_frame) };
    #[cfg(test)] if !frame.valid(){eprintln!("Host invalid snapshot actors={} loot={}",frame.actors.len(),frame.loot.len());for a in &frame.actors{if !asset_ok(&a.script)||!pos_ok(a.pos)||a.id==0||a.gear.iter().chain(a.bag.iter()).any(|v|*v>4095){eprintln!("invalid actor {:?} id={} pos={:?}",String::from_utf8_lossy(&a.script),a.id,a.pos);}}}
    frame.valid().then_some(frame)
}
fn id_ok(id: u64, ids: &mut BTreeSet<u64>) -> bool { id != 0 && ids.insert(id) }
fn pos_ok(p: [i32;3]) -> bool { p.iter().all(|v| (-409600..=409600).contains(v)) }
fn asset_ok(a: &[u8;8]) -> bool {
    let name = until_0(a);
    !name.is_empty() && name.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_')
        && a[name.len()..].iter().all(|&b| b == 0)
}
impl WorldFrame {
    fn valid(&self) -> bool {
        if self.actors.len() > MAX_CHARACTER as usize || self.loot.len() > MAX_PARTICLE as usize { return false; }
        if !self.music.valid()||self.effects.len()>MAX_EFFECTS||self.effects.iter().any(|e|!e.valid())||self.effects.windows(2).any(|w|w[0].id>=w[1].id){return false;}
        let mut ids = BTreeSet::new(); let mut parties = BTreeSet::new();
        self.actors.iter().all(|a| id_ok(a.id,&mut ids)&&asset_ok(&a.script)&&pos_ok(a.pos)
            && a.gear.iter().chain(a.bag.iter()).chain(a.stock.iter()).all(|v| *v <= 4095)
            && ((a.shop==0&&a.stock==[0;6]&&a.shelf==0)||(a.shop!=0&&a.party==1&&a.shelf<=3&&a.stock.iter().any(|&v|v!=0)))
            && wheel_ok(a) && name_ok(&a.name,a.party) && a.progress[1]<=100 && (a.party!=255||a.progress==[0;5])
            && a.flags&!CHAR_FUZZY_ON==0 && a.more&!(MORE_FLAG_DOOR|MORE_FLAG_NOSHADOW|ACTOR_TAMED_VISUAL)==0 && (a.more&ACTOR_TAMED_VISUAL==0 || (a.class==255 && a.party==255 && a.hp>0))
            && a.virtue&!VIRTUE_FLAG_AFTER_WATER==0 && a.basis.iter().all(|&x|(-30000..=30000).contains(&x))
            && (a.party == 255 || a.party < 4 && parties.insert(a.party)))
        && self.loot.iter().all(|p| id_ok(p.id,&mut ids)&&asset_ok(&p.script)&&pos_ok(p.pos)&&pos_ok(p.last)
            && p.pos.iter().zip(p.last).all(|(a,b)|(*a-b).abs()<=51200)
            && particle_kind(until_0(&p.script))==Some(p.reserved)&&p.item<=4095&&(p.reserved==0||p.item==0)&&image_ok(&p.image)&&(1..=10000).contains(&p.width)&&(1..=10000).contains(&p.length)&&p.visual_flags&!VISUAL_FLAGS==0
            && (p.visual_flags&PART_NUMBER_ON==0||until_0(&p.image)==b"=ASCII") && (until_0(&p.script)!=b"PEXCLAIM"||talk_image(until_0(&p.image))))
    }
    fn encode(&self) -> Option<Vec<u8>> {
        if !self.valid() { return None; }
        let mut v=Vec::with_capacity(HEADER+self.actors.len()*ACTOR+self.loot.len()*LOOT+self.effects.len()*EFFECT_BYTES);
        v.extend_from_slice(b"SFWB"); v.extend_from_slice(&self.room.to_le_bytes());
        v.extend_from_slice(&self.revision.to_le_bytes()); v.extend_from_slice(&self.tick.to_le_bytes());
        v.extend_from_slice(&(self.actors.len() as u16).to_le_bytes()); v.extend_from_slice(&(self.loot.len() as u16).to_le_bytes());v.extend_from_slice(&self.music.encode());v.extend_from_slice(&(self.effects.len()as u16).to_le_bytes());
        for a in &self.actors {
            v.extend_from_slice(&a.id.to_le_bytes()); v.extend_from_slice(&a.script);
            for x in a.pos { v.extend_from_slice(&x.to_le_bytes()); }
            v.extend_from_slice(&[a.team,a.class,a.action,a.alpha]);
            v.extend_from_slice(&a.spin.to_le_bytes()); v.extend_from_slice(&a.frame.to_le_bytes());
            v.extend_from_slice(&[a.hp,a.mana,a.hp_max,a.mana_max]);
            for x in a.gear { v.extend_from_slice(&x.to_le_bytes()); }
            v.extend_from_slice(&a.colors); v.push(a.party);
            v.extend_from_slice(&a.gold.to_le_bytes()); v.extend_from_slice(&a.xp.to_le_bytes());v.extend_from_slice(&a.progress);v.extend_from_slice(&a.name);
            for x in a.bag { v.extend_from_slice(&x.to_le_bytes()); }
            v.extend_from_slice(&a.shop.to_le_bytes());for x in a.stock{v.extend_from_slice(&x.to_le_bytes());}v.push(a.shelf);v.extend_from_slice(&a.wheel);for x in a.spells{v.extend_from_slice(&x.to_le_bytes());}
            for slot in a.models { for n in slot {v.extend_from_slice(&n.to_le_bytes());} }
            v.extend_from_slice(&a.flags.to_le_bytes());
            v.extend_from_slice(&[a.more,a.virtue,a.brightness,a.height]);
            v.extend_from_slice(&a.eye.to_le_bytes());v.extend_from_slice(&a.mouth.to_le_bytes());v.push(a.default_action);
            for x in a.basis {v.extend_from_slice(&x.to_le_bytes());}
        }
        for p in &self.loot {
            v.extend_from_slice(&p.id.to_le_bytes()); v.extend_from_slice(&p.script);
            for x in p.pos.into_iter().chain(p.last) { v.extend_from_slice(&x.to_le_bytes()); }
            v.push(p.amount); v.extend_from_slice(&p.item.to_le_bytes()); v.extend_from_slice(&[p.alpha,p.reserved]);
            v.extend_from_slice(&p.image);
            for n in [p.width,p.length,p.spin,p.visual_flags] {v.extend_from_slice(&n.to_le_bytes());}
            v.extend_from_slice(&p.tint);
        }
        for e in &self.effects{v.extend_from_slice(&e.encode());}
        (v.len()==HEADER+self.actors.len()*ACTOR+self.loot.len()*LOOT+self.effects.len()*EFFECT_BYTES).then_some(v)
    }
        fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.len()>MAX_BYTES { return None; }
        let mut r=Reader(bytes);
        if r.take::<4>()? != *b"SFWB" { return None; }
        let room=r.u16()?; let revision=r.u64()?; let tick=r.u64()?;
        let a=usize::from(r.u16()?); let p=usize::from(r.u16()?);let music=Music::decode(r.take()?);let count=usize::from(r.u16()?);
        if a>MAX_CHARACTER as usize || p>MAX_PARTICLE as usize || count>MAX_EFFECTS||r.0.len()!=a*ACTOR+p*LOOT+count*EFFECT_BYTES { return None; }
        let mut actors=Vec::with_capacity(a); let mut loot=Vec::with_capacity(p);
        for _ in 0..a {
            let id=r.u64()?;let script=r.take()?;let pos=r.pos()?;let [team,class,action,alpha]=r.take()?;
            let spin=r.u16()?;let frame=r.u16()?;let [hp,mana,hp_max,mana_max]=r.take()?;
            let gear=r.items()?;let colors=r.take()?;let [party]=r.take()?;
            let gold=r.u16()?;let xp=r.u16()?;let progress=r.take()?;let name=r.take()?;let bag=r.items()?;let shop=r.u64()?;let stock=r.items()?;let [shelf]=r.take()?;let wheel=r.take()?;let spells=r.items()?;
            let mut models=[[0u32;6];15];
            for slot in &mut models {for n in slot {*n=u32::from_le_bytes(r.take()?);}}
            let flags=r.u16()?;let [more,virtue,brightness,height]=r.take()?;
            let eye=r.u16()?;let mouth=r.u16()?;let [default_action]=r.take()?;
            let mut basis=[0i16;9];for x in &mut basis{*x=i16::from_le_bytes(r.take()?);}
            actors.push(Actor{id,script,pos,team,class,action,alpha,spin,frame,hp,mana,hp_max,mana_max,gear,colors,party,gold,xp,progress,name,bag,shop,stock,shelf,wheel,spells,
                models,flags,more,virtue,brightness,height,eye,mouth,default_action,basis});
        }
        for _ in 0..p {
            let id=r.u64()?;let script=r.take()?;let pos=r.pos()?;let last=r.pos()?;let [amount]=r.take()?;let item=r.u16()?;let [alpha,reserved]=r.take()?;
            let image=r.take()?;let width=r.u16()?;let length=r.u16()?;let spin=r.u16()?;let visual_flags=r.u16()?;let tint=r.take()?;
            loot.push(Loot{id,script,pos,last,amount,item,alpha,reserved,image,width,length,spin,visual_flags,tint});
        }
        let mut effects=Vec::with_capacity(count);for _ in 0..count{effects.push(Effect::decode(r.take()?));}let f=Self{room,revision,tick,actors,loot,music,effects};
        (r.0.is_empty()&&f.valid()).then_some(f)
    }
}
struct Reader<'a>(&'a [u8]);
impl Reader<'_> {
    fn take<const N:usize>(&mut self)->Option<[u8;N]> { let n=self.0.get(..N)?.try_into().ok()?;self.0=self.0.get(N..)?;Some(n) }
    fn u16(&mut self)->Option<u16>{Some(u16::from_le_bytes(self.take()?))}
    fn u64(&mut self)->Option<u64>{Some(u64::from_le_bytes(self.take()?))}
    fn pos(&mut self)->Option<[i32;3]>{Some([i32::from_le_bytes(self.take()?),i32::from_le_bytes(self.take()?),i32::from_le_bytes(self.take()?)])}
    fn items<const N:usize>(&mut self)->Option<[u16;N]>{let mut a=[0;N];for v in &mut a{*v=self.u16()?;}Some(a)}
}
#[derive(Default)]
struct GuestView { frame: Option<WorldFrame> }
impl GuestView {
    fn accept(&mut self, bytes: &[u8]) -> bool {
        let Some(next)=WorldFrame::decode(bytes) else {return false;};
        if self.frame.as_ref().is_some_and(|old| next.revision<old.revision
            || next.revision==old.revision&&(next.room!=old.room||next.tick<=old.tick)) {return false;}
        self.frame=Some(next);true
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct RoomManifest {
    room: u16, revision: u64, srf: [u8;8], wallset: u8, rotation: u16,
    seed: u16, doors: [u8;5], defeated: [u8;8], water: u8, water_level: i16,
    camera_reference:[u16;3],
}
fn file_name(game: &mut Game, data: Ptr, kind: u8) -> Option<[u8;8]> {
    let number=game.sdf_find_index_by_data(data);
    if number==65535 {return None;}
    let stack=game.mem.enter();
    let name=game.mem.alloca(9);
    let ty=game.sdf_get_filename(number,name);
    let result=if ty==kind {game.mem.slice(name,8).try_into().ok()} else {None};
    game.mem.leave(stack);result
}
impl RoomManifest {
    fn capture(host: &mut Game) -> Option<Self> {
        let room=host.map.map_current_room;
        let n=i32::from(room);
        let srf=host.map_get(n,MAP_ROOM_SRF)? as Ptr;
        let name=file_name(host,srf,SDF_FILE_IS_SRF)?;
        let wallset=u8::try_from(host.map_get(n,MAP_ROOM_TWSET)?).ok()?;
        let rotation=u16::try_from(host.map_get(n,MAP_ROOM_ROTATION)?).ok()?;
        let seed=u16::try_from(host.map_get(n,MAP_ROOM_SEED)?).ok()?;
        let (doors,defeated)=host.network_room_geometry(room)?;
        Some(Self{room,revision:host.network.room_revision,srf:name,wallset,rotation,seed,doors,defeated,
            water:host.room.room_water_type,water_level:(host.room.room_water_level*100.).round() as i16,camera_reference:host.network.camera_reference})
    }
    fn encode(&self)->Vec<u8> {
        let mut b=Vec::with_capacity(MANIFEST_BYTES);
        b.extend_from_slice(b"SFM2");b.extend_from_slice(&self.room.to_le_bytes());b.extend_from_slice(&self.revision.to_le_bytes());
        b.extend_from_slice(&self.srf);b.push(self.wallset);b.extend_from_slice(&self.rotation.to_le_bytes());
        b.extend_from_slice(&self.seed.to_le_bytes());b.extend_from_slice(&self.doors);b.extend_from_slice(&self.defeated);
        b.push(self.water);b.extend_from_slice(&self.water_level.to_le_bytes());
        for v in self.camera_reference{b.extend_from_slice(&v.to_le_bytes());}b
    }
        fn decode(b:&[u8])->Option<Self>{
        if b.len()!=MANIFEST_BYTES||b.get(..4)?!=b"SFM2"{return None;}
        let m=Self{
            room:u16::from_le_bytes(b[4..6].try_into().ok()?),revision:u64::from_le_bytes(b[6..14].try_into().ok()?),
            srf:b[14..22].try_into().ok()?,wallset:b[22],rotation:u16::from_le_bytes(b[23..25].try_into().ok()?),
            seed:u16::from_le_bytes(b[25..27].try_into().ok()?),doors:b[27..32].try_into().ok()?,defeated:b[32..40].try_into().ok()?,
            water:b[40],water_level:i16::from_le_bytes(b[41..43].try_into().ok()?),
            camera_reference:[u16::from_le_bytes(b[43..45].try_into().ok()?),u16::from_le_bytes(b[45..47].try_into().ok()?),u16::from_le_bytes(b[47..49].try_into().ok()?)],
        };
        (m.room<MAX_MAP_ROOM&&asset_ok(&m.srf)&&m.wallset<=1&&m.seed<=255&&m.water<=WATER_TYPE_SAND&&(-5000..=5000).contains(&m.water_level)&& (MIN_CAMERA_Y..=MAX_CAMERA_Y).contains(&m.camera_reference[1]) && (1000..=7500).contains(&m.camera_reference[2])).then_some(m)
    }
}

/// The room description remains fixed for one room revision. New state replaces
/// the previous frame instead of queueing unbounded work for a slow recipient.
pub(super) struct WorldOutbox {
    tick:u32,
    room: u16,
    revision: u64,
    manifest: Vec<u8>,
    frame: Vec<u8>,
}
impl Game {
    pub(crate) fn network_publish_world_frame(&mut self) {
        if self.network.entity_ids.is_none() { return; }
        self.network_refresh_remote_shop();
        let room = self.map.map_current_room;
        let revision = self.network.room_revision;
        let tick = self.engine.main_game_frame;
        if room >= self.map.num_map_room {
            self.network.world_outbox = None;
            return;
        }
        let new_room = self.network.world_outbox.as_ref()
            .is_none_or(|out| out.room != room || out.revision != revision);
        if !new_room && !tick.is_multiple_of(3) { return; }
        let Some(frame) = capture(self).and_then(|frame| frame.encode()) else {
            self.network.world_outbox = None;
            return;
        };
        if new_room {
            self.network.world_outbox = RoomManifest::capture(self).map(|m| WorldOutbox {
                tick, room, revision, manifest: m.encode(), frame,
            });
        } else if let Some(out) = self.network.world_outbox.as_mut() {
            out.frame = frame;
            out.tick=tick;
        }
    }
    pub(super) fn network_world_stamp(&self)->Option<(u16,u64,u32)>{let out=self.network.world_outbox.as_ref()?;Some((out.room,out.revision,out.tick))}
    // The transport reads only the latest complete room/frame pair.
    #[allow(dead_code)]
    pub(crate) fn network_world_bytes(&self) -> Option<(&[u8], &[u8])> {
        let out = self.network.world_outbox.as_ref()?;
        Some((&out.manifest, &out.frame))
    }
}
#[test]
fn native_host_world_frame_replication_updates_loot_and_hero_progress_once() {
    let mut room=TestRoom::new();room.set_water(WATER_TYPE_WATER,-50.);
    let local=room.spawn_player([0.,-20.],0);let remote=room.spawn_player([8.,0.],5);
    room.mem.set_u16(LOCAL_PLAYER_CHARACTER,local.number());room.reserve_remote_for_test(1,remote);
    room.mem.set(local.money(),100);room.mem.set(remote.money(),500);
    room.mem.set_item(remote.item(5),300);
    room.network_track_existing_entities_for_test();
    let z=room.room_heightmap_height(room.common.roombuffer,0.,0.);
    room.call_with_floats("PCOIN.EFFECT",&[1],&[0.,0.,z]);
    for _ in 0..600 {room.play(1);if room.particles("PCOIN").iter().all(|p|room.mem.get(p.flags())&PART_CHAR_COLLISION_ON!=0){break;}}
    let before=capture(&room).expect("native host capture");
    let coins:Vec<_>=before.loot.iter().filter(|p|until_0(&p.script)==b"PCOIN").collect();assert_eq!(coins.len(),1);let coin_id=coins[0].id;
    let hero_id=before.actors.iter().find(|a|a.party==1).unwrap().id;
    let bytes=before.encode().unwrap();
    let mut one=GuestView::default();let mut two=GuestView::default();
    assert!(one.accept(&bytes)&&two.accept(&bytes));
    assert_eq!(one.frame,two.frame);
    assert_eq!(one.frame.as_ref().unwrap().actors.iter().find(|a|a.party==1).unwrap().bag[5],300);
    for _ in 0..300 {
        let Some(p)=room.particles("PCOIN").first().copied() else {break;};
        let [x,y]=room.place(remote);let delta=[room.mem.get(p.x())-x,room.mem.get(p.y())-y];
        room.network.remote_slots[1].as_mut().unwrap().axes=delta.map(|v|if v>0.15{1}else if v< -0.15{-1}else{0});
        room.play(1);
    }
    assert!(room.particles("PCOIN").is_empty());
    let enemy=room.spawn("CPORC",[-22.,15.],TEAM_MONSTER,0);
    let after=capture(&room).unwrap();let next=after.encode().unwrap();
    let enemy_id=room.network.entity_ids.as_ref().unwrap().characters[enemy.number() as usize];
    assert!(after.actors.iter().any(|a|a.id==enemy_id&&until_0(&a.script)==b"CPORC"));
    assert!(one.accept(&next)&&two.accept(&next));assert_eq!(one.frame,two.frame);
    assert!(after.loot.iter().all(|p|p.id!=coin_id));
    let guest_hero=one.frame.as_ref().unwrap().actors.iter().find(|a|a.party==1).unwrap();
    assert_eq!((guest_hero.id,guest_hero.gold,guest_hero.bag[5]),(hero_id,501,300));
    let collected_gold=guest_hero.gold;
    assert!(!one.accept(&bytes)&&!two.accept(&bytes)); // a delayed frame cannot resurrect the coin
    assert_eq!(one.frame,two.frame);
    room.call_with_floats("PCOIN.EFFECT",&[1],&[0.,0.,z]);
    let new=capture(&room).unwrap();let coins:Vec<_>=new.loot.iter().filter(|p|until_0(&p.script)==b"PCOIN").collect();assert_eq!(coins.len(),1);assert_ne!(coins[0].id,coin_id);
    println!("Host world frame: {} actors, coin {} removed, remote hero {} has {} gold",
        before.actors.len(),coin_id,hero_id,collected_gold);
}

#[test]
fn native_hubbin_remote_slot_selects_vanish_and_snapshot_has_cooldown() {
    let mut room=TestRoom::new();room.set_water(WATER_TYPE_WATER,-50.);
    let local=room.spawn_player([0.,-20.],0);
    let remote=room.spawn_player([8.,0.],7);
    room.mem.set_u16(LOCAL_PLAYER_CHARACTER,local.number());
    room.reserve_remote_for_test(1,remote);
    room.network_track_existing_entities_for_test();
    room.play(8);
    room.network.remote_slots[1].as_mut().unwrap().held=1;
    room.play(17);
    let open=capture(&room).unwrap();
    let a=open.actors.iter().find(|a|a.party==1).unwrap();
    assert_eq!(a.wheel[0],3);
    assert_eq!(a.spells[4],1);
    room.network.remote_slots[1].as_mut().unwrap().wheel_aim=[-87,50];
    room.play(2);
    let picked=capture(&room).unwrap();
    assert_eq!(picked.actors.iter().find(|a|a.party==1).unwrap().wheel[1],3);
    room.network.remote_slots[1].as_mut().unwrap().held=0;
    room.play(2);
    assert_eq!(room.mem[remote.chosen()],3);
    assert!(!room.hubbin_hidden(remote));
    room.network.remote_slots[1].as_mut().unwrap().held=1;
    room.play(3);
    room.network.remote_slots[1].as_mut().unwrap().held=0;
    room.play(2);
    assert!(room.hubbin_hidden(remote));
    let frame=capture(&room).unwrap();
    let bytes=frame.encode().unwrap();let mut view=GuestView::default();assert!(view.accept(&bytes));
    let a=view.frame.as_ref().unwrap().actors.iter().find(|a|a.party==1).unwrap();
    assert_eq!(a.alpha,48);
    assert_eq!(a.spells[2],15);
    assert_eq!(a.spells[4],3);
    assert_eq!(a.wheel[0],0);
    assert_eq!(room.mem[local.alpha()],255);
    let mut invalid=frame.clone();invalid.actors.iter_mut().find(|a|a.party==1).unwrap().spells[2]=16;
    assert!(!invalid.valid());
}


#[test]
fn world_frame_decoder_rejects_truncation_duplicate_ids_and_reordered_rooms() {
    let mut room=TestRoom::new();room.spawn_player([0.,0.],0);
    room.network_track_existing_entities_for_test();
    let mut view=capture(&room).unwrap();let bytes=view.encode().unwrap();
    for n in 0..bytes.len(){assert!(WorldFrame::decode(&bytes[..n]).is_none());}
    let mut extra=bytes.clone();extra.push(0);assert!(WorldFrame::decode(&extra).is_none());
    let mut guest=GuestView::default();assert!(guest.accept(&bytes));
    view.actors.push(view.actors[0].clone());assert!(view.encode().is_none());view.actors.pop();
    view.room=view.room.wrapping_add(1);view.tick+=1;
    assert!(!guest.accept(&view.encode().unwrap()));
    view.revision+=1;assert!(guest.accept(&view.encode().unwrap()));
    assert!(!guest.accept(&bytes));
}

impl Game {
    pub(crate) fn network_guest_tamed_characters(&self)->Vec<Character>{self.network.guest_projection.as_ref().map_or_else(Vec::new,|p|p.tamed_characters())}
    pub(crate) fn network_guest_readonly(&self)->bool {self.network.guest_projection.is_some()}

    pub(crate) fn network_guest_stamp(&self)->Option<(u16,u64)>{
        self.network.guest_projection.as_ref()?.stamp()
    }

    pub(crate) fn network_guest_shop(&self,party:u8)->Option<(u64,[u16;6])>{self.network.guest_projection.as_ref()?.shop(party)}
    pub(crate) fn network_guest_ability(&self)->Option<(u8,[u8;3],[u16;9])>{self.network.guest_projection.as_ref()?.ability()}
    pub(crate) fn network_guest_shelf(&self,party:u8)->u8{self.network.guest_projection.as_ref().map_or(0,|p|p.shelf(party))}
    pub(crate) fn network_guest_inventory(&self,party:u8)->Option<[u16;23]>{
        self.network.guest_projection.as_ref()?.inventory(party)
    }
    pub(crate) fn network_guest_stats(&self,party:u8)->Option<GuestStats> {
        self.network.guest_projection.as_ref()?.stats(party)
    }

    pub(crate) fn network_guest_camera_reference(&self)->Option<[u16;3]>{self.network.guest_projection.as_ref()?.camera_reference()}
    pub(crate) fn network_guest_room_is(&self,name:&[u8])->bool{self.network.guest_projection.as_ref().is_some_and(|p|p.room_is(name))}
    pub(crate) fn network_guest_visual_focus(&self,party:u8)->Option<[f32;3]>{self.network.guest_projection.as_ref()?.visual_focus(self,party)}
    pub(crate) fn network_guest_focus(&self,party:u8)->Option<[f32;3]> {
        self.network.guest_projection.as_ref()?.focus(party)
    }
    pub(crate) fn network_guest_begin_visual(&mut self,party:u8)->Option<[f32;3]>{
        let projection=self.network.guest_projection.take()?;
        let focus=projection.begin_visual(self,party);
        self.network.guest_projection=Some(projection);
        focus
    }
    pub(crate) fn network_guest_end_visual(&mut self){
        if let Some(projection)=self.network.guest_projection.take(){
            projection.end_visual(self);
            self.network.guest_projection=Some(projection);
        }
    }

    /// Receive state only in an explicitly prepared isolated guest world.
    /// No production path activates this until authenticated sessions exist.
    #[allow(dead_code)]
    pub(crate) fn network_receive_guest_frame(&mut self, manifest: &[u8], frame: &[u8]) -> bool {
        let Some(mut projection)=self.network.guest_projection.take() else {return false;};
        let accepted=projection.show(self,manifest,frame);
        self.network.guest_projection=Some(projection);
        accepted
    }
}