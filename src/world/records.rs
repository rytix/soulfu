// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! What the things in the dungeon are made of.
//!
//! The scripts use the same data, by the names in `datadir/DEFINE.TXT`.  Those are the names in
//! quotes, and a test makes sure that both agree.

use crate::base::field::{record, Field};
use crate::prelude::*;
use crate::world::item_slot::ItemSlot;

record! {
    /// One of the characters: a player, a monster, a door...  It only tells where the data is, so it
    /// can be copied freely.
    Character, MAX_CHARACTER of CHARACTER_SIZE bytes at MAIN_CHARACTER_DATA {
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
        velocity: [f32; 3] = 24;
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
        /// The hats that a G'nome learned to make, a bit for each, see `INVENT.SRC`
        hats_known: u8 = 94, "hatknow";
        /// What it did for the merchants, `FAVOR_FISH_ASKED` and the others in `DEFINE.TXT`
        favors: u8 = 95, "favors";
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
        side: [f32; 3] = 108;
        side_x: f32 = 108, "sidex";
        side_y: f32 = 112, "sidey";
        side_z: f32 = 116, "sidez";
        front: [f32; 3] = 120;
        front_x: f32 = 120, "frontx";
        front_y: f32 = 124, "fronty";
        front_z: f32 = 128, "frontz";
        up: [f32; 3] = 132;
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
        /// The hat of those that it's wearing, 0 for none
        hat_worn: u8 = 218, "hatworn";
        /// Legacy Sniper reserve (packed into ammo boxes) and the separate Bazooka rockets
        shots[2]: u8 = 219, "bullets", "rockets";
        /// How long the left and right buttons are held, for weapons that can be thrown, see `ITHROW.SRC`
        throw_state[2]: u8 = 221, "lthrow", "rthrow";
        /// What was picked from the wheel: the form of a Druid, 0 for none, or the last rite of a Priest
        chosen: u8 = 223, "chosen";
        /// The hits, strength, dexterity and intelligence of a tamed animal before that, see `tame.rs`.  Animals have
        /// no hats and no shots.  The scripts don't have it.
        stats_before[4]: u8 = 218;
        /// What it carries
        item[16]: ItemSlot = 224, "item00", "item01", "item02", "item03", "item04", "item05", "item06", "item07", "item08",
            "item09", "item10", "item11", "item12", "item13", "item14", "item15";
        /// Two colors each
        equip_colors[2]: u8 = 240, "eqcol01", "eqcol23";
        /// The items in the left and right hands, and the two specials
        weapon[4]: ItemSlot = 242, "eqleft", "eqright", "eqspec1", "eqspec2";
        helmet: ItemSlot = 246, "eqhelm";
        body_armor: ItemSlot = 247, "eqbody";
        leg_armor: ItemSlot = 248, "eqlegs";
        /// Which of the room's objects it is, to remember who was defeated.  255 for none.
        room_object: u8 = 249;
        /// Its number in the computer that it comes from
        remote_number: u8 = 250;
        /// Number of its script in NETLIST.DAT, 0 for none
        network_script: u8 = 251;
        /// Address of the computer that it comes from, 0 for this one
        remote_address: u32 = 252;
        /// Its models, which take 24 bytes each: the file, 4 textures and the color.  The first one is the base.
        model[15]: [u8; 24] = 256;
        base_model: [u8; 24] = 256;
        eyes_model: [u8; 24] = 448;
        mouth_model: [u8; 24] = 472;
        left_model: [u8; 24] = 520;
        right_model: [u8; 24] = 544;
        /// The other half of the numbers of its items, see `item_slot.rs`
        item_high_bytes: [u8; 32] = 616;
    }
}

record! {
    /// One of the particles: a spark, an arrow, a number that shows the damage...
    Particle, MAX_PARTICLE of PARTICLE_SIZE bytes at MAIN_PARTICLE_DATA {
        x: f32 = 0, "x";
        y: f32 = 4, "y";
        z: f32 = 8, "z";
        /// Where it was before, or its other end.  It's drawn from there to x, y and z.
        last_x: f32 = 12, "lastx";
        last_y: f32 = 16, "lasty";
        last_z: f32 = 20, "lastz";
        velocity_x: f32 = 24, "vx";
        velocity_y: f32 = 28, "vy";
        velocity_z: f32 = 32, "vz";
        length: f32 = 36, "length";
        width: f32 = 40, "width";
        /// File number of its picture, it isn't drawn without one
        image: u32 = 44, "image";
        /// Its color, 255 for the one of the picture
        red: u8 = 48, "red";
        green: u8 = 49, "green";
        blue: u8 = 50, "blue";
        /// What it shows, with `PART_NUMBER_ON`
        number_shown: u8 = 51, "number";
        refresh_timer: u16 = 52, "timer";
        event_timer: u16 = 54, "evtimer";
        spin: u16 = 56, "spin";
        spin_velocity: u16 = 58, "vspin";
        /// `PART_SPIN_ON` and the others
        flags: u16 = 60, "flags";
        /// Number of the character it's after
        target: u16 = 62, "target";
        /// Bone of the character that it's stuck to
        bone: u8 = 64, "bone";
        /// How slowly the other end comes after it, 0 for right behind
        trail: u8 = 65, "trail";
        /// `DAMAGE_EDGE` and the others in the low 4 bits, and flags in the high ones
        damage_type: u8 = 66, "dtype";
        /// What just happened, for its Event() script
        event: u8 = 67, "event";
        /// File number of another picture.  It takes the place of the first 4 of `misc`.
        second_image: u32 = 68, "image2";
        /// Where it is on the bone, while it's stuck: height, front and side of each end.  It takes
        /// the place of the first 6 of `misc`.
        place_on_bone[6]: u8 = 68;
        /// For the scripts
        misc[8]: u8 = 68, "misc0", "misc1", "misc2", "misc3", "misc4", "misc5", "misc6", "misc7";
        /// What was dropped, in place of `misc6`
        item: ItemSlot = 74;
        /// The spell that it's going to cast, in place of `misc7`
        spell: ItemSlot = 75;
        /// Number of the character that made it
        owner: u16 = 76, "owner";
        team: u8 = 78, "team";
        alpha: u8 = 79, "alpha";
        /// For hitting the floor
        collision_size: f32 = 80, "colsize";
        /// 1 until it moves for the first time.  The scripts don't have it.
        just_spawned: u8 = 84;
        /// The other half of the number of its item, see `item_slot.rs`
        item_high_byte: u8 = 85;
        /// Number of the character that it's stuck to, with `PART_STUCK_ON`
        stuck_to: u16 = 86, "stuckto";
    }
}

record! {
    /// One of the windows, like the inventory or the menus.
    Window, MAX_WINDOW of WINDOW_SIZE bytes at MAIN_WINDOW_DATA {
        x: f32 = 0, "x";
        y: f32 = 4, "y";
        z: f32 = 8, "z";
        /// For the scripts.  They can also use them as bytes, or two of them as a number.
        stat[22]: u16 = 12, "stat00w", "stat01w", "stat02w", "stat03w", "stat04w", "stat05w", "stat06w", "stat07w",
            "stat08w", "stat09w", "stat10w", "stat11w", "stat12w", "stat13w", "stat14w", "stat15w", "stat16w", "stat17w",
            "stat18w", "stat19w", "stat20w", "stat21w";
        /// What was typed in it.  It has all of the smaller strings of the scripts.
        text: [u8; 144] = 76, "bigtext"; character_name: [u8; 16] = 92, "string1";
        /// What the shop has, in the inventory of who is there.  It's a part of `text`.
        shop_item[6]: ItemSlot = 140;
        /// Number of the character that it's for, `MAX_CHARACTER` for nobody
        binding: u16 = 220, "binding";
        slot_type: u8 = 222, "slotype";
        /// For the scripts
        extra[4]: u16 = 224, "xtra00w", "xtra01w", "xtra02w", "xtra03w";
        /// The equipment and the models of the character that it shows, like in [`Character`]
        equip_colors[2]: u8 = 240, "eqcol01", "eqcol23";
        weapon[4]: ItemSlot = 242, "eqleft", "eqright", "eqspec1", "eqspec2";
        helmet: ItemSlot = 246, "eqhelm";
        body_armor: ItemSlot = 247, "eqbody";
        leg_armor: ItemSlot = 248, "eqlegs";
        model[15]: [u8; 24] = 256;
        /// The other half of the numbers of its items, see `item_slot.rs`
        item_high_bytes: [u8; 32] = 616;
    }
}

record! {
    /// What a script is for, when it can be any of the three.  They have the same things at the same
    /// place, as far as they have them.
    Object {
        x: f32 = 0, "x";
        y: f32 = 4, "y";
        z: f32 = 8, "z";
        /// From here on only for characters and particles
        velocity_x: f32 = 24, "vx";
        velocity_y: f32 = 28, "vy";
        spin: u16 = 56, "spin";
        target: u16 = 62, "target";
        owner: u16 = 76, "owner";
        team: u8 = 78, "team";
        /// Only for windows
        binding: u16 = 220, "binding";
        /// From here on only for characters and windows
        weapon[4]: ItemSlot = 242, "eqleft", "eqright", "eqspec1", "eqspec2";
        model[15]: [u8; 24] = 256;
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
    fn records_are_what_the_scripts_think() {
        let properties = properties();
        assert!(properties.len() > 100);
        let records = [
            (Character::FIELDS, CHARACTER_SIZE),
            (Particle::FIELDS, PARTICLE_SIZE),
            (Window::FIELDS, WINDOW_SIZE),
            (Object::FIELDS, CHARACTER_SIZE),
        ];
        for (fields, record_size) in records {
            for (at, ty, size, names) in fields {
                for (i, name) in names.iter().enumerate() {
                    let kind = match *ty {
                        "u8" => "B",
                        "u16" => "W",
                        "u32" => "I",
                        "ItemSlot" => "E",
                        "f32" => "F",
                        "[u8; 16]" => "S",
                        "[u8; 144]" => "T",
                        _ => panic!("the scripts don't have {ty}, like {name}"),
                    };
                    let property = (name.to_string(), kind.to_string(), at + i as u32 * size);
                    assert!(properties.contains(&property), "{property:?} isn't in DEFINE.TXT");
                }
                assert!(at + size * names.len().max(1) as u32 <= record_size as u32);
            }
        }
    }

    #[test]
    fn records_are_found_by_their_data() {
        assert_eq!(Particle::from_ptr(Particle::nth(4095).ptr()), Some(Particle::nth(4095)));
        assert_eq!(Window::from_ptr(Particle::nth(3).ptr()), None);
        assert_eq!(Window::from_ptr(Window::nth(3).ptr()).map(Window::number), Some(3));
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
