// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Room-local hostile pursuit. Its remembered target is a player slot, not a recycled actor index.
use crate::prelude::*;

#[derive(Clone, Copy)]
#[cfg_attr(test,derive(Debug))]
pub struct Aggro {
    player: usize,
    retaliating: bool,
    switch_tick: u32,
    damage: [u16;MAX_LOCAL_PLAYER as usize],
    damage_tick: [u32;MAX_LOCAL_PLAYER as usize],
    last_real_damage: Option<u32>,
}

impl Aggro {
    fn new(player:usize,retaliating:bool,now:u32)->Self {
        Self{player,retaliating,switch_tick:now,damage:[0;MAX_LOCAL_PLAYER as usize],
            damage_tick:[now;MAX_LOCAL_PLAYER as usize],last_real_damage:None}
    }
    fn recent_damage(&self,slot:usize,now:u32)->u16 {
        if now.wrapping_sub(self.damage_tick[slot])<=180 {self.damage[slot]}else{0}
    }
    fn hit(&mut self,slot:usize,amount:u8,now:u32) {
        self.damage[slot]=self.recent_damage(slot,now).saturating_add(u16::from(amount));
        self.damage_tick[slot]=now;
        self.last_real_damage=Some(now);
    }
}

impl Game {
    // Only the added Kenzorn encounter leaders; never echoes, rear actors,
    // original monsters or allies. The native actor name is fixed per slot.
    fn coop_boss(&self,ch:Character)->bool {
        if (0..MAX_LOCAL_PLAYER as usize).filter(|&slot|self.aggro_player(slot).is_some()).count()<2 {return false;}
        let name=self.mem.slice(MAIN_CHARACTER_SCRIPT_NAME+ch.number() as u32*8,8);
        matches!(name,b"CKRATK\0\0"|b"CKGRAVE\0"|b"CGURMFR\0"|b"CSOVJAG\0"|b"CJROOTBS"|
            b"CDWEAVE\0"|b"CDTOMB\0\0"|b"CDWBRUTE"|b"CWTSENT\0"|b"CWTMAGUS"|b"CHOLLOW\0"|b"CDEVOUR\0")
    }

    fn coop_hero(&self,slot:usize)->Option<Character> {
        let hero=self.aggro_player(slot)?;
        let action=self.mem[hero.action()];
        (!self.hubbin_hidden(hero) && self.mem.get(hero.invincible_timer())<1000 && self.mem.get(hero.flags())&CHAR_NO_COLLISION==0
            && action!=ACTION_RIDE && !(ACTION_KNOCK_OUT_BEGIN..=ACTION_KNOCK_OUT_END).contains(&action)).then_some(hero)
    }

    fn coop_boss_distance(&self,ch:Character,hero:Character)->f32 {
        (self.mem.get(hero.x())-self.mem.get(ch.x())).hypot(self.mem.get(hero.y())-self.mem.get(ch.y()))
    }

    // Prefer a visible reachable alternative; attack reach and pathing
    // remain in each native boss script, never in the threat selector.
    fn coop_boss_visible(&self,ch:Character,hero:Character,d:f32)->bool {
        if d>15.0 && self.shape_visible_alpha(hero)<=100 {return false;}
        let a=self.mem.get(ch.position());
        let b=self.mem.get(hero.position());
        for i in 1..8 {
            let q=i as f32/8.0;
            let p:[f32;3]=std::array::from_fn(|i|a[i]+(b[i]-a[i])*q);
            if self.room_heightmap_height(self.common.roombuffer,p[X],p[Y])>p[Z]+1.45 {return false;}
        }
        true
    }

    fn coop_boss_choose(&self,ch:Character,state:&mut Aggro,radius:f32,now:u32) {
        let held=now.wrapping_sub(state.switch_tick);
        let current=self.coop_hero(state.player);
        if current.is_some() && held<90 {return;}
        let current_distance=current.map_or(f32::INFINITY,|hero|self.coop_boss_distance(ch,hero));
        let current_damage=state.recent_damage(state.player,now);
        let mut best:Option<(usize,u16,f32)>=None;
        // Cyclic tie-break makes equally threatening partners alternate.
        for step in 1..MAX_LOCAL_PLAYER as usize {
            let slot=(state.player+step)%MAX_LOCAL_PLAYER as usize;
            let Some(hero)=self.coop_hero(slot) else{continue;};
            let distance=self.coop_boss_distance(ch,hero);
            if distance>radius || !self.coop_boss_visible(ch,hero,distance){continue;}
            let damage=state.recent_damage(slot,now);
            let threat=damage>current_damage.saturating_add(2) || (damage>0 && current_damage==0);
            let rotate=held>=180 && distance<=current_distance+12.0;
            if current.is_some() && !threat && !rotate {continue;}
            if best.is_none_or(|(_,old_damage,old_distance)| damage>old_damage ||
                (damage==old_damage && distance+4.0<old_distance)) {
                best=Some((slot,damage,distance));
            }
        }
        if let Some((slot,_,_))=best {
            state.player=slot;
            state.switch_tick=now;
            // Threat is window-local, not a permanent tank assignment.
            state.damage=[0;MAX_LOCAL_PLAYER as usize];
            state.retaliating=true;
        }
    }

    fn aggro_eligible(&self, ch: Character) -> bool {
        let team = self.mem[ch.team()];
        self.mem[ch.hits()] > 0
            && (team == TEAM_MONSTER || team == TEAM_EVIL)
            && self.mem.get(ch.owner()) >= MAX_CHARACTER
    }

    fn aggro_player(&self, slot: usize) -> Option<Character> {
        if !self.campaign_slot_active(slot) {
            return None;
        }
        let number = self.mem.u16(LOCAL_PLAYER_CHARACTER + 2 * slot as u32);
        if number >= MAX_CHARACTER || self.object.main_character_on[number as usize] == 0 {
            return None;
        }
        let ch = Character::nth(number as u32);
        (self.mem[ch.team()] == TEAM_GOOD
            && self.mem[ch.hits()] > 0
            && self.mem[ch.default_action()] != ACTION_KNOCK_OUT)
            .then_some(ch)
    }

    fn aggro_player_owner(&self, mut attacker: u16) -> Option<usize> {
        // Projectiles already name their owner. Follow an owned pet/summon one
        // level further to the actual local player without accepting another team.
        for _ in 0..3 {
            if attacker >= MAX_CHARACTER || self.object.main_character_on[attacker as usize] == 0 {
                return None;
            }
            let ch = Character::nth(attacker as u32);
            if self.mem[ch.team()] != TEAM_GOOD {
                return None;
            }
            if let Some(slot) = (0..MAX_LOCAL_PLAYER as usize).find(|&slot| self.aggro_player(slot) == Some(ch)) {
                return Some(slot);
            }
            let owner = self.mem.get(ch.owner());
            if owner == attacker {
                return None;
            }
            attacker = owner;
        }
        None
    }

    pub fn aggro_from_damage(&mut self, ch: Character, attacker: u16, amount:u8) {
        if !self.aggro_eligible(ch) {
            return;
        }
        let Some(player) = self.aggro_player_owner(attacker) else { return };
        let index=ch.number() as usize;
        let now=self.engine.main_game_frame;
        let old = self.damage.hostile_aggro[index];
        // A projectile's native global attacker is its actual hero owner.
        // Preserve ordinary aggro owner resolution, but a companion's own
        // hit must not accumulate co-op boss threat for the player.
        let direct_hero=self.aggro_player(player).is_some_and(|hero|hero.number()==attacker);
        if self.coop_boss(ch) {
            if let Some(mut state)=old {
                if direct_hero {state.hit(player,amount,now);}
                self.damage.hostile_aggro[index]=Some(state);
                // Reconsider only on a normal AI decision, not mid-swing.
                return;
            }
            let current=self.mem.get(ch.target());
            let incumbent=(0..MAX_LOCAL_PLAYER as usize).find(|&slot|
                self.coop_hero(slot).is_some_and(|hero|hero.number()==current));
            if incumbent.is_some() || !matches!(self.mem[ch.action()],ACTION_STAND|ACTION_WALK) {
                let mut state=Aggro::new(incumbent.unwrap_or(player),true,now);
                if direct_hero {state.hit(player,amount,now);}
                self.damage.hostile_aggro[index]=Some(state);
                return;
            }
        }
        // The first real attacker can take over a proximity target. Repeated
        // damage from different players doesn't cause targets to oscillate.
        if old.is_some_and(|a| a.retaliating && self.aggro_player(a.player).is_some()) {
            return;
        }
        let mut state=Aggro::new(player,true,now);
        if self.coop_boss(ch) && direct_hero {state.hit(player,amount,now);}
        self.damage.hostile_aggro[index]=Some(state);
        if let Some(hero) = self.aggro_player(player) {
            self.mem.set(ch.target(), hero.number());
            if matches!(self.mem[ch.action()], ACTION_STAND | ACTION_WALK) {
                self.mem.set(ch.ai_timer(), 1);
            }
        }
    }

    pub fn aggro_from_detection(&mut self, ch: Character, target: u16) {
        if !self.aggro_eligible(ch) {
            return;
        }
        if let Some(player) = (0..MAX_LOCAL_PLAYER as usize)
            .find(|&slot| self.aggro_player(slot).is_some_and(|hero| hero.number() == target))
        {
            self.damage.hostile_aggro[ch.number() as usize] = Some(Aggro::new(player,false,self.engine.main_game_frame));
        }
    }

    // Explicit Hollow query: without recent actual hero damage, let its
    // existing proactive distance/camper scoring choose the next target.
    // Keep the real threat window even when a switch cleared the scores.
    pub(super) fn coop_boss_threat_target(&mut self,ch:Character,radius:f32)->Option<u16> {
        if !self.coop_boss(ch){return None;}
        let now=self.engine.main_game_frame;
        let state=self.damage.hostile_aggro[ch.number() as usize]?;
        if now.wrapping_sub(state.last_real_damage?)>180{return None;}
        let selected=self.aggro_target(ch,radius)?;
        (0..MAX_LOCAL_PLAYER as usize).any(|slot|self.coop_hero(slot)
            .is_some_and(|hero|hero.number()==selected)).then_some(selected)
    }

    /// Keep a living hostile player in the room even on the far side of an
    /// obstacle. Short proximity checks still respect their distance; the
    /// usual following long-range acquisition gets the remembered player.
    pub fn aggro_target(&mut self, ch: Character, radius: f32) -> Option<u16> {
        let index = ch.number() as usize;
        if !self.aggro_eligible(ch) {
            self.damage.hostile_aggro[index] = None;
            return None;
        }
        if self.hubbin_distracted(ch) {return Some(MAX_CHARACTER);}
        let mut state = self.damage.hostile_aggro[index]?;
        if self.coop_boss(ch) && matches!(self.mem[ch.action()],ACTION_STAND|ACTION_WALK) {
            let now=self.engine.main_game_frame;
            let due=now.wrapping_sub(state.switch_tick)>=90 || self.coop_hero(state.player).is_none();
            if due && radius<8.0 {
                // CFOREST queries 5ft then its normal long pursuit radius.
                // Let the long decision see alternatives even if the old
                // target is presently near; do not switch on short queries.
                return Some(MAX_CHARACTER);
            }
            if due {
                self.coop_boss_choose(ch,&mut state,radius,now);
                self.damage.hostile_aggro[index]=Some(state);
            }
        }
        let hero = if let Some(hero) = self.aggro_player(state.player).filter(|&h|!self.hubbin_hidden(h)) {
            hero
        } else {
            let distance = |hero: Character| {
                (self.mem.get(hero.x()) - self.mem.get(ch.x())).hypot(self.mem.get(hero.y()) - self.mem.get(ch.y()))
            };
            let fallback = (0..MAX_LOCAL_PLAYER as usize)
                .filter_map(|slot| self.aggro_player(slot).filter(|&h|!self.hubbin_hidden(h)).map(|hero| (slot, hero)))
                .min_by(|(_, a), (_, b)| distance(*a).total_cmp(&distance(*b)));
            let Some((slot, hero)) = fallback else {
                self.damage.hostile_aggro[index] = None;
                return None;
            };
            state.player = slot;
            self.damage.hostile_aggro[index] = Some(state);
            hero
        };
        // A temporary protected player isn't a valid attack target, but
        // the player's identity stays remembered until protection expires.
        if self.mem.get(hero.invincible_timer()) >= 1000 {
            return Some(MAX_CHARACTER);
        }
        if radius < 8.0
            && (self.mem.get(hero.x()) - self.mem.get(ch.x())).hypot(self.mem.get(hero.y()) - self.mem.get(ch.y()))
                > radius
        {
            return Some(MAX_CHARACTER);
        }
        Some(hero.number())
    }
}

// Area IDs follow MAPGEN.SRC/DEFINE.TXT, not their numeric sort order:
// Lower Dungeon (5), Dwarven Mines (6), Tower (13), Abyss (7..10).
fn late_decision_cap(area: i32, flags: i32) -> Option<u16> {
    if flags & (MAP_ROOM_FLAG_TOWN | MAP_ROOM_FLAG_BOSS) as i32 != 0 {
        return None;
    }
    match area {
        5 => Some(18),
        6 => Some(14),
        13 => Some(6),
        7..=10 => Some(5),
        _ => None,
    }
}

impl Game {
    /// Think and reposition sooner in the campaign's late rooms, only after
    /// aggro and while in ordinary locomotion. Attack cooldown and animations
    /// remain owned by their scripts, as do cities, bosses and companions.
    pub fn late_hostile_decision(&mut self, ch: Character) {
        if !self.aggro_eligible(ch)
            || self.damage.hostile_aggro[ch.number() as usize].is_none()
            || !matches!(self.mem[ch.action()], ACTION_STAND | ACTION_WALK)
        {
            return;
        }
        let Some(current) = self.map_get(0, MAP_ROOM_CURRENT) else { return };
        let Some(area) = self.map_get(current, MAP_ROOM_AREA) else { return };
        let Some(flags) = self.map_get(current, MAP_ROOM_FLAGS) else { return };
        if let Some(cap) = late_decision_cap(area, flags) {
            let timer = self.mem.get(ch.ai_timer());
            if timer > cap {
                self.mem.set(ch.ai_timer(), cap);
            }
        }
    }
}

#[cfg(test)]
#[test]
fn late_aggression_preserves_early_towns_and_bosses() {
    for area in [0, 1, 2, 3, 4, 11, 12] {
        assert_eq!(late_decision_cap(area, 0), None);
    }
    assert_eq!(late_decision_cap(5, 0), Some(18));
    assert_eq!(late_decision_cap(6, 0), Some(14));
    assert_eq!(late_decision_cap(13, 0), Some(6));
    for area in 7..=10 {
        assert_eq!(late_decision_cap(area, 0), Some(5));
        assert_eq!(late_decision_cap(area, MAP_ROOM_FLAG_BOSS as i32), None);
        assert_eq!(late_decision_cap(area, MAP_ROOM_FLAG_TOWN as i32), None);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::test_room::TestRoom;

    fn party(room: &mut TestRoom, count: usize) -> Vec<Character> {
        let mut players = vec![room.victim([0.0, 5.0])];
        for slot in 1..count {
            let hero = room.spawn("CPLAYER", [slot as f32 * 10., 20.0], TEAM_GOOD, 0);
            room.make_strong(hero);
            room.mem.set_u16(LOCAL_PLAYER_CHARACTER + 2 * slot as u32, hero.number());
            room.input.player_device_type[slot] = PLAYER_DEVICE_JOYSTICK_1;
            players.push(hero);
        }
        players
    }

    #[test]
    fn actual_damage_beats_nearby_player_and_pursuit_survives_distance() {
        for count in [2usize, 4] {
            let mut room = TestRoom::new();
            let players = party(&mut room, count);
            let enemy = room.creature("CWTPLATE", [0., 0.]);
            let attacker = players[count - 1];
            room.hurt(enemy, attacker, 8);
            assert_eq!(room.aggro_target(enemy, 18.), Some(attacker.number()));
            room.hurt(enemy, players[0], 8);
            assert_eq!(room.aggro_target(enemy, 18.), Some(attacker.number()), "no target jitter");
            room.mem.set(attacker.x(), 40.);
            room.mem.set(attacker.y(), -35.);
            assert_eq!(room.aggro_target(enemy, 18.), Some(attacker.number()), "pursue beyond sight radius");
            room.mem[attacker.hits()] = 0;
            assert_eq!(room.aggro_target(enemy, 18.), Some(players[0].number()), "fallback to living player");
            room.obj_setup();
            assert!(room.damage.hostile_aggro.iter().all(Option::is_none));
        }
    }

    #[test]
    fn coop_added_boss_switches_to_real_second_attacker_only_at_decision_boundary() {
        for count in [1usize,2,4] {
            let mut room=TestRoom::new();
            let players=party(&mut room,count);
            for (i,h) in players.iter().enumerate() {
                let p=[(i as f32-0.5)*5.0,12.0];
                room.mem.set_floats(h.ptr(),&[p[0],p[1],0.0,p[0],p[1]]);
            }
            room.map.forest_quest.set_stage(3,1);
            let boss=room.creature("CJROOTBS",[0.0,0.0]);
            room.mem.set(boss.second_event_timer(),300);
            room.hurt(boss,players[0],3);
            let first=room.aggro_target(boss,44.0);
            assert_eq!(first,Some(players[0].number()));
            if count>1 {
                let pet=room.spawn("CWUFF",[0.0,4.0],TEAM_GOOD,0);
                room.mem.set(pet.owner(),players[1].number());
                room.hurt(boss,pet,3);
                assert_eq!(room.damage.hostile_aggro[boss.number() as usize].unwrap().recent_damage(1,room.engine.main_game_frame),0,
                    "companion damage does not accumulate co-op threat");
                room.mem.set(boss.invincible_timer(),0);
                room.hurt(boss,players[1],8);
                assert_eq!(room.aggro_target(boss,44.0),first,"no mid-window churn after real damage");
                let before=room.mem.get(boss.position());
                room.engine.main_game_frame+=90;
                room.think(boss);
                assert_eq!(room.mem.get(boss.target()),players[1].number(),"native decision switches to the actual attacker");
                assert_eq!(room.mem.get(boss.position()),before,"changing target is not a teleport");
                assert_eq!(room.aggro_target(boss,44.0),Some(players[1].number()),"new target committed");
                room.engine.main_game_frame+=180;
                room.think(boss);
                assert_ne!(room.mem.get(boss.target()),players[1].number(),"rotate to a different nearby living hero");
            } else {
                room.engine.main_game_frame+=180;
                room.think(boss);
                assert_eq!(room.mem.get(boss.target()),players[0].number(),"solo target unchanged");
            }
            assert_eq!(room.mem.get(boss.box_size()),3.1);
        }
    }

    #[test]
    fn projectiles_and_pet_damage_resolve_to_real_owner() {
        for script in ["PARROW", "PMISSILE"] {
            let mut room = TestRoom::new();
            let players = party(&mut room, 2);
            let enemy = room.creature("CWTPLATE", [0., 0.]);
            let owner = players[1];
            let file = room.file(script, SDF_FILE_IS_RUN);
            room.object.global_spawn_team = TEAM_GOOD;
            room.object.global_spawn_owner = owner.number();
            let ptr = room.obj_spawn(PARTICLE, 0., 2., 2., file, MAX_PARTICLE);
            let particle = Particle::from_ptr(ptr).expect("real projectile");
            room.mem[particle.team()] = TEAM_GOOD;
            room.mem.set(particle.owner(), owner.number());
            room.mem.set(particle.target(), enemy.number());
            room.script.current_object_data = ptr;
            room.damage_target(0, 8, 0);
            assert_eq!(room.aggro_target(enemy, 18.), Some(owner.number()), "{script}");
        }
        let mut room = TestRoom::new();
        let players = party(&mut room, 2);
        let pet = room.spawn("CWUFF", [0., 2.], TEAM_GOOD, 0);
        room.mem.set(pet.owner(), players[1].number());
        let enemy = room.creature("CWTPLATE", [0., 0.]);
        room.hurt(enemy, pet, 8);
        assert_eq!(room.aggro_target(enemy, 18.), Some(players[1].number()));
    }

    #[test]
    fn no_retaliation_for_allies_neutrals_or_zero_damage() {
        let mut room = TestRoom::new();
        let players = party(&mut room, 2);
        for team in [TEAM_NEUTRAL, TEAM_GOOD] {
            let creature = room.spawn("CSQUIRE", [0., 0.], team, 0);
            room.hurt(creature, players[1], 8);
            assert_eq!(room.aggro_target(creature, 18.), None);
        }
        let enemy = room.creature("CWTPLATE", [0., 0.]);
        room.mem[enemy.defense(0)] = 30;
        room.hurt(enemy, players[1], 2);
        assert_eq!(room.aggro_target(enemy, 18.), None);
    }
}
