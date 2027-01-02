// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Druids turn into animals.
//!
//! This has how long that takes, what the animals do with their two attacks, and how two of them fly.  The
//! shape itself is in the character, so it's saved.  `ISHAPE.SRC` has the wheel, and `SHAPES.SRC` what the
//! animals look like, their buttons, and the things that they shoot.

use crate::prelude::*;

pub const CLASS_DRUID: u8 = 8;
const ITEM_SHAPE: u16 = 134;

const HUMAN: u8 = 0;
/// From the wheel until the animal is there.  Being hurt stops it.
const CHANGE_FRAMES: u32 = 10;
const REST_FRAMES: u32 = 35;
const REST_FRAMES_OF_HUMANS: u32 = 180;
// Script flags defined in DEFINE.TXT.
const NO_KNOCK_OUT: u8 = 2;
const NO_PETRIFY: u8 = 4;
const NO_POISON: u8 = 8;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Shape {
    Wolf,
    Spider,
    Bear,
    Bat,
    Draco,
}

impl Shape {
    fn from_number(number: u8) -> Option<Self> {
        [Self::Wolf, Self::Spider, Self::Bear, Self::Bat, Self::Draco].get(number.wrapping_sub(1) as usize).copied()
    }

    fn damage(self) -> u16 {
        match self {
            Self::Wolf => 2,
            Self::Spider | Self::Bat => 1,
            Self::Bear | Self::Draco => 3,
        }
    }

    /// How high above the floor it flies, if it can, and how fast.
    fn flight(self) -> Option<(f32, f32)> {
        match self {
            Self::Bat => Some((5.0, 0.42)),
            Self::Draco => Some((7.0, 0.34)),
            _ => None,
        }
    }

    /// How far away somebody can be for its shots to go up or down, and how much to the side.
    fn aim(self) -> Option<(f32, f32)> {
        match self {
            Self::Spider => Some((10.0, 0.70)),
            Self::Bat => Some((15.0, 0.90)),
            Self::Draco => Some((28.0, 0.90)),
            _ => None,
        }
    }

    /// How fast a jump goes to the front and up.
    fn jump(self) -> [f32; 2] {
        match self {
            Self::Wolf => [0.50, 0.74],
            Self::Spider => [0.28, 0.89],
            _ => [0.18, 0.55],
        }
    }

    /// How much higher or lower somebody can be.
    fn reach_up(self, is_flying: bool, target_height: f32) -> f32 {
        let height = (target_height * 0.25).min(1.7);
        match self {
            Self::Wolf | Self::Spider => 3.8,
            Self::Bear => 3.0,
            _ if is_flying => 5.2 + height,
            _ => 4.5 + height,
        }
    }

    fn attack(self, is_right: bool) -> Attack {
        let bite = |reach, cone| Hits::One(Reach { distance: reach, cone, behind: -0.10 });
        let attack = |hits, contact, rest| Attack { hits, contact, rest, late: 4, leap: [0.0; 2], bonus: 0 };
        let leap = |leap, bonus, attack| Attack { leap, bonus, ..attack };
        match (self, is_right) {
            (Self::Wolf, false) => leap([0.79, 0.41], 2, Attack { late: 12, ..attack(bite(4.8, 0.82), 15, 45) }),
            (Self::Wolf, true) => attack(bite(4.3, 0.08), 11, 33),
            (Self::Spider, false) => leap([0.63, 0.51], 1, Attack { late: 12, ..attack(bite(4.4, 0.65), 5, 25) }),
            (Self::Spider, true) => attack(Hits::Web, 8, 80),
            (Self::Bear, false) => {
                let swipe = Hits::Everybody(Reach { distance: 5.6, cone: 0.08, behind: -0.35 });
                leap([0.23, 0.0], 2, attack(swipe, 14, 34))
            }
            (Self::Bear, true) => attack(Hits::Around(4.2), 23, 85),
            (Self::Bat, false) => leap([0.53, 0.0], 2, attack(bite(3.6, 0.08), 4, 21)),
            (Self::Bat, true) => attack(Hits::Sonar, 8, 100),
            (Self::Draco, false) => {
                leap([0.0; 2], 2, attack(Hits::Everybody(Reach { distance: 4.6, cone: 0.05, behind: -0.25 }), 13, 40))
            }
            (Self::Draco, true) => leap([0.0; 2], 4, attack(Hits::Breath, 19, 115)),
        }
    }
}

/// Where an attack hits somebody.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Reach {
    distance: f32,
    /// How much to the side they can be: the cosine of the angle
    cone: f32,
    /// How far the middle of them can be behind the animal
    behind: f32,
}

impl Reach {
    /// `way` goes from the animal to the target, and `front` is where the animal looks.
    fn has(self, way: [f32; 2], front: [f32; 2], radius: f32) -> bool {
        let distance = way[X].hypot(way[Y]);
        let ahead = way[X] * front[X] + way[Y] * front[Y];
        distance <= self.distance + radius && ahead >= self.behind && ahead + radius >= self.cone * distance
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Hits {
    /// The nearest one
    One(Reach),
    Everybody(Reach),
    /// All of them in this distance, with something blunt
    Around(f32),
    /// A stationary web, a sonar pulse, or a charged breath.
    Web,
    Sonar,
    Breath,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Attack {
    hits: Hits,
    /// Frames until it hits, and until the next attack
    contact: u32,
    rest: u32,
    /// For how many more frames it can still hit somebody
    late: u32,
    /// Speed to the front and up at the beginning
    leap: [f32; 2],
    bonus: u16,
}

/// Damage that goes through an armor of more than 4.
fn pierced(strength: u8, defense: i8) -> u16 {
    (defense as i32 - 4).clamp(0, power(strength) as i32) as u16
}

/// What strength adds to the damage.
fn power(strength: u8) -> u16 {
    strength.min(50) as u16 / 10
}

#[derive(Clone, Copy)]
struct Strike {
    is_right: bool,
    started: u32,
}

#[derive(Clone, Copy, Debug)]
struct Web {
    place: [f32; 3],
    armed: u32,
    end: u32,
}

#[derive(Clone, Copy, Default)]
struct Control {
    owner: Option<u16>,
    slow_end: u32,
    reveal_end: u32,
    immune_end: u32,
}

#[derive(Clone, Copy, Default)]
struct VisualHit {
    kind: u8,
    place: [f32; 3],
}

#[derive(Clone, Copy, Default)]
struct Druid {
    // The accepted transition has only visual state after the actual commit.
    arrival: Option<(u8, u8, u32)>,
    /// To see whether somebody hurt it since the last frame
    hits: u8,
    is_defeated: bool,
    /// The next shape, and when it began to change
    change: Option<(u8, u32)>,
    changed: Option<u32>,
    rest_end: u32,
    strike: Option<Strike>,
    strike_rest_end: u32,
    /// When an attack hit, and with which hand
    contact: Option<(u32, bool)>,
    /// The height of the floor where it began to fly
    flight: Option<f32>,
    last_bite: Option<u32>,
    web: Option<Web>,
    // These records are only read by the visual script in the contact frame.
    visual_hits: [VisualHit; 4],
    visual_frame: Option<u32>,
    web_snag: Option<(u32, [f32; 3])>,
}

#[derive(Clone)]
pub struct ShapeState {
    druids: [Druid; MAX_CHARACTER as usize],
    control: [Control; MAX_CHARACTER as usize],
}

impl Default for ShapeState {
    fn default() -> Self {
        ShapeState {
            druids: [Druid::default(); MAX_CHARACTER as usize],
            control: [Control::default(); MAX_CHARACTER as usize],
        }
    }
}

impl ShapeState {
    pub(crate) fn delay_for_practice(&mut self, elapsed: u32) {
        for control in &mut self.control {
            for time in [&mut control.slow_end, &mut control.reveal_end, &mut control.immune_end] {
                if *time != 0 {
                    *time = time.saturating_add(elapsed);
                }
            }
        }
        for d in &mut self.druids {
            if let Some((_, _, tick)) = d.arrival.as_mut() {
                *tick = tick.saturating_add(elapsed);
            }
            if let Some(web) = d.web.as_mut() {
                web.armed = web.armed.saturating_add(elapsed);
                web.end = web.end.saturating_add(elapsed);
            }
            if let Some(when) = d.visual_frame.as_mut() {
                *when = when.saturating_add(elapsed);
            }
            if let Some((when, _)) = d.web_snag.as_mut() {
                *when = when.saturating_add(elapsed);
            }
            if let Some(bite) = d.last_bite.as_mut() {
                *bite = bite.saturating_add(elapsed);
            }
            for time in [&mut d.rest_end, &mut d.strike_rest_end] {
                if *time != 0 {
                    *time = time.saturating_add(elapsed);
                }
            }
            if let Some((_, start)) = d.change.as_mut() {
                *start = start.saturating_add(elapsed);
            }
            if let Some(time) = d.changed.as_mut() {
                *time = time.saturating_add(elapsed);
            }
            if let Some(strike) = d.strike.as_mut() {
                strike.started = strike.started.saturating_add(elapsed);
            }
            if let Some((time, _)) = d.contact.as_mut() {
                *time = time.saturating_add(elapsed);
            }
        }
    }

    /// The number belongs to another character now.
    pub fn forget(&mut self, character: u16) {
        self.druids[character as usize] = Druid::default();
        self.control[character as usize] = Control::default();
        for status in &mut self.control {
            if status.owner == Some(character) {
                *status = Control::default();
            }
        }
    }
}

impl Game {
    fn druid(&mut self, ch: Character) -> &mut Druid {
        &mut self.shape.druids[ch.number() as usize]
    }

    /// Monsters have numbers of classes too, and what a Druid was changed into by somebody keeps the class.
    fn is_druid(&self, ch: Character) -> bool {
        let name = self.mem.slice(MAIN_CHARACTER_SCRIPT_NAME + ch.number() as u32 * 8, 8);
        self.mem[ch.class()] == CLASS_DRUID && name.starts_with(b"CPLAYER")
    }

    fn shape_local_slot(&self, ch: Character) -> Option<usize> {
        (0..MAX_LOCAL_PLAYER as usize).find(|&slot| {
            self.input.player_device_type[slot] != 0
                && self.mem.u16(LOCAL_PLAYER_CHARACTER + slot as u32 * 2) == ch.number()
        })
    }

    fn shape_of(&self, ch: Character) -> Option<Shape> {
        Shape::from_number(self.mem[ch.chosen()])
    }

    /// R3's combat contact and wing cadence are authored in gameplay ticks.
    /// Keep DEX/Haste movement scaling, but do not skip their visible samples.
    pub(super) fn shape_authored_timing(&self, ch: Character, action: u8) -> bool {
        if !self.is_druid(ch) {
            return false;
        }
        match (self.shape_of(ch), action) {
            (Some(Shape::Wolf | Shape::Bear | Shape::Bat | Shape::Draco), action)
                if action == ACTION_BASH_LEFT || action == ACTION_BASH_RIGHT as u8 => true,
            (Some(Shape::Bat | Shape::Draco), ACTION_STAND | ACTION_WALK | ACTION_JUMP) => true,
            _ => false,
        }
    }

    fn is_flying_shape(&self, ch: Character) -> bool {
        self.shape.druids[ch.number() as usize].flight.is_some()
    }

    /// Goes on for a frame with everything that Druids do.
    pub fn shape_update(&mut self) {
        for i in 0..MAX_CHARACTER {
            let ch = Character::nth(i as u32);
            if self.object.main_character_on[i as usize] != 0 && self.is_druid(ch) {
                self.shape_update_druid(ch);
            }
        }
    }

    fn shape_update_druid(&mut self, ch: Character) {
        let hits = self.mem[ch.hits()];
        let is_hurt = hits < std::mem::replace(&mut self.druid(ch).hits, hits);
        if hits == 0 {
            self.shape_land(ch);
            self.shape.forget(ch.number());
            *self.druid(ch) = Druid { is_defeated: true, ..Default::default() };
            return;
        }

        let was_defeated = std::mem::take(&mut self.druid(ch).is_defeated);
        let has_item = (0..4).any(|hand| self.mem.item(ch.weapon(hand)) == ITEM_SHAPE);
        if self.mem[ch.chosen()] != HUMAN && (was_defeated || !has_item) {
            self.shape_set_shape(ch, HUMAN);
        }
        let local = self.shape_local_slot(ch);
        if local.is_none() {
            self.druid(ch).web = None;
            self.druid(ch).last_bite = None;
        }
        let interrupted = local.is_none_or(|slot| {
            self.menu.is_busy(slot)
                || self.input.input_active != 0
                || self.input.player_device_controls_active[slot] == 0
        });
        if interrupted {
            self.druid(ch).change = None;
        }
        let now = self.engine.main_game_frame;
        let arrival_over = self.druid(ch).arrival.is_some_and(|(_, _, commit)| now.saturating_sub(commit) > 8);
        if is_hurt || interrupted || arrival_over || !self.shape_arrival_is_free(ch) {
            self.druid(ch).arrival = None;
        }
        self.shape_change(ch, is_hurt);
        if is_hurt || interrupted {
            self.druid(ch).strike = None;
        }
        self.shape_strike(ch);
        self.shape_update_web(ch);
        self.shape_keep_flying(ch);
    }

    // ---- changing

    fn shape_change(&mut self, ch: Character, is_hurt: bool) {
        let frame = self.engine.main_game_frame;
        let Some((next, started)) = self.druid(ch).change else { return };
        if is_hurt || !self.shape_is_steady(ch) {
            self.druid(ch).change = None;
        } else if frame >= started + CHANGE_FRAMES {
            let origin = self.mem[ch.chosen()];
            self.shape_set_shape(ch, next);
            let rest = if next == HUMAN { REST_FRAMES_OF_HUMANS } else { REST_FRAMES };
            let druid = self.druid(ch);
            (druid.change, druid.changed, druid.rest_end) = (None, Some(frame), frame + rest);
            druid.arrival = Some((origin, next, frame));
        }
    }

    // Arrival never blocks an action. The renderer and next update discard it
    // as soon as the real owner is moving, busy, hurt, airborne or disconnected.
    fn shape_arrival_is_free(&self, ch: Character) -> bool {
        self.shape_local_slot(ch).is_some_and(|slot| {
            self.input.player_device_controls_active[slot] != 0
                && !self.menu.is_busy(slot)
                && self.input.input_active == 0
                && self.input.player_device_xy[slot].iter().all(|v| v.abs() < 0.18)
        }) && self.shape_is_steady(ch)
            && self.mem[ch.action()] == ACTION_STAND
    }

    pub(super) fn shape_transition_visual(&self, ch: Character) -> Option<super::druid_transition::Route> {
        if !self.is_druid(ch)
            || self.mem[ch.hits()] == 0
            || self.shape_local_slot(ch).is_none()
            || self.mem.get(ch.petrify_timer()) != 0
        {
            return None;
        }
        let druid = &self.shape.druids[ch.number() as usize];
        if self.mem[ch.hits()] < druid.hits {
            return None;
        }
        let frame = self.engine.main_game_frame;
        if let Some((to, started)) = druid.change {
            let slot = self.shape_local_slot(ch)?;
            if !self.shape_is_steady(ch)
                || self.menu.is_busy(slot)
                || self.input.input_active != 0
                || self.input.player_device_controls_active[slot] == 0
            {
                return None;
            }
            let age = frame.saturating_sub(started);
            if age < CHANGE_FRAMES {
                return super::druid_transition::Route::new(self.mem[ch.chosen()], to, age);
            }
            return None;
        }
        let (from, to, commit) = druid.arrival?;
        if self.mem[ch.chosen()] != to || !self.shape_arrival_is_free(ch) {
            return None;
        }
        super::druid_transition::Route::new(from, to, frame.saturating_sub(commit) + CHANGE_FRAMES)
    }

    /// Whether it can do something new.
    fn shape_is_steady(&self, ch: Character) -> bool {
        let is_on_ground = self.mem.get(ch.flags()) & (CHAR_ON_GROUND | CHAR_ON_PLATFORM) != 0;
        self.character_is_free(ch) && (is_on_ground || self.is_flying_shape(ch))
    }

    fn shape_set_shape(&mut self, ch: Character, shape: u8) {
        self.druid(ch).arrival = None;
        self.shape_land(ch);
        self.druid(ch).strike = None;
        self.druid(ch).web = None;
        self.druid(ch).last_bite = None;
        self.druid(ch).visual_frame = None;
        self.druid(ch).web_snag = None;
        self.mem[ch.chosen()] = shape;
        let flags = self.mem.get(ch.flags());
        let can_ride = if shape == HUMAN { CHAR_CAN_RIDE_MOUNT } else { 0 };
        self.mem.set(ch.flags(), flags & !CHAR_CAN_RIDE_MOUNT | can_ride);
        self.mem[ch.action()] = ACTION_STAND;
        self.mem[ch.default_action()] = ACTION_STAND;

        let script = self.object.main_character_script_start[ch.number() as usize];
        self.fast_run_script(script, FAST_FUNCTION_MODELSETUP, ch.ptr());
        self.fast_run_script(script, FAST_FUNCTION_DEFENSERATING, ch.ptr());
        // The frame from before has nothing to do with the new model
        let model = self.model_slot_get_ptr(ch.base_model().ptr());
        if model != NULL {
            self.mem.set(ch.frame(), self.mem.u16(model + 6 + ACTION_STAND as u32 * 2));
        }
    }

    // ---- attacks

    fn shape_begin_strike(&mut self, ch: Character, is_right: bool) {
        let frame = self.engine.main_game_frame;
        let Some(shape) = self.shape_of(ch) else { return };
        let druid = self.druid(ch);
        if druid.change.is_some() || frame < druid.strike_rest_end || !self.shape_is_steady(ch) {
            return;
        }
        let attack = shape.attack(is_right);
        let druid = self.druid(ch);
        druid.strike = Some(Strike { is_right, started: frame });
        druid.strike_rest_end = frame + attack.rest;
        self.mem[ch.action()] = if is_right { ACTION_BASH_RIGHT as u8 } else { ACTION_BASH_LEFT };
        self.mem[ch.default_action()] = ACTION_STAND;
        // The wolf compresses before launching; the original impulse arrives
        // five ticks before its new contact, preserving the old contact travel.
        if shape == Shape::Wolf && !is_right {
            return;
        }
        let [ahead, up] = attack.leap;
        if ahead > 0.0 {
            self.shape_push(ch, ahead);
        }
        if up > 0.0 {
            self.mem.set(ch.velocity_z(), up);
        }
    }

    fn shape_push(&mut self, ch: Character, speed: f32) {
        let front = self.mem.get(ch.front());
        self.mem.set(ch.velocity_x(), front[X] * speed);
        self.mem.set(ch.velocity_y(), front[Y] * speed);
    }

    /// Hits somebody if it's time for that.
    /// Native weapon averages (rounded down); regional aliases have their own
    /// authored damage values. Only the strongest usable equipped melee item
    /// matters, never both hands added together.
    fn shape_weapon_power(&self, ch: Character) -> u16 {
        (0..2).map(|hand| self.mem.item(ch.weapon(hand)))
            .filter_map(|id| {
                let item = self.item.types.get(id as i32)?;
                if item.script == NULL || item.strength > self.mem[ch.strength()]
                    || item.dexterity > self.mem[ch.dexterity()]
                    || item.intelligence > self.mem[ch.intelligence()] {
                    return None;
                }
                let family = self.item.types.family(id as i32);
                let base = match id {
                    1680 => 2, 1688 => 3, 1696 => 2, 1704 => 4,
                    1832 | 1848 => 3,
                    _ => match family & !7 {
                        136 | 184 | 192 => 1,
                        144 | 152 | 200 => 2,
                        160 | 168 => 3,
                        176 | 208 | 216 => 4,
                        224 => 6,
                        _ => return None,
                    },
                };
                let variant = if id < 256 { match id & 7 { 1 => 1, 2..=4 => 2, 7 => 3, _ => 0 } } else { 0 };
                Some((base + variant).min(5))
            }).max().unwrap_or(0)
    }

    // The starter dagger retains the prior damage curve; being unarmed is
    // weaker, and upgrades grant a bounded improvement instead of a new
    // unbounded multiplier on every form's area attack.
    fn shape_attack_power(&self, ch: Character) -> u16 {
        (power(self.mem[ch.strength()]) + self.shape_weapon_power(ch)).saturating_sub(1)
    }
    fn shape_strike(&mut self, ch: Character) {
        let frame = self.engine.main_game_frame;
        let (Some(shape), Some(strike)) = (self.shape_of(ch), self.druid(ch).strike) else { return };
        let attack = shape.attack(strike.is_right);
        let age = frame - strike.started;
        if !self.shape_still_strikes(ch, strike, attack, age) || age > attack.contact + attack.late {
            self.druid(ch).strike = None;
            return;
        }
        if shape == Shape::Wolf && !strike.is_right && age == attack.contact - 5 {
            self.shape_push(ch, attack.leap[0]);
            self.mem.set(ch.velocity_z(), attack.leap[1]);
        }
        if age < attack.contact {
            return;
        }

        if attack.hits == Hits::Web {
            self.shape_place_web(ch, frame);
            let druid = self.druid(ch);
            (druid.strike, druid.contact) = (None, Some((frame, true)));
            return;
        }
        let targets = self.shape_targets(ch, shape, attack.hits);
        if targets.is_empty() && matches!(attack.hits, Hits::One(_)) {
            // Maybe in the next frame
            return;
        }
        let druid = self.druid(ch);
        (druid.strike, druid.contact) = (None, Some((frame, strike.is_right)));
        druid.visual_hits = [VisualHit::default(); 4];
        druid.visual_frame = Some(frame);
        let mut visuals = 0;
        // Bash or edge
        let kind = match attack.hits {
            Hits::Around(_) | Hits::Sonar => 1,
            Hits::Breath => DAMAGE_FIRE as usize,
            _ if shape == Shape::Spider => DAMAGE_ACID,
            _ => 0,
        };
        let mut amount = shape.damage() + self.shape_attack_power(ch) + attack.bonus;
        if shape == Shape::Wolf && strike.is_right {
            let previous = self.druid(ch).last_bite.replace(frame);
            if previous.is_some_and(|start| frame.saturating_sub(start) <= 65) {
                amount += 1;
            }
        }
        for target in targets {
            let before = self.mem[target.hits()];
            let before_alpha = self.mem[target.alpha()];
            let mut place = self.mem.get(target.position());
            place[Z] += (self.mem[target.height()] as f32 * 0.65).clamp(0.6, 3.5);
            // Pounce opens a small wound once, not a sequence of staggering hits.
            let wound = u16::from(shape == Shape::Wolf && !strike.is_right && self.mem[target.team()] != TEAM_NEUTRAL && self.mem[target.team()] != self.mem[ch.team()]);
            self.shape_hit_with_wound(ch, target, kind, amount, wound);
            if shape == Shape::Spider
                && self.mem[target.hits()] < before
                && self.mem[target.hits()] > 0
                && self.mem[target.team()] != TEAM_NEUTRAL
                && self.mem[target.script_flags()] & NO_POISON == 0
                && self.mem.get(target.poison_timer()) == 0
            {
                self.mem.set(target.poison_timer(), 300);
                self.mem.set(target.last_hit_by(), ch.number());
            }
            if attack.hits == Hits::Sonar {
                self.shape_control(ch, target, true);
            }
            let kind = if attack.hits == Hits::Sonar {
                u8::from(before_alpha > 0 && before_alpha <= 100 && self.shape_visible_alpha(target) > 100) * 4
            } else if self.mem[target.hits()] < before {
                match shape {
                    Shape::Wolf => 1,
                    Shape::Spider => 2,
                    _ if attack.hits != Hits::Breath => 3,
                    _ => 0,
                }
            } else {
                0
            };
            if kind != 0 && visuals < 4 {
                self.druid(ch).visual_hits[visuals] = VisualHit { kind, place };
                visuals += 1;
            }
        }
    }

    /// Something else may have interrupted it.  An animal that leaps can get into its jump before it hits.
    fn shape_still_strikes(&self, ch: Character, strike: Strike, attack: Attack, age: u32) -> bool {
        let action = self.mem[ch.action()];
        let is_leaping = attack.leap[1] > 0.0
            && age <= attack.contact + attack.late
            && (ACTION_JUMP_BEGIN..=ACTION_JUMP_END).contains(&action);
        let own_action = if strike.is_right { ACTION_BASH_RIGHT as u8 } else { ACTION_BASH_LEFT };
        self.mem.get(ch.petrify_timer()) == 0 && (action == own_action || is_leaping)
    }

    fn shape_targets(&self, ch: Character, shape: Shape, hits: Hits) -> Vec<Character> {
        let distance = |target: Character| {
            let [x, y, _] = self.shape_way(ch, target);
            x.hypot(y)
        };
        let is_hit = |target: &Character| match hits {
            Hits::One(reach) | Hits::Everybody(reach) => self.shape_reaches(ch, *target, shape, reach),
            Hits::Around(radius) => distance(*target) <= radius && self.shape_way(ch, *target)[Z].abs() <= 3.2,
            Hits::Web => false,
            Hits::Sonar => distance(*target) <= 9.5 && self.shape_way(ch, *target)[Z].abs() <= 7.5,
            Hits::Breath => {
                let [x, y, z] = self.shape_way(ch, *target);
                let front = self.mem.get(ch.front());
                let reach = Reach { distance: 12.0, cone: 0.77, behind: 0.35 };
                z.abs() <= 8.0 && reach.has([x, y], [front[X], front[Y]], 0.4)
            }
        };
        let mut targets: Vec<Character> = (0..MAX_CHARACTER)
            .map(|i| Character::nth(i as u32))
            .filter(|target| self.shape_is_prey(ch, *target))
            .filter(is_hit)
            .filter(|target| self.shape_has_clear_way(ch, *target))
            .collect();
        // A friendly body can react to the same visible strike, without
        // consuming the single-enemy hit or becoming an aim target.
        let mut allies: Vec<Character> = (0..MAX_CHARACTER)
            .map(|i| Character::nth(i as u32))
            .filter(|target| self.shape_is_ally(ch, *target))
            .filter(is_hit)
            .filter(|target| self.shape_has_clear_way(ch, *target))
            .collect();
        if matches!(hits, Hits::One(_)) {
            targets.sort_by(|a, b| distance(*a).total_cmp(&distance(*b)));
            targets.truncate(1);
            allies.sort_by(|a, b| distance(*a).total_cmp(&distance(*b)));
            allies.truncate(1);
        }
        targets.extend(allies);
        targets
    }

    /// Compatibility with the legacy shape projectile script.
    fn shape_aim(&self, ch: Character) -> Option<Character> {
        let (range, cone) = self.shape_of(ch)?.aim()?;
        let front = self.mem.get(ch.front());
        let distance = |target: Character| {
            let [x, y, _] = self.shape_way(ch, target);
            (x.hypot(y), x * front[X] + y * front[Y])
        };
        (0..MAX_CHARACTER)
            .map(|i| Character::nth(i as u32))
            .filter(|target| self.shape_is_prey(ch, *target) && self.mem[target.team()] != TEAM_NEUTRAL)
            .filter(|target| {
                let (far, ahead) = distance(*target);
                (0.8..range).contains(&far) && ahead >= cone * far
            })
            .min_by(|a, b| distance(*a).0.total_cmp(&distance(*b).0))
    }

    fn shape_way(&self, ch: Character, target: Character) -> [f32; 3] {
        let [from, to] = [ch, target].map(|ch| self.mem.get(ch.position()));
        [X, Y, Z].map(|i| to[i] - from[i])
    }

    fn shape_reaches(&self, ch: Character, target: Character, shape: Shape, reach: Reach) -> bool {
        let [x, y, z] = self.shape_way(ch, target);
        let front = self.mem.get(ch.front());
        let up = shape.reach_up(self.is_flying_shape(ch), self.mem[target.height()] as f32);
        let radius = self.mem.get(target.box_size()).clamp(0.30, 1.35);
        z.abs() <= up && reach.has([x, y], [front[X], front[Y]], radius)
    }

    fn shape_has_clear_way(&self, ch: Character, target: Character) -> bool {
        self.shape_clear_between(self.mem.get(ch.position()), self.mem.get(target.position()))
    }

    fn shape_clear_between(&self, [x, y, z]: [f32; 3], [tx, ty, tz]: [f32; 3]) -> bool {
        let [way_x, way_y, way_z] = [tx - x, ty - y, tz - z];
        (1..16).all(|step| {
            let part = step as f32 / 16.0;
            let floor = self.room_heightmap_height_slow(self.common.roombuffer, x + way_x * part, y + way_y * part);
            floor <= z + way_z * part + 0.8
        })
    }

    fn shape_is_hittable(&self, ch: Character, target: Character) -> bool {
        self.object.main_character_on[target.number() as usize] != 0
            && target != ch
            && self.mem[target.hits()] > 0
            && self.mem.get(target.flags()) & CHAR_NO_COLLISION == 0
            && self.mem.get(target.mount()) >= MAX_CHARACTER
            && self.mem.get(target.no_collision_timer()) == 0
            && self.mem.get(target.invincible_timer()) == 0
    }

    /// Allies may react to the native damage event without losing HP.
    fn shape_is_ally(&self, ch: Character, target: Character) -> bool {
        self.shape_is_hittable(ch, target)
            && self.mem[target.team()] != TEAM_NEUTRAL
            && self.mem[target.team()] == self.mem[ch.team()]
    }

    /// Enemies, and things that break. Decorative guardians are not CSTATUE.
    fn shape_is_prey(&self, ch: Character, target: Character) -> bool {
        if !self.shape_is_hittable(ch, target) {
            return false;
        }
        let team = self.mem[target.team()];
        if team == TEAM_NEUTRAL {
            let name = self.character_family(target.number());
            return [&b"CCRATE"[..], b"CBARREL", b"CCHEST", b"CSTATUE"].iter().any(|start| name.starts_with(start));
        }
        team != self.mem[ch.team()]
    }

    fn shape_hit(&mut self, ch: Character, target: Character, kind: usize, amount: u16) {
        self.shape_hit_with_wound(ch, target, kind, amount, 0);
    }

    fn shape_hit_with_wound(&mut self, ch: Character, target: Character, kind: usize, amount: u16, wound: u16) {
        let [x, y, _] = self.shape_way(ch, target);
        let pierced = pierced(self.mem[ch.strength()], self.mem[target.defense(kind as u32)] as i8);
        self.damage.global_attacker = ch.number();
        self.damage.global_attack_spin = (atan2(y, x) * (65535.0 / (2.0 * PI))) as i32 as u16;
        let team = self.mem[ch.team()];
        self.damage_character(target.number(), kind as u8, amount + pierced, wound, team);
    }

    // A web is floor-bound and can be triggered only once. An unsuccessful
    // placement never gives the player a free attack or lets it through a wall.
    fn shape_place_web(&mut self, ch: Character, frame: u32) {
        let [x, y, z] = self.mem.get(ch.position());
        let front = self.mem.get(ch.front());
        // The web can be placed twice as far away. A nearby visible target in
        // the forward lane keeps the close-range placement useful as before.
        const WEB_REACH: f32 = 8.0;
        let reach = self.shape_aim(ch).and_then(|target| {
            let [dx, dy, dz] = self.shape_way(ch, target);
            let ahead = dx * front[X] + dy * front[Y];
            let sideways = (dx * front[Y] - dy * front[X]).abs();
            ((1.0..=WEB_REACH).contains(&ahead) && sideways <= 1.5 && dz.abs() <= 1.5
                && self.shape_has_clear_way(ch, target)).then_some(ahead)
        }).unwrap_or(WEB_REACH);
        let mut place = [x, y, z];
        for step in 1..=(reach * 2.0).ceil() as u32 {
            let distance = (step as f32 * 0.5).min(reach);
            let [nx, ny] = [x + front[X] * distance, y + front[Y] * distance];
            let Some(floor) = self.shape_floor(nx, ny) else { break };
            if (floor - z).abs() > 0.9 {
                break;
            }
            place = [nx, ny, floor];
        }
        if (place[X] - x).hypot(place[Y] - y) >= 1.0 {
            self.druid(ch).web = Some(Web { place, armed: frame + 4, end: frame + 105 });
        }
    }

    fn shape_update_web(&mut self, ch: Character) {
        let Some(web) = self.druid(ch).web else { return };
        let frame = self.engine.main_game_frame;
        if frame >= web.end || self.shape_of(ch) != Some(Shape::Spider) {
            self.druid(ch).web = None;
            return;
        }
        if frame < web.armed {
            return;
        }
        let targets: Vec<_> = (0..MAX_CHARACTER)
            .map(|n| Character::nth(n as u32))
            .filter(|target| self.shape_is_prey(ch, *target) && self.mem[target.team()] != TEAM_NEUTRAL)
            .filter(|target| {
                let [x, y, z] = self.mem.get(target.position());
                (x - web.place[X]).hypot(y - web.place[Y]) <= 2.0 && (z - web.place[Z]).abs() <= 1.5
            })
            .filter(|target| self.shape_clear_between(web.place, self.mem.get(target.position())))
            .collect();
        if targets.is_empty() {
            return;
        }
        self.druid(ch).web = None;
        self.druid(ch).web_snag = Some((frame, web.place));
        for target in targets {
            self.shape_hit(ch, target, 1, 1 + self.shape_attack_power(ch));
            self.shape_control(ch, target, false);
        }
    }

    fn shape_control(&mut self, ch: Character, target: Character, sonar: bool) {
        if self.mem[target.team()] != TEAM_MONSTER || self.mem[target.hits()] == 0 {
            return;
        }
        let frame = self.engine.main_game_frame;
        // Bosses and scripted encounters keep their targeting and movement.
        // Only ordinary creatures without native knockout/petrify protection are slowed.
        let flags = self.mem[target.script_flags()];
        let ordinary = flags & (NO_KNOCK_OUT | NO_PETRIFY) == 0 && self.mem[target.hits_max()] < 80;
        let alpha = self.mem[target.alpha()];
        let control = &mut self.shape.control[target.number() as usize];
        if frame < control.immune_end {
            return;
        }
        *control = Control {
            owner: Some(ch.number()),
            slow_end: if ordinary { frame + if sonar { 24 } else { 42 } } else { 0 },
            reveal_end: if sonar && alpha > 0 && alpha <= 100 { frame + 110 } else { 0 },
            immune_end: frame + 150,
        };
    }

    pub(super) fn shape_slow(&self, ch: Character) -> f32 {
        let status = self.shape.control[ch.number() as usize];
        if self.mem[ch.team()] == TEAM_MONSTER
            && self.engine.main_game_frame < status.slow_end
            && self.shape_control_owner_live(status)
        {
            0.60
        } else {
            1.0
        }
    }

    pub(crate) fn shape_visible_alpha(&self, ch: Character) -> u8 {
        let alpha = self.mem[ch.alpha()];
        if self.hubbin_hidden(ch) {return alpha.min(48);}
        let status = self.shape.control[ch.number() as usize];
        if alpha > 0
            && self.mem[ch.team()] == TEAM_MONSTER
            && self.engine.main_game_frame < status.reveal_end
            && self.shape_control_owner_live(status)
        {
            alpha.max(185)
        } else {
            alpha
        }
    }

    fn shape_control_owner_live(&self, status: Control) -> bool {
        status.owner.is_some_and(|number| {
            let owner = Character::nth(number as u32);
            self.object.main_character_on[number as usize] != 0
                && self.is_druid(owner)
                && self.mem[owner.hits()] > 0
                && self.shape_local_slot(owner).is_some()
        })
    }

    // The current animated Druid model provides the mouth position, not a fixed
    // offset divorced from the flight or charge pose. This is visual only.
    fn shape_draco_mouth(&self, ch: Character) -> [f32; 3] {
        let origin = self.mem.get(ch.position());
        let axes = [self.mem.get(ch.side()), self.mem.get(ch.front()), self.mem.get(ch.up())];
        let file = self.model_slot_get_ptr(ch.base_model().ptr());
        if file == NULL {
            return origin;
        }
        let frame = self.rdy_frame(file, self.mem.get(ch.frame()), 0);
        if frame.num_joint <= 15 {
            return origin;
        }
        let local: [f32; 3] = self.mem.floats(frame.frame_data + 11 + frame.num_bone as u32 * 24 + 15 * 12);
        let mut place = [0.0; 3];
        for axis in 0..3 {
            place[axis] = origin[axis] + axes[0][axis] * local[0] + axes[1][axis] * local[1] + axes[2][axis] * local[2];
        }
        place[Z] += CHARACTER_Z_FLOAT;
        place
    }

    // ---- jumping and flying

    fn shape_jump(&mut self, ch: Character) {
        let Some(shape) = self.shape_of(ch) else { return };
        if self.druid(ch).change.is_some() || !self.shape_is_steady(ch) {
            return;
        }
        if self.is_flying_shape(ch) {
            self.shape_land(ch);
        } else if let Some((height, _)) = shape.flight() {
            self.shape_take_off(ch, height);
        } else {
            let [ahead, up] = shape.jump();
            let [way_x, way_y] = self.character_way_to_goto(ch);
            let is_walking = way_x.hypot(way_y) > 1.0;
            self.shape_push(ch, if is_walking { ahead } else { 0.0 });
            self.mem.set(ch.velocity_z(), up);
            self.mem[ch.action()] = ACTION_JUMP_BEGIN;
            self.mem[ch.default_action()] = ACTION_JUMP;
            let flags = self.mem.get(ch.flags());
            self.mem.set(ch.flags(), (flags | CHAR_FALL_ON) & !CHAR_ON_PLATFORM);
        }
    }

    /// The height of the floor below, or nothing over a pit.
    fn shape_floor(&self, x: f32, y: f32) -> Option<f32> {
        let floor = self.room_heightmap_height_slow(self.common.roombuffer, x, y);
        (floor >= ROOM_PIT_HURT_LEVEL + 2.0).then_some(floor)
    }

    fn shape_take_off(&mut self, ch: Character, height: f32) {
        let place = self.mem.get(ch.position());
        let Some(floor) = self.shape_floor(place[X], place[Y]) else { return };
        if floor > ROOM_CEILING_BUMP_Z - 2.0 {
            return;
        }
        self.druid(ch).flight = Some(floor);
        self.mem.set(ch.hover_z(), (floor + height).min(ROOM_CEILING_BUMP_Z - 1.25));
        self.mem.set(ch.velocity_z(), 0.24);
        let down = CHAR_GRAVITY_ON | CHAR_FALL_ON | CHAR_ON_GROUND | CHAR_ON_PLATFORM;
        let flags = self.mem.get(ch.flags());
        self.mem.set(ch.flags(), flags & !down | CHAR_HOVER_ON);
    }

    fn shape_land(&mut self, ch: Character) {
        if self.druid(ch).flight.take().is_some() {
            self.shape_fall(ch);
        }
    }

    fn shape_fall(&mut self, ch: Character) {
        let up = CHAR_HOVER_ON | CHAR_ON_GROUND | CHAR_ON_PLATFORM;
        let flags = self.mem.get(ch.flags());
        self.mem.set(ch.flags(), flags & !up | CHAR_GRAVITY_ON | CHAR_FALL_ON);
        self.mem.set(ch.velocity_z(), 0.0);
    }

    /// In another room everybody walks again.
    pub fn shape_land_all(&mut self) {
        (0..MAX_CHARACTER).for_each(|i| self.shape_land(Character::nth(i as u32)));
        for druid in &mut self.shape.druids {
            druid.strike = None;
            druid.web = None;
            druid.last_bite = None;
            druid.visual_frame = None;
            druid.web_snag = None;
            druid.change = None;
            druid.arrival = None;
        }
        self.shape.control.fill(Control::default());
    }

    /// It stays at the same height above the floor, but doesn't get over walls or pits with that.
    fn shape_keep_flying(&mut self, ch: Character) {
        let Some(start) = self.druid(ch).flight else {
            // A game that was saved in the air has the flags, but not where that began
            let is_in_air = self.mem.get(ch.flags()) & CHAR_HOVER_ON != 0;
            if is_in_air && self.shape_of(ch).and_then(Shape::flight).is_some() {
                self.shape_fall(ch);
            }
            return;
        };
        let Some((height, _)) = self.shape_of(ch).and_then(Shape::flight) else { return self.shape_land(ch) };
        let is_good = |floor: &f32| (start - 3.0..=start + 2.0).contains(floor);
        let place = self.mem.get(ch.position());
        let velocity = self.mem.get(ch.velocity());
        let Some(floor) = self.shape_floor(place[X], place[Y]).filter(is_good) else { return self.shape_land(ch) };
        if self.mem.get(ch.petrify_timer()) > 0 || self.mem.get(ch.mount()) < MAX_CHARACTER {
            return self.shape_land(ch);
        }
        let diving =
            self.shape_of(ch) == Some(Shape::Bat) && self.druid(ch).strike.is_some_and(|strike| !strike.is_right);
        let height = if diving { height.min(1.7) } else { height };
        self.mem.set(ch.hover_z(), (floor.min(start) + height).min(ROOM_CEILING_BUMP_Z - 1.25));
        let next = self.shape_floor(place[X] + velocity[X] * 2.0, place[Y] + velocity[Y] * 2.0);
        if next.filter(is_good).is_none() {
            self.mem.set(ch.velocity_x(), 0.0);
            self.mem.set(ch.velocity_y(), 0.0);
        }
    }

    /// The velocity of an animal that flies, for the next frame.
    pub fn shape_flight_velocity(&self, ch: Character) -> Option<[f32; 2]> {
        if !self.is_flying_shape(ch) {
            return None;
        }
        let (_, speed) = self.shape_of(ch).and_then(Shape::flight)?;
        let speed = speed * (1.0 + 0.006 * (self.mem[ch.dexterity()].clamp(10, 50) - 10) as f32);
        let way = self.character_way_to_goto(ch);
        let distance = way[X].hypot(way[Y]);
        let velocity = [ch.velocity_x(), ch.velocity_y()].map(|field| self.mem.get(field));
        let can_steer = matches!(self.mem[ch.action()], ACTION_STAND | ACTION_WALK);
        if !can_steer || distance < 0.2 {
            return Some(velocity.map(|i| i * 0.72));
        }
        let push = 0.30 * speed * (distance / 3.0).min(1.0) / distance;
        Some([X, Y].map(|i| velocity[i] * 0.70 + way[i] * push))
    }

    // ---- the player

    /// Returns whether this local player is changing now, and can't do anything else.
    pub fn shape_player(&mut self, player: usize, ch: Character) -> bool {
        if self.druid(ch).change.is_none() {
            return false;
        }
        self.input.player_device_button_pressed[player] = Default::default();
        true
    }
}

// ---- what the scripts ask for

const SHAPE_NEXT: i32 = 0;
const SHAPE_STRIKE: i32 = 1;
const SHAPE_JUMP: i32 = 2;
const SHAPE_CHANGED: i32 = 3;
const SHAPE_REST: i32 = 4;
const SHAPE_AIM: i32 = 5;
const SHAPE_WEB_X: i32 = 6;
const SHAPE_WEB_Z: i32 = 8;
const SHAPE_WEB_PULSE: i32 = 9;
const SHAPE_BREATH_CHARGE: i32 = 10;
const SHAPE_MOUTH_X: i32 = 11;
const SHAPE_MOUTH_Z: i32 = 13;
const SHAPE_WEB_ACTIVE: i32 = 14;
const SHAPE_BREATH_ACTIVE: i32 = 15;
const SHAPE_WEB_SNAG: i32 = 16;
const SHAPE_SNAG_X: i32 = 17;
const SHAPE_SNAG_Z: i32 = 19;
const SHAPE_WEB_PLANTED: i32 = 20;
const SHAPE_VFX_HIT: i32 = 32;
const SHAPE_VFX_END: i32 = SHAPE_VFX_HIT + 16;
/// Plus the number of another character
const SHAPE_PREY: i32 = 256;
const SHAPE_PREY_END: i32 = SHAPE_PREY + MAX_CHARACTER as i32;

impl Game {
    /// `SHAPE_NEXT` begins to change, `SHAPE_STRIKE` attacks with a hand, and `SHAPE_JUMP` jumps or flies.
    /// `SHAPE_PREY` hurts another character, with a kind of damage and an amount.
    pub fn shape_set(&mut self, character: i32, what: i32, value: i32) {
        if !(0..MAX_CHARACTER as i32).contains(&character) {
            return;
        }
        let ch = Character::nth(character as u32);
        match what {
            SHAPE_NEXT => {
                let frame = self.engine.main_game_frame;
                let is_new = value as u8 != self.mem[ch.chosen()] && self.druid(ch).change.is_none();
                if is_new && self.shape_is_steady(ch) {
                    self.druid(ch).arrival = None;
                    self.druid(ch).change = Some((value as u8, frame));
                }
            }
            SHAPE_STRIKE => self.shape_begin_strike(ch, value != 0),
            SHAPE_JUMP => self.shape_jump(ch),
            SHAPE_PREY..SHAPE_PREY_END => {
                let (kind, amount) = ((value >> 8) as usize, value as u16 & 255);
                let target = Character::nth((what - SHAPE_PREY) as u32);
                if kind < MAX_DAMAGE_TYPE as usize && self.is_druid(ch) && self.shape_is_prey(ch, target) {
                    self.shape_hit(ch, target, kind, amount);
                }
            }
            _ => log!("ERROR:  A script wanted to change {what} of a shape"),
        }
    }

    /// Whether it's changing, with which hand it hit in this frame (1 or 2, or 0), whether it flies, whether it
    /// changed in this frame, the frames until it can change again, whom a shot goes to, and whether it can
    /// hurt somebody.
    pub fn shape_get(&self, character: i32, what: i32) -> i32 {
        let frame = self.engine.main_game_frame;
        let Some(druid) = self.shape.druids.get(character as usize) else { return 0 };
        match what {
            SHAPE_NEXT => druid.change.is_some() as i32,
            SHAPE_STRIKE => match druid.contact {
                Some((when, is_right)) if when == frame => 1 + is_right as i32,
                _ => 0,
            },
            SHAPE_JUMP => druid.flight.is_some() as i32,
            SHAPE_CHANGED => (druid.changed == Some(frame)) as i32,
            SHAPE_REST => druid.rest_end.saturating_sub(frame) as i32,
            SHAPE_AIM => {
                let target = self.shape_aim(Character::nth(character as u32));
                target.map_or(u16::MAX, |target| target.number()) as i32
            }
            SHAPE_WEB_X..=SHAPE_WEB_Z => {
                druid.web.map_or(0, |web| (web.place[(what - SHAPE_WEB_X) as usize] * 1000.0) as i32)
            }
            SHAPE_WEB_PULSE => druid.web.is_some_and(|web| frame < web.end && (web.end - frame) % 12 == 9) as i32,
            SHAPE_BREATH_CHARGE => {
                (self.shape_of(Character::nth(character as u32)) == Some(Shape::Draco)
                    && druid.strike.is_some_and(|strike| {
                        strike.is_right
                            && frame.saturating_sub(strike.started) < 19
                            && frame.saturating_sub(strike.started) % 5 == 0
                    })) as i32
            }
            SHAPE_MOUTH_X..=SHAPE_MOUTH_Z => {
                let ch = Character::nth(character as u32);
                if self.shape_of(ch) == Some(Shape::Draco) {
                    (self.shape_draco_mouth(ch)[(what - SHAPE_MOUTH_X) as usize] * 1000.0) as i32
                } else {
                    0
                }
            }
            SHAPE_WEB_ACTIVE => druid.web.is_some_and(|web| frame < web.end) as i32,
            SHAPE_WEB_PLANTED => druid.web.is_some_and(|web| web.end == frame + 105) as i32,
            SHAPE_BREATH_ACTIVE => {
                (self.shape_of(Character::nth(character as u32)) == Some(Shape::Draco)
                    && druid.strike.is_some_and(|strike| strike.is_right && frame.saturating_sub(strike.started) < 19))
                    as i32
            }
            SHAPE_WEB_SNAG => druid.web_snag.is_some_and(|(when, _)| when == frame) as i32,
            SHAPE_SNAG_X..=SHAPE_SNAG_Z => druid
                .web_snag
                .filter(|(when, _)| *when == frame)
                .map_or(0, |(_, place)| (place[(what - SHAPE_SNAG_X) as usize] * 1000.0) as i32),
            SHAPE_VFX_HIT..SHAPE_VFX_END => {
                if druid.visual_frame != Some(frame) {
                    0
                } else {
                    let offset = (what - SHAPE_VFX_HIT) as usize;
                    let visual = druid.visual_hits[offset / 4];
                    match offset % 4 {
                        0 => i32::from(visual.kind),
                        axis => (visual.place[axis - 1] * 1000.0) as i32,
                    }
                }
            }
            SHAPE_PREY..SHAPE_PREY_END => {
                let target = Character::nth((what - SHAPE_PREY) as u32);
                self.shape_is_prey(Character::nth(character as u32), target) as i32
            }
            _ => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn armor_is_only_pierced_above_four() {
        assert_eq!([(50, 4), (50, 6), (50, 20), (15, 20), (50, -3)].map(|(s, d)| pierced(s, d)), [0, 2, 5, 1, 0]);
        assert_eq!([0, 9, 10, 50, 90].map(power), [0, 0, 1, 5, 5]);
    }

    #[test]
    fn attacks_only_reach_what_is_ahead() {
        let reach = Reach { distance: 4.0, cone: 0.8, behind: -0.1 };
        let front = [0.0, 1.0];
        assert!(reach.has([0.0, 4.5], front, 0.5) && !reach.has([0.0, 4.6], front, 0.5));
        assert!(!reach.has([0.0, -1.0], front, 0.5), "that's behind");
        assert!(reach.has([1.0, 2.0], front, 0.3) && !reach.has([3.0, 1.0], front, 0.3), "too far to the side");
    }

    #[test]
    fn numbers_of_shapes() {
        assert_eq!([0, 1, 5, 6].map(Shape::from_number), [None, Some(Shape::Wolf), Some(Shape::Draco), None]);
    }

    #[test]
    fn wolf_attacks_have_deliberate_recovery() {
        assert_eq!((Shape::Wolf.attack(false).contact, Shape::Wolf.attack(false).rest), (15, 45));
        assert_eq!((Shape::Wolf.attack(true).contact, Shape::Wolf.attack(true).rest), (11, 33));
    }

    #[test]
    fn every_attack_ends_before_the_next_one() {
        for number in 1..=5 {
            for is_right in [false, true] {
                let attack = Shape::from_number(number).unwrap().attack(is_right);
                assert!(attack.contact + attack.late < attack.rest, "{number} {attack:?}");
            }
        }
    }
}
