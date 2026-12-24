// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! What the things in the dungeon are made of.
//!
//! The scripts use the same data, by the names in `datadir/DEFINE.TXT`.  Those are the names in
//! quotes, and a test makes sure that both agree.

use crate::base::field::{record, Field};
use crate::prelude::*;

/// One of the characters: a player, a monster, a door...  It only tells where the data is, so it can
/// be copied freely.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Character(Ptr);

impl Character {
    /// The character with this number, from 0 to `MAX_CHARACTER` - 1.
    #[inline(always)]
    pub fn nth(number: u32) -> Self {
        Character(MAIN_CHARACTER_DATA + number * CHARACTER_SIZE as u32)
    }

    /// The character that has its data here, if it's one.
    pub fn from_ptr(at: Ptr) -> Option<Self> {
        (Self::nth(0).0..=Self::nth(MAX_CHARACTER as u32 - 1).0).contains(&at).then_some(Character(at))
    }

    /// Where the data is, for the scripts and the code that works with addresses.
    #[inline(always)]
    pub fn ptr(self) -> Ptr {
        self.0
    }

    pub fn number(self) -> u16 {
        ((self.0 - Self::nth(0).0) / CHARACTER_SIZE as u32) as u16
    }
}

record! {
    Character {
        /// x, y and z
        position: [f32; 3] = 0;
        x: f32 = 0, "x";
        y: f32 = 4, "y";
        z: f32 = 8, "z";
        /// Where it wants to go
        goto: [f32; 2] = 12;
        goto_x: f32 = 12, "gotox";
        goto_y: f32 = 16, "gotoy";
        /// How high it flies, with `CHAR_HOVER_ON`
        hover_z: f32 = 20, "hoverz";
        velocity_x: f32 = 24, "vx";
        velocity_y: f32 = 28, "vy";
        velocity_z: f32 = 32, "vz";
        /// Time until each button isn't pressed anymore
        button_timer[4]: u8 = 36, "b0timer", "b1timer", "b2timer", "b3timer";
        poison_timer: u16 = 40, "pstimer";
        petrify_timer: u16 = 42, "pttimer";
        /// Height of the floor below it
        floor_z: f32 = 44, "floorz";
        /// 255 is normal
        flatness: u8 = 48, "flatten";
        /// How long it has been in deep water or lava, until that hurts.  The scripts don't have it.
        drown_timer: u8 = 49;
        /// The way to somewhere else in the room
        last_waypoint: u8 = 50, "lastway";
        next_waypoint: u8 = 51, "nextway";
        refresh_timer: u16 = 52, "timer";
        event_timer: u16 = 54, "evtimer";
        /// Which way it looks
        spin: u16 = 56, "spin";
        spin_velocity: u16 = 58, "vspin";
        /// `CHAR_FALL_ON` and the others
        flags: u16 = 60, "flags";
        /// Number of the character it's after
        target: u16 = 62, "target";
        /// Bone of the mount that it sits on
        bone: u8 = 64, "bone";
        action: u8 = 65, "action";
        /// What it does when the action ends
        default_action: u8 = 66, "daction";
        /// What just happened, for its Event() script
        event: u8 = 67, "event";
        /// Number of the character that it was before it changed its shape
        morph_original: u16 = 68, "morphoc";
        experience: u16 = 70, "exp";
        /// Time since the last hit of a combo
        combo_timer: u8 = 72, "cbtimer";
        level: u8 = 73, "level";
        /// Points to improve the character with
        stat_points: u8 = 74, "statpts";
        /// How many times in a row it was hit
        combo: u8 = 75, "combo";
        /// Number of the character that it belongs to
        owner: u16 = 76, "owner";
        team: u8 = 78, "team";
        alpha: u8 = 79, "alpha";
        hits_max: u8 = 80, "hitsmax";
        hits_tapped: u8 = 81, "hitstap";
        hits: u8 = 82, "hits";
        mana_max: u8 = 83, "manamax";
        mana_tapped: u8 = 84, "manatap";
        mana: u8 = 85, "mana";
        strength: u8 = 86, "str";
        dexterity: u8 = 87, "dex";
        intelligence: u8 = 88, "int";
        /// Compassion, diligence, honor, faith and courage
        virtue[5]: u8 = 89, "vircomp", "virdill", "virhono", "virfait", "vircour";
        other_flags: u8 = 96, "oflags";
        /// Against each type of damage, `DAMAGE_EDGE` and the others.  It's a signed number.
        defense[7]: u8 = 97, "defedge", "defbash", "defacid", "deffire", "defice", "defvolt", "defwoun";
        /// `MORE_FLAG_NOSHADOW` and the others
        more_flags: u8 = 104, "mflags";
        /// `VIRTUE_FLAG_IMMUNE` and the others
        virtue_flags: u8 = 105, "vflags";
        /// Number of the character that rides on this one, `MAX_CHARACTER` or more for nobody
        rider: u16 = 106, "rider";
        /// The directions that it has to its side, front and top
        side_x: f32 = 108, "sidex";
        side_y: f32 = 112, "sidey";
        side_z: f32 = 116, "sidez";
        front: [f32; 3] = 120;
        front_x: f32 = 120, "frontx";
        front_y: f32 = 124, "fronty";
        front_z: f32 = 128, "frontz";
        up_x: f32 = 132, "upx";
        up_y: f32 = 136, "upy";
        up_z: f32 = 140, "upz";
        name: [u8; 16] = 144, "name";
        box_size: f32 = 160, "boxsize";
        /// Number of the character that this one rides on, `MAX_CHARACTER` or more for nobody
        mount: u16 = 164, "mount";
        /// It doesn't touch characters and particles for this time
        no_collision_timer: u16 = 166, "nctimer";
        /// It has another color for this time, after being hurt
        damage_timer: u16 = 168, "dmtimer";
        /// Particles don't touch it for this time
        invincible_timer: u16 = 170, "intimer";
        virtue_timer: u16 = 172, "vrtimer";
        /// Its real height, while it's knocked out
        saved_height: u8 = 174, "theight";
        height: u8 = 175, "height";
        ai_timer: u16 = 176, "aitimer";
        /// Of the animation
        frame: u16 = 178, "frame";
        food: u16 = 180, "food";
        eye_frame: u16 = 182, "eframe";
        mouth_frame: u16 = 184, "mframe";
        eye_action: u8 = 186, "eaction";
        mouth_action: u8 = 187, "maction";
        money: u16 = 188, "money";
        keys: u8 = 190, "keys";
        /// It isn't told about hitting walls for this time
        collision_delay: u8 = 191, "cdtimer";
        /// For the scripts that decide what it does
        ai_state: u8 = 192, "aistate";
        ai_mode: u8 = 193, "aimode";
        /// The left and right buttons don't work for this time
        reload_left_timer: u16 = 194, "rltimer";
        reload_right_timer: u16 = 196, "rrtimer";
        /// The low 4 bits are for buttons that were pressed, and the high ones for released
        button_flags: u8 = 198, "bflags";
        /// The low 4 bits are for `AXIS_UP` and the others, and the high ones for buttons held down
        button_axis: u8 = 199, "baxis";
        second_event_timer: u16 = 200, "setimer";
        third_event_timer: u16 = 202, "tetimer";
        class: u8 = 204, "class";
        script_flags: u8 = 205, "sflags";
        /// 255 is normal
        brightness: u8 = 206, "bright";
        /// Of weapons that can be charged
        charge: u8 = 207, "charge";
        /// Number of the character that poisoned or defeated it
        last_hit_by: u16 = 208, "lasthit";
        /// What others get for defeating it
        experience_given: u16 = 210, "expgive";
        flying_friction: f32 = 212, "flyfric";
        /// `ENCHANT_FLAG_HASTE` and the others
        enchant_flags: u8 = 216, "eflags";
        /// Stat points that a point of mana costs
        mana_cost: u8 = 217, "manacst";
        /// What it carries
        item[16]: u8 = 224, "item00", "item01", "item02", "item03", "item04", "item05", "item06", "item07", "item08",
            "item09", "item10", "item11", "item12", "item13", "item14", "item15";
        /// Two colors each
        equip_colors[2]: u8 = 240, "eqcol01", "eqcol23";
        /// The items in the left and right hands, and the two specials
        weapon[4]: u8 = 242, "eqleft", "eqright", "eqspec1", "eqspec2";
        helmet: u8 = 246, "eqhelm";
        body_armor: u8 = 247, "eqbody";
        leg_armor: u8 = 248, "eqlegs";
        /// Which of the room's objects it is, to remember who was defeated.  255 for none.
        room_object: u8 = 249;
        /// Its number in the computer that it comes from
        remote_number: u8 = 250;
        /// Number of its script in NETLIST.DAT, 0 for none
        network_script: u8 = 251;
        /// Address of the computer that it comes from, 0 for this one
        remote_address: u32 = 252;
        /// The first of its models, which take 24 bytes each: the file, 4 textures and the color
        base_model: [u8; 24] = 256;
        eyes_model: [u8; 24] = 448;
        mouth_model: [u8; 24] = 472;
        left_model: [u8; 24] = 520;
        right_model: [u8; 24] = 544;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::mem::Mem;

    /// What DEFINE.TXT says about the properties: name, type and position.
    fn properties() -> Vec<(String, String, u32)> {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/datadir/DEFINE.TXT");
        let text = std::fs::read(path).expect("can't read DEFINE.TXT");
        let text = String::from_utf8_lossy(&text);
        let properties = text.lines().filter_map(|line| {
            let mut words = line.strip_prefix("#proper")?.split_whitespace();
            Some((words.next()?.into(), words.next()?.into(), words.next()?.parse().ok()?))
        });
        properties.collect()
    }

    #[test]
    fn characters_are_what_the_scripts_think() {
        let properties = properties();
        assert!(properties.len() > 100);
        for (at, ty, size, names) in Character::FIELDS {
            for (i, name) in names.iter().enumerate() {
                let kind = match *ty {
                    "u8" => "B",
                    "u16" => "W",
                    "f32" => "F",
                    "[u8; 16]" => "S",
                    _ => panic!("the scripts don't have {ty}, like {name}"),
                };
                let property = (name.to_string(), kind.to_string(), at + i as u32 * size);
                assert!(properties.contains(&property), "{property:?} isn't in DEFINE.TXT");
            }
            assert!(at + size * names.len().max(1) as u32 <= CHARACTER_SIZE as u32);
        }
    }

    #[test]
    fn characters_are_found_by_their_data() {
        assert_eq!(Character::from_ptr(NULL), None);
        assert_eq!(Character::from_ptr(Character::nth(0).ptr() - 1), None);
        assert_eq!(Character::from_ptr(Character::nth(5).ptr()), Some(Character::nth(5)));
        assert_eq!(Character::from_ptr(Character::nth(MAX_CHARACTER as u32).ptr()), None);
        assert_eq!(Character::nth(MAX_CHARACTER as u32 - 1).number(), MAX_CHARACTER - 1);
    }

    #[test]
    fn fields_are_read_and_changed() {
        let mut mem = Mem::default();
        let ch = Character::nth(7);
        mem.set(ch.frame(), 300);
        mem.set(ch.z(), 1.5);
        mem[ch.defense(3)] = 9;
        assert_eq!((mem.get(ch.frame()), mem.get(ch.z())), (300, 1.5));
        assert_eq!(mem.u16(ch.ptr() + 178), 300);
        assert_eq!(mem[ch.ptr() + 100], 9);
    }
}
