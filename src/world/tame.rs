// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Elves tame animals.
//!
//! It takes a moment, in which both of them stand still and nobody may hurt them.  A tamed animal grows with its
//! Elf.  It remembers what it was before, so that nothing is added twice, and to get that back when the Elf takes
//! another one.  `ITAME.SRC` has the part that the player sees.

use crate::prelude::*;

const FRAMES: u32 = 36;
/// An animal that was disturbed doesn't want to try again for this time.
const RETRY_FRAMES: u32 = 54;
/// Taming another one needs a second time within these, because the first one leaves.
const SWITCH_FRAMES: u32 = 180;
/// The animal stays calm for a moment, to make that possible.
const CALM_FRAMES: u16 = 75;
const RANGE: f32 = 12.0;
/// How much higher or lower the animal can be.
const HEIGHT: f32 = 1.3;
const FLYING_HEIGHT: f32 = 6.0;
/// An animal that fights somebody else this close isn't taken away from them.
const FIGHT_RANGE: f32 = 10.0;

const CLASS_ELF: u8 = 4;
const CLASS_NONE: u8 = 255;
const ITEM_TAME: u16 = 133;
// The same as in DEFINE.TXT
const AI_STATE_FOLLOW: u8 = 1;
const AI_STATE_WANDER: u8 = 3;
const AI_STATE_RALLY: u8 = 5;
const AI_STATE_CHARGE: u8 = 7;
const AI_STATE_DOOR: u8 = 8;
const AI_STATE_ATTACK_FOLLOW: u8 = 4;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Rank {
    Common,
    Tough,
    Late,
}

impl Rank {
    fn listens_to(self, level: u8, dexterity: u8) -> bool {
        match self {
            Rank::Common => true,
            Rank::Tough => level >= 5 && dexterity >= 20,
            Rank::Late => level >= 8 && dexterity >= 35,
        }
    }
}

/// How hard it is to tame, or nothing if it isn't an animal or never listens.  The variant is a part of the
/// colors.
fn species_rank(script: &str, colors: u8, is_boss_room: bool) -> Option<Rank> {
    let by_variant = |ranks: [Rank; 4]| Some(ranks[colors as usize >> 6]);
    let variant = colors >> 6;
    match script {
        "CRAT" if variant == 2 && (is_boss_room || colors & 15 == 15) => None,
        "CRAT" => by_variant([Rank::Common, Rank::Common, Rank::Tough, Rank::Tough]),
        "CTRANCH" if variant == 3 => None,
        "CTRANCH" => by_variant([Rank::Common, Rank::Tough, Rank::Late, Rank::Late]),
        "CWUFF" | "CSNAKE" | "CBAT" | "CGRUBBUG" | "CKITTEN" => {
            by_variant([Rank::Common, Rank::Tough, Rank::Late, Rank::Late])
        }
        "CGRUBMUM" | "CROACHIE" => by_variant([Rank::Tough, Rank::Tough, Rank::Late, Rank::Late]),
        "CWHELP" | "CWTSTRIX" => Some(Rank::Late),
        // Ordinary Forest fauna only: never the quest bosses, plants or core golems.
        "CJPFROG" | "CJPMONK" if !is_boss_room => Some(Rank::Common),
        "CJPJAG" | "CJPTATU" | "CJPCENT" | "CJPDRAG" if !is_boss_room => Some(Rank::Tough),
        // The six living Desert creatures share a script. Mummies, spirits and boss rooms never qualify.
        "CDSMOB" if !is_boss_room && colors >> 5 <= 5 => Some(Rank::Tough),
        _ => None,
    }
}

fn grown_hits(before: u8, level: u8, elf_hits: u8) -> u8 {
    before.saturating_add(level.min(10)).saturating_add(elf_hits.min(100) / 10).min(100)
}

/// Strength, dexterity or intelligence
fn grown_stat(before: u8, elf_stat: u8) -> u8 {
    before.saturating_add(elf_stat.min(50) / 4).min(50)
}

/// What the script tells the player.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Progress {
    Taming = 1,
    Interrupted,
    /// It would take the place of another one, so the player has to do it again
    AsksAgain,
    Tamed,
}

#[derive(Clone, Copy)]
struct Taming {
    elf: Character,
    animal: Character,
    started: u32,
    elf_hits: u8,
    animal_hits: u8,
    progress: Progress,
}

#[derive(Clone, Default)]
pub struct TameState {
    /// One for each Elf who did it, with how it ended
    tamings: Vec<Taming>,
    /// Animals that don't want to, and until when
    disturbed: Vec<(Character, u32)>,
    /// Elves who can switch to an animal, and until when
    switches: Vec<(Character, Character, u32)>,
    // Room-local navigation history is deliberately not part of the save.
    rat_rooms: Vec<(Character, u16)>,
}

impl TameState {
    pub(crate) fn delay_for_practice(&mut self, elapsed: u32) {
        for t in &mut self.tamings {
            t.started = t.started.saturating_add(elapsed);
        }
        for (_, time) in &mut self.disturbed {
            *time = time.saturating_add(elapsed);
        }
        for (_, _, time) in &mut self.switches {
            *time = time.saturating_add(elapsed);
        }
    }

    /// The number belongs to another character now.
    pub fn forget(&mut self, character: u16) {
        self.tamings.retain(|taming| taming.elf.number() != character && taming.animal.number() != character);
        self.disturbed.retain(|(animal, _)| animal.number() != character);
        self.switches.retain(|(elf, animal, _)| elf.number() != character && animal.number() != character);
        self.rat_rooms.retain(|(rat, _)| rat.number() != character);
    }

    fn of(&self, elf: Character) -> Option<&Taming> {
        self.tamings.iter().find(|taming| taming.elf == elf)
    }

    fn is_busy(&self, elf: Character) -> bool {
        self.of(elf).is_some_and(|taming| taming.progress == Progress::Taming)
    }
}

impl Game {
    /// Goes on with it for a frame, and lets the tamed animals grow.
    pub fn tame_update(&mut self) {
        let mut tamings = std::mem::take(&mut self.tame.tamings);
        for taming in tamings.iter_mut().filter(|taming| taming.progress == Progress::Taming) {
            taming.progress = self.tame_step(*taming);
        }
        self.tame.tamings = tamings;

        // The one from before would attack the other, so it waits while the player aims and decides
        let frame = self.engine.main_game_frame;
        self.tame.switches.retain(|&(.., until)| frame < until);
        let is_taming = |taming: &&Taming| taming.progress == Progress::Taming;
        let busy = self.tame.tamings.iter().filter(is_taming).map(|taming| taming.elf);
        let deciding = self.tame.switches.iter().map(|&(elf, ..)| elf);
        let elves: Vec<Character> = busy.chain(deciding).chain(self.aim_users(ITEM_TAME)).collect();
        let waiting: Vec<Character> = elves.into_iter().flat_map(|elf| self.companions_of(elf)).collect();
        for animal in waiting {
            self.tame_hold(animal);
            self.mem.set(animal.target(), MAX_CHARACTER);
            self.character_pause_tame_attack(animal);
        }

        // The selected wild animal must be calm even during the aim and
        // between the two confirmations. Only the actual eligible candidate
        // under the ring is held, never every animal nearby.
        let candidates:Vec<_>=self.aim_users(ITEM_TAME)
            .filter_map(|elf|self.tame_aim_target(elf).map(|animal|(elf,animal)))
            .chain(self.tame.switches.iter().filter_map(|&(elf,animal,until)|
                (frame<until && self.can_tame(elf.number() as i32,animal.number() as i32)).then_some((elf,animal))))
            .collect();
        for (elf,animal) in candidates {
            self.tame_hesitate(elf,animal);
            self.mem.set(animal.target(),MAX_CHARACTER);
            self.character_pause_tame_attack(animal);
        }

        for i in 0..MAX_CHARACTER {
            let animal = Character::nth(i as u32);
            if self.object.main_character_on[i as usize] != 0 && self.is_tamed(animal) {
                self.tame_grow(animal);
                self.tame_wake_rat(animal);
                if self.mem[animal.ai_mode()] == 137 && self.mem.get(animal.ai_timer()) == 0 && self.is_visible_companion(animal) { self.mem.set(animal.ai_timer(), 1); }
            }
        }
    }

    fn tame_step(&mut self, taming: Taming) -> Progress {
        let Taming { elf, animal, .. } = taming;
        let frame = self.engine.main_game_frame;
        let is_hurt = self.mem[elf.hits()] < taming.elf_hits || self.mem[animal.hits()] < taming.animal_hits;
        if is_hurt || !self.can_be_tamed(elf, animal) {
            return self.tame_disturb(animal);
        }
        if frame < taming.started + FRAMES {
            self.tame_hesitate(elf, animal);
            return Progress::Taming;
        }

        let has_other = self.companions_of(elf).next().is_some();
        let is_sure = self.tame.switches.iter().any(|&(e, a, until)| (e, a) == (elf, animal) && frame < until);
        self.tame.switches.retain(|&(e, ..)| e != elf);
        if has_other && !is_sure {
            self.tame.switches.push((elf, animal, frame + SWITCH_FRAMES));
            if self.mem.get(animal.ai_timer()) > 0 {
                self.mem.set(animal.ai_timer(), CALM_FRAMES);
            }
            return Progress::AsksAgain;
        }
        self.tame_capture(elf, animal);
        Progress::Tamed
    }

    fn tame_disturb(&mut self, animal: Character) -> Progress {
        let frame = self.engine.main_game_frame;
        self.tame.disturbed.retain(|&(other, until)| other != animal && frame < until);
        self.tame.disturbed.push((animal, frame + RETRY_FRAMES));
        Progress::Interrupted
    }

    /// The animal looks at the Elf, and doesn't do anything else.
    fn tame_hesitate(&mut self, elf: Character, animal: Character) {
        let way =
            [(elf.x(), animal.x()), (elf.y(), animal.y())].map(|(to, from)| self.mem.get(to) - self.mem.get(from));
        self.mem.set(animal.spin(), (atan2(way[Y], way[X]) * (65535.0 / (2.0 * PI))) as i32 as u16);
        self.tame_hold(animal);
    }

    fn tame_hold(&mut self, animal: Character) {
        let place = [animal.x(), animal.y()].map(|field| self.mem.get(field));
        self.mem.set(animal.goto_x(), place[X]);
        self.mem.set(animal.goto_y(), place[Y]);
        if self.mem.get(animal.ai_timer()) > 0 {
            // It thinks again when this gets to 0
            self.mem.set(animal.ai_timer(), 2);
        }
    }

    fn tame_capture(&mut self, elf: Character, animal: Character) {
        // The confirmed capture consumed its ring. Clear even a surviving
        // entry in a different player slot before this tick's waiting list.
        self.aim_finish_item(elf, ITEM_TAME);
        let others: Vec<Character> = self.companions_of(elf).collect();
        for other in others {
            self.tame_release(other);
        }

        let before = [animal.hits_max(), animal.strength(), animal.dexterity(), animal.intelligence()];
        for (i, field) in before.into_iter().enumerate() {
            self.mem[animal.stats_before(i as u32)] = self.mem[field];
        }
        self.mem[animal.team()] = self.mem[elf.team()];
        self.mem.set(animal.owner(), elf.number());
        self.mem.set(animal.target(), MAX_CHARACTER);
        self.mem.set(animal.experience(), 0);
        self.mem[animal.level()] = 1;
        let script = self.mem.slice(MAIN_CHARACTER_SCRIPT_NAME + animal.number() as u32 * 8, 8);
        if script.starts_with(b"CDSMOB\0") {
            // Desert AI state encodes dive and burrow; a separate tagged order retains it.
            self.mem[animal.ai_mode()] = 128 + AI_STATE_ATTACK_FOLLOW;
        } else {
            self.mem[animal.ai_state()] = AI_STATE_ATTACK_FOLLOW;
        }
        // A dormant animal has no pending AI tick; ownership must wake it.
        // Start a fresh decision, not the remaining wild cooldown or waypoint.
        self.mem.set(animal.ai_timer(), 1);
        self.mem[animal.last_waypoint()] = 255;
        self.mem[animal.next_waypoint()] = 255;
        // The room doesn't make a new one, or there would be experience without end
        self.mem[animal.room_object()] = 255;
        (0..6).for_each(|i| self.mem.set_item(animal.item(i), 0));
        self.tame_grow(animal);
        self.tame_show_team(animal);
    }

    /// Unlike an ordinary monster, the Elf's rat must never remain dormant after a
    /// room change or after a scripted command temporarily clears its AI timer.
    fn tame_rat_owner(&self, rat: Character) -> Option<Character> {
        if !self.is_tamed(rat) || self.mem[rat.hits()] == 0 || self.mem[rat.team()] != TEAM_GOOD
            || self.mem.slice(MAIN_CHARACTER_SCRIPT_NAME + u32::from(rat.number()) * 8, 8) != b"CRAT\0\0\0\0"
        { return None; }
        let owner = self.mem.get(rat.owner());
        if owner >= MAX_CHARACTER || self.object.main_character_on[owner as usize] == 0 { return None; }
        let elf = Character::nth(u32::from(owner));
        (self.mem[elf.class()] == CLASS_ELF && self.mem[elf.hits()] > 0).then_some(elf)
    }

    fn tame_wake_rat(&mut self, rat: Character) {
        if self.tame_rat_owner(rat).is_none() || self.tame_holding(rat) { return; }
        let room = self.map.map_current_room;
        if let Some((_, previous)) = self.tame.rat_rooms.iter_mut().find(|(c, _)| *c == rat) {
            if *previous != room {
                *previous = room;
                self.mem[rat.last_waypoint()] = 255;
                self.mem[rat.next_waypoint()] = 255;
                self.mem[rat.ai_state()] = AI_STATE_ATTACK_FOLLOW;
                self.mem.set(rat.target(), MAX_CHARACTER);
                self.mem.set(rat.ai_timer(), 1);
            }
        } else {
            self.tame.rat_rooms.push((rat, room));
        }
        if self.mem.get(rat.ai_timer()) == 0 {
            self.mem.set(rat.ai_timer(), 1);
        }
    }

    pub(super) fn tame_survival_decision(&mut self, animal: Character) -> bool {
        if self.mem[animal.ai_mode()] != 137 || !self.is_visible_companion(animal) { return false; }
        if self.tame_holding(animal) { self.mem.set(animal.ai_timer(), 1); return true; }
        let script = self.sdf_find_filetype("CSURV", SDF_FILE_IS_RUN);
        if script != NULL {
            let run = self.sdf_index_get_data(script);
            self.fast_run_script(run, FAST_FUNCTION_AISCRIPT, animal.ptr());
        } else {
            self.mem.set(animal.goto(), [self.mem.get(animal.x()),self.mem.get(animal.y())]);
            self.mem.set(animal.ai_timer(), 8);
        }
        true
    }

    /// Native AI chooses combat and orders. Only recover an unreachable walking
    /// destination for a captured rat. Every move still goes through real physics.
    pub(super) fn tame_rat_navigate(&mut self, rat: Character) {
        let Some(elf) = self.tame_rat_owner(rat) else { return; };
        if self.tame_holding(rat) || !matches!(self.mem[rat.action()], ACTION_STAND | ACTION_WALK)
            || self.mem.get(rat.petrify_timer()) != 0 || self.mem.get(rat.mount()) < MAX_CHARACTER
        { return; }
        let mode = self.mem[rat.ai_state()];
        if !matches!(mode, AI_STATE_FOLLOW | AI_STATE_ATTACK_FOLLOW | AI_STATE_RALLY | AI_STATE_CHARGE | AI_STATE_DOOR) { return; }
        let pos = |g: &Self, a: Character| [g.mem.get(a.x()), g.mem.get(a.y())];
        let origin = pos(self, rat);
        let owner = pos(self, elf);
        let owner_distance = (owner[0]-origin[0]).hypot(owner[1]-origin[1]);
        let target = self.mem.get(rat.target());
        let target = (target < MAX_CHARACTER && self.object.main_character_on[target as usize] != 0)
            .then(|| Character::nth(u32::from(target)));
        let enemy = target.filter(|&c| self.mem[c.hits()] > 0 && self.mem[c.team()] != TEAM_GOOD && self.mem[c.team()] != TEAM_NEUTRAL);
        let goal_actor = if mode == AI_STATE_DOOR {
            let Some(door) = target else { return; }; door
        } else if mode == AI_STATE_CHARGE || (mode == AI_STATE_ATTACK_FOLLOW && owner_distance <= 12.0) {
            enemy.unwrap_or(elf)
        } else { elf };
        let goal = pos(self, goal_actor);
        let dx = goal[0]-origin[0]; let dy = goal[1]-origin[1];
        let distance = dx.hypot(dy);
        // Stand on the reachable, near side of the owner, never blindly aim
        // 3.5 feet behind their facing (which may be inside a cellar wall).
        if goal_actor == elf {
            self.mem.set(rat.target(), elf.number());
            if distance < 3.6 {
                self.mem.set(rat.goto(), origin);
                return;
            }
        } else if distance < 2.0 { return; }
        let stand_off = if goal_actor == elf { 3.5 } else { 0.0 };
        if !distance.is_finite() || distance < 0.01 { return; }
        let goal = [goal[0]-dx/distance*stand_off, goal[1]-dy/distance*stand_off];
        let native = self.mem.get(rat.goto());
        let radius = (self.mem.get(rat.box_size()) * 0.75).clamp(0.4, 1.2);
        let height = f32::from(self.mem[rat.height()]);
        let data = self.common.roombuffer;
        let floor = |p: [f32; 2]| self.room_heightmap_height(data, p[0], p[1]);
        let water = self.room.room_water_level;
        let is_wet = self.mem.get(rat.flags()) & CHAR_IN_WATER != 0;
        // Fixed obstacles are characters in classic rooms as well as geometry.
        // Existing overlap is allowed to escape, never to go deeper into a prop.
        let obstacles: Vec<_> = (0..MAX_CHARACTER).filter_map(|i| {
            let c = Character::nth(u32::from(i));
            if c == rat || c == goal_actor || self.object.main_character_on[i as usize] == 0
                || self.mem[c.team()] != TEAM_NEUTRAL || self.mem.get(c.flags()) & CHAR_NO_COLLISION != 0
                || self.mem.get(c.no_collision_timer()) > 0 { return None; }
            let p = pos(self,c);
            if (p[0]-origin[0]).hypot(p[1]-origin[1]) > 32.0 { return None; }
            let size = self.mem.get(c.box_size());
            (size > 0.15 && self.mem[c.height()] > 0 && (self.mem.get(c.z())-self.mem.get(rat.z())).abs() < 2.0)
                .then_some((p,(size+radius).min(8.0)))
        }).collect();
        let safe = |a: [f32; 2], b: [f32; 2]| -> bool {
            let dx = b[0]-a[0]; let dy = b[1]-a[1];
            let d = dx.hypot(dy);
            if !d.is_finite() || d < 0.01 { return false; }
            let len = d.min(6.0);
            let steps = (len / 0.6).ceil() as usize;
            let mut prev = floor(a);
            for k in 1..=steps {
                let t = (k as f32 * len / steps as f32) / d;
                let p = [a[0]+dx*t,a[1]+dy*t];
                let f = floor(p);
                if f > 75.0 || f < -60.0 || f > prev + 1.25 || f < prev - 2.5
                    || (!is_wet && f+height*0.4 < water) { return false; }
                for sign in [-1.0,1.0] {
                    let side = [p[0]+sign*dy/d*radius,p[1]-sign*dx/d*radius];
                    let s = floor(side);
                    if s > f + 1.5 || s < f - 2.5 || (!is_wet && s+height*0.4<water) { return false; }
                }
                for &(q,r) in &obstacles {
                    let old = (a[0]-q[0]).hypot(a[1]-q[1]);
                    let next = (p[0]-q[0]).hypot(p[1]-q[1]);
                    if (old >= r && next < r - 0.05) || (old < r && next < old - 0.05) { return false; }
                }
                prev = f;
            }
            true
        };
        let destination = if safe(origin,goal) { Some(goal) }
            else if (native[0]-origin[0]).hypot(native[1]-origin[1]) > 1.25 && safe(origin,native) { Some(native) }
            else {
                // Search a bounded grid only when both direct and native room
                // waypoints are unusable. Choose the reachable point closest to
                // the real goal, and walk toward its first two clear steps.
                const N: usize = 17;
                const STEP: f32 = 1.6;
                let center = (N*N)/2;
                let point = |i: usize| [origin[0]+(i%N) as f32*STEP-8.0*STEP, origin[1]+(i/N) as f32*STEP-8.0*STEP];
                let mut parent = [usize::MAX; N*N]; parent[center] = center;
                let mut queue = std::collections::VecDeque::from([center]);
                let mut best = center;
                let score = |i: usize| { let p=point(i); (p[0]-goal[0]).hypot(p[1]-goal[1]) };
                while let Some(i) = queue.pop_front() {
                    if score(i) < score(best) { best=i; }
                    if score(best) < 1.25 { break; }
                    for (ox,oy) in [(1,0),(-1,0),(0,1),(0,-1),(1,1),(-1,1),(1,-1),(-1,-1)] {
                        let x=(i%N) as i32+ox; let y=(i/N) as i32+oy;
                        if x<0 || y<0 || x>=N as i32 || y>=N as i32 { continue; }
                        let j=y as usize*N+x as usize;
                        if parent[j]!=usize::MAX || !safe(point(i),point(j)) { continue; }
                        parent[j]=i; queue.push_back(j);
                    }
                }
                if best == center { None }
                else {
                    let mut path=vec![best];
                    while parent[*path.last().unwrap()]!=center { path.push(parent[*path.last().unwrap()]); }
                    path.reverse();
                    let first=path[0];
                    let next=path.get(1).copied().filter(|&i|safe(origin,point(i))).unwrap_or(first);
                    Some(point(next))
                }
            };
        if let Some(next) = destination {
            self.mem.set(rat.goto(), next);
        }
        // No native idle timeout or heart detour can leave a far rat motionless
        // for several seconds; next decision in at most 10 updates.
        let timer = self.mem.get(rat.ai_timer());
        if timer > 10 { self.mem.set(rat.ai_timer(), 10); }
    }

    /// The animal goes its own way, and is what it was before.
    fn tame_release(&mut self, animal: Character) {
        let before = [0, 1, 2, 3].map(|i| self.mem[animal.stats_before(i)]);
        (0..4).for_each(|i| self.mem[animal.stats_before(i)] = 0);
        let [hits, strength, dexterity, intelligence] = before;
        self.mem[animal.hits_max()] = hits;
        self.mem[animal.hits_tapped()] = self.mem[animal.hits_tapped()].min(hits.saturating_sub(1));
        self.mem[animal.hits()] = self.mem[animal.hits()].min(hits - self.mem[animal.hits_tapped()]);
        self.mem[animal.strength()] = strength;
        self.mem[animal.dexterity()] = dexterity;
        self.mem[animal.intelligence()] = intelligence;
        self.mem.set(animal.owner(), MAX_CHARACTER);
        self.mem.set(animal.target(), MAX_CHARACTER);
        self.mem[animal.team()] = TEAM_NEUTRAL;
        self.mem[animal.ai_state()] = AI_STATE_WANDER;
        if self.mem[animal.ai_mode()] >= 128 { self.mem[animal.ai_mode()] = 0; }
        self.tame_show_team(animal);
    }

    /// The eyes have the color of the team.
    fn tame_show_team(&mut self, animal: Character) {
        let script = self.object.main_character_script_start[animal.number() as usize];
        self.fast_run_script(script, FAST_FUNCTION_MODELSETUP, animal.ptr());
        self.fast_run_script(script, FAST_FUNCTION_DEFENSERATING, animal.ptr());
    }

    fn is_tamed(&self, animal: Character) -> bool {
        self.mem[animal.stats_before(0)] > 0 && self.mem[animal.class()] == CLASS_NONE
    }

    /// Only living, genuinely domesticated fauna with a living Elf owner.
    pub(crate) fn is_visible_companion(&self, animal: Character) -> bool {
        if self.object.main_character_on[animal.number() as usize] == 0
            || self.mem[animal.hits()] == 0 || !self.is_tamed(animal) {
            return false;
        }
        let owner = self.mem.get(animal.owner());
        if owner >= MAX_CHARACTER || self.object.main_character_on[owner as usize] == 0 { return false; }
        let elf = Character::nth(owner as u32);
        self.mem[elf.class()] == CLASS_ELF && self.mem[elf.hits()] > 0
            && self.mem[elf.team()] == self.mem[animal.team()]
    }

    pub(crate) fn tamed_marker_characters(&self) -> Vec<Character> {
        if self.network_guest_readonly() { return self.network_guest_tamed_characters(); }
        (0..MAX_CHARACTER).map(|i| Character::nth(i as u32))
            .filter(|&animal| self.is_visible_companion(animal)).collect()
    }

    /// Camera-facing green diamond, black outline; depth testing prevents
    /// revealing a pet completely behind walls.
    pub(crate) fn draw_tamed_markers(&self) {
        let pets = self.tamed_marker_characters();
        if pets.is_empty() { return; }
        let side = [self.mem.f32(ROTATE_CAMERA_MATRIX),self.mem.f32(ROTATE_CAMERA_MATRIX+16),self.mem.f32(ROTATE_CAMERA_MATRIX+32)];
        let up = [self.mem.f32(ROTATE_CAMERA_MATRIX+8),self.mem.f32(ROTATE_CAMERA_MATRIX+24),self.mem.f32(ROTATE_CAMERA_MATRIX+40)];
        use crate::graphics::gl;
        gl::with_world_overlay(false, true, || {
            for pet in pets {
                let p=[self.mem.get(pet.x()),self.mem.get(pet.y()),self.mem.get(pet.z()) + f32::from(self.mem[pet.height()]).max(1.)+0.7];
                for (scale, color) in [(1.0,[15,26,19,255]),(0.72,[96,238,106,255])] {
                    gl::color4ub(color[0],color[1],color[2],color[3]);
                    gl::begin(gl::TRIANGLE_FAN);
                    for [u,v] in [[0.,0.48],[0.40,0.],[0.,-0.48],[-0.40,0.]] {
                        let q: [f32;3]=std::array::from_fn(|i|p[i]+scale*(u*side[i]+v*up[i]));
                        gl::vertex3f(q[0],q[1],q[2]);
                    }
                    gl::end();
                }
            }
        });
    }

    /// The animals that this Elf tamed.  It's one, or none.
    fn companions_of(&self, elf: Character) -> impl Iterator<Item = Character> + '_ {
        (0..MAX_CHARACTER)
            .filter(|i| self.object.main_character_on[*i as usize] != 0)
            .map(|i| Character::nth(i as u32))
            .filter(move |ch| self.is_tamed(*ch) && self.mem.get(ch.owner()) == elf.number() && self.mem[ch.hits()] > 0)
    }

    /// It doesn't heal, there's only more to heal.
    fn tame_grow(&mut self, animal: Character) {
        let owner = self.mem.get(animal.owner());
        if owner >= MAX_CHARACTER || self.object.main_character_on[owner as usize] == 0 {
            return;
        }
        let elf = Character::nth(owner as u32);
        let hits = grown_hits(self.mem[animal.stats_before(0)], self.mem[elf.level()], self.mem[elf.hits_max()]);
        self.mem[animal.hits_max()] = hits;
        self.mem[animal.hits()] = self.mem[animal.hits()].min(hits);
        for (i, stat, elf_stat) in [
            (1, animal.strength(), elf.strength()),
            (2, animal.dexterity(), elf.dexterity()),
            (3, animal.intelligence(), elf.intelligence()),
        ] {
            self.mem[stat] = grown_stat(self.mem[animal.stats_before(i)], self.mem[elf_stat]);
        }
    }

    // ---- who can be tamed

    fn can_be_tamed(&self, elf: Character, animal: Character) -> bool {
        self.object.main_character_on[elf.number() as usize] != 0
            && self.object.main_character_on[animal.number() as usize] != 0
            && self.character_is_free(elf)
            && self.is_tamable(animal, elf)
            && self.is_nobodys(animal, elf)
            && self.is_in_reach(elf, animal)
    }

    /// Same eligible nearest target and strict five-foot snap radius as
    /// AIMING.SRC. The actual ring follows the controller's current aim point.
    fn tame_aim_target(&self,elf:Character)->Option<Character> {
        let n=elf.number() as i32;
        if !matches!(self.aim_get(n,0),1|2) {return None;}
        let x=self.aim_get(n,2) as f32*0.001;
        let y=self.aim_get(n,3) as f32*0.001;
        let mut best=None;
        let mut distance=25.0;
        for i in 0..MAX_CHARACTER {
            if self.object.main_character_on[i as usize]==0 {continue;}
            let animal=Character::nth(i as u32);
            let dx=self.mem.get(animal.x())-x;
            let dy=self.mem.get(animal.y())-y;
            let d=dx*dx+dy*dy;
            if d<distance && self.can_tame(n,i as i32) {
                distance=d;
                best=Some(animal);
            }
        }
        best
    }
    /// Animals waiting during taming do not attack through incidental contact.
    pub(super) fn tame_holding(&self, animal: Character) -> bool {
        if self.object.main_character_on[animal.number() as usize] == 0 || self.mem[animal.hits()] == 0 {
            return false;
        }
        if self.tame.tamings.iter().any(|t| t.animal == animal && t.progress == Progress::Taming) {
            return true;
        }
        // Recheck the live aim here as well: the player's input can open the
        // ring after tame_update and before this tick's collision callbacks.
        if self.aim_users(ITEM_TAME).any(|elf|self.tame_aim_target(elf)==Some(animal))
            || self.tame.switches.iter().any(|&(elf,candidate,until)| candidate==animal
                && self.engine.main_game_frame<until
                && self.can_tame(elf.number() as i32,candidate.number() as i32)) {
            return true;
        }
        if !self.is_tamed(animal) {
            return false;
        }
        let owner = self.mem.get(animal.owner());
        if owner >= MAX_CHARACTER || self.object.main_character_on[owner as usize] == 0 {
            return false;
        }
        let elf = Character::nth(owner as u32);
        self.tame.is_busy(elf)
            || self.tame.switches.iter().any(|&(e, _, until)| e == elf && self.engine.main_game_frame < until)
            || self.aim_users(ITEM_TAME).any(|e| e == elf)
    }
    /// Whether it's an animal that listens to this Elf, and that isn't busy.
    fn is_tamable(&self, animal: Character, elf: Character) -> bool {
        let name = self.mem.slice(MAIN_CHARACTER_SCRIPT_NAME + animal.number() as u32 * 8, 8);
        let name: String = name.iter().take_while(|letter| **letter != 0).map(|letter| *letter as char).collect();
        let room = self.map.map_current_room;
        let is_boss_room =
            room < self.map.num_map_room && self.mem[MAP_ROOM_DATA + room as u32 * 40 + 13] & MAP_ROOM_FLAG_BOSS != 0;
        let Some(rank) = species_rank(&name, self.mem[animal.equip_colors(0)], is_boss_room) else { return false };

        let bat_in_normal_flight = name == "CBAT"
            && self.mem[animal.action()] == ACTION_JUMP
            && self.mem.get(animal.flags()) & CHAR_HOVER_ON != 0
            && self.mem[animal.hits()] > 0
            && self.mem.get(animal.mount()) >= MAX_CHARACTER
            && self.mem.get(animal.petrify_timer()) == 0;
        rank.listens_to(self.mem[elf.level()], self.mem[elf.dexterity()])
            && (self.character_is_free(animal) || bat_in_normal_flight)
            && self.mem.get(animal.rider()) >= MAX_CHARACTER
            && self.mem[animal.hits_max()] < 255
            && self.mem[animal.alpha()] >= 64
            && self.mem[animal.other_flags()] as i32 & OTHER_FLAG_NO_MORPH == 0
            && self.mem.get(animal.flags()) & CHAR_NO_COLLISION == 0
    }

    /// Whether it's a wild one, and doesn't fight or listen to somebody else.
    fn is_nobodys(&self, animal: Character, elf: Character) -> bool {
        let team = self.mem[animal.team()];
        let is_there = |number: u16| {
            number < MAX_CHARACTER
                && number != animal.number()
                && number != elf.number()
                && self.object.main_character_on[number as usize] != 0
        };
        let target = self.mem.get(animal.target());
        let is_fighting = is_there(target) && {
            let hero = Character::nth(target as u32);
            self.mem[hero.hits()] > 0
                && self.mem[hero.team()] == TEAM_GOOD
                && self.distance_squared(animal, hero) < FIGHT_RANGE * FIGHT_RANGE
        };
        let is_taken = self
            .tame
            .tamings
            .iter()
            .any(|taming| taming.progress == Progress::Taming && taming.animal == animal && taming.elf != elf);
        team != TEAM_NEUTRAL
            && team != self.mem[elf.team()]
            && !is_there(self.mem.get(animal.owner()))
            && !is_fighting
            && !is_taken
    }

    fn is_in_reach(&self, elf: Character, animal: Character) -> bool {
        let is_flying = self.mem.get(animal.flags()) & CHAR_HOVER_ON != 0;
        let height = self.mem.get(animal.z()) - self.mem.get(elf.z());
        let floor = self.mem.get(animal.floor_z()) - self.mem.get(elf.floor_z());
        self.distance_squared(elf, animal) <= RANGE * RANGE
            && height.abs() <= if is_flying { FLYING_HEIGHT } else { HEIGHT }
            && (!is_flying || floor.abs() <= HEIGHT)
            && self.has_no_wall_between(elf, animal)
    }

    fn has_no_wall_between(&self, from: Character, to: Character) -> bool {
        let [from, to] = [from, to].map(|ch| [ch.x(), ch.y(), ch.z()].map(|field| self.mem.get(field)));
        // Keep the samples close enough for the longer reach, instead of skipping over a wall.
        let distance = (to[X] - from[X]).hypot(to[Y] - from[Y]);
        let steps = (distance * ROOM_HEIGHTMAP_PRECISION).ceil().max(4.0) as u32;
        (1..steps).all(|step| {
            let part = step as f32 / steps as f32;
            let [x, y, z] = [X, Y, Z].map(|i| from[i] + (to[i] - from[i]) * part);
            self.room_heightmap_height_slow(self.common.roombuffer, x, y) <= z + HEIGHT
        })
    }

    fn distance_squared(&self, a: Character, b: Character) -> f32 {
        let [x, y] = [(a.x(), b.x()), (a.y(), b.y())].map(|(a, b)| self.mem.get(a) - self.mem.get(b));
        x * x + y * y
    }

    // ---- the player

    /// Returns whether this local player is taming now, and can't walk.  Any button ends it.
    pub fn tame_player(&mut self, player: usize, elf: Character) -> bool {
        if !self.tame.is_busy(elf) {
            return false;
        }
        let pressed = std::mem::take(&mut self.input.player_device_button_pressed[player]);
        if (0..4).any(|button| pressed[button]) {
            self.tame_interrupt(elf);
        }
        true
    }

    fn tame_interrupt(&mut self, elf: Character) {
        let Some(animal) = self.tame.of(elf).map(|taming| taming.animal) else { return };
        let progress = self.tame_disturb(animal);
        for taming in self.tame.tamings.iter_mut().filter(|taming| taming.elf == elf) {
            taming.progress = progress;
        }
    }
}

// ---- what the scripts ask for

const TAME_PROGRESS: i32 = 0;
const TAME_ANIMAL: i32 = 1;
const TAME_COMPANION: i32 = 2;
const TAME_REACH: i32 = 3;
const TAME_HOLDING: i32 = 4;
const TAME_RAT_NAVIGATION: i32 = 5;

impl Game {
    /// `TAME_ANIMAL` starts with an animal, and `TAME_PROGRESS` forgets how it ended.
    pub fn tame_set(&mut self, elf: i32, what: i32, value: i32) {
        let numbers = 0..MAX_CHARACTER as i32;
        if what == TAME_RAT_NAVIGATION && numbers.contains(&elf) {
            self.tame_rat_navigate(Character::nth(elf as u32));
            return;
        }
        if !numbers.contains(&elf) || !matches!(what, TAME_PROGRESS | TAME_ANIMAL) {
            return;
        }
        let elf = Character::nth(elf as u32);
        self.tame.tamings.retain(|taming| taming.elf != elf);
        if what == TAME_ANIMAL && self.can_tame(elf.number() as i32, value) {
            let animal = Character::nth(value as u32);
            self.tame.tamings.push(Taming {
                elf,
                animal,
                started: self.engine.main_game_frame,
                elf_hits: self.mem[elf.hits()],
                animal_hits: self.mem[animal.hits()],
                progress: Progress::Taming,
            });
        }
    }

    pub fn tame_get(&self, elf: i32, what: i32) -> i32 {
        if what == TAME_HOLDING {
            return ((0..MAX_CHARACTER as i32).contains(&elf) && self.tame_holding(Character::nth(elf as u32))) as i32;
        }
        if what == TAME_REACH {
            return (RANGE * 1000.0) as i32;
        }
        if what == TAME_COMPANION {
            if !(0..MAX_CHARACTER as i32).contains(&elf) || self.object.main_character_on[elf as usize] == 0 {
                return MAX_CHARACTER as i32;
            }
            let elf = Character::nth(elf as u32);
            if self.mem[elf.class()] != CLASS_ELF || self.mem[elf.hits()] == 0 {
                return MAX_CHARACTER as i32;
            }
            return self.companions_of(elf).next().map_or(MAX_CHARACTER as i32, |pet| pet.number() as i32);
        }
        let Some(taming) = self.tame.tamings.iter().find(|taming| taming.elf.number() as i32 == elf) else { return 0 };
        match what {
            TAME_PROGRESS => taming.progress as i32,
            TAME_ANIMAL => taming.animal.number() as i32,
            _ => 0,
        }
    }

    /// Whether the Elf can start with this animal now.
    pub fn can_tame(&self, elf: i32, animal: i32) -> bool {
        let numbers = 0..MAX_CHARACTER as i32;
        if !numbers.contains(&elf) || !numbers.contains(&animal) {
            return false;
        }
        let frame = self.engine.main_game_frame;
        let animal = Character::nth(animal as u32);
        self.can_be_tamed(Character::nth(elf as u32), animal)
            && !self.tame.disturbed.iter().any(|&(other, until)| other == animal && frame < until)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn some_animals_never_listen() {
        assert_eq!(species_rank("CRAT", 0, false), Some(Rank::Common));
        assert_eq!(species_rank("CRAT", 128, false), Some(Rank::Tough));
        assert_eq!(species_rank("CRAT", 128, true), None);
        assert_eq!(species_rank("CRAT", 128 | 15, false), None);
        assert_eq!(species_rank("CTRANCH", 128, false), Some(Rank::Late));
        assert_eq!(species_rank("CTRANCH", 192, false), None);
        assert_eq!(species_rank("CWUFF", 64, false), Some(Rank::Tough));
        assert_eq!(species_rank("CLIZZER", 0, false), None);
        for kind in 0..8 {
            assert_eq!(species_rank("CDSMOB", kind * 32, false), if kind < 6 { Some(Rank::Tough) } else { None });
            assert_eq!(species_rank("CDSMOB", kind * 32, true), None);
        }
    }

    #[test]
    fn elf_initial_and_test_game_attributes_prioritize_dexterity() {
        let mut room = crate::world::test_room::TestRoom::new();
        let elf = room.spawn_player([0.0, 0.0], CLASS_ELF);
        let str0 = room.mem[elf.strength()];
        let dex0 = room.mem[elf.dexterity()];
        let int0 = room.mem[elf.intelligence()];
        let hp0 = room.mem[elf.hits_max()];
        assert!((8..=12).contains(&str0));
        assert!((18..=22).contains(&dex0));
        assert!((2..=6).contains(&int0));
        room.call("WTEST.LEARN", &[elf.ptr() as i32]);
        assert_eq!(room.mem[elf.intelligence()], int0);
        assert_eq!(room.mem[elf.strength()], str0 + 3);
        assert_eq!(room.mem[elf.dexterity()], dex0 + 28);
        assert_eq!(room.mem[elf.hits_max()], hp0 + 14);
    }

    #[test]
    fn better_elves_get_better_animals() {
        assert!(Rank::Common.listens_to(1, 0));
        assert!(!Rank::Tough.listens_to(5, 19) && !Rank::Tough.listens_to(4, 50) && Rank::Tough.listens_to(5, 20));
        assert!(!Rank::Late.listens_to(8, 34) && !Rank::Late.listens_to(7, 50) && Rank::Late.listens_to(8, 35));
    }

    #[test]
    fn they_grow_with_the_elf() {
        assert_eq!((grown_hits(8, 1, 12), grown_hits(8, 10, 50), grown_hits(95, 10, 50)), (10, 23, 100));
        assert_eq!((grown_stat(5, 20), grown_stat(5, 80), grown_stat(45, 50)), (10, 17, 50));
    }
}
