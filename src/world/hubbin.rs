// Room-local Hubbin trickster state. The host runs this before native item input;
// guests only display the authoritative position and visual alpha.
use crate::prelude::*;

const HUBBIN: u8 = 7;
const JUMP: u16 = 1;
const HOLD: u32 = 12;
const SHADOW_TIME: u32 = 180;
const SHADOW_COOLDOWN: u32 = 600;
const REVEAL_LOCK: u32 = 120;
const VANISH_TIME: u32 = 300;
const VANISH_COOLDOWN: u32 = 900;

#[derive(Clone, Copy)]
struct DaggerFlight {
    particle: u16,
    hand:u32,
    item:u16,
    origin: [f32; 3],
    forward: [f32; 2],
    age: u8,
    returning: bool,
}

#[derive(Clone, Copy)]
struct ThrowPose { hand:u32, item:u16, action:u8, released:bool }

#[derive(Clone, Copy, Default)]
struct Trickster {
    hold: Option<(u32, u32)>,
    arts_button: Option<u32>,
    hidden_until: u32,
    shadow_ready: u32,
    vanish_ready: u32,
    throw_pose: Option<ThrowPose>,
    flight: Option<DaggerFlight>,
    box_cast: Option<(u16,u32)>,
    box_trigger: Option<u32>,
    box_ready: u32,
    reveal_ready: u32,
}

#[derive(Clone)]
pub struct HubbinState {
    actors: [Trickster; MAX_CHARACTER as usize],
    distractions: [(u32,u32); MAX_CHARACTER as usize],
}
impl Default for HubbinState {
    fn default() -> Self { Self { actors: [Trickster::default(); MAX_CHARACTER as usize], distractions:[(0,0);MAX_CHARACTER as usize] } }
}
impl HubbinState {
    pub fn forget(&mut self, number: u16) { self.actors[number as usize] = Trickster::default(); self.distractions[number as usize]=(0,0); }
    pub fn forget_all(&mut self) { *self = Self::default(); }
    pub(crate) fn cancel_hold(&mut self, number: u16) { self.actors[number as usize].hold = None; self.actors[number as usize].arts_button=None; }
    pub(crate) fn delay_for_practice(&mut self, elapsed: u32) {
        for state in &mut self.actors {
            state.hold = None;
            state.arts_button=None;
            if let Some((id,tick))=state.box_cast {state.box_cast=Some((id,tick.saturating_add(elapsed)));}
            if let Some(tick)=state.box_trigger {state.box_trigger=Some(tick.saturating_add(elapsed));}
            for time in [&mut state.hidden_until, &mut state.shadow_ready, &mut state.vanish_ready, &mut state.box_ready, &mut state.reveal_ready] {
                if *time != 0 { *time = time.saturating_add(elapsed); }
            }
        }
        for (end,immune) in &mut self.distractions {if *end!=0{*end=end.saturating_add(elapsed);}if *immune!=0{*immune=immune.saturating_add(elapsed);}}
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum JumpInput { Native, Waiting, Tap, Shadow }

impl Game {
    fn hubbin_player(&self, ch: Character) -> bool {
        self.mem[ch.class()] == HUBBIN && self.mem[ch.team()] == TEAM_GOOD
            && self.mem[ch.hits()] > 0 && self.is_local_player(ch.number() as i32)
            && self.object.main_character_on[ch.number() as usize] != 0
    }
    pub(crate) fn hubbin_hidden(&self, ch: Character) -> bool {
        self.hubbin_player(ch) && self.engine.main_game_frame < self.hubbin.actors[ch.number() as usize].hidden_until
    }
    pub(crate) fn hubbin_reveal(&mut self, ch: Character) {
        if self.hubbin_hidden(ch) {
            let state = &mut self.hubbin.actors[ch.number() as usize];
            state.hidden_until = 0;
            state.reveal_ready = self.engine.main_game_frame.saturating_add(REVEAL_LOCK);
        }
    }
    fn hubbin_ready(&self, ch: Character) -> bool {
        let flags = self.mem.get(ch.flags());
        self.hubbin_player(ch) && self.mem.get(ch.petrify_timer()) == 0
            && self.mem.get(ch.mount()) >= MAX_CHARACTER
            && flags & (CHAR_IN_WATER | CHAR_HOVER_ON | CHAR_ON_PLATFORM) == 0
            && flags & CHAR_ON_GROUND != 0
            && matches!(self.mem[ch.action()], ACTION_STAND | ACTION_WALK)
            && self.mem[ch.alpha()] == 255
    }
    fn hubbin_shadow_ready(&self, ch: Character) -> bool {
        let state = &self.hubbin.actors[ch.number() as usize];
        let now = self.engine.main_game_frame;
        self.hubbin_ready(ch) && now >= state.shadow_ready
            && now >= state.reveal_ready && now >= state.hidden_until
    }
    /// Use native terrain and living solid bodies for each quarter-foot swept sample.
    /// Refuse rather than moving across a wall, platform, ledge, gap, or occupied endpoint.
    fn hubbin_shadow_destination(&self,ch:Character)->Option<[f32;3]> {self.hubbin_safe_destination(ch,5.5)}
    fn hubbin_safe_destination(&self, ch: Character, distance: f32) -> Option<[f32; 3]> {
        let [x,y,z] = self.mem.get(ch.position());
        let [fx,fy] = [self.mem.get(ch.front_x()),self.mem.get(ch.front_y())];
        let length = fx.hypot(fy);
        if !length.is_finite() || length < 0.5 { return None; }
        let r = self.mem.get(ch.box_size()) + 0.1;
        let height = f32::from(self.mem[ch.height()]);
        let floor = |x,y| self.room_heightmap_height(self.common.roombuffer,x,y);
        let steps=(distance*4.0).ceil() as u32;
        for step in 1..=steps {
            let d = distance*step as f32/steps as f32;
            let [px,py] = [x+fx/length*d,y+fy/length*d];
            let fz = floor(px,py);
            if (fz-z).abs()>0.65 {return None;}
            for j in 0..8 {
                let a=j as f32*std::f32::consts::FRAC_PI_4;
                if (floor(px+a.cos()*r,py+a.sin()*r)-fz).abs()>0.65 {return None;}
            }
            for i in 0..MAX_CHARACTER {
                let foe=Character::nth(i as u32);
                if foe==ch || self.object.main_character_on[i as usize]==0
                    || self.mem[foe.hits()]==0 || self.mem.get(foe.flags())&CHAR_NO_COLLISION!=0 {continue;}
                let [tx,ty,tz]=self.mem.get(foe.position());
                let th=f32::from(self.mem[foe.height()]);
                if tz<fz+height && tz+th>fz && (tx-px).hypot(ty-py)<r+self.mem.get(foe.box_size()) {
                    return None;
                }
            }
        }
        let px=x+fx/length*distance; let py=y+fy/length*distance;
        Some([px,py,floor(px,py)])
    }
    fn hubbin_shadow(&mut self, ch: Character) -> bool {
        if !self.hubbin_shadow_ready(ch) { return false; }
        let Some(dest)=self.hubbin_shadow_destination(ch) else { return false; };
        self.mem.set(ch.position(),dest);
        self.mem.set(ch.goto(),[dest[0],dest[1]]);
        self.mem.set(ch.velocity(),[0.0;3]);
        let now=self.engine.main_game_frame;
        let state=&mut self.hubbin.actors[ch.number() as usize];
        state.hidden_until=now.saturating_add(SHADOW_TIME);
        state.reveal_ready=state.hidden_until.saturating_add(REVEAL_LOCK);
        state.shadow_ready=now.saturating_add(SHADOW_COOLDOWN);
        self.hubbin_drop_enemy_pursuit(ch);
        true
    }
    /// Vanish has an independent cooldown. It cannot stack with Shadow Jump.
    pub(super) fn hubbin_vanish(&mut self, ch: Character) -> bool {
        if !self.hubbin_ready(ch) {return false;}
        let now=self.engine.main_game_frame;
        let state=&mut self.hubbin.actors[ch.number() as usize];
        if now<state.hidden_until || now<state.vanish_ready || now<state.reveal_ready {return false;}
        state.hidden_until=now.saturating_add(VANISH_TIME);
        state.reveal_ready=state.hidden_until.saturating_add(REVEAL_LOCK);
        state.vanish_ready=now.saturating_add(VANISH_COOLDOWN);
        self.hubbin_drop_enemy_pursuit(ch);
        true
    }
    fn hubbin_dagger_hand(&self,ch:Character)->Option<(u32,u16)> {
        (0..2).find_map(|i| {
            let item=self.mem.item(ch.weapon(i));
            (self.item.types.family(i32::from(item))&248==136 && self.mem[ch.throw_state(i)]!=255).then_some((i,item))
        })
    }
    pub(crate) fn hubbin_hand_hidden(&self,ch:Character,hand:u32)->bool {
        self.hubbin_player(ch) && self.hubbin.actors[ch.number() as usize].flight
            .is_some_and(|f| f.hand==hand && self.mem.item(ch.weapon(hand))==f.item)
    }
    fn hubbin_throw_locked(&self,ch:Character)->bool {
        let state=&self.hubbin.actors[ch.number() as usize];
        self.hubbin_player(ch) && (state.flight.is_some() || state.throw_pose.is_some())
    }
    pub(super) fn hubbin_attack_button_locked(&self,ch:Character,button:u32)->bool {
        if !self.hubbin_throw_locked(ch) {return false;}
        let item=self.mem.item(ch.weapon(button));
        let family=self.item.types.family(i32::from(item));
        item==0 || matches!(family,8|9|33|56..=63|136..=255)
            || self.item.types.get(i32::from(item)).is_some_and(|t| t.flags&1!=0)
    }
    /// Actual overhand throw animation, with release on its native attack frame.
    pub(super) fn hubbin_throw_dagger(&mut self,ch:Character)->bool {
        if !self.hubbin_ready(ch) || self.hubbin_throw_locked(ch) {return false;}
        let Some((hand,item))=self.hubbin_dagger_hand(ch) else{return false;};
        let action=ACTION_BASH_LEFT | hand as u8;
        self.hubbin.actors[ch.number() as usize].throw_pose=Some(ThrowPose{hand,item,action,released:false});
        self.mem[ch.action()]=action;
        self.mem[ch.default_action()]=ACTION_STAND;
        self.hubbin_reveal(ch);
        true
    }
    pub(super) fn hubbin_throw_frame(&mut self,ch:Character,action:u8,events:u8)->bool {
        let i=ch.number() as usize;
        let Some(pose)=self.hubbin.actors[i].throw_pose else{return false;};
        if action!=pose.action || self.mem[ch.action()]!=pose.action {return false;}
        if events&8!=0 && !pose.released {
            self.hubbin.actors[i].throw_pose=Some(ThrowPose{released:true,..pose});
            if self.mem.item(ch.weapon(pose.hand))==pose.item {
                self.hubbin_release_dagger(ch,pose.hand,pose.item);
            }
        }
        true
    }
    fn hubbin_release_dagger(&mut self,ch:Character,hand:u32,item:u16)->bool {
        let now=self.engine.main_game_frame;
        let i=ch.number() as usize;
        let old_index=self.item.global_item_index;
        let old_data=self.script.current_object_data;
        let old_damage=self.item.damage;
        self.item.global_item_index=item;
        self.script.current_object_data=ch.ptr();
        let named=self.item_get_type_name(item);
        let dice=self.item.damage;
        self.item.global_item_index=old_index;
        self.script.current_object_data=old_data;
        self.item.damage=old_damage;
        if !named {return false;}
        let low=dice[1].max(0);let high=dice[2].max(low);
        let roll=low+i32::from(self.random_number())%(high-low+1);
        let variant=(item&7) as u8;
        let extras=match variant{1=>1,2..=4=>2,7=>3,_=>0};
        let damage=((roll+i32::from(self.mem[ch.dexterity()]/15).min(3)+extras)*55/100).clamp(1,12) as u8;
        let wound=u8::from(variant==6);
        let kind=match variant{2=>3,3=>4,4=>5,_=>0};
        let [x,y,z]=self.mem.get(ch.position());
        let [fx,fy]=[self.mem.get(ch.front_x()),self.mem.get(ch.front_y())];
        let len=fx.hypot(fy);
        if !len.is_finite() || len<0.5{return false;}
        let dir=[fx/len,fy/len];
        let origin=[x+dir[0],y+dir[1],z+f32::from(self.mem[ch.height()])*0.65];
        let script=self.sdf_find_filetype("PHBDAGR",SDF_FILE_IS_RUN);
        let image=self.sdf_find_filetype("=HBRET",SDF_FILE_IS_RGB);
        if script==NULL || image==NULL{return false;}
        self.object.global_spawn_owner=ch.number();
        self.object.global_spawn_team=TEAM_GOOD;
        let ptr=self.obj_spawn(PARTICLE,origin[0],origin[1],origin[2],self.sdf_index_get_data(script),MAX_PARTICLE);
        let Some(part)=Particle::from_ptr(ptr) else{return false;};
        self.mem.set(part.image(),self.sdf_index_get_data(image));
        self.mem.set(part.flags(),PART_CHAR_COLLISION_ON|PART_WALL_COLLISION_ON|PART_SPIN_ON);
        self.mem.set(part.width(),1.1);self.mem.set(part.length(),1.45);
        self.mem.set(part.collision_size(),0.25);
        self.mem.set(part.spin_velocity(),4096);
        self.mem[part.damage_type()]=kind;
        self.mem[part.misc(3)]=variant;
        self.mem[part.misc(6)]=damage;self.mem[part.misc(7)]=wound;
        self.mem.set(part.event_timer(),90);
        self.mem.set(part.velocity_x(),dir[0]*0.5);
        self.mem.set(part.velocity_y(),dir[1]*0.5);
        self.particle_set_model(part.ptr(),if hand==0 {ch.left_model().ptr()}else{ch.right_model().ptr()});
        self.object.weapon_contacts.register(part.number(),super::object::WeaponStrike{owner:ch.number(),tick:now,frame:0,bone:254});
        self.hubbin_reveal(ch);
        let state=&mut self.hubbin.actors[i];
        state.flight=Some(DaggerFlight{particle:part.number(),hand,item,origin,forward:dir,age:0,returning:false});

        true
    }
    fn hubbin_update_dagger(&mut self,ch:Character) {
        let i=ch.number() as usize;
        let Some(mut flight)=self.hubbin.actors[i].flight else{return;};
        let p=Particle::nth(flight.particle as u32);
        let script=self.sdf_find_filetype("PHBDAGR",SDF_FILE_IS_RUN);
        if script==NULL || self.object.main_particle_on[flight.particle as usize]==0
            || self.object.main_particle_script_start[flight.particle as usize]!=self.sdf_index_get_data(script)
            || self.mem.get(p.owner())!=ch.number() {
            self.hubbin.actors[i].flight=None;return;
        }
        if self.mem.item(ch.weapon(flight.hand))!=flight.item {self.obj_destroy(p.ptr());self.hubbin.actors[i].flight=None;return;}
        flight.age=flight.age.saturating_add(1);
        let blocked=self.mem[p.misc(0)]!=0;
        if flight.returning && (blocked || flight.age>=78) {self.obj_destroy(p.ptr());self.hubbin.actors[i].flight=None;return;}
        if !flight.returning && (blocked || flight.age>=30) {
            flight.returning=true;
            self.mem[p.misc(0)]=0;
            self.object.weapon_contacts.forget_particle(p.number());
            self.object.weapon_contacts.register(p.number(),super::object::WeaponStrike{owner:ch.number(),tick:self.engine.main_game_frame,frame:1,bone:254});
        }
        let pos=[self.mem.get(p.x()),self.mem.get(p.y()),self.mem.get(p.z())];
        let velocity=if !flight.returning {
            let t=f32::from(flight.age+1)/30.;
            let d=12.*t;
            let side=2.5*(std::f32::consts::PI*t).sin();
            let next=[flight.origin[0]+flight.forward[0]*d-flight.forward[1]*side,
                      flight.origin[1]+flight.forward[1]*d+flight.forward[0]*side,
                      flight.origin[2]+0.7*(std::f32::consts::PI*t).sin()];
            std::array::from_fn(|i|(next[i]-pos[i]).clamp(-0.75,0.75))
        } else {
            let mut hero=self.mem.get(ch.position());hero[2]+=f32::from(self.mem[ch.height()])*0.65;
            let delta:[f32;3]=std::array::from_fn(|i|hero[i]-pos[i]);
            let d=(delta.iter().map(|x|x*x).sum::<f32>()).sqrt();
            if d<1.0 {self.obj_destroy(p.ptr());self.hubbin.actors[i].flight=None;return;}
            let speed=(d*0.22).clamp(0.25,0.8);
            delta.map(|v|v/d*speed)
        };
        self.mem.set(p.velocity_x(),velocity[0]);
        self.mem.set(p.velocity_y(),velocity[1]);
        self.mem.set(p.velocity_z(),velocity[2]);
        self.hubbin.actors[i].flight=Some(flight);
    }

    /// A box uses a real character model, but does not block the owner or other players.
    pub(super) fn hubbin_place_box(&mut self,ch:Character)->bool {
        if !self.hubbin_ready(ch) || self.hubbin_throw_locked(ch) {return false;}
        let i=ch.number() as usize;
        let now=self.engine.main_game_frame;
        if now<self.hubbin.actors[i].box_ready || self.hubbin.actors[i].box_cast.is_some() {return false;}
        let Some(dest)=self.hubbin_safe_destination(ch,2.6) else{return false;};
        let script=self.sdf_find_filetype("CHBBOX",SDF_FILE_IS_RUN);
        if script==NULL{return false;}
        self.object.global_spawn_team=TEAM_GOOD;
        self.object.global_spawn_owner=ch.number();
        let ptr=self.obj_spawn(CHARACTER,dest[0],dest[1],dest[2],self.sdf_index_get_data(script),MAX_CHARACTER);
        let Some(decoy)=Character::from_ptr(ptr) else{return false;};
        // A transient decoy is not a follower, not a saveable pet.
        self.mem.set(decoy.owner(),MAX_CHARACTER);
        self.mem.set(decoy.goto(),[dest[0],dest[1]]);
        self.hubbin_reveal(ch);
        let s=&mut self.hubbin.actors[i];
        s.box_cast=Some((decoy.number(),now));
        s.box_trigger=None;
        s.box_ready=now.saturating_add(720);
        true
    }
    fn hubbin_box_target(&self,boxer:Character,foe:Character)->bool {
        if self.object.main_character_on[foe.number() as usize]==0
            || !matches!(self.mem[foe.team()],TEAM_MONSTER|TEAM_EVIL)
            || self.mem[foe.hits()]==0 || self.mem.get(foe.owner())<MAX_CHARACTER
            || self.mem.get(foe.invincible_timer())>=1000 {return false;}
        let a=self.mem.get(boxer.position());
        let b=self.mem.get(foe.position());
        if (a[0]-b[0]).hypot(a[1]-b[1])>2.8+self.mem.get(foe.box_size()).min(1.5)
            || (a[2]-b[2]).abs()>2.0 {return false;}
        for step in 1..8 {
            let q=step as f32/8.;
            let p:[f32;3]=std::array::from_fn(|i|a[i]+(b[i]-a[i])*q);
            if self.room_heightmap_height(self.common.roombuffer,p[0],p[1])>p[2]+0.8 {return false;}
        }
        true
    }
    fn hubbin_box_can_distract(&mut self,foe:Character)->bool {
        let name=self.mem.slice(MAIN_CHARACTER_SCRIPT_NAME+u32::from(foe.number())*8,8);
        if matches!(name,b"CKRATK\0\0"|b"CKGRAVE\0"|b"CGURMFR\0"|b"CGURMBK\0"|b"CSOVJAG\0"|b"CJROOTBS"|b"CDWEAVE\0"|b"CDTOMB\0\0"|b"CDWBRUTE"|b"CWTSENT\0"|b"CWTMAGUS"|b"CHOLLOW\0"|b"CDEVOUR\0"|b"CDRAGON\0")
            || self.map_get(0,MAP_ROOM_CURRENT).and_then(|n|self.map_get(n,MAP_ROOM_FLAGS)).is_some_and(|flags|flags&MAP_ROOM_FLAG_BOSS as i32!=0) {return false;}
        self.mem.get(foe.petrify_timer())==0 && self.mem.get(foe.invincible_timer())==0 && self.engine.main_game_frame>=self.hubbin.distractions[foe.number() as usize].1
    }
    pub(crate) fn hubbin_distracted(&self,foe:Character)->bool {
        matches!(self.mem[foe.team()],TEAM_MONSTER|TEAM_EVIL) && self.engine.main_game_frame<self.hubbin.distractions[foe.number() as usize].0
    }
    fn hubbin_update_box(&mut self,ch:Character) {
        let i=ch.number() as usize;
        let Some((id,started))=self.hubbin.actors[i].box_cast else{return;};
        let actor=Character::nth(id as u32);
        let script=self.sdf_find_filetype("CHBBOX",SDF_FILE_IS_RUN);
        let now=self.engine.main_game_frame;
        if self.object.main_character_on[id as usize]==0 || self.mem[actor.hits()]==0
            || script==NULL || self.object.main_character_script_start[id as usize]!=self.sdf_index_get_data(script)
            || self.mem.get(actor.owner())!=MAX_CHARACTER {
            self.hubbin.actors[i].box_cast=None;self.hubbin.actors[i].box_trigger=None;return;
        }
        if let Some(trigger)=self.hubbin.actors[i].box_trigger {
            let age=now.saturating_sub(trigger);
            if age>=43 {
                self.character_event(actor,EVENT_SECONDARY_TIMER);
                self.hubbin.actors[i].box_cast=None;
                self.hubbin.actors[i].box_trigger=None;
                return;
            }
            if age!=5{return;}
        } else {
            if now.saturating_sub(started)>=494 {
                self.obj_destroy(actor.ptr()); self.hubbin.actors[i].box_cast=None;return;
            }
            if now.saturating_sub(started)<14{return;}
            if !(0..MAX_CHARACTER).map(|n|Character::nth(n as u32)).any(|foe|self.hubbin_box_target(actor,foe)){return;}
            self.hubbin.actors[i].box_trigger=Some(now);
            self.mem[actor.action()]=ACTION_BASH_LEFT;
            self.mem[actor.default_action()]=ACTION_KNOCK_OUT_BEGIN;
            return;
        }
        let victims:Vec<Character>=(0..MAX_CHARACTER).map(|n| Character::nth(n as u32))
            .filter(|&foe|self.hubbin_box_target(actor,foe)).collect();
        let damage=3+u16::from(self.mem[ch.dexterity()].min(50)/20);
        let [bx,by,_]=self.mem.get(actor.position());
        for foe in victims {
            if self.hubbin_box_can_distract(foe) {
                self.hubbin.distractions[foe.number() as usize]=(now.saturating_add(45),now.saturating_add(225));
                self.mem.set(foe.target(),MAX_CHARACTER);
                if matches!(self.mem[foe.action()],ACTION_STAND|ACTION_WALK) {
                    self.mem.set(foe.goto(),[bx,by]);self.mem.set(foe.ai_timer(),1);
                }
            }
            self.damage_character_by(ch.number() as i32,foe.number() as i32,((crate::world::damage::DAMAGE_BASH as i32)<<16)|(i32::from(damage)<<8));
        }
        self.character_event(actor,EVENT_THIRDIARY_TIMER);
    }

    fn hubbin_drop_enemy_pursuit(&mut self, ch: Character) {
        // Stop existing enemy pursuit, but leave committed attacks and damage intact.
        for i in 0..MAX_CHARACTER {
            let foe=Character::nth(i as u32);
            if self.object.main_character_on[i as usize]!=0
                && matches!(self.mem[foe.team()],TEAM_MONSTER|TEAM_EVIL)
                && self.mem.get(foe.target())==ch.number()
            {
                self.mem.set(foe.target(),MAX_CHARACTER);
                if matches!(self.mem[foe.action()],ACTION_STAND|ACTION_WALK) {
                    let [x,y,_]=self.mem.get(foe.position());
                    self.mem.set(foe.goto(),[x,y]); self.mem.set(foe.ai_timer(),1);
                }
            }
        }
    }
    pub(crate) fn hubbin_cooldown(&self,number:i32,art:i32)->i32 {
        if !(0..MAX_CHARACTER as i32).contains(&number){return 0;}
        let ch=Character::nth(number as u32);
        if !self.hubbin_player(ch){return 0;}
        let state=&self.hubbin.actors[number as usize];
        if art==1 {
            return state.flight.map_or(i32::from(state.throw_pose.is_some()),|f| i32::from(78u8.saturating_sub(f.age)).max(1));
        }
        let ready=match art{2=>state.box_ready,3=>state.vanish_ready,4=>state.shadow_ready,_=>return 0};
        ready.saturating_sub(self.engine.main_game_frame) as i32
    }
    pub(crate) fn hubbin_selection(&self,ch:Character)->u8 {match self.mem[ch.chosen()]{i @ 1..=3=>i,_=>1}}
    pub(super) fn hubbin_arts_input(&mut self,ch:Character,button:u32,press:bool,release:bool)->bool {
        if !self.hubbin_player(ch) || self.mem.item(ch.weapon(button))!=6 {return false;}
        let i=ch.number() as usize;
        let n=ch.number() as i32;
        if !press && !release {return false;}
        if press && self.hubbin.actors[i].arts_button.is_none() && self.hubbin_ready(ch) && self.wheel_get(n,0)==0 {
            self.mem[ch.event()]=button as u8;
            self.hubbin.actors[i].arts_button=Some(button);
            self.wheel_set(n,0,3);
            self.wheel_set(n,7,15);
        }
        if release && self.hubbin.actors[i].arts_button==Some(button) {
            self.hubbin.actors[i].arts_button=None;
            if self.wheel_get(n,0)==3 {
                let hidden=self.wheel_get(n,7)!=0;
                let picked=self.wheel_get(n,1);
                self.wheel_set(n,0,0);
                if self.hubbin_ready(ch) {
                    if hidden {
                        match self.hubbin_selection(ch) {
                            1=>{self.hubbin_throw_dagger(ch);}
                            2=>{self.hubbin_place_box(ch);}
                            3=>{self.hubbin_vanish(ch);}
                            _=>{}
                        }
                    }else if (1..=3).contains(&picked){self.mem[ch.chosen()]=picked as u8;}
                }
            }
        }
        true
    }

    pub(super) fn hubbin_jump_input(&mut self,ch:Character,button:u32,press:bool,release:bool)->JumpInput {
        if !self.hubbin_player(ch) || self.mem.item(ch.weapon(button))!=JUMP {
            return JumpInput::Native;
        }
        let i=ch.number() as usize;
        let now=self.engine.main_game_frame;
        if let Some((held,start))=self.hubbin.actors[i].hold {
            if held!=button {return JumpInput::Native;}
            if release {
                self.hubbin.actors[i].hold=None;
                if now.saturating_sub(start)>=HOLD && self.hubbin_shadow(ch) {return JumpInput::Shadow;}
                return JumpInput::Tap;
            }
            if !self.hubbin_shadow_ready(ch) {
                self.hubbin.actors[i].hold=None;
                return JumpInput::Native;
            }
            if now.saturating_sub(start)>=HOLD {
                self.hubbin.actors[i].hold=None;
                return if self.hubbin_shadow(ch) {JumpInput::Shadow} else {JumpInput::Native};
            }
            return JumpInput::Waiting;
        }
        if press && self.hubbin_shadow_ready(ch) {
            if release {return JumpInput::Tap;}
            self.hubbin.actors[i].hold=Some((button,now));
            return JumpInput::Waiting;
        }
        JumpInput::Native
    }
    pub(super) fn hubbin_tick(&mut self,ch:Character) {
        if self.mem[ch.class()]!=HUBBIN {return;}
        if !self.hubbin_player(ch) {self.hubbin.forget(ch.number());return;}
        let i=ch.number() as usize;
        if self.hubbin.actors[i].throw_pose.is_some_and(|p|self.mem[ch.action()]!=p.action) {
            self.hubbin.actors[i].throw_pose=None;
        }
        self.hubbin_update_dagger(ch);
        self.hubbin_update_box(ch);
        if let Some(button)=self.hubbin.actors[ch.number() as usize].arts_button {
            if self.mem.item(ch.weapon(button))!=6 || !self.hubbin_ready(ch) || self.wheel_get(ch.number() as i32,0)!=3 {
                self.hubbin.actors[ch.number() as usize].arts_button=None;
                if self.wheel_get(ch.number() as i32,0)==3 {self.wheel_set(ch.number() as i32,0,0);}
            }
        }
        // Real attacks reveal; locomotion, normal jumping and dodging need not.
        if let Some((button,_))=self.hubbin.actors[ch.number() as usize].hold {
            if self.mem.item(ch.weapon(button))!=JUMP || self.mem.get(ch.petrify_timer())>0
                || self.mem.get(ch.mount())<MAX_CHARACTER || self.mem[ch.button_flags()]&((1|16)<<button)==0 {
                self.hubbin.cancel_hold(ch.number());
            }
        }
        if self.hubbin_hidden(ch) && self.mem[ch.action()] != ACTION_DOUBLE as u8
            && !matches!(self.mem[ch.action()],ACTION_STAND|ACTION_WALK|ACTION_JUMP|ACTION_JUMP_BEGIN|ACTION_JUMP_END|ACTION_DOUBLE_BEGIN|ACTION_DOUBLE_END) {
            self.hubbin_reveal(ch);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::test_room::TestRoom;
    #[test]
    fn hubbin_starting_roll_favors_dexterity_not_intelligence() {
        let mut r=TestRoom::new();
        let mut seen=[false;5];
        for seed in 0..64u16 {
            r.random.next_random=seed;
            let h=r.spawn_player([0.,0.],HUBBIN);
            let hp=r.mem[h.hits_max()];let mana=r.mem[h.mana_max()];
            let str_=r.mem[h.strength()];let dex=r.mem[h.dexterity()];let int_=r.mem[h.intelligence()];
            assert!((5..=13).contains(&hp));assert_eq!(mana,0);
            assert!((8..=12).contains(&str_));assert!((15..=19).contains(&dex));
            assert!((2..=6).contains(&int_));seen[usize::from(int_-2)]=true;
            assert!((30..=50).contains(&(hp+str_+dex+int_)));
            r.obj_destroy(h.ptr());
        }
        assert!(seen.into_iter().filter(|v|*v).count()>=3);
    }
    #[test]
    fn hubbin_arts_wheel_tap_hold_select_and_cancel() {
        let mut room=TestRoom::new();
        let h=room.spawn_player([0.,0.],HUBBIN);
        room.play(8);
        assert_eq!(room.mem.item(h.weapon(0)),6);
        room.push(0);room.play(3);
        assert_eq!(room.wheel_get(h.number() as i32,0),3);
        assert_eq!(room.wheel_get(h.number() as i32,7),1);
        room.let_go(0);room.play(1);
        assert!(room.hubbin.actors[h.number() as usize].throw_pose.is_some());
        assert_eq!(room.wheel_get(h.number() as i32,0),0);
        for _ in 0..40 { if room.hubbin.actors[h.number() as usize].flight.is_some(){break;} room.play(1); }
        assert!(room.hubbin.actors[h.number() as usize].flight.is_some(),"native release frame");
        room.play(85);
        room.push(0);room.play(16);
        room.wheel_set(h.number() as i32,1,3);
        room.let_go(0);room.play(1);
        assert_eq!(room.hubbin_selection(h),3);
        assert!(!room.hubbin_hidden(h),"hold selects without casting");
        room.push(0);room.play(3);room.let_go(0);room.play(1);
        assert!(room.hubbin_hidden(h));
        room.push(0);room.play(16);
        room.wheel_set(h.number() as i32,1,0);
        room.let_go(0);room.play(1);
        assert_eq!(room.hubbin_selection(h),3);
    }

    #[test]
    fn hubbin_box_arms_once_distracts_and_does_not_reveal_from_delayed_damage() {
        let mut room=TestRoom::new();
        let h=room.spawn_player([0.,0.],HUBBIN);
        room.play(8);
        assert!(room.hubbin_place_box(h));
        assert!(!room.hubbin_place_box(h));
        let (id,_)=room.hubbin.actors[h.number() as usize].box_cast.unwrap();
        let box_actor=Character::nth(id as u32);
        assert_ne!(room.model_slot_get_ptr(box_actor.base_model().ptr()),NULL);
        assert_eq!(room.call("WBAG.HELPER",&[h.ptr() as i32,0]),0,"temporary box is not a companion");
        let [x,y]=room.place(box_actor);
        let foe=room.spawn("CRAT",[x+2.0,y],TEAM_MONSTER,0);
        room.mem[foe.hits_max()]=30;room.mem[foe.hits()]=30;
        room.mem.set(foe.ai_timer(),0);
        room.play(10);
        assert_eq!(room.mem[foe.hits()],30);
        assert!(room.hubbin_vanish(h));
        room.play(12);
        assert!(room.mem[foe.hits()]<=27,"armed jack damages foes");
        assert!(room.hubbin_distracted(foe));
        assert!(room.hubbin_hidden(h));
        assert!(room.hubbin.actors[h.number() as usize].box_cast.is_some());
        assert_eq!(room.mem[box_actor.action()],ACTION_BASH_LEFT);
        assert!(!room.hubbin_place_box(h));
        let hits=room.mem[foe.hits()];
        room.play(48);
        assert_eq!(room.mem[foe.hits()],hits,"one trap strike");
        assert!(!room.hubbin_distracted(foe));
        assert!(room.hubbin.actors[h.number() as usize].box_cast.is_none());
        assert_eq!(room.object.main_character_on[id as usize],0);
    }

    #[test]
    fn hubbin_dagger_throw_pose_hides_hand_blocks_attack_and_returns_without_cooldown() {
        let mut room=TestRoom::new();
        let h=room.spawn_player([0.,0.],HUBBIN);
        room.play(8);
        let [x,y]=room.place(h);
        let [fx,fy]=[room.mem.get(h.front_x()),room.mem.get(h.front_y())];
        let foe=room.spawn("CRAT",[x+fx*6.-fy*2.0,y+fy*6.+fx*2.0],TEAM_MONSTER,0);
        room.mem.set(foe.ai_timer(),0);room.mem[foe.hits_max()]=30;room.mem[foe.hits()]=30;
        assert!(room.hubbin_throw_dagger(h));
        assert_eq!(room.mem[h.action()],ACTION_BASH_RIGHT as u8);
        assert!(!room.hubbin_hand_hidden(h,1),"dagger held during windup");
        assert!(room.hubbin_attack_button_locked(h,1));
        for _ in 0..40 { if room.hubbin.actors[h.number() as usize].flight.is_some(){break;} room.play(1); }
        assert!(room.hubbin.actors[h.number() as usize].flight.is_some(),"native release frame");
        let flight=room.hubbin.actors[h.number() as usize].flight.unwrap();
        assert!(room.hubbin_hand_hidden(h,1));
        assert!(!room.hubbin_throw_dagger(h));
        room.push(1);
        room.play(20);
        room.let_go(1);
        assert!(room.mem[foe.hits()]<30,"native dagger collision should damage the hostile");
        assert!(room.object.main_particle_on[flight.particle as usize]!=0);
        assert!(room.hubbin_hand_hidden(h,1));
        assert!(room.hubbin_attack_button_locked(h,1));
        for _ in 0..80 { if room.hubbin.actors[h.number() as usize].flight.is_none(){break;} room.play(1); }
        assert!(room.hubbin.actors[h.number() as usize].flight.is_none(),"dagger returns");
        assert!(!room.hubbin_hand_hidden(h,1));
        assert_eq!(room.hubbin_cooldown(i32::from(h.number()),1),0);
        assert!(!room.hubbin_attack_button_locked(h,1));
        assert!(room.hubbin_throw_dagger(h));
    }

    #[test]
    fn hubbin_shadow_jump_refuses_solid_occupant_and_keeps_other_classes_native() {
        let mut room=TestRoom::new();
        let h=room.spawn_player([0.,0.],HUBBIN);
        room.play(8);
        let [x,y]=room.place(h);
        let [fx,fy]=[room.mem.get(h.front_x()),room.mem.get(h.front_y())];
        let obstacle=room.spawn("CCRATE",[x+fx*4.,y+fy*4.],TEAM_NEUTRAL,0);
        room.mem.set(obstacle.ai_timer(),0);
        assert!(room.hubbin_shadow_ready(h));
        assert!(room.hubbin_shadow_destination(h).is_none());
        assert!(!room.hubbin_shadow(h));
        assert!(!room.hubbin_hidden(h));
        assert!(room.hubbin_shadow_ready(h));
        let soldier=room.spawn_player([20.,20.],0);
        room.equip(soldier,2,JUMP);
        assert_eq!(room.hubbin_jump_input(soldier,2,true,false) as u8,JumpInput::Native as u8);
    }

    #[test]
    fn hubbin_vanish_is_independent_nonstacking_and_reveals_on_attack() {
        let mut room=TestRoom::new();
        let h=room.spawn_player([0.,0.],HUBBIN);
        room.play(8);
        assert!(room.hubbin_vanish(h));
        assert!(room.hubbin_hidden(h));
        assert_eq!(room.shape_visible_alpha(h),48);
        assert_eq!(room.mem[h.alpha()],255);
        assert!(!room.hubbin_shadow(h));
        assert!(!room.hubbin_vanish(h));
        room.hubbin_reveal(h);
        assert!(!room.hubbin_hidden(h));
        assert!(!room.hubbin_shadow_ready(h));
        room.engine.main_game_frame+=REVEAL_LOCK;
        assert!(room.hubbin_shadow_ready(h));
        assert!(!room.hubbin_vanish(h));
        room.engine.main_game_frame+=VANISH_COOLDOWN;
        assert!(room.hubbin_vanish(h));
        room.engine.main_game_frame+=VANISH_TIME;
        assert!(!room.hubbin_hidden(h));
        assert_eq!(room.shape_visible_alpha(h),255);
    }

    #[test]
    fn hubbin_shadow_jump_tap_hold_cooldown_and_detection() {
        let mut room=TestRoom::new();
        let h=room.spawn_player([0.,0.],HUBBIN);
        room.equip(h,2,JUMP);
        room.play(10);
        let start=room.place(h);
        room.push(2); room.play(5); room.let_go(2); room.play(3);
        assert!(!room.hubbin_hidden(h));
        assert!(room.mem.get(h.velocity_z())>0.0);
        room.play(80);
        let before=room.place(h);
        room.push(2); room.play(14);
        assert!(room.hubbin_hidden(h),"held jump must activate stealth");
        let after=room.place(h);
        assert!((after[0]-before[0]).hypot(after[1]-before[1])>4.5,"teleport {start:?} {before:?} {after:?}");
        room.let_go(2);room.play(1);
        let enemy=room.spawn("CRAT",[after[0]+3.,after[1]],TEAM_MONSTER,0);
        room.mem.set(enemy.ai_timer(),0);
        room.script.current_object_data=enemy.ptr();
        assert_eq!(room.acquire_target(ACQUIRE_SEE_ENEMY|ACQUIRE_SEE_BEHIND,NULL,30.),MAX_CHARACTER);
        room.play(181);
        assert!(!room.hubbin_hidden(h));
        room.script.current_object_data=enemy.ptr();
        assert_eq!(room.acquire_target(ACQUIRE_SEE_ENEMY|ACQUIRE_SEE_BEHIND,NULL,30.),h.number());
        assert!(!room.hubbin_shadow_ready(h));
    }
}
