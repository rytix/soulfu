// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Experience, levels, and the virtues that become badges.

use crate::prelude::*;

pub const EXPERIENCE_GIVE: u8 = 0;
pub const EXPERIENCE_GET_NEEDED: u8 = 1;
pub const EXPERIENCE_VIRTUE_COMPASSION: u8 = 2;
pub const EXPERIENCE_VIRTUE_COURAGE: u8 = 6;
pub const EXPERIENCE_GET_LEVEL_BASE: u8 = 7;
pub const EXPERIENCE_RESET_PROGRESS: u8 = 8;
pub const EXPERIENCE_GET_SCORE_XP: u8 = 9;

pub const MAX_LEVEL: u8 = 10;

/// What each new level gives, to improve strength and the others.
const LEVEL_POINTS: u8 = 5;

/// What scripts get when there's nothing to tell
const NOTHING: u16 = 65535;

/// The experience that each level starts with.  Characters in saved games have these numbers.
const LEVEL_START: [u16; MAX_LEVEL as usize] = [0, 100, 250, 700, 1500, 2500, 4000, 5700, 7700, 10000];

fn level_start(level: u8) -> Option<u16> {
    LEVEL_START.get(level.checked_sub(1)? as usize).copied()
}

/// The experience that ends a level.  Heroes need some more than others, but the next level starts with the
/// same number for everybody.
fn level_goal(level: u8, is_hero: bool) -> Option<u16> {
    let (start, next) = (level_start(level)?, level_start(level + 1)?);
    let percent = match level {
        _ if !is_hero => 0,
        // Slow the opening hero levels, then return smoothly to the native curve.
        // LEVEL_START is also the save-file representation and must not change.
        1..=2 => 100,
        3 => 75,
        4 => 60,
        5 => 35,
        6 => 20,
        _ => 15,
    };
    Some(next + ((next - start) * percent + 50) / 100)
}

/// Read-only native hero progress for a remote HUD. At level cap, the
/// second value is zero and the first is the native accumulated score.
pub(crate) fn hero_display_xp(level:u8,xp:u16)->(u16,u16){
    match (level_start(level),level_goal(level,true)){
        (Some(start),Some(goal))=>(xp.saturating_sub(start),goal-start),
        _=>(earned(level,xp),0),
    }
}

/// What a character gets out of some experience, which is more for clever ones.
fn learned(amount: i16, intelligence: u8, is_hero: bool) -> i32 {
    let (amount, intelligence) = (amount as i32, intelligence.min(50) as i32);
    if is_hero {
        (amount * (35 + intelligence) + 25) / 50
    } else {
        amount * (10 + intelligence) / 25
    }
}

/// Everything that a hero has earned, with what the earlier levels needed above the start of the next one.
fn earned(level: u8, experience: u16) -> u16 {
    let last = level_goal(level, true).or(level_start(level));
    if level_start(level).is_none_or(|start| experience < start) || last.is_none_or(|last| experience > last) {
        // It didn't get this experience by playing
        return experience;
    }
    let extra = |level| level_goal(level, true).unwrap() - level_start(level + 1).unwrap();
    experience + (1..level).map(extra).sum::<u16>()
}

impl Game {
    /// The character that gets what was given to this one.  Riders get what their mounts earn, but not from a
    /// team effect, which gives them their own part.
    fn who_learns(&self, ch: Character, is_alone: bool) -> Character {
        let rider = self.mem.get(ch.rider());
        let has_rider = rider < MAX_CHARACTER && self.object.main_character_on[rider as usize] != 0;
        if has_rider && is_alone {
            Character::nth(rider as u32)
        } else {
            ch
        }
    }

    fn give_experience_to(&mut self, ch: Character, amount: i16, is_alone: bool) {
        let is_hero = self.is_local_player(ch.number() as i32);
        let level = self.mem[ch.level()];
        // Monsters are at level 0, and don't learn
        let Some(goal) = level_goal(level, is_hero).filter(|_| amount > 0) else { return };

        let least = if is_alone { 1 } else { 0 };
        let learned = learned(amount, self.mem[ch.intelligence()], is_hero).max(least);
        let experience = self.mem.get(ch.experience()) as i32 + learned;
        if experience < goal as i32 {
            self.mem.set(ch.experience(), experience as u16);
        } else {
            self.level_up(ch);
        }
    }

    fn level_up(&mut self, ch: Character) {
        let level = self.mem[ch.level()] + 1;
        self.mem[ch.level()] = level;
        self.mem.set(ch.experience(), level_start(level).unwrap());
        self.mem[ch.stat_points()] = self.mem[ch.stat_points()].saturating_add(LEVEL_POINTS).min(100);

        let backup_data = self.script.current_object_data;
        let backup_item = self.script.current_object_item;
        self.mem[ch.event()] = EVENT_LEVEL_UP;
        self.fast_run_script(
            self.object.main_character_script_start[ch.number() as usize],
            FAST_FUNCTION_EVENT,
            ch.ptr(),
        );
        self.script.current_object_item = backup_item;
        self.script.current_object_data = backup_data;
    }

    /// Virtues go from 0 to 100, and then IPRAY.SRC makes a badge of them, which stays.
    fn give_virtue(&mut self, ch: Character, virtue: u8, amount: i16) {
        let virtue = ch.virtue(virtue as u32);
        if self.mem[virtue] != 255 {
            self.mem[virtue] = (self.mem[virtue] as i16).saturating_add(amount).clamp(0, 100) as u8;
        }
    }
}

// ---- what the scripts ask for

impl Game {
    /// Gives experience or virtue to a character, or to all of its enemies (characters on different team).  Some
    /// kinds only ask for a number.
    pub fn give_experience(&mut self, target: i32, kind: u8, amount: i16, to_enemies: bool) -> i32 {
        let is_on = |game: &Self, i: u16| i < MAX_CHARACTER && game.object.main_character_on[i as usize] != 0;
        if !to_enemies {
            if !is_on(self, target as u16) {
                return NOTHING as i32;
            }
            return self.experience_function(Character::nth(target as u16 as u32), kind, amount, true) as i32;
        }
        if is_on(self, target as u16) {
            let team = self.mem[Character::nth(target as u32).team()];
            for i in 0..MAX_CHARACTER {
                let ch = Character::nth(i as u32);
                if is_on(self, i) && self.mem[ch.team()] != team {
                    self.experience_function(ch, kind, amount, false);
                }
            }
        }
        0
    }

    fn experience_function(&mut self, ch: Character, kind: u8, amount: i16, is_alone: bool) -> u16 {
        let level = self.mem[ch.level()];
        match kind {
            EXPERIENCE_GIVE => self.give_experience_to(self.who_learns(ch, is_alone), amount, is_alone),
            EXPERIENCE_GET_NEEDED => {
                return level_goal(level, self.is_local_player(ch.number() as i32)).unwrap_or(NOTHING)
            }
            EXPERIENCE_VIRTUE_COMPASSION..=EXPERIENCE_VIRTUE_COURAGE => {
                self.give_virtue(self.who_learns(ch, is_alone), kind - EXPERIENCE_VIRTUE_COMPASSION, amount);
            }
            EXPERIENCE_GET_LEVEL_BASE => return level_start(level).unwrap_or(NOTHING),
            EXPERIENCE_RESET_PROGRESS => {
                if let Some(start) = level_start(level) {
                    self.mem.set(ch.experience(), start);
                }
            }
            EXPERIENCE_GET_SCORE_XP => {
                let experience = self.mem.get(ch.experience());
                return if self.is_local_player(ch.number() as i32) { earned(level, experience) } else { experience };
            }
            _ => log!("ERROR:  There is no kind {kind} of experience"),
        }
        NOTHING
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::test_room::TestRoom;

    #[test]
    fn heroes_need_a_bit_more_for_each_level() {
        let goals = |is_hero| (1..=MAX_LEVEL).map_while(|level| level_goal(level, is_hero)).collect::<Vec<_>>();
        assert_eq!(goals(false), LEVEL_START[1..]);
        assert_eq!(goals(true), [200, 400, 1038, 1980, 2850, 4300, 5955, 8000, 10345]);
        assert_eq!(level_goal(0, true), None); assert_eq!(hero_display_xp(2,120),(20,300));assert_eq!(hero_display_xp(1,18),(18,200));assert_eq!(hero_display_xp(10,10000).1,0);
        assert_eq!(level_goal(255, true), None);
    }

    #[test]
    fn clever_ones_learn_more() {
        assert_eq!([0, 10, 50, 200].map(|int| learned(100, int, true)), [70, 90, 170, 170]);
        assert_eq!([0, 15, 50, 200].map(|int| learned(100, int, false)), [40, 100, 240, 240]);
        assert_eq!(learned(i16::MAX, 50, true), 55704, "it doesn't get around to small numbers");
    }

    #[test]
    fn scores_count_all_that_was_earned() {
        assert_eq!(earned(1, 109), 109);
        // Three levels, of 200, 300 and 788.
        assert_eq!(earned(4, 700), 200 + 300 + 788);
        assert_eq!(earned(MAX_LEVEL, 10000), 12618);
        for (level, experience) in [(0, 40), (4, 200), (4, 5000), (MAX_LEVEL, 200), (11, 200)] {
            assert_eq!(earned(level, experience), experience, "level {level}");
        }
    }

    fn give(room: &mut TestRoom, ch: Character, amount: i16) {
        room.give_experience(ch.number() as i32, EXPERIENCE_GIVE, amount, false);
    }

    fn level_and_experience(room: &TestRoom, ch: Character) -> (u8, u16) {
        (room.mem[ch.level()], room.mem.get(ch.experience()))
    }

    /// A player with 15 of intelligence, who learns all of what is given.
    fn player(room: &mut TestRoom, level: u8, experience: u16) -> Character {
        let player = room.spawn_player([0.0, 0.0], 0);
        room.mem[player.level()] = level;
        room.mem[player.intelligence()] = 15;
        room.mem.set(player.experience(), experience);
        player
    }

    #[test]
    fn campaign_early_curve_keeps_save_bases_and_late_level_costs() {
        let cumulative = (2..=MAX_LEVEL)
            .map(|level| earned(level, level_start(level).unwrap()))
            .collect::<Vec<_>>();
        assert_eq!(cumulative, [200, 500, 1288, 2568, 3918, 5718, 7673, 9973, 12618]);
        assert_eq!(LEVEL_START, [0, 100, 250, 700, 1500, 2500, 4000, 5700, 7700, 10000]);
        assert_eq!((7..MAX_LEVEL).map(|level| level_goal(level, true).unwrap() - LEVEL_START[level as usize - 1])
            .collect::<Vec<_>>(), [1955, 2300, 2645]);
    }

    #[test]
    fn campaign_existing_hero_keeps_level_progress_and_points() {
        let mut room = TestRoom::new();
        let hero = player(&mut room, 3, 744);
        room.mem[hero.stat_points()] = 7;
        give(&mut room, hero, 1);
        assert_eq!(level_and_experience(&room, hero), (3, 745));
        assert_eq!(room.mem[hero.stat_points()], 7);
        give(&mut room, hero, 293);
        assert_eq!(level_and_experience(&room, hero), (4, 700));
        assert_eq!(room.mem[hero.stat_points()], 12);
    }

    #[test]
    fn campaign_duo_shared_and_personal_xp_keep_native_distribution() {
        let mut room = TestRoom::new();
        let first = player(&mut room, 1, 0);
        let second = room.spawn("CPLAYER", [5.0, 0.0], TEAM_GOOD, 0);
        room.mem.set_u16(LOCAL_PLAYER_CHARACTER + 2, second.number());
        room.input.player_device_type[1] = PLAYER_DEVICE_JOYSTICK_1;
        room.mem[second.level()] = 1;
        room.mem[second.intelligence()] = 15;
        room.mem.set(second.experience(), 0);
        let enemy_a = room.spawn("CRAT", [10.0, 0.0], TEAM_MONSTER, 0);
        let enemy_b = room.spawn("CRAT", [12.0, 0.0], TEAM_MONSTER, 0);
        // An odd reward exercises the killer remainder through the actual script.
        room.mem.set(enemy_a.experience_given(), 11);
        room.mem.set(enemy_a.last_hit_by(), first.number());
        room.call_as(enemy_a.ptr(), "STANDARD.GIVEEXPERIENCE", &[]);
        assert_eq!(level_and_experience(&room, first), (1, 11));
        assert_eq!(level_and_experience(&room, second), (1, 5));
        room.mem.set(enemy_b.experience_given(), 11);
        room.mem.set(enemy_b.last_hit_by(), second.number());
        room.call_as(enemy_b.ptr(), "STANDARD.GIVEEXPERIENCE", &[]);
        assert_eq!(level_and_experience(&room, first), (1, 16));
        assert_eq!(level_and_experience(&room, second), (1, 16));
    }

    #[test]
    fn heroes_get_to_the_last_level_without_badges() {
        let mut room = TestRoom::new();
        let player = player(&mut room, 1, 0);
        room.mem[player.stat_points()] = 0;
        for level in 2..=MAX_LEVEL {
            give(&mut room, player, i16::MAX);
            let start = LEVEL_START[level as usize - 1];
            assert_eq!(level_and_experience(&room, player), (level, start), "one level at a time");
        }
        assert_eq!(room.mem[player.stat_points()], 9 * LEVEL_POINTS);
        give(&mut room, player, i16::MAX);
        assert_eq!(level_and_experience(&room, player), (MAX_LEVEL, 10000));
    }

    #[test]
    fn a_badge_of_diligence_does_not_make_heroes_learn_less() {
        let mut room = TestRoom::new();
        let player = player(&mut room, 5, 1500);
        room.mem[player.virtue(1)] = 255;
        give(&mut room, player, 40);
        assert_eq!(level_and_experience(&room, player), (5, 1540));
    }

    #[test]
    fn progress_is_lost_but_not_the_level() {
        let mut room = TestRoom::new();
        let player = player(&mut room, 5, 2600);
        let number = player.number() as i32;
        assert_eq!(room.give_experience(number, EXPERIENCE_GET_LEVEL_BASE, 0, false), 1500);
        room.give_experience(number, EXPERIENCE_RESET_PROGRESS, 0, false);
        assert_eq!(level_and_experience(&room, player), (5, 1500));
    }

    #[test]
    fn riders_learn_what_their_mounts_do() {
        let mut room = TestRoom::new();
        let player = player(&mut room, 5, 1500);
        let mount = room.spawn("CTANKE", [5.0, 0.0], TEAM_GOOD, 0);
        room.mem[mount.level()] = 5;
        room.mem.set(mount.experience(), 1600);
        room.mount(player, mount);
        give(&mut room, mount, 40);
        assert_eq!(level_and_experience(&room, player), (5, 1540));
        // But only the mount forgets its own
        room.give_experience(mount.number() as i32, EXPERIENCE_RESET_PROGRESS, 0, false);
        assert_eq!(level_and_experience(&room, player), (5, 1540));
        assert_eq!(level_and_experience(&room, mount), (5, 1500));
    }

    #[test]
    fn virtues_stop_at_their_limits_and_badges_stay() {
        let mut room = TestRoom::new();
        let player = player(&mut room, 1, 0);
        let mut give = |amount| {
            room.give_experience(player.number() as i32, EXPERIENCE_VIRTUE_COMPASSION, amount, false);
            room.mem[player.virtue(0)]
        };
        assert_eq!([30, i16::MAX, i16::MIN].map(&mut give), [30, 100, 0]);
        room.mem[player.virtue(0)] = 255;
        room.give_experience(player.number() as i32, EXPERIENCE_VIRTUE_COMPASSION, -50, false);
        assert_eq!(room.mem[player.virtue(0)], 255);
    }
}
