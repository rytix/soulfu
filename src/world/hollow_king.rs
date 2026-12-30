// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.

//! One Hollow King actor, with shared HP across the three approved model banks.
use crate::prelude::*;

/// Receiving volume follows the body, not a moving scepter, chains or claw tip.
/// Bind bounds (feet): throne x +/-4.763, y -5.064..2.614, z 0.033..10.965;
/// fetter x -4.156..4.218, y -5.064..2.454, z 0.033..10.943;
/// hunger x -5.722..6.038, y -5.384..3.102, z 0.033..10.085.
/// Keep native 3.2 ft movement radius independent of the visual armor.
pub(super) fn hurtbox_contact(offset: [f32; 3], front: [f32; 2], radius: f32, phase: u8) -> bool {
    let length = front[X].hypot(front[Y]);
    if !length.is_finite() || length < 0.001 {
        return false;
    }
    let [fx, fy] = front.map(|v| v / length);
    let along = offset[X]*fx + offset[Y]*fy;
    let side = offset[X]*fy - offset[Y]*fx;
    let radius = radius.max(0.0);
    let volumes = match phase {
        1 => [(-0.6, 3.1, 3.6, 0.0, 8.2), (-2.8, 2.2, 3.4, 1.4, 9.5), (0.0, 1.9, 2.6, 6.0, 10.9)],
        2 => [(-0.5, 3.0, 3.5, 0.0, 8.5), (-2.4, 2.3, 3.0, 0.1, 6.8), (0.0, 1.9, 2.6, 6.0, 10.9)],
        3 => [(-0.2, 3.0, 4.15, 0.0, 8.8), (-2.5, 2.7, 3.2, 0.0, 5.9), (1.0, 2.0, 3.1, 4.0, 9.9)],
        _ => return false,
    };
    volumes.iter().any(|&(center, long, wide, low, high)| {
        offset[Z]+radius >= low && offset[Z]-radius <= high
            && ((along-center)/(long+radius)).powi(2) + (side/(wide+radius)).powi(2) <= 1.0
    })
}

// Finite reactive actions use otherwise-unused Hollow actor virtue timer for
// cooldown, and third event timer only while combat-ready. No save schema or
// persistent global slot state is added; object reuse already clears fields.
const REACT_GUARD: u8 = 4;
const REACT_DODGE: u8 = 5;
const REACT_TICKS: u16 = 18;
const REACT_HOP_TICKS: u16 = 34;

#[derive(Clone, Copy)]
struct Threat {
    /// Incoming source relative to the king, in world XY.
    source: [f32;2],
    /// Incoming direction (unit vector); the dodge sidesteps this line.
    direction: [f32;2],
    eta: u16,
}

fn unit(v: [f32;2]) -> Option<[f32;2]> {
    let d=v[X].hypot(v[Y]);
    (d.is_finite() && d>0.001).then(||[v[X]/d,v[Y]/d])
}

impl Game {
    /// Sound-only native reactor cue; play from the actual actor position.
    /// No gameplay RNG, state, physics flags, timer or save field changes.
    pub(super) fn hollow_audio_effect(&mut self,ch:Character,name:&str,volume:i32) {
        let index=self.sdf_find_filetype(name,SDF_FILE_IS_RAW);
        if index==NULL {return;}
        let raw=self.sdf_index_get_data(index);
        let old=self.script.current_object_data;
        self.script.current_object_data=ch.ptr();
        self.play_object_sound(raw,256,volume);
        self.script.current_object_data=old;
    }

    fn hollow_incoming_threat(&self, ch: Character) -> Option<Threat> {
        let origin=self.mem.get(ch.position());
        let front=[self.mem.get(ch.front_x()),self.mem.get(ch.front_y())];
        let phase=self.mem[ch.chosen()];
        let mut best:Option<Threat>=None;
        // Only real active hostile hit particles, never cosmetic particles or
        // friendly magic. Look a short, finite time ahead along actual velocity.
        for i in 0..MAX_PARTICLE {
            if self.object.main_particle_on[i as usize]==0 {continue;}
            let p=Particle::nth(i as u32);
            let flags=self.mem.get(p.flags());
            if self.mem[p.team()]!=TEAM_GOOD || flags&PART_CHAR_COLLISION_ON==0 {continue;}
            let offset=[self.mem.get(p.x())-origin[X],self.mem.get(p.y())-origin[Y],self.mem.get(p.z())-origin[Z]];
            if offset[X].hypot(offset[Y])>22.0 {continue;}
            let v=[self.mem.get(p.velocity_x()),self.mem.get(p.velocity_y()),self.mem.get(p.velocity_z())];
            let radius=(self.mem.get(p.width())*0.5).clamp(0.15,2.0);
            let direction=unit([v[X],v[Y]]);
            let owner=self.mem.get(p.owner());
            let source=if let Some(_) = direction {[offset[X],offset[Y]]}
                else if owner<MAX_CHARACTER && self.object.main_character_on[owner as usize]!=0 {
                    let attacker=Character::nth(owner as u32);
                    let a=self.mem.get(attacker.position());
                    [a[X]-origin[X],a[Y]-origin[Y]]
                } else {[offset[X],offset[Y]]};
            if let Some(dir)=direction {
                if offset[X]*dir[X]+offset[Y]*dir[Y]>=0.0 && !hurtbox_contact(offset,front,radius,phase) {continue;}
                for eta in [0u16,1,2,3,6,9,12,15,18,21,24] {
                    let t=f32::from(eta);
                    let fall=if flags&PART_GRAVITY_ON!=0 {0.5*GRAVITY*t*t} else {0.0};
                    let at=[offset[X]+v[X]*t,offset[Y]+v[Y]*t,offset[Z]+v[Z]*t+fall];
                    if hurtbox_contact(at,front,radius,phase) {
                        if best.is_none_or(|b|eta<b.eta) {best=Some(Threat{source,direction:dir,eta});}
                        break;
                    }
                }
            } else if hurtbox_contact(offset,front,radius,phase) {
                if let Some(dir)=unit([-source[X],-source[Y]]) {
                    best=Some(Threat{source,direction:dir,eta:0});
                }
            }
        }
        // Ordinary melee has actual authored contact bit 8. Detect only a
        // live nearby attacker whose *current* native action has its contact
        // within the next 14 authored frames and whose facing points at us.
        // This is not a read of controller inputs or a future frame script.
        for slot in 0..4 {
            let n=self.mem.u16(LOCAL_PLAYER_CHARACTER+slot*2);
            if n>=MAX_CHARACTER || self.object.main_character_on[n as usize]==0 {continue;}
            let a=Character::nth(u32::from(n));
            if self.mem[a.team()]!=TEAM_GOOD || self.mem[a.hits()]==0 {continue;}
            let action=self.mem[a.action()];
            if !(ACTION_BASH_LEFT..=ACTION_SLASH_RIGHT).contains(&action) {continue;}
            let p=self.mem.get(a.position());
            let to_boss=[origin[X]-p[X],origin[Y]-p[Y]];
            if to_boss[X].hypot(to_boss[Y])>6.8 || (origin[Z]-p[Z]).abs()>3.8 {continue;}
            let Some(dir)=unit(to_boss) else {continue};
            if dir[X]*self.mem.get(a.front_x())+dir[Y]*self.mem.get(a.front_y())<0.65 {continue;}
            let model=self.model_slot_get_ptr(a.base_model().ptr());
            if model==NULL {continue;}
            let frame=self.mem.get(a.frame());
            for lead in 0..=14u16 {
                let data=self.get_start_of_frame(model,frame.saturating_add(lead));
                if data==NULL || self.mem[data]!=action {break;}
                if self.mem[data+1]&8!=0 {
                    let dex=self.mem[a.dexterity()];
                    let eta=match dex {0..20=>lead,20..40=>(lead*4).div_ceil(5),40..=60=>(lead*2).div_ceil(3),_=>lead.div_ceil(2)};
                    if best.is_none_or(|b|eta<b.eta) {
                        best=Some(Threat{source:[-to_boss[X],-to_boss[Y]],direction:dir,eta});
                    }
                    break;
                }
            }
        }
        best
    }

    fn hollow_safe_escape(&self,ch:Character,dest:[f32;2])->bool {
        let origin=self.mem.get(ch.position());
        if dest[X].hypot(dest[Y])>28.0 {return false;}
        let radius=self.mem.get(ch.box_size())+0.4;
        for step in 1..=8 {
            let t=step as f32/8.0;
            let x=origin[X]+(dest[X]-origin[X])*t;
            let y=origin[Y]+(dest[Y]-origin[Y])*t;
            let z=self.room_heightmap_height(self.common.roombuffer,x,y);
            if !z.is_finite() || z.abs()>=78.0 || z<self.room.room_water_level+0.2 || (z-origin[Z]).abs()>0.8 {return false;}
            for j in 0..8 {
                let angle=j as f32*std::f32::consts::TAU/8.0;
                let h=self.room_heightmap_height(self.common.roombuffer,x+angle.cos()*radius,y+angle.sin()*radius);
                if !h.is_finite() || h.abs()>=78.0 || (h-z).abs()>1.1 || h<self.room.room_water_level+0.1 {return false;}
            }
        }
        // Do not deliberately choose a landing position occupied by a
        // character/door. Native collision is still active along the route.
        for i in 0..MAX_CHARACTER as u32 {
            let other=Character::nth(i);
            if other==ch || self.object.main_character_on[i as usize]==0 || self.mem[other.hits()]==0 {continue;}
            if self.mem.get(other.flags())&CHAR_NO_COLLISION!=0 && self.mem[other.more_flags()]&MORE_FLAG_DOOR==0 {continue;}
            let p=self.mem.get(other.position());
            if (p[Z]-origin[Z]).abs()>5.0 {continue;}
            if (p[X]-dest[X]).hypot(p[Y]-dest[Y])<self.mem.get(other.box_size())+radius {return false;}
        }
        true
    }

    /// Called only for CHOLLOW immediately before native character movement.
    /// It never changes authored strike frames/phase clips or target immunity.
    pub(super) fn hollow_reaction_tick(&mut self,ch:Character) {
        let cd=self.mem.get(ch.virtue_timer());
        if cd>0 {self.mem.set(ch.virtue_timer(),cd-1);}
        if self.mem[ch.ai_state()]!=3 || self.mem[ch.hits()]==0 {return;}
        let charge=self.mem[ch.charge()];
        if matches!(charge,REACT_GUARD|REACT_DODGE) {
            if self.mem.get(ch.third_event_timer())==0 {
                self.mem[ch.charge()]=0;
                self.mem[ch.dexterity()]=14;
                self.mem[ch.action()]=ACTION_STAND;
                self.mem[ch.default_action()]=ACTION_STAND;
                self.mem.set(ch.flags(),self.mem.get(ch.flags())&!CHAR_FINISH_ACTION);
                let p=self.mem.get(ch.position());
                self.mem.set(ch.goto(),[p[X],p[Y]]);
                self.mem.set(ch.velocity_x(),0.0);
                self.mem.set(ch.velocity_y(),0.0);
                self.mem.set(ch.ai_timer(),1);
                self.mem.set(ch.event_timer(),0);
                let timer=self.mem.get(ch.second_event_timer());
                self.mem.set(ch.second_event_timer(),timer.min(8));
                return;
            }
            if charge==REACT_DODGE {
                let p=self.mem.get(ch.position());
                let goal=self.mem.get(ch.goto());
                let diff=[goal[X]-p[X],goal[Y]-p[Y]];
                let distance=diff[X].hypot(diff[Y]);
                if distance>0.08 {
                    let speed=distance.min(0.50+0.035*f32::from(self.mem[ch.chosen()]));
                    self.mem.set(ch.velocity_x(),diff[X]/distance*speed);
                    self.mem.set(ch.velocity_y(),diff[Y]/distance*speed);
                } else {
                    self.mem.set(ch.velocity_x(),0.0);
                    self.mem.set(ch.velocity_y(),0.0);
                }
            } else {
                self.mem.set(ch.velocity_x(),0.0);
                self.mem.set(ch.velocity_y(),0.0);
            }
            return;
        }
        if cd>0 || self.mem.get(ch.petrify_timer())!=0
            || !matches!(self.mem[ch.action()],ACTION_STAND|ACTION_WALK)
            || charge==1 || self.mem.get(ch.flags())&CHAR_ON_GROUND==0 {return;}
        // A projectile can enter the hurtbox between two parity samples.
        // Scan only this ready, grounded boss on each eligible native tick.
        let threat=self.hollow_incoming_threat(ch);
        let p=self.mem.get(ch.position());
        let front=[self.mem.get(ch.front_x()),self.mem.get(ch.front_y())];
        let phase=self.mem[ch.chosen()];
        let mut dest=None;
        let mut hop=false;
        let mut front_threat=false;
        if let Some(threat)=threat {
            front_threat=unit(threat.source).is_some_and(|v|v[X]*front[X]+v[Y]*front[Y]>0.55);
            // Enough physical lead is needed; late frontal contacts retain
            // finite partial guard, late rear contacts still hit normally.
            // Imminent frontal contact cannot be evaded far enough by the
            // heavy king: use the visible partial guard before a real hit.
            if threat.eta>=6 && (!front_threat || threat.eta>=9) {
                let direction=threat.direction;
                let side=[-direction[Y],direction[X]];
                let length=if phase==1 {4.8} else {5.6};
                let sign=if self.engine.main_game_frame/2%2==0 {1.0f32}else{-1.0};
                for sign in [sign,-sign] {
                    let goal=[p[X]+side[X]*length*sign,p[Y]+side[Y]*length*sign];
                    if self.hollow_safe_escape(ch,goal) {dest=Some(goal);break;}
                }
                hop=phase>1 && threat.eta>=8;
            }
        } else if self.mem.get(ch.ai_timer())<=4 {
            // The dragon-like pressure beat is a real bounded leap toward a
            // committed distant target, not a teleport, damage or immunity.
            // A frozen AI fixture and nearby idle players never trigger it.
            let target=self.mem.get(ch.target());
            if target<MAX_CHARACTER && self.object.main_character_on[target as usize]!=0 {
                let actor=Character::nth(u32::from(target));
                let q=self.mem.get(actor.position());
                let diff=[q[X]-p[X],q[Y]-p[Y]];
                let d=diff[X].hypot(diff[Y]);
                if self.mem[actor.team()]==TEAM_GOOD && self.mem[actor.hits()]>0 && d>15.0 && d<38.0 {
                    if let Some(dir)=unit(diff) {
                        let length=if phase==1 {5.0}else{6.0};
                        let sign=if self.mem[ch.ai_mode()]%2==0 {1.0f32}else{-1.0};
                        for side in [sign,-sign,0.0] {
                            let goal=[p[X]+length*(dir[X]-0.20*dir[Y]*side),p[Y]+length*(dir[Y]+0.20*dir[X]*side)];
                            if self.hollow_safe_escape(ch,goal) {dest=Some(goal);hop=true;break;}
                        }
                    }
                }
            }
        }
        if dest.is_none() && !front_threat {return;}
        self.mem.set(ch.virtue_timer(),match phase{1=>98,2=>88,_=>80});
        self.mem.set(ch.third_event_timer(),if hop && dest.is_some(){REACT_HOP_TICKS}else{REACT_TICKS});
        self.mem.set(ch.flags(),self.mem.get(ch.flags())|CHAR_FINISH_ACTION);
        self.mem[ch.charge()]=if dest.is_some(){REACT_DODGE}else{REACT_GUARD};
        if let Some(goal)=dest {
            self.hollow_audio_effect(ch,"HKSDODGE",125);
            let diff=[goal[X]-p[X],goal[Y]-p[Y]];
            // Approved appended poses have no attack event bits. Native
            // velocity and gravity still own all travel and landing.
            let side=diff[X]*self.mem.get(ch.side_x())+diff[Y]*self.mem.get(ch.side_y());
            self.mem[ch.action()]=if hop{ACTION_SPECIAL_9 as u8}else if side>=0.0{ACTION_SPECIAL_6 as u8}else{ACTION_SPECIAL_7 as u8};
            self.mem[ch.default_action()]=ACTION_STAND;
            self.mem.set(ch.goto(),goal);
            if let Some(v)=unit(diff) {
                let speed=0.50+0.035*f32::from(phase);
                self.mem.set(ch.velocity_x(),v[X]*speed);
                self.mem.set(ch.velocity_y(),v[Y]*speed);
            }
            if hop {
                self.mem[ch.dexterity()]=20;
                self.mem.set(ch.velocity_z(),match phase {1=>0.36,2=>0.42,_=>0.48});
                self.hollow_audio_effect(ch,"HKSJUMP",140);
            }
        } else {
            self.hollow_audio_effect(ch,"HKSGUARD",150);
            self.mem[ch.action()]=ACTION_BLOCK_BEGIN as u8;
            // Do not engage the native full shield-block action; Hollow's
            // dedicated directional half-damage guard remains authoritative.
            self.mem[ch.default_action()]=ACTION_STAND;
            self.mem.set(ch.goto(),[p[X],p[Y]]);
            self.mem.set(ch.velocity_x(),0.0);
            self.mem.set(ch.velocity_y(),0.0);
        }
    }

    /// Armor guard is finite, directional, and never alters a positive
    /// remaining damage amount to zero. Wound damage is not removed.
    pub(super) fn hollow_front_guard(&self,ch:Character,attacker:u16)->bool {
        if self.mem[ch.ai_state()]!=3 || self.mem[ch.charge()]!=REACT_GUARD
            || self.mem.get(ch.third_event_timer())==0
            || attacker>=MAX_CHARACTER || self.object.main_character_on[attacker as usize]==0 {return false;}
        let a=Character::nth(attacker as u32);
        if self.mem[a.team()]!=TEAM_GOOD {return false;}
        let p=self.mem.get(ch.position());
        let q=self.mem.get(a.position());
        unit([q[X]-p[X],q[Y]-p[Y]]).is_some_and(|v|
            v[X]*self.mem.get(ch.front_x())+v[Y]*self.mem.get(ch.front_y())>0.55)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::test_room::TestRoom;

    // ARENA000 encodes water byte 127 (= -0.196078ft), so its zero-height
    // floor fails Hollow's intentionally strict 0.2ft dry-floor margin.
    // The actual throne ABYSSF0 encodes byte zero (= -50ft). Match that
    // environmental precondition without modifying terrain or collision.
    fn dry_court() -> TestRoom {
        let mut room=TestRoom::new();
        room.set_water(WATER_TYPE_WATER,-50.0);
        assert_eq!(room.call_with_floats("HOLLOW.SAFECENTER",&[],&[0.0,0.0,0.0]),1);
        room
    }

    fn actors(room: &TestRoom) -> Vec<Character> {
        let file = room.file("CHOLLOW", SDF_FILE_IS_RUN);
        (0..MAX_CHARACTER as u32).map(Character::nth)
            .filter(|c| room.is_alive(*c) && room.object.main_character_script_start[c.number() as usize] == file)
            .collect()
    }

    fn player(room: &mut TestRoom, slot: usize, class: u8, pos: [f32; 2]) -> Character {
        let hero = room.spawn_player(pos, class);
        if slot != 0 {
            // spawn_player temporarily sets slot zero; preserve its real first player.
            room.mem.set_u16(LOCAL_PLAYER_CHARACTER + slot as u32*2, hero.number());
        }
        room.input.player_device_type[slot] = PLAYER_DEVICE_KEYBOARD;
        room.mem[hero.hits_max()] = 100;
        room.mem[hero.hits()] = 100;
        for d in 0..7 { room.mem[hero.defense(d)] = 0; }
        room.mem.set(hero.ai_timer(), 60000);
        hero
    }

    fn place(room: &mut TestRoom, actor: Character, p: [f32; 2]) {
        let z = room.room_heightmap_height(room.common.roombuffer,p[X],p[Y]);
        room.mem.set_floats(actor.ptr(), &[p[X],p[Y],z,p[X],p[Y]]);
        room.mem.set(actor.velocity(),[0.0;3]);
        room.mem.set(actor.ai_timer(),60000);
        room.mem.set(actor.invincible_timer(),0);
    }

    fn bank(room: &TestRoom, boss: Character, phase: u8) {
        let name = ["", "HKTHRONE", "HKFETTER", "HKHUNGER"][phase as usize];
        assert_eq!(room.model_slot_get_ptr(boss.base_model().ptr()), room.file(name,SDF_FILE_IS_RDY));
        assert_eq!(room.mem[boss.chosen()],phase);
    }

    fn ready(room: &mut TestRoom, boss: Character, phase: u8) {
        for _ in 0..300 {
            assert_eq!(actors(room),vec![boss], "bank change may not replace the actor");
            if room.mem[boss.ai_state()] == 3 && room.mem[boss.chosen()] == phase {
                room.mem.set(boss.ai_timer(),60000);
                room.mem.set(boss.second_event_timer(),0);
                room.mem.set(boss.reload_right_timer(),60000);
                assert_eq!(room.mem.get(boss.flags()) & CHAR_NO_COLLISION,0);
                bank(room,boss,phase);
                return;
            }
            room.run(1);
        }
        panic!("native authored transition did not finish: phase={} state={} frame={}", room.mem[boss.chosen()],
            room.mem[boss.ai_state()], room.mem.get(boss.frame()));
    }

    fn phase_advance(room: &mut TestRoom, boss: Character, phase: u8) {
        let max = room.mem[boss.hits_max()];
        let threshold = (u16::from(max) * (if phase == 2 {65} else {30}) / 100) as u8;
        room.mem.set(boss.invincible_timer(),0);
        room.damage_character(boss.number(), 0, 32000, 0, TEAM_GOOD);
        assert_eq!(room.mem[boss.hits()],threshold,"cannot bypass either phase");
        assert_eq!(room.mem[boss.ai_state()],4);
        assert_ne!(room.mem.get(boss.flags()) & CHAR_NO_COLLISION,0);
        // A direct native damage call (not just particles) cannot skip a bank.
        room.damage_character(boss.number(), 0, 32000, 0, TEAM_GOOD);
        assert_eq!(room.mem[boss.hits()],threshold);
        ready(room,boss,phase);
        assert_eq!(room.mem[boss.hits()],threshold);
        assert_eq!(room.mem[boss.hits_max()],max);
    }

    const HK_AUDIO:[(i32,&str,u8,u32);24]=[
        (1, "HKSWAKE", 205, 33075),
        (2, "HKSROAR", 215, 22050),
        (3, "HKSSTP1", 100, 5513),
        (4, "HKSSTP2", 100, 5513),
        (5, "HKSDODGE", 125, 7718),
        (6, "HKSJUMP", 140, 8820),
        (7, "HKSLAND", 195, 13230),
        (8, "HKSGUARD", 150, 8820),
        (9, "HKSCOUNT", 190, 12128),
        (10, "HKSHURT", 125, 9923),
        (11, "HKSCLCG", 155, 12128),
        (12, "HKSCLV", 210, 12128),
        (13, "HKSARC", 195, 14333),
        (14, "HKSQKCG", 170, 17640),
        (15, "HKSQUAKE", 225, 22050),
        (16, "HKSCHNCS", 160, 13230),
        (17, "HKSCHNHT", 190, 8820),
        (18, "HKSCRWCS", 165, 15435),
        (19, "HKSCRWHT", 200, 17640),
        (20, "HKSRUSH", 180, 13230),
        (21, "HKSPHS2", 225, 30870),
        (22, "HKSPHS3", 225, 39690),
        (23, "HKSDEATH", 220, 44100),
        (24, "HKSSOUL", 190, 35280),
    ];
    fn hk_cues(room:&mut TestRoom)->Vec<i32> {
        let files=HK_AUDIO.iter().map(|&(id,name,_,_)|(id,room.file(name,SDF_FILE_IS_RAW))).collect::<Vec<_>>();
        let heard=room.sound.take_test_played().into_iter().filter_map(|p|files.iter().find(|(_,f)|*f==p).map(|(id,_)|*id)).collect();
        room.sound.stop_sounds();
        heard
    }
    #[test]
    fn hollow_audio_all_24_native_raw_unique_duration_peak_and_gain() {
        let mut room=TestRoom::new();
        let boss=room.spawn("CHOLLOW",[0.,0.],TEAM_NEUTRAL,0);
        let mut files=std::collections::BTreeSet::new();
        for (id,name,volume,granule) in HK_AUDIO {
            let raw=room.file(name,SDF_FILE_IS_RAW);
            assert!(files.insert(raw),"{name} unique native sound");
            let samples=room.mem.u32(raw);
            assert!(samples.abs_diff(granule)<=512,"{name} actual native duration {samples}/{granule}");
            let peak=room.mem.slice(raw+4,samples*2).as_chunks::<2>().0.iter()
                .map(|&x|i16::from_le_bytes(x).unsigned_abs()).max().unwrap();
            assert!((100..30000).contains(&peak),"{name} native PCM peak {peak}, no clipping");
            room.sound.take_test_played();
            room.sound.stop_sounds();
            let _=crate::sound::trace_test_effects(true);
            assert_eq!(room.call_for(boss,"HKSFX.PLAY",&[id]),1);
            let effects=crate::sound::trace_test_effects(false);
            assert_eq!(effects,[(boss.ptr(),raw,256,((u16::from(volume)*255)>>8) as u8)]);
            assert_eq!(room.sound.take_test_played(),[raw]);
        }
    }
    #[test]
    fn hollow_audio_native_phases_attacks_and_crown_contacts_once() {
        let mut room=dry_court();
        let hero=player(&mut room,0,0,[18.,18.]);
        let boss=room.spawn("CHOLLOW",[0.,0.],TEAM_NEUTRAL,0);
        ready(&mut room,boss,1);
        assert_eq!(hk_cues(&mut room),[1,2],"real wake and roar");
        place(&mut room,hero,[40.,40.]);
        // Real locomotion with native gait and terrain, no stationary footsteps.
        room.mem.set(boss.goto(),[22.,0.]);
        room.run(100);
        let steps=hk_cues(&mut room);
        assert!(steps.len()>=2 && steps.iter().all(|id|matches!(id,3|4)) && steps.windows(2).all(|w|w[0]!=w[1]),"actual alternating steps {steps:?}");
        place(&mut room,boss,[0.,0.]);
        room.mem.set(boss.spin(),16384);
        room.run(8);
        hk_cues(&mut room);
        room.run(40);
        assert!(hk_cues(&mut room).is_empty(),"no static footsteps");
        let attack=|room:&mut TestRoom,id:i32,ticks:u32,expected:&[i32]| {
            room.mem.set(boss.second_event_timer(),0);
            room.mem.set(boss.ai_timer(),60000);
            room.display.screen_shake_timer=0;
            room.display.screen_shake_amount=0.0;
            let hp=room.mem[hero.hits()];
            assert_eq!(room.call_for(boss,"CHOLLOW.START",&[id]),1);
            assert_eq!(room.display.screen_shake_timer,0,"windup has no quake");
            let mut strong=Vec::new();
            for _ in 0..ticks {
                // TestRoom advances physics but not the actual camera frame;
                // clear the observed impulse between ticks to count events.
                room.display.screen_shake_timer=0;
                room.display.screen_shake_amount=0.0;
                room.run(1);
                if room.display.screen_shake_amount>0.006 {
                    strong.push(((room.display.screen_shake_amount*1000.0).round() as i32,
                        room.display.screen_shake_timer));
                }
            }
            let expected_shake=match id {3=>vec![(8,24)],7|8=>vec![(9,26)],9=>vec![(7,22)],_=>vec![]};
            assert_eq!(strong,expected_shake,"exactly one stronger-than-cannon impact for each heavy attack {id}, none on light attacks");
            assert_eq!(room.mem[hero.hits()],hp,"missed environmental impact still shakes without hidden damage");
            assert_eq!(hk_cues(room),expected,"native attack cue sequence {id}");
        };
        attack(&mut room,1,150,&[11,12]);
        attack(&mut room,2,160,&[13]);
        attack(&mut room,3,160,&[14,15]);
        phase_advance(&mut room,boss,2);
        assert_eq!(hk_cues(&mut room),[21],"only one genuine phase-two bank opening");
        attack(&mut room,4,190,&[16,17]);
        attack(&mut room,5,190,&[18,19,19,19]);
        phase_advance(&mut room,boss,3);
        assert_eq!(hk_cues(&mut room),[22],"only one genuine phase-three bank opening");
        attack(&mut room,6,150,&[13,13]);
        attack(&mut room,7,180,&[20,13,12,15]);
        attack(&mut room,8,150,&[2]);
        attack(&mut room,9,150,&[9]);
        room.mem.set(boss.invincible_timer(),0);
        room.damage_character(boss.number(),0,32000,0,TEAM_GOOD);
        room.run(250);
        assert_eq!(hk_cues(&mut room),[23,24],"final collapse and terminal soul release");
        assert!(actors(&room).is_empty());
    }

    #[test]
    fn hollow_king_three_native_banks_one_actor_and_hp() {
        let mut room = TestRoom::new();
        let _hero = player(&mut room,0,0,[18.0,18.0]);
        let boss = room.spawn("CHOLLOW",[0.0,0.0],TEAM_NEUTRAL,0);
        assert_eq!(room.mem[boss.hits_max()],84);
        assert_eq!(room.mem[boss.ai_state()],0);
        bank(&room,boss,1);
        ready(&mut room,boss,1);
        phase_advance(&mut room,boss,2);
        phase_advance(&mut room,boss,3);
        room.damage_character(boss.number(),0,32000,0,TEAM_GOOD);
        assert_eq!(room.mem[boss.hits()],0);
        assert_eq!(room.mem[boss.ai_state()],6);
        assert_ne!(room.mem.get(boss.flags())&CHAR_NO_COLLISION,0);
        for _ in 0..165 {
            room.run(1);
            assert!(room.is_alive(boss),"authored death must play before disappearance");
        }
        room.run(85);
        assert!(actors(&room).is_empty(),"no dangerous corpse or second actor");
    }

    #[test]
    fn hollow_king_receives_native_arrows_on_armor_not_empty_space() {
        let mut room = TestRoom::new();
        let hero = player(&mut room,0,0,[18.0,18.0]);
        room.mem[hero.dexterity()] = 50;
        let boss = room.spawn("CHOLLOW",[0.0,0.0],TEAM_NEUTRAL,0);
        ready(&mut room,boss,1);
        room.mem.set(boss.spin(),16384);
        room.run(1);
        assert_eq!(room.mem.get(boss.box_size()),3.2);
        for (offset,hit) in [([0.,-4.0,5.0],true),([3.1,-0.6,4.0],true),([5.9,0.,4.0],false),([0.,0.,11.8],false)] {
            room.mem.set(boss.invincible_timer(),0);
            let hp = room.mem[boss.hits()];
            room.object.global_spawn_owner = hero.number();
            room.object.global_spawn_target = MAX_CHARACTER;
            room.object.global_spawn_team = TEAM_GOOD;
            let file = room.file("PARROW",SDF_FILE_IS_RUN);
            let z = room.mem.get(boss.z()) + offset[Z];
            let ptr = room.obj_spawn(PARTICLE,offset[X],offset[Y],z,file,MAX_PARTICLE);
            let part = Particle::from_ptr(ptr).unwrap();
            room.mem.set(part.width(),0.2);
            room.mem.set(part.flags(),PART_CHAR_COLLISION_ON | PART_SPIN_ON);
            room.mem.set(part.velocity_x(),0.0);
            room.mem.set(part.velocity_y(),0.0);
            room.mem.set(part.velocity_z(),0.0);
            room.character_collide_all();
            room.particle_update_all();
            assert_eq!(room.mem[boss.hits()]<hp,hit,"{offset:?}");
            if room.object.main_particle_on[part.number() as usize] != 0 { room.obj_destroy(ptr); }
        }
    }

    #[test]
    fn hollow_king_cleave_contact_has_real_warning_and_safe_lane() {
        let mut room = TestRoom::new();
        let a = player(&mut room,0,0,[18.0,18.0]);
        let b = player(&mut room,1,0,[20.0,18.0]);
        room.mem.set_u16(LOCAL_PLAYER_CHARACTER,a.number());
        let boss = room.spawn("CHOLLOW",[0.0,0.0],TEAM_NEUTRAL,0);
        // Approved 50% per extra hero, not the old fixed +18 scaling.
        assert_eq!(room.mem[boss.hits_max()],126);
        ready(&mut room,boss,1);
        place(&mut room,a,[-1.5,7.48]);
        place(&mut room,b,[8.0,7.48]);
        room.mem.set(boss.spin(),16384);
        room.run(1);
        assert_eq!(room.call_for(boss,"CHOLLOW.START",&[1]),1);
        assert!(!room.particles("PHKMARK").is_empty());
        let mut contacts = Vec::new();
        let mut hit_tick=None;
        for tick in 0..100 {
            let frame = room.mem.get(boss.frame());
            let hp = room.mem[a.hits()];
            room.run(1);
            if room.mem[a.hits()]<hp {
                contacts.push((frame,hp-room.mem[a.hits()]));
                hit_tick=Some(tick);
            }
        }
        assert!(contacts.len()==1 && (631..=632).contains(&contacts[0].0) && contacts[0].1==6,"{contacts:?}");
        assert!(hit_tick.is_some_and(|tick|(30..=45).contains(&tick)),"authored warning remains readable at faster cadence: {hit_tick:?}");
        assert_eq!(room.mem[b.hits()],100);
    }

    #[test]
    fn hollow_king_crown_has_three_authored_native_projectiles() {
        let mut room = TestRoom::new();
        let hero = player(&mut room,0,0,[18.0,18.0]);
        let boss = room.spawn("CHOLLOW",[0.0,0.0],TEAM_NEUTRAL,0);
        ready(&mut room,boss,1);
        phase_advance(&mut room,boss,2);
        place(&mut room,hero,[12.0,0.0]);
        room.mem.set(boss.spin(),16384);
        room.run(1);
        assert_eq!(room.call_for(boss,"CHOLLOW.START",&[5]),1);
        assert!(room.particles("PHKMARK").len()>=3);
        let mut peak=0;
        for _ in 0..125 {
            room.run(1);
            peak=peak.max(room.particles("PHKFANG").len());
        }
        assert_eq!(peak,3,"three independently released native projectiles");
        assert!(room.particles("PHKFANG").is_empty());
        assert_eq!(room.mem[hero.hits()],100);
    }

    #[test]
    fn hollow_king_native_ascendant_reaches_flying_druid_with_dodge_lane() {
        for shape in [4u8,5] {
            let mut room = TestRoom::new();
            // Use the same real wheel/button path as class_tests::new_animal.
            let flyer = player(&mut room,0,8,[0.0,0.0]);
            room.mem[flyer.level()] = 1;
            for field in [flyer.strength(),flyer.dexterity(),flyer.intelligence()] { room.mem[field]=50; }
            room.mem.set(flyer.ai_timer(),0);
            room.play(5);
            room.push(3);
            room.play(16);
            assert_eq!(room.wheel_get(flyer.number() as i32,0),5,"actual Druid wheel");
            room.wheel_set(flyer.number() as i32,1,shape as i32);
            room.let_go(3);
            room.play(2);
            assert_eq!(room.wheel_get(flyer.number() as i32,0),0);
            room.play(12);
            assert_eq!(room.mem[flyer.chosen()],shape);
            place(&mut room,flyer,[18.0,18.0]);
            let safe = player(&mut room,1,0,[20.0,18.0]);
            room.mem.set_u16(LOCAL_PLAYER_CHARACTER,flyer.number());
            let boss = room.spawn("CHOLLOW",[0.0,0.0],TEAM_NEUTRAL,0);
            ready(&mut room,boss,1);
            phase_advance(&mut room,boss,2);
            phase_advance(&mut room,boss,3);
            place(&mut room,flyer,[1.8,4.7]);
            place(&mut room,safe,[-8.0,4.7]);
            room.play(5);
            room.push(2);
            room.play(2);
            room.let_go(2);
            room.play(1);
            room.play(120);
            assert_eq!(room.shape_get(flyer.number() as i32,2),1,"actual flight form {shape}");
            assert!(room.mem.get(flyer.z())>3.4);
            room.mem[flyer.hits()] = 100;
            room.mem.set(flyer.invincible_timer(),0);
            room.mem.set(boss.spin(),16384);
            room.run(1);
            assert_eq!(room.call_for(boss,"CHOLLOW.BESTATTACK",&[flyer.ptr() as i32]),9,"AI deliberately chooses its anti-air uppercut");
            assert_eq!(room.call_for(boss,"CHOLLOW.START",&[9]),1);
            let mut contacts = Vec::new();
            for _ in 0..120 {
                let frame = room.mem.get(boss.frame());
                let hp = room.mem[flyer.hits()];
                room.run(1);
                if room.mem[flyer.hits()]<hp { contacts.push((frame,hp-room.mem[flyer.hits()])); }
            }
            assert!(contacts.len()==1 && (790..=791).contains(&contacts[0].0),"form {shape} flying contact: {contacts:?}");
            assert_eq!(room.mem[safe.hits()],100);
        }
    }

    #[test]
    fn hollow_king_real_throne_spawns_once_and_marks_one_victory() {
        let mut room = TestRoom::new();
        room.call("MAPGEN.SETUP",&[]);
        let hero = player(&mut room,0,0,[0.0,-23.0]);
        let file = room.file("ABYSSF0",SDF_FILE_IS_SRF);
        let number = (0..room.map.num_map_room).find(|&n|
            room.map_get(n as i32,crate::world::map::MAP_ROOM_SRF)==Some(file as i32)).expect("appended throne");
        room.call("MAPGEN.SETCURRENTROOM",&[number as i32]);
        assert_eq!(room.map.map_current_room,number);
        assert_eq!(room.call("HOLLOW.GUARDED",&[number as i32]),1);
        // Native MAPGEN integration may have spawned the actor already.
        if actors(&room).is_empty() { assert_ne!(room.call("HOLLOW.ENSURE",&[]),0); }
        assert_eq!(actors(&room).len(),1);
        assert_eq!(room.call("HOLLOW.ENSURE",&[]),0);
        assert_eq!(room.particles("PHOLLOW").len(),1);
        let boss = actors(&room)[0];
        assert_eq!(room.room.room_water_level,-50.0,"native throne really has a dry court");
        assert_eq!(room.call_with_floats("HOLLOW.SAFECENTER",&[],&[0.0,0.0,0.0]),1);
        // Real court waypoint, not the entrance collision trigger.
        place(&mut room,hero,[0.0,0.0]);
        ready(&mut room,boss,1);
        room.encounter_sync();
        let health = room.encounter_boss_health();
        assert_eq!(health.len(),1);
        assert_eq!(health[0].0,14);
        assert_eq!((health[0].1.hp,health[0].1.max,health[0].1.count),(84,84,1));
        phase_advance(&mut room,boss,2);
        phase_advance(&mut room,boss,3);
        room.damage_character(boss.number(),0,32000,0,TEAM_GOOD);
        room.run(250);
        assert_eq!(room.map.map_current_room,number);
        assert!(actors(&room).is_empty());
        assert_eq!(room.call("HOLLOW.GUARDED",&[number as i32]),0);
        assert_eq!(room.call("HOLLOW.ENSURE",&[]),0);
        assert_eq!(room.call("HOLLOW.COMPLETE",&[]),0);
        assert!(room.is_alive(hero));
    }

    #[test]
    fn hollow_king_ai_repositions_and_does_not_spam_or_choose_empty_arc() {
        let mut room=dry_court();
        let hero=player(&mut room,0,0,[18.0,18.0]);
        let boss=room.spawn("CHOLLOW",[0.0,0.0],TEAM_NEUTRAL,0);
        ready(&mut room,boss,1);
        place(&mut room,hero,[-2.0,6.8]);
        room.mem.set(boss.spin(),16384);
        room.run(1);
        room.mem[boss.ai_mode()]=1;
        let other=room.call_for(boss,"CHOLLOW.BESTATTACK",&[hero.ptr() as i32]);
        assert!((2..=3).contains(&other),"a genuine non-repeat blow must be selected: {other}");
        assert_eq!(room.call_for(boss,"CHOLLOW.THREATENS",&[other,hero.ptr() as i32]),1);
        // A player behind and initially beyond the authored impact will be
        // pursued, then only attacked once their position is threatened.
        place(&mut room,hero,[0.0,-19.0]); // beyond expanded R3 quake, even when facing it
        room.mem[boss.ai_mode()]=0;
        room.mem.set(boss.event_timer(),0);
        room.mem.set(boss.ai_timer(),1);
        let origin=room.place(boss);
        let mut selected=0;
        for _ in 0..180 {
            room.run(1);
            if room.mem[boss.charge()]==1 {
                selected=room.mem[boss.ai_mode()] as i32;
                assert_eq!(room.call_for(boss,"CHOLLOW.THREATENS",&[selected,hero.ptr() as i32]),1);
                break;
            }
        }
        let p=room.place(boss);
        assert!((p[X]-origin[X]).hypot(p[Y]-origin[Y])>3.0,"boss really moved: {p:?}");
        assert!((1..=3).contains(&selected),"boss never pursued into real threat");
        let target=room.mem.get(boss.target());
        let cooldown=room.mem.get(boss.second_event_timer());
        let action=room.mem[boss.action()];
        for _ in 0..5 { room.think(boss); }
        assert_eq!(room.mem.get(boss.target()),target);
        assert_eq!(room.mem.get(boss.second_event_timer()),cooldown);
        assert_eq!(room.mem[boss.action()],action);
        // The chained form must not throw two empty lanes into a hugging
        // player, but move to its genuine strike distance.
        phase_advance(&mut room,boss,2);
        place(&mut room,boss,[0.0,0.0]);
        place(&mut room,hero,[0.0,3.8]);
        room.mem.set(boss.spin(),16384);
        room.run(1);
        assert_eq!(room.call_for(boss,"CHOLLOW.BESTATTACK",&[hero.ptr() as i32]),0);
        room.mem.set(boss.event_timer(),0);
        room.mem.set(boss.ai_timer(),1);
        room.run(1);
        assert!(room.mem.get(boss.goto_y())<room.mem.get(boss.y()),"creates chain spacing instead of attacking the empty gap");
        // At actual shard landing range the long attack is viable.
        room.mem.set(boss.ai_timer(),60000);
        place(&mut room,boss,[0.0,0.0]);
        place(&mut room,hero,[0.0,13.0]);
        room.mem.set(boss.spin(),16384);
        room.run(1);
        assert_eq!(room.call_for(boss,"CHOLLOW.BESTATTACK",&[hero.ptr() as i32]),5);
        // The only current valid attack is the previous crown. A real
        // native decision must reposition before allowing any repeat.
        room.mem[boss.ai_mode()]=5;
        room.mem.set(boss.target(),hero.number());
        room.mem.set(boss.event_timer(),60);
        room.mem.set(boss.second_event_timer(),0);
        for _ in 0..12 {
            room.call_for(boss,"CHOLLOW.AISCRIPT",&[]);
            assert_ne!(room.mem[boss.charge()],1,"no consecutive crown spam");
        }
        // The fallback is finite: if terrain/target still permits only this
        // authentic lane, it remains a valid and telegraphed attack.
        room.call_for(boss,"CHOLLOW.AISCRIPT",&[]);
        assert_eq!(room.mem[boss.charge()],1);
        assert_eq!(room.mem[boss.ai_mode()],5);
    }

    #[test]
    fn hollow_king_ai_commits_then_retargets_living_party_without_jitter() {
        for count in [2usize,4] {
            let mut room=TestRoom::new();
            let a=player(&mut room,0,0,[0.0,12.0]);
            let b=player(&mut room,1,0,[0.0,-12.0]);
            for slot in 2..count {
                player(&mut room,slot,0,[22.0,(slot as f32)*2.0]);
            }
            room.mem.set_u16(LOCAL_PLAYER_CHARACTER,a.number());
            let boss=room.spawn("CHOLLOW",[0.0,0.0],TEAM_NEUTRAL,0);
            ready(&mut room,boss,1);
            assert_eq!(room.mem[boss.hits_max()],84+42*(count as u8-1));
            room.mem.set(boss.target(),a.number());
            room.mem.set(boss.event_timer(),0);
            assert_eq!(room.call_for(boss,"CHOLLOW.PICKTARGET",&[]) as u32,b.ptr());
            assert!(room.mem.get(boss.event_timer())>0);
            place(&mut room,a,[0.0,4.5]);
            assert_eq!(room.call_for(boss,"CHOLLOW.PICKTARGET",&[]) as u32,b.ptr(),"commitment prevents target jitter");
            room.mem.set(boss.event_timer(),0);
            assert_eq!(room.call_for(boss,"CHOLLOW.PICKTARGET",&[]) as u32,a.ptr(),"closer camper earns pressure");
            room.mem[a.hits()]=0;
            assert_eq!(room.call_for(boss,"CHOLLOW.PICKTARGET",&[]) as u32,b.ptr(),"dead player never holds aggro");
        }
    }

    #[test]
    fn hollow_king_recent_real_coop_damage_respects_commitment_then_switches() {
        for count in [2usize,4] {
            let mut room=TestRoom::new();
            let a=player(&mut room,0,0,[0.0,12.0]);
            let b=player(&mut room,1,0,[0.0,-12.0]);
            for slot in 2..count {player(&mut room,slot,0,[22.0,slot as f32*2.0]);}
            // spawn_player temporarily writes slot zero; restore the real
            // first local hero just as the existing proactive test does.
            room.mem.set_u16(LOCAL_PLAYER_CHARACTER,a.number());
            assert_eq!(room.mem.u16(LOCAL_PLAYER_CHARACTER+2),b.number());
            let mut local:Vec<_>=(0..count).map(|slot|room.mem.u16(LOCAL_PLAYER_CHARACTER+2*slot as u32)).collect();
            local.sort_unstable();
            local.dedup();
            assert_eq!(local.len(),count,"all active local heroes are unique");
            let boss=room.spawn("CHOLLOW",[0.0,0.0],TEAM_NEUTRAL,0);
            ready(&mut room,boss,1);
            room.mem.set(boss.target(),a.number());
            room.mem.set(boss.event_timer(),0);
            assert_eq!(room.call_for(boss,"CHOLLOW.PICKTARGET",&[]) as u32,b.ptr());
            let hp=room.mem[boss.hits()];
            room.hurt(boss,a,8);
            assert!(room.mem[boss.hits()]<hp,"actual hostile hero damage");
            assert_eq!(room.mem.get(boss.target()),b.number(),"first hit cannot overwrite already committed target");
            assert_eq!(room.call_for(boss,"CHOLLOW.PICKTARGET",&[]) as u32,b.ptr());
            room.mem.set(boss.event_timer(),0);
            assert_eq!(room.call_for(boss,"CHOLLOW.PICKTARGET",&[]) as u32,b.ptr(),"shared 90 tick commitment");
            // Let the actual native animation/recovery and timers elapse.
            // Artificially moving only the global clock leaves pose and
            // reaction state stale, which is not a valid decision boundary.
            let tick=room.engine.main_game_frame;
            room.run(90);
            assert_eq!(room.engine.main_game_frame.wrapping_sub(tick),90);
            assert_eq!(room.mem.get(boss.event_timer()),0);
            assert!(matches!(room.mem[boss.action()],ACTION_STAND|ACTION_WALK),"settled native locomotion");
            assert!(room.is_alive(a)&&room.is_alive(b));
            let chosen=room.call_for(boss,"CHOLLOW.PICKTARGET",&[]) as u32;
            assert_eq!(chosen,a.ptr(),"real second attacker earns pressure: aggro={:?} tick={} action={} charge={} boss={:?} hero a={:?} hero b={:?} intimer a={} b={}",
                room.damage.hostile_aggro[boss.number() as usize],room.engine.main_game_frame,
                room.mem[boss.action()],room.mem[boss.charge()],room.mem.get(boss.position()),
                room.mem.get(a.position()),room.mem.get(b.position()),room.mem.get(a.invincible_timer()),room.mem.get(b.invincible_timer()));
            room.mem.set(boss.event_timer(),0);
            assert_eq!(room.call_for(boss,"CHOLLOW.PICKTARGET",&[]) as u32,a.ptr(),"switch remains committed despite cleared scores");
        }
    }

    #[test]
    fn hollow_king_close_contact_is_modest_and_has_real_cooldown() {
        let mut room=TestRoom::new();
        let hero=player(&mut room,0,0,[18.0,18.0]);
        let boss=room.spawn("CHOLLOW",[0.0,0.0],TEAM_NEUTRAL,0);
        ready(&mut room,boss,1);
        place(&mut room,hero,[3.9,0.0]);
        room.mem.set(boss.reload_right_timer(),0);
        let hp=room.mem[hero.hits()];
        assert_eq!(room.call_for(boss,"CHOLLOW.BODYTOUCH",&[]),1);
        assert_eq!(room.mem[hero.hits()],hp-2);
        assert_eq!(room.mem.get(boss.reload_right_timer()),60);
        room.mem.set(hero.invincible_timer(),0);
        assert_eq!(room.call_for(boss,"CHOLLOW.BODYTOUCH",&[]),0);
        assert_eq!(room.mem[hero.hits()],hp-2);
    }

    fn incoming_arrow(room:&mut TestRoom,hero:Character,origin:[f32;3],velocity:[f32;3])->Particle {
        room.object.global_spawn_owner=hero.number();
        room.object.global_spawn_target=MAX_CHARACTER;
        room.object.global_spawn_team=TEAM_GOOD;
        let file=room.file("PARROW",SDF_FILE_IS_RUN);
        let part=Particle::from_ptr(room.obj_spawn(PARTICLE,origin[X],origin[Y],origin[Z],file,MAX_PARTICLE)).unwrap();
        room.mem.set(part.width(),0.3);
        room.mem.set(part.flags(),PART_CHAR_COLLISION_ON|PART_SPIN_ON);
        room.mem.set(part.velocity_x(),velocity[X]);
        room.mem.set(part.velocity_y(),velocity[Y]);
        room.mem.set(part.velocity_z(),velocity[Z]);
        part
    }

    #[test]
    fn hollow_king_native_large_quake_hits_outer_ring_and_shakes_without_hidden_damage() {
        let mut room=TestRoom::new();
        let a=player(&mut room,0,0,[18.,18.]);
        let b=player(&mut room,1,0,[20.,18.]);
        room.mem.set_u16(LOCAL_PLAYER_CHARACTER,a.number());
        let king=room.spawn("CHOLLOW",[0.,0.],TEAM_NEUTRAL,0);
        ready(&mut room,king,1);
        place(&mut room,a,[-2.3,12.5]); // 8.72ft from impact; old 6.8 radius missed.
        place(&mut room,b,[7.9,5.5]); // outside marked area, still inside dramatic visual radius
        room.mem.set(king.spin(),16384);
        room.run(1);
        assert_eq!(room.call_for(king,"CHOLLOW.BESTATTACK",&[a.ptr() as i32]),3);
        assert_eq!(room.call_for(king,"CHOLLOW.START",&[3]),1);
        let rings=room.particles("PHKMARK");
        assert!(rings.iter().any(|p|room.mem.get(p.width())>=18.79),"warning matches enlarged 9.4 radius");
        let mut contact=Vec::new();
        for _ in 0..120 {
            let frame=room.mem.get(king.frame());
            let hp=room.mem[a.hits()];
            room.run(1);
            if room.mem[a.hits()]<hp {
                contact.push((frame,hp-room.mem[a.hits()]));
                assert_eq!(room.display.screen_shake_timer,24);
                assert!((room.display.screen_shake_amount-0.008).abs()<0.000001);
                let bursts=room.particles("PEXPLODE");
                assert!(!bursts.is_empty(),"actual native tank-style eruption");
                assert!(bursts.iter().all(|p|room.mem.get(p.flags())&PART_CHAR_COLLISION_ON==0));
            }
        }
        assert!(contact.len()==1 && (843..=844).contains(&contact[0].0) && contact[0].1==7,"{contact:?}");
        assert_eq!(room.mem[b.hits()],100,"visual eruption cannot damage outside warning");
    }

    #[test]
    fn hollow_king_crown_landing_damages_only_the_real_marked_outer_disk() {
        let mut room=TestRoom::new();
        let a=player(&mut room,0,0,[18.,18.]);
        let b=player(&mut room,1,0,[20.,18.]);
        room.mem.set_u16(LOCAL_PLAYER_CHARACTER,a.number());
        let king=room.spawn("CHOLLOW",[0.,0.],TEAM_NEUTRAL,0);
        ready(&mut room,king,1);
        phase_advance(&mut room,king,2);
        place(&mut room,a,[2.8,15.0]); // misses direct projectile; receiving disk should hit
        place(&mut room,b,[-12.0,15.0]);
        room.mem.set(king.spin(),16384);
        room.run(1);
        assert_eq!(room.call_for(king,"CHOLLOW.START",&[5]),1);
        let mut losses=Vec::new();
        for _ in 0..130 {
            let hp=room.mem[a.hits()];
            room.run(1);
            if room.mem[a.hits()]<hp {losses.push(hp-room.mem[a.hits()]);}
        }
        assert_eq!(losses,vec![5],"one actual crown landing, no double projectile or repeated damage");
        assert_eq!(room.mem[b.hits()],100);
    }

    #[test]
    fn hollow_king_reactive_dodge_is_real_hop_not_immunity_and_has_cooldown() {
        let mut room=dry_court();
        let hero=player(&mut room,0,0,[0.,18.]);
        let king=room.spawn("CHOLLOW",[0.,0.],TEAM_NEUTRAL,0);
        ready(&mut room,king,1);
        phase_advance(&mut room,king,2);
        phase_advance(&mut room,king,3);
        room.mem.set(king.spin(),16384);
        room.run(1);
        room.mem.set(king.virtue_timer(),0);
        let origin=room.mem.get(king.position());
        let hp=room.mem[king.hits()];
        hk_cues(&mut room);
        let _p=incoming_arrow(&mut room,hero,[0.,15.,origin[Z]+4.0],[0.,-0.60,0.]);
        let mut saw=false;
        let mut travel=0.0f32;
        let mut height=0.0f32;
        let mut saw_vault_pose=false;
        for _ in 0..42 {
            room.run(1);
            if room.mem[king.charge()]==REACT_DODGE {
                saw_vault_pose |= room.mem[king.action()]==ACTION_SPECIAL_9 as u8;
                saw=true;
                assert_eq!(room.mem.get(king.flags())&CHAR_NO_COLLISION,0);
                assert_eq!(room.mem.get(king.no_collision_timer()),0);
                assert_eq!(room.mem.get(king.invincible_timer()),0,"no invulnerability while dodging");
            }
            let p=room.mem.get(king.position());
            travel=travel.max((p[X]-origin[X]).hypot(p[Y]-origin[Y]));
            height=height.max(p[Z]-origin[Z]);
        }
        assert!(saw && saw_vault_pose && travel>3.8 && height>0.7,"physical evasion with approved pose: travel={travel}, hop={height}");
        assert_eq!(room.mem[king.hits()],hp,"the actual incoming arrow missed");
        let mut reaction_audio=hk_cues(&mut room);
        assert_eq!(reaction_audio.iter().filter(|&&id|id==5).count(),1);
        assert_eq!(reaction_audio.iter().filter(|&&id|id==6).count(),1);
        let cd=room.mem.get(king.virtue_timer());
        assert!(cd>24,"finite cooldown after the expanded authored hop: {cd}");
        room.mem.set(king.ai_timer(),60000);
        let p=room.mem.get(king.position());
        room.mem.set(king.goto(),[p[X],p[Y]]);
        room.mem[king.action()]=ACTION_STAND;
        room.mem[king.default_action()]=ACTION_STAND;
        let _again=incoming_arrow(&mut room,hero,[p[X],p[Y]+12.,p[Z]+4.],[0.,-0.6,0.]);
        room.run(6);
        assert!(!matches!(room.mem[king.charge()],REACT_DODGE|REACT_GUARD),"cannot spam reactions during cooldown");
        for _ in 0..30 {
            if room.mem.get(king.flags())&CHAR_ON_GROUND!=0 {break;}
            room.run(1);
        }
        reaction_audio.extend(hk_cues(&mut room));
        assert_eq!(room.mem.get(king.flags())&CHAR_ON_GROUND,CHAR_ON_GROUND,"real landing");
        assert_eq!(reaction_audio.iter().filter(|&&id|id==7).count(),1,"one actual landing cue");
        assert_eq!(reaction_audio.iter().filter(|&&id|id==5).count(),1,"no duplicate dodge");
        assert_eq!(reaction_audio.iter().filter(|&&id|id==6).count(),1,"no duplicate jump");
    }

    #[test]
    fn hollow_king_mobile_pressure_uses_authored_vault_and_real_native_floor() {
        for count in [1usize,2,4] {
            let mut room=dry_court();
            let hero=player(&mut room,0,0,[0.,21.]);
            for slot in 1..count {
                player(&mut room,slot,0,[3.+slot as f32*3.,21.]);
            }
            room.mem.set_u16(LOCAL_PLAYER_CHARACTER,hero.number());
            let king=room.spawn("CHOLLOW",[0.,0.],TEAM_NEUTRAL,0);
            ready(&mut room,king,1);
            for phase in 1..=3 {
                if phase>1 {phase_advance(&mut room,king,phase);}
                let model=room.model_slot_get_ptr(king.base_model().ptr());
                for action in [ACTION_SPECIAL_6 as u8,ACTION_SPECIAL_7 as u8,ACTION_SPECIAL_9 as u8,ACTION_BLOCK_BEGIN as u8,ACTION_ATTACK_FAIL as u8] {
                    let start=room.mem.u16(model+6+u32::from(action)*2);
                    assert_ne!(start,65535, "native approved reaction action {action} missing, phase {phase}");
                    let frame=room.get_start_of_frame(model,start);
                    assert_eq!(room.mem[frame],action);
                    assert_eq!(room.mem[frame+1],0);
                }
                place(&mut room,king,[0.,0.]);
                room.mem.set(king.spin(),16384);
                room.mem.set(king.target(),hero.number());
                room.mem.set(king.event_timer(),30);
                room.mem.set(king.virtue_timer(),0);
                room.mem.set(king.ai_timer(),1);
                room.mem.set(king.second_event_timer(),22);
                let origin=room.mem.get(king.position());
                let hp=room.mem[king.hits()];
                let mut saw=false;
                let mut goal=None;
                let mut height=0.0f32;
                let mut travel=0.0f32;
                for _ in 0..52 {
                    room.run(1);
                    let p=room.mem.get(king.position());
                    height=height.max(p[Z]-origin[Z]);
                    travel=travel.max((p[X]-origin[X]).hypot(p[Y]-origin[Y]));
                    if room.mem[king.charge()]==REACT_DODGE {
                        saw|=room.mem[king.action()]==ACTION_SPECIAL_9 as u8;
                        let current=room.mem.get(king.goto());
                        if let Some(committed)=goal {
                            assert_eq!(current,committed,"AI must not reset native vault goal in phase {phase}, party {count}");
                        } else {
                            assert!(current[X].hypot(current[Y])>=4.8,"real selected safe destination");
                            goal=Some(current);
                        }
                        assert_eq!(room.mem.get(king.flags())&CHAR_NO_COLLISION,0);
                        assert_eq!(room.mem.get(king.invincible_timer()),0);
                    }
                    assert!(p[X].hypot(p[Y])<28.1 && p[Z]>=-0.2);
                }
                assert!(saw && height>0.65 && travel>3.5,"phase {phase}, party {count}, jump={height}, travel={travel}");
                assert_eq!(room.mem[king.hits()],hp);
                assert_eq!(room.mem.get(king.flags())&CHAR_ON_GROUND,CHAR_ON_GROUND);
            }
        }
    }

    #[test]
    fn hollow_king_imminent_front_attack_triggers_finite_guard_but_rear_hits_full() {
        let mut room=TestRoom::new();
        let a=player(&mut room,0,0,[0.,18.]);
        let b=player(&mut room,1,0,[0.,-18.]);
        room.mem.set_u16(LOCAL_PLAYER_CHARACTER,a.number());
        let king=room.spawn("CHOLLOW",[0.,0.],TEAM_NEUTRAL,0);
        ready(&mut room,king,1);
        room.mem.set(king.spin(),16384);
        room.run(1);
        room.mem.set(king.virtue_timer(),0);
        let z=room.mem.get(king.z());
        hk_cues(&mut room);
        let p=incoming_arrow(&mut room,a,[0.,4.3,z+5.0],[0.,-0.40,0.]);
        let imminent=room.hollow_incoming_threat(king).expect("actual incoming projectile intersects native hurtbox");
        assert!(imminent.eta<9,"too little lead for a complete heavy frontal slip: {}",imminent.eta);
        let mut guarding=false;
        for _ in 0..5 {
            room.run(1);
            if room.mem[king.charge()]==REACT_GUARD {guarding=true;break;}
        }
        assert!(guarding,"real imminent front projectile triggers visible finite guard");
        assert_eq!(room.mem[king.action()],ACTION_BLOCK_BEGIN as u8,"approved native guard pose, not an idle guard flag");
        assert_eq!(hk_cues(&mut room).iter().filter(|&&id|id==8).count(),1,"one real guard cue");
        if room.object.main_particle_on[p.number() as usize]!=0 {room.obj_destroy(p.ptr());}
        let hp=room.mem[king.hits()];
        room.damage.global_attacker=a.number();
        room.mem.set(king.invincible_timer(),0);
        room.damage_character(king.number(),0,10,0,TEAM_GOOD);
        assert_eq!(hp-room.mem[king.hits()],5,"armor 1, guard halves nine to five");
        let before=room.mem[king.hits()];
        room.damage.global_attacker=b.number();
        room.mem.set(king.invincible_timer(),0);
        room.damage_character(king.number(),0,10,0,TEAM_GOOD);
        assert_eq!(before-room.mem[king.hits()],9,"rear attack bypasses frontal guard");
        assert_eq!(room.mem.get(king.flags())&CHAR_NO_COLLISION,0);
        room.run(22);
        assert_ne!(room.mem[king.charge()],REACT_GUARD);
        assert!(room.mem.get(king.virtue_timer())>0);
    }

    #[test]
    fn hollow_king_reacts_to_actual_melee_commitment_not_idle_nearby_player() {
        let mut room=TestRoom::new();
        let hero=player(&mut room,0,0,[0.,18.]);
        let king=room.spawn("CHOLLOW",[0.,0.],TEAM_NEUTRAL,0);
        ready(&mut room,king,1);
        place(&mut room,hero,[0.,5.0]);
        room.mem.set(hero.spin(),49152);
        room.mem.set(king.spin(),16384);
        room.run(8);
        assert_eq!(room.mem.get(king.virtue_timer()),0,"nearby but idle is not an incoming attack");
        room.press(hero,1); // actual Soldier's right-hand action, not a fabricated damage event
        let mut saw_attack=false;
        let mut saw_reaction=false;
        for _ in 0..60 {
            room.run(1);
            if (ACTION_BASH_LEFT..=ACTION_SLASH_RIGHT).contains(&room.mem[hero.action()]) {saw_attack=true;}
            if matches!(room.mem[king.charge()],REACT_DODGE|REACT_GUARD) {saw_reaction=true;break;}
        }
        assert!(saw_attack,"fixture really started a native melee attack");
        assert!(saw_reaction,"the king reacted to actual melee commitment");
        assert!(room.mem.get(king.virtue_timer())>0);
        assert_eq!(room.mem.get(king.flags())&CHAR_NO_COLLISION,0);
    }
}
